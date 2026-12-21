<p align="center">
  <img src="docs/preview.gif" alt="PawsOnScreen gameplay preview" width="640" />
</p>

<h1 align="center">PawsOnScreen</h1>

<p align="center">
  <a href="https://github.com/akrmz/paws-on-screen/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/akrmz/paws-on-screen/ci.yml?branch=main&label=CI&logo=github" alt="CI status"></a>
  <a href="https://github.com/akrmz/paws-on-screen/releases/latest"><img src="https://img.shields.io/github/v/release/akrmz/paws-on-screen?label=release&logo=github" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blueviolet" alt="Platforms: Windows, macOS, Linux">
  <img src="https://img.shields.io/badge/rust-1.92%2B-orange?logo=rust&logoColor=white" alt="Rust 1.92+">
  <img src="https://img.shields.io/badge/tests-78%20passing-brightgreen" alt="78 tests passing">
  <img src="https://img.shields.io/badge/binary-~720%20KB-informational" alt="Binary size: about 720 KB">
  <a href="#license"><img src="https://img.shields.io/github/license/akrmz/paws-on-screen?color=green" alt="License: MIT"></a>
  <a href="https://github.com/akrmz/paws-on-screen/releases"><img src="https://img.shields.io/github/downloads/akrmz/paws-on-screen/total?label=downloads&logo=github" alt="Total downloads"></a>
</p>

<p align="center">
  A tiny native desktop-pet world in pure Rust for Windows, macOS and Linux.<br/>
  Cats and dogs live on your desktop: they roam the taskbar (or the Dock / panel), chase flies<br/>
  and butterflies, follow your cursor, nap in the sun, hop onto the title bars of your open<br/>
  windows, play with yarn balls and tennis balls, and get the zoomies together.
</p>

---

## Table of contents

