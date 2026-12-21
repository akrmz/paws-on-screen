//! Floating pixel-art Quick Menu & hover mood tooltip, rendered straight onto
//! the software canvas so they work identically on Windows, Linux and macOS
//! with zero extra windows, font dependencies or runtime overhead.

use crate::config::{Config, MAX_PETS_PER_SPECIES};
use crate::math::{Rect, Vec2};
use crate::render::canvas::Canvas;
use crate::render::font;
use crate::tray::TrayAction;

// Warm obsidian + amber/coral palette matching the tabby mascot.
const BG_RGB: u32 = 0x1E1B26;
const BG_ALPHA: u8 = 232;
const BORDER_RGB: u32 = 0x4E445E;
const HIGHLIGHT_RGB: u32 = 0x352E44;
const ACCENT_RGB: u32 = 0xE8933A;
const ACCENT_SOFT_RGB: u32 = 0x5B3F28;
const TEXT_RGB: u32 = 0xFFF3E4;
const MUTED_RGB: u32 = 0xA89CB8;
const DANGER_RGB: u32 = 0xE0566A;
const DANGER_BG_RGB: u32 = 0x4A222D;
const SHADOW_RGB: u32 = 0x121018;

const PANEL_W: i32 = 216;
const PANEL_H: i32 = 349;
const PAD: i32 = 10;

/// Active tab inside the floating pixel-art Quick Menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuTab {
    #[default]
    Pets,
    About,
}

/// Interactive action emitted when a quick-menu control is clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuClick {
    Action(TrayAction),
    SwitchTab(MenuTab),
    Close,
    None,
}

#[derive(Clone, Copy)]
struct ButtonDef {
    rect: Rect,
    action: MenuClick,
    label: &'static str,
    active: bool,
    danger: bool,
}

/// State of the in-app floating quick menu. When `open` is `false` it draws
/// zero pixels and adds zero overhead.
#[derive(Clone, Debug, Default)]
pub struct QuickMenu {
    pub open: bool,
    pub tab: MenuTab,
    pub rect: Rect,
    pub hover: Option<Vec2>,
    buttons: Vec<(Rect, MenuClick)>,
}

