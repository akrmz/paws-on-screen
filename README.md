<p align="center">
  <strong>English</strong> | <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <img src="docs/icon.png" alt="PawsOnScreen app icon" width="96" />
</p>

<h1 align="center">PawsOnScreen</h1>

<p align="center">
  <img src="docs/preview.gif" alt="PawsOnScreen gameplay preview" width="640" />
</p>

<p align="center">
  <a href="https://github.com/akrmz/paws-on-screen/releases"><img src="https://img.shields.io/github/downloads/akrmz/paws-on-screen/total?label=downloads&logo=github" alt="Total downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blue" alt="Platforms: Windows, macOS, Linux">
  <a href="https://github.com/akrmz/paws-on-screen/stargazers"><img src="https://img.shields.io/github/stars/akrmz/paws-on-screen?logo=github" alt="GitHub stars"></a>
</p>

<p align="center">
  <a href="https://github.com/akrmz/paws-on-screen/releases/latest"><img src="https://img.shields.io/github/v/release/akrmz/paws-on-screen?label=release&logo=github&color=blueviolet" alt="Latest release"></a>
  <a href="https://codecov.io/gh/akrmz/paws-on-screen"><img src="https://img.shields.io/codecov/c/github/akrmz/paws-on-screen?logo=codecov" alt="Codecov coverage"></a>
</p>

<p align="center">
  <a href="https://github.com/akrmz/paws-on-screen/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/akrmz/paws-on-screen/ci.yml?branch=main&label=CI&logo=github" alt="CI status"></a>
  <img src="https://img.shields.io/badge/rust-1.92%2B-orange?logo=rust&logoColor=white" alt="Rust 1.92+">
  <img src="https://img.shields.io/badge/tests-109%20passing-brightgreen" alt="109 tests passing">
  <img src="https://img.shields.io/badge/binary-~999%20KB-informational" alt="Binary size: about 999 KB">
  <a href="#license"><img src="https://img.shields.io/github/license/akrmz/paws-on-screen?color=green" alt="License: MIT"></a>
</p>

<p align="center">
  A tiny, super-light native desktop-pet world in pure Rust for <strong>Windows, macOS and Linux</strong>.<br/>
  Cute cats and dogs roam your taskbar, chat in comic speech bubbles, chase yarn &amp; tennis balls,<br/>
  nap in the sun, hop onto open windows, and get the zoomies together — with zero lag.
</p>

---

## Easiest Install (One Line — Copy & Paste!)

No coding, no compiling, no admin rights required. Every installer automatically verifies the `SHA256SUMS` checksum.

### Windows 10/11 (open PowerShell and paste)

```powershell
irm https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.ps1 | iex
```

> Want the portable version instead? Run:
>
> ```powershell
> $env:PAWS_PORTABLE="1"; irm https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.ps1 | iex
> ```

### macOS / Linux

```sh
curl -fsSL https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.sh | sh
```

- **macOS:** installs `PawsOnScreen.app` into `/Applications` and clears Gatekeeper quarantine automatically. Launch with `open -a PawsOnScreen` (or Spotlight).
- **Linux:** installs `paws-on-screen`, its desktop launcher, and icon into `~/.local` — no `sudo` needed! Launch with `paws-on-screen` (or from your app menu).
- **Uninstall anytime:**
  ```sh
  curl -fsSL https://raw.githubusercontent.com/akrmz/paws-on-screen/main/scripts/install.sh | sh -s -- --uninstall
  ```

---

## First 30 Seconds (For New Users)

