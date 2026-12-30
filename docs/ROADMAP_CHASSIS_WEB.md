# Roadmap: Chassis on the web

## Description

> What else could Pushrod add to appeal to RAD developers? A web-based version of Chassis that could be hosted. Steps 1 (design and try in the browser) and 2 (connect GitHub) make the most sense. Step 3 (building on a server) could run, but as a solution the user hosts. Pushrod is a GUI library, not a 3D library.

Chassis in a browser tab, with nothing to install: design a form, try it, keep the project, and build it with GitHub or on your own server. And, for RAD developers, a program made straight from a database table or an API.

**Status:** approved 2026-12-22, and its issues were created the same day, with the label `chassis-web` in the milestone **Chassis on the web**. In the [Order of Execution](OOE.md), the browser version (phase W1) comes right after Chassis v2 in Part 13, and the rest is Part 18, after Chassis v3.

**Where it fits:** the browser version needs little beyond the finished designer, so it follows Chassis v2. Epic 33 needs the data tickets of Chassis v3. Epics 31 and 32 follow epic 30.

## Principles

- **Same Chassis, same code.** The browser version is the desktop program compiled for the web, not a second editor.
- **No server of ours.** The project publishes static files. Projects live in the browser, the user's GitHub, or the user's own server.
- **Nothing leaves the page** unless the user saves, shares or builds.
- **Say what doesn't work.** A command that needs a compiler is disabled with a reason, never missing.
- **Links and zips are strangers' files.** Limits, no surprises, and a click before anything leaves the page.
- **Flat and simple**, per the [design philosophy](../DESIGN_PHILOSOPHY.md). Every issue with a user interface starts with a mockup in `docs/mockups/`.

## MVP Definition

With the MVP (6 of 16 issues), a person can:

1. Click a link and be designing a form within 30 seconds, with nothing installed (30.2, 30.4, 30.6).
2. Come back tomorrow and find the project, or download it and build it (30.1, 30.3).
3. Make a working program from a database table in desktop Chassis (33.1).

## Epics

Epic numbers carry on from Chassis v4.