impl QuickMenu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_at(&mut self, anchor: Vec2, screen_w: i32, screen_h: i32, floor_y: i32) {
        self.open_tab_at(MenuTab::Pets, anchor, screen_w, screen_h, floor_y);
    }

    pub fn open_tab_at(
        &mut self,
        tab: MenuTab,
        anchor: Vec2,
        screen_w: i32,
        screen_h: i32,
        floor_y: i32,
    ) {
        let margin = 12;
        let max_x = (screen_w - PANEL_W - margin).max(margin);
        let max_y = (floor_y - PANEL_H - margin)
            .min(screen_h - PANEL_H - margin)
            .max(margin);
        let x = (anchor.x.round() as i32 - PANEL_W / 2).clamp(margin, max_x);
        let y = (anchor.y.round() as i32 - PANEL_H - 12).clamp(margin, max_y);
        self.rect = Rect::new(x, y, PANEL_W, PANEL_H);
        self.tab = tab;
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.buttons.clear();
        self.hover = None;
    }

    pub fn contains(&self, pos: Vec2) -> bool {
        self.open && self.rect.contains(pos)
    }

    pub fn update_hover(&mut self, pos: Vec2) {
        if self.open {
            self.hover = Some(pos);
        }
    }

    pub fn handle_click(&mut self, pos: Vec2) -> MenuClick {
        if !self.open {
            return MenuClick::None;
        }
        if !self.rect.contains(pos) {
            self.close();
            return MenuClick::Close;
        }
        for &(r, action) in &self.buttons {
            if r.contains(pos) {
                if let MenuClick::SwitchTab(next) = action {
                    self.tab = next;
                    return action;
                }
                if matches!(
                    action,
                    MenuClick::Close
                        | MenuClick::Action(TrayAction::Quit)
                        | MenuClick::Action(TrayAction::ToggleVisible)
                ) {
                    self.close();
                }
                return action;
            }
        }
        MenuClick::None
    }

    /// Draw the panel onto `canvas` and return its dirty bounding box.
    pub fn draw(&mut self, canvas: &mut Canvas, config: &Config, laser_on: bool) -> Option<Rect> {
        if !self.open {
            return None;
        }
        // Re-clamp in case the display resized while open.
        let margin = 8;
        let max_x = (canvas.width - PANEL_W - margin).max(margin);
        let max_y = (canvas.height - PANEL_H - margin).max(margin);
        self.rect.x = self.rect.x.clamp(margin, max_x);
        self.rect.y = self.rect.y.clamp(margin, max_y);
        let r = self.rect;
        let hover = self.hover;

        // Soft drop shadow (solid translucent in Alpha mode, offset in ColorKey).
        let shadow = Rect::new(r.x + 3, r.y + 4, r.w, r.h);
        canvas.fill_rect_alpha(shadow, SHADOW_RGB, 110);

        // Card body + subtle crisp border + amber top accent strip.
        canvas.fill_rect_alpha(r, BG_RGB, BG_ALPHA);
        canvas.stroke_rect(r, canvas.encode(BORDER_RGB));
        canvas.fill_rect(
            Rect::new(r.x + 1, r.y + 1, r.w - 2, 2),
            canvas.encode(ACCENT_RGB),
        );

        // Header
        font::draw_text(
            canvas,
            "PawsOnScreen",
            r.x + PAD,
            r.y + 9,
            1,
            canvas.encode(TEXT_RGB),
        );
        let close_rect = Rect::new(r.right() - 24, r.y + 6, 18, 16);
        let close_hovered = hover.is_some_and(|p| close_rect.contains(p));
        if close_hovered {
            canvas.fill_rect(close_rect, canvas.encode(DANGER_BG_RGB));
        }
        font::draw_text(
            canvas,
            "x",
            close_rect.x + 6,
            close_rect.y + 4,
            1,
            canvas.encode(if close_hovered { DANGER_RGB } else { MUTED_RGB }),
        );

        let mut defs: Vec<ButtonDef> = Vec::with_capacity(22);
        defs.push(ButtonDef {
            rect: close_rect,
            action: MenuClick::Close,
            label: "",
            active: false,
            danger: true,
        });

        let divider_y = r.y + 25;
        canvas.fill_rect(
            Rect::new(r.x + PAD, divider_y, r.w - PAD * 2, 1),
            canvas.encode(BORDER_RGB),
        );

        // Segmented tab bar: Pets | About
        let tab_y = r.y + 30;
        let tab_w = (r.w - PAD * 2 - 4) / 2;
        defs.push(ButtonDef {
            rect: Rect::new(r.x + PAD, tab_y, tab_w, 18),
            action: MenuClick::SwitchTab(MenuTab::Pets),
            label: "Pets",
            active: self.tab == MenuTab::Pets,
            danger: false,
        });
        defs.push(ButtonDef {
            rect: Rect::new(r.x + PAD + tab_w + 4, tab_y, tab_w, 18),
            action: MenuClick::SwitchTab(MenuTab::About),
            label: "About",
            active: self.tab == MenuTab::About,
            danger: false,
        });
        canvas.fill_rect(
            Rect::new(r.x + PAD, tab_y + 22, r.w - PAD * 2, 1),
            canvas.encode(BORDER_RGB),
        );

        let bw = (r.w - PAD * 2 - 6) / 2;
        let full_w = r.w - PAD * 2;

        match self.tab {
            MenuTab::Pets => {
                // --- Row 1: Cats stepper ---
                let mut y = r.y + 59;
                font::draw_text(
                    canvas,
                    "Cats",
                    r.x + PAD,
                    y + 5,
                    1,
                    canvas.encode(MUTED_RGB),
                );
                let cats_val = config.cats.to_string();
                let minus_c = Rect::new(r.right() - PAD - 66, y, 20, 18);
                let plus_c = Rect::new(r.right() - PAD - 20, y, 20, 18);
                draw_stepper_value(canvas, &cats_val, minus_c.right(), plus_c.x, y + 5);
                defs.push(ButtonDef {
                    rect: minus_c,
                    action: MenuClick::Action(TrayAction::SetCats(config.cats.saturating_sub(1))),
                    label: "-",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: plus_c,
                    action: MenuClick::Action(TrayAction::SetCats(
                        config.cats.saturating_add(1).min(MAX_PETS_PER_SPECIES),
                    )),
                    label: "+",
                    active: false,
                    danger: false,
                });

                // --- Row 2: Dogs stepper ---
                y += 23;
                font::draw_text(
                    canvas,
                    "Dogs",
                    r.x + PAD,
                    y + 5,
                    1,
                    canvas.encode(MUTED_RGB),
                );
                let dogs_val = config.dogs.to_string();
                let minus_d = Rect::new(r.right() - PAD - 66, y, 20, 18);
                let plus_d = Rect::new(r.right() - PAD - 20, y, 20, 18);
                draw_stepper_value(canvas, &dogs_val, minus_d.right(), plus_d.x, y + 5);
                defs.push(ButtonDef {
                    rect: minus_d,
                    action: MenuClick::Action(TrayAction::SetDogs(config.dogs.saturating_sub(1))),
                    label: "-",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: plus_d,
                    action: MenuClick::Action(TrayAction::SetDogs(
                        config.dogs.saturating_add(1).min(MAX_PETS_PER_SPECIES),
                    )),
                    label: "+",
                    active: false,
                    danger: false,
                });

                // --- Row 3: Pet Size segmented pills ---
                y += 26;
                font::draw_text(
                    canvas,
                    "Size",
                    r.x + PAD,
                    y + 5,
                    1,
                    canvas.encode(MUTED_RGB),
                );
                let pill_w = 30;
                let pill_gap = 4;
                let pills_x = r.right() - PAD - (pill_w * 3 + pill_gap * 2);
                for (i, (scale, lbl)) in [(1u8, "1x"), (2u8, "2x"), (3u8, "3x")].iter().enumerate()
                {
                    defs.push(ButtonDef {
                        rect: Rect::new(pills_x + i as i32 * (pill_w + pill_gap), y, pill_w, 18),
                        action: MenuClick::Action(TrayAction::SetScale(*scale)),
                        label: lbl,
                        active: config.scale == *scale,
                        danger: false,
                    });
                }

                // --- Divider ---
                y += 25;
                canvas.fill_rect(
                    Rect::new(r.x + PAD, y, full_w, 1),
                    canvas.encode(BORDER_RGB),
                );

                // --- Row 4: Toys & Actions 2x2 grid ---
                y += 8;
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, y, bw, 20),
                    action: MenuClick::Action(TrayAction::ToggleLaser),
                    label: if laser_on { "Laser ON" } else { "Laser" },
                    active: laser_on,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD + bw + 6, y, bw, 20),
                    action: MenuClick::Action(TrayAction::DropTreats),
                    label: "Treats",
                    active: false,
                    danger: false,
                });

                y += 25;
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, y, bw, 20),
                    action: MenuClick::Action(TrayAction::TossYarn),
                    label: "Yarn",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD + bw + 6, y, bw, 20),
                    action: MenuClick::Action(TrayAction::TossTennis),
                    label: "Tennis",
                    active: false,
                    danger: false,
                });

                y += 25;
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, y, bw, 20),
                    action: MenuClick::Action(TrayAction::CallPets),
                    label: "Call Pets",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD + bw + 6, y, bw, 20),
                    action: MenuClick::Action(TrayAction::ToggleFocusMode),
                    label: if config.focus_mode {
                        "Nap ON"
                    } else {
                        "Focus Nap"
                    },
                    active: config.focus_mode,
                    danger: false,
                });

                // --- Row 5: Party & Speed ---
                y += 25;
                let speed_label = match config.speed_percent {
                    0..=74 => "0.5x Calm",
                    75..=124 => "1.0x Norm",
                    125..=174 => "1.5x Fast",
                    _ => "2.0x Wild",
                };
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, y, bw, 20),
                    action: MenuClick::Action(TrayAction::PartyMode),
                    label: "Party!",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD + bw + 6, y, bw, 20),
                    action: MenuClick::Action(TrayAction::CycleSpeed),
                    label: speed_label,
                    active: config.speed_percent != 100,
                    danger: false,
                });

                // --- Row 6: Look at Me & Clear Toys ---
                y += 25;
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, y, bw, 20),
                    action: MenuClick::Action(TrayAction::LookAtMe),
                    label: "Look at Me!",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD + bw + 6, y, bw, 20),
                    action: MenuClick::Action(TrayAction::ClearToys),
                    label: "Clear Toys",
                    active: false,
                    danger: false,
                });

                // --- Row 7: Tricks (Spin & Nap Time) ---
                y += 25;
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, y, bw, 20),
                    action: MenuClick::Action(TrayAction::SpinPets),
                    label: "Spin!",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD + bw + 6, y, bw, 20),
                    action: MenuClick::Action(TrayAction::NapTime),
                    label: "Nap Time!",
                    active: false,
                    danger: false,
                });

                // --- Row 8: Toggles ---
                y += 25;
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, y, bw, 20),
                    action: MenuClick::Action(TrayAction::ToggleSpeech),
                    label: if config.show_speech_bubbles {
                        "Chat ON"
                    } else {
                        "Chat OFF"
                    },
                    active: config.show_speech_bubbles,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD + bw + 6, y, bw, 20),
                    action: MenuClick::Action(TrayAction::ToggleTooltips),
                    label: if config.show_mood_tooltips {
                        "Tags ON"
                    } else {
                        "Tags OFF"
                    },
                    active: config.show_mood_tooltips,
                    danger: false,
                });

                // --- Bottom row: Hide + Quit ---
                y += 28;
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, y, bw, 20),
                    action: MenuClick::Action(TrayAction::ToggleVisible),
                    label: "Hide",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD + bw + 6, y, bw, 20),
                    action: MenuClick::Action(TrayAction::Quit),
                    label: "Quit",
                    active: false,
                    danger: true,
                });
            }
            MenuTab::About => {
                // Cute 32x32 mascot icon centered above title & credits.
                let icon_size = crate::APP_ICON_SIZE as i32;
                let icon_x = r.x + (r.w - icon_size) / 2;
                let icon_y = r.y + 62;
                blit_rgba_over_panel(
                    canvas,
                    icon_x,
                    icon_y,
                    crate::APP_ICON_RGBA,
                    crate::APP_ICON_SIZE,
                    crate::APP_ICON_SIZE,
                );

                draw_centered(canvas, "PawsOnScreen", r.x, r.w, r.y + 100, TEXT_RGB);
                draw_centered(
                    canvas,
                    concat!("v", env!("CARGO_PKG_VERSION")),
                    r.x,
                    r.w,
                    r.y + 112,
                    MUTED_RGB,
                );

                canvas.fill_rect(
                    Rect::new(r.x + PAD, r.y + 126, full_w, 1),
                    canvas.encode(BORDER_RGB),
                );

                draw_centered(canvas, "Created by akram", r.x, r.w, r.y + 136, TEXT_RGB);

                // Featured developer credit link button.
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, r.y + 150, full_w, 24),
                    action: MenuClick::Action(TrayAction::OpenDevSite),
                    label: "akrm.eu.org",
                    active: true,
                    danger: false,
                });
                // GitHub repository & issue tracker buttons.
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, r.y + 182, full_w, 22),
                    action: MenuClick::Action(TrayAction::OpenRepo),
                    label: "GitHub Repo",
                    active: false,
                    danger: false,
                });
                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, r.y + 210, full_w, 22),
                    action: MenuClick::Action(TrayAction::OpenIssues),
                    label: "Report Issue",
                    active: false,
                    danger: false,
                });

                canvas.fill_rect(
                    Rect::new(r.x + PAD, r.y + 242, full_w, 1),
                    canvas.encode(BORDER_RGB),
                );
                draw_centered(
                    canvas,
                    "MIT License \u{00B7} Pure Rust",
                    r.x,
                    r.w,
                    r.y + 252,
                    MUTED_RGB,
                );
                let stats_line = format!(
                    "Throws: {} \u{00B7} Pats: {}",
                    config.total_throws, config.total_pats
                );
                draw_centered(canvas, &stats_line, r.x, r.w, r.y + 272, ACCENT_RGB);

                defs.push(ButtonDef {
                    rect: Rect::new(r.x + PAD, r.y + 319, full_w, 20),
                    action: MenuClick::SwitchTab(MenuTab::Pets),
                    label: "Back to Pets",
                    active: false,
                    danger: false,
                });
            }
        }

        self.buttons.clear();
        for def in &defs {
            self.buttons.push((def.rect, def.action));
            if def.label.is_empty() {
                continue;
            }
            let hovered = hover.is_some_and(|p| def.rect.contains(p));
            let (bg, border, fg) = if def.danger {
                if hovered {
                    (DANGER_RGB, DANGER_RGB, TEXT_RGB)
                } else {
                    (DANGER_BG_RGB, 0x7E3846, 0xFFD0D8)
                }
            } else if def.active {
                if hovered {
                    (ACCENT_RGB, 0xFFD28A, 0x1E1B26)
                } else {
                    (ACCENT_SOFT_RGB, ACCENT_RGB, 0xFFE3B8)
                }
            } else if hovered {
                (HIGHLIGHT_RGB, ACCENT_RGB, TEXT_RGB)
            } else {
                (0x282334, BORDER_RGB, TEXT_RGB)
            };
            canvas.fill_rect(def.rect, canvas.encode(bg));
            canvas.stroke_rect(def.rect, canvas.encode(border));
            let tw = font::text_width(def.label, 1);
            let tx = def.rect.x + (def.rect.w - tw) / 2;
            let ty = def.rect.y + (def.rect.h - font::GLYPH_H) / 2;
            font::draw_text(canvas, def.label, tx, ty, 1, canvas.encode(fg));
        }

        Some(r.union(&shadow))
    }
}