1. **Launch PawsOnScreen.** You'll see 2 cats and 1 dog appear along your taskbar / Dock / panel — and a cute tabby icon in your system tray (or menu bar).
2. **Right-click any pet** (or press **`Ctrl+Alt+M`**) to open the floating **Quick Menu**: change pet counts, size (`1x`–`3x`), speed, toss yarn/tennis balls, drop treats, start **Party Mode**, hit **Look at Me!**, or open the **About** tab.
3. **Play directly on your desktop:**
   - **Move your cursor near a pet** → it turns to look at you.
   - **Stroke back and forth** → hearts float up and it purrs / wags.
   - **Double-click a pet** → joyful hop with sparkles and a cute reply.
   - **Drag a ball** (even out of a dog's mouth!) → carry it while pets watch, then **fling** it!
   - **Right-click a ball or treat** → pop/remove it with a poof.
4. **Need quiet time?** Press **`Ctrl+Alt+P`** to hide pets (**0% CPU**), or turn on **Focus Mode** so everyone naps peacefully.

---

## Manual Download

Prefer downloading a file directly? Visit the [**Releases page**](https://github.com/akrmz/paws-on-screen/releases/latest) (all files are verified in `SHA256SUMS`).

| Platform                    | Package                                           | How to run                                                                                           |
| --------------------------- | ------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| **Windows 10/11** (x86_64)  | `PawsOnScreen-<ver>-windows-x86_64.exe`           | Run the per-user installer (if SmartScreen warns: **More info → Run anyway**)                        |
| **Windows** (portable)      | `PawsOnScreen-<ver>-windows-x86_64.zip`           | Unzip and double-click `paws-on-screen.exe`                                                          |
| **macOS** Apple Silicon     | `PawsOnScreen-<ver>-macos-arm64.dmg` / `.tar.gz`  | Drag to Applications; if blocked run `xattr -dr com.apple.quarantine /Applications/PawsOnScreen.app` |
| **macOS** Intel             | `PawsOnScreen-<ver>-macos-x86_64.dmg` / `.tar.gz` | Drag to Applications; same `xattr` tip if Gatekeeper warns                                           |
| **Linux** (Debian / Ubuntu) | `PawsOnScreen-<ver>-linux-x86_64.deb`             | `sudo apt install ./PawsOnScreen-<ver>-linux-x86_64.deb`                                             |
| **Linux** (any distro)      | `PawsOnScreen-<ver>-linux-x86_64.tar.gz`          | `tar -xzf ... && ./paws-on-screen`                                                                   |

---

## Highlights

- **No black background anywhere.** Native per-pixel transparency on every desktop:
  - **Windows 10/11**: `WS_EX_LAYERED` + `LWA_COLORKEY` with solid `0xFF` alpha stamped on non-key pixels (zero washed-out / translucent pets over white or dark backgrounds!).
  - **Linux (X11 / XWayland)**: 32-bit premultiplied ARGB compositing, or dirty-rect `XShape` on non-composited WMs (i3, dwm, awesome, Openbox without picom), with accurate panel/dock/multi-monitor coordinate translation.
  - **Linux (pure Wayland)**: direct `wl_shm::Format::Argb8888` buffers + per-entity `wl_surface::set_input_region` so empty pixels pass clicks straight through while pets, toys, and the Quick Menu remain directly clickable and draggable!
  - **macOS**: AppKit `NSWindow` + `CALayer` + premultiplied sRGB `CGImage` (`kCGColorSpaceSRGB`).
- **Interactive balls & toys.** Grab, carry, snatch from a pet's mouth, fling with momentum, watch height-scaled shadows & spin, trigger playful bonk reactions, right-click to pop, or click **`Clear Toys`**.
- **Comic speech bubbles & `"Look at Me!"`.** 60+ witty cat and dog quips in high-contrast cream-and-espresso bubbles legible on both light and dark wallpapers, toggleable via **`Chat ON/OFF`**.
- **Ultra-light on CPU & RAM.** One stripped native executable (~990 KB on Windows with embedded multi-resolution icon), zero webviews, zero external runtime assets, zero per-frame allocations on hot paths, dirty-rect blitting, FNV-1a idle skip, and adaptive **30 / 10 / 0 FPS** pacing.
- **Security-first & zero telemetry.** No network access at runtime, atomic `64 KB`-capped config I/O, hardened Unix `flock` (`O_NOFOLLOW | O_CLOEXEC`, `0o600`), strict compile-time URL allowlist for About links, and `SHA256SUMS` on every release.

## Controls

| Input                                 | Action                                                                            |
| ------------------------------------- | --------------------------------------------------------------------------------- |
| Move cursor near a pet                | Turns to watch you; curious cats may stalk your pointer                           |
| Hover a pet (~0.45 s)                 | Shows name, breed & live mood pill (e.g. `Milo · Husky · Zoomies!`)               |
| Stroke back and forth over a pet      | Petting — hearts float up and it purrs / wags                                     |
| Double-click a pet                    | Joyful hop with hearts, sparkles & a cute quip                                    |
| Press, drag, and release a pet        | Pick up (dangles), carry, and gently toss onto windows or the floor               |
| Press, drag, and release a toy        | Carry yarn/tennis balls (even snatch from a pet's mouth!) and fling with momentum |
| Right-click a toy                     | Pop and remove that ball or treat with a poof & pet reaction                      |
| Right-click any pet                   | Open/close the floating pixel-art **Quick Menu** (`Pets` & `About` tabs)          |
| Fast cursor swipe over a sleeping pet | Gently stirs it awake with a yawn                                                 |

## Hotkeys

All five shortcuts are rebindable in `config.toml` and dynamically reflected in the tray menu:

| Default Shortcut | Action                                                                |
| ---------------- | --------------------------------------------------------------------- |
| `Ctrl+Alt+P`     | Show / hide pets (hidden = **0 FPS**, 0% CPU)                         |
| `Ctrl+Alt+L`     | Toggle laser pointer (cats chase the red dot without blocking clicks) |
| `Ctrl+Alt+B`     | Toss a ball at the cursor                                             |
| `Ctrl+Alt+C`     | Call all awake pets playfully to your cursor                          |
| `Ctrl+Alt+M`     | Open / close the floating pixel-art Quick Menu                        |

## Platform support

| Feature                                 |    Windows 10/11     |  Linux (X11 / XWayland)  |      Linux (pure Wayland)       |           macOS            |
| --------------------------------------- | :------------------: | :----------------------: | :-----------------------------: | :------------------------: |
| Transparent overlay (no black box)      | Yes (`LWA_COLORKEY`) |  Yes (ARGB / `XShape`)   |     Yes (`wl_shm` ARGB8888)     |    Yes (`CGImage` ARGB)    |
| Consistent colors across screens        |   Yes (32-bit DIB)   |  Yes (visual RGB masks)  |         Yes (ARGB8888)          | Yes (`kCGColorSpaceSRGB`)  |
| Click-through empty pixels              |         Yes          |   Yes (`XShape` input)   | Yes (`wl_surface` input region) | Yes (`ignoresMouseEvents`) |
| Click / pet / drag / Quick Menu         |         Yes          | Yes (panel-offset fixed) | Yes (event fallback + regions)  |      Yes (`NSEvent`)       |
| Window perching & fullscreen auto-pause |         Yes          |        Yes (EWMH)        |                —                |      Yes (`CGWindow`)      |
| System tray / menu bar icon             |         Yes          |    Yes (`ksni` D-Bus)    |       Yes (`ksni` D-Bus)        |        Yes (AppKit)        |
| Global hotkeys                          |         Yes          |  Yes (`global-hotkey`)   |      — (compositor policy)      |   Yes (`global-hotkey`)    |
| Evening fireflies (local time)          |         Yes          |   Yes (`localtime_r`)    |       Yes (`localtime_r`)       |    Yes (`localtime_r`)     |

## Breeds

Zero-asset 32×32 ASCII sprite matrices compiled into the binary (27 frames each for cats and dogs), with complete 3D shading ramps and crisp dark-ink outlines:

- **Cats (7):** Orange Tabby, Tuxedo, Calico, Siamese, Black Cat, Russian Blue, Cream
- **Dogs (5):** Corgi, Shiba Inu, Golden Retriever, Husky, Beagle

## Configuration

Both the **installer** and **portable** versions store `config.toml` in your OS user config folder — **not** next to `paws-on-screen.exe` or the binary (a `config.toml` placed beside the executable is ignored):

- **Windows:** `%APPDATA%\PawsOnScreen\PawsOnScreen\config\config.toml`
- **Linux:** `~/.config/pawsonscreen/config.toml` (or `$XDG_CONFIG_HOME/pawsonscreen/config.toml` — lowercase `pawsonscreen`, no hyphens)
- **macOS:** `~/Library/Application Support/com.PawsOnScreen.PawsOnScreen/config.toml`

### Manually editing `config.toml` (portable & installed)

1. **Quit PawsOnScreen first** (tray menu or Quick Menu → **Quit**), because exiting saves the in-memory settings and would overwrite changes made while running.
2. **Create & open `config.toml`:**

   **Windows (PowerShell):**

   ```powershell
   $dir = "$env:APPDATA\PawsOnScreen\PawsOnScreen\config"
   New-Item -ItemType Directory -Force $dir | Out-Null
   notepad "$dir\config.toml"
   ```

   **Linux:**

   ```sh
   dir="${XDG_CONFIG_HOME:-$HOME/.config}/pawsonscreen"
   mkdir -p "$dir"
   ${EDITOR:-nano} "$dir/config.toml"
   ```

   **macOS:**

   ```sh
   dir="$HOME/Library/Application Support/com.PawsOnScreen.PawsOnScreen"
   mkdir -p "$dir"
   open -e "$dir/config.toml"
   ```

3. **Save and relaunch.** Missing keys fall back to defaults and out-of-range values are clamped safely. To reset anytime, run `paws-on-screen --reset-config` (or use tray **Options → Reset to Defaults**).

```toml
cats = 2
dogs = 1
scale = 2                      # 1, 2 or 3
focus_mode = false
visible = true
auto_pause_fullscreen = true   # pause & hide over fullscreen apps
show_mood_tooltips = true      # show name, breed & mood pill on hover
show_pet_names = true          # include cute names (Mochi, Milo, Luna, ...)
show_speech_bubbles = true     # comic speech bubbles when pets react or chat
speed_percent = 100            # 50 (Calm), 100 (Normal), 150 (Lively), 200 (Wild)
total_throws = 0               # lifetime balls thrown (shown in About tab)
total_pats = 0                 # lifetime pets/double-clicks (shown in About tab)
ui_scale = 0                   # Linux HiDPI multiplier: 0 = auto, 1-4 = forced (ignored on Windows/macOS)

[hotkeys]
toggle_visible = "Ctrl+Alt+P"
toggle_laser = "Ctrl+Alt+L"
toss_ball = "Ctrl+Alt+B"
call_pets = "Ctrl+Alt+C"
toggle_menu = "Ctrl+Alt+M"
```

## Build from Source

Requires **Rust 1.92+** ([install via rustup](https://rustup.rs/)). No GTK/`-dev` headers required.

```sh
git clone https://github.com/akrmz/paws-on-screen.git
cd paws-on-screen
cargo build --release
```

| OS                       | Run                                   | Install / Package                                                                                                                          |
| ------------------------ | ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| **Windows (PowerShell)** | `.\target\release\paws-on-screen.exe` | `cargo install --path . --locked` (optional Inno Setup: `iscc /dAppVersion=0.5.0 /dOutputDir="$PWD\dist" packaging\windows\installer.iss`) |
| **macOS**                | `./target/release/paws-on-screen`     | `cargo install --path . --locked` (cross-target: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`)                             |
| **Linux**                | `./target/release/paws-on-screen`     | `cargo install --path . --locked` (or `.deb`: `cargo install cargo-deb && cargo deb --locked`)                                             |

CLI flags: `--cats <0-12>`, `--dogs <0-12>`, `--scale <1-3>`, `--speed <50-200>`, `--ui-scale <0-4>` (Linux only), `--hidden`, `--debug-input`, `--reset-config`, `--version`, `--help`.

**Linux HiDPI & backend notes:** The overlay automatically detects your Wayland/X11 HiDPI scale (override anytime with `PAWS_UI_SCALE=2`, `--ui-scale 2`, or `ui_scale = 2` in `config.toml`), and the window is resizable under Linux WMs. To force X11/XWayland on a Wayland session, unset `WAYLAND_DISPLAY` (`WAYLAND_DISPLAY="" paws-on-screen`).

## Architecture & Verification

```text
src/
  main.rs              winit 0.30 loop, Quick Menu, Wayland event fallback, adaptive pacing
  lib.rs               Shared icon, safe URL allowlist, TRANSPARENT_KEY_RGB, PixelMode
  config.rs            Atomic TOML settings, hotkey validation & persistence
  math.rs              Vec2, Rect, deterministic xorshift64* RNG
  platform/            windows.rs, x11.rs, macos.rs, unix.rs, fallback.rs
  present/             soft.rs (Windows), x11.rs (ARGB/XShape), wayland.rs (wl_shm ARGB8888), macos.rs
  sim/                 pet.rs (quips/speech), critter.rs, toy.rs, world.rs (fixed 60 Hz)
  render/              canvas.rs, font.rs, ui.rs (Pets | About), patterns.rs, sprites.rs, mod.rs
  tray.rs / tray/      desktop.rs (Windows, macOS, Linux ksni)
scripts/               install.sh (Linux/macOS), install.ps1 (Windows)
packaging/             Inno Setup installer, Windows .ico/.rc, Linux .desktop & 16–512 px icons
.github/workflows/     ci.yml (4-target strict CI), release.yml (packages + SHA256SUMS)
```

```sh
cargo test                                                        # 109 tests (unit + integration + perf)
cargo clippy --all-targets -- -D warnings                         # Windows
cargo clippy --target x86_64-unknown-linux-gnu --all-targets      # Linux
cargo clippy --target aarch64-apple-darwin --all-targets          # macOS
```

## About

Created and maintained by **akram** ([@akrmz](https://github.com/akrmz) · [akrm.eu.org](https://akrm.eu.org)).

- **Website:** https://akrm.eu.org
- **Repository:** https://github.com/akrmz/paws-on-screen
- **Releases:** https://github.com/akrmz/paws-on-screen/releases
- **Issues & feedback:** https://github.com/akrmz/paws-on-screen/issues
- **Changelog:** [CHANGELOG.md](CHANGELOG.md) · **Contributing:** [CONTRIBUTING.md](CONTRIBUTING.md) · **Security:** [SECURITY.md](SECURITY.md)

## License

MIT — see [LICENSE](LICENSE).
