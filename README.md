<p align="center">
  <img src="docs/icon.png" alt="PawsOnScreen app icon" width="96" />
</p>

<h1 align="center">PawsOnScreen</h1>

<p align="center">
  <img src="docs/preview.gif" alt="PawsOnScreen gameplay preview" width="640" />
</p>

<p align="center">
  <a href="https://github.com/akrmz/paws-on-screen/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/akrmz/paws-on-screen/ci.yml?branch=main&label=CI&logo=github" alt="CI status"></a>
  <a href="https://github.com/akrmz/paws-on-screen/releases/latest"><img src="https://img.shields.io/github/v/release/akrmz/paws-on-screen?label=release&logo=github" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blueviolet" alt="Platforms: Windows, macOS, Linux">
  <img src="https://img.shields.io/badge/rust-1.92%2B-orange?logo=rust&logoColor=white" alt="Rust 1.92+">
  <img src="https://img.shields.io/badge/tests-94%20passing-brightgreen" alt="94 tests passing">
  <img src="https://img.shields.io/badge/binary-~990%20KB-informational" alt="Binary size: about 990 KB">
  <a href="#license"><img src="https://img.shields.io/github/license/akrmz/paws-on-screen?color=green" alt="License: MIT"></a>
  <a href="https://github.com/akrmz/paws-on-screen/releases"><img src="https://img.shields.io/github/downloads/akrmz/paws-on-screen/total?label=downloads&logo=github" alt="Total downloads"></a>
</p>

<p align="center">
  A tiny native desktop-pet world in pure Rust for <strong>Windows, macOS and Linux</strong>.<br/>
  Cats and dogs roam your taskbar (or Dock / panel), chase flies and butterflies, follow your cursor,<br/>
  nap in the sun, hop onto open window title bars, play with yarn &amp; tennis balls, and get the zoomies together.
</p>

---

## Highlights

