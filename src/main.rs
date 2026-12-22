//! PawsOnScreen entry point.
//!
//! Wires the OS-agnostic simulation, renderer, floating Quick Menu and hover
//! mood tooltips to the native transparent overlay on:
//! * **Windows 11** — `WS_EX_LAYERED` + `LWA_COLORKEY` (`softbuffer` damage blits);
//! * **Linux** — X11 ARGB/XShape overlay or pure Wayland `wl_shm::Format::Argb8888`;
//! * **macOS** — AppKit `NSWindow` + `CALayer` + sRGB premultiplied ARGB `CGImage`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use winit::application::ApplicationHandler;
#[cfg(not(target_os = "linux"))]
use winit::dpi::PhysicalPosition;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId, WindowLevel};

use paws_on_screen::config::{self, Config};
use paws_on_screen::math::{Rect, Vec2};
use paws_on_screen::platform::{overlay_for, Overlay, ScreenMetrics, SingleInstanceGuard};
use paws_on_screen::present::Presenter;
use paws_on_screen::render::ui::{MenuClick, QuickMenu};
use paws_on_screen::render::{merge_damage, Renderer};
use paws_on_screen::sim::pet::default_pet_name;
use paws_on_screen::sim::{CursorInput, Perch, World, FIXED_DT};
use paws_on_screen::tray::{Tray, TrayAction, TrayEvent};

/// Frame interval while pets are active.
const FRAME_ACTIVE: Duration = Duration::from_nanos(1_000_000_000 / 30);
/// Frame interval when every pet is asleep and nothing else moves.
const FRAME_QUIET: Duration = Duration::from_millis(100);
/// How often top-level windows are re-enumerated for perching.
const PERCH_POLL: Duration = Duration::from_millis(400);
/// How often the primary monitor metrics are re-read (resolution/taskbar changes).
const METRICS_POLL: Duration = Duration::from_secs(2);
/// How often the local hour is re-checked for evening fireflies.
const HOUR_POLL: Duration = Duration::from_secs(60);
/// Poll interval used only while paused for a fullscreen foreground window.
const FULLSCREEN_POLL: Duration = Duration::from_millis(400);
/// Upper bound on fixed simulation steps per rendered frame.
const MAX_STEPS_PER_FRAME: u32 = 8;
/// Longest frame delta fed into the simulation (avoids spiral-of-death after a stall).
const MAX_FRAME_DT: f32 = 0.1;
/// Hover duration before displaying the breed + mood pill above a pet.
const TOOLTIP_HOVER_DELAY: f32 = 0.45;
/// Maximum interval between two left clicks to count as a double-click.
const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(360);

#[derive(Debug)]
enum UserEvent {
    Tray(TrayEvent),
}

struct Running {
    window: Arc<Window>,
    overlay: Overlay,
    presenter: Presenter,
    renderer: Renderer,
    world: World,
    quick_menu: QuickMenu,
    accumulator: f32,
    last_tick: Instant,
    next_frame: Instant,
    last_perch_poll: Instant,
    last_metrics_poll: Instant,
    last_hour_poll: Instant,
    applied_visible: bool,
    fullscreen_pause: bool,
    user_paused: bool,
    click_through: bool,
    prev_left_down: bool,
    prev_right_down: bool,
    last_left_click: Option<(Instant, Vec2)>,
    hover_pet_id: Option<u32>,
    hover_time: f32,
    last_frame_sig: u64,
    last_dirty: Vec<Rect>,
    damage_scratch: Vec<Rect>,
    /// Reusable buffer of interactive hit-rects pushed to pure Wayland sessions.
    #[cfg(target_os = "linux")]
    input_regions_scratch: Vec<Rect>,
    /// Window-event pointer fallback used on pure Wayland (where X11 QueryPointer
    /// is unavailable) so petting, clicking, dragging, Quick Menu & ball carry work.
    #[cfg(target_os = "linux")]
    fallback_cursor: paws_on_screen::platform::CursorSample,
    /// Integer HiDPI upscaler: the world renders at logical resolution and is
    /// blown up to physical pixels right before presenting (Linux only).
    #[cfg(target_os = "linux")]
    upscaler: paws_on_screen::present::upscale::Upscaler,
    /// Last applied Linux `ui_scale` so scale transitions always trigger a redraw
    /// even if the logical dimensions remain unchanged.
    #[cfg(target_os = "linux")]
    applied_ui_scale: i32,
}

impl Running {
    fn set_click_through(&mut self, enabled: bool) {
        if self.click_through != enabled {
            self.overlay.set_click_through(enabled);
            self.click_through = enabled;
        }
    }

    fn set_fullscreen_pause(&mut self, paused: bool, config_visible: bool) {
        if self.fullscreen_pause == paused {
            return;
        }
        self.fullscreen_pause = paused;
        self.update_visibility(config_visible);
    }

    fn update_visibility(&mut self, config_visible: bool) {
        let effective = config_visible && !self.fullscreen_pause;
        if effective == self.applied_visible {
            return;
        }
        if effective {
            self.world.reset_cursor();
            self.overlay.ensure_topmost();
            self.overlay.set_visible(true);
            self.last_dirty.clear();
            self.last_dirty.push(self.full_screen_rect());
            self.last_tick = Instant::now();
            self.accumulator = 0.0;
            self.next_frame = self.last_tick;
        } else {
            self.world.cancel_drag();
            self.world.reset_cursor();
            self.quick_menu.close();
            self.renderer.clear_particles();
            self.set_click_through(true);
            self.overlay.set_visible(false);
            self.prev_left_down = false;
            self.prev_right_down = false;
            #[cfg(target_os = "linux")]
            {
                self.fallback_cursor.left_down = false;
                self.fallback_cursor.right_down = false;
                self.fallback_cursor.inside = false;
            }
        }
        self.applied_visible = effective;
    }

