---
sidebar_position: 1.3
title: Chassis in the browser (experimental)
description: An experimental WebAssembly build of Chassis — design forms in a page with nothing installed, keep projects in the browser, download them to build, and what differs from the desktop.
---

# Chassis in the browser (experimental)

**[Try Chassis](./try-chassis.md)** opens it in one click.

Chassis also builds for the web: the same program, compiled for `wasm32-unknown-emscripten`, runs in a browser tab on the SDL2 backend through [Emscripten](https://emscripten.org). You design forms, edit resources, and write handlers as on the desktop, with nothing installed.

:::warning Experimental

WebAssembly is an **experimental** target. Projects are kept in your browser's storage on this computer, and **the browser may clear it**: use [Download Project](#take-a-project-home) for a copy of your own. To build programs, [install Chassis](./overview.md#installing-chassis).

:::

![Chassis in a browser page: the menu bar, the toolbar with Try It where the desktop has Run, the project drawer and the palette on the left, a form in the middle, and the inspector on the right. The Run menu is open: Try It, with Alt+Shift+R, is enabled, Stop is gray, and its tooltip reads Not in a browser: it has no Rust compiler, so no program runs here to stop](/img/screenshots/chassis-web-reasons.png)

## Design and try a form

1. Click **New**, type a name such as `hello`, and click **Save**. The project goes in `/home/user`, a folder [the browser keeps](#your-projects-stay-in-the-browser).
2. Drag a **Label** and a **Button** from the palette onto the form.
3. Double-click the button and type the handler's code in the **Code** tab.
4. Press **Alt+Shift+R**, or click **Try It**.

**Try It** takes the place of **Run**. A browser has no Rust compiler, so instead of building the program it shows the open form over the designer, with live widgets: type in its fields, press Tab, choose from its lists. Your handlers don't run; they do once the project is built on a computer. **Close** or Escape goes back to the designer, and so does a button of the form that closes a dialog. **Form ▸ Preview** does the same.

![Try It: a dialog titled Try It: MainWindow over the designer, holding the form with its label and button; below it, Handlers run once the project is built, and a Close button](/img/screenshots/chassis-web-try-it.png)

## Keys, clipboard, files, and touch

![Mockup of Chassis in a browser: the File menu shows New with Alt+Shift+N, the Run menu shows Try It with Alt+Shift+R, and the page says that a screen reader can't read the drawing](/img/screenshots/chassis-web-manners.png)

### Keys

A browser keeps some keys for itself, so these commands have others in a page. The menus show them.

| Command | Desktop | In the browser | Why |
|---|---|---|---|
| **New** | Ctrl+N | **Alt+Shift+N** | Ctrl+N opens a browser window. |
| **Try It** (**Run**) | F5 | **Alt+Shift+R** | F5 reloads the page. |
| **Switch Tab** | F12 | **Alt+Shift+S** | F12 opens the developer tools. |
| Command palette | Ctrl+Shift+P | **Alt+Shift+P** | Firefox opens a private window. |

The other [shortcuts](./keyboard-shortcuts.md) are the desktop's: the page stops the browser from saving, opening, reloading, or searching the page on them. Ctrl+F5 and Ctrl+Shift+R still reload it.

In a browser on a Mac, **Cmd** works as **Ctrl**, and the menus name the keys with Ctrl.

### Copy and paste

- **Text you copy or cut** in Chassis, such as code, goes to your computer's clipboard. A browser only lets a page copy in answer to a key or a click: if it refuses, the text is copied at your next one in the page.
- **To paste text from another program**, press **Ctrl+V** (**Cmd+V** on a Mac). A page can't read the clipboard on its own, so **Paste** in a menu pastes what was last copied or pasted in the page.
- **Copied widgets** stay in the page, as they stay in Chassis on the desktop.
- A page served over plain HTTP from another computer can't copy to the clipboard. Use HTTPS, or `localhost`.

### Dropped files

Drop pictures or other files on the page to add them to the open project: PNG pictures as [images](./projects-and-resources.md), the rest as files. A zip dropped on its own [opens as a project](#take-a-project-home). Files over 64 MB are left out.

```mermaid
flowchart LR
    D[Files dropped on the page] --> Z{One zip?}
    Z -->|yes| O[Open the project]
    Z -->|no| P{PNG?}
    P -->|yes| I[Images]
    P -->|no| F[Files]
```

### Screens and touch

Chassis draws at the screen's full resolution, also after you resize or zoom the tab. A tablet with touch is fine for looking and trying: tap to click, drag to scroll. Designing is meant for a mouse or a trackpad, and typing needs a keyboard.

### Screen readers

In a page, Chassis is a picture that **a screen reader can't read**, and the page says so. [Desktop Chassis](./overview.md#installing-chassis) works with one.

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
| **Run** (Alt+Shift+R) | Becomes **Try It**: the form in the page, without its handlers. |
| **Stop**, **Pick Widget**, **Performance** | Disabled: no program runs here. |
| **Package as Flatpak** | Disabled: a page can't start the programs that build it. |
| **Debug Settings…** | Disabled: a page has no IDE to debug in, so no [debug configurations](./debugging.md) are written. |
| **Quit** | Disabled: close the tab instead. |
| **SDL2** and **SDL3** | Still chosen here. The choice is kept in the project's `Cargo.toml`, for when it is built. |
| **Tools ▸ Assistant** | Disabled: a page can't let other programs connect, and has no keychain for an API key. The inspector's **Assistant** tab stays closed and says so in the status bar. |
| Projects | [In the browser's storage](#your-projects-stay-in-the-browser), unsaved edits included. |
| **Open** | Takes a project's zip from your computer. **Open Recent** opens the projects kept here. |
| **Download Project** | Only here: [the project as a zip](#take-a-project-home). |
| Other files | Pushrod's file chooser, such as **New**'s, shows the page's own files, not your computer's. |
| Keys | The browser keeps some, so a few commands have [others](#keys). |
| Clipboard | Text goes to and from [other programs](#copy-and-paste). |
| Dropped files | [Added to the open project](#dropped-files); a zip opens. |
| Screen readers | [Can't read the page](#screen-readers). |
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
| `projects.js` | Keeps the projects, from `chassis/web/projects.js`: copies them to and from the browser's storage, takes and gives zips, and takes dropped files. |
| `browser.js` | Keys and the clipboard, from `chassis/web/browser.js`. |
| `loading.js` | Fetches the program with a progress bar, or shows a phone a picture, from `chassis/web/loading.js`. |
| `sizes.js` | The size of the download, which the build writes for the bar. |
| `phone.png` | The picture a phone is shown. |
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

Each animation frame passes the clipboard between the page and Chassis:

```mermaid
sequenceDiagram
    participant U as You
    participant J as browser.js
    participant C as Chassis (each frame)
    U->>J: Ctrl+V
    J->>C: the pasted text (mailbox)
    C->>C: set the clipboard, then handle Ctrl+V
    U->>J: Ctrl+C
    C->>C: handle Ctrl+C
    C-->>J: the copied text
    J-->>U: the computer's clipboard
```

The keys and the clipboard are tested on the desktop and with Node.js:

```sh
cargo test -p pushrod-chassis --features web --lib web
node --test scripts/test_web_browser.mjs scripts/test_web_loading.mjs
```

## In CI

The **Web Chassis** job in `.github/workflows/ci.yml` runs the tests above, those of the kept projects included, builds the page, writes the size of the download in the job's summary, compares the generated code with the checked-in projects, and keeps the page as the `web-chassis` artifact.
