# Roadmap: Chassis V3

## Description

> Chassis V3: debugging and live inspection, hot reload, team-friendly form files (diff, merge, check), reusable
> components (frames, non-visual components, design-time API, component manager), data sources and reports, testing
> (test explorer, UI test recorder), existing Cargo projects, code editor tier 2, preview variants, autosave and crash
> recovery, plugin API, onboarding

This roadmap answers the question of what would make Chassis a premier tool for Rust application development with Pushrod. The Chassis MVP and v2 ([`ROADMAP_CHASSIS.md`](ROADMAP_CHASSIS.md)) cover what a visual designer needs: the designer, inspector, events and code, build and run, resources, localization, rust-analyzer, packaging, form inheritance, and an AI assistant through MCP. Chassis v3 covers what makes the professional tools (Delphi, Visual Studio, Xcode) feel complete once the form is drawn: debugging, working as a team, reuse and an ecosystem of components, data, testing, fitting into existing Rust projects, and safety nets.

**Status:** proposed for review. No issues are filed yet. When approved, issues are filed as `chassis: [epic.issue] Title` with the labels in each table, plus a new `chassis-v3` label (and `chassis-v3-mvp` for the MVP column); the labels `data`, `debugger`, `devtools`, `ide`, `localization`, `testing`, and `vcs` are also new and must be created first. mockups are drawn for every issue with a user interface, and the work is added to the [Order of Execution](roadmaps/ORDER_OF_EXECUTION.md) after Chassis v2. Epic numbers continue from the Chassis roadmap (Epics 1 to 9), so they start at 10. Documentation lines name pages in `pushrod-docs` (the Docusaurus site); the screenshot IDs are for `pushrod-docs/static/img/screenshots/`.

**Revised 2026-12-08** after review: debugging is handed to VS Code and RustRover instead of a built-in debugger (Epic 10); new IDE bridges (Epic 17) and project targets with an SDL-based target catalog (Epic 18); the diff view moved into the team epic (12.7); and the code editor's second tier moved to the end as an optional phase (Epic 21). Epics after 16 were renumbered.

## Principles

- **Nothing in a release build.** Debugging, devtools, and hot reload exist only in debug builds of the application.
- **Nothing leaves the computer** unless the user asks: the devtools channel and plugins use local pipes with a token, and the component manager only contacts crates.io when searching.
- **Every check is configurable** with a safe default, as for the assistant (Chassis 9.10).
- **Out of process when it runs someone else's code:** third-party widgets (design host), plugins, and custom editors run in separate processes, so they can't crash Chassis.
- **Flat and simple**, per Pushrod's [design philosophy](../DESIGN_PHILOSOPHY.md): highlights and overlays are outlines and dithers, never shadows or translucency.
- **Use the developer's IDE, don't replace it:** debugging and heavy editing happen in VS Code or RustRover, which Chassis configures and links to (Epics 10 and 17). Chassis's own editor stays light; its second tier is optional and last.
- **Every platform SDL supports, nothing it doesn't:** project targets come from SDL's platform list for the chosen backend, so a Pushrod application behaves the same everywhere it can be built.
- **Reuse Pushrod:** new UI is built from Pushrod and `pushrod-extra-widgets`, and anything useful outside Chassis (devtools, form reload, background work, components, design-time info, text form format) goes into Pushrod itself.

## MVP Definition

The Chassis v3 MVP is a version in which a developer can:

1. Debug the application in VS Code or RustRover with one click, using configurations Chassis generates and keeps current; jump from Chassis to the same file and line in the IDE; and stop when a chosen widget's event fires (10.1 to 10.3).
2. Change a form while the application runs and see the change immediately, without losing what was typed, and rebuild only when new code is needed (10.4, 11.1 to 11.3).
3. Choose the systems the application is for, from the platforms SDL supports, let the toolchain doctor install what's missing, and build them all from one computer (18.1 to 18.4).
4. Work on the same project with others in git: read form changes as text in `git diff`, merge two branches' form changes, and run `chassis check` in CI (12.1 to 12.3, 12.5).
5. Use widgets from any widget library added to the project, on the palette and the canvas, presented the way their authors intend (13.1, 13.5).
6. Build a form once as a frame and reuse it on other forms (13.2).

Everything else in this roadmap follows the MVP.

## Epics

**Issues created 2026-12-20** (milestone **Chassis v3**); the phases are in the Order of Execution's Part 17 (steps 356 to 428).

