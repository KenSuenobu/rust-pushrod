---
sidebar_position: 2
title: Installation
description: What Pushrod needs, how to add it to a project, and the Cargo features that change how SDL2 is built.
---

# Installation

Pushrod needs Rust 1.100 or newer (edition 2024) and three system libraries: SDL2, SDL2_ttf, and SDL2_image. Follow the step-by-step guide for your platform:

| Platform | Guide | Libraries come from |
|---|---|---|
| Linux | [Installing on Linux](./installation-linux.md) | `apt` or `dnf` |
| macOS | [Installing on macOS](./installation-macos.md) | Homebrew |
| Windows | [Installing on Windows](./installation-windows.md) | The SDL2 development zips (MSVC) |

Each guide ends with a check: it runs the `base` example from the repository. If that example opens a window, everything Pushrod needs is installed.

```mermaid
flowchart LR
  rust[Install Rust 1.100+] --> libs[Install SDL2, SDL2_ttf, SDL2_image]
  libs --> env[Point the linker at the libraries]
  env --> check[cargo run -p pushrod-sdl2 --example base]
```

## Adding Pushrod to a project

Pushrod is the core, the widgets, and a backend to run on:

| Crate | What it contains |
|---|---|
| `pushrod` | The core: the engine, the widget tree and IDs, events, input types, the `Backend` and `Painter` traits, the `paint` helpers, and the headless test backend. It has no SDL dependency and contains no widgets except the window's root. |
| `pushrod-widgets` | The standard widgets: buttons, text, boxes, panels, and the rest of the widget set. Simple and flat, per the [design philosophy](../design-philosophy.md). It depends on `pushrod` only. |
| `pushrod-sdl2` | The SDL2 [backend](../platforms/backends.md): the window, input, GPU textures, and text drawing. |
| `pushrod-sdl3` | The same on SDL3. Use it instead of `pushrod-sdl2`; see [SDL3 instead of SDL2](#sdl3-instead-of-sdl2). |

Most applications use three of them: the core, the widgets, and one backend crate. A different widget library can extend or replace `pushrod-widgets`; see [Widget libraries](../concepts/widget-libraries.md).

### Install from crates.io

The crates are published to [crates.io](https://crates.io/crates/pushrod) with matching versions, so use the same version for all of them:

```toml
[dependencies]
pushrod = "1.0"
pushrod-widgets = "1.0"
pushrod-sdl2 = "1.0"
```

Or add them from the command line:

```bash
cargo add pushrod pushrod-widgets pushrod-sdl2
```

The API reference for each crate is on docs.rs: [`pushrod`](https://docs.rs/pushrod), [`pushrod-widgets`](https://docs.rs/pushrod-widgets), [`pushrod-sdl2`](https://docs.rs/pushrod-sdl2), [`pushrod-sdl3`](https://docs.rs/pushrod-sdl3). What changed in each release is in [`CHANGELOG.md`](https://github.com/KenSuenobu/rust-pushrod/blob/main/CHANGELOG.md).

### Use the latest code from GitHub

To try changes that are not released yet, depend on the repository instead:

```toml
[dependencies]
pushrod = { git = "https://github.com/KenSuenobu/rust-pushrod" }
pushrod-widgets = { git = "https://github.com/KenSuenobu/rust-pushrod" }
pushrod-sdl2 = { git = "https://github.com/KenSuenobu/rust-pushrod" }
```

Your application does not depend on the `sdl2` crate; `pushrod-sdl2` does.

## Features

Every optional feature is off by default, except `bundled` in `pushrod-sdl3`. `pushrod-widgets` and the backends pass `parley`, `accesskit` and `locale` on to `pushrod`, so enabling one on the crate you use is enough.

| Feature | Crates | What it does | What it costs |
|---|---|---|---|
| `parley` | `pushrod`, `pushrod-widgets`, both backends | Lays out text with Parley and rasterizes glyphs with swash instead of SDL2_ttf: shaping, bidirectional text, line breaking, and font fallback. docs.rs documents it. | Adds the `parley` and `swash` crates (and their dependencies), which lengthens the build |
| `accesskit` | `pushrod`, `pushrod-widgets`, both backends | Converts accessibility updates to AccessKit trees (`AccessUpdate::to_accesskit`). | Adds the `accesskit` crate |
| `locale` | `pushrod`, `pushrod-widgets`, both backends | Writes and reads numbers and dates in every locale's form with ICU4X (`1.234,56` and `24.11.2026` in `de-DE`). Without it, English (United States) formats are used; Pushrod's own text is translated either way. See [Localization](../guides/localization.md). | Adds the ICU4X crates `icu_decimal`, `icu_datetime`, `icu_calendar` and `icu_locale_core`, with their compiled locale data |
| `bundled` | `pushrod-sdl2` | Compiles SDL2 from source. | CMake, a C compiler, and a longer first build |
| `bundled` (default) | `pushrod-sdl3` | Compiles SDL3, SDL3_ttf, and SDL3_image from source and links them into the executable. | CMake, a C compiler, and a longer first build |
| `static-link` | `pushrod-sdl2` | Links SDL2 statically. | Static builds of the libraries; not with `bundled` |

CI keeps every feature working. On each pull request it checks each feature alone (`cargo hack --each-feature`), runs the tests for every pair of features (`cargo hack --feature-powerset --depth 2`), builds with the lowest dependency versions each `Cargo.toml` allows (`cargo update -Z direct-minimal-versions`), and builds the docs the way docs.rs does (`--features parley` and `--cfg docsrs`). Run the same checks yourself with [cargo-hack](https://github.com/taiki-e/cargo-hack) installed.

```mermaid
flowchart LR
  pr[Pull request] --> alone[Each feature alone: check]
  pr --> pairs[Every pair of features: test]
  pr --> minimal[Lowest dependency versions: check]
  pr --> docsrs[docs.rs settings: doc build]
```

## Cargo features of `pushrod-sdl2`

| Feature | What it does | What the build machine needs |
|---|---|---|
| *(none)* | Links the system SDL2, SDL2_ttf, and SDL2_image. | The three libraries, from the platform guide |
| `bundled` | Compiles SDL2 from source instead of using the system SDL2. | CMake and a C compiler, plus SDL2_ttf and SDL2_image from the system |
| `static-link` | Links SDL2, SDL2_ttf, and SDL2_image into your executable instead of loading them at run time. | Static builds of all three libraries on the system. Not with `bundled`: see below |
| `parley` | Lays out text with Parley and rasterizes glyphs with swash. | Nothing extra |
| `locale` | Number and date formats for every locale, from ICU4X. | Nothing extra |

### Building SDL2 from source: the `bundled` feature

Enable `bundled` and Cargo compiles SDL2 from source instead of using the system library:

```toml
[dependencies]
pushrod = "1.0"
pushrod-widgets = "1.0"
pushrod-sdl2 = { version = "1.0", features = ["bundled"] }
```

CI builds `pushrod-sdl2` this way on macOS and Windows on every pull request.

Don't combine `bundled` with `static-link`. With both enabled, the `sdl2-sys` 0.38 crate links SDL2 only and leaves out SDL2_ttf and SDL2_image, so the build stops with undefined `TTF_` and `IMG_` symbols.

With CMake 4 or newer, set `CMAKE_POLICY_VERSION_MINIMUM=3.5` before building. The SDL2 source that `bundled` compiles declares an older CMake minimum, which CMake 4 otherwise rejects with *Compatibility with CMake < 3.5 has been removed*. To set it for every build of the project, add it to `.cargo/config.toml`:

```toml
[env]
CMAKE_POLICY_VERSION_MINIMUM = "3.5"
```

:::caution[`bundled` is not yet self-contained]
`bundled` covers SDL2 only. The `sdl2` crate doesn't build SDL2_ttf or SDL2_image from source, so you still install those from the system. The system SDL2_ttf and SDL2_image are themselves linked against the system SDL2, so on macOS and Windows a `bundled` build still loads a system SDL2 at run time. Until Pushrod draws text and decodes images without SDL2_ttf and SDL2_image (a follow-up to [10.6 (#134)](https://github.com/KenSuenobu/rust-pushrod/issues/134)), installing all three libraries from your platform guide is the simplest route.
:::

:::note
`pushrod-sdl2` uses the `sdl2` crate's 0.38 series. Version 0.39.0 doesn't compile with the `unsafe_textures` feature that Pushrod needs, so stay on 0.38 if you also depend on `sdl2` directly.
:::

## SDL3 instead of SDL2

To run on SDL3, depend on `pushrod-sdl3` in place of `pushrod-sdl2` and start the application with `pushrod_sdl3::run`; see [SDL2 or SDL3](../platforms/backends.md#sdl2-or-sdl3) for what differs.

```toml
[dependencies]
pushrod = "1.0"
pushrod-widgets = "1.0"
pushrod-sdl3 = "1.0"
```

You install no SDL library, on the build machine or the user's: Cargo compiles SDL3, SDL3_ttf, and SDL3_image and links them into your executable. The first build takes a few minutes longer. It needs:

| Platform | Install |
|---|---|
| Ubuntu/Debian | `sudo apt install build-essential cmake pkg-config libx11-dev libxext-dev libxcursor-dev libxi-dev libxfixes-dev libxrandr-dev libxss-dev libxtst-dev libxkbcommon-dev libwayland-dev libdecor-0-dev libegl-dev libgl-dev libdbus-1-dev libibus-1.0-dev` |
| macOS | The Xcode command line tools, and `brew install cmake` |
| Windows | Visual Studio Build Tools with *Desktop development with C++*, which includes CMake |

On Linux, SDL3 supports what it finds headers for: without `libibus-1.0-dev` and `libdbus-1-dev`, for example, the program builds but has no IBus input method.

If the system has SDL3, SDL3_ttf, and SDL3_image, link them instead:

```toml
pushrod-sdl3 = { version = "1.0", default-features = false }
```

## Running the examples

```bash
git clone https://github.com/KenSuenobu/rust-pushrod
cd rust-pushrod
cargo run -p pushrod-sdl2 --example base
```
