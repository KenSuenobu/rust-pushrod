---
sidebar_position: 4
title: The Showcase in the browser (experimental)
description: An experimental WebAssembly build of the Pushrod Showcase, on SDL2 through Emscripten, and what differs in a browser.
---

# The Showcase in the browser (experimental)

The [Pushrod Showcase](../guides/showcase.md) also builds for the web: `pushrod-showcase` compiled for `wasm32-unknown-emscripten` runs on the SDL2 backend through [Emscripten](https://emscripten.org), in a browser tab. It's the quickest way to try Pushrod without installing Rust or SDL.

**[Try Pushrod in your browser](pathname:///showcase/)**

:::warning Experimental

WebAssembly is an **experimental** target. This build shows the path works; it isn't a promise of support. Applications are still built for the desktop: see [Installation](../getting-started/installation.md).

:::

Chassis, the form designer, builds for the browser too: see [Chassis in the browser](../chassis/in-the-browser.md).

## On the documentation site

The documentation site serves the web build at [`/showcase/`](pathname:///showcase/). It is built from the newest release tag (`vX.Y.Z`), not from the latest commit, so it shows what has been released.

The **Documentation site** workflow (`.github/workflows/docs.yml`) checks out that tag, runs `scripts/build_web_showcase.sh`, and copies the page into the site's `showcase/` folder. It runs on every push and pull request; only `main` publishes. A release is tagged after the run for its merge has started, so the **Release** workflow starts it once more after tagging. If the Showcase fails to build, the site isn't published and the previous one stays up.

```mermaid
flowchart LR
    P[Push to main] --> D[Documentation site workflow]
    R[Release workflow] -->|publishes, tags vX.Y.Z| T[Newest release tag]
    R -->|starts again| D
    T -->|build_web_showcase.sh| D
    D --> I[pushrod-docs image: site, /api/, /showcase/]
```

## What differs in the browser

The browser build runs the same pages as the desktop. Where a page behaves differently, a blue note under its description says so (the `web` feature turns these notes on):

| Topic | In the browser | Page with the note |
| --- | --- | --- |
| Files | No native file chooser and no files from your computer. Pushrod's own chooser browses the page's in-memory file system. | **File Chooser** |
| Windows | One window, drawn in the page's canvas. Dialogs work, as they are drawn inside it, but no second operating system window opens. | **Dialogs and Alerts** |
| Clipboard | Cut, Copy and Paste use a clipboard inside the page. The Source view's **Copy** button also writes to the browser's clipboard. | **Text Field**, **Text Area** |
| System preferences | The system's display preferences (dark appearance, high contrast, reduced motion, text size) aren't passed on; only the page's check boxes change them. | **System Preferences** |
| Remembered state | Divider positions and the last page are remembered only until the page is reloaded. | **Split View** |

The browser may refuse the **Copy** button's write to its clipboard (Safari allows it only right after a click); the code is still on the page's own clipboard.

## Building it

You need the [Emscripten SDK](https://emscripten.org/docs/getting_started/downloads.html), installed and activated so `emcc` is on the `PATH`, and the Rust target:

```sh
rustup target add wasm32-unknown-emscripten
```

Then, from the repository root:

```sh
scripts/build_web_showcase.sh
```

The script first builds Emscripten's FreeType and HarfBuzz ports (built during the link instead, SDL2_ttf's port can stop on Emscripten's cache lock), then runs

```sh
cargo build -p pushrod-showcase --release --target wasm32-unknown-emscripten --no-default-features --features web
```

and gathers the page in `target/web-showcase` (or the folder given as its argument):

| File | What it is |
| --- | --- |
| `index.html` | The page, from `pushrod-showcase/web/index.html`: the canvas, the experimental note, and the list of differences. |
| `pushrod-showcase.js` | Emscripten's loader. |
| `pushrod-showcase.wasm` | The Showcase, with the repository's `assets` folder (the pictures some pages show) embedded in the page's file system. |

Browsers don't run WebAssembly from a `file://` address, so serve the folder over HTTP to try it:

```sh
python3 -m http.server -d target/web-showcase
```

and open `http://localhost:8000` in Chrome, Firefox or Safari. **Click the Showcase** to give it the keyboard.

## How it works

- **The `web` feature** of `pushrod-showcase` turns on SDL2 and the browser notes (`pushrod-showcase/src/web.rs`). On the desktop, `cargo test -p pushrod-showcase --features web` tests the notes.
- **The build script** (`pushrod-showcase/build.rs`) links the Emscripten ports of SDL2, SDL2_ttf and SDL2_image (`-sUSE_SDL=2`, `-sUSE_SDL_TTF=2`, `-sUSE_SDL_IMAGE=2`) when the target is Emscripten, and embeds the `assets` folder.
- **The loop.** A browser tab can't block: while Rust waits for input, the tab draws nothing and takes no input. So in the browser, `main` opens the window and hands it to the browser's main loop with `emscripten_set_main_loop_arg`, which calls `Application::step` once per animation frame. On Emscripten, a pass of `step` only polls for input and never sleeps; elsewhere it's unchanged. Pushrod's public API doesn't change.
- **The clipboard.** SDL2's Emscripten port keeps the clipboard inside the page. The Source view's **Copy** button also calls the browser's `navigator.clipboard.writeText` through `emscripten_run_script`, with the code escaped as a JavaScript string.

```mermaid
flowchart LR
    M[main] -->|Application::new, open_window| A[Application]
    M -->|emscripten_set_main_loop_arg| B[Browser main loop]
    B -->|each animation frame| S[Application::step]
    S -->|poll, never wait| SDL[SDL2 Emscripten port]
    S --> C[Canvas]
    K[Copy button] -->|set_clipboard_text| P[Page's clipboard]
    K -->|emscripten_run_script| N[navigator.clipboard]
```

## In CI

The **Web Showcase** job in `.github/workflows/ci.yml` installs the Emscripten SDK and the Rust target, tests the browser notes on the desktop, runs `scripts/build_web_showcase.sh`, and keeps the page as the `web-showcase` artifact. Download it from the job's run and serve it as above.