    fn apply_metrics(&mut self, metrics: ScreenMetrics) {
        let w = metrics.width.max(1) as u32;
        let h = metrics.height.max(1) as u32;
        #[cfg(target_os = "linux")]
        let scale_changed = self.applied_ui_scale != self.overlay.ui_scale();
        #[cfg(not(target_os = "linux"))]
        let scale_changed = false;
        let same_world = (self.world.width - metrics.width as f32).abs() < 0.5
            && (self.world.height - metrics.height as f32).abs() < 0.5
            && (self.world.floor_y - metrics.floor_y as f32).abs() < 0.5;
        if !scale_changed && self.renderer.width() == w && self.renderer.height() == h && same_world
        {
            return;
        }
        #[cfg(target_os = "linux")]
        {
            self.applied_ui_scale = self.overlay.ui_scale();
        }
        self.renderer.resize(w, h);
        self.world.resize(
            metrics.width as f32,
            metrics.height as f32,
            metrics.floor_y as f32,
        );
        #[cfg(not(target_os = "linux"))]
        {
            self.window
                .set_outer_position(PhysicalPosition::new(metrics.origin_x, metrics.origin_y));
            let _ = self.window.request_inner_size(PhysicalSize::new(w, h));
        }
        self.last_frame_sig = 0;
        self.last_dirty.clear();
        self.last_dirty.push(self.full_screen_rect());
        self.world.set_perches(Vec::new());
        self.last_perch_poll = Instant::now()
            .checked_sub(PERCH_POLL)
            .unwrap_or_else(Instant::now);
        self.next_frame = Instant::now();
    }

    fn refresh_perches(&mut self) {
        let m = self.overlay.metrics();
        let perches: Vec<Perch> = self
            .overlay
            .enumerate_windows()
            .into_iter()
            .filter_map(|w| {
                let x0 = (w.x - m.origin_x) as f32;
                let x1 = (w.right() - m.origin_x) as f32;
                let y = (w.y - m.origin_y) as f32;
                if x1 <= 0.0 || x0 >= m.width as f32 || y < 0.0 || y >= m.floor_y as f32 {
                    return None;
                }
                Some(Perch {
                    hwnd: w.hwnd,
                    x0,
                    x1,
                    y,
                })
            })
            .collect();
        self.world.set_perches(perches);
    }

    fn full_screen_rect(&self) -> Rect {
        Rect::new(
            0,
            0,
            self.renderer.width() as i32,
            self.renderer.height() as i32,
        )
    }

    fn update_hover_tooltip(
        &mut self,
        pos: Vec2,
        inside: bool,
        dt: f32,
        show_names: bool,
    ) -> Option<(String, i32, i32)> {
        if !inside || self.quick_menu.open || self.world.laser_on {
            self.hover_pet_id = None;
            self.hover_time = 0.0;
            return None;
        }
        let Some(idx) = self.world.pet_at(pos) else {
            self.hover_pet_id = None;
            self.hover_time = 0.0;
            return None;
        };
        let pet = &self.world.pets[idx];
        if self.hover_pet_id == Some(pet.id) {
            self.hover_time += dt;
        } else {
            self.hover_pet_id = Some(pet.id);
            self.hover_time = 0.0;
        }
        if self.hover_time < TOOLTIP_HOVER_DELAY && !pet.is_dragged() {
            return None;
        }
        let breed = pet.species.breed_name(pet.breed);
        let mood = World::pet_mood_label(pet);
        let label = if show_names {
            let name = default_pet_name(pet.species, pet.id);
            format!("{name} \u{00B7} {breed} \u{00B7} {mood}")
        } else {
            format!("{breed} \u{00B7} {mood}")
        };
        let s = self.world.scale_f();
        let top_y = (pet.pos.y - pet.sprite_size() * s).round() as i32;
        Some((label, pet.pos.x.round() as i32, top_y))
    }
}

struct App {
    config: Config,
    debug_input: bool,
    running: Option<Running>,
    tray: Option<Tray>,
    proxy: EventLoopProxy<UserEvent>,
    _guard: Option<SingleInstanceGuard>,
}

impl App {
    fn save_config(&self) {
        config::save_config(&self.config);
    }

    fn sync_tray(&self) {
        if let Some(tray) = &self.tray {
            let (laser_on, paused) = self
                .running
                .as_ref()
                .map_or((false, false), |run| (run.world.laser_on, run.user_paused));
            tray.sync(&self.config, laser_on, paused);
        }
    }

    fn shutdown(&mut self, event_loop: &ActiveEventLoop) {
        self.save_config();
        self.running = None;
        self.tray = None;
        event_loop.exit();
    }

