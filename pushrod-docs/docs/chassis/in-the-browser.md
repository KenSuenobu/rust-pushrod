---
sidebar_position: 1.3
title: Chassis in the browser (experimental)
description: An experimental WebAssembly build of Chassis — design forms in a page with nothing installed, try them with Try It, and what differs from the desktop.
---

# Chassis in the browser (experimental)

Chassis also builds for the web: the same program, compiled for `wasm32-unknown-emscripten`, runs in a browser tab on the SDL2 backend through [Emscripten](https://emscripten.org). You design forms, edit resources, and write handlers as on the desktop, with nothing installed.

:::warning Experimental

WebAssembly is an **experimental** target. A project made in the page is kept in its memory only: **it is lost when you close or reload the page**. To keep projects and build programs, [install Chassis](./overview.md#installing-chassis).

:::

![Chassis in a browser page: the menu bar, the toolbar with Try It where the desktop has Run, the project drawer and the palette on the left, a form with a label and a selected button in the middle, and the inspector on the right. The Run menu is open: Try It is enabled, Stop is gray, and its tooltip reads Not in a browser: it has no Rust compiler, so no program runs here to stop](/img/screenshots/chassis-web-reasons.png)

## Design and try a form

1. Click **New**, type a name such as `hello`, and click **Save**. The project goes in `/home/user`, in the page's memory.
2. Drag a **Label** and a **Button** from the palette onto the form.
3. Double-click the button and type the handler's code in the **Code** tab.
4. Press **F5**, or click **Try It**.

**Try It** takes the place of **Run**. A browser has no Rust compiler, so instead of building the program it shows the open form over the designer, with live widgets: type in its fields, press Tab, choose from its lists. Your handlers don't run; they do once the project is built on a computer. **Close** or Escape goes back to the designer, and so does a button of the form that closes a dialog. **Form ▸ Preview** does the same.

![Try It: a dialog titled Try It: MainWindow over the designer, holding the form with its label and button; below it, Handlers run once the project is built, and a Close button](/img/screenshots/chassis-web-try-it.png)

## What differs from the desktop

A command that can't work in a page is disabled, never missing, and its tooltip says why. The [command palette](./keyboard-shortcuts.md) lists it under **Not in a browser**.

| Topic | In the browser |
|---|---|
| **Run** (F5) | Becomes **Try It**: the form in the page, without its handlers. |
| **Stop** | Disabled: no program runs here. |
| **Package as Flatpak** | Disabled: a page can't start the programs that build it. |
| **Quit** | Disabled: close the tab instead. |
| **SDL2** and **SDL3** | Still chosen here. The choice is kept in the project's `Cargo.toml`, for when it is built. |
| **Tools ▸ Assistant** | Disabled: a page can't let other programs connect, and has no keychain for an API key. The inspector's **Assistant** tab stays closed and says so in the status bar. |
| Projects | In the page's memory, until it is closed or reloaded. |
| Files | Pushrod's file chooser shows the page's own files, not your computer's. |
| Clipboard | Cut, Copy, and Paste work inside the page. |
| Git marks in the project drawer | Not shown. |
| rust-analyzer in the Code tab | Not started. Highlighting is the desktop's. |

## The same generated code

The same project gives **byte for byte the same code** in the browser and on the desktop, since the same Rust generates it. That includes the layout: Chassis lays out what it generates as `rustfmt` does, but with its own code, because a page can't start `rustfmt`. The rules are in [Code generation rules](./projects-and-resources.md#code-generation-rules).

## Building it

You need the [Emscripten SDK](https://emscripten.org/docs/getting_started/downloads.html), installed and activated so `emcc` is on the `PATH`, and the Rust target:

```sh
rustup target add wasm32-unknown-emscripten
```

Then, from the repository root:

```sh
scripts/build_web_chassis.sh
```

It gathers the page in `target/web-chassis` (or the folder given as its argument) and reports the size of the download, compressed as a web server sends it. The goal is at most 10 MB; it is about 5 MB.

| File | What it is |
|---|---|
| `index.html` | The page, from `chassis/web/index.html`: the canvas and the list of differences. Chassis takes the size the page gives it. |
| `chassis.js` | Emscripten's loader. |
| `chassis.wasm` | Chassis, with its fonts and icons inside. |

Browsers don't run WebAssembly from a `file://` address, so serve the folder over HTTP:

```sh
python3 -m http.server -d target/web-chassis
```

and open `http://localhost:8000` in Chrome, Firefox, or Safari. **Click Chassis** to give it the keyboard.

With [Node.js](https://nodejs.org), check that the build generates the same code as the desktop:

```sh
node scripts/check_web_chassis.mjs
```

It runs `chassis generate` inside the WebAssembly program for each example project and compares the result with the checked-in files.

## How it works

- **The `web` feature** of `pushrod-chassis` turns on what a page shows (`chassis/src/web.rs`). It works on the desktop too, so `cargo test -p pushrod-chassis --features web --test web` takes the [60-second test](./sixty-seconds.md)'s design steps in the window a page has.
- **The build script** (`chassis/build.rs`) links Emscripten's ports of SDL2, SDL2_ttf, and SDL2_image.
- **The loop** is the browser's: `main` opens the window and hands it over, and each animation frame runs one pass that never waits.
- **Left out** on Emscripten: everything that needs a thread, a socket, another program, or the system keychain.

```mermaid
flowchart LR
    M[main] -->|open the window| R[web::run]
    R -->|emscripten_set_main_loop_arg| B[Browser main loop]
    B -->|each animation frame| S[Application::step]
    S --> C[Canvas]
    S --> D[Designer, inspector, Code tab]
    D -->|Save| G[Code generation and layout]
    G --> F[The page's in-memory files]
    D -->|Try It| T[The live form in the page]
```

## In CI

The **Web Chassis** job in `.github/workflows/ci.yml` runs the tests above, builds the page, writes the size of the download in the job's summary, compares the generated code with the checked-in projects, and keeps the page as the `web-chassis` artifact.
