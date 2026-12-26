---
sidebar_position: 1.25
title: Try Chassis
description: Open Chassis in your browser in one click, with a small sample project and nothing to install.
---

# Try Chassis

**[Try Chassis in your browser](pathname:///try-chassis/)**: the form designer, running in the page, with nothing to install.

:::warning Experimental

This is the **experimental** [WebAssembly build](./in-the-browser.md). To build programs, [install Chassis](./overview.md#installing-chassis).

:::

On your first visit, Chassis opens a small sample project, `hello`, with one form. Do these three things:

1. **Drop a button.** Drag **Button** from the palette onto the form.
2. **Change its text.** Select the button and edit **text** in the inspector, on the right.
3. **See the code.** Double-click the button: the **Code** tab opens on its handler.

![Chassis in a browser with the sample project hello open: MainWindow holds a label that reads Drag a Button from the palette onto this form, the palette is on the left, and the status bar reads Kept in this browser](/img/screenshots/chassis-web-sample.png)

The sample is yours: it is [kept in your browser](./in-the-browser.md#your-projects-stay-in-the-browser), and you can [download it](./in-the-browser.md#take-a-project-home) and build it. Once a project is kept, the page opens where you left off, and the sample isn't made again.

## The page

![Mockup of the Try Chassis page: Experimental and Install Chassis at the top, a three-step hint, and a loading bar that reads 3.1 of 6.0 MB; then the sample project, and on a phone a picture with a Load it anyway button](/img/screenshots/chassis-web-page.png)

- **A loading bar** counts the megabytes of the download, compressed as they are sent: about 6 MB.
- **Install Chassis** stays at the top of the page as you scroll.
- **On a phone**, the page shows a picture of Chassis instead, and doesn't send the program. **Load it anyway** fetches it if you want it. A tablet gets Chassis.

```mermaid
flowchart LR
    L[The link] --> S{A phone's screen?}
    S -->|yes| P[A picture]
    P -->|Load it anyway| F
    S -->|no| F[Fetch chassis.wasm, with a bar]
    F --> K{A project kept?}
    K -->|yes| O[Open it where you left off]
    K -->|no| H[Open the sample]
```

## How it is published

The documentation site serves the page at [`/try-chassis/`](pathname:///try-chassis/), beside the [web Showcase](../platforms/web.md) at `/showcase/`, as static files with no server of Pushrod's behind them. It is built from the **newest release tag** (`vX.Y.Z`), so it updates itself with each release: the **Release** workflow starts the **Documentation site** workflow again once it has tagged. While the newest release is older than the page, `/try-chassis/` says that it arrives with the next one.

The site's server sends the program compressed, and has the browser check for a newer copy on each visit.

```mermaid
flowchart LR
    R[Release workflow] -->|tags vX.Y.Z| D[Documentation site workflow]
    D -->|build_web_chassis.sh on the tag| T["/try-chassis/"]
    D --> I[pushrod-docs image]
    T --> I
```

## Trying a change to the page

With the [Emscripten SDK](./in-the-browser.md#building-it), from the repository root:

```sh
scripts/build_web_chassis.sh
python3 -m http.server -d target/web-chassis
```

and open `http://localhost:8000`. The page's loading script has its own tests, which need only [Node.js](https://nodejs.org):

```sh
node --test scripts/test_web_loading.mjs
```
