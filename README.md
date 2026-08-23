# JaduPC 3-in-1 — Welcome App

A fullscreen, six-slide onboarding flow built with [GPUI](https://gpui.rs/),
the Rust UI framework from the Zed team.

## Slides

1. **Welcome** — hero copy, mode chips, "Get started" / "Skip tour"
2. **Desktop Mode** — background art only
3. **Gaming Mode** — background art only
4. **Smart TV Mode** — background art only
5. **Hotkeys** — controller diagram + keyboard/gamepad hotkey chips
   (mirrors the "Controller Button Layout" mockup)
6. **Finish** — confirmation + "Go to 3-in-1 home screen"

Navigate with the **Back / dot progress / Next → Done** bar at the bottom
of every slide, or jump straight to the end with **Skip tour** on slide 1.

## Project layout

```
jadupc-welcome/
├── Cargo.toml
├── README.md
├── src/
│   └── main.rs
└── assets/
    ├── backgrounds/
    │   ├── welcome.png
    │   ├── desktop.png
    │   ├── gaming.png
    │   ├── tv.png
    │   ├── hotkeys.png
    │   └── finish.png
    └── icons/
        └── controller.png
```

### Swapping in real art

The six background PNGs and the controller icon shipped here are
**placeholders** (gradient art generated with Pillow) so the app runs
out of the box. Replace any file in `assets/backgrounds/` or
`assets/icons/` with your own image **of the same filename** and
restart — no rebuild needed, since assets are read from disk at
startup rather than compiled into the binary (see `FsAssets` in
`main.rs`). Any raster format the `image` crate supports works
(PNG, JPEG, WebP, GIF).

If you rename a file, update the matching `background_path()` (or the
`img("icons/controller.png")` call in `render_hotkeys`) in `main.rs`.

## Fullscreen

The app opens directly into fullscreen — `WindowOptions::window_bounds`
is set to `WindowBounds::Fullscreen(...)`, not `Windowed`. This is meant
to run as a kiosk-style onboarding screen. If you want a resizable
windowed app instead for development, swap that one line for
`WindowBounds::Windowed(bounds)`.

## Scaling on 2K / 4K displays

GPUI already renders crisply on HiDPI panels — it multiplies logical
`px` by the platform's device scale factor automatically. What it
doesn't do on its own is keep the *layout* visually consistent across
very different fullscreen resolutions (a 320px-wide button is tiny on
a 4K panel and looming on 1080p).

To handle that, the whole UI is built out of `rems()` instead of raw
`px`, and `apply_responsive_scale()` sets the window's base rem size
proportional to its logical width every frame, using 1920×1080 as the
design baseline (see `BASE_REM_PX` / `BASE_DESIGN_WIDTH` in
`main.rs`). The result: the composition looks the same on a 1080p,
1440p, or 4K fullscreen display — just sharper on higher-resolution
ones.

## Building on Linux

GPUI renders natively (no browser/Electron), so it links against your
system's GPU and windowing libraries.

```bash
# Rust toolchain, if you don't have it — GPUI needs a recent stable
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup default stable

# Debian/Ubuntu — native deps GPUI needs to build & run
sudo apt-get update && sudo apt-get install -y \
    build-essential curl pkg-config libssl-dev \
    libx11-dev libxkbcommon-dev libxkbcommon-x11-dev \
    libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libasound2-dev libfontconfig1-dev mesa-vulkan-drivers
```

Package names shift over time and vary by distro — if `cargo build`
fails on a missing native library, check Zed's own dependency-install
script for your platform (it's kept up to date since GPUI ships as
part of that repo):
https://github.com/zed-industries/zed/tree/main/script

Then build and run:

```bash
cd jadupc-welcome
cargo run --release
```

Press the window's close control (or click **Done** on the final
slide) to exit.

## Notes / troubleshooting

- **`gpui` and `gpui_platform` track `branch = "main"`** since neither
  has crates.io releases yet. That means the API can and does shift
  between builds (we already hit two such breaks while building this:
  `Application::new()` → `gpui_platform::application()`, and windowing
  code moving into its own crate). If a fresh `cargo build` breaks
  after a `cargo update`, that's almost always why. Pin both to a
  known-good commit (`rev = "<sha>"` in `Cargo.toml`) once it compiles
  cleanly for you, and only bump deliberately.
- If `.rounded(...)`, `.w(...)`, `.h(...)`, `.gap(...)`, `.p(...)` etc.
  ever fail to compile against a newer GPUI, the fix is almost always
  swapping the generic call for the equivalent preset method (e.g.
  `.rounded(rems(0.75))` → `.rounded_lg()`) — GPUI's styling API is a
  Tailwind-style DSL and both forms coexist.
- The hero art is placeholder gradient/vector art, not photography —
  see "Swapping in real art" above.
