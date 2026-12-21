//! PawsOnScreen entry point.
//!
//! Wires the OS-agnostic simulation/renderer to the native overlay:
//! * a borderless, always-on-top, transparent window covering the primary
//!   monitor that never steals focus (Windows layered window, X11 ARGB/XShape
//!   window, or macOS non-opaque layer-backed window);
//! * a fixed-timestep simulation (60 Hz) rendered at 30 FPS, dropping to
//!   10 FPS when everyone is asleep and 0 FPS while hidden or when a
//!   fullscreen app is in the foreground;
//! * click-through toggling: the window only captures the pointer while the
//!   cursor hovers a pet/toy or a drag is in progress;
//! * system tray menu, global hotkeys and persistent config.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId, WindowLevel};

#[cfg(not(windows))]
use winit::event::ElementState;
#[cfg(not(windows))]
use winit::keyboard::{Key, NamedKey};

use paws_on_screen::config::{self, Config};
use paws_on_screen::math::{Rect, Vec2};
use paws_on_screen::platform::{overlay_for, Overlay, ScreenMetrics, SingleInstanceGuard};
use paws_on_screen::present::Presenter;
use paws_on_screen::render::{merge_damage, Renderer};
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

/// Events delivered to the winit loop from the tray/hotkey layer.
#[derive(Debug)]
enum UserEvent {
    Tray(TrayEvent),
}

/// A running overlay: window + native handle + simulation + renderer.
struct Running {
    /// Kept alive for the lifetime of the overlay.
    _window: Arc<Window>,
    overlay: Overlay,
    presenter: Presenter,
    renderer: Renderer,
    world: World,
    accumulator: f32,
    last_tick: Instant,
    next_frame: Instant,
    last_perch_poll: Instant,
    last_metrics_poll: Instant,
    last_hour_poll: Instant,
    /// Whether the overlay window is currently shown.
    applied_visible: bool,
    /// True while a fullscreen foreground window has paused and hidden the pets.
    fullscreen_pause: bool,
    /// Mirrors `WS_EX_TRANSPARENT`; `true` means empty pixels pass clicks through.
    click_through: bool,
    /// Dirty rects of the frame currently on screen (needed to erase them next time).
    last_dirty: Vec<Rect>,
    /// Reusable scratch list for the merged damage region of a frame.
    damage_scratch: Vec<Rect>,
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

    /// Reconcile the native window visibility with the user's preference and
    /// the fullscreen pause state. Entering the hidden state pauses everything
    /// (0 FPS); leaving it resets the clock so the first frame is immediate.
    fn update_visibility(&mut self, config_visible: bool) {
        let effective = config_visible && !self.fullscreen_pause;
        if effective == self.applied_visible {
            return;
        }
        if effective {
            self.world.reset_cursor();
            self.overlay.ensure_topmost();
            self.overlay.set_visible(true);
            // Repaint the whole surface the first time it becomes visible again.
            self.last_dirty.clear();
            self.last_dirty.push(self.full_screen_rect());
            self.last_tick = Instant::now();
            self.accumulator = 0.0;
            self.next_frame = self.last_tick;
        } else {
            self.world.cancel_drag();
            self.world.reset_cursor();
            self.renderer.clear_particles();
            self.set_click_through(true);
            self.overlay.set_visible(false);
        }
        self.applied_visible = effective;
    }

    /// Adopt new screen metrics after a resolution, DPI or taskbar change.
    fn apply_metrics(&mut self, metrics: ScreenMetrics) {
        let w = metrics.width.max(1) as u32;
        let h = metrics.height.max(1) as u32;
        let same_world = (self.world.width - metrics.width as f32).abs() < 0.5
            && (self.world.height - metrics.height as f32).abs() < 0.5
            && (self.world.floor_y - metrics.floor_y as f32).abs() < 0.5;
        if self.renderer.width() == w && self.renderer.height() == h && same_world {
            return;
        }
        self.renderer.resize(w, h);
        self.world
            .resize(metrics.width as f32, metrics.height as f32, metrics.floor_y as f32);
        self.last_dirty.clear();
        self.last_dirty.push(self.full_screen_rect());
        self.world.set_perches(Vec::new());
        self.last_perch_poll = Instant::now()
            .checked_sub(PERCH_POLL)
            .unwrap_or_else(Instant::now);
        self.next_frame = Instant::now();
    }

    /// Re-enumerate top-level windows and hand their title bars to the simulation.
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

    /// Hand the changed regions to the platform presenter.
    ///
    /// Only the small boxes around moving sprites (merged where they touch)
    /// are blitted, so an overlay covering the whole desktop stays cheap
    /// even with several pets roaming independently. A resize forces one
    /// full-frame present.
    fn present(&mut self, damage: &[Rect]) {
        let w = self.renderer.width();
        let h = self.renderer.height();
        if w == 0 || h == 0 {
            return;
        }
        self.presenter
            .present(self.renderer.frame(), w, h, damage);
    }
}

