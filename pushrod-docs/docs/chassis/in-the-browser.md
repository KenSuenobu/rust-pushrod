---
sidebar_position: 1.3
title: Chassis in the browser (experimental)
description: An experimental WebAssembly build of Chassis — design forms in a page with nothing installed, keep projects in the browser, download them to build, and what differs from the desktop.
---

# Chassis in the browser (experimental)

Chassis also builds for the web: the same program, compiled for `wasm32-unknown-emscripten`, runs in a browser tab on the SDL2 backend through [Emscripten](https://emscripten.org). You design forms, edit resources, and write handlers as on the desktop, with nothing installed.

:::warning Experimental

WebAssembly is an **experimental** target. Projects are kept in your browser's storage on this computer, and **the browser may clear it**: use [Download Project](#take-a-project-home) for a copy of your own. To build programs, [install Chassis](./overview.md#installing-chassis).

:::

![Chassis in a browser page: the menu bar, the toolbar with Try It where the desktop has Run, the project drawer and the palette on the left, a form with a label and a selected button in the middle, and the inspector on the right. The Run menu is open: Try It is enabled, Stop is gray, and its tooltip reads Not in a browser: it has no Rust compiler, so no program runs here to stop](/img/screenshots/chassis-web-reasons.png)

## Design and try a form

1. Click **New**, type a name such as `hello`, and click **Save**. The project goes in `/home/user`, a folder [the browser keeps](#your-projects-stay-in-the-browser).
2. Drag a **Label** and a **Button** from the palette onto the form.
3. Double-click the button and type the handler's code in the **Code** tab.
4. Press **F5**, or click **Try It**.

**Try It** takes the place of **Run**. A browser has no Rust compiler, so instead of building the program it shows the open form over the designer, with live widgets: type in its fields, press Tab, choose from its lists. Your handlers don't run; they do once the project is built on a computer. **Close** or Escape goes back to the designer, and so does a button of the form that closes a dialog. **Form ▸ Preview** does the same.

![Try It: a dialog titled Try It: MainWindow over the designer, holding the form with its label and button; below it, Handlers run once the project is built, and a Close button](/img/screenshots/chassis-web-try-it.png)

## Your projects stay in the browser

Close the tab, open the page again, and Chassis comes back with your project: the same form, the same tab, and the edits you hadn't saved. You don't have to do anything for it.

![Chassis in a browser with the File menu open: New, New from Template, Open, Open Recent, New Form from Struct, Import Form, Save, Download Project, and Quit, which is gray. The toolbar has Download Project after Save, and the status bar reads Kept in this browser](/img/screenshots/chassis-web-kept.png)

- **As you work**, Chassis copies each change to the browser's storage, usually within a second. The status bar says where the project is:

| Status bar | What it means |
|---|---|
| **Kept in this browser** | The latest changes are in the browser's storage. |
| **Not kept yet** | They are still being copied. If you close the tab now, the browser asks first. |
| **Not kept: use Download Project** | The browser refuses, for example because its storage is full. The line above the window says why. Or the project is outside `/home/user`, the only folder the browser keeps. Download the project before you close the page. |

- **Edits you haven't saved** are kept as a draft, even code that doesn't compile yet. **Save** still does what it does on the desktop: it writes the project's files and generates its code.
- **File ▸ Open Recent** lists the projects kept here, by name, up to 24 of them.
- **Nothing is uploaded.** The page has no server that takes projects. Its content security policy lets it connect only to the site it came from, to load Chassis itself.

### When the browser clears its storage

The storage belongs to the browser, not to you:

- A **private window** loses it when you close the window.
- **Clearing the site's data** in the browser's settings deletes every project. This is also the only way to delete a project from the browser for now.
- A browser may clear a site's storage when **space runs low**, or when you haven't visited for a while. Chassis asks the browser not to, once you have a project; the line above the window says so if the browser agrees.
- The projects belong to **this browser, on this computer, at this address**. Another browser, or another address for the same page, has its own.

So after 30 minutes of changes without a download, once you stop typing, Chassis offers one. **Later** asks again after another 30 minutes.

![An alert over the window: Download contacts? The browser may clear its latest changes. Download a copy to keep. The buttons are Download and Later](/img/screenshots/chassis-web-reminder.png)

### One tab at a time

Two tabs would overwrite each other's projects, so only one runs Chassis. A second tab says that Chassis is open in another, and starts when you close the first.

## Take a project home

**File ▸ Download Project**, or its button in the toolbar, saves the project and downloads it as a zip, such as `hello.zip`. On a computer with [Rust and SDL2](../getting-started/installation.md):

1. Unpack the zip into a folder of its own.
2. Open a terminal in the folder, and run `cargo run`.

The project builds as it is, and desktop Chassis opens the same folder with **File ▸ Open**. If the project can't be saved, for example because its code has a syntax error, Chassis says why and downloads nothing.

To bring a project back, click **Open** and choose its zip, or **drop the zip** on the page. Any zip of a Chassis project works, also one you made with your computer's **Compress**. A zip never replaces a project kept in the browser: with the name `hello` taken, the new one becomes `hello-2`. Chassis checks the whole zip first, and [refuses](./project-storage.md#a-whole-project-as-a-zip) one that is damaged, too large, or not a project. Leave the `target` folder out of a zip you make: it can be larger than the limit.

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
| Projects | [In the browser's storage](#your-projects-stay-in-the-browser), unsaved edits included. |
| **Open** | Takes a project's zip from your computer. **Open Recent** opens the projects kept here. |
| **Download Project** | Only here: [the project as a zip](#take-a-project-home). |
| Other files | Pushrod's file chooser, such as **New**'s, shows the page's own files, not your computer's. |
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

It gathers the page in `target/web-chassis` (or the folder given as its argument) and reports the size of the download, compressed as a web server sends it. The goal is at most 10 MB; it is about 6 MB.

| File | What it is |
|---|---|
| `index.html` | The page, from `chassis/web/index.html`: the canvas and the list of differences. Chassis takes the size the page gives it. |
| `projects.js` | Keeps the projects, from `chassis/web/projects.js`: copies them to and from the browser's storage, and takes and gives zips. |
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
- **The build script** (`chassis/build.rs`) links Emscripten's ports of SDL2, SDL2_ttf, and SDL2_image, and its file system on IndexedDB.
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
    G --> F[The home folder]
    D -->|Try It| T[The live form in the page]
```

Projects are kept by three parts. `chassis/src/project/browser_storage.rs` reads and writes the draft and the zips, `chassis/src/web/projects.rs` looks twice a second for changes, and `chassis/web/projects.js` moves files between the page and the browser:

```mermaid
sequenceDiagram
    participant C as Chassis
    participant H as /home/user
    participant P as projects.js
    participant B as IndexedDB
    B->>P: before Chassis starts
    P->>H: the projects
    loop Twice a second
        C->>H: the draft and the settings, if they changed
        C->>P: keep, if any file changed
        P->>B: the files that changed
        P-->>C: kept, or why not
    end
```

If the projects can't be read when the page opens, nothing is copied back in that visit, so what is in the storage isn't overwritten.

To test it on the desktop, with folders in place of the browser's storage, and to test the page's script with [Node.js](https://nodejs.org):

```sh
cargo test -p pushrod-chassis --features web --test web_projects
node --test scripts/test_web_projects.mjs
```

## In CI

The **Web Chassis** job in `.github/workflows/ci.yml` runs the tests above, those of the kept projects included, builds the page, writes the size of the download in the job's summary, compares the generated code with the checked-in projects, and keeps the page as the `web-chassis` artifact.
