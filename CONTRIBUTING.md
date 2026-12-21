# Contributing to PawsOnScreen

Thank you for helping make PawsOnScreen better! Contributions of bug fixes,
platform testing, animations, breeds, and docs are always welcome.

## Development Setup

Requirements:
- Stable **Rust 1.92+** (`rustup update stable`)
- On Linux: a C linker (`build-essential` / `gcc` / `base-devel`). No GTK or `-dev` packages are required.
- On macOS: Xcode command line tools (`xcode-select --install`).

## Before Opening a PR

Run the same checks enforced by CI:

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
cargo build --release --locked
```

If you touch platform code, please note which OS/desktop environment you tested on
(Windows 11, X11, XWayland, pure Wayland, macOS Intel/Apple Silicon).

## Adding a Breed

1. Add a palette table in `src/render/sprites.rs` with a complete 3D shading ramp
   (`o`, `k`, `s`, `b`, `d`, `t`, `f`, `a`, `i`) — never equal to `TRANSPARENT_KEY_RGB` (`0x0001_0203`).
2. Append the display name in `src/sim/pet.rs` (`CAT_BREED_NAMES` / `DOG_BREED_NAMES`).
3. Run `cargo test` — the palette coverage, distinctness, and collision tests will verify it automatically.

## Security Issues

See [SECURITY.md](SECURITY.md) — please report security issues privately instead of opening a public issue.