- [Highlights](#highlights)
- [Download](#download)
- [Quick start](#quick-start)
- [Controls](#controls)
- [Hotkeys](#hotkeys)
- [Tray menu](#tray-menu)
- [Configuration](#configuration)
- [Platform support](#platform-support)
- [Customising breeds and sprites](#customising-breeds-and-sprites)
- [Tuning the behaviour](#tuning-the-behaviour)
- [Architecture](#architecture)
- [Performance](#performance)
- [Tests and verification](#tests-and-verification)
- [Notes and known limitations](#notes-and-known-limitations)
- [License](#license)

## Highlights

- **No runtime, no web view, no external assets.** One stripped native executable; every
  sprite is compiled into the binary.
- **Never steals focus.** The overlay is a borderless, always-on-top transparent window
  that cannot become the foreground window (Windows `WS_EX_NOACTIVATE`, X11 Utility
  window, macOS accessory app with `ignoresMouseEvents`).
- **Click-through everywhere.** Empty pixels pass clicks straight to the desktop. The
  pointer is only captured while hovering a pet/toy or dragging one.
- **Yields to fullscreen.** Games, movies and presentations pause and hide the pets
  automatically; they return when the fullscreen app closes.
- **Real transparency on every desktop.** Layered colour key on Windows, 32-bit ARGB (or
  an XShape region without a compositor) on Linux X11/XWayland, and a premultiplied ARGB
  Core Animation layer on macOS.
- **Zero-asset pixel art.** Every sprite is a 32x32 (or smaller) indexed ASCII matrix,
  with runtime palette swapping for breeds. Cats and dogs each have their own 27-frame
  atlas with hand-shaded 3D-style lighting (rim light, lit fur, base, shade, deep
  shadow), dithered contact shadows and a full pose set.

## Download

Ready-to-run packages are published on the
[**Releases page**](https://github.com/akrmz/paws-on-screen/releases/latest). Every file is
also listed in `SHA256SUMS`.

| Platform | Package | Notes |
| --- | --- | --- |
| **Windows 10/11** (x86_64) | `PawsOnScreen-<ver>-windows-x86_64.exe` | Per-user installer, no admin rights needed |
| **Windows** (portable) | `PawsOnScreen-<ver>-windows-x86_64.zip` | Unzip and run `paws-on-screen.exe` |
| **macOS** Apple Silicon | `PawsOnScreen-<ver>-macos-arm64.dmg` / `.tar.gz` | M1–M4, ad-hoc signed menu-bar app |
| **macOS** Intel | `PawsOnScreen-<ver>-macos-x86_64.dmg` / `.tar.gz` | x86_64 menu-bar app |
| **Linux** x86_64 | `PawsOnScreen-<ver>-linux-x86_64.deb` / `.tar.gz` | Debian/Ubuntu package or portable tarball |

Pushing a `v*` tag (for example `v0.2.0`) builds and publishes all packages automatically
via GitHub Actions. You can also run the **Release** workflow manually and enter a
version.

## Quick start

```sh
cargo build --release
./target/release/paws-on-screen        # Windows: .\target\release\paws-on-screen.exe
```

The app starts in the system tray / menu bar (orange tabby icon). There is no console
window in release builds and no main window — the pets simply appear on the taskbar, Dock
or panel.

**Requirements:** Windows 10/11, macOS 11+, or a Linux desktop (X11 or XWayland
recommended), plus a stable Rust toolchain **1.92+**. The crate has no C compiler, no
build scripts of our own and no external runtime dependencies. All three platforms get
the same feature set — see [Platform support](#platform-support).

## Controls

| Input | Action |
| --- | --- |
| Move the cursor near a pet | It turns to watch you; a cat may follow or stalk your pointer |
| Hover a pet | The overlay captures the pointer; the rest of the screen stays click-through |
| Stroke the cursor back and forth over a pet | Petting — the pet turns to face your hand, hearts float up and it sits happily |
| Press and hold on a pet, move, release | Pick the pet up (it dangles), carry it, drop it — it falls with gravity |
| Press and hold on a toy, move, release | Carry and drop the toy; pets will chase it |
| Click / move on the desktop normally | Nothing is intercepted; clicks reach the app underneath |
| Watch sleeping pets | `z Z z` particles drift up; they wake on their own with a big stretch |

Pets also do things without you:

- **Window perching** — pets hop onto the title bars of open windows, ride along when you
  move the window, and hop down under gravity when it closes or moves away.
- **Edge peeking** — newly arriving cats peek in from the left or right screen edge before
  hopping onto the floor.
- **Ambient critters** — flies, butterflies and (in the evening) fireflies. Cats stalk and
  pounce on flies; butterflies get startled.
- **Toys** — yarn balls and tennis balls bounce with simple physics; fish treats for cats
  and bones for dogs. Pets pick them up, carry them in their mouths and eat treats.
- **Social AI** — shared naps, cat tag, dog play-bows, group zoomies and cross-species
  grooming (two calm pets sit side by side and trade hearts).
- **Emote bubbles** — hearts, `?`, `!`, `zzz`, paw, lightning bolt and a fish appear above
  heads to show mood.

## Hotkeys

| Shortcut | Action |
| --- | --- |
| `Ctrl+Alt+P` | Show / hide the pets (hidden = 0 FPS, zero CPU) |
| `Ctrl+Alt+L` | Toggle the laser pointer (pets chase the red dot at your cursor) |
| `Ctrl+Alt+B` | Toss a ball at the cursor (yarn for a cat-only cast, tennis for dogs, alternating for mixed) |

All three are rebindable in the config file (see below). Hotkeys are registered globally
with `global-hotkey`; if one is already taken by another app a message is printed and the
remaining ones still work. On pure Wayland (without XWayland) global hotkeys are not
available; use the tray menu instead.

## Tray menu

Click (Windows, Linux) or click the menu-bar icon (macOS):

- **Hide Pets / Show Pets** (`Ctrl+Alt+P`)
- **Focus Mode (everyone naps)** — clears critters and toys, puts every pet to sleep and
  drops the frame rate to 10 FPS
- **Cats** — 0 to 12 (default 2)
- **Dogs** — 0 to 12 (default 1)
- **Toys** — Laser Pointer, Toss Yarn Ball, Toss Tennis Ball, Toss Ball, Drop Treats
- **Pet Size** — 1x, 2x (default), 3x
- **Quit PawsOnScreen**

Every change is saved immediately, so the app restarts with the same cast, size and mode.
If the overlay is hidden at shutdown it starts hidden and waits for `Ctrl+Alt+P`.

## Configuration

Settings live in a TOML file:

| OS | Path |
| --- | --- |
| Windows | `%APPDATA%\PawsOnScreen\PawsOnScreen\config\config.toml` |
| macOS | `~/Library/Application Support/com.PawsOnScreen.PawsOnScreen/config/config.toml` |
| Linux | `~/.config/paws-on-screen/config.toml` |

```toml
cats = 2
dogs = 1
scale = 2            # 1, 2 or 3
focus_mode = false
visible = true

[hotkeys]
toggle_visible = "Ctrl+Alt+P"
toggle_laser = "Ctrl+Alt+L"
toss_ball = "Ctrl+Alt+B"
```

Hotkey strings accept `Ctrl`, `Alt`, `Shift` plus one letter or digit (at least one
modifier is required). Invalid values are repaired to defaults on load, and out-of-range
counts/scales are clamped. Delete the file to reset to defaults.

## Platform support

The overlay, tray icon, global hotkeys, cursor tracking, window perching and fullscreen
auto-pause are implemented natively on all three platforms:

| | Windows 10/11 | macOS 11+ | Linux (X11 / XWayland) | Linux (pure Wayland) |
| --- | --- | --- | --- | --- |
| `cargo build --release`, `cargo test` | yes | yes | yes | yes |
| Pets appear, roam, nap, play with each other | yes | yes | yes | yes |
| Transparent background | layered colour key | Core Animation layer (ARGB) | 32-bit ARGB visual, or XShape region without a compositor | opaque window |
| Cursor tracking (petting, dragging, laser, following) | yes | yes | yes | no |
| Click-through empty pixels | yes | yes (overlay always ignores mouse events; clicks never activate the app) | XShape input region | no |
| Tray icon + menu, global hotkeys | yes | yes | tray yes, hotkeys on X11/XWayland | tray only |
| Fullscreen auto-pause, window perching | yes | yes | yes (X11 windows) | no |

CI builds, tests and lints every target on real runners (`.github/workflows/ci.yml`:
Ubuntu 22.04, Windows, macOS 15); the 78 unit tests are OS-agnostic and never open a
window.

### macOS

1. Install the Xcode command line tools (linker) and Rust 1.92+:
   ```sh
   xcode-select --install
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
2. Build and run:
   ```sh
   cargo test
   cargo build --release
   ./target/release/paws-on-screen
   ```

Nothing else is needed: `winit` uses AppKit, the overlay draws through a Core Animation
layer and windows are enumerated with Core Graphics, all part of the system.

- The app runs as a **menu-bar accessory** (no Dock icon, no app-switcher entry). Use the
  tabby icon in the menu bar to open the menu or quit.
- The overlay window keeps `ignoresMouseEvents = true` for its whole lifetime, so a click
  can never activate the app or pull focus from the window underneath. Petting and
  dragging still work because the cursor and left button are polled globally with
  `NSEvent`; the trade-off is that a click on a pet reaches the app below it.
- Window bounds and the global cursor position need no special permission. Release `.app`
  bundles are ad-hoc signed; if Gatekeeper blocks one, right-click it and choose **Open**
  (or `xattr -dr com.apple.quarantine /Applications/PawsOnScreen.app`).

### Linux

1. Install a Rust toolchain (1.92+) and a C compiler/linker:
   - Debian / Ubuntu: `sudo apt install build-essential`
   - Fedora: `sudo dnf install gcc`
   - Arch: `sudo pacman -S base-devel`
2. No X11/Wayland `-dev` packages are needed to compile: the windowing backends are opened
   with `dlopen` at runtime and the overlay uses the pure-Rust `x11rb` protocol client. To
   actually open the window you need a running X11 session (or XWayland) with the usual
   client libraries (`libx11`, `libxcb`, `libxkbcommon`, `libwayland-client`; on
   Debian/Ubuntu `sudo apt install libx11-6 libxcb1 libxkbcommon0 libwayland-client0`).
3. Build and run:
   ```sh
   cargo test
   cargo build --release
   ./target/release/paws-on-screen
   ```

On an X11 desktop — and on Wayland desktops that provide XWayland, which is the default on
GNOME, KDE, Xfce, Cinnamon, MATE and most others — the app forces winit's X11 backend (when
`DISPLAY` is set) to get:

- **Real per-pixel transparency**: the window is created with a 32-bit ARGB visual and
  pixels are uploaded with alpha (`0xAARRGGBB`, key colour → `0x00`), composited by the
  window manager / XWayland compositor. When no compositor is running (or the X server has
  no 32-bit visual), the overlay switches to an XShape bounding region built from the
  opaque pixels, which gives crisp binary transparency everywhere.
- **Click-through** through the XShape *input* region: empty while the cursor is over the
  desktop, full-screen while it hovers a pet or toy.
- **Cursor tracking** with `QueryPointer` (no focus needed), **window perching** from EWMH
  `_NET_CLIENT_LIST` / `_NET_FRAME_EXTENTS`, and **fullscreen auto-pause** from
  `_NET_ACTIVE_WINDOW` / `_NET_WM_STATE_FULLSCREEN`.
- **Tray icon** as a StatusNotifierItem over D-Bus (via `tray-icon`'s `ksni` backend, so
  no GTK or AppIndicator system libraries are required; the desktop needs a
  StatusNotifierItem host such as KDE, Xfce, Cinnamon, MATE or the AppIndicator extension
  on GNOME) and **global hotkeys** through X11 (`global-hotkey`).

The window is a Utility window kept above normal windows, off the taskbar/pager and on all
workspaces. Under XWayland, native Wayland windows are not listed in EWMH, so pets only
perch on X11 windows and only X11 fullscreen apps trigger the pause. A pure Wayland session
(no `DISPLAY`, or XWayland unavailable) falls back to winit's Wayland backend: the pets
still roam the screen in an opaque window, with a tray icon if the desktop supports SNI.
Focus the window and press `Esc`, or use the tray's **Quit**, to exit.

## Customising breeds and sprites

Everything is data in three files; no image files are involved.

### Add a new breed

A breed is just a palette table (role character → `0xRRGGBB`) plus a name.

1. In `src/render/sprites.rs`, define a palette by overriding the reference orange tabby:

   ```rust
   const CAT_CREAM: Lookup = over(
       &CAT_TABBY,
       &[
           (b'o', 0x4a3a2c), // outline
           (b'k', 0xcbb48c), // deep shadow
           (b's', 0xd9c49c), // shade
           (b'b', 0xf3e3c4), // base fur
           (b'd', 0xfff2da), // lit fur
           (b't', 0xfffbf2), // rim highlight
           (b'l', 0xfff6e6), // belly / paws
           (b'i', 0x3f7fd0), // iris
       ],
   );
   ```

   Add it to `CAT_PALETTES` (and bump the array length):

   ```rust
   static CAT_PALETTES: [Lookup; 6] = [
       CAT_TABBY, CAT_TUXEDO, CAT_CALICO, CAT_SIAMESE, CAT_BLACK, CAT_CREAM,
   ];
   ```

2. In `src/sim/pet.rs`, append the display name to `CAT_BREED_NAMES` (or
   `DOG_BREED_NAMES`). The number of names is the number of breeds; new pets pick a
   random breed automatically.

Roles used by the 32x32 pet frames (19 roles, a small shading ramp):

| Role | Meaning | Role | Meaning |
| --- | --- | --- | --- |
| `o` | outline | `k` | deep shadow (far legs, under-belly) |
| `s` | shade | `b` | base fur |
| `d` | lit fur | `t` | rim highlight |
| `f` | stripe / marking | `a` | dark marking |
| `l` | belly / cream | `w` | white patch |
| `p` | outer ear / pink | `u` | inner ear |
| `e` | eye | `i` | iris |
| `h` | eye glint | `c` | collar |
| `r` | tongue | `n` | nose |
| `y` | tag / bell | | |

`CAT_TABBY` and `DOG_CORGI` define every role; the other breeds are `over()` overrides.
Unused roles simply never appear in a matrix.

### Edit or add animation frames

`src/render/patterns.rs` holds the ASCII matrices:

- `CAT_FRAMES` / `DOG_FRAMES` — 27 frames each, 32 rows of 32 characters.
  `.` or space is transparent; any other character is a palette role. Cats and dogs have
  separate artwork: the cat has pointed ears, a slim S-tail and white socks; the dog has a
  rounded upright ear, a long white muzzle with dark nose, a bushy upright tail and a
  saddle marking. Both are anchored feet-center and drawn bottom-aligned, 32x32 base px
  scaled by the pet scale (1–3x).
- Frame slots are named in `src/render/sprites.rs` and share one layout for both species:
  `CAT_IDLE_A/B`, `CAT_WALK_1..4`, `CAT_RUN_1..4`, `CAT_JUMP`, `CAT_FALL`, `CAT_POUNCE`,
  `CAT_PLAY`, `CAT_SIT_A/B`, `CAT_SLEEP_A/B`, `CAT_STALK_A/B`, `CAT_PETTED_A/B`,
  `CAT_DRAGGED_A/B`, `CAT_EAT_A/B`, `CAT_LAND` (and the matching `DOG_*` constants).
  `pet_frame()` maps simulation states to slots, cycles the 4-frame walk/gallop, and gives
  each species its own cadence (dogs trot and gallop faster, wag on idle).
- Landing squash and wake-up stretch: `Pet::land_timer` plays `*_LAND` for 0.14 s after a
  touchdown; `Pet::stretch_timer` plays `*_PLAY` (a big play-bow stretch) for 0.45 s when
  waking from a nap or shaking off a fall.
- Contact shadow: `draw_pet_shadow()` in `src/render/mod.rs` draws a 4-row dithered
  ellipse under every pet (solid core, mirror-symmetric checker fringe, `0x241F27`),
  included in the pet's dirty rect.
- Small sprites (`FLY_A`, `BUTTERFLY_A`, `YARN`, `TENNIS`, `FISH`, `BONE`, `HEART`,
  `DUST_A`, `SPARKLE`, `CRUMB`, `Z_PARTICLE`, `EMOTE_*`) are plain matrices too.

To add a brand-new small sprite: add the pattern constant to `patterns.rs`, create
`pub static MY_SPRITE: SmallSprite = small(pat::MY_SPRITE, &[(b'x', 0xRRGGBB)]);` in
`sprites.rs`, and return it from `toy_sprite`, `emote_sprite`, `critter_sprite` or
`Particle::sprite`. Sprites are anchored by their center; pets are anchored at the feet
center (`Pet::pos`) and drawn bottom-aligned.

The tray icon is a 16x16 ASCII cat face in `src/tray/desktop.rs` (`ICON_FACE`), scaled 2x
at runtime into a 32x32 RGBA icon on every platform.

## Tuning the behaviour

| What | Where |
| --- | --- |
| Personality ranges (curiosity, sleepiness, energy, clinginess) | `src/sim/pet.rs` → `Personality::random` |
| Legal state transitions | `src/sim/pet.rs` → `PetState::can_transition_to` |
| Speeds, think timers, critter spawner, social AI, petting rules | `src/sim/world.rs` |
| Ball/treat physics (gravity, restitution, friction, lifetimes) | `src/sim/toy.rs` |
| Critter flight, wobble and lifetimes | `src/sim/critter.rs` |
| Frame pacing (30 / 10 / 0 FPS), perch polling, fullscreen polling | constants at the top of `src/main.rs` |
| Tray menu labels and check marks | `src/tray/desktop.rs` and `src/tray.rs` |

## Architecture

```
src/
  main.rs            winit 0.30 event loop, overlay lifecycle, frame pacing, action routing
  lib.rs             library target so the core can be tested/previewed headlessly
  config.rs          TOML config, hotkey parsing/validation, load/save
  math.rs            Vec2, Rect, deterministic xorshift RNG
  platform/
    mod.rs           OS-agnostic Overlay/ScreenMetrics/WindowRect/CursorSample types
    windows.rs       layered click-through overlay, cursor polling, window enumeration,
                     fullscreen detection, single-instance mutex
    x11.rs           X11/XWayland overlay: EWMH perches & fullscreen, XShape input region,
                     QueryPointer cursor polling, _NET_WM_STATE hints, single-instance socket
    macos.rs         AppKit/CoreGraphics overlay: ignores-mouse-events window, NSEvent cursor
                     polling, CGWindowList perches & fullscreen, single-instance socket
    unix.rs          shared Unix helpers: single-instance socket, local hour
    fallback.rs      inert overlay for targets without a native backend
  present/           per-platform frame presentation (0x00RRGGBB key colour -> transparent)
    mod.rs           Presenter selection (Soft / X11 / Mac)
    soft.rs          softbuffer presenter: Windows layered window + opaque Wayland fallback
    x11.rs           ARGB PutImage into a depth-32 visual, or XShape bounding region
    macos.rs         premultiplied ARGB CGImage on a flipped Core Animation sublayer
  sim/               OS-agnostic, deterministic simulation (fixed 60 Hz step)
    pet.rs           Pet, states, personality, jump arcs, emotes
    critter.rs       flies, butterflies, fireflies
    toy.rs           yarn/tennis balls, fish/bone treats, bounce physics
    world.rs         cursor, drag & drop, petting, laser, window perches, social AI,
                     event emission for particles
  render/
    canvas.rs        clipped software canvas with nearest-neighbour indexed blitting
    patterns.rs      ASCII sprite matrices (zero external assets)
    sprites.rs       palette lookups, frame selection, small sprites
    mod.rs           frame composition, particle pool, dirty-rect tracking
  tray.rs            OS-agnostic tray actions/menu ids + tray/hotkey wiring
  tray/
    desktop.rs       tray-icon + muda menu + global-hotkey registration (Windows/macOS/Linux)
    fallback.rs      no-op tray for other targets
```

**Frame loop.** The simulation steps at a fixed 60 Hz with an accumulator. The renderer
composes into a full-screen `u32` frame (`0x00RRGGBB`, key colour `0x00010203`). Each
platform presenter turns that key colour into real transparency:

- **Windows** keeps the `softbuffer` layered window and maps the key to transparent with
  `SetLayeredWindowAttributes(LWA_COLORKEY)`.
- **Linux X11** uploads premultiplied ARGB with `PutImage` into a depth-32 window when a
  compositor is running, or rebuilds an XShape bounding region from the opaque pixels when
  there is none.
- **macOS** creates a premultiplied ARGB `CGImage` (key → alpha 0) and sets it as the
  contents of a flipped `CALayer` inside a non-opaque, clear-background `NSWindow`.

Each frame the renderer reports small dirty rectangles per drawn item; the event loop
merges them with the previous frame's boxes and hands only those to the presenter, so a few
32x32-base sprites cost a few thousand pixels of blitting instead of a full 1920x1080
surface copy.

**Pacing.** 30 FPS while pets are active, 10 FPS when everyone is asleep and nothing else
moves (`World::is_quiet`), and 0 FPS (no timer, no simulation, no rendering) while hidden
or paused for a fullscreen foreground window. A fullscreen pause re-checks the foreground
window every 400 ms; a user-hidden overlay sleeps until a tray/hotkey event wakes it.

**Click-through.** Every frame the global cursor position and left button are polled
(`GetCursorPos`/`GetAsyncKeyState` on Windows, `QueryPointer` on X11, `NSEvent` on macOS).
`World::wants_pointer_capture` decides whether the cursor is over a pet/toy or a drag is
active; only then is the window made hit-testable (`WS_EX_TRANSPARENT` cleared on Windows,
a full-window XShape input region on X11). The overlay never activates: Windows uses
`WS_EX_NOACTIVATE`/`SWP_NOACTIVATE`, X11 uses a Utility window, and the macOS window keeps
`ignoresMouseEvents = true` for its whole lifetime so a click can never pull focus from
your editor — petting and dragging there are driven purely by global polling.

## Performance

Measured on the development machine (Windows 11, 16 logical cores, 1920x1080 primary
monitor, release build, 2 cats + 1 dog, active roaming):

| Metric | Measured | Target |
| --- | --- | --- |
| Release binary size | **722 KB** (0.69 MiB, LTO + strip + `opt-level = "z"`) | < 8 MB |
| Private memory | **~21 MB** (8.3 MB frame + 8.3 MB softbuffer DIB + code/UI) | < 25 MB |
| Working set | ~41 MB (includes shared system DLL pages) | — |
| CPU, active (30 FPS) | **~1.0 %** of one core | < 1–2 % |
| CPU, all asleep (10 FPS) | ~0.0 % | < 0.3 % |
| CPU, hidden / fullscreen pause | **0.0 %** (0 FPS) | 0 % |
| Startup | instant; no assets loaded from disk | — |

## Tests and verification

```sh
cargo test                  # 78 unit tests (sim, renderer, sprites, config, tray, platform)
cargo clippy --all-targets  # zero warnings
cargo build --release       # zero warnings, stripped binary in target/release/
```

The tests cover pet state transitions, deterministic simulation behaviour (spawning,
petting, dragging, laser, toys, treats, social AI, focus mode, window perches), sprite
matrix dimensions and palette coverage, renderer output (transparency key, hit bounds,
mirroring, emotes, laser dot, particles, dirty rectangles), config round-trip and
sanitisation, menu-id parsing and hotkey mapping.

The **CI** workflow runs `cargo test --locked` and `cargo clippy --locked --all-targets` on
Ubuntu 22.04, Windows and macOS 15 for every push and pull request; the **Release**
workflow builds and packages all four targets (Windows x86_64, Linux x86_64, macOS Intel
and Apple Silicon) and publishes them with `SHA256SUMS`.

## Notes and known limitations

- Windows 10/11, macOS 11+ and Linux (X11 / XWayland) get the full feature set; a pure
  Wayland session without XWayland falls back to an opaque window with no cursor tracking
  or perching (see [Platform support](#platform-support)).
- Under XWayland, native Wayland windows are not listed in EWMH, so pets only perch on X11
  windows and only X11 fullscreen apps trigger the pause.
- On macOS the overlay never accepts mouse events, so clicks on a pet pass through to the
  app underneath instead of activating PawsOnScreen; petting and dragging still work
  because the cursor and mouse button are polled globally.
- On Linux the tray icon needs a StatusNotifierItem host (KDE, Xfce, Cinnamon, MATE, or
  the AppIndicator extension on GNOME). Global hotkeys need X11/XWayland.
- Single instance: a named mutex (`Local\PawsOnScreen.SingleInstance.v1`) on Windows and a
  per-user Unix socket (`$XDG_RUNTIME_DIR/paws-on-screen.sock`, else
  `/tmp/paws-on-screen-<uid>.sock`) on macOS/Linux make a second launch exit immediately.
- Windows installers and macOS bundles are not notarized/code-signed with a paid
  certificate: SmartScreen may warn on Windows, and macOS may require right-click → **Open**
  the first time.

## License

MIT