fn draw_centered(canvas: &mut Canvas, text: &str, left: i32, width: i32, y: i32, rgb: u32) {
    let tw = font::text_width(text, 1);
    font::draw_text(
        canvas,
        text,
        left + (width - tw) / 2,
        y,
        1,
        canvas.encode(rgb),
    );
}

/// Alpha-blend a small RGBA image directly over the opaque Quick Menu background.
fn blit_rgba_over_panel(canvas: &mut Canvas, x: i32, y: i32, rgba: &[u8], w: u32, h: u32) {
    let br = (BG_RGB >> 16) & 0xFF;
    let bg = (BG_RGB >> 8) & 0xFF;
    let bb = BG_RGB & 0xFF;
    for row in 0..h {
        for col in 0..w {
            let idx = ((row * w + col) * 4) as usize;
            let Some(&a) = rgba.get(idx + 3) else {
                continue;
            };
            if a == 0 {
                continue;
            }
            let sa = a as u32;
            let inv = 255 - sa;
            let r = (rgba[idx] as u32 * sa + br * inv + 127) / 255;
            let g = (rgba[idx + 1] as u32 * sa + bg * inv + 127) / 255;
            let b = (rgba[idx + 2] as u32 * sa + bb * inv + 127) / 255;
            let rgb = (r << 16) | (g << 8) | b;
            canvas.put_pixel(x + col as i32, y + row as i32, canvas.encode(rgb));
        }
    }
}