| Epic | Title | Summary | Issues | MVP issues |
|---|---|---|---|---|
| 10 | [Debug in your IDE and inspect live](#epic-10-debug-in-your-ide-and-inspect-live-803) | Debug the application in VS Code or RustRover with configurations Chassis generates, inspect the running app's widgets live, and see where its frame time and texture memory go. | 6 | 4 |
| 11 | [Hot reload](#epic-11-hot-reload-804) | Change forms and resources in Chassis and see them in the running application without rebuilding. | 4 | 3 |
| 12 | [Team-friendly project files](#epic-12-team-friendly-project-files-805) | Readable diffs, real merges, and command-line checks for form and resource files, so teams can work on the same project in git. | 7 | 4 |
| 13 | [Reusable components](#epic-13-reusable-components-806) | Third-party widgets drawn on the canvas, reusable frames, non-visual components, a design-time API for widget authors, and a component manager. | 7 | 3 |
| 14 | [Data and reports](#epic-14-data-and-reports-807) | Connect forms to databases and files, bind lists, tables, and fields to the data, and produce printable reports. | 6 | 0 |
| 15 | [Testing](#epic-15-testing-808) | Run the project's tests from Chassis, record UI tests by clicking through a form, and review golden-image changes. | 5 | 0 |
| 16 | [Rust project integration](#epic-16-rust-project-integration-809) | Bring Chassis to existing Cargo projects and workspaces, and make Cargo, rustfmt, Clippy, docs, and run settings part of the IDE. | 5 | 0 |
| 17 | [IDE bridges](#epic-17-ide-bridges-810) | Small VS Code and IntelliJ extensions that connect the developer's IDE to Chassis: open forms in the designer, jump from code to the widget, keep handlers in sync, and start debugging. | 3 | 0 |
| 18 | [Project targets](#epic-18-project-targets-811) | Build, run, and package the application for other operating systems and architectures from one project, limited to the platforms SDL supports, with a doctor that installs what's missing. | 7 | 4 |
| 19 | [Preview and safety nets](#epic-19-preview-and-safety-nets-812) | See a form at several sizes, scales, and languages at once, and never lose work to a crash. | 5 | 0 |
| 20 | [Extensibility and onboarding](#epic-20-extensibility-and-onboarding-813) | Plugins that add commands, panels, generators, and checks, and a first-run experience that teaches Chassis by doing. | 4 | 0 |
| 21 | [Code editor tier 2](#epic-21-code-editor-tier-2-814) | Folding, multiple cursors, a minimap, project-wide replace, a diff view, and snippets in `chassis-code-editor`. | 5 | 0 |
| 22 | [RAD ease: the Visual Basic and Delphi feel](#epic-22-rad-ease-the-visual-basic-and-delphi-feel) | The 60-second test, an image list and icon set, common actions written as Rust, forms from structs, handler recipes, sample data at design time, and the Showcase in the browser. **Pulled forward into Chassis v2.** | 10 | 0 |
| | **Total** | | **74** | **18** |

```mermaid
flowchart TB
  V2["Chassis v2 (ROADMAP_CHASSIS.md)"] --> E10["10 Debug in your IDE, inspect live"]
  E10 --> E11["11 Hot reload"]
  V2 --> E18["18 Project targets"]
  V2 --> E12["12 Team-friendly files"]
  V2 --> E13["13 Reusable components"]
  E13 --> E14["14 Data and reports"]
  E10 --> E15["15 Testing"]
  V2 --> E16["16 Rust project integration"]
  E10 --> E17["17 IDE bridges"]
  E12 --> E19["19 Preview and safety nets"]
  E13 --> E20["20 Extensibility and onboarding"]
  E12 --> E20
  E20 -.-> E21["21 Code editor tier 2 (optional)"]
  V2 --> E22["22 RAD ease (pulled into v2)"]
  E22 -.-> E14
```

## Epic 10: Debug in your IDE and inspect live ([#803](https://github.com/KenSuenobu/rust-pushrod/issues/803))

Debug the application in VS Code or RustRover with configurations Chassis generates, inspect the running app's widgets live, and see where its frame time and texture memory go.

**Problem.** Run (6.2) builds and launches the application, and that is all. Finding out why a handler misbehaves means setting up a debugger by hand, and there is no way to see the running application's widget tree, properties, or events: the things Chassis already knows how to show at design time.

**Scope.** Chassis doesn't build its own debugger. VS Code (with CodeLLDB or `lldb-dap`) and RustRover already debug Rust well, so Chassis generates their debug configurations from the project, opens files at the right line in the developer's IDE, and turns "break on this event" into a breakpoint on the generated handler. What only Chassis can do stays in Chassis: a small, debug-only **devtools** channel in Pushrod lets it inspect and adjust the running application and show a performance overlay. Nothing in this epic is active in release builds.

```mermaid
flowchart LR
  CH["Chassis"] -- "generates" --> CFG[".vscode/launch.json, .idea/runConfigurations/"]
  CFG --> IDE["VS Code (CodeLLDB / lldb-dap) or RustRover"]
  CH -- "open file:line" --> IDE
  IDE -- "debugs" --> APP["Running application"]
  CH -- "devtools (local socket + token)" --> DT["pushrod devtools agent (debug builds)"]
  DT --- APP
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [10.1](#101-debug-configurations-for-vs-code-and-rustrover-815) ([#815](https://github.com/KenSuenobu/rust-pushrod/issues/815)) | Debug configurations for VS Code and RustRover | Generate and keep up to date the IDE's debug configurations for the project, so debugging starts with one click in the developer's own IDE. | `build`, `chassis`, `chassis-v3`, `debugger`, `size/M` | Y | Y | V3.1 | M | `chassis/src/debug/ide_config.rs` (new), `chassis/src/project/`, `pushrod-docs` |
| [10.2](#102-open-in-your-ide-jump-to-a-file-and-line-and-start-debugging-there-816) ([#816](https://github.com/KenSuenobu/rust-pushrod/issues/816)) | Open in your IDE: jump to a file and line, and start debugging there | From the Code tab, the error list, tests, and the debug button, open the right file at the right line in the preferred IDE. | `chassis`, `chassis-v3`, `debugger`, `size/S` | Y | Y | V3.1 | S | `chassis/src/debug/open_in_ide.rs` (new), `chassis/src/shell/toolbar.rs`, `pushrod-docs` |
| [10.3](#103-event-breakpoints-in-the-generated-debug-configurations-817) ([#817](https://github.com/KenSuenobu/rust-pushrod/issues/817)) | Event breakpoints in the generated debug configurations | From the Events tab or the design surface, ask the IDE's debugger to stop when a chosen widget's event runs its handler. | `chassis`, `chassis-v3`, `debugger`, `events`, `size/S` | Y | Y | V3.1 | S | `chassis/src/debug/event_breakpoints.rs` (new), `chassis/src/inspector/events_tab.rs`, `pushrod-docs` |
| [10.4](#104-pushrod-devtools-agent-a-debug-only-channel-into-a-running-application-818) ([#818](https://github.com/KenSuenobu/rust-pushrod/issues/818)) | Pushrod devtools agent: a debug-only channel into a running application | An opt-in Pushrod feature that lets a tool on the same computer read the widget tree, properties, events, and frame statistics of a running app. | `chassis`, `chassis-v3`, `core`, `devtools`, `size/L` | N | Y | V3.1 | L | `src/devtools/` (new, feature `devtools`), `src/engine.rs`, `chassis/src/codegen/`, `pushrod-docs` |
| [10.5](#105-live-inspector-the-running-applications-widgets-in-chassis-819) ([#819](https://github.com/KenSuenobu/rust-pushrod/issues/819)) | Live inspector: the running application's widgets in Chassis | Browse the running app's widget tree, pick a widget on screen, see and temporarily change its properties, and watch its events. | `chassis`, `chassis-v3`, `devtools`, `inspector`, `size/M` | Y | N | V3.1 | M | `chassis/src/devtools/inspector.rs` (new), `chassis/src/inspector/`, `pushrod-docs` |
| [10.6](#106-performance-overlay-frame-time-invalidations-and-texture-memory-820) ([#820](https://github.com/KenSuenobu/rust-pushrod/issues/820)) | Performance overlay: frame time, invalidations, and texture memory | Show what the running app spends on each frame, which widgets repaint, and how much texture memory it holds. | `chassis`, `chassis-v3`, `devtools`, `performance`, `size/S` | Y | N | V3.1 | S | `chassis/src/devtools/performance.rs` (new), `src/devtools/`, `pushrod-docs` |

### 10.1: Debug configurations for VS Code and RustRover ([#815](https://github.com/KenSuenobu/rust-pushrod/issues/815))

*Issue [#815](https://github.com/KenSuenobu/rust-pushrod/issues/815) `chassis: [10.1] Debug configurations for VS Code and RustRover` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Status:** done (#815). `chassis/src/debug/ide_config.rs` writes `.vscode/launch.json` (one `Chassis: <binary>` entry, CodeLLDB or `lldb-dap`, marked `chassisGenerated`) and `.idea/runConfigurations/Chassis__<binary>.xml` (a Cargo command), each only when it changes, when a project opens and when **Run ▸ Debug Settings…** (`chassis/src/debug_settings.rs`) is accepted. The run settings (arguments, environment, working directory) are new, in `[package.metadata.chassis.run]` (`chassis/src/project/run.rs`), and **Run** uses them too. The preferred IDE, the per-IDE switches, and VS Code's debugger are workspace settings (`chassis/src/debug/mod.rs`, which also detects installed IDEs and suggests CodeLLDB). **Share with Git** un-ignores `.idea/runConfigurations`. The devtools feature came with 10.4 (#818); one entry per run configuration (16.5) waits for that issue. Tests: `chassis/tests/debug_configurations.rs`, `chassis/tests/build_run.rs`. Docs: `pushrod-docs/docs/chassis/debugging.md`.

**Problem Statement.** Setting up a Rust debugger by hand is fiddly: the right extension, a `launch.json` that builds with Cargo first, the working directory, environment variables, and arguments. Developers coming from Delphi or Visual Studio expect debugging to just work. VS Code and RustRover already debug Rust well, so Chassis shouldn't build another debugger; it should set theirs up.

**Solution / Scope.**

- **VS Code:** write `.vscode/launch.json` entries for CodeLLDB (`"type": "lldb"`, with its `cargo` build step) and for `lldb-dap`, named `Chassis: <binary>`. Entries Chassis didn't write are left alone; Chassis's own are marked with a `"chassisGenerated": true` property so they can be updated safely.
- **RustRover and other IntelliJ IDEs:** write shared run configurations as project files in `.idea/runConfigurations/` (JetBrains's "Store as project file" location; Chassis checks that `.idea/runConfigurations` isn't ignored by git and offers to un-ignore it), using the Cargo command type with the same binary, arguments, and environment.
- **What goes in:** the binary from the project's Cargo target, the working directory, arguments and environment from the project's run settings (and, once run configurations exist (16.5), one entry per run configuration), and the `pushrod` devtools feature for debug builds (10.4).
- **Kept current:** regenerated when the project's binary, run settings, or targets change; a setting turns generation off per IDE. Files are written only when they change, so they don't churn in git.
- **Preferred IDE:** a workspace setting (1.5): VS Code, RustRover, another IntelliJ IDE, or none. Chassis detects installed IDEs and suggests the CodeLLDB extension when VS Code has no Rust debugger.

**Acceptance Criteria.**

- A new project gets a `launch.json` that starts the app under CodeLLDB in VS Code with one click
- The same project gets a shared run configuration that RustRover shows in its run menu and can debug
- Changing the run arguments in Chassis updates both files
- Entries written by hand are never changed
- Generation can be turned off per IDE

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run; Chassis 2.1 ([#164](https://github.com/KenSuenobu/rust-pushrod/issues/164)) Project model; Chassis 1.5 ([#200](https://github.com/KenSuenobu/rust-pushrod/issues/200)) Workspace settings.

**Technical Stack.** Rust, `serde_json`, JetBrains run configuration XML

**Documentation.** `pushrod-docs/docs/chassis/debugging.md` ("Debugging", Chassis group, new). Screenshots: `chassis-debug-settings`.

**Epic grouping.** Epic 10: Debug in your IDE and inspect live. Complexity: **M**. Affected modules: `chassis/src/debug/ide_config.rs` (new), `chassis/src/project/`, `pushrod-docs`.

**Sketch.**

```
Settings ▸ Debugging
  Preferred IDE        [ VS Code ▾ ]      detected: VS Code 1.106, RustRover 2026.3
  Generate for         ☑ VS Code (.vscode/launch.json)   ☑ RustRover (.idea/runConfigurations)
  Debugger (VS Code)   ( ) lldb-dap  (•) CodeLLDB        ✓ CodeLLDB installed
```

### 10.2: Open in your IDE: jump to a file and line, and start debugging there ([#816](https://github.com/KenSuenobu/rust-pushrod/issues/816))

*Issue [#816](https://github.com/KenSuenobu/rust-pushrod/issues/816) `chassis: [10.2] Open in your IDE: jump to a file and line, and start debugging there` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Status:** done (#816). `chassis/src/debug/open_in_ide.rs` opens the preferred IDE with its command-line launcher: **Open in IDE** (Ctrl+Alt+O, and a button above the code) at the caret, a right click on the error list at the error, **Go to Handler** in the widget menu, and **Debug in VS Code** or **Debug in RustRover** next to **Run**, which puts Chassis's entry first in `launch.json`. Without a preferred IDE the buttons are hidden. Opening from failing tests waits for the Test explorer (15.1), and starting the debug session for the IDE bridge (Epic 17). Tests: `chassis/tests/open_in_ide.rs`. Docs: `pushrod-docs/docs/chassis/debugging.md`.

**Problem Statement.** Chassis's own editor is deliberately light (the code editor's first tier). When a developer needs real debugging or heavy editing, getting from Chassis to the same place in their IDE should take one click.

**Solution / Scope.**

- **Open in IDE** (Ctrl+Alt+O) on the Code tab, the error list (6.3), and failing tests: VS Code is opened with `code --goto <file>:<line>:<column>`, JetBrains IDEs with their command-line launcher (`rustrover --line <line> <file>`); the project folder is opened if it isn't already.
- **Debug button:** next to Run, a **Debug in VS Code** or **Debug in RustRover** button (from the preferred IDE) opens the project in the IDE with Chassis's configuration selected. With the IDE bridge installed (Epic 17), Chassis starts the debug session directly.
- **From the designer:** "Go to handler in IDE" in the events context menu (5.1).
- **No IDE:** the buttons are hidden and Run behaves as in 6.2.

**Acceptance Criteria.**

- Open in IDE opens VS Code and RustRover at the same file, line, and column
- Debug in VS Code opens the project with the Chassis configuration selected
- Go to handler in IDE works from the design surface
- Without a preferred IDE, the buttons are hidden

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [10.1](#101-debug-configurations-for-vs-code-and-rustrover) Debug configurations for VS Code and RustRover; Chassis 5.4 ([#189](https://github.com/KenSuenobu/rust-pushrod/issues/189)) Code view; Chassis 5.1 ([#192](https://github.com/KenSuenobu/rust-pushrod/issues/192)) Events context menu.

**Technical Stack.** Rust, the IDEs' command-line launchers

**Documentation.** `pushrod-docs/docs/chassis/debugging.md` (update). Screenshots: `chassis-open-in-ide`.

**Epic grouping.** Epic 10: Debug in your IDE and inspect live. Complexity: **S**. Affected modules: `chassis/src/debug/open_in_ide.rs` (new), `chassis/src/shell/toolbar.rs`, `pushrod-docs`.

**Sketch.**

```
[▶ Run] [🐞 Debug in VS Code ▾]          Code ▸ contacts.rs:43   [Open in VS Code ⌥⌘O]
```

### 10.3: Event breakpoints in the generated debug configurations ([#817](https://github.com/KenSuenobu/rust-pushrod/issues/817))

*Issue [#817](https://github.com/KenSuenobu/rust-pushrod/issues/817) `chassis: [10.3] Event breakpoints in the generated debug configurations` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Status:** done (#817). `chassis/src/debug/event_breakpoints.rs` turns an event's breakpoint on and off from **Break on Event** in the widget menu and from the ring at a row's left in the Events tab (`chassis/src/inspector/events.rs`). Breakpoints are workspace settings, by project and handler name. VS Code's `launch.json` entry gets `preRunCommands`; for RustRover and the other IntelliJ IDEs the name is copied and the steps shown. Red dots mark them on the design surface (`chassis/src/designer/overlay.rs`) and in the Events tab. Adding them through the IDE bridge waits for 17.3. Tests: `chassis/tests/event_breakpoints.rs`. Docs: `pushrod-docs/docs/chassis/debugging.md`.

**Problem Statement.** In a form-based app, "stop when Save is clicked" is more natural than finding the right line, and only Chassis knows which function handles which widget's event.

**Solution / Scope.**

- **Where:** a "Break on this event" item in the events context menu (5.1) and a toggle in the inspector's Events tab (5.2); events with an event breakpoint show a red dot beside the code indicator (5.5).
- **How:** handlers have names Chassis generates (`on_<widget>_<event>`, 5.3), so an event breakpoint is a function breakpoint on that handler. For VS Code, Chassis adds `breakpoint set -n <handler>` to the generated configuration's `preRunCommands` (CodeLLDB and `lldb-dap` both run LLDB commands there). For RustRover, which keeps breakpoints in its own workspace, Chassis copies the function name and shows how to add a method breakpoint, or adds it through the IDE bridge (17.3) when installed.
- **Events without a handler** can't have one; the menu item says so.
- **Kept** in the workspace settings (1.5), not in the project.

**Acceptance Criteria.**

- Turning on "Break on this event" for a button's click makes VS Code stop in its handler when it's clicked
- The design surface and Events tab show which events have event breakpoints
- For RustRover, the function name is copied and the steps are shown
- Events without a handler explain why they can't have one

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [10.1](#101-debug-configurations-for-vs-code-and-rustrover) Debug configurations for VS Code and RustRover; Chassis 5.1 ([#192](https://github.com/KenSuenobu/rust-pushrod/issues/192)) Events context menu; Chassis 5.2 ([#193](https://github.com/KenSuenobu/rust-pushrod/issues/193)) Inspector Events tab; Chassis 5.5 ([#194](https://github.com/KenSuenobu/rust-pushrod/issues/194)) Code indicator on the design surface.

**Technical Stack.** Rust, Pushrod, LLDB commands

**Documentation.** `pushrod-docs/docs/chassis/debugging.md` (update). Screenshots: `chassis-debug-event-breakpoint`.

**Epic grouping.** Epic 10: Debug in your IDE and inspect live. Complexity: **S**. Affected modules: `chassis/src/debug/event_breakpoints.rs` (new), `chassis/src/inspector/events_tab.rs`, `pushrod-docs`.

**Sketch.**

```
 [ Save ] ●⚡   right-click → Events ▸ ✓ clicked (has code)   [Break on this event]
 .vscode/launch.json → "preRunCommands": ["breakpoint set -n on_save_clicked"]
```

### 10.4: Pushrod devtools agent: a debug-only channel into a running application ([#818](https://github.com/KenSuenobu/rust-pushrod/issues/818))

*Issue [#818](https://github.com/KenSuenobu/rust-pushrod/issues/818) `chassis: [10.4] Pushrod devtools agent: a debug-only channel into a running application` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Status:** done (#818). `src/devtools/` is the agent, in `pushrod` behind the feature `devtools` and `debug_assertions`, so a release build has none of it: `pushrod::devtools::start()` listens on a local socket (TCP on `127.0.0.1` as a fallback) and writes `target/chassis/devtools.json` with a random token; the socket threads only queue requests, and each window's engine answers them between frames (`Link::serve`). Protocol 1 has `hello`, `tree`, `get_properties`, `set_property`, `subscribe_events`, `stats`, and `highlight`; `reload_form` came with 11.2 (#822). `Widget::type_name` is new, for the tree's types. Cargo can't turn a feature on per profile, and refuses a manifest that names a dependency's feature the dependency lacks, so a generated project has an empty feature `devtools` of its own and a `main` that starts the agent under `#[cfg(all(debug_assertions, feature = "devtools"))]` (`chassis/src/project/devtools.rs`); **Run**, **Build**, and the CodeLLDB and RustRover debug configurations build with `--features=devtools,pushrod/devtools`. Tests: `tests/devtools.rs` (a client over the real socket), the unit tests in `src/devtools/`, and `chassis/tests/devtools.rs`, whose ignored test builds a generated project in debug and release and searches both programs for the agent's symbols (CI job `devtools`). Docs: `pushrod-docs/docs/guides/devtools.md`, `pushrod-docs/docs/chassis/debugging.md`.

**Problem Statement.** Chassis can show a form at design time, but once the app runs, its widgets are out of reach. The live inspector (10.5), the performance overlay (10.6), and hot reload (Epic 11) all need a way in.

**Solution / Scope.**

- **Feature `devtools` in `pushrod`,** off by default. Generated projects (6.1) turn it on for debug builds only (`[target.'cfg(debug_assertions)'.dependencies]` is not possible for features, so the generated `main` calls `pushrod::devtools::start()` under `#[cfg(debug_assertions)]` and the feature is enabled through a `dev` profile feature).
- **Transport:** a local socket (Unix domain socket or a named pipe on Windows; TCP on `127.0.0.1` as a fallback), with a random token written to `target/chassis/devtools.json`. Nothing listens on the network. Chassis reads the file to connect.
- **Messages** (JSON lines, versioned): `hello`, `tree` (widget IDs, types, names, bounds, flags), `get_properties` and `set_property` (through the registry and property introspection, Pushrod 6.1 and 6.2), `subscribe_events` (the engine's event stream), `stats` (frame time, invalidations, texture count and bytes), `highlight` (draw an outline on a widget), `reload_form` (Epic 11).
- **Work happens on the UI thread:** the socket thread only queues requests; the engine handles them between frames, so widget code never runs on another thread.
- **Safety:** release builds don't include it; the agent refuses every request without the token; the feature is documented as development-only.

**Acceptance Criteria.**

- A debug build of a generated project starts the agent, and a release build has no agent code (checked with a symbol search in CI)
- A test client gets the widget tree, reads and sets a property, and receives click events
- Requests without the token are refused
- Frame statistics are reported

**Parallelism / Dependencies.** Not parallelizable. Depends on: Pushrod 6.1 [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) Widget registry and factory; Pushrod 6.2 [#61](https://github.com/KenSuenobu/rust-pushrod/issues/61) Property introspection: list, get, and set widget properties; Chassis 6.1 ([#165](https://github.com/KenSuenobu/rust-pushrod/issues/165)) Code generation rules.

**Technical Stack.** Rust, Pushrod, `serde_json`, `interprocess` (local sockets)

**Documentation.** `pushrod-docs/docs/guides/devtools.md` ("Devtools", Guides, new) and `pushrod-docs/docs/chassis/debugging.md` (update).

**Epic grouping.** Epic 10: Debug in your IDE and inspect live. Complexity: **L**. Affected modules: `src/devtools/` (new, feature `devtools`), `src/engine.rs`, `chassis/src/codegen/`, `pushrod-docs`.

**Sketch.**

```mermaid
sequenceDiagram
  participant C as Chassis
  participant A as devtools agent (socket thread)
  participant E as Engine (UI thread)
  C->>A: hello {token}
  C->>A: tree
  A->>E: queue request
  E-->>A: widget tree (between frames)
  A-->>C: tree reply
```

### 10.5: Live inspector: the running application's widgets in Chassis ([#819](https://github.com/KenSuenobu/rust-pushrod/issues/819))

*Issue [#819](https://github.com/KenSuenobu/rust-pushrod/issues/819) `chassis: [10.5] Live inspector: the running application's widgets in Chassis` · Chassis v3, phase V3.1 (Debug, reload, and targets)*

**Status:** done (#819). `chassis/src/live/` is a client of the devtools agent (10.4). When **Run** starts an application built with the `devtools` feature, `BuildEvent::Started` starts a worker thread (`client.rs`) that waits for the connection file with the application's process ID and, only while the Live tab shows, reads the trees, the selected widget's properties, and its events four times a second. The project drawer gets a **Resources / Live** switch and the widget tree (`pane.rs`), and the inspector drawer the live values, marked `•` when changed (the font has no `●`), and the filtered log (`inspector.rs`). **Apply to form** (`apply.rs`) finds the object by its ID symbol and pushes one undo step of the designer's own edits. **Pick Widget** (Ctrl+Shift+C) needed a new method, `pick`, in the agent (`src/devtools/pick.rs`), so the application never gets the click. Tests: `chassis/tests/live_inspector.rs`, the unit tests in `chassis/src/live/` and `src/devtools/pick.rs`, and `tests/devtools.rs`. Docs: `pushrod-docs/docs/chassis/live-inspector.md`.

**Problem Statement.** Layout and state bugs show up in the running app, not in the designer: a label is clipped at runtime, a button stays disabled. Qt has GammaRay and Xcode has its view debugger for exactly this.

**Solution / Scope.**

- **Live tab** in the project drawer while the app runs: the widget tree from the agent (10.4), with names from the form file.
- **Pick (Ctrl+Shift+C):** click a widget in the running app to select it; hovering outlines widgets in the app (`highlight`).
- **Properties:** the inspector shows live values (refreshing as they change); edits apply to the running app only and are marked "live". "Apply to form" copies a live value back into the form file as an undoable designer edit.
- **Events:** a filtered event log for the selected widget (extra-widgets 4.13).

**Acceptance Criteria.**

- The live tree matches the running app and updates when widgets are added or removed
- Picking a widget in the app selects it in Chassis
- A live property edit changes the app immediately and can be applied to the form
- The selected widget's events stream into the log

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [10.4](#104-pushrod-devtools-agent-a-debug-only-channel-into-a-running-application) Pushrod devtools agent: a debug-only channel into a running application; Extra widgets 4.1 [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55) Tree view (outline); Extra widgets 4.5 [#255](https://github.com/KenSuenobu/rust-pushrod/issues/255) Property grid (name and value inspector).

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/live-inspector.md` ("Live inspector", Chassis group, new). Screenshots: `chassis-live-inspector`.

**Epic grouping.** Epic 10: Debug in your IDE and inspect live. Complexity: **M**. Affected modules: `chassis/src/devtools/inspector.rs` (new), `chassis/src/inspector/`, `pushrod-docs`.

**Sketch.**

```
Project ▸ Live (contacts, pid 4120)         Inspector ─ name_field (live)
  ▾ main_form                               text        "Jane Doe"   ● live
    ▾ details (FormLayout)                  enabled     ☑
      name_label  "Name:"                   [Apply to form]
    ▸ name_field  ◀ picked
```

### 10.6: Performance overlay: frame time, invalidations, and texture memory ([#820](https://github.com/KenSuenobu/rust-pushrod/issues/820))

*Issue [#820](https://github.com/KenSuenobu/rust-pushrod/issues/820) `chassis: [10.6] Performance overlay: frame time, invalidations, and texture memory` · Chassis v3, phase V3.1 (Debug, reload, and targets)*

**Status:** done (#820). The agent (`src/devtools/`) lists the last frames in `stats`, with the widgets each painted and the texture budget, and has a new method, `repaint_overlay`, which flashes the widgets that asked to be repainted (`src/cache/devtools.rs`). **Run ▸ Performance** opens the panel over the output pane (`chassis/src/live/performance.rs`): frame times, textures, per-frame counts, a chart of the last 10 s, **Flash Repaints**, and a hot list that selects widgets in the live inspector. Tests: the unit tests in those modules, `tests/devtools.rs`, and `chassis/tests/live_inspector.rs`. Docs: `pushrod-docs/docs/chassis/live-inspector.md`, `pushrod-docs/docs/guides/devtools.md`.

**Problem Statement.** Slow or memory-hungry forms are hard to diagnose without numbers. Pushrod caches every widget in a texture, so texture memory and repaint counts are the numbers that matter.

**Solution / Scope.**

- **Chassis panel:** a frame-time chart (last 10 s), counts of invalidated and repainted widgets per frame, and texture count and bytes (with the budget from Pushrod 1.20, if set).
- **Overlay in the app** (toggle from Chassis): repainted widgets flash with a dithered outline for 250 ms (flat, per the design philosophy), so constant repaints stand out.
- **Hot list:** the widgets that repainted most in the last 10 s, clickable to select them in the live inspector (10.5).

**Acceptance Criteria.**

- Frame time, repaint counts, and texture memory appear while the app runs
- The repaint overlay shows which widgets repaint
- The hot list selects widgets in the live inspector

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [10.4](#104-pushrod-devtools-agent-a-debug-only-channel-into-a-running-application) Pushrod devtools agent: a debug-only channel into a running application; Pushrod 1.20 [#113](https://github.com/KenSuenobu/rust-pushrod/issues/113) Layers and invalidation: cache hints, texture memory budget, incremental pipeline.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/live-inspector.md` (update). Screenshots: `chassis-performance`.

**Epic grouping.** Epic 10: Debug in your IDE and inspect live. Complexity: **S**. Affected modules: `chassis/src/devtools/performance.rs` (new), `src/devtools/`, `pushrod-docs`.

**Sketch.**

```
frame ms  ▁▁▂▁▁▇▁▁▁▂   avg 2.1  max 14.8     textures 214 (38.2 MB / 64 MB)
most repainted: clock_label (60/s) · progress (12/s) · list_view (1/s)
```

## Epic 11: Hot reload ([#804](https://github.com/KenSuenobu/rust-pushrod/issues/804))

Change forms and resources in Chassis and see them in the running application without rebuilding.

**Problem.** Every change to a form means stopping the app, rebuilding, and getting back to where you were. Forms and resources are data that Pushrod loads at run time, so most changes don't need a rebuild at all.

**Scope.** Debug builds read the resource file from disk instead of the copy embedded in the binary, and the devtools agent (10.4) replaces a form in place when Chassis saves it, keeping the widgets' state where it can. Only changes that need new code (a new handler) trigger a rebuild, and then the app restarts where it was.

```mermaid
flowchart LR
  S["Save in Chassis"] --> K{"Needs new code?"}
  K -- "no: properties, layout, strings, images" --> R["reload_form over devtools → form replaced in place"]
  K -- "yes: new handler, renamed widget used in code" --> B["rebuild → fast restart to the same form"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [11.1](#111-development-resource-loading-read-the-resource-file-from-disk-in-debug-builds-821) ([#821](https://github.com/KenSuenobu/rust-pushrod/issues/821)) | Development resource loading: read the resource file from disk in debug builds | Generated code loads the project's `.prsc` from disk in debug builds and embeds it in release builds. | `chassis`, `chassis-v3`, `codegen`, `resources`, `size/S` | N | Y | V3.1 | S | `chassis/src/codegen/`, `src/resource/`, `pushrod-docs` |
| [11.2](#112-reload-a-form-in-place-keeping-widget-state-822) ([#822](https://github.com/KenSuenobu/rust-pushrod/issues/822)) | Reload a form in place, keeping widget state | The running app swaps in a changed form, matching widgets by name and keeping their values, focus, and scroll positions. | `chassis`, `chassis-v3`, `core`, `forms`, `size/L` | N | Y | V3.1 | L | `src/form/reload.rs` (new), `src/devtools/`, `src/engine.rs`, `pushrod-docs` |
| [11.3](#113-save-to-the-running-app-hot-reload-from-chassis-823) ([#823](https://github.com/KenSuenobu/rust-pushrod/issues/823)) | Save to the running app: hot reload from Chassis | When the app is running, saving a form or resource reloads it in the app, or offers a fast rebuild when code must change. | `chassis`, `chassis-v3`, `designer`, `size/M` | N | Y | V3.1 | M | `chassis/src/devtools/hot_reload.rs` (new), `chassis/src/shell/status.rs`, `pushrod-docs` |
| [11.4](#114-fast-restart-rebuild-and-return-to-the-same-form-824) ([#824](https://github.com/KenSuenobu/rust-pushrod/issues/824)) | Fast restart: rebuild and return to the same form | When code must change, rebuild and relaunch the app with the same form open and the window where it was. | `build`, `chassis`, `chassis-v3`, `size/S` | Y | N | V3.1 | S | `chassis/src/build/restart.rs` (new), `src/devtools/`, `pushrod-docs` |

### 11.1: Development resource loading: read the resource file from disk in debug builds ([#821](https://github.com/KenSuenobu/rust-pushrod/issues/821))

*Issue [#821](https://github.com/KenSuenobu/rust-pushrod/issues/821) `chassis: [11.1] Development resource loading: read the resource file from disk in debug builds` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Status:** done (#821). `Resources::load_dev(path, embedded)` (`src/resource/mod.rs`) reads the file in debug builds (`PUSHROD_RESOURCES` overrides the path), falls back to the embedded copy with a warning when it is missing, and never touches the disk in a release build; it returns a `ResourceSource`. Generated code (`chassis/src/project/devtools.rs::loader_source`, used by `io.rs`, `templates.rs`, `windows.rs`, `inspector/behaviors.rs`) calls it through `resource_file()`. File watching with `notify` is left to 11.2/11.3. Tests: `tests/dev_resources.rs`, `chassis/tests/io.rs`, `chassis/tests/windows.rs`. Docs: `pushrod-docs/docs/chassis/hot-reload.md`.

**Problem Statement.** Generated applications embed the resource file at compile time (`Resources::from_bytes(include_bytes!(...))`), so a changed form can only reach the app by rebuilding.

**Solution / Scope.**

- **Generated code (6.1):** in debug builds, load `resources.prsc` from the project directory (path from `CARGO_MANIFEST_DIR`, overridable with `PUSHROD_RESOURCES`), falling back to the embedded copy if the file is missing; release builds embed only.
- **Pushrod:** `Resources::load_dev(path, embedded)` does exactly that and reports which one it used.
- **Watching:** optional file watching in the app (`notify` crate) so hot reload also works when the file is changed outside Chassis.

**Acceptance Criteria.**

- A debug build reads the resource file from disk; a release build doesn't touch the disk
- With the file missing, the embedded copy is used and a warning is logged
- `PUSHROD_RESOURCES` overrides the path

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis 6.1 ([#165](https://github.com/KenSuenobu/rust-pushrod/issues/165)) Code generation rules; Pushrod 6.4 [#63](https://github.com/KenSuenobu/rust-pushrod/issues/63) Form loader: build a form from a form file.

**Technical Stack.** Rust, Pushrod, `notify` (optional)

**Documentation.** `pushrod-docs/docs/chassis/hot-reload.md` ("Hot reload", Chassis group, new).

**Epic grouping.** Epic 11: Hot reload. Complexity: **S**. Affected modules: `chassis/src/codegen/`, `src/resource/`, `pushrod-docs`.

**Sketch.**

```rust
#[cfg(debug_assertions)]
let resources = Resources::load_dev(env!("CARGO_MANIFEST_DIR"), include_bytes!("../resources.prsc"))?;
#[cfg(not(debug_assertions))]
let resources = Resources::from_bytes(include_bytes!("../resources.prsc"))?;
```

### 11.2: Reload a form in place, keeping widget state ([#822](https://github.com/KenSuenobu/rust-pushrod/issues/822))

*Issue [#822](https://github.com/KenSuenobu/rust-pushrod/issues/822) `chassis: [11.2] Reload a form in place, keeping widget state` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Status:** done (#822). `Engine::reload_form(name, &FormFile)` returns a `FormReload` (`src/form/reload.rs`): the whole new form is built first (`plan`), so a file that can't be loaded changes nothing, then applied (`Plan::apply`). Objects are matched to the loaded form's widgets of the same type by ID symbol name, then by object number; a matched widget keeps its instance and `WidgetId`, so its state, focus, and callbacks stay, and only what the file changed (compared with what the engine remembers of the old file, `LoadedForm`) is applied. A widget that refuses a changed property is replaced. Callbacks of a removed named widget are parked and given to a widget a later reload adds under that name; `FormReload::unbound_events` lists the events of added widgets with no callback, from the registry's event metadata. The devtools method `reload_form` takes the file as `bytes` (base64) or `path`, and optionally `form`; it fails with `reload_failed`, and replaces `not_implemented`. Sending it from Chassis is 11.3. Tests: `tests/form_reload.rs`, `tests/devtools.rs`, and the unit tests in `src/devtools/reload.rs`. Docs: `pushrod-docs/docs/forms/loading-forms.md`, `guides/devtools.md`, `chassis/hot-reload.md`.

**Problem Statement.** Reloading a form by rebuilding it from scratch would lose what the developer typed and where they were, which defeats the point.

**Solution / Scope.**

- **`Engine::reload_form(form_id, &FormFile)`** builds the new widget tree, then matches old and new widgets by name (IDs as a fallback):
  - **matched:** keep runtime state (text, checked, selection, scroll offset, expanded) unless the form changed that property; apply the new properties and layout;
  - **new:** created from the form; **removed:** removed, with focus moved to the nearest remaining widget.
- **Handlers:** callbacks are bound by widget name and event (5.7 generates them that way), so matched widgets keep their handlers; new widgets get handlers if their names already exist in code, otherwise none (and Chassis offers a rebuild, 11.3).
- **Devtools message** `reload_form` with the form's bytes; the reply lists widgets kept, added, removed, and unbound events.
- **Atomic:** if loading fails, the old form stays and the error is returned.

**Acceptance Criteria.**

- Changing a label's text or a layout's spacing in the form file updates the running app in under 200 ms, with text typed into fields kept
- Adding a widget shows it; removing one removes it and moves focus sensibly
- A broken form file leaves the app unchanged and reports the error
- Tests cover kept, added, removed, and renamed widgets with the headless backend

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis [11.1](#111-development-resource-loading-read-the-resource-file-from-disk-in-debug-builds) Development resource loading: read the resource file from disk in debug builds; Chassis [10.4](#104-pushrod-devtools-agent-a-debug-only-channel-into-a-running-application) Pushrod devtools agent: a debug-only channel into a running application; Pushrod 6.4 [#63](https://github.com/KenSuenobu/rust-pushrod/issues/63) Form loader: build a form from a form file; Chassis 5.7 ([#166](https://github.com/KenSuenobu/rust-pushrod/issues/166)) Event wiring generation.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/hot-reload.md` (update) and `pushrod-docs/docs/guides/devtools.md` (update).

**Epic grouping.** Epic 11: Hot reload. Complexity: **L**. Affected modules: `src/form/reload.rs` (new), `src/devtools/`, `src/engine.rs`, `pushrod-docs`.

**Sketch.**

```
old tree            new tree            result
name_field "Jane" → name_field  (wider)  → name_field "Jane" (wider)   kept
                    email_field           → email_field                 added
notes_area        →                       → (removed; focus → email)
```

### 11.3: Save to the running app: hot reload from Chassis ([#823](https://github.com/KenSuenobu/rust-pushrod/issues/823))

*Issue [#823](https://github.com/KenSuenobu/rust-pushrod/issues/823) `chassis: [11.3] Save to the running app: hot reload from Chassis` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Status:** done (#823). `chassis/src/live/hot_reload.rs` (next to the live inspector's client, which already talks to the agent; there is no `chassis/src/devtools/` or `chassis/src/shell/status.rs`): `app::save` and `app::set_modified` (every designer edit, with the trigger **Live**) classify the change and send it. `CodeShape` is what the running build's code depends on, taken when the application starts: the handlers the wiring connects and the constants of the generated `ids` module (`generate_ids`). A new handler, a renamed ID constant whose old name the code uses (or names a handler after), or a new constant the code uses needs a rebuild; anything else is sent as `reload_form {path}` to every window (`Request::Reload`; Live writes the edited file to `target/chassis/live.prsc`). There is no `reload_resources`: the resource file holds forms, strings, and images, so one `reload_form` carries them all. The status bar says `Reloaded <forms> in <n> ms`, or `Rebuild needed: …` with a **Rebuild** field, which stops the application and runs **Run** again once it has ended (the fast restart is 11.4). Settings (`HotReloadSettings`, `hot_reload` in `settings.json`): trigger Off / On save / Live (Off is hot reload off), and rebuild automatically, in the **Hot reload** group of **Run ▸ Debug Settings…**. Tests: `chassis/tests/hot_reload.rs` (a stand-in agent), `chassis/tests/debug_configurations.rs`, and the unit tests in `hot_reload.rs`. Docs: `pushrod-docs/docs/chassis/hot-reload.md`, `debugging.md`, `overview.md`; screenshots `chassis-hot-reload-status`, `chassis-debug-settings`.

**Problem Statement.** The reload machinery is only useful if it happens on save without thinking about it.

**Solution / Scope.**

- **On save** (or on every designer edit, a setting: Off / On save / Live), Chassis sends changed forms with `reload_form` and changed resources with `reload_resources`.
- **Classify the change first:** property, layout, string, and image changes reload; a new handler, a widget renamed while code uses the old name, or a new resource ID used in code needs a rebuild (11.4).
- **Status bar:** "Reloaded main_form in 40 ms" or "Rebuild needed: new handler on_save_clicked" with a Rebuild button.
- **Settings** (every check configurable): hot reload on or off, the trigger, and whether to rebuild automatically when needed.

**Acceptance Criteria.**

- Saving a property change updates the running app with no rebuild
- Adding a handler shows "Rebuild needed" and rebuilds on one click
- With hot reload off, nothing is sent
- The setting for live reload on every edit works and can be turned off

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis [11.2](#112-reload-a-form-in-place-keeping-widget-state) Reload a form in place, keeping widget state; Chassis 1.5 ([#200](https://github.com/KenSuenobu/rust-pushrod/issues/200)) Workspace settings.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/hot-reload.md` (update). Screenshots: `chassis-hot-reload-status`.

**Epic grouping.** Epic 11: Hot reload. Complexity: **M**. Affected modules: `chassis/src/devtools/hot_reload.rs` (new), `chassis/src/shell/status.rs`, `pushrod-docs`.

**Sketch.**

```
status: ⟳ Reloaded main_form in 38 ms        |  ⚠ Rebuild needed: on_save_clicked  [Rebuild]
```

### 11.4: Fast restart: rebuild and return to the same form ([#824](https://github.com/KenSuenobu/rust-pushrod/issues/824))

*Issue [#824](https://github.com/KenSuenobu/rust-pushrod/issues/824) `chassis: [11.4] Fast restart: rebuild and return to the same form` · Chassis v3, phase V3.1 (Debug, reload, and targets)*

**Status:** done (#824). `chassis/src/build/restart.rs`: **Rebuild** (11.3) first sends the running app `snapshot` (`Request::Snapshot`), and stops it when the answer arrives; the next app to connect is sent `restore` (`Request::Restore`), and the status bar says `Restored 1 form, 2 values, window, focus`. In the app, `src/devtools/snapshot.rs` answers both: the forms open, the window's placement, the focused named widget, and the named widgets' value properties (`text`, `value`, `checked`, `selected`, `selected_index`) that differ from the form file; a restore skips what no longer matches. The opt-out is `fast_restart` under `hot_reload` in `settings.json` (on by default), the **Fast restart** check box of **Run ▸ Debug Settings…**. Tests: `tests/devtools.rs`, `chassis/tests/hot_reload.rs`, `chassis/tests/debug_configurations.rs`. Docs: `pushrod-docs/docs/chassis/hot-reload.md`.

**Problem Statement.** A rebuild that drops the developer back at the start screen costs more than the build itself.

**Solution / Scope.**

- **Before rebuilding,** Chassis asks the agent for a snapshot: the open forms, the window position and size, the focused widget, and field values by name.
- **After relaunching,** the new instance's agent receives the snapshot and restores what still matches.
- **Opt-out** per project (some apps must start clean).

**Acceptance Criteria.**

- After a rebuild, the app reopens on the same form, at the same window position, with field values restored
- The setting turns it off

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [11.3](#113-save-to-the-running-app-hot-reload-from-chassis) Save to the running app: hot reload from Chassis; Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/hot-reload.md` (update).

**Epic grouping.** Epic 11: Hot reload. Complexity: **S**. Affected modules: `chassis/src/build/restart.rs` (new), `src/devtools/`, `pushrod-docs`.

**Sketch.**

```
snapshot {form: "details", window: (120,80,640,480), focus: "email_field", values: {name_field: "Jane Doe"}}
```

## Epic 12: Team-friendly project files ([#805](https://github.com/KenSuenobu/rust-pushrod/issues/805))

Readable diffs, real merges, and command-line checks for form and resource files, so teams can work on the same project in git.

**Problem.** Forms and resources live in a binary resource file (`.prsc`). Git shows a change to it as "binary files differ", and when two branches change the same file, one side's work is lost. Delphi moved its form files to a text format largely so they could be diffed and merged.

**Scope.** Keep the binary format (it is versioned and fast to load) and add a canonical text rendering, a git diff driver that uses it, a structural three-way merge that understands widgets, a conflict editor in Chassis, a visual diff of two versions of a form, and `chassis check` for CI.

```mermaid
flowchart LR
  G["git diff / merge"] -- "textconv" --> D["chassis dump → stable text"]
  G -- "merge driver" --> M["chassis merge base ours theirs"]
  M -- "conflicts" --> UI["Conflict editor in Chassis"]
  CI["CI"] --> CK["chassis check → annotations"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [12.1](#121-canonical-text-rendering-of-form-and-resource-files-825) ([#825](https://github.com/KenSuenobu/rust-pushrod/issues/825)) | Canonical text rendering of form and resource files | `chassis dump` turns a resource file into stable, sorted, line-oriented text, and back. | `chassis`, `chassis-v3`, `cli`, `resources`, `size/M` | N | Y | V3.2 | M | `src/form/text.rs` (new), `chassis/src/cli/dump.rs` (new), `pushrod-docs` |
| [12.2](#122-git-diff-driver-for-resource-files-826) ([#826](https://github.com/KenSuenobu/rust-pushrod/issues/826)) | Git diff driver for resource files | `git diff` and `git log -p` show form changes as text, set up in one step. | `chassis`, `chassis-v3`, `cli`, `size/S`, `vcs` | Y | Y | V3.2 | S | `chassis/src/cli/git_setup.rs` (new), `chassis/src/project/new.rs`, `pushrod-docs` |
| [12.3](#123-three-way-structural-merge-of-resource-files-827) ([#827](https://github.com/KenSuenobu/rust-pushrod/issues/827)) | Three-way structural merge of resource files | `chassis merge` merges two branches' changes to a resource file widget by widget, and records real conflicts. | `chassis`, `chassis-v3`, `cli`, `size/L`, `vcs` | N | Y | V3.2 | L | `src/form/merge.rs` (new), `chassis/src/cli/merge.rs` (new), `pushrod-docs` |
| [12.4](#124-conflict-editor-in-chassis-828) ([#828](https://github.com/KenSuenobu/rust-pushrod/issues/828)) | Conflict editor in Chassis | Open a conflicted resource file and resolve each conflict by picking ours, theirs, or a value, with the form shown on both sides. | `chassis`, `chassis-v3`, `designer`, `size/M`, `vcs` | Y | N | V3.2 | M | `chassis/src/vcs/conflicts.rs` (new), `pushrod-docs` |
| [12.5](#125-chassis-check-validate-a-project-in-ci-829) ([#829](https://github.com/KenSuenobu/rust-pushrod/issues/829)) | `chassis check`: validate a project in CI | A command-line check of forms, resources, handlers, accessibility, and translations, with machine-readable output for CI. | `chassis`, `chassis-v3`, `ci`, `cli`, `quality`, `size/M` | Y | Y | V3.2 | M | `chassis/src/cli/check.rs` (new), `pushrod-docs` |
| [12.6](#126-visual-diff-compare-two-versions-of-a-form-830) ([#830](https://github.com/KenSuenobu/rust-pushrod/issues/830)) | Visual diff: compare two versions of a form | Show a form as it was at another commit beside how it is now, with changed widgets marked. | `chassis`, `chassis-v3`, `designer`, `size/M`, `vcs` | Y | N | V3.2 | M | `chassis/src/vcs/visual_diff.rs` (new), `pushrod-docs` |
| [12.7](#127-diff-view-831) ([#831](https://github.com/KenSuenobu/rust-pushrod/issues/831)) | Diff view | A side-by-side and inline diff of two texts, used for source control, merges, and generated-code changes. | `chassis`, `chassis-v3`, `code-editor`, `size/M`, `vcs` | Y | N | V3.2 | M | `chassis-code-editor/src/diff.rs` (new), `pushrod-docs` |

### 12.1: Canonical text rendering of form and resource files ([#825](https://github.com/KenSuenobu/rust-pushrod/issues/825))

*Issue [#825](https://github.com/KenSuenobu/rust-pushrod/issues/825) `chassis: [12.1] Canonical text rendering of form and resource files` · Chassis v3, phase V3.2 (Teams and components) · MVP*

**Problem Statement.** Every other piece of this epic needs a text form of the file that changes only where the content changed.

**Solution / Scope.**

- **Format:** one widget per block, indented by nesting, one property per line, properties in registry order, resources sorted by kind then ID, images as size and SHA-256 (not bytes), strings quoted with escapes. Stable: loading and dumping twice gives identical text.
- **Round trip:** `chassis undump` turns the text back into the binary file (so the text can also be the merge working format).
- **Library:** the conversion lives in `pushrod` (`form::text`) so other tools can use it.

**Acceptance Criteria.**

- Dumping the same file twice gives identical text
- Changing one property changes exactly one line
- Dump and undump round-trip every test fixture exactly
- The fuzz targets from Pushrod #461 cover the text format too

**Parallelism / Dependencies.** Not parallelizable. Depends on: Pushrod 6.3 [#62](https://github.com/KenSuenobu/rust-pushrod/issues/62) Form file format (binary, versioned); Pushrod 6.5 [#64](https://github.com/KenSuenobu/rust-pushrod/issues/64) Form writer: save a widget subtree as a form file; Chassis 6.5 ([#167](https://github.com/KenSuenobu/rust-pushrod/issues/167)) Command-line generator.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/working-in-a-team.md` ("Working in a team", Chassis group, new) and `pushrod-docs/docs/chassis/cli.md` (update).

**Epic grouping.** Epic 12: Team-friendly project files. Complexity: **M**. Affected modules: `src/form/text.rs` (new), `chassis/src/cli/dump.rs` (new), `pushrod-docs`.

**Sketch.**

```
form main_form "Contacts" 640x480 layout=column spacing=8
  label name_label text=@str.NAME_LABEL
  text_field name_field width=240 max_length=64
  button save_button text="Save" default=true on.clicked=on_save_clicked
image ICON_APP 32x32 sha256=9f2c…
```

### 12.2: Git diff driver for resource files ([#826](https://github.com/KenSuenobu/rust-pushrod/issues/826))

*Issue [#826](https://github.com/KenSuenobu/rust-pushrod/issues/826) `chassis: [12.2] Git diff driver for resource files` · Chassis v3, phase V3.2 (Teams and components) · MVP*

**Problem Statement.** Code review of a pull request that changes a form shows nothing useful today.

**Solution / Scope.** Git's `diff` attribute can name a driver whose `textconv` command turns a binary file into text before diffing (source: gitattributes documentation).

- **`.gitattributes`:** `*.prsc diff=prsc merge=prsc`, written by new projects (2.2, 6.4) and by `chassis git-setup` for existing ones.
- **Config:** `chassis git-setup` adds `diff.prsc.textconv = chassis dump` (and the merge driver from 12.3) to the repository's `.git/config`; it prints the commands instead with `--print`, for people who prefer to do it themselves.
- **Hosted review:** document that GitHub and similar sites don't run local diff drivers, and offer a CI job (12.5) that posts the text diff as a pull request comment.

**Acceptance Criteria.**

- After `chassis git-setup`, `git diff` on a changed resource file shows text
- New projects get the `.gitattributes` line
- `--print` shows the commands without changing anything

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files; Chassis 2.10 ([#219](https://github.com/KenSuenobu/rust-pushrod/issues/219)) Source control status.

**Technical Stack.** Rust, git

**Documentation.** `pushrod-docs/docs/chassis/working-in-a-team.md` (update).

**Epic grouping.** Epic 12: Team-friendly project files. Complexity: **S**. Affected modules: `chassis/src/cli/git_setup.rs` (new), `chassis/src/project/new.rs`, `pushrod-docs`.

**Sketch.**

```diff
   text_field name_field width=240 max_length=64
-  button save_button text="Save" default=true on.clicked=on_save_clicked
+  button save_button text="Save changes" default=true on.clicked=on_save_clicked
```

### 12.3: Three-way structural merge of resource files ([#827](https://github.com/KenSuenobu/rust-pushrod/issues/827))

*Issue [#827](https://github.com/KenSuenobu/rust-pushrod/issues/827) `chassis: [12.3] Three-way structural merge of resource files` · Chassis v3, phase V3.2 (Teams and components) · MVP*

**Problem Statement.** Line-based merging of the text form would still produce broken files (a widget moved on one side and edited on the other). Without a merge, a team can't work on forms in parallel.

**Solution / Scope.**

- **Git merge driver:** `merge.prsc.driver = chassis merge %O %A %B` (base, ours, theirs), installed by 12.2.
- **Structure:** match widgets by ID, then name; resources by kind and ID. Per property: unchanged on one side takes the other side's value; changed the same way on both is fine; changed differently is a conflict.
- **Tree changes:** a widget added on both sides is kept twice with the second renamed (`name_2`) and reported; deleted on one side and edited on the other is a conflict; moved to different parents is a conflict; sibling order merges when only one side reordered.
- **Result:** a clean merge writes the binary file and exits 0. With conflicts, it writes the merged file with "ours" values plus a conflict record in a sidecar (`.prsc.conflicts`, JSON) and exits 1, so git marks the file conflicted and Chassis can resolve it (12.4).

**Acceptance Criteria.**

- Two branches changing different properties of the same widget merge cleanly
- Two branches adding different widgets to the same layout merge with both kept
- Conflicting edits are recorded and git reports a conflict
- Merging is tested on generated pairs of changes (property, add, delete, move, reorder) for both orders of the branches

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files.

**Technical Stack.** Rust, Pushrod, git

**Documentation.** `pushrod-docs/docs/chassis/working-in-a-team.md` (update).

**Epic grouping.** Epic 12: Team-friendly project files. Complexity: **L**. Affected modules: `src/form/merge.rs` (new), `chassis/src/cli/merge.rs` (new), `pushrod-docs`.

**Sketch.**

```mermaid
flowchart LR
  B["base"] --> O["ours: save_button.text = 'Save changes'"]
  B --> T["theirs: save_button.width = 120"]
  O --> M["merged: text = 'Save changes', width = 120"]
  T --> M
```

### 12.4: Conflict editor in Chassis ([#828](https://github.com/KenSuenobu/rust-pushrod/issues/828))

*Issue [#828](https://github.com/KenSuenobu/rust-pushrod/issues/828) `chassis: [12.4] Conflict editor in Chassis` · Chassis v3, phase V3.2 (Teams and components)*

**Problem Statement.** A conflict record in JSON is accurate but unpleasant to resolve by hand.

**Solution / Scope.**

- **Opening** a project whose resource file has a `.conflicts` sidecar shows a banner: "3 conflicts from a merge" with Resolve.
- **Conflict view:** a list of conflicts; for each, the base, ours, and theirs values, and small renders of the form on each side with the widget outlined. Choose ours, theirs, or edit the value; tree conflicts (delete vs edit, moved) offer the matching choices.
- **Finish:** writes the resolved file, deletes the sidecar, and (if the source control integration 2.10 is present) marks the file resolved with `git add`.

**Acceptance Criteria.**

- A merge conflict from 12.3 opens in the conflict view
- Every kind of conflict can be resolved
- Finishing leaves a valid file and no sidecar, and the file is marked resolved

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [12.3](#123-three-way-structural-merge-of-resource-files) Three-way structural merge of resource files; Chassis 2.10 ([#219](https://github.com/KenSuenobu/rust-pushrod/issues/219)) Source control status.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/working-in-a-team.md` (update). Screenshots: `chassis-merge-conflicts`.

**Epic grouping.** Epic 12: Team-friendly project files. Complexity: **M**. Affected modules: `chassis/src/vcs/conflicts.rs` (new), `pushrod-docs`.

**Sketch.**

```
Conflict 1 of 3 · save_button.text
  base   "Save"        ours  "Save changes"      theirs  "Store"
  ( ) ours   ( ) theirs   (•) other: [Save contact     ]        [Apply]
```

### 12.5: `chassis check`: validate a project in CI ([#829](https://github.com/KenSuenobu/rust-pushrod/issues/829))

*Issue [#829](https://github.com/KenSuenobu/rust-pushrod/issues/829) `chassis: [12.5] `chassis check`: validate a project in CI` · Chassis v3, phase V3.2 (Teams and components) · MVP*

**Problem Statement.** Problems Chassis would show in the error list (6.3) can be merged without anyone opening Chassis.

**Solution / Scope.**

- **Checks** (each can be turned off or made a warning in `chassis.toml`):
  - handlers referenced by forms exist in code, and generated handlers aren't orphaned;
  - every resource ID used in forms and code exists, and unused resources are reported;
  - widget names are valid and unique (4.4);
  - accessibility and usability checks from 3.11;
  - every string has a translation in each configured language (2.9);
  - the resource file loads and round-trips (12.1).
- **Output:** human-readable by default; `--format json` and `--format github` (workflow annotations); exit code 1 on errors.
- **CI recipe:** a documented GitHub Actions job that runs `chassis check` and posts the 12.2 text diff of changed resource files as a pull request comment.

**Acceptance Criteria.**

- A missing handler, a dangling ID, and an untranslated string are each reported with the file and widget
- `--format github` produces annotations
- Each check can be disabled or downgraded in `chassis.toml`
- The documented CI job runs on the sample project

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files; Chassis 3.11 ([#221](https://github.com/KenSuenobu/rust-pushrod/issues/221)) Accessibility and usability checks; Chassis 2.9 ([#218](https://github.com/KenSuenobu/rust-pushrod/issues/218)) Localization; Chassis 6.3 ([#204](https://github.com/KenSuenobu/rust-pushrod/issues/204)) Error list.

**Technical Stack.** Rust

**Documentation.** `pushrod-docs/docs/chassis/cli.md` (update) and `pushrod-docs/docs/chassis/working-in-a-team.md` (update).

**Epic grouping.** Epic 12: Team-friendly project files. Complexity: **M**. Affected modules: `chassis/src/cli/check.rs` (new), `pushrod-docs`.

**Sketch.**

```
$ chassis check
error  main_form/save_button: handler on_save_clicked not found in src/handlers.rs
warn   resources: image OLD_LOGO is never used
error  strings/fr: 4 strings missing a translation
2 errors, 1 warning
```

### 12.6: Visual diff: compare two versions of a form ([#830](https://github.com/KenSuenobu/rust-pushrod/issues/830))

*Issue [#830](https://github.com/KenSuenobu/rust-pushrod/issues/830) `chassis: [12.6] Visual diff: compare two versions of a form` · Chassis v3, phase V3.2 (Teams and components)*

**Problem Statement.** A text diff says what changed; a form is easier to review by looking at it.

**Solution / Scope.**

- **Compare with:** the last commit, a branch, or any commit (from the source control integration, 2.10).
- **View:** the two renders side by side (or overlaid with a slider), with added widgets outlined in green, removed in red, and changed in blue (outline only, per the design philosophy); a list of changes beside it; clicking a change selects the widget.
- **Also from the CLI:** `chassis diff-image <rev> <form>` writes a PNG of the comparison, for review comments.

**Acceptance Criteria.**

- Comparing with the last commit shows both versions and marks added, removed, and changed widgets
- Clicking a change selects the widget
- The CLI writes a PNG

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files; Chassis 2.10 ([#219](https://github.com/KenSuenobu/rust-pushrod/issues/219)) Source control status.

**Technical Stack.** Rust, Pushrod, git

**Documentation.** `pushrod-docs/docs/chassis/working-in-a-team.md` (update). Screenshots: `chassis-visual-diff`.

**Epic grouping.** Epic 12: Team-friendly project files. Complexity: **M**. Affected modules: `chassis/src/vcs/visual_diff.rs` (new), `pushrod-docs`.

**Sketch.**

```
┌ HEAD~1 ──────────────┐ ┌ working copy ─────────┐
│ Name  [__________]   │ │ Name  [__________]    │
│ [ Save ]             │ │ Email [__________] +  │
└──────────────────────┘ │ [ Save changes ]   ~  │
                         └───────────────────────┘
```

### 12.7: Diff view ([#831](https://github.com/KenSuenobu/rust-pushrod/issues/831))

*Issue [#831](https://github.com/KenSuenobu/rust-pushrod/issues/831) `chassis: [12.7] Diff view` · Chassis v3, phase V3.2 (Teams and components)*

**Problem Statement.** Source control status (2.10), the text form of resource files (12.1), and the assistant's review mode (9.7) all need to show changes.

**Solution / Scope.**

- **Diff engine:** line diff with word-level highlights within changed lines (the `similar` crate).
- **Views:** side by side (with synchronized scrolling) and inline; changed regions in flat colors with markers in the gutter; next and previous change.
- **API** for other parts of Chassis: `DiffView::new(left, right, language)`.

**Acceptance Criteria.**

- Side-by-side and inline views show line and word changes
- Scrolling stays in sync
- Next and previous change navigate

**Parallelism / Dependencies.** Parallelizable. Depends on: Pushrod 11.2 [#143](https://github.com/KenSuenobu/rust-pushrod/issues/143) Chassis: Code editor view: gutter, visible-line rendering, caret.

**Technical Stack.** Rust, `similar`

**Documentation.** `pushrod-docs/docs/chassis/code.md` (update).

**Epic grouping.** Epic 12: Team-friendly project files. Complexity: **M**. Affected modules: `chassis-code-editor/src/diff.rs` (new), `pushrod-docs`.

**Sketch.**

```
 42 │ let name = ui.text(NAME);      │ 42 │ let name = ui.text(NAME).trim();
-43 │ if name.is_empty() { return; } │+43 │ if name.is_empty() { return show_error(); }
```

## Epic 13: Reusable components ([#806](https://github.com/KenSuenobu/rust-pushrod/issues/806))

Third-party widgets drawn on the canvas, reusable frames, non-visual components, a design-time API for widget authors, and a component manager.

**Problem.** Chassis 3.2 promises that a widget library added to the project appears in the palette, but Chassis is a compiled program and can't draw widgets from a crate it wasn't built with. There is also no way to reuse a group of widgets across forms, no place for components that have no visual part (timers, data sources), and no way for a widget author to tell Chassis how to present their widgets.

**Scope.** A **design host**: a small program Chassis builds per project that links the project's widget libraries and draws them for the designer, the way Delphi loads design-time packages. Then frames (reusable form fragments), a component tray for non-visual components, a design-time API that widget libraries implement, and a component manager that adds widget libraries from crates.io.

```mermaid
flowchart LR
  CH["Chassis (UI)"] -- "render, hit-test, properties" --> DH["design host (built per project)"]
  DH --- WL["pushrod-widgets + project's widget libraries"]
  CM["Component manager"] -- "cargo add" --> TOML["Cargo.toml"] --> DH
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas-832) ([#832](https://github.com/KenSuenobu/rust-pushrod/issues/832)) | Design host: draw the project's own widget libraries on the canvas | Chassis builds and runs a per-project design host that links the project's widget libraries, so their widgets appear in the palette and on the canvas. | `architecture`, `chassis`, `chassis-v3`, `designer`, `size/L` | N | Y | V3.2 | L | `chassis-design-host/` (new crate), `chassis/src/designer/host.rs` (new), `chassis/src/palette/`, `pushrod-docs` |
| [13.2](#132-frames-reusable-form-fragments-833) ([#833](https://github.com/KenSuenobu/rust-pushrod/issues/833)) | Frames: reusable form fragments | Design a group of widgets once as a frame and place it on any form; Chassis generates it as a composite widget. | `chassis`, `chassis-v3`, `designer`, `forms`, `size/L` | N | Y | V3.2 | L | `chassis/src/designer/frames.rs` (new), `chassis/src/codegen/frames.rs` (new), `src/form/`, `pushrod-docs` |
| [13.3](#133-non-visual-components-and-the-component-tray-834) ([#834](https://github.com/KenSuenobu/rust-pushrod/issues/834)) | Non-visual components and the component tray | Place components that have no visual part on a form, shown in a tray under the design surface and configured in the inspector. | `chassis`, `chassis-v3`, `designer`, `forms`, `size/M` | N | N | V3.2 | M | `src/component.rs` (new), `src/form/`, `chassis/src/designer/tray.rs` (new), `pushrod-docs` |
| [13.4](#134-standard-non-visual-components-835) ([#835](https://github.com/KenSuenobu/rust-pushrod/issues/835)) | Standard non-visual components | Timer, action list, file and message dialogs, and a settings store, ready to place on any form. | `chassis`, `chassis-v3`, `forms`, `size/M` | Y | N | V3.2 | M | `pushrod-widgets/src/components/` (new), `pushrod-docs` |
| [13.5](#135-design-time-api-for-widget-libraries-836) ([#836](https://github.com/KenSuenobu/rust-pushrod/issues/836)) | Design-time API for widget libraries | Widget authors describe how Chassis should present their widgets: palette icon and category, default size, property categories, help, and context-menu commands. | `api`, `chassis`, `chassis-v3`, `extensibility`, `size/M` | Y | Y | V3.2 | M | `src/design.rs` (new), `pushrod-widgets/src/`, `chassis/src/palette/`, `chassis/src/inspector/`, `pushrod-docs` |
| [13.6](#136-custom-property-editors-and-component-editors-837) ([#837](https://github.com/KenSuenobu/rust-pushrod/issues/837)) | Custom property editors and component editors | Widget libraries can supply their own inspector editors for a property and an editor dialog for the whole widget. | `chassis`, `chassis-v3`, `extensibility`, `inspector`, `size/M` | Y | N | V3.2 | M | `chassis/src/inspector/custom_editors.rs` (new), `chassis-design-host/`, `pushrod-docs` |
| [13.7](#137-component-manager-add-widget-libraries-from-cratesio-838) ([#838](https://github.com/KenSuenobu/rust-pushrod/issues/838)) | Component manager: add widget libraries from crates.io | Search for Pushrod widget libraries, add, update, or remove them, and see them in the palette. | `build`, `chassis`, `chassis-v3`, `extensibility`, `size/M` | Y | N | V3.2 | M | `chassis/src/components/manager.rs` (new), `pushrod-docs` |

### 13.1: Design host: draw the project's own widget libraries on the canvas ([#832](https://github.com/KenSuenobu/rust-pushrod/issues/832))

*Issue [#832](https://github.com/KenSuenobu/rust-pushrod/issues/832) `chassis: [13.1] Design host: draw the project's own widget libraries on the canvas` · Chassis v3, phase V3.2 (Teams and components) · MVP*

**Problem Statement.** Rust has no stable ABI for loading arbitrary crates at run time, so Chassis can only show widget types compiled into Chassis itself. A widget library added to the project (Pushrod 1.22) never reaches the palette, which breaks the acceptance criterion of 3.2.

**Solution / Scope.**

- **`chassis-design-host`:** a small binary template. For each project, Chassis generates `target/chassis/design-host/` (a crate that depends on `chassis-design-host` and on the same widget libraries, versions, and features as the project) and builds it with `cargo build` (cached; rebuilt only when dependencies change).
- **Protocol:** the host registers every widget type with the registry and answers Chassis over a local pipe: `list_types` (with design-time metadata, 13.5), `create`, `set_property`, `layout`, `render` (returns RGBA pixels for a widget subtree at a scale), and `hit_test`.
- **Chassis** draws built-in types itself (fast path) and third-party types through the host, compositing the host's pixels into the canvas; a type the host can't load shows as a labelled placeholder box.
- **Failure handling:** if the host fails to build, the palette shows the error with a link to the build output, and the form still opens with placeholders.

**Acceptance Criteria.**

- Adding a widget library crate to the project makes its widgets appear in the palette after the host builds
- A third-party widget can be placed, moved, resized, and edited like a built-in one, and renders correctly
- A host build failure is reported and the form opens with placeholders
- The host is rebuilt only when the project's dependencies change

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis 3.2 ([#179](https://github.com/KenSuenobu/rust-pushrod/issues/179)) Widget palette; Pushrod 1.22 [#131](https://github.com/KenSuenobu/rust-pushrod/issues/131) Widget libraries: extend or replace pushrod-widgets; Pushrod 6.1 [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) Widget registry and factory.

**Technical Stack.** Rust, Pushrod, Cargo

**Documentation.** `pushrod-docs/docs/chassis/widget-libraries.md` ("Using widget libraries", Chassis group, new).

**Epic grouping.** Epic 13: Reusable components. Complexity: **L**. Affected modules: `chassis-design-host/` (new crate), `chassis/src/designer/host.rs` (new), `chassis/src/palette/`, `pushrod-docs`.

**Sketch.**

```mermaid
sequenceDiagram
  participant C as Chassis
  participant H as design host
  C->>H: list_types
  H-->>C: [acme::Gauge, acme::Sparkline, …]
  C->>H: create acme::Gauge {value: 40}
  C->>H: render id=7 scale=1.0
  H-->>C: 120×120 RGBA
```

### 13.2: Frames: reusable form fragments ([#833](https://github.com/KenSuenobu/rust-pushrod/issues/833))

*Issue [#833](https://github.com/KenSuenobu/rust-pushrod/issues/833) `chassis: [13.2] Frames: reusable form fragments` · Chassis v3, phase V3.2 (Teams and components) · MVP*

**Problem Statement.** The same address block or toolbar row gets rebuilt on every form, and fixing it means fixing every copy. Delphi's frames solve this: a frame is a container designed like a form, nested in forms or other frames, and saved on the palette for reuse.

**Solution / Scope.**

- **New Frame** (Form menu): a frame is designed exactly like a form, without a window. It has its own events and handlers.
- **Placing:** frames appear in a "Frames" palette section; dropping one adds a frame instance. Instances can be nested (a frame in a frame), never recursively (checked).
- **Overrides:** an instance can change properties of the frame's widgets (text, enabled, visible); overridden values are marked in the inspector and can be reset. Structural changes happen in the frame itself and appear in every instance.
- **Code:** each frame becomes a composite widget type (Pushrod's composites) with typed accessors for its parts, generated by 6.1's rules; handlers live in the frame's own handler file and receive the instance.
- **Form file:** frame definitions and instances are stored in the resource file (Pushrod form format version bump, with a loader that understands instances).
- **Relation to form inheritance (3.10):** inheritance is "this form is like that form"; frames are "this form contains that part". They share the override storage.

**Acceptance Criteria.**

- A frame designed once can be placed on two forms, and a change to the frame appears in both
- Instance overrides are kept, marked, and resettable
- Recursive nesting is refused
- Generated code compiles and each instance's handlers receive the right instance

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas; Chassis 3.10 ([#220](https://github.com/KenSuenobu/rust-pushrod/issues/220)) Visual form inheritance; Chassis 6.1 ([#165](https://github.com/KenSuenobu/rust-pushrod/issues/165)) Code generation rules; Pushrod 6.3 [#62](https://github.com/KenSuenobu/rust-pushrod/issues/62) Form file format (binary, versioned).

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/frames.md` ("Frames", Chassis group, new). Screenshots: `chassis-frame-design`, `chassis-frame-instance`.

**Epic grouping.** Epic 13: Reusable components. Complexity: **L**. Affected modules: `chassis/src/designer/frames.rs` (new), `chassis/src/codegen/frames.rs` (new), `src/form/`, `pushrod-docs`.

**Sketch.**

```
Palette ▸ Frames            main_form
  ▣ address_frame           ┌ Shipping ───────────────┐
  ▣ toolbar_frame           │ ▣ address_frame         │  ← instance; "Street" label overridden
                            └─────────────────────────┘
```

### 13.3: Non-visual components and the component tray ([#834](https://github.com/KenSuenobu/rust-pushrod/issues/834))

*Issue [#834](https://github.com/KenSuenobu/rust-pushrod/issues/834) `chassis: [13.3] Non-visual components and the component tray` · Chassis v3, phase V3.2 (Teams and components)*

**Problem Statement.** Timers, action lists, dialogs, and data sources belong to a form but aren't widgets. Today they must be written by hand in code, invisible to the designer and the inspector.

**Solution / Scope.**

- **Pushrod:** a `Component` trait (name, properties through the same introspection as widgets, events, `start`/`stop` with the form's lifetime) and a component registry beside the widget registry; forms store components alongside widgets.
- **Chassis:** a tray strip under the design surface showing each component as an icon and name; components come from a "Components" palette section; selecting one shows it in the inspector, including its events, with handlers created as for widgets.
- **Code generation:** components are created when the form loads, with typed accessors.

**Acceptance Criteria.**

- A component placed on a form appears in the tray and the inspector
- Its events get handlers like a widget's
- Components are saved in the form and created at load time
- Third-party components work through the design host

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas; Pushrod 6.1 [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) Widget registry and factory; Pushrod 6.3 [#62](https://github.com/KenSuenobu/rust-pushrod/issues/62) Form file format (binary, versioned).

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/components.md` ("Components", Chassis group, new). Screenshots: `chassis-component-tray`.

**Epic grouping.** Epic 13: Reusable components. Complexity: **M**. Affected modules: `src/component.rs` (new), `src/form/`, `chassis/src/designer/tray.rs` (new), `pushrod-docs`.

**Sketch.**

```
┌ design surface ──────────────────────────┐
│ …                                        │
├ components ──────────────────────────────┤
│ ⏱ refresh_timer   ⚑ actions   🗄 contacts_db │
└──────────────────────────────────────────┘
```

### 13.4: Standard non-visual components ([#835](https://github.com/KenSuenobu/rust-pushrod/issues/835))

*Issue [#835](https://github.com/KenSuenobu/rust-pushrod/issues/835) `chassis: [13.4] Standard non-visual components` · Chassis v3, phase V3.2 (Teams and components)*

**Problem Statement.** The tray is only useful with components in it.

**Solution / Scope.**

- **Timer:** interval, enabled, single-shot; event `tick`.
- **Action list:** named actions with text, shortcut, icon, enabled, and checked (Pushrod actions, #97), bindable to buttons and menu items from the inspector.
- **File dialog and message dialog:** properties for title, filters, buttons; a method to show; events for the result.
- **Settings store:** typed settings saved to the platform's config directory; properties bound to widgets (4.6).

**Acceptance Criteria.**

- Each component can be placed, configured, and used from handlers in the sample project
- Action list entries bind to buttons and menu items and enable or disable them together
- Each has a Showcase page

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [13.3](#133-non-visual-components-and-the-component-tray) Non-visual components and the component tray; Pushrod #97 (actions).

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/components.md` (update) and a page per component in `pushrod-docs/docs/widgets/`.

**Epic grouping.** Epic 13: Reusable components. Complexity: **M**. Affected modules: `pushrod-widgets/src/components/` (new), `pushrod-docs`.

**Sketch.**

```
actions: [save: "Save" Ctrl+S 💾] [delete: "Delete" Del] [refresh: "Refresh" F5]
  └─ bound to: save_button, File ▸ Save, toolbar ▸ save
```

### 13.5: Design-time API for widget libraries ([#836](https://github.com/KenSuenobu/rust-pushrod/issues/836))

*Issue [#836](https://github.com/KenSuenobu/rust-pushrod/issues/836) `chassis: [13.5] Design-time API for widget libraries` · Chassis v3, phase V3.2 (Teams and components) · MVP*

**Problem Statement.** Chassis presents every widget the same way. A third-party gauge appears with no icon, a default size of zero, and an unsorted list of properties.

**Solution / Scope.**

- **`DesignInfo`** (in `pushrod`, implemented per widget type and registered with the registry): palette icon (an image resource or a built-in glyph), category, display name, default size, property categories and order, properties hidden from the inspector, a help URL (F1, 16.4), and a list of **verbs** (context-menu commands that run design-time code through the design host, such as "Edit items...").
- **Defaults** when a widget provides nothing: derived from the registry, so existing libraries keep working.
- **`pushrod-widgets` and `pushrod-extra-widgets`** implement it for every widget, which also improves the built-in palette.

**Acceptance Criteria.**

- A third-party widget's icon, category, default size, and property grouping appear in Chassis
- Verbs appear in the widget's context menu and run
- Widgets without `DesignInfo` still work with defaults
- All built-in widgets provide `DesignInfo`

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas; Pushrod 6.2 [#61](https://github.com/KenSuenobu/rust-pushrod/issues/61) Property introspection: list, get, and set widget properties.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/guides/writing-widgets.md` ("Writing widgets", Guides, update: a "Design-time support" section).

**Epic grouping.** Epic 13: Reusable components. Complexity: **M**. Affected modules: `src/design.rs` (new), `pushrod-widgets/src/`, `chassis/src/palette/`, `chassis/src/inspector/`, `pushrod-docs`.

**Sketch.**

```rust
impl DesignInfo for Gauge {
    fn palette(&self) -> Palette { Palette::new("Gauge").category("Instruments").icon(Glyph::Dial) }
    fn default_size(&self) -> Size { size(120, 120) }
    fn verbs(&self) -> &[Verb] { &[Verb::new("set_range", "Set range...")] }
}
```

### 13.6: Custom property editors and component editors ([#837](https://github.com/KenSuenobu/rust-pushrod/issues/837))

*Issue [#837](https://github.com/KenSuenobu/rust-pushrod/issues/837) `chassis: [13.6] Custom property editors and component editors` · Chassis v3, phase V3.2 (Teams and components)*

**Problem Statement.** Some properties need more than a text box: a gauge's color bands, a chart's series. Without custom editors, widget authors can't make their widgets pleasant to design with.

**Solution / Scope.**

- **Property editors:** a widget library registers an editor for a property type or a specific property; the editor is a Pushrod form shipped by the library, shown in the inspector's value cell or in a popover (extra-widgets 1.3), run inside the design host, with its result sent back as a property edit.
- **Component editors:** double-clicking the widget (or a verb) opens the library's editor dialog for the whole widget; changes come back as one undoable edit.
- **Sandboxing:** editors run in the design host process, never in Chassis.

**Acceptance Criteria.**

- A sample widget library's custom color-band editor works in the inspector
- A component editor dialog opens on double-click, and its changes undo as one step
- A crashing editor doesn't crash Chassis

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [13.5](#135-design-time-api-for-widget-libraries) Design-time API for widget libraries; Extra widgets 1.3 [#254](https://github.com/KenSuenobu/rust-pushrod/issues/254) Popover: a floating panel anchored to a control; Chassis 4.3 ([#188](https://github.com/KenSuenobu/rust-pushrod/issues/188)) Typed property editors.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/guides/writing-widgets.md` (update).

**Epic grouping.** Epic 13: Reusable components. Complexity: **M**. Affected modules: `chassis/src/inspector/custom_editors.rs` (new), `chassis-design-host/`, `pushrod-docs`.

**Sketch.**

```
Inspector · gauge1
  bands   [■■■□ 3 bands ▾]  ← custom editor (popover)
```

### 13.7: Component manager: add widget libraries from crates.io ([#838](https://github.com/KenSuenobu/rust-pushrod/issues/838))

*Issue [#838](https://github.com/KenSuenobu/rust-pushrod/issues/838) `chassis: [13.7] Component manager: add widget libraries from crates.io` · Chassis v3, phase V3.2 (Teams and components)*

**Problem Statement.** Finding and installing widget libraries means leaving Chassis and editing `Cargo.toml` by hand.

**Solution / Scope.**

- **Discovery:** search crates.io for crates with the `pushrod-widgets` keyword (documented as the convention for widget libraries), showing name, description, version, downloads, and license.
- **Install:** `cargo add` with a chosen version; the design host rebuilds (13.1) and the palette updates. Update and Remove the same way.
- **Trust:** before adding, show that building a crate runs its build script and macros, link to its repository, and require confirmation (a setting can skip it for crates already in `Cargo.lock`).
- **Offline:** without network access, show only installed libraries.

**Acceptance Criteria.**

- Searching finds crates with the keyword
- Adding one updates `Cargo.toml`, rebuilds the host, and adds its widgets to the palette
- The trust prompt appears before a new crate is added
- Works offline for installed libraries

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas; Chassis [16.2](#162-cargotoml-editor-dependencies-and-features) Cargo.toml editor: dependencies and features.

**Technical Stack.** Rust, Cargo, crates.io API

**Documentation.** `pushrod-docs/docs/chassis/widget-libraries.md` (update) and `pushrod-docs/docs/guides/writing-widgets.md` (update: publishing a widget library).

**Epic grouping.** Epic 13: Reusable components. Complexity: **M**. Affected modules: `chassis/src/components/manager.rs` (new), `pushrod-docs`.

**Sketch.**

```
Components ▸ Search crates.io: [gauge        ]
  acme-gauges  0.3.1  Dial and bar gauges for Pushrod   Apache-2.0  [Add]
  pushrod-charts 1.2.0 Line, bar, and pie charts          MIT       [Installed ✓]
```

## Epic 14: Data and reports ([#807](https://github.com/KenSuenobu/rust-pushrod/issues/807))

Connect forms to databases and files, bind lists, tables, and fields to the data, and produce printable reports.

**Problem.** Business applications are mostly forms over data. Chassis can bind properties to the application state (4.6), but connecting to a database, showing query results in a table, editing them, and printing a report are all left to hand-written code.

**Scope.** Data source components (13.3) for SQLite, PostgreSQL, and MySQL through `sqlx`, and for serde files; a background bridge so queries never block the UI; a query designer that generates typed code; data-aware binding for lists, tables, the data grid, and fields, with master–detail; and a banded report designer that exports PDF.

```mermaid
flowchart LR
  DS["data source (sqlx / serde)"] -- "worker thread" --> BR["UI bridge (posts results)"]
  BR --> BIND["bindings"] --> W["list · table · data grid · fields"]
  W -- "edits" --> BIND --> DS
  DS --> RPT["report designer → PDF"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [14.1](#141-background-work-bridge-run-tasks-off-the-ui-thread-and-post-results-back-839) ([#839](https://github.com/KenSuenobu/rust-pushrod/issues/839)) | Background work bridge: run tasks off the UI thread and post results back | A Pushrod API for running work on another thread and delivering results to the UI thread safely. | `chassis`, `chassis-v3`, `core`, `size/M` | N | N | V3.3 | M | `src/task.rs` (new), `src/engine.rs`, `pushrod-sdl2/src/backend.rs`, `pushrod-docs` |
| [14.2](#142-data-source-components-databases-and-files-840) ([#840](https://github.com/KenSuenobu/rust-pushrod/issues/840)) | Data source components: databases and files | Components that connect to SQLite, PostgreSQL, or MySQL through `sqlx`, or read and write JSON, TOML, or CSV through serde. | `chassis`, `chassis-v3`, `data`, `forms`, `size/M` | N | N | V3.3 | M | `pushrod-data/` (new crate), `chassis/src/data/`, `pushrod-docs` |
| [14.3](#143-query-designer-sql-to-typed-rust-841) ([#841](https://github.com/KenSuenobu/rust-pushrod/issues/841)) | Query designer: SQL to typed Rust | Write a query, run it against the database, and generate a typed row struct and query function. | `chassis`, `chassis-v3`, `codegen`, `data`, `size/M` | Y | N | V3.3 | M | `chassis/src/data/query_designer.rs` (new), `chassis/src/codegen/data.rs` (new), `pushrod-docs` |
| [14.4](#144-data-aware-binding-lists-tables-the-data-grid-and-fields-842) ([#842](https://github.com/KenSuenobu/rust-pushrod/issues/842)) | Data-aware binding: lists, tables, the data grid, and fields | Bind a list, table, data grid, or a set of fields to a data source; edits write back; master–detail forms are one setting. | `chassis`, `chassis-v3`, `data`, `inspector`, `size/L` | N | N | V3.3 | L | `pushrod-data/src/binding.rs` (new), `chassis/src/inspector/bindings.rs`, `pushrod-docs` |
| [14.5](#145-report-designer-banded-reports-843) ([#843](https://github.com/KenSuenobu/rust-pushrod/issues/843)) | Report designer: banded reports | Design printable reports with header, group, detail, and footer bands, bound to a data source, with a preview. | `chassis`, `chassis-v3`, `data`, `designer`, `size/L` | Y | N | V3.3 | L | `pushrod-reports/` (new crate), `chassis/src/reports/` (new), `pushrod-docs` |
| [14.6](#146-report-output-pdf-export-and-printing-844) ([#844](https://github.com/KenSuenobu/rust-pushrod/issues/844)) | Report output: PDF export and printing | Export a report to PDF, and print it through the operating system. | `chassis`, `chassis-v3`, `data`, `platform`, `size/M` | Y | N | V3.3 | M | `pushrod-reports/src/pdf.rs` (new), `pushrod-docs` |

### 14.1: Background work bridge: run tasks off the UI thread and post results back ([#839](https://github.com/KenSuenobu/rust-pushrod/issues/839))

*Issue [#839](https://github.com/KenSuenobu/rust-pushrod/issues/839) `chassis: [14.1] Background work bridge: run tasks off the UI thread and post results back` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** Database queries, file loading, and network calls block the event loop if run in a handler. Pushrod's backend can wake the loop, but there is no public, safe way for a handler to start work and get the result back on the UI thread.

**Solution / Scope.**

- **`ui.spawn(task, on_done)`:** runs `task` on a worker pool (or a Tokio runtime when the `tokio` feature is on, which `sqlx` needs), then calls `on_done(state, ui, result)` on the UI thread, waking the loop.
- **Cancellation:** a handle to cancel; results for closed forms are dropped.
- **Progress:** tasks can post progress updates (for progress bars).
- **Engine event** for started, finished, failed, per the event rule (Pushrod 9.10).

**Acceptance Criteria.**

- A handler starts a slow task, the UI stays responsive, and `on_done` runs on the UI thread
- Cancelling drops the result
- Progress updates arrive in order
- Works with and without the `tokio` feature

**Parallelism / Dependencies.** Not parallelizable. Depends on: none.

**Technical Stack.** Rust, Pushrod, optional Tokio

**Documentation.** `pushrod-docs/docs/guides/background-work.md` ("Background work", Guides, new).

**Epic grouping.** Epic 14: Data and reports. Complexity: **M**. Affected modules: `src/task.rs` (new), `src/engine.rs`, `pushrod-sdl2/src/backend.rs`, `pushrod-docs`.

**Sketch.**

```rust
ui.spawn(async move { db.fetch_contacts().await }, |state, ui, rows| {
    state.contacts = rows?; ui.invalidate(ids::CONTACT_LIST); Ok(())
});
```

### 14.2: Data source components: databases and files ([#840](https://github.com/KenSuenobu/rust-pushrod/issues/840))

*Issue [#840](https://github.com/KenSuenobu/rust-pushrod/issues/840) `chassis: [14.2] Data source components: databases and files` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** There is nothing to bind to without a data source.

**Solution / Scope.** `sqlx` is an async SQL toolkit for PostgreSQL, MySQL, and SQLite with optional compile-time-checked queries and no DSL (source: sqlx documentation).

- **`pushrod-data` crate:** `DatabaseSource` (driver, connection string, pool size) and `FileSource` (path, format, the Rust type it holds), both non-visual components (13.3).
- **Secrets:** connection strings may reference environment variables (`$DATABASE_URL`) and never store passwords in the resource file; Chassis warns if a literal password is entered.
- **Test connection** button in the inspector.
- **Runs through** the background bridge (14.1).

**Acceptance Criteria.**

- A SQLite and a PostgreSQL source can be placed, configured, and tested from Chassis
- A JSON file source loads into a typed `Vec<T>`
- A password typed into a connection string triggers a warning and isn't saved by default

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis [14.1](#141-background-work-bridge-run-tasks-off-the-ui-thread-and-post-results-back) Background work bridge: run tasks off the UI thread and post results back; Chassis [13.3](#133-non-visual-components-and-the-component-tray) Non-visual components and the component tray.

**Technical Stack.** Rust, sqlx, serde

**Documentation.** `pushrod-docs/docs/chassis/data.md` ("Data", Chassis group, new). Screenshots: `chassis-data-source`.

**Epic grouping.** Epic 14: Data and reports. Complexity: **M**. Affected modules: `pushrod-data/` (new crate), `chassis/src/data/`, `pushrod-docs`.

**Sketch.**

```
Inspector · contacts_db (DatabaseSource)
  driver      PostgreSQL ▾
  connection  $DATABASE_URL           [Test connection ✓ 12 ms]
```

### 14.3: Query designer: SQL to typed Rust ([#841](https://github.com/KenSuenobu/rust-pushrod/issues/841))

*Issue [#841](https://github.com/KenSuenobu/rust-pushrod/issues/841) `chassis: [14.3] Query designer: SQL to typed Rust` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** Hand-writing the row struct for every query is tedious and drifts from the schema.

**Solution / Scope.**

- **Query editor** (code editor with SQL highlighting) with parameters, Run (results in a data grid, first 200 rows), and the result columns' names and types.
- **Generate:** a `#[derive(sqlx::FromRow)]` struct and an async function using `sqlx::query_as!` when the project opts into compile-time checking (with `sqlx` offline mode data written for CI), or `query_as` otherwise.
- **Queries are stored** in the project and regenerated when edited, like handlers (5.6).

**Acceptance Criteria.**

- Running a query shows its results and column types
- The generated struct and function compile and return the same rows
- Editing the query regenerates the code

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [14.2](#142-data-source-components-databases-and-files) Data source components: databases and files; Extra widgets 4.4 [#276](https://github.com/KenSuenobu/rust-pushrod/issues/276) Data grid (editable table).

**Technical Stack.** Rust, sqlx

**Documentation.** `pushrod-docs/docs/chassis/data.md` (update). Screenshots: `chassis-query-designer`.

**Epic grouping.** Epic 14: Data and reports. Complexity: **M**. Affected modules: `chassis/src/data/query_designer.rs` (new), `chassis/src/codegen/data.rs` (new), `pushrod-docs`.

**Sketch.**

```
SELECT id, name, email FROM contacts WHERE name ILIKE $1    [▶ Run]  $1 = '%name%'
 id │ name         │ email
  3 │ Name Example │ name@example.com
→ struct ContactRow { id: i64, name: String, email: Option<String> }
```

### 14.4: Data-aware binding: lists, tables, the data grid, and fields ([#842](https://github.com/KenSuenobu/rust-pushrod/issues/842))

*Issue [#842](https://github.com/KenSuenobu/rust-pushrod/issues/842) `chassis: [14.4] Data-aware binding: lists, tables, the data grid, and fields` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** Showing rows and editing them is the core of a data application, and it's where most hand-written glue goes.

**Solution / Scope.**

- **Bindings** (extending 4.6): a list or table bound to a query shows its rows (with column mapping); a data grid also edits and inserts; fields bind to the current row's columns.
- **Current row:** each data source has a cursor; selecting a row in a bound list moves it, and bound fields follow.
- **Master–detail:** bind a detail query's parameter to the master's current row; changing the master reloads the detail.
- **Saving:** edits are kept as pending changes with Save and Revert (actions, 13.4); validation errors from the database show on the field.
- **Live rows at design time:** a bound list, table or tree shows rows from its data source in the designer, replacing the sample data of 22.8 ([#628](https://github.com/KenSuenobu/rust-pushrod/issues/628)), with a switch back to sample data.

**Acceptance Criteria.**

- A table bound to a query shows its rows; a data grid edits and saves them
- Fields follow the selected row
- A master–detail form reloads the detail when the master changes
- Database errors appear on the right field and nothing is lost

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis [14.3](#143-query-designer-sql-to-typed-rust) Query designer: SQL to typed Rust; Chassis 4.6 ([#222](https://github.com/KenSuenobu/rust-pushrod/issues/222)) Data bindings in the inspector; Extra widgets 4.4 [#276](https://github.com/KenSuenobu/rust-pushrod/issues/276) Data grid (editable table).

**Technical Stack.** Rust, Pushrod, sqlx

**Documentation.** `pushrod-docs/docs/chassis/data.md` (update). Screenshots: `chassis-master-detail`.

**Epic grouping.** Epic 14: Data and reports. Complexity: **L**. Affected modules: `pushrod-data/src/binding.rs` (new), `chassis/src/inspector/bindings.rs`, `pushrod-docs`.

**Sketch.**

```
customers (master)          orders for: Jo Example (detail)
▶ Jo Example                 #1021  2026-11-02  $42.00
  Sam Placeholder            #1033  2026-11-19  $18.50
```

### 14.5: Report designer: banded reports ([#843](https://github.com/KenSuenobu/rust-pushrod/issues/843))

*Issue [#843](https://github.com/KenSuenobu/rust-pushrod/issues/843) `chassis: [14.5] Report designer: banded reports` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** Invoices, lists, and labels are common requirements, and there is no way to produce them from a Pushrod app.

**Solution / Scope.**

- **Report designer:** a page-sized canvas with bands (report header, page header, group header and footer per grouping field, detail, page footer, report footer); report elements are text, field, image, line, box, and computed fields (sum, count, page numbers).
- **Data:** bound to a data source or a query (14.2, 14.3), with grouping and sorting.
- **Preview** inside Chassis with page navigation.
- **Stored** in the resource file; generated code renders a report from data at run time.

**Acceptance Criteria.**

- A grouped report with totals can be designed and previewed from the sample database
- Page headers, footers, and page numbers work across pages
- The report renders from code with new data

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [14.2](#142-data-source-components-databases-and-files) Data source components: databases and files.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/reports.md` ("Reports", Chassis group, new). Screenshots: `chassis-report-designer`.

**Epic grouping.** Epic 14: Data and reports. Complexity: **L**. Affected modules: `pushrod-reports/` (new crate), `chassis/src/reports/` (new), `pushrod-docs`.

**Sketch.**

```
┌ Report header ── "Customer orders" ───────────────┐
├ Group: customer ─ [name] ─────────────────────────┤
│ Detail          [order_no]  [date]   [amount]     │
├ Group footer ─────────────── total: [sum(amount)] ┤
└ Page footer ─────────────────── page [page]/[pages]┘
```

### 14.6: Report output: PDF export and printing ([#844](https://github.com/KenSuenobu/rust-pushrod/issues/844))

*Issue [#844](https://github.com/KenSuenobu/rust-pushrod/issues/844) `chassis: [14.6] Report output: PDF export and printing` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** A report has to leave the screen.

**Solution / Scope.**

- **PDF:** vector text with embedded fonts (the same fonts Pushrod uses), images, and lines, page size and margins from the report.
- **Print:** open the PDF with the platform's default handler or print dialog (Pushrod draws no OS dialogs, so printing goes through the PDF).
- **API:** `report.to_pdf(&data) -> Vec<u8>` for applications.

**Acceptance Criteria.**

- A report exports to a PDF with selectable text that matches the preview
- Print opens the platform's print path with the PDF
- Large reports (10,000 rows) export in under 5 s

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [14.5](#145-report-designer-banded-reports) Report designer: banded reports.

**Technical Stack.** Rust, a PDF writer crate (for example `printpdf`)

**Documentation.** `pushrod-docs/docs/chassis/reports.md` (update).

**Epic grouping.** Epic 14: Data and reports. Complexity: **M**. Affected modules: `pushrod-reports/src/pdf.rs` (new), `pushrod-docs`.

**Sketch.**

```
[Preview ◀ 1/12 ▶]  [Export PDF…]  [Print…]
```

## Epic 15: Testing ([#808](https://github.com/KenSuenobu/rust-pushrod/issues/808))

Run the project's tests from Chassis, record UI tests by clicking through a form, and review golden-image changes.

**Problem.** Pushrod has a headless backend and golden-image tests, but a Chassis user has to write UI tests by hand and run all tests from a terminal.

**Scope.** A test explorer over `cargo test` and `cargo nextest`, a recorder that turns clicks and typing in the form preview into a headless Pushrod test with checks and golden screenshots, a reviewer for golden-image changes, and coverage in the gutter.

```mermaid
flowchart LR
  P["Form preview (3.9)"] -- "record" --> R["Recorder"] --> T["tests/ui_main_form.rs (headless)"]
  T --> X["Test explorer"] --> G["Golden image review"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [15.1](#151-test-explorer-845) ([#845](https://github.com/KenSuenobu/rust-pushrod/issues/845)) | Test explorer | Find, run, and rerun the project's tests from Chassis, with results in a tree and failures linked to source. | `chassis`, `chassis-v3`, `size/M`, `testing` | N | N | V3.3 | M | `chassis/src/testing/explorer.rs` (new), `pushrod-docs` |
| [15.2](#152-ui-test-recorder-846) ([#846](https://github.com/KenSuenobu/rust-pushrod/issues/846)) | UI test recorder | Click and type through a form in the preview and get a headless Pushrod test that replays it. | `chassis`, `chassis-v3`, `designer`, `size/L`, `testing` | N | N | V3.3 | L | `chassis/src/testing/recorder.rs` (new), `src/testing/` (new helpers), `pushrod-docs` |
| [15.3](#153-checks-while-recording-properties-and-golden-screenshots-847) ([#847](https://github.com/KenSuenobu/rust-pushrod/issues/847)) | Checks while recording: properties and golden screenshots | While recording, add checks on a widget's text or state, or a golden screenshot of the form. | `chassis`, `chassis-v3`, `size/S`, `testing` | Y | N | V3.3 | S | `chassis/src/testing/recorder.rs`, `pushrod-docs` |
| [15.4](#154-golden-image-review-848) ([#848](https://github.com/KenSuenobu/rust-pushrod/issues/848)) | Golden image review | When a golden test fails, compare the expected and actual images and accept the new one with a click. | `chassis`, `chassis-v3`, `size/S`, `testing` | Y | N | V3.3 | S | `chassis/src/testing/golden_review.rs` (new), `pushrod-docs` |
| [15.5](#155-code-coverage-in-the-gutter-849) ([#849](https://github.com/KenSuenobu/rust-pushrod/issues/849)) | Code coverage in the gutter | Run tests with coverage and show which lines ran. | `chassis`, `chassis-v3`, `code-editor`, `size/S`, `testing` | Y | N | V3.3 | S | `chassis/src/testing/coverage.rs` (new), `pushrod-docs` |

### 15.1: Test explorer ([#845](https://github.com/KenSuenobu/rust-pushrod/issues/845))

*Issue [#845](https://github.com/KenSuenobu/rust-pushrod/issues/845) `chassis: [15.1] Test explorer` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** Running tests means switching to a terminal and reading through output.

**Solution / Scope.**

- **Discovery:** `cargo nextest list --message-format json` when nextest is installed (its machine-readable test lists are stable), otherwise `cargo test -- --list`.
- **Running:** nextest's JUnit output or its experimental libtest-JSON output, or `cargo test` output parsed as text; the libtest JSON format itself is still unstable upstream, so the parser is isolated and versioned (sources: nextest machine-readable output documentation; Rust project goal "Finish the libtest json output experiment").
- **Tree:** crate → module → test, with pass, fail, and ignored icons, durations, Run, Debug (under 10.1), Rerun failed, and a filter (extra-widgets 4.10).
- **Failures:** the message and a link to the line.

**Acceptance Criteria.**

- Tests are listed and run, with results in the tree
- Clicking a failure opens the source at the assertion
- Debug runs one test under the debugger
- Works with and without nextest

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run; Extra widgets 4.1 [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55) Tree view (outline); Extra widgets 4.10 [#277](https://github.com/KenSuenobu/rust-pushrod/issues/277) Filter field (live filter for lists, tables, and trees).

**Technical Stack.** Rust, Cargo, cargo-nextest (optional)

**Documentation.** `pushrod-docs/docs/chassis/testing.md` ("Testing", Chassis group, new). Screenshots: `chassis-test-explorer`.

**Epic grouping.** Epic 15: Testing. Complexity: **M**. Affected modules: `chassis/src/testing/explorer.rs` (new), `pushrod-docs`.

**Sketch.**

```
Tests  [filter…]   ▶ Run all   ↻ Rerun failed
▾ contacts (14 passed, 1 failed)
  ▾ ui_main_form
    ✓ saves_contact          12 ms
    ✗ rejects_empty_name     → src/handlers.rs:43
```

### 15.2: UI test recorder ([#846](https://github.com/KenSuenobu/rust-pushrod/issues/846))

*Issue [#846](https://github.com/KenSuenobu/rust-pushrod/issues/846) `chassis: [15.2] UI test recorder` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** UI tests are valuable and rarely written, because writing input sequences by hand is slow. Pushrod already has what replaying needs: a headless backend and golden images.

**Solution / Scope.**

- **Record** (in the form preview, 3.9, with handlers running in a test build): clicks, typing, key presses, and focus changes are recorded against widget names (not coordinates), with waits for tasks (14.1).
- **Generate:** a test in `tests/ui_<form>.rs` using a small `pushrod::testing` API (`ui.click("save_button")`, `ui.type_text("name_field", "Jane Doe")`) on the headless backend.
- **Edit afterwards** like any code; re-recording a test replaces its body.

**Acceptance Criteria.**

- Recording a short session produces a test that passes when run
- Tests refer to widgets by name and survive layout changes
- The `pushrod::testing` helpers are documented and usable by hand

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis 3.9 ([#202](https://github.com/KenSuenobu/rust-pushrod/issues/202)) Form preview; Chassis [15.1](#151-test-explorer) Test explorer; Pushrod 7.2 [#70](https://github.com/KenSuenobu/rust-pushrod/issues/70) Golden-image rendering tests.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/testing.md` (update) and `pushrod-docs/docs/guides/testing-uis.md` ("Testing UIs", Guides, new).

**Epic grouping.** Epic 15: Testing. Complexity: **L**. Affected modules: `chassis/src/testing/recorder.rs` (new), `src/testing/` (new helpers), `pushrod-docs`.

**Sketch.**

```rust
#[test]
fn rejects_empty_name() {
    let mut ui = TestUi::open_form(forms::MAIN_FORM);
    ui.click("save_button");
    ui.expect_text("status_label", "Name is required");
}
```

### 15.3: Checks while recording: properties and golden screenshots ([#847](https://github.com/KenSuenobu/rust-pushrod/issues/847))

*Issue [#847](https://github.com/KenSuenobu/rust-pushrod/issues/847) `chassis: [15.3] Checks while recording: properties and golden screenshots` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** A recorded test without checks only proves the app doesn't crash.

**Solution / Scope.**

- **Check mode** (a toolbar toggle while recording): clicking a widget offers "expect text", "expect enabled/disabled", "expect checked", "expect selected row", or "expect property...".
- **Screenshot check:** captures a golden image of the form (Pushrod 7.2's harness), stored in `tests/golden/`.

**Acceptance Criteria.**

- Checks added while recording appear in the generated test and pass
- A screenshot check creates a golden image and fails when the form changes

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [15.2](#152-ui-test-recorder) UI test recorder.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/testing.md` (update).

**Epic grouping.** Epic 15: Testing. Complexity: **S**. Affected modules: `chassis/src/testing/recorder.rs`, `pushrod-docs`.

**Sketch.**

```
● REC  [✓ Check mode]   click a widget → expect text = "Name is required"   [Add]
```

### 15.4: Golden image review ([#848](https://github.com/KenSuenobu/rust-pushrod/issues/848))

*Issue [#848](https://github.com/KenSuenobu/rust-pushrod/issues/848) `chassis: [15.4] Golden image review` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** Golden failures need a look at the images, and accepting a correct change means finding and copying files by hand.

**Solution / Scope.**

- **From the test explorer,** a failed golden test opens a review: expected, actual, and a difference image (changed pixels highlighted), with a slider and zoom.
- **Accept** replaces the golden file; **Reject** keeps it.

**Acceptance Criteria.**

- A failing golden test shows expected, actual, and differences
- Accepting updates the golden file and the test passes on rerun

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [15.1](#151-test-explorer) Test explorer; Pushrod 7.2 [#70](https://github.com/KenSuenobu/rust-pushrod/issues/70) Golden-image rendering tests.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/testing.md` (update). Screenshots: `chassis-golden-review`.

**Epic grouping.** Epic 15: Testing. Complexity: **S**. Affected modules: `chassis/src/testing/golden_review.rs` (new), `pushrod-docs`.

**Sketch.**

```
expected │ actual │ diff (12 px)     [Accept new image] [Keep old]
```

### 15.5: Code coverage in the gutter ([#849](https://github.com/KenSuenobu/rust-pushrod/issues/849))

*Issue [#849](https://github.com/KenSuenobu/rust-pushrod/issues/849) `chassis: [15.5] Code coverage in the gutter` · Chassis v3, phase V3.3 (Data and testing)*

**Problem Statement.** It's hard to know which handlers the tests actually exercise.

**Solution / Scope.**

- **Run with coverage** uses `cargo llvm-cov` (when installed) and reads its JSON or LCOV report.
- **Gutter:** a thin green bar for covered lines and red for uncovered ones, per file; percentages per file in the test explorer.
- **Toggle** coverage display on and off.

**Acceptance Criteria.**

- Running with coverage marks covered and uncovered lines
- Percentages appear per file
- Without `cargo-llvm-cov`, Chassis explains how to install it

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [15.1](#151-test-explorer) Test explorer.

**Technical Stack.** Rust, cargo-llvm-cov

**Documentation.** `pushrod-docs/docs/chassis/testing.md` (update).

**Epic grouping.** Epic 15: Testing. Complexity: **S**. Affected modules: `chassis/src/testing/coverage.rs` (new), `pushrod-docs`.

**Sketch.**

```
▌ 41 │ fn on_save_clicked(…) {        (green = covered, red = never ran)
▌ 42 │     if name.is_empty() {
┃ 43 │         return show_error(…);
```

## Epic 16: Rust project integration ([#809](https://github.com/KenSuenobu/rust-pushrod/issues/809))

Bring Chassis to existing Cargo projects and workspaces, and make Cargo, rustfmt, Clippy, docs, and run settings part of the IDE.

**Problem.** Chassis creates projects in its own layout. Most Rust developers already have a crate or a workspace, and expect formatting, linting, dependency management, and documentation lookups to be part of their editor.

**Scope.** Adopt existing crates and workspaces, a `Cargo.toml` dependency editor, rustfmt and Clippy integration, F1 help for widgets and Rust symbols, and run configurations.

```mermaid
flowchart LR
  WS["Existing workspace"] --> AD["Adopt: add resources + generated module"]
  AD --> CH["Chassis project view"]
  CH --> CT["Cargo.toml editor"] & FM["rustfmt / Clippy"] & RC["Run configurations"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [16.1](#161-open-existing-cargo-crates-and-workspaces-850) ([#850](https://github.com/KenSuenobu/rust-pushrod/issues/850)) | Open existing Cargo crates and workspaces | Add Chassis forms to an existing crate, or to one package of a workspace, without moving any files. | `chassis`, `chassis-v3`, `project`, `size/M` | N | N | V3.4 | M | `chassis/src/project/adopt.rs` (new), `chassis/src/project/model.rs`, `pushrod-docs` |
| [16.2](#162-cargotoml-editor-dependencies-and-features-851) ([#851](https://github.com/KenSuenobu/rust-pushrod/issues/851)) | Cargo.toml editor: dependencies and features | Add, update, and remove dependencies and features from a form-based editor, with versions from crates.io. | `build`, `chassis`, `chassis-v3`, `project`, `size/S` | Y | N | V3.2 | S | `chassis/src/project/cargo_editor.rs` (new), `pushrod-docs` |
| [16.3](#163-rustfmt-and-clippy-852) ([#852](https://github.com/KenSuenobu/rust-pushrod/issues/852)) | rustfmt and Clippy | Format on save with rustfmt and show Clippy findings in the error list and the code view. | `chassis`, `chassis-v3`, `code`, `quality`, `size/S` | Y | N | V3.4 | S | `chassis/src/build/lint.rs` (new), `pushrod-docs` |
| [16.4](#164-f1-help-widget-documentation-and-rust-docs-853) ([#853](https://github.com/KenSuenobu/rust-pushrod/issues/853)) | F1 help: widget documentation and Rust docs | F1 on a widget, a property, or a Rust symbol opens its documentation. | `chassis`, `chassis-v3`, `documentation`, `size/S`, `usability` | Y | N | V3.4 | S | `chassis/src/help.rs` (new), `pushrod-docs` |
| [16.5](#165-run-configurations-854) ([#854](https://github.com/KenSuenobu/rust-pushrod/issues/854)) | Run configurations | Named ways to run the app: profile, features, arguments, environment, and working directory. | `build`, `chassis`, `chassis-v3`, `size/S` | Y | N | V3.4 | S | `chassis/src/build/run_config.rs` (new), `pushrod-docs` |

### 16.1: Open existing Cargo crates and workspaces ([#850](https://github.com/KenSuenobu/rust-pushrod/issues/850))

*Issue [#850](https://github.com/KenSuenobu/rust-pushrod/issues/850) `chassis: [16.1] Open existing Cargo crates and workspaces` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Chassis's project model (2.1) assumes Chassis created the project. Teams with existing code can't use it without restructuring.

**Solution / Scope.**

- **Open Folder** on any Cargo project: Chassis reads `cargo metadata`, lists the workspace's packages, and asks which one gets forms (binary packages only).
- **Adopt:** adds `resources.prsc`, a generated module (`src/chassis_gen/`) and its `mod` line, the `pushrod` dependencies, and the `.gitattributes` line (12.2), showing every change before applying it.
- **Leaves everything else alone;** existing `main` is not rewritten (the developer calls the generated `show_main_form` where they want).

**Acceptance Criteria.**

- An existing binary crate can be adopted, with the changes previewed first
- One package in a multi-package workspace can be adopted
- The rest of the code is untouched and still builds

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis 2.1 ([#164](https://github.com/KenSuenobu/rust-pushrod/issues/164)) Project model; Chassis 6.1 ([#165](https://github.com/KenSuenobu/rust-pushrod/issues/165)) Code generation rules.

**Technical Stack.** Rust, Cargo (`cargo metadata`)

**Documentation.** `pushrod-docs/docs/chassis/existing-projects.md` ("Using Chassis with an existing project", Chassis group, new).

**Epic grouping.** Epic 16: Rust project integration. Complexity: **M**. Affected modules: `chassis/src/project/adopt.rs` (new), `chassis/src/project/model.rs`, `pushrod-docs`.

**Sketch.**

```
Adopt package "contacts-app" in workspace acme/
  + resources.prsc
  + src/chassis_gen/mod.rs
  ~ src/main.rs        (+1 line: mod chassis_gen;)
  ~ Cargo.toml         (+ pushrod, pushrod-widgets, pushrod-sdl2)
                                              [Cancel] [Apply]
```

### 16.2: Cargo.toml editor: dependencies and features ([#851](https://github.com/KenSuenobu/rust-pushrod/issues/851))

*Issue [#851](https://github.com/KenSuenobu/rust-pushrod/issues/851) `chassis: [16.2] Cargo.toml editor: dependencies and features` · Chassis v3, phase V3.2 (Teams and components)*

**Problem Statement.** Editing `Cargo.toml` by hand is easy to get wrong, and the component manager (13.7) needs the same machinery.

**Solution / Scope.**

- **Editor:** dependencies (name, version, features, optional, target-specific), dev-dependencies, and the package's features, with the latest version from crates.io and an Update button.
- **Writes** through `cargo add` and `cargo remove` (or `toml_edit`, preserving comments and formatting).
- **Text view** of the file is always one tab away.

**Acceptance Criteria.**

- Adding and removing a dependency works and keeps comments
- Outdated dependencies are marked with the latest version
- Features can be turned on and off

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 2.1 ([#164](https://github.com/KenSuenobu/rust-pushrod/issues/164)) Project model.

**Technical Stack.** Rust, Cargo, `toml_edit`

**Documentation.** `pushrod-docs/docs/chassis/existing-projects.md` (update).

**Epic grouping.** Epic 16: Rust project integration. Complexity: **S**. Affected modules: `chassis/src/project/cargo_editor.rs` (new), `pushrod-docs`.

**Sketch.**

```
Dependencies                       version   latest
  pushrod          [0.4.8   ]      0.5.0  [Update]
  serde            [1       ] features: derive
  [+ Add dependency]
```

### 16.3: rustfmt and Clippy ([#852](https://github.com/KenSuenobu/rust-pushrod/issues/852))

*Issue [#852](https://github.com/KenSuenobu/rust-pushrod/issues/852) `chassis: [16.3] rustfmt and Clippy` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Rust developers expect formatting and lint warnings without running separate commands.

**Solution / Scope.**

- **Format on save** (a setting, default on): `rustfmt` on the edited handler files, honoring the project's `rustfmt.toml`; generated code is formatted too.
- **Clippy:** "Run Clippy" (and optionally on save) runs `cargo clippy --message-format json`; findings go to the error list (6.3) and as squiggles in the code view, with the fix applied by a click when Clippy suggests one.

**Acceptance Criteria.**

- Saving formats the file with the project's settings
- Clippy findings appear in the error list and the code view
- Suggested fixes apply with one click

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 6.3 ([#204](https://github.com/KenSuenobu/rust-pushrod/issues/204)) Error list; Chassis 5.4 ([#189](https://github.com/KenSuenobu/rust-pushrod/issues/189)) Code view.

**Technical Stack.** Rust, rustfmt, Clippy

**Documentation.** `pushrod-docs/docs/chassis/code.md` (update).

**Epic grouping.** Epic 16: Rust project integration. Complexity: **S**. Affected modules: `chassis/src/build/lint.rs` (new), `pushrod-docs`.

**Sketch.**

```
⚠ clippy::needless_return  src/handlers.rs:44   [Apply fix]
```

### 16.4: F1 help: widget documentation and Rust docs ([#853](https://github.com/KenSuenobu/rust-pushrod/issues/853))

*Issue [#853](https://github.com/KenSuenobu/rust-pushrod/issues/853) `chassis: [16.4] F1 help: widget documentation and Rust docs` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Looking up a widget's options or a function's signature means leaving Chassis to search.

**Solution / Scope.**

- **On the design surface or palette:** F1 opens the widget's page on the Pushrod docs site (or the widget library's help URL from 13.5).
- **In the inspector:** F1 on a property opens its section.
- **In code:** F1 on a symbol uses rust-analyzer's documentation links (5.8) for docs.rs or the standard library; local docs from `cargo doc` when offline.

**Acceptance Criteria.**

- F1 on a button opens the button page
- F1 on a property opens its section
- F1 on a `Vec` method opens its docs

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 5.8 ([#223](https://github.com/KenSuenobu/rust-pushrod/issues/223)) Code intelligence with rust-analyzer; Chassis [13.5](#135-design-time-api-for-widget-libraries) Design-time API for widget libraries.

**Technical Stack.** Rust, rust-analyzer

**Documentation.** `pushrod-docs/docs/chassis/getting-help.md` ("Getting help", Chassis group, new).

**Epic grouping.** Epic 16: Rust project integration. Complexity: **S**. Affected modules: `chassis/src/help.rs` (new), `pushrod-docs`.

**Sketch.**

```
[ Save ]  ← F1 → https://pushrod.nobudata.com/docs/widgets/button
```

### 16.5: Run configurations ([#854](https://github.com/KenSuenobu/rust-pushrod/issues/854))

*Issue [#854](https://github.com/KenSuenobu/rust-pushrod/issues/854) `chassis: [16.5] Run configurations` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Run (6.2) always does the same thing; real projects need release builds, features, arguments, and environment variables (such as `DATABASE_URL`, 14.2).

**Solution / Scope.**

- **Configurations** in the workspace settings: name, package and binary, profile, features, arguments, environment variables (with values from a `.env` file), working directory, and build target (6.6).
- **Toolbar** selector beside Run and Debug; the active one is used by Run, Debug (10.1), and Test (15.1).

**Acceptance Criteria.**

- Several configurations can be created and switched
- Run and Debug use the active configuration
- Environment variables from `.env` are applied

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run; Chassis 1.5 ([#200](https://github.com/KenSuenobu/rust-pushrod/issues/200)) Workspace settings; Chassis 6.6 ([#224](https://github.com/KenSuenobu/rust-pushrod/issues/224)) Build targets, including the Atari ST.

**Technical Stack.** Rust, Cargo

**Documentation.** `pushrod-docs/docs/chassis/building-and-running.md` (update).

**Epic grouping.** Epic 16: Rust project integration. Complexity: **S**. Affected modules: `chassis/src/build/run_config.rs` (new), `pushrod-docs`.

**Sketch.**

```
[Release · demo-db ▾] [▶ Run] [🐞 Debug]
```

## Epic 17: IDE bridges ([#810](https://github.com/KenSuenobu/rust-pushrod/issues/810))

Small VS Code and IntelliJ extensions that connect the developer's IDE to Chassis: open forms in the designer, jump from code to the widget, keep handlers in sync, and start debugging.

**Problem.** Developers will keep writing most of their Rust in VS Code or RustRover. Without a link back, they switch windows by hand, lose their place, and can't tell from the code which widget a handler belongs to.

**Scope.** Chassis stays a self-contained application written in Rust; the bridges are thin, optional extensions that talk to a running Chassis over a local, token-protected channel built on the command catalog and the MCP server Chassis already has (9.1, 9.2). They show Chassis's information in the IDE and send commands back. They draw nothing of the designer themselves.

```mermaid
flowchart LR
  VS["VS Code extension (TypeScript)"] -- "bridge (local socket + token)" --> CH["Chassis"]
  JB["IntelliJ / RustRover plugin (Kotlin)"] -- "bridge" --> CH
  CH -- "command catalog (9.1)" --> CMD["designer commands"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [17.1](#171-bridge-protocol-chassis-commands-for-other-editors-855) ([#855](https://github.com/KenSuenobu/rust-pushrod/issues/855)) | Bridge protocol: Chassis commands for other editors | A versioned local protocol through which an IDE extension finds a running Chassis, opens a project or form, and calls designer commands. | `chassis`, `chassis-v3`, `ide`, `size/M` | N | N | V3.4 | M | `chassis/src/bridge/` (new), `pushrod-docs` |
| [17.2](#172-vs-code-extension-856) ([#856](https://github.com/KenSuenobu/rust-pushrod/issues/856)) | VS Code extension | Open in Chassis, code lenses on handlers, Show in designer, handler sync, and Debug from Chassis's configuration. | `chassis`, `chassis-v3`, `ide`, `size/M` | Y | N | V3.4 | M | `ide/vscode/` (new, TypeScript), `pushrod-docs` |
| [17.3](#173-intellij-and-rustrover-plugin-857) ([#857](https://github.com/KenSuenobu/rust-pushrod/issues/857)) | IntelliJ and RustRover plugin | The same features as the VS Code extension for RustRover and IntelliJ IDEA with the Rust plugin, plus event breakpoints. | `chassis`, `chassis-v3`, `ide`, `size/M` | Y | N | V3.4 | M | `ide/intellij/` (new, Kotlin), `pushrod-docs` |

### 17.1: Bridge protocol: Chassis commands for other editors ([#855](https://github.com/KenSuenobu/rust-pushrod/issues/855))

*Issue [#855](https://github.com/KenSuenobu/rust-pushrod/issues/855) `chassis: [17.1] Bridge protocol: Chassis commands for other editors` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Each IDE extension needs the same things from Chassis. Without one shared protocol, every extension reinvents it and breaks when Chassis changes.

**Solution / Scope.**

- **Discovery:** a running Chassis writes `~/.chassis/bridge.json` (per-user, readable only by the user) with a local socket path or pipe name and a random token; one entry per open project.
- **Transport:** JSON-RPC 2.0 over the local socket, the same framing as the MCP server (9.2), so the command catalog (9.1) is the single list of what can be done.
- **Methods:** `openProject`, `openForm`, `selectWidget`, `handlersForFile` (which functions handle which widget events, with line numbers), `generateHandler`, `revealHandler`, `startDebug` (10.1's configuration name), and notifications `formSaved` and `handlersChanged`.
- **Versioned:** `hello` returns the protocol version and the methods available; extensions degrade gracefully.
- **Safety:** nothing listens on the network; requests without the token are refused; destructive commands still go through Chassis's undo stack.

**Acceptance Criteria.**

- A test client discovers a running Chassis, opens a form, and selects a widget
- `handlersForFile` returns each handler's widget, event, and line
- Requests without the token are refused
- An older client is told which methods are missing

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis 9.1 ([#312](https://github.com/KenSuenobu/rust-pushrod/issues/312)) Command catalog: every designer command by name, with typed arguments; Chassis 9.2 ([#313](https://github.com/KenSuenobu/rust-pushrod/issues/313)) MCP server inside Chassis.

**Technical Stack.** Rust, JSON-RPC 2.0, `interprocess` (local sockets)

**Documentation.** `pushrod-docs/docs/chassis/ide-bridges.md` ("IDE bridges", Chassis group, new).

**Epic grouping.** Epic 17: IDE bridges. Complexity: **M**. Affected modules: `chassis/src/bridge/` (new), `pushrod-docs`.

**Sketch.**

```
~/.chassis/bridge.json  { "projects": [ { "root": "~/src/contacts", "socket": "/run/user/1000/chassis-4120.sock", "token": "…" } ] }
→ {"jsonrpc":"2.0","id":1,"method":"handlersForFile","params":{"file":"src/main_form.rs"}}
← [{"function":"on_save_clicked","widget":"save_button","event":"clicked","line":41}]
```

### 17.2: VS Code extension ([#856](https://github.com/KenSuenobu/rust-pushrod/issues/856))

*Issue [#856](https://github.com/KenSuenobu/rust-pushrod/issues/856) `chassis: [17.2] VS Code extension` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Most Rust developers use VS Code. Seeing which widget a function belongs to, and getting to it in the designer, should be one click.

**Solution / Scope.**

- **Open in Chassis:** on a `.prsc` file or a project folder (explorer context menu and command palette); starts Chassis if it isn't running.
- **Code lenses** above each generated handler: `save_button · clicked — Show in designer`, from `handlersForFile`.
- **Handler sync:** when Chassis generates or renames a handler (`handlersChanged`), the extension refreshes lenses; when a handler is deleted in code, Chassis's Events tab shows it as missing.
- **Saving a form in Chassis** shows a status bar note and, with hot reload (Epic 11), reloads the running app.
- **Debug:** a `Chassis: Debug` command starts the configuration from 10.1, and `startDebug` from Chassis does the same.
- **Published** to the VS Code Marketplace and Open VSX under the project's name; no telemetry.

**Acceptance Criteria.**

- Open in Chassis opens the form in the designer
- Each handler shows a code lens naming its widget and event, and Show in designer selects the widget
- Generating a handler in Chassis updates the lenses without a reload
- Debug in VS Code from Chassis starts a debug session
- The extension works without Chassis running and says how to start it

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [17.1](#171-bridge-protocol-chassis-commands-for-other-editors) Bridge protocol: Chassis commands for other editors; Chassis [10.1](#101-debug-configurations-for-vs-code-and-rustrover) Debug configurations for VS Code and RustRover.

**Technical Stack.** TypeScript, VS Code extension API

**Documentation.** `pushrod-docs/docs/chassis/ide-bridges.md` (update). Screenshots: `chassis-vscode-codelens`.

**Epic grouping.** Epic 17: IDE bridges. Complexity: **M**. Affected modules: `ide/vscode/` (new, TypeScript), `pushrod-docs`.

**Sketch.**

```
    save_button · clicked — Show in designer
41  fn on_save_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
```

### 17.3: IntelliJ and RustRover plugin ([#857](https://github.com/KenSuenobu/rust-pushrod/issues/857))

*Issue [#857](https://github.com/KenSuenobu/rust-pushrod/issues/857) `chassis: [17.3] IntelliJ and RustRover plugin` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** RustRover users should get the same link to Chassis, and RustRover keeps breakpoints in its own workspace, so event breakpoints (10.3) need the IDE's help there.

**Solution / Scope.**

- **The VS Code extension's features** (17.2) as gutter icons and intentions: Open in Chassis, Show in designer, handler sync, and Debug.
- **Event breakpoints:** when an event breakpoint is turned on in Chassis, the plugin adds a method breakpoint on the handler through the IDE's breakpoint API, and removes it when turned off.
- **Published** to the JetBrains Marketplace; no telemetry.

**Acceptance Criteria.**

- Open in Chassis and Show in designer work in RustRover
- Turning on an event breakpoint in Chassis adds a breakpoint on the handler in RustRover
- Debug from Chassis starts RustRover's run configuration from 10.1

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [17.1](#171-bridge-protocol-chassis-commands-for-other-editors) Bridge protocol: Chassis commands for other editors; Chassis [10.3](#103-event-breakpoints-in-the-generated-debug-configurations) Event breakpoints in the generated debug configurations.

**Technical Stack.** Kotlin, IntelliJ Platform SDK

**Documentation.** `pushrod-docs/docs/chassis/ide-bridges.md` (update). Screenshots: `chassis-rustrover-gutter`.

**Epic grouping.** Epic 17: IDE bridges. Complexity: **M**. Affected modules: `ide/intellij/` (new, Kotlin), `pushrod-docs`.

**Sketch.**

```
 ◆ 41  fn on_save_clicked(...)      ◆ = save_button · clicked  (click: Show in designer)
```

## Epic 18: Project targets ([#811](https://github.com/KenSuenobu/rust-pushrod/issues/811))

Build, run, and package the application for other operating systems and architectures from one project, limited to the platforms SDL supports, with a doctor that installs what's missing.

**Problem.** Rust can cross-compile, but setting it up is where other IDEs leave developers alone: the right `rustup` target, a linker, the C toolchain SDL needs, the Windows SDK, an Apple SDK that may only be used on a Mac, and a different recipe for each. Most developers give up and build only for the computer in front of them.

**Scope.** A project lists its targets (the host by default) and, separately, its backend (Chassis 6.6). The targets offered come from a catalog of the platforms SDL builds for, so a Pushrod application is consistent everywhere it can be built. A toolchain doctor checks and installs what each target needs, using the established tools (`rustup`, `cargo-zigbuild`, `cargo-xwin`, `cross`). Chassis then builds, runs, and packages each target, and can write a CI workflow for the targets the computer can't build.

```mermaid
flowchart LR
  CAT["Target catalog (per backend)"] --> PT["Project targets"]
  PT --> DOC["Toolchain doctor"]
  DOC --> BLD["Build all: dist/<target>/"]
  BLD --> RUN["Run: native, Wine, QEMU, device"]
  BLD --> PKG["Package per target (7.4)"]
  PT --> CI["CI workflow for targets this computer can't build"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [18.1](#181-target-catalog-the-platforms-sdl-supports-per-backend-858) ([#858](https://github.com/KenSuenobu/rust-pushrod/issues/858)) | Target catalog: the platforms SDL supports, per backend | A data file of the targets Chassis offers, keyed by backend, with a support level and the effective minimum OS for each. | `build`, `chassis`, `chassis-v3`, `size/S` | Y | Y | V3.1 | S | `chassis/data/targets.toml` (new), `chassis/src/build/catalog.rs` (new), `pushrod-docs` |
| [18.2](#182-project-targets-choose-where-the-application-runs-859) ([#859](https://github.com/KenSuenobu/rust-pushrod/issues/859)) | Project targets: choose where the application runs | A per-project list of targets, the host by default, shown next to Run and saved with the project. | `build`, `chassis`, `chassis-v3`, `size/M` | Y | Y | V3.1 | M | `chassis/src/build/targets.rs` (new), `chassis/src/project/`, `chassis/src/shell/toolbar.rs`, `pushrod-docs` |
| [18.3](#183-toolchain-doctor-860) ([#860](https://github.com/KenSuenobu/rust-pushrod/issues/860)) | Toolchain doctor | Check what each chosen target needs, explain what's missing, and install it with one click where possible. | `build`, `chassis`, `chassis-v3`, `size/M` | Y | Y | V3.1 | M | `chassis/src/build/doctor.rs` (new), `pushrod-docs` |
| [18.4](#184-build-for-every-target-861) ([#861](https://github.com/KenSuenobu/rust-pushrod/issues/861)) | Build for every target | Build the application for each ready target, with SDL bundled and linked statically, into `dist/<target>/`. | `build`, `chassis`, `chassis-v3`, `size/M` | N | Y | V3.1 | M | `chassis/src/build/build_all.rs` (new), `chassis/src/build/`, `pushrod-docs` |
| [18.5](#185-run-on-another-target-wine-qemu-or-a-device-862) ([#862](https://github.com/KenSuenobu/rust-pushrod/issues/862)) | Run on another target: Wine, QEMU, or a device | Run the active target's build where the computer can: natively, under Wine, under QEMU through `cross`, or copied to a device. | `build`, `chassis`, `chassis-v3`, `size/M` | Y | N | V3.4 | M | `chassis/src/build/run_target.rs` (new), `pushrod-docs` |
| [18.6](#186-package-for-each-target-863) ([#863](https://github.com/KenSuenobu/rust-pushrod/issues/863)) | Package for each target | Use Chassis's packaging (7.4) for every target: installers or archives per operating system. | `build`, `chassis`, `chassis-v3`, `size/S` | Y | N | V3.4 | S | `chassis/src/build/package.rs`, `pushrod-docs` |
| [18.7](#187-ci-workflow-generator-864) ([#864](https://github.com/KenSuenobu/rust-pushrod/issues/864)) | CI workflow generator | Write a GitHub Actions workflow that builds, checks, and packages every project target on the right runner. | `build`, `chassis`, `chassis-v3`, `size/S` | Y | N | V3.4 | S | `chassis/src/build/ci.rs` (new), `pushrod-docs` |

### 18.1: Target catalog: the platforms SDL supports, per backend ([#858](https://github.com/KenSuenobu/rust-pushrod/issues/858))

*Issue [#858](https://github.com/KenSuenobu/rust-pushrod/issues/858) `chassis: [18.1] Target catalog: the platforms SDL supports, per backend` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Status:** done (#858). `chassis/data/targets.toml` lists the targets per backend (`[[sdl2]]`, `[[sdl3]]`); `chassis/src/build/catalog.rs` reads it (`catalog()`, `Catalog::targets`). `scripts/check_targets.py` (tests: `scripts/test_check_targets.py`, run in `ci.yml`) fails when a Supported target's `ci` runner is not in the CI matrix, which now has the two ARM64 runners. Docs: `pushrod-docs/docs/chassis/targets.md`.

**Problem Statement.** Offering every target Rust knows would invite targets where Pushrod can't run. Pushrod draws through SDL, so the honest list is the platforms SDL builds for, and that list differs between SDL2 and SDL3.

**Solution / Scope.**

- **Entries** per backend (SDL2, SDL3): the Rust target triple, a display name, the support level, the effective minimum OS, how it is built (native, `cargo-zigbuild`, `cargo-xwin`, `cross`, or Mac only), and how it can be run (native, Wine, QEMU, device, or not from here).
- **Levels:**
  - **Supported** (tested in Pushrod's CI): Windows x64 and ARM64, macOS universal (Apple Silicon and Intel), Linux x64 and ARM64.
  - **Community** (builds, not tested in CI): Linux ARMv7 (for example a Raspberry Pi), FreeBSD.
  - **Experimental** (Pushrod may need work): Android, iOS, WebAssembly through Emscripten.
- **Minimum OS** is the stricter of SDL's and Rust's for that target; both sources are recorded in the file.
- **Excluded:** game consoles (their SDKs are under NDA) and platforms SDL dropped in SDL3 (UWP, OS/2, macOS before 10.14) for the SDL3 backend; vintage machines such as the Atari ST are in Pushrod's research backlog.
- **Kept in step with Pushrod's CI matrix:** a CI check fails if a Supported target isn't tested there.

**Acceptance Criteria.**

- The catalog lists different targets for SDL2 and SDL3
- Each target shows its level, minimum OS, and how it is built and run
- A Supported target missing from Pushrod's CI matrix fails a check
- Consoles and the Atari ST are not offered

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 6.6 ([#224](https://github.com/KenSuenobu/rust-pushrod/issues/224)) Backend choice: SDL2 or SDL3.

**Technical Stack.** Rust, TOML

**Documentation.** `pushrod-docs/docs/chassis/targets.md` ("Targets", Chassis group, new).

**Epic grouping.** Epic 18: Project targets. Complexity: **S**. Affected modules: `chassis/data/targets.toml` (new), `chassis/src/build/catalog.rs` (new), `pushrod-docs`.

**Sketch.**

```
[[sdl3]]
triple   = "aarch64-unknown-linux-gnu"   name = "Linux ARM64"   level = "supported"
min_os   = "glibc 2.17 (cargo-zigbuild)" build = "zigbuild"     run = ["qemu", "device"]
```

### 18.2: Project targets: choose where the application runs ([#859](https://github.com/KenSuenobu/rust-pushrod/issues/859))

*Issue [#859](https://github.com/KenSuenobu/rust-pushrod/issues/859) `chassis: [18.2] Project targets: choose where the application runs` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Problem Statement.** Developers need to say once, in the project, which systems the application is for, instead of remembering Cargo flags for each build.

**Solution / Scope.**

- **Targets panel** in the project settings: the catalog's entries for the project's backend (18.1), grouped by level, with check boxes; the host target is checked and can't be removed.
- **Active target** next to Run: Run, Debug (10.1), and Test use it; any target other than the host shows how it will run (18.5).
- **Saved** in the project file (2.1), so the team shares one list; each target's build options (for example a glibc version for Linux) are saved with it.
- **Changing the backend** (6.6) keeps the targets both backends offer and lists the ones that will be dropped before applying.

**Acceptance Criteria.**

- A new project has only the host target
- Checking Windows ARM64 and Linux ARM64 saves them with the project
- The active target shows next to Run
- Switching backend lists the targets it would drop

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [18.1](#181-target-catalog-the-platforms-sdl-supports-per-backend) Target catalog: the platforms SDL supports, per backend; Chassis 2.1 ([#164](https://github.com/KenSuenobu/rust-pushrod/issues/164)) Project model.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/targets.md` (update). Screenshots: `chassis-targets`.

**Epic grouping.** Epic 18: Project targets. Complexity: **M**. Affected modules: `chassis/src/build/targets.rs` (new), `chassis/src/project/`, `chassis/src/shell/toolbar.rs`, `pushrod-docs`.

**Sketch.**

```
Targets (SDL3)                         Active: [ Linux x64 (this computer) ▾ ]
 Supported   ☑ Linux x64 (host)  ☑ Windows x64  ☐ Windows ARM64  ☑ macOS universal  ☐ Linux ARM64
 Community   ☐ Linux ARMv7  ☐ FreeBSD
 Experimental ☐ Android  ☐ iOS  ☐ WebAssembly
```

### 18.3: Toolchain doctor ([#860](https://github.com/KenSuenobu/rust-pushrod/issues/860))

*Issue [#860](https://github.com/KenSuenobu/rust-pushrod/issues/860) `chassis: [18.3] Toolchain doctor` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Problem Statement.** Cross-compiling fails in confusing ways when one piece is missing. The doctor turns that into a checklist with fixes.

**Solution / Scope.**

- **Checks per target** (from the catalog's build method): the `rustup` target; Zig and `cargo-zigbuild` for Linux and macOS-from-Mac universal builds; `cargo-xwin` for Windows MSVC from Linux or macOS (it downloads the Microsoft CRT and Windows SDK after the user accepts Microsoft's license); Docker or Podman and `cross` for targets that need a full C toolchain; the Android NDK; Xcode for Apple targets.
- **Fix buttons** run the install commands (`rustup target add …`, `cargo install --locked …`) in the output panel, with the command shown first.
- **Explains what can't be done here:** building for macOS or iOS on a computer that isn't a Mac isn't offered, because Apple's SDK license only allows it on Apple computers; the doctor suggests a CI workflow (18.7) instead.
- **Runs** when targets change and before Build all, and from the command line as `chassis doctor`.

**Acceptance Criteria.**

- Each chosen target shows ready, fixable, or not possible here, with the reason
- Fix installs a missing `rustup` target and `cargo-zigbuild`
- On Linux, macOS targets are marked not possible here and suggest CI
- `chassis doctor` prints the same checklist and exits non-zero if a target isn't ready

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [18.2](#182-project-targets-choose-where-the-application-runs) Project targets: choose where the application runs.

**Technical Stack.** Rust, rustup, cargo-zigbuild, cargo-xwin, cross

**Documentation.** `pushrod-docs/docs/chassis/targets.md` (update). Screenshots: `chassis-toolchain-doctor`.

**Epic grouping.** Epic 18: Project targets. Complexity: **M**. Affected modules: `chassis/src/build/doctor.rs` (new), `pushrod-docs`.

**Sketch.**

```
Toolchain doctor
 ✓ Linux x64        native
 ⚠ Windows x64      needs cargo-xwin            [Fix: cargo install --locked cargo-xwin]
 ✓ Linux ARM64      cargo-zigbuild 0.20, zig 0.15
 ✗ macOS universal  needs a Mac (Apple SDK license) — [Add a CI workflow]
```

### 18.4: Build for every target ([#861](https://github.com/KenSuenobu/rust-pushrod/issues/861))

*Issue [#861](https://github.com/KenSuenobu/rust-pushrod/issues/861) `chassis: [18.4] Build for every target` · Chassis v3, phase V3.1 (Debug, reload, and targets) · MVP*

**Problem Statement.** A cross build is only useful if the result runs on a computer that has nothing installed.

**Solution / Scope.**

- **Build all** (and Build for the active target): runs the catalog's build command per target (`cargo build`, `cargo zigbuild`, `cargo xwin build`, or `cross build`) with Pushrod's `bundled` and `static-link` features, so SDL is compiled for the target and nothing needs installing there.
- **Output:** the binary and its resources in `dist/<target>/`; macOS universal binaries are merged with `lipo` (or `cargo-zigbuild`'s `universal2-apple-darwin`).
- **Progress and errors** per target in the output panel and the error list (6.3); one target failing doesn't stop the others.
- **Command line:** `chassis build --all-targets`.

**Acceptance Criteria.**

- Build all produces a running Windows x64 binary from Linux
- Each target's output is in `dist/<target>/` with no system SDL needed
- A failing target is reported and the others still build
- `chassis build --all-targets` does the same from a script

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis [18.3](#183-toolchain-doctor) Toolchain doctor; Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run.

**Technical Stack.** Rust, Cargo, cargo-zigbuild, cargo-xwin, cross

**Documentation.** `pushrod-docs/docs/chassis/targets.md` (update). Screenshots: `chassis-build-all`.

**Epic grouping.** Epic 18: Project targets. Complexity: **M**. Affected modules: `chassis/src/build/build_all.rs` (new), `chassis/src/build/`, `pushrod-docs`.

**Sketch.**

```
Build all (4 targets)   linux-x64 ✓ 12 s   windows-x64 ✓ 31 s   linux-arm64 ✓ 18 s   macos ⊘ CI only
dist/
  x86_64-pc-windows-msvc/contacts.exe
  aarch64-unknown-linux-gnu/contacts
```

### 18.5: Run on another target: Wine, QEMU, or a device ([#862](https://github.com/KenSuenobu/rust-pushrod/issues/862))

*Issue [#862](https://github.com/KenSuenobu/rust-pushrod/issues/862) `chassis: [18.5] Run on another target: Wine, QEMU, or a device` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Building for Windows on Linux is half the job if the developer can't try it.

**Solution / Scope.**

- **Run methods** from the catalog: native; Wine for Windows builds on Linux and macOS; QEMU user-mode emulation through `cross run` for other Linux architectures; **copy to device** over SSH (host, user, and folder saved in workspace settings) for a Raspberry Pi or similar, then run it there with its output streamed back.
- **Run configurations** (16.5) can name a target and run method.
- **Clear limits:** Android, iOS, and WebAssembly show how to run them with their own tools instead.

**Acceptance Criteria.**

- A Windows build runs under Wine from Chassis on Linux
- A Linux ARM64 build runs under QEMU through `cross run`
- Copy to device runs the app on a Raspberry Pi and streams its output
- Targets that can't run here say how to run them

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [18.4](#184-build-for-every-target) Build for every target; Chassis [16.5](#165-run-configurations) Run configurations.

**Technical Stack.** Rust, Wine, QEMU, cross, SSH

**Documentation.** `pushrod-docs/docs/chassis/targets.md` (update).

**Epic grouping.** Epic 18: Project targets. Complexity: **M**. Affected modules: `chassis/src/build/run_target.rs` (new), `pushrod-docs`.

**Sketch.**

```
[▶ Run ▾]  Linux x64 (native) · Windows x64 (Wine) · Linux ARM64 (QEMU) · Linux ARM64 (name@example.com)
```

### 18.6: Package for each target ([#863](https://github.com/KenSuenobu/rust-pushrod/issues/863))

*Issue [#863](https://github.com/KenSuenobu/rust-pushrod/issues/863) `chassis: [18.6] Package for each target` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Packaging (7.4) produces a release for the host. With targets, one release should cover every system the project is for.

**Solution / Scope.**

- **Package all:** after Build all, run 7.4's packaging per target (for example an `.msi` or `.zip` for Windows, an `.app` in a `.dmg` for macOS on a Mac or in CI, a `.tar.gz` or AppImage for Linux), into `dist/packages/`.
- **Names** include the version and target; a `SHA256SUMS` file lists them.
- **Targets that can only be packaged elsewhere** (macOS from Linux) are left to the CI workflow (18.7).

**Acceptance Criteria.**

- Package all produces one package per ready target
- Package names include version and target
- A checksum file lists every package

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [18.4](#184-build-for-every-target) Build for every target; Chassis 7.4 ([#206](https://github.com/KenSuenobu/rust-pushrod/issues/206)) Packaging and releases.

**Technical Stack.** Rust, the packaging tools 7.4 chooses

**Documentation.** `pushrod-docs/docs/chassis/targets.md` (update).

**Epic grouping.** Epic 18: Project targets. Complexity: **S**. Affected modules: `chassis/src/build/package.rs`, `pushrod-docs`.

**Sketch.**

```
dist/packages/  contacts-1.2.0-x86_64-pc-windows-msvc.zip  contacts-1.2.0-x86_64-unknown-linux-gnu.tar.gz  SHA256SUMS
```

### 18.7: CI workflow generator ([#864](https://github.com/KenSuenobu/rust-pushrod/issues/864))

*Issue [#864](https://github.com/KenSuenobu/rust-pushrod/issues/864) `chassis: [18.7] CI workflow generator` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Some targets can't be built on the developer's computer (macOS from Linux), and releases should be built the same way every time.

**Solution / Scope.**

- **Generate** `.github/workflows/chassis.yml`: a matrix with one job per target on a matching runner (macOS targets on a macOS runner), using the catalog's build method, then `chassis check` (12.5) and packaging (18.6), with artifacts uploaded.
- **Regenerated** when targets change; hand edits outside the marked block are kept.
- **Other CI services** are left for plugins (Epic 20).

**Acceptance Criteria.**

- The generated workflow builds every project target, including macOS on a macOS runner
- It runs `chassis check` and uploads the packages
- Changing targets updates the matrix and keeps hand edits

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [18.4](#184-build-for-every-target) Build for every target; Chassis [12.5](#125-chassis-check-validate-a-project-in-ci) `chassis check`: validate a project in CI.

**Technical Stack.** GitHub Actions YAML

**Documentation.** `pushrod-docs/docs/chassis/targets.md` (update).

**Epic grouping.** Epic 18: Project targets. Complexity: **S**. Affected modules: `chassis/src/build/ci.rs` (new), `pushrod-docs`.

**Sketch.**

```yaml
# chassis:begin (generated)
strategy: { matrix: { include: [ {target: x86_64-pc-windows-msvc, os: windows-latest}, {target: universal2-apple-darwin, os: macos-latest} ] } }
# chassis:end
```

## Epic 19: Preview and safety nets ([#812](https://github.com/KenSuenobu/rust-pushrod/issues/812))

See a form at several sizes, scales, and languages at once, and never lose work to a crash.

**Problem.** Form preview (3.9) shows one size in one language. Problems with truncated translations or high-DPI screens are found by users. And a Chassis crash loses everything since the last save.

**Scope.** Preview variants side by side, pseudo-localization to catch truncation, theme preview when theming arrives, autosave with crash recovery, and a local history of every save.

```mermaid
flowchart LR
  F["Form"] --> V1["640×480 · 1×"] & V2["1024×768 · 2×"] & V3["pseudo-locale · 1×"]
  ED["Edits"] --> AS["Autosave journal"] --> RC["Recover after crash"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [19.1](#191-preview-variants-several-sizes-and-scale-factors-at-once-865) ([#865](https://github.com/KenSuenobu/rust-pushrod/issues/865)) | Preview variants: several sizes and scale factors at once | Show a form at several window sizes and scale factors side by side, updating as it's edited. | `chassis`, `chassis-v3`, `designer`, `size/M` | Y | N | V3.4 | M | `chassis/src/designer/variants.rs` (new), `pushrod-docs` |
| [19.2](#192-pseudo-localization-and-language-preview-866) ([#866](https://github.com/KenSuenobu/rust-pushrod/issues/866)) | Pseudo-localization and language preview | Preview a form in each language, and in a pseudo-locale that lengthens and accents every string to find truncation early. | `chassis`, `chassis-v3`, `designer`, `localization`, `size/S` | Y | N | V3.4 | S | `chassis/src/designer/pseudo_locale.rs` (new), `pushrod-docs` |
| [19.3](#193-theme-preview-867) ([#867](https://github.com/KenSuenobu/rust-pushrod/issues/867)) | Theme preview | Preview forms with each theme once Pushrod theming exists. | `chassis`, `chassis-v3`, `designer`, `future`, `size/S`, `theming` | Y | N | V3.4 | S | `chassis/src/designer/variants.rs`, `pushrod-docs` |
| [19.4](#194-autosave-and-crash-recovery-868) ([#868](https://github.com/KenSuenobu/rust-pushrod/issues/868)) | Autosave and crash recovery | Chassis keeps a journal of unsaved changes and offers to restore them after a crash. | `chassis`, `chassis-v3`, `reliability`, `size/M` | N | N | V3.4 | M | `chassis/src/project/journal.rs` (new), `pushrod-docs` |
| [19.5](#195-local-history-869) ([#869](https://github.com/KenSuenobu/rust-pushrod/issues/869)) | Local history | Every save keeps a snapshot, so earlier versions of a form or file can be compared and restored without source control. | `chassis`, `chassis-v3`, `reliability`, `size/S`, `vcs` | Y | N | V3.4 | S | `chassis/src/project/local_history.rs` (new), `pushrod-docs` |

### 19.1: Preview variants: several sizes and scale factors at once ([#865](https://github.com/KenSuenobu/rust-pushrod/issues/865))

*Issue [#865](https://github.com/KenSuenobu/rust-pushrod/issues/865) `chassis: [19.1] Preview variants: several sizes and scale factors at once` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Layouts that look right at the design size break at others, and nobody checks until a user does.

**Solution / Scope.**

- **Variants panel:** add variants (size presets, custom sizes, scale factors 1×, 1.5×, 2×); each renders the form live as it's edited.
- **Problems** (text clipped, widgets overlapping or off-window) are marked on each variant and listed, using the same checks as 3.11.
- **Saved** per form in the workspace settings.

**Acceptance Criteria.**

- Three variants render side by side and update with edits
- Clipped text and overlaps are marked
- Variants are remembered per form

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 3.9 ([#202](https://github.com/KenSuenobu/rust-pushrod/issues/202)) Form preview; Chassis 3.11 ([#221](https://github.com/KenSuenobu/rust-pushrod/issues/221)) Accessibility and usability checks.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/designing-forms.md` (update). Screenshots: `chassis-preview-variants`.

**Epic grouping.** Epic 19: Preview and safety nets. Complexity: **M**. Affected modules: `chassis/src/designer/variants.rs` (new), `pushrod-docs`.

**Sketch.**

```
┌ 640×480 · 1× ┐ ┌ 1024×768 · 2× ┐ ┌ 480×360 · 1× ⚠ ┐
│ …            │ │ …             │ │ [Sav…] clipped │
└──────────────┘ └───────────────┘ └────────────────┘
```

### 19.2: Pseudo-localization and language preview ([#866](https://github.com/KenSuenobu/rust-pushrod/issues/866))

*Issue [#866](https://github.com/KenSuenobu/rust-pushrod/issues/866) `chassis: [19.2] Pseudo-localization and language preview` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Translations are often 30% or more longer than English, and truncation is found only after translating.

**Solution / Scope.**

- **Language selector** in the preview variants (19.1) and the design surface: any language from the string table (2.9).
- **Pseudo-locale:** each string wrapped in brackets, accented, and lengthened by 40% (`[Šåvé çhåñgéš ~~~~]`), so hard-coded strings (not bracketed) and truncation both stand out.
- **Problems** reported as in 19.1.

**Acceptance Criteria.**

- Switching language shows the translated form
- The pseudo-locale lengthens every resource string and reveals hard-coded ones
- Truncation is marked

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [19.1](#191-preview-variants-several-sizes-and-scale-factors-at-once) Preview variants: several sizes and scale factors at once; Chassis 2.9 ([#218](https://github.com/KenSuenobu/rust-pushrod/issues/218)) Localization.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/localization.md` (update).

**Epic grouping.** Epic 19: Preview and safety nets. Complexity: **S**. Affected modules: `chassis/src/designer/pseudo_locale.rs` (new), `pushrod-docs`.

**Sketch.**

```
[ Save changes ]  →  [ [Šåvé çhåñgéš ~~~~] ]   "Cancel" (hard-coded, not bracketed) ⚠
```

### 19.3: Theme preview ([#867](https://github.com/KenSuenobu/rust-pushrod/issues/867))

*Issue [#867](https://github.com/KenSuenobu/rust-pushrod/issues/867) `chassis: [19.3] Theme preview` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** When applications can be themed, designers need to see each theme without running the app.

**Solution / Scope.**

- **Theme selector** in the preview variants (19.1), listing the project's themes and Pushrod's built-in ones.
- **Contrast checks** (3.11) run per theme.
- **Waits** for Pushrod's theme work (Pushrod 8.1); until then, this issue stays in the backlog.

**Acceptance Criteria.**

- Each theme renders as a variant
- Contrast problems are reported per theme

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [19.1](#191-preview-variants-several-sizes-and-scale-factors-at-once) Preview variants: several sizes and scale factors at once; Pushrod 8.1 [#74](https://github.com/KenSuenobu/rust-pushrod/issues/74) Theme for colors and metrics (future).

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/designing-forms.md` (update).

**Epic grouping.** Epic 19: Preview and safety nets. Complexity: **S**. Affected modules: `chassis/src/designer/variants.rs`, `pushrod-docs`.

**Sketch.**

```
┌ Default ┐ ┌ High contrast ┐ ┌ Dark (future) ┐
```

### 19.4: Autosave and crash recovery ([#868](https://github.com/KenSuenobu/rust-pushrod/issues/868))

*Issue [#868](https://github.com/KenSuenobu/rust-pushrod/issues/868) `chassis: [19.4] Autosave and crash recovery` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Any crash (in Chassis, a widget library through the design host, or the machine) loses everything since the last save.

**Solution / Scope.**

- **Journal:** every few seconds of idle time (and on focus loss), unsaved forms, resources, and code buffers are written to `.chassis/recovery/` (outside version control, listed in `.gitignore`), atomically.
- **After a crash:** on reopening the project, a dialog lists recovered items with their times and offers Restore, Compare (diff view, 12.7), or Discard.
- **Settings:** interval, and whether to autosave to the real files instead (off by default).

**Acceptance Criteria.**

- Killing Chassis with unsaved edits and reopening offers to restore them
- Restored edits are identical to what was unsaved
- The journal is cleared on a normal save and exit

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis 2.2 ([#172](https://github.com/KenSuenobu/rust-pushrod/issues/172)) New, open, and save; Chassis [12.7](#127-diff-view) Diff view.

**Technical Stack.** Rust

**Documentation.** `pushrod-docs/docs/chassis/projects.md` (update).

**Epic grouping.** Epic 19: Preview and safety nets. Complexity: **M**. Affected modules: `chassis/src/project/journal.rs` (new), `pushrod-docs`.

**Sketch.**

```
Chassis closed unexpectedly. Recovered changes:
  ☑ main_form     2 min ago     [Compare]
  ☑ handlers.rs   2 min ago     [Compare]
                         [Discard] [Restore]
```

### 19.5: Local history ([#869](https://github.com/KenSuenobu/rust-pushrod/issues/869))

*Issue [#869](https://github.com/KenSuenobu/rust-pushrod/issues/869) `chassis: [19.5] Local history` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Not everything is committed, and undo history is lost when Chassis closes.

**Solution / Scope.**

- **Snapshots** of forms (as 12.1 text) and code files on every save in `.chassis/history/`, pruned by age and size (settings).
- **History view:** a list of snapshots per file with times; compare with the current version (diff view, 12.7, or visual diff, 12.6) and restore.

**Acceptance Criteria.**

- Each save creates a snapshot
- Comparing and restoring a snapshot works
- Old snapshots are pruned by the settings

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [19.4](#194-autosave-and-crash-recovery) Autosave and crash recovery; Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files; Chassis [12.7](#127-diff-view) Diff view; Chassis [12.6](#126-visual-diff-compare-two-versions-of-a-form) Visual diff: compare two versions of a form.

**Technical Stack.** Rust

**Documentation.** `pushrod-docs/docs/chassis/projects.md` (update).

**Epic grouping.** Epic 19: Preview and safety nets. Complexity: **S**. Affected modules: `chassis/src/project/local_history.rs` (new), `pushrod-docs`.

**Sketch.**

```
main_form history:  14:02 · 13:47 · 11:20 · yesterday 17:05      [Compare] [Restore]
```

## Epic 20: Extensibility and onboarding ([#813](https://github.com/KenSuenobu/rust-pushrod/issues/813))

Plugins that add commands, panels, generators, and checks, and a first-run experience that teaches Chassis by doing.

**Problem.** Every IDE that people call premier can be extended, and makes its first hour easy. Chassis has a command catalog (9.1) that an AI assistant drives, but nothing for other tools, and a new user starts from an empty window.

**Scope.** Out-of-process plugins that speak JSON-RPC over stdio and use the command catalog, with panels described as Pushrod forms (so plugins can be written in any language and can't crash Chassis); a plugin manager with permissions; a start page; and an interactive tutorial.

```mermaid
flowchart LR
  PL["Plugin process (any language)"] -- "JSON-RPC over stdio" --> CH["Chassis"]
  CH -- "command catalog (9.1)" --> PL
  PL -- "panel as a form file" --> CH
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [20.1](#201-plugin-api-commands-panels-generators-and-checks-870) ([#870](https://github.com/KenSuenobu/rust-pushrod/issues/870)) | Plugin API: commands, panels, generators, and checks | Plugins run as separate processes, call the command catalog, add commands and menu items, show panels built from form files, and add project checks. | `api`, `chassis`, `chassis-v3`, `extensibility`, `size/L` | N | N | V3.4 | L | `chassis/src/plugins/` (new), `chassis-plugin/` (new crate: Rust client library), `pushrod-docs` |
| [20.2](#202-plugin-manager-and-permissions-871) ([#871](https://github.com/KenSuenobu/rust-pushrod/issues/871)) | Plugin manager and permissions | Install, enable, disable, and update plugins, and grant each only the permissions it needs. | `chassis`, `chassis-v3`, `extensibility`, `size/M` | Y | N | V3.4 | M | `chassis/src/plugins/manager.rs` (new), `pushrod-docs` |
| [20.3](#203-start-page-872) ([#872](https://github.com/KenSuenobu/rust-pushrod/issues/872)) | Start page | A first screen with recent projects, new-project templates, the example projects, and what's new. | `chassis`, `chassis-v3`, `size/S`, `usability` | Y | N | V3.4 | S | `chassis/src/shell/start_page.rs` (new), `pushrod-docs` |
| [20.4](#204-interactive-tutorial-build-your-first-form-873) ([#873](https://github.com/KenSuenobu/rust-pushrod/issues/873)) | Interactive tutorial: build your first form | A guided tour that has the user build a small working app in Chassis, one highlighted step at a time. | `chassis`, `chassis-v3`, `documentation`, `size/M`, `usability` | Y | N | V3.4 | M | `chassis/src/tutorial/` (new), `pushrod-docs` |

### 20.1: Plugin API: commands, panels, generators, and checks ([#870](https://github.com/KenSuenobu/rust-pushrod/issues/870))

*Issue [#870](https://github.com/KenSuenobu/rust-pushrod/issues/870) `chassis: [20.1] Plugin API: commands, panels, generators, and checks` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Teams want their own generators, checks, and tools in the IDE. Loading Rust code into Chassis isn't possible without a stable ABI, and in-process plugins could crash it.

**Solution / Scope.**

- **Process model:** a plugin is an executable declared in a `chassis-plugin.toml` (name, version, entry, permissions, contributions). Chassis starts it and talks JSON-RPC over stdio, the way language servers work.
- **Calls into Chassis:** the command catalog (9.1) with its schemas and undo integration, project reads, and events (selection changed, saved, built).
- **Contributions:** commands (with menu, toolbar, and palette placement), panels (a Pushrod form file plus event callbacks, drawn by Chassis), code generators (run on save or on demand), and checks (added to the error list and `chassis check`, 12.5).
- **Rust client crate** `chassis-plugin` with typed bindings; any language can implement the protocol.
- **A crashing plugin** is restarted once, then disabled with a notice.

**Acceptance Criteria.**

- A sample plugin adds a command, a panel, and a check, written with `chassis-plugin`
- The panel's form is drawn by Chassis and its buttons call back into the plugin
- Plugin commands undo through Chassis
- A crashing plugin doesn't affect Chassis

**Parallelism / Dependencies.** Not parallelizable. Depends on: Chassis 9.1 ([#312](https://github.com/KenSuenobu/rust-pushrod/issues/312)) Command catalog: every designer command by name, with typed arguments; Chassis [12.5](#125-chassis-check-validate-a-project-in-ci) `chassis check`: validate a project in CI.

**Technical Stack.** Rust, JSON-RPC, Pushrod forms

**Documentation.** `pushrod-docs/docs/chassis/plugins.md` ("Writing plugins", Chassis group, new).

**Epic grouping.** Epic 20: Extensibility and onboarding. Complexity: **L**. Affected modules: `chassis/src/plugins/` (new), `chassis-plugin/` (new crate: Rust client library), `pushrod-docs`.

**Sketch.**

```mermaid
sequenceDiagram
  participant C as Chassis
  participant P as plugin
  C->>P: initialize {capabilities}
  P-->>C: contributes {commands, panels, checks}
  C->>P: command.run "acme.generate_crud"
  P->>C: catalog.run "form.add_widget" {…}
```

### 20.2: Plugin manager and permissions ([#871](https://github.com/KenSuenobu/rust-pushrod/issues/871))

*Issue [#871](https://github.com/KenSuenobu/rust-pushrod/issues/871) `chassis: [20.2] Plugin manager and permissions` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Plugins run code on the developer's computer and can change the project; installing one should be deliberate and visible.

**Solution / Scope.**

- **Install** from a folder, a git URL, or a crate (built with `cargo install --root` into Chassis's plugin directory).
- **Permissions** declared in the manifest and shown at install: read project, edit project (through commands only), run processes, network. Ungranted calls are refused.
- **Per project or global,** enable and disable, update, and remove; the same activity log and review mode as the assistant (9.7) can apply to plugin edits (a setting).

**Acceptance Criteria.**

- Installing a plugin shows its permissions and requires confirmation
- Calls outside granted permissions are refused
- Plugins can be enabled per project and disabled

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [20.1](#201-plugin-api-commands-panels-generators-and-checks) Plugin API: commands, panels, generators, and checks; Chassis 9.7 ([#318](https://github.com/KenSuenobu/rust-pushrod/issues/318)) Assistant activity, review mode, and safety.

**Technical Stack.** Rust, Cargo

**Documentation.** `pushrod-docs/docs/chassis/plugins.md` (update).

**Epic grouping.** Epic 20: Extensibility and onboarding. Complexity: **M**. Affected modules: `chassis/src/plugins/manager.rs` (new), `pushrod-docs`.

**Sketch.**

```
acme-crud 0.2.0   wants: read project, edit project      [Cancel] [Install]
```

### 20.3: Start page ([#872](https://github.com/KenSuenobu/rust-pushrod/issues/872))

*Issue [#872](https://github.com/KenSuenobu/rust-pushrod/issues/872) `chassis: [20.3] Start page` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** Chassis opens to an empty window, which tells a new user nothing.

**Solution / Scope.**

- **Sections:** recent projects (with pins), New from template (6.4), Open an example (Epic 8, copied to a chosen folder), Open Folder (16.1), Learn (the tutorial, 20.4, and the docs), and What's new in this version.
- **Shown** when no project is open; a setting to skip it.

**Acceptance Criteria.**

- The start page shows recent projects, templates, examples, and the tutorial
- Opening an example copies it and opens it
- It can be turned off

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 6.4 ([#205](https://github.com/KenSuenobu/rust-pushrod/issues/205)) Project templates; Chassis [16.1](#161-open-existing-cargo-crates-and-workspaces) Open existing Cargo crates and workspaces.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/getting-started.md` (update). Screenshots: `chassis-start-page`.

**Epic grouping.** Epic 20: Extensibility and onboarding. Complexity: **S**. Affected modules: `chassis/src/shell/start_page.rs` (new), `pushrod-docs`.

**Sketch.**

```
Chassis                     Recent: contacts · invoices · stopwatch
[New project ▸]  [Open folder]  [Examples ▸]  [Take the tour]
```

### 20.4: Interactive tutorial: build your first form ([#873](https://github.com/KenSuenobu/rust-pushrod/issues/873))

*Issue [#873](https://github.com/KenSuenobu/rust-pushrod/issues/873) `chassis: [20.4] Interactive tutorial: build your first form` · Chassis v3, phase V3.4 (Rust integration, IDE bridges, polish, and extensibility)*

**Problem Statement.** A rapid-application-development tool should prove itself in the first ten minutes.

**Solution / Scope.**

- **Steps** (a script in the resources): create a project, drop a label, a field, and a button, set properties, double-click the button, type one line of handler code, and run.
- **Each step** highlights the control to use with a flat callout (extra-widgets popover, 1.3), waits for the user to do it (watching the command catalog, 9.1), and checks the result; Skip and Back are always available.
- **Resumable** and repeatable from the start page.

**Acceptance Criteria.**

- A new user can complete the tutorial and run the resulting app
- Each step detects completion and moves on
- The tour can be skipped, resumed, and restarted

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis [20.3](#203-start-page) Start page; Extra widgets 1.3 [#254](https://github.com/KenSuenobu/rust-pushrod/issues/254) Popover: a floating panel anchored to a control; Chassis 9.1 ([#312](https://github.com/KenSuenobu/rust-pushrod/issues/312)) Command catalog: every designer command by name, with typed arguments.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/getting-started.md` (update). Screenshots: `chassis-tutorial-step`.

**Epic grouping.** Epic 20: Extensibility and onboarding. Complexity: **M**. Affected modules: `chassis/src/tutorial/` (new), `pushrod-docs`.

**Sketch.**

```
          ┌───────────────────────────────────────┐
 [Button] │ Step 3 of 8: drag a Button onto the   │
    ▲     │ form, under the text field.  [Skip]   │
    └─────└───────────────────────────────────────┘
```

## Epic 21: Code editor tier 2 ([#814](https://github.com/KenSuenobu/rust-pushrod/issues/814))

Folding, multiple cursors, a minimap, project-wide replace, a diff view, and snippets in `chassis-code-editor`.

**Problem.** The code editor (Pushrod Epic 11) deliberately ships Tier 1 features only. Developers who live in VS Code or RustRover will miss the next tier quickly.

**Scope.** Add the Tier 2 features that Epic 11 lists as out of scope, plus a diff view that the team features (Epic 12) and source control (2.10) reuse. Language servers stay with rust-analyzer (5.8).

```mermaid
flowchart LR
  CE["chassis-code-editor (Tier 1)"] --> F["folding"] & MC["multiple cursors"] & MM["minimap"] & DV["diff view"] & SN["snippets"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [21.1](#211-code-folding-874) ([#874](https://github.com/KenSuenobu/rust-pushrod/issues/874)) | Code folding | Fold functions, blocks, `impl`s, modules, comments, and `use` groups. | `chassis`, `chassis-v3`, `code-editor`, `size/S` | Y | N | V3.5 | S | `chassis-code-editor/src/folding.rs` (new), `pushrod-docs` |
| [21.2](#212-multiple-cursors-and-column-selection-875) ([#875](https://github.com/KenSuenobu/rust-pushrod/issues/875)) | Multiple cursors and column selection | Edit in several places at once: add cursors with Alt+click or Ctrl+D, and select columns with Alt+drag. | `chassis`, `chassis-v3`, `code-editor`, `size/M` | Y | N | V3.5 | M | `chassis-code-editor/src/selection.rs`, `chassis-code-editor/src/command.rs`, `pushrod-docs` |
| [21.3](#213-minimap-876) ([#876](https://github.com/KenSuenobu/rust-pushrod/issues/876)) | Minimap | A narrow overview of the whole file at the right edge, for navigation. | `chassis`, `chassis-v3`, `code-editor`, `size/S` | Y | N | V3.5 | S | `chassis-code-editor/src/minimap.rs` (new), `pushrod-docs` |
| [21.4](#214-find-and-replace-across-the-project-with-regular-expressions-877) ([#877](https://github.com/KenSuenobu/rust-pushrod/issues/877)) | Find and replace across the project, with regular expressions | Search and replace in all files, with regex, case, and whole-word options and a preview. | `chassis`, `chassis-v3`, `code-editor`, `size/S`, `usability` | Y | N | V3.5 | S | `chassis/src/search/replace.rs` (new), `pushrod-docs` |
| [21.5](#215-snippets-878) ([#878](https://github.com/KenSuenobu/rust-pushrod/issues/878)) | Snippets | Insert common code with a few keystrokes: handler bodies, dialog calls, task spawns, with tab stops. | `chassis`, `chassis-v3`, `code-editor`, `size/S`, `usability` | Y | N | V3.5 | S | `chassis-code-editor/src/snippets.rs` (new), `pushrod-docs` |

### 21.1: Code folding ([#874](https://github.com/KenSuenobu/rust-pushrod/issues/874))

*Issue [#874](https://github.com/KenSuenobu/rust-pushrod/issues/874) `chassis: [21.1] Code folding` · Chassis v3, phase V3.5 (Optional: code editor tier 2)*

**Problem Statement.** Handler files grow long; folding keeps the part being worked on in view.

**Solution / Scope.**

- **Ranges** from the tree-sitter syntax tree (Pushrod 11.5), so they're correct for Rust.
- **Gutter arrows**, Ctrl+Shift+[ and ] to fold and unfold, Fold All and Unfold All; generated regions can start folded (a setting).
- **Folded lines** show a `⋯` marker with the line count; search and go-to-line unfold as needed.

**Acceptance Criteria.**

- Functions, impls, modules, comments, and use groups fold
- Folds survive edits elsewhere in the file
- Find unfolds a match inside a fold

**Parallelism / Dependencies.** Parallelizable. Depends on: Pushrod 11.5 [#146](https://github.com/KenSuenobu/rust-pushrod/issues/146) Chassis: Code editor syntax highlighting with tree-sitter.

**Technical Stack.** Rust, tree-sitter

**Documentation.** `pushrod-docs/docs/chassis/code.md` (update).

**Epic grouping.** Epic 21: Code editor tier 2. Complexity: **S**. Affected modules: `chassis-code-editor/src/folding.rs` (new), `pushrod-docs`.

**Sketch.**

```
▸ 12 │ fn on_load(state: &mut AppState, ui: &mut Ui<AppState>) { ⋯ 18 lines }
▾ 31 │ fn on_save_clicked(…) {
```

### 21.2: Multiple cursors and column selection ([#875](https://github.com/KenSuenobu/rust-pushrod/issues/875))

*Issue [#875](https://github.com/KenSuenobu/rust-pushrod/issues/875) `chassis: [21.2] Multiple cursors and column selection` · Chassis v3, phase V3.5 (Optional: code editor tier 2)*

**Problem Statement.** Renaming several fields or aligning values is slow one cursor at a time.

**Solution / Scope.**

- **Cursors:** Alt+click adds one, Ctrl+D adds the next match of the selection, Ctrl+Shift+L adds all matches, Esc returns to one.
- **Column selection:** Alt+drag or Alt+Shift+arrows.
- **Every edit command** applies at every cursor as one undo step; key bindings follow the platform tables (Pushrod 1.28).

**Acceptance Criteria.**

- Typing, deleting, and pasting work at every cursor
- Ctrl+D and Ctrl+Shift+L add cursors at matches
- Column selection works
- Each multi-cursor edit undoes as one step

**Parallelism / Dependencies.** Parallelizable. Depends on: Pushrod 11.1 [#142](https://github.com/KenSuenobu/rust-pushrod/issues/142) Chassis: Code editor crate and editing core; Pushrod 11.4 [#145](https://github.com/KenSuenobu/rust-pushrod/issues/145) Chassis: Code editor undo and redo.

**Technical Stack.** Rust

**Documentation.** `pushrod-docs/docs/chassis/code.md` (update).

**Epic grouping.** Epic 21: Code editor tier 2. Complexity: **M**. Affected modules: `chassis-code-editor/src/selection.rs`, `chassis-code-editor/src/command.rs`, `pushrod-docs`.

**Sketch.**

```
let name│  = …
let email│ = …      ← three cursors, typing applies to all
let phone│ = …
```

### 21.3: Minimap ([#876](https://github.com/KenSuenobu/rust-pushrod/issues/876))

*Issue [#876](https://github.com/KenSuenobu/rust-pushrod/issues/876) `chassis: [21.3] Minimap` · Chassis v3, phase V3.5 (Optional: code editor tier 2)*

**Problem Statement.** Long files are hard to navigate by scrolling.

**Solution / Scope.**

- **Flat rendering:** each line drawn as short blocks in syntax colors (no text), the visible region as a gray dithered band (design philosophy: no translucency).
- **Markers** for errors, breakpoints, search matches, and changes.
- **Click or drag** to scroll; a setting to hide it.

**Acceptance Criteria.**

- The minimap shows the file and the visible region
- Clicking scrolls there
- Error and search markers appear

**Parallelism / Dependencies.** Parallelizable. Depends on: Pushrod 11.2 [#143](https://github.com/KenSuenobu/rust-pushrod/issues/143) Chassis: Code editor view: gutter, visible-line rendering, caret.

**Technical Stack.** Rust, Pushrod

**Documentation.** `pushrod-docs/docs/chassis/code.md` (update).

**Epic grouping.** Epic 21: Code editor tier 2. Complexity: **S**. Affected modules: `chassis-code-editor/src/minimap.rs` (new), `pushrod-docs`.

**Sketch.**

```
│ code …                         ▐▬▬ ▬
│                                ▐▬ ▬▬▬   ← visible region (dithered)
│                                ▐▬▬▬ ▬ •error
```

### 21.4: Find and replace across the project, with regular expressions ([#877](https://github.com/KenSuenobu/rust-pushrod/issues/877))

*Issue [#877](https://github.com/KenSuenobu/rust-pushrod/issues/877) `chassis: [21.4] Find and replace across the project, with regular expressions` · Chassis v3, phase V3.5 (Optional: code editor tier 2)*

**Problem Statement.** Find in project (1.6) finds; renaming a string or a pattern across files still means editing each one.

**Solution / Scope.**

- **Replace field** in the project search panel; regex with capture groups (`regex` crate), case-sensitive, whole word, include and exclude globs.
- **Preview:** each match with before and after; uncheck matches to skip; Replace All applies as one undo step per file.
- **Form files:** matching strings in resources (the string table) are included, through the designer's own edit commands.

**Acceptance Criteria.**

- Replacing across files shows a preview and applies only checked matches
- Regex capture groups work
- Strings in the resource file are replaced through undoable edits

**Parallelism / Dependencies.** Parallelizable. Depends on: Chassis 1.6 ([#216](https://github.com/KenSuenobu/rust-pushrod/issues/216)) Find in project.

**Technical Stack.** Rust, `regex`

**Documentation.** `pushrod-docs/docs/chassis/code.md` (update).

**Epic grouping.** Epic 21: Code editor tier 2. Complexity: **S**. Affected modules: `chassis/src/search/replace.rs` (new), `pushrod-docs`.

**Sketch.**

```
Find  [on_(\w+)_clicked]  .* Aa ab      Replace [handle_$1_click]
☑ src/handlers.rs:12  on_save_clicked → handle_save_click
```

### 21.5: Snippets ([#878](https://github.com/KenSuenobu/rust-pushrod/issues/878))

*Issue [#878](https://github.com/KenSuenobu/rust-pushrod/issues/878) `chassis: [21.5] Snippets` · Chassis v3, phase V3.5 (Optional: code editor tier 2)*

**Problem Statement.** Handlers repeat the same patterns: show a message, open a dialog, start a background task.

**Solution / Scope.**

- **Snippets** with tab stops and placeholders (`${1:name}`), triggered by a prefix and Tab or from completion (5.8).
- **Built-in set** for Pushrod: message dialog, file dialog, `ui.spawn` (14.1), set a property by ID, open a form.
- **User snippets** in the workspace settings.

**Acceptance Criteria.**

- Typing a prefix and Tab inserts the snippet with tab stops
- Built-in Pushrod snippets compile once filled in
- User snippets can be added

**Parallelism / Dependencies.** Parallelizable. Depends on: Pushrod 11.3 [#144](https://github.com/KenSuenobu/rust-pushrod/issues/144) Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods.

**Technical Stack.** Rust

**Documentation.** `pushrod-docs/docs/chassis/code.md` (update).

**Epic grouping.** Epic 21: Code editor tier 2. Complexity: **S**. Affected modules: `chassis-code-editor/src/snippets.rs` (new), `pushrod-docs`.

**Sketch.**

```
msgbox⇥  →  ui.message(${1:"Title"}, ${2:"Message"}, Buttons::Ok);
```

## Work Order

Work in this order. Items in the same phase can run in parallel when their dependencies allow (the Parallel column). Chassis v3 starts after Chassis v2.

**Phase V3.1: Debug, reload, and targets**

- [10.1](#101-debug-configurations-for-vs-code-and-rustrover) Debug configurations for VS Code and RustRover (MVP)
- [10.4](#104-pushrod-devtools-agent-a-debug-only-channel-into-a-running-application) Pushrod devtools agent: a debug-only channel into a running application (MVP)
- [11.1](#111-development-resource-loading-read-the-resource-file-from-disk-in-debug-builds) Development resource loading: read the resource file from disk in debug builds (MVP)
- [18.1](#181-target-catalog-the-platforms-sdl-supports-per-backend) Target catalog: the platforms SDL supports, per backend (MVP)
- [10.2](#102-open-in-your-ide-jump-to-a-file-and-line-and-start-debugging-there) Open in your IDE: jump to a file and line, and start debugging there (MVP)
- [10.3](#103-event-breakpoints-in-the-generated-debug-configurations) Event breakpoints in the generated debug configurations (MVP)
- [10.5](#105-live-inspector-the-running-applications-widgets-in-chassis) Live inspector: the running application's widgets in Chassis
- [10.6](#106-performance-overlay-frame-time-invalidations-and-texture-memory) Performance overlay: frame time, invalidations, and texture memory
- [11.2](#112-reload-a-form-in-place-keeping-widget-state) Reload a form in place, keeping widget state (MVP)
- [18.2](#182-project-targets-choose-where-the-application-runs) Project targets: choose where the application runs (MVP)
- [11.3](#113-save-to-the-running-app-hot-reload-from-chassis) Save to the running app: hot reload from Chassis (MVP)
- [18.3](#183-toolchain-doctor) Toolchain doctor (MVP)
- [11.4](#114-fast-restart-rebuild-and-return-to-the-same-form) Fast restart: rebuild and return to the same form
- [18.4](#184-build-for-every-target) Build for every target (MVP)

**Phase V3.2: Teams and components**

- [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files (MVP)
- [12.7](#127-diff-view) Diff view
- [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas (MVP)
- [16.2](#162-cargotoml-editor-dependencies-and-features) Cargo.toml editor: dependencies and features
- [12.2](#122-git-diff-driver-for-resource-files) Git diff driver for resource files (MVP)
- [12.3](#123-three-way-structural-merge-of-resource-files) Three-way structural merge of resource files (MVP)
- [12.5](#125-chassis-check-validate-a-project-in-ci) `chassis check`: validate a project in CI (MVP)
- [12.6](#126-visual-diff-compare-two-versions-of-a-form) Visual diff: compare two versions of a form
- [13.2](#132-frames-reusable-form-fragments) Frames: reusable form fragments (MVP)
- [13.3](#133-non-visual-components-and-the-component-tray) Non-visual components and the component tray
- [13.5](#135-design-time-api-for-widget-libraries) Design-time API for widget libraries (MVP)
- [13.7](#137-component-manager-add-widget-libraries-from-cratesio) Component manager: add widget libraries from crates.io
- [12.4](#124-conflict-editor-in-chassis) Conflict editor in Chassis
- [13.4](#134-standard-non-visual-components) Standard non-visual components
- [13.6](#136-custom-property-editors-and-component-editors) Custom property editors and component editors

**Phase V3.3: Data and testing**

- [14.1](#141-background-work-bridge-run-tasks-off-the-ui-thread-and-post-results-back) Background work bridge: run tasks off the UI thread and post results back
- [15.1](#151-test-explorer) Test explorer
- [14.2](#142-data-source-components-databases-and-files) Data source components: databases and files
- [15.2](#152-ui-test-recorder) UI test recorder
- [15.4](#154-golden-image-review) Golden image review
- [15.5](#155-code-coverage-in-the-gutter) Code coverage in the gutter
- [14.3](#143-query-designer-sql-to-typed-rust) Query designer: SQL to typed Rust
- [14.5](#145-report-designer-banded-reports) Report designer: banded reports
- [15.3](#153-checks-while-recording-properties-and-golden-screenshots) Checks while recording: properties and golden screenshots
- [14.4](#144-data-aware-binding-lists-tables-the-data-grid-and-fields) Data-aware binding: lists, tables, the data grid, and fields
- [14.6](#146-report-output-pdf-export-and-printing) Report output: PDF export and printing

**Phase V3.4: Rust integration, IDE bridges, polish, and extensibility**

- [16.1](#161-open-existing-cargo-crates-and-workspaces) Open existing Cargo crates and workspaces
- [16.3](#163-rustfmt-and-clippy) rustfmt and Clippy
- [16.4](#164-f1-help-widget-documentation-and-rust-docs) F1 help: widget documentation and Rust docs
- [16.5](#165-run-configurations) Run configurations
- [17.1](#171-bridge-protocol-chassis-commands-for-other-editors) Bridge protocol: Chassis commands for other editors
- [18.6](#186-package-for-each-target) Package for each target
- [18.7](#187-ci-workflow-generator) CI workflow generator
- [19.1](#191-preview-variants-several-sizes-and-scale-factors-at-once) Preview variants: several sizes and scale factors at once
- [19.4](#194-autosave-and-crash-recovery) Autosave and crash recovery
- [20.1](#201-plugin-api-commands-panels-generators-and-checks) Plugin API: commands, panels, generators, and checks
- [17.2](#172-vs-code-extension) VS Code extension
- [17.3](#173-intellij-and-rustrover-plugin) IntelliJ and RustRover plugin
- [18.5](#185-run-on-another-target-wine-qemu-or-a-device) Run on another target: Wine, QEMU, or a device
- [19.2](#192-pseudo-localization-and-language-preview) Pseudo-localization and language preview
- [19.3](#193-theme-preview) Theme preview
- [19.5](#195-local-history) Local history
- [20.2](#202-plugin-manager-and-permissions) Plugin manager and permissions
- [20.3](#203-start-page) Start page
- [20.4](#204-interactive-tutorial-build-your-first-form) Interactive tutorial: build your first form

**Phase V3.5: Optional: code editor tier 2**

- [21.1](#211-code-folding) Code folding
- [21.2](#212-multiple-cursors-and-column-selection) Multiple cursors and column selection
- [21.3](#213-minimap) Minimap
- [21.4](#214-find-and-replace-across-the-project-with-regular-expressions) Find and replace across the project, with regular expressions
- [21.5](#215-snippets) Snippets

## Epic 22: RAD ease: the Visual Basic and Delphi feel

Added 2026-12-20. **Pulled forward into Chassis v2:** each issue is in the Chassis v2 milestone and in the Order of Execution's Chassis v2 part (steps 324 to 333).

**Problem.** The other epics give Chassis Delphi's feature list. What made Visual Basic and Delphi loved was how little it took to get a working program: one loop (drop a button, double-click, type a line, F5), no code for common behaviors, forms straight from data, real-looking forms while designing, and icons that made every program look finished.

**Scope.** Measure the loop and fix what slows it (22.1); an image list and a bundled icon set (22.2, 22.3); common actions chosen in the inspector, which Chassis writes as Rust (22.4); forms from Rust structs, in code and in the designer (22.5, 22.6); task-sized handler recipes (22.7); sample data at design time, with live data once 14.4 exists (22.8); and the Showcase in the browser, so anyone can try Pushrod in seconds (22.9, 22.10). Issues 22.2, 22.5, 22.9 and 22.10 change Pushrod and are filed with the `pushrod:` prefix.

```mermaid
flowchart LR
  T["22.1 the 60-second test"] --> F["frictions filed as issues"]
  IL["22.2 image list and icons"] --> IP["22.3 icon picker"]
  D["22.5 derive(Form)"] --> NF["22.6 new form from struct"]
  A["#67 actions by name"] & B["#222 bindings in the inspector"] --> BH["22.4 common actions"]
  SD["22.8 sample data"] -.-> L["14.4 live data"]
  W["22.9 web Showcase"] --> P["22.10 published on the docs site"]
```

| Issue | Title | Summary | Labels | Parallel | MVP | Phase | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|---|
| [22.1](#221-the-60-second-test-from-a-new-project-to-a-running-click-in-under-a-minute) ([#621](https://github.com/KenSuenobu/rust-pushrod/issues/621)) | The 60-second test: from a new project to a running click in under a minute | A timed, scripted walkthrough of the Visual Basic loop, checked in CI, with every friction it finds filed and fixed. | `chassis`, `chassis-v2`, `usability`, `size/S` | N | N | V2 | S | `chassis/tests/sixty_seconds.rs (new), pushrod-docs` |
| [22.2](#222-image-list-and-a-bundled-icon-set) ([#622](https://github.com/KenSuenobu/rust-pushrod/issues/622)) | Image list and a bundled icon set | A non-visual image list resource that buttons, menus, toolbars, lists and trees take icons from by name, and a permissively licensed icon set bundled with Pushrod. | `widget`, `resources`, `size/M` | Y | N | V2 | M | `src/resources/image_list.rs (new), pushrod-icons (new crate), pushrod-showcase, pushrod-docs` |
| [22.3](#223-icon-picker-in-the-inspector) ([#623](https://github.com/KenSuenobu/rust-pushrod/issues/623)) | Icon picker in the inspector | Choose an icon for a button, menu item or toolbar item from the bundled set or the project's image lists, with search, in the inspector. | `chassis`, `chassis-v2`, `inspector`, `usability`, `size/S` | N | N | V2 | S | `chassis/src/inspector/icon_picker.rs (new), docs/mockups, pushrod-docs` |
| [22.4](#224-common-actions-chosen-in-the-inspector-written-as-rust) ([#624](https://github.com/KenSuenobu/rust-pushrod/issues/624)) | Common actions chosen in the inspector, written as Rust | Give an event a common action from a short list (show a form, close, show a message, set a property, run an action); Chassis writes readable Rust for it. | `chassis`, `chassis-v2`, `inspector`, `events`, `usability`, `size/M` | N | N | V2 | M | `chassis/src/inspector/behaviors.rs (new), chassis/src/code/generate.rs, docs/mockups, pushrod-docs` |
| [22.5](#225-deriveform-a-form-from-a-rust-struct) ([#625](https://github.com/KenSuenobu/rust-pushrod/issues/625)) | `#[derive(Form)]`: a form from a Rust struct | Derive an edit form from a struct: a labelled field per member chosen from its type, validation from the type, and two-way binding to the value. | `forms`, `codegen`, `size/M` | Y | N | V2 | M | `pushrod-derive (new crate), examples/derive_form.rs (new), pushrod-docs` |
| [22.6](#226-new-form-from-a-struct) ([#626](https://github.com/KenSuenobu/rust-pushrod/issues/626)) | New form from a struct | File → New form from struct… lists the project's structs and lays out an editable form for the one chosen, the designer's version of `#[derive(Form)]`. | `chassis`, `chassis-v2`, `designer`, `codegen`, `size/S` | N | N | V2 | S | `chassis/src/designer/from_struct.rs (new), docs/mockups, pushrod-docs` |
| [22.7](#227-handler-recipes-in-the-code-tab) ([#627](https://github.com/KenSuenobu/rust-pushrod/issues/627)) | Handler recipes in the Code tab | A searchable library of task-sized handler recipes (open a file and load it, fill a list, start a timer, confirm before closing), inserted with the widget names filled in. | `chassis`, `chassis-v2`, `code`, `usability`, `size/S` | Y | N | V2 | S | `chassis/src/code/recipes.rs (new), chassis/recipes/ (new), docs/mockups, pushrod-docs` |
| [22.8](#228-sample-data-at-design-time) ([#628](https://github.com/KenSuenobu/rust-pushrod/issues/628)) | Sample data at design time | Lists, tables and trees show rows in the designer from a sample-data file, so a form looks real while it is designed; live rows from a data source follow when data-aware binding (14.4) exists. | `chassis`, `chassis-v2`, `designer`, `size/S` | Y | N | V2 | S | `chassis/src/designer/sample_data.rs (new), docs/mockups, pushrod-docs` |
| [22.9](#229-the-showcase-in-the-browser-an-experimental-webassembly-build) ([#629](https://github.com/KenSuenobu/rust-pushrod/issues/629)) | The Showcase in the browser: an experimental WebAssembly build | Build the Pushrod Showcase for the web with SDL through Emscripten, so anyone can try Pushrod in a browser tab; experimental, and documented as such. | `showcase`, `portability`, `size/M` | Y | N | V2 | M | `pushrod-showcase, pushrod-sdl2, .github/workflows, pushrod-docs` |
| [22.10](#2210-try-pushrod-in-your-browser-the-web-showcase-on-the-docs-site) ([#630](https://github.com/KenSuenobu/rust-pushrod/issues/630)) | Try Pushrod in your browser: the web Showcase on the docs site | Publish the web Showcase (22.9) on the documentation site, link it from the README, and keep it current with each release. | `showcase`, `documentation`, `size/S` | N | N | V2 | S | `pushrod-docs, README.md, .github/workflows` |

### 22.1: The 60-second test: from a new project to a running click in under a minute

**Issue:** [#621](https://github.com/KenSuenobu/rust-pushrod/issues/621) · `chassis:` · Complexity **S** · Parallel **N**

**Problem Statement.** What made Visual Basic and Delphi feel magical was one loop: drop a button, double-click it, type one line, press F5, and it runs. Chassis has every piece of that loop (designer, inspector, handlers, build and run), but nothing measures whether the loop is fast and obvious as a whole.

**Solution / Scope.**

- Write the loop down as the test, in `pushrod-docs/docs/chassis/sixty-seconds.md`: **New project → drop a button and a label → double-click the button → type `label.set_text("Hello")` → F5 → the window runs and the click works**, under 60 seconds, with no terminal.
- A UI-driven test in `chassis/tests/` that performs the loop through the command catalog and design-mode hooks, builds and runs the project, clicks the button in the running app, and checks the label. It records the time for each stage (create, place, handler, build, run).
- A first build may take longer than a minute; the test separates *build time* (reported, cached by CI) from *the user's steps*, which must stay under 60 seconds of input.
- Every friction found (an extra dialog, an unclear default, a slow first build, a missing shortcut) is filed as its own issue, labelled `usability`, and listed in the page.
- A video of the loop, side by side: the first attempt and the result after the fixes.

**Acceptance Criteria.**

- The loop is written down as the test on the docs site
- The UI test runs in CI and reports the time of each stage
- The user's steps take under 60 seconds; build time is reported separately
- Every friction found is filed as an issue and listed

**Parallelism / Dependencies.** None. First in the group.

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.2: Image list and a bundled icon set

**Issue:** [#622](https://github.com/KenSuenobu/rust-pushrod/issues/622) · `pushrod:` · Complexity **M** · Parallel **Y**

**Problem Statement.** Visual Basic and Delphi both had an image list: one component holding a form's icons, which buttons, menus, toolbars and tree views referred to by index. Pushrod has images and icons in the resource file, but no shared list for a form, and no icon set, so every application draws or finds its own icons and most demos look unfinished.

**Solution / Scope.**

- An `ImageList` resource: a named, ordered set of icons at one logical size with 1x and 2x images, stored in the resource file and loaded by typed ID.
- Buttons, menu items, toolbar items, list rows and tree nodes take an icon from an image list by name (`icon("save")`), in addition to an image.
- A bundled icon set in its own crate, `pushrod-icons`, with a permissive license (MIT, Apache-2.0 or ISC; the license file included and checked by `cargo-deny`): the common actions (new, open, save, cut, copy, paste, undo, redo, find, settings, add, remove, edit, refresh, info, warning, error, help) and arrows, at 16 and 24 logical pixels.
- Monochrome icons follow the widget's text color, so they work in light and dark themes and in disabled states.
- Showcase page: the image list and the icon set, with every icon and its name.

**Acceptance Criteria.**

- An image list loads from the resource file and supplies icons by name to buttons, menus, toolbars, lists and trees
- The icon set's license is included and passes `cargo-deny`
- Icons follow the text color in light, dark and disabled states
- A Showcase page lists every icon by name

**Parallelism / Dependencies.** None.

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.3: Icon picker in the inspector

**Issue:** [#623](https://github.com/KenSuenobu/rust-pushrod/issues/623) · `chassis:` · Complexity **S** · Parallel **N**

**Problem Statement.** With an image list and an icon set (22.2), choosing an icon should take one click, not typing a name.

**Solution / Scope.**

- Mockup first, in `docs/mockups/`.
- Every `icon` property in the inspector opens a picker: a searchable grid of the bundled set and the project's image lists, with names shown on hover.
- Choosing an icon from the bundled set adds it to the form's image list (creating one if needed), so the project carries only the icons it uses.
- The design surface shows the chosen icon at once.

**Acceptance Criteria.**

- Picking an icon sets the property and shows it on the design surface
- Search finds icons by name
- Only the icons used are added to the project's image list
- The picker matches its mockup

**Parallelism / Dependencies.** After 22.2 ([#622](https://github.com/KenSuenobu/rust-pushrod/issues/622)).

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.4: Common actions chosen in the inspector, written as Rust

**Issue:** [#624](https://github.com/KenSuenobu/rust-pushrod/issues/624) · `chassis:` · Complexity **M** · Parallel **N**

**Status:** done (#624). A click on an Events tab row with no code, an empty handler, or a handler Chassis wrote opens the Action dialog (`chassis/src/inspector/action_dialog.rs`): show a form (modal or not), close this form (accepted or canceled), show a message, set a property (to a value or another property), run an action from the action list, or open a URL. Chassis writes the handler's body as short, commented Rust whose first line names the action (`chassis/src/inspector/behaviors.rs`); the form file does not change. A body changed by hand shows `edited in code` and is never overwritten. The handlers call the generated `src/generated/common_actions.rs`, which opens any form in a window of its own and records how it was closed, and each wiring tells it which form a window shows. Renaming a widget or form keeps Chassis's actions in step. Pushrod gains `Ui::open_url`. Handler generation lives in `behaviors.rs`; there is no `chassis/src/code/generate.rs`. Tests: `chassis/tests/common_actions.rs`. Docs: `pushrod-docs/docs/chassis/common-actions.md`, `events-and-code.md`, `projects-and-resources.md`. Mockup: `docs/mockups/22.4-1.png`.

**Problem Statement.** Visual Basic succeeded partly because its language was easy. Rust isn't, and a beginner who wants a button to open a second form shouldn't have to learn closures and ownership first. Delphi's actions and LiveBindings showed that the common cases need no code at all.

**Solution / Scope.**

- Mockup first, in `docs/mockups/`.
- In the Events tab, an event can take a **common action**, chosen from a list: show a form (modal or not), close this form, show a message, set a property of a widget (to a value or another property), run an action from the action list, or open a URL.
- Chassis writes the handler and connects the event to it. The form file stores nothing about it ([decision 1](decisions/0001-the-form-describes-rust-decides.md)).
- What Chassis writes is short, commented Rust in the form's own handler file. Once someone changes it, it is theirs: Chassis shows it as **edited in code** and never overwrites it. **Show Code** goes to it, so each action teaches the language.
- Close this form reports that it was canceled or accepted, so the program can still decide what that means.

**Acceptance Criteria.**

- A button opens a second form, and another closes it, with no code typed
- The form file is the same before and after choosing an action: the action is only in the Rust
- The handler is working, commented Rust, and choosing another action replaces it unless it was edited
- Handlers that Chassis wrote and handlers that someone edited are told apart in the Events tab

**Parallelism / Dependencies.** After Pushrod 6.8 (#67, bind actions by name) and Chassis 4.6 (#222, data bindings in the inspector).

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.5: `#[derive(Form)]`: a form from a Rust struct

**Issue:** [#625](https://github.com/KenSuenobu/rust-pushrod/issues/625) · `pushrod:` · Complexity **M** · Parallel **Y**

**Problem Statement.** Delphi's database form wizard made an edit form from a table in one step. Rust programs keep their data in structs, and writing the matching form by hand (a label, a field, a validator and a binding for every member) is the most repetitive code in a GUI application.

**Solution / Scope.**

- A `pushrod-derive` crate with `#[derive(Form)]` for structs with named fields.
- The field chosen from the type: `String` → text field; integers and floats → number field (with `#[form(min, max)]`); `bool` → check box; an enum with unit variants → choice button; `Option<T>` → the field for `T` with an empty state; `chrono` dates (feature) → date field when the extra widgets provide one.
- Attributes: `#[form(label = "...", help = "...", skip, read_only, multiline, password)]`.
- The generated form lays the fields out in Pushrod's Form layout, validates with Pushrod form validation (#466), and binds two ways to a `&mut` value: `Person::form(&mut person)`.
- Errors at compile time name the field and the unsupported type.
- Documentation page and an example.

**Acceptance Criteria.**

- A struct with text, number, bool, enum and optional members gets a working edit form with one derive
- Edits update the value; invalid input shows field errors and keeps OK disabled
- Unsupported types fail at compile time with a clear message
- Example and documentation page published

**Parallelism / Dependencies.** None (form validation #466 is done).

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.6: New form from a struct

**Issue:** [#626](https://github.com/KenSuenobu/rust-pushrod/issues/626) · `chassis:` · Complexity **S** · Parallel **N**

**Status:** done (#626). `chassis/src/designer/from_struct.rs` finds the structs, makes the form, and generates its binding. `FormChoice` enums and `multiline` and `password` texts are listed and skipped, since a form file cannot hold their widgets yet. Tests in `chassis/tests/from_struct.rs`. Docs: `pushrod-docs/docs/chassis/form-from-struct.md`.

**Problem Statement.** The derive (22.5) makes a fixed form in code. In Chassis, the same starting point should become a normal form that can then be rearranged and styled in the designer.

**Solution / Scope.**

- Mockup first, in `docs/mockups/`.
- File → **New form from struct…** lists the project's structs with named fields (found by parsing the crate with `syn`), with a preview.
- Choosing one creates a form with the same fields, labels and validation as `#[derive(Form)]` (22.5), placed in a Form layout and bound to the struct, which the designer can then change like any other form.
- Members of unsupported types are listed and skipped, not guessed.

**Acceptance Criteria.**

- A struct in the project becomes an editable form in two clicks
- The form builds, runs and edits the struct's value
- Unsupported members are listed and skipped
- The dialog matches its mockup

**Parallelism / Dependencies.** After 22.5 ([#625](https://github.com/KenSuenobu/rust-pushrod/issues/625)).

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.7: Handler recipes in the Code tab

**Issue:** [#627](https://github.com/KenSuenobu/rust-pushrod/issues/627) · `chassis:` · Complexity **S** · Parallel **Y**

**Problem Statement.** Beginners know what they want a handler to do, not how to say it in Rust and Pushrod. Snippets (21.5) are keystroke shortcuts for people who already know the code; recipes are the next step up: whole small tasks, explained.

**Solution / Scope.**

- Mockup first, in `docs/mockups/`.
- A **Recipes** button in the Code tab opens a searchable list. Each recipe has a title, a one-line explanation, and code with placeholders for the form's widgets, which are filled in from the current form (a choice when there are several).
- The first set (about 20): show a message; ask a yes/no question; open a file and load its text into a text area; save a text area to a file; fill a list or table from a `Vec`; start and stop a timer; validate fields before OK; enable a button when fields are filled; confirm before closing; copy to the clipboard; open a URL; switch pages in a tab view.
- Recipes are plain files in `chassis/recipes/`, so adding one is a pull request; the AI assistant (Epic 9) can use them as examples.

**Acceptance Criteria.**

- A recipe inserts compiling code with the form's widget names filled in
- Search finds recipes by words in the title and explanation
- The first set of about 20 recipes builds in CI against a test form
- The recipes browser matches its mockup

**Parallelism / Dependencies.** None (the code view is done).

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.8: Sample data at design time

**Issue:** [#628](https://github.com/KenSuenobu/rust-pushrod/issues/628) · `chassis:` · Complexity **S** · Parallel **Y**

**Status:** done (#628). `chassis/src/designer/sample_data.rs` fills list views and table views on the design surface; `pushrod.table_view` is now registered, so a form can hold a table. There is no tree widget yet, so trees are not covered. Tests in `chassis/tests/sample_data.rs` and `pushrod-widgets/tests/registry_table.rs`. Docs: `pushrod-docs/docs/chassis/sample-data.md`.

**Problem Statement.** Delphi's grids showed real rows while the form was being designed. In Chassis, a list or table is empty until the application runs, so column widths, row heights and layouts are guessed.

**Solution / Scope.**

- Mockup first, in `docs/mockups/`.
- A list, table or tree can name a sample-data file (CSV or JSON) in the inspector; the designer fills it from that file. The file is a project resource and is not shipped unless the project says so.
- The inspector offers "Generate sample data" for a table's columns: fictional placeholder values (CONTRIBUTING.md's sample-data rules), never real names.
- When data-aware binding (Chassis v3, 14.4) exists, a bound widget shows live rows from its data source instead, with a switch back to sample data.

**Acceptance Criteria.**

- A table shows rows from a sample-data file in the designer
- Generated sample data is fictional and passes `scripts/check_sample_data.py`
- Sample data isn't shipped in the built application unless chosen
- The inspector setting matches its mockup

**Parallelism / Dependencies.** None now; 14.4 (Chassis v3) adds live rows later.

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.9: The Showcase in the browser: an experimental WebAssembly build

**Issue:** [#629](https://github.com/KenSuenobu/rust-pushrod/issues/629) · `pushrod:` · Complexity **M** · Parallel **Y**

**Problem Statement.** The quickest way for someone to see what Pushrod does is to try it, and today that means installing Rust and SDL. A browser build of the Showcase makes that ten seconds from the README.

**Solution / Scope.**

- Build `pushrod-showcase` for `wasm32-unknown-emscripten` with the SDL2 backend (SDL2 supports Emscripten), behind a `web` feature; no change to Pushrod's public API.
- Note what differs in the browser (no native file chooser or multiple OS windows; clipboard through the browser) and degrade those pages gracefully.
- A CI job builds the web Showcase and keeps the artifact.
- WebAssembly stays **experimental** in the target catalog; this ticket proves the path, it doesn't promise support.

**Acceptance Criteria.**

- The Showcase builds for the web in CI
- It runs in current Chrome, Firefox and Safari, with the differences listed on its pages
- No change to the public API (`cargo semver-checks` passes)

**Parallelism / Dependencies.** None.

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

### 22.10: Try Pushrod in your browser: the web Showcase on the docs site

**Issue:** [#630](https://github.com/KenSuenobu/rust-pushrod/issues/630) · `pushrod:` · Complexity **S** · Parallel **N**

**Status:** done (#630). `.github/workflows/docs.yml` builds the web Showcase from the newest release tag and publishes it at `/showcase/`; the README and the docs home page link to it. Docs: `pushrod-docs/docs/platforms/web.md`.

**Problem Statement.** A browser build helps only if people find it.

**Solution / Scope.**

- The docs site deploy includes the web Showcase at `/showcase/`, built from the release tag.
- The README and the docs home page link to it at the top: "Try Pushrod in your browser".
- The page says plainly that the web build is experimental, and links to installing Pushrod for real.

**Acceptance Criteria.**

- The web Showcase is published with the docs site from the release tag
- The README and docs home link to it
- The experimental note and install link are on the page

**Parallelism / Dependencies.** After 22.9 ([#629](https://github.com/KenSuenobu/rust-pushrod/issues/629)).

**Documentation.** The page for the feature under `pushrod-docs/`, its screenshots, and a release note.

## Action Plan

```mermaid
flowchart LR
  V2["Chassis v2"] --> A["V3.1 Debug, reload, and targets"]
  A --> B["V3.2 Teams and components"]
  B --> Cc["V3.3 Data and testing"]
  B --> D["V3.4 Integration, IDE bridges, polish, extensibility"]
  Cc --> D
  D -.-> E["V3.5 Optional: code editor tier 2"]
  P["Pushrod: devtools, form reload, components, design-time API, background work"] --> A
  P --> B
  P --> Cc
```

- **V3.1 Debug, reload, and targets** (the MVP's first half): IDE debug configurations, Open in IDE, event breakpoints, the Pushrod devtools agent, hot reload, the target catalog, the toolchain doctor, and Build all. Demo: debug a handler in VS Code from Chassis, change a form while the app runs, then build it for Windows and Linux ARM64 from one Linux computer.
- **V3.2 Teams and components** (the MVP's second half): the text form format, git diff and merge, `chassis check`, the diff view, the design host, frames, and the design-time API. Demo: two branches change a form and merge cleanly; a third-party widget is placed from the palette.
- **V3.3 Data and testing:** background work, data sources, the query designer, data-aware binding, reports, the test explorer, and the UI test recorder. Demo: a master–detail database form with a recorded UI test and a PDF report.
- **V3.4 Integration, IDE bridges, polish, and extensibility:** existing projects, Rust tooling, the VS Code and RustRover bridges, running and packaging other targets, the CI workflow, preview variants, autosave, plugins, and the tutorial. Demo: adopt an existing crate, jump between RustRover and the designer, then release packages for every target.
- **Epic 22, RAD ease** is not a V3 phase: it was pulled forward into Chassis v2 on 2026-12-20 (Order of Execution steps 324 to 333).
- **V3.5 Optional: code editor tier 2:** folding, multiple cursors, a minimap, project-wide find and replace, and snippets, for developers who prefer to stay in Chassis. It is last because most developers will edit code in their IDE.

Each phase ends with a checkpoint video, like the Order of Execution's other phases. Issues 10.4, 11.2, 13.3, 13.4, 13.5, 14.1 change the Pushrod crates, so they are filed with the `pushrod:` title prefix in the Pushrod project, and must land before the Chassis issues that use them.

## Open Questions

- **Design host (13.1) vs. a rebuilt Chassis.** The design host keeps Chassis one binary and isolates third-party code, at the cost of an extra process and pixel transfer. The alternative is building a project-specific Chassis binary that links the project's widget libraries. The design host is recommended.
- **Binary vs. text resource files.** This roadmap keeps the binary `.prsc` format and adds a canonical text rendering for diffs and merges (12.1 to 12.3). Making the text format the stored format (as Delphi did with DFM files) would make hosted code review work without CI help, at the cost of load speed and a format change.
- **Async runtime for data (14.1, 14.2).** `sqlx` needs an async runtime; Pushrod has none. The bridge makes Tokio an optional feature rather than a requirement of Pushrod.
- **Plugins out of process (19.1).** Recommended for safety and language independence; in-process WebAssembly plugins would be faster but add a runtime.
- **Debugger in Chassis or in the IDE.** Decided: debugging is handed to VS Code and RustRover (Epic 10), which already do it well. A built-in Debug Adapter Protocol client remains possible later as a plugin (Epic 20) if developers ask for it.
- **Targets in the MVP.** Project targets (18.1 to 18.4) are proposed for the MVP because cross-compiling is hard to set up in other IDEs and easy to get right once. They could move to V3.4 if the MVP needs to be smaller.
- **Rust version.** New dependencies (`sqlx`, `notify`, a PDF writer) follow the project's policy: the minimum supported Rust version stays near the latest stable release.

## Sources

- [Getting started with lldb-dap](https://lldb.llvm.org/use/lldbdap.html) (LLVM): a DAP server for LLDB, usable from any IDE that supports the protocol; runs LLDB commands before launch and supports function breakpoints.
- [CodeLLDB](https://github.com/vadimcn/codelldb/blob/master/MANUAL.md) (VS Code extension): its manual documents the `cargo` launch property and `preRunCommands`.
- [Run/debug configurations](https://www.jetbrains.com/help/rust/run-debug-configuration.html) (RustRover documentation): configurations stored as project files in `.idea/runConfigurations`.
- [Command line interface](https://code.visualstudio.com/docs/configure/command-line) (VS Code documentation): `code --goto file:line:column`.
- [Platform support](https://doc.rust-lang.org/rustc/platform-support.html) (The rustc book): Rust's target tiers.
- [SDL platforms](https://wiki.libsdl.org/SDL3/README-platforms) (SDL wiki): the platforms SDL3 is known to work on, including consoles through NDA-only forks.
- [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild): cross-compiling with Zig as the linker, including a chosen glibc version and macOS universal binaries.
- [cargo-xwin](https://github.com/rust-cross/cargo-xwin): building Windows MSVC targets from Linux and macOS with the Microsoft CRT and Windows SDK.
- [cross](https://github.com/cross-rs/cross): cross-compiling and running tests through Docker images and QEMU.
- [Xcode and Apple SDKs Agreement](https://www.apple.com/legal/sla/docs/xcode.pdf) (Apple): Apple's SDKs may only be used on Apple-branded computers.
- [gitattributes](https://www.kernel.org/pub/software/scm/git/docs/gitattributes.html) (Git manual): `diff` and `merge` attributes, external diff drivers and `textconv`.
- [Machine-readable output](https://nexte.st/docs/machine-readable) (cargo-nextest): JSON test lists, JUnit output, and experimental libtest JSON.
- [Finish the libtest json output experiment](https://rust-lang.github.io/rust-project-goals/2026/libtest-json.html) (Rust project goals 2026): libtest's JSON output is still being stabilized.
- [Working with Frames](https://docwiki.embarcadero.com/RADStudio/Athens/en/Working_with_Frames) (RAD Studio documentation): frames as reusable containers that nest and sit on the palette.
- [sqlx](https://docs.rs/crate/sqlx/latest) (docs.rs): async SQL for PostgreSQL, MySQL, and SQLite with optional compile-time-checked queries.
- Chassis roadmap: [`ROADMAP_CHASSIS.md`](ROADMAP_CHASSIS.md); Pushrod roadmap: [`ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md`](ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md); extra widgets: [`ROADMAP_EXTRA_WIDGETS.md`](ROADMAP_EXTRA_WIDGETS.md).
- Ideas (not names or artwork) from Delphi (frames, non-visual components, design-time packages, text form files), Visual Studio and Xcode (debugger, live view inspection), Qt's GammaRay (runtime object inspection), and Slint (live preview).