    fn handle_action(&mut self, event_loop: &ActiveEventLoop, action: TrayAction) {
        match action {
            TrayAction::Quit => {
                self.shutdown(event_loop);
                return;
            }
            TrayAction::ToggleVisible => {
                self.config.visible = !self.config.visible;
                if let Some(run) = self.running.as_mut() {
                    if self.config.visible {
                        run.fullscreen_pause = self.config.auto_pause_fullscreen
                            && run.overlay.foreground_is_fullscreen();
                    }
                    run.update_visibility(self.config.visible);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ToggleFocusMode => {
                self.config.focus_mode = !self.config.focus_mode;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.world.set_focus_mode(self.config.focus_mode);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ToggleTooltips => {
                self.config.show_mood_tooltips = !self.config.show_mood_tooltips;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ToggleSpeech => {
                self.config.show_speech_bubbles = !self.config.show_speech_bubbles;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.world.show_speech_bubbles = self.config.show_speech_bubbles;
                    if !self.config.show_speech_bubbles {
                        for pet in &mut run.world.pets {
                            pet.clear_speech();
                        }
                    }
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::LookAtMe => {
                if let Some(run) = self.running.as_mut() {
                    let at = toss_point(run);
                    run.world.look_at_me(at);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ClearToys => {
                if let Some(run) = self.running.as_mut() {
                    run.world.clear_toys();
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ToggleAutoPause => {
                self.config.auto_pause_fullscreen = !self.config.auto_pause_fullscreen;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    if !self.config.auto_pause_fullscreen {
                        run.set_fullscreen_pause(false, self.config.visible);
                    }
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::TogglePause => {
                if let Some(run) = self.running.as_mut() {
                    run.user_paused = !run.user_paused;
                    run.last_tick = Instant::now();
                    run.accumulator = 0.0;
                    if !run.user_paused {
                        run.next_frame = run.last_tick;
                    }
                }
            }
            TrayAction::PartyMode => {
                if let Some(run) = self.running.as_mut() {
                    run.user_paused = false;
                    run.world.trigger_party();
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::SpinPets => {
                if let Some(run) = self.running.as_mut() {
                    run.user_paused = false;
                    run.world.spin_all_pets();
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::NapTime => {
                if let Some(run) = self.running.as_mut() {
                    run.user_paused = false;
                    run.world.nap_all_pets();
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::CycleSpeed => {
                self.config.speed_percent = self.config.next_speed_preset();
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ToggleNames => {
                self.config.show_pet_names = !self.config.show_pet_names;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ResetConfig => {
                self.config = Config::default();
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.user_paused = false;
                    run.world.set_focus_mode(self.config.focus_mode);
                    run.world.set_scale(self.config.scale);
                    #[cfg(target_os = "linux")]
                    {
                        let m = run.overlay.set_ui_scale_preference(self.config.ui_scale);
                        run.apply_metrics(m);
                    }
                    run.world.show_speech_bubbles = self.config.show_speech_bubbles;
                    run.world
                        .sync_population(self.config.cats, self.config.dogs);
                    run.update_visibility(self.config.visible);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ToggleMenu => {
                if let Some(run) = self.running.as_mut() {
                    if !self.config.visible {
                        self.config.visible = true;
                        run.update_visibility(true);
                    }
                    if run.quick_menu.open {
                        run.quick_menu.close();
                    } else {
                        let anchor = menu_anchor(run);
                        let m = run.overlay.metrics();
                        run.quick_menu.open_at(anchor, m.width, m.height, m.floor_y);
                    }
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::OpenAbout => {
                if let Some(run) = self.running.as_mut() {
                    if !self.config.visible {
                        self.config.visible = true;
                        run.update_visibility(true);
                    }
                    let anchor = menu_anchor(run);
                    let m = run.overlay.metrics();
                    run.quick_menu.open_tab_at(
                        paws_on_screen::render::ui::MenuTab::About,
                        anchor,
                        m.width,
                        m.height,
                        m.floor_y,
                    );
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::OpenRepo => {
                paws_on_screen::open_known_url(paws_on_screen::REPO_URL);
            }
            TrayAction::OpenIssues => {
                paws_on_screen::open_known_url(paws_on_screen::ISSUES_URL);
            }
            TrayAction::OpenDevSite => {
                paws_on_screen::open_known_url(paws_on_screen::DEV_SITE_URL);
            }
            TrayAction::CallPets => {
                if let Some(run) = self.running.as_mut() {
                    let at = toss_point(run);
                    run.world.call_pets_to(at);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::SetCats(count) => {
                let count = count.min(config::MAX_PETS_PER_SPECIES);
                self.config.cats = count;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.world
                        .sync_population(self.config.cats, self.config.dogs);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::SetDogs(count) => {
                let count = count.min(config::MAX_PETS_PER_SPECIES);
                self.config.dogs = count;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.world
                        .sync_population(self.config.cats, self.config.dogs);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::SetScale(scale) => {
                let scale = scale.clamp(config::MIN_SCALE, config::MAX_SCALE);
                self.config.scale = scale;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.world.set_scale(scale);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::ToggleLaser => {
                if let Some(run) = self.running.as_mut() {
                    run.world.toggle_laser();
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::TossYarn
            | TrayAction::TossTennis
            | TrayAction::TossBall
            | TrayAction::DropTreats => {
                if let Some(run) = self.running.as_mut() {
                    let at = toss_point(run);
                    match action {
                        TrayAction::TossYarn => run.world.toss_yarn(at),
                        TrayAction::TossTennis => run.world.toss_tennis(at),
                        TrayAction::TossBall => run.world.toss_ball_auto(at),
                        TrayAction::DropTreats => run.world.drop_treats(at),
                        _ => {}
                    }
                    run.next_frame = Instant::now();
                }
            }
        }
        self.sync_tray();
    }

    fn tick(&mut self, event_loop: &ActiveEventLoop) {
        let Some(run) = self.running.as_mut() else {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        };
        let now = Instant::now();

        if !run.applied_visible {
            run.last_tick = now;
            if run.fullscreen_pause && self.config.visible && self.config.auto_pause_fullscreen {
                if run.overlay.foreground_is_fullscreen() {
                    event_loop.set_control_flow(ControlFlow::WaitUntil(now + FULLSCREEN_POLL));
                } else {
                    run.set_fullscreen_pause(false, self.config.visible);
                    run.next_frame = now;
                    event_loop.set_control_flow(ControlFlow::WaitUntil(now));
                }
            } else {
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            return;
        }

        // User-paused: keep pets visible at 0 FPS / ~0% CPU, while still
        // letting right-click reopen the Quick Menu across all OSes.
        if run.user_paused && !run.quick_menu.open {
            #[cfg(target_os = "linux")]
            let sample = if !run.overlay.has_global_cursor() {
                run.fallback_cursor
            } else {
                run.overlay.cursor()
            };
            #[cfg(not(target_os = "linux"))]
            let sample = run.overlay.cursor();
            let right_press = sample.inside && sample.right_down && !run.prev_right_down;
            run.prev_left_down = sample.left_down;
            run.prev_right_down = sample.right_down;
            if right_press {
                let pos = Vec2::new(sample.local_x as f32, sample.local_y as f32);
                if run.world.pet_at(pos).is_some() {
                    let m = run.overlay.metrics();
                    run.quick_menu.open_at(pos, m.width, m.height, m.floor_y);
                    run.next_frame = now;
                    event_loop.set_control_flow(ControlFlow::WaitUntil(now));
                    return;
                }
            }
            run.last_tick = now;
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        if now < run.next_frame {
            event_loop.set_control_flow(ControlFlow::WaitUntil(run.next_frame));
            return;
        }

        if self.config.auto_pause_fullscreen && run.overlay.foreground_is_fullscreen() {
            run.set_fullscreen_pause(true, self.config.visible);
            event_loop.set_control_flow(ControlFlow::WaitUntil(now + FULLSCREEN_POLL));
            return;
        }

        // ---- periodic housekeeping ---------------------------------------
        if now.duration_since(run.last_metrics_poll) >= METRICS_POLL {
            run.last_metrics_poll = now;
            let m = run.overlay.refresh_metrics();
            run.apply_metrics(m);
        }
        if now.duration_since(run.last_perch_poll) >= PERCH_POLL {
            run.last_perch_poll = now;
            run.refresh_perches();
        }
        if now.duration_since(run.last_hour_poll) >= HOUR_POLL {
            run.last_hour_poll = now;
            let hour = Overlay::local_hour();
            run.world.hour = hour;
            run.world.evening = !(5..18).contains(&hour);
        }

        // ---- pointer, quick menu, double-click & drag --------------------
        let dt = (now - run.last_tick).as_secs_f32().clamp(0.0, MAX_FRAME_DT);
        run.last_tick = now;

        #[cfg(target_os = "linux")]
        let sample = if !run.overlay.has_global_cursor() {
            run.fallback_cursor
        } else {
            // Merge winit button events with X11 QueryPointer so WSLg/XWayland
            // clicks work reliably even when root QueryPointer omits button bits.
            let mut polled = run.overlay.cursor();
            if run.fallback_cursor.inside {
                polled.left_down |= run.fallback_cursor.left_down;
                polled.right_down |= run.fallback_cursor.right_down;
                if !polled.inside {
                    polled.local_x = run.fallback_cursor.local_x;
                    polled.local_y = run.fallback_cursor.local_y;
                    polled.global_x = run.fallback_cursor.global_x;
                    polled.global_y = run.fallback_cursor.global_y;
                    polled.inside = true;
                }
            }
            polled
        };
        #[cfg(not(target_os = "linux"))]
        let sample = run.overlay.cursor();
        let cursor_pos = Vec2::new(sample.local_x as f32, sample.local_y as f32);
        let left_press = sample.inside && sample.left_down && !run.prev_left_down;
        let right_press = sample.inside && sample.right_down && !run.prev_right_down;
        run.prev_left_down = sample.left_down;
        run.prev_right_down = sample.right_down;

        let mut pending_action: Option<TrayAction> = None;
        // Only pass `left_down` into the world if we were already tracking a
        // drag OR the button was freshly pressed over the overlay (prevents
        // Windows `GetAsyncKeyState` from snatching a pet while dragging a
        // scrollbar from another app onto the pet!).
        let active_drag = run.world.dragging.is_some() || run.world.dragging_toy.is_some();
        let mut feed_left_down =
            sample.left_down && (active_drag || left_press || run.world.laser_on);

        if run.quick_menu.open {
            run.quick_menu.update_hover(cursor_pos);
            feed_left_down = false;
            if left_press {
                match run.quick_menu.handle_click(cursor_pos) {
                    MenuClick::Action(action) => pending_action = Some(action),
                    MenuClick::SwitchTab(_) | MenuClick::Close | MenuClick::None => {}
                }
            } else if right_press {
                run.quick_menu.close();
            }
        } else if right_press && run.world.pet_at(cursor_pos).is_some() {
            let m = run.overlay.metrics();
            run.quick_menu
                .open_at(cursor_pos, m.width, m.height, m.floor_y);
            feed_left_down = false;
        } else if right_press && run.world.remove_toy_at(cursor_pos) {
            feed_left_down = false;
        } else if right_press && run.world.laser_on {
            // Easy escape hatch when laser pointer is active (especially on
            // pure Wayland where global hotkeys aren't available).
            pending_action = Some(TrayAction::ToggleLaser);
            feed_left_down = false;
        } else if left_press && !run.world.laser_on {
            if let Some((prev_t, prev_pos)) = run.last_left_click {
                if now.duration_since(prev_t) <= DOUBLE_CLICK_WINDOW
                    && prev_pos.distance(cursor_pos) <= 18.0
                    && run.world.double_click_pet(cursor_pos)
                {
                    feed_left_down = false;
                    run.last_left_click = None;
                } else {
                    run.last_left_click = Some((now, cursor_pos));
                }
            } else {
                run.last_left_click = Some((now, cursor_pos));
            }
        }

        // Force a fresh redraw & input-region sync after any action so toggling
        // Laser, Pause, Hide, Clear Toys, etc. never lags or stalls a frame.
        if let Some(action) = pending_action {
            if let Some(run) = self.running.as_mut() {
                run.last_frame_sig = 0;
                run.next_frame = Instant::now();
            }
            self.handle_action(event_loop, action);
            return;
        }

        let input = CursorInput {
            pos: cursor_pos,
            left_down: feed_left_down,
            inside: sample.inside,
        };
        if !run.user_paused {
            let speed = self.config.speed_factor();
            run.accumulator += dt * speed;
            let mut steps = 0u32;
            while run.accumulator >= FIXED_DT && steps < MAX_STEPS_PER_FRAME {
                run.world.update(FIXED_DT, input);
                run.accumulator -= FIXED_DT;
                steps += 1;
            }
            if steps == MAX_STEPS_PER_FRAME {
                run.accumulator = 0.0;
            }
        }

        // Sync per-entity interactive input regions on BOTH X11/XWayland (WSLg)
        // AND pure Wayland so empty desktop stays click-through while the very
        // first click on any pet, toy, or the open Quick Menu lands immediately.
        //
        // Priority order prevents input deadlocks (e.g. clicking "Laser" inside
        // the Quick Menu must NEVER wipe the Quick Menu's own input region!):
        //   1. Quick Menu open OR active drag  -> full-screen
        //   2. Laser ON on pure Wayland        -> full-screen (Wayland has no
        //      global cursor polling, so an empty region would freeze the red
        //      dot and permanently trap the user!)
        //   3. Normal / X11 laser ON           -> per-entity pet & toy boxes
        #[cfg(target_os = "linux")]
        {
            let has_global = run.overlay.has_global_cursor();
            let mut rects = std::mem::take(&mut run.input_regions_scratch);
            paws_on_screen::compute_linux_input_regions(
                &mut rects,
                run.renderer.width() as i32,
                run.renderer.height() as i32,
                run.quick_menu.open,
                run.world.dragging.is_some() || run.world.dragging_toy.is_some(),
                run.world.laser_on,
                has_global,
                &run.world.pets,
                &run.world.toys,
                run.world.pet_scale,
            );
            if has_global {
                run.overlay.set_input_regions(&rects);
            } else {
                // Wayland `wl_surface::set_input_region` uses surface-local
                // logical coordinates. Our rects are in simulation space
                // (`physical / ui_scale`), so multiply by `ui_scale / scale_factor`
                // (e.g. Hyprland/GNOME at 200%, WSLg at 125%/150%).
                let sf = run.window.scale_factor().max(1.0);
                let k = run.overlay.ui_scale().max(1) as f64 / sf;
                if (k - 1.0).abs() > 0.01 {
                    for r in &mut rects {
                        let x0 = (r.x as f64 * k).floor() as i32;
                        let y0 = (r.y as f64 * k).floor() as i32;
                        let x1 = (r.right() as f64 * k).ceil() as i32;
                        let y1 = (r.bottom() as f64 * k).ceil() as i32;
                        *r = Rect::new(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1));
                    }
                }
                run.presenter.set_input_regions(&rects);
            }
            if self.debug_input && (left_press || right_press) {
                eprintln!(
                    "[debug-input] backend={} scale={} regions={} pos=({}, {}) inside={} L={} R={} laser={} menu={}",
                    if has_global { "X11" } else { "Wayland" },
                    run.window.scale_factor(),
                    rects.len(),
                    sample.local_x,
                    sample.local_y,
                    sample.inside,
                    sample.left_down,
                    sample.right_down,
                    run.world.laser_on,
                    run.quick_menu.open,
                );
            }
            run.input_regions_scratch = rects;
        }

        #[cfg(not(target_os = "linux"))]
        {
            let want_capture = run.quick_menu.open || run.world.wants_pointer_capture(cursor_pos);
            run.set_click_through(!want_capture);
            if self.debug_input && (left_press || right_press) {
                eprintln!(
                    "[debug-input] pos=({}, {}) inside={} L={} R={} capture={} laser={} menu={}",
                    sample.local_x,
                    sample.local_y,
                    sample.inside,
                    sample.left_down,
                    sample.right_down,
                    want_capture,
                    run.world.laser_on,
                    run.quick_menu.open,
                );
            }
        }

        // ---- render + present --------------------------------------------
        // Keep persisted fun stats synced in Config (saved cleanly on exit).
        self.config.total_throws = run.world.total_throws;
        self.config.total_pats = run.world.total_pats;

        let tooltip = if self.config.show_mood_tooltips {
            run.update_hover_tooltip(cursor_pos, sample.inside, dt, self.config.show_pet_names)
        } else {
            run.hover_pet_id = None;
            run.hover_time = 0.0;
            None
        };
        let tooltip_ref = tooltip.as_ref().map(|(s, x, y)| (s.as_str(), *x, *y));
        run.renderer.render_world_with_ui(
            &mut run.world,
            dt,
            Some(&mut run.quick_menu),
            Some(&self.config),
            tooltip_ref,
        );

        let mut damage = std::mem::take(&mut run.damage_scratch);
        damage.clear();
        damage.extend_from_slice(&run.last_dirty);
        damage.extend_from_slice(run.renderer.dirty_rects());
        merge_damage(&mut damage);
        if !damage.is_empty() {
            let sig = damage_signature(run.renderer.frame(), run.renderer.width(), &damage);
            if sig != run.last_frame_sig {
                run.last_frame_sig = sig;
                #[cfg(target_os = "linux")]
                {
                    let s = run.overlay.ui_scale();
                    if s > 1 {
                        let phys = run.overlay.physical_metrics();
                        let (buf, w, h, regions) = run.upscaler.upscale(
                            run.renderer.frame(),
                            run.renderer.width(),
                            run.renderer.height(),
                            &damage,
                            s as u32,
                            phys.width.max(1) as u32,
                            phys.height.max(1) as u32,
                        );
                        run.presenter.present(buf, w, h, regions);
                    } else {
                        run.presenter.present(
                            run.renderer.frame(),
                            run.renderer.width(),
                            run.renderer.height(),
                            &damage,
                        );
                    }
                }
                #[cfg(not(target_os = "linux"))]
                run.presenter.present(
                    run.renderer.frame(),
                    run.renderer.width(),
                    run.renderer.height(),
                    &damage,
                );
            }
        }
        run.last_dirty.clear();
        run.last_dirty.extend_from_slice(run.renderer.dirty_rects());
        run.damage_scratch = damage;

        let interval = if !run.quick_menu.open
            && run.world.is_quiet()
            && run.renderer.particles().is_empty()
        {
            FRAME_QUIET
        } else {
            FRAME_ACTIVE
        };
        run.next_frame = now + interval;
        event_loop.set_control_flow(ControlFlow::WaitUntil(run.next_frame));
    }

    fn init_running(&mut self, event_loop: &ActiveEventLoop) {
        let monitor = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next());
        #[cfg(target_os = "linux")]
        let monitor_size: winit::dpi::Size = monitor
            .as_ref()
            .map(|m| {
                let sf = m.scale_factor().max(1.0);
                winit::dpi::Size::Logical(m.size().to_logical::<f64>(sf))
            })
            .unwrap_or_else(|| winit::dpi::Size::Physical(PhysicalSize::new(1280, 720)));
        #[cfg(not(target_os = "linux"))]
        let monitor_size = monitor
            .as_ref()
            .map(|m| m.size())
            .unwrap_or(PhysicalSize::new(1280, 720));

        let attrs = Window::default_attributes()
            .with_title("PawsOnScreen")
            .with_decorations(false)
            // On Windows, winit's `with_transparent(true)` calls
            // `DwmEnableBlurBehindWindow`, which makes DWM treat 0x00RRGGBB
            // GDI pixels as alpha=0 (washed out / white / transparent over any
            // background!). Windows uses `WS_EX_LAYERED` + `LWA_COLORKEY`
            // exclusively instead. Linux & macOS keep `with_transparent(true)`.
            .with_transparent(!cfg!(windows))
            // Keep Windows and macOS fixed full-screen overlays; on Linux
            // (Wayland/X11 tiling & floating WMs) allow resizing so the WM
            // and user can adjust the overlay window freely.
            .with_resizable(cfg!(target_os = "linux"))
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_visible(true)
            .with_active(false)
            .with_inner_size(monitor_size);
        #[cfg(windows)]
        let attrs = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs.with_skip_taskbar(true)
        };
        #[cfg(target_os = "linux")]
        let attrs = {
            use winit::platform::wayland::WindowAttributesExtWayland;
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            let attrs =
                WindowAttributesExtWayland::with_name(attrs, "paws-on-screen", "paws-on-screen");
            WindowAttributesExtX11::with_name(attrs, "paws-on-screen", "paws-on-screen")
                .with_x11_window_type(vec![WindowType::Utility])
                .with_override_redirect(false)
        };

        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                eprintln!("PawsOnScreen: could not create the overlay window: {err}");
                event_loop.exit();
                return;
            }
        };

        let mut overlay = match overlay_for(&window) {
            Ok(overlay) => overlay,
            Err(err) => {
                eprintln!("PawsOnScreen: could not initialize overlay: {err}");
                event_loop.exit();
                return;
            }
        };
        #[cfg(target_os = "linux")]
        {
            overlay.set_ui_scale_preference(self.config.ui_scale);
            let phys = overlay.physical_metrics();
            let log = overlay.metrics();
            eprintln!(
                "PawsOnScreen: Linux HiDPI ui_scale={}x (winit_scale={:.2}, phys={}x{}, logical={}x{})",
                overlay.ui_scale(),
                window.scale_factor(),
                phys.width,
                phys.height,
                log.width,
                log.height,
            );
        }

        let presenter = match Presenter::new(window.clone()) {
            Ok(presenter) => presenter,
            Err(err) => {
                eprintln!("PawsOnScreen: could not create the overlay presenter: {err}");
                event_loop.exit();
                return;
            }
        };

        let metrics = overlay.metrics();
        #[cfg(not(target_os = "linux"))]
        {
            window.set_outer_position(PhysicalPosition::new(metrics.origin_x, metrics.origin_y));
            let _ = window.request_inner_size(PhysicalSize::new(
                metrics.width.max(1) as u32,
                metrics.height.max(1) as u32,
            ));
        }

        let hour = Overlay::local_hour();
        let evening = !(5..18).contains(&hour);
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5041_5753);
        let mut world = World::new(
            metrics.width as f32,
            metrics.height as f32,
            metrics.floor_y as f32,
            self.config.scale,
            self.config.focus_mode,
            evening,
            seed,
        );
        world.hour = hour;
        world.show_speech_bubbles = self.config.show_speech_bubbles;
        world.total_throws = self.config.total_throws;
        world.total_pats = self.config.total_pats;
        world.sync_population(self.config.cats, self.config.dogs);

        let renderer = Renderer::new(metrics.width.max(1) as u32, metrics.height.max(1) as u32);

        let want_visible = self.config.visible;
        let fullscreen_pause =
            want_visible && self.config.auto_pause_fullscreen && overlay.foreground_is_fullscreen();
        if !want_visible || fullscreen_pause {
            overlay.set_visible(false);
        }

        if self.tray.is_none() {
            let proxy = Arc::new(Mutex::new(self.proxy.clone()));
            let notify = move |event: TrayEvent| {
                if let Ok(proxy) = proxy.lock() {
                    let _ = proxy.send_event(UserEvent::Tray(event));
                }
            };
            self.tray = Tray::new(&self.config, notify);
        }

        #[cfg(target_os = "linux")]
        let initial_ui_scale = overlay.ui_scale();
        let now = Instant::now();
        self.running = Some(Running {
            window,
            overlay,
            presenter,
            renderer,
            world,
            quick_menu: QuickMenu::new(),
            accumulator: 0.0,
            last_tick: now,
            next_frame: now,
            last_perch_poll: now.checked_sub(PERCH_POLL).unwrap_or(now),
            last_metrics_poll: now,
            last_hour_poll: now,
            applied_visible: want_visible && !fullscreen_pause,
            fullscreen_pause,
            user_paused: false,
            click_through: true,
            prev_left_down: false,
            prev_right_down: false,
            last_left_click: None,
            hover_pet_id: None,
            hover_time: 0.0,
            last_frame_sig: 0,
            last_dirty: vec![Rect::new(0, 0, metrics.width.max(1), metrics.height.max(1))],
            damage_scratch: Vec::with_capacity(32),
            #[cfg(target_os = "linux")]
            input_regions_scratch: Vec::with_capacity(24),
            #[cfg(target_os = "linux")]
            fallback_cursor: paws_on_screen::platform::CursorSample::none(),
            #[cfg(target_os = "linux")]
            upscaler: paws_on_screen::present::upscale::Upscaler::new(),
            #[cfg(target_os = "linux")]
            applied_ui_scale: initial_ui_scale,
        });
        self.sync_tray();
    }
}

fn toss_point(run: &Running) -> Vec2 {
    let sample = run.overlay.cursor();
    if sample.inside {
        Vec2::new(sample.local_x as f32, sample.local_y as f32)
    } else {
        Vec2::new(
            run.world.width * 0.5,
            (run.world.floor_y - 90.0 * run.world.scale_f()).max(60.0),
        )
    }
}

fn menu_anchor(run: &Running) -> Vec2 {
    let sample = run.overlay.cursor();
    if sample.inside {
        Vec2::new(sample.local_x as f32, sample.local_y as f32)
    } else if let Some(pet) = run.world.pets.first() {
        pet.pos
    } else {
        Vec2::new(run.world.width * 0.5, run.world.floor_y - 40.0)
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_none() {
            self.init_running(event_loop);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Tray(TrayEvent::Menu(action))
            | UserEvent::Tray(TrayEvent::Hotkey(action)) => {
                self.handle_action(event_loop, action);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.shutdown(event_loop),
            #[cfg(target_os = "linux")]
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(run) = self.running.as_mut() {
                    let m = run.overlay.metrics();
                    // winit reports physical pixels; convert to simulation space.
                    let s = run.overlay.ui_scale().max(1) as f64;
                    let lx = (position.x / s).floor() as i32;
                    let ly = (position.y / s).floor() as i32;
                    run.fallback_cursor.local_x = lx;
                    run.fallback_cursor.local_y = ly;
                    run.fallback_cursor.global_x = m.origin_x + position.x.round() as i32;
                    run.fallback_cursor.global_y = m.origin_y + position.y.round() as i32;
                    run.fallback_cursor.inside =
                        lx >= 0 && ly >= 0 && lx < m.width && ly < m.height;
                    run.next_frame = Instant::now();
                }
            }
            #[cfg(target_os = "linux")]
            WindowEvent::CursorLeft { .. } => {
                if let Some(run) = self.running.as_mut() {
                    run.fallback_cursor.inside = false;
                    // Avoid stuck buttons if pointer leaves without a release event.
                    if run.world.dragging.is_none() && run.world.dragging_toy.is_none() {
                        run.fallback_cursor.left_down = false;
                        run.fallback_cursor.right_down = false;
                    }
                }
            }
            #[cfg(target_os = "linux")]
            WindowEvent::Focused(false) => {
                if let Some(run) = self.running.as_mut() {
                    run.fallback_cursor.left_down = false;
                    run.fallback_cursor.right_down = false;
                }
            }
            #[cfg(target_os = "linux")]
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(run) = self.running.as_mut() {
                    let down = state == ElementState::Pressed;
                    match button {
                        winit::event::MouseButton::Left => {
                            run.fallback_cursor.left_down = down;
                            run.next_frame = Instant::now();
                        }
                        winit::event::MouseButton::Right => {
                            run.fallback_cursor.right_down = down;
                            run.next_frame = Instant::now();
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && matches!(event.logical_key, Key::Named(NamedKey::Escape)) =>
            {
                if let Some(run) = self.running.as_mut() {
                    if run.quick_menu.open {
                        run.quick_menu.close();
                        run.next_frame = Instant::now();
                    } else if run.world.laser_on {
                        run.world.set_laser(false);
                        run.next_frame = Instant::now();
                    }
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(run) = self.running.as_mut() {
                    #[cfg(target_os = "linux")]
                    let prev_scale = run.overlay.ui_scale();
                    let metrics = run.overlay.refresh_metrics();
                    #[cfg(target_os = "linux")]
                    if self.debug_input && run.overlay.ui_scale() != prev_scale {
                        let phys = run.overlay.physical_metrics();
                        eprintln!(
                            "[debug-input] scale changed: ui_scale={}x (winit_scale={:.2}, phys={}x{}, logical={}x{})",
                            run.overlay.ui_scale(),
                            run.window.scale_factor(),
                            phys.width,
                            phys.height,
                            metrics.width,
                            metrics.height,
                        );
                    }
                    run.apply_metrics(metrics);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.tick(event_loop);
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.save_config();
        self.running = None;
        self.tray = None;
    }
}

/// Cheap FNV-1a checksum over the damaged pixel boxes so identical quiet
/// frames (e.g. sleeping pets between breathing ticks) skip OS blitting.
fn damage_signature(frame: &[u32], width: u32, damage: &[Rect]) -> u64 {
    let stride = width as usize;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for r in damage {
        let Some(cr) = r.clamp_to_screen(width as i32, (frame.len() / stride.max(1)) as i32) else {
            continue;
        };
        hash = (hash ^ cr.x as u64).wrapping_mul(0x0000_0100_0000_01b3);
        hash = (hash ^ cr.y as u64).wrapping_mul(0x0000_0100_0000_01b3);
        hash = (hash ^ cr.w as u64).wrapping_mul(0x0000_0100_0000_01b3);
        hash = (hash ^ cr.h as u64).wrapping_mul(0x0000_0100_0000_01b3);
        // Stride by 2 rows/cols for ultra-low cost while catching every pose change.
        let mut y = cr.y;
        while y < cr.bottom() {
            let row = y as usize * stride;
            let mut x = cr.x;
            while x < cr.right() {
                if let Some(&px) = frame.get(row + x as usize) {
                    hash = (hash ^ px as u64).wrapping_mul(0x0000_0100_0000_01b3);
                }
                x += 2;
            }
            y += 2;
        }
    }
    hash
}

/// Apply safe, strictly validated command-line flags. Returns `false` if the
/// process should exit cleanly (e.g. `--help` or `--version`).
fn apply_cli_args(cfg: &mut Config, debug_input: &mut bool) -> bool {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!(
                    "PawsOnScreen v{}\n\
                     Tiny native desktop pets in pure Rust by {}.\n\n\
                     Options:\n\
                       --cats <0-12>        Override cat count for this session\n\
                       --dogs <0-12>        Override dog count for this session\n\
                       --scale <1-3>        Override pixel-art scale\n\
                       --ui-scale <0-4>     Linux HiDPI multiplier (0 = auto)\n\
                       --speed <50-200>     Override speed percent (100 = normal)\n\
                       --hidden             Start hidden in the tray\n\
                       --debug-input        Log backend/input diagnostics on clicks\n\
                       --reset-config       Reset saved config to defaults\n\
                       -v, --version        Print version and exit\n\
                       -h, --help           Show this help and exit",
                    env!("CARGO_PKG_VERSION"),
                    paws_on_screen::DEV_NAME,
                );
                return false;
            }
            "--debug-input" => *debug_input = true,
            "-v" | "--version" => {
                println!("paws-on-screen {}", env!("CARGO_PKG_VERSION"));
                return false;
            }
            "--reset-config" => {
                *cfg = Config::default();
                config::save_config(cfg);
            }
            "--hidden" => cfg.visible = false,
            "--cats" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u8>().ok()) {
                    cfg.cats = v.min(config::MAX_PETS_PER_SPECIES);
                }
            }
            "--dogs" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u8>().ok()) {
                    cfg.dogs = v.min(config::MAX_PETS_PER_SPECIES);
                }
            }
            "--scale" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u8>().ok()) {
                    cfg.scale = v.clamp(config::MIN_SCALE, config::MAX_SCALE);
                }
            }
            "--speed" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u16>().ok()) {
                    cfg.speed_percent = v.clamp(50, 200);
                }
            }
            "--ui-scale" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u8>().ok()) {
                    cfg.ui_scale = v.min(config::MAX_UI_SCALE);
                }
            }
            _ => {}
        }
    }
    true
}

fn main() {
    let mut cfg = config::load_config();
    let mut debug_input = false;
    if !apply_cli_args(&mut cfg, &mut debug_input) {
        return;
    }

    let Some(guard) = SingleInstanceGuard::acquire() else {
        eprintln!("PawsOnScreen: another instance is already running.");
        return;
    };

    let event_loop = match EventLoop::<UserEvent>::with_user_event().build() {
        Ok(event_loop) => event_loop,
        Err(err) => {
            eprintln!("PawsOnScreen: failed to start the event loop: {err}");
            return;
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();

    let mut app = App {
        config: cfg,
        debug_input,
        running: None,
        tray: None,
        proxy,
        _guard: Some(guard),
    };

    if let Err(err) = event_loop.run_app(&mut app) {
        eprintln!("PawsOnScreen: event loop error: {err}");
    }
}