fn draw_stepper_value(canvas: &mut Canvas, text: &str, left: i32, right: i32, y: i32) {
    let tw = font::text_width(text, 1);
    let tx = left + (right - left - tw) / 2;
    font::draw_text(canvas, text, tx, y, 1, canvas.encode(TEXT_RGB));
}

/// Draw a compact floating tooltip pill (e.g. `"Orange Tabby · Happy"`) centered
/// above `anchor_x, top_y`, returning its dirty rectangle.
pub fn draw_tooltip(canvas: &mut Canvas, text: &str, anchor_x: i32, top_y: i32) -> Rect {
    let pad_x = 6;
    let pad_y = 4;
    let tw = font::text_width(text, 1);
    let w = tw + pad_x * 2;
    let h = font::GLYPH_H + pad_y * 2;
    let x = (anchor_x - w / 2).clamp(4, (canvas.width - w - 4).max(4));
    let y = (top_y - h - 4).clamp(4, (canvas.height - h - 4).max(4));
    let r = Rect::new(x, y, w, h);
    let shadow = Rect::new(r.x + 1, r.y + 2, r.w, r.h);
    canvas.fill_rect_alpha(shadow, SHADOW_RGB, 90);
    canvas.fill_rect_alpha(r, BG_RGB, 224);
    canvas.stroke_rect(r, canvas.encode(BORDER_RGB));
    font::draw_text(
        canvas,
        text,
        r.x + pad_x,
        r.y + pad_y,
        1,
        canvas.encode(TEXT_RGB),
    );
    r.union(&shadow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PixelMode;

    #[test]
    fn quick_menu_opens_renders_and_handles_clicks() {
        let mut menu = QuickMenu::new();
        let cfg = Config::default();
        menu.open_at(Vec2::new(400.0, 400.0), 800, 600, 560);
        assert!(menu.open);
        let mut pixels = vec![0u32; 800 * 600];
        let mut canvas = Canvas::with_mode(&mut pixels, 800, 600, PixelMode::Alpha);
        let rect = menu.draw(&mut canvas, &cfg, false).expect("menu rect");
        assert!(rect.w >= PANEL_W && rect.h >= PANEL_H);

        // Clicking outside closes the menu.
        assert_eq!(menu.handle_click(Vec2::new(10.0, 10.0)), MenuClick::Close);
        assert!(!menu.open);
    }

    #[test]
    fn about_tab_switches_renders_and_emits_project_links() {
        let mut menu = QuickMenu::new();
        let cfg = Config::default();
        menu.open_at(Vec2::new(400.0, 400.0), 800, 600, 560);
        let mut pixels = vec![0u32; 800 * 600];
        let mut canvas = Canvas::with_mode(&mut pixels, 800, 600, PixelMode::Alpha);
        menu.draw(&mut canvas, &cfg, false).expect("pets tab rect");

        // Switch to the About tab by clicking its tab button.
        let about_btn = menu
            .buttons
            .iter()
            .find(|(_, act)| *act == MenuClick::SwitchTab(MenuTab::About))
            .map(|(r, _)| *r)
            .expect("About tab button");
        let click = menu.handle_click(Vec2::new(
            (about_btn.x + about_btn.w / 2) as f32,
            (about_btn.y + about_btn.h / 2) as f32,
        ));
        assert_eq!(click, MenuClick::SwitchTab(MenuTab::About));
        assert_eq!(menu.tab, MenuTab::About);

        // Render About tab and verify akrm.eu.org, repo, issues, and Back buttons.
        menu.draw(&mut canvas, &cfg, false).expect("about tab rect");
        for expected in [
            MenuClick::Action(TrayAction::OpenDevSite),
            MenuClick::Action(TrayAction::OpenRepo),
            MenuClick::Action(TrayAction::OpenIssues),
            MenuClick::SwitchTab(MenuTab::Pets),
        ] {
            assert!(
                menu.buttons.iter().any(|(_, act)| *act == expected),
                "missing button for {expected:?}"
            );
        }

        // Allowlist rejects untrusted URLs without spawning a process.
        assert!(!crate::open_known_url("https://example.com/evil"));
    }

    #[test]
    fn tooltip_stays_inside_canvas() {
        let mut pixels = vec![0u32; 200 * 100];
        let mut canvas = Canvas::with_mode(&mut pixels, 200, 100, PixelMode::Alpha);
        let r = draw_tooltip(&mut canvas, "Husky · Happy", 2, 2);
        assert!(r.x >= 0 && r.y >= 0 && r.right() <= 200 && r.bottom() <= 100);
    }
}
