# Roadmap: Pushrod Desktop App Suite

## Description

> Pushrod desktop app suite: an application shell and NeXT-inspired Pushrod GUIdelines (human interface guidelines, v2) so every app behaves the same, then a suite of cross-platform replacement desktop applications built with Chassis (calculator first, then text editor, file manager, image viewer, settings, terminal) that look, feel and behave identically on Linux (GNOME, KDE, COSMIC), Windows and macOS; a vision section for later shell pieces and a Pushrod desktop environment.

Desktop applications today behave differently from one another even on one desktop. Qt, KDE, GTK and COSMIC applications differ in menus, shortcuts, dialogs and file handling, and those differences are what users notice and dislike. Pushrod draws everything itself, so a Pushrod application looks and behaves the same everywhere. This roadmap puts that to use in three steps:

1. **An application shell in Pushrod.** It gives every application the same main window, menus, shortcuts, document handling, settings, Info and Preferences panels, and error reporting without each app writing them.
2. **Written rules, the Pushrod GUIdelines.** They are modelled on the NeXTSTEP and OpenStep user interface guidelines, Pushrod's main source for behavior. A conformance kit checks them in each app's tests. The GUIdelines target Pushrod v2.
3. **A suite of applications built with Chassis.** They replace the everyday desktop tools: Calculator first, then Text Editor, Image Viewer, Files (a file manager), Preferences and Terminal.

The suite is built by its author for his own use first; adoption is welcome but not the goal. It is free, with optional support through Patreon or Buy Me a Coffee (3.8).