struct App {
    config: Config,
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
            let laser_on = self
                .running
                .as_ref()
                .is_some_and(|run| run.world.laser_on);
            tray.sync(&self.config, laser_on);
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
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    if self.config.visible {
                        // Do not pop up over a fullscreen game: stay paused until it ends.
                        run.fullscreen_pause = run.overlay.foreground_is_fullscreen();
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
            TrayAction::SetCats(count) => {
                let count = count.min(config::MAX_PETS_PER_SPECIES);
                self.config.cats = count;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.world.sync_population(self.config.cats, self.config.dogs);
                    run.next_frame = Instant::now();
                }
            }
            TrayAction::SetDogs(count) => {
                let count = count.min(config::MAX_PETS_PER_SPECIES);
                self.config.dogs = count;
                self.save_config();
                if let Some(run) = self.running.as_mut() {
                    run.world.sync_population(self.config.cats, self.config.dogs);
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
            TrayAction::TossYarn | TrayAction::TossTennis | TrayAction::TossBall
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

    /// Drive one event-loop iteration: pace frames, step the simulation, render.
    fn tick(&mut self, event_loop: &ActiveEventLoop) {
        let Some(run) = self.running.as_mut() else {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        };
        let now = Instant::now();

        // Hidden or paused: no simulation, no rendering (0 FPS). Only a
        // fullscreen pause needs a slow timer to notice when it ends.
        if !run.applied_visible {
            run.last_tick = now;
            if run.fullscreen_pause && self.config.visible {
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

        if now < run.next_frame {
            event_loop.set_control_flow(ControlFlow::WaitUntil(run.next_frame));
            return;
        }

        // Fullscreen foreground app: hide and pause until it goes away.
        if run.overlay.foreground_is_fullscreen() {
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
            run.world.evening = !(5..18).contains(&hour);
        }

        // ---- fixed-timestep simulation -----------------------------------
        let dt = (now - run.last_tick).as_secs_f32().clamp(0.0, MAX_FRAME_DT);
        run.last_tick = now;

        let sample = run.overlay.cursor();
        let input = CursorInput {
            pos: Vec2::new(sample.local_x as f32, sample.local_y as f32),
            left_down: sample.left_down,
            inside: sample.inside,
        };
        run.accumulator += dt;
        let mut steps = 0u32;
        while run.accumulator >= FIXED_DT && steps < MAX_STEPS_PER_FRAME {
            run.world.update(FIXED_DT, input);
            run.accumulator -= FIXED_DT;
            steps += 1;
        }
        if steps == MAX_STEPS_PER_FRAME {
            // Drop leftover time rather than spiral after a long stall.
            run.accumulator = 0.0;
        }

        // Capture the pointer only over a pet/toy or during a drag; empty
        // pixels always stay click-through.
        let want_capture = run.world.wants_pointer_capture(input.pos);
        run.set_click_through(!want_capture);

        // ---- render + present --------------------------------------------
        run.renderer.render_world(&mut run.world, dt);
        // Blit the boxes drawn last frame (to erase them) plus the ones drawn now.
        let mut damage = std::mem::take(&mut run.damage_scratch);
        damage.clear();
        damage.extend_from_slice(&run.last_dirty);
        damage.extend_from_slice(run.renderer.dirty_rects());
        merge_damage(&mut damage);
        run.present(&damage);
        run.last_dirty.clear();
        run.last_dirty.extend_from_slice(run.renderer.dirty_rects());
        run.damage_scratch = damage;

        // ---- next frame --------------------------------------------------
        let interval = if run.world.is_quiet() {
            FRAME_QUIET
        } else {
            FRAME_ACTIVE
        };
        run.next_frame = now + interval;
        event_loop.set_control_flow(ControlFlow::WaitUntil(run.next_frame));
    }

    fn init_running(&mut self, event_loop: &ActiveEventLoop) {
        let monitor_size = event_loop
            .primary_monitor()
            .map(|m| m.size())
            .unwrap_or(PhysicalSize::new(1280, 720));

        let attrs = Window::default_attributes()
            .with_title("PawsOnScreen")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_visible(true)
            .with_active(false)
            .with_inner_size(monitor_size)
            .with_position(PhysicalPosition::new(0i32, 0i32));
        #[cfg(windows)]
        let attrs = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs.with_skip_taskbar(true)
        };
        #[cfg(target_os = "linux")]
        let attrs = {
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            // A Utility window: no taskbar entry, no focus stealing, no
            // decorations; always-on-top comes from WindowLevel::AlwaysOnTop.
            attrs
                .with_name("paws-on-screen", "paws-on-screen")
                .with_x11_window_type(vec![WindowType::Utility])
        };
        #[cfg(target_os = "macos")]
        let attrs = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attrs
                .with_has_shadow(false)
                .with_accepts_first_mouse(false)
                .with_movable_by_window_background(false)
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
                eprintln!("PawsOnScreen: could not initialise the desktop overlay: {err}");
                event_loop.exit();
                return;
            }
        };
        let metrics = overlay.metrics();

        let presenter = match Presenter::new(window.clone()) {
            Ok(presenter) => presenter,
            Err(err) => {
                eprintln!("PawsOnScreen: could not create the drawing surface: {err}");
                event_loop.exit();
                return;
            }
        };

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
        world.sync_population(self.config.cats, self.config.dogs);

        let renderer = Renderer::new(metrics.width.max(1) as u32, metrics.height.max(1) as u32);

        let want_visible = self.config.visible;
        let fullscreen_pause = want_visible && overlay.foreground_is_fullscreen();
        if !want_visible || fullscreen_pause {
            overlay.set_visible(false);
        }

        // The tray must be created on this thread once the event loop is running.
        if self.tray.is_none() {
            let proxy = Arc::new(Mutex::new(self.proxy.clone()));
            let notify = move |event: TrayEvent| {
                if let Ok(proxy) = proxy.lock() {
                    let _ = proxy.send_event(UserEvent::Tray(event));
                }
            };
            self.tray = Tray::new(&self.config, notify);
        }

        let now = Instant::now();
        self.running = Some(Running {
            _window: window,
            overlay,
            presenter,
            renderer,
            world,
            accumulator: 0.0,
            last_tick: now,
            next_frame: now,
            last_perch_poll: now.checked_sub(PERCH_POLL).unwrap_or(now),
            last_metrics_poll: now,
            last_hour_poll: now,
            applied_visible: want_visible && !fullscreen_pause,
            fullscreen_pause,
            click_through: true,
            last_dirty: vec![Rect::new(
                0,
                0,
                metrics.width.max(1),
                metrics.height.max(1),
            )],
            damage_scratch: Vec::new(),
        });
        self.sync_tray();
    }
}

/// Where a tossed toy or treat should appear: at the cursor when it is over the
/// primary monitor, otherwise near the middle of the floor.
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

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_none() {
            self.init_running(event_loop);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Tray(TrayEvent::Menu(action)) | UserEvent::Tray(TrayEvent::Hotkey(action)) => {
                self.handle_action(event_loop, action);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.shutdown(event_loop),
            #[cfg(not(windows))]
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && matches!(event.logical_key, Key::Named(NamedKey::Escape)) =>
            {
                self.shutdown(event_loop)
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(run) = self.running.as_mut() {
                    // The overlay pins the window to the primary monitor; re-read its metrics.
                    let metrics = run.overlay.refresh_metrics();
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

fn main() {
    let Some(guard) = SingleInstanceGuard::acquire() else {
        eprintln!("PawsOnScreen: another instance is already running.");
        return;
    };

    #[cfg(target_os = "linux")]
    let event_loop = {
        use winit::platform::x11::EventLoopBuilderExtX11;
        let build = |force_x11: bool| {
            let mut builder = EventLoop::<UserEvent>::with_user_event();
            if force_x11 {
                builder.with_x11();
            }
            builder.build()
        };
        // Prefer X11 (also inside a Wayland session through XWayland): the X11
        // backend provides a 32-bit ARGB window, XShape click-through, EWMH
        // perches and X11 global hotkeys. Pure Wayland keeps the Wayland
        // backend, which draws through an opaque software surface instead.
        let force_x11 = std::env::var_os("DISPLAY").is_some();
        match build(force_x11) {
            Ok(event_loop) => Ok(event_loop),
            Err(err) if force_x11 => {
                eprintln!(
                    "PawsOnScreen: X11 backend unavailable ({err}); falling back to the default backend"
                );
                build(false)
            }
            Err(err) => Err(err),
        }
    };
    #[cfg(target_os = "macos")]
    let event_loop = {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        // Menu-bar accessory app: no Dock icon, no menu bar, and launching does
        // not steal activation from the app the user is working in.
        let mut builder = EventLoop::<UserEvent>::with_user_event();
        builder
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_default_menu(false)
            .with_activate_ignoring_other_apps(false);
        builder.build()
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let event_loop = EventLoop::<UserEvent>::with_user_event().build();
    let event_loop = match event_loop {
        Ok(event_loop) => event_loop,
        Err(err) => {
            eprintln!("PawsOnScreen: failed to start the event loop: {err}");
            return;
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();

    let mut app = App {
        config: config::load_config(),
        running: None,
        tray: None,
        proxy,
        _guard: Some(guard),
    };

    if let Err(err) = event_loop.run_app(&mut app) {
        eprintln!("PawsOnScreen: event loop error: {err}");
    }
}