- **No black background anywhere.** Native per-pixel transparency on every desktop:
  - **Windows 10/11**: `WS_EX_LAYERED` + `LWA_COLORKEY` with dirty-rect `softbuffer` blits.
  - **Linux (X11 / XWayland)**: 32-bit premultiplied ARGB compositing, or `XShape` bounding regions on non-composited WMs (i3, dwm, awesome, Openbox without picom).
  - **Linux (pure Wayland)**: direct `wl_shm::Format::Argb8888` buffers with empty `opaque_region` and `damage_buffer` (avoids `softbuffer`'s opaque `Xrgb8888` black screen).
  - **macOS**: AppKit `NSWindow` + `CALayer` + premultiplied ARGB `CGImage`.
- **Consistent animal colors on every screen.**
  - macOS tags every `CGImage` with **`kCGColorSpaceSRGB`** so colors match across Display P3 Retina panels and external sRGB monitors.
  - Linux X11 packs pixels using the visual's exact `(red_mask, green_mask, blue_mask)` so RGB/BGR/depth differences never swap or distort colors.
  - Every breed defines a complete harmonious 3D shading ramp (`o`, `k`, `s`, `b`, `d`, `t`, `f`, `a`, `i`) — including fixed Husky, Golden, and Shiba ramps — verified by unit tests against transparent-key collisions.
- **Ultra-light on CPU & RAM.** One stripped native executable (~990 KB on Windows with embedded multi-resolution icon), zero webviews, zero external assets, zero per-frame allocations on hot paths, precomputed contact shadow lookup, adaptive **30 / 10 / 0 FPS** pacing, and dirty-rect blitting.
- **Interactive balls & toys.** Left-click & drag any yarn/tennis ball (even snatch it right out of a pet's mouth!) to carry it around while pets watch and bounce excitedly; release to **fling** it with cursor velocity; **right-click any toy** to pop/remove it; or click **`Clear Toys`**.
- **Comic speech bubbles & `"Look at Me!"` reactions.** Pets chat with 60+ species-aware quips (`"Meow!"`, `"Mrrp?"`, `"Woof!"`, `"BALL!!"`, `"Cronch!"`, `"Unhand me!"`) in high-contrast cream-and-espresso bubbles legible on both light and dark wallpapers, turn to face you on demand, react to flying ball bonks, and stir awake if swiped fast. Toggleable via **`Chat ON/OFF`** (`show_speech_bubbles`).
- **Click-through & focus-safe.** Empty pixels pass clicks straight to the desktop. Never steals focus from your editor, terminal, or game.
- **Floating pixel-art Quick Menu & hover name/mood tags.** Right-click any pet (or press `Ctrl+Alt+M`) on Windows, Linux, or macOS — zero extra UI frameworks.
- **Party Mode, Pause & Speed presets.** Launch a ball shower (`Party!`), freeze motion at **0% CPU**, or tune speed between `0.5x` Calm, `1.0x` Normal, `1.5x` Lively, and `2.0x` Wild.
- **Security-first & zero telemetry.** No network access, atomic `64 KB`-capped config storage, hardened Unix `flock` (`O_NOFOLLOW | O_CLOEXEC`, `0o600`), optional per-user Windows autostart, and `SHA256SUMS` on every release.

## Download

Ready-to-run packages are published on the [**Releases page**](https://github.com/akrmz/paws-on-screen/releases/latest) with `SHA256SUMS`.

| Platform | Package | Notes |
| --- | --- | --- |
| **Windows 10/11** (x86_64) | `PawsOnScreen-<ver>-windows-x86_64.exe` | Per-user installer, no admin rights needed |
| **Windows** (portable) | `PawsOnScreen-<ver>-windows-x86_64.zip` | Unzip and run `paws-on-screen.exe` |
| **macOS** Apple Silicon | `PawsOnScreen-<ver>-macos-arm64.dmg` / `.tar.gz` | M1–M4, ad-hoc signed menu-bar app |
| **macOS** Intel | `PawsOnScreen-<ver>-macos-x86_64.dmg` / `.tar.gz` | x86_64 menu-bar app |
| **Linux** x86_64 | `PawsOnScreen-<ver>-linux-x86_64.deb` / `.tar.gz` | Debian/Ubuntu `.deb` or portable tarball |

Pushing a `v*` tag builds and publishes all packages automatically via GitHub Actions (with strict `clippy -D warnings`, binary size summaries, and `SHA256SUMS`).

## Install & Build

### Install from prebuilt releases

Grab the latest package from the [**Releases page**](https://github.com/akrmz/paws-on-screen/releases/latest) (replace `<ver>` with the tag version, e.g. `0.4.0`).

#### Windows 10/11 (x86_64)

```powershell
# Option A: Per-user installer (no admin rights required)
.\PawsOnScreen-<ver>-windows-x86_64.exe

# Option B: Portable zip
Expand-Archive .\PawsOnScreen-<ver>-windows-x86_64.zip -DestinationPath .\PawsOnScreen
.\PawsOnScreen\paws-on-screen.exe

# Optional: verify download checksum
Get-FileHash .\PawsOnScreen-<ver>-windows-x86_64.exe -Algorithm SHA256
```

> If SmartScreen warns (unsigned binary), click **More info → Run anyway**.

#### macOS (Apple Silicon & Intel)

```sh
# Option A: Disk image (.dmg) — drag PawsOnScreen.app to Applications
open PawsOnScreen-<ver>-macos-arm64.dmg        # Intel: PawsOnScreen-<ver>-macos-x86_64.dmg

# Option B: Archive (.tar.gz)
tar -xzf PawsOnScreen-<ver>-macos-arm64.tar.gz # Intel: PawsOnScreen-<ver>-macos-x86_64.tar.gz
mv PawsOnScreen.app /Applications/

# Clear Gatekeeper quarantine if macOS blocks the ad-hoc signed app
xattr -dr com.apple.quarantine /Applications/PawsOnScreen.app
open /Applications/PawsOnScreen.app

# Optional: verify download checksum
shasum -a 256 PawsOnScreen-<ver>-macos-*.dmg
```

#### Linux (x86_64)

```sh
# Option A: Debian / Ubuntu (.deb) — installs binary, .desktop entry & hicolor icons
sudo apt install ./PawsOnScreen-<ver>-linux-x86_64.deb
paws-on-screen

# Option B: Portable tarball (any distro: Fedora, Arch, openSUSE, etc.)
tar -xzf PawsOnScreen-<ver>-linux-x86_64.tar.gz
./paws-on-screen

# Optional: verify download checksum
sha256sum -c SHA256SUMS --ignore-missing
```

> No GTK or AppIndicator packages required. On X11/XWayland or pure Wayland, standard `libx11` / `libxcb` / `libxkbcommon` / `libwayland-client` runtime libraries are used when present.

---

### Build from source

Requires **Rust 1.92+** ([install via rustup](https://rustup.rs/)). No GTK/`-dev` headers and no external asset downloads.

```sh
git clone https://github.com/akrmz/paws-on-screen.git
cd paws-on-screen
```

#### Windows (PowerShell)

```powershell
# Build & run (embeds packaging\windows\paws-on-screen.ico automatically if rc.exe is installed)
cargo build --release
.\target\release\paws-on-screen.exe

# Optional: install directly into Cargo's bin directory
cargo install --path . --locked

# Optional: build the Windows installer (requires Inno Setup 6)
New-Item -ItemType Directory -Force staging, dist | Out-Null
Copy-Item target\release\paws-on-screen.exe, README.md, LICENSE staging\
iscc /dAppVersion=0.4.0 /dOutputDir="$PWD\dist" /fPawsOnScreen-0.4.0-windows-x86_64 packaging\windows\installer.iss
```

#### macOS (Apple Silicon & Intel)

```sh
# Build & run natively
cargo build --release
./target/release/paws-on-screen

# Optional: install into Cargo's bin directory
cargo install --path . --locked

# Optional: cross-compile for the other Mac architecture
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin
```

#### Linux (X11 / XWayland / pure Wayland)

```sh
# Build & run
cargo build --release
./target/release/paws-on-screen

# Optional: install into Cargo's bin directory
cargo install --path . --locked

# Optional: build a .deb package with desktop entry & 16–512 px hicolor icons
cargo install cargo-deb
cargo deb --locked
sudo apt install ./target/debian/paws-on-screen_*.deb
```

#### Useful CLI flags

`--cats <0-12>`, `--dogs <0-12>`, `--scale <1-3>`, `--speed <50-200>`, `--hidden`, `--reset-config`, `--version`, `--help`.

## Platform support

| Feature | Windows 10/11 | Linux (X11 / XWayland) | Linux (pure Wayland) | macOS |
| --- | :---: | :---: | :---: | :---: |
| Transparent overlay (no black box) | Yes (`LWA_COLORKEY`) | Yes (ARGB / `XShape`) | Yes (`wl_shm` ARGB8888) | Yes (`CGImage` ARGB) |
| Consistent colors across screens | Yes (32-bit DIB) | Yes (visual RGB masks) | Yes (ARGB8888) | Yes (`kCGColorSpaceSRGB`) |
| Click-through empty pixels | Yes | Yes | Via compositor | Yes (`ignoresMouseEvents`) |
| Global cursor tracking (pet, drag, laser) | Yes | Yes | Over window | Yes (`NSEvent`) |
| Floating pixel-art Quick Menu | Yes | Yes | Yes | Yes |
| Hover breed & mood tags | Yes | Yes | Yes | Yes |
| Window perching & fullscreen auto-pause | Yes | Yes (EWMH) | — | Yes (`CGWindow`) |
| System tray / menu bar icon | Yes | Yes (`ksni` D-Bus) | Yes (`ksni` D-Bus) | Yes (AppKit) |
| Global hotkeys | Yes | Yes (`global-hotkey`) | — (compositor policy) | Yes (`global-hotkey`) |
| Evening fireflies (local time) | Yes | Yes (`localtime_r`) | Yes (`localtime_r`) | Yes (`localtime_r`) |

## Controls

| Input | Action |
| --- | --- |
| Move cursor near a pet | Turns to watch you; curious cats may stalk your pointer |
| Hover a pet (~0.45 s) | Shows breed & live mood pill (e.g. `Husky · Zoomies!`) |
| Stroke back and forth over a pet | Petting — hearts float up and it sits happily |
| Double-click a pet | Joyful hop with hearts and sparkles |
| Press, drag, and release a pet | Pick up (dangles), carry, and gently toss onto windows or the floor |
| Press, drag, and release a toy | Carry yarn/tennis balls (even snatch from a pet's mouth!) and fling with momentum |
| Right-click a toy | Pop and remove that ball or treat with a poof & pet reaction |
| Right-click any pet | Open/close the floating pixel-art **Quick Menu** (`Pets` & `About` tabs) |
| Watch sleeping pets | `z Z z` drifts up; they wake with a big play-bow stretch |

## Hotkeys

All five shortcuts are rebindable in `config.toml` and dynamically reflected in the tray menu:

| Default Shortcut | Action |
| --- | --- |
| `Ctrl+Alt+P` | Show / hide pets (hidden = **0 FPS**, 0% CPU) |
| `Ctrl+Alt+L` | Toggle laser pointer (pets chase the pulsing red dot without blocking clicks) |
| `Ctrl+Alt+B` | Toss a ball at the cursor |
| `Ctrl+Alt+C` | Call all awake pets playfully to your cursor |
| `Ctrl+Alt+M` | Open / close the floating pixel-art Quick Menu |

## Breeds

Zero-asset 32×32 ASCII sprite matrices compiled into the binary (27 frames each for cats and dogs), with complete 3D shading ramps per breed:

- **Cats (7)**: Orange Tabby, Tuxedo, Calico, Siamese, Black Cat, **Russian Blue**, **Cream**
- **Dogs (5)**: Corgi, Shiba Inu, Golden Retriever, Husky, **Beagle**

## Configuration

Both the **installer** and **portable** versions store `config.toml` in your OS user config folder — **not** next to `paws-on-screen.exe` or the binary (a `config.toml` placed beside the executable is ignored):

- **Windows**: `%APPDATA%\PawsOnScreen\PawsOnScreen\config\config.toml`
- **Linux**: `~/.config/pawsonscreen/config.toml` (or `$XDG_CONFIG_HOME/pawsonscreen/config.toml` if set — note lowercase `pawsonscreen` with no hyphens)
- **macOS**: `~/Library/Application Support/com.PawsOnScreen.PawsOnScreen/config.toml`

### Manually editing `config.toml` (portable & installed)

1. **Quit PawsOnScreen first** (tray menu or Quick Menu → **Quit**). The app saves its in-memory config on exit, so editing while it is running will be overwritten when you close it.
2. **Create the folder & open `config.toml`** (if it doesn't exist yet, the app uses defaults until a setting is changed or you create the file manually):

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

3. **Paste or edit the settings you want** (missing keys automatically fall back to defaults, and out-of-range values are clamped safely), **save**, and **relaunch** PawsOnScreen.
4. To reset to defaults at any time, run `paws-on-screen --reset-config` (or use tray **Options → Reset to Defaults**). For temporary overrides without editing the file, pass CLI flags such as `--cats 3 --dogs 2 --scale 2 --speed 150`.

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

[hotkeys]
toggle_visible = "Ctrl+Alt+P"
toggle_laser = "Ctrl+Alt+L"
toss_ball = "Ctrl+Alt+B"
call_pets = "Ctrl+Alt+C"
toggle_menu = "Ctrl+Alt+M"
```

## Architecture

```text
src/
  main.rs              winit 0.30 event loop, Quick Menu, hover tags, adaptive pacing
  lib.rs               TRANSPARENT_KEY_RGB, PixelMode (ColorKey / Alpha)
  config.rs            TOML settings, hotkey validation & persistence
  math.rs              Vec2, Rect, deterministic xorshift64* RNG
  platform/            windows.rs, x11.rs, macos.rs, unix.rs, fallback.rs
  present/             soft.rs (Windows), x11.rs (ARGB/XShape + RGB masks),
                       wayland.rs (wl_shm ARGB8888), macos.rs (sRGB CGImage)
  sim/                 pet.rs, critter.rs, toy.rs, world.rs (fixed 60 Hz)
  render/              canvas.rs, font.rs, ui.rs, patterns.rs, sprites.rs, mod.rs
  tray.rs / tray/      desktop.rs (Windows, macOS, Linux ksni)
packaging/             Inno Setup Windows installer & Linux .desktop entry
.github/workflows/     ci.yml (4-target strict CI + artifacts), release.yml (installers + SHA256SUMS)
```

## Verification

```sh
cargo test                                                        # 94 unit tests
cargo clippy --all-targets -- -D warnings                         # Windows
cargo clippy --target x86_64-unknown-linux-gnu --all-targets      # Linux
cargo clippy --target aarch64-apple-darwin --all-targets          # macOS
cargo build --release                                             # stripped release binary
```

## About

Created and maintained by **[@akrmz](https://github.com/akrmz)** ([akrm.eu.org](https://akrm.eu.org)).

- **Website:** https://akrm.eu.org
- **Repository:** https://github.com/akrmz/paws-on-screen
- **Releases:** https://github.com/akrmz/paws-on-screen/releases
- **Issues & feedback:** https://github.com/akrmz/paws-on-screen/issues
- **Changelog:** [CHANGELOG.md](CHANGELOG.md) · **Contributing:** [CONTRIBUTING.md](CONTRIBUTING.md) · **Security:** [SECURITY.md](SECURITY.md)

## License

MIT — see [LICENSE](LICENSE).