| Epic | Title | Issues | MVP issues |
|---|---|---|---|
| 30 | [Chassis in the browser](#epic-30-chassis-in-the-browser-953) | 6 | 5 |
| 31 | [Save to GitHub, and share](#epic-31-save-to-github-and-share-954) | 5 | 0 |
| 32 | [Your own Chassis server](#epic-32-your-own-chassis-server-955) | 2 | 0 |
| 33 | [Start from your data](#epic-33-start-from-your-data-956) | 3 | 1 |
| | **Total** | **16** | **6** |

## Epic 30: Chassis in the browser ([#953](https://github.com/KenSuenobu/rust-pushrod/issues/953))

**Problem.** To try Chassis, someone must install Rust and SDL and wait for a first build. Most people who are only curious stop there. The Pushrod Showcase already runs in a browser ([#629](https://github.com/KenSuenobu/rust-pushrod/issues/629)); Chassis can too, except for the parts that touch the disk and the compiler.

**Scope.** The real Chassis, compiled for the web, as static files with no server behind it. Design forms, edit code, try the form, and take the project home as a zip. It draws with SDL2 through Emscripten, like the Showcase, and **doesn't need WebGPU**. Compiling Rust isn't possible in a browser, so building is left to the user's computer, GitHub (epic 31) or the user's own server (epic 32).

```mermaid
flowchart LR
  S["30.1 project storage"] --> B["30.2 browser build"] --> K["30.3 projects kept in the browser"]
  B --> I["30.4 browser manners"]
  K --> T["30.5 try a form"]
  I --> G["30.6 Try Chassis page"]
  K --> G
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [30.1](#301-project-storage-behind-one-interface) ([#957](https://github.com/KenSuenobu/rust-pushrod/issues/957)) | Project storage behind one interface | Chassis reads and writes projects through one storage interface: a folder on disk today, memory or a browser tomorrow. | `chassis`, `chassis-web`, `project`, `architecture`, `size/M` | N | Y | W1 | M | `chassis/src/project/storage.rs (new)`, `chassis/src/project/`, `chassis/src/settings.rs`, `chassis/src/codegen/mod.rs` |
| [30.2](#302-build-chassis-for-the-browser) ([#958](https://github.com/KenSuenobu/rust-pushrod/issues/958)) | Build Chassis for the browser | Chassis compiled to WebAssembly, with the parts a browser can't do left out politely. | `chassis`, `chassis-web`, `portability`, `packaging`, `size/M` | N | Y | W1 | M | `chassis/src/web.rs (new)`, `chassis/Cargo.toml`, `scripts/`, `.github/workflows` |
| [30.3](#303-keep-projects-in-the-browser) ([#959](https://github.com/KenSuenobu/rust-pushrod/issues/959)) | Keep projects in the browser | Projects are saved in the browser as you work, and come and go as zip files. | `chassis`, `chassis-web`, `project`, `resources`, `size/M` | N | Y | W1 | M | `chassis/src/project/browser_storage.rs (new)` |
| [30.4](#304-browser-manners-keys-files-clipboard-and-touch) ([#960](https://github.com/KenSuenobu/rust-pushrod/issues/960)) | Browser manners: keys, files, clipboard and touch | Make Chassis feel right inside a browser tab. | `chassis`, `chassis-web`, `input`, `usability`, `accessibility`, `size/S` | Y | Y | W1 | S | `chassis/src/web.rs`, `pushrod-sdl2` |
| [30.5](#305-try-it-try-a-form-in-the-page-before-it-is-built) ([#961](https://github.com/KenSuenobu/rust-pushrod/issues/961)) | Try It: try a form in the page before it is built | Try a form in the browser: its layout, its looks and its ready-made checks work, and anything written in Rust says so. | `chassis`, `chassis-web`, `designer`, `events`, `usability`, `size/M` | N | N | W2 | M | `chassis/src/designer/preview.rs`, `chassis/src/web.rs` |
| [30.6](#306-try-chassis-page) ([#962](https://github.com/KenSuenobu/rust-pushrod/issues/962)) | Try Chassis page | A page on the documentation site that opens Chassis in one click, with a small project ready. | `chassis`, `chassis-web`, `documentation`, `showcase`, `size/S` | N | Y | W1 | S | `pushrod-docs`, `README.md`, `.github/workflows` |

### 30.1: Project storage behind one interface

**Issue:** [#957](https://github.com/KenSuenobu/rust-pushrod/issues/957) · `chassis:` · Complexity **M** · Phase **W1** · MVP **Y** · Parallel **N**

**Problem Statement.** About fourteen source files in Chassis call the file system directly. A browser has no folders to give them.

**Solution / Scope.**

- A `ProjectStorage` trait: list, read, write, remove, rename, and when a file last changed. `FolderStorage` is today's behavior, unchanged; `MemoryStorage` serves the browser and makes tests faster.
- Everything that reads or writes a project or the settings goes through it. A check in CI fails when new code calls `std::fs` elsewhere.
- A zip reader and writer for a whole project, with size limits and no paths outside the project.

**Acceptance Criteria.**

- Every existing test passes with `FolderStorage`
- The project tests also run on `MemoryStorage`
- A project survives a trip through a zip unchanged, and a hostile zip is refused

**Parallelism / Dependencies.** Not parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

**Status:** done (#957). `chassis/src/project/storage.rs` (`ProjectStorage`, `FolderStorage`, `MemoryStorage`) and `chassis/src/project/archive.rs` (`write_zip`, `read_zip`, `extract_zip`); `Project::load_from`, `new_project_in`, and `Settings::read_from` / `write_to` work on any storage. `scripts/check_storage.py` fails CI on a direct file-system call in `chassis/src`. Tests in `chassis/tests/project.rs` (each on both storages) and `chassis/tests/storage.rs`. Docs: `pushrod-docs/docs/chassis/project-storage.md`; no screenshots, as there is no user interface.

### 30.2: Build Chassis for the browser

**Issue:** [#958](https://github.com/KenSuenobu/rust-pushrod/issues/958) · `chassis:` · Complexity **M** · Phase **W1** · MVP **Y** · Parallel **N**

**Problem Statement.** Only the Showcase builds for the web.

**Solution / Scope.**

- A `web` feature like the Showcase's: one window in the page, the browser's own loop, and no worker threads or child processes.
- The designer, inspector, events, resources and code editor all work, with the same generated code as the desktop: code generation is the same Rust.
- **Run** becomes **Try It** (30.5). Commands that need a compiler or another program are disabled, and say why.
- Confirm early that the tree-sitter C code builds with Emscripten; if it doesn't, the web build uses simpler highlighting. Measure the download, with 10 MB compressed as the goal.

**Acceptance Criteria.**

- The 60-second test's design steps work in Chrome, Firefox and Safari
- The same project gives byte-for-byte the same generated code as on the desktop
- A CI job builds it, and the download size is reported

**Parallelism / Dependencies.** Not parallelizable. Depends on: 30.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

**Status:** done (#958). The `web` feature of `pushrod-chassis` (`chassis/src/web.rs`: `blocked` says why a command is disabled, `run` hands the loop to the browser), `chassis/build.rs`, and `chassis/web/index.html`; `scripts/build_web_chassis.sh` builds the page and reports the download (5.1 MB compressed). tree-sitter's C code builds with Emscripten, so highlighting is the desktop's. Git, rust-analyzer, and the assistant are left out. `chassis/src/codegen/format.rs` lays out generated code as `rustfmt` does, on every platform, and `scripts/check_web_chassis.mjs` compares the browser's generated code with the checked-in projects. Until 30.5, **Try It** shows the preview in the page (`preview::open_in_page`), without handlers. Tests in `chassis/tests/web.rs` and `chassis/tests/generated_format.rs`; CI job **Web Chassis**. Mockups: `docs/mockups/chassis-web-1.png` and `chassis-web-2.png`.

### 30.3: Keep projects in the browser

**Issue:** [#959](https://github.com/KenSuenobu/rust-pushrod/issues/959) · `chassis:` · Complexity **M** · Phase **W1** · MVP **Y** · Parallel **N**

**Problem Statement.** A closed tab must not lose an afternoon's work.

**Solution / Scope.**

- Saved in the browser's own storage as changes are made, with a list of recent projects.
- **Download Project** gives a zip that opens in desktop Chassis and builds with `cargo run`. **Open** takes a zip from the computer, by choosing or dropping it.
- Browsers may clear their storage, and private windows always do. Chassis asks the browser to keep it, says plainly where the project is, and reminds the user to download after a while without one.
- Nothing is uploaded anywhere.

**Acceptance Criteria.**

- Closing and reopening the tab brings back the project
- A downloaded project builds and runs on a computer with no changes
- The network log shows no project data leaving the page

**Parallelism / Dependencies.** Not parallelizable. Depends on: 30.2.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

**Status:** done (#959). The page's home folder is Emscripten's file system on IndexedDB, so projects are still read and written through `FolderStorage`; `chassis/web/projects.js` fills it before Chassis starts and copies changes back. `chassis/src/project/browser_storage.rs` holds the draft of unsaved edits and the zips in and out; `chassis/src/web/projects.rs` keeps changes twice a second, says in the status bar where the project is, and offers a download after 30 minutes without one. One tab at a time (Web Locks), and the page's content security policy lets it connect only to its own site. Tests in `chassis/tests/web_projects.rs` and `scripts/test_web_projects.mjs`. Mockup: `docs/mockups/chassis-web-3.png`.

### 30.4: Browser manners: keys, files, clipboard and touch

**Issue:** [#960](https://github.com/KenSuenobu/rust-pushrod/issues/960) · `chassis:` · Complexity **S** · Phase **W1** · MVP **Y** · Parallel **Y**

**Problem Statement.** Browsers keep some keys for themselves (Ctrl+N, Ctrl+W, F5), and their clipboard has its own rules.

**Solution / Scope.**

- Other keys for the commands whose shortcuts the browser keeps, shown in the menus.
- Copy and paste between Chassis and other programs, where the browser allows it. Pictures and files can be dropped on the page.
- Sharp on high-density screens and when the tab is resized or zoomed. A tablet with touch works for looking and trying; designing is meant for a pointer.
- The page is a drawing to a screen reader. That is said on the page, with a link to the desktop version, which works with one.

**Acceptance Criteria.**

- No Chassis command is lost to a browser shortcut
- Text copies in both directions in the three browsers
- The page reports its limits honestly

**Parallelism / Dependencies.** Parallelizable. Depends on: 30.2.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

**Status:** done (#960). In a page, New, Try It, Switch Tab, and the command palette are Alt+Shift+N, R, S, and P, and `chassis/web/browser.js` stops the browser from acting on the other keys. `chassis/src/web.rs` passes copied and pasted text between the page and Chassis, dropped pictures and files are added to the open project, and `pushrod-sdl2` takes Cmd as Ctrl in a browser on a Mac. The page says that a screen reader can't read it. Tests in `chassis/tests/web.rs`, `chassis/tests/web_projects.rs`, and `scripts/test_web_browser.mjs`. Mockup: `docs/mockups/chassis-web-4.png`. The three browsers and a tablet are checked by hand.

### 30.5: Try It: try a form in the page before it is built

**Issue:** [#961](https://github.com/KenSuenobu/rust-pushrod/issues/961) · `chassis:` · Complexity **M** · Phase **W2** · MVP **N** · Parallel **N**

**Problem Statement.** The preview ([#202](https://github.com/KenSuenobu/rust-pushrod/issues/202)) shows a form that responds, but not its checks or its other looks. The program's logic is Rust, which a browser can't compile (decision 1: the form describes, Rust decides).

**Solution / Scope.**

- Try It runs what the form file describes, with sample data: typing, Tab order, input masks, the ready-made checks with their messages, and OK staying off until the fields are right. A list switches between the form's named looks ([#917](https://github.com/KenSuenobu/rust-pushrod/issues/917)) once Chassis v4 adds them. Also available in desktop Chassis.
- Using a widget whose handler is Rust shows the event and the handler's name, and says **This runs once the project is built**.
- A handler that Chassis wrote and nobody changed, such as **show a form** ([#624](https://github.com/KenSuenobu/rust-pushrod/issues/624)), can be followed, because Chassis knows what it does.

**Acceptance Criteria.**

- A sign-in form with checks can be tried in the page
- A Rust handler is announced, never silently ignored
- The built program checks its fields exactly as Try It does

**Parallelism / Dependencies.** Not parallelizable. Depends on: 30.3, [#202](https://github.com/KenSuenobu/rust-pushrod/issues/202).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

### 30.6: Try Chassis page

**Issue:** [#962](https://github.com/KenSuenobu/rust-pushrod/issues/962) · `chassis:` · Complexity **S** · Phase **W1** · MVP **Y** · Parallel **N**

**Problem Statement.** The best advertisement for Chassis is Chassis.

**Solution / Scope.**

- Published with each release beside the web Showcase, as static files.
- Opens on a small sample project with a three-step hint: drop a button, change its text, see the code.
- A loading bar with the size, a picture for people on phones, and **Install Chassis** always in sight. Marked as experimental.

**Acceptance Criteria.**

- From the link to a movable button in under 30 seconds on an ordinary connection
- It updates itself with each release
- The README links to it

**Parallelism / Dependencies.** Not parallelizable. Depends on: 30.3, 30.4.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

**Status:** done (#962). `/try-chassis/` on the documentation site, built by `.github/workflows/docs.yml` from the newest release tag (a short notice until a release holds it), and sent compressed (`pushrod-docs/nginx.conf`). A first visit opens the sample project `hello` (`open_sample` in `chassis/src/web/projects.rs`); `chassis/web/loading.js` shows the download's size and gives phones a picture. Tests in `chassis/tests/web_projects.rs` and `scripts/test_web_loading.mjs`. Docs: `pushrod-docs/docs/chassis/try-chassis.md`. Mockup: `docs/mockups/chassis-web-5.png`. The 30 seconds are checked by hand once it is published.

## Epic 31: Save to GitHub, and share ([#954](https://github.com/KenSuenobu/rust-pushrod/issues/954))

**Problem.** A project kept in one browser can't be built, backed up or shown to anyone.

**Scope.** The user's own GitHub account keeps the project and builds it, in their own Actions minutes. The site never stores a project or a token.

```mermaid
flowchart LR
  B["Chassis in the browser"] -->|"31.2 commits"| R[("User's repository")]
  R -->|"31.3 GitHub Actions"| P["Programs to download"]
  B -->|"31.4 link"| V["Someone else's browser: Try It"]
  G["31.5 gallery"] --> B
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [31.1](#311-sign-in-with-github) ([#963](https://github.com/KenSuenobu/rust-pushrod/issues/963)) | Sign in with GitHub | Let browser Chassis work with the repositories the user picks, and nothing else. | `chassis`, `chassis-web`, `security`, `vcs`, `size/M` | Y | N | W3 | M | `chassis/src/github/ (new)`, `sign-in helper (new)` |
| [31.2](#312-open-and-save-projects-in-a-repository) ([#964](https://github.com/KenSuenobu/rust-pushrod/issues/964)) | Open and save projects in a repository | Open a Chassis project from GitHub, and save it as a commit. | `chassis`, `chassis-web`, `vcs`, `project`, `size/M` | N | N | W3 | M | `chassis/src/project/github_storage.rs (new)` |
| [31.3](#313-build-with-github-actions) ([#965](https://github.com/KenSuenobu/rust-pushrod/issues/965)) | Build with GitHub Actions | Add a workflow that builds the program for Windows, macOS and Linux, and show the result in Chassis. | `chassis`, `chassis-web`, `build`, `ci`, `size/M` | N | N | W3 | M | `chassis/src/github/actions.rs (new)`, `chassis/templates/` |
| [31.4](#314-share-a-form-by-link) ([#966](https://github.com/KenSuenobu/rust-pushrod/issues/966)) | Share a form by link | Send a link that opens a form in Try It, for feedback. | `chassis`, `chassis-web`, `usability`, `project`, `size/S` | Y | N | W3 | S | `chassis/src/web.rs`, `chassis/src/share.rs (new)` |
| [31.5](#315-template-gallery) ([#967](https://github.com/KenSuenobu/rust-pushrod/issues/967)) | Template gallery | Start from a finished program: open it, change it, keep it. | `chassis`, `chassis-web`, `usability`, `example`, `size/S` | Y | N | W3 | S | `examples/chassis/`, `chassis/src/gallery.rs (new)` |

### 31.1: Sign in with GitHub

**Issue:** [#963](https://github.com/KenSuenobu/rust-pushrod/issues/963) · `chassis:` · Complexity **M** · Phase **W3** · MVP **N** · Parallel **Y**

**Problem Statement.** Saving to a repository needs permission, and that permission must be small and short-lived.

**Solution / Scope.**

- A GitHub App with access to contents only, on repositories the user chooses.
- **A web page can't finish GitHub's sign-in alone**: the last step needs a secret and isn't allowed from a page. A tiny helper does that one step, stores nothing and logs no token. Anyone can host it, and its code is in this repository.
- Without the helper, the user can paste a fine-grained token.
- The token lives in memory for the tab, unless the user asks to stay signed in. It is never in a link, a log or an error message. A strict content policy on the page, and no scripts from other sites.

**Acceptance Criteria.**

- Only the chosen repositories can be read or written
- The helper keeps no state, shown by its code and a test
- Signing out removes the token everywhere

**Parallelism / Dependencies.** Parallelizable. Depends on: 30.3.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

### 31.2: Open and save projects in a repository

**Issue:** [#964](https://github.com/KenSuenobu/rust-pushrod/issues/964) · `chassis:` · Complexity **M** · Phase **W3** · MVP **N** · Parallel **N**

**Problem Statement.** This is the backup, the history and the way back to desktop Chassis, all at once.

**Solution / Scope.**

- Open from a list or a pasted link. **Save** commits with a short message that can be edited; a new project can create its repository.
- If the repository changed in the meantime, nothing is overwritten: the user can save to a new branch, or reload. Once merging of form files exists ([#827](https://github.com/KenSuenobu/rust-pushrod/issues/827)), it offers to merge.
- Only files the project owns are written.

**Acceptance Criteria.**

- A project saved in the browser opens in desktop Chassis from a clone
- Two people saving at once never lose work
- Files Chassis doesn't own are never changed

**Parallelism / Dependencies.** Not parallelizable. Depends on: 31.1, 30.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

### 31.3: Build with GitHub Actions

**Issue:** [#965](https://github.com/KenSuenobu/rust-pushrod/issues/965) · `chassis:` · Complexity **M** · Phase **W3** · MVP **N** · Parallel **N**

**Problem Statement.** A user with only a browser should still end up with a program to run.

**Solution / Scope.**

- **Build on GitHub** adds a readable workflow file, after showing it, then starts it. It uses the user's own Actions allowance, and the dialog says so.
- Progress and errors appear in the output panel, and a compile error jumps to its handler. Finished programs are listed to download.
- Adding a workflow needs one more permission; it is asked for only when this is first used.

**Acceptance Criteria.**

- A project made only in the browser gives a Windows program that runs
- A compile error opens the right line
- No permission beyond contents is asked for before this is used

**Parallelism / Dependencies.** Not parallelizable. Depends on: 31.2.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

### 31.4: Share a form by link

**Issue:** [#966](https://github.com/KenSuenobu/rust-pushrod/issues/966) · `chassis:` · Complexity **S** · Phase **W3** · MVP **N** · Parallel **Y**

**Problem Statement.** Showing a client a form means sending them a program.

**Solution / Scope.**

- Small projects fit in the link itself, after the `#`, so they reach no server. Larger ones link to a public repository.
- The person opening it sees Try It first, with **Edit a Copy**.
- A shared project is a stranger's file: size limits, no automatic network access, and opening a web address asks first and shows where it goes.

**Acceptance Criteria.**

- A shared form opens and works with nothing installed
- The project in the link is in no server log
- A hostile link can't act without a click

**Parallelism / Dependencies.** Parallelizable. Depends on: 30.5.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

### 31.5: Template gallery

**Issue:** [#967](https://github.com/KenSuenobu/rust-pushrod/issues/967) · `chassis:` · Complexity **S** · Phase **W3** · MVP **N** · Parallel **Y**

**Problem Statement.** A blank form is the hardest place to start.

**Solution / Scope.**

- The existing examples, and templates made for this: a contact list, an invoice, a settings window, a calculator, a dashboard. Pictures, a search box, Try and Use.
- The same list in desktop Chassis through project templates ([#205](https://github.com/KenSuenobu/rust-pushrod/issues/205)).
- Anyone can propose a template with a pull request; each is built and tested in CI.

**Acceptance Criteria.**

- Each template opens, runs in Try It and builds
- A template is used in two clicks
- Adding one needs only a folder

**Parallelism / Dependencies.** Parallelizable. Depends on: 30.5, [#205](https://github.com/KenSuenobu/rust-pushrod/issues/205).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

## Epic 32: Your own Chassis server ([#955](https://github.com/KenSuenobu/rust-pushrod/issues/955))

**Problem.** Some people want everything in the browser, compiling included: a class, a team, or one person with a strong computer at home. Compiling runs the project's code, so whoever runs the server takes on the risk and the cost.

**Scope.** One container that **the user runs on their own computer or server**. There is no server run by the Pushrod project, and none is planned.

```mermaid
flowchart LR
  subgraph Yours["Your computer or server"]
    SV["32.1 chassis serve"] --> PR[("Project folder")]
    SV --> BD["32.2 build, in a container"]
  end
  BR["Your browser"] <--> SV
  BD -->|"web build"| BR
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [32.1](#321-chassis-server-in-a-container) ([#968](https://github.com/KenSuenobu/rust-pushrod/issues/968)) | Chassis server in a container | `chassis serve`: Chassis in the browser, with projects in a folder you choose. | `chassis`, `chassis-web`, `cli`, `packaging`, `security`, `size/M` | Y | N | W4 | M | `chassis/src/serve/ (new)`, `Dockerfile` |
| [32.2](#322-build-and-run-on-your-server) ([#969](https://github.com/KenSuenobu/rust-pushrod/issues/969)) | Build and run on your server | Run compiles the project on your server and shows the program in the browser tab. | `chassis`, `chassis-web`, `build`, `security`, `size/L` | N | N | W4 | L | `chassis/src/serve/build.rs (new)`, `Dockerfile` |

### 32.1: Chassis server in a container

**Issue:** [#968](https://github.com/KenSuenobu/rust-pushrod/issues/968) · `chassis:` · Complexity **M** · Phase **W4** · MVP **N** · Parallel **Y**

**Problem Statement.** Browser storage is on one computer, in one browser.

**Solution / Scope.**

- One command, `docker run` with a folder, or `chassis serve` without Docker. Serves the same static files, and a small storage service for the folder.
- **Listens on this computer only** unless told otherwise. Beyond that, it needs a password, and the guide explains HTTPS behind a proxy.
- For one person, or a few who trust each other. No accounts, no roles, no sharing service. Two tabs on one project warn each other.

**Acceptance Criteria.**

- One command gives a working Chassis with a project folder
- It can't be reached from another computer by default
- Paths outside the folder are refused

**Parallelism / Dependencies.** Parallelizable. Depends on: 30.2, 30.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

### 32.2: Build and run on your server

**Issue:** [#969](https://github.com/KenSuenobu/rust-pushrod/issues/969) · `chassis:` · Complexity **L** · Phase **W4** · MVP **N** · Parallel **N**

**Problem Statement.** This is what makes it a full development environment.

**Solution / Scope.**

- **Run** builds the project for the web on the server and opens it beside the designer. **Build** makes programs to download, for the targets the container can build.
- Build scripts and macros are programs too, so building runs code. It is **off until turned on**, with one plain sentence saying why, and it runs in a separate container with no access to other projects, limited time and memory, and the network only for fetching crates.
- Output and errors in the same panel as the desktop. Compiled crates are kept between builds.
- **Size L: split into building with downloads first, then running in the tab.**

**Acceptance Criteria.**

- Drop a button, write a line, press Run, and click it, all in the browser
- A build that never ends is stopped
- A build can't read another project's folder

**Parallelism / Dependencies.** Not parallelizable. Depends on: 32.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

## Epic 33: Start from your data ([#956](https://github.com/KenSuenobu/rust-pushrod/issues/956))

**Problem.** Most business programs are lists and edit forms over a table or a web service. Delphi and Access made those in minutes. Chassis v3 brings data sources, queries and binding (14.2 to 14.4), but each form is still laid out by hand.

**Scope.** Point Chassis at a table or an API description and get a working program: a list, an edit form, search, and saving. It makes ordinary forms, meant to be changed afterwards.

```mermaid
flowchart LR
  DB[("Database table")] --> W["33.1 app from a table"]
  OA["OpenAPI file"] --> F["33.3 app from an API"]
  H["33.2 HTTP data source"] --> F
  W --> A["List, edit form, search"]
  F --> A
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [33.1](#331-app-from-a-database-table) ([#970](https://github.com/KenSuenobu/rust-pushrod/issues/970)) | App from a database table | Choose a table and get a list, an edit form and search, already connected. | `chassis`, `chassis-web`, `data`, `forms`, `codegen`, `size/M` | Y | Y | W2 | M | `chassis/src/designer/from_table.rs (new)` |
| [33.2](#332-http-data-source) ([#971](https://github.com/KenSuenobu/rust-pushrod/issues/971)) | HTTP data source | A data source that reads and writes JSON over HTTP, for binding forms to a web service. | `chassis-web`, `data`, `networking`, `security`, `size/M` | Y | N | W2 | M | `pushrod-data/src/http.rs (new)` |
| [33.3](#333-app-from-an-openapi-file) ([#972](https://github.com/KenSuenobu/rust-pushrod/issues/972)) | App from an OpenAPI file | Open an API description and get forms for the things in it. | `chassis`, `chassis-web`, `data`, `forms`, `codegen`, `size/M` | N | N | W2 | M | `chassis/src/designer/from_openapi.rs (new)` |

### 33.1: App from a database table

**Issue:** [#970](https://github.com/KenSuenobu/rust-pushrod/issues/970) · `chassis:` · Complexity **M** · Phase **W2** · MVP **Y** · Parallel **Y**

**Problem Statement.** The data parts of v3 still leave the first hour of layout and wiring to the user.

**Solution / Scope.**

- **New from Database…**: choose tables, then columns, with sensible choices already made. Labels come from the column names, widgets from the types, required fields from the table.
- A linked table becomes a choice list, or a list below its parent.
- Uses the v3 data source, query and binding tickets; the result is ordinary forms and Rust. New from Struct ([#626](https://github.com/KenSuenobu/rust-pushrod/issues/626)) shares the layout rules.
- Saving checks the values first, and deleting asks.

**Acceptance Criteria.**

- A two-table SQLite sample gives a program that lists, edits, adds, searches and deletes, with no code written
- The forms can be changed like any other
- No password is stored in the project

**Parallelism / Dependencies.** Parallelizable. Depends on: [#840](https://github.com/KenSuenobu/rust-pushrod/issues/840), [#841](https://github.com/KenSuenobu/rust-pushrod/issues/841), [#842](https://github.com/KenSuenobu/rust-pushrod/issues/842).

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

### 33.2: HTTP data source

**Issue:** [#971](https://github.com/KenSuenobu/rust-pushrod/issues/971) · `pushrod:` · Complexity **M** · Phase **W2** · MVP **N** · Parallel **Y**

**Problem Statement.** The planned data sources cover databases and files, but not web services.

**Solution / Scope.**

- An `HttpSource` component beside the database and file sources ([#840](https://github.com/KenSuenobu/rust-pushrod/issues/840)): address, method, parameters, paging, and which part of the answer holds the rows.
- Runs off the window's thread ([#839](https://github.com/KenSuenobu/rust-pushrod/issues/839)), can be cancelled, and has time limits. Failures reach the form as messages.
- Keys and tokens come from environment variables or a function, never the resource file. Secure connections are checked, always.

**Acceptance Criteria.**

- A list fills from a sample service, and an edit is saved back
- The window never freezes, even when the service hangs
- A key typed into the form file gives a warning

**Parallelism / Dependencies.** Parallelizable. Depends on: [#839](https://github.com/KenSuenobu/rust-pushrod/issues/839), [#840](https://github.com/KenSuenobu/rust-pushrod/issues/840).

**Technical Stack.** Rust, Pushrod.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

### 33.3: App from an OpenAPI file

**Issue:** [#972](https://github.com/KenSuenobu/rust-pushrod/issues/972) · `chassis:` · Complexity **M** · Phase **W2** · MVP **N** · Parallel **N**

**Problem Statement.** An OpenAPI file already says what there is, what each field holds, and how to read and save it.

**Solution / Scope.**

- **New from API…** takes an OpenAPI 3 file or address, lists what it can make forms for, and creates the list, edit form and search, with typed Rust structs.
- Limits, choices and required fields in the file become checks on the form.
- Lists what it couldn't use. The file is untrusted: size limits, no loops, and references to other addresses are followed only if the user agrees.

**Acceptance Criteria.**

- A sample pet-shop description gives a working program
- Checks in the file are checks on the form
- An operation it can't use is listed, not dropped silently

**Parallelism / Dependencies.** Not parallelizable. Depends on: 33.2, 33.1.

**Technical Stack.** Rust, Pushrod, Chassis.

**Documentation.** A page under `pushrod-docs/docs/`, its screenshots, and a release note.

## Work Order

### Phase W1: Chassis in the browser

- 30.1 Project storage behind one interface (M, MVP)
- 30.2 Build Chassis for the browser (M, MVP)
- 30.3 Keep projects in the browser (M, MVP)
- 30.4 Browser manners: keys, files, clipboard and touch (S, MVP)
- 30.6 Try Chassis page (S, MVP)

### Phase W2: Forms to try, and programs from data

- 33.1 App from a database table (M, MVP)
- 30.5 Try It: try a form in the page before it is built (M)
- 33.2 HTTP data source (M)
- 33.3 App from an OpenAPI file (M)

### Phase W3: GitHub, sharing and the gallery

- 31.1 Sign in with GitHub (M)
- 31.2 Open and save projects in a repository (M)
- 31.3 Build with GitHub Actions (M)
- 31.4 Share a form by link (S)
- 31.5 Template gallery (S)

### Phase W4: Your own server

- 32.1 Chassis server in a container (M)
- 32.2 Build and run on your server (L)

## Considered and left out

| Idea | Why |
|---|---|
| A Chassis service hosted by the Pushrod project, with building | It would run strangers' code on the project's servers, at the project's cost. Epic 32 gives the same thing to whoever wants to host it. |
| A Piston hook | The SDL canvas ([#790](https://github.com/KenSuenobu/rust-pushrod/issues/790)) and embedding in SDL programs ([#800](https://github.com/KenSuenobu/rust-pushrod/issues/800)) already serve game code, and Piston has little visible use today. |
| A 3D view widget, scene editor or model viewer | Pushrod is a GUI library. The Bevy project and its community editor, Jackdaw, are building those. A canvas where another library draws 3D ([#792](https://github.com/KenSuenobu/rust-pushrod/issues/792), [#793](https://github.com/KenSuenobu/rust-pushrod/issues/793)) is as far as Pushrod goes. |
| Pushrod panels inside Bevy | Bevy has its own widgets for editors, and changes often. |
| Drawing Chassis itself with WebGPU | SDL through Emscripten already draws it, in more browsers. |

## The GPU canvas: decide before building

The GPU canvas tickets, [#792](https://github.com/KenSuenobu/rust-pushrod/issues/792) and [#793](https://github.com/KenSuenobu/rust-pushrod/issues/793), stay in the plan, because they let *other* libraries draw in a Pushrod window. As written, [#792](https://github.com/KenSuenobu/rust-pushrod/issues/792) uses SDL3's GPU interface, which needs shaders in three formats, and [#793](https://github.com/KenSuenobu/rust-pushrod/issues/793) is a separate, slower path for SDL2. The Rust library `wgpu` might serve both with one set of shaders.

**Before either is started**, spend a day on a trial, as the first step of [#792](https://github.com/KenSuenobu/rust-pushrod/issues/792): draw a triangle with `wgpu` inside a Pushrod window on SDL2 and SDL3, and note the frame time, the added build size, and whether it can work with the Emscripten build. Then choose, and rewrite or close [#793](https://github.com/KenSuenobu/rust-pushrod/issues/793). If neither ticket ever feels needed, neither has to be built.

**The trial was run on 2026-12-29**, as the first step of [#792](https://github.com/KenSuenobu/rust-pushrod/issues/792): a triangle drawn with `wgpu` 31 inside an `SdlCanvas`, on SDL2 and on SDL3 (Linux, Radeon 780M, Vulkan, release build, 300 frames).

| Question | Finding |
|---|---|
| Can `wgpu` draw into the widget's texture? | No. It has a device of its own, which can't share a texture with SDL's renderer. Each frame is read back to memory and uploaded again. Sharing is possible in principle only on SDL3's Vulkan renderer, through unsafe handles, written again for each platform. |
| Frame time of that copy | 1.0 ms on average at 640 x 480 (p95 3.5 ms) and 1.6 ms at 1280 x 960 (p95 3.9 ms), the same on SDL2 and SDL3. Rendering is 0.2 ms of it; the rest is the read-back and the upload. |
| Added build size | 5.4 MB on a stripped release binary, 65 more crates, about 22 s more build time. |
| Emscripten | `wgpu` builds for it with WebGL 2 only; it has no WebGPU backend on that target, and one example. Whether its context can live beside SDL2's was not tried: on the desktop, `wgpu`'s OpenGL backend failed beside SDL's OpenGL renderer (`BadAccess`). |

**Chosen for [#792](https://github.com/KenSuenobu/rust-pushrod/issues/792):** SDL3's GPU interface, as the ticket was written. It composes the picture without a copy and adds nothing to the build, and the three shader formats come from one HLSL source and a script. `wgpu` gives the browser nothing that SDL does not already.

**Still to choose for [#793](https://github.com/KenSuenobu/rust-pushrod/issues/793):** the SDL2 fallback copies each frame whichever library renders it, so `wgpu` is a candidate there (one set of shaders, the frame times above) beside OpenGL. That ticket was left as it is.

**Chosen for [#793](https://github.com/KenSuenobu/rust-pushrod/issues/793):** OpenGL, on a context of the canvas's own. The copy costs about the same either way (0.3 ms at 640 x 480 and 0.9 ms at 1280 x 960 on the same machine), and OpenGL adds nothing to the build, where `wgpu` adds 5.4 MB. See [Frame time](../pushrod-docs/docs/guides/canvases.md#frame-time).

## Open Questions

- **Where the sign-in helper runs (31.1).** It is a few lines and stores nothing, but someone must host it. The choices are a small free function run by the project, or only pasted tokens at first. Pasted tokens are the simpler start.
- **Download size (30.2).** If it is well over 10 MB, the fonts and icons can load later.

## Sources

- [Web Showcase](../pushrod-docs/docs/platforms/web.md): how the browser build works today, and its limits on files, windows, clipboard and settings.
- [Authorizing OAuth apps](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps) (GitHub Docs): the sign-in steps and the secret the last one needs. Check the current rules when 31.1 starts.
- [Bevy's Sixth Birthday](https://bevy.org/news/bevys-sixth-birthday/) (Bevy, 2026): the plans for its editor, and Jackdaw.
- [Using WebGPU in Emscripten](https://emscripten.org/docs/porting/multimedia_and_graphics/WebGPU-support.html) (Emscripten): WebGPU there goes through a C interface; whether `wgpu` works with it is a question for the trial.
- Chassis roadmaps: [`ROADMAP_CHASSIS_V3.md`](ROADMAP_CHASSIS_V3.md), [`ROADMAP_CHASSIS_V4.md`](ROADMAP_CHASSIS_V4.md).
