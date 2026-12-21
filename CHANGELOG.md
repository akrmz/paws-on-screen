# Changelog

All notable changes to PawsOnScreen are documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and
[Semantic Versioning](https://semver.org/).

## [0.5.0] - 2026-12-21

### Added
- **Funny new tricks & behaviors:**
  - **`Spin!`** (Quick Menu + tray): rapid dizzy spin burst with star sparkles and quips (`"Dizzy!"`, `"Wheeee!"`, `"Heli-tail!"`).
  - **`Nap Time!`** (Quick Menu + tray): synchronized cozy group flop (`"5 more min"`, `"Nighty!"`, `"Cozy flop."`).
  - **Combo Easter egg:** rapidly double-clicking/tapping the same pet triggers a **MEGA BOING** backflip spin + heart/sparkle shower!
  - **Ball stealing (`"YOINK!"` vs `"HEY!"`)** when pets race for the same tennis ball.
  - **Dramatic faceplant landings** after high drops (`"10/10 flop"`, `"Meant that"`).
  - **Mischievous window-perch swatting** (cats paw crumbs off title bars: `"Oops."`, `"Wasn't me."`).
  - **Sneaky edge peek quips** (`"Soon..."`, `"I see u."`) and **time-of-day moods** (morning `"Coffee?"`, late-night `"Bedtime?"` / `"Late code?"`).
- **Developer credit updated to `akram`** across the About tab, tray Credits menu, CLI `--help`, `README.md`, and `README.ar.md`.
- **Persisted lifetime stats** (`total_throws`, `total_pats`) saved cleanly in `config.toml` and displayed live in the **`About`** tab.
- **`--debug-input` CLI diagnostic flag** for troubleshooting WSLg/Wayland/X11/Windows/macOS clicks.
- **Cross-OS headless integration tests (`tests/integration.rs`)** + **1080p performance smoke benchmark (`tests/perf_smoke.rs`)** + CI CLI smoke checks & installer script syntax validation (`sh -n`, `shellcheck`, PowerShell parser).

### Performance & Platform Fixes
- **macOS `MacPresenter`:** persistent premultiplied ARGB shadow buffer updated only inside dirty rectangles (skips full Retina frame conversion on every frame and returns early when nothing is dirty).
- **macOS `Overlay`:** prefers `ns_window.screen()` for accurate mixed-DPI multi-monitor scaling.
- **Windows `Overlay`:** dropped redundant `SWP_FRAMECHANGED` from click-through toggles and gated drag start on fresh press edge (prevents accidentally snatching a pet while dragging a scrollbar from another app).
- **All OSes:** right-clicking a pet while `Pause Motion` is active now reopens the Quick Menu cleanly on Windows, macOS, and Linux.

## [0.4.2] - 2026-12-21

### Fixed
- **Laser pointer & Pause input deadlocks on Linux / Wayland / WSLg:**
  - Fixed input-region priority (`compute_linux_input_regions`): **Quick Menu open and active drags always win** over `laser_on` (previously clicking **Laser** inside the Quick Menu immediately wiped the menu's own input region, trapping the user!).
  - Kept full-screen input region during laser mode on **pure Wayland** so the red dot keeps following the cursor instead of freezing dead, and added an instant **right-click empty space to turn Laser OFF** escape hatch.
  - On **X11 / XWayland (WSLg)** during laser mode, kept per-entity pet/toy hit-boxes so right-clicking a pet still opens the Quick Menu while empty desktop stays click-through.
  - Fixed stuck mouse buttons when the pointer leaves the window or loses focus (`CursorLeft` / `Focused(false)`).
  - Fixed `Pause Motion` lockout on Linux so right-clicking a pet still reopens the Quick Menu at 0% idle CPU.
  - Forced immediate redraw & input-region sync right after Quick Menu actions (`ToggleLaser`, `TogglePause`, `ClearToys`, etc.).
- **Improved Laser behavior:** turning Laser OFF now resets *both* stalking and running laser-cats back to `Idle`; dogs keep chasing treats/balls and glance curiously at the red dot.

## [0.4.1] - 2026-12-21

### Fixed
- **Linux, Wayland & WSLg pet interaction:**
  - Switched X11/XWayland (`SK::INPUT`) and pure Wayland (`wl_surface::set_input_region`) to **per-entity input regions** covering pets, toys, and full-screen only during active drags/open Quick Menu/laser-off — the very first click now lands reliably on WSLg, GNOME, KDE, Sway, and Hyprland while empty desktop pixels stay 100% click-through.
  - Added a `winit` window-event pointer fallback (`CursorMoved` / `CursorLeft` / `MouseInput`) for pure Wayland and merged `winit` button presses with X11 `QueryPointer` so WSLg/XWayland never drops clicks.
  - Converted Wayland `set_input_region` rectangles from physical pixels to logical coordinates (`scale_factor`) so HiDPI displays (125% / 150% / 200%) align clicks accurately.
  - Fixed `X11` overlay `origin_x` / `origin_y` using `translate_to_root(window)` and `same_screen` checks (fixes click offsets on desktops with top panels, left docks, or multiple monitors).
  - Fixed first-click swallow in `World::update_cursor` (`prev_down = false` on the initial sample).
  - Pressing `Escape` on Linux/macOS now closes the Quick Menu or turns off the laser pointer instead of quitting the app.

### Added
- **Generic one-line installers** (`scripts/install.sh` for Linux/macOS, `scripts/install.ps1` for Windows with optional `$env:PAWS_PORTABLE=1`) with automatic `SHA256SUMS` verification, macOS Gatekeeper cleanup, and Linux `~/.local` `.desktop`/icon install.
- **Arabic README (`README.ar.md`)** and upgraded newbie-friendly English **`README.md`** with top language switcher.

### Performance
- Scanned only dirty regions in `X11Presenter::update_bounding_shape`, row-sliced `WaylandPresenter::present` and `X11Presenter::put_region`, cached Wayland/X11 input region signatures (zero protocol spam when idle), and removed per-tick `Vec` allocations in `World::cleanup` and `apply_input_shape`.

## [0.4.0] - 2026-12-21

### Added
- **Interactive ball & toy control:** left-click & drag any yarn ball, tennis ball, or treat (even snatch a ball right out of a dog's mouth!) to carry it around with an amber highlight ring, release to **fling** with cursor velocity, **right-click any toy** to pop/remove it, or use **`Clear Toys`**.
- **Comic speech bubbles & 60+ quips:** pets react in high-contrast cream-and-espresso pixel-art speech bubbles (`"Meow!"`, `"Mrrp?"`, `"Unhand me!"`, `"Cronch!"`, `"Woof!"`, `"Throw it!!"`, `"Tail wag!"`, `"PARTY!!"`, etc.) across 12 contexts, with cooldowns to avoid spam and a **`Chat ON/OFF`** toggle (`show_speech_bubbles` in `config.toml`).
- **`Look at Me!` command** (Quick Menu + tray): awake pets turn to face you, play-bow or sit attentively, flash a heart/exclaim, sparkle, and greet you directly (`"Looking!"` mood tag).
- **Ball physics & visual polish:** height-scaled ground contact shadows under loose balls, horizontal flip spin animation while rolling/flying, and playful **bonk reactions** (`"Boop!"`, `"Oof!"`, startle hop) when a fast ball hits a pet.
- **Livelier reactions & motion:** eager bouncing while watching a user-carried ball, talking bounce pop as speech appears, landing squash offset, and fast cursor swipes gently stirring napping pets awake with `"*yawn*"`.

## [0.3.1] - 2026-12-21

### Added
- **New custom app icon** across every platform: smiling orange tabby cat waving a cream paw with pink toe beans inside a rounded dusk-violet squircle, anti-aliased for clean edges on both light and dark taskbars/docks.
  - **Windows:** multi-resolution `paws-on-screen.ico` (16–256 px) embedded via zero-dependency `build.rs`/`rc.exe` (gracefully skips with a warning if `rc.exe` is unavailable) plus `SetupIconFile` in the Inno Setup installer.
  - **macOS:** `AppIcon.icns` generated in CI with `sips` + `iconutil` and wired via `CFBundleIconFile` in `Info.plist`.
  - **Linux:** `16×16`–`512×512` `hicolor` PNG icons installed by the `.deb` package and referenced via `Icon=paws-on-screen` in the `.desktop` entry.
  - **System tray:** crisp 32×32 raw RGBA icon (`packaging/icons/tray-32.rgba`) replacing the old 16×16 ASCII face.
  - **README:** displays `docs/icon.png` above the project title.
- **In-app `About` tab & tray submenu:** segmented **`Pets | About`** tab bar in the floating Quick Menu (reusing the embedded 32×32 icon) and a matching tray **`About`** submenu crediting **akrmz** with clickable links to **`akrm.eu.org`**, the GitHub repository, and the issue tracker.

### Security
- Hardened external link opening with `open_known_url`, enforcing a strict compile-time URL allowlist and launching browsers directly via argv with no shell (`rundll32.exe` / `open` / `xdg-open`).

## [0.3.0] - 2026-12-21

### Added
- **Adorable pet names** (e.g. *Mochi*, *Luna*, *Milo*, *Poppy*) shown in hover pills — toggleable in tray & config (`show_pet_names`).
- **Party Mode** (`party-mode` in tray & Quick Menu): wakes pets, triggers joyful zoomies with sparkles, and tosses a shower of balls.
- **Activity speed presets** (`0.5x` Calm, `1.0x` Normal, `1.5x` Lively, `2.0x` Wild) persisted in `config.toml` (`speed_percent`).
- **Pause Motion (0% CPU)** toggle to freeze pets in place without hiding them.
- **Reset to Defaults** action in the tray menu.
- **CLI flags:** `--help`, `--version`, `--cats`, `--dogs`, `--scale`, `--speed`, `--hidden`, `--reset-config`.
- **Optional autostart checkbox** in the Windows installer (unchecked by default, clean HKCU Run entry).
- **Community & security docs:** `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, GitHub issue templates, PR template, and Dependabot config.

### Security
- Replaced the Unix `/tmp` single-instance socket with an exclusive `flock` opened with `O_NOFOLLOW | O_CLOEXEC` (mode `0o600`) inside a per-user directory.
- Hardened config loading (`64 KB` cap, regular-file check) and switched saves to atomic temp-file + `sync_all` + `rename` (mode `0o600` on Unix).

### Performance
- Eliminated per-frame `Vec` allocations across `SoftPresenter`, `X11Presenter`, and `WaylandPresenter`.
- Added a fast single-pass stack mask in `Canvas::blit_outlined` (eliminates 4× redundant LUT lookups per edge cell).
- Added a fast FNV-1a damage checksum so identical quiet frames (e.g. sleeping pets between breathing ticks) skip OS blitting entirely.

## [0.2.2] - 2026-12-21

### Fixed
- Fixed translucent / washed-out white pets on Windows 11 by disabling `winit`'s `DwmEnableBlurBehindWindow` (`with_transparent(!cfg!(windows))`), explicitly clearing blur-behind, and stamping `0xFF` alpha onto all non-key pixels in `SoftPresenter`.

## [0.2.1] - 2026-12-21

### Added
- Native pure Wayland `wl_shm::Format::Argb8888` presenter (eliminates black background without XWayland).
- X11 exact visual `(red_mask, green_mask, blue_mask)` channel packing and macOS `kCGColorSpaceSRGB` tagging for accurate colors across monitors.
- Floating pixel-art Quick Menu (right-click any pet or `Ctrl+Alt+M`) with built-in 5×7 bitmap font.
- Hover breed & mood tags, double-click joyful hops, `Call All Pets` (`Ctrl+Alt+C`), upward throw velocity, and dynamic tray hotkey labels.
- 3 new breeds (Russian Blue, Cream, Beagle) and fixed complete 3D shading ramps for all dog breeds.
- Crisp 1px dark-ink outer contour (`Canvas::blit_outlined`), filled 54 dog face holes, richer pale fur & particle contrast for white backgrounds, bouncy gaits, dust puffs, and curious look-arounds.
- Upgraded CI (`-D warnings`, 4 targets, binary size summary, artifact uploads) and Release workflows.

## [0.1.0] - Initial Release
- Pure-Rust desktop pet companion with 32×32 pixel-art cats & dogs, toys, critters, window perching, fullscreen auto-pause, tray icon, and global hotkeys.