**Sources.**
- [NeXTSTEP User Interface Guidelines, Release 3](https://www.mirrorservice.org/sites/www.bitsavers.org/pdf/next/Release_3_Nov93/NeXTSTEP_User_Interface_Guidelines_Release_3_Nov93.pdf) (NeXT, 1992). It covers keyboard alternatives in three groups (reserved, required, recommended), which users can change for every application at once.
- [NeXTSTEP 3.3 user interface guidelines](https://p.janouch.name/files/nextstep-3.3-ui.pdf) (NeXT, 1995). Its stated goal is "a look and feel that's consistent across applications".
- [OpenStep User Interface Guidelines](https://www.gnustep.org/resources/documentation/OpenStepUserInterfaceGuidelines.pdf) (Sun, 1996).
- Pushrod's own [`DESIGN_PHILOSOPHY.md`](../DESIGN_PHILOSOPHY.md): flat widgets, no bevels, shadows, glass or rounded corners, and self-contained drawing.

## Guiding principles

- **Same behavior everywhere.** A shortcut, a dialog or a drag works the same way in every suite app and on every platform. Platform differences are kept only where the platform forces them (for example Cmd vs. Ctrl), and the shell handles them in one place.
- **The shell does it once.** Anything two apps would both write (menus, documents, settings, Info panel, recent files, error reports) belongs in the shell (Epic 1), not in an app.
- **NeXT for behavior, Pushrod for looks.** The GUIdelines follow NeXTSTEP's behavior and structure. Appearance stays Pushrod's flat, KISS style.
- **Built with Chassis.** Every app's windows and panels are Chassis forms. Wherever Chassis gets in the way, a Chassis issue is filed, and the suite drives Chassis's priorities.
- **Exact and boring beats clever.** For example, the Calculator does exact decimal arithmetic, and Files never loses a file. Correctness comes before features.
- **Small apps, finished.** Each app ships when its core is complete and polished. Extra features wait.
- **Fictional sample data only.** Documents, screenshots and tests use placeholders, such as name@example.com and /home/user (CONTRIBUTING.md).
- **Documented as built.** Every issue ships its `pushrod-docs` pages and screenshots in the same pull request.

## How it fits together

```mermaid
flowchart TB
  subgraph Pushrod["Pushrod (library)"]
    CORE["Pushrod 1.0 core + pushrod-widgets"]
    XW["pushrod-extra-widgets\n(browser, document tabs, settings, about,\nfind bar, image viewer, sidebar)"]
    SHELL["Epic 1: Application shell\n(pushrod-widgets::shell)"]
    CORE --> SHELL
    XW --> SHELL
  end
  GUIDE["Epic 2: Pushrod GUIdelines (v2)\n+ conformance kit"] -. rules .-> SHELL
  CH["Chassis\n(forms, handlers, templates)"]
  SHELL --> CH
  subgraph Suite["pushrod-apps/ (Epic 3: packaging)"]
    CALC["Calculator (MVP)"]
    TE["Text Editor"]
    IV["Image Viewer"]
    FILES["Files"]
    PREF["Preferences"]
    TERM["Terminal"]
  end
  CH --> CALC & TE & IV & FILES & PREF & TERM
  GUIDE -. conformance tests .-> Suite
  Suite -. vision .-> DE["Pushrod desktop (Epic 10, vision)"]
```

```text
 Every suite app = the same shell, different content

 ┌ Calculator ───────────────────────────────── ─ □ ✕ ┐
 │ Calculator  Edit  View  Window  Help                │  <- standard menus (1.3)
 ├─────────────────────────────────────────────────────┤  <- toolbar, optional (Align: top)
 │                                                     │
 │            app content (Chassis forms)              │  <- Align: fill (1.1)
 │                                                     │
 ├─────────────────────────────────────────────────────┤
 │ status bar (Align: bottom)                          │
 └─────────────────────────────────────────────────────┘
   Info panel (1.7) · Preferences panel (1.7) · error report (1.10)
   documents, recent files, settings, shortcuts: shared (1.4–1.9)
```

## MVP Definition

The suite MVP is the first public release of the suite. In it:

1. Any Pushrod application can use the **application shell**. It provides the `Align` layout, a main window with standard menus and reserved shortcuts, a document model with save prompts, per-app settings, Info and Preferences panels, recent documents, single instance, and an error report dialog. Chassis has a template for it.
2. The **Calculator** is complete:
   - exact decimal arithmetic;
   - full keyboard use;
   - a paper tape;
   - memory;
   - a scientific mode.

   It is built in Chassis on the shell, and its tests pass.
3. The Calculator **ships for Linux, Windows and macOS** from one tagged release:
   - icons and metadata on each platform;
   - a signed Windows installer;
   - a signed and notarized macOS bundle;
   - Linux packages, per the packaging decision in 3.3.
4. The Sponsor button links to Patreon and Buy Me a Coffee.

Releases after the MVP:

| Release | Contents |
|---|---|
| **Suite 1: Calculator (MVP)** | Epic 1 (shell), Epic 3 (packaging), Epic 4 (Calculator) |
| **Suite 2: Text Editor and Image Viewer** | Epics 5 and 7 |
| **Suite 3: Files and Preferences** | Epics 6 and 8 |
| **Suite 4: Terminal** | Epic 9 |
| **Pushrod v2: GUIdelines** | Epic 2, written alongside the suite and published with Pushrod v2; from then on, the conformance kit runs in every app's CI |
| **Vision: Pushrod desktop** | Epic 10: not scheduled |

**Prerequisites.**
- The suite starts after Pushrod 1.0 and the Chassis MVP ([Release plan](roadmaps/ORDER_OF_EXECUTION.md)), because the apps are built in Chassis.
- The shell's panels (1.11) need multiple windows (Pushrod 1.16, #82).
- Files uses drag and drop (Pushrod 9.8, #100), which is already done.

## Decisions

Decided 2026-12-09. Each one is also recorded in the issue where the work happens.

| Decision | Issue | Outcome |
|---|---|---|
| Linux packaging | 3.3 | **Flatpak** (Flathub). |
| File chooser and file access | 3.3 | **Pushrod's chooser by default everywhere.** An app may opt into the native chooser on systems that have one (Windows and macOS: Pushrod 2.27, #488). Linux and other systems always use Pushrod's chooser, so each Flatpak gets a justified static filesystem permission: `home` for most apps, `host` for Files and Terminal. No portal dialog. Chassis gets the matching setting (6.7, #489) and Flatpak packaging (7.5, #490) in Chassis v2. |
| Menu presentation | 2.12 | **Both.** The in-window menu bar stays the default, and NeXT's vertical main menu is a user preference in Preferences (8.4) that applies to every Pushrod app. |
| Editing core for the Text Editor | 5.2 | **The `chassis-code-editor` core** (Pushrod 11.1–11.3), which is more flexible than the text area and already handles large files and a gutter. |

## Epics

| Epic | Title | Summary | Issues | MVP issues |
|---|---|---|---|---|
| 1 | Application shell | `Align` layout, main window, standard menus and reserved shortcuts, documents, settings, Info and Preferences panels, recent documents, single instance, error reports, panels, Services, and a Chassis template. | 14 | 12 |
| 2 | Pushrod GUIdelines (v2) | NeXT-inspired guidelines for windows, menus, keyboard, dialogs, controls, text, mouse, layout, feedback and wording, plus a conformance kit and an optional vertical main menu. | 12 | 0 |
| 3 | Suite workspace, packaging, and distribution | The `pushrod-apps/` workspace, app metadata and icons, the Linux packaging decision, signed Windows and macOS builds, a release workflow, and funding links. | 8 | 8 |
| 4 | Calculator | The first app, with exact decimal arithmetic, keyboard use, paper tape, memory, scientific mode, then a programmer mode. | 8 | 7 |
| 5 | Text Editor | Plain-text editor with documents in tabs, find and replace, encodings, large files, highlighting, and autosave. | 10 | 0 |
| 6 | Files | A file manager built around NeXT's column browser, with a shelf, file operations, trash, undo, an inspector, and drag and drop. | 15 | 0 |
| 7 | Image Viewer | View, zoom and step through images in a folder, rotate, slideshow, and an info inspector. | 8 | 0 |
| 8 | Preferences | One place to set what every Pushrod app shares: keyboard alternatives, appearance and accessibility, mouse. | 6 | 0 |
| 9 | Terminal | A terminal emulator with a PTY layer, VT emulation, a terminal view, tabs, profiles, and scrollback search. | 9 | 0 |
| 10 | Vision: shell pieces and a Pushrod desktop | Dock, workspace manager, notifications, and a compositor. Not scheduled; no issues yet. | 0 | 0 |

**Issue titles** use these projects:
- `pushrod:` for library work (Epics 1, 2 and 8.1);
- `apps:` for the suite (Epics 3 to 9).

**Labels.** Existing labels: `app`, `nextstep`, `enhancement`, `documentation`, `layout`, `usability`, `release`, `ci`, `platform`, `macos`, `chassis`, `widget`, `parallelizable`, `size/S`, `size/M`, `size/L`. Two new labels are proposed: `guidelines`, for Epic 2, and `suite-mvp`, for the MVP issues.

**Reused from other roadmaps.**
- Extra widgets:
  - column browser #45;
  - document tabs #281;
  - find and replace bar #285;
  - settings dialog #283;
  - About dialog #284;
  - recent files menu #309;
  - image viewer #280;
  - sidebar #266;
  - icon grid #275;
  - filter field #277;
  - path field #262;
  - breadcrumb bar #256;
  - shortcut field #271;
  - keyboard shortcuts editor #286.
- Pushrod:
  - actions and shortcuts 9.5 (#97, done);
  - menu bar 2.11 (#37, done);
  - remembered window state 1.32 (#467);
  - locale 1.33 (#468);
  - system preferences 8.3 (#470, done);
  - multiple windows 1.16 (#82);
  - drag and drop 9.8 (#100);
  - text area 2.18 (#87).
- Chassis: project templates 6.4 (#205) and packaging 7.4 (#206).

This roadmap doesn't repeat those issues; it depends on them.

---

## Epic 1: Application shell

Everything two applications would otherwise each write. It lives in `pushrod-widgets` under `shell`, so any Pushrod application can use it, not only the suite.

```text
 AppShell::new("Calculator")
   ├─ Align layout: menu bar (top) · toolbar (top) · content (fill) · status bar (bottom)
   ├─ standard menus ← actions (9.5) ← keyboard alternatives table (1.4)
   ├─ documents (1.5): new · open · save · save as · revert · dirty · close/quit prompts
   ├─ settings (1.6): <config dir>/<app id>/settings.toml
   ├─ Info panel + Preferences panel (1.7)
   ├─ single instance + open files (1.8) · recent documents (1.9)
   └─ error report dialog (1.10)
```

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 1.1 | Align layout: dock children to the top, bottom, left, right, or fill | Delphi-style docking: each child sticks to an edge or fills what is left, in the order added. | `enhancement`, `layout`, `usability`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `src/layout/align.rs` (new), `pushrod-docs` |
| 1.2 | Application shell: main window with menu bar, toolbar, content, and status bar | `AppShell` builds the standard main window and wires the standard actions. | `enhancement`, `app`, `usability`, `suite-mvp`, `size/L` | N | Y | L | `pushrod-widgets/src/shell/` (new), `pushrod-docs` |
| 1.3 | Standard menus: Application, File, Edit, View, Window, Help | The standard menus and items, in a fixed order, with standard wording, that apps extend. | `enhancement`, `app`, `nextstep`, `usability`, `suite-mvp`, `size/M` | N | Y | M | `pushrod-widgets/src/shell/menus.rs`, `pushrod-docs` |
| 1.4 | Keyboard alternatives: reserved, required, and recommended shortcuts, overridable for every Pushrod app | One shortcut table in three NeXT groups; users override it for all Pushrod apps at once. | `enhancement`, `nextstep`, `usability`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `src/action.rs`, `pushrod-widgets/src/shell/keys.rs`, `pushrod-docs` |
| 1.5 | Document model: new, open, save, save as, revert, dirty state, and close and quit prompts | Document-based apps get the whole document life cycle, the same in every app. | `enhancement`, `app`, `usability`, `suite-mvp`, `size/L` | N | Y | L | `pushrod-widgets/src/shell/document.rs`, `pushrod-docs` |
| 1.6 | Application settings: typed per-app settings in the platform's config directory | Load and save settings safely, with defaults and versioned migration. | `enhancement`, `app`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `pushrod-widgets/src/shell/settings.rs`, `pushrod-docs` |
| 1.7 | Info panel and Preferences panel in the shell | Standard Info (About) and Preferences panels, built from the extra-widgets About and Settings dialogs. | `enhancement`, `app`, `nextstep`, `suite-mvp`, `size/S` | N | Y | S | `pushrod-widgets/src/shell/panels.rs`, `pushrod-extra-widgets`, `pushrod-docs` |
| 1.8 | Single instance and opening files: command line, drop on the window, second launch | A second launch hands its files to the running app; files open from the command line or by dropping them. | `enhancement`, `app`, `platform`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `pushrod-widgets/src/shell/instance.rs`, `pushrod-sdl2`, `pushrod-docs` |
| 1.9 | Recent documents and reopening documents at start | Open Recent menu and optional restore of the documents open at last quit. | `enhancement`, `app`, `usability`, `suite-mvp`, `size/S` | N | Y | S | `pushrod-widgets/src/shell/recent.rs`, `pushrod-docs` |
| 1.10 | Error report dialog: unexpected errors and panics shown in a Pushrod alert | Errors never vanish: a flat alert with a summary, details to copy, and a log file. | `enhancement`, `app`, `reliability`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `pushrod-widgets/src/shell/report.rs`, `pushrod-docs` |
| 1.11 | Panels: utility windows that float above their app (inspector, find, fonts) | NeXT panels: secondary windows that stay above their app, hide with it, and don't become the main window. | `enhancement`, `nextstep`, `size/M` | N | N | M | `pushrod-widgets/src/shell/panels.rs`, `src/engine.rs`, `pushrod-docs` |
| 1.12 | Services: apps offer commands to each other through a Services menu | NeXT Services: a Pushrod app offers commands (for example "Calculate selection") that other Pushrod apps list. | `enhancement`, `nextstep`, `size/L` | Y | N | L | `pushrod-widgets/src/shell/services.rs`, `pushrod-docs` |
| 1.13 | Chassis template: Pushrod application with the shell | New Chassis projects can start as a shell application, with document or non-document variants. | `chassis`, `enhancement`, `suite-mvp`, `size/S` | N | Y | S | `chassis/templates/`, `pushrod-docs` |
| 1.14 | Shell guide, reference application, and Showcase page | A guide to the shell, a small reference app using every shell feature, and a Showcase page. | `documentation`, `showcase`, `suite-mvp`, `size/S` | N | Y | S | `pushrod-docs`, `pushrod-showcase`, `examples/` |

### 1.1: Align layout: dock children to the top, bottom, left, right, or fill

**Problem Statement.** A main window is a toolbar at the top, a status bar at the bottom, perhaps a side panel, and content filling the rest. Pushrod's row, column, form, grid and stack layouts can build this, but only by nesting several of them. Delphi solved this with one property, `Align` (`alTop`, `alBottom`, `alLeft`, `alRight`, `alClient`), and it was the most-used layout tool in Delphi. The dock layout (extra widgets 5.5, #476) is a different feature: tabbed panes the user rearranges.

**Solution / Scope.**
- A new layout, `AlignLayout`. Each child has `Align::Top`, `Bottom`, `Left`, `Right`, `Fill` or `None`.
- **Order.** Children are placed in the order added: each edge child takes its preferred size along its edge and the full length of what remains. The `Fill` child gets the rest, and only one child may fill.
- **`None` children** keep their fixed position, as in an absolutely positioned container.
- **Splitters.** Optionally, a 1 px splitter between an edge child and the rest lets the user resize it; the size is remembered through 1.32 (#467).
- **Hidden children** take no space.
- **Size hints.** The minimum size hint adds up the edge children, so a window can't shrink below its toolbar and status bar.
- **In Chassis,** `Align` appears in the inspector for children of an `AlignLayout` container.

```text
 add order: toolbar(Top) · status(Bottom) · sidebar(Left) · content(Fill)
 ┌──────────────── toolbar ────────────────┐
 ├─────────┬───────────────────────────────┤
 │ sidebar │ content (fill)                │
 ├─────────┴───────────────────────────────┤
 └──────────────── status ─────────────────┘
```

**Acceptance Criteria.**
- [ ] The five alignments lay out as described, in add order, at any window size.
- [ ] Hidden children free their space, and showing them again restores the layout.
- [ ] The minimum size hint keeps edge children from overlapping.
- [ ] Optional splitters resize edge children, and the sizes are remembered.
- [ ] Unit tests, plus golden screenshots at three window sizes.

**Parallelism / Dependencies.** Parallelizable. Requires the layout managers (5.5, #116; done). Splitter memory uses 1.32 (#467).

**Technical Stack.** Rust, Pushrod layout API.

**Documentation.** `pushrod-docs/docs/layouts/align.md` ("Align layout", in **Layouts**). Screenshots: `align-layout.png`, `align-layout-splitter.png`.

### 1.2: Application shell: main window with menu bar, toolbar, content, and status bar

**Problem Statement.** Every app builds the same main window and wires up the same Quit, Hide, About, Preferences and Window actions, and each one does it slightly differently. That variation is the inconsistency this suite exists to remove.

**Solution / Scope.**
- `AppShell::new(app_id, name)` creates the main window. It is an `AlignLayout` (1.1) holding:
  - the menu bar (top, 1.3);
  - an optional toolbar (top);
  - the app's content (fill);
  - an optional status bar (bottom).
- **The shell owns the application-level actions:**
  - Info (1.7);
  - Preferences (1.7);
  - Hide, where the platform supports it;
  - Quit, with document prompts (1.5);
  - window commands (Minimize, Zoom, Bring All to Front).
- **The app supplies** its content form (from Chassis), its own menus and actions, and optional toolbar items bound to actions (9.5, #97).
- **Window state:** size, position and split positions are restored (1.32, #467).
- **Platform differences live here and nowhere else:** Cmd on macOS vs. Ctrl elsewhere, and "Quit" vs. "Exit" wording follows the GUIdelines (Quit everywhere).

**Acceptance Criteria.**
- [ ] A ten-line app gets the full main window, menus and actions.
- [ ] Quit, Info, Preferences and the window commands work the same on Linux, Windows and macOS.
- [ ] The app's own menus and toolbar merge into the standard ones in the right places.
- [ ] Window state is restored on the next start.
- [ ] Tests drive the shell headless and check that every standard action exists.

**Parallelism / Dependencies.** Requires 1.1, 1.3, 9.5 (#97), and 1.32 (#467).

**Technical Stack.** Rust, `pushrod-widgets`, `pushrod-extra-widgets`.

**Documentation.** `pushrod-docs/docs/guides/application-shell.md` ("The application shell", in **Guides**). Screenshot: `app-shell.png`.

### 1.3: Standard menus: Application, File, Edit, View, Window, Help

**Problem Statement.** Menu order, item names and placement vary between applications (for example "Preferences" under Edit, Tools or File; "Exit" vs. "Quit"), so users hunt for the same command in every app. NeXTSTEP fixed one main menu structure that every application followed.

**Solution / Scope.**
- **Standard menus, in this order:**
  - **Application menu** (named after the app): Info, Preferences, Services (1.12), Hide, Quit.
  - **File:** New, Open, Open Recent, Close, Save, Save As, Revert, Page setup and print when an app supports them.
  - **Edit:** Undo, Redo, Cut, Copy, Paste, Delete, Select All, Find.
  - **View**, app-defined.
  - **Window:** Minimize, Zoom, the list of windows.
  - **Help:** the app's help, and Report a Problem (1.10).
- **Inserting app menus.** Apps add menus between Edit and Window, and add items at named anchors (for example "after Save As").
- **Wording rules:** an ellipsis when the command opens a dialog, and title case.
- **State.** Items are enabled from their actions' state, and items an app doesn't support are removed rather than greyed.
- The menu bar is today's Pushrod menu bar (2.11, #37). The NeXT vertical main menu option is 2.12.

**Acceptance Criteria.**
- [ ] Every shell app shows the same menus in the same order, with the same names and shortcuts.
- [ ] Apps can add menus and items only at defined anchors.
- [ ] Undo and Redo, and Cut, Copy and Paste, follow the focused widget's state.
- [ ] A conformance test lists the menus of each app and compares them with the standard.

**Parallelism / Dependencies.** Requires 2.11 (#37) and 9.5 (#97). Pairs with 1.4.

**Technical Stack.** Rust, `pushrod-widgets::menu`.

**Documentation.** `pushrod-docs/docs/guides/application-shell.md`, section "Standard menus". Screenshot: `app-shell-menus.png`.

### 1.4: Keyboard alternatives: reserved, required, and recommended shortcuts, overridable for every Pushrod app

**Problem Statement.** Shortcuts drift between applications: Ctrl+Y redoes in one app and deletes a line in another. NeXTSTEP grouped keyboard alternatives into **reserved** (every app must use them for those commands), **required** (every app that has the command must use them) and **recommended**, and let users change them for every application at once ([NeXTSTEP UIG, Release 3](https://www.mirrorservice.org/sites/www.bitsavers.org/pdf/next/Release_3_Nov93/NeXTSTEP_User_Interface_Guidelines_Release_3_Nov93.pdf), chapter 3).

**Solution / Scope.**
- **One shortcut table**, in the three groups, keyed by action name:
  - reserved: Quit, Hide, Cut, Copy, Paste, Select All, Undo, Close, Save, Print;
  - required: New, Open, Save As, Find, Find Next, Redo;
  - recommended: the rest.
  - The table is per platform where a platform forces it (Cmd on macOS).
- **Defaults and conflicts.** Shell apps get the table by default. An app can't bind a reserved shortcut to anything else: debug builds panic, and the conformance kit fails.
- **User overrides** are stored in the Pushrod user settings shared by every Pushrod app (8.1). Every app reads them, so a change applies everywhere.
- **Display.** Menus show the effective shortcuts.

**Acceptance Criteria.**
- [ ] The table is documented and its defaults applied in every shell app.
- [ ] Binding a reserved shortcut to another action is rejected.
- [ ] A user override changes the shortcut in every running Pushrod app after restart, and live where possible.
- [ ] Menus always show the effective shortcut.

**Parallelism / Dependencies.** Parallelizable. Requires 9.5 (#97). The editor UI is 8.3.

**Technical Stack.** Rust, `src/action.rs`.

**Documentation.** `pushrod-docs/docs/guides/keyboard-alternatives.md` ("Keyboard alternatives", in **Guides**). Screenshot: `keyboard-alternatives-menu.png`.

### 1.5: Document model: new, open, save, save as, revert, dirty state, and close and quit prompts

**Problem Statement.** Text Editor, Image Viewer and Files all handle documents. Save prompts, "Revert", window titles showing unsaved changes, and what Quit does with unsaved work are where applications differ most, and where users lose data.

**Solution / Scope.**
- **A `Document` trait:** `read(path)`, `write(path)`, `is_dirty()`, and a display name.
- **The shell manages the life cycle:**
  - New and Open, through the Pushrod file chooser (2.12, #38);
  - Save and Save As, with atomic writes (write to a temporary file, then rename);
  - Revert to Saved;
  - a dirty marker in the window title and in the Window menu.
- **Close prompt:** a document with changes asks "Save changes to *name*?" with Save, Don't Save and Cancel, in the GUIdelines button order.
- **Quit** reviews every unsaved document in turn, or offers to review all of them.
- **Files on disk.** The shell watches open files and offers to reload when one changes on disk.
- **Document windows:** one window per document, or tabs (5.3), chosen by the app.

**Acceptance Criteria.**
- [ ] No unsaved change is lost through Close, Quit, or a window manager close.
- [ ] Saves are atomic: a crash during a save leaves the old file intact.
- [ ] Revert restores the file's contents, and the dirty state clears.
- [ ] A file changed on disk by another program prompts a reload.
- [ ] Tests cover every prompt path with a fake document.

**Parallelism / Dependencies.** Requires 1.2 and 2.12 (#38). Multiple document windows need 1.16 (#82); tabs work without it.

**Technical Stack.** Rust, `notify` (file watching).

**Documentation.** `pushrod-docs/docs/guides/documents.md` ("Documents", in **Guides**). Screenshot: `document-save-prompt.png`.

### 1.6: Application settings: typed per-app settings in the platform's config directory

**Problem Statement.** Every app needs to remember its settings. Hand-rolled settings files end up in odd places, break when fields change, and get corrupted on a crash.

**Solution / Scope.**
- **API:** `Settings<T: Serialize + Deserialize + Default>`, stored as `settings.toml` in the platform config directory, under the app's id (`dirs`).
- **Reliability:**
  - atomic writes;
  - unknown fields kept;
  - a `version` field with migration functions;
  - a corrupt file moved aside, with defaults used and a notice shown.
- **Change events.** The app gets an event when its settings change (for example from its Preferences panel).
- **Window and layout state** stays in 1.32 (#467). This issue covers app settings.

**Acceptance Criteria.**
- [ ] Settings round-trip; old versions migrate; a corrupt file never crashes the app.
- [ ] Files land in the right directory on Linux, Windows and macOS.
- [ ] Tests cover migration and corruption.

**Parallelism / Dependencies.** Parallelizable. Requires 1.32 (#467) for the shared storage location.

**Technical Stack.** Rust, `serde`, `toml`, `dirs`.

**Documentation.** `pushrod-docs/docs/guides/application-settings.md` ("Application settings", in **Guides**). Documentation only, no screenshots.

### 1.7: Info panel and Preferences panel in the shell

**Problem Statement.** NeXT apps all had an Info panel and a Preferences panel in the same place and with the same layout. Today every app would design its own.

**Solution / Scope.**
- **Info panel:** built from the extra-widgets About dialog (6.6, #284). It shows the icon, name, version, copyright, license, credits, and the support links (3.8). The text comes from the app's metadata (3.2).
- **Preferences panel:** built from the Settings dialog (6.5, #283). The app adds pages (Chassis forms) bound to its settings (1.6). Pages apply immediately, with no OK or Cancel, following the GUIdelines.
- Both open from the Application menu (1.3), once per app: a second request brings the existing panel to the front.

**Acceptance Criteria.**
- [ ] Every shell app has both panels, in the same place with the same layout.
- [ ] Preferences changes apply immediately and persist.
- [ ] Opening either panel twice brings the existing one forward.

**Parallelism / Dependencies.** Requires 1.2, 1.6, #283 and #284.

**Technical Stack.** Rust, `pushrod-extra-widgets`.

**Documentation.** `pushrod-docs/docs/guides/application-shell.md`, section "Info and Preferences". Screenshots: `info-panel.png`, `preferences-panel.png`.

### 1.8: Single instance and opening files: command line, drop on the window, second launch

**Problem Statement.** Double-clicking a document should open it in the running app, not start a second copy that fights over settings. Opening files from the command line or by dropping them on the window should work the same in every app.

**Solution / Scope.**
- **Single instance (opt-in per app):** a second launch sends its arguments to the first through a local socket or named pipe, then exits. The first instance opens the files and comes to the front.
- **Opening files:**
  - command-line paths open as documents (1.5);
  - files dropped on the main window open;
  - on macOS, the system's open-document events are routed to the same handler.
- **One `on_open_files` callback** handles all three paths.

**Acceptance Criteria.**
- [ ] A second launch with a file opens that file in the running instance on every platform.
- [ ] Command-line files and dropped files open through the same path.
- [ ] Apps that opt out start a new instance as today.

**Parallelism / Dependencies.** Parallelizable. Requires 1.5. File drops on the window need the SDL drop-file event, which SDL2 already supports.

**Technical Stack.** Rust, `interprocess` (local sockets), SDL2 drop events.

**Documentation.** `pushrod-docs/docs/guides/documents.md`, section "Opening files". Documentation only, no screenshots.

### 1.9: Recent documents and reopening documents at start

**Problem Statement.** Recent documents should appear in the same place in every app, and a user should be able to choose to pick up where they left off.

**Solution / Scope.**
- **File → Open Recent** uses the extra-widgets recent files menu (6.10, #309), with Clear Menu. Missing files are pruned when the menu is shown.
- **The list** is stored with the app's settings (1.6).
- **Optional reopen:** an app setting, shown in its Preferences, reopens the documents that were open at last quit.

**Acceptance Criteria.**
- [ ] Opening or saving a document adds it to Open Recent, which holds the ten most recent by default.
- [ ] Missing files disappear from the menu.
- [ ] With reopen on, the same documents open after a restart.

**Parallelism / Dependencies.** Requires 1.5, 1.6 and #309.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/guides/documents.md`, section "Recent documents". Screenshot: `open-recent-menu.png`.

### 1.10: Error report dialog: unexpected errors and panics shown in a Pushrod alert

**Problem Statement.** When a desktop app fails, it often just disappears or prints to a terminal nobody sees. Pushrod already returns `Result`s (1.25, #138) and has a panic policy (7.13, #456), but nothing presents failures to the user consistently.

**Solution / Scope.**
- **Unexpected errors** returned to the shell, and panics caught at the panic boundary, show a flat alert. It gives:
  - a one-line summary;
  - Show Details (the error chain and a backtrace, if any);
  - Copy Details;
  - Quit or Continue, where continuing is safe.
- **Logging.** Errors are written to a log file in the app's data directory, through the `log` facade (7.12, #455).
- **Recovery.** Unsaved documents are saved to a recovery folder before quitting after a panic, and offered at the next start.
- **No network.** Nothing is sent anywhere: the user copies the details if they want to report the problem. Help → Report a Problem opens the log folder.

**Acceptance Criteria.**
- [ ] A forced error and a forced panic both show the alert, with the details available.
- [ ] Documents with changes are recovered after a panic.
- [ ] The log file is written and rotated.

**Parallelism / Dependencies.** Parallelizable. Requires 7.13 (#456), 7.12 (#455) and 1.5.

**Technical Stack.** Rust, `log`, `std::panic`.

**Documentation.** `pushrod-docs/docs/guides/error-reports.md` ("Error reports", in **Guides**). Screenshot: `error-report.png`.

### 1.11: Panels: utility windows that float above their app (inspector, find, fonts)

**Problem Statement.** NeXT apps used **panels** (the Inspector, Find and Font panels) that float above the app's windows, hide when the app hides, and never become the main window. Files' inspector (6.9) and the Text Editor's find panel need them.

**Solution / Scope.**
- A `Panel` window kind:
  - it stays above its app's windows and doesn't appear in the window list;
  - it remembers its position;
  - it can be "utility" (it doesn't take keyboard focus unless clicked into).
- **Hiding.** Panels hide when their app loses focus, as an option per panel.
- **Inspector panels** follow the main window's selection through a selection-changed event.
- **Platforms.** Implemented with SDL2's utility and always-on-top window flags where available. Limitations are documented per platform, especially on Wayland.

**Acceptance Criteria.**
- [ ] Panels float above their app's windows and below other apps' windows where the platform allows.
- [ ] An inspector panel updates as the selection changes.
- [ ] Platform limitations are listed in the docs.

**Parallelism / Dependencies.** Requires multiple windows, 1.16 (#82).

**Technical Stack.** Rust, SDL2 window flags.

**Documentation.** `pushrod-docs/docs/guides/application-shell.md`, section "Panels"; `pushrod-docs/docs/platforms/` limitation notes. Screenshot: `inspector-panel.png`.

### 1.12: Services: apps offer commands to each other through a Services menu

**Problem Statement.** NeXTSTEP's Services let any app use another app's abilities on the current selection (for example, calculate the selected expression, or open the selected path in Files). Between Pushrod apps this can work on every platform without OS support.

**Solution / Scope.**
- **Declaring services.** An app lists its services in its metadata (3.2): name, accepted data types (text, paths), and what it returns.
- **Discovery.** Installed Pushrod apps register their services in a per-user registry file.
- **The Services menu** in the Application menu (1.3) shows the services that accept the current selection's type.
- **Running a service** launches or contacts the provider through the single-instance channel (1.8) and replaces or inserts the result.
- **First services:**
  - Calculator: Calculate Selection;
  - Files: Reveal Path;
  - Text Editor: New Document with Selection.

**Acceptance Criteria.**
- [ ] Selecting "2+2" in the Text Editor and choosing Services → Calculate Selection inserts 4.
- [ ] Services show only for matching data types.
- [ ] A provider that isn't running is launched.

**Parallelism / Dependencies.** Parallelizable. Requires 1.3, 1.8, 3.2, and at least two suite apps.

**Technical Stack.** Rust, `interprocess`.

**Documentation.** `pushrod-docs/docs/guides/services.md` ("Services", in **Guides**). Screenshot: `services-menu.png`.

### 1.13: Chassis template: Pushrod application with the shell

**Problem Statement.** Each suite app, and any new Pushrod app, should start from the shell rather than an empty window.

**Solution / Scope.**
- Add two templates to Chassis's project templates (6.4, #205):
  - **Shell application**, a single window;
  - **Document application**, using the document model with a sample `Document` type.
- Both include metadata (3.2), the Info and Preferences panels, and a content form ready to design.

**Acceptance Criteria.**
- [ ] New Project offers both templates.
- [ ] Each builds and runs from Chassis with all shell features working.

**Parallelism / Dependencies.** Requires 1.2, 1.5, 1.7 and Chassis 6.4 (#205).

**Technical Stack.** Rust, Chassis templates.

**Documentation.** `pushrod-docs/docs/chassis/` page on project templates, section "Shell applications". Screenshot: `chassis-new-shell-project.png`.

### 1.14: Shell guide, reference application, and Showcase page

**Problem Statement.** The shell is only useful if it's easy to learn and demonstrated.

**Solution / Scope.**
- `examples/shell-notes/`: a small document app (plain notes, with fictional sample text) that uses every shell feature.
- A Showcase page demonstrating the shell's parts live.
- The guide pages of 1.2–1.10 finished, with a "Build your first shell app" tutorial.

**Acceptance Criteria.**
- [ ] The example builds in CI and uses every shell feature.
- [ ] The Showcase page exists, and the completeness test covers it.
- [ ] The tutorial reproduces the example.

**Parallelism / Dependencies.** Requires 1.1–1.10.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/guides/application-shell.md` tutorial section. Screenshot: `showcase-page-shell.png`.

---

## Epic 2: Pushrod GUIdelines (v2)

The rules every Pushrod app follows, so consistency doesn't depend on each developer's taste. They are modelled on the NeXTSTEP and OpenStep guidelines for behavior and structure, and on Pushrod's design philosophy for looks. They are published as a new **GUIdelines** section of the documentation site with Pushrod v2, and enforced by the conformance kit (2.11).

```text
 pushrod-docs/docs/guidelines/
   index.md            principles (2.1)
   windows-and-panels.md (2.2)   menus-and-keyboard.md (2.3)   dialogs-and-alerts.md (2.4)
   controls.md (2.5)   text-and-selection.md (2.6)   mouse-and-pointer.md (2.7)
   layout-and-spacing.md (2.8)   feedback.md (2.9)   wording.md (2.10)
 pushrod-guidelines crate ─ conformance kit (2.11) ─ runs in every app's tests
```

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 2.1 | GUIdelines: principles and the GUIdelines section of the docs | Why consistency, the NeXT sources, what's a rule vs. a suggestion, and how rules change. | `documentation`, `guidelines`, `nextstep`, `size/S` | N | N | S | `pushrod-docs` |
| 2.2 | GUIdelines: windows and panels | Main and key windows, panels, dialogs, window placement, titles, and closing. | `documentation`, `guidelines`, `nextstep`, `parallelizable`, `size/S` | Y | N | S | `pushrod-docs` |
| 2.3 | GUIdelines: menus and keyboard alternatives | Menu order and wording, ellipsis rule, the reserved, required and recommended shortcut table. | `documentation`, `guidelines`, `nextstep`, `parallelizable`, `size/M` | Y | N | M | `pushrod-docs` |
| 2.4 | GUIdelines: dialogs and alerts | Button order (default rightmost), wording, destructive actions, Cancel and Escape. | `documentation`, `guidelines`, `nextstep`, `parallelizable`, `size/S` | Y | N | S | `pushrod-docs` |
| 2.5 | GUIdelines: choosing controls | Which control for which job: check box vs. switch, radio vs. choice button, slider vs. spin box. | `documentation`, `guidelines`, `parallelizable`, `size/S` | Y | N | S | `pushrod-docs` |
| 2.6 | GUIdelines: text and selection | Clicking, double- and triple-clicking, arrow keys, drag-selecting, and editing behavior. | `documentation`, `guidelines`, `nextstep`, `parallelizable`, `size/S` | Y | N | S | `pushrod-docs` |
| 2.7 | GUIdelines: mouse and pointer | Clicking, multiple-clicking, dragging and pressing, pointer shapes, and responsiveness. | `documentation`, `guidelines`, `nextstep`, `parallelizable`, `size/S` | Y | N | S | `pushrod-docs` |
| 2.8 | GUIdelines: layout and spacing | Margins, spacing, alignment, label placement, and type sizes, with Chassis snapping values to match. | `documentation`, `guidelines`, `layout`, `parallelizable`, `size/M` | Y | N | M | `pushrod-docs`, `chassis` |
| 2.9 | GUIdelines: feedback | Progress, busy pointer, toasts vs. alerts, no sounds, and errors. | `documentation`, `guidelines`, `parallelizable`, `size/S` | Y | N | S | `pushrod-docs` |
| 2.10 | GUIdelines: wording | Labels, capitalization, messages, and plain language. | `documentation`, `guidelines`, `parallelizable`, `size/S` | Y | N | S | `pushrod-docs` |
| 2.11 | GUIdelines conformance kit | The `pushrod-guidelines` crate: tests that check an app's menus, shortcuts, dialog buttons, spacing and wording. | `quality`, `guidelines`, `size/L` | N | N | L | `pushrod-guidelines/` (new), `pushrod-docs` |
| 2.12 | Menu presentation: optional NeXT-style vertical main menu | A vertical main menu as a user preference alongside the menu bar, for every Pushrod app. | `enhancement`, `nextstep`, `widget`, `size/L` | N | N | L | `pushrod-widgets/src/menu/`, `pushrod-docs` |

### 2.1: GUIdelines: principles and the GUIdelines section of the docs

**Problem Statement.** Without written rules, consistency depends on each developer's memory and taste.

**Solution / Scope.**
- A **GUIdelines** section in `pushrod-docs` with principles:
  - consistency first;
  - behavior from NeXTSTEP and OpenStep, looks from Pushrod's design philosophy;
  - user control;
  - forgiveness (undo over confirmation);
  - no surprises across platforms.
- **Rule wording.** Every rule is marked **must** or **should**, and **must** rules are checked by the kit (2.11) where possible.
- **Change process.** How rules change: a rule changes only with a changelog entry and a kit update.
- **Sources** cited throughout: the NeXTSTEP 3 and 3.3 guidelines and the OpenStep guidelines (see Description).

**Acceptance Criteria.**
- [ ] The section exists with principles, the must/should convention, and the change process.
- [ ] The site builds, and the section appears in the navigation.

**Parallelism / Dependencies.** None. Each later issue in this epic adds a page.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/index.md` ("GUIdelines", new top-level section). Documentation only, no screenshots.

### 2.2: GUIdelines: windows and panels

**Problem Statement.** Users need one model of which window is acting and which is just helping.

**Solution / Scope.**
- **Window roles,** following NeXTSTEP: the **main window** (the document being worked on) vs. the **key window** (the one receiving keystrokes, which may be a panel).
- **Kinds of window:** panels (1.11); modal dialogs only for questions that must be answered now.
- **Placement and titles:**
  - new windows cascade from the main window;
  - titles show the document name and its dirty marker.
- **Closing and quitting:**
  - closing a document window never quits an app that has other windows;
  - closing the last window of a single-window app quits it.

**Acceptance Criteria.**
- [ ] The page covers roles, panels, dialogs, placement, titles and closing, with must/should marked.
- [ ] Examples come from the suite apps.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/windows-and-panels.md`. Screenshots: `guidelines-main-key-window.png`, `guidelines-panel.png`.

### 2.3: GUIdelines: menus and keyboard alternatives

**Problem Statement.** Menus and shortcuts are the most visible inconsistency between apps.

**Solution / Scope.**
- **Menus:**
  - the standard menus and their order (1.3);
  - where app menus go;
  - item wording: title case, an ellipsis when more input is needed;
  - removing rather than disabling commands an app doesn't support;
  - context menus only repeat commands that exist in the main menus.
- **Keyboard alternatives:**
  - the full reserved, required and recommended table (1.4), per platform;
  - mnemonics;
  - user overrides.

**Acceptance Criteria.**
- [ ] The page includes the complete shortcut table, matching the shell's table exactly (a test compares them).
- [ ] Every menu rule is marked must or should.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1, 1.3 and 1.4.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/menus-and-keyboard.md`. Screenshot: `guidelines-standard-menus.png`.

### 2.4: GUIdelines: dialogs and alerts

**Problem Statement.** Button order and wording in dialogs is the classic cross-toolkit inconsistency: GNOME puts the default button on the right, Windows on the left of Cancel, and Qt depends on the platform.

**Solution / Scope.**
- **Button order (one order on every platform):** the default button rightmost, Cancel to its left, and a destructive alternative ("Don't Save") at the far left.
- **Button labels** are verbs ("Save", "Delete"), never "Yes"/"No"/"OK" for questions.
- **Keys:** Return activates the default button, and Escape cancels.
- **Destructive actions** are never the default.
- **When to use which:** alerts vs. non-modal message bars vs. toasts.
- **Built-in enforcement.** The shell's alert builders apply these rules automatically.

**Acceptance Criteria.**
- [ ] The page covers order, labels, keys, destructive actions and alert types.
- [ ] Pushrod's alert widget (2.9, #35) defaults follow the page; any difference is filed as an issue.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/dialogs-and-alerts.md`. Screenshots: `guidelines-alert-order.png`, `guidelines-save-prompt.png`.

### 2.5: GUIdelines: choosing controls

**Problem Statement.** The same choice gets presented with different controls in different apps.

**Solution / Scope.** One table that matches each job to a control, with do and don't examples from the Showcase:
- on/off: a check box in forms, a switch for settings that apply immediately;
- one of a few: radio buttons;
- one of many: a choice button;
- a number in a range: a slider, or a spin box for exact values;
- and so on.

**Acceptance Criteria.**
- [ ] Every standard and extra widget appears in the table or is listed as special-purpose.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/controls.md`. Screenshot: `guidelines-controls.png`.

### 2.6: GUIdelines: text and selection

**Problem Statement.** Text selection and editing must feel identical in every text field, text area and editor.

**Solution / Scope.**
- **Selection, following NeXTSTEP's text chapter:**
  - click to place the caret;
  - double-click selects a word, triple-click a line or paragraph;
  - Shift extends, and arrow keys move by character, word, line and document.
- **Editing behaviors:**
  - drag-and-drop text;
  - paste as plain text by default;
  - undo grouping.
- **Platform differences** in key bindings are recorded with the platform key bindings issue (1.28, #440).

**Acceptance Criteria.**
- [ ] The page lists every behavior.
- [ ] Pushrod's text field, text area and the code editor are checked against it, and differences are filed.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/text-and-selection.md`. Documentation only, no screenshots.

### 2.7: GUIdelines: mouse and pointer

**Problem Statement.** Clicking, dragging and pointer feedback need to be the same everywhere.

**Solution / Scope.**
- **Actions,** following NeXTSTEP: clicking, multiple-clicking, dragging and pressing (hold to open a pop-up).
- **Modifier keys with the mouse** (Shift and Ctrl/Cmd for selection).
- **Pointer shapes** and when to show each (9.9, #101).
- **Responsiveness:** give feedback within 100 ms, and show a busy pointer after a short delay.

**Acceptance Criteria.**
- [ ] The page covers each action, modifier and pointer shape.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1 and #101.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/mouse-and-pointer.md`. Screenshot: `guidelines-pointers.png`.

### 2.8: GUIdelines: layout and spacing

**Problem Statement.** Uneven margins and spacing are what make an app look amateur.

**Solution / Scope.**
- **One spacing scale** (for example 4, 8, 12, 16, 24 logical pixels) and its uses: window margins, groups, control rows, label-to-field gaps.
- **Alignment:** labels right-aligned beside their fields in form layouts, and buttons aligned to the right.
- **Text:** type sizes for body, captions and headings.
- **Defaults to match:** Chassis's snapping grid and the layout defaults follow the scale.

**Acceptance Criteria.**
- [ ] The page defines the scale and its uses.
- [ ] Layout defaults and Chassis snapping use the scale.
- [ ] The kit (2.11) can measure spacing in a form.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1.

**Technical Stack.** Docusaurus, Pushrod layout defaults, Chassis.

**Documentation.** `pushrod-docs/docs/guidelines/layout-and-spacing.md`. Screenshot: `guidelines-spacing.png`.

### 2.9: GUIdelines: feedback

**Problem Statement.** Apps need one consistent way to show progress, success and failure.

**Solution / Scope.**
- **Progress:**
  - a determinate progress bar when the length is known;
  - a busy spinner when it isn't;
  - a progress panel for long operations that can be cancelled (Files' copies).
- **Messages:**
  - toasts for things that need no answer;
  - message bars for problems in a view;
  - alerts only when an answer is needed;
  - errors through the error report dialog (1.10).
- **No sounds.**

**Acceptance Criteria.**
- [ ] The page covers each feedback type and when to use it.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/feedback.md`. Screenshot: `guidelines-feedback.png`.

### 2.10: GUIdelines: wording

**Problem Statement.** Inconsistent wording ("Exit"/"Quit", "Settings"/"Preferences"/"Options") breaks the sense of one system.

**Solution / Scope.**
- **A glossary** of standard terms (Quit, Preferences, Info, Close, Delete vs. Move to Trash).
- **Capitalization rules:** title case for menus and buttons, sentence case for labels and messages.
- **Message style:** say what happened and what to do, without blame or jargon.
- **Sample data:** fictional only.

**Acceptance Criteria.**
- [ ] The glossary covers every term used by the shell.
- [ ] The kit checks menu and button capitalization.

**Parallelism / Dependencies.** Parallelizable. Requires 2.1.

**Technical Stack.** Docusaurus.

**Documentation.** `pushrod-docs/docs/guidelines/wording.md`. Documentation only, no screenshots.

### 2.11: GUIdelines conformance kit

**Problem Statement.** Guidelines that aren't checked drift. NeXT relied on review; Pushrod can test.

**Solution / Scope.**
- A `pushrod-guidelines` crate with test helpers that load an app's shell headless and check:
  - the menus against 1.3 and 2.3;
  - reserved shortcuts;
  - dialog button order and labels (2.4);
  - spacing in every form against the scale (2.8);
  - wording and capitalization (2.10);
  - accessibility names present.
- **Report.** Failures name the rule and its page.
- **Exceptions.** An app can allow an exception with a written reason, listed in the report.
- **Every suite app** runs the kit in CI.

**Acceptance Criteria.**
- [ ] The kit runs headless in CI for each suite app.
- [ ] Each must-rule marked as checkable is checked, and a deliberate violation fails with the rule's link.

**Parallelism / Dependencies.** Requires 2.1–2.10 and 1.2.

**Technical Stack.** Rust, Pushrod headless backend.

**Documentation.** `pushrod-docs/docs/guidelines/conformance-kit.md` ("Checking an app against the GUIdelines"). Documentation only, no screenshots.

### 2.12: Menu presentation: optional NeXT-style vertical main menu

**Problem Statement.** NeXTSTEP's main menu was a vertical column at the top-left, with submenus that could be torn off and kept open. Pushrod's menu bar (2.11, #37) is horizontal and inside the window.

**Decision (2026-12-09).** Offer both. The menu bar stays the default, and the vertical main menu is a user preference in Preferences (8.4), not an app choice.

**Solution / Scope.**
- The same menus (1.3) are presented as a vertical, movable menu column inside the app's main window area, with:
  - tear-off submenus as panels (1.11);
  - the position remembered.
- **Consistency.** Keyboard alternatives and mnemonics are identical in both presentations.

**Acceptance Criteria.**
- [ ] The GUIdelines describe both presentations.
- [ ] Switching the preference changes every Pushrod app's menus after restart, and every command is reachable both ways.

**Parallelism / Dependencies.** Requires 1.3. Tear-offs need 1.11.

**Technical Stack.** Rust, `pushrod-widgets::menu`.

**Documentation.** `pushrod-docs/docs/guidelines/menus-and-keyboard.md`, section "Menu presentation". Screenshot: `vertical-main-menu.png`.

---

## Epic 3: Suite workspace, packaging, and distribution

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 3.1 | Suite workspace: `pushrod-apps/` with one crate per app and shared CI | Workspace layout, naming, shared lints, and CI that builds and tests every app on three platforms. | `app`, `ci`, `suite-mvp`, `size/S` | N | Y | S | `pushrod-apps/` (new), `.github/workflows/` |
| 3.2 | App metadata and icons: one manifest for every platform | A manifest generates the `.desktop` file and AppStream metadata, the Windows icon and version resource, and the macOS `Info.plist` and icon. | `app`, `platform`, `release`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `pushrod-apps/xtask/`, `pushrod-docs` |
| 3.3 | Linux packaging: Flatpak, and file access from the sandbox | Record the Flatpak and file chooser decisions, and each app's filesystem permissions and their reasons. | `app`, `platform`, `release`, `suite-mvp`, `size/S` | Y | Y | S | `docs/`, `pushrod-docs` |
| 3.4 | Linux packages: Flatpak | Build each app's Flatpak in CI, with icons, desktop integration and the permissions from 3.3. | `app`, `platform`, `release`, `suite-mvp`, `size/M` | N | Y | M | `pushrod-apps/packaging/linux/`, `.github/workflows/` |
| 3.5 | Windows installer and code signing | MSI or MSIX per app, with Start menu entries, file associations, and a signed installer. | `app`, `platform`, `release`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `pushrod-apps/packaging/windows/`, `.github/workflows/` |
| 3.6 | macOS app bundle, signing, and notarization | `.app` bundles in a DMG, signed with Developer ID and notarized, so Gatekeeper opens them. | `app`, `macos`, `platform`, `release`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `pushrod-apps/packaging/macos/`, `.github/workflows/` |
| 3.7 | Release workflow: tagged builds for all three platforms | A tag builds, signs and publishes every package with checksums and release notes. | `app`, `ci`, `release`, `suite-mvp`, `size/M` | N | Y | M | `.github/workflows/apps-release.yml` |
| 3.8 | Funding links: Sponsor button for Patreon and Buy Me a Coffee | `.github/FUNDING.yml`, plus links in the Info panel and on the docs site. | `documentation`, `suite-mvp`, `parallelizable`, `size/S` | Y | Y | S | `.github/FUNDING.yml`, `pushrod-docs` |

### 3.1: Suite workspace: `pushrod-apps/` with one crate per app and shared CI

**Problem Statement.** The suite apps need one home with shared build, lint and test setup, separate from the library crates.

**Solution / Scope.**
- **Layout:** `pushrod-apps/` as members of the repository workspace:
  - one crate per app (`calculator`, `text-editor`, `image-viewer`, `files`, `preferences`, `terminal`), each a Chassis project;
  - an `xtask` crate for packaging tasks;
  - binaries named `pushrod-calculator` and so on.
- **CI** builds and tests every app on Linux, Windows and macOS, and runs the conformance kit (2.11) once it exists.

**Acceptance Criteria.**
- [ ] The workspace builds.
- [ ] CI runs the apps' tests on all three platforms.
- [ ] Each app opens in Chassis.

**Parallelism / Dependencies.** Requires the Chassis MVP.

**Technical Stack.** Cargo workspaces, GitHub Actions.

**Documentation.** `pushrod-docs/docs/apps/index.md` ("The app suite", new section). Documentation only, no screenshots.

### 3.2: App metadata and icons: one manifest for every platform

**Problem Statement.** Each platform wants its own metadata and icon formats. Keeping them in sync by hand fails.

**Solution / Scope.**
- **One manifest per app (`app.toml`):** id, name, version, description, categories, file types it opens, services (1.12), license, links, and an icon (SVG source, rendered to PNG sizes).
- **`cargo xtask metadata`** generates:
  - for Linux, a `.desktop` file and AppStream `metainfo.xml`;
  - for Windows, an `.ico` and a version resource;
  - for macOS, an `Info.plist` and `.icns`.
- **The Info panel (1.7)** reads the same manifest.
- **Icons** follow the flat style: simple shapes, no gradients or shadows.

**Acceptance Criteria.**
- [ ] The generated files validate: `desktop-file-validate`, `appstreamcli validate`, and `plutil` for the plist.
- [ ] Changing the version in the manifest changes it everywhere.

**Parallelism / Dependencies.** Parallelizable. Requires 3.1.

**Technical Stack.** Rust, `resvg`, `ico`, `icns`.

**Documentation.** `pushrod-docs/docs/apps/packaging.md` ("Packaging an app"), section "Metadata and icons". Documentation only, no screenshots.

### 3.3: Linux packaging: Flatpak, and file access from the sandbox

**Problem Statement.** The suite ships on Linux as **Flatpak** (decided 2026-12-09), the usual way to ship desktop apps on Ubuntu and Pop!_OS. Flatpak runs apps in a sandbox. The normal way out is a portal: the desktop's own file dialog grants access to the file the user picks. That conflicts with Pushrod's rule that every dialog is drawn by Pushrod. The Flatpak documentation says static filesystem access should be limited, using portals instead wherever possible, and GNOME Software flags broad filesystem access as unsafe.

**Why keep the Pushrod-drawn chooser.**
- **Consistency:** the same layout, keyboard, shortcuts and behavior on every platform and every desktop. The portal dialog is GNOME's, KDE's or COSMIC's own chooser, so it would differ on each one: exactly the inconsistency the suite exists to remove.
- **Integration:** the same shelf and places as Files, the app's own document types as filters, previews, and recent documents.
- **Portability:** one code path on Windows, macOS and Linux, tested with golden screenshots.

**Decision (2026-12-09).**
- **Pushrod's chooser by default everywhere.** An app may opt into the native chooser on systems that have one, Windows and macOS (Pushrod 2.27, #488). Every suite app keeps Pushrod's.
- **Linux and other systems always use Pushrod's chooser.** There is no portal dialog, so the self-contained rule holds on Linux.
- **If Pushrod's chooser proves to be the wrong choice,** the fallback is the native chooser on Windows and macOS only.

**Solution / Scope.**
- **Static filesystem permission per app,** each justified in the manifest:
  - `home` for Calculator, Text Editor, Image Viewer and Preferences;
  - `host` for Files and Terminal, which need the whole system.
- **Accepted cost:** the store shows a broad-access warning, and the sandbox is weaker. This is documented on the install page.
- **Other permissions:**
  - Terminal runs host shells through `flatpak-spawn --host` (9.2);
  - Files talks to UDisks2 over D-Bus (6.14) and uses the host trash (6.7);
  - single instance (1.8) uses a socket in the app's runtime directory.
- **Publishing:** Flathub, plus `.flatpak` bundles on GitHub Releases.
- **Chassis** gets the same pieces in v2: the file chooser project setting (6.7, #489), and Package → Flatpak with justified permissions (7.5, #490). The suite's packaging can use them once they exist.

**Acceptance Criteria.**
- [ ] The decision is recorded in `docs/` and the packaging page.
- [ ] Each app's permissions are listed with their reasons.
- [ ] 3.4 builds to match.

**Parallelism / Dependencies.** Parallelizable. Blocks 3.4.

**Technical Stack.** Flatpak manifests.

**Documentation.** `pushrod-docs/docs/apps/packaging.md`, section "Linux"; `pushrod-docs/docs/apps/install.md`, section "Permissions". Documentation only, no screenshots.

### 3.4: Linux packages

**Problem Statement.** Linux users need installable packages that integrate with their desktop: menu entries, icons and file associations.

**Solution / Scope.**
- Build a Flatpak per app in CI (`flatpak-builder`, using the freedesktop runtime), with the generated metadata (3.2) and the permissions from 3.3.
- **Integration:** desktop entries, MIME associations, and icons in the hicolor theme.
- **Smoke test:** install each package in a clean container and start the app headless.

**Acceptance Criteria.**
- [ ] Flatpaks install and run on Ubuntu LTS, Fedora and Pop!_OS.
- [ ] Apps appear in the desktop's app menu with icons.
- [ ] File associations work.

**Parallelism / Dependencies.** Requires 3.2 and 3.3.

**Technical Stack.** `flatpak-builder`, `flatpak-cargo-generator`.

**Documentation.** `pushrod-docs/docs/apps/packaging.md`, section "Linux"; `pushrod-docs/docs/apps/install.md` ("Installing the apps"). Documentation only, no screenshots.

### 3.5: Windows installer and code signing

**Problem Statement.** Unsigned Windows installers trigger SmartScreen warnings, which makes the apps look untrustworthy.

**Solution / Scope.**
- **Installer:** an MSI (`cargo-wix`) or MSIX per app, with Start menu entries, file associations from the manifest, and uninstall.
- **Signing:** the installer and executables are signed in CI. A code signing certificate is a maintainer step, listed in the PR; until it exists, builds are unsigned and the docs say so.

**Acceptance Criteria.**
- [ ] The installer installs, associates file types and uninstalls cleanly on Windows 11.
- [ ] Signed builds pass signature verification (`signtool verify`).

**Parallelism / Dependencies.** Parallelizable. Requires 3.2.

**Technical Stack.** `cargo-wix` or MSIX tooling, `signtool`.

**Documentation.** `pushrod-docs/docs/apps/packaging.md`, section "Windows". Documentation only, no screenshots.

### 3.6: macOS app bundle, signing, and notarization

**Problem Statement.** macOS blocks or warns about apps that aren't signed with a Developer ID and notarized.

**Solution / Scope.**
- **Bundle:** an `.app` (from 3.2) holding a universal binary (arm64 and x86_64), packed into a DMG.
- **Signing and notarization:**
  - signing with hardened runtime;
  - notarization with `notarytool`, then stapling.
- **Credentials:** an Apple Developer account is a maintainer step, listed in the PR.

**Acceptance Criteria.**
- [ ] A downloaded DMG opens and the app launches without Gatekeeper warnings.
- [ ] `spctl --assess` passes.

**Parallelism / Dependencies.** Parallelizable. Requires 3.2.

**Technical Stack.** `cargo-bundle` or the xtask, `codesign`, `notarytool`.

**Documentation.** `pushrod-docs/docs/apps/packaging.md`, section "macOS". Documentation only, no screenshots.

### 3.7: Release workflow: tagged builds for all three platforms

**Problem Statement.** Releases have to be repeatable and need only one person.

**Solution / Scope.**
- Pushing a tag `<app>-v<version>` builds, signs and packages that app for all platforms.
- **Publishing:** packages, `SHA256SUMS` and release notes taken from the app's changelog go to a GitHub Release.
- **Dry run:** a manual run builds everything without publishing.

**Acceptance Criteria.**
- [ ] One tag produces every package and the release.
- [ ] The dry run works on pull requests that touch packaging.

**Parallelism / Dependencies.** Requires 3.4, 3.5 and 3.6.

**Technical Stack.** GitHub Actions.

**Documentation.** `pushrod-docs/docs/apps/packaging.md`, section "Releasing". Documentation only, no screenshots.

### 3.8: Funding links: Sponsor button for Patreon and Buy Me a Coffee

**Problem Statement.** The suite is free. Optional support should be easy to find without nagging.

**Solution / Scope.**
- `.github/FUNDING.yml` with the maintainer's Patreon and Buy Me a Coffee accounts, which adds GitHub's Sponsor button.
- **Links:** in each app's Info panel (from the manifest, 3.2), and on the docs site's footer or About page.
- **No nags:** no dialogs, no reminders, and no features withheld.

**Acceptance Criteria.**
- [ ] The Sponsor button shows on the repository.
- [ ] The links appear in the Info panels and on the docs site.

**Parallelism / Dependencies.** Parallelizable. The account names come from the maintainer.

**Technical Stack.** GitHub.

**Documentation.** The `pushrod-docs` footer or About page. Documentation only, no screenshots.

---

## Epic 4: Calculator

The first app. Calculators are the classic example app because they look simple, and a good one shows the details: exact arithmetic, every key typed, a paper tape to check your work, and a window that adapts between basic and scientific modes.

```text
 ┌ Calculator ─────────────────────────── ─ □ ✕ ┐
 │ Calculator  Edit  View  Window  Help          │
 ├──────────────────────────────┬────────────────┤
 │                      1,234.5 │ Tape           │
 │ MC  MR  M−  M+        ⌫   C  │    1,000       │
 │  7   8   9   ÷               │  +   234.5     │
 │  4   5   6   ×               │  ─────────     │
 │  1   2   3   −               │    1,234.5     │
 │  0   .   ±   +   =           │                │
 └──────────────────────────────┴────────────────┘
   View → Basic / Scientific / Programmer · View → Show Tape
```

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 4.1 | Calculator: project, window, and keypad form in Chassis | The app on the shell, designed in Chassis, with a display and keypad that resize cleanly. | `app`, `chassis`, `suite-mvp`, `size/M` | N | Y | M | `pushrod-apps/calculator/`, `pushrod-docs` |
| 4.2 | Calculator: exact decimal arithmetic engine | Decimal numbers (0.1 + 0.2 = 0.3), operator precedence, errors, and locale-aware display. | `app`, `suite-mvp`, `parallelizable`, `size/M` | Y | Y | M | `pushrod-apps/calculator/src/engine/` |
| 4.3 | Calculator: keyboard and clipboard | Every key typed, Return for =, Escape to clear, Backspace, and paste and copy of numbers and expressions. | `app`, `usability`, `suite-mvp`, `size/S` | N | Y | S | `pushrod-apps/calculator/`, `pushrod-docs` |
| 4.4 | Calculator: paper tape | A running history of calculations to review, copy, clear, and keep between runs. | `app`, `usability`, `suite-mvp`, `size/S` | N | Y | S | `pushrod-apps/calculator/`, `pushrod-docs` |
| 4.5 | Calculator: memory | MC, MR, M+ and M−, with the memory value shown when set. | `app`, `suite-mvp`, `parallelizable`, `size/S` | Y | Y | S | `pushrod-apps/calculator/` |
| 4.6 | Calculator: scientific mode | Functions, powers and roots, parentheses, degrees and radians, and constants; the window resizes for the larger keypad. | `app`, `suite-mvp`, `size/M` | N | Y | M | `pushrod-apps/calculator/`, `pushrod-docs` |
| 4.7 | Calculator: programmer mode | Hexadecimal, decimal, octal and binary; bit operations; word sizes; a bit view. | `app`, `size/M` | Y | N | M | `pushrod-apps/calculator/`, `pushrod-docs` |
| 4.8 | Calculator: tests, documentation, and first release | Engine property tests, golden screenshots, the user guide, and the first tagged release on three platforms. | `app`, `documentation`, `release`, `suite-mvp`, `size/S` | N | Y | S | `pushrod-apps/calculator/`, `pushrod-docs` |

### 4.1: Calculator: project, window, and keypad form in Chassis

**Problem Statement.** The Calculator is the suite's first app and the first real test of building an app on the shell in Chassis.

**Solution / Scope.**
- **Project:** created from the shell template (1.13), in `pushrod-apps/calculator/`.
- **Main form:** a display (right-aligned, large digits, selectable) over a keypad in a grid layout. Keys are buttons bound to named actions (9.5, #97), so the keypad, menus and keyboard share one set of commands.
- **Tape:** an optional side panel (`Align::Right`).
- **Resizing:** the keypad scales its buttons and font with the window, within minimum and maximum sizes.
- **Flat style throughout.**

**Acceptance Criteria.**
- [ ] Opens in Chassis, builds and runs from Chassis and from the command line.
- [ ] The window resizes from its minimum to full screen with the keypad scaling cleanly.
- [ ] Every key is an action, visible in the inspector's events.

**Parallelism / Dependencies.** Requires 1.1, 1.2, 1.13 and 3.1.

**Technical Stack.** Rust, Chassis, Pushrod.

**Documentation.** `pushrod-docs/docs/apps/calculator.md` ("Calculator"). Screenshot: `calculator.png`.

### 4.2: Calculator: exact decimal arithmetic engine

**Problem Statement.** Calculators built on binary floating point show 0.1 + 0.2 = 0.30000000000000004 or round strangely. A calculator people trust must be exact for decimal input.

**Solution / Scope.**
- **An engine independent of the UI:**
  - decimal numbers (`rust_decimal`, or arbitrary precision for scientific mode);
  - immediate-execution mode, like a desk calculator, by default;
  - expression mode with standard precedence when typing or pasting expressions.
- **Errors:** division by zero and overflow give clear error states, never a panic.
- **Display:** formatting follows the locale (1.33, #468), with digit grouping and a precision setting.

**Acceptance Criteria.**
- [ ] 0.1 + 0.2 shows 0.3.
- [ ] Results match a reference for a table of cases.
- [ ] Property tests check that addition and subtraction round-trip and that formatting parses back.
- [ ] No panics under fuzzing.

**Parallelism / Dependencies.** Parallelizable (pure Rust). Display formatting uses #468.

**Technical Stack.** Rust, `rust_decimal`, `proptest`.

**Documentation.** `pushrod-docs/docs/apps/calculator.md`, section "Precision". Documentation only, no screenshots.

### 4.3: Calculator: keyboard and clipboard

**Problem Statement.** A calculator you have to click is slow. Every function should be reachable from the keyboard, the same way in every mode.

**Solution / Scope.**
- **Key map:**
  - digits, the decimal separator, + − × ÷ (including `*` and `/`);
  - Return or = for equals;
  - Escape for clear (twice for all clear);
  - Backspace for the last digit;
  - % and ±.
- **Feedback:** keypad buttons show their pressed state when the key is typed.
- **Clipboard:**
  - Copy copies the display;
  - Paste accepts a number or an expression, evaluated through the engine.
- **Help:** the key map is shown in Help.

**Acceptance Criteria.**
- [ ] Every keypad button has a key.
- [ ] Typed keys flash their buttons.
- [ ] Pasting "12*(3+4)" gives 84.
- [ ] Tests drive the app by keyboard only.

**Parallelism / Dependencies.** Requires 4.1 and 4.2.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/calculator.md`, section "Keyboard". Documentation only, no screenshots.

### 4.4: Calculator: paper tape

**Problem Statement.** Long calculations need a record to check against, like the paper tape on a desk calculator.

**Solution / Scope.**
- **Tape panel** (View → Show Tape):
  - each entry and result is listed, with totals ruled off;
  - selectable, and Copy copies the selection as text;
  - Clear Tape.
- **Saving:** the tape is kept between runs (up to a limit) in the app's data directory.
- **Reuse:** clicking a past result puts it back on the display.

**Acceptance Criteria.**
- [ ] The tape shows every operation.
- [ ] It survives restart.
- [ ] Copy produces plain text.
- [ ] Clicking a result reuses it.

**Parallelism / Dependencies.** Requires 4.1 and 1.1.

**Technical Stack.** Rust, Pushrod list view.

**Documentation.** `pushrod-docs/docs/apps/calculator.md`, section "Paper tape". Screenshot: `calculator-tape.png`.

### 4.5: Calculator: memory

**Problem Statement.** Memory keys are expected on any calculator.

**Solution / Scope.**
- MC, MR, M+ and M− keys and menu items.
- An "M" indicator on the display while memory is set.
- Memory is kept for the session.

**Acceptance Criteria.**
- [ ] Each key behaves as on a desk calculator.
- [ ] The indicator shows when memory is non-zero.

**Parallelism / Dependencies.** Parallelizable. Requires 4.2.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/calculator.md`, section "Memory". Documentation only, no screenshots.

### 4.6: Calculator: scientific mode

**Problem Statement.** Many users need functions beyond basic arithmetic.

**Solution / Scope.**
- **View → Scientific** adds a function keypad and resizes the window. The mode and size are remembered.
- **Functions:**
  - sin, cos, tan and their inverses;
  - ln, log₁₀, eˣ, 10ˣ;
  - xʸ, √, ʸ√x;
  - x², 1/x, n!;
  - π and e;
  - parentheses;
  - DEG/RAD.
- **Precision:** results use the engine's precision and show an error for undefined results.

**Acceptance Criteria.**
- [ ] Each function matches a reference to the displayed precision.
- [ ] Switching modes keeps the current value.
- [ ] The window resizes smoothly between modes.

**Parallelism / Dependencies.** Requires 4.1 and 4.2.

**Technical Stack.** Rust, arbitrary-precision math.

**Documentation.** `pushrod-docs/docs/apps/calculator.md`, section "Scientific mode". Screenshot: `calculator-scientific.png`.

### 4.7: Calculator: programmer mode

**Problem Statement.** Developers need base conversion and bit operations.

**Solution / Scope.**
- **View → Programmer:**
  - HEX, DEC, OCT and BIN display (all four shown);
  - AND, OR, XOR, NOT, shifts and rotates;
  - word size (8, 16, 32 or 64 bits), signed or unsigned;
  - a clickable bit view.
- **Keypad:** the hex digit keys enable only in HEX.

**Acceptance Criteria.**
- [ ] Conversions and bit operations match Rust's integer semantics for each word size.
- [ ] The bit view toggles bits.

**Parallelism / Dependencies.** Parallelizable after 4.6.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/calculator.md`, section "Programmer mode". Screenshot: `calculator-programmer.png`.

### 4.8: Calculator: tests, documentation, and first release

**Problem Statement.** The first app sets the bar for the rest. It ships complete, tested and documented.

**Solution / Scope.**
- **Tests:** engine property tests and fuzzing (4.2); golden screenshots of each mode; keyboard-only UI tests; and the conformance kit once available.
- **Documentation:** the user guide page finished.
- **Release:** the first tagged release through 3.7 on Linux, Windows and macOS.

**Acceptance Criteria.**
- [ ] CI is green on three platforms.
- [ ] Packages are installed and smoke-tested.
- [ ] The release is published with notes.

**Parallelism / Dependencies.** Requires 4.1–4.6 and 3.7.

**Technical Stack.** Rust, GitHub Actions.

**Documentation.** `pushrod-docs/docs/apps/calculator.md` completed; a release note on the docs site. Screenshots: `calculator.png`, `calculator-scientific.png` refreshed.

---

## Epic 5: Text Editor

A plain-text editor for notes, configuration files and code, which every desktop needs.

```text
 ┌ notes.txt — Text Editor ───────────────────────── ─ □ ✕ ┐
 │ Text Editor  File  Edit  Format  View  Window  Help      │
 ├──────────────┬──────────────┬───────────────────────────┤
 │ notes.txt ●  │ config.toml  │                     (tabs) │
 ├──────────────┴──────────────┴───────────────────────────┤
 │  1 │ Meeting notes for Jane Doe                          │
 │  2 │ Contact: name@example.com                           │
 │  3 │ ▌                                                   │
 ├────┴────────────────────────────────────────────────────┤
 │ Find: [ doe      ] [Next] [Previous]  Replace: [      ]  │  <- find bar
 ├─────────────────────────────────────────────────────────┤
 │ Ln 3, Col 1 · UTF-8 · LF · Plain text                    │  <- status bar
 └─────────────────────────────────────────────────────────┘
```

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 5.1 | Text Editor: project and document app on the shell | A document app from the template, with a text document type. | `app`, `chassis`, `size/S` | N | N | S | `pushrod-apps/text-editor/`, `pushrod-docs` |
| 5.2 | Text Editor: editing core | Build the editor on the `chassis-code-editor` core, integrated with undo, the clipboard and selection. | `app`, `text`, `size/M` | N | N | M | `pushrod-apps/text-editor/`, `pushrod-docs` |
| 5.3 | Text Editor: documents in tabs and windows | Several documents per window in closable, reorderable tabs, and moving tabs to new windows. | `app`, `usability`, `size/M` | N | N | M | `pushrod-apps/text-editor/`, `pushrod-docs` |
| 5.4 | Text Editor: find and replace | The find bar: match case, whole word, regular expressions, and replace all with one undo step. | `app`, `text`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/text-editor/`, `pushrod-docs` |
| 5.5 | Text Editor: encodings and line endings | Detect and convert UTF-8, UTF-16 and legacy encodings and LF or CRLF; shown in the status bar. | `app`, `text`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/text-editor/`, `pushrod-docs` |
| 5.6 | Text Editor: large files | Open and edit 100 MB files responsively. | `app`, `performance`, `size/M` | N | N | M | `pushrod-apps/text-editor/` |
| 5.7 | Text Editor: syntax highlighting | Optional highlighting through the code editor's tree-sitter support, chosen by file type. | `app`, `text`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/text-editor/`, `pushrod-docs` |
| 5.8 | Text Editor: view options | Line numbers, word wrap, go to line, font and size, and show whitespace. | `app`, `usability`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/text-editor/`, `pushrod-docs` |
| 5.9 | Text Editor: autosave and recovery | Periodic recovery copies, and restoring unsaved work after a crash. | `app`, `reliability`, `size/M` | N | N | M | `pushrod-apps/text-editor/`, `pushrod-docs` |
| 5.10 | Text Editor: tests, documentation, and release | Tests, the user guide, and the release. | `app`, `documentation`, `release`, `size/S` | N | N | S | `pushrod-apps/text-editor/`, `pushrod-docs` |

### 5.1: Text Editor: project and document app on the shell

**Problem Statement.** The Text Editor is the first document app, so it proves out the document model (1.5).

**Solution / Scope.**
- Created from the document template (1.13).
- A `TextDocument` that reads and writes files (encoding per 5.5).
- New, Open, Save, Revert, recent documents and single instance, all through the shell.

**Acceptance Criteria.**
- [ ] Every shell document feature works with text files.
- [ ] No data is lost on Close or Quit.

**Parallelism / Dependencies.** Requires 1.5, 1.8, 1.9, 1.13 and 3.1.

**Technical Stack.** Rust, Chassis.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md` ("Text Editor"). Screenshot: `text-editor.png`.

### 5.2: Text Editor: editing core

**Problem Statement.** The Text Editor needs an editing component that handles large files, line numbers and its own undo.

**Decision (2026-12-09).** Use the `chassis-code-editor` core (Pushrod 11.1–11.3: editing core, view with gutter and visible-line rendering, and input). It is more flexible than Pushrod's text area (2.18, #87).

**Solution / Scope.**
- Embed the code editor core in plain-text mode, with highlighting off unless 5.7 turns it on.
- Integrate:
  - undo and redo through the standard menu;
  - the clipboard;
  - selection behavior per the GUIdelines (2.6);
  - drag and drop of text.
- Anything the editor needs that the core lacks is filed against the code editor epic (#141), so Chassis's Code tab gets it too.

**Acceptance Criteria.**
- [ ] Editing, undo, the clipboard and selection behave per the GUIdelines.
- [ ] Gaps found in the core are filed on the code editor epic.

**Parallelism / Dependencies.** Requires #142, #143, #144 and #145.

**Technical Stack.** Rust, `chassis-code-editor`.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md`, section "Editing". Documentation only, no screenshots.

### 5.3: Text Editor: documents in tabs and windows

**Problem Statement.** Working on several files at once needs tabs, and sometimes separate windows.

**Solution / Scope.**
- **Tabs:** document tabs (extra widgets 5.4, #281), with a dirty marker per tab and closing through the document prompts.
- **Windows:** New Window, and moving a tab to a new window (multiple windows, #82).
- **Window menu:** lists every document.

**Acceptance Criteria.**
- [ ] Tabs open, reorder and close with prompts.
- [ ] A tab moves to a new window and back.

**Parallelism / Dependencies.** Requires 5.1, #281 and #82.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md`, section "Tabs and windows". Screenshot: `text-editor-tabs.png`.

### 5.4: Text Editor: find and replace

**Problem Statement.** Find and replace is essential in any editor and must behave the same as everywhere else in the suite.

**Solution / Scope.**
- **The find bar** (extra widgets 6.7, #285): Find (Ctrl or Cmd+F), Find Next and Previous, match case, whole word and regular expressions (`regex`).
- **Replace:** replace, and replace all as one undo step, with a match count shown.
- **Find panel:** optionally for find across open documents, as a panel (1.11).

**Acceptance Criteria.**
- [ ] Every option works.
- [ ] Replace All undoes in one step.
- [ ] Invalid regular expressions show inline errors.

**Parallelism / Dependencies.** Parallelizable. Requires 5.2 and #285.

**Technical Stack.** Rust, `regex`.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md`, section "Find and replace". Screenshot: `text-editor-find.png`.

### 5.5: Text Editor: encodings and line endings

**Problem Statement.** Opening a file in the wrong encoding corrupts it on save, and mixed line endings confuse other tools.

**Solution / Scope.**
- **Detection:** BOMs, UTF-8 validity and a legacy fallback (`encoding_rs`, `chardetng`).
- **Status bar:** shows the encoding and line ending; clicking reopens the file with, or converts it to, another one.
- **Preservation:** the original encoding and line endings are kept on save.

**Acceptance Criteria.**
- [ ] Round-trips UTF-8, UTF-16 LE and BE, Windows-1252 and Latin-1 files unchanged.
- [ ] Converting is undoable.

**Parallelism / Dependencies.** Parallelizable. Requires 5.1.

**Technical Stack.** Rust, `encoding_rs`, `chardetng`.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md`, section "Encodings". Documentation only, no screenshots.

### 5.6: Text Editor: large files

**Problem Statement.** Logs and data files can be huge. The editor must not freeze.

**Solution / Scope.**
- A rope buffer (`ropey`) and rendering of visible lines only.
- Loading in the background with progress.
- Find runs incrementally.

**Acceptance Criteria.**
- [ ] A 100 MB file opens in under 2 s on reference hardware.
- [ ] Scrolling stays at frame rate, and typing latency stays below 16 ms.

**Parallelism / Dependencies.** Requires 5.2.

**Technical Stack.** Rust, `ropey`.

**Documentation.** None: internal-only change.

### 5.7: Text Editor: syntax highlighting

**Problem Statement.** Configuration and code files are easier to read with highlighting.

**Solution / Scope.**
- Use the code editor's tree-sitter highlighting (11.5, #146) for a set of languages (Rust, TOML, JSON, Markdown, shell, Python), detected by extension.
- **Off for plain text,** with View → Syntax to change it.
- **Colors** use a restrained palette consistent with the flat style.

**Acceptance Criteria.**
- [ ] Highlighting is correct for each listed language.
- [ ] It can be turned off.
- [ ] It doesn't affect typing latency.

**Parallelism / Dependencies.** Parallelizable. Requires 5.2 and #146.

**Technical Stack.** Rust, `tree-sitter`.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md`, section "Highlighting". Screenshot: `text-editor-highlighting.png`.

### 5.8: Text Editor: view options

**Problem Statement.** Users expect basic view controls.

**Solution / Scope.**
- View menu: line numbers, word wrap, show whitespace, font and size, and Go to Line (Ctrl or Cmd+L).
- Saved in settings (1.6).

**Acceptance Criteria.**
- [ ] Each option works and persists.

**Parallelism / Dependencies.** Parallelizable. Requires 5.2.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md`, section "View options". Documentation only, no screenshots.

### 5.9: Text Editor: autosave and recovery

**Problem Statement.** Unsaved text must survive crashes and power loss.

**Solution / Scope.**
- Recovery copies of dirty documents are written every 30 s (configurable) to the app's data directory.
- At start, recovered documents are offered (extends 1.10's recovery).
- Recovery copies are removed after a save or a discard.

**Acceptance Criteria.**
- [ ] Killing the process loses at most the last interval of edits.
- [ ] Recovery restores them.

**Parallelism / Dependencies.** Requires 5.1 and 1.10.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md`, section "Recovery". Documentation only, no screenshots.

### 5.10: Text Editor: tests, documentation, and release

**Problem Statement.** Shipping needs tests and docs.

**Solution / Scope.**
- Golden screenshots, keyboard tests, encoding round-trip tests, and the conformance kit.
- The user guide finished.
- A release through 3.7.

**Acceptance Criteria.**
- [ ] CI is green on three platforms.
- [ ] The release is published.

**Parallelism / Dependencies.** Requires 5.1–5.9.

**Technical Stack.** Rust, GitHub Actions.

**Documentation.** `pushrod-docs/docs/apps/text-editor.md` completed. Screenshots refreshed.

---

## Epic 6: Files

A file manager that never surprises and never loses a file. It is built around NeXT's **browser** view (columns, each showing the selected folder's contents) and NeXT's **shelf** (a strip of favorite folders and files to drag to), with icon and list views as alternatives.

```text
 ┌ Files — /home/user/Documents ──────────────────────────────── ─ □ ✕ ┐
 │ Files  File  Edit  View  Go  Window  Help                              │
 ├────────────────────────────────────────────────────────────────────────┤
 │ [🏠 user] [📁 Documents] [📁 Projects] [🗑 Trash]          ← shelf (6.4) │
 ├────────────────────────────────────────────────────────────────────────┤
 │ /home/user/Documents                                  ← path bar (6.5) │
 ├──────────────────┬──────────────────┬──────────────────────────────────┤
 │ Desktop        ▶ │ invoices       ▶ │ 2026-q4.ods   (preview / info)   │
 │ Documents      ▶ │ notes.txt        │                                  │
 │ Downloads      ▶ │ letters        ▶ │                                  │
 ├──────────────────┴──────────────────┴──────────────────────────────────┤
 │ 3 items · 2.1 GB free                                                  │
 └────────────────────────────────────────────────────────────────────────┘
```

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 6.1 | Files: project and browser window on the shell | The app, its main window, and opening a window per folder. | `app`, `chassis`, `size/S` | N | N | S | `pushrod-apps/files/`, `pushrod-docs` |
| 6.2 | Files: browser view (NeXT columns) | The column browser as the main view, with keyboard navigation and sorting. | `app`, `nextstep`, `size/M` | N | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.3 | Files: icon view and list view | Icon grid and sortable list alternatives, switched from View. | `app`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.4 | Files: shelf and places | NeXT's shelf for favorites, plus places and volumes in a sidebar. | `app`, `nextstep`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.5 | Files: path bar and Go menu | Breadcrumb path bar, an editable path, Go to Folder, and back, forward and enclosing folder. | `app`, `usability`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/files/`, `pushrod-docs` |
| 6.6 | Files: file operations with a progress panel | Copy, move, rename, duplicate, new folder; conflicts; cancel; a progress panel. | `app`, `reliability`, `size/L` | N | N | L | `pushrod-apps/files/src/ops/`, `pushrod-docs` |
| 6.7 | Files: trash on every platform | Move to Trash, Empty Trash and Put Back, using each platform's trash. | `app`, `platform`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.8 | Files: undo for file operations | Undo and redo moves, renames, copies and trashing. | `app`, `reliability`, `size/M` | N | N | M | `pushrod-apps/files/src/ops/` |
| 6.9 | Files: inspector panel | NeXT inspector: attributes, permissions, Open With, and a preview, following the selection. | `app`, `nextstep`, `size/M` | N | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.10 | Files: open with the default app and Open With | Open files in their default app on each platform, and choose another app. | `app`, `platform`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/files/`, `pushrod-docs` |
| 6.11 | Files: drag and drop between windows and other apps | Drag files to copy or move them, with modifier keys and drag feedback. | `app`, `usability`, `size/M` | N | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.12 | Files: filter and search | Live filter in the current folder, and a recursive search. | `app`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.13 | Files: thumbnails and previews | Image and text thumbnails, cached, generated in the background. | `app`, `performance`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.14 | Files: volumes | List, open and eject removable drives on each platform. | `app`, `platform`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/files/`, `pushrod-docs` |
| 6.15 | Files: tests, documentation, and release | Operation tests on temporary trees, golden screenshots, the guide, and the release. | `app`, `documentation`, `release`, `size/M` | N | N | M | `pushrod-apps/files/`, `pushrod-docs` |

### 6.1: Files: project and browser window on the shell

**Problem Statement.** File managers are where cross-desktop inconsistency hurts most, and they are the riskiest suite app because they change the user's files.

**Solution / Scope.**
- Created from the shell template.
- One window per folder, opened with File → New Window.
- **Window contents:** shelf at the top (6.4), path bar (6.5), the view (6.2 or 6.3), and a status bar with the item count and free space.
- Opens the home folder by default, or folders given on the command line (1.8).

**Acceptance Criteria.**
- [ ] Opens folders from the command line and from New Window.
- [ ] The status bar is accurate.

**Parallelism / Dependencies.** Requires 1.2, 1.8 and 3.1.

**Technical Stack.** Rust, Chassis.

**Documentation.** `pushrod-docs/docs/apps/files.md` ("Files"). Screenshot: `files.png`.

### 6.2: Files: browser view (NeXT columns)

**Problem Statement.** NeXT's browser shows where you are and how you got there at a glance. It is the signature of NeXT's File Viewer.

**Solution / Scope.**
- **The column browser** (extra widgets 4.2, #45) as the default view. Selecting a folder opens its contents in the next column, and the last column previews the selected file.
- **Keyboard:** arrow keys move between items and columns, and typing selects by name.
- **Sorting and hidden files:** sort by name, kind, date or size; hidden files toggled from View.
- **Watching:** folders are watched, and changes appear live (`notify`).

**Acceptance Criteria.**
- [ ] Navigation by mouse and keyboard.
- [ ] Live updates when files change outside the app.
- [ ] A 10,000-item folder lists without stutter.

**Parallelism / Dependencies.** Requires 6.1 and #45.

**Technical Stack.** Rust, `notify`.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Browser view". Screenshot: `files-browser.png`.

### 6.3: Files: icon view and list view

**Problem Statement.** Some tasks suit icons (images) or a detailed list (sizes and dates) better than columns.

**Solution / Scope.**
- **Views:**
  - icon view: the icon grid (#275), with thumbnails from 6.13;
  - list view: the table view, with sortable columns (name, size, kind, modified).
- **Remembered** per folder.

**Acceptance Criteria.**
- [ ] Both views support the same selection, keyboard, drag and context menu behavior as the browser.

**Parallelism / Dependencies.** Parallelizable. Requires 6.1 and #275.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Views". Screenshots: `files-icons.png`, `files-list.png`.

### 6.4: Files: shelf and places

**Problem Statement.** Users return to the same few folders constantly.

**Solution / Scope.**
- **The NeXT shelf:** a strip at the top of the window. Drag folders or files onto it to keep them; click to open; drop files onto a shelf folder to move or copy them there.
- **Places sidebar** (optional, `Align::Left`, #266): home, Desktop, Documents, Downloads, Trash, and mounted volumes (6.14).
- **Shared:** the shelf is the same in every Files window.

**Acceptance Criteria.**
- [ ] The shelf persists.
- [ ] Dropping on shelf items copies or moves files.
- [ ] The sidebar lists places and volumes.

**Parallelism / Dependencies.** Parallelizable. Requires 6.1 and 6.11 (for drops).

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Shelf and places". Screenshot: `files-shelf.png`.

### 6.5: Files: path bar and Go menu

**Problem Statement.** Users need to see and type where they are.

**Solution / Scope.**
- **Path bar:** a breadcrumb bar (#256); clicking it turns it into an editable path field with completion.
- **Go menu:** Back, Forward, Enclosing Folder, Home, and Go to Folder (Ctrl or Cmd+Shift+G).

**Acceptance Criteria.**
- [ ] Typing a path with completion opens it.
- [ ] Back and forward history per window.

**Parallelism / Dependencies.** Parallelizable. Requires 6.1 and #256.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Getting around". Documentation only, no screenshots.

### 6.6: Files: file operations with a progress panel

**Problem Statement.** Copying and moving files is where file managers lose data: a half-finished move, silent overwrites, or no way to cancel.

**Solution / Scope.**
- **Operations:** copy, move, rename (inline), duplicate and new folder, run in the background.
- **Moves within a volume** are renames; across volumes they are copy, verify, then delete.
- **Conflicts** ask: Replace, Keep Both or Skip, with "apply to all". Replacing never removes the original until the new file is complete.
- **A progress panel** shows queued operations, with pause and cancel. Cancelling leaves no partial files.
- **Errors** (permission, disk full) are reported per item, and the rest continue.

**Acceptance Criteria.**
- [ ] Tests on temporary trees cover every conflict choice, cancel mid-copy, a disk full during a move (simulated), and cross-volume moves.
- [ ] No test leaves partial files or loses data.

**Parallelism / Dependencies.** Requires 6.1. Pairs with 6.8.

**Technical Stack.** Rust, `std::fs`, background threads.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Copying and moving". Screenshot: `files-progress.png`.

### 6.7: Files: trash on every platform

**Problem Statement.** Deleting should go to the trash the rest of the system uses, so files can be recovered with any tool.

**Solution / Scope.**
- Move to Trash (Delete key), Empty Trash and Put Back, using the freedesktop Trash spec on Linux, the Recycle Bin on Windows and the Trash on macOS (the `trash` crate).
- Delete Immediately only through a menu item with a confirmation, never the default.

**Acceptance Criteria.**
- [ ] Trashed files appear in the platform's own trash.
- [ ] Put Back restores them where possible.

**Parallelism / Dependencies.** Parallelizable. Requires 6.1.

**Technical Stack.** Rust, `trash`.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Trash". Documentation only, no screenshots.

### 6.8: Files: undo for file operations

**Problem Statement.** Undo is the GUIdelines' preferred safety net over confirmation dialogs, and file managers rarely have it.

**Solution / Scope.**
- Every move, rename, copy, new folder and trash pushes an undoable command (Pushrod undo, 1.15, #81).
- Undo reverses it if the files are still where the operation left them, or explains why it can't.

**Acceptance Criteria.**
- [ ] Each operation undoes and redoes correctly in tests.
- [ ] Undo refuses safely when files changed since.

**Parallelism / Dependencies.** Requires 6.6, 6.7 and #81.

**Technical Stack.** Rust.

**Documentation.** None: internal-only change. The behavior is covered in 6.6's page section.

### 6.9: Files: inspector panel

**Problem Statement.** NeXT's Inspector showed everything about the selection in one panel that followed it.

**Solution / Scope.**
- **The inspector** is a panel (1.11) following the selection, with pages:
  - Attributes: name, kind, size, dates, location;
  - Permissions: owner, group and mode on Unix, read-only on Windows;
  - Open With;
  - Preview: image or text.
- **Multiple selections** show combined information.

**Acceptance Criteria.**
- [ ] The inspector updates as the selection changes.
- [ ] Permission edits apply with errors reported.

**Parallelism / Dependencies.** Requires 1.11 and 6.2.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Inspector". Screenshot: `files-inspector.png`.

### 6.10: Files: open with the default app and Open With

**Problem Statement.** Opening a file must use the platform's default app.

**Solution / Scope.**
- **Open:** `xdg-open` and MIME associations on Linux, `ShellExecute` on Windows, `open` on macOS (`open` crate).
- **Open With** lists the apps registered for the type where the platform provides them, and Pushrod suite apps first.
- **Suite apps open in place:** opening a file that a suite app handles uses the single-instance channel (1.8).

**Acceptance Criteria.**
- [ ] Double-click opens the default app on each platform.
- [ ] Open With lists the available apps.

**Parallelism / Dependencies.** Parallelizable. Requires 6.1.

**Technical Stack.** Rust, `open`.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Opening files". Documentation only, no screenshots.

### 6.11: Files: drag and drop between windows and other apps

**Problem Statement.** Dragging files is the most natural way to move them.

**Solution / Scope.**
- **Within Files:** drag between windows, the shelf and the views. The default is to move within a volume and copy across volumes; Alt copies and Shift moves, per the GUIdelines.
- **Feedback:** drag feedback through Pushrod drag and drop (9.8, #100), with the pointer shapes from #101.
- **With other apps:** dropping files from other apps works where SDL provides drop events. Dragging out to other apps is documented per platform, as SDL2 has limited support.

**Acceptance Criteria.**
- [ ] Drags copy or move as described, with correct feedback.
- [ ] Platform limits are documented.

**Parallelism / Dependencies.** Requires #100, #101 and 6.6.

**Technical Stack.** Rust, SDL2.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Drag and drop"; platform notes in `pushrod-docs/docs/platforms/`. Documentation only, no screenshots.

### 6.12: Files: filter and search

**Problem Statement.** Finding files in large folders and trees.

**Solution / Scope.**
- **Filter field** (#277) filters the current folder live.
- **Find** searches recursively by name in the background, with results in a list view and a way to stop.
- **Search with** (contents search) is a later option.

**Acceptance Criteria.**
- [ ] The filter narrows the view instantly.
- [ ] Recursive search streams results and can be cancelled.

**Parallelism / Dependencies.** Parallelizable. Requires 6.3 and #277.

**Technical Stack.** Rust, `walkdir`, `ignore`.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Finding files". Screenshot: `files-search.png`.

### 6.13: Files: thumbnails and previews

**Problem Statement.** Image folders are unusable without thumbnails.

**Solution / Scope.**
- Thumbnails for images (the `image` crate) and the first lines of text files.
- Generated on background threads, cached on disk per the freedesktop thumbnail spec on Linux, and in the app's cache directory elsewhere.

**Acceptance Criteria.**
- [ ] A folder of 1,000 images scrolls smoothly while thumbnails fill in.
- [ ] The cache invalidates when a file changes.

**Parallelism / Dependencies.** Parallelizable. Requires 6.3.

**Technical Stack.** Rust, `image`.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Views". Screenshot: `files-thumbnails.png`.

### 6.14: Files: volumes

**Problem Statement.** USB drives and other volumes must appear and eject safely.

**Solution / Scope.**
- **Listing:** mounted volumes come from UDisks2 over D-Bus on Linux, drive letters on Windows and `/Volumes` on macOS. They appear in places (6.4), and Eject is offered where supported.
- **Network locations** are out of scope for now.

**Acceptance Criteria.**
- [ ] Inserting a drive shows it within seconds.
- [ ] Eject unmounts it safely, or reports which files are busy.

**Parallelism / Dependencies.** Parallelizable. Requires 6.4.

**Technical Stack.** Rust, `zbus` (Linux), Win32 APIs, macOS DiskArbitration.

**Documentation.** `pushrod-docs/docs/apps/files.md`, section "Volumes". Documentation only, no screenshots.

### 6.15: Files: tests, documentation, and release

**Problem Statement.** A file manager needs the strongest tests in the suite.

**Solution / Scope.**
- Operation tests on generated temporary trees across platforms, golden screenshots, the conformance kit, and a fuzzed path and name corpus (Unicode, long names, reserved Windows names).
- The user guide finished.
- A release through 3.7.

**Acceptance Criteria.**
- [ ] CI is green on three platforms.
- [ ] No data-loss test fails.
- [ ] The release is published.

**Parallelism / Dependencies.** Requires 6.1–6.14.

**Technical Stack.** Rust, GitHub Actions.

**Documentation.** `pushrod-docs/docs/apps/files.md` completed. Screenshots refreshed.

---

## Epic 7: Image Viewer

```text
 ┌ beach.png — Image Viewer ───────────────────────── ─ □ ✕ ┐
 │ Image Viewer  File  Edit  View  Go  Window  Help          │
 ├──────────────────────────────────────────────────────────┤
 │                                                          │
 │                     (image, fit to window)               │
 │                                                          │
 ├──────────────────────────────────────────────────────────┤
 │ ◀ 12 of 48 ▶ · 4032 × 3024 · 100% · PNG                    │
 └──────────────────────────────────────────────────────────┘
```

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 7.1 | Image Viewer: project and window on the shell | The app, opening images from the command line, Open, or Files. | `app`, `chassis`, `size/S` | N | N | S | `pushrod-apps/image-viewer/`, `pushrod-docs` |
| 7.2 | Image Viewer: viewing, zoom, and pan | The image viewer widget with fit, actual size, zoom and pan by mouse, trackpad and keyboard. | `app`, `usability`, `size/M` | N | N | M | `pushrod-apps/image-viewer/`, `pushrod-docs` |
| 7.3 | Image Viewer: folder navigation and filmstrip | Next and previous image in the folder, a filmstrip, and sort order. | `app`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/image-viewer/`, `pushrod-docs` |
| 7.4 | Image Viewer: formats | PNG, JPEG, GIF (animated), WebP, BMP, TIFF and ICO, with large images tiled. | `app`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/image-viewer/` |
| 7.5 | Image Viewer: rotate, flip, and save | Rotate and flip, saved losslessly where the format allows, with undo. | `app`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/image-viewer/`, `pushrod-docs` |
| 7.6 | Image Viewer: full screen and slideshow | Full screen viewing and a slideshow with an interval. | `app`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/image-viewer/`, `pushrod-docs` |
| 7.7 | Image Viewer: info inspector | Size, format, color profile and EXIF data in an inspector panel. | `app`, `nextstep`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/image-viewer/`, `pushrod-docs` |
| 7.8 | Image Viewer: tests, documentation, and release | Golden screenshots, format tests, the guide, and the release. | `app`, `documentation`, `release`, `size/S` | N | N | S | `pushrod-apps/image-viewer/`, `pushrod-docs` |

### 7.1: Image Viewer: project and window on the shell

**Problem Statement.** Viewing images is a basic desktop task, and the app proves the shell for a non-editing app.

**Solution / Scope.**
- Created from the shell template.
- Opens images via the command line, File → Open, single instance (1.8) and Files.
- The status bar shows the position in the folder, dimensions, zoom and format.

**Acceptance Criteria.**
- [ ] Opens images from every entry point.
- [ ] The status bar is accurate.

**Parallelism / Dependencies.** Requires 1.2, 1.8 and 3.1.

**Technical Stack.** Rust, Chassis.

**Documentation.** `pushrod-docs/docs/apps/image-viewer.md` ("Image Viewer"). Screenshot: `image-viewer.png`.

### 7.2: Image Viewer: viewing, zoom, and pan

**Problem Statement.** Zoom and pan must feel immediate and consistent.

**Solution / Scope.**
- The image viewer widget (extra widgets 4.12, #280).
- **Zoom:** fit to window (default), actual size, zoom in and out (keyboard, Ctrl or Cmd+wheel, pinch where available, #472), and zoom to selection.
- **Pan:** by drag and arrow keys.
- High-DPI aware.

**Acceptance Criteria.**
- [ ] Every zoom and pan input works.
- [ ] Rendering stays at frame rate for 50-megapixel images.

**Parallelism / Dependencies.** Requires 7.1 and #280.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/image-viewer.md`, section "Viewing". Documentation only, no screenshots.

### 7.3: Image Viewer: folder navigation and filmstrip

**Problem Statement.** People view folders of images, not single files.

**Solution / Scope.**
- Next and previous (arrow keys, Space and Backspace) through the opened image's folder, sorted by name or date.
- An optional filmstrip (`Align::Bottom`) with thumbnails.
- Live updates when the folder changes.

**Acceptance Criteria.**
- [ ] Navigation wraps optionally and follows the sort order.
- [ ] The filmstrip stays in sync.

**Parallelism / Dependencies.** Parallelizable. Requires 7.2.

**Technical Stack.** Rust, `notify`.

**Documentation.** `pushrod-docs/docs/apps/image-viewer.md`, section "Browsing a folder". Screenshot: `image-viewer-filmstrip.png`.

### 7.4: Image Viewer: formats

**Problem Statement.** The viewer must open what people actually have.

**Solution / Scope.**
- **Formats** through the `image` crate: PNG, JPEG (with EXIF orientation), animated GIF, WebP, BMP, TIFF and ICO. AVIF and HEIC are optional if licensing allows.
- **Large images** are decoded in tiles to stay within the GPU texture limit (fix 2.7, #457).

**Acceptance Criteria.**
- [ ] A test corpus of each format opens correctly, and animated GIFs play.
- [ ] Images above the texture limit display.

**Parallelism / Dependencies.** Parallelizable. Requires #457.

**Technical Stack.** Rust, `image`, `kamadak-exif`.

**Documentation.** None: internal-only change. The format list goes in the 7.8 docs page.

### 7.5: Image Viewer: rotate, flip, and save

**Problem Statement.** Photos often need rotating.

**Solution / Scope.**
- Rotate left and right, flip horizontal and vertical, with undo.
- **Saving:** losslessly by updating the EXIF orientation for JPEG where possible, or re-encoding otherwise, with a prompt per the document model.

**Acceptance Criteria.**
- [ ] Rotating and saving a JPEG doesn't re-compress it.
- [ ] Undo restores the original.

**Parallelism / Dependencies.** Parallelizable. Requires 7.4 and 1.5.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/image-viewer.md`, section "Rotating". Documentation only, no screenshots.

### 7.6: Image Viewer: full screen and slideshow

**Problem Statement.** Showing photos to others.

**Solution / Scope.**
- Full screen (F11, or Ctrl+Cmd+F on macOS), hiding the menus and bars.
- A slideshow with an interval setting.
- The pointer hides after inactivity.

**Acceptance Criteria.**
- [ ] Full screen and the slideshow work on all platforms.
- [ ] Escape exits.

**Parallelism / Dependencies.** Parallelizable. Requires 7.3.

**Technical Stack.** Rust, SDL2.

**Documentation.** `pushrod-docs/docs/apps/image-viewer.md`, section "Slideshow". Documentation only, no screenshots.

### 7.7: Image Viewer: info inspector

**Problem Statement.** Photographers want the details.

**Solution / Scope.** An inspector panel (1.11) with dimensions, file size, format, color profile, camera EXIF fields and the date taken.

**Acceptance Criteria.**
- [ ] Shows the EXIF fields from the test corpus.
- [ ] Follows the current image.

**Parallelism / Dependencies.** Parallelizable. Requires 1.11 and 7.4.

**Technical Stack.** Rust, `kamadak-exif`.

**Documentation.** `pushrod-docs/docs/apps/image-viewer.md`, section "Info". Screenshot: `image-viewer-info.png`.

### 7.8: Image Viewer: tests, documentation, and release

**Problem Statement.** Shipping needs tests and docs.

**Solution / Scope.**
- Format corpus tests, golden screenshots and the conformance kit.
- The guide finished, with the format list.
- A release through 3.7.

**Acceptance Criteria.**
- [ ] CI is green on three platforms.
- [ ] The release is published.

**Parallelism / Dependencies.** Requires 7.1–7.7.

**Technical Stack.** Rust, GitHub Actions.

**Documentation.** `pushrod-docs/docs/apps/image-viewer.md` completed. Screenshots refreshed.

---

## Epic 8: Preferences

NeXT had one Preferences application for settings shared by every app. Pushrod's version sets what every Pushrod app shares, the same way on every platform. Each app's own settings stay in its Preferences panel (1.7).

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 8.1 | Pushrod user settings shared by every Pushrod app | A per-user settings file every Pushrod app reads at start and watches for changes. | `enhancement`, `core`, `size/M` | N | N | M | `src/user_settings.rs` (new), `pushrod-docs` |
| 8.2 | Preferences: app with a sidebar of panels | The app shell, with panels listed in a sidebar. | `app`, `chassis`, `size/S` | N | N | S | `pushrod-apps/preferences/`, `pushrod-docs` |
| 8.3 | Preferences: Keyboard panel | Edit keyboard alternatives for every Pushrod app, with conflicts shown. | `app`, `usability`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/preferences/`, `pushrod-docs` |
| 8.4 | Preferences: Appearance and Accessibility panel | Text size, reduced motion, high contrast, pointer size, and menu presentation (2.12). | `app`, `usability`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/preferences/`, `pushrod-docs` |
| 8.5 | Preferences: Mouse and Trackpad panel | Double-click speed, scroll speed and direction, and drag threshold. | `app`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/preferences/`, `pushrod-docs` |
| 8.6 | Preferences: tests, documentation, and release | Tests, the guide, and the release. | `app`, `documentation`, `release`, `size/S` | N | N | S | `pushrod-apps/preferences/`, `pushrod-docs` |

### 8.1: Pushrod user settings shared by every Pushrod app

**Problem Statement.** Keyboard alternatives (1.4), text size and similar settings must apply to every Pushrod app, which needs one shared store in the library.

**Solution / Scope.**
- **The file:** `pushrod/user-settings.toml` in the user config directory, typed and versioned like 1.6.
- **Contents:**
  - keyboard alternative overrides;
  - text scale;
  - reduced motion and high contrast (with the system defaults from 8.3, #470, as a fallback);
  - double-click and drag thresholds;
  - pointer size;
  - menu presentation (2.12).
- **Live updates:** every Pushrod engine reads the file at start and watches it, applying changes live where possible.

**Acceptance Criteria.**
- [ ] Changing the file changes every running Pushrod app's behavior, live or at restart as documented.
- [ ] Defaults follow the system preferences.

**Parallelism / Dependencies.** Requires 1.6 and #470. Used by 1.4.

**Technical Stack.** Rust, `serde`, `notify`.

**Documentation.** `pushrod-docs/docs/guides/user-settings.md` ("User settings shared by every app"). Documentation only, no screenshots.

### 8.2: Preferences: app with a sidebar of panels

**Problem Statement.** Users need a UI for the shared settings.

**Solution / Scope.**
- A shell app with a sidebar of panels (Keyboard, Appearance and Accessibility, Mouse and Trackpad).
- Each panel is a Chassis form.
- Changes apply immediately, with no OK button.

**Acceptance Criteria.**
- [ ] Panels switch from the sidebar.
- [ ] Changes write 8.1's file immediately.

**Parallelism / Dependencies.** Requires 8.1, 1.2 and #266.

**Technical Stack.** Rust, Chassis.

**Documentation.** `pushrod-docs/docs/apps/preferences.md` ("Preferences"). Screenshot: `preferences.png`.

### 8.3: Preferences: Keyboard panel

**Problem Statement.** Users who want different shortcuts should change them once, for every app.

**Solution / Scope.**
- The keyboard shortcuts editor (extra widgets 6.8, #286) with the shortcut field (#271), listing every standard action by group (reserved, required, recommended) and app-specific actions from installed suite apps.
- **Conflicts** are shown and must be resolved before applying.
- **Reset to Defaults.**

**Acceptance Criteria.**
- [ ] A changed shortcut works in every suite app.
- [ ] Conflicts block the change.

**Parallelism / Dependencies.** Parallelizable. Requires 8.2, 1.4, #286 and #271.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/preferences.md`, section "Keyboard". Screenshot: `preferences-keyboard.png`.

### 8.4: Preferences: Appearance and Accessibility panel

**Problem Statement.** Text size, reduced motion and contrast should be set once.

**Solution / Scope.**
- **Settings:**
  - text size (scale);
  - reduced motion (#469 and #470);
  - high contrast;
  - pointer size;
  - menu presentation (2.12).
- **Live preview** in a sample area.

**Acceptance Criteria.**
- [ ] Every setting changes suite apps as documented.

**Parallelism / Dependencies.** Parallelizable. Requires 8.2.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/preferences.md`, section "Appearance and Accessibility". Screenshot: `preferences-appearance.png`.

### 8.5: Preferences: Mouse and Trackpad panel

**Problem Statement.** Pointer behavior should be consistent and adjustable.

**Solution / Scope.**
- Double-click speed (with a test area), scroll speed and direction, and drag threshold.
- These apply inside Pushrod apps. System-wide pointer settings stay with the OS.

**Acceptance Criteria.**
- [ ] Settings change behavior in suite apps.

**Parallelism / Dependencies.** Parallelizable. Requires 8.2.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/preferences.md`, section "Mouse and Trackpad". Documentation only, no screenshots.

### 8.6: Preferences: tests, documentation, and release

**Problem Statement.** Shipping needs tests and docs.

**Solution / Scope.**
- Tests that a change in Preferences reaches a running test app.
- Golden screenshots and the conformance kit.
- The guide finished.
- A release.

**Acceptance Criteria.**
- [ ] CI is green on three platforms.
- [ ] The release is published.

**Parallelism / Dependencies.** Requires 8.1–8.5.

**Technical Stack.** Rust, GitHub Actions.

**Documentation.** `pushrod-docs/docs/apps/preferences.md` completed. Screenshots refreshed.

---

## Epic 9: Terminal

A terminal emulator with the same shortcuts, selection, menus and tabs as the rest of the suite. Terminal content uses the colors programs send, while the window around it stays flat.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 9.1 | Terminal: project and window on the shell | The app, a window per session, and the shell's menus. | `app`, `chassis`, `size/S` | N | N | S | `pushrod-apps/terminal/`, `pushrod-docs` |
| 9.2 | Terminal: PTY layer on every platform | Start shells in a pseudo-terminal on Linux and macOS and through ConPTY on Windows; resize and exit handling. | `app`, `platform`, `parallelizable`, `size/M` | Y | N | M | `pushrod-apps/terminal/src/pty/` |
| 9.3 | Terminal: VT emulation | Parse and apply xterm-compatible escape sequences: 256 and true colors, alternate screen, mouse reporting. | `app`, `parallelizable`, `size/L` | Y | N | L | `pushrod-apps/terminal/src/emulator/` |
| 9.4 | Terminal: terminal view widget | Use the extra widgets terminal view (7.1, [#775](https://github.com/KenSuenobu/rust-pushrod/issues/775)): the cell grid through the glyph atlas, cursor, selection, scrollback, and wide characters. | `app`, `widget`, `performance`, `size/L` | N | N | L | `pushrod-apps/terminal/src/view/`, `pushrod-docs` |
| 9.5 | Terminal: keyboard input | Map keys, modifiers and function keys to sequences; bracketed paste; Copy and Paste without clashing with the program. | `app`, `input`, `size/M` | N | N | M | `pushrod-apps/terminal/`, `pushrod-docs` |
| 9.6 | Terminal: tabs and windows | Several sessions per window in tabs, and new windows. | `app`, `usability`, `size/S` | N | N | S | `pushrod-apps/terminal/`, `pushrod-docs` |
| 9.7 | Terminal: profiles | Font, size, colors, shell and starting folder, chosen per tab. | `app`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/terminal/`, `pushrod-docs` |
| 9.8 | Terminal: find in scrollback | Search the scrollback with the find bar. | `app`, `parallelizable`, `size/S` | Y | N | S | `pushrod-apps/terminal/`, `pushrod-docs` |
| 9.9 | Terminal: tests, documentation, and release | Conformance tests (vttest), golden screenshots, the guide, and the release. | `app`, `documentation`, `release`, `size/M` | N | N | M | `pushrod-apps/terminal/`, `pushrod-docs` |

### 9.1: Terminal: project and window on the shell

**Problem Statement.** Terminals differ wildly in their shortcuts and menus, and the suite's terminal should feel like the rest of the suite.

**Solution / Scope.**
- Created from the shell template.
- A window per session, with File → New Window and New Tab.
- Edit menu Copy and Paste on the platform's alternatives; on Linux and Windows these are Ctrl+Shift+C and V inside the terminal, so Ctrl+C still reaches the program, documented in the GUIdelines as the terminal exception.

**Acceptance Criteria.**
- [ ] Opens a session in a shell window.
- [ ] The menus follow the standard.

**Parallelism / Dependencies.** Requires 1.2 and 3.1.

**Technical Stack.** Rust, Chassis.

**Documentation.** `pushrod-docs/docs/apps/terminal.md` ("Terminal"). Screenshot: `terminal.png`.

### 9.2: Terminal: PTY layer on every platform

**Problem Statement.** A terminal needs a pseudo-terminal to run shells.

**Solution / Scope.**
- `portable-pty`: Unix PTYs on Linux and macOS, ConPTY on Windows.
- Start the user's shell (or a profile's shell), pass size changes, and detect exit.
- In the Flatpak (3.3), start host shells through `flatpak-spawn --host`.
- Environment: `TERM=xterm-256color` and `COLORTERM=truecolor`.

**Acceptance Criteria.**
- [ ] Shells start, resize and exit cleanly on all three platforms.

**Parallelism / Dependencies.** Parallelizable.

**Technical Stack.** Rust, `portable-pty`.

**Documentation.** None: internal-only change.

### 9.3: Terminal: VT emulation

**Problem Statement.** Programs like editors and pagers depend on accurate emulation.

**Solution / Scope.**
- **Parser:** the `vte` crate, with an emulator state machine.
- **Screen features:**
  - cursor movement;
  - erase;
  - scroll regions;
  - SGR attributes (256 and 24-bit colors);
  - the alternate screen;
  - wide and combining characters.
- **Other features:** mouse reporting modes, bracketed paste, window title, OSC 8 hyperlinks, and OSC 52 clipboard (opt-in).

**Acceptance Criteria.**
- [ ] `vttest` core screens pass.
- [ ] vim, less, htop and tmux render correctly.

**Parallelism / Dependencies.** Parallelizable (pure Rust).

**Technical Stack.** Rust, `vte`.

**Documentation.** None: internal-only change. Compatibility is listed in 9.9's page.

### 9.4: Terminal: terminal view widget

**Problem Statement.** Drawing a full screen of text every frame must be fast.

**Solution / Scope.**
- **Drawing:** a widget drawing the cell grid with the glyph atlas (1.7, #3), redrawing only changed rows (dirty rectangles, #24).
- **Display:** the cursor style, blink option and selection, following the GUIdelines (2.6), with double-click for words and triple-click for lines.
- **Scrollback:** configurable, 10,000 lines by default. High-DPI aware.

**Acceptance Criteria.**
- [ ] `cat` of a 50 MB file keeps the UI responsive.
- [ ] Scrolling is smooth.
- [ ] Selection works across the scrollback.

**Parallelism / Dependencies.** Requires 9.3, #3 and #24.

**Technical Stack.** Rust, Pushrod.

**Documentation.** `pushrod-docs/docs/apps/terminal.md`, section "Selection and scrollback". Documentation only, no screenshots.

### 9.5: Terminal: keyboard input

**Problem Statement.** Every key must reach the program exactly as other terminals send it.

**Solution / Scope.**
- Map keys, modifiers, function keys and keypad modes to xterm sequences.
- Pass Alt as Meta (optionally).
- Bracketed paste, with a warning for multi-line pastes (configurable).
- IME composition (1.19, #112).

**Acceptance Criteria.**
- [ ] Key sequences match xterm for a test table.
- [ ] Pasting into vim uses bracketed paste.

**Parallelism / Dependencies.** Requires 9.2 and 9.3.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/terminal.md`, section "Keyboard". Documentation only, no screenshots.

### 9.6: Terminal: tabs and windows

**Problem Statement.** Several sessions are normal.

**Solution / Scope.**
- Document tabs (#281) holding sessions, with titles from the program.
- Closing a tab with a running program asks first.
- New windows, and moving tabs to a window (#82).

**Acceptance Criteria.**
- [ ] Tabs work as in the Text Editor.
- [ ] Closing a busy session asks.

**Parallelism / Dependencies.** Requires 9.1, #281 and #82.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/terminal.md`, section "Tabs". Screenshot: `terminal-tabs.png`.

### 9.7: Terminal: profiles

**Problem Statement.** Different tasks need different shells or looks.

**Solution / Scope.**
- Profiles hold font, size, color scheme (a small set of readable schemes), shell command and starting folder.
- One is the default; New Tab With Profile picks another.
- Profiles are stored in the app's settings.

**Acceptance Criteria.**
- [ ] Profiles apply per tab and persist.

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 and 1.6.

**Technical Stack.** Rust.

**Documentation.** `pushrod-docs/docs/apps/terminal.md`, section "Profiles". Screenshot: `terminal-profiles.png`.

### 9.8: Terminal: find in scrollback

**Problem Statement.** Finding earlier output.

**Solution / Scope.** The find bar (#285) searches the scrollback, highlights matches and scrolls to them, with match case and regular expressions.

**Acceptance Criteria.**
- [ ] Finds text anywhere in the scrollback.

**Parallelism / Dependencies.** Parallelizable. Requires 9.4 and #285.

**Technical Stack.** Rust, `regex`.

**Documentation.** `pushrod-docs/docs/apps/terminal.md`, section "Find". Documentation only, no screenshots.

### 9.9: Terminal: tests, documentation, and release

**Problem Statement.** Shipping needs tests and docs.

**Solution / Scope.**
- `vttest` and recorded-session golden tests, keyboard sequence tests, and the conformance kit.
- The guide finished, with a compatibility list.
- A release.

**Acceptance Criteria.**
- [ ] CI is green on three platforms.
- [ ] The release is published.

**Parallelism / Dependencies.** Requires 9.1–9.8.

**Technical Stack.** Rust, GitHub Actions.

**Documentation.** `pushrod-docs/docs/apps/terminal.md` completed. Screenshots refreshed.

---

## Epic 10: Vision: shell pieces and a Pushrod desktop

Not scheduled, and no issues yet. This section records the direction so earlier decisions don't close it off.

Once the suite exists, the next step is the pieces of a desktop itself, all built with Pushrod and following the GUIdelines:
- a **dock**, NeXT's column of running and favorite apps;
- a **workspace manager** that owns the desktop, the shelf and the file viewer (Files);
- **notifications** (Pushrod 10.8, #482);
- a **launcher**.

The final step is a **compositor**, making a Pushrod desktop environment.

```mermaid
flowchart LR
  A["Suite apps\n(run on any desktop)"] --> B["Shell pieces as normal apps\n(dock, launcher) on existing desktops"]
  B --> C["Shell pieces as desktop surfaces\n(Wayland layer-shell)"]
  C --> D["Pushrod compositor\n= Pushrod desktop"]
```

**What it would take.**
- **New backends, because SDL2 can't do this.** Panels and docks need Wayland's layer-shell protocol, and a compositor needs a compositor library (Smithay is the Rust option). Both would be new backend crates beside `pushrod-sdl2`, which the backend split (10.6, #134) allows without changing widgets or apps.
- **Unchanged apps.** Suite apps run unchanged on the Pushrod desktop, because they never depended on the host desktop's look.
- **Reopen condition.** This becomes a roadmap when at least Calculator, Text Editor and Files are released and the GUIdelines are published.

---

## App candidates

Apps proposed for the suite but not yet scheduled (label `app-candidate`). Each has its own roadmap; none is in the Order of Execution yet.

| Candidate | Roadmap | Builds on |
|---|---|---|
| [#633](https://github.com/KenSuenobu/rust-pushrod/issues/633) pushrod-ssh, the shared SSH layer | [ROADMAP_PUSHROD_SSH.md](ROADMAP_PUSHROD_SSH.md) | Pushrod's background-work bridge (Chassis v3 14.1, pulled forward) |
| [#634](https://github.com/KenSuenobu/rust-pushrod/issues/634) File Transfer, an SFTP client | [ROADMAP_FILE_TRANSFER.md](ROADMAP_FILE_TRANSFER.md) | Epic 1 (shell), Epic 3 (packaging), pushrod-ssh; shares its file list with Files (Epic 6) |
| [#635](https://github.com/KenSuenobu/rust-pushrod/issues/635) Remote Terminal, SSH, Telnet and serial | [ROADMAP_REMOTE_TERMINAL.md](ROADMAP_REMOTE_TERMINAL.md) | Epic 1, Epic 3, Epic 9 (Terminal core), pushrod-ssh |

## Work to be done in order

The order assumes Pushrod 1.0 and the Chassis MVP are released ([Release plan](roadmaps/ORDER_OF_EXECUTION.md)). GUIdelines pages (Epic 2) are written alongside, each when the matching shell issue lands, and published with Pushrod v2.

**Suite 1: Calculator (MVP)**

1. 3.1 Suite workspace
2. 1.1 Align layout
3. 1.6 Application settings
4. 1.3 Standard menus
5. 1.4 Keyboard alternatives
6. 1.2 Application shell
7. 1.5 Document model
8. 1.7 Info and Preferences panels
9. 1.8 Single instance and opening files
10. 1.9 Recent documents
11. 1.10 Error report dialog
12. 1.13 Chassis template
13. 1.14 Shell guide, reference app, Showcase page
14. 3.2 App metadata and icons
15. 3.3 Linux packaging: file access from the sandbox
16. 3.4 Linux packages: Flatpak
17. 3.5 Windows installer and signing
18. 3.6 macOS bundle, signing and notarization
19. 3.7 Release workflow
20. 3.8 Funding links
21. 4.2 Calculator engine (can start right after step 1)
22. 4.1 Calculator project and keypad
23. 4.3 Keyboard and clipboard
24. 4.4 Paper tape
25. 4.5 Memory
26. 4.6 Scientific mode
27. 4.8 Calculator tests, docs and first release (**suite MVP**)

**Suite 2: Text Editor and Image Viewer**

28. 5.1 → 5.2 → 5.3 → 5.4 → 5.5 → 5.6 → 5.7 → 5.8 → 5.9 → 5.10
29. 7.1 → 7.2 → 7.4 → 7.3 → 7.5 → 7.6 → 7.7 → 7.8 (needs 1.11 for 7.7)
30. 1.11 Panels (needs multiple windows, #82)
31. 4.7 Calculator programmer mode

**Suite 3: Files and Preferences**

32. 6.1 → 6.2 → 6.6 → 6.7 → 6.8 → 6.3 → 6.5 → 6.4 → 6.10 → 6.11 → 6.9 → 6.12 → 6.13 → 6.14 → 6.15
33. 8.1 → 8.2 → 8.3 → 8.4 → 8.5 → 8.6
34. 1.12 Services (needs at least two apps)

**Suite 4: Terminal**

35. 9.2 → 9.3 → 9.1 → 9.4 → 9.5 → 9.6 → 9.7 → 9.8 → 9.9

**Pushrod v2: GUIdelines**

36. 2.1 → 2.2–2.10 (parallel) → 2.12 decision → 2.11 conformance kit, then the kit is added to every app's CI.
