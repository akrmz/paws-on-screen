# PawsOnScreen

![PawsOnScreen gameplay preview](docs/preview.gif)

A tiny native desktop-pet world in pure Rust for Windows 11. Cats and dogs live on your
desktop: they roam the taskbar, chase flies and butterflies, follow your cursor, nap in the
sun, hop onto the title bars of your open windows, play with yarn balls and tennis balls,
and get the zoomies together.

- **No runtime, no web view, no external assets.** One stripped native executable.
- **Never steals focus.** The overlay is a borderless, always-on-top layered window with
  `WS_EX_NOACTIVATE`; it cannot become the foreground window.
- **Click-through everywhere.** Empty pixels pass clicks straight to the desktop. The
  pointer is only captured while hovering a pet/toy or dragging one.
- **Yields to fullscreen.** Games, movies and presentations pause and hide the pets
  automatically; they return when the fullscreen app closes.
- **Zero-asset pixel art.** Every sprite is a 32x32 (or smaller) indexed ASCII matrix
  compiled into the binary, with runtime palette swapping for breeds. Cats and dogs each
  have their own 27-frame atlas with hand-shaded 3D-style lighting (rim light, lit fur,
  base, shade, deep shadow), dithered contact shadows and a full pose set.

## Download

Ready-to-run installers are published on the
[Releases page](https://github.com/akrmz/paws-on-screen/releases/latest):

- **Windows 11** — `PawsOnScreen-<version>-windows-x86_64.exe` (installer) or `.zip` (portable)
- **macOS** — `.dmg` for Apple Silicon (`macos-arm64`) or Intel (`macos-x86_64`)
- **Linux x86_64** — `.deb` package or `.tar.gz`

Pushes of a `v*` tag (for example `v0.1.0`) build and publish all packages
automatically via GitHub Actions. You can also run the **Release**
workflow manually and enter a version.

## Quick start

```sh
cd paws-on-screen
cargo build --release
./target/release/paws-on-screen.exe
```

The app starts in the system tray (orange tabby icon). There is no console window in
release builds and no main window — the pets simply appear on the taskbar.

Requirements: Windows 11 and a stable Rust toolchain (1.85+). The crate has no C compiler,
no build scripts of our own and no external runtime dependencies. macOS and Linux can build
it too — see [Building on other operating systems](#building-on-other-operating-systems).

## Building on other operating systems

The app is made for Windows 11, but the crate builds and runs on macOS and Linux as well.
Those builds give you a working preview of the pets (same simulation, renderer, sprites,
config and frame pacing); the Win32 overlay features — click-through, cursor tracking, tray
icon, global hotkeys and fullscreen auto-pause — are Windows-only.

| | Windows 11 | macOS | Linux (X11 / Wayland) |
| --- | --- | --- | --- |
| `cargo build --release`, `cargo test` | yes | yes | yes |
| Pets appear, roam, nap, play with each other | yes | yes | yes |
| Cursor tracking (petting, dragging, laser, following) | yes | no | no |
| Click-through empty pixels | yes | no | no |
| Tray icon + menu, global hotkeys | yes | no | no |
| Fullscreen auto-pause, window perching | yes | no | no |

The macOS and Linux targets are compile-checked from the Windows dev machine with
`cargo clippy --target aarch64-apple-darwin --all-targets` and
`cargo clippy --target x86_64-unknown-linux-gnu --all-targets` (zero warnings); the 78 unit
tests are OS-agnostic and never open a window.

### macOS

1. Install the Xcode command line tools (linker) and Rust 1.85+:
   ```sh
   xcode-select --install
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
2. Build and run:
   ```sh
   cd paws-on-screen
   cargo test
   cargo build --release
   ./target/release/paws-on-screen
   ```

Nothing else is needed: `winit` uses AppKit and `softbuffer` uses Core Graphics, both part
of the system.

### Linux

1. Install a Rust toolchain (1.85+) and a C compiler/linker:
   - Debian / Ubuntu: `sudo apt install build-essential`
   - Fedora: `sudo dnf install gcc`
   - Arch: `sudo pacman -S base-devel`
2. No X11/Wayland `-dev` packages are needed to compile: the windowing backends are opened
   with `dlopen` at runtime. To actually open the window you need a running X11 session or
   Wayland compositor with the usual client libraries (`libx11`, `libxcb`, `libxkbcommon`,
   `libwayland-client`; on Debian/Ubuntu `sudo apt install libx11-6 libxcb1 libxkbcommon0
   libwayland-client0`).
3. Build and run:
   ```sh
   cd paws-on-screen
   cargo test
   cargo build --release
   ./target/release/paws-on-screen
   ```

`Cargo.toml` enables the Linux backends (`winit` features `x11`, `wayland`,
`wayland-dlopen`; `softbuffer` features `x11`, `x11-dlopen`, `wayland`, `wayland-dlopen`).
They are no-ops on Windows and macOS, and the Windows-only crates (`windows`, `tray-icon`,
`muda`, `global-hotkey`) are gated under `[target.'cfg(windows)'.dependencies]`.

### What the preview build does

On macOS and Linux, `src/platform/fallback.rs` and `src/tray/fallback.rs` stand in for the
Win32 overlay and tray. The event loop, fixed 60 Hz simulation, renderer, softbuffer
surface, config file and frame pacing are the same code as on Windows, so the pets roam,
nap, chase critters, play with toys and socialise on a transparent always-on-top window
sized to your primary monitor. Because the fallback cannot query the global cursor or shape
the window:

- pets ignore the mouse (no petting, dragging, laser or cursor-following) and never perch;
- there is no tray icon, menu or global hotkeys, and the fullscreen pause is disabled;
- the window is a normal top-level window that covers the desktop while it runs. Focus it
  and press `Esc`, or press `Ctrl+C` in the terminal, to quit.

For the real desktop-pet experience, build on Windows 11.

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
remaining ones still work.

## Tray menu

Right-click (or click) the tray icon:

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

```
%APPDATA%\PawsOnScreen\PawsOnScreen\config\config.toml
```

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

The tray icon is a 16x16 ASCII cat face in `src/tray/windows.rs` (`ICON_FACE`), scaled 2x
at runtime into a 32x32 RGBA icon.

### Tune the behaviour

| What | Where |
| --- | --- |
| Personality ranges (curiosity, sleepiness, energy, clinginess) | `src/sim/pet.rs` → `Personality::random` |
| Legal state transitions | `src/sim/pet.rs` → `PetState::can_transition_to` |
| Speeds, think timers, critter spawner, social AI, petting rules | `src/sim/world.rs` |
| Ball/treat physics (gravity, restitution, friction, lifetimes) | `src/sim/toy.rs` |
| Critter flight, wobble and lifetimes | `src/sim/critter.rs` |
| Frame pacing (30 / 10 / 0 FPS), perch polling, fullscreen polling | constants at the top of `src/main.rs` |
| Tray menu labels and check marks | `src/tray/windows.rs` and `src/tray.rs` |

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
    fallback.rs      preview overlay for macOS/Linux (window metrics only; no click-through,
                     cursor polling, window enumeration or fullscreen detection)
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
  tray.rs            OS-agnostic tray actions/menu ids + Windows tray/hotkey wiring
  tray/
    windows.rs       tray-icon + muda menu + global-hotkey registration
    fallback.rs      no-op tray for non-Windows builds
```

**Frame loop.** The simulation steps at a fixed 60 Hz with an accumulator. The renderer
composes into a full-screen `u32` frame (`0x00RRGGBB`, key colour `0x00010203`); the Win32
overlay converts that key to transparent via `SetLayeredWindowAttributes(LWA_COLORKEY)`.
Each frame the renderer reports small dirty rectangles per drawn item; the event loop
merges them with the previous frame's boxes and hands only those to
`softbuffer::Buffer::present_with_damage`, so a few 32x32-base sprites cost a few thousand
pixels of GDI blitting instead of a full 1920x1080 surface copy.

**Pacing.** 30 FPS while pets are active, 10 FPS when everyone is asleep and nothing else
moves (`World::is_quiet`), and 0 FPS (no timer, no simulation, no rendering) while hidden
or paused for a fullscreen foreground window. A fullscreen pause re-checks the foreground
window every 400 ms; a user-hidden overlay sleeps until a tray/hotkey event wakes it.

**Click-through.** Every frame the cursor is sampled with `GetCursorPos` +
`GetAsyncKeyState`. `World::wants_pointer_capture` decides whether the cursor is over a
pet/toy or a drag is active; only then is `WS_EX_TRANSPARENT` cleared. The window never
activates (`WS_EX_NOACTIVATE`, `SW_SHOWNOACTIVATE`, `SWP_NOACTIVATE`), so clicking a pet
does not pull focus from your editor.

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

## Notes

- Target is Windows 11. macOS and Linux build the same simulation and renderer against a
  preview overlay and no-op tray (see
  [Building on other operating systems](#building-on-other-operating-systems)); the Win32
  overlay, tray and hotkeys are Windows-only.
- Single instance: a named mutex (`Local\PawsOnScreen.SingleInstance.v1`) makes a second
  launch exit immediately.

## License

MIT
