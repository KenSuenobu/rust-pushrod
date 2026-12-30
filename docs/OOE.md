# Order of Execution

The complete plan of action for Pushrod, Chassis, and `pushrod-extra-widgets`: **every open issue in the exact order to do it**, one step at a time, from the first Pushrod commit to Chassis v4 and the extra widgets. Each step is one piece of work, one pull request, and one video.

**499 steps:** 471 issues and 28 checkpoints (releases and phase demos). The order is generated from the roadmaps and checked: every step comes after everything it depends on.

## How to use this document

- **Work top to bottom.** Don't skip ahead: later steps assume earlier ones are merged.
- **Pushrod 1.0.0 is cut** (2026-12-14). Work next from [Next steps after 1.0](#next-steps-after-10), in the order it gives: Pushrod 1.1, then the Chassis MVP, with the deferred 1.x steps alongside.
- **One step, one pull request, one video.** Each step lists what it delivers, which earlier steps it builds on, and an on-camera checklist taken from the issue's acceptance criteria. Show each item working in the video, and the step is done.
- **Done steps** keep their number (marked *done*), so the series numbering never shifts; their videos can be recaps.
- **Checkpoints** are episodes of their own: a release or the end of a phase, demonstrating everything built so far.
- **Every step ships its documentation** (Docusaurus pages, full doc headers, changelog entry), as CONTRIBUTING.md requires.
- **Effort** is a rough size for each open step, for one developer: **S** about a day, **M** two to four days, **L** one to two weeks, **XL** more than two weeks (consider splitting it). Done steps show —.
- **Suggested video title:** `Pushrod #<step>: <title>` (or `Chassis #<step>: ...`, `Extra Widgets #<step>: ...`), so the series sorts in order on YouTube.

Sources: [Pushrod roadmap](ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md), [Chassis roadmap](ROADMAP_CHASSIS.md) (Action Plan), [extra widgets roadmap](ROADMAP_EXTRA_WIDGETS.md), [GitHub projects](PROJECTS.md). When a roadmap changes, regenerate this file.

## Overview

| Part | Steps | Result |
|---|---|---|
| [Part 1: Pushrod v0.1, dialog applications](#part-1-pushrod-v01-dialog-applications) | 1 to 56 (56) | Everything needed to build and ship real dialog-style applications with Pushrod, ending with the first crates.io release. |
| [Part 2: Pushrod v0.2, forms and resources](#part-2-pushrod-v02-forms-and-resources) | 57 to 70 (14) | Forms, form files, and resources by ID (the runtime foundation for Chassis), plus input methods, mnemonics, accessibility, and specs. |
| [Part 3: Pushrod Showcase, the interactive demo of every widget](#part-3-pushrod-showcase-the-interactive-demo-of-every-widget) | 71 to 78 (8) | One application that shows every widget and core feature live, with a property panel, an event log, and source code. |
| [Part 4: Chassis M1: core without UI](#part-4-chassis-m1-core-without-ui) | 79 to 84 (6) | Project model, resource access, code generation, and a command-line generator, all testable without a window. |
| [Part 5: Chassis M2: shell and project](#part-5-chassis-m2-shell-and-project) | 85 to 115 (31) | The main window, three panes, Designer/Code tabs, commands, and the project drawer with resource editors. |
| [Part 6: Pushrod 0.4, widgets match their mockups](#part-6-pushrod-04-widgets-match-their-mockups) | 116 to 134 (19) | Corrections from the look-and-feel and text input audits: every widget draws as its mockup shows, and text fields keep secrets, paste, and bind keys the way each platform does. |
| [Part 7: Pushrod public release hardening](#part-7-pushrod-public-release-hardening) | 135 to 148 (14) | Hardening before the public announcement: GPU resets, Unicode text editing, memory and panic safety, logging, CI for features, Miri, fuzzing, and the supply chain. |
| [Part 8: Pushrod polish: consistent behavior on every platform](#part-8-pushrod-polish-consistent-behavior-on-every-platform) | 149 to 159 (11) | Pushrod-drawn pointer shapes, a keyboard-only focus ring, form validation, remembered layout, locale formatting, animation, system preferences, right-to-left layout, gestures, and widget images: the same on every platform. |
| [Part 9: Chassis M3: form designer](#part-9-chassis-m3-form-designer) | 160 to 176 (17) | Design surface, palette, drag and drop, selection, snapping, containers, layouts, and undo. |
| [Part 10: Chassis M4: inspector, events, and code](#part-10-chassis-m4-inspector-events-and-code) | 177 to 198 (22), plus fixes 322 and 323 | Property inspector, events menu and indicators, handler creation, and the code view. |
| [Part 11: Chassis M5: build, run, and release (MVP)](#part-11-chassis-m5-build-run-and-release-mvp) | 199 to 204 (6) | Build and run from Chassis, CI, documentation, and the sample project. |
| [Part 12: Chassis example projects](#part-12-chassis-example-projects) | 205 to 213 (9) | Example projects built with Chassis once it reaches the MVP: small, complete applications that exercise its features and that anyone can build and test against. |
| [Part 13: Chassis v2](#part-13-chassis-v2) | 214 to 251 (37; step 219 removed), plus 324 to 333 (10), 353 to 355 (3), 429 (1), 430 to 433 (4), 480 to 485 (6) and 500 (1) | The second release: settings, editor themes, menu editor, form preview, multi-selection, error list, templates, packaging, code intelligence, localization, form inheritance, bindings, project search, multiple windows, accessibility checks, source control, and more build targets, an AI assistant through MCP, importers for Visual Basic, Delphi and GEM forms, and Chassis in the browser. |
| [Part 14: Extra widgets 1 and 2 (the pushrod-extra-widgets MVP)](#part-14-extra-widgets-1-and-2-the-pushrod-extra-widgets-mvp) | 252 to 282 (31) | The rest of the `pushrod-extra-widgets` crate's first two milestones: the popover and gallery, then everyday controls, pickers, lists, panels, and dialogs. |
| [Part 15: Extra widgets 3, specialized views and assistants](#part-15-extra-widgets-3-specialized-views-and-assistants) | 283 to 303 (21), plus 339 to 351 (13) | Specialized views and assistants in `pushrod-extra-widgets`. |
| [Part 16: Remaining Pushrod backlog](#part-16-remaining-pushrod-backlog) | 304 to 320 (17), plus 334 to 338 (5) | Pushrod issues not needed by Chassis, including the future tray icon and system notifications; theming last. |
| [Part 17: Chassis v3](#part-17-chassis-v3) | 356 to 428 (73) | Debugging in your IDE, hot reload, team-friendly files, components, data and reports, testing, Rust integration, IDE bridges, targets, safety nets, extensibility, code editor tier 2, plus reactive state, embedding and kiosks. |
| [Part 18: Chassis on the web](#part-18-chassis-on-the-web) | 486 to 499 (14) | Programs made from a database table or an API, forms to try in the page, projects saved to and built by GitHub, sharing by link, and a Chassis server that people run themselves. |
| [Part 19: Chassis v4](#part-19-chassis-v4) | 434 to 473, 475 to 479 (45) | Rewinding a running program, formulas written as Rust, flow diagrams, a form map and form states, an outline for arranging widgets, windows for command-line tools, nine more widgets, and updates, crash reports, gamepads, spell checking and scripts for finished applications. |
| [Part 20: Research backlog](#part-20-research-backlog) | 321, 352 (2) | Parked ideas with a stated reopening condition: the Atari ST backend. |

## Release plan: Pushrod 1.0, then the Chassis MVP

**Status (2026-12-14):** Pushrod 1.0 is cut. `pushrod`, `pushrod-widgets` and `pushrod-sdl2` are at version `1.0.0`; merging the bump to `main` runs the release workflow, which publishes the three crates to crates.io and tags `v1.0.0`. Every ticket in the **Pushrod 1.0** milestone is closed and no `1.0-blocker` issue is open. The checks by hand for #452 and #439 were not confirmed when the version was bumped: they are the first of the [next steps](#next-steps-after-10), and anything they find is fixed in 1.0.1.

Revised in the 1.0 scope review of 2026-12-13, which replaces the plan of 2026-12-09 (Pushrod 1.0 released together with the Chassis MVP). **Pushrod 1.0 ships first, on its own.** It takes the open work up to step 164 (design-mode hooks), the two API freeze tickets, and the hardening fixes. The Chassis MVP follows on Pushrod 1.x: everything it still needs from the core and the standard widgets is an addition, so it ships in a 1.x minor release without breaking 1.0.

The steps below keep their numbers, and the release takes them in step order. GitHub milestones: **Pushrod 1.0**, **Pushrod 1.1** (the standard widgets the Chassis MVP needs), and, for Chassis, **Chassis M3**, **Chassis M4**, **Chassis M5** and **Chassis MVP: code editor and widgets**.

**Decisions**

- **1.0 is cut by scope, not by step number.** It holds steps 150 to 153 (150 is done) and 160 to 164, plus #484 and #485, which have no step of their own. Steps 154 to 158 are numbered below the cut but stay deferred to 1.x (see [Deferred to Pushrod 1.x](#deferred-to-pushrod-1x)).
- **Design-mode hooks are in 1.0** (step 164, #68). They belong to the core and change how events reach widgets, so they are the most likely source of a breaking change once Chassis is built on them.
- **What holds the tag:** #484, #68, #485 (last), the checks by hand below, and any open `1.0-blocker` issue. Steps 151 to 153 and 160 to 163 only add to the API: one that isn't finished when the release is cut moves to 1.0.1 or 1.1 and doesn't hold the tag.
- **Hardening:** a bug found before the tag holds it only when it is labeled `1.0-blocker` (a crash, lost data, or a widget that doesn't work). Every other bug goes to 1.0.1.
- **Multiple windows:** the application and window API is settled for 1.0 ([#484](https://github.com/KenSuenobu/rust-pushrod/issues/484)); multiple windows shipped in 1.0.43 (step 217, #82).
- **SDL3:** a separate backend crate, `pushrod-sdl3`, shipped in 1.0.46 (step 220, #135). The backend trait grows only through methods with default implementations, so adding it didn't break 1.0.
- **no_std:** dropped. The core requires `std` (#107, closed as not planned; its step 219 is removed from this plan).
- **Form file format:** version 1 is frozen at 1.0. 1.x may only add to it, never remove or change; larger changes wait for 2.0 and come with converters (see [`FORM_FORMAT.md`](FORM_FORMAT.md#compatibility-promise)).
- **Semver:** an API freeze review closes the release ([#485](https://github.com/KenSuenobu/rust-pushrod/issues/485)), and `cargo semver-checks` runs in CI from 1.0 on. The review also confirms that the accessibility API (`AccessUpdate`, the `accesskit` feature) can take platform screen-reader adapters in 1.x without changing.

### Pushrod 1.0 (milestone **Pushrod 1.0**)

**Before the tag**

- [ ] Checks by hand on Windows for GPU reset recovery (step 135, #452). *Not confirmed at the 1.0.0 bump; carried to 1.0.1.*
- [ ] Checks by hand on Windows, macOS, and Linux for password fields and the input method (step 130, #439). *Not confirmed at the 1.0.0 bump; carried to 1.0.1.*
- [x] No open issue labeled `1.0-blocker`.
- [x] The API freeze review (#485) is done, after everything else in this list.
- [x] The three crates are at version `1.0.0`, the installation snippets say `"1.0"`, and **Unreleased** in `CHANGELOG.md` becomes **1.0.0**.

**Still to do**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| — | ✅ [#484](https://github.com/KenSuenobu/rust-pushrod/issues/484) | 1.36 · `pushrod` | ? | — | Multiple windows: settle the application and window API before 1.0 (no step number; do it first) |
| 151 | ✅ [#466](https://github.com/KenSuenobu/rust-pushrod/issues/466) | 6.14 · `pushrod` | ? | — | Form validation: field errors, an error summary, and OK only when the form is valid |
| 152 | ✅ [#467](https://github.com/KenSuenobu/rust-pushrod/issues/467) | 1.32 · `pushrod` | ? | — | Remember window and layout state: size, position, split positions, column widths, and more |
| 153 | ✅ [#468](https://github.com/KenSuenobu/rust-pushrod/issues/468) | 1.33 · `pushrod` | ? | — | Locale: number and date formatting, and translations of Pushrod's own text |
| 160 | ✅ [#95](https://github.com/KenSuenobu/rust-pushrod/issues/95) | 9.3 · `pushrod` | ? | — | Event filters: observe or intercept another widget's events |
| 161 | ✅ [#105](https://github.com/KenSuenobu/rust-pushrod/issues/105) | 10.1 · `pushrod` | ? | — | Drawing modes: live or outline feedback while moving and resizing |
| 162 | ✅ [#121](https://github.com/KenSuenobu/rust-pushrod/issues/121) | 5.10 · `pushrod` | ? | — | Flow layout (wrapping rows) |
| 163 | ✅ [#77](https://github.com/KenSuenobu/rust-pushrod/issues/77) | 2.13 · `pushrod` | ? | — | Tooltips |
| 164 | ✅ [#68](https://github.com/KenSuenobu/rust-pushrod/issues/68) | 6.9 · `pushrod` | ? | — | Design-mode hooks for Chassis |
| — | ✅ [#485](https://github.com/KenSuenobu/rust-pushrod/issues/485) | 7.18 · `pushrod` | ? | — | API freeze review for 1.0: backend trait, form format promise, and semver checks (no step number; do it last) |

**Done for 1.0**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 124 | ✅ [#431](https://github.com/KenSuenobu/rust-pushrod/issues/431) | fix 4.1 · `pushrod` | ? | — | Progress bar: inset the fill 2 px inside the border |
| 125 | ✅ [#432](https://github.com/KenSuenobu/rust-pushrod/issues/432) | fix 2.2 · `pushrod` | ? | — | Glyph button: triangle arrows (▲ ▼ ◀ ▶) draw nothing |
| 126 | ✅ [#434](https://github.com/KenSuenobu/rust-pushrod/issues/434) | fix 2.9 · `pushrod` | ? | — | Alert: the warning icon is a triangle |
| 127 | ✅ [#436](https://github.com/KenSuenobu/rust-pushrod/issues/436) | fix 2.6 · `pushrod` | ? | — | Password fields: word movement, word delete, and double-click show where the text breaks |
| 128 | ✅ [#437](https://github.com/KenSuenobu/rust-pushrod/issues/437) | fix 2.6 · `pushrod` | ? | — | Paste is one edit: one TextChanged, one undo step, checked as a whole |
| 129 | ✅ [#438](https://github.com/KenSuenobu/rust-pushrod/issues/438) | fix 2.6 · `pushrod` | ? | — | Clipboard: read it when the user pastes, not on every pass |
| 130 | ✅ [#439](https://github.com/KenSuenobu/rust-pushrod/issues/439) | fix 1.19 · `pushrod` | ? | — | Password fields: the input method stays on, and its candidate window shows what is typed (the checks by hand are pending) |
| 135 | ✅ [#452](https://github.com/KenSuenobu/rust-pushrod/issues/452) | 1.30 · `pushrod` | ? | — | Recover from GPU render target and device resets (the checks by hand on Windows are pending) |
| 136 | ✅ [#453](https://github.com/KenSuenobu/rust-pushrod/issues/453) | fix 2.6 · `pushrod` | ? | — | Text field: move, delete, and select by grapheme cluster, not by char |
| 138 | ✅ [#454](https://github.com/KenSuenobu/rust-pushrod/issues/454) | 7.11 · `pushrod` | ? | — | Texture lifetime safety: leak soak test, AddressSanitizer, and documented unsafe |
| 139 | ✅ [#456](https://github.com/KenSuenobu/rust-pushrod/issues/456) | 7.13 · `pushrod` | ? | — | Panic boundaries: no unwinding across FFI, and a written panic policy |
| 140 | ✅ [#457](https://github.com/KenSuenobu/rust-pushrod/issues/457) | fix 2.7 · `pushrod` | ? | — | Images larger than the GPU's maximum texture size |
| 142 | ✅ [#113](https://github.com/KenSuenobu/rust-pushrod/issues/113) | 1.20 · `pushrod` | ? | — | Layers and invalidation: cache hints, texture memory budget, incremental pipeline |
| 143 | ✅ [#26](https://github.com/KenSuenobu/rust-pushrod/issues/26) | 1.11 · `pushrod` | ? | — | Application lifecycle: startup and close-request callbacks |
| 146 | ✅ [#461](https://github.com/KenSuenobu/rust-pushrod/issues/461) | 7.16 · `pushrod` | ? | — | Fuzz and property tests for form files, resources, masks, validators, and text editing |
| 147 | ✅ [#462](https://github.com/KenSuenobu/rust-pushrod/issues/462) | 7.17 · `pushrod` | ? | — | Security policy and supply chain: SECURITY.md, cargo-deny, and Dependabot |
| 149 | ✅ [#101](https://github.com/KenSuenobu/rust-pushrod/issues/101) | 9.9 · `pushrod` | ? | — | Pointer shapes: Pushrod's own pointer set, shapes per region, and drag feedback |
| 150 | ✅ [#465](https://github.com/KenSuenobu/rust-pushrod/issues/465) | 1.31 · `pushrod` | ? | — | Keyboard-only focus ring: show the focus outline after keyboard navigation, hide it after mouse clicks |

### Next steps after 1.0

The order to work in now that 1.0.0 is cut. Every step below is an addition to the 1.0 API: anything that would break it waits for 2.0. `cargo semver-checks` runs in CI and fails a pull request that breaks 1.0.

```mermaid
flowchart LR
    R["1.0.0 published<br/>tag v1.0.0"] --> P["1.0.1<br/>checks by hand, bug fixes"]
    R --> W["Pushrod 1.1<br/>steps 177, 178, 179, 215"]
    W --> X1["Extra widgets<br/>165 to 167"]
    X1 --> M3["Chassis M3<br/>168 to 175, checkpoint 176"]
    M3 --> CE["Code editor<br/>180 to 185, 314 to 316"]
    CE --> X2["Extra widgets<br/>186, 187"]
    X2 --> M4["Chassis M4<br/>188 to 197, fixes 322, 323, checkpoint 198"]
    M4 --> LV["Log view<br/>199"]
    LV --> M5["Chassis M5<br/>200 to 203, checkpoint 204"]
    R -.-> D["Deferred 1.x<br/>155, 217, 220, 253 to 255"]
```

1. **Publish 1.0.0.** Merge the version bump to `main`. The release workflow checks the release, publishes `pushrod`, `pushrod-widgets` and `pushrod-sdl2`, and tags `v1.0.0`. Check that docs.rs builds all three.
2. **1.0.1: the checks by hand.** GPU reset recovery on Windows (#452), and password fields with the input method on Windows, macOS and Linux (#439). Anything they find, and any bug reported against 1.0.0, is fixed in a 1.0.x patch release.
3. **Pushrod 1.1: the standard widgets the Chassis MVP needs** (milestone **Pushrod 1.1**), in this order: 177 choice button (#44), 178 context menus (#88), 179 text field context menu (#443, which needs 178 and the key bindings of step 131, already done), and 215 multi-line text area (#87). 1.1 is published when the four are merged.
4. **Chassis MVP, on Pushrod 1.1** (see [Chassis MVP](#chassis-mvp)), in this order:
   1. The extra widgets the form designer uses: 165 tool palette (done), 166 breadcrumb bar, 167 canvas view (done).
   2. Chassis M3, the form designer: 168 to 175, then checkpoint 176.
   3. The code editor: 180 to 185, then the pulled-forward 314 (find), 315 (auto-indent and bracket matching) and 316 (documentation, example, and tests), so the editor is complete before Chassis uses it.
   4. The extra widgets the inspector uses: 186 drag value, 187 property grid.
   5. Chassis M4, inspector, events, and code: 188 to 197, then the bug fixes 322 (#582, black canvas on launch) and 323 (#583, misplaced context menu), then checkpoint 198.
   6. 199 log view, which build and run needs.
   7. Chassis M5, build, run, and release: 200 to 203, then checkpoint 204, **Chassis MVP released**.
5. **Deferred to Pushrod 1.x** (see [Deferred to Pushrod 1.x](#deferred-to-pushrod-1x)): all done: 131 to 133, 155, 217 (#82, multiple windows), 220 (#135, SDL3 backend), 253 (#49, spin box), 254 (#53, combo box) and 255 (#253, extra widgets gallery). Each ships in a 1.x minor release when it is ready and doesn't hold the Chassis MVP; 220 unblocks steps 237 (SDL2 or SDL3 backend) and 248 (file chooser).

### Pushrod 1.1 (milestone **Pushrod 1.1**)

The standard widgets the Chassis MVP needs. Each is an addition to 1.0.

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 177 | ✅ [#44](https://github.com/KenSuenobu/rust-pushrod/issues/44) | 3.6 · `pushrod` | ? | — | Choice button: pop-up list and click-to-cycle modes |
| 178 | ✅ [#88](https://github.com/KenSuenobu/rust-pushrod/issues/88) | 2.19 · `pushrod` | ? | — | Context menus |
| 179 | ✅ [#443](https://github.com/KenSuenobu/rust-pushrod/issues/443) | 2.26 · `pushrod` | ? | — | Text field context menu: Cut, Copy, Paste, Delete, Select All |
| 215 | ✅ [#87](https://github.com/KenSuenobu/rust-pushrod/issues/87) | 2.18 · `pushrod` | ? | — | Multi-line text area (*pulled forward*) |

### Chassis MVP

Built on Pushrod 1.1. It contains only the key features; debugging and the other Chassis V3 features are not part of the MVP. Work the groups below from top to bottom: each one needs the groups above it.

**1. Extra widgets the form designer uses**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 165 | ✅ [#42](https://github.com/KenSuenobu/rust-pushrod/issues/42) | 2.6 · `extra-widgets` | ? | — | Tool palette (grid of tool buttons) |
| 166 | ✅ [#256](https://github.com/KenSuenobu/rust-pushrod/issues/256) | 4.9 · `extra-widgets` | ? | — | Breadcrumb bar (path control) |
| 167 | ✅ [#304](https://github.com/KenSuenobu/rust-pushrod/issues/304) | 4.14 · `extra-widgets` | ? | — | Canvas view (zoomable surface of items) |

The design surface (168) needs the canvas view, the widget palette (169) the tool palette, and the designer layouts (175) the breadcrumb bar.

**2. Chassis M3: form designer**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 168 | ✅ [#178](https://github.com/KenSuenobu/rust-pushrod/issues/178) | 3.1 · `chassis` | ? | — | Design surface |
| 169 | ✅ [#179](https://github.com/KenSuenobu/rust-pushrod/issues/179) | 3.2 · `chassis` | ? | — | Widget palette |
| 170 | ✅ [#180](https://github.com/KenSuenobu/rust-pushrod/issues/180) | 3.4 · `chassis` | ? | — | Selection, move, and resize |
| 171 | ✅ [#181](https://github.com/KenSuenobu/rust-pushrod/issues/181) | 3.3 · `chassis` | ? | — | Drag and drop placement |
| 172 | ✅ [#182](https://github.com/KenSuenobu/rust-pushrod/issues/182) | 3.5 · `chassis` | ? | — | Snapping and alignment |
| 173 | ✅ [#183](https://github.com/KenSuenobu/rust-pushrod/issues/183) | 3.7 · `chassis` | ? | — | Clipboard and undo |
| 174 | ✅ [#184](https://github.com/KenSuenobu/rust-pushrod/issues/184) | 3.6 · `chassis` | ? | — | Containers, z-order, and tab order |
| 175 | ✅ [#185](https://github.com/KenSuenobu/rust-pushrod/issues/185) | 3.8 · `chassis` | ? | — | Layout managers in the designer |

Then checkpoint **176**: Chassis M3, form designer complete.

**3. Chassis code editor (all of Tier 1)**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 180 | ✅ [#142](https://github.com/KenSuenobu/rust-pushrod/issues/142) | 11.1 · `pushrod` | ? | — | Chassis: Code editor crate and editing core |
| 181 | ✅ [#143](https://github.com/KenSuenobu/rust-pushrod/issues/143) | 11.2 · `pushrod` | ? | — | Chassis: Code editor view: gutter, visible-line rendering, caret |
| 182 | ✅ [#144](https://github.com/KenSuenobu/rust-pushrod/issues/144) | 11.3 · `pushrod` | ? | — | Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods |
| 183 | ✅ [#145](https://github.com/KenSuenobu/rust-pushrod/issues/145) | 11.4 · `pushrod` | ? | — | Chassis: Code editor undo and redo |
| 184 | ✅ [#146](https://github.com/KenSuenobu/rust-pushrod/issues/146) | 11.5 · `pushrod` | ? | — | Chassis: Code editor syntax highlighting with tree-sitter |
| 185 | ✅ [#149](https://github.com/KenSuenobu/rust-pushrod/issues/149) | 11.8 · `pushrod` | ? | — | Chassis: Code editor API for the Chassis designer |
| 314 | ✅ [#147](https://github.com/KenSuenobu/rust-pushrod/issues/147) | 11.6 · `pushrod` | ? | — | Chassis: Code editor find (*pulled forward*) |
| 315 | ✅ [#148](https://github.com/KenSuenobu/rust-pushrod/issues/148) | 11.7 · `pushrod` | ? | — | Chassis: Code editor auto-indent and bracket matching (*pulled forward*) |
| 316 | ✅ [#150](https://github.com/KenSuenobu/rust-pushrod/issues/150) | 11.9 · `pushrod` | ? | — | Chassis: Code editor documentation, example, and tests (*pulled forward*) |

The pulled-forward steps 314 to 316 finish the editor before Chassis uses it: 314 and 315 need 182 and 184, and 316 needs both of them.

**4. Extra widgets the inspector uses**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 186 | ✅ [#302](https://github.com/KenSuenobu/rust-pushrod/issues/302) | 2.9 · `extra-widgets` | ? | — | Drag value (numeric scrubber) |
| 187 | ✅ [#255](https://github.com/KenSuenobu/rust-pushrod/issues/255) | 4.5 · `extra-widgets` | ? | — | Property grid (name and value inspector) |

The property grid (187) needs the choice button (177) from Pushrod 1.1.

**5. Chassis M4: inspector, events, and code**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 188 | ✅ [#186](https://github.com/KenSuenobu/rust-pushrod/issues/186) | 4.1 · `chassis` | ? | — | Inspector drawer |
| 189 | ✅ [#187](https://github.com/KenSuenobu/rust-pushrod/issues/187) | 4.2 · `chassis` | ? | — | Property grid |
| 190 | ✅ [#188](https://github.com/KenSuenobu/rust-pushrod/issues/188) | 4.3 · `chassis` | ? | — | Typed property editors |
| 191 | ✅ [#189](https://github.com/KenSuenobu/rust-pushrod/issues/189) | 5.4 · `chassis` | ? | — | Code view |
| 192 | ✅ [#190](https://github.com/KenSuenobu/rust-pushrod/issues/190) | 5.3 · `chassis` | ? | — | Create and open handlers |
| 193 | ✅ [#191](https://github.com/KenSuenobu/rust-pushrod/issues/191) | 4.4 · `chassis` | ? | — | Names and IDs |
| 194 | ✅ [#192](https://github.com/KenSuenobu/rust-pushrod/issues/192) | 5.1 · `chassis` | ? | — | Events context menu |
| 195 | ✅ [#193](https://github.com/KenSuenobu/rust-pushrod/issues/193) | 5.2 · `chassis` | ? | — | Inspector Events tab |
| 196 | ✅ [#194](https://github.com/KenSuenobu/rust-pushrod/issues/194) | 5.5 · `chassis` | ? | — | Code indicator on the design surface |
| 197 | ✅ [#195](https://github.com/KenSuenobu/rust-pushrod/issues/195) | 5.6 · `chassis` | ? | — | Keep handlers in sync |
| 322 | ✅ [#582](https://github.com/KenSuenobu/rust-pushrod/issues/582) | bug · `chassis` | ? | — | Fix: design surface canvas is black when Chassis opens (*pulled forward*) |
| 323 | ✅ [#583](https://github.com/KenSuenobu/rust-pushrod/issues/583) | bug · `chassis` | ? | — | Fix: design surface context menu opens at the bottom of the window, full width (*pulled forward*) |

The code view (191) needs the code editor API (185), and the events context menu (194) needs context menus (178) from Pushrod 1.1. Then checkpoint **198**: Chassis M4, inspector, events, and code complete.

**6. Extra widget for the build output**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 199 | ✅ [#303](https://github.com/KenSuenobu/rust-pushrod/issues/303) | 4.13 · `extra-widgets` | ? | — | Log view (append-only output) |

Build and run (200) shows its output in the log view.

**7. Chassis M5: build, run, and release**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 200 | ✅ [#196](https://github.com/KenSuenobu/rust-pushrod/issues/196) | 6.2 · `chassis` | ? | — | Build and run |
| 201 | ✅ [#197](https://github.com/KenSuenobu/rust-pushrod/issues/197) | 7.1 · `chassis` | ? | — | CI and golden screenshots |
| 202 | ✅ [#198](https://github.com/KenSuenobu/rust-pushrod/issues/198) | 7.2 · `chassis` | ? | — | Chassis documentation |
| 203 | ✅ [#199](https://github.com/KenSuenobu/rust-pushrod/issues/199) | 7.3 · `chassis` | ? | — | Sample project: the Pushrod Showcase, rebuilt in Chassis |

Then checkpoint **204**: Chassis MVP released.

### Deferred to Pushrod 1.x

Not needed by the core or the Chassis MVP. Each is an addition, so it ships in a 1.x without breaking changes. Steps 154 to 158 are numbered before the 1.0 cut but are not part of 1.0.

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 131 | ✅ [#440](https://github.com/KenSuenobu/rust-pushrod/issues/440) | 1.28 · `pushrod` | ? | — | Text editing key bindings per platform, replaceable by the application |
| 132 | ✅ [#441](https://github.com/KenSuenobu/rust-pushrod/issues/441) | 2.25 · `pushrod` | ? | — | Caps Lock indicator in password fields |
| 133 | ✅ [#442](https://github.com/KenSuenobu/rust-pushrod/issues/442) | 1.29 · `pushrod` | ? | — | Primary selection on X11 and Wayland: select to copy, middle-click to paste |
| 137 | ✅ [#455](https://github.com/KenSuenobu/rust-pushrod/issues/455) | 7.12 · `pushrod` | ? | — | Logging through the `log` facade: no stray prints, no silently dropped errors |
| 141 | ✅ [#458](https://github.com/KenSuenobu/rust-pushrod/issues/458) | fix 12.2 · `pushrod` | ? | — | Showcase pages for the list view, tab view, and scroll bar, and a completeness test that can't miss them |
| 144 | ✅ [#459](https://github.com/KenSuenobu/rust-pushrod/issues/459) | 7.14 · `pushrod` | ? | — | CI: build and test every optional feature, and minimal dependency versions |
| 145 | ✅ [#460](https://github.com/KenSuenobu/rust-pushrod/issues/460) | 7.15 · `pushrod` | ? | — | Run the core crate's tests under Miri |
| 154 | ✅ [#469](https://github.com/KenSuenobu/rust-pushrod/issues/469) | 1.34 · `pushrod` | ? | — | Animation: move and resize widgets smoothly over time, with easing, and turn it off for reduced motion |
| 155 | ✅ [#470](https://github.com/KenSuenobu/rust-pushrod/issues/470) | 8.3 · `pushrod` | ? | — | Follow system preferences: high contrast, reduced motion, text size, and dark mode |
| 156 | ✅ [#471](https://github.com/KenSuenobu/rust-pushrod/issues/471) | 5.11 · `pushrod` | ? | — | Right-to-left layout: mirror rows, forms, scroll bars, menus, and dialog buttons |
| 157 | ✅ [#472](https://github.com/KenSuenobu/rust-pushrod/issues/472) | 9.12 · `pushrod` | ? | — | Touch and trackpad gestures: pinch, two-finger pan, and kinetic scrolling |
| 158 | ✅ [#473](https://github.com/KenSuenobu/rust-pushrod/issues/473) | 1.35 · `pushrod` | ? | — | Render a widget to an image |
| 217 | ✅ [#82](https://github.com/KenSuenobu/rust-pushrod/issues/82) | 1.16 · `pushrod` | ? | — | Multiple windows: separate OS windows, each with its own engine |
| 220 | ✅ [#135](https://github.com/KenSuenobu/rust-pushrod/issues/135) | 10.5 · `pushrod` | ? | — | SDL3 backend (pushrod-sdl3) (the checks by hand with a Japanese input method are pending) |
| 253 | ✅ [#49](https://github.com/KenSuenobu/rust-pushrod/issues/49) | 4.2 · `pushrod` | ? | — | Spin box |
| 254 | ✅ [#53](https://github.com/KenSuenobu/rust-pushrod/issues/53) | 4.6 · `pushrod` | ? | — | Combo box |
| 255 | ✅ [#253](https://github.com/KenSuenobu/rust-pushrod/issues/253) | 1.2 · `extra-widgets` | ? | — | Extra widgets gallery example |

The rest of Parts 13 to 16 (Chassis v2, extra widgets 2 and 3, the remaining backlog) is unchanged, except that Chassis v2 now starts with **RAD ease** (steps 324 to 330, 332 and 333, then 331 after step 235): the 60-second test first, then the image list and icons, forms from structs, handler recipes, sample data at design time, and the Showcase in the browser.

## Step index

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 1 | ✅ [#130](https://github.com/KenSuenobu/rust-pushrod/issues/130) | 1.21 · `pushrod` | ? | — | Split the standard widgets into the pushrod-widgets crate |
| 2 | ✅ [#69](https://github.com/KenSuenobu/rust-pushrod/issues/69) | 7.1 · `pushrod` | ? | — | CI: build, test, clippy, fmt, doc with SDL2 |
| 3 | ✅ [#122](https://github.com/KenSuenobu/rust-pushrod/issues/122) | 7.8 · `pushrod` | ? | — | Documentation site: build pushrod-docs in CI and publish it |
| 4 | ✅ [#93](https://github.com/KenSuenobu/rust-pushrod/issues/93) | 9.1 · `pushrod` | ? | — | Event vocabulary: modern event names and structure |
| 5 | ✅ [#106](https://github.com/KenSuenobu/rust-pushrod/issues/106) | 10.2 · `pushrod` | ? | — | Backend-neutral paint API (SDL2 backend by default) |
| 6 | ✅ [#19](https://github.com/KenSuenobu/rust-pushrod/issues/19) | 1.1 · `pushrod` | ? | — | Widget behavior flags and visual states |
| 7 | ✅ [#6](https://github.com/KenSuenobu/rust-pushrod/issues/6) | 1.2 · `pushrod` | ? | — | Event masks for the run loop and for widgets |
| 8 | ✅ [#109](https://github.com/KenSuenobu/rust-pushrod/issues/109) | 9.10 · `pushrod` | ? | — | Engine events: every internal action Pushrod performs emits an event |
| 9 | ✅ [#124](https://github.com/KenSuenobu/rust-pushrod/issues/124) | 9.11 · `pushrod` | ? | — | Event-loop style: keep parity with callbacks |
| 10 | ✅ [#7](https://github.com/KenSuenobu/rust-pushrod/issues/7) | 1.3 · `pushrod` | ? | — | Broadcast events to all interested widgets |
| 11 | ✅ [#22](https://github.com/KenSuenobu/rust-pushrod/issues/22) | 1.6 · `pushrod` | ? | — | Callback registry for every widget event |
| 12 | ✅ [#78](https://github.com/KenSuenobu/rust-pushrod/issues/78) | 1.13 · `pushrod` | ? | — | Custom application events with payloads |
| 13 | ✅ [#111](https://github.com/KenSuenobu/rust-pushrod/issues/111) | 1.18 · `pushrod` | ? | — | Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate) |
| 14 | ✅ [#3](https://github.com/KenSuenobu/rust-pushrod/issues/3) | 1.7 · `pushrod` | ? | — | GPU text: font cache with a glyph atlas texture |
| 15 | ✅ [#71](https://github.com/KenSuenobu/rust-pushrod/issues/71) | 7.3 · `pushrod` | ? | — | Widget gallery example |
| 16 | ✅ [#94](https://github.com/KenSuenobu/rust-pushrod/issues/94) | 9.2 · `pushrod` | ? | — | Event propagation: capture, target, and bubble phases with handled/ignored |
| 17 | ✅ [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) | 9.4 · `pushrod` | ? | — | Reusable input controllers: click, drag, scroll, hover, long-press, key |
| 18 | ✅ [#20](https://github.com/KenSuenobu/rust-pushrod/issues/20) | 1.4 · `pushrod` | ? | — | Keyboard focus, Tab order, and Return/Escape |
| 19 | ✅ [#104](https://github.com/KenSuenobu/rust-pushrod/issues/104) | 1.17 · `pushrod` | ? | — | Per-state appearance: colors, border, and font for each visual state |
| 20 | ✅ [#289](https://github.com/KenSuenobu/rust-pushrod/issues/289) | 1.26 · `pushrod` | ? | — | Text truncation: shorten text that doesn't fit with an ellipsis |
| 21 | ✅ [#290](https://github.com/KenSuenobu/rust-pushrod/issues/290) | 1.27 · `pushrod` | ? | — | Wrapped text: multi-line labels that reflow |
| 22 | ✅ [#21](https://github.com/KenSuenobu/rust-pushrod/issues/21) | 1.5 · `pushrod` | ? | — | Timers and idle callbacks |
| 23 | ✅ [#134](https://github.com/KenSuenobu/rust-pushrod/issues/134) | 10.6 · `pushrod` | ? | — | Backend crates: keep SDL out of the core and the widgets |
| 24 | ✅ [#138](https://github.com/KenSuenobu/rust-pushrod/issues/138) | 1.25 · `pushrod` | ? | — | Errors: return Result instead of panicking |
| 25 | ✅ [#137](https://github.com/KenSuenobu/rust-pushrod/issues/137) | 1.24 · `pushrod` | ? | — | Fonts: shared font handles and a built-in default font |
| 26 | ✅ [#136](https://github.com/KenSuenobu/rust-pushrod/issues/136) | 1.23 · `pushrod` | ? | — | Public API polish before publishing: builders, prelude, and stability |
| 27 | ✅ [#36](https://github.com/KenSuenobu/rust-pushrod/issues/36) | 2.10 · `pushrod` | ? | — | Custom paint widget (closure-drawn) |
| 28 | ✅ [#27](https://github.com/KenSuenobu/rust-pushrod/issues/27) | 2.1 · `pushrod` | ? | — | Boxed label widget |
| 29 | ✅ [#83](https://github.com/KenSuenobu/rust-pushrod/issues/83) | 2.14 · `pushrod` | ? | — | Separator line |
| 30 | ✅ [#41](https://github.com/KenSuenobu/rust-pushrod/issues/41) | 3.3 · `pushrod` | ? | — | Group box (titled frame) |
| 31 | ✅ [#33](https://github.com/KenSuenobu/rust-pushrod/issues/33) | 2.7 · `pushrod` | ? | — | Image widget |
| 32 | ✅ [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) | 2.2 · `pushrod` | ? | — | Glyph button (small single-character button) |
| 33 | ✅ [#29](https://github.com/KenSuenobu/rust-pushrod/issues/29) | 2.3 · `pushrod` | ? | — | Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog |
| 34 | ✅ [#30](https://github.com/KenSuenobu/rust-pushrod/issues/30) | 2.4 · `pushrod` | ? | — | Check box with indeterminate state |
| 35 | ✅ [#31](https://github.com/KenSuenobu/rust-pushrod/issues/31) | 2.5 · `pushrod` | ? | — | Radio buttons and radio groups |
| 36 | ✅ [#48](https://github.com/KenSuenobu/rust-pushrod/issues/48) | 4.1 · `pushrod` | ? | — | Progress bar |
| 37 | ✅ [#40](https://github.com/KenSuenobu/rust-pushrod/issues/40) | 3.2 · `pushrod` | ? | — | Slider |
| 38 | ✅ [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) | 2.6 · `pushrod` | ? | — | Text field: single-line entry with input masks, validation, and numeric mode |
| 39 | ✅ [#56](https://github.com/KenSuenobu/rust-pushrod/issues/56) | 5.1 · `pushrod` | ? | — | Clip children to their parent's bounds |
| 40 | ✅ [#57](https://github.com/KenSuenobu/rust-pushrod/issues/57) | 5.2 · `pushrod` | ? | — | Composite widgets: build widgets from parts that applications can retrieve and modify |
| 41 | ✅ [#116](https://github.com/KenSuenobu/rust-pushrod/issues/116) | 5.5 · `pushrod` | ? | — | Layout manager foundation: Layout trait, size hints, measure and arrange |
| 42 | ✅ [#117](https://github.com/KenSuenobu/rust-pushrod/issues/117) | 5.6 · `pushrod` | ? | — | Row and column layouts |
| 43 | ✅ [#118](https://github.com/KenSuenobu/rust-pushrod/issues/118) | 5.7 · `pushrod` | ? | — | Form layout: aligned label and field rows |
| 44 | ✅ [#39](https://github.com/KenSuenobu/rust-pushrod/issues/39) | 3.1 · `pushrod` | ? | — | Scroll bar |
| 45 | ✅ [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) | 5.3 · `pushrod` | ? | — | Container: a scrollable viewport onto fixed-size content |
| 46 | ✅ [#70](https://github.com/KenSuenobu/rust-pushrod/issues/70) | 7.2 · `pushrod` | ? | — | Golden-image rendering tests |
| 47 | ✅ [#115](https://github.com/KenSuenobu/rust-pushrod/issues/115) | 7.7 · `pushrod` | ? | — | Performance benchmarks and budgets |
| 48 | ✅ [#25](https://github.com/KenSuenobu/rust-pushrod/issues/25) | 1.10 · `pushrod` | ? | — | High-DPI rendering and window resize |
| 49 | ✅ [#139](https://github.com/KenSuenobu/rust-pushrod/issues/139) | 7.9 · `pushrod` | ? | — | Easy installation: bundled SDL, static linking, and platform guides |
| 50 | ✅ [#23](https://github.com/KenSuenobu/rust-pushrod/issues/23) | 1.8 · `pushrod` | ? | — | Edit the widget tree at run time: remove, reparent, reorder |
| 51 | ✅ [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) | 6.7 · `pushrod` | ? | — | Modal dialogs: run a form until a dismissing control is chosen |
| 52 | ✅ [#35](https://github.com/KenSuenobu/rust-pushrod/issues/35) | 2.9 · `pushrod` | ? | — | Alert dialog |
| 53 | ✅ [#140](https://github.com/KenSuenobu/rust-pushrod/issues/140) | 7.10 · `pushrod` | ? | — | Reference application: a real app built only with Pushrod (done for v0.1; form-file version waits for #63) |
| 54 | ✅ [#72](https://github.com/KenSuenobu/rust-pushrod/issues/72) | 7.4 · `pushrod` | ? | — | Guide: writing widgets and composites (done; registry chapter waits for #61) |
| 55 | ✅ [#73](https://github.com/KenSuenobu/rust-pushrod/issues/73) | 7.5 · `pushrod` | ? | — | Changelog, Cargo metadata, and crates.io release (done; publishing runs when v0.1.0 is tagged) |

**56** · checkpoint · **Pushrod v0.1 released**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 57 | ✅ [#114](https://github.com/KenSuenobu/rust-pushrod/issues/114) | 7.6 · `pushrod` | ? | — | Module boundaries and written specs with conformance tests (done; the form file format spec waits for #62) |
| 58 | ✅ [#112](https://github.com/KenSuenobu/rust-pushrod/issues/112) | 1.19 · `pushrod` | ? | — | Input method (IME) support: composition text and candidate window (done for TextField; the text area and a real-IME check by hand are pending) |
| 59 | ✅ [#76](https://github.com/KenSuenobu/rust-pushrod/issues/76) | 1.12 · `pushrod` | ? | — | Keyboard mnemonics: underlined shortcut letters |
| 60 | ✅ [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) | 6.1 · `pushrod` | ? | — | Widget registry and factory |
| 61 | ✅ [#61](https://github.com/KenSuenobu/rust-pushrod/issues/61) | 6.2 · `pushrod` | ? | — | Property introspection: list, get, and set widget properties by name |
| 62 | ✅ [#80](https://github.com/KenSuenobu/rust-pushrod/issues/80) | 1.14 · `pushrod` | ? | — | Accessibility: expose widgets to screen readers |
| 63 | ✅ [#62](https://github.com/KenSuenobu/rust-pushrod/issues/62) | 6.3 · `pushrod` | ? | — | Form file format (binary, versioned) |
| 64 | ✅ [#63](https://github.com/KenSuenobu/rust-pushrod/issues/63) | 6.4 · `pushrod` | ? | — | Form loader: build a form from a file with stable IDs |
| 65 | ✅ [#64](https://github.com/KenSuenobu/rust-pushrod/issues/64) | 6.5 · `pushrod` | ? | — | Form writer: save a widget subtree to a file |
| 66 | ✅ [#65](https://github.com/KenSuenobu/rust-pushrod/issues/65) | 6.6 · `pushrod` | ? | — | Generate ID constants from a form file |
| 67 | ✅ [#154](https://github.com/KenSuenobu/rust-pushrod/issues/154) | 6.11 · `pushrod` | ? | — | Resource kinds: strings, images, icons, files, menus, and alerts |
| 68 | ✅ [#155](https://github.com/KenSuenobu/rust-pushrod/issues/155) | 6.12 · `pushrod` | ? | — | Typed resource IDs: generated constants per resource kind |
| 69 | ✅ [#153](https://github.com/KenSuenobu/rust-pushrod/issues/153) | 6.10 · `pushrod` | ? | — | Resource manager: load resource sets and get resources by ID |

**70** · checkpoint · **Pushrod v0.2 released: the Pushrod MVP is complete**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 71 | ✅ [#295](https://github.com/KenSuenobu/rust-pushrod/issues/295) | 12.1 · `pushrod` | ? | — | Showcase application shell |
| 72 | ✅ [#296](https://github.com/KenSuenobu/rust-pushrod/issues/296) | 12.2 · `pushrod` | ? | — | Showcase pages for every standard widget, with a completeness test |
| 73 | ✅ [#297](https://github.com/KenSuenobu/rust-pushrod/issues/297) | 12.3 · `pushrod` | ? | — | Showcase property panel: change any property live |
| 74 | ✅ [#298](https://github.com/KenSuenobu/rust-pushrod/issues/298) | 12.4 · `pushrod` | ? | — | Showcase event log |
| 75 | ✅ [#299](https://github.com/KenSuenobu/rust-pushrod/issues/299) | 12.5 · `pushrod` | ? | — | Showcase source view: the code for each page |
| 76 | ✅ [#300](https://github.com/KenSuenobu/rust-pushrod/issues/300) | 12.6 · `pushrod` | ? | — | Showcase pages for core features: text, layouts, focus, dialogs, forms, and resources |
| 77 | ✅ [#301](https://github.com/KenSuenobu/rust-pushrod/issues/301) | 12.7 · `pushrod` | ? | — | Showcase in CI: scripted tour, golden screenshots, and documentation images |

**78** · checkpoint · **Pushrod Showcase released**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 79 | ✅ [#156](https://github.com/KenSuenobu/rust-pushrod/issues/156) | 6.13 · `pushrod` | ? | — | Event metadata in the widget registry |
| 80 | ✅ [#164](https://github.com/KenSuenobu/rust-pushrod/issues/164) | 2.1 · `chassis` | ? | — | Project model |
| 81 | ✅ [#165](https://github.com/KenSuenobu/rust-pushrod/issues/165) | 6.1 · `chassis` | ? | — | Code generation rules |
| 82 | ✅ [#166](https://github.com/KenSuenobu/rust-pushrod/issues/166) | 5.7 · `chassis` | ? | — | Event wiring generation |
| 83 | ✅ [#167](https://github.com/KenSuenobu/rust-pushrod/issues/167) | 6.5 · `chassis` | ? | — | Command-line generator |

**84** · checkpoint · **Chassis M1: core without UI complete**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 85 | ✅ [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) | 9.5 · `pushrod` | ? | — | Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons |
| 86 | ✅ [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) | 9.8 · `pushrod` | ? | — | Drag and drop within the application |
| 87 | ✅ [#81](https://github.com/KenSuenobu/rust-pushrod/issues/81) | 1.15 · `pushrod` | ? | — | Undo and redo command stack |
| 88 | ✅ [#59](https://github.com/KenSuenobu/rust-pushrod/issues/59) | 5.4 · `pushrod` | ? | — | Autoresizing (keep margins or stretch on resize) |
| 89 | ✅ [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) | 4.5 · `pushrod` | ? | — | List view |
| 90 | ✅ [#51](https://github.com/KenSuenobu/rust-pushrod/issues/51) | 4.4 · `pushrod` | ? | — | Tab view |
| 91 | ✅ [#92](https://github.com/KenSuenobu/rust-pushrod/issues/92) | 4.9 · `pushrod` | ? | — | Table view |
| 92 | ✅ [#90](https://github.com/KenSuenobu/rust-pushrod/issues/90) | 3.10 · `pushrod` | ? | — | Expander (collapsible section) |
| 93 | ✅ [#37](https://github.com/KenSuenobu/rust-pushrod/issues/37) | 2.11 · `pushrod` | ? | — | Menu bar and drop-down menus (drawn by Pushrod) |
| 94 | ✅ [#125](https://github.com/KenSuenobu/rust-pushrod/issues/125) | 2.21 · `pushrod` | ? | — | Image button |
| 95 | ✅ [#84](https://github.com/KenSuenobu/rust-pushrod/issues/84) | 2.15 · `pushrod` | ? | — | Toolbar |
| 96 | ✅ [#85](https://github.com/KenSuenobu/rust-pushrod/issues/85) | 2.16 · `pushrod` | ? | — | Status bar |
| 97 | ✅ [#34](https://github.com/KenSuenobu/rust-pushrod/issues/34) | 2.8 · `pushrod` | ? | — | Icon widget (picture with caption) |
| 98 | ✅ [#38](https://github.com/KenSuenobu/rust-pushrod/issues/38) | 2.12 · `pushrod` | ? | — | File chooser dialog (drawn by Pushrod) |
| 99 | ✅ [#47](https://github.com/KenSuenobu/rust-pushrod/issues/47) | 3.9 · `pushrod` | ? | — | Split view (panes with draggable dividers) |
| 100 | ✅ [#131](https://github.com/KenSuenobu/rust-pushrod/issues/131) | 1.22 · `pushrod` | ? | — | Widget libraries: extend or replace pushrod-widgets |
| 101 | ✅ [#252](https://github.com/KenSuenobu/rust-pushrod/issues/252) | 1.1 · `extra-widgets` | ? | — | Create the pushrod-extra-widgets crate |
| 102 | ✅ [#254](https://github.com/KenSuenobu/rust-pushrod/issues/254) | 1.3 · `extra-widgets` | ? | — | Popover: a floating panel anchored to a control |
| 103 | ✅ [#257](https://github.com/KenSuenobu/rust-pushrod/issues/257) | 5.1 · `extra-widgets` | ? | — | Drawer (collapsible side panel) |
| 104 | ✅ [#305](https://github.com/KenSuenobu/rust-pushrod/issues/305) | 6.9 · `extra-widgets` | ? | — | Command palette |
| 105 | ✅ [#168](https://github.com/KenSuenobu/rust-pushrod/issues/168) | 1.1 · `chassis` | ? | — | Chassis crate and main window |
| 106 | ✅ [#169](https://github.com/KenSuenobu/rust-pushrod/issues/169) | 1.2 · `chassis` | ? | — | Three-pane workspace |
| 107 | ✅ [#170](https://github.com/KenSuenobu/rust-pushrod/issues/170) | 1.4 · `chassis` | ? | — | Commands, menus, and shortcuts |
| 108 | ✅ [#171](https://github.com/KenSuenobu/rust-pushrod/issues/171) | 1.3 · `chassis` | ? | — | Designer and Code tabs |
| 109 | ✅ [#172](https://github.com/KenSuenobu/rust-pushrod/issues/172) | 2.2 · `chassis` | ? | — | New, open, and save |
| 110 | ✅ [#173](https://github.com/KenSuenobu/rust-pushrod/issues/173) | 2.3 · `chassis` | ? | — | Project drawer |
| 111 | ✅ [#174](https://github.com/KenSuenobu/rust-pushrod/issues/174) | 2.4 · `chassis` | ? | — | Manage resources and IDs |
| 112 | ✅ [#175](https://github.com/KenSuenobu/rust-pushrod/issues/175) | 2.5 · `chassis` | ? | — | String table editor |
| 113 | ✅ [#176](https://github.com/KenSuenobu/rust-pushrod/issues/176) | 2.6 · `chassis` | ? | — | Images and icons |
| 114 | ✅ [#177](https://github.com/KenSuenobu/rust-pushrod/issues/177) | 2.8 · `chassis` | ? | — | Files |

**115** · checkpoint · **Chassis M2: shell and project complete**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 116 | ✅ [#423](https://github.com/KenSuenobu/rust-pushrod/issues/423) | fix 7.2 · `pushrod` | ? | — | Golden tests: render widgets the way the engine does (states, overlays, and parts) |
| 117 | ✅ [#424](https://github.com/KenSuenobu/rust-pushrod/issues/424) | fix 1.1 · `pushrod` | ? | — | Focus outline: inset 2 px, visible on inverted faces, and placeable by the widget |
| 118 | ✅ [#425](https://github.com/KenSuenobu/rust-pushrod/issues/425) | fix 2.3 · `pushrod` | ? | — | Default button: a separate 2 px ring outside the button's own border |
| 119 | ✅ [#426](https://github.com/KenSuenobu/rust-pushrod/issues/426) | fix 2.6 · `pushrod` | ? | — | Text field: solid focus ring outside the edit box, and bullets for passwords |
| 120 | ✅ [#427](https://github.com/KenSuenobu/rust-pushrod/issues/427) | fix 2.4 · `pushrod` | ? | — | Check box and radio button: focus outline around the label |
| 121 | ✅ [#428](https://github.com/KenSuenobu/rust-pushrod/issues/428) | fix 10.2 · `pushrod` | ? | — | Transparent widgets show a white box on gray parents |
| 122 | ✅ [#429](https://github.com/KenSuenobu/rust-pushrod/issues/429) | fix 4.5 · `pushrod` | ? | — | List view and table view: the outer frame is hidden by the rows |
| 123 | ✅ [#430](https://github.com/KenSuenobu/rust-pushrod/issues/430) | fix 4.9 · `pushrod` | ? | — | Table view header: white cells, black dividers, sort triangle at the right |
| 124 | ✅ [#431](https://github.com/KenSuenobu/rust-pushrod/issues/431) | fix 4.1 · `pushrod` | ? | — | Progress bar: inset the fill 2 px inside the border |
| 125 | ✅ [#432](https://github.com/KenSuenobu/rust-pushrod/issues/432) | fix 2.2 · `pushrod` | ? | — | Glyph button: triangle arrows (▲ ▼ ◀ ▶) draw nothing |
| 126 | ✅ [#434](https://github.com/KenSuenobu/rust-pushrod/issues/434) | fix 2.9 · `pushrod` | ? | — | Alert: the warning icon is a triangle |
| 127 | ✅ [#436](https://github.com/KenSuenobu/rust-pushrod/issues/436) | fix 2.6 · `pushrod` | ? | — | Password fields: word movement, word delete, and double-click show where the text breaks |
| 128 | ✅ [#437](https://github.com/KenSuenobu/rust-pushrod/issues/437) | fix 2.6 · `pushrod` | ? | — | Paste is one edit: one TextChanged, one undo step, checked as a whole |
| 129 | ✅ [#438](https://github.com/KenSuenobu/rust-pushrod/issues/438) | fix 2.6 · `pushrod` | ? | — | Clipboard: read it when the user pastes, not on every pass |
| 130 | ✅ [#439](https://github.com/KenSuenobu/rust-pushrod/issues/439) | fix 1.19 · `pushrod` | ? | — | Password fields: the input method stays on, and its candidate window shows what is typed (done; the checks by hand on Windows, macOS, and Linux are pending) |
| 131 | ✅ [#440](https://github.com/KenSuenobu/rust-pushrod/issues/440) | 1.28 · `pushrod` | ? | — | Text editing key bindings per platform, replaceable by the application |
| 132 | ✅ [#441](https://github.com/KenSuenobu/rust-pushrod/issues/441) | 2.25 · `pushrod` | ? | — | Caps Lock indicator in password fields |
| 133 | ✅ [#442](https://github.com/KenSuenobu/rust-pushrod/issues/442) | 1.29 · `pushrod` | ? | — | Primary selection on X11 and Wayland: select to copy, middle-click to paste |

**134** · checkpoint · **Pushrod 0.4: widgets match their mockups**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 135 | ✅ [#452](https://github.com/KenSuenobu/rust-pushrod/issues/452) | 1.30 · `pushrod` | ? | — | Recover from GPU render target and device resets (done; the checks by hand on Windows are pending) |
| 136 | ✅ [#453](https://github.com/KenSuenobu/rust-pushrod/issues/453) | fix 2.6 · `pushrod` | ? | — | Text field: move, delete, and select by grapheme cluster, not by char |
| 137 | ✅ [#455](https://github.com/KenSuenobu/rust-pushrod/issues/455) | 7.12 · `pushrod` | ? | — | Logging through the `log` facade: no stray prints, no silently dropped errors |
| 138 | ✅ [#454](https://github.com/KenSuenobu/rust-pushrod/issues/454) | 7.11 · `pushrod` | ? | — | Texture lifetime safety: leak soak test, AddressSanitizer, and documented unsafe |
| 139 | ✅ [#456](https://github.com/KenSuenobu/rust-pushrod/issues/456) | 7.13 · `pushrod` | ? | — | Panic boundaries: no unwinding across FFI, and a written panic policy |
| 140 | ✅ [#457](https://github.com/KenSuenobu/rust-pushrod/issues/457) | fix 2.7 · `pushrod` | ? | — | Images larger than the GPU's maximum texture size |
| 141 | ✅ [#458](https://github.com/KenSuenobu/rust-pushrod/issues/458) | fix 12.2 · `pushrod` | ? | — | Showcase pages for the list view, tab view, and scroll bar, and a completeness test that can't miss them |
| 142 | ✅ [#113](https://github.com/KenSuenobu/rust-pushrod/issues/113) | 1.20 · `pushrod` | ? | — | Layers and invalidation: cache hints, texture memory budget, incremental pipeline |
| 143 | ✅ [#26](https://github.com/KenSuenobu/rust-pushrod/issues/26) | 1.11 · `pushrod` | ? | — | Application lifecycle: startup and close-request callbacks |
| 144 | ✅ [#459](https://github.com/KenSuenobu/rust-pushrod/issues/459) | 7.14 · `pushrod` | ? | — | CI: build and test every optional feature, and minimal dependency versions |
| 145 | ✅ [#460](https://github.com/KenSuenobu/rust-pushrod/issues/460) | 7.15 · `pushrod` | ? | — | Run the core crate's tests under Miri |
| 146 | ✅ [#461](https://github.com/KenSuenobu/rust-pushrod/issues/461) | 7.16 · `pushrod` | ? | — | Fuzz and property tests for form files, resources, masks, validators, and text editing |
| 147 | ✅ [#462](https://github.com/KenSuenobu/rust-pushrod/issues/462) | 7.17 · `pushrod` | ? | — | Security policy and supply chain: SECURITY.md, cargo-deny, and Dependabot |

**148** · checkpoint · **Pushrod public release: hardened**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 149 | ✅ [#101](https://github.com/KenSuenobu/rust-pushrod/issues/101) | 9.9 · `pushrod` | ? | — | Pointer shapes: Pushrod's own pointer set, shapes per region, and drag feedback |
| 150 | ✅ [#465](https://github.com/KenSuenobu/rust-pushrod/issues/465) | 1.31 · `pushrod` | ? | — | Keyboard-only focus ring: show the focus outline after keyboard navigation, hide it after mouse clicks |
| 151 | ✅ [#466](https://github.com/KenSuenobu/rust-pushrod/issues/466) | 6.14 · `pushrod` | ? | — | Form validation: field errors, an error summary, and OK only when the form is valid |
| 152 | ✅ [#467](https://github.com/KenSuenobu/rust-pushrod/issues/467) | 1.32 · `pushrod` | ? | — | Remember window and layout state: size, position, split positions, column widths, and more |
| 153 | ✅ [#468](https://github.com/KenSuenobu/rust-pushrod/issues/468) | 1.33 · `pushrod` | ? | — | Locale: number and date formatting, and translations of Pushrod's own text |
| 154 | ✅ [#469](https://github.com/KenSuenobu/rust-pushrod/issues/469) | 1.34 · `pushrod` | ? | — | Animation: move and resize widgets smoothly over time, with easing, and turn it off for reduced motion |
| 155 | ✅ [#470](https://github.com/KenSuenobu/rust-pushrod/issues/470) | 8.3 · `pushrod` | ? | — | Follow system preferences: high contrast, reduced motion, text size, and dark mode |
| 156 | ✅ [#471](https://github.com/KenSuenobu/rust-pushrod/issues/471) | 5.11 · `pushrod` | ? | — | Right-to-left layout: mirror rows, forms, scroll bars, menus, and dialog buttons |
| 157 | ✅ [#472](https://github.com/KenSuenobu/rust-pushrod/issues/472) | 9.12 · `pushrod` | ? | — | Touch and trackpad gestures: pinch, two-finger pan, and kinetic scrolling |
| 158 | ✅ [#473](https://github.com/KenSuenobu/rust-pushrod/issues/473) | 1.35 · `pushrod` | ? | — | Render a widget to an image |

**159** · checkpoint · **Pushrod polish: consistent behavior on every platform**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 160 | ✅ [#95](https://github.com/KenSuenobu/rust-pushrod/issues/95) | 9.3 · `pushrod` | ? | — | Event filters: observe or intercept another widget's events |
| 161 | ✅ [#105](https://github.com/KenSuenobu/rust-pushrod/issues/105) | 10.1 · `pushrod` | ? | — | Drawing modes: live or outline feedback while moving and resizing |
| 162 | ✅ [#121](https://github.com/KenSuenobu/rust-pushrod/issues/121) | 5.10 · `pushrod` | ? | — | Flow layout (wrapping rows) |
| 163 | ✅ [#77](https://github.com/KenSuenobu/rust-pushrod/issues/77) | 2.13 · `pushrod` | ? | — | Tooltips |
| 164 | ✅ [#68](https://github.com/KenSuenobu/rust-pushrod/issues/68) | 6.9 · `pushrod` | ? | — | Design-mode hooks for Chassis |
| 165 | ✅ [#42](https://github.com/KenSuenobu/rust-pushrod/issues/42) | 2.6 · `extra-widgets` | ? | — | Tool palette (grid of tool buttons) |
| 166 | ✅ [#256](https://github.com/KenSuenobu/rust-pushrod/issues/256) | 4.9 · `extra-widgets` | ? | — | Breadcrumb bar (path control) |
| 167 | ✅ [#304](https://github.com/KenSuenobu/rust-pushrod/issues/304) | 4.14 · `extra-widgets` | ? | — | Canvas view (zoomable surface of items) |
| 168 | ✅ [#178](https://github.com/KenSuenobu/rust-pushrod/issues/178) | 3.1 · `chassis` | ? | — | Design surface |
| 169 | ✅ [#179](https://github.com/KenSuenobu/rust-pushrod/issues/179) | 3.2 · `chassis` | ? | — | Widget palette |
| 170 | ✅ [#180](https://github.com/KenSuenobu/rust-pushrod/issues/180) | 3.4 · `chassis` | ? | — | Selection, move, and resize |
| 171 | ✅ [#181](https://github.com/KenSuenobu/rust-pushrod/issues/181) | 3.3 · `chassis` | ? | — | Drag and drop placement |
| 172 | ✅ [#182](https://github.com/KenSuenobu/rust-pushrod/issues/182) | 3.5 · `chassis` | ? | — | Snapping and alignment |
| 173 | ✅ [#183](https://github.com/KenSuenobu/rust-pushrod/issues/183) | 3.7 · `chassis` | ? | — | Clipboard and undo |
| 174 | ✅ [#184](https://github.com/KenSuenobu/rust-pushrod/issues/184) | 3.6 · `chassis` | ? | — | Containers, z-order, and tab order |
| 175 | ✅ [#185](https://github.com/KenSuenobu/rust-pushrod/issues/185) | 3.8 · `chassis` | ? | — | Layout managers in the designer |

**176** · checkpoint · **Chassis M3: form designer complete**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 177 | ✅ [#44](https://github.com/KenSuenobu/rust-pushrod/issues/44) | 3.6 · `pushrod` | ? | — | Choice button: pop-up list and click-to-cycle modes |
| 178 | ✅ [#88](https://github.com/KenSuenobu/rust-pushrod/issues/88) | 2.19 · `pushrod` | ? | — | Context menus |
| 179 | ✅ [#443](https://github.com/KenSuenobu/rust-pushrod/issues/443) | 2.26 · `pushrod` | ? | — | Text field context menu: Cut, Copy, Paste, Delete, Select All |
| 180 | ✅ [#142](https://github.com/KenSuenobu/rust-pushrod/issues/142) | 11.1 · `pushrod` | ? | — | Chassis: Code editor crate and editing core |
| 181 | ✅ [#143](https://github.com/KenSuenobu/rust-pushrod/issues/143) | 11.2 · `pushrod` | ? | — | Chassis: Code editor view: gutter, visible-line rendering, caret |
| 182 | ✅ [#144](https://github.com/KenSuenobu/rust-pushrod/issues/144) | 11.3 · `pushrod` | ? | — | Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods |
| 183 | ✅ [#145](https://github.com/KenSuenobu/rust-pushrod/issues/145) | 11.4 · `pushrod` | ? | — | Chassis: Code editor undo and redo |
| 184 | ✅ [#146](https://github.com/KenSuenobu/rust-pushrod/issues/146) | 11.5 · `pushrod` | ? | — | Chassis: Code editor syntax highlighting with tree-sitter |
| 185 | ✅ [#149](https://github.com/KenSuenobu/rust-pushrod/issues/149) | 11.8 · `pushrod` | ? | — | Chassis: Code editor API for the Chassis designer |
| 186 | ✅ [#302](https://github.com/KenSuenobu/rust-pushrod/issues/302) | 2.9 · `extra-widgets` | ? | — | Drag value (numeric scrubber) |
| 187 | ✅ [#255](https://github.com/KenSuenobu/rust-pushrod/issues/255) | 4.5 · `extra-widgets` | ? | — | Property grid (name and value inspector) |
| 188 | ✅ [#186](https://github.com/KenSuenobu/rust-pushrod/issues/186) | 4.1 · `chassis` | ? | — | Inspector drawer |
| 189 | ✅ [#187](https://github.com/KenSuenobu/rust-pushrod/issues/187) | 4.2 · `chassis` | ? | — | Property grid |
| 190 | ✅ [#188](https://github.com/KenSuenobu/rust-pushrod/issues/188) | 4.3 · `chassis` | ? | — | Typed property editors |
| 191 | ✅ [#189](https://github.com/KenSuenobu/rust-pushrod/issues/189) | 5.4 · `chassis` | ? | — | Code view |
| 192 | ✅ [#190](https://github.com/KenSuenobu/rust-pushrod/issues/190) | 5.3 · `chassis` | ? | — | Create and open handlers |
| 193 | ✅ [#191](https://github.com/KenSuenobu/rust-pushrod/issues/191) | 4.4 · `chassis` | ? | — | Names and IDs |
| 194 | ✅ [#192](https://github.com/KenSuenobu/rust-pushrod/issues/192) | 5.1 · `chassis` | ? | — | Events context menu |
| 195 | ✅ [#193](https://github.com/KenSuenobu/rust-pushrod/issues/193) | 5.2 · `chassis` | ? | — | Inspector Events tab |
| 196 | ✅ [#194](https://github.com/KenSuenobu/rust-pushrod/issues/194) | 5.5 · `chassis` | ? | — | Code indicator on the design surface |
| 197 | ✅ [#195](https://github.com/KenSuenobu/rust-pushrod/issues/195) | 5.6 · `chassis` | ? | — | Keep handlers in sync |
| 322 | ✅ [#582](https://github.com/KenSuenobu/rust-pushrod/issues/582) | bug · `chassis` | ? | — | Fix: design surface canvas is black when Chassis opens (*pulled forward*) |
| 323 | ✅ [#583](https://github.com/KenSuenobu/rust-pushrod/issues/583) | bug · `chassis` | ? | — | Fix: design surface context menu opens at the bottom of the window, full width (*pulled forward*) |

**198** · checkpoint · **Chassis M4: inspector, events, and code complete**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 199 | ✅ [#303](https://github.com/KenSuenobu/rust-pushrod/issues/303) | 4.13 · `extra-widgets` | ? | — | Log view (append-only output) |
| 200 | ✅ [#196](https://github.com/KenSuenobu/rust-pushrod/issues/196) | 6.2 · `chassis` | ? | — | Build and run |
| 201 | ✅ [#197](https://github.com/KenSuenobu/rust-pushrod/issues/197) | 7.1 · `chassis` | ? | — | CI and golden screenshots |
| 202 | ✅ [#198](https://github.com/KenSuenobu/rust-pushrod/issues/198) | 7.2 · `chassis` | ? | — | Chassis documentation |
| 203 | ✅ [#199](https://github.com/KenSuenobu/rust-pushrod/issues/199) | 7.3 · `chassis` | ? | — | Sample project: the Pushrod Showcase, rebuilt in Chassis |

**204** · checkpoint · **Chassis MVP released**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 205 | ✅ [#208](https://github.com/KenSuenobu/rust-pushrod/issues/208) | 8.1 · `chassis` | ? | — | Hello, Chassis |
| 206 | ✅ [#209](https://github.com/KenSuenobu/rust-pushrod/issues/209) | 8.2 · `chassis` | ? | — | Temperature converter |
| 207 | ✅ [#210](https://github.com/KenSuenobu/rust-pushrod/issues/210) | 8.3 · `chassis` | ? | — | Tip calculator |
| 208 | ✅ [#211](https://github.com/KenSuenobu/rust-pushrod/issues/211) | 8.4 · `chassis` | ? | — | Settings dialog |
| 209 | ✅ [#212](https://github.com/KenSuenobu/rust-pushrod/issues/212) | 8.5 · `chassis` | ? | — | Image viewer |
| 210 | ✅ [#213](https://github.com/KenSuenobu/rust-pushrod/issues/213) | 8.6 · `chassis` | ? | — | Stopwatch |
| 211 | ✅ [#214](https://github.com/KenSuenobu/rust-pushrod/issues/214) | 8.7 · `chassis` | ? | — | Quiz |
| 212 | ✅ [#215](https://github.com/KenSuenobu/rust-pushrod/issues/215) | 8.8 · `chassis` | ? | — | Dice roller |

**213** · checkpoint · **All example projects built**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 214 | ✅ [#98](https://github.com/KenSuenobu/rust-pushrod/issues/98) | 9.6 · `pushrod` | ? | — | Property bindings: keep two properties in sync |
| 215 | ✅ [#87](https://github.com/KenSuenobu/rust-pushrod/issues/87) | 2.18 · `pushrod` | ? | — | Multi-line text area |
| 324 | ✅ [#621](https://github.com/KenSuenobu/rust-pushrod/issues/621) | 22.1 · `chassis` | N | — | The 60-second test: from a new project to a running click in under a minute (*RAD ease*) |
| 325 | ✅ [#622](https://github.com/KenSuenobu/rust-pushrod/issues/622) | 22.2 · `pushrod` | Y | — | Image list and a bundled icon set (*RAD ease*) |
| 326 | ✅ [#623](https://github.com/KenSuenobu/rust-pushrod/issues/623) | 22.3 · `chassis` | N | — | Icon picker in the inspector (*RAD ease*) |
| 327 | ✅ [#625](https://github.com/KenSuenobu/rust-pushrod/issues/625) | 22.5 · `pushrod` | Y | — | `#[derive(Form)]`: a form from a Rust struct (*RAD ease*) |
| 328 | ✅ [#626](https://github.com/KenSuenobu/rust-pushrod/issues/626) | 22.6 · `chassis` | N | — | New form from a struct (*RAD ease*) |
| 329 | ✅ [#627](https://github.com/KenSuenobu/rust-pushrod/issues/627) | 22.7 · `chassis` | Y | — | Handler recipes in the Code tab (*RAD ease*) |
| 330 | ✅ [#628](https://github.com/KenSuenobu/rust-pushrod/issues/628) | 22.8 · `chassis` | Y | — | Sample data at design time (*RAD ease*) |
| 332 | ✅ [#629](https://github.com/KenSuenobu/rust-pushrod/issues/629) | 22.9 · `pushrod` | Y | — | The Showcase in the browser: an experimental WebAssembly build (*RAD ease*) |
| 333 | ✅ [#630](https://github.com/KenSuenobu/rust-pushrod/issues/630) | 22.10 · `pushrod` | N | — | Try Pushrod in your browser: the web Showcase on the docs site (*RAD ease*) |
| 216 | ✅ [#126](https://github.com/KenSuenobu/rust-pushrod/issues/126) | 2.22 · `pushrod` | ? | — | Link label |
| 217 | ✅ [#82](https://github.com/KenSuenobu/rust-pushrod/issues/82) | 1.16 · `pushrod` | ? | — | Multiple windows: separate OS windows, each with its own engine |
| 218 | ✅ [#67](https://github.com/KenSuenobu/rust-pushrod/issues/67) | 6.8 · `pushrod` | ? | — | Bind actions by name from form files |
| 220 | ✅ [#135](https://github.com/KenSuenobu/rust-pushrod/issues/135) | 10.5 · `pushrod` | ? | — | SDL3 backend (pushrod-sdl3) (the checks by hand with a Japanese input method are pending) |
| 221 | ✅ [#308](https://github.com/KenSuenobu/rust-pushrod/issues/308) | 4.15 · `extra-widgets` | ? | L | Rich text view (formatted, read-only) |
| 222 | ✅ [#200](https://github.com/KenSuenobu/rust-pushrod/issues/200) | 1.5 · `chassis` | ? | S | Workspace settings |
| 480 | ✅ [#957](https://github.com/KenSuenobu/rust-pushrod/issues/957) | 30.1 · `chassis` | N | M | Project storage behind one interface (*Chassis on the web*) |
| 500 | ✅ [#977](https://github.com/KenSuenobu/rust-pushrod/issues/977) | 6.15 · `pushrod` | N | M | A custom check with no function must not pass |
| 223 | ✅ [#201](https://github.com/KenSuenobu/rust-pushrod/issues/201) | 2.7 · `chassis` | ? | L | Menu editor |
| 224 | ✅ [#202](https://github.com/KenSuenobu/rust-pushrod/issues/202) | 3.9 · `chassis` | ? | M | Form preview |
| 225 | ✅ [#203](https://github.com/KenSuenobu/rust-pushrod/issues/203) | 4.5 · `chassis` | ? | M | Multiple selection editing |
| 226 | ✅ [#204](https://github.com/KenSuenobu/rust-pushrod/issues/204) | 6.3 · `chassis` | ? | M | Error list |
| 227 | ✅ [#205](https://github.com/KenSuenobu/rust-pushrod/issues/205) | 6.4 · `chassis` | ? | S | Project templates |
| 228 | ✅ [#206](https://github.com/KenSuenobu/rust-pushrod/issues/206) | 7.4 · `chassis` | ? | M | Packaging and releases |
| 229 | ✅ [#216](https://github.com/KenSuenobu/rust-pushrod/issues/216) | 1.6 · `chassis` | ? | M | Find in project |
| 230 | ✅ [#217](https://github.com/KenSuenobu/rust-pushrod/issues/217) | 1.7 · `chassis` | ? | L | Multiple windows per project |
| 231 | ✅ [#218](https://github.com/KenSuenobu/rust-pushrod/issues/218) | 2.9 · `chassis` | ? | L | Localization |
| 232 | ✅ [#219](https://github.com/KenSuenobu/rust-pushrod/issues/219) | 2.10 · `chassis` | ? | M | Source control status |
| 233 | ✅ [#220](https://github.com/KenSuenobu/rust-pushrod/issues/220) | 3.10 · `chassis` | ? | XL | Visual form inheritance |
| 234 | ✅ [#221](https://github.com/KenSuenobu/rust-pushrod/issues/221) | 3.11 · `chassis` | ? | M | Accessibility and usability checks |
| 501 | ✅ [#989](https://github.com/KenSuenobu/rust-pushrod/issues/989) | 6.16 · `pushrod` | Y | S | First deprecation, and a check that every deprecation has a date |
| 235 | ✅ [#222](https://github.com/KenSuenobu/rust-pushrod/issues/222) | 4.6 · `chassis` | ? | L | Data bindings in the inspector |
| 331 | ✅ [#624](https://github.com/KenSuenobu/rust-pushrod/issues/624) | 22.4 · `chassis` | N | L | Common actions chosen in the inspector, written as Rust (*RAD ease*) |
| 236 | ✅ [#223](https://github.com/KenSuenobu/rust-pushrod/issues/223) | 5.8 · `chassis` | ? | XL | Code intelligence with rust-analyzer |
| 429 | ✅ [#887](https://github.com/KenSuenobu/rust-pushrod/issues/887) | 5.9 · `chassis` | Y | M | Editor themes in the Code tab: Light, Dark, High contrast, and standard themes from VS Code and IntelliJ |
| 237 | ✅ [#224](https://github.com/KenSuenobu/rust-pushrod/issues/224) | 6.6 · `chassis` | ? | S | Backend choice: SDL2 or SDL3 |
| 238 | ✅ [#312](https://github.com/KenSuenobu/rust-pushrod/issues/312) | 9.1 · `chassis` | ? | L | Command catalog: every designer command by name, with typed arguments |
| 239 | ✅ [#313](https://github.com/KenSuenobu/rust-pushrod/issues/313) | 9.2 · `chassis` | ? | L | MCP server inside Chassis |
| 240 | ✅ [#314](https://github.com/KenSuenobu/rust-pushrod/issues/314) | 9.3 · `chassis` | ? | M | Assistant tools: read the project |
| 241 | ✅ [#315](https://github.com/KenSuenobu/rust-pushrod/issues/315) | 9.4 · `chassis` | ? | L | Assistant tools: edit forms and resources |
| 242 | ✅ [#316](https://github.com/KenSuenobu/rust-pushrod/issues/316) | 9.5 · `chassis` | ? | M | Assistant tools: events, handler code, and builds |
| 243 | ✅ [#317](https://github.com/KenSuenobu/rust-pushrod/issues/317) | 9.6 · `chassis` | ? | S | Assistant tool: a picture of the form |
| 244 | ✅ [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318) | 9.7 · `chassis` | ? | L | Assistant activity, review mode, and safety |
| 245 | ✅ [#319](https://github.com/KenSuenobu/rust-pushrod/issues/319) | 9.8 · `chassis` | ? | M | Connect dialog and assistant guide |
| 246 | ✅ [#322](https://github.com/KenSuenobu/rust-pushrod/issues/322) | 9.10 · `chassis` | ? | M | Assistant settings: every check is configurable |
| 247 | ✅ [#320](https://github.com/KenSuenobu/rust-pushrod/issues/320) | 9.9 · `chassis` | ? | L | Assistant drawer: chat inside Chassis |
| 248 | ✅ [#488](https://github.com/KenSuenobu/rust-pushrod/issues/488) | 2.27 · `pushrod` | ? | M | File chooser: optional native chooser on Windows and macOS, Pushrod's everywhere else |
| 249 | ✅ [#489](https://github.com/KenSuenobu/rust-pushrod/issues/489) | 6.7 · `chassis` | ? | S | Project setting: file chooser (Pushrod, or native on Windows and macOS) |
| 250 | ✅ [#490](https://github.com/KenSuenobu/rust-pushrod/issues/490) | 7.5 · `chassis` | ? | M | Package apps as Flatpak with justified filesystem permissions |
| 430 | ✅ [#927](https://github.com/KenSuenobu/rust-pushrod/issues/927) | 27.1 · `chassis` | Y | M | Import forms: the shared part (*form importers*) |
| 431 | ✅ [#928](https://github.com/KenSuenobu/rust-pushrod/issues/928) | 27.2 · `chassis` | Y | M | Import Visual Basic forms (*form importers*) |
| 432 | ✅ [#929](https://github.com/KenSuenobu/rust-pushrod/issues/929) | 27.3 · `chassis` | Y | M | Import Delphi and Lazarus forms (*form importers*) |
| 433 | ✅ [#931](https://github.com/KenSuenobu/rust-pushrod/issues/931) | 27.5 · `chassis` | Y | S | Import GEM resource files (*form importers*) |
| 353 | ⬜ [#796](https://github.com/KenSuenobu/rust-pushrod/issues/796) | 13.1 · `pushrod` | Y | L | Platform conformance, tested and published (*competitive readiness*) |
| 354 | ⬜ [#797](https://github.com/KenSuenobu/rust-pushrod/issues/797) | 13.2 · `pushrod` | Y | M | The survey task: Pushrod's answer to the standard Rust GUI comparison (*competitive readiness*) |
| 355 | ⬜ [#801](https://github.com/KenSuenobu/rust-pushrod/issues/801) | 13.6 · `pushrod` | Y | L | Published benchmarks against egui, iced and Slint (*competitive readiness*) |
| 481 | ✅ [#958](https://github.com/KenSuenobu/rust-pushrod/issues/958) | 30.2 · `chassis` | N | M | Build Chassis for the browser (*Chassis on the web*) |
| 482 | ✅ [#959](https://github.com/KenSuenobu/rust-pushrod/issues/959) | 30.3 · `chassis` | N | M | Keep projects in the browser (*Chassis on the web*) |
| 483 | ✅ [#960](https://github.com/KenSuenobu/rust-pushrod/issues/960) | 30.4 · `chassis` | Y | S | Browser manners: keys, files, clipboard and touch (*Chassis on the web*) |
| 484 | ✅ [#962](https://github.com/KenSuenobu/rust-pushrod/issues/962) | 30.6 · `chassis` | N | S | Try Chassis page (*Chassis on the web*) |

**248** · checkpoint · **Chassis v2 released**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 252 | ✅ [#120](https://github.com/KenSuenobu/rust-pushrod/issues/120) | 5.9 · `pushrod` | ? | S | Stack layout (one child visible at a time) |
| 253 | ✅ [#49](https://github.com/KenSuenobu/rust-pushrod/issues/49) | 4.2 · `pushrod` | ? | — | Spin box |
| 254 | ✅ [#53](https://github.com/KenSuenobu/rust-pushrod/issues/53) | 4.6 · `pushrod` | ? | — | Combo box |
| 255 | ✅ [#253](https://github.com/KenSuenobu/rust-pushrod/issues/253) | 1.2 · `extra-widgets` | ? | — | Extra widgets gallery example |
| 256 | ✅ [#258](https://github.com/KenSuenobu/rust-pushrod/issues/258) | 2.1 · `extra-widgets` | ? | M | Menu button and split button |
| 257 | ✅ [#50](https://github.com/KenSuenobu/rust-pushrod/issues/50) | 2.2 · `extra-widgets` | ? | M | Segmented control |
| 258 | ✅ [#259](https://github.com/KenSuenobu/rust-pushrod/issues/259) | 2.3 · `extra-widgets` | ? | S | Stepper (up and down arrows) |
| 259 | ✅ [#127](https://github.com/KenSuenobu/rust-pushrod/issues/127) | 2.4 · `extra-widgets` | ? | M | Dial (rotary knob) |
| 260 | ✅ [#54](https://github.com/KenSuenobu/rust-pushrod/issues/54) | 2.5 · `extra-widgets` | ? | S | Level indicator (meter) |
| 261 | ✅ [#306](https://github.com/KenSuenobu/rust-pushrod/issues/306) | 2.10 · `extra-widgets` | ? | M | Range slider (two thumbs) |
| 262 | ✅ [#260](https://github.com/KenSuenobu/rust-pushrod/issues/260) | 3.1 · `extra-widgets` | ? | M | Calendar (month view) |
| 263 | ✅ [#91](https://github.com/KenSuenobu/rust-pushrod/issues/91) | 3.2 · `extra-widgets` | ? | M | Date picker |
| 264 | ✅ [#261](https://github.com/KenSuenobu/rust-pushrod/issues/261) | 3.3 · `extra-widgets` | ? | M | Time field and date-time field |
| 265 | ✅ [#46](https://github.com/KenSuenobu/rust-pushrod/issues/46) | 3.4 · `extra-widgets` | ? | L | Color well and color picker |
| 266 | ✅ [#129](https://github.com/KenSuenobu/rust-pushrod/issues/129) | 3.5 · `extra-widgets` | ? | M | Font chooser |
| 267 | ✅ [#262](https://github.com/KenSuenobu/rust-pushrod/issues/262) | 3.6 · `extra-widgets` | ? | S | Path field (file or folder with Browse) |
| 268 | ✅ [#307](https://github.com/KenSuenobu/rust-pushrod/issues/307) | 3.10 · `extra-widgets` | ? | L | Token field (tags in a field) |
| 269 | ✅ [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55) | 4.1 · `extra-widgets` | ? | L | Tree view (outline) |
| 270 | ✅ [#263](https://github.com/KenSuenobu/rust-pushrod/issues/263) | 4.6 · `extra-widgets` | ? | S | Check list |
| 271 | ✅ [#264](https://github.com/KenSuenobu/rust-pushrod/issues/264) | 4.7 · `extra-widgets` | ? | M | Editable list (add, remove, reorder) |
| 272 | ✅ [#265](https://github.com/KenSuenobu/rust-pushrod/issues/265) | 5.2 · `extra-widgets` | ? | S | Accordion (one section open at a time) |
| 273 | ✅ [#266](https://github.com/KenSuenobu/rust-pushrod/issues/266) | 5.3 · `extra-widgets` | ? | M | Sidebar (navigation list) |
| 274 | ✅ [#267](https://github.com/KenSuenobu/rust-pushrod/issues/267) | 6.1 · `extra-widgets` | ? | S | Input dialog (ask for one value) |
| 275 | ✅ [#268](https://github.com/KenSuenobu/rust-pushrod/issues/268) | 6.2 · `extra-widgets` | ? | S | Progress dialog |
| 276 | ✅ [#269](https://github.com/KenSuenobu/rust-pushrod/issues/269) | 6.3 · `extra-widgets` | ? | M | Task dialog (alert with details and options) |
| 277 | ✅ [#309](https://github.com/KenSuenobu/rust-pushrod/issues/309) | 6.10 · `extra-widgets` | ? | S | Recent files menu |
| 278 | ✅ [#475](https://github.com/KenSuenobu/rust-pushrod/issues/475) | 2.11 · `extra-widgets` | ? | S | Sparkline (word-sized trend line) |
| 279 | ✅ [#478](https://github.com/KenSuenobu/rust-pushrod/issues/478) | 2.12 · `extra-widgets` | ? | S | Pagination (page navigator) |
| 280 | ✅ [#479](https://github.com/KenSuenobu/rust-pushrod/issues/479) | 2.13 · `extra-widgets` | ? | S | Rating (stars) |
| 281 | ✅ [#477](https://github.com/KenSuenobu/rust-pushrod/issues/477) | 6.11 · `extra-widgets` | ? | M | Toast notifications |

**279** · checkpoint · **pushrod-extra-widgets MVP released**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 283 | ✅ [#270](https://github.com/KenSuenobu/rust-pushrod/issues/270) | 2.7 · `extra-widgets` | ? | M | Ruler |
| 284 | ✅ [#271](https://github.com/KenSuenobu/rust-pushrod/issues/271) | 2.8 · `extra-widgets` | ? | M | Shortcut field (key combination recorder) |
| 285 | ✅ [#272](https://github.com/KenSuenobu/rust-pushrod/issues/272) | 3.7 · `extra-widgets` | ? | M | Image well |
| 286 | ✅ [#273](https://github.com/KenSuenobu/rust-pushrod/issues/273) | 3.8 · `extra-widgets` | ? | M | New password (enter, confirm, strength) |
| 287 | ✅ [#274](https://github.com/KenSuenobu/rust-pushrod/issues/274) | 3.9 · `extra-widgets` | ? | M | Character picker |
| 288 | ✅ [#45](https://github.com/KenSuenobu/rust-pushrod/issues/45) | 4.2 · `extra-widgets` | ? | M | Column browser |
| 289 | ✅ [#275](https://github.com/KenSuenobu/rust-pushrod/issues/275) | 4.3 · `extra-widgets` | ? | L | Icon grid view |
| 290 | ✅ [#276](https://github.com/KenSuenobu/rust-pushrod/issues/276) | 4.4 · `extra-widgets` | ? | XL | Data grid (editable table) |
| 291 | ✅ [#277](https://github.com/KenSuenobu/rust-pushrod/issues/277) | 4.10 · `extra-widgets` | ? | M | Filter field (live filter for lists, tables, and trees) |
| 292 | ✅ [#278](https://github.com/KenSuenobu/rust-pushrod/issues/278) | 4.8 · `extra-widgets` | ? | M | Dual list (list builder) |
| 293 | ✅ [#279](https://github.com/KenSuenobu/rust-pushrod/issues/279) | 4.11 · `extra-widgets` | ? | L | Rule editor (query builder) |
| 294 | ✅ [#280](https://github.com/KenSuenobu/rust-pushrod/issues/280) | 4.12 · `extra-widgets` | ? | M | Image viewer (zoom and pan) |
| 295 | ✅ [#281](https://github.com/KenSuenobu/rust-pushrod/issues/281) | 5.4 · `extra-widgets` | ? | L | Document tabs (closable and reorderable) |
| 296 | ✅ [#282](https://github.com/KenSuenobu/rust-pushrod/issues/282) | 6.4 · `extra-widgets` | ? | M | Wizard (step-by-step assistant) |
| 297 | ✅ [#283](https://github.com/KenSuenobu/rust-pushrod/issues/283) | 6.5 · `extra-widgets` | ? | M | Settings dialog |
| 298 | ✅ [#284](https://github.com/KenSuenobu/rust-pushrod/issues/284) | 6.6 · `extra-widgets` | ? | S | About dialog |
| 299 | ✅ [#285](https://github.com/KenSuenobu/rust-pushrod/issues/285) | 6.7 · `extra-widgets` | ? | M | Find and replace bar |
| 300 | ✅ [#286](https://github.com/KenSuenobu/rust-pushrod/issues/286) | 6.8 · `extra-widgets` | ? | M | Keyboard shortcuts editor |
| 301 | ✅ [#474](https://github.com/KenSuenobu/rust-pushrod/issues/474) | 4.16 · `extra-widgets` | ? | XL | Charts: line, bar, area, and donut |
| 302 | ✅ [#476](https://github.com/KenSuenobu/rust-pushrod/issues/476) | 5.5 · `extra-widgets` | ? | XL | Dock layout: tabbed panes that can be rearranged and pulled out |
| 339 | ✅ [#775](https://github.com/KenSuenobu/rust-pushrod/issues/775) | 7.1 · `extra-widgets` | N | L | Terminal view (cell grid, cursor, selection, scrollback) |
| 340 | ✅ [#776](https://github.com/KenSuenobu/rust-pushrod/issues/776) | 7.2 · `extra-widgets` | Y | L | Hex view and hex editor |
| 341 | ✅ [#777](https://github.com/KenSuenobu/rust-pushrod/issues/777) | 7.3 · `extra-widgets` | Y | M | Activity list (jobs with progress) |
| 342 | ✅ [#778](https://github.com/KenSuenobu/rust-pushrod/issues/778) | 7.4 · `extra-widgets` | Y | L | Diff view (text and folders) |
| 343 | ✅ [#779](https://github.com/KenSuenobu/rust-pushrod/issues/779) | 7.5 · `extra-widgets` | Y | S | Record navigator |
| 344 | ✅ [#780](https://github.com/KenSuenobu/rust-pushrod/issues/780) | 7.6 · `extra-widgets` | Y | L | Help and Markdown view |
| 345 | ✅ [#781](https://github.com/KenSuenobu/rust-pushrod/issues/781) | 7.7 · `extra-widgets` | Y | XL | Rich text editor |
| 346 | ✅ [#782](https://github.com/KenSuenobu/rust-pushrod/issues/782) | 7.8 · `extra-widgets` | Y | XL | Scheduler (day, week, month) |
| 347 | ✅ [#783](https://github.com/KenSuenobu/rust-pushrod/issues/783) | 7.9 · `extra-widgets` | Y | L | Timeline and Gantt chart |
| 348 | ✅ [#784](https://github.com/KenSuenobu/rust-pushrod/issues/784) | 7.10 · `extra-widgets` | Y | L | Node graph editor |
| 349 | ✅ [#785](https://github.com/KenSuenobu/rust-pushrod/issues/785) | 7.11 · `extra-widgets` | Y | L | Waveform view and transport bar |
| 350 | ✅ [#786](https://github.com/KenSuenobu/rust-pushrod/issues/786) | 7.12 · `extra-widgets` | Y | M | On-screen keyboard and numeric keypad |
| 351 | ✅ [#787](https://github.com/KenSuenobu/rust-pushrod/issues/787) | 7.13 · `extra-widgets` | Y | S | Gauge: a read-only style of the dial |

**300** · checkpoint · **Extra widgets 3 released**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 304 | ✅ [#99](https://github.com/KenSuenobu/rust-pushrod/issues/99) | 9.7 · `pushrod` | ? | M | Callback handles: disconnect, block, and unblock |
| 305 | ✅ [#119](https://github.com/KenSuenobu/rust-pushrod/issues/119) | 5.8 · `pushrod` | ? | M | Grid layout |
| 306 | ✅ [#86](https://github.com/KenSuenobu/rust-pushrod/issues/86) | 2.17 · `pushrod` | ? | S | Switch (on/off slide toggle) |
| 307 | ✅ [#89](https://github.com/KenSuenobu/rust-pushrod/issues/89) | 2.20 · `pushrod` | ? | S | Message bar (non-modal inline notice) |
| 308 | ✅ [#128](https://github.com/KenSuenobu/rust-pushrod/issues/128) | 4.10 · `pushrod` | ? | S | Busy spinner |
| 309 | ✅ [#291](https://github.com/KenSuenobu/rust-pushrod/issues/291) | 2.23 · `pushrod` | ? | M | Selectable label text |
| 310 | ✅ [#292](https://github.com/KenSuenobu/rust-pushrod/issues/292) | 2.24 · `pushrod` | ? | S | Count badge on buttons, tabs, and rows |
| 311 | ✅ [#293](https://github.com/KenSuenobu/rust-pushrod/issues/293) | 4.11 · `pushrod` | ? | S | Empty-state text for list, table, and other views |
| 312 | ✅ [#294](https://github.com/KenSuenobu/rust-pushrod/issues/294) | 4.12 · `pushrod` | ? | S | Arithmetic in number fields |
| 313 | ✅ [#24](https://github.com/KenSuenobu/rust-pushrod/issues/24) | 1.9 · `pushrod` | ? | L | Dirty-rectangle redraw |
| 314 | ✅ [#147](https://github.com/KenSuenobu/rust-pushrod/issues/147) | 11.6 · `pushrod` | ? | — | Chassis: Code editor find |
| 315 | ✅ [#148](https://github.com/KenSuenobu/rust-pushrod/issues/148) | 11.7 · `pushrod` | ? | — | Chassis: Code editor auto-indent and bracket matching |
| 316 | ✅ [#150](https://github.com/KenSuenobu/rust-pushrod/issues/150) | 11.9 · `pushrod` | ? | — | Chassis: Code editor documentation, example, and tests |
| 317 | ✅ [#481](https://github.com/KenSuenobu/rust-pushrod/issues/481) | 10.7 · `pushrod` | ? | L | Tray icon with Pushrod's own artwork and a Pushrod-drawn menu (SDL3) |
| 318 | ⬜ [#482](https://github.com/KenSuenobu/rust-pushrod/issues/482) | 10.8 · `pushrod` | ? | L | System notifications: one notify call that uses a toast when the window is visible and the system's notification when it isn't |
| 334 | ⬜ [#789](https://github.com/KenSuenobu/rust-pushrod/issues/789) | 10.9 · `pushrod` | Y | M | Mesh primitive in the painter |
| 335 | ✅ [#790](https://github.com/KenSuenobu/rust-pushrod/issues/790) | 10.10 · `pushrod` | Y | M | SDL canvas: draw with the SDL renderer inside a widget |
| 336 | ⬜ [#791](https://github.com/KenSuenobu/rust-pushrod/issues/791) | 10.11 · `pushrod` | Y | L | pushrod-egui: egui inside a Pushrod widget |
| 337 | ✅ [#792](https://github.com/KenSuenobu/rust-pushrod/issues/792) | 10.12 · `pushrod` | Y | XL | GPU canvas: 3D through SDL3's GPU API |
| 338 | ✅ [#793](https://github.com/KenSuenobu/rust-pushrod/issues/793) | 10.13 · `pushrod` | Y | L | 3D on SDL2: offscreen rendering copied into the canvas |
| 319 | ✅ [#74](https://github.com/KenSuenobu/rust-pushrod/issues/74) | 8.1 · `pushrod` | ? | XL | Theme for colors and metrics (future) |
| 320 | ✅ [#75](https://github.com/KenSuenobu/rust-pushrod/issues/75) | 8.2 · `pushrod` | ? | L | Skins: image-based widget rendering (future) |

### Chassis v3 (milestone **Chassis v3**)

Added 2026-12-20: the Chassis v3 roadmap, in its five phases, with Pushrod's competitive-readiness work where it fits (reactive state before data in V3.3; embedding and kiosks in V3.4). Steps 356 to 428.

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 356 | ✅ [#815](https://github.com/KenSuenobu/rust-pushrod/issues/815) | 10.1 · `chassis` | Y | M | Debug configurations for VS Code and RustRover |
| 357 | ⬜ [#816](https://github.com/KenSuenobu/rust-pushrod/issues/816) | 10.2 · `chassis` | Y | M | Open in your IDE: jump to a file and line, and start debugging there |
| 358 | ⬜ [#817](https://github.com/KenSuenobu/rust-pushrod/issues/817) | 10.3 · `chassis` | Y | M | Event breakpoints in the generated debug configurations |
| 359 | ⬜ [#818](https://github.com/KenSuenobu/rust-pushrod/issues/818) | 10.4 · `pushrod` | N | L | Pushrod devtools agent: a debug-only channel into a running application |
| 360 | ⬜ [#819](https://github.com/KenSuenobu/rust-pushrod/issues/819) | 10.5 · `chassis` | Y | L | Live inspector: the running application's widgets in Chassis |
| 361 | ⬜ [#820](https://github.com/KenSuenobu/rust-pushrod/issues/820) | 10.6 · `chassis` | Y | M | Performance overlay: frame time, invalidations, and texture memory |
| 362 | ⬜ [#821](https://github.com/KenSuenobu/rust-pushrod/issues/821) | 11.1 · `chassis` | N | S | Development resource loading: read the resource file from disk in debug builds |
| 363 | ⬜ [#822](https://github.com/KenSuenobu/rust-pushrod/issues/822) | 11.2 · `pushrod` | N | L | Reload a form in place, keeping widget state |
| 364 | ⬜ [#823](https://github.com/KenSuenobu/rust-pushrod/issues/823) | 11.3 · `chassis` | N | M | Save to the running app: hot reload from Chassis |
| 365 | ⬜ [#824](https://github.com/KenSuenobu/rust-pushrod/issues/824) | 11.4 · `chassis` | Y | M | Fast restart: rebuild and return to the same form |
| 366 | ⬜ [#858](https://github.com/KenSuenobu/rust-pushrod/issues/858) | 18.1 · `chassis` | Y | S | Target catalog: the platforms SDL supports, per backend |
| 367 | ⬜ [#859](https://github.com/KenSuenobu/rust-pushrod/issues/859) | 18.2 · `chassis` | Y | S | Project targets: choose where the application runs |
| 368 | ⬜ [#860](https://github.com/KenSuenobu/rust-pushrod/issues/860) | 18.3 · `chassis` | Y | M | Toolchain doctor |
| 369 | ⬜ [#861](https://github.com/KenSuenobu/rust-pushrod/issues/861) | 18.4 · `chassis` | N | L | Build for every target |

**370** · checkpoint · **Chassis v3: V3.1 Debug, reload, and targets**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 371 | ⬜ [#825](https://github.com/KenSuenobu/rust-pushrod/issues/825) | 12.1 · `chassis` | N | L | Canonical text rendering of form and resource files |
| 372 | ⬜ [#826](https://github.com/KenSuenobu/rust-pushrod/issues/826) | 12.2 · `chassis` | Y | S | Git diff driver for resource files |
| 373 | ⬜ [#827](https://github.com/KenSuenobu/rust-pushrod/issues/827) | 12.3 · `chassis` | N | XL | Three-way structural merge of resource files |
| 374 | ⬜ [#828](https://github.com/KenSuenobu/rust-pushrod/issues/828) | 12.4 · `chassis` | Y | L | Conflict editor in Chassis |
| 375 | ⬜ [#829](https://github.com/KenSuenobu/rust-pushrod/issues/829) | 12.5 · `chassis` | Y | M | `chassis check`: validate a project in CI |
| 376 | ⬜ [#830](https://github.com/KenSuenobu/rust-pushrod/issues/830) | 12.6 · `chassis` | Y | M | Visual diff: compare two versions of a form |
| 377 | ⬜ [#831](https://github.com/KenSuenobu/rust-pushrod/issues/831) | 12.7 · `chassis` | Y | M | Diff view |
| 378 | ⬜ [#832](https://github.com/KenSuenobu/rust-pushrod/issues/832) | 13.1 · `chassis` | N | XL | Design host: draw the project's own widget libraries on the canvas |
| 379 | ⬜ [#833](https://github.com/KenSuenobu/rust-pushrod/issues/833) | 13.2 · `chassis` | N | L | Frames: reusable form fragments |
| 380 | ⬜ [#834](https://github.com/KenSuenobu/rust-pushrod/issues/834) | 13.3 · `pushrod` | N | L | Non-visual components and the component tray |
| 381 | ⬜ [#835](https://github.com/KenSuenobu/rust-pushrod/issues/835) | 13.4 · `pushrod` | Y | L | Standard non-visual components |
| 382 | ⬜ [#836](https://github.com/KenSuenobu/rust-pushrod/issues/836) | 13.5 · `pushrod` | Y | M | Design-time API for widget libraries |
| 383 | ⬜ [#837](https://github.com/KenSuenobu/rust-pushrod/issues/837) | 13.6 · `chassis` | Y | L | Custom property editors and component editors |
| 384 | ⬜ [#838](https://github.com/KenSuenobu/rust-pushrod/issues/838) | 13.7 · `chassis` | Y | L | Component manager: add widget libraries from crates.io |
| 385 | ⬜ [#851](https://github.com/KenSuenobu/rust-pushrod/issues/851) | 16.2 · `chassis` | Y | M | Cargo.toml editor: dependencies and features |

**386** · checkpoint · **Chassis v3: V3.2 Teams and components**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 387 | ⬜ [#798](https://github.com/KenSuenobu/rust-pushrod/issues/798) | 13.3 · `pushrod` | Y | L | Reactive state: signals and computed values (*competitive readiness*) |
| 388 | ⬜ [#799](https://github.com/KenSuenobu/rust-pushrod/issues/799) | 13.4 · `pushrod` | Y | L | Observable lists bound to list, table and tree views (*competitive readiness*) |
| 389 | ⬜ [#839](https://github.com/KenSuenobu/rust-pushrod/issues/839) | 14.1 · `pushrod` | N | M | Background work bridge: run tasks off the UI thread and post results back |
| 390 | ⬜ [#840](https://github.com/KenSuenobu/rust-pushrod/issues/840) | 14.2 · `chassis` | N | L | Data source components: databases and files |
| 391 | ⬜ [#841](https://github.com/KenSuenobu/rust-pushrod/issues/841) | 14.3 · `chassis` | Y | L | Query designer: SQL to typed Rust |
| 392 | ⬜ [#842](https://github.com/KenSuenobu/rust-pushrod/issues/842) | 14.4 · `chassis` | N | XL | Data-aware binding: lists, tables, the data grid, and fields |
| 393 | ⬜ [#843](https://github.com/KenSuenobu/rust-pushrod/issues/843) | 14.5 · `chassis` | Y | XL | Report designer: banded reports |
| 394 | ⬜ [#844](https://github.com/KenSuenobu/rust-pushrod/issues/844) | 14.6 · `chassis` | Y | L | Report output: PDF export and printing |
| 395 | ⬜ [#845](https://github.com/KenSuenobu/rust-pushrod/issues/845) | 15.1 · `chassis` | N | M | Test explorer |
| 396 | ⬜ [#846](https://github.com/KenSuenobu/rust-pushrod/issues/846) | 15.2 · `chassis` | N | L | UI test recorder |
| 397 | ⬜ [#847](https://github.com/KenSuenobu/rust-pushrod/issues/847) | 15.3 · `chassis` | Y | M | Checks while recording: properties and golden screenshots |
| 398 | ⬜ [#848](https://github.com/KenSuenobu/rust-pushrod/issues/848) | 15.4 · `chassis` | Y | S | Golden image review |
| 399 | ⬜ [#849](https://github.com/KenSuenobu/rust-pushrod/issues/849) | 15.5 · `chassis` | Y | M | Code coverage in the gutter |

**400** · checkpoint · **Chassis v3: V3.3 Data and testing**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 401 | ⬜ [#800](https://github.com/KenSuenobu/rust-pushrod/issues/800) | 13.5 · `pushrod` | Y | M | Embed Pushrod in an existing SDL application (*competitive readiness*) |
| 402 | ⬜ [#802](https://github.com/KenSuenobu/rust-pushrod/issues/802) | 13.7 · `pushrod` | Y | M | Kiosks and single-board computers without a desktop (*competitive readiness*) |
| 403 | ⬜ [#850](https://github.com/KenSuenobu/rust-pushrod/issues/850) | 16.1 · `chassis` | N | L | Open existing Cargo crates and workspaces |
| 404 | ⬜ [#852](https://github.com/KenSuenobu/rust-pushrod/issues/852) | 16.3 · `chassis` | Y | M | rustfmt and Clippy |
| 405 | ⬜ [#853](https://github.com/KenSuenobu/rust-pushrod/issues/853) | 16.4 · `chassis` | Y | S | F1 help: widget documentation and Rust docs |
| 406 | ⬜ [#854](https://github.com/KenSuenobu/rust-pushrod/issues/854) | 16.5 · `chassis` | Y | M | Run configurations |
| 407 | ⬜ [#855](https://github.com/KenSuenobu/rust-pushrod/issues/855) | 17.1 · `chassis` | N | M | Bridge protocol: Chassis commands for other editors |
| 408 | ⬜ [#856](https://github.com/KenSuenobu/rust-pushrod/issues/856) | 17.2 · `chassis` | Y | L | VS Code extension |
| 409 | ⬜ [#857](https://github.com/KenSuenobu/rust-pushrod/issues/857) | 17.3 · `chassis` | Y | L | IntelliJ and RustRover plugin |
| 410 | ⬜ [#862](https://github.com/KenSuenobu/rust-pushrod/issues/862) | 18.5 · `chassis` | Y | L | Run on another target: Wine, QEMU, or a device |
| 411 | ⬜ [#863](https://github.com/KenSuenobu/rust-pushrod/issues/863) | 18.6 · `chassis` | Y | M | Package for each target |
| 412 | ⬜ [#864](https://github.com/KenSuenobu/rust-pushrod/issues/864) | 18.7 · `chassis` | Y | M | CI workflow generator |
| 413 | ⬜ [#865](https://github.com/KenSuenobu/rust-pushrod/issues/865) | 19.1 · `chassis` | Y | M | Preview variants: several sizes and scale factors at once |
| 414 | ⬜ [#866](https://github.com/KenSuenobu/rust-pushrod/issues/866) | 19.2 · `chassis` | Y | M | Pseudo-localization and language preview |
| 415 | ⬜ [#867](https://github.com/KenSuenobu/rust-pushrod/issues/867) | 19.3 · `chassis` | Y | S | Theme preview |
| 416 | ⬜ [#868](https://github.com/KenSuenobu/rust-pushrod/issues/868) | 19.4 · `chassis` | N | M | Autosave and crash recovery |
| 417 | ⬜ [#869](https://github.com/KenSuenobu/rust-pushrod/issues/869) | 19.5 · `chassis` | Y | M | Local history |
| 418 | ⬜ [#870](https://github.com/KenSuenobu/rust-pushrod/issues/870) | 20.1 · `chassis` | N | XL | Plugin API: commands, panels, generators, and checks |
| 419 | ⬜ [#871](https://github.com/KenSuenobu/rust-pushrod/issues/871) | 20.2 · `chassis` | Y | L | Plugin manager and permissions |
| 420 | ⬜ [#872](https://github.com/KenSuenobu/rust-pushrod/issues/872) | 20.3 · `chassis` | Y | S | Start page |
| 421 | ⬜ [#873](https://github.com/KenSuenobu/rust-pushrod/issues/873) | 20.4 · `chassis` | Y | L | Interactive tutorial: build your first form |

**422** · checkpoint · **Chassis v3: V3.4 Integration, IDE bridges, polish, and extensibility**

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 423 | ⬜ [#874](https://github.com/KenSuenobu/rust-pushrod/issues/874) | 21.1 · `chassis` | Y | M | Code folding |
| 424 | ⬜ [#875](https://github.com/KenSuenobu/rust-pushrod/issues/875) | 21.2 · `chassis` | Y | L | Multiple cursors and column selection |
| 425 | ⬜ [#876](https://github.com/KenSuenobu/rust-pushrod/issues/876) | 21.3 · `chassis` | Y | M | Minimap |
| 426 | ⬜ [#877](https://github.com/KenSuenobu/rust-pushrod/issues/877) | 21.4 · `chassis` | Y | M | Find and replace across the project, with regular expressions |
| 427 | ⬜ [#878](https://github.com/KenSuenobu/rust-pushrod/issues/878) | 21.5 · `chassis` | Y | M | Snippets |

**428** · checkpoint · **Chassis v3: V3.5 Optional: code editor tier 2**

**Research backlog** (parked)

| # | Ticket | Code · area | Parallel | Effort | What and why |
| --- | --- | --- | --- | --- | --- |
| 486 | ⬜ [#970](https://github.com/KenSuenobu/rust-pushrod/issues/970) | 33.1 · `chassis` | Y | M | App from a database table |
| 487 | ⬜ [#961](https://github.com/KenSuenobu/rust-pushrod/issues/961) | 30.5 · `chassis` | N | M | Try It: try a form in the page before it is built |
| 488 | ⬜ [#971](https://github.com/KenSuenobu/rust-pushrod/issues/971) | 33.2 · `pushrod` | Y | M | HTTP data source |
| 489 | ⬜ [#972](https://github.com/KenSuenobu/rust-pushrod/issues/972) | 33.3 · `chassis` | N | M | App from an OpenAPI file |
| 491 | ⬜ [#963](https://github.com/KenSuenobu/rust-pushrod/issues/963) | 31.1 · `chassis` | Y | M | Sign in with GitHub |
| 492 | ⬜ [#964](https://github.com/KenSuenobu/rust-pushrod/issues/964) | 31.2 · `chassis` | N | M | Open and save projects in a repository |
| 493 | ⬜ [#965](https://github.com/KenSuenobu/rust-pushrod/issues/965) | 31.3 · `chassis` | N | M | Build with GitHub Actions |
| 494 | ⬜ [#966](https://github.com/KenSuenobu/rust-pushrod/issues/966) | 31.4 · `chassis` | Y | S | Share a form by link |
| 495 | ⬜ [#967](https://github.com/KenSuenobu/rust-pushrod/issues/967) | 31.5 · `chassis` | Y | S | Template gallery |
| 497 | ⬜ [#968](https://github.com/KenSuenobu/rust-pushrod/issues/968) | 32.1 · `chassis` | Y | M | Chassis server in a container |
| 498 | ⬜ [#969](https://github.com/KenSuenobu/rust-pushrod/issues/969) | 32.2 · `chassis` | N | L | Build and run on your server |
| 434 | ⬜ [#902](https://github.com/KenSuenobu/rust-pushrod/issues/902) | 23.1 · `chassis` | Y | S | Lock and hide widgets while designing |
| 435 | ⬜ [#903](https://github.com/KenSuenobu/rust-pushrod/issues/903) | 23.2 · `chassis` | Y | S | Keep a palette tool to place several widgets |
| 436 | ⬜ [#907](https://github.com/KenSuenobu/rust-pushrod/issues/907) | 23.6 · `chassis` | Y | S | Copy the look of a widget |
| 437 | ⬜ [#909](https://github.com/KenSuenobu/rust-pushrod/issues/909) | 23.8 · `chassis` | Y | S | Find widgets and resources |
| 438 | ⬜ [#912](https://github.com/KenSuenobu/rust-pushrod/issues/912) | 23.11 · `chassis` | Y | S | Shortcut and mnemonic check |
| 439 | ⬜ [#915](https://github.com/KenSuenobu/rust-pushrod/issues/915) | 23.14 · `pushrod` | Y | S | Tab order separate from drawing order |
| 440 | ⬜ [#906](https://github.com/KenSuenobu/rust-pushrod/issues/906) | 23.5 · `chassis` | Y | S | Set the Tab order from widget positions |
| 441 | ⬜ [#911](https://github.com/KenSuenobu/rust-pushrod/issues/911) | 23.10 · `chassis` | N | M | Form outline: arrange, restack and nest widgets |
| 442 | ⬜ [#923](https://github.com/KenSuenobu/rust-pushrod/issues/923) | 26.1 · `pushrod` | Y | M | Session recorder |
| 443 | ⬜ [#934](https://github.com/KenSuenobu/rust-pushrod/issues/934) | 28.1 · `extra-widgets` | N | M | Tree table |
| 444 | ⬜ [#935](https://github.com/KenSuenobu/rust-pushrod/issues/935) | 28.2 · `extra-widgets` | Y | M | Message list |
| 446 | ⬜ [#916](https://github.com/KenSuenobu/rust-pushrod/issues/916) | 24.1 · `chassis` | N | M | Form map |
| 447 | ⬜ [#919](https://github.com/KenSuenobu/rust-pushrod/issues/919) | 25.1 · `chassis` | Y | M | Formulas for properties, written as Rust |
| 448 | ⬜ [#920](https://github.com/KenSuenobu/rust-pushrod/issues/920) | 25.2 · `chassis` | N | S | Formula editor in the inspector |
| 449 | ⬜ [#924](https://github.com/KenSuenobu/rust-pushrod/issues/924) | 26.2 · `chassis` | N | M | Rewind timeline |
| 450 | ⬜ [#932](https://github.com/KenSuenobu/rust-pushrod/issues/932) | 27.6 · `pushrod` | Y | M | A window for a command-line tool |
| 451 | ⬜ [#904](https://github.com/KenSuenobu/rust-pushrod/issues/904) | 23.3 · `chassis` | Y | M | My palette: save widgets as a template |
| 452 | ⬜ [#905](https://github.com/KenSuenobu/rust-pushrod/issues/905) | 23.4 · `chassis` | N | M | Repeated widgets with one handler |
| 453 | ⬜ [#908](https://github.com/KenSuenobu/rust-pushrod/issues/908) | 23.7 · `chassis` | Y | M | Change a widget into another type |
| 454 | ⬜ [#910](https://github.com/KenSuenobu/rust-pushrod/issues/910) | 23.9 · `chassis` | Y | M | Where is this used? |
| 455 | ⬜ [#913](https://github.com/KenSuenobu/rust-pushrod/issues/913) | 23.12 · `chassis` | Y | S | Start position picker |
| 456 | ⬜ [#917](https://github.com/KenSuenobu/rust-pushrod/issues/917) | 24.2 · `pushrod` | Y | M | Named form states |
| 457 | ⬜ [#926](https://github.com/KenSuenobu/rust-pushrod/issues/926) | 26.4 · `chassis` | N | S | Immediate window |
| 458 | ⬜ [#937](https://github.com/KenSuenobu/rust-pushrod/issues/937) | 28.4 · `extra-widgets` | N | S | JSON viewer |
| 460 | ⬜ [#921](https://github.com/KenSuenobu/rust-pushrod/issues/921) | 25.3 · `chassis` | Y | M | Flow view: see a handler as a diagram |
| 461 | ⬜ [#914](https://github.com/KenSuenobu/rust-pushrod/issues/914) | 23.13 · `chassis` | Y | M | Icon painter |
| 462 | ⬜ [#918](https://github.com/KenSuenobu/rust-pushrod/issues/918) | 24.3 · `chassis` | N | M | Design each form state |
| 463 | ⬜ [#925](https://github.com/KenSuenobu/rust-pushrod/issues/925) | 26.3 · `chassis` | N | S | Save and open recordings |
| 464 | ⬜ [#930](https://github.com/KenSuenobu/rust-pushrod/issues/930) | 27.4 · `chassis` | Y | S | Import Qt Designer forms |
| 465 | ⬜ [#933](https://github.com/KenSuenobu/rust-pushrod/issues/933) | 27.7 · `chassis` | N | S | Form from a sketch or screenshot |
| 466 | ⬜ [#938](https://github.com/KenSuenobu/rust-pushrod/issues/938) | 28.5 · `extra-widgets` | Y | M | Card board |
| 467 | ⬜ [#939](https://github.com/KenSuenobu/rust-pushrod/issues/939) | 28.6 · `extra-widgets` | Y | S | Treemap |
| 468 | ⬜ [#940](https://github.com/KenSuenobu/rust-pushrod/issues/940) | 28.7 · `extra-widgets` | Y | M | Curve editor |
| 469 | ⬜ [#943](https://github.com/KenSuenobu/rust-pushrod/issues/943) | 29.1 · `pushrod` | Y | M | Check for updates |
| 470 | ⬜ [#944](https://github.com/KenSuenobu/rust-pushrod/issues/944) | 29.2 · `pushrod` | Y | M | Crash reports the user can read |
| 471 | ⬜ [#945](https://github.com/KenSuenobu/rust-pushrod/issues/945) | 29.3 · `pushrod` | Y | S | Use an application with a gamepad |
| 472 | ⬜ [#946](https://github.com/KenSuenobu/rust-pushrod/issues/946) | 29.4 · `pushrod` | Y | M | Spell check in text fields |
| 475 | ⬜ [#936](https://github.com/KenSuenobu/rust-pushrod/issues/936) | 28.3 · `extra-widgets` | N | L | Sheet |
| 476 | ⬜ [#941](https://github.com/KenSuenobu/rust-pushrod/issues/941) | 28.8 · `extra-widgets` | N | L | PDF view |
| 477 | ⬜ [#942](https://github.com/KenSuenobu/rust-pushrod/issues/942) | 28.9 · `extra-widgets` | N | M | Map view |
| 478 | ⬜ [#947](https://github.com/KenSuenobu/rust-pushrod/issues/947) | 29.5 · `pushrod` | N | M | Scripts for your users |
| 321 | ⬜ [#108](https://github.com/KenSuenobu/rust-pushrod/issues/108) | 10.4 · `pushrod` | ? | XL | Research: Atari ST / TOS backend |
| 352 | ⬜ [#788](https://github.com/KenSuenobu/rust-pushrod/issues/788) | 7.14 · `extra-widgets` | N | L | Print preview, page setup and print dialogs |

## Part 1: Pushrod v0.1, dialog applications

Everything needed to build and ship real dialog-style applications with Pushrod, ending with the first crates.io release.

### Step 1: Split the standard widgets into the pushrod-widgets crate

**Issue:** [#130](https://github.com/KenSuenobu/rust-pushrod/issues/130) `pushrod: [1.21] Split the standard widgets into the pushrod-widgets crate`

**Delivers:** Make Pushrod a Cargo workspace: `pushrod` is the core, and the standard widgets move to their own crate, `pushrod-widgets`.

**Status:** done (issue closed). Its video can be a recap of the finished work.

**Builds on:** nothing.

**Show on video:**

- [ ] `cargo test --workspace`, clippy, and docs pass
- [ ] The core builds and runs with no widget crate (root widget only)
- [ ] `pushrod-widgets` uses only public core API
- [ ] Docs, README, and examples show both dependencies

### Step 2: CI: build, test, clippy, fmt, doc with SDL2

**Issue:** [#69](https://github.com/KenSuenobu/rust-pushrod/issues/69) `pushrod: [7.1] CI: build, test, clippy, fmt, doc with SDL2`

**Delivers:** Every PR is built and tested on Linux, macOS, and Windows.

**Status:** done (issue closed). Its video can be a recap of the finished work.

**Builds on:** nothing.

**Show on video:**

- [ ] Runs on PRs and main
- [ ] Fails on warnings, formatting, or tests
- [ ] README badge
- [ ] Sample-data check flags real-looking e-mail addresses and user home paths

### Step 3: Documentation site: build pushrod-docs in CI and publish it

**Issue:** [#122](https://github.com/KenSuenobu/rust-pushrod/issues/122) `pushrod: [7.8] Documentation site: build pushrod-docs in CI and publish it`

**Delivers:** Build the Docusaurus site on every PR (broken links fail) and publish it to GitHub Pages, with the API reference linked.

**Builds on:** step 2.

**Show on video:**

- [x] PRs fail when the docs build fails
- [x] `main` deploys to GitHub Pages
- [x] API reference published and linked
- [x] Missing widget pages are reported
- [x] Checked code samples compile in CI

**Status:** done (issue closed). Its video can be a recap of the finished work.

### Step 4: Event vocabulary: modern event names and structure

**Issue:** [#93](https://github.com/KenSuenobu/rust-pushrod/issues/93) `pushrod: [9.1] Event vocabulary: modern event names and structure`

**Delivers:** Define Pushrod's event enum and naming once; rename the PR #10 events.

**Builds on:** nothing.

**Show on video:**

- [x] `pushrod::Event` with the variants above; `EventKind`; `widget()`
- [x] PR #10 behavior and tests ported to the new names
- [x] `Button` uses `PointerPressed/Released/Entered/Exited`
- [x] Rustdoc lists every event with when it is emitted

**Status:** done (issue closed). Its video can be a recap of the finished work.

### Step 5: Backend-neutral paint API (SDL2 backend by default)

**Issue:** [#106](https://github.com/KenSuenobu/rust-pushrod/issues/106) `pushrod: [10.2] Backend-neutral paint API (SDL2 backend by default)`

**Delivers:** Widgets paint through a small Painter trait instead of an SDL2 canvas, so other backends become possible without touching widgets.

**Builds on:** nothing.

**Show on video:**

- [x] All widgets paint through `Painter`; no widget imports `sdl2::render`
- [x] SDL2 backend renders pixel-identical goldens
- [x] A headless test backend records paint calls for unit tests
- [x] Cache policy is backend-selected

**Status:** done (issue closed). Its video can be a recap of the finished work.

### Step 6: Widget behavior flags and visual states

**Issue:** [#19](https://github.com/KenSuenobu/rust-pushrod/issues/19) `pushrod: [1.1] Widget behavior flags and visual states`

**Delivers:** Behavior flags (toggle, default, cancel, exclusive, focusable, ...) and visual states (pressed, checked, disabled, ...) on every widget.

**Builds on:** step 4.

**Mockups:** [1.1-1.png](../mockups/1.1-1.png)

**Show on video:**

- [x] `Behavior` and `VisualState` exist on `WidgetCore` with default trait accessors
- [x] `set_hidden`/`is_hidden` are implemented on `HIDDEN` (no API break)
- [x] Disabled widgets are skipped by input routing and focus
- [x] `paint::state_overlay` draws DISABLED, FOCUSED, and INDETERMINATE after `paint()`, using a cached GPU dither texture
- [x] Tests for flags, states, and disabled routing

**Status:** done (issue closed). Its video can be a recap of the finished work.

### Step 7: Event masks for the run loop and for widgets

**Issue:** [#6](https://github.com/KenSuenobu/rust-pushrod/issues/6) `pushrod: [1.2] Event masks for the run loop and for widgets`

**Delivers:** Filter events for the whole run loop and per widget, so only events in the mask are handled.

**Builds on:** step 4.

**Show on video:**

- [ ] Run-loop mask filters before routing and callbacks; changes apply on the next event
- [ ] Masked SDL event types are disabled in SDL and re-enabled when the mask changes
- [ ] Close requests are always delivered
- [ ] Idle loop blocks on `wait_event_timeout` (near-zero idle CPU)
- [ ] Widgets never receive events outside their mask; a `Frame` receives nothing while a button still clicks

### Step 8: Engine events: every internal action Pushrod performs emits an event

**Issue:** [#109](https://github.com/KenSuenobu/rust-pushrod/issues/109) `pushrod: [9.10] Engine events: every internal action Pushrod performs emits an event`

**Delivers:** A system-wide EngineEvent for each internal action (mode changes, focus, modals, menus, tree changes, forms, drags, timers, window changes), broadcast to widgets and callbacks.

**Builds on:** step 4, step 7.

**Show on video:**

- [ ] `EngineEvent` enum with the initial variants above (those whose features exist are emitted now; the rest are added by their issues)
- [ ] Broadcast after completion to masked widgets and `on_engine_event`
- [ ] Kind filter for widgets and callbacks
- [ ] No re-entrant loops (engine events never trigger internal actions on their own)
- [ ] Guide and PR checklist state the rule

### Step 9: Event-loop style: keep parity with callbacks

**Issue:** [#124](https://github.com/KenSuenobu/rust-pushrod/issues/124) `pushrod: [9.11] Event-loop style: keep parity with callbacks`

**Delivers:** Everything delivered to callbacks is also returned by next_event, and both styles can be combined.

**Builds on:** step 4.

**Show on video:**

- [ ] Every event kind is delivered by both styles in the same order
- [ ] `next_event_with` runs callbacks then returns the event
- [ ] Conformance test compares both styles on the same input

### Step 10: Broadcast events to all interested widgets

**Issue:** [#7](https://github.com/KenSuenobu/rust-pushrod/issues/7) `pushrod: [1.3] Broadcast events to all interested widgets`

**Delivers:** Window-level and application-wide events go to every widget whose mask includes them.

**Builds on:** step 7.

**Show on video:**

- [ ] Window focus and resize events reach widgets with `WINDOW` in their mask
- [ ] Order is deterministic (draw order) and tested

### Step 11: Callback registry for every widget event

**Issue:** [#22](https://github.com/KenSuenobu/rust-pushrod/issues/22) `pushrod: [1.6] Callback registry for every widget event`

**Delivers:** on_click, on_press, on_release, on_hover, on_toggle, on_value_change, on_selection_change, on_text_change, on_editing_finished, on_activate, on_key_press, on_focus_change.

**Builds on:** step 4.

**Show on video:**

- [ ] Each method fires only for its widget and event kind
- [ ] Callbacks run in registration order after the widget updated itself
- [ ] Tests for each kind

### Step 12: Custom application events with payloads

**Issue:** [#78](https://github.com/KenSuenobu/rust-pushrod/issues/78) `pushrod: [1.13] Custom application events with payloads`

**Delivers:** Applications and widgets fire their own typed events; the core ignores them but delivers them to handle_event and callbacks.

**Builds on:** step 4, step 7.

**Show on video:**

- [ ] `ui.post`, `ctx.post`, and `sender().post` deliver the payload intact
- [ ] Only targeted widgets receive it in `handle_event`
- [ ] `on_custom::<T>` fires only for payload type T
- [ ] No core side effects
- [ ] Runaway re-posting is capped
- [ ] Tests for each target and cross-thread posting

### Step 13: Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate)

**Issue:** [#111](https://github.com/KenSuenobu/rust-pushrod/issues/111) `pushrod: [1.18] Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate)`

**Delivers:** Lay out text with a real layout engine and feed its glyph runs into the GPU glyph atlas.

**Builds on:** step 5.

**Show on video:**

- [x] Spike passes the compatibility gate (or Parley is feature-gated off by default with the reason recorded in the issue)
- [x] Glyphs rasterized once into the SDL2 atlas; steady-state drawing is texture copies only
- [x] RTL, CJK, and emoji fallback render correctly; caret/selection geometry drives text fields
- [x] Layouts cached; recomputed only on text/font/width change; provide size hints
- [x] `TextLayout` trait; Parley is the default engine only once the glyph atlas (#3) lands (feature-gated until then)

### Step 14: GPU text: font cache with a glyph atlas texture

**Issue:** [#3](https://github.com/KenSuenobu/rust-pushrod/issues/3) `pushrod: [1.7] GPU text: font cache with a glyph atlas texture`

**Delivers:** Load each font once, rasterize glyphs once into a GPU atlas, and draw text by blitting glyphs.

**Builds on:** step 13.

**Show on video:**

- [x] Each font is loaded at most once per process
- [x] After warm-up, repainting text performs only texture copies
- [x] Text color changes use color modulation
- [x] `FontCache` is owned by `WidgetCache`

### Step 15: Widget gallery example

**Issue:** [#71](https://github.com/KenSuenobu/rust-pushrod/issues/71) `pushrod: [7.3] Widget gallery example`

**Delivers:** One window showing every widget and state.

**Builds on:** nothing.

**Show on video:**

- [x] Shows every merged widget
- [x] README screenshot from it

### Step 16: Event propagation: capture, target, and bubble phases with handled/ignored

**Issue:** [#94](https://github.com/KenSuenobu/rust-pushrod/issues/94) `pushrod: [9.2] Event propagation: capture, target, and bubble phases with handled/ignored`

**Delivers:** Input events travel from the window down to the target widget and back up to its parents, and any widget can mark them handled.

**Builds on:** step 4.

**Show on video:**

- [x] Capture, target, bubble order tested
- [x] `Propagation::Stop` ends delivery
- [x] Return in a text field reaches the dialog's default-button handling

### Step 17: Reusable input controllers: click, drag, scroll, hover, long-press, key

**Issue:** [#96](https://github.com/KenSuenobu/rust-pushrod/issues/96) `pushrod: [9.4] Reusable input controllers: click, drag, scroll, hover, long-press, key`

**Delivers:** Composable input handlers that widgets attach instead of re-implementing press/drag/release logic.

**Builds on:** step 4, step 16.

**Show on video:**

- [x] Controllers for click, drag, scroll, hover, long-press, key
- [x] Button ported with identical behavior (PR #10 tests pass)
- [ ] Slider and scroll bar use DragController (the widgets do not exist yet; `DragController` is ready)

### Step 18: Keyboard focus, Tab order, and Return/Escape

**Issue:** [#20](https://github.com/KenSuenobu/rust-pushrod/issues/20) `pushrod: [1.4] Keyboard focus, Tab order, and Return/Escape`

**Delivers:** Focusable widgets take keyboard focus; Tab moves it; Return and Escape trigger the default and cancel buttons.

**Builds on:** step 6, step 4, step 16.

**Show on video:**

- [x] Focus moves by click, Tab, Shift-Tab, and arrows within groups
- [x] Return/Escape activate default/cancel
- [x] `FocusGained`/`FocusLost` delivered and tested
- [x] `Ui::set_focus`/`Ui::focused`
- [x] Emits the corresponding `EngineEvent` (9.10)

### Step 19: Per-state appearance: colors, border, and font for each visual state

**Issue:** [#104](https://github.com/KenSuenobu/rust-pushrod/issues/104) `pushrod: [1.17] Per-state appearance: colors, border, and font for each visual state`

**Delivers:** Every widget carries appearance attributes for normal, pressed, hovered, focused, disabled, and drag-over, so the look changes automatically as the state changes.

**Builds on:** step 6, step 4.

**Mockups:** [1.17-1.png](../mockups/1.17-1.png), [1.17-2.png](../mockups/1.17-2.png)

**Show on video:**

- [x] `StateStyle` and `Appearance` on every widget with fallback to normal and built-in defaults
- [x] Hover, press/release, focus, disabled, checked, and drag-over switch the effective style automatically (the drag-over flag is set by drag and drop, which is not built yet; `set_state` sets it by hand)
- [x] Default look unchanged (golden images identical; no golden images exist yet, so the existing paint tests guard it)
- [x] Repaint only when the effective style changes
- [ ] Stored in form files (deferred to 6.2 (#61), property introspection)

### Step 20: Text truncation: shorten text that doesn't fit with an ellipsis

**Issue:** [#289](https://github.com/KenSuenobu/rust-pushrod/issues/289) `pushrod: [1.26] Text truncation: shorten text that doesn't fit with an ellipsis`

**Delivers:** Text that is wider than its space is cut cleanly and ends in an ellipsis, at the end, start, or middle.

**Builds on:** step 14, step 13.

**Mockups:** [1.26-1.png](../mockups/1.26-1.png)

**Show on video:**

- [x] End, Start, and Middle modes cut on grapheme boundaries and never overflow the widget
- [x] Text that fits is drawn unchanged
- [x] `is_truncated()` reports shortening
- [x] Text and Button widgets default to End; paint tests cover all modes

### Step 21: Wrapped text: multi-line labels that reflow

**Issue:** [#290](https://github.com/KenSuenobu/rust-pushrod/issues/290) `pushrod: [1.27] Wrapped text: multi-line labels that reflow`

**Delivers:** Labels wrap their text onto several lines at word boundaries and reflow when their width changes.

**Builds on:** step 20, step 14, step 13.

**Mockups:** [1.27-1.png](../mockups/1.27-1.png)

**Show on video:**

- [x] Text wraps at word boundaries and reflows when the width changes
- [x] `max_lines` truncates the last line with an ellipsis
- [x] `height_for_width` is reported and used by layouts once 5.5 lands
- [x] Explicit line breaks and per-line alignment

### Step 22: Timers and idle callbacks

**Issue:** [#21](https://github.com/KenSuenobu/rust-pushrod/issues/21) `pushrod: [1.5] Timers and idle callbacks`

**Delivers:** Repeating/one-shot timers, per-widget ticks for animation, and idle callbacks.

**Builds on:** step 7.

**Show on video:**

- [x] One-shot and repeating timers fire within one frame of their interval
- [x] Timers can be cancelled from callbacks
- [x] `Tick` only flows while a widget requests animation
- [x] Idle callbacks run only when no events are pending
- [x] Emits the corresponding `EngineEvent` (9.10)

### Step 23: Backend crates: keep SDL out of the core and the widgets

**Issue:** [#134](https://github.com/KenSuenobu/rust-pushrod/issues/134) `pushrod: [10.6] Backend crates: keep SDL out of the core and the widgets`

**Delivers:** Move everything SDL-specific into a `pushrod-sdl2` backend crate, so `pushrod` and `pushrod-widgets` have no SDL dependency and a future SDL3 backend is a drop-in swap.

**Builds on:** step 5, step 4, step 1.

**Show on video:**

- [x] `cargo tree -p pushrod` and `cargo tree -p pushrod-widgets` show no `sdl2`
- [x] No SDL type in any public signature of the core or the widgets
- [x] `pushrod-sdl2` reproduces today's rendering (golden images unchanged)
- [x] Tests run on the headless backend without a display

### Step 24: Errors: return Result instead of panicking

**Issue:** [#138](https://github.com/KenSuenobu/rust-pushrod/issues/138) `pushrod: [1.25] Errors: return Result instead of panicking`

**Delivers:** Library code reports failures (fonts, images, windows, unknown widget IDs) as `Result` values instead of panicking.

**Builds on:** step 8.

**Show on video:**

- [x] No `unwrap`/`expect` in library code (lints enforced)
- [x] Missing font or image returns an error, not a panic
- [x] Error event delivered for failures during the run loop

### Step 25: Fonts: shared font handles and a built-in default font

**Issue:** [#137](https://github.com/KenSuenobu/rust-pushrod/issues/137) `pushrod: [1.24] Fonts: shared font handles and a built-in default font`

**Delivers:** Replace per-widget font file paths with shared `Font` handles, and ship a default font so applications work without any font files.

**Builds on:** step 14.

**Show on video:**

- [x] Quick start runs from any directory with no font files
- [x] Widgets accept a `Font` handle; no file paths in widget constructors
- [x] Embedded font's license included and noted in the docs

### Step 26: Public API polish before publishing: builders, prelude, and stability

**Issue:** [#136](https://github.com/KenSuenobu/rust-pushrod/issues/136) `pushrod: [1.23] Public API polish before publishing: builders, prelude, and stability`

**Delivers:** Make the public API pleasant and stable before crates.io: builders with defaults, preludes, non-exhaustive enums, and consistent names.

**Builds on:** step 4, step 1, step 24, step 25.

**Show on video:**

- [x] No public constructor needs more than three required arguments
- [x] Public enums are `#[non_exhaustive]`
- [x] Quick start uses the preludes
- [x] Naming decision recorded in the roadmap's Naming section

### Step 27: Custom paint widget (closure-drawn)

**Issue:** [#36](https://github.com/KenSuenobu/rust-pushrod/issues/36) `pushrod: [2.10] Custom paint widget (closure-drawn)`

**Delivers:** One-off custom drawing without writing a widget struct.

**Builds on:** nothing.

**Mockups:** [2.10-1.png](../mockups/2.10-1.png)

**Show on video:**

- [x] Closure paints into the texture
- [x] Optional event closure receives events
- [x] Example draws a chart

### Step 28: Boxed label widget

**Issue:** [#27](https://github.com/KenSuenobu/rust-pushrod/issues/27) `pushrod: [2.1] Boxed label widget`

**Delivers:** Text with background and border.

**Builds on:** nothing.

**Mockups:** [2.1-1.png](../mockups/2.1-1.png)

**Show on video:**

- [x] Renders background, centered text, border
- [x] Display only (empty event mask)

### Step 29: Separator line

**Issue:** [#83](https://github.com/KenSuenobu/rust-pushrod/issues/83) `pushrod: [2.14] Separator line`

**Delivers:** Horizontal or vertical divider line.

**Builds on:** nothing.

**Mockups:** [2.14-1.png](../mockups/2.14-1.png)

**Show on video:**

- [x] Horizontal and vertical render correctly

### Step 30: Group box (titled frame)

**Issue:** [#41](https://github.com/KenSuenobu/rust-pushrod/issues/41) `pushrod: [3.3] Group box (titled frame)`

**Delivers:** A frame with a title in its top border, grouping related controls.

**Builds on:** nothing.

**Mockups:** [3.3-1.png](../mockups/3.3-1.png)

**Show on video:**

- [x] Title interrupts the border
- [x] Works as the parent of a radio group

### Step 31: Image widget

**Issue:** [#33](https://github.com/KenSuenobu/rust-pushrod/issues/33) `pushrod: [2.7] Image widget`

**Delivers:** Display a PNG/BMP image centered, stretched, scaled to fit, or tiled.

**Builds on:** nothing.

**Mockups:** [2.7-1.png](../mockups/2.7-1.png)

**Show on video:**

- [x] Loads PNG and BMP
- [x] Fit modes render as documented
- [x] Missing files don't panic

### Step 32: Glyph button (small single-character button)

**Issue:** [#28](https://github.com/KenSuenobu/rust-pushrod/issues/28) `pushrod: [2.2] Glyph button (small single-character button)`

**Delivers:** A small box with an arrow or symbol, used for scroll arrows, close boxes, and spin buttons.

**Builds on:** step 6, step 22.

**Mockups:** [2.2-1.png](../mockups/2.2-1.png)

**Show on video:**

- [x] Centered glyph
- [x] Pressed state inverts
- [x] Activate-on-press with auto-repeat

### Step 33: Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog

**Issue:** [#29](https://github.com/KenSuenobu/rust-pushrod/issues/29) `pushrod: [2.3] Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog`

**Delivers:** A push button that runs an action when clicked; it can also be a dialog's default or cancel button, a toggle, or a button that closes a dialog.

**Builds on:** step 6, step 11.

**Mockups:** [2.3-1.png](../mockups/2.3-1.png), [2.3-2.png](../mockups/2.3-2.png), [2.3-3.png](../mockups/2.3-3.png)

**Show on video:**

- [x] Each flag combination behaves as described and is tested
- [x] Default button is recognizable at a glance
- [x] No regression in PR #10 click tests

### Step 34: Check box with indeterminate state

**Issue:** [#30](https://github.com/KenSuenobu/rust-pushrod/issues/30) `pushrod: [2.4] Check box with indeterminate state`

**Delivers:** Box with a check mark and label; toggles checked; optional mixed state.

**Builds on:** step 6, step 11.

**Mockups:** [2.4-1.png](../mockups/2.4-1.png)

**Show on video:**

- [x] Click and Space toggle
- [x] Mnemonic toggle (1.12 (#76))
- [x] Indeterminate renders and resolves on click
- [x] Label click toggles

### Step 35: Radio buttons and radio groups

**Issue:** [#31](https://github.com/KenSuenobu/rust-pushrod/issues/31) `pushrod: [2.5] Radio buttons and radio groups`

**Delivers:** One-of-many selection among sibling widgets.

**Builds on:** step 6, step 11.

**Mockups:** [2.5-1.png](../mockups/2.5-1.png)

**Show on video:**

- [x] Exactly one exclusive sibling is checked after any change
- [x] Works for any widget with `EXCLUSIVE`
- [x] Arrow keys move within the group

### Step 36: Progress bar

**Issue:** [#48](https://github.com/KenSuenobu/rust-pushrod/issues/48) `pushrod: [4.1] Progress bar`

**Delivers:** A bar showing how far along a task is; with no value it shows a busy animation (like HTML's progress element).

**Builds on:** step 22.

**Mockups:** [4.1-1.png](../mockups/4.1-1.png)

**Show on video:**

- [x] Determinate fill proportional to value / max
- [x] `None` value shows the indeterminate animation without callbacks
- [x] Static in outline drawing mode

### Step 37: Slider

**Issue:** [#40](https://github.com/KenSuenobu/rust-pushrod/issues/40) `pushrod: [3.2] Slider`

**Delivers:** Horizontal/vertical slider with range, optional ticks, and value label.

**Builds on:** step 11.

**Mockups:** [3.2-1.png](../mockups/3.2-1.png)

**Show on video:**

- [x] Drag/click set value within range
- [x] Ticks and snapping
- [x] Keyboard adjusts

### Step 38: Text field: single-line entry with input masks, validation, and numeric mode

**Issue:** [#32](https://github.com/KenSuenobu/rust-pushrod/issues/32) `pushrod: [2.6] Text field: single-line entry with input masks, validation, and numeric mode`

**Delivers:** Single-line text entry with caret, selection, clipboard, input mask, validator, and numeric mode.

**Builds on:** step 18, step 22, step 11.

**Mockups:** [2.6-1.png](../mockups/2.6-1.png), [2.6-2.png](../mockups/2.6-2.png), [2.6-3.png](../mockups/2.6-3.png)

**Show on video:**

- [x] Typing, deleting, caret movement, selection, copy/paste
- [x] Masks and validators reject invalid input
- [x] Numeric mode with range
- [x] `EditingFinished` on Return and focus loss
- [x] Leading/trailing accessories inside the edit area; text never overlaps them
- [x] `Clear`, `Search`, `RevealPassword`, and custom accessories; `TextField::search()` preset

### Step 39: Clip children to their parent's bounds

**Issue:** [#56](https://github.com/KenSuenobu/rust-pushrod/issues/56) `pushrod: [5.1] Clip children to their parent's bounds`

**Delivers:** Children never draw or receive input outside their parent.

**Builds on:** nothing.

**Show on video:**

- [x] Partly outside children are cropped
- [x] Hit testing ignores cropped parts
- [x] Golden test

### Step 40: Composite widgets: build widgets from parts that applications can retrieve and modify

**Issue:** [#57](https://github.com/KenSuenobu/rust-pushrod/issues/57) `pushrod: [5.2] Composite widgets: build widgets from parts that applications can retrieve and modify`

**Delivers:** A Composite trait whose parts (labels, buttons, icons, rows) are real widgets that applications can fetch, restyle, add, and remove.

**Builds on:** step 16, step 11.

**Mockups:** [5.2-1.png](../mockups/5.2-1.png)

**Show on video:**

- [x] Composites create parts as ordinary widgets with IDs
- [x] `parts()`, `part(name)`, and typed part accessors exist on the `Composite` trait, with an example composite
- [x] Changing a part's font, color, or text through `ui.get_mut` repaints it
- [x] List-structured composites support add/insert/remove of parts with automatic re-layout
- [x] Composite translates part events; callbacks on part IDs also work
- [ ] Deferred: the scroll bar is built on it in step 44 and the alert in step 52, so typed accessors on every built-in composite are completed there
- [ ] Deferred: form round trip of part overrides and added/removed parts is completed in step 65 (form writer), once forms exist

### Step 41: Layout manager foundation: Layout trait, size hints, measure and arrange

**Issue:** [#116](https://github.com/KenSuenobu/rust-pushrod/issues/116) `pushrod: [5.5] Layout manager foundation: Layout trait, size hints, measure and arrange`

**Delivers:** A small Layout trait any container can use; widgets report minimum, preferred, and maximum sizes; containers measure then arrange their children.

**Builds on:** step 8, step 13.

**Show on video:**

- [x] `SizeHint`, `LayoutParams`, and the `Layout` trait
- [x] Containers with a layout are measured and arranged once per frame when dirty
- [x] Layout invalidation stops at containers whose size doesn't change
- [x] Moving without resizing doesn't repaint
- [x] Absolute positioning unchanged when no layout is set
- [x] An application-defined layout works

### Step 42: Row and column layouts

**Issue:** [#117](https://github.com/KenSuenobu/rust-pushrod/issues/117) `pushrod: [5.6] Row and column layouts`

**Delivers:** Arrange children in a horizontal row or vertical column with spacing, margins, alignment, and stretch.

**Builds on:** step 41.

**Mockups:** [5.6-1.png](../mockups/5.6-1.png)

**Show on video:**

- [x] Row and column with spacing, margins, alignment, stretch
- [x] Spacer for right/bottom alignment
- [x] Min/max respected while resizing

### Step 43: Form layout: aligned label and field rows

**Issue:** [#118](https://github.com/KenSuenobu/rust-pushrod/issues/118) `pushrod: [5.7] Form layout: aligned label and field rows`

**Delivers:** Two-column 'Label: field' rows with labels aligned and fields stretching to the available width.

**Builds on:** step 41.

**Mockups:** [5.7-1.png](../mockups/5.7-1.png)

**Show on video:**

- [x] Labels align to the widest label
- [x] Fields stretch with the window
- [x] Narrow mode puts labels above fields
- [x] Label click focuses its field

### Step 44: Scroll bar

**Issue:** [#39](https://github.com/KenSuenobu/rust-pushrod/issues/39) `pushrod: [3.1] Scroll bar`

**Delivers:** Vertical/horizontal scroll bar with arrows and a proportional thumb.

**Builds on:** step 22, step 40, step 32, step 11.

**Mockups:** [3.1-1.png](../mockups/3.1-1.png), [3.1-2.png](../mockups/3.1-2.png)

**Show on video:**

- [x] Drag, arrows with repeat, track paging
- [x] Thumb size reflects proportion
- [x] Built on the step 40 `Composite` trait: `parts()`, `part(name)`, and typed accessors for the arrows and thumb
- [x] Parts are retrievable and modifiable as described

### Step 45: Container: a scrollable viewport onto fixed-size content

**Issue:** [#58](https://github.com/KenSuenobu/rust-pushrod/issues/58) `pushrod: [5.3] Container: a scrollable viewport onto fixed-size content`

**Delivers:** A widget whose children live on a content area with its own size and 0,0 origin; the container's frame is a viewport panned by scroll bars.

**Builds on:** step 40, step 39, step 44.

**Mockups:** [5.3-1.png](../mockups/5.3-1.png), [5.3-2.png](../mockups/5.3-2.png)

**Show on video:**

- [x] Children positioned relative to the content's 0,0; content size independent of the container size
- [x] Resizing the container changes only the visible area; moving it doesn't shift content
- [x] Scroll bars appear when needed (or always/never); wheel and keyboard pan; offset clamped to content bounds
- [x] `scroll_to`, `scroll_by`, `ensure_visible`, `viewport()`; focused widgets scrolled into view
- [x] Children clipped to and hit-tested through the viewport; panning doesn't repaint unchanged children
- [ ] Content size modes Fixed, FitChildren, FollowWidth; works with a layout manager and with a loaded form (modes and layout manager done in #58; a loaded form waits for the form loader, 6.4 (#63))
- [x] `ViewportChanged` emitted on pan and resize
- [x] Content larger than the GPU's maximum texture size works
- [x] Only visible children are drawn

### Step 46: Golden-image rendering tests

**Issue:** [#70](https://github.com/KenSuenobu/rust-pushrod/issues/70) `pushrod: [7.2] Golden-image rendering tests`

**Delivers:** Render each widget and state and compare with reference PNGs.

**Builds on:** step 2.

**Show on video:**

- [x] Goldens for every widget and state
- [x] Runs in CI
- [x] Diffs uploaded on failure

### Step 47: Performance benchmarks and budgets

**Issue:** [#115](https://github.com/KenSuenobu/rust-pushrod/issues/115) `pushrod: [7.7] Performance benchmarks and budgets`

**Delivers:** Measure frame time, input latency, memory per widget, and startup; fail CI on regressions.

**Builds on:** step 2.

**Show on video:**

- [x] Benchmarks run in CI with a stored baseline
- [x] Regressions beyond tolerance fail or warn
- [x] README shows current numbers

### Step 48: High-DPI rendering and window resize

**Issue:** [#25](https://github.com/KenSuenobu/rust-pushrod/issues/25) `pushrod: [1.10] High-DPI rendering and window resize`

**Delivers:** The root widget follows the window size; crisp rendering on high-DPI displays.

**Builds on:** step 5, step 41.

**Show on video:**

- [x] Sharp text and lines at 1x, 1.5x, and 2x
- [x] Moving a window between displays re-renders at the new scale
- [x] Resizing re-runs layouts and respects minimum size

### Step 49: Easy installation: bundled SDL, static linking, and platform guides

**Issue:** [#139](https://github.com/KenSuenobu/rust-pushrod/issues/139) `pushrod: [7.9] Easy installation: bundled SDL, static linking, and platform guides`

**Delivers:** Make installing Pushrod painless on Linux, macOS, and Windows, including building SDL from source.

**Builds on:** step 2.

**Show on video:**

- [x] CI builds with `bundled` on macOS and Windows
- [x] Installation pages for Linux, macOS, and Windows tested from a clean machine
- [ ] With 10.6 complete, `bundled` needs no system libraries

### Step 50: Edit the widget tree at run time: remove, reparent, reorder

**Issue:** [#23](https://github.com/KenSuenobu/rust-pushrod/issues/23) `pushrod: [1.8] Edit the widget tree at run time: remove, reparent, reorder`

**Delivers:** Remove widgets and change parent or stacking order without breaking IDs.

**Builds on:** step 4.

**Show on video:**

- [x] Remaining IDs never change
- [x] Removed textures are destroyed
- [x] Focus/hover/capture cleared safely
- [x] Tests for remove, reparent, reorder
- [x] Emits the corresponding `EngineEvent` (9.10)

### Step 51: Modal dialogs: run a form until a dismissing control is chosen

**Issue:** [#66](https://github.com/KenSuenobu/rust-pushrod/issues/66) `pushrod: [6.7] Modal dialogs: run a form until a dismissing control is chosen`

**Delivers:** Open a form modally; the result is the ID of the control that dismissed it.

**Builds on:** step 18, step 50, step 33.

**Show on video:**

- [x] Input blocked outside the top modal
- [x] Dismissing control reported
- [x] Nested modals
- [x] Emits the corresponding `EngineEvent` (9.10)

### Step 52: Alert dialog

**Issue:** [#35](https://github.com/KenSuenobu/rust-pushrod/issues/35) `pushrod: [2.9] Alert dialog`

**Delivers:** One-call modal alert with icon, message, and up to three buttons.

**Builds on:** step 40, step 51, step 33.

**Mockups:** [2.9-1.png](../mockups/2.9-1.png), [2.9-3.png](../mockups/2.9-3.png)

**Show on video:**

- [x] Modal: nothing else receives input while open
- [x] Return/Escape behave as described
- [x] Completion closure gets the index
- [x] Built on the step 40 `Composite` trait: `AlertParts`, plus `add_button` for extra buttons
- [x] Parts are retrievable and modifiable as described

### Step 53: Reference application: a real app built only with Pushrod

**Issue:** [#140](https://github.com/KenSuenobu/rust-pushrod/issues/140) `pushrod: [7.10] Reference application: a real app built only with Pushrod`

**Delivers:** A small but complete application, maintained in the repository, that exercises the MVP together and surfaces API problems early.

**Builds on:** step 38, step 45, step 52, step 42, step 48.

**Show on video:**

- [x] Runs on Linux, macOS, and Windows
- [x] Fully usable with the keyboard alone
- [ ] v0.2 version loads its window from a form file
- [x] Golden images in CI

### Step 54: Guide: writing widgets and composites

**Issue:** [#72](https://github.com/KenSuenobu/rust-pushrod/issues/72) `pushrod: [7.4] Guide: writing widgets and composites`

**Delivers:** Step-by-step docs for extending Pushrod.

**Builds on:** step 40, step 17.

**Show on video:**

- [x] Compiling examples for each section
- [x] Linked from README and crate docs

### Step 55: Changelog, Cargo metadata, and crates.io release

**Issue:** [#73](https://github.com/KenSuenobu/rust-pushrod/issues/73) `pushrod: [7.5] Changelog, Cargo metadata, and crates.io release`

**Delivers:** Publish the modernized library (answers #1 and #8).

**Builds on:** nothing.

**Show on video:**

- [x] Metadata correct
- [x] Changelog complete
- [x] docs.rs builds

### Step 56: Checkpoint: Pushrod v0.1 released

**Video:** Publish `pushrod`, `pushrod-sdl2`, and `pushrod-widgets` v0.1 to crates.io; walk through the reference application and the documentation site.

## Part 2: Pushrod v0.2, forms and resources

Forms, form files, and resources by ID (the runtime foundation for Chassis), plus input methods, mnemonics, accessibility, and specs. Completes the Pushrod MVP.

### Step 57: Module boundaries and written specs with conformance tests

**Issue:** [#114](https://github.com/KenSuenobu/rust-pushrod/issues/114) `pushrod: [7.6] Module boundaries and written specs with conformance tests`

**Delivers:** Specify each module's contract (widget, events, paint, form format) in docs/specs and test against it.

**Builds on:** step 4, step 2.

**Show on video:**

- [x] Specs for widget, events, paint, and forms
- [x] Engine and design layer separated in module layout
- [x] Conformance tests for each stated guarantee run in CI

### Step 58: Input method (IME) support: composition text and candidate window

**Issue:** [#112](https://github.com/KenSuenobu/rust-pushrod/issues/112) `pushrod: [1.19] Input method (IME) support: composition text and candidate window`

**Delivers:** Show in-progress composition text in fields and position the platform candidate window at the caret.

**Builds on:** step 18, step 13.

**Mockups:** [1.19-1.png](../mockups/1.19-1.png)

**Show on video:**

- [ ] Japanese and Chinese input methods compose and commit correctly in a text field
- [ ] Candidate window appears at the caret and follows it
- [x] Composition never fires `TextChanged` until committed

### Step 59: Keyboard mnemonics: underlined shortcut letters

**Issue:** [#76](https://github.com/KenSuenobu/rust-pushrod/issues/76) `pushrod: [1.12] Keyboard mnemonics: underlined shortcut letters`

**Delivers:** Alt+letter (or the letter alone in dialogs) activates a control, shown by an underlined character.

**Builds on:** step 18.

**Mockups:** [1.12-1.png](../mockups/1.12-1.png)

**Show on video:**

- [x] Markers are underlined, not drawn
- [x] Alt+letter activates buttons and toggles check boxes; labels focus the next field
- [x] Scoped to the topmost modal dialog
- [x] Duplicate detection in debug builds

### Step 60: Widget registry and factory

**Issue:** [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) `pushrod: [6.1] Widget registry and factory`

**Delivers:** Create widgets by type name, the prerequisite for loading forms.

**Builds on:** nothing.

**Show on video:**

- [x] All built-ins registered
- [x] Custom widgets registrable
- [x] Unknown names are errors, not panics

### Step 61: Property introspection: list, get, and set widget properties by name

**Issue:** [#61](https://github.com/KenSuenobu/rust-pushrod/issues/61) `pushrod: [6.2] Property introspection: list, get, and set widget properties by name`

**Delivers:** Each widget describes its properties for saving, loading, bindings, and the Chassis inspector.

**Builds on:** step 6, step 60.

**Show on video:**

- [x] Every built-in lists and sets all properties
- [x] Round-trip test
- [x] `PropertyChanged` emitted on change

### Step 62: Accessibility: expose widgets to screen readers

**Issue:** [#80](https://github.com/KenSuenobu/rust-pushrod/issues/80) `pushrod: [1.14] Accessibility: expose widgets to screen readers`

**Delivers:** Publish roles, names, states, and actions of widgets to the platform accessibility APIs.

**Builds on:** step 6, step 61, step 18.

**Show on video:**

- [ ] A screen reader announces focused buttons, check boxes, and text fields with name and state
- [x] Accessibility actions trigger the same callbacks as user input
- [x] Updates are incremental (changed nodes only) and the tree is only built when assistive technology is active

### Step 63: Form file format (binary, versioned)

**Issue:** [#62](https://github.com/KenSuenobu/rust-pushrod/issues/62) `pushrod: [6.3] Form file format (binary, versioned)`

**Delivers:** The binary file that stores forms: object table by ID, string and image pools, symbols.

**Builds on:** step 61, step 60.

**Show on video:**

- [x] Spec merged
- [x] Reader/writer with tests on hand-built bytes
- [x] Unknown property tags skipped
- [x] Versioned

### Step 64: Form loader: build a form from a file with stable IDs

**Issue:** [#63](https://github.com/KenSuenobu/rust-pushrod/issues/63) `pushrod: [6.4] Form loader: build a form from a file with stable IDs`

**Delivers:** Load a form and attach callbacks by ID or name.

**Builds on:** step 63.

**Show on video:**

- [ ] Loaded form renders identically to the code-built version (golden)
- [ ] IDs resolve via generated constants
- [ ] Errors name object and property
- [ ] Emits the corresponding `EngineEvent` (9.10)

### Step 65: Form writer: save a widget subtree to a file

**Issue:** [#64](https://github.com/KenSuenobu/rust-pushrod/issues/64) `pushrod: [6.5] Form writer: save a widget subtree to a file`

**Delivers:** Serialize any subtree into the form format.

**Builds on:** step 63.

**Show on video:**

- [x] Round trip preserves properties and pixels
- [ ] Composite part overrides and added/removed parts round trip (completes step 40)

### Step 66: Generate ID constants from a form file

**Issue:** [#65](https://github.com/KenSuenobu/rust-pushrod/issues/65) `pushrod: [6.6] Generate ID constants from a form file`

**Delivers:** build.rs helper and CLI that emit Rust constants for named objects.

**Builds on:** step 64, step 63.

**Show on video:**

- [x] build.rs integration used by the form example
- [x] Deterministic, rustfmt-clean output

### Step 67: Resource kinds: strings, images, icons, files, menus, and alerts

**Issue:** [#154](https://github.com/KenSuenobu/rust-pushrod/issues/154) `pushrod: [6.11] Resource kinds: strings, images, icons, files, menus, and alerts`

**Delivers:** Extend the resource file format beyond forms: string tables, images, icons, arbitrary files, menus, and alerts, each with a stable ID.

**Builds on:** step 63.

**Show on video:**

- [x] Round trip (write, read) for every kind
- [x] IDs stay stable when resources are added, removed, or reordered
- [x] Older readers skip unknown kinds
- [x] `docs/FORM_FORMAT.md` documents every table

### Step 68: Typed resource IDs: generated constants per resource kind

**Issue:** [#155](https://github.com/KenSuenobu/rust-pushrod/issues/155) `pushrod: [6.12] Typed resource IDs: generated constants per resource kind`

**Delivers:** Generate typed ID constants for every resource kind and for the widgets inside each form, so code refers to resources by name.

**Builds on:** step 67, step 66.

**Show on video:**

- [x] Constants generated for every kind and every named widget
- [x] Passing an ID of the wrong kind is a compile error
- [x] Generated output identical across runs

### Step 69: Resource manager: load resource sets and get resources by ID

**Issue:** [#153](https://github.com/KenSuenobu/rust-pushrod/issues/153) `pushrod: [6.10] Resource manager: load resource sets and get resources by ID`

**Delivers:** Load a resource file (from disk or embedded in the executable) and get its forms, strings, images, icons, files, menus, and alerts by ID.

**Builds on:** step 24, step 67, step 64, step 63.

**Show on video:**

- [x] Load from a file and from embedded bytes; same results
- [x] Every kind retrievable by typed ID; wrong-kind IDs fail to compile
- [x] Stacked sets resolve in order; an application set overrides a library set
- [x] Images upload once and are shared by every widget that uses them
- [x] Malformed files return an error, never panic

### Step 70: Checkpoint: Pushrod v0.2 released: the Pushrod MVP is complete

**Video:** Publish v0.2; show a form designed in a resource file loading by ID with images, icons, and strings.

## Part 3: Pushrod Showcase, the interactive demo of every widget

One application that shows every widget and core feature live, with a property panel, an event log, and source code. From here on, every step that adds a widget also adds its Showcase page, so each video can end with the new widget running in the Showcase.

### Step 71: Showcase application shell

**Issue:** [#295](https://github.com/KenSuenobu/rust-pushrod/issues/295) `pushrod: [12.1] Showcase application shell`

**Delivers:** The showcase window: a searchable list of pages on the left and the selected page on the right.

**Builds on:** step 42, step 38, step 15, step 45.

**Mockups:** [12.1-1.png](../mockups/12.1-1.png), [12.1-2.png](../mockups/12.1-2.png)

**Show on video:**

- [x] `cargo run -p pushrod-showcase` opens the shell with grouped pages
- [x] Search filters the page list
- [x] Adding a page needs only an implementation of `Page` and one registration line
- [ ] Gallery example content available as pages

### Step 72: Showcase pages for every standard widget, with a completeness test

**Issue:** [#296](https://github.com/KenSuenobu/rust-pushrod/issues/296) `pushrod: [12.2] Showcase pages for every standard widget, with a completeness test`

**Delivers:** One page per standard widget showing its states and variations, and a test that fails when a widget has no page.

**Builds on:** step 60, step 71.

**Mockups:** [12.2-1.png](../mockups/12.2-1.png)

**Show on video:**

- [x] Every registered standard widget has a page
- [x] The completeness test fails when a registered type has no page
- [x] CONTRIBUTING.md states the rule

### Step 73: Showcase property panel: change any property live

**Issue:** [#297](https://github.com/KenSuenobu/rust-pushrod/issues/297) `pushrod: [12.3] Showcase property panel: change any property live`

**Delivers:** A panel listing the selected demo widget's properties; editing one updates the widget immediately.

**Builds on:** step 61, step 72.

**Mockups:** [12.3-1.png](../mockups/12.3-1.png)

**Show on video:**

- [x] Selecting a demo widget lists its properties
- [x] Edits apply immediately; Reset restores
- [x] Works for any registered widget without per-widget code

### Step 74: Showcase event log

**Issue:** [#298](https://github.com/KenSuenobu/rust-pushrod/issues/298) `pushrod: [12.4] Showcase event log`

**Delivers:** A panel that lists every event the demo widgets emit, as it happens.

**Builds on:** step 8, step 71.

**Mockups:** [12.4-1.png](../mockups/12.4-1.png)

**Show on video:**

- [x] Widget events appear as they happen with ID and payload
- [x] Engine events can be switched on
- [x] Filter, clear, and pause

### Step 75: Showcase source view: the code for each page

**Issue:** [#299](https://github.com/KenSuenobu/rust-pushrod/issues/299) `pushrod: [12.5] Showcase source view: the code for each page`

**Delivers:** Each page shows the code that builds it, checked by the compiler, with a Copy button.

**Builds on:** step 21, step 72.

**Mockups:** [12.5-1.png](../mockups/12.5-1.png)

**Show on video:**

- [x] Every page shows its real source
- [x] Copy places it on the clipboard
- [x] Documentation pages include the same snippets

### Step 76: Showcase pages for core features: text, layouts, focus, dialogs, forms, and resources

**Issue:** [#300](https://github.com/KenSuenobu/rust-pushrod/issues/300) `pushrod: [12.6] Showcase pages for core features: text, layouts, focus, dialogs, forms, and resources`

**Delivers:** Pages that demonstrate what isn't a widget: text, layouts, focus and keys, modal dialogs, forms loaded from files, and resources by ID.

**Builds on:** step 43, step 69, step 51, step 71.

**Mockups:** [12.6-1.png](../mockups/12.6-1.png)

**Show on video:**

- [x] A page for each MVP core feature listed
- [x] Layout pages reflow when resized
- [x] The forms page loads a real resource file

### Step 77: Showcase in CI: scripted tour, golden screenshots, and documentation images

**Issue:** [#301](https://github.com/KenSuenobu/rust-pushrod/issues/301) `pushrod: [12.7] Showcase in CI: scripted tour, golden screenshots, and documentation images`

**Delivers:** CI opens every page, compares it with its golden image, and publishes the screenshots the documentation uses.

**Builds on:** step 46, step 72.

**Show on video:**

- [x] The tour visits every page and compares golden images in CI
- [x] Documentation screenshots are generated, not hand-made
- [x] Differences are uploaded as artifacts

### Step 78: Checkpoint: Pushrod Showcase released

**Video:** Tour the Showcase: search for a widget, change its properties, watch the event log, read the source, and run the CI tour.

## Part 4: Chassis M1: core without UI

Project model, resource access, code generation, and a command-line generator, all testable without a window. Can start as soon as Pushrod's resource manager (6.10 to 6.12) lands. Pushrod work and extra widgets this phase needs come first.

### Step 79: Event metadata in the widget registry

**Issue:** [#156](https://github.com/KenSuenobu/rust-pushrod/issues/156) `pushrod: [6.13] Event metadata in the widget registry`

**Delivers:** Each registered widget type declares the events it emits, its default event, and each event's payload, so tools like Chassis can list them.

**Builds on:** step 4, step 60.

**Show on video:**

- [x] Every standard widget declares its events and default event
- [x] Declared events match emitted events (test)
- [x] Third-party widget libraries can declare theirs

### Step 80: Project model

**Issue:** [#164](https://github.com/KenSuenobu/rust-pushrod/issues/164) `chassis: [2.1] Project model`

**Delivers:** A project is a Cargo crate, its resource file, its handler files, and its generated files.

**Builds on:** step 69, step 67, step 68.

**Show on video:**

- [x] Loads a project directory and reports its forms, resources, and handlers
- [x] Ownership rules documented and enforced (Chassis writes only generated files and stubs)
- [x] Unit tests cover the model without a window

### Step 81: Code generation rules

**Issue:** [#165](https://github.com/KenSuenobu/rust-pushrod/issues/165) `chassis: [6.1] Code generation rules`

**Delivers:** What Chassis writes, when, and what it never touches.

**Builds on:** step 80.

**Show on video:**

- [x] Tests prove handler bodies survive every designer operation
- [x] Rules documented

### Step 82: Event wiring generation

**Issue:** [#166](https://github.com/KenSuenobu/rust-pushrod/issues/166) `chassis: [5.7] Event wiring generation`

**Delivers:** Generated code registers each handler with the engine by widget ID.

**Builds on:** step 80, step 68, step 79.

**Show on video:**

- [x] A project with handlers builds and every handler fires
- [x] Deterministic output (same input, same output)

### Step 83: Command-line generator

**Issue:** [#167](https://github.com/KenSuenobu/rust-pushrod/issues/167) `chassis: [6.5] Command-line generator`

**Delivers:** `chassis generate` regenerates IDs and wiring without opening the UI.

**Builds on:** step 80, step 82, step 81.

**Show on video:**

- [x] Output identical to what the UI generates
- [x] `chassis check` exits non-zero on problems

### Step 84: Checkpoint: Chassis M1: core without UI complete

**Video:** Run `chassis generate` and `chassis check` on a project; show the generated typed IDs and wiring, and the tests that prove handler bodies are never touched.

## Part 5: Chassis M2: shell and project

The main window, three panes, Designer/Code tabs, commands, and the project drawer with resource editors. Pushrod work and extra widgets this phase needs come first.

### Step 85: Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons

**Issue:** [#97](https://github.com/KenSuenobu/rust-pushrod/issues/97) `pushrod: [9.5] Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons`

**Delivers:** One action object drives every menu item, toolbar button, and shortcut that performs the same command, keeping enabled/checked state in sync.

**Builds on:** step 4, step 11.

**Show on video:**

- [x] A Bold action toggled from the toolbar checks the Bold menu item
- [x] Disabling an action disables every control
- [x] Shortcuts trigger actions; platform-standard keys map correctly
- [x] Exclusive action groups
- [x] Emits the corresponding `EngineEvent` (9.10)

### Step 86: Drag and drop within the application

**Issue:** [#100](https://github.com/KenSuenobu/rust-pushrod/issues/100) `pushrod: [9.8] Drag and drop within the application`

**Delivers:** Drag data between widgets (list to list, file icon to drop zone) with drop targets and feedback.

**Builds on:** step 17, step 39.

**Mockups:** [9.8-1.png](../mockups/9.8-1.png)

**Show on video:**

- [x] Drag between two lists
- [x] Drop highlighting and cancel
- [x] OS file drops delivered
- [x] Emits the corresponding `EngineEvent` (9.10)

### Step 87: Undo and redo command stack

**Issue:** [#81](https://github.com/KenSuenobu/rust-pushrod/issues/81) `pushrod: [1.15] Undo and redo command stack`

**Delivers:** An application-level undo stack that text fields and actions can use.

**Builds on:** step 85.

**Show on video:**

- [x] Undo/redo of text edits and application commands
- [x] Consecutive typing merges into one undo step
- [x] Undo/Redo actions enable and disable automatically

### Step 88: Autoresizing (keep margins or stretch on resize)

**Issue:** [#59](https://github.com/KenSuenobu/rust-pushrod/issues/59) `pushrod: [5.4] Autoresizing (keep margins or stretch on resize)`

**Delivers:** Children keep margins or stretch when their parent is resized.

**Builds on:** nothing.

**Show on video:**

- [x] Children follow their anchors on parent resize
- [x] Stored in form files

### Step 89: List view

**Issue:** [#52](https://github.com/KenSuenobu/rust-pushrod/issues/52) `pushrod: [4.5] List view`

**Delivers:** Scrolling list with single/multiple selection, backed by a data source.

**Builds on:** step 40, step 45, step 11.

**Mockups:** [4.5-1.png](../mockups/4.5-1.png)

**Show on video:**

- [x] Smooth with 10,000 rows
- [x] Selection modes and keyboard navigation
- [x] Model change notifications update the view
- [x] Parts are retrievable and modifiable as described
- [x] Range-based model notifications; row widgets recycled while scrolling

### Step 90: Tab view

**Issue:** [#51](https://github.com/KenSuenobu/rust-pushrod/issues/51) `pushrod: [4.4] Tab view`

**Delivers:** Tabs that switch between pages of controls.

**Builds on:** step 6, step 40.

**Mockups:** [4.4-1.png](../mockups/4.4-1.png)

**Show on video:**

- [x] Switching hides/shows pages
- [x] Hidden controls keep state and IDs
- [x] Ctrl+Tab
- [x] Parts are retrievable and modifiable as described

### Step 91: Table view

**Issue:** [#92](https://github.com/KenSuenobu/rust-pushrod/issues/92) `pushrod: [4.9] Table view`

**Delivers:** Multi-column list with headers, column resizing, and sorting.

**Builds on:** step 40, step 89.

**Mockups:** [4.9-1.png](../mockups/4.9-1.png)

**Show on video:**

- [x] Columns resize and sort
- [x] Only visible cells painted
- [x] Parts are retrievable and modifiable as described

### Step 92: Expander (collapsible section)

**Issue:** [#90](https://github.com/KenSuenobu/rust-pushrod/issues/90) `pushrod: [3.10] Expander (collapsible section)`

**Delivers:** A titled section that shows or hides its contents when clicked.

**Builds on:** step 6, step 88.

**Mockups:** [3.10-1.png](../mockups/3.10-1.png)

**Show on video:**

- [x] Click, Space, and mnemonic toggle
- [x] Children hidden and shown

### Step 93: Menu bar and drop-down menus (drawn by Pushrod)

**Issue:** [#37](https://github.com/KenSuenobu/rust-pushrod/issues/37) `pushrod: [2.11] Menu bar and drop-down menus (drawn by Pushrod)`

**Delivers:** Menu bar with drop-down menus, separators, check marks, submenus, shortcuts, and mnemonics.

**Builds on:** step 39, step 6, step 59, step 85, step 40.

**Mockups:** [2.11-1.png](../mockups/2.11-1.png)

**Show on video:**

- [x] Menus open, track, select, and close correctly
- [x] Submenus and keyboard navigation
- [x] No OS-native menu APIs on any platform
- [x] Parts are retrievable and modifiable as described
- [x] Emits the corresponding `EngineEvent` (9.10)

### Step 94: Image button

**Issue:** [#125](https://github.com/KenSuenobu/rust-pushrod/issues/125) `pushrod: [2.21] Image button`

**Delivers:** A button that shows an image, or an image with a text label, with the full button behavior.

**Builds on:** step 40, step 33, step 31.

**Mockups:** [2.21-1.png](../mockups/2.21-1.png)

**Show on video:**

- [x] Image only, and image with label in each position
- [x] Per-state images or automatic pressed/disabled looks
- [x] All button behaviors and mnemonics work

### Step 95: Toolbar

**Issue:** [#84](https://github.com/KenSuenobu/rust-pushrod/issues/84) `pushrod: [2.15] Toolbar`

**Delivers:** A row of icon/text buttons bound to actions.

**Builds on:** step 40, step 94, step 85.

**Mockups:** [2.15-1.png](../mockups/2.15-1.png)

**Show on video:**

- [x] Buttons reflect action state
- [x] Overflow menu when too narrow
- [x] Parts are retrievable and modifiable as described

### Step 96: Status bar

**Issue:** [#85](https://github.com/KenSuenobu/rust-pushrod/issues/85) `pushrod: [2.16] Status bar`

**Delivers:** A strip at the bottom of the window for messages and status fields.

**Builds on:** step 22, step 40.

**Mockups:** [2.16-1.png](../mockups/2.16-1.png)

**Show on video:**

- [x] Timed messages clear themselves
- [x] Hovered action status text appears
- [x] Parts are retrievable and modifiable as described

### Step 97: Icon widget (picture with caption)

**Issue:** [#34](https://github.com/KenSuenobu/rust-pushrod/issues/34) `pushrod: [2.8] Icon widget (picture with caption)`

**Delivers:** Picture with a caption, selectable and double-clickable, like desktop icons.

**Builds on:** step 31, step 11.

**Mockups:** [2.8-1.png](../mockups/2.8-1.png)

**Show on video:**

- [x] Selection inverts the caption
- [x] Double-click and Return emit `Activated`

### Step 98: File chooser dialog (drawn by Pushrod)

**Issue:** [#38](https://github.com/KenSuenobu/rust-pushrod/issues/38) `pushrod: [2.12] File chooser dialog (drawn by Pushrod)`

**Delivers:** Choose a file or directory with a consistent look on every platform.

**Builds on:** step 51, step 40, step 38, step 89.

**Mockups:** [2.12-1.png](../mockups/2.12-1.png)

**Show on video:**

- [x] Navigate, filter, choose; keyboard operable
- [x] Returns None on cancel
- [x] Parts are retrievable and modifiable as described

### Step 99: Split view (panes with draggable dividers)

**Issue:** [#47](https://github.com/KenSuenobu/rust-pushrod/issues/47) `pushrod: [3.9] Split view (panes with draggable dividers)`

**Delivers:** Two or more panes side by side or stacked, separated by dividers the user drags to resize them.

**Builds on:** step 40, step 17, step 41.

**Mockups:** [3.9-1.png](../mockups/3.9-1.png)

**Show on video:**

- [x] Dragging a divider resizes neighboring panes within their min/max
- [x] Collapsible panes; double-click to collapse/restore
- [x] Extra space distributed by stretch factor
- [x] Positions settable and readable; outline mode supported

### Step 100: Widget libraries: extend or replace pushrod-widgets

**Issue:** [#131](https://github.com/KenSuenobu/rust-pushrod/issues/131) `pushrod: [1.22] Widget libraries: extend or replace pushrod-widgets`

**Delivers:** Make it straightforward for a separate crate to add widgets alongside pushrod-widgets, or to replace it with a different look.

**Builds on:** step 1, step 60.

**Show on video:**

- [x] A separate crate adds a widget that works with IDs, events, callbacks, and focus like a standard one
- [x] A replacement library registers standard type names and a form loads with its look
- [x] Docs page explains extending and replacing

### Step 101: Create the pushrod-extra-widgets crate

**Issue:** [#252](https://github.com/KenSuenobu/rust-pushrod/issues/252) `extra-widgets: [1.1] Create the pushrod-extra-widgets crate`

**Delivers:** The crate, its registration function, its docs section, and its place in CI.

**Builds on:** step 1, step 100, step 60, step 23.

**Mockups:** [xw-1.1-1.png](../mockups/xw-1.1-1.png)

**Show on video:**

- [ ] Workspace builds with the new crate; CI runs fmt, clippy, tests, `check_docs`, and rustdoc on it
- [ ] `register` adds widgets under `extra.` and a test loads a form using one
- [ ] Documentation site has an Extra widgets section and the crate appears in Widget libraries

### Step 102: Popover: a floating panel anchored to a control

**Issue:** [#254](https://github.com/KenSuenobu/rust-pushrod/issues/254) `extra-widgets: [1.3] Popover: a floating panel anchored to a control`

**Delivers:** A borderless panel that opens next to a control, holds any widgets, and closes on Escape or a click outside.

**Builds on:** step 101, step 39, step 40, step 16, step 18.

**Mockups:** [xw-1.3-1.png](../mockups/xw-1.3-1.png)

**Show on video:**

- [ ] Placement flips to stay inside the window
- [ ] Escape and an outside click close it; focus returns to the anchor
- [ ] Any widget tree can be the content
- [ ] Modal and modeless modes

### Step 103: Drawer (collapsible side panel)

**Issue:** [#257](https://github.com/KenSuenobu/rust-pushrod/issues/257) `extra-widgets: [5.1] Drawer (collapsible side panel)`

**Delivers:** A side panel with a title bar that collapses to a thin strip and remembers its width.

**Builds on:** step 101, step 99, step 32, step 85.

**Mockups:** [xw-5.1-1.png](../mockups/xw-5.1-1.png)

**Show on video:**

- [ ] Collapses to a strip and restores its width
- [ ] Left, right, and bottom sides
- [ ] Toggle by button and action shortcut

### Step 104: Command palette

**Issue:** [#305](https://github.com/KenSuenobu/rust-pushrod/issues/305) `extra-widgets: [6.9] Command palette`

**Delivers:** A pop-up search box listing every command; type a few letters, press Return, and it runs.

**Builds on:** step 102, step 85, step 38, step 89.

**Mockups:** [xw-6.9-1.png](../mockups/xw-6.9-1.png)

**Show on video:**

- [ ] Lists every action with its shortcut; disabled ones dimmed
- [ ] Fuzzy filtering with matched letters marked; recent first
- [ ] Keyboard only: open, move, run, close
- [ ] Extra sources with a prefix

### Step 105: Chassis crate and main window

**Issue:** [#168](https://github.com/KenSuenobu/rust-pushrod/issues/168) `chassis: [1.1] Chassis crate and main window`

**Delivers:** Binary crate and the main window with menu bar, toolbar, and status bar.

**Builds on:** step 93, step 95, step 96, step 85, step 23.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [x] Window frame matches the mockup (menu bar, toolbar, status bar)
- [x] Menus open and toolbar buttons trigger their commands (stubs where later issues implement them)
- [x] Status bar updates with the selection

### Step 106: Three-pane workspace

**Issue:** [#169](https://github.com/KenSuenobu/rust-pushrod/issues/169) `chassis: [1.2] Three-pane workspace`

**Delivers:** Project drawer, editor, and inspector in resizable, collapsible split views.

**Builds on:** step 105, step 99.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [x] Dividers drag and collapse; minimum widths respected
- [x] F4 toggles the inspector
- [x] Layout matches the mockup at 1200 x 760 and scales up

### Step 107: Commands, menus, and shortcuts

**Issue:** [#170](https://github.com/KenSuenobu/rust-pushrod/issues/170) `chassis: [1.4] Commands, menus, and shortcuts`

**Delivers:** Every command as an action, reachable from menus, toolbar, and familiar shortcuts.

**Builds on:** step 105, step 85, step 104.

**Show on video:**

- [x] Every command reachable from menu and shortcut, toolbar where shown
- [x] Commands disabled when not applicable
- [x] Shortcut list on the docs site

### Step 108: Designer and Code tabs

**Issue:** [#171](https://github.com/KenSuenobu/rust-pushrod/issues/171) `chassis: [1.3] Designer and Code tabs`

**Delivers:** Two tabs per open form; F12 switches; each keeps its scroll, selection, and caret.

**Builds on:** step 106, step 90.

**Mockups:** [chassis-4.png](../mockups/chassis-4.png)

**Show on video:**

- [x] F12 and clicking switch tabs
- [x] Selection, scroll, and caret preserved across switches
- [x] Opening another form keeps the active tab

### Step 109: New, open, and save

**Issue:** [#172](https://github.com/KenSuenobu/rust-pushrod/issues/172) `chassis: [2.2] New, open, and save`

**Delivers:** Create a project from scratch, open an existing one, save the resource file and generated code.

**Builds on:** step 80, step 107, step 81, step 98, step 65.

**Show on video:**

- [x] A new project builds and runs (an empty form) without edits
- [x] Save then reopen restores every resource exactly
- [x] Closing with unsaved changes asks to save

### Step 110: Project drawer

**Issue:** [#173](https://github.com/KenSuenobu/rust-pushrod/issues/173) `chassis: [2.3] Project drawer`

**Delivers:** Resource sections (Forms, Strings, Images, Icons, Files, Menus) as expanders with lists.

**Builds on:** step 106, step 80, step 92, step 89, step 103.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [x] Sections expand and collapse; counts correct
- [x] Double-click opens the right editor
- [x] Selection follows the open form

### Step 111: Manage resources and IDs

**Issue:** [#174](https://github.com/KenSuenobu/rust-pushrod/issues/174) `chassis: [2.4] Manage resources and IDs`

**Delivers:** Add, rename, duplicate, and delete resources; see and copy each resource's ID.

**Builds on:** step 110, step 67, step 68, step 87.

**Show on video:**

- [x] Renaming a form renames its handler file and generated code; the project still builds
- [x] Copy ID Constant copies the exact generated name
- [x] IDs never change when other resources are added or removed

### Step 112: String table editor

**Issue:** [#175](https://github.com/KenSuenobu/rust-pushrod/issues/175) `chassis: [2.5] String table editor`

**Delivers:** Edit the resource file's strings: name, text, and ID.

**Builds on:** step 110, step 69, step 67, step 91.

**Show on video:**

- [x] Add, edit, delete, search strings
- [x] Widgets can use a string resource for their text
- [x] Deleting a used string warns

### Step 113: Images and icons

**Issue:** [#176](https://github.com/KenSuenobu/rust-pushrod/issues/176) `chassis: [2.6] Images and icons`

**Delivers:** Import images and icons into the resource file and use them in widgets by ID.

**Builds on:** step 110, step 69, step 67, step 31, step 97, step 86.

**Show on video:**

- [x] Import, preview, rename, replace, delete images and icons
- [x] Widgets reference them by ID
- [x] Replacing keeps the ID and updates every widget

### Step 114: Files

**Issue:** [#177](https://github.com/KenSuenobu/rust-pushrod/issues/177) `chassis: [2.8] Files`

**Delivers:** Add arbitrary files (license text, templates, data) to the resource file and load them by ID.

**Builds on:** step 110, step 69, step 67.

**Show on video:**

- [x] Add, rename, replace, export, delete files
- [x] Text files preview
- [x] Files load at run time by ID

### Step 115: Checkpoint: Chassis M2: shell and project complete

**Video:** Open Chassis: create a project, browse the project drawer, add strings, images, icons, and files.

## Part 6: Pushrod 0.4, widgets match their mockups

Corrections from the [look-and-feel and text input audits](../LOOK_AND_FEEL_AUDIT.md): every implemented widget compared with its mockup, drawn through the engine's real paint path, and the text field's password, input method, and clipboard handling compared with Qt, GTK, Windows, and macOS. They ship in the 0.4 release line, before Chassis M3, so the designer is built on widgets that draw correctly. Fix the golden tests first so each later fix lands with goldens that show its states.

### Step 116: Golden tests: render widgets the way the engine does

**Issue:** [#423](https://github.com/KenSuenobu/rust-pushrod/issues/423) `pushrod: [fix 7.2] Golden tests: render widgets the way the engine does (states, overlays, and parts)`

**Delivers:** Goldens paint the state overlay and composite parts, and pressed looks follow `VisualState`, so every state golden differs from the normal one and the scroll bar goldens are no longer blank. Do this first: every later fix in this part updates goldens.

**Builds on:** step 46.

**Show on video:**

- [x] No two goldens for different states of the same widget are pixel-identical, except `button-hovered` (hover has no look of its own by design), `button-toggled` (inverts like a pressed button), and the two focused goldens whose outline is hidden until step 117.
- [x] The scroll bar goldens show the arrows, track, and thumb.
- [x] The new cases exist and render their parts.
- [x] `Button`, `GlyphButton`, `CheckBox`, `RadioButton` look pressed when only `VisualState::PRESSED` is set; existing behavior tests still pass.

### Step 117: Focus outline: inset 2 px, visible on inverted faces, placeable by the widget

**Issue:** [#424](https://github.com/KenSuenobu/rust-pushrod/issues/424) `pushrod: [fix 1.1] Focus outline: inset 2 px, visible on inverted faces, and placeable by the widget`

**Delivers:** The dotted focus outline sits 2 px inside the face with a 1 px gap after the border, turns white on inverted faces, and widgets can move it or turn it off with `focus_rect`.

**Builds on:** step 6, step 116.

**Mockups:** [2.3-1.png](../mockups/2.3-1.png)

**Show on video:**

- [x] A focused normal button shows a dotted outline with a 1 px gap inside its border (matches mockup 2.3-1's geometry).
- [x] A focused, toggled-on button shows a white dotted outline on black.
- [x] A focused default button shows the outline inside its face.
- [x] A widget can move the outline or turn it off; existing widgets that don't override keep working.
- [x] Goldens: `button-focused`, `button-toggled-focused`, `button-default-focused` (from the golden-test issue (#423)) match the above.

### Step 118: Default button: a separate 2 px ring outside the button's own border

**Issue:** [#425](https://github.com/KenSuenobu/rust-pushrod/issues/425) `pushrod: [fix 2.3] Default button: a separate 2 px ring outside the button's own border`

**Delivers:** The default button keeps its normal 1 px border and gains a separate 2 px ring with a 1 px gap, as in mockup 2.3-2; faces line up with neighboring buttons in alerts and the file chooser.

**Builds on:** step 33, step 116, step 117.

**Mockups:** [2.3-2.png](../mockups/2.3-2.png)

**Show on video:**

- [x] A default button shows a 2 px ring, a 1 px gap, and the normal 1 px face border, matching mockup 2.3-2.
- [x] In an alert and in the file chooser, the default button's face is the same size as the button beside it, and the faces' top and bottom edges line up.
- [x] Pressing the default button inverts the face only.
- [x] A focused default button shows the dotted outline inside the face.
- [x] Non-default buttons look exactly as before.

### Step 119: Text field: solid focus ring outside the edit box, and bullets for passwords

**Issue:** [#426](https://github.com/KenSuenobu/rust-pushrod/issues/426) `pushrod: [fix 2.6] Text field: solid focus ring outside the edit box, and bullets for passwords`

**Delivers:** A focused text field shows a solid 1 px ring 2 px outside the edit box instead of a dotted outline, and password fields mask with `•`.

**Builds on:** step 38, step 116, step 117.

**Mockups:** [2.6-1.png](../mockups/2.6-1.png), [2.6-3.png](../mockups/2.6-3.png)

**Show on video:**

- [x] A focused field shows the edit box border, a 1 px gap, and a solid 1 px ring, plus the caret; no dotted outline.
- [x] An unfocused field shows only the edit box border, in the same place as when focused.
- [x] A field with a label rings the edit box, not the label.
- [x] Password fields show `•`.
- [x] Goldens `text-field`, `text-field-empty`, `text-field-focused`, `text-field-disabled` updated and match the mockup.

### Step 120: Check box and radio button: focus outline around the label

**Issue:** [#427](https://github.com/KenSuenobu/rust-pushrod/issues/427) `pushrod: [fix 2.4] Check box and radio button: focus outline around the label`

**Delivers:** The focus outline surrounds the label text only, as in mockup 2.4 step 5.

**Builds on:** step 34, step 35, step 117.

**Mockups:** [2.4-1.png](../mockups/2.4-1.png)

**Show on video:**

- [x] A focused check box and a focused radio button show the dotted outline around the label, matching mockup 2.4 step 5.
- [x] Long labels that are truncated outline the visible text only.
- [x] Goldens `check-box-focused` and `radio-button-focused` updated.

### Step 121: Transparent widgets show a white box on gray parents

**Issue:** [#428](https://github.com/KenSuenobu/rust-pushrod/issues/428) `pushrod: [fix 10.2] Transparent widgets show a white box on gray parents`

**Delivers:** Widgets with a transparent background show their parent's color instead of a white box; the Showcase Form Layout page shows each label once.

**Builds on:** step 5, step 43.

**Mockups:** [4.4-1.png](../mockups/4.4-1.png)

**Show on video:**

- [x] Text, check box, and radio button widgets with the default color show their parent's background (gray tab page, gray panel, gray form) with no white box.
- [x] Widgets that set an opaque color still draw it.
- [x] Text edges look the same as before on white and acceptable on gray (compare in the PR).
- [x] The Form Layout page shows each label once; `showcase-form-layout.png` updated and matches mockup 5.7's arrangement.

### Step 122: List view and table view: the outer frame is hidden by the rows

**Issue:** [#429](https://github.com/KenSuenobu/rust-pushrod/issues/429) `pushrod: [fix 4.5] List view and table view: the outer frame is hidden by the rows`

**Delivers:** Rows are inset 1 px so the list view and table view show a complete 1 px frame on every side.

**Builds on:** step 89, step 91, step 116.

**Mockups:** [4.5-1.png](../mockups/4.5-1.png), [4.9-1.png](../mockups/4.9-1.png)

**Show on video:**

- [x] A list view and a table view show a complete 1 px frame on every side, with or without a scroll bar.
- [x] Selection, scrolling, type-ahead, and click hit-testing behave as before (existing tests pass).
- [x] Goldens `list-view` and `table-view` (from the golden-test issue (#423)) and `showcase-table-view.png` updated; the file chooser's list shows a full frame.

### Step 123: Table view header: white cells, black dividers, sort triangle at the right

**Issue:** [#430](https://github.com/KenSuenobu/rust-pushrod/issues/430) `pushrod: [fix 4.9] Table view header: white cells, black dividers, sort triangle at the right`

**Delivers:** The table header uses white cells, black dividers, and an 8 x 8 px sort triangle at the cell's right edge; the scroll bar runs the full height.

**Builds on:** step 91, step 122.

**Mockups:** [4.9-1.png](../mockups/4.9-1.png)

**Show on video:**

- [x] The header matches the table above.
- [x] Clicking a header still sorts; dragging a divider still resizes.
- [x] `showcase-table-view.png` and the `table-view` golden updated.

### Step 124: Progress bar: inset the fill 2 px inside the border

**Issue:** [#431](https://github.com/KenSuenobu/rust-pushrod/issues/431) `pushrod: [fix 4.1] Progress bar: inset the fill 2 px inside the border`

**Delivers:** The fill and the busy block sit 2 px inside the border, leaving a 1 px white gap, as in mockup 4.1.

**Builds on:** step 36, step 116.

**Mockups:** [4.1-1.png](../mockups/4.1-1.png)

**Show on video:**

- [x] 0%, 40%, 100%, and busy match mockup 4.1, with a 1 px white gap inside the border.
- [x] Goldens `progress-empty`, `progress-half`, `progress-full`, `progress-indeterminate`, and `showcase-progress-bar.png` updated.

### Step 125: Glyph button: triangle arrows (▲ ▼ ◀ ▶) draw nothing

**Issue:** [#432](https://github.com/KenSuenobu/rust-pushrod/issues/432) `pushrod: [fix 2.2] Glyph button: triangle arrows (▲ ▼ ◀ ▶) draw nothing`

**Delivers:** Triangle arrow characters are drawn as filled shapes, so drop-down buttons such as the Popover page's show a down triangle.

**Builds on:** step 32, step 102.

**Mockups:** [xw-1.3-1.png](../mockups/xw-1.3-1.png)

**Show on video:**

- [x] `GlyphButton::new('▼')` (and each character above) draws a filled triangle in the right direction.
- [x] The Popover page's drop-down buttons show a down triangle, matching mockup xw-1.3.
- [x] A unit test covers the mapping.

### Step 126: Alert: the warning icon is a triangle

**Issue:** [#434](https://github.com/KenSuenobu/rust-pushrod/issues/434) `pushrod: [fix 2.9] Alert: the warning icon is a triangle`

**Delivers:** The warning alert's icon is a yellow triangle with a 1 px black outline and a black `!`, as in mockup 2.9.

**Builds on:** step 52.

**Mockups:** [2.9-1.png](../mockups/2.9-1.png)

**Show on video:**

- [x] A warning alert shows the triangle icon, matching mockup 2.9.
- [x] `AlertParts::icon` still returns the icon part; restyling tests pass.
- [x] Alert goldens updated.

### Step 127: Password fields: no word stops while masked

**Issue:** [#436](https://github.com/KenSuenobu/rust-pushrod/issues/436) `pushrod: [fix 2.6] Password fields: word movement, word delete, and double-click show where the text breaks`

**Delivers:** Word movement, word delete, and double-click treat masked text as one unit, so they no longer show where spaces and dashes fall; both safety checks are settings.

**Builds on:** step 38, step 119.

**Mockups:** [2.6-4.png](../mockups/2.6-4.png)

**Show on video:**

- [x] In a masked field holding `ab-cd ef`, Ctrl+Left and Ctrl+Right (Alt on any platform that maps word moves to Alt) go to the start and end. With Shift, they select to the start and end.
- [x] Ctrl+Backspace at the end empties the field; Ctrl+Delete at the start empties it. Each emits one `TextChanged`.
- [x] A double-click selects all of the text.
- [x] A revealed field stops at words as before.
- [x] `masked_word_stops(true)` restores word stops; `masked_copy(true)` lets Copy and Cut work. Both are listed by `properties()` and settable by name.
- [x] Tests in `pushrod-widgets/tests/text_field.rs` cover each row of the table above, with text containing spaces, dashes, and symbols, and assert that accessibility exposes only the length.

### Step 128: Paste is one edit

**Issue:** [#437](https://github.com/KenSuenobu/rust-pushrod/issues/437) `pushrod: [fix 2.6] Paste is one edit: one TextChanged, one undo step, checked as a whole`

**Delivers:** A paste (or an input method commit) is checked as a whole and lands as one `TextChanged` and one undo step; line breaks and overflow follow settings.

**Builds on:** step 38, step 87.

**Mockups:** [2.6-5.png](../mockups/2.6-5.png)

**Show on video:**

- [x] Pasting 14 characters emits exactly one `TextChanged`, and the caret ends after the pasted text.
- [x] Typing `Ship`, then pasting ` to Anytown`, then pressing Ctrl+Z removes only the paste. A second Ctrl+Z removes the typing.
- [x] Two lines paste as `Anytown Suite 4` by default, `Anytown` with `FirstLine`, and `AnytownSuite 4` with `Remove`.
- [x] Pasting `11/24/2026` into mask `99/99/9999` gives `11/24/2026` with one `TextChanged`; pasting `ab` into it changes nothing.
- [x] With `max_length(5)`, pasting `1234567` gives `12345` by default and changes nothing with `Reject`.
- [x] An input method commit of three characters emits one `TextChanged` and is one undo step.
- [x] Tests cover each criterion.

### Step 129: Clipboard: read it when the user pastes

**Issue:** [#438](https://github.com/KenSuenobu/rust-pushrod/issues/438) `pushrod: [fix 2.6] Clipboard: read it when the user pastes, not on every pass`

**Delivers:** The engine reads the clipboard only for a paste, never by polling, so macOS pasteboard privacy prompts never fire and pastes are never stale.

**Builds on:** step 128.

**Show on video:**

- [x] With a focused text field and the caret blinking for 10 s, the headless backend records zero clipboard reads.
- [x] Each Ctrl+V (and Cmd+V) causes exactly one read, in the same pass as the key press, and pastes the clipboard's current text.
- [ ] A Copy from the field is on the system clipboard right after the pass (checked under X11 with `xclip -o` and by hand on macOS and Windows).
- [x] With a password field focused, nothing reads the clipboard until the user pastes.
- [x] `has_clipboard_text()` exists on the backend trait and never reads contents.

### Step 130: Password fields: input method off

**Issue:** [#439](https://github.com/KenSuenobu/rust-pushrod/issues/439) `pushrod: [fix 1.19] Password fields: the input method stays on, and its candidate window shows what is typed`

**Delivers:** Password fields turn the input method off and send no caret rectangle, so no candidate window shows the secret; macOS secure event input while a masked field has focus.

**Builds on:** step 58.

**Mockups:** [1.19-2.png](../mockups/1.19-2.png)

**Show on video:**

- [ ] With a Japanese or Chinese input method active, focusing a password field shows no composition and no candidate window, and Latin letters type directly. Checked by hand on Windows, macOS, and Linux (IBus), with the result for each platform recorded in the IME guide.
- [ ] Moving focus to a normal field turns the input method back on, and composition works there.
- [x] `masked_input_method(On)` restores today's behavior.
- [x] The engine never sends a caret rectangle for a password field. A headless test checks the purpose passed to the backend and that no rectangle is sent.
- [x] On macOS, secure event input is on only while a masked field has focus in the active window. A test with a mock backend checks every on and off transition.

### Step 131: Text editing key bindings per platform

**Issue:** [#440](https://github.com/KenSuenobu/rust-pushrod/issues/440) `pushrod: [1.28] Text editing key bindings per platform, replaceable by the application`

**Delivers:** Shared edit commands with Windows/Linux and macOS key maps that applications can replace; AltGr no longer triggers shortcuts.

**Builds on:** step 85, step 87, step 127, step 128.

**Mockups:** [1.28-1.png](../mockups/1.28-1.png)

**Show on video:**

- [x] With `KeyBindings::mac()`: Option+Left and Option+Right move by word; Cmd+Left and Cmd+Right go to the line ends; Cmd+Delete deletes to the start; Ctrl+A goes to the start; Cmd+A selects all.
- [x] With `KeyBindings::pc()`: Ctrl+Left and Ctrl+Right move by word; Alt+Left does nothing in the field; Ctrl+Insert, Shift+Delete, and Shift+Insert copy, cut, and paste.
- [x] Ctrl+Alt+V types the character from the text event and doesn't paste.
- [x] An application can rebind Select All to F2 for one field without affecting others.
- [x] Tests drive every row of the default table for both presets.

### Step 132: Caps Lock indicator in password fields

**Issue:** [#441](https://github.com/KenSuenobu/rust-pushrod/issues/441) `pushrod: [2.25] Caps Lock indicator in password fields`

**Delivers:** A masked field shows when Caps Lock is on.

**Builds on:** step 119.

**Mockups:** [2.25-1.png](../mockups/2.25-1.png)

**Show on video:**

- [x] With Caps Lock on, a focused password field shows the indicator, and toggling Caps Lock while focused shows and hides it immediately.
- [x] Focusing a password field while Caps Lock is already on shows the indicator before any key is pressed.
- [x] The indicator never overlaps text or the reveal accessory.
- [x] `caps_lock_warning(false)` hides it.
- [ ] The tooltip appears on hover when #77 is present. (Waits for #77.)
- [x] Goldens: `text-field-password-caps-lock`.

### Step 133: Primary selection on X11 and Wayland

**Issue:** [#442](https://github.com/KenSuenobu/rust-pushrod/issues/442) `pushrod: [1.29] Primary selection on X11 and Wayland: select to copy, middle-click to paste`

**Delivers:** Selecting offers the text as the primary selection and a middle click pastes it; never from masked fields.

**Builds on:** step 128, step 129.

**Mockups:** [1.29-1.png](../mockups/1.29-1.png)

**Show on video:**

- [ ] Under X11, selecting `Anytown` in a field makes `xclip -selection primary -o` print `Anytown`; a middle click in another Pushrod field inserts it there, with one `TextChanged`. (Headless tests cover it; the check by hand under X11 is pending.)
- [ ] Text selected in another application middle-click pastes into a Pushrod field. (The check by hand is pending.)
- [x] Selecting in a masked password field leaves the primary selection unchanged.
- [x] With `set_primary_selection(false)`, nothing is offered and a middle click does nothing.
- [x] The headless backend records primary selection writes and reads for tests, and nothing is read until a middle click.

### Step 134: Checkpoint: Pushrod 0.4: widgets match their mockups

**Video:** Open the Showcase and the extra-widgets Showcase beside the mockups: focus outlines, the default button, the text field, check boxes and radio buttons on gray pages, list and table frames, the table header, the progress bar, the Popover's arrows, and an alert over a darkened, softened window. Then the text field: a password with no word stops, no input method, and the Caps Lock indicator; a two-line paste as one edit and one undo; macOS and PC key bindings; and the primary selection under X11.

## Part 7: Pushrod public release hardening

Hardening from a review of release 0.4.8 before Pushrod is announced to the public: GPU reset recovery, Unicode-correct text editing, memory and panic safety, logging, oversized images, the missing Showcase pages, and CI for features, Miri, fuzzing, and the supply chain. The texture memory budget and close-request callbacks move here from later parts, because long-running applications and unsaved work need them. See the [hardening review](../LOOK_AND_FEEL_AUDIT.md#public-release-hardening-review-2026-12-08).

### Step 135: Recover from GPU resets

**Issue:** [#452](https://github.com/KenSuenobu/rust-pushrod/issues/452) `pushrod: [1.30] Recover from GPU render target and device resets`

**Delivers:** After a render-target or device reset (Win+L, full-screen switches, sleep and resume on Windows), every widget redraws and every GPU resource is rebuilt, with no leaks or double frees.

**Builds on:** step 5, step 23.

**Show on video:**

- [x] Under the headless backend, a simulated targets reset invalidates every widget, and the next frame repaints them all.
- [x] A simulated device reset rebuilds the texture store, the compositor, the glyph atlas, and the image cache. A texture-count check shows no leak, and no old handle is destroyed (counted by the headless backend). The AddressSanitizer job from #454 later runs resets too.
- [ ] By hand on Windows, the Showcase and the extra-widgets Showcase draw correctly after Win+L and unlock, after toggling full screen, and after sleep and resume. (The check by hand is pending.)
- [x] Applications receive `EngineEvent::RenderReset`.

### Step 136: Text field: grapheme clusters

**Issue:** [#453](https://github.com/KenSuenobu/rust-pushrod/issues/453) `pushrod: [fix 2.6] Text field: move, delete, and select by grapheme cluster, not by char`

**Delivers:** The caret, selection, deletion, and length limits work on user-perceived characters, so accents, emoji, flags, and Hangul are never split.

**Builds on:** step 38, step 127.

**Show on video:**

- [x] For each row of the table above, Left and Right step over the whole cluster, Backspace and Delete remove the whole cluster, and a click never lands inside one.
- [x] `max_length(3)` accepts three emoji.
- [x] A password field shows one bullet per cluster.
- [x] Property tests: random strings mixing ASCII, combining marks, ZWJ emoji, flags, and Hangul, with random edits, never leave the caret or selection off a cluster boundary, and never panic.

### Step 137: Logging through the `log` facade

**Issue:** [#455](https://github.com/KenSuenobu/rust-pushrod/issues/455) `pushrod: [7.12] Logging through the `log` facade: no stray prints, no silently dropped errors`

**Delivers:** No library code prints to the console; dropped errors are returned or logged, and applications can turn on Pushrod's logging.

**Builds on:** step 23.

**Show on video:**

- [ ] Running the Showcase without a logger prints nothing to stdout or stderr.
- [ ] With `env_logger` installed in the Showcase, `RUST_LOG=pushrod=debug` shows texture and font activity.
- [ ] No `let _ =` or `.ok();` on a `Result` remains in library code without a comment explaining why it is safe to ignore.
- [ ] `clippy::print_stdout` and `clippy::print_stderr` are denied in the library crates.

### Step 138: Texture lifetime safety

**Issue:** [#454](https://github.com/KenSuenobu/rust-pushrod/issues/454) `pushrod: [7.11] Texture lifetime safety: leak soak test, AddressSanitizer, and documented unsafe`

**Delivers:** A soak test and an AddressSanitizer job prove textures are neither leaked nor freed twice; every `unsafe` block is documented and the widget crates forbid `unsafe`.

**Builds on:** step 23, step 135, step 137.

**Show on video:**

- [x] The soak test passes, with the texture count back at baseline, and runs in CI.
- [ ] The AddressSanitizer job passes and is required for merging.
- [x] `clippy::undocumented_unsafe_blocks` is clean.
- [x] Both widget crates `forbid(unsafe_code)`.
- [x] Deliberately skipping one `destroy` makes the soak test fail, which shows the test works; revert the change afterwards.

### Step 139: Panic boundaries

**Issue:** [#456](https://github.com/KenSuenobu/rust-pushrod/issues/456) `pushrod: [7.13] Panic boundaries: no unwinding across FFI, and a written panic policy`

**Delivers:** No application panic can unwind across a C or Objective-C call, and the panic policy is published.

**Builds on:** step 4, step 23.

**Show on video:**

- [ ] An audit table of every FFI callback site, and how each is protected, is in the PR body.
- [ ] Panic tests pass on Linux and macOS in CI.
- [ ] The policy page is published, and every panicking public method links its `try_` alternative.

### Step 140: Images larger than the GPU allows

**Issue:** [#457](https://github.com/KenSuenobu/rust-pushrod/issues/457) `pushrod: [fix 2.7] Images larger than the GPU's maximum texture size`

**Delivers:** Oversized images are scaled to fit or refused with a clear error, and the Image widget shows its missing state.

**Builds on:** step 31, step 137.

**Show on video:**

- [ ] A 20000 x 12000 PNG loads scaled down to fit the renderer's limit and appears in the Image widget.
- [ ] With `scale_oversized = false`, the same image gives `Error::ImageTooLarge`, and the widget shows its missing state.
- [ ] An image over `max_decode_pixels` is refused without being decoded (checked by its header size).
- [ ] Tests use generated images; nothing large is checked into the repository.

### Step 141: Showcase: list view, tab view, scroll bar

**Issue:** [#458](https://github.com/KenSuenobu/rust-pushrod/issues/458) `pushrod: [fix 12.2] Showcase pages for the list view, tab view, and scroll bar, and a completeness test that can't miss them`

**Delivers:** The three missing Showcase pages, and a completeness test that finds any public widget without a page.

**Builds on:** step 72, step 77.

**Show on video:**

- [ ] All three pages appear in the Showcase and in the scripted tour, with golden images.
- [ ] Removing one of them from the registry makes the completeness test fail.
- [ ] Every public widget type in `pushrod-widgets` is registered or explicitly excluded with a reason.

### Step 142: Layers and invalidation: cache hints, texture memory budget, incremental pipeline

**Issue:** [#113](https://github.com/KenSuenobu/rust-pushrod/issues/113) `pushrod: [1.20] Layers and invalidation: cache hints, texture memory budget, incremental pipeline`

**Delivers:** Decide which widgets get their own GPU texture, cap texture memory, and invalidate layout, paint, and compositing separately.

**Builds on:** step 5, step 47.

**Show on video:**

- [x] Cache hints honored; Auto measurably reduces texture count on the gallery
- [x] Memory budget enforced with eviction
- [x] Moving a widget re-composites without repainting
- [x] Golden images unchanged

### Step 143: Application lifecycle: startup and close-request callbacks

**Issue:** [#26](https://github.com/KenSuenobu/rust-pushrod/issues/26) `pushrod: [1.11] Application lifecycle: startup and close-request callbacks`

**Delivers:** Run code before the first frame; confirm or veto closing the window.

**Builds on:** step 4.

**Show on video:**

- [ ] `on_start` runs once before the first draw
- [ ] `on_close_request` can veto
- [ ] Tests via `Engine::dispatch`

### Step 144: CI: every optional feature and minimal versions

**Issue:** [#459](https://github.com/KenSuenobu/rust-pushrod/issues/459) `pushrod: [7.14] CI: build and test every optional feature, and minimal dependency versions`

**Delivers:** CI builds and tests each optional feature and combination, checks the lowest dependency versions, and builds docs the way docs.rs does.

**Builds on:** step 2.

**Show on video:**

- [ ] The feature jobs pass and are required for merging.
- [ ] The minimal-versions job passes, with any raised requirements noted in the CHANGELOG.
- [ ] The docs build with docs.rs's settings passes.

### Step 145: Miri for the core crate

**Issue:** [#460](https://github.com/KenSuenobu/rust-pushrod/issues/460) `pushrod: [7.15] Run the core crate's tests under Miri`

**Delivers:** The core crate's tests run under Miri in CI.

**Builds on:** step 2, step 63.

**Show on video:**

- [ ] The Miri job passes and is required for merging.
- [ ] Every Miri-ignored test has a reason, and fewer than 10% of the core tests are ignored.

### Step 146: Fuzz and property tests

**Issue:** [#461](https://github.com/KenSuenobu/rust-pushrod/issues/461) `pushrod: [7.16] Fuzz and property tests for form files, resources, masks, validators, and text editing`

**Delivers:** Fuzz targets for form files, resources, masks, and validators, and property tests for text editing.

**Builds on:** step 63, step 64, step 65, step 136.

**Show on video:**

- [ ] Four fuzz targets build, and each runs 10 minutes without a crash.
- [ ] The nightly job uploads crashing inputs as artifacts.
- [ ] The text editing property tests run in normal `cargo test` with a fixed case count.
- [ ] Each crash found during this work is fixed and has a regression test.

### Step 147: Security policy and supply chain

**Issue:** [#462](https://github.com/KenSuenobu/rust-pushrod/issues/462) `pushrod: [7.17] Security policy and supply chain: SECURITY.md, cargo-deny, and Dependabot`

**Delivers:** `SECURITY.md`, `cargo-deny` for advisories and licenses, and Dependabot.

**Builds on:** step 2.

**Show on video:**

- [ ] `SECURITY.md` is in the repository root and linked from the README and the docs site.
- [ ] The `cargo-deny` job passes and is required for merging, with every exception commented in `deny.toml`.
- [ ] Dependabot opens its first update pull requests.

### Step 148: Checkpoint: Pushrod public release: hardened

**Video:** Show the Showcase surviving Win+L, a full-screen switch, and sleep and resume on Windows; a family emoji and an accented name edited in a text field; the soak test, sanitizer, Miri, feature, fuzz, and cargo-deny jobs green in CI; the new Showcase pages; and an application asking to save before it closes.

## Part 8: Pushrod polish: consistent behavior on every platform

Features every application benefits from, all drawn and handled by Pushrod itself so an application looks and behaves the same on every operating system: Pushrod's own pointer shapes, a keyboard-only focus ring, form validation, remembered window and layout state, locale formatting, animation, system preferences, right-to-left layout, gestures, and rendering widgets to images. See the issues filed after the widget survey of 2026-12-08.

### Step 149: Pointer shapes: Pushrod's own pointer set

**Issue:** [#101](https://github.com/KenSuenobu/rust-pushrod/issues/101) `pushrod: [9.9] Pointer shapes: Pushrod's own pointer set, shapes per region, and drag feedback`

**Delivers:** Pushrod draws its own pointer artwork, identical on every system, with shapes per region of a widget, feedback while dragging, busy states, custom shapes, and hiding while typing.

**Status:** done (issue closed). Its video can be a recap of the finished work.

**Builds on:** step 4.

**Mockups:** [9.9-1.png](../mockups/9.9-1.png)

**Show on video:**

- [x] Every shape in the mockup is drawn by Pushrod and looks identical on Linux, macOS, and Windows (golden images of the artwork at 1x and 2x)
- [x] A split view shows column-resize only over its divider, and keeps it while dragging outside the divider
- [x] A text field shows an I-beam over its text and an arrow over its clear button
- [x] Dragging over a target that refuses shows no-drop; over one that accepts, copy or move
- [x] `ui.set_busy(Busy::Wait)` and `Busy::Progress` show the right shapes and restore afterwards
- [x] A custom shape from an image resource appears with its hotspot
- [x] The pointer hides while typing and returns on mouse movement; the setting turns it off
- [x] `PointerStyle::System` uses the platform's cursors instead
- [x] `PointerShapeChanged` is emitted

### Step 150: Keyboard-only focus ring

**Issue:** [#465](https://github.com/KenSuenobu/rust-pushrod/issues/465) `pushrod: [1.31] Keyboard-only focus ring: show the focus outline after keyboard navigation, hide it after mouse clicks`

**Delivers:** The focus outline appears after keyboard navigation and hides after mouse clicks, as on macOS, Windows, and the web.

**Builds on:** step 18, step 117.

**Mockups:** [1.31-1.png](../mockups/1.31-1.png)

**Show on video:**

- [x] Clicking a button gives it focus without an outline
- [x] Pressing Tab shows the outline on the next control; clicking hides it again
- [x] Mnemonics and arrow-key navigation show the outline
- [x] Text fields always show their caret and ring when focused
- [x] `FocusRing::Always` and `Never` work
- [x] Golden images for each case

### Step 151: Form validation

**Issue:** [#466](https://github.com/KenSuenobu/rust-pushrod/issues/466) `pushrod: [6.14] Form validation: field errors, an error summary, and OK only when the form is valid`

**Delivers:** Field error marks and messages, an error summary, and OK only when the form is valid.

**Builds on:** step 38, step 43, step 51, step 63.

**Mockups:** [6.14-1.png](../mockups/6.14-1.png)

**Show on video:**

- [x] Leaving an invalid field marks it and shows its message; typing doesn't
- [x] The summary lists every error; clicking one focuses its field
- [x] OK stays disabled until the form is valid; with the setting off, OK shows the summary and keeps the dialog open
- [x] All six validator kinds work, with translatable messages
- [x] Validators round-trip through form files
- [x] Screen readers hear the error message on the field
- [x] Golden images for each mockup frame

### Step 152: Remember window and layout state

**Issue:** [#467](https://github.com/KenSuenobu/rust-pushrod/issues/467) `pushrod: [1.32] Remember window and layout state: size, position, split positions, column widths, and more`

**Delivers:** Applications reopen as they were left: window, split positions, column widths, tabs, and expanded nodes.

**Builds on:** step 48, step 90, step 91, step 99.

**Show on video:**

- [x] Resizing the window, moving a split divider, widening a column, and choosing a tab are all restored on the next launch
- [x] A window saved on a second display that has since been unplugged opens on the main display
- [x] Widgets with `persist(false)` aren't saved
- [x] Renamed widgets fall back to defaults without errors
- [x] Headless tests cover save, restore, and clamping

### Step 153: Locale formatting and translated built-in text

**Issue:** [#468](https://github.com/KenSuenobu/rust-pushrod/issues/468) `pushrod: [1.33] Locale: number and date formatting, and translations of Pushrod's own text`

**Delivers:** Numbers and dates follow the user's locale, and Pushrod's own text is translated.

**Builds on:** step 13, step 38, step 67.

**Mockups:** [1.33-1.png](../mockups/1.33-1.png)

**Show on video:**

- [x] With `de-DE`, a numeric field shows and accepts `1.234,56`; with `en-US`, `1,234.56`
- [x] Dates follow the locale's order; the first day of the week follows the locale
- [x] Pushrod's own buttons and dialogs appear translated for each shipped language
- [x] An application can override any built-in string
- [x] Changing the locale at run time updates visible text
- [x] Without the `locale` feature, English formats are used and everything still builds

### Step 154: Animation

**Issue:** [#469](https://github.com/KenSuenobu/rust-pushrod/issues/469) `pushrod: [1.34] Animation: move and resize widgets smoothly over time, with easing, and turn it off for reduced motion`

**Delivers:** Smooth position and size changes with easing, off for reduced motion.

**Builds on:** step 22, step 61.

**Mockups:** [1.34-1.png](../mockups/1.34-1.png)

**Show on video:**

- [x] A drawer opens over about 180 ms with ease-out, repainting only the drawer and the area it reveals
- [x] Cancelling stops at the current value
- [x] With reduced motion on, the drawer opens at once and `AnimationFinished` still fires
- [x] Animations stop cleanly when their widget is removed
- [x] The engine sleeps again when no animation is running

### Step 155: Follow system preferences

**Issue:** [#470](https://github.com/KenSuenobu/rust-pushrod/issues/470) `pushrod: [8.3] Follow system preferences: high contrast, reduced motion, text size, and dark mode`

**Delivers:** High contrast, reduced motion, and text size from the operating system, drawn by Pushrod.

**Builds on:** step 19, step 25, step 154.

**Mockups:** [8.3-1.png](../mockups/8.3-1.png)

**Show on video:**

- [x] Turning on high contrast in the OS redraws the application with 2-pixel borders and pure black and white
- [x] Reduced motion stops animations
- [x] A larger system text size enlarges text and forms adjust
- [x] Preferences are read on Linux, macOS, and Windows, and changes apply without restarting
- [x] An application can opt out of each preference
- [x] Dark mode is reported and applied once 8.1 exists

### Step 156: Right-to-left layout

**Issue:** [#471](https://github.com/KenSuenobu/rust-pushrod/issues/471) `pushrod: [5.11] Right-to-left layout: mirror rows, forms, scroll bars, menus, and dialog buttons`

**Delivers:** Forms, menus, scroll bars, and dialogs mirror for right-to-left languages.

**Builds on:** step 13, step 41, step 42, step 43, step 153.

**Mockups:** [5.11-1.png](../mockups/5.11-1.png)

**Show on video:**

- [x] A form in RTL places labels on the right, fields to their left, and the scroll bar on the left
- [x] Menus and submenus open leftward; dialog buttons reverse
- [x] Text fields align text to the right
- [x] Every standard widget has an RTL golden image
- [x] `FromLocale` picks RTL for Arabic and Hebrew locales

### Step 157: Touch and trackpad gestures

**Issue:** [#472](https://github.com/KenSuenobu/rust-pushrod/issues/472) `pushrod: [9.12] Touch and trackpad gestures: pinch, two-finger pan, and kinetic scrolling`

**Delivers:** Pinch, two-finger pan, and kinetic scrolling, the same on every platform.

**Builds on:** step 17, step 45.

**Mockups:** [9.12-1.png](../mockups/9.12-1.png)

**Show on video:**

- [x] Pinching over an image viewer zooms around the pinch center
- [x] Two-finger trackpad scrolling is smooth (fractional), and a flick coasts and slows
- [x] Reduced motion stops coasting
- [x] Gestures work the same on Linux, macOS, and Windows with a touch screen or trackpad
- [x] Gesture events can be recorded and replayed in headless tests

### Step 158: Render a widget to an image

**Issue:** [#473](https://github.com/KenSuenobu/rust-pushrod/issues/473) `pushrod: [1.35] Render a widget to an image`

**Delivers:** Any widget to an image or PNG, with or without a window.

**Builds on:** step 5, step 46.

**Show on video:**

- [x] A form renders to a PNG identical to what is on screen (compared with the golden-image harness)
- [x] Scale 2 doubles the resolution
- [x] Rendering a hidden or off-screen widget works
- [x] Works with the headless backend

### Step 159: Checkpoint: Pushrod polish: consistent behavior on every platform

**Video:** Show Pushrod's pointer shapes over a split view, a table header, and a refused drop; the focus ring appearing only after Tab; a form refusing OK until it is valid; an application reopening exactly as it was left; German and French number and date formats; a drawer animating open and then opening instantly with reduced motion; high contrast from the system; a right-to-left form; pinch to zoom; and a chart exported to PNG.

## Part 9: Chassis M3: form designer

Design surface, palette, drag and drop, selection, snapping, containers, layouts, and undo. Pushrod work and extra widgets this phase needs come first.

### Step 160: Event filters: observe or intercept another widget's events

**Issue:** [#95](https://github.com/KenSuenobu/rust-pushrod/issues/95) `pushrod: [9.3] Event filters: observe or intercept another widget's events`

**Delivers:** Install a filter that sees a widget's (or the whole application's) events first and can stop them.

**Builds on:** step 16.

**Show on video:**

- [x] Widget, subtree, and application filters
- [x] Stop prevents delivery
- [x] Removal works

### Step 161: Drawing modes: live or outline feedback while moving and resizing

**Issue:** [#105](https://github.com/KenSuenobu/rust-pushrod/issues/105) `pushrod: [10.1] Drawing modes: live or outline feedback while moving and resizing`

**Delivers:** Live mode redraws content as things move; outline mode shows only a dotted rectangle until the move ends. Switchable at run time, with a system-wide event.

**Builds on:** step 8, step 17.

**Mockups:** [10.1-1.png](../mockups/10.1-1.png), [10.1-2.png](../mockups/10.1-2.png)

**Show on video:**

- [x] Live, Outline, and Auto modes for drag, resize, divider, and column-width interactions
- [x] Outline mode performs no content repaint until release
- [x] Value controls defer change events and dependent repaints in outline mode
- [x] Auto switches based on measured frame time
- [x] `ui.set_drawing_mode` switches at run time; in-progress interactions finish in their starting mode
- [x] Each change broadcasts `DrawingModeChanged { old, new, reason }`

### Step 162: Flow layout (wrapping rows)

**Issue:** [#121](https://github.com/KenSuenobu/rust-pushrod/issues/121) `pushrod: [5.10] Flow layout (wrapping rows)`

**Delivers:** Children placed left to right, wrapping to the next row when the width runs out.

**Builds on:** step 41.

**Mockups:** [5.10-1.png](../mockups/5.10-1.png)

**Show on video:**

- [x] Reflows on resize
- [x] Height-for-width measurement

### Step 163: Tooltips

**Issue:** [#77](https://github.com/KenSuenobu/rust-pushrod/issues/77) `pushrod: [2.13] Tooltips`

**Delivers:** Short help text shown after the pointer rests on a widget.

**Builds on:** step 22, step 39.

**Mockups:** [2.13-1.png](../mockups/2.13-1.png)

**Show on video:**

- [ ] Appears after the delay and hides correctly
- [ ] Stays inside the window; never under the pointer
- [ ] Emits the corresponding `EngineEvent` (9.10)

### Step 164: Design-mode hooks for Chassis

**Issue:** [#68](https://github.com/KenSuenobu/rust-pushrod/issues/68) `pushrod: [6.9] Design-mode hooks for Chassis`

**Delivers:** Select, move, resize, and edit widgets without triggering their behavior.

**Builds on:** step 61, step 160, step 87, step 50, step 40.

**Show on video:**

- [x] No widget reacts in design mode
- [x] Select/move/resize/reparent, undoable
- [x] Back to run mode restores behavior

### Step 165: Tool palette (grid of tool buttons)

**Issue:** [#42](https://github.com/KenSuenobu/rust-pushrod/issues/42) `extra-widgets: [2.6] Tool palette (grid of tool buttons)`

**Delivers:** A grid of icon buttons with one-of-many selection and optional drag out, for tools, swatches, or components.

**Builds on:** step 101, step 94, step 163, step 162, step 86.

**Mockups:** [xw-2.6-1.png](../mockups/xw-2.6-1.png)

**Show on video:**

- [x] Select, Click, and Drag modes
- [x] Grid and List layouts, group header rows, and tooltips
- [x] Grid reflows with width; keyboard navigation

### Step 166: Breadcrumb bar (path control)

**Issue:** [#256](https://github.com/KenSuenobu/rust-pushrod/issues/256) `extra-widgets: [4.9] Breadcrumb bar (path control)`

**Delivers:** A row of clickable path segments, with a menu of siblings on each separator.

**Builds on:** step 101, step 33, step 93, step 13.

**Mockups:** [xw-4.9-1.png](../mockups/xw-4.9-1.png)

**Show on video:**

- [ ] Clickable segments and sibling menus
- [ ] Overflow collapses into a menu
- [ ] Keyboard navigation

### Step 167: Canvas view (zoomable surface of items)

**Issue:** [#304](https://github.com/KenSuenobu/rust-pushrod/issues/304) `extra-widgets: [4.14] Canvas view (zoomable surface of items)`

**Delivers:** A scrollable, zoomable surface holding positioned items, with selection, rubber band, and moving.

**Builds on:** step 101, step 45, step 17, step 50, step 27.

**Mockups:** [xw-4.14-1.png](../mockups/xw-4.14-1.png)

**Show on video:**

- [x] Pan and zoom around the pointer
- [x] Click, extend, and rubber-band selection; move with snapping
- [x] Widgets and custom-painted items; connectors between items
- [x] Only visible items are painted

### Step 168: Design surface

**Issue:** [#178](https://github.com/KenSuenobu/rust-pushrod/issues/178) `chassis: [3.1] Design surface`

**Delivers:** The open form on a dotted grid, in Pushrod design mode.

**Builds on:** step 108, step 80, step 164, step 64, step 167.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [x] Forms look exactly as at run time
- [x] Widgets don't react in the designer
- [x] Grid size and visibility adjustable

### Step 169: Widget palette

**Issue:** [#179](https://github.com/KenSuenobu/rust-pushrod/issues/179) `chassis: [3.2] Widget palette`

**Delivers:** Every registered widget type, searchable and grouped, including layouts.

**Builds on:** step 106, step 60, step 100, step 165.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [x] All registered types listed and searchable
- [x] A widget library added to the project appears in the palette

### Step 170: Selection, move, and resize

**Issue:** [#180](https://github.com/KenSuenobu/rust-pushrod/issues/180) `chassis: [3.4] Selection, move, and resize`

**Delivers:** Click, Shift+click, marquee; eight handles; keyboard nudge.

**Builds on:** step 168, step 161.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [ ] All gestures work and update the inspector live
- [ ] Multi-selection moves together

### Step 171: Drag and drop placement

**Issue:** [#181](https://github.com/KenSuenobu/rust-pushrod/issues/181) `chassis: [3.3] Drag and drop placement`

**Delivers:** Drag from the palette; outline preview; drop creates and selects.

**Builds on:** step 168, step 169, step 86.

**Mockups:** [chassis-2.png](../mockups/chassis-2.png)

**Show on video:**

- [ ] Outline follows the pointer and snaps; drop creates and selects
- [ ] Escape cancels; one undo removes the widget

### Step 172: Snapping and alignment

**Issue:** [#182](https://github.com/KenSuenobu/rust-pushrod/issues/182) `chassis: [3.5] Snapping and alignment`

**Delivers:** Grid snap, guides to neighbors, align and distribute commands.

**Builds on:** step 170.

**Mockups:** [chassis-2.png](../mockups/chassis-2.png)

**Show on video:**

- [ ] Guides appear when edges or centers line up
- [ ] Align and distribute work on multi-selections

### Step 173: Clipboard and undo

**Issue:** [#183](https://github.com/KenSuenobu/rust-pushrod/issues/183) `chassis: [3.7] Clipboard and undo`

**Delivers:** Cut, copy, paste, duplicate; every designer change undoable.

**Builds on:** step 170, step 87.

**Show on video:**

- [ ] Every change undoes and redoes exactly
- [ ] Pasted widgets get unique names

### Step 174: Containers, z-order, and tab order

**Issue:** [#184](https://github.com/KenSuenobu/rust-pushrod/issues/184) `chassis: [3.6] Containers, z-order, and tab order`

**Delivers:** Drop into group boxes and containers; bring forward and back; set the Tab order.

**Builds on:** step 170, step 18, step 30, step 45.

**Show on video:**

- [ ] Moving a group box moves its children
- [ ] Tab order edits persist to the resource file

### Step 175: Layout managers in the designer

**Issue:** [#185](https://github.com/KenSuenobu/rust-pushrod/issues/185) `chassis: [3.8] Layout managers in the designer`

**Delivers:** Insert widgets into Column, Row, Form, and Grid layouts; spacers; breadcrumb; live resize.

**Builds on:** step 171, step 170, step 41, step 42, step 43, step 166.

**Mockups:** [chassis-layout-1.png](../mockups/chassis-layout-1.png), [chassis-layout-2.png](../mockups/chassis-layout-2.png), [chassis-layout-3.png](../mockups/chassis-layout-3.png), [chassis-layout-4.png](../mockups/chassis-layout-4.png), [chassis-layout-5.png](../mockups/chassis-layout-5.png), [chassis-layout-6.png](../mockups/chassis-layout-6.png)

**Show on video:**

- [ ] The contact dialog can be built entirely with layouts, as in the layout mockups
- [ ] Resizing in the designer matches the running application
- [ ] Reordering by drag, and undo, work inside layouts
- [ ] Breadcrumb and Escape select parents

### Step 176: Checkpoint: Chassis M3: form designer complete

**Video:** Build the contact dialog by dragging widgets, then again with layouts; resize it live.

## Part 10: Chassis M4: inspector, events, and code

Property inspector, events menu and indicators, handler creation, and the code view. Pushrod work and extra widgets this phase needs come first.

### Step 177: Choice button: pop-up list and click-to-cycle modes

**Issue:** [#44](https://github.com/KenSuenobu/rust-pushrod/issues/44) `pushrod: [3.6] Choice button: pop-up list and click-to-cycle modes`

**Delivers:** Pick one of several options compactly, as a pop-up list or a click-to-cycle button.

**Builds on:** step 40, step 39, step 11.

**Mockups:** [3.6-1.png](../mockups/3.6-1.png), [3.6-2.png](../mockups/3.6-2.png)

**Show on video:**

- [ ] Popup opens over the current item; selects by mouse/keyboard
- [ ] Cycle mode advances and reverses
- [ ] Parts are retrievable and modifiable as described

### Step 178: Context menus

**Issue:** [#88](https://github.com/KenSuenobu/rust-pushrod/issues/88) `pushrod: [2.19] Context menus`

**Delivers:** Right-click (or long-press) pop-up menus for a widget.

**Builds on:** step 17, step 93.

**Mockups:** [2.19-1.png](../mockups/2.19-1.png)

**Show on video:**

- [ ] Opens on secondary click, long-press, and Menu key
- [ ] Dynamic menus via callback

### Step 179: Text field context menu

**Issue:** [#443](https://github.com/KenSuenobu/rust-pushrod/issues/443) `pushrod: [2.26] Text field context menu: Cut, Copy, Paste, Delete, Select All`

**Delivers:** Right-click a text field for Cut, Copy, Paste, Delete, and Select All, with Cut and Copy disabled while masked.

**Builds on:** step 128, step 129, step 131, step 178.

**Mockups:** [2.26-1.png](../mockups/2.26-1.png)

**Show on video:**

- [x] Right-clicking a selection in a normal field opens the menu at the pointer; Copy puts the selection on the system clipboard.
- [x] In a masked field, Cut and Copy are disabled; Paste and Select All work.
- [x] Paste is disabled when the clipboard holds no text, and opening the menu reads no clipboard contents (checked with the headless backend's read counter).
- [x] Shortcuts show Cmd on macOS and Ctrl elsewhere.
- [x] `context_menu(false)` opens nothing.
- [x] Goldens for both menus in the mockup.

### Step 180: Chassis: Code editor crate and editing core

**Issue:** [#142](https://github.com/KenSuenobu/rust-pushrod/issues/142) `pushrod: [11.1] Chassis: Code editor crate and editing core`

**Delivers:** Create `chassis-code-editor` with its text buffer, cursor and selection model, and edit commands, independent of drawing.

**Builds on:** step 1, step 100.

**Show on video:**

- [x] Edits, moves, and selections covered by unit tests, including multi-byte characters
- [x] A 100,000-line file opens and edits without noticeable delay
- [x] Core has no dependency on drawing or the backend

### Step 181: Chassis: Code editor view: gutter, visible-line rendering, caret

**Issue:** [#143](https://github.com/KenSuenobu/rust-pushrod/issues/143) `pushrod: [11.2] Chassis: Code editor view: gutter, visible-line rendering, caret`

**Delivers:** The `CodeEditor` widget: draws line numbers, the visible lines, the current line, and the caret, and scrolls through files of any length.

**Builds on:** step 180, step 45, step 25, step 48, step 142, step 14, step 13.

**Mockups:** [11.2-1.png](../mockups/11.2-1.png)

**Show on video:**

- [x] Smooth scrolling through a 5,000-line file
- [x] Typing repaints only the edited line
- [x] Sharp at 1x and 2x (1.10)
- [x] Line numbers and current-line band as in the mockup

### Step 182: Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods

**Issue:** [#144](https://github.com/KenSuenobu/rust-pushrod/issues/144) `pushrod: [11.3] Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods`

**Delivers:** Editing with the keyboard and mouse the way users expect from a code editor.

**Builds on:** step 181, step 17, step 58, step 85, step 18.

**Mockups:** [11.3-1.png](../mockups/11.3-1.png)

**Show on video:**

- [x] Every listed key and gesture works
- [x] Composition text from an input method appears inline
- [x] `TextChanged` and `SelectionChanged` carry the changed range

### Step 183: Chassis: Code editor undo and redo

**Issue:** [#145](https://github.com/KenSuenobu/rust-pushrod/issues/145) `pushrod: [11.4] Chassis: Code editor undo and redo`

**Delivers:** Undo and redo every edit, with consecutive typing grouped into one step.

**Builds on:** step 87, step 180.

**Show on video:**

- [x] Typing a word and undoing removes the whole word
- [x] Undo restores the previous selection
- [x] Chassis edits undo as one step

### Step 184: Chassis: Code editor syntax highlighting with tree-sitter

**Issue:** [#146](https://github.com/KenSuenobu/rust-pushrod/issues/146) `pushrod: [11.5] Chassis: Code editor syntax highlighting with tree-sitter`

**Delivers:** Highlight code incrementally as it is edited, with a small, flat color scheme.

**Builds on:** step 181.

**Mockups:** [11.5-1.png](../mockups/11.5-1.png)

**Show on video:**

- [x] Highlighting stays correct while typing inside strings and comments
- [x] Editing re-parses incrementally, not the whole file
- [x] Rust highlighted out of the box; other languages registrable

### Step 185: Chassis: Code editor API for the Chassis designer

**Issue:** [#149](https://github.com/KenSuenobu/rust-pushrod/issues/149) `pushrod: [11.8] Chassis: Code editor API for the Chassis designer`

**Delivers:** Let Chassis insert, find, and protect generated code: double-click a control and land in its event handler.

**Builds on:** step 184, step 183.

**Mockups:** [11.8-1.png](../mockups/11.8-1.png)

**Show on video:**

- [x] Double-click flow from the mockup works end to end in an example
- [x] Guarded ranges refuse edits and track surrounding edits
- [x] Generated insertions undo as one step

### Step 186: Drag value (numeric scrubber)

**Issue:** [#302](https://github.com/KenSuenobu/rust-pushrod/issues/302) `extra-widgets: [2.9] Drag value (numeric scrubber)`

**Delivers:** A compact number that changes as you drag it sideways, and becomes a text field when clicked.

**Builds on:** step 101, step 38, step 17, step 149.

**Mockups:** [xw-2.9-1.png](../mockups/xw-2.9-1.png)

**Show on video:**

- [ ] Drag changes the value with fine and coarse modifiers
- [ ] Click to type; Escape cancels
- [ ] Range, decimals, prefix, and suffix

### Step 187: Property grid (name and value inspector)

**Issue:** [#255](https://github.com/KenSuenobu/rust-pushrod/issues/255) `extra-widgets: [4.5] Property grid (name and value inspector)`

**Delivers:** Categorized name/value rows with an editor per value type.

**Builds on:** step 101, step 61, step 43, step 38, step 34, step 177, step 92.

**Mockups:** [xw-4.5-1.png](../mockups/xw-4.5-1.png)

**Show on video:**

- [ ] Categories, divider, and changed-from-default marking
- [ ] Typed editors and custom editors by kind
- [ ] Works from Pushrod property introspection and from any source

### Step 188: Inspector drawer

**Issue:** [#186](https://github.com/KenSuenobu/rust-pushrod/issues/186) `chassis: [4.1] Inspector drawer`

**Delivers:** Identity header and Properties/Events tabs for the selection.

**Builds on:** step 106, step 103.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [ ] Follows the selection in the designer and the caret's handler in the code view
- [ ] Collapses and restores

### Step 189: Property grid

**Issue:** [#187](https://github.com/KenSuenobu/rust-pushrod/issues/187) `chassis: [4.2] Property grid`

**Delivers:** Every property from introspection, grouped and labeled.

**Builds on:** step 188, step 61, step 43, step 187.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png), [chassis-layout-4.png](../mockups/chassis-layout-4.png)

**Show on video:**

- [ ] Any registered widget's properties appear, including third-party widgets
- [ ] Changes show in the designer immediately and undo
- [ ] Layout settings for the selection's parent layout appear in an "In <layout>" section

### Step 190: Typed property editors

**Issue:** [#188](https://github.com/KenSuenobu/rust-pushrod/issues/188) `chassis: [4.3] Typed property editors`

**Delivers:** Text, number, check, choice, color, font, string-resource, and image editors.

**Builds on:** step 189, step 112, step 113, step 38, step 34, step 177, step 25, step 186.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [ ] Each kind has its editor; invalid values can't be applied
- [ ] Behavior flags appear as grouped check boxes
- [ ] Text and images can reference resources by ID

### Step 191: Code view

**Issue:** [#189](https://github.com/KenSuenobu/rust-pushrod/issues/189) `chassis: [5.4] Code view`

**Delivers:** The Code tab: the form's handler file in the Chassis code editor.

**Builds on:** step 108, step 181, step 182, step 185.

**Mockups:** [chassis-4.png](../mockups/chassis-4.png)

**Show on video:**

- [ ] Guarded lines can't be edited; bodies can
- [ ] Caret in a handler selects its widget

### Step 192: Create and open handlers

**Issue:** [#190](https://github.com/KenSuenobu/rust-pushrod/issues/190) `chassis: [5.3] Create and open handlers`

**Delivers:** Choosing an event (or double-clicking a widget) creates or opens its handler.

**Builds on:** step 191, step 80, step 79, step 185.

**Mockups:** [chassis-3.png](../mockups/chassis-3.png), [chassis-4.png](../mockups/chassis-4.png)

**Show on video:**

- [ ] Existing handlers open; missing ones are created once, never duplicated
- [ ] New stubs compile immediately
- [ ] Undo removes the stub and its wiring

### Step 193: Names and IDs

**Issue:** [#191](https://github.com/KenSuenobu/rust-pushrod/issues/191) `chassis: [4.4] Names and IDs`

**Delivers:** Validated, unique Rust identifiers; renames carried into constants and handlers.

**Builds on:** step 189, step 192, step 68, step 185.

**Show on video:**

- [ ] Invalid or duplicate names refused with a message
- [ ] Renaming renames handlers and the project still builds

### Step 194: Events context menu

**Issue:** [#192](https://github.com/KenSuenobu/rust-pushrod/issues/192) `chassis: [5.1] Events context menu`

**Delivers:** Right-click lists the widget's events, with a dot where code exists.

**Builds on:** step 192, step 79, step 178.

**Mockups:** [chassis-3.png](../mockups/chassis-3.png)

**Show on video:**

- [ ] Lists exactly the widget's events, default first
- [ ] Dots and handler names reflect the code file
- [ ] Choosing an event opens or creates its handler

### Step 195: Inspector Events tab

**Issue:** [#193](https://github.com/KenSuenobu/rust-pushrod/issues/193) `chassis: [5.2] Inspector Events tab`

**Delivers:** Every event with its handler name or "add..."; count on the tab.

**Builds on:** step 188, step 192, step 79.

**Mockups:** [chassis-4.png](../mockups/chassis-4.png)

**Show on video:**

- [ ] Matches the context menu's information
- [ ] Count updates as handlers are added and removed

### Step 196: Code indicator on the design surface

**Issue:** [#194](https://github.com/KenSuenobu/rust-pushrod/issues/194) `chassis: [5.5] Code indicator on the design surface`

**Delivers:** Corner mark on widgets that have handlers.

**Builds on:** step 168, step 80.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [ ] Appears and disappears as handlers are added and removed

### Step 197: Keep handlers in sync

**Issue:** [#195](https://github.com/KenSuenobu/rust-pushrod/issues/195) `chassis: [5.6] Keep handlers in sync`

**Delivers:** Renames, deletions, and orphaned handlers.

**Builds on:** step 192, step 82.

**Show on video:**

- [ ] Renames update handler names and wiring
- [ ] Deleting a widget never silently deletes code

### Step 322: Fix: design surface canvas is black when Chassis opens

**Issue:** [#582](https://github.com/KenSuenobu/rust-pushrod/issues/582) `chassis: Design surface canvas is black when Chassis opens` (*pulled forward*)

**Delivers:** On launch, the Designer canvas draws its gray background, dotted grid, and form, as the mockup shows.

**Builds on:** step 197.

**Mockups:** [chassis-1.png](../mockups/chassis-1.png)

**Show on video:**

- [x] Launching Chassis shows the gray canvas, grid, and form, with no interaction needed first

### Step 323: Fix: design surface context menu opens at the bottom of the window, full width

**Issue:** [#583](https://github.com/KenSuenobu/rust-pushrod/issues/583) `chassis: Design surface context menu opens at the bottom of the window, full width` (*pulled forward*)

**Delivers:** The widget context menu opens at the pointer, sized to its items, without changing the window layout or moving the status bar.

**Builds on:** step 194, step 322.

**Show on video:**

- [x] Right-clicking a widget opens the menu at the pointer
- [x] The status bar and window layout stay put while the menu is open

### Step 198: Checkpoint: Chassis M4: inspector, events, and code complete

**Video:** Select widgets, edit properties, right-click for events, create handlers, and write code in the Code tab.

## Part 11: Chassis M5: build, run, and release (MVP)

Build and run from Chassis, CI, documentation, and the sample project. Completes the Chassis MVP. Pushrod work and extra widgets this phase needs come first.

### Step 199: Log view (append-only output)

**Issue:** [#303](https://github.com/KenSuenobu/rust-pushrod/issues/303) `extra-widgets: [4.13] Log view (append-only output)`

**Delivers:** A read-only, scrolling view of lines that follows the newest line, for build output and logs.

**Builds on:** step 101, step 45, step 13, step 44.

**Mockups:** [xw-4.13-1.png](../mockups/xw-4.13-1.png)

**Show on video:**

- [x] Appending 100,000 lines stays responsive; old lines trimmed
- [x] Follows the tail unless the user scrolled up
- [x] Select and copy; levels marked without relying on color

### Step 200: Build and run

**Issue:** [#196](https://github.com/KenSuenobu/rust-pushrod/issues/196) `chassis: [6.2] Build and run`

**Delivers:** Run (F5) builds with Cargo and launches the application; output panel.

**Builds on:** step 109, step 81, step 199.

**Show on video:**

- [x] F5 builds and launches the app
- [x] Build output visible; failures reported

### Step 201: CI and golden screenshots

**Issue:** [#197](https://github.com/KenSuenobu/rust-pushrod/issues/197) `chassis: [7.1] CI and golden screenshots`

**Delivers:** Build, test, and compare Chassis's own screens with goldens.

**Builds on:** step 105, step 46, step 23.

**Show on video:**

- [x] Core tests from M1 onward
- [x] Golden images for designer, events menu, and code view

### Step 202: Chassis documentation

**Issue:** [#198](https://github.com/KenSuenobu/rust-pushrod/issues/198) `chassis: [7.2] Chassis documentation`

**Delivers:** A Chassis section on the docs site with a start-to-finish tutorial.

**Builds on:** step 200, step 3.

**Show on video:**

- [x] All pages published with screenshots from Chassis itself
- [x] Tutorial reproduces one page of the sample project (the Showcase)

### Step 203: Sample project: the Pushrod Showcase, rebuilt in Chassis

**Issue:** [#199](https://github.com/KenSuenobu/rust-pushrod/issues/199) `chassis: [7.3] Sample project: the Pushrod Showcase, rebuilt in Chassis`

**Delivers:** The Pushrod Showcase, designed in Chassis: every page a form, resizable, with fictional data only.

**Builds on:** step 200, step 83.

**Show on video:**

- [x] Opens, builds and runs from Chassis (F5) and in CI
- [x] Every page of the hand-written Showcase, matching its golden screenshots
- [x] Resizes from minimum size to full screen without overlap or clipping
- [x] The tutorial builds one of its pages end to end

### Step 204: Checkpoint: Chassis MVP released

**Video:** Press F5: the Pushrod Showcase, built in Chassis, builds and runs. Publish the Chassis MVP.

## Part 12: Chassis example projects

Example projects built with Chassis once it reaches the MVP: small, complete applications that exercise its features and that anyone can build and test against.

### Step 205: Hello, Chassis

**Issue:** [#208](https://github.com/KenSuenobu/rust-pushrod/issues/208) `chassis: [8.1] Hello, Chassis`

**Delivers:** The smallest Chassis application: one form, a label, and a button that counts clicks.

**Builds on:** step 200, step 83, step 201, step 33, step 51.

**Mockups:** [chassis-example-hello-1.png](../mockups/chassis-example-hello-1.png)

**Show on video:**

- [x] Created and maintained in Chassis (no hand-edited generated code)
- [x] CI regenerates with `chassis generate`, builds, and runs a scripted test through `Engine::dispatch` on the headless backend
- [ ] Golden screenshots match the mockup
- [x] README lists the Chassis and Pushrod features it exercises

### Step 206: Temperature converter

**Issue:** [#209](https://github.com/KenSuenobu/rust-pushrod/issues/209) `chassis: [8.2] Temperature converter`

**Delivers:** Two linked fields that convert between Celsius and Fahrenheit as you type.

**Builds on:** step 200, step 83, step 201, step 38, step 37, step 43.

**Mockups:** [chassis-example-temperature-1.png](../mockups/chassis-example-temperature-1.png)

**Show on video:**

- [x] Created and maintained in Chassis (no hand-edited generated code)
- [x] CI regenerates with `chassis generate`, builds, and runs a scripted test through `Engine::dispatch` on the headless backend
- [x] Golden screenshots match the mockup
- [x] README lists the Chassis and Pushrod features it exercises

### Step 207: Tip calculator

**Issue:** [#210](https://github.com/KenSuenobu/rust-pushrod/issues/210) `chassis: [8.3] Tip calculator`

**Delivers:** Enter a bill, pick a tip percentage, and split it between people.

**Builds on:** step 200, step 83, step 201, step 35, step 37, step 30, step 42.

**Mockups:** [chassis-example-tip-calculator-1.png](../mockups/chassis-example-tip-calculator-1.png)

**Show on video:**

- [x] Created and maintained in Chassis (no hand-edited generated code)
- [x] CI regenerates with `chassis generate`, builds, and runs a scripted test through `Engine::dispatch` on the headless backend
- [ ] Golden screenshots match the mockup
- [x] README lists the Chassis and Pushrod features it exercises

### Step 208: Settings dialog

**Issue:** [#211](https://github.com/KenSuenobu/rust-pushrod/issues/211) `chassis: [8.4] Settings dialog`

**Delivers:** A classic preferences dialog with OK, Cancel, and Apply.

**Builds on:** step 200, step 83, step 201, step 51, step 33, step 34, step 35, step 30.

**Mockups:** [chassis-example-settings-dialog-1.png](../mockups/chassis-example-settings-dialog-1.png)

**Show on video:**

- [x] Created and maintained in Chassis (no hand-edited generated code)
- [x] CI regenerates with `chassis generate`, builds, and runs a scripted test through `Engine::dispatch` on the headless backend
- [ ] Golden screenshots match the mockup
- [x] README lists the Chassis and Pushrod features it exercises

### Step 209: Image viewer

**Issue:** [#212](https://github.com/KenSuenobu/rust-pushrod/issues/212) `chassis: [8.5] Image viewer`

**Delivers:** Browse a set of pictures stored in the resource file.

**Builds on:** step 200, step 83, step 201, step 31, step 45, step 69.

**Mockups:** [chassis-example-image-viewer-1.png](../mockups/chassis-example-image-viewer-1.png)

**Show on video:**

- [x] Created and maintained in Chassis (no hand-edited generated code)
- [x] CI regenerates with `chassis generate`, builds, and runs a scripted test through `Engine::dispatch` on the headless backend
- [ ] Golden screenshots match the mockup
- [x] README lists the Chassis and Pushrod features it exercises

### Step 210: Stopwatch

**Issue:** [#213](https://github.com/KenSuenobu/rust-pushrod/issues/213) `chassis: [8.6] Stopwatch`

**Delivers:** Start, stop, lap, and reset, with a progress bar for the current minute.

**Builds on:** step 200, step 83, step 201, step 22, step 36.

**Mockups:** [chassis-example-stopwatch-1.png](../mockups/chassis-example-stopwatch-1.png)

**Show on video:**

- [x] Created and maintained in Chassis (no hand-edited generated code)
- [x] CI regenerates with `chassis generate`, builds, and runs a scripted test through `Engine::dispatch` on the headless backend
- [ ] Golden screenshots match the mockup
- [x] README lists the Chassis and Pushrod features it exercises

### Step 211: Quiz

**Issue:** [#214](https://github.com/KenSuenobu/rust-pushrod/issues/214) `chassis: [8.7] Quiz`

**Delivers:** A short multiple-choice quiz whose questions live in the resource file.

**Builds on:** step 200, step 83, step 201, step 35, step 36, step 52, step 69.

**Mockups:** [chassis-example-quiz-1.png](../mockups/chassis-example-quiz-1.png)

**Show on video:**

- [x] Created and maintained in Chassis (no hand-edited generated code)
- [x] CI regenerates with `chassis generate`, builds, and runs a scripted test through `Engine::dispatch` on the headless backend
- [ ] Golden screenshots match the mockup
- [x] README lists the Chassis and Pushrod features it exercises

### Step 212: Dice roller

**Issue:** [#215](https://github.com/KenSuenobu/rust-pushrod/issues/215) `chassis: [8.8] Dice roller`

**Delivers:** Roll one to four dice and keep a running total.

**Builds on:** step 200, step 83, step 201, step 97, step 37, step 42, step 69.

**Mockups:** [chassis-example-dice-1.png](../mockups/chassis-example-dice-1.png)

**Show on video:**

- [x] Created and maintained in Chassis (no hand-edited generated code)
- [x] CI regenerates with `chassis generate`, builds, and runs a scripted test through `Engine::dispatch` on the headless backend
- [ ] Golden screenshots match the mockup
- [x] README lists the Chassis and Pushrod features it exercises

### Step 213: Checkpoint: All example projects built

**Video:** Tour the eight examples; show each one's CI test and golden screenshots.

## Part 13: Chassis v2

The second release: settings, menu editor, form preview, multi-selection, error list, templates, packaging, code intelligence, localization, form inheritance, bindings, project search, multiple windows, accessibility checks, source control, and more build targets, and an AI assistant through MCP. Pushrod work and extra widgets it needs come first.

### Step 214: Property bindings: keep two properties in sync

**Issue:** [#98](https://github.com/KenSuenobu/rust-pushrod/issues/98) `pushrod: [9.6] Property bindings: keep two properties in sync`

**Delivers:** Bind a source widget property to a target property, one-way or two-way, with optional conversion.

**Builds on:** step 61.

**Show on video:**

- [x] One-way and two-way bindings with transforms
- [x] No infinite loops
- [x] Unbind

### Step 215: Multi-line text area

**Issue:** [#87](https://github.com/KenSuenobu/rust-pushrod/issues/87) `pushrod: [2.18] Multi-line text area`

**Delivers:** Multi-line plain-text editing with scrolling, selection, clipboard, and undo.

**Builds on:** step 38, step 14, step 45.

**Mockups:** [2.18-1.png](../mockups/2.18-1.png)

**Show on video:**

- [x] Editing, selection, clipboard, undo
- [x] Smooth with 10,000 lines

#### RAD ease: the Visual Basic and Delphi feel (pulled forward, 2026-12-20)

From [Chassis v3 Epic 22](ROADMAP_CHASSIS_V3.md#epic-22-rad-ease-the-visual-basic-and-delphi-feel). The 60-second test comes first: what it finds is fixed before the rest of v2. Step 331 (common actions) comes after step 235, which it needs.

### Step 324: The 60-second test: from a new project to a running click in under a minute

**Issue:** [#621](https://github.com/KenSuenobu/rust-pushrod/issues/621) `chassis: [22.1] The 60-second test: from a new project to a running click in under a minute`

**Delivers:** A timed, scripted walkthrough of the Visual Basic loop, checked in CI, with every friction it finds filed and fixed.

**Builds on:** step 200, step 205, step 164.

**Show on video:**

- [x] The loop is written down as the test on the docs site
- [x] The UI test runs in CI and reports the time of each stage
- [x] The user's steps take under 60 seconds; build time is reported separately
- [x] Every friction found is filed as an issue and listed

### Step 325: Image list and a bundled icon set

**Issue:** [#622](https://github.com/KenSuenobu/rust-pushrod/issues/622) `pushrod: [22.2] Image list and a bundled icon set`

**Delivers:** A non-visual image list resource that buttons, menus, toolbars, lists and trees take icons from by name, and a permissively licensed icon set bundled with Pushrod.

**Builds on:** step 31, step 67, step 69.

**Show on video:**

- [x] An image list loads from the resource file and supplies icons by name to buttons, menus, toolbars, lists and trees
- [x] The icon set's license is included and passes `cargo-deny`
- [x] Icons follow the text color in light, dark and disabled states
- [x] A Showcase page lists every icon by name

### Step 326: Icon picker in the inspector

**Issue:** [#623](https://github.com/KenSuenobu/rust-pushrod/issues/623) `chassis: [22.3] Icon picker in the inspector`

**Delivers:** Choose an icon for a button, menu item or toolbar item from the bundled set or the project's image lists, with search, in the inspector.

**Builds on:** step 325, step 190.

**Show on video:**

- [ ] Picking an icon sets the property and shows it on the design surface
- [ ] Search finds icons by name
- [ ] Only the icons used are added to the project's image list
- [ ] The picker matches its mockup

### Step 327: `#[derive(Form)]`: a form from a Rust struct

**Issue:** [#625](https://github.com/KenSuenobu/rust-pushrod/issues/625) `pushrod: [22.5] `#[derive(Form)]`: a form from a Rust struct`

**Delivers:** Derive an edit form from a struct: a labelled field per member chosen from its type, validation from the type, and two-way binding to the value.

**Builds on:** step 151.

**Show on video:**

- [x] A struct with text, number, bool, enum and optional members gets a working edit form with one derive
- [x] Edits update the value; invalid input shows field errors and keeps OK disabled
- [x] Unsupported types fail at compile time with a clear message
- [x] Example and documentation page published

### Step 328: New form from a struct

**Issue:** [#626](https://github.com/KenSuenobu/rust-pushrod/issues/626) `chassis: [22.6] New form from a struct`

**Delivers:** File → New form from struct… lists the project's structs and lays out an editable form for the one chosen, the designer's version of `#[derive(Form)]`.

**Builds on:** step 327, step 168.

**Show on video:**

- [x] A struct in the project becomes an editable form in two clicks
- [x] The form builds, runs and edits the struct's value
- [x] Unsupported members are listed and skipped
- [x] The dialog matches its mockup

### Step 329: Handler recipes in the Code tab

**Issue:** [#627](https://github.com/KenSuenobu/rust-pushrod/issues/627) `chassis: [22.7] Handler recipes in the Code tab`

**Delivers:** A searchable library of task-sized handler recipes (open a file and load it, fill a list, start a timer, confirm before closing), inserted with the widget names filled in.

**Builds on:** step 191.

**Show on video:**

- [x] A recipe inserts compiling code with the form's widget names filled in
- [x] Search finds recipes by words in the title and explanation
- [x] The first set of about 20 recipes builds in CI against a test form
- [x] The recipes browser matches its mockup

### Step 330: Sample data at design time

**Issue:** [#628](https://github.com/KenSuenobu/rust-pushrod/issues/628) `chassis: [22.8] Sample data at design time`

**Delivers:** Lists, tables and trees show rows in the designer from a sample-data file, so a form looks real while it is designed; live rows from a data source follow when data-aware binding (14.4) exists.

**Builds on:** step 189, step 168.

**Show on video:**

- [x] A table shows rows from a sample-data file in the designer
- [x] Generated sample data is fictional and passes `scripts/check_sample_data.py`
- [x] Sample data isn't shipped in the built application unless chosen
- [x] The inspector setting matches its mockup

### Step 332: The Showcase in the browser: an experimental WebAssembly build

**Issue:** [#629](https://github.com/KenSuenobu/rust-pushrod/issues/629) `pushrod: [22.9] The Showcase in the browser: an experimental WebAssembly build`

**Delivers:** Build the Pushrod Showcase for the web with SDL through Emscripten, so anyone can try Pushrod in a browser tab; experimental, and documented as such.

**Builds on:** step 78.

**Show on video:**

- [ ] The Showcase builds for the web in CI
- [ ] It runs in current Chrome, Firefox and Safari, with the differences listed on its pages
- [ ] No change to the public API (`cargo semver-checks` passes)

### Step 333: Try Pushrod in your browser: the web Showcase on the docs site

**Issue:** [#630](https://github.com/KenSuenobu/rust-pushrod/issues/630) `pushrod: [22.10] Try Pushrod in your browser: the web Showcase on the docs site`

**Delivers:** Publish the web Showcase (22.9) on the documentation site, link it from the README, and keep it current with each release.

**Builds on:** step 332, step 3.

**Show on video:**

- [ ] The web Showcase is published with the docs site from the release tag
- [ ] The README and docs home link to it
- [ ] The experimental note and install link are on the page

### Step 216: Link label

**Issue:** [#126](https://github.com/KenSuenobu/rust-pushrod/issues/126) `pushrod: [2.22] Link label`

**Delivers:** Clickable text that looks like a link and opens a URL or runs a callback.

**Builds on:** step 18, step 11.

**Mockups:** [2.22-1.png](../mockups/2.22-1.png)

**Show on video:**

- [x] Click, Return, and Space activate
- [x] URL targets open the system browser unless the callback cancels
- [x] Hover cursor and focus outline

### Step 217: Multiple windows: separate OS windows, each with its own engine

**Issue:** [#82](https://github.com/KenSuenobu/rust-pushrod/issues/82) `pushrod: [1.16] Multiple windows: separate OS windows, each with its own engine`

**Delivers:** Open additional operating-system windows (dialogs, palettes, inspectors), each driven by its own engine instance and widget tree.

**Builds on:** step 4.

**Show on video:**

- [x] Two OS windows, each with its own engine and widget tree, render and receive input independently
- [x] Shared application state; callbacks can open, find, and close other windows
- [x] Closing one window doesn't end the application unless it's the last
- [x] Works in both callback and event-loop styles

### Step 218: Bind actions by name from form files

**Issue:** [#67](https://github.com/KenSuenobu/rust-pushrod/issues/67) `pushrod: [6.8] Bind actions by name from form files`

**Delivers:** Form files name the action a control triggers; applications register handlers by name.

**Builds on:** step 64, step 85.

**Show on video:**

- [x] Actions bind at load time
- [x] Missing actions reported

### Step 220: SDL3 backend (pushrod-sdl3)

**Issue:** [#135](https://github.com/KenSuenobu/rust-pushrod/issues/135) `pushrod: [10.5] SDL3 backend (pushrod-sdl3)`

**Delivers:** A second backend crate on SDL3, a drop-in replacement for pushrod-sdl2.

**Builds on:** step 23, step 46, step 129, step 130, step 132, step 133.

**Show on video:**

- [x] The gallery and reference application run on SDL3 unchanged
- [x] Golden images match the SDL2 backend
- [x] pushrod-sdl2 keeps working; applications choose either
- [x] Text input parity: a password field on SDL3 starts text input with the password type
- [ ] No input method composes or shows candidates in it: check by hand on Windows, macOS and Linux with a Japanese input method
- [x] The text input audit's headless tests (#438, #439, #441, #442) pass on both backends
- [x] The IME guide has an SDL2 vs SDL3 table for password fields

### Step 221: Rich text view (formatted, read-only)

**Issue:** [#308](https://github.com/KenSuenobu/rust-pushrod/issues/308) `extra-widgets: [4.15] Rich text view (formatted, read-only)`

**Effort:** L

**Delivers:** Read-only formatted text: headings, bold and italic, lists, code, and links, from Markdown or styled spans.

**Builds on:** step 101, step 13, step 21, step 45, step 216.

**Mockups:** [xw-4.15-1.png](../mockups/xw-4.15-1.png)

**Show on video:**

- [x] Headings, emphasis, lists, code, rules, and links render and wrap
- [x] Select and copy
- [x] Links emit an event or open in the browser

### Step 222: Workspace settings

**Issue:** [#200](https://github.com/KenSuenobu/rust-pushrod/issues/200) `chassis: [1.5] Workspace settings`

**Effort:** S

**Delivers:** Remember window size, pane widths, open forms, and recent projects.

**Builds on:** step 106, step 109.

**Show on video:**

- [ ] Restarting restores the layout and reopens the last project
- [ ] Recent projects in the File menu

### Step 223: Menu editor

**Issue:** [#201](https://github.com/KenSuenobu/rust-pushrod/issues/201) `chassis: [2.7] Menu editor`

**Effort:** L

**Delivers:** Design menu bars and context menus stored in the resource file.

**Builds on:** step 110, step 67, step 218, step 93.

**Show on video:**

- [ ] Create, nest, reorder menu items
- [ ] Items bind to actions by name
- [ ] Menus load at run time by ID

### Step 224: Form preview

**Issue:** [#202](https://github.com/KenSuenobu/rust-pushrod/issues/202) `chassis: [3.9] Form preview`

**Effort:** M

**Delivers:** Run the form live inside Chassis without building.

**Builds on:** step 168, step 217.

**Show on video:**

- [ ] Preview behaves like the running form except for handlers
- [ ] Tab order and resizing can be tested

### Step 225: Multiple selection editing

**Issue:** [#203](https://github.com/KenSuenobu/rust-pushrod/issues/203) `chassis: [4.5] Multiple selection editing`

**Effort:** M

**Delivers:** Edit the properties several selected widgets share.

**Builds on:** step 189.

**Show on video:**

- [ ] Shared properties shown; differing values blank
- [ ] One edit applies to all, undoable in one step

### Step 226: Error list

**Issue:** [#204](https://github.com/KenSuenobu/rust-pushrod/issues/204) `chassis: [6.3] Error list`

**Effort:** M

**Delivers:** Compiler errors listed and linked to the code view.

**Builds on:** step 200, step 191.

**Show on video:**

- [ ] Errors listed and navigable
- [ ] Handler errors marked in the events list

### Step 227: Project templates

**Issue:** [#205](https://github.com/KenSuenobu/rust-pushrod/issues/205) `chassis: [6.4] Project templates`

**Effort:** S

**Delivers:** Start from an empty app, a dialog app, or the contacts sample.

**Builds on:** step 109.

**Show on video:**

- [x] Each template builds and runs unchanged

### Step 500: A custom check with no function must not pass

**Issue:** [#977](https://github.com/KenSuenobu/rust-pushrod/issues/977) `pushrod: [6.15] A custom check with no function must not pass`

**Effort:** M

**Delivers:** A form's custom check with nothing behind it stops the build, or refuses to open the form, instead of accepting every value. From [decision 1](decisions/0001-the-form-describes-rust-decides.md).

**Builds on:** #466 (done). Build it right after step 480.

**Show on video:**

- [x] A custom check with no function never accepts a value
- [x] The error names the form, the field and the check
- [x] In Chassis, a missing function stops the build
- [x] A form file saved by Pushrod 1.0 still loads

### Step 228: Packaging and releases

**Issue:** [#206](https://github.com/KenSuenobu/rust-pushrod/issues/206) `chassis: [7.4] Packaging and releases`

**Effort:** M

**Delivers:** `cargo install pushrod-chassis` and downloadable builds.

**Builds on:** step 201, step 202, step 55, step 49.

**Show on video:**

- [x] `cargo install pushrod-chassis` works (the crate is `pushrod-chassis`; the name `chassis` belongs to another crate on crates.io)
- [x] Release builds start on a clean machine

### Step 229: Find in project

**Issue:** [#216](https://github.com/KenSuenobu/rust-pushrod/issues/216) `chassis: [1.6] Find in project`

**Effort:** M

**Delivers:** Search forms, widget names and properties, resources, and code from one place.

**Builds on:** step 80, step 191, step 89.

**Show on video:**

- [x] One search covers forms, resources, and code
- [x] Every result navigates to its source

### Step 230: Multiple windows per project

**Issue:** [#217](https://github.com/KenSuenobu/rust-pushrod/issues/217) `chassis: [1.7] Multiple windows per project`

**Effort:** L

**Delivers:** Design applications with several windows, each its own form, and choose which opens first.

**Builds on:** step 109, step 82, step 217.

**Show on video:**

- [x] A project with two windows builds and runs both
- [x] Startup window configurable

### Step 231: Localization

**Issue:** [#218](https://github.com/KenSuenobu/rust-pushrod/issues/218) `chassis: [2.9] Localization`

**Effort:** L

**Delivers:** String tables per language, a language switch in the designer, and missing-translation reports.

**Builds on:** step 112, step 67.

**Show on video:**

- [x] Strings editable per language
- [x] Designer previews any language
- [x] Missing translations listed

### Step 232: Source control status

**Issue:** [#219](https://github.com/KenSuenobu/rust-pushrod/issues/219) `chassis: [2.10] Source control status`

**Effort:** M

**Delivers:** Show which forms, resources, and code files have changed since the last commit.

**Builds on:** step 110.

**Show on video:**

- [ ] Changed and new items marked
- [ ] Branch shown in the status bar
- [ ] No effect outside Git repositories

### Step 233: Visual form inheritance

**Issue:** [#220](https://github.com/KenSuenobu/rust-pushrod/issues/220) `chassis: [3.10] Visual form inheritance`

**Effort:** XL

**Delivers:** Base a form on another form and override only what differs.

**Builds on:** step 175, step 80, step 67.

**Show on video:**

- [ ] Derived forms update when the base changes
- [ ] Overrides survive base changes
- [ ] Inherited widgets visibly marked

### Step 234: Accessibility and usability checks

**Issue:** [#221](https://github.com/KenSuenobu/rust-pushrod/issues/221) `chassis: [3.11] Accessibility and usability checks`

**Effort:** M

**Delivers:** Warn about missing labels, Tab order gaps, mnemonic conflicts, and tiny click targets.

**Builds on:** step 174, step 83, step 62, step 59.

**Show on video:**

- [x] Each check detects its problem on a test form
- [x] Problems navigate to the widget
- [x] `chassis check` reports them

### Step 501: First deprecation, and a check that every deprecation has a date

**Issue:** [#989](https://github.com/KenSuenobu/rust-pushrod/issues/989) `pushrod: [6.16] First deprecation: missing_check_message, and a check that every deprecation has a date`

**Effort:** S

**Delivers:** `missing_check_message` is deprecated with the date of its removal, and CI refuses a deprecation without one. From [decision 4](decisions/0004-deprecate-wait-six-months-remove.md).

**Builds on:** step 500. Build it right after step 234.

**Show on video:**

- [x] A program that uses the function compiles with a warning that names the date
- [x] A deprecation without a date fails the check

### Step 235: Data bindings in the inspector

**Issue:** [#222](https://github.com/KenSuenobu/rust-pushrod/issues/222) `chassis: [4.6] Data bindings in the inspector`

**Effort:** L

**Delivers:** Bind a widget property to another property or to application state in the inspector; Chassis writes the line of Rust.

**Builds on:** step 189, step 214.

**Show on video:**

- [ ] A slider-to-label binding works with no code typed
- [ ] The form file is the same before and after adding a binding
- [ ] Bound properties are marked in the inspector, also after the project is opened again; renaming either widget keeps the binding, or stops the build

### Step 331: Common actions chosen in the inspector, written as Rust

**Issue:** [#624](https://github.com/KenSuenobu/rust-pushrod/issues/624) `chassis: [22.4] Common actions chosen in the inspector, written as Rust`

**Effort:** L

**Delivers:** Give an event a common action from a short list (show a form, close, show a message, set a property, run an action); Chassis writes readable Rust for it.

**Builds on:** step 218, step 235, step 195.

**Show on video:**

- [ ] A button opens a second form, and another closes it, with no code typed
- [ ] The form file is the same before and after choosing an action: the action is only in the Rust
- [ ] The handler is working, commented Rust, and choosing another action replaces it unless it was edited
- [ ] Handlers that Chassis wrote and handlers that someone edited are told apart in the Events tab

### Step 236: Code intelligence with rust-analyzer

**Issue:** [#223](https://github.com/KenSuenobu/rust-pushrod/issues/223) `chassis: [5.8] Code intelligence with rust-analyzer`

**Effort:** XL

**Delivers:** Completion, hover, signature help, and inline errors in the Code tab, through the Language Server Protocol.

**Builds on:** step 191, step 185.

**Show on video:**

- [x] Completion and hover work in handler files
- [x] Errors appear inline while typing
- [x] Chassis works when rust-analyzer is absent

### Step 429: Editor themes in the Code tab

**Issue:** [#887](https://github.com/KenSuenobu/rust-pushrod/issues/887) `chassis: [5.9] Editor themes in the Code tab`

**Effort:** M

**Delivers:** Choose the Code tab editor's colors from View ▸ Editor Theme: Light (today's colors, the default), Dark, High contrast, or a standard theme from VS Code (Dark+, Light+, Monokai, Solarized Dark, Solarized Light) or IntelliJ (Darcula, IntelliJ Light), covering syntax colors, background, gutter, selection, caret, and find matches, and remembered between sessions.

**Builds on:** step 191, step 184, step 185. Added 2026-12-21, after the numbering was fixed, so it keeps the next free number.

**Show on video:**

- [x] View ▸ Editor Theme switches the Code tab between every built-in theme, and every open Code tab changes at once
- [ ] Dark+, Light+, Monokai, Solarized Dark, Solarized Light, Darcula and IntelliJ Light show the same Rust file in the same colors as their source editor (side-by-side screenshots)
- [x] Light reproduces today's colors (the code editor goldens don't change)
- [x] The chosen theme is restored after restarting Chassis, and nothing is written to the project
- [ ] Text, line numbers, selection and find matches meet WCAG AA contrast in Light, Dark and High contrast; the editor-derived themes keep their source colors, and any that fall short are marked in the menu
- [x] The origin and license of each editor-derived theme are recorded in the third-party notices
- [ ] The menu and each theme match their mockups

### Step 237: Backend choice: SDL2 or SDL3

**Issue:** [#224](https://github.com/KenSuenobu/rust-pushrod/issues/224) `chassis: [6.6] Backend choice: SDL2 or SDL3`

**Effort:** S

**Delivers:** Choose the project's backend, SDL2 or SDL3, next to Run; Chassis sets the Cargo feature.

**Builds on:** step 200, step 220.

**Show on video:**

- [ ] Switching between SDL2 and SDL3 changes the backend feature and the next build uses it
- [ ] The choice is saved with the project and shown next to Run
- [ ] SDL3 is shown as unavailable, with the reason, until Pushrod's SDL3 backend exists

### Step 238: Command catalog: every designer command by name, with typed arguments

**Issue:** [#312](https://github.com/KenSuenobu/rust-pushrod/issues/312) `chassis: [9.1] Command catalog: every designer command by name, with typed arguments`

**Effort:** L

**Delivers:** Each designer command gets a stable name, typed arguments, a description, and a JSON schema, and can be run without the mouse or menus.

**Status:** done (issue closed). Its video can be a recap of the finished work.

**Builds on:** step 107, step 171, step 189, step 60, step 61.

**Show on video:**

- [x] Every designer command is in the catalog with a name, argument schema, and description
- [x] `run` validates, executes through undo, and reports what changed
- [x] Readable errors with suggestions for near misses
- [x] A group of commands undoes as one step

### Step 239: MCP server inside Chassis

**Issue:** [#313](https://github.com/KenSuenobu/rust-pushrod/issues/313) `chassis: [9.2] MCP server inside Chassis`

**Effort:** L

**Delivers:** Chassis listens for MCP clients on this computer only, behind a token, when the user turns it on.

**Status:** done (issue closed). Its video can be a recap of the finished work.

**Builds on:** step 238, step 12.

**Mockups:** [chassis-assistant-2.png](../mockups/chassis-assistant-2.png)

**Show on video:**

- [x] Off by default; with default settings, listens on localhost only and rejects requests without the token
- [x] Tool calls run on the UI thread and never block painting
- [x] Works with Streamable HTTP and stdio
- [x] Turning it off disconnects clients at once

### Step 240: Assistant tools: read the project

**Issue:** [#314](https://github.com/KenSuenobu/rust-pushrod/issues/314) `chassis: [9.3] Assistant tools: read the project`

**Effort:** M

**Delivers:** Tools that let an assistant look: the project, forms, widget types and their properties, the selection, resources, and build errors.

**Builds on:** step 239, step 60, step 61.

**Show on video:**

- [ ] Every tool returns valid, compact JSON for the sample project
- [ ] `describe_widget_type` covers every registered type, including extra widgets
- [ ] Large forms can be read by subtree
- [ ] No read tool changes anything

### Step 241: Assistant tools: edit forms and resources

**Issue:** [#315](https://github.com/KenSuenobu/rust-pushrod/issues/315) `chassis: [9.4] Assistant tools: edit forms and resources`

**Effort:** L

**Delivers:** Tools that create forms, add, move, and delete widgets, set properties and layout, and edit resources, each validated and undoable.

**Builds on:** step 240.

**Show on video:**

- [ ] Each write tool validates, applies through undo, and reports the result
- [ ] `apply_form` builds a complete form in one call, or changes nothing if invalid
- [ ] One assistant turn is one undo step
- [ ] Transcript tests run in CI without a model

### Step 242: Assistant tools: events, handler code, and builds

**Issue:** [#316](https://github.com/KenSuenobu/rust-pushrod/issues/316) `chassis: [9.5] Assistant tools: events, handler code, and builds`

**Effort:** M

**Delivers:** Tools to list a widget's events, read and write a handler's code, build the project, and read the errors.

**Builds on:** step 240, step 191, step 200.

**Show on video:**

- [ ] A handler can be created, read, and replaced through tools
- [ ] `build` returns structured errors tied to handlers
- [ ] Outside edits to handler files are picked up
- [ ] The API summary is generated from the code, not hand-written

### Step 243: Assistant tool: a picture of the form

**Issue:** [#317](https://github.com/KenSuenobu/rust-pushrod/issues/317) `chassis: [9.6] Assistant tool: a picture of the form`

**Effort:** S

**Delivers:** A tool that returns an image of a form, so the assistant can see what it built.

**Builds on:** step 239, step 224, step 46.

**Show on video:**

- [ ] Returns a PNG that matches the designer
- [ ] Optional name labels
- [ ] Size limited and configurable

### Step 244: Assistant activity, review mode, and safety

**Issue:** [#318](https://github.com/KenSuenobu/rust-pushrod/issues/318) `chassis: [9.7] Assistant activity, review mode, and safety`

**Effort:** L

**Delivers:** Chassis shows when an assistant is connected and what it changed, and can hold its changes as a preview to apply or discard.

**Builds on:** step 241, step 242, step 103, step 199.

**Mockups:** [chassis-assistant-1.png](../mockups/chassis-assistant-1.png), [chassis-assistant-3.png](../mockups/chassis-assistant-3.png)

**Show on video:**

- [ ] Indicator visible whenever a client is connected
- [ ] Every assistant change is listed and individually undoable
- [ ] Review mode previews, then applies or discards as one step
- [ ] Stop works mid-turn; with default settings destructive actions confirm and nothing outside the project is reachable

### Step 245: Connect dialog and assistant guide

**Issue:** [#319](https://github.com/KenSuenobu/rust-pushrod/issues/319) `chassis: [9.8] Connect dialog and assistant guide`

**Effort:** M

**Delivers:** A dialog with the address, token, and ready-to-paste setup for common clients, and a guide page with a worked example.

**Builds on:** step 239.

**Mockups:** [chassis-assistant-2.png](../mockups/chassis-assistant-2.png)

**Show on video:**

- [x] Copyable setup for Claude Code, the Claude desktop app, and generic clients
- [x] Test confirms a connection
- [x] Guide reproduces on the sample project
- [x] Privacy statement in the dialog and the guide

### Step 246: Assistant settings: every check is configurable

**Issue:** [#322](https://github.com/KenSuenobu/rust-pushrod/issues/322) `chassis: [9.10] Assistant settings: every check is configurable`

**Effort:** M

**Delivers:** One settings page where each assistant check, confirmation, and limit can be turned on, off, or adjusted, with safe defaults.

**Builds on:** step 244, step 43.

**Mockups:** [chassis-assistant-5.png](../mockups/chassis-assistant-5.png)

**Show on video:**

- [x] Every check, confirmation, and limit in 9.2 to 9.7 is read from the policy; none is hard-coded
- [x] Defaults are the safe values in the table; Restore defaults works
- [x] Lowering a protection is marked and asks, stating the consequence
- [x] Project settings can tighten but never loosen the user's settings
- [x] Each setting has a test showing the tools obey it

### Step 247: Assistant drawer: chat inside Chassis

**Issue:** [#320](https://github.com/KenSuenobu/rust-pushrod/issues/320) `chassis: [9.9] Assistant drawer: chat inside Chassis`

**Effort:** L

**Delivers:** A chat panel in Chassis that talks to a model directly and uses the same tools, for people who want one window.

**Builds on:** step 244, step 246, step 12, step 215, step 221, step 103.

**Mockups:** [chassis-assistant-4.png](../mockups/chassis-assistant-4.png)

**Show on video:**

- [x] Chat requests build and edit forms through the same tools as MCP clients
- [x] Streaming replies; the interface never blocks
- [x] Key stored in the system keychain; nothing sent without one
- [x] Provider trait with the Claude API implemented

### Step 248: File chooser: optional native chooser on Windows and macOS, Pushrod's everywhere else

**Issue:** [#488](https://github.com/KenSuenobu/rust-pushrod/issues/488) `pushrod: [2.27] File chooser: optional native chooser on Windows and macOS, Pushrod's everywhere else`

**Effort:** M

**Delivers:** An opt-in native Open and Save dialog on Windows and macOS. The Pushrod chooser stays the default, and Linux and other systems always use it.

**Builds on:** step 220.

**Show on video:**

- [ ] The default style shows the Pushrod chooser on every platform
- [ ] `NativeWhereAvailable` shows the system dialogs on Windows and macOS with the same filters and results
- [ ] `NativeWhereAvailable` still shows the Pushrod chooser on Linux

### Step 249: Project setting: file chooser (Pushrod, or native on Windows and macOS)

**Issue:** [#489](https://github.com/KenSuenobu/rust-pushrod/issues/489) `chassis: [6.7] Project setting: file chooser (Pushrod, or native on Windows and macOS)`

**Effort:** S

**Delivers:** A project setting that picks the file chooser style and regenerates the start-up code.

**Builds on:** step 248.

**Show on video:**

- [ ] Switching the setting regenerates start-up code without touching user code
- [ ] Run shows the chosen chooser on Windows and macOS, and Pushrod's on Linux

### Step 250: Package apps as Flatpak with justified filesystem permissions

**Issue:** [#490](https://github.com/KenSuenobu/rust-pushrod/issues/490) `chassis: [7.5] Package apps as Flatpak with justified filesystem permissions`

**Effort:** M

**Delivers:** Package → Flatpak, with a filesystem permission chosen and justified in the project settings, so Pushrod's chooser can see the user's files.

**Builds on:** step 228, step 249.

**Show on video:**

- [ ] A sample project builds a Flatpak that installs and runs on Ubuntu and Fedora
- [ ] The Pushrod chooser opens files in the home folder with the default permission
- [ ] Choosing no filesystem access warns when the project opens or saves files

#### Form importers (Chassis v4 Epic 27, added 2026-12-22)

Open Visual Basic, Delphi, Lazarus and GEM forms in Chassis. They need only the finished form designer, so they ship with v2. From [the Chassis v4 roadmap](ROADMAP_CHASSIS_V4.md#epic-27-bring-what-you-have-899).

### Step 430: Import forms: the shared part

**Issue:** [#927](https://github.com/KenSuenobu/rust-pushrod/issues/927) `chassis: [27.1] Import forms: the shared part`

**Effort:** M

**Delivers:** File > Import Form…, a common model for imported forms, and a report of what came across.

**Builds on:** None.

**Show on video:**

- [x] Everything in the original is in the form or in the report
- [x] Import is one undo step
- [x] Damaged files give a message, never a crash

### Step 431: Import Visual Basic forms

**Issue:** [#928](https://github.com/KenSuenobu/rust-pushrod/issues/928) `chassis: [27.2] Import Visual Basic forms`

**Effort:** M

**Delivers:** Read VB 3 to 6 `.frm` files: controls, menus, properties, pictures and event names.

**Builds on:** step 430 (27.1).

**Show on video:**

- [x] Five freely licensed sample forms import and look right beside the original
- [x] Every event procedure has a handler with its Basic as a comment
- [x] Missing `.frx` files are reported, not fatal

### Step 432: Import Delphi and Lazarus forms

**Issue:** [#929](https://github.com/KenSuenobu/rust-pushrod/issues/929) `chassis: [27.3] Import Delphi and Lazarus forms`

**Effort:** M

**Delivers:** Read `.dfm` and `.lfm` files, text and binary, with their components and event names.

**Builds on:** step 430 (27.1).

**Show on video:**

- [x] Text and binary files give the same form
- [x] Aligned panels resize as in the original
- [x] Five sample forms import and look right

### Step 433: Import GEM resource files

**Issue:** [#931](https://github.com/KenSuenobu/rust-pushrod/issues/931) `chassis: [27.5] Import GEM resource files`

**Effort:** S

**Delivers:** Read Atari and PC GEM `.rsc` files: dialogs, menus, icons and alerts, with names from their header file.

**Builds on:** step 430 (27.1).

**Show on video:**

- [ ] A dialog made with Interface imports with its radio groups and default button
- [x] Names come from the header file when present
- [x] Both byte orders work

#### Competitive readiness (Pushrod Epic 13, added 2026-12-20)

Prove Pushrod's case in public before v2 ships: the conformance table, the survey task, and published benchmarks.

### Step 353: Platform conformance, tested and published

**Issue:** [#796](https://github.com/KenSuenobu/rust-pushrod/issues/796) `pushrod: [13.1] Platform conformance, tested and published`

**Effort:** L

**Delivers:** A table of what Pushrod supports on each platform (screen readers, input methods, high-DPI, right-to-left, Wayland, X11), each cell backed by a test in CI.

**Builds on:** Pushrod 1.0 (step 164).

**Show on video:**

- [ ] The table is generated from tests in CI
- [ ] Every "yes" links to a test or a dated hand check
- [ ] A deliberate regression shows in the pull request

### Step 354: The survey task: Pushrod's answer to the standard Rust GUI comparison

**Issue:** [#797](https://github.com/KenSuenobu/rust-pushrod/issues/797) `pushrod: [13.2] The survey task: Pushrod's answer to the standard Rust GUI comparison`

**Effort:** M

**Delivers:** Build the small app that Rust GUI surveys use to compare libraries, in Pushrod and in Chassis, and publish the result.

**Builds on:** step 353.

**Show on video:**

- [ ] The example passes each of the survey's checks
- [ ] The page and the listing are published

### Step 355: Published benchmarks against egui, iced and Slint

**Issue:** [#801](https://github.com/KenSuenobu/rust-pushrod/issues/801) `pushrod: [13.6] Published benchmarks against egui, iced and Slint`

**Effort:** L

**Delivers:** The same small app in each library, measured for startup time, memory, binary size and frame time, in CI, with results published.

**Builds on:** step 354.

**Show on video:**

- [ ] All four apps build and run in CI
- [ ] The page shows each measure with method and versions
- [ ] Results regenerate on each release

### Step 251: Checkpoint: Chassis v2 released

**Video:** Run the 60-second test, show the conformance table and the benchmark results, open a Visual Basic form and a GEM dialog, then show the v2 features, including switching a project between the SDL2 and SDL3 backends, the file chooser setting, and a Flatpak build.

#### Chassis in the browser (Chassis on the web, epic 30, added 2026-12-22)

Right after Chassis v2 is released: the desktop program, compiled for the web, so anyone can try it from a link. From [the Chassis on the web roadmap](ROADMAP_CHASSIS_WEB.md#work-order); the rest of it is Part 18.

### Step 480: Project storage behind one interface

**Pulled forward:** build this next, before the rest of Chassis v2. It touches most files that read or write a project, so later steps are built on it. Run it alone.

**Issue:** [#957](https://github.com/KenSuenobu/rust-pushrod/issues/957) `chassis: [30.1] Project storage behind one interface`

**Effort:** M

**Delivers:** Chassis reads and writes projects through one storage interface: a folder on disk today, memory or a browser tomorrow.

**Builds on:** None.

**Show on video:**

- [x] Every existing test passes with `FolderStorage`
- [x] The project tests also run on `MemoryStorage`
- [x] A project survives a trip through a zip unchanged, and a hostile zip is refused

### Step 481: Build Chassis for the browser

**Issue:** [#958](https://github.com/KenSuenobu/rust-pushrod/issues/958) `chassis: [30.2] Build Chassis for the browser`

**Effort:** M

**Delivers:** Chassis compiled to WebAssembly, with the parts a browser can't do left out politely.

**Builds on:** Step 480 (30.1).

**Show on video:**

- [x] The 60-second test's design steps work in Chrome, Firefox and Safari
- [x] The same project gives byte-for-byte the same generated code as on the desktop
- [x] A CI job builds it, and the download size is reported

### Step 482: Keep projects in the browser

**Issue:** [#959](https://github.com/KenSuenobu/rust-pushrod/issues/959) `chassis: [30.3] Keep projects in the browser`

**Effort:** M

**Delivers:** Projects are saved in the browser as you work, and come and go as zip files.

**Builds on:** Step 481 (30.2).

**Show on video:**

- [x] Closing and reopening the tab brings back the project
- [x] A downloaded project builds and runs on a computer with no changes
- [ ] The network log shows no project data leaving the page

### Step 483: Browser manners: keys, files, clipboard and touch

**Issue:** [#960](https://github.com/KenSuenobu/rust-pushrod/issues/960) `chassis: [30.4] Browser manners: keys, files, clipboard and touch`

**Effort:** S

**Delivers:** Make Chassis feel right inside a browser tab.

**Builds on:** Step 481 (30.2).

**Show on video:**

- [ ] No Chassis command is lost to a browser shortcut
- [ ] Text copies in both directions in the three browsers
- [ ] The page reports its limits honestly

### Step 484: Try Chassis page

**Issue:** [#962](https://github.com/KenSuenobu/rust-pushrod/issues/962) `chassis: [30.6] Try Chassis page`

**Effort:** S

**Delivers:** A page on the documentation site that opens Chassis in one click, with a small project ready.

**Builds on:** Step 482 (30.3), step 483 (30.4).

**Show on video:**

- [ ] From the link to a movable button in under 30 seconds on an ordinary connection
- [x] It updates itself with each release
- [x] The README links to it

### Step 485: Checkpoint: Chassis on the web W1: Chassis in the browser

**Video:** Click the Try Chassis link in a clean browser, design a form, download the project, and build it on a computer.

## Part 14: Extra widgets 1 and 2 (the pushrod-extra-widgets MVP)

The rest of the `pushrod-extra-widgets` crate's first two milestones: the popover and gallery, then everyday controls, pickers, lists, panels, and dialogs. Pushrod work these need comes first.

### Step 252: Stack layout (one child visible at a time)

**Issue:** [#120](https://github.com/KenSuenobu/rust-pushrod/issues/120) `pushrod: [5.9] Stack layout (one child visible at a time)`

**Effort:** S

**Delivers:** Children occupy the same area; one is shown at a time (pages, wizards, tab contents).

**Builds on:** step 41.

**Show on video:**

- [x] Switching pages hides others and keeps their state
- [x] Size policy: largest or current

### Step 253: Spin box

**Issue:** [#49](https://github.com/KenSuenobu/rust-pushrod/issues/49) `pushrod: [4.2] Spin box`

**Delivers:** Numeric field with up/down arrows, range, and step.

**Builds on:** step 40, step 38, step 32.

**Mockups:** [4.2-1.png](../mockups/4.2-1.png)

**Show on video:**

- [ ] Arrows, keys, wheel adjust within range
- [ ] Typed values clamp
- [ ] Parts are retrievable and modifiable as described

### Step 254: Combo box

**Issue:** [#53](https://github.com/KenSuenobu/rust-pushrod/issues/53) `pushrod: [4.6] Combo box`

**Delivers:** Text field with a drop-down list of suggestions.

**Builds on:** step 40, step 38, step 39, step 89.

**Mockups:** [4.6-1.png](../mockups/4.6-1.png)

**Show on video:**

- [x] Typing filters; arrow opens; choosing fills
- [x] Parts are retrievable and modifiable as described

### Step 255: Extra widgets gallery example

**Issue:** [#253](https://github.com/KenSuenobu/rust-pushrod/issues/253) `extra-widgets: [1.2] Extra widgets gallery example`

**Delivers:** A runnable gallery showing every extra widget, used for golden screenshots.

**Builds on:** step 101, step 46, step 15, step 90.

**Mockups:** [xw-1.2-1.png](../mockups/xw-1.2-1.png)

**Show on video:**

- [x] Gallery runs and shows every widget built so far
- [ ] Golden images captured in CI
- [x] Contributing guide says new widgets must be added to the gallery

### Step 256: Menu button and split button

**Issue:** [#258](https://github.com/KenSuenobu/rust-pushrod/issues/258) `extra-widgets: [2.1] Menu button and split button`

**Effort:** M

**Delivers:** A button that opens a menu, and a button with a separate arrow part that opens one.

**Builds on:** step 101, step 33, step 93, step 85.

**Mockups:** [xw-2.1-1.png](../mockups/xw-2.1-1.png)

**Show on video:**

- [ ] Menu button opens its menu by click, Space, and Alt+Down
- [ ] Split button: main part runs the default action, arrow part opens the menu
- [ ] Menu items are actions with shortcuts and enabled state

### Step 257: Segmented control

**Issue:** [#50](https://github.com/KenSuenobu/rust-pushrod/issues/50) `extra-widgets: [2.2] Segmented control`

**Effort:** M

**Delivers:** A row of joined buttons: pick one, or toggle several.

**Builds on:** step 101, step 33, step 35, step 19.

**Mockups:** [xw-2.2-1.png](../mockups/xw-2.2-1.png)

**Show on video:**

- [ ] One and Many modes
- [ ] Per-segment disabled state, text, and icons
- [ ] Keyboard navigation and selection

### Step 258: Stepper (up and down arrows)

**Issue:** [#259](https://github.com/KenSuenobu/rust-pushrod/issues/259) `extra-widgets: [2.3] Stepper (up and down arrows)`

**Effort:** S

**Delivers:** A pair of small up/down arrows that step a value, attachable to any field.

**Builds on:** step 101, step 32, step 22, step 17, step 214.

**Mockups:** [xw-2.3-1.png](../mockups/xw-2.3-1.png)

**Show on video:**

- [ ] Click steps; holding repeats with a delay
- [ ] Limits disable the matching arrow unless wrapping
- [ ] Buddy binding keeps another widget in step

### Step 259: Dial (rotary knob)

**Issue:** [#127](https://github.com/KenSuenobu/rust-pushrod/issues/127) `extra-widgets: [2.4] Dial (rotary knob)`

**Effort:** M

**Delivers:** A round control turned by dragging, the wheel, or the keyboard, for values like volume, pan, or angle.

**Builds on:** step 101, step 11, step 17.

**Mockups:** [xw-2.4-1.png](../mockups/xw-2.4-1.png)

**Show on video:**

- [ ] Drag, wheel, and keys change the value within range
- [ ] Wrapping mode for angles
- [ ] Notches and optional value text

### Step 260: Level indicator (meter)

**Issue:** [#54](https://github.com/KenSuenobu/rust-pushrod/issues/54) `extra-widgets: [2.5] Level indicator (meter)`

**Effort:** S

**Delivers:** A bar showing a level against warning and critical thresholds, continuous or in discrete segments.

**Builds on:** step 101, step 6, step 19, step 17.

**Mockups:** [xw-2.5-1.png](../mockups/xw-2.5-1.png)

**Show on video:**

- [ ] Continuous and discrete styles
- [ ] Warning and critical thresholds visible without color
- [ ] Optional text and editable mode

### Step 261: Range slider (two thumbs)

**Issue:** [#306](https://github.com/KenSuenobu/rust-pushrod/issues/306) `extra-widgets: [2.10] Range slider (two thumbs)`

**Effort:** M

**Delivers:** A slider with two thumbs selecting a lower and an upper value.

**Builds on:** step 101, step 37, step 17.

**Mockups:** [xw-2.10-1.png](../mockups/xw-2.10-1.png)

**Show on video:**

- [ ] Two thumbs that cannot cross
- [ ] Dragging the span moves both
- [ ] Keyboard control of each thumb

### Step 262: Calendar (month view)

**Issue:** [#260](https://github.com/KenSuenobu/rust-pushrod/issues/260) `extra-widgets: [3.1] Calendar (month view)`

**Effort:** M

**Delivers:** A month grid for choosing a day or a range of days, usable on its own or in the date picker.

**Builds on:** step 101, step 32, step 17, step 18.

**Mockups:** [xw-3.1-1.png](../mockups/xw-3.1-1.png)

**Show on video:**

- [ ] Single and range selection
- [ ] Min/max limits and marked days
- [ ] Keyboard navigation by day and month

### Step 263: Date picker

**Issue:** [#91](https://github.com/KenSuenobu/rust-pushrod/issues/91) `extra-widgets: [3.2] Date picker`

**Effort:** M

**Delivers:** A date field with a drop-down month calendar.

**Builds on:** step 102, step 262, step 38, step 32.

**Mockups:** [xw-3.2-1.png](../mockups/xw-3.2-1.png)

**Show on video:**

- [ ] Typed and chosen dates stay in step
- [ ] Min/max enforced
- [ ] Up/Down steps the date part under the caret

### Step 264: Time field and date-time field

**Issue:** [#261](https://github.com/KenSuenobu/rust-pushrod/issues/261) `extra-widgets: [3.3] Time field and date-time field`

**Effort:** M

**Delivers:** A time entry with steppable parts, and a combined date-and-time field.

**Builds on:** step 258, step 263, step 38.

**Mockups:** [xw-3.3-1.png](../mockups/xw-3.3-1.png)

**Show on video:**

- [ ] Part-by-part editing with keys and stepper
- [ ] 12- and 24-hour formats
- [ ] Date-time field keeps one combined value

### Step 265: Color well and color picker

**Issue:** [#46](https://github.com/KenSuenobu/rust-pushrod/issues/46) `extra-widgets: [3.4] Color well and color picker`

**Effort:** L

**Delivers:** A swatch button that opens a color picker with swatches, sliders, and a hex field.

**Builds on:** step 102, step 165, step 37, step 38, step 86.

**Mockups:** [xw-3.4-1.png](../mockups/xw-3.4-1.png)

**Show on video:**

- [ ] Swatches, recent colors, RGB and HSV sliders, hex field
- [ ] Popover and inline use
- [ ] Drag a color between wells

### Step 266: Font chooser

**Issue:** [#129](https://github.com/KenSuenobu/rust-pushrod/issues/129) `extra-widgets: [3.5] Font chooser`

**Effort:** M

**Delivers:** A font button that opens a chooser with family, style, size, and a preview.

**Builds on:** step 102, step 89, step 25, step 38, step 51.

**Mockups:** [xw-3.5-1.png](../mockups/xw-3.5-1.png)

**Show on video:**

- [ ] Family, style, and size lists with filtering
- [ ] Preview text editable
- [ ] Popover and dialog use

### Step 267: Path field (file or folder with Browse)

**Issue:** [#262](https://github.com/KenSuenobu/rust-pushrod/issues/262) `extra-widgets: [3.6] Path field (file or folder with Browse)`

**Effort:** S

**Delivers:** A text field for a file or folder path, with a Browse button and drop support.

**Builds on:** step 101, step 38, step 98, step 86.

**Mockups:** [xw-3.6-1.png](../mockups/xw-3.6-1.png)

**Show on video:**

- [x] Browse opens the chooser at the current path
- [x] Typed, browsed, and dropped paths
- [x] Missing-path mark when required

### Step 268: Token field (tags in a field)

**Issue:** [#307](https://github.com/KenSuenobu/rust-pushrod/issues/307) `extra-widgets: [3.10] Token field (tags in a field)`

**Effort:** L

**Delivers:** A text field whose entries become removable tokens, with optional suggestions.

**Builds on:** step 102, step 38, step 162, step 89.

**Mockups:** [xw-3.10-1.png](../mockups/xw-3.10-1.png)

**Show on video:**

- [x] Tokens created by Return, Tab, and separators; removed by x and Backspace
- [x] Wraps to more lines as tokens are added
- [x] Suggestions, validation, and uniqueness

### Step 269: Tree view (outline)

**Issue:** [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55) `extra-widgets: [4.1] Tree view (outline)`

**Effort:** L

**Delivers:** A hierarchical list with expand/collapse triangles, backed by a tree data source.

**Builds on:** step 101, step 89, step 91, step 45, step 86.

**Mockups:** [xw-4.1-1.png](../mockups/xw-4.1-1.png)

**Show on video:**

- [x] Expand and collapse by mouse and keyboard
- [x] Lazy children from a data source
- [x] Optional columns and drag to reparent

### Step 270: Check list

**Issue:** [#263](https://github.com/KenSuenobu/rust-pushrod/issues/263) `extra-widgets: [4.6] Check list`

**Effort:** S

**Delivers:** A list with a check box on every row, separate from the selection.

**Builds on:** step 101, step 89, step 34.

**Mockups:** [xw-4.6-1.png](../mockups/xw-4.6-1.png)

**Show on video:**

- [x] Check state independent of selection
- [x] Space toggles the selected rows
- [x] Check-all header with mixed state

### Step 271: Editable list (add, remove, reorder)

**Issue:** [#264](https://github.com/KenSuenobu/rust-pushrod/issues/264) `extra-widgets: [4.7] Editable list (add, remove, reorder)`

**Effort:** M

**Delivers:** A list with + and - buttons underneath, in-place editing, and reordering.

**Builds on:** step 101, step 89, step 32, step 38, step 86.

**Mockups:** [xw-4.7-1.png](../mockups/xw-4.7-1.png)

**Show on video:**

- [x] Add, remove, edit, and reorder
- [x] Validation and uniqueness
- [x] Buttons disabled when not applicable

### Step 272: Accordion (one section open at a time)

**Issue:** [#265](https://github.com/KenSuenobu/rust-pushrod/issues/265) `extra-widgets: [5.2] Accordion (one section open at a time)`

**Effort:** S

**Delivers:** A stack of titled sections where opening one closes the others.

**Builds on:** step 101, step 92, step 42.

**Mockups:** [xw-5.2-1.png](../mockups/xw-5.2-1.png)

**Show on video:**

- [x] Opening one closes the others (or multiple mode)
- [x] Open section fills the height
- [x] Keyboard navigation between headers

### Step 273: Sidebar (navigation list)

**Issue:** [#266](https://github.com/KenSuenobu/rust-pushrod/issues/266) `extra-widgets: [5.3] Sidebar (navigation list)`

**Effort:** M

**Delivers:** A list of sections with icons and headings that switches the page beside it.

**Builds on:** step 101, step 89, step 252.

**Mockups:** [xw-5.3-1.png](../mockups/xw-5.3-1.png)

**Show on video:**

- [ ] Headings, icons, and counts
- [ ] Bound to a stack layout
- [ ] Keyboard navigation

### Step 274: Input dialog (ask for one value)

**Issue:** [#267](https://github.com/KenSuenobu/rust-pushrod/issues/267) `extra-widgets: [6.1] Input dialog (ask for one value)`

**Effort:** S

**Delivers:** A one-call modal dialog asking for a single text, number, or choice.

**Builds on:** step 101, step 51, step 38, step 253, step 254.

**Mockups:** [xw-6.1-1.png](../mockups/xw-6.1-1.png)

**Show on video:**

- [ ] Text, number, and choice forms
- [ ] Validation disables OK
- [ ] Completion receives None on Cancel

### Step 275: Progress dialog

**Issue:** [#268](https://github.com/KenSuenobu/rust-pushrod/issues/268) `extra-widgets: [6.2] Progress dialog`

**Effort:** S

**Delivers:** A modal dialog with a message, a progress bar, and Cancel, for long tasks.

**Builds on:** step 101, step 51, step 36, step 22.

**Mockups:** [xw-6.2-1.png](../mockups/xw-6.2-1.png)

**Show on video:**

- [ ] Delayed appearance for quick tasks
- [ ] Determinate and busy progress
- [ ] Cancel reported to the task

### Step 276: Task dialog (alert with details and options)

**Issue:** [#269](https://github.com/KenSuenobu/rust-pushrod/issues/269) `extra-widgets: [6.3] Task dialog (alert with details and options)`

**Effort:** M

**Delivers:** An alert with a main instruction, expandable details, a "don't ask again" box, and command choices.

**Builds on:** step 101, step 52, step 92, step 34, step 215, step 51.

**Mockups:** [xw-6.3-1.png](../mockups/xw-6.3-1.png)

**Show on video:**

- [ ] Instruction, message, and copyable details
- [ ] Check box state returned
- [ ] Command choices with descriptions

### Step 277: Recent files menu

**Issue:** [#309](https://github.com/KenSuenobu/rust-pushrod/issues/309) `extra-widgets: [6.10] Recent files menu`

**Effort:** S

**Delivers:** An Open Recent submenu that remembers the last files, with Clear and missing-file handling.

**Builds on:** step 101, step 93, step 85, step 20.

**Mockups:** [xw-6.10-1.png](../mockups/xw-6.10-1.png)

**Show on video:**

- [ ] Add moves to top and caps the list
- [ ] Numbered items with mnemonics; Clear Menu
- [ ] Persists across runs; missing files handled

### Step 278: Sparkline

**Issue:** [#475](https://github.com/KenSuenobu/rust-pushrod/issues/475) `extra-widgets: [2.11] Sparkline (word-sized trend line)`

**Effort:** S

**Delivers:** Word-sized trend lines for table cells and text.

**Builds on:** step 101.

**Mockups:** [xw-2.11-1.png](../mockups/xw-2.11-1.png)

**Show on video:**

- [ ] Draws as in the mockup at row height
- [ ] Works as a table cell renderer
- [ ] Bars mode and min/max markers work
- [ ] The description gives the first, last, min, and max values for screen readers

### Step 279: Pagination

**Issue:** [#478](https://github.com/KenSuenobu/rust-pushrod/issues/478) `extra-widgets: [2.12] Pagination (page navigator)`

**Effort:** S

**Delivers:** A page navigator for long result sets.

**Builds on:** step 101.

**Mockups:** [xw-2.12-1.png](../mockups/xw-2.12-1.png)

**Show on video:**

- [ ] Shows the right set of page numbers at the start, middle, and end
- [ ] Keyboard navigation works
- [ ] Rows-per-page changes emit an event
- [ ] Works with the data grid

### Step 280: Rating

**Issue:** [#479](https://github.com/KenSuenobu/rust-pushrod/issues/479) `extra-widgets: [2.13] Rating (stars)`

**Effort:** S

**Delivers:** Flat stars for entering or showing a rating.

**Builds on:** step 101.

**Mockups:** [xw-2.13-1.png](../mockups/xw-2.13-1.png)

**Show on video:**

- [ ] Draws as in the mockup
- [ ] Hover previews, click and arrow keys set
- [ ] Read-only mode ignores input
- [ ] Screen readers announce the value as "4 of 5"

### Step 281: Toast notifications

**Issue:** [#477](https://github.com/KenSuenobu/rust-pushrod/issues/477) `extra-widgets: [6.11] Toast notifications`

**Effort:** M

**Delivers:** Short-lived messages with an optional action, stacked in a corner, drawn by Pushrod.

**Builds on:** step 85, step 101, step 154.

**Mockups:** [xw-6.11-1.png](../mockups/xw-6.11-1.png)

**Show on video:**

- [ ] A toast appears, runs its action, and closes after its timeout
- [ ] Hovering pauses the timeout
- [ ] Several toasts stack and the oldest leaves first
- [ ] Screen readers announce toasts
- [ ] Toasts are reachable with the keyboard
- [ ] With reduced motion, toasts appear without sliding

### Step 282: Checkpoint: pushrod-extra-widgets MVP released

**Video:** Publish `pushrod-extra-widgets`; tour the gallery: pickers in popovers, tree and check lists, accordion and sidebar, and the one-call dialogs.

## Part 15: Extra widgets 3, specialized views and assistants

Specialized views and assistants in `pushrod-extra-widgets`. Pushrod work these need comes first.

### Step 283: Ruler

**Issue:** [#270](https://github.com/KenSuenobu/rust-pushrod/issues/270) `extra-widgets: [2.7] Ruler`

**Effort:** M

**Delivers:** A horizontal or vertical scale in pixels, points, or units, with markers that can be dragged.

**Builds on:** step 101, step 27, step 45, step 17.

**Mockups:** [xw-2.7-1.png](../mockups/xw-2.7-1.png)

**Show on video:**

- [ ] Units, origin, and zoom
- [ ] Follows an attached container's scroll
- [ ] Pointer tracking line and draggable markers

### Step 284: Shortcut field (key combination recorder)

**Issue:** [#271](https://github.com/KenSuenobu/rust-pushrod/issues/271) `extra-widgets: [2.8] Shortcut field (key combination recorder)`

**Effort:** M

**Delivers:** A field that records the key combination pressed while it has focus.

**Builds on:** step 101, step 38, step 85, step 18.

**Mockups:** [xw-2.8-1.png](../mockups/xw-2.8-1.png)

**Show on video:**

- [ ] Records combinations with modifiers
- [ ] Escape cancels, Backspace clears
- [ ] Conflicts reported inline

### Step 285: Image well

**Issue:** [#272](https://github.com/KenSuenobu/rust-pushrod/issues/272) `extra-widgets: [3.7] Image well`

**Effort:** M

**Delivers:** A framed area that shows an image and accepts a new one by drop, paste, or Choose.

**Builds on:** step 101, step 31, step 86, step 98.

**Mockups:** [xw-3.7-1.png](../mockups/xw-3.7-1.png)

**Show on video:**

- [ ] Drop, paste, choose, and clear
- [ ] Drop feedback outline
- [ ] Optional square crop

### Step 286: New password (enter, confirm, strength)

**Issue:** [#273](https://github.com/KenSuenobu/rust-pushrod/issues/273) `extra-widgets: [3.8] New password (enter, confirm, strength)`

**Effort:** M

**Delivers:** Two password fields with a strength meter and a match check.

**Builds on:** step 260, step 38, step 214.

**Mockups:** [xw-3.8-1.png](../mockups/xw-3.8-1.png)

**Show on video:**

- [ ] Strength meter and rule messages
- [ ] Match check and show/hide
- [ ] Acceptable state bindable to OK

### Step 287: Character picker

**Issue:** [#274](https://github.com/KenSuenobu/rust-pushrod/issues/274) `extra-widgets: [3.9] Character picker`

**Effort:** M

**Delivers:** A searchable grid of characters by block, with a preview and code point.

**Builds on:** step 101, step 13, step 38, step 45, step 177.

**Mockups:** [xw-3.9-1.png](../mockups/xw-3.9-1.png)

**Show on video:**

- [ ] Blocks, name search, and recent characters
- [ ] Preview with name and code point
- [ ] Grid virtualized for large blocks

### Step 288: Column browser

**Issue:** [#45](https://github.com/KenSuenobu/rust-pushrod/issues/45) `extra-widgets: [4.2] Column browser`

**Effort:** M

**Delivers:** Columns of lists where selecting an item in one column fills the next, as in NeXTSTEP and the Mac Finder.

**Builds on:** step 101, step 89, step 45, step 44.

**Mockups:** [xw-4.2-1.png](../mockups/xw-4.2-1.png)

**Show on video:**

- [x] Selecting fills the next column
- [x] Keyboard navigation across columns
- [x] Horizontal scrolling keeps the selection visible

### Step 289: Icon grid view

**Issue:** [#275](https://github.com/KenSuenobu/rust-pushrod/issues/275) `extra-widgets: [4.3] Icon grid view`

**Effort:** L

**Delivers:** A scrolling grid of icons with captions, rubber-band selection, and drag and drop.

**Builds on:** step 101, step 97, step 45, step 17, step 86.

**Mockups:** [xw-4.3-1.png](../mockups/xw-4.3-1.png)

**Show on video:**

- [x] Reflowing, virtualized grid
- [x] Rubber-band and keyboard selection, type-to-find
- [x] Drag and drop and in-place rename

### Step 290: Data grid (editable table)

**Issue:** [#276](https://github.com/KenSuenobu/rust-pushrod/issues/276) `extra-widgets: [4.4] Data grid (editable table)`

**Effort:** XL

**Delivers:** A table whose cells edit in place with typed editors, with row add and delete.

**Builds on:** step 263, step 91, step 38, step 34, step 177.

**Mockups:** [xw-4.4-1.png](../mockups/xw-4.4-1.png)

**Show on video:**

- [x] Typed cell editors with validation
- [x] Spreadsheet-style keyboard editing
- [x] Add and delete rows through the data source

### Step 291: Filter field (live filter for lists, tables, and trees)

**Issue:** [#277](https://github.com/KenSuenobu/rust-pushrod/issues/277) `extra-widgets: [4.10] Filter field (live filter for lists, tables, and trees)`

**Effort:** M

**Delivers:** A search field bound to a list, table, or tree that hides non-matching rows as you type.

**Builds on:** step 269, step 38, step 89, step 91.

**Mockups:** [xw-4.10-1.png](../mockups/xw-4.10-1.png)

**Show on video:**

- [x] Works with list, table, and tree views
- [x] Tree filtering keeps ancestors
- [x] Custom matching and no-match message

### Step 292: Dual list (list builder)

**Issue:** [#278](https://github.com/KenSuenobu/rust-pushrod/issues/278) `extra-widgets: [4.8] Dual list (list builder)`

**Effort:** M

**Delivers:** Available and chosen lists side by side, with buttons to move items between them and order the chosen list.

**Builds on:** step 291, step 89, step 33, step 86.

**Mockups:** [xw-4.8-1.png](../mockups/xw-4.8-1.png)

**Show on video:**

- [x] Move items by buttons, double-click, and drag
- [x] Order the chosen list
- [x] Buttons disabled when not applicable

### Step 293: Rule editor (query builder)

**Issue:** [#279](https://github.com/KenSuenobu/rust-pushrod/issues/279) `extra-widgets: [4.11] Rule editor (query builder)`

**Effort:** L

**Delivers:** Rows of "field, operator, value" with add and remove buttons, joined by All or Any.

**Builds on:** step 263, step 177, step 38, step 32, step 42.

**Mockups:** [xw-4.11-1.png](../mockups/xw-4.11-1.png)

**Show on video:**

- [x] Operators follow the field's type
- [x] Add, remove, and optional nested groups
- [x] Rules returned as plain, serializable data

### Step 294: Image viewer (zoom and pan)

**Issue:** [#280](https://github.com/KenSuenobu/rust-pushrod/issues/280) `extra-widgets: [4.12] Image viewer (zoom and pan)`

**Effort:** M

**Delivers:** An image in a scrollable view with zoom to fit, actual size, zoom by wheel, and drag to pan.

**Builds on:** step 101, step 31, step 45, step 17, step 149.

**Mockups:** [xw-4.12-1.png](../mockups/xw-4.12-1.png)

**Show on video:**

- [x] Fit, fill, 100%, and zoom around the pointer
- [x] Drag to pan
- [x] Tiled drawing for large images

### Step 295: Document tabs (closable and reorderable)

**Issue:** [#281](https://github.com/KenSuenobu/rust-pushrod/issues/281) `extra-widgets: [5.4] Document tabs (closable and reorderable)`

**Effort:** L

**Delivers:** A tab bar for open documents: close buttons, a modified mark, drag to reorder, and overflow.

**Builds on:** step 101, step 90, step 86, step 178, step 93.

**Mockups:** [xw-5.4-1.png](../mockups/xw-5.4-1.png)

**Show on video:**

- [x] Close buttons, modified marks, middle-click close
- [x] Drag to reorder and context menu
- [x] Overflow arrows and tab list menu

### Step 296: Wizard (step-by-step assistant)

**Issue:** [#282](https://github.com/KenSuenobu/rust-pushrod/issues/282) `extra-widgets: [6.4] Wizard (step-by-step assistant)`

**Effort:** M

**Delivers:** Pages shown one at a time with Back, Next, and Finish, and a list of steps.

**Builds on:** step 101, step 252, step 51, step 33.

**Mockups:** [xw-6.4-1.png](../mockups/xw-6.4-1.png)

**Show on video:**

- [x] Back, Next, Finish, and Cancel with page validation
- [x] Step list and conditional pages
- [x] Summary page optional

### Step 297: Settings dialog

**Issue:** [#283](https://github.com/KenSuenobu/rust-pushrod/issues/283) `extra-widgets: [6.5] Settings dialog`

**Effort:** M

**Delivers:** A sidebar of categories, a page per category, and OK, Cancel, and Apply.

**Builds on:** step 273, step 252, step 43, step 51, step 90.

**Mockups:** [xw-6.5-1.png](../mockups/xw-6.5-1.png)

**Show on video:**

- [x] Sidebar or tabs layout
- [x] Apply enabled only on changes; OK applies and closes
- [x] Restore Defaults per page and optional search

### Step 298: About dialog

**Issue:** [#284](https://github.com/KenSuenobu/rust-pushrod/issues/284) `extra-widgets: [6.6] About dialog`

**Effort:** S

**Delivers:** The application's icon, name, version, copyright, website, and credits and license pages.

**Builds on:** step 101, step 51, step 31, step 216, step 215.

**Mockups:** [xw-6.6-1.png](../mockups/xw-6.6-1.png)

**Show on video:**

- [x] Icon, name, version, copyright, and website
- [x] Credits and license pages
- [x] Values from Cargo metadata

### Step 299: Find and replace bar

**Issue:** [#285](https://github.com/KenSuenobu/rust-pushrod/issues/285) `extra-widgets: [6.7] Find and replace bar`

**Effort:** M

**Delivers:** A bar with find and replace fields, match options, a match count, and next and previous.

**Builds on:** step 101, step 38, step 34, step 32, step 215, step 85.

**Mockups:** [xw-6.7-1.png](../mockups/xw-6.7-1.png)

**Show on video:**

- [x] Find, next, previous, and match count
- [x] Case, whole word, and regular expression options
- [x] Replace and Replace All through the Searchable trait

### Step 300: Keyboard shortcuts editor

**Issue:** [#286](https://github.com/KenSuenobu/rust-pushrod/issues/286) `extra-widgets: [6.8] Keyboard shortcuts editor`

**Effort:** M

**Delivers:** A filterable table of actions and their shortcuts, edited with the shortcut field.

**Builds on:** step 284, step 291, step 91, step 85.

**Mockups:** [xw-6.8-1.png](../mockups/xw-6.8-1.png)

**Show on video:**

- [x] Filter by name or key combination
- [x] Conflict detection with reassign
- [x] Reset one or all

### Step 301: Charts

**Issue:** [#474](https://github.com/KenSuenobu/rust-pushrod/issues/474) `extra-widgets: [4.16] Charts: line, bar, area, and donut`

**Effort:** XL

**Delivers:** Line, bar, area, and donut charts that read in monochrome, with hover values and export.

**Builds on:** step 27, step 101, step 158, step 163.

**Mockups:** [xw-4.16-1.png](../mockups/xw-4.16-1.png)

**Show on video:**

- [x] Line, bar, area, and donut charts draw as in the mockup
- [x] Series are distinguishable in pure black and white
- [x] Hover shows a tooltip; clicks emit events
- [x] A 100,000-point series draws in under 16 ms
- [x] The chart exports to PNG
- [x] Screen readers can read the values

### Step 302: Dock layout

**Issue:** [#476](https://github.com/KenSuenobu/rust-pushrod/issues/476) `extra-widgets: [5.5] Dock layout: tabbed panes that can be rearranged and pulled out`

**Effort:** XL

**Delivers:** Tabbed panes users can rearrange, float, and have restored.

**Builds on:** step 86, step 99, step 152, step 217, step 295.

**Mockups:** [xw-5.5-1.png](../mockups/xw-5.5-1.png)

**Show on video:**

- [x] Panes can be tabbed together, moved to any side, and floated
- [x] Drop guides and the dithered preview match the mockup
- [x] The layout is restored on the next launch
- [x] Every pane can be reached and moved with the keyboard

#### Application widgets (Epic 7, added 2026-12-20)

Widgets the suite apps and Chassis's data, help and report features need. Steps 339 to 351; the print dialogs (352) are parked until printing exists.

### Step 339: Terminal view (cell grid, cursor, selection, scrollback)

**Issue:** [#775](https://github.com/KenSuenobu/rust-pushrod/issues/775) `extra-widgets: [7.1] Terminal view (cell grid, cursor, selection, scrollback)`

**Effort:** L

**Delivers:** The cell grid of a terminal drawn through the glyph atlas: colors, attributes, cursor styles, selection, scrollback and wide characters, fed by any emulator.

**Builds on:** step 255.

**Show on video:**

- [x] A 200×60 grid redraws at 60 fps under heavy output
- [x] Selection by character, word and line copies the right text
- [x] Wide characters and combining marks draw correctly
- [x] Showcase page with a demo feed

### Step 340: Hex view and hex editor

**Issue:** [#776](https://github.com/KenSuenobu/rust-pushrod/issues/776) `extra-widgets: [7.2] Hex view and hex editor`

**Effort:** L

**Delivers:** Offset, hex and text columns with selection, find, go to offset, and optional editing.

**Builds on:** step 255.

**Show on video:**

- [x] A 1 GB file scrolls smoothly (paged)
- [x] Find and go to offset work
- [x] Edits undo and redo

### Step 341: Activity list (jobs with progress)

**Issue:** [#777](https://github.com/KenSuenobu/rust-pushrod/issues/777) `extra-widgets: [7.3] Activity list (jobs with progress)`

**Effort:** M

**Delivers:** Rows of running jobs, each with progress, speed, time left, and pause, cancel and retry.

**Builds on:** step 255.

**Show on video:**

- [x] 1,000 rows update live without stutter
- [x] Each button reaches the app's job model
- [x] Failed jobs show their reason and offer Retry

### Step 342: Diff view (text and folders)

**Issue:** [#778](https://github.com/KenSuenobu/rust-pushrod/issues/778) `extra-widgets: [7.4] Diff view (text and folders)`

**Effort:** L

**Delivers:** Side-by-side and inline comparison of two texts, and of two folders, with change markers and navigation.

**Builds on:** step 255.

**Show on video:**

- [x] Side-by-side and inline views mark lines and words correctly
- [x] Next and previous change navigate
- [x] A folder comparison marks every difference in a test tree

### Step 343: Record navigator

**Issue:** [#779](https://github.com/KenSuenobu/rust-pushrod/issues/779) `extra-widgets: [7.5] Record navigator`

**Effort:** S

**Delivers:** First, previous, next, last, add, delete, save and cancel for a data source, as Delphi's data navigator did.

**Builds on:** step 255.

**Show on video:**

- [x] Buttons enable and disable from the model's state
- [x] Each button calls the model

### Step 344: Help and Markdown view

**Issue:** [#780](https://github.com/KenSuenobu/rust-pushrod/issues/780) `extra-widgets: [7.6] Help and Markdown view`

**Effort:** L

**Delivers:** Formatted help pages from Markdown, with links, headings, a table of contents, and search.

**Builds on:** step 221.

**Show on video:**

- [x] A Markdown guide renders with headings, lists, code, tables and images
- [x] Internal links navigate with Back and Forward
- [x] Find highlights matches

### Step 345: Rich text editor

**Issue:** [#781](https://github.com/KenSuenobu/rust-pushrod/issues/781) `extra-widgets: [7.7] Rich text editor`

**Effort:** XL

**Delivers:** An editable rich text area: bold, italic, underline, fonts and sizes, colors, lists, links, images, with undo.

**Builds on:** step 221.

**Show on video:**

- [x] Styles, lists and links can be applied and undone
- [x] Copy and paste keep formatting between two editors
- [x] Markdown round-trips for the supported subset

### Step 346: Scheduler (day, week, month)

**Issue:** [#782](https://github.com/KenSuenobu/rust-pushrod/issues/782) `extra-widgets: [7.8] Scheduler (day, week, month)`

**Effort:** XL

**Delivers:** Events on a day, week or month grid, created, moved and resized by dragging.

**Builds on:** step 262.

**Show on video:**

- [x] Each view shows the same events correctly
- [x] Dragging creates, moves and resizes with snapping
- [x] Overlaps are laid out side by side

### Step 347: Timeline and Gantt chart

**Issue:** [#783](https://github.com/KenSuenobu/rust-pushrod/issues/783) `extra-widgets: [7.9] Timeline and Gantt chart`

**Effort:** L

**Delivers:** Bars over time with dependencies, milestones and progress, on a zoomable time axis.

**Builds on:** step 255.

**Show on video:**

- [x] Bars, milestones and arrows draw correctly at every zoom level
- [x] Dragging moves and resizes when enabled

### Step 348: Node graph editor

**Issue:** [#784](https://github.com/KenSuenobu/rust-pushrod/issues/784) `extra-widgets: [7.10] Node graph editor`

**Effort:** L

**Delivers:** Nodes with input and output ports, connected by wires, on the canvas view.

**Builds on:** step 167.

**Show on video:**

- [x] Wires connect only compatible ports
- [x] Editing undoes and redoes
- [x] A 500-node graph pans and zooms smoothly

### Step 349: Waveform view and transport bar

**Issue:** [#785](https://github.com/KenSuenobu/rust-pushrod/issues/785) `extra-widgets: [7.11] Waveform view and transport bar`

**Effort:** L

**Delivers:** Audio drawn as a waveform with zoom, selection, markers and a playhead, plus play, stop and loop controls.

**Builds on:** step 255.

**Show on video:**

- [x] A one-hour file zooms from overview to samples smoothly
- [x] Selection and markers report times
- [x] The example plays the selection

### Step 350: On-screen keyboard and numeric keypad

**Issue:** [#786](https://github.com/KenSuenobu/rust-pushrod/issues/786) `extra-widgets: [7.12] On-screen keyboard and numeric keypad`

**Effort:** M

**Delivers:** Touch keyboards for kiosks and embedded panels: a full keyboard and a numeric keypad.

**Builds on:** step 255.

**Show on video:**

- [x] Typing on the keyboard enters text in the focused field
- [x] The keypad enters numbers
- [x] It shows and hides with focus when enabled

### Step 351: Gauge: a read-only style of the dial

**Issue:** [#787](https://github.com/KenSuenobu/rust-pushrod/issues/787) `extra-widgets: [7.13] Gauge: a read-only style of the dial`

**Effort:** S

**Delivers:** An analog dial readout with scale, ranges and a needle, for dashboards and instrument panels.

**Builds on:** step 259.

**Show on video:**

- [ ] The gauge shows values and ranges correctly
- [ ] It is read-only and announces its value to screen readers

### Step 303: Checkpoint: Extra widgets 3 released

**Video:** Tour the specialized widgets: column browser, icon grid, data grid, rule editor, wizard, settings dialog, find bar, and shortcuts editor.

## Part 16: Remaining Pushrod backlog

Pushrod issues not needed by Chassis, in roadmap order, including the future tray icon and system notifications (after the SDL3 backend). Theming (Epic 8) stays last, as the distant future it was planned to be.

### Step 304: Callback handles: disconnect, block, and unblock

**Issue:** [#99](https://github.com/KenSuenobu/rust-pushrod/issues/99) `pushrod: [9.7] Callback handles: disconnect, block, and unblock`

**Effort:** M

**Delivers:** Every registration returns a handle to remove or temporarily silence the callback.

**Builds on:** step 11.

**Show on video:**

- [x] Disconnect removes; block suppresses until unblock
- [x] Scoped blocking restores state even on early return

### Step 305: Grid layout

**Issue:** [#119](https://github.com/KenSuenobu/rust-pushrod/issues/119) `pushrod: [5.8] Grid layout`

**Effort:** M

**Delivers:** Rows and columns of cells with spans, per-row/column stretch, and alignment.

**Builds on:** step 41.

**Mockups:** [5.8-1.png](../mockups/5.8-1.png)

**Show on video:**

- [x] Spans, stretch, alignment, spacing
- [x] Correct min/preferred sizes from cell hints

### Step 306: Switch (on/off slide toggle)

**Issue:** [#86](https://github.com/KenSuenobu/rust-pushrod/issues/86) `pushrod: [2.17] Switch (on/off slide toggle)`

**Effort:** S

**Delivers:** A sliding on/off switch for settings that take effect immediately.

**Builds on:** step 6, step 11.

**Mockups:** [2.17-1.png](../mockups/2.17-1.png)

**Show on video:**

- [x] Click, drag, Space toggle

### Step 307: Message bar (non-modal inline notice)

**Issue:** [#89](https://github.com/KenSuenobu/rust-pushrod/issues/89) `pushrod: [2.20] Message bar (non-modal inline notice)`

**Effort:** S

**Delivers:** A dismissible banner for warnings and information that doesn't block the window.

**Builds on:** step 22, step 40, step 33.

**Mockups:** [2.20-1.png](../mockups/2.20-1.png)

**Show on video:**

- [x] Shows, hides, and dismisses
- [x] Action buttons fire callbacks
- [x] Parts are retrievable and modifiable as described

### Step 308: Busy spinner

**Issue:** [#128](https://github.com/KenSuenobu/rust-pushrod/issues/128) `pushrod: [4.10] Busy spinner`

**Effort:** S

**Delivers:** A small animated indicator for work of unknown length, for use inline or on buttons.

**Builds on:** step 22.

**Mockups:** [4.10-1.png](../mockups/4.10-1.png)

**Show on video:**

- [x] Animates only while running and visible
- [x] Static fallback in outline mode
- [x] Fits inline with text and inside buttons

### Step 309: Selectable label text

**Issue:** [#291](https://github.com/KenSuenobu/rust-pushrod/issues/291) `pushrod: [2.23] Selectable label text`

**Effort:** M

**Delivers:** Text in labels can be selected with the mouse or keyboard and copied.

**Builds on:** step 38, step 149, step 21.

**Mockups:** [2.23-1.png](../mockups/2.23-1.png)

**Show on video:**

- [x] Mouse and keyboard selection, copy to the clipboard
- [x] Works across wrapped lines
- [x] No caret or editing; off by default

### Step 310: Count badge on buttons, tabs, and rows

**Issue:** [#292](https://github.com/KenSuenobu/rust-pushrod/issues/292) `pushrod: [2.24] Count badge on buttons, tabs, and rows`

**Effort:** S

**Delivers:** A small count or dot drawn on a corner of a button, tab, or list row.

**Builds on:** step 89, step 94, step 90.

**Mockups:** [2.24-1.png](../mockups/2.24-1.png)

**Show on video:**

- [x] Count, dot, and text badges on image buttons, tabs, and list rows
- [x] Zero hides it; large counts are capped
- [x] Same look everywhere through one paint helper

### Step 311: Empty-state text for list, table, and other views

**Issue:** [#293](https://github.com/KenSuenobu/rust-pushrod/issues/293) `pushrod: [4.11] Empty-state text for list, table, and other views`

**Effort:** S

**Delivers:** A message shown in the middle of a view when it has no rows.

**Builds on:** step 89, step 91, step 21.

**Mockups:** [4.11-1.png](../mockups/4.11-1.png)

**Show on video:**

- [x] Placeholder shown only when there are no rows
- [x] Table headers stay visible
- [x] Custom placeholder widget supported

### Step 312: Arithmetic in number fields

**Issue:** [#294](https://github.com/KenSuenobu/rust-pushrod/issues/294) `pushrod: [4.12] Arithmetic in number fields`

**Effort:** S

**Delivers:** Type a simple calculation into a number field and it is replaced by the result.

**Builds on:** step 38, step 253.

**Mockups:** [4.12-1.png](../mockups/4.12-1.png)

**Show on video:**

- [x] +, -, *, / and parentheses evaluated on commit
- [x] Result clamped and validated like typed numbers
- [x] Off by default; invalid expressions marked

### Step 313: Dirty-rectangle redraw

**Issue:** [#24](https://github.com/KenSuenobu/rust-pushrod/issues/24) `pushrod: [1.9] Dirty-rectangle redraw`

**Effort:** L

**Delivers:** Only re-blit the screen regions that changed.

**Builds on:** step 46.

**Show on video:**

- [x] One changed widget copies only intersecting textures
- [x] Golden tests (7.2) pass
- [x] Benchmark in the PR

### Step 314: Chassis: Code editor find

**Issue:** [#147](https://github.com/KenSuenobu/rust-pushrod/issues/147) `pushrod: [11.6] Chassis: Code editor find`

**Delivers:** A find bar inside the editor: type to search, step through matches.

**Builds on:** step 38, step 32, step 182.

**Mockups:** [11.6-1.png](../mockups/11.6-1.png)

**Show on video:**

- [x] Matches update as the search text changes
- [x] Stepping wraps around the file
- [x] Escape returns focus to the editor at the current match

### Step 315: Chassis: Code editor auto-indent and bracket matching

**Issue:** [#148](https://github.com/KenSuenobu/rust-pushrod/issues/148) `pushrod: [11.7] Chassis: Code editor auto-indent and bracket matching`

**Delivers:** New lines keep and adjust indentation, and the bracket matching the one at the caret is boxed.

**Builds on:** step 184, step 182.

**Mockups:** [11.7-1.png](../mockups/11.7-1.png)

**Show on video:**

- [x] Return after '{' indents one level
- [x] Typing '}' on a blank line outdents it
- [x] Matching brackets boxed; brackets in strings ignored

### Step 316: Chassis: Code editor documentation, example, and tests

**Issue:** [#150](https://github.com/KenSuenobu/rust-pushrod/issues/150) `pushrod: [11.9] Chassis: Code editor documentation, example, and tests`

**Delivers:** Document the code editor on the site, ship an example editor, and cover it with golden-image tests.

**Builds on:** step 46, step 185, step 314, step 315.

**Show on video:**

- [x] Docs pages published with screenshots from the example
- [x] Golden images for each mockup state
- [x] Benchmarks in CI

### Step 317: Tray icon

**Issue:** [#481](https://github.com/KenSuenobu/rust-pushrod/issues/481) `pushrod: [10.7] Tray icon with Pushrod's own artwork and a Pushrod-drawn menu (SDL3)`

**Effort:** L

**Delivers:** A tray icon with Pushrod's artwork and a Pushrod-drawn menu, on the SDL3 backend.

**Builds on:** step 67, step 85, step 93, step 220.

**Mockups:** [10.7-1.png](../mockups/10.7-1.png)

**Show on video:**

- [ ] The tray icon shows Pushrod's artwork at 1x and 2x and changes with `set_icon`
- [ ] Left-click opens Pushrod's own menu next to the icon on platforms that report left clicks; elsewhere the OS menu shows the same items
- [ ] Menu items run their actions; `TrayClicked` is emitted
- [ ] `is_supported()` is false on the SDL2 backend and on desktops without a tray
- [ ] A sample "sync tool" example runs with its window closed

### Step 318: System notifications

**Issue:** [#482](https://github.com/KenSuenobu/rust-pushrod/issues/482) `pushrod: [10.8] System notifications: one notify call that uses a toast when the window is visible and the system's notification when it isn't`

**Effort:** L

**Delivers:** One notify call: a toast while the window is visible, the system's notification while it isn't.

**Builds on:** step 220, step 281.

**Mockups:** [10.8-1.png](../mockups/10.8-1.png)

**Show on video:**

- [ ] With the window visible, `ui.notify` shows a toast
- [ ] With the window hidden or minimized, a system notification appears on Linux, macOS, and Windows
- [ ] Clicking it raises the window and emits `NotificationActivated`
- [ ] A setting forces toasts only or system notifications only
- [ ] Without the `notifications` feature, `notify` falls back to toasts

#### Canvases for other libraries and 3D (Epic 10, added 2026-12-20)

A mesh primitive, an SDL canvas, egui inside Pushrod, and 3D: on SDL3's GPU API, and offscreen on SDL2. Steps 334 to 338.

### Step 334: Mesh primitive in the painter

**Issue:** [#789](https://github.com/KenSuenobu/rust-pushrod/issues/789) `pushrod: [10.9] Mesh primitive in the painter`

**Effort:** M

**Delivers:** Draw triangles with colors and an optional texture through the backend-neutral painter, on SDL2, SDL3 and the headless backend.

**Builds on:** step 5, step 220.

**Show on video:**

- [ ] The same mesh draws identically on SDL2, SDL3 and headless (golden images)
- [ ] Clipping to the widget holds

### Step 335: SDL canvas: draw with the SDL renderer inside a widget

**Issue:** [#790](https://github.com/KenSuenobu/rust-pushrod/issues/790) `pushrod: [10.10] SDL canvas: draw with the SDL renderer inside a widget`

**Effort:** M

**Delivers:** A widget in each backend crate that hands code the SDL renderer, aimed at the widget's texture and clipped to it.

**Builds on:** step 334, step 220.

**Show on video:**

- [x] SDL drawing code renders inside the widget on both backends
- [x] Continuous mode animates at the display rate
- [x] Input and focus behave like other widgets

### Step 336: pushrod-egui: egui inside a Pushrod widget

**Issue:** [#791](https://github.com/KenSuenobu/rust-pushrod/issues/791) `pushrod: [10.11] pushrod-egui: egui inside a Pushrod widget`

**Effort:** L

**Delivers:** An adapter crate that runs an egui context in a widget, drawing through the mesh primitive and translating Pushrod input to egui.

**Builds on:** step 334.

**Show on video:**

- [ ] An egui demo window works inside a Pushrod widget, with text input and clipboard
- [ ] It looks the same on SDL2 and SDL3

### Step 337: GPU canvas: 3D through SDL3's GPU API

**Issue:** [#792](https://github.com/KenSuenobu/rust-pushrod/issues/792) `pushrod: [10.12] GPU canvas: 3D through SDL3's GPU API`

**Effort:** XL

**First:** a one-day trial of `wgpu` for this canvas ([why](ROADMAP_CHASSIS_WEB.md#the-gpu-canvas-decide-before-building)); it may change this step and step 338. Done: the canvas stays on SDL3's GPU API, and step 338 is still to be decided (since built with OpenGL, #793).

**Delivers:** A widget that renders 3D with SDL3's GPU API into its own texture, composed with the rest of the window without a copy.

**Builds on:** step 335, step 220.

**Show on video:**

- [x] A spinning textured cube renders inside the widget on Linux, macOS and Windows (seen on Linux with Vulkan; the Metal and Direct3D 12 shaders ship, and are still to be seen on macOS and Windows)
- [x] Resizing and high-DPI work
- [x] Other widgets draw over and around it correctly

### Step 338: 3D on SDL2: offscreen rendering copied into the canvas

**Issue:** [#793](https://github.com/KenSuenobu/rust-pushrod/issues/793) `pushrod: [10.13] 3D on SDL2: offscreen rendering copied into the canvas`

**Effort:** L

**Waits for** the `wgpu` trial at the start of step 337 ([why](ROADMAP_CHASSIS_WEB.md#the-gpu-canvas-decide-before-building)); it may no longer be needed. Done: built with OpenGL, not `wgpu`.

**Delivers:** On SDL2, render 3D offscreen (OpenGL or wgpu) and copy each frame into the widget, slower but safe.

**Builds on:** step 335.

**Show on video:**

- [x] The cube example runs on SDL2 through the fallback (`gl_cube`, seen on Linux with OpenGL, on SDL2's OpenGL and software renderers)
- [x] Frame time is measured and documented (`gl_cube --measure`; `pushrod-docs/docs/guides/canvases.md#frame-time`)

### Step 319: Theme for colors and metrics (future)

**Issue:** [#74](https://github.com/KenSuenobu/rust-pushrod/issues/74) `pushrod: [8.1] Theme for colors and metrics (future)`

**Effort:** XL

**Delivers:** Move hard-coded colors and metrics into a theme; the default reproduces today's look.

**Builds on:** step 46.

**Show on video:**

- [x] (Future) classic theme matches goldens

### Step 320: Skins: image-based widget rendering (future)

**Issue:** [#75](https://github.com/KenSuenobu/rust-pushrod/issues/75) `pushrod: [8.2] Skins: image-based widget rendering (future)`

**Effort:** L

**Delivers:** Let a skin replace paint with nine-slice images.

**Builds on:** step 319.

**Show on video:**

- [x] (Future) sample skin renders the gallery
## Part 17: Chassis v3

The third release, in the five phases of [the Chassis v3 roadmap](ROADMAP_CHASSIS_V3.md#action-plan): debugging and hot reload, team-friendly files and components, data, reports and testing, integration and extensibility, and the optional code editor tier 2. Pushrod's competitive-readiness work is placed where Chassis needs it. Issues 10.4, 11.2, 13.3, 13.4, 13.5 and 14.1 change the Pushrod crates (`pushrod:` titles). The background-work bridge (14.1) is also needed by pushrod-ssh (#704): pull it forward if that app starts first.

### Step 356: Debug configurations for VS Code and RustRover

**Issue:** [#815](https://github.com/KenSuenobu/rust-pushrod/issues/815) `chassis: [10.1] Debug configurations for VS Code and RustRover`

**Effort:** M

**Delivers:** Generate and keep up to date the IDE's debug configurations for the project, so debugging starts with one click in the developer's own IDE.

**Builds on:** Parallelizable. Depends on: Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run; Chassis 2.1 ([#164](https://github.com/KenSuenobu/rust-pushrod/issues/164)) Project model; Chassis 1.5 ([#200](https://github.com/KenSuenobu/rust-pushrod/issues/200)) Workspace settings.

**Show on video:**

- [ ] A new project gets a `launch.json` that starts the app under CodeLLDB in VS Code with one click
- [ ] The same project gets a shared run configuration that RustRover shows in its run menu and can debug
- [ ] Changing the run arguments in Chassis updates both files
- [ ] Entries written by hand are never changed
- [ ] Generation can be turned off per IDE

### Step 357: Open in your IDE: jump to a file and line, and start debugging there

**Issue:** [#816](https://github.com/KenSuenobu/rust-pushrod/issues/816) `chassis: [10.2] Open in your IDE: jump to a file and line, and start debugging there`

**Effort:** M

**Delivers:** From the Code tab, the error list, tests, and the debug button, open the right file at the right line in the preferred IDE.

**Builds on:** Parallelizable. Depends on: Chassis [10.1](#101-debug-configurations-for-vs-code-and-rustrover) Debug configurations for VS Code and RustRover; Chassis 5.4 ([#189](https://github.com/KenSuenobu/rust-pushrod/issues/189)) Code view; Chassis 5.1 ([#192](https://github.com/KenSuenobu/rust-pushrod/issues/192)) Events context menu.

**Show on video:**

- [ ] Open in IDE opens VS Code and RustRover at the same file, line, and column
- [ ] Debug in VS Code opens the project with the Chassis configuration selected
- [ ] Go to handler in IDE works from the design surface
- [ ] Without a preferred IDE, the buttons are hidden

### Step 358: Event breakpoints in the generated debug configurations

**Issue:** [#817](https://github.com/KenSuenobu/rust-pushrod/issues/817) `chassis: [10.3] Event breakpoints in the generated debug configurations`

**Effort:** M

**Delivers:** From the Events tab or the design surface, ask the IDE's debugger to stop when a chosen widget's event runs its handler.

**Builds on:** Parallelizable. Depends on: Chassis [10.1](#101-debug-configurations-for-vs-code-and-rustrover) Debug configurations for VS Code and RustRover; Chassis 5.1 ([#192](https://github.com/KenSuenobu/rust-pushrod/issues/192)) Events context menu; Chassis 5.2 ([#193](https://github.com/KenSuenobu/rust-pushrod/issues/193)) Inspector Events tab; Chassis 5.5 ([#194](https://github.com/KenSuenobu/rust-pushrod/issues/194)) Code indicator on the design surface.

**Show on video:**

- [ ] Turning on "Break on this event" for a button's click makes VS Code stop in its handler when it's clicked
- [ ] The design surface and Events tab show which events have event breakpoints
- [ ] For RustRover, the function name is copied and the steps are shown
- [ ] Events without a handler explain why they can't have one

### Step 359: Pushrod devtools agent: a debug-only channel into a running application

**Issue:** [#818](https://github.com/KenSuenobu/rust-pushrod/issues/818) `pushrod: [10.4] Pushrod devtools agent: a debug-only channel into a running application`

**Effort:** L

**Delivers:** An opt-in Pushrod feature that lets a tool on the same computer read the widget tree, properties, events, and frame statistics of a running app.

**Builds on:** Not parallelizable. Depends on: Pushrod 6.1 [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) Widget registry and factory; Pushrod 6.2 [#61](https://github.com/KenSuenobu/rust-pushrod/issues/61) Property introspection: list, get, and set widget properties; Chassis 6.1 ([#165](https://github.com/KenSuenobu/rust-pushrod/issues/165)) Code generation rules.

**Show on video:**

- [ ] A debug build of a generated project starts the agent, and a release build has no agent code (checked with a symbol search in CI)
- [ ] A test client gets the widget tree, reads and sets a property, and receives click events
- [ ] Requests without the token are refused
- [ ] Frame statistics are reported

### Step 360: Live inspector: the running application's widgets in Chassis

**Issue:** [#819](https://github.com/KenSuenobu/rust-pushrod/issues/819) `chassis: [10.5] Live inspector: the running application's widgets in Chassis`

**Effort:** L

**Delivers:** Browse the running app's widget tree, pick a widget on screen, see and temporarily change its properties, and watch its events.

**Builds on:** Parallelizable. Depends on: Chassis [10.4](#104-pushrod-devtools-agent-a-debug-only-channel-into-a-running-application) Pushrod devtools agent: a debug-only channel into a running application; Extra widgets 4.1 [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55) Tree view (outline); Extra widgets 4.5 [#255](https://github.com/KenSuenobu/rust-pushrod/issues/255) Property grid (name and value inspector).

**Show on video:**

- [ ] The live tree matches the running app and updates when widgets are added or removed
- [ ] Picking a widget in the app selects it in Chassis
- [ ] A live property edit changes the app immediately and can be applied to the form
- [ ] The selected widget's events stream into the log

### Step 361: Performance overlay: frame time, invalidations, and texture memory

**Issue:** [#820](https://github.com/KenSuenobu/rust-pushrod/issues/820) `chassis: [10.6] Performance overlay: frame time, invalidations, and texture memory`

**Effort:** M

**Delivers:** Show what the running app spends on each frame, which widgets repaint, and how much texture memory it holds.

**Builds on:** Parallelizable. Depends on: Chassis [10.4](#104-pushrod-devtools-agent-a-debug-only-channel-into-a-running-application) Pushrod devtools agent: a debug-only channel into a running application; Pushrod 1.20 [#113](https://github.com/KenSuenobu/rust-pushrod/issues/113) Layers and invalidation: cache hints, texture memory budget, incremental pipeline.

**Show on video:**

- [ ] Frame time, repaint counts, and texture memory appear while the app runs
- [ ] The repaint overlay shows which widgets repaint
- [ ] The hot list selects widgets in the live inspector

### Step 362: Development resource loading: read the resource file from disk in debug builds

**Issue:** [#821](https://github.com/KenSuenobu/rust-pushrod/issues/821) `chassis: [11.1] Development resource loading: read the resource file from disk in debug builds`

**Effort:** S

**Delivers:** Generated code loads the project's `.prsc` from disk in debug builds and embeds it in release builds.

**Builds on:** Not parallelizable. Depends on: Chassis 6.1 ([#165](https://github.com/KenSuenobu/rust-pushrod/issues/165)) Code generation rules; Pushrod 6.4 [#63](https://github.com/KenSuenobu/rust-pushrod/issues/63) Form loader: build a form from a form file.

**Show on video:**

- [ ] A debug build reads the resource file from disk; a release build doesn't touch the disk
- [ ] With the file missing, the embedded copy is used and a warning is logged
- [ ] `PUSHROD_RESOURCES` overrides the path

### Step 363: Reload a form in place, keeping widget state

**Issue:** [#822](https://github.com/KenSuenobu/rust-pushrod/issues/822) `pushrod: [11.2] Reload a form in place, keeping widget state`

**Effort:** L

**Delivers:** The running app swaps in a changed form, matching widgets by name and keeping their values, focus, and scroll positions.

**Builds on:** Not parallelizable. Depends on: Chassis [11.1](#111-development-resource-loading-read-the-resource-file-from-disk-in-debug-builds) Development resource loading: read the resource file from disk in debug builds; Chassis [10.4](#104-pushrod-devtools-agent-a-debug-only-channel-into-a-running-application) Pushrod devtools agent: a debug-only channel into a running application; Pushrod 6.4 [#63](https://github.com/KenSuenobu/rust-pushrod/issues/63) Form loader: build a form from a form file; Chassis 5.7 ([#166](https://github.com/KenSuenobu/rust-pushrod/issues/166)) Event wiring generation.

**Show on video:**

- [ ] Changing a label's text or a layout's spacing in the form file updates the running app in under 200 ms, with text typed into fields kept
- [ ] Adding a widget shows it; removing one removes it and moves focus sensibly
- [ ] A broken form file leaves the app unchanged and reports the error
- [ ] Tests cover kept, added, removed, and renamed widgets with the headless backend

### Step 364: Save to the running app: hot reload from Chassis

**Issue:** [#823](https://github.com/KenSuenobu/rust-pushrod/issues/823) `chassis: [11.3] Save to the running app: hot reload from Chassis`

**Effort:** M

**Delivers:** When the app is running, saving a form or resource reloads it in the app, or offers a fast rebuild when code must change.

**Builds on:** Not parallelizable. Depends on: Chassis [11.2](#112-reload-a-form-in-place-keeping-widget-state) Reload a form in place, keeping widget state; Chassis 1.5 ([#200](https://github.com/KenSuenobu/rust-pushrod/issues/200)) Workspace settings.

**Show on video:**

- [ ] Saving a property change updates the running app with no rebuild
- [ ] Adding a handler shows "Rebuild needed" and rebuilds on one click
- [ ] With hot reload off, nothing is sent
- [ ] The setting for live reload on every edit works and can be turned off

### Step 365: Fast restart: rebuild and return to the same form

**Issue:** [#824](https://github.com/KenSuenobu/rust-pushrod/issues/824) `chassis: [11.4] Fast restart: rebuild and return to the same form`

**Effort:** M

**Delivers:** When code must change, rebuild and relaunch the app with the same form open and the window where it was.

**Builds on:** Parallelizable. Depends on: Chassis [11.3](#113-save-to-the-running-app-hot-reload-from-chassis) Save to the running app: hot reload from Chassis; Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run.

**Show on video:**

- [ ] After a rebuild, the app reopens on the same form, at the same window position, with field values restored
- [ ] The setting turns it off

### Step 366: Target catalog: the platforms SDL supports, per backend

**Issue:** [#858](https://github.com/KenSuenobu/rust-pushrod/issues/858) `chassis: [18.1] Target catalog: the platforms SDL supports, per backend`

**Effort:** S

**Delivers:** A data file of the targets Chassis offers, keyed by backend, with a support level and the effective minimum OS for each.

**Builds on:** Parallelizable. Depends on: Chassis 6.6 ([#224](https://github.com/KenSuenobu/rust-pushrod/issues/224)) Backend choice: SDL2 or SDL3.

**Show on video:**

- [ ] The catalog lists different targets for SDL2 and SDL3
- [ ] Each target shows its level, minimum OS, and how it is built and run
- [ ] A Supported target missing from Pushrod's CI matrix fails a check
- [ ] Consoles and the Atari ST are not offered

### Step 367: Project targets: choose where the application runs

**Issue:** [#859](https://github.com/KenSuenobu/rust-pushrod/issues/859) `chassis: [18.2] Project targets: choose where the application runs`

**Effort:** S

**Delivers:** A per-project list of targets, the host by default, shown next to Run and saved with the project.

**Builds on:** Parallelizable. Depends on: Chassis [18.1](#181-target-catalog-the-platforms-sdl-supports-per-backend) Target catalog: the platforms SDL supports, per backend; Chassis 2.1 ([#164](https://github.com/KenSuenobu/rust-pushrod/issues/164)) Project model.

**Show on video:**

- [ ] A new project has only the host target
- [ ] Checking Windows ARM64 and Linux ARM64 saves them with the project
- [ ] The active target shows next to Run
- [ ] Switching backend lists the targets it would drop

### Step 368: Toolchain doctor

**Issue:** [#860](https://github.com/KenSuenobu/rust-pushrod/issues/860) `chassis: [18.3] Toolchain doctor`

**Effort:** M

**Delivers:** Check what each chosen target needs, explain what's missing, and install it with one click where possible.

**Builds on:** Parallelizable. Depends on: Chassis [18.2](#182-project-targets-choose-where-the-application-runs) Project targets: choose where the application runs.

**Show on video:**

- [ ] Each chosen target shows ready, fixable, or not possible here, with the reason
- [ ] Fix installs a missing `rustup` target and `cargo-zigbuild`
- [ ] On Linux, macOS targets are marked not possible here and suggest CI
- [ ] `chassis doctor` prints the same checklist and exits non-zero if a target isn't ready

### Step 369: Build for every target

**Issue:** [#861](https://github.com/KenSuenobu/rust-pushrod/issues/861) `chassis: [18.4] Build for every target`

**Effort:** L

**Delivers:** Build the application for each ready target, with SDL bundled and linked statically, into `dist/<target>/`.

**Builds on:** Not parallelizable. Depends on: Chassis [18.3](#183-toolchain-doctor) Toolchain doctor; Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run.

**Show on video:**

- [ ] Build all produces a running Windows x64 binary from Linux
- [ ] Each target's output is in `dist/<target>/` with no system SDL needed
- [ ] A failing target is reported and the others still build
- [ ] `chassis build --all-targets` does the same from a script

### Step 370: Checkpoint: Chassis v3 V3.1: Debug, reload, and targets

**Video:** Show everything in phase V3.1 working together.

### Step 371: Canonical text rendering of form and resource files

**Issue:** [#825](https://github.com/KenSuenobu/rust-pushrod/issues/825) `chassis: [12.1] Canonical text rendering of form and resource files`

**Effort:** L

**Delivers:** `chassis dump` turns a resource file into stable, sorted, line-oriented text, and back.

**Builds on:** Not parallelizable. Depends on: Pushrod 6.3 [#62](https://github.com/KenSuenobu/rust-pushrod/issues/62) Form file format (binary, versioned); Pushrod 6.5 [#64](https://github.com/KenSuenobu/rust-pushrod/issues/64) Form writer: save a widget subtree as a form file; Chassis 6.5 ([#167](https://github.com/KenSuenobu/rust-pushrod/issues/167)) Command-line generator.

**Show on video:**

- [ ] Dumping the same file twice gives identical text
- [ ] Changing one property changes exactly one line
- [ ] Dump and undump round-trip every test fixture exactly
- [ ] The fuzz targets from Pushrod #461 cover the text format too

### Step 372: Git diff driver for resource files

**Issue:** [#826](https://github.com/KenSuenobu/rust-pushrod/issues/826) `chassis: [12.2] Git diff driver for resource files`

**Effort:** S

**Delivers:** `git diff` and `git log -p` show form changes as text, set up in one step.

**Builds on:** Parallelizable. Depends on: Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files; Chassis 2.10 ([#219](https://github.com/KenSuenobu/rust-pushrod/issues/219)) Source control status.

**Show on video:**

- [ ] After `chassis git-setup`, `git diff` on a changed resource file shows text
- [ ] New projects get the `.gitattributes` line
- [ ] `--print` shows the commands without changing anything

### Step 373: Three-way structural merge of resource files

**Issue:** [#827](https://github.com/KenSuenobu/rust-pushrod/issues/827) `chassis: [12.3] Three-way structural merge of resource files`

**Effort:** XL

**Delivers:** `chassis merge` merges two branches' changes to a resource file widget by widget, and records real conflicts.

**Builds on:** Not parallelizable. Depends on: Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files.

**Show on video:**

- [ ] Two branches changing different properties of the same widget merge cleanly
- [ ] Two branches adding different widgets to the same layout merge with both kept
- [ ] Conflicting edits are recorded and git reports a conflict
- [ ] Merging is tested on generated pairs of changes (property, add, delete, move, reorder) for both orders of the branches

### Step 374: Conflict editor in Chassis

**Issue:** [#828](https://github.com/KenSuenobu/rust-pushrod/issues/828) `chassis: [12.4] Conflict editor in Chassis`

**Effort:** L

**Delivers:** Open a conflicted resource file and resolve each conflict by picking ours, theirs, or a value, with the form shown on both sides.

**Builds on:** Parallelizable. Depends on: Chassis [12.3](#123-three-way-structural-merge-of-resource-files) Three-way structural merge of resource files; Chassis 2.10 ([#219](https://github.com/KenSuenobu/rust-pushrod/issues/219)) Source control status.

**Show on video:**

- [ ] A merge conflict from 12.3 opens in the conflict view
- [ ] Every kind of conflict can be resolved
- [ ] Finishing leaves a valid file and no sidecar, and the file is marked resolved

### Step 375: `chassis check`: validate a project in CI

**Issue:** [#829](https://github.com/KenSuenobu/rust-pushrod/issues/829) `chassis: [12.5] `chassis check`: validate a project in CI`

**Effort:** M

**Delivers:** A command-line check of forms, resources, handlers, accessibility, and translations, with machine-readable output for CI.

**Builds on:** Parallelizable. Depends on: Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files; Chassis 3.11 ([#221](https://github.com/KenSuenobu/rust-pushrod/issues/221)) Accessibility and usability checks; Chassis 2.9 ([#218](https://github.com/KenSuenobu/rust-pushrod/issues/218)) Localization; Chassis 6.3 ([#204](https://github.com/KenSuenobu/rust-pushrod/issues/204)) Error list.

**Show on video:**

- [ ] A missing handler, a dangling ID, and an untranslated string are each reported with the file and widget
- [ ] `--format github` produces annotations
- [ ] Each check can be disabled or downgraded in `chassis.toml`
- [ ] The documented CI job runs on the sample project

### Step 376: Visual diff: compare two versions of a form

**Issue:** [#830](https://github.com/KenSuenobu/rust-pushrod/issues/830) `chassis: [12.6] Visual diff: compare two versions of a form`

**Effort:** M

**Delivers:** Show a form as it was at another commit beside how it is now, with changed widgets marked.

**Builds on:** Parallelizable. Depends on: Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files; Chassis 2.10 ([#219](https://github.com/KenSuenobu/rust-pushrod/issues/219)) Source control status.

**Show on video:**

- [ ] Comparing with the last commit shows both versions and marks added, removed, and changed widgets
- [ ] Clicking a change selects the widget
- [ ] The CLI writes a PNG

### Step 377: Diff view

**Issue:** [#831](https://github.com/KenSuenobu/rust-pushrod/issues/831) `chassis: [12.7] Diff view`

**Effort:** M

**Delivers:** A side-by-side and inline diff of two texts, used for source control, merges, and generated-code changes.

**Builds on:** Parallelizable. Depends on: Pushrod 11.2 [#143](https://github.com/KenSuenobu/rust-pushrod/issues/143) Chassis: Code editor view: gutter, visible-line rendering, caret.

**Show on video:**

- [ ] Side-by-side and inline views show line and word changes
- [ ] Scrolling stays in sync
- [ ] Next and previous change navigate

### Step 378: Design host: draw the project's own widget libraries on the canvas

**Issue:** [#832](https://github.com/KenSuenobu/rust-pushrod/issues/832) `chassis: [13.1] Design host: draw the project's own widget libraries on the canvas`

**Effort:** XL

**Delivers:** Chassis builds and runs a per-project design host that links the project's widget libraries, so their widgets appear in the palette and on the canvas.

**Builds on:** Not parallelizable. Depends on: Chassis 3.2 ([#179](https://github.com/KenSuenobu/rust-pushrod/issues/179)) Widget palette; Pushrod 1.22 [#131](https://github.com/KenSuenobu/rust-pushrod/issues/131) Widget libraries: extend or replace pushrod-widgets; Pushrod 6.1 [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) Widget registry and factory.

**Show on video:**

- [ ] Adding a widget library crate to the project makes its widgets appear in the palette after the host builds
- [ ] A third-party widget can be placed, moved, resized, and edited like a built-in one, and renders correctly
- [ ] A host build failure is reported and the form opens with placeholders
- [ ] The host is rebuilt only when the project's dependencies change

### Step 379: Frames: reusable form fragments

**Issue:** [#833](https://github.com/KenSuenobu/rust-pushrod/issues/833) `chassis: [13.2] Frames: reusable form fragments`

**Effort:** L

**Delivers:** Design a group of widgets once as a frame and place it on any form; Chassis generates it as a composite widget.

**Builds on:** Not parallelizable. Depends on: Chassis [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas; Chassis 3.10 ([#220](https://github.com/KenSuenobu/rust-pushrod/issues/220)) Visual form inheritance; Chassis 6.1 ([#165](https://github.com/KenSuenobu/rust-pushrod/issues/165)) Code generation rules; Pushrod 6.3 [#62](https://github.com/KenSuenobu/rust-pushrod/issues/62) Form file format (binary, versioned).

**Show on video:**

- [ ] A frame designed once can be placed on two forms, and a change to the frame appears in both
- [ ] Instance overrides are kept, marked, and resettable
- [ ] Recursive nesting is refused
- [ ] Generated code compiles and each instance's handlers receive the right instance

### Step 380: Non-visual components and the component tray

**Issue:** [#834](https://github.com/KenSuenobu/rust-pushrod/issues/834) `pushrod: [13.3] Non-visual components and the component tray`

**Effort:** L

**Delivers:** Place components that have no visual part on a form, shown in a tray under the design surface and configured in the inspector.

**Builds on:** Not parallelizable. Depends on: Chassis [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas; Pushrod 6.1 [#60](https://github.com/KenSuenobu/rust-pushrod/issues/60) Widget registry and factory; Pushrod 6.3 [#62](https://github.com/KenSuenobu/rust-pushrod/issues/62) Form file format (binary, versioned).

**Show on video:**

- [ ] A component placed on a form appears in the tray and the inspector
- [ ] Its events get handlers like a widget's
- [ ] Components are saved in the form and created at load time
- [ ] Third-party components work through the design host

### Step 381: Standard non-visual components

**Issue:** [#835](https://github.com/KenSuenobu/rust-pushrod/issues/835) `pushrod: [13.4] Standard non-visual components`

**Effort:** L

**Delivers:** Timer, action list, file and message dialogs, and a settings store, ready to place on any form.

**Builds on:** Parallelizable. Depends on: Chassis [13.3](#133-non-visual-components-and-the-component-tray) Non-visual components and the component tray; Pushrod #97 (actions).

**Show on video:**

- [ ] Each component can be placed, configured, and used from handlers in the sample project
- [ ] Action list entries bind to buttons and menu items and enable or disable them together
- [ ] Each has a Showcase page

### Step 382: Design-time API for widget libraries

**Issue:** [#836](https://github.com/KenSuenobu/rust-pushrod/issues/836) `pushrod: [13.5] Design-time API for widget libraries`

**Effort:** M

**Delivers:** Widget authors describe how Chassis should present their widgets: palette icon and category, default size, property categories, help, and context-menu commands.

**Builds on:** Parallelizable. Depends on: Chassis [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas; Pushrod 6.2 [#61](https://github.com/KenSuenobu/rust-pushrod/issues/61) Property introspection: list, get, and set widget properties.

**Show on video:**

- [ ] A third-party widget's icon, category, default size, and property grouping appear in Chassis
- [ ] Verbs appear in the widget's context menu and run
- [ ] Widgets without `DesignInfo` still work with defaults
- [ ] All built-in widgets provide `DesignInfo`

### Step 383: Custom property editors and component editors

**Issue:** [#837](https://github.com/KenSuenobu/rust-pushrod/issues/837) `chassis: [13.6] Custom property editors and component editors`

**Effort:** L

**Delivers:** Widget libraries can supply their own inspector editors for a property and an editor dialog for the whole widget.

**Builds on:** Parallelizable. Depends on: Chassis [13.5](#135-design-time-api-for-widget-libraries) Design-time API for widget libraries; Extra widgets 1.3 [#254](https://github.com/KenSuenobu/rust-pushrod/issues/254) Popover: a floating panel anchored to a control; Chassis 4.3 ([#188](https://github.com/KenSuenobu/rust-pushrod/issues/188)) Typed property editors.

**Show on video:**

- [ ] A sample widget library's custom color-band editor works in the inspector
- [ ] A component editor dialog opens on double-click, and its changes undo as one step
- [ ] A crashing editor doesn't crash Chassis

### Step 384: Component manager: add widget libraries from crates.io

**Issue:** [#838](https://github.com/KenSuenobu/rust-pushrod/issues/838) `chassis: [13.7] Component manager: add widget libraries from crates.io`

**Effort:** L

**Delivers:** Search for Pushrod widget libraries, add, update, or remove them, and see them in the palette.

**Builds on:** Parallelizable. Depends on: Chassis [13.1](#131-design-host-draw-the-projects-own-widget-libraries-on-the-canvas) Design host: draw the project's own widget libraries on the canvas; Chassis [16.2](#162-cargotoml-editor-dependencies-and-features) Cargo.toml editor: dependencies and features.

**Show on video:**

- [ ] Searching finds crates with the keyword
- [ ] Adding one updates `Cargo.toml`, rebuilds the host, and adds its widgets to the palette
- [ ] The trust prompt appears before a new crate is added
- [ ] Works offline for installed libraries

### Step 385: Cargo.toml editor: dependencies and features

**Issue:** [#851](https://github.com/KenSuenobu/rust-pushrod/issues/851) `chassis: [16.2] Cargo.toml editor: dependencies and features`

**Effort:** M

**Delivers:** Add, update, and remove dependencies and features from a form-based editor, with versions from crates.io.

**Builds on:** Parallelizable. Depends on: Chassis 2.1 ([#164](https://github.com/KenSuenobu/rust-pushrod/issues/164)) Project model.

**Show on video:**

- [ ] Adding and removing a dependency works and keeps comments
- [ ] Outdated dependencies are marked with the latest version
- [ ] Features can be turned on and off

### Step 386: Checkpoint: Chassis v3 V3.2: Teams and components

**Video:** Show everything in phase V3.2 working together.

### Step 387: Reactive state: signals and computed values

**Issue:** [#798](https://github.com/KenSuenobu/rust-pushrod/issues/798) `pushrod: [13.3] Reactive state: signals and computed values`

**Effort:** L

**Delivers:** Optional signals and computed values that update bound widget properties automatically, on top of property bindings.

**Builds on:** step 214.

**Show on video:**

- [ ] A counter, a form with computed totals, and an enabled-when rule need no callbacks
- [ ] Many changes in one handler repaint once
- [ ] Cycles are reported, not looped

### Step 388: Observable lists bound to list, table and tree views

**Issue:** [#799](https://github.com/KenSuenobu/rust-pushrod/issues/799) `pushrod: [13.4] Observable lists bound to list, table and tree views`

**Effort:** L

**Delivers:** A model whose inserts, removes and moves update list, table and tree views by themselves.

**Builds on:** step 387.

**Show on video:**

- [ ] Inserts, removes and moves update the views without a full reload
- [ ] Selection and scroll position survive changes
- [ ] 10,000 changes in a batch stay responsive

### Step 389: Background work bridge: run tasks off the UI thread and post results back

**Issue:** [#839](https://github.com/KenSuenobu/rust-pushrod/issues/839) `pushrod: [14.1] Background work bridge: run tasks off the UI thread and post results back`

**Effort:** M

**Delivers:** A Pushrod API for running work on another thread and delivering results to the UI thread safely.

**Builds on:** Not parallelizable. Depends on: none.

**Show on video:**

- [ ] A handler starts a slow task, the UI stays responsive, and `on_done` runs on the UI thread
- [ ] Cancelling drops the result
- [ ] Progress updates arrive in order
- [ ] Works with and without the `tokio` feature

### Step 390: Data source components: databases and files

**Issue:** [#840](https://github.com/KenSuenobu/rust-pushrod/issues/840) `chassis: [14.2] Data source components: databases and files`

**Effort:** L

**Delivers:** Components that connect to SQLite, PostgreSQL, or MySQL through `sqlx`, or read and write JSON, TOML, or CSV through serde.

**Builds on:** Not parallelizable. Depends on: Chassis [14.1](#141-background-work-bridge-run-tasks-off-the-ui-thread-and-post-results-back) Background work bridge: run tasks off the UI thread and post results back; Chassis [13.3](#133-non-visual-components-and-the-component-tray) Non-visual components and the component tray.

**Show on video:**

- [ ] A SQLite and a PostgreSQL source can be placed, configured, and tested from Chassis
- [ ] A JSON file source loads into a typed `Vec<T>`
- [ ] A password typed into a connection string triggers a warning and isn't saved by default

### Step 391: Query designer: SQL to typed Rust

**Issue:** [#841](https://github.com/KenSuenobu/rust-pushrod/issues/841) `chassis: [14.3] Query designer: SQL to typed Rust`

**Effort:** L

**Delivers:** Write a query, run it against the database, and generate a typed row struct and query function.

**Builds on:** Parallelizable. Depends on: Chassis [14.2](#142-data-source-components-databases-and-files) Data source components: databases and files; Extra widgets 4.4 [#276](https://github.com/KenSuenobu/rust-pushrod/issues/276) Data grid (editable table).

**Show on video:**

- [ ] Running a query shows its results and column types
- [ ] The generated struct and function compile and return the same rows
- [ ] Editing the query regenerates the code

### Step 392: Data-aware binding: lists, tables, the data grid, and fields

**Issue:** [#842](https://github.com/KenSuenobu/rust-pushrod/issues/842) `chassis: [14.4] Data-aware binding: lists, tables, the data grid, and fields`

**Effort:** XL

**Delivers:** Bind a list, table, data grid, or a set of fields to a data source; edits write back; master–detail forms are one setting.

**Builds on:** Not parallelizable. Depends on: Chassis [14.3](#143-query-designer-sql-to-typed-rust) Query designer: SQL to typed Rust; Chassis 4.6 ([#222](https://github.com/KenSuenobu/rust-pushrod/issues/222)) Data bindings in the inspector; Extra widgets 4.4 [#276](https://github.com/KenSuenobu/rust-pushrod/issues/276) Data grid (editable table).

**Show on video:**

- [ ] A table bound to a query shows its rows; a data grid edits and saves them
- [ ] Fields follow the selected row
- [ ] A master–detail form reloads the detail when the master changes
- [ ] Database errors appear on the right field and nothing is lost

### Step 393: Report designer: banded reports

**Issue:** [#843](https://github.com/KenSuenobu/rust-pushrod/issues/843) `chassis: [14.5] Report designer: banded reports`

**Effort:** XL

**Delivers:** Design printable reports with header, group, detail, and footer bands, bound to a data source, with a preview.

**Builds on:** Parallelizable. Depends on: Chassis [14.2](#142-data-source-components-databases-and-files) Data source components: databases and files.

**Show on video:**

- [ ] A grouped report with totals can be designed and previewed from the sample database
- [ ] Page headers, footers, and page numbers work across pages
- [ ] The report renders from code with new data

### Step 394: Report output: PDF export and printing

**Issue:** [#844](https://github.com/KenSuenobu/rust-pushrod/issues/844) `chassis: [14.6] Report output: PDF export and printing`

**Effort:** L

**Delivers:** Export a report to PDF, and print it through the operating system.

**Builds on:** Parallelizable. Depends on: Chassis [14.5](#145-report-designer-banded-reports) Report designer: banded reports.

**Show on video:**

- [ ] A report exports to a PDF with selectable text that matches the preview
- [ ] Print opens the platform's print path with the PDF
- [ ] Large reports (10,000 rows) export in under 5 s

### Step 395: Test explorer

**Issue:** [#845](https://github.com/KenSuenobu/rust-pushrod/issues/845) `chassis: [15.1] Test explorer`

**Effort:** M

**Delivers:** Find, run, and rerun the project's tests from Chassis, with results in a tree and failures linked to source.

**Builds on:** Not parallelizable. Depends on: Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run; Extra widgets 4.1 [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55) Tree view (outline); Extra widgets 4.10 [#277](https://github.com/KenSuenobu/rust-pushrod/issues/277) Filter field (live filter for lists, tables, and trees).

**Show on video:**

- [ ] Tests are listed and run, with results in the tree
- [ ] Clicking a failure opens the source at the assertion
- [ ] Debug runs one test under the debugger
- [ ] Works with and without nextest

### Step 396: UI test recorder

**Issue:** [#846](https://github.com/KenSuenobu/rust-pushrod/issues/846) `chassis: [15.2] UI test recorder`

**Effort:** L

**Delivers:** Click and type through a form in the preview and get a headless Pushrod test that replays it.

**Builds on:** Not parallelizable. Depends on: Chassis 3.9 ([#202](https://github.com/KenSuenobu/rust-pushrod/issues/202)) Form preview; Chassis [15.1](#151-test-explorer) Test explorer; Pushrod 7.2 [#70](https://github.com/KenSuenobu/rust-pushrod/issues/70) Golden-image rendering tests.

**Show on video:**

- [ ] Recording a short session produces a test that passes when run
- [ ] Tests refer to widgets by name and survive layout changes
- [ ] The `pushrod::testing` helpers are documented and usable by hand

### Step 397: Checks while recording: properties and golden screenshots

**Issue:** [#847](https://github.com/KenSuenobu/rust-pushrod/issues/847) `chassis: [15.3] Checks while recording: properties and golden screenshots`

**Effort:** M

**Delivers:** While recording, add checks on a widget's text or state, or a golden screenshot of the form.

**Builds on:** Parallelizable. Depends on: Chassis [15.2](#152-ui-test-recorder) UI test recorder.

**Show on video:**

- [ ] Checks added while recording appear in the generated test and pass
- [ ] A screenshot check creates a golden image and fails when the form changes

### Step 398: Golden image review

**Issue:** [#848](https://github.com/KenSuenobu/rust-pushrod/issues/848) `chassis: [15.4] Golden image review`

**Effort:** S

**Delivers:** When a golden test fails, compare the expected and actual images and accept the new one with a click.

**Builds on:** Parallelizable. Depends on: Chassis [15.1](#151-test-explorer) Test explorer; Pushrod 7.2 [#70](https://github.com/KenSuenobu/rust-pushrod/issues/70) Golden-image rendering tests.

**Show on video:**

- [ ] A failing golden test shows expected, actual, and differences
- [ ] Accepting updates the golden file and the test passes on rerun

### Step 399: Code coverage in the gutter

**Issue:** [#849](https://github.com/KenSuenobu/rust-pushrod/issues/849) `chassis: [15.5] Code coverage in the gutter`

**Effort:** M

**Delivers:** Run tests with coverage and show which lines ran.

**Builds on:** Parallelizable. Depends on: Chassis [15.1](#151-test-explorer) Test explorer.

**Show on video:**

- [ ] Running with coverage marks covered and uncovered lines
- [ ] Percentages appear per file
- [ ] Without `cargo-llvm-cov`, Chassis explains how to install it

### Step 400: Checkpoint: Chassis v3 V3.3: Data and testing

**Video:** Show everything in phase V3.3 working together.

### Step 401: Embed Pushrod in an existing SDL application

**Issue:** [#800](https://github.com/KenSuenobu/rust-pushrod/issues/800) `pushrod: [13.5] Embed Pushrod in an existing SDL application`

**Effort:** M

**Delivers:** Draw Pushrod widgets into a renderer and window the application already owns, and feed it the application's events.

**Builds on:** step 220.

**Show on video:**

- [ ] The example game draws Pushrod menus inside its own loop on SDL2 and SDL3
- [ ] Input goes to Pushrod only when it should (focus and capture rules)
- [ ] Pushrod never presents or polls in embedded mode

### Step 402: Kiosks and single-board computers without a desktop

**Issue:** [#802](https://github.com/KenSuenobu/rust-pushrod/issues/802) `pushrod: [13.7] Kiosks and single-board computers without a desktop`

**Effort:** M

**Delivers:** Run Pushrod full screen on Linux with no desktop (SDL's KMSDRM), documented for Raspberry Pi and similar boards.

**Builds on:** step 353, step 350.

**Show on video:**

- [ ] An example runs full screen on a Raspberry Pi with no desktop
- [ ] Touch and the on-screen keyboard work
- [ ] The guide is published

### Step 403: Open existing Cargo crates and workspaces

**Issue:** [#850](https://github.com/KenSuenobu/rust-pushrod/issues/850) `chassis: [16.1] Open existing Cargo crates and workspaces`

**Effort:** L

**Delivers:** Add Chassis forms to an existing crate, or to one package of a workspace, without moving any files.

**Builds on:** Not parallelizable. Depends on: Chassis 2.1 ([#164](https://github.com/KenSuenobu/rust-pushrod/issues/164)) Project model; Chassis 6.1 ([#165](https://github.com/KenSuenobu/rust-pushrod/issues/165)) Code generation rules.

**Show on video:**

- [ ] An existing binary crate can be adopted, with the changes previewed first
- [ ] One package in a multi-package workspace can be adopted
- [ ] The rest of the code is untouched and still builds

### Step 404: rustfmt and Clippy

**Issue:** [#852](https://github.com/KenSuenobu/rust-pushrod/issues/852) `chassis: [16.3] rustfmt and Clippy`

**Effort:** M

**Delivers:** Format on save with rustfmt and show Clippy findings in the error list and the code view.

**Builds on:** Parallelizable. Depends on: Chassis 6.3 ([#204](https://github.com/KenSuenobu/rust-pushrod/issues/204)) Error list; Chassis 5.4 ([#189](https://github.com/KenSuenobu/rust-pushrod/issues/189)) Code view.

**Show on video:**

- [ ] Saving formats the file with the project's settings
- [ ] Clippy findings appear in the error list and the code view
- [ ] Suggested fixes apply with one click

### Step 405: F1 help: widget documentation and Rust docs

**Issue:** [#853](https://github.com/KenSuenobu/rust-pushrod/issues/853) `chassis: [16.4] F1 help: widget documentation and Rust docs`

**Effort:** S

**Delivers:** F1 on a widget, a property, or a Rust symbol opens its documentation.

**Builds on:** Parallelizable. Depends on: Chassis 5.8 ([#223](https://github.com/KenSuenobu/rust-pushrod/issues/223)) Code intelligence with rust-analyzer; Chassis [13.5](#135-design-time-api-for-widget-libraries) Design-time API for widget libraries.

**Show on video:**

- [ ] F1 on a button opens the button page
- [ ] F1 on a property opens its section
- [ ] F1 on a `Vec` method opens its docs

### Step 406: Run configurations

**Issue:** [#854](https://github.com/KenSuenobu/rust-pushrod/issues/854) `chassis: [16.5] Run configurations`

**Effort:** M

**Delivers:** Named ways to run the app: profile, features, arguments, environment, and working directory.

**Builds on:** Parallelizable. Depends on: Chassis 6.2 ([#196](https://github.com/KenSuenobu/rust-pushrod/issues/196)) Build and run; Chassis 1.5 ([#200](https://github.com/KenSuenobu/rust-pushrod/issues/200)) Workspace settings; Chassis 6.6 ([#224](https://github.com/KenSuenobu/rust-pushrod/issues/224)) Build targets, including the Atari ST.

**Show on video:**

- [ ] Several configurations can be created and switched
- [ ] Run and Debug use the active configuration
- [ ] Environment variables from `.env` are applied

### Step 407: Bridge protocol: Chassis commands for other editors

**Issue:** [#855](https://github.com/KenSuenobu/rust-pushrod/issues/855) `chassis: [17.1] Bridge protocol: Chassis commands for other editors`

**Effort:** M

**Delivers:** A versioned local protocol through which an IDE extension finds a running Chassis, opens a project or form, and calls designer commands.

**Builds on:** Not parallelizable. Depends on: Chassis 9.1 ([#312](https://github.com/KenSuenobu/rust-pushrod/issues/312)) Command catalog: every designer command by name, with typed arguments; Chassis 9.2 ([#313](https://github.com/KenSuenobu/rust-pushrod/issues/313)) MCP server inside Chassis.

**Show on video:**

- [ ] A test client discovers a running Chassis, opens a form, and selects a widget
- [ ] `handlersForFile` returns each handler's widget, event, and line
- [ ] Requests without the token are refused
- [ ] An older client is told which methods are missing

### Step 408: VS Code extension

**Issue:** [#856](https://github.com/KenSuenobu/rust-pushrod/issues/856) `chassis: [17.2] VS Code extension`

**Effort:** L

**Delivers:** Open in Chassis, code lenses on handlers, Show in designer, handler sync, and Debug from Chassis's configuration.

**Builds on:** Parallelizable. Depends on: Chassis [17.1](#171-bridge-protocol-chassis-commands-for-other-editors) Bridge protocol: Chassis commands for other editors; Chassis [10.1](#101-debug-configurations-for-vs-code-and-rustrover) Debug configurations for VS Code and RustRover.

**Show on video:**

- [ ] Open in Chassis opens the form in the designer
- [ ] Each handler shows a code lens naming its widget and event, and Show in designer selects the widget
- [ ] Generating a handler in Chassis updates the lenses without a reload
- [ ] Debug in VS Code from Chassis starts a debug session
- [ ] The extension works without Chassis running and says how to start it

### Step 409: IntelliJ and RustRover plugin

**Issue:** [#857](https://github.com/KenSuenobu/rust-pushrod/issues/857) `chassis: [17.3] IntelliJ and RustRover plugin`

**Effort:** L

**Delivers:** The same features as the VS Code extension for RustRover and IntelliJ IDEA with the Rust plugin, plus event breakpoints.

**Builds on:** Parallelizable. Depends on: Chassis [17.1](#171-bridge-protocol-chassis-commands-for-other-editors) Bridge protocol: Chassis commands for other editors; Chassis [10.3](#103-event-breakpoints-in-the-generated-debug-configurations) Event breakpoints in the generated debug configurations.

**Show on video:**

- [ ] Open in Chassis and Show in designer work in RustRover
- [ ] Turning on an event breakpoint in Chassis adds a breakpoint on the handler in RustRover
- [ ] Debug from Chassis starts RustRover's run configuration from 10.1

### Step 410: Run on another target: Wine, QEMU, or a device

**Issue:** [#862](https://github.com/KenSuenobu/rust-pushrod/issues/862) `chassis: [18.5] Run on another target: Wine, QEMU, or a device`

**Effort:** L

**Delivers:** Run the active target's build where the computer can: natively, under Wine, under QEMU through `cross`, or copied to a device.

**Builds on:** Parallelizable. Depends on: Chassis [18.4](#184-build-for-every-target) Build for every target; Chassis [16.5](#165-run-configurations) Run configurations.

**Show on video:**

- [ ] A Windows build runs under Wine from Chassis on Linux
- [ ] A Linux ARM64 build runs under QEMU through `cross run`
- [ ] Copy to device runs the app on a Raspberry Pi and streams its output
- [ ] Targets that can't run here say how to run them

### Step 411: Package for each target

**Issue:** [#863](https://github.com/KenSuenobu/rust-pushrod/issues/863) `chassis: [18.6] Package for each target`

**Effort:** M

**Delivers:** Use Chassis's packaging (7.4) for every target: installers or archives per operating system.

**Builds on:** Parallelizable. Depends on: Chassis [18.4](#184-build-for-every-target) Build for every target; Chassis 7.4 ([#206](https://github.com/KenSuenobu/rust-pushrod/issues/206)) Packaging and releases.

**Show on video:**

- [ ] Package all produces one package per ready target
- [ ] Package names include version and target
- [ ] A checksum file lists every package

### Step 412: CI workflow generator

**Issue:** [#864](https://github.com/KenSuenobu/rust-pushrod/issues/864) `chassis: [18.7] CI workflow generator`

**Effort:** M

**Delivers:** Write a GitHub Actions workflow that builds, checks, and packages every project target on the right runner.

**Builds on:** Parallelizable. Depends on: Chassis [18.4](#184-build-for-every-target) Build for every target; Chassis [12.5](#125-chassis-check-validate-a-project-in-ci) `chassis check`: validate a project in CI.

**Show on video:**

- [ ] The generated workflow builds every project target, including macOS on a macOS runner
- [ ] It runs `chassis check` and uploads the packages
- [ ] Changing targets updates the matrix and keeps hand edits

### Step 413: Preview variants: several sizes and scale factors at once

**Issue:** [#865](https://github.com/KenSuenobu/rust-pushrod/issues/865) `chassis: [19.1] Preview variants: several sizes and scale factors at once`

**Effort:** M

**Delivers:** Show a form at several window sizes and scale factors side by side, updating as it's edited.

**Builds on:** Parallelizable. Depends on: Chassis 3.9 ([#202](https://github.com/KenSuenobu/rust-pushrod/issues/202)) Form preview; Chassis 3.11 ([#221](https://github.com/KenSuenobu/rust-pushrod/issues/221)) Accessibility and usability checks.

**Show on video:**

- [ ] Three variants render side by side and update with edits
- [ ] Clipped text and overlaps are marked
- [ ] Variants are remembered per form

### Step 414: Pseudo-localization and language preview

**Issue:** [#866](https://github.com/KenSuenobu/rust-pushrod/issues/866) `chassis: [19.2] Pseudo-localization and language preview`

**Effort:** M

**Delivers:** Preview a form in each language, and in a pseudo-locale that lengthens and accents every string to find truncation early.

**Builds on:** Parallelizable. Depends on: Chassis [19.1](#191-preview-variants-several-sizes-and-scale-factors-at-once) Preview variants: several sizes and scale factors at once; Chassis 2.9 ([#218](https://github.com/KenSuenobu/rust-pushrod/issues/218)) Localization.

**Show on video:**

- [ ] Switching language shows the translated form
- [ ] The pseudo-locale lengthens every resource string and reveals hard-coded ones
- [ ] Truncation is marked

### Step 415: Theme preview

**Issue:** [#867](https://github.com/KenSuenobu/rust-pushrod/issues/867) `chassis: [19.3] Theme preview`

**Effort:** S

**Delivers:** Preview forms with each theme once Pushrod theming exists.

**Builds on:** Parallelizable. Depends on: Chassis [19.1](#191-preview-variants-several-sizes-and-scale-factors-at-once) Preview variants: several sizes and scale factors at once; Pushrod 8.1 [#74](https://github.com/KenSuenobu/rust-pushrod/issues/74) Theme for colors and metrics (future).

**Show on video:**

- [ ] Each theme renders as a variant
- [ ] Contrast problems are reported per theme

### Step 416: Autosave and crash recovery

**Issue:** [#868](https://github.com/KenSuenobu/rust-pushrod/issues/868) `chassis: [19.4] Autosave and crash recovery`

**Effort:** M

**Delivers:** Chassis keeps a journal of unsaved changes and offers to restore them after a crash.

**Builds on:** Not parallelizable. Depends on: Chassis 2.2 ([#172](https://github.com/KenSuenobu/rust-pushrod/issues/172)) New, open, and save; Chassis [12.7](#127-diff-view) Diff view.

**Show on video:**

- [ ] Killing Chassis with unsaved edits and reopening offers to restore them
- [ ] Restored edits are identical to what was unsaved
- [ ] The journal is cleared on a normal save and exit

### Step 417: Local history

**Issue:** [#869](https://github.com/KenSuenobu/rust-pushrod/issues/869) `chassis: [19.5] Local history`

**Effort:** M

**Delivers:** Every save keeps a snapshot, so earlier versions of a form or file can be compared and restored without source control.

**Builds on:** Parallelizable. Depends on: Chassis [19.4](#194-autosave-and-crash-recovery) Autosave and crash recovery; Chassis [12.1](#121-canonical-text-rendering-of-form-and-resource-files) Canonical text rendering of form and resource files; Chassis [12.7](#127-diff-view) Diff view; Chassis [12.6](#126-visual-diff-compare-two-versions-of-a-form) Visual diff: compare two versions of a form.

**Show on video:**

- [ ] Each save creates a snapshot
- [ ] Comparing and restoring a snapshot works
- [ ] Old snapshots are pruned by the settings

### Step 418: Plugin API: commands, panels, generators, and checks

**Issue:** [#870](https://github.com/KenSuenobu/rust-pushrod/issues/870) `chassis: [20.1] Plugin API: commands, panels, generators, and checks`

**Effort:** XL

**Delivers:** Plugins run as separate processes, call the command catalog, add commands and menu items, show panels built from form files, and add project checks.

**Builds on:** Not parallelizable. Depends on: Chassis 9.1 ([#312](https://github.com/KenSuenobu/rust-pushrod/issues/312)) Command catalog: every designer command by name, with typed arguments; Chassis [12.5](#125-chassis-check-validate-a-project-in-ci) `chassis check`: validate a project in CI.

**Show on video:**

- [ ] A sample plugin adds a command, a panel, and a check, written with `chassis-plugin`
- [ ] The panel's form is drawn by Chassis and its buttons call back into the plugin
- [ ] Plugin commands undo through Chassis
- [ ] A crashing plugin doesn't affect Chassis

### Step 419: Plugin manager and permissions

**Issue:** [#871](https://github.com/KenSuenobu/rust-pushrod/issues/871) `chassis: [20.2] Plugin manager and permissions`

**Effort:** L

**Delivers:** Install, enable, disable, and update plugins, and grant each only the permissions it needs.

**Builds on:** Parallelizable. Depends on: Chassis [20.1](#201-plugin-api-commands-panels-generators-and-checks) Plugin API: commands, panels, generators, and checks; Chassis 9.7 ([#318](https://github.com/KenSuenobu/rust-pushrod/issues/318)) Assistant activity, review mode, and safety.

**Show on video:**

- [ ] Installing a plugin shows its permissions and requires confirmation
- [ ] Calls outside granted permissions are refused
- [ ] Plugins can be enabled per project and disabled

### Step 420: Start page

**Issue:** [#872](https://github.com/KenSuenobu/rust-pushrod/issues/872) `chassis: [20.3] Start page`

**Effort:** S

**Delivers:** A first screen with recent projects, new-project templates, the example projects, and what's new.

**Builds on:** Parallelizable. Depends on: Chassis 6.4 ([#205](https://github.com/KenSuenobu/rust-pushrod/issues/205)) Project templates; Chassis [16.1](#161-open-existing-cargo-crates-and-workspaces) Open existing Cargo crates and workspaces.

**Show on video:**

- [ ] The start page shows recent projects, templates, examples, and the tutorial
- [ ] Opening an example copies it and opens it
- [ ] It can be turned off

### Step 421: Interactive tutorial: build your first form

**Issue:** [#873](https://github.com/KenSuenobu/rust-pushrod/issues/873) `chassis: [20.4] Interactive tutorial: build your first form`

**Effort:** L

**Delivers:** A guided tour that has the user build a small working app in Chassis, one highlighted step at a time.

**Builds on:** Parallelizable. Depends on: Chassis [20.3](#203-start-page) Start page; Extra widgets 1.3 [#254](https://github.com/KenSuenobu/rust-pushrod/issues/254) Popover: a floating panel anchored to a control; Chassis 9.1 ([#312](https://github.com/KenSuenobu/rust-pushrod/issues/312)) Command catalog: every designer command by name, with typed arguments.

**Show on video:**

- [ ] A new user can complete the tutorial and run the resulting app
- [ ] Each step detects completion and moves on
- [ ] The tour can be skipped, resumed, and restarted

### Step 422: Checkpoint: Chassis v3 V3.4: Integration, IDE bridges, polish, and extensibility

**Video:** Show everything in phase V3.4 working together.

### Step 423: Code folding

**Issue:** [#874](https://github.com/KenSuenobu/rust-pushrod/issues/874) `chassis: [21.1] Code folding`

**Effort:** M

**Delivers:** Fold functions, blocks, `impl`s, modules, comments, and `use` groups.

**Builds on:** Parallelizable. Depends on: Pushrod 11.5 [#146](https://github.com/KenSuenobu/rust-pushrod/issues/146) Chassis: Code editor syntax highlighting with tree-sitter.

**Show on video:**

- [ ] Functions, impls, modules, comments, and use groups fold
- [ ] Folds survive edits elsewhere in the file
- [ ] Find unfolds a match inside a fold

### Step 424: Multiple cursors and column selection

**Issue:** [#875](https://github.com/KenSuenobu/rust-pushrod/issues/875) `chassis: [21.2] Multiple cursors and column selection`

**Effort:** L

**Delivers:** Edit in several places at once: add cursors with Alt+click or Ctrl+D, and select columns with Alt+drag.

**Builds on:** Parallelizable. Depends on: Pushrod 11.1 [#142](https://github.com/KenSuenobu/rust-pushrod/issues/142) Chassis: Code editor crate and editing core; Pushrod 11.4 [#145](https://github.com/KenSuenobu/rust-pushrod/issues/145) Chassis: Code editor undo and redo.

**Show on video:**

- [ ] Typing, deleting, and pasting work at every cursor
- [ ] Ctrl+D and Ctrl+Shift+L add cursors at matches
- [ ] Column selection works
- [ ] Each multi-cursor edit undoes as one step

### Step 425: Minimap

**Issue:** [#876](https://github.com/KenSuenobu/rust-pushrod/issues/876) `chassis: [21.3] Minimap`

**Effort:** M

**Delivers:** A narrow overview of the whole file at the right edge, for navigation.

**Builds on:** Parallelizable. Depends on: Pushrod 11.2 [#143](https://github.com/KenSuenobu/rust-pushrod/issues/143) Chassis: Code editor view: gutter, visible-line rendering, caret.

**Show on video:**

- [ ] The minimap shows the file and the visible region
- [ ] Clicking scrolls there
- [ ] Error and search markers appear

### Step 426: Find and replace across the project, with regular expressions

**Issue:** [#877](https://github.com/KenSuenobu/rust-pushrod/issues/877) `chassis: [21.4] Find and replace across the project, with regular expressions`

**Effort:** M

**Delivers:** Search and replace in all files, with regex, case, and whole-word options and a preview.

**Builds on:** Parallelizable. Depends on: Chassis 1.6 ([#216](https://github.com/KenSuenobu/rust-pushrod/issues/216)) Find in project.

**Show on video:**

- [ ] Replacing across files shows a preview and applies only checked matches
- [ ] Regex capture groups work
- [ ] Strings in the resource file are replaced through undoable edits

### Step 427: Snippets

**Issue:** [#878](https://github.com/KenSuenobu/rust-pushrod/issues/878) `chassis: [21.5] Snippets`

**Effort:** M

**Delivers:** Insert common code with a few keystrokes: handler bodies, dialog calls, task spawns, with tab stops.

**Builds on:** Parallelizable. Depends on: Pushrod 11.3 [#144](https://github.com/KenSuenobu/rust-pushrod/issues/144) Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods.

**Show on video:**

- [ ] Typing a prefix and Tab inserts the snippet with tab stops
- [ ] Built-in Pushrod snippets compile once filled in
- [ ] User snippets can be added

### Step 428: Checkpoint: Chassis v3 V3.5: Optional: code editor tier 2

**Video:** Show everything in phase V3.5 working together, and release Chassis v3.

## Part 18: Chassis on the web

Phases W2 to W4 of [the Chassis on the web roadmap](ROADMAP_CHASSIS_WEB.md#work-order). Programs made from a database table or an API, forms to try in the page, projects saved to and built by GitHub, sharing by link, and a Chassis server that people run themselves. The browser version itself (phase W1, steps 480 to 485) is at the end of Part 13. There is no hosted service: projects live in the browser, the user's GitHub, or the user's own server.

### Step 486: App from a database table

**Issue:** [#970](https://github.com/KenSuenobu/rust-pushrod/issues/970) `chassis: [33.1] App from a database table`

**Effort:** M

**Delivers:** Choose a table and get a list, an edit form and search, already connected.

**Builds on:** Step 390 (#840), step 391 (#841), step 392 (#842).

**Show on video:**

- [ ] A two-table SQLite sample gives a program that lists, edits, adds, searches and deletes, with no code written
- [ ] The forms can be changed like any other
- [ ] No password is stored in the project

### Step 487: Try It: try a form in the page before it is built

**Issue:** [#961](https://github.com/KenSuenobu/rust-pushrod/issues/961) `chassis: [30.5] Try It: try a form in the page before it is built`

**Effort:** M

**Delivers:** Try a form in the browser: its layout, its looks and its ready-made checks work, and anything written in Rust says so.

**Builds on:** Step 482 (30.3), step 224 (#202).

**Show on video:**

- [ ] A sign-in form with checks can be tried in the page
- [ ] A Rust handler is announced, never silently ignored
- [ ] The built program checks its fields exactly as Try It does

### Step 488: HTTP data source

**Issue:** [#971](https://github.com/KenSuenobu/rust-pushrod/issues/971) `pushrod: [33.2] HTTP data source`

**Effort:** M

**Delivers:** A data source that reads and writes JSON over HTTP, for binding forms to a web service.

**Builds on:** Step 389 (#839), step 390 (#840).

**Show on video:**

- [ ] A list fills from a sample service, and an edit is saved back
- [ ] The window never freezes, even when the service hangs
- [ ] A key typed into the form file gives a warning

### Step 489: App from an OpenAPI file

**Issue:** [#972](https://github.com/KenSuenobu/rust-pushrod/issues/972) `chassis: [33.3] App from an OpenAPI file`

**Effort:** M

**Delivers:** Open an API description and get forms for the things in it.

**Builds on:** Step 488 (33.2), step 486 (33.1).

**Show on video:**

- [ ] A sample pet-shop description gives a working program
- [ ] Checks in the file are checks on the form
- [ ] An operation it can't use is listed, not dropped silently

### Step 490: Checkpoint: Chassis on the web W2: Forms to try, and programs from data

**Video:** Make a program from a database table and another from an API description, and run a form in the page with Try It.

### Step 491: Sign in with GitHub

**Issue:** [#963](https://github.com/KenSuenobu/rust-pushrod/issues/963) `chassis: [31.1] Sign in with GitHub`

**Effort:** M

**Delivers:** Let browser Chassis work with the repositories the user picks, and nothing else.

**Builds on:** Step 482 (30.3).

**Show on video:**

- [ ] Only the chosen repositories can be read or written
- [ ] The helper keeps no state, shown by its code and a test
- [ ] Signing out removes the token everywhere

### Step 492: Open and save projects in a repository

**Issue:** [#964](https://github.com/KenSuenobu/rust-pushrod/issues/964) `chassis: [31.2] Open and save projects in a repository`

**Effort:** M

**Delivers:** Open a Chassis project from GitHub, and save it as a commit.

**Builds on:** Step 491 (31.1), step 480 (30.1).

**Show on video:**

- [ ] A project saved in the browser opens in desktop Chassis from a clone
- [ ] Two people saving at once never lose work
- [ ] Files Chassis doesn't own are never changed

### Step 493: Build with GitHub Actions

**Issue:** [#965](https://github.com/KenSuenobu/rust-pushrod/issues/965) `chassis: [31.3] Build with GitHub Actions`

**Effort:** M

**Delivers:** Add a workflow that builds the program for Windows, macOS and Linux, and show the result in Chassis.

**Builds on:** Step 492 (31.2).

**Show on video:**

- [ ] A project made only in the browser gives a Windows program that runs
- [ ] A compile error opens the right line
- [ ] No permission beyond contents is asked for before this is used

### Step 494: Share a form by link

**Issue:** [#966](https://github.com/KenSuenobu/rust-pushrod/issues/966) `chassis: [31.4] Share a form by link`

**Effort:** S

**Delivers:** Send a link that opens a form in Try It, for feedback.

**Builds on:** Step 487 (30.5).

**Show on video:**

- [ ] A shared form opens and works with nothing installed
- [ ] The project in the link is in no server log
- [ ] A hostile link can't act without a click

### Step 495: Template gallery

**Issue:** [#967](https://github.com/KenSuenobu/rust-pushrod/issues/967) `chassis: [31.5] Template gallery`

**Effort:** S

**Delivers:** Start from a finished program: open it, change it, keep it.

**Builds on:** Step 487 (30.5), step 227 (#205).

**Show on video:**

- [ ] Each template opens, runs in Try It and builds
- [ ] A template is used in two clicks
- [ ] Adding one needs only a folder

### Step 496: Checkpoint: Chassis on the web W3: GitHub, sharing and the gallery

**Video:** Make a project in the browser, save it to a repository, build it with GitHub Actions, and share a form by link.

### Step 497: Chassis server in a container

**Issue:** [#968](https://github.com/KenSuenobu/rust-pushrod/issues/968) `chassis: [32.1] Chassis server in a container`

**Effort:** M

**Delivers:** `chassis serve`: Chassis in the browser, with projects in a folder you choose.

**Builds on:** Step 481 (30.2), step 480 (30.1).

**Show on video:**

- [ ] One command gives a working Chassis with a project folder
- [ ] It can't be reached from another computer by default
- [ ] Paths outside the folder are refused

### Step 498: Build and run on your server

**Issue:** [#969](https://github.com/KenSuenobu/rust-pushrod/issues/969) `chassis: [32.2] Build and run on your server`

**Effort:** L

**Delivers:** Run compiles the project on your server and shows the program in the browser tab.

**Builds on:** Step 497 (32.1).

**Show on video:**

- [ ] Drop a button, write a line, press Run, and click it, all in the browser
- [ ] A build that never ends is stopped
- [ ] A build can't read another project's folder

### Step 499: Checkpoint: Chassis on the web W4: Your own server

**Video:** Start the container, design a form in the browser, press Run, and use the program in the tab.

## Part 19: Chassis v4

The fourth release, in the four phases of [the Chassis v4 roadmap](ROADMAP_CHASSIS_V4.md#work-order). Rewinding a running program, formulas written as Rust, flow diagrams, a form map and form states, an outline for arranging widgets, windows for command-line tools, nine more widgets, and updates, crash reports, gamepads, spell checking and scripts for finished applications. The form importers (epic 27) are in Part 13. Issues with `pushrod:` and `extra-widgets:` titles change those crates.

### Step 434: Lock and hide widgets while designing

**Issue:** [#902](https://github.com/KenSuenobu/rust-pushrod/issues/902) `chassis: [23.1] Lock and hide widgets while designing`

**Effort:** S

**Delivers:** Lock finished widgets so a stray drag can't move them, and hide a container to work on what is under it.

**Builds on:** None.

**Show on video:**

- [ ] A locked widget can't be moved, sized or deleted with the mouse or keyboard
- [ ] Hiding never changes the resource file or the running program
- [ ] Each command is undoable

### Step 435: Keep a palette tool to place several widgets

**Issue:** [#903](https://github.com/KenSuenobu/rust-pushrod/issues/903) `chassis: [23.2] Keep a palette tool to place several widgets`

**Effort:** S

**Delivers:** Hold Shift while choosing a widget, and every click places another until Escape.

**Builds on:** None.

**Show on video:**

- [ ] Eight labels can be placed with one visit to the palette
- [ ] Escape returns to selecting
- [ ] A plain click still places one

### Step 436: Copy the look of a widget

**Issue:** [#907](https://github.com/KenSuenobu/rust-pushrod/issues/907) `chassis: [23.6] Copy the look of a widget`

**Effort:** S

**Delivers:** Copy one widget's appearance and paste it onto others, without touching their text, names or events.

**Builds on:** None.

**Show on video:**

- [ ] Text, names, bindings and handlers never change
- [ ] Works between different widget types
- [ ] One undo step

### Step 437: Find widgets and resources

**Issue:** [#909](https://github.com/KenSuenobu/rust-pushrod/issues/909) `chassis: [23.8] Find widgets and resources`

**Effort:** S

**Delivers:** One search box for widget names, text, handlers and resources in the whole project.

**Builds on:** None.

**Show on video:**

- [ ] Typing part of a label's text finds the label
- [ ] Choosing a result opens and selects it
- [ ] A 50-form project answers as you type

### Step 438: Shortcut and mnemonic check

**Issue:** [#912](https://github.com/KenSuenobu/rust-pushrod/issues/912) `chassis: [23.11] Shortcut and mnemonic check`

**Effort:** S

**Delivers:** Warn when two menu items or buttons use the same key, and offer free ones.

**Builds on:** step 223 (#201) Menu editor, for menu items.

**Show on video:**

- [ ] Two actions with one key are listed, with both places
- [ ] Each language is checked separately
- [ ] Suggestions never collide

### Step 439: Tab order separate from drawing order

**Issue:** [#915](https://github.com/KenSuenobu/rust-pushrod/issues/915) `pushrod: [23.14] Tab order separate from drawing order`

**Effort:** S

**Delivers:** Let a form keep its Tab order apart from the order its widgets are drawn in, so restacking never moves the Tab key.

**Builds on:** None.

**Show on video:**

- [ ] Bring to Front leaves the Tab order unchanged
- [ ] Changing the Tab order leaves the drawing unchanged
- [ ] The version 1 sample forms load and Tab exactly as before

### Step 440: Set the Tab order from widget positions

**Issue:** [#906](https://github.com/KenSuenobu/rust-pushrod/issues/906) `chassis: [23.5] Set the Tab order from widget positions`

**Effort:** S

**Delivers:** Set a container's Tab order from where its widgets are: top to bottom, or left to right.

**Builds on:** step 439 (23.14).

**Show on video:**

- [ ] A shuffled two-column form gets the expected Tab order in one command
- [ ] The drawing order doesn't change
- [ ] One undo step

### Step 441: Form outline: arrange, restack and nest widgets

**Issue:** [#911](https://github.com/KenSuenobu/rust-pushrod/issues/911) `chassis: [23.10] Form outline: arrange, restack and nest widgets`

**Effort:** M

**Delivers:** A tree of the form's containers and widgets, listed front to back: drag to change what is drawn on top, or to move a widget into another container.

**Builds on:** step 269 (#55) Tree view, step 434 (23.1), step 439 (23.14).

**Show on video:**

- [ ] Dragging a row changes what is drawn on top, and leaves the Tab order alone
- [ ] Moving a widget to another container keeps its place on the form
- [ ] A completely covered widget is marked and can be selected
- [ ] Everything works from the keyboard, and each change is one undo step

### Step 442: Session recorder

**Issue:** [#923](https://github.com/KenSuenobu/rust-pushrod/issues/923) `pushrod: [26.1] Session recorder`

**Effort:** M

**Delivers:** Keep the last minute of events and widget changes in a debug build, within a fixed amount of memory.

**Builds on:** None (sent to Chassis through #818).

**Show on video:**

- [ ] Any moment in the buffer can be rebuilt exactly
- [ ] Recording costs under 5% of frame time in the Showcase
- [ ] Password text appears nowhere in the buffer, checked by a test

### Step 443: Tree table

**Issue:** [#934](https://github.com/KenSuenobu/rust-pushrod/issues/934) `extra-widgets: [28.1] Tree table`

**Effort:** M

**Delivers:** A tree with sortable, resizable columns, for files, tasks and processes.

**Builds on:** step 269 (#55).

**Show on video:**

- [ ] 100,000 rows scroll smoothly
- [ ] Sorting keeps each child under its parent
- [ ] Screen readers hear the level and column

### Step 444: Message list

**Issue:** [#935](https://github.com/KenSuenobu/rust-pushrod/issues/935) `extra-widgets: [28.2] Message list`

**Effort:** M

**Delivers:** A conversation: messages of any height, text that arrives as it is written, and older ones loaded on scrolling up.

**Builds on:** None (uses the rich text view).

**Show on video:**

- [ ] Adding 50 pieces of text a second stays smooth
- [ ] Scrolling up is never interrupted by new text
- [ ] Text can be selected across messages

### Step 445: Checkpoint: Chassis v4 V4.1: Quick comforts, the outline, the recorder, and two widgets

**Video:** Lock, place, sort, find and restack widgets on a busy form, then show everything in phase V4.1 working together.

### Step 446: Form map

**Issue:** [#916](https://github.com/KenSuenobu/rust-pushrod/issues/916) `chassis: [24.1] Form map`

**Effort:** M

**Delivers:** A picture of every form and which one opens which; draw a line to connect two.

**Builds on:** Step 331 (#624).

**Show on video:**

- [ ] Arrows appear for every handler that opens a form
- [ ] Drawing a line writes a handler that works as it is
- [ ] Forms nothing opens are marked

### Step 447: Formulas for properties, written as Rust

**Issue:** [#919](https://github.com/KenSuenobu/rust-pushrod/issues/919) `chassis: [25.1] Formulas for properties, written as Rust`

**Effort:** M

**Delivers:** Chassis turns a formula such as `=price * quantity` into a Rust function that runs when its inputs change.

**Builds on:** None.

**Show on video:**

- [ ] A total updates as either number changes
- [ ] The form file is the same before and after adding a formula
- [ ] Circular formulas are refused, naming the widgets
- [ ] Renaming a widget updates the function, or the build fails: it never goes on with the wrong widget

### Step 448: Formula editor in the inspector

**Issue:** [#920](https://github.com/KenSuenobu/rust-pushrod/issues/920) `chassis: [25.2] Formula editor in the inspector`

**Effort:** S

**Delivers:** Type `=` in any property to write a formula, with name completion, the current result and plain-language errors.

**Builds on:** Step 447 (25.1).

**Show on video:**

- [ ] Errors say what's wrong and where
- [ ] Opening the form again shows the formula
- [ ] A function changed by hand is never overwritten

### Step 449: Rewind timeline

**Issue:** [#924](https://github.com/KenSuenobu/rust-pushrod/issues/924) `chassis: [26.2] Rewind timeline`

**Effort:** M

**Delivers:** Drag a slider back through the recording and see the window, the widgets and the events at that moment.

**Builds on:** step 442 (26.1), step 359 (#818), step 360 (#819).

**Show on video:**

- [ ] Any property can be followed back to the event that set it
- [ ] Clicking an event opens its handler
- [ ] Resuming carries on from now, not from the past

### Step 450: A window for a command-line tool

**Issue:** [#932](https://github.com/KenSuenobu/rust-pushrod/issues/932) `pushrod: [27.6] A window for a command-line tool`

**Effort:** M

**Delivers:** Give any program that uses `clap` a form for its options, with a Run button and live output.

**Builds on:** None (builds on #625).

**Show on video:**

- [ ] A sample tool gets a working window in one line
- [ ] A path with spaces or quotes is passed correctly
- [ ] Stop ends the program

### Step 451: My palette: save widgets as a template

**Issue:** [#904](https://github.com/KenSuenobu/rust-pushrod/issues/904) `chassis: [23.3] My palette: save widgets as a template`

**Effort:** M

**Delivers:** Select widgets you have set up, name them, and they appear in the palette for every project.

**Builds on:** Step 379 (#833) is related, not required.

**Show on video:**

- [ ] A template made in one project can be placed in another
- [ ] Names are unique after placing
- [ ] A template can be exported and imported

### Step 452: Repeated widgets with one handler

**Issue:** [#905](https://github.com/KenSuenobu/rust-pushrod/issues/905) `chassis: [23.4] Repeated widgets with one handler`

**Effort:** M

**Delivers:** Turn a widget into a row or grid of numbered copies that share one handler, which is told which one was used.

**Builds on:** None.

**Show on video:**

- [ ] A 10-key pad is one handler
- [ ] The generated code is plain Rust with no macros the user must learn
- [ ] Adding a row keeps existing changes

### Step 453: Change a widget into another type

**Issue:** [#908](https://github.com/KenSuenobu/rust-pushrod/issues/908) `chassis: [23.7] Change a widget into another type`

**Effort:** M

**Delivers:** Turn a combo box into a list, or a text field into a text area, and keep its name, place, events and matching properties.

**Builds on:** None.

**Show on video:**

- [ ] Nothing is lost without being listed first
- [ ] Undo brings back the original exactly
- [ ] Generated accessors have the new type

### Step 454: Where is this used?

**Issue:** [#910](https://github.com/KenSuenobu/rust-pushrod/issues/910) `chassis: [23.9] Where is this used?`

**Effort:** M

**Delivers:** List everything that reads, sets or shows a widget or resource: handlers, bindings, formulas and form states.

**Builds on:** None.

**Show on video:**

- [ ] Every binding and handler that names the widget is listed
- [ ] Clicking an entry goes to it
- [ ] Deleting a used widget warns

### Step 455: Start position picker

**Issue:** [#913](https://github.com/KenSuenobu/rust-pushrod/issues/913) `chassis: [23.12] Start position picker`

**Effort:** S

**Delivers:** Drag a small picture of the window on a small picture of a screen to say where a form opens.

**Builds on:** None.

**Show on video:**

- [ ] Centered and last-position settings need no code
- [ ] A form too big for the chosen screen is marked

### Step 456: Named form states

**Issue:** [#917](https://github.com/KenSuenobu/rust-pushrod/issues/917) `pushrod: [24.2] Named form states`

**Effort:** M

**Delivers:** Give a form states such as `empty`, `loading` and `error`; each changes some properties, and one call switches between them.

**Builds on:** None.

**Show on video:**

- [ ] Switching changes every listed property in one frame
- [ ] Leaving a state restores the values
- [ ] Old resource files still load

### Step 457: Immediate window

**Issue:** [#926](https://github.com/KenSuenobu/rust-pushrod/issues/926) `chassis: [26.4] Immediate window`

**Effort:** S

**Delivers:** Type at the running program: read a property, set one, run an action, or work out a formula.

**Builds on:** Step 359 (#818).

**Show on video:**

- [ ] Reading and setting a property work without a rebuild
- [ ] Unknown commands suggest the nearest one
- [ ] Only works with debug builds

### Step 458: JSON viewer

**Issue:** [#937](https://github.com/KenSuenobu/rust-pushrod/issues/937) `extra-widgets: [28.4] JSON viewer`

**Effort:** S

**Delivers:** Browse JSON as a tree, with search, types, and copying a value or its path.

**Builds on:** step 443 (28.1).

**Show on video:**

- [ ] A 50 MB file opens without freezing the window
- [ ] Search finds names and values
- [ ] The copied path leads to the value

### Step 459: Checkpoint: Chassis v4 V4.2: The timeline, formulas, the form map, and command-line windows

**Video:** Rewind a program to find what changed a total, then show everything in phase V4.2 working together.

### Step 460: Flow view: see a handler as a diagram

**Issue:** [#921](https://github.com/KenSuenobu/rust-pushrod/issues/921) `chassis: [25.3] Flow view: see a handler as a diagram`

**Effort:** M

**Delivers:** A read-only flow diagram beside the code, drawn from the handler itself.

**Builds on:** None.

**Show on video:**

- [ ] Every branch and early return is in the diagram
- [ ] Selecting a box selects its code
- [ ] Code that doesn't parse shows the last good diagram, marked as old

### Step 461: Icon painter

**Issue:** [#914](https://github.com/KenSuenobu/rust-pushrod/issues/914) `chassis: [23.13] Icon painter`

**Effort:** M

**Delivers:** Draw and touch up icons inside Chassis: pencil, line, box, circle, fill, mirror, shift, and trim to size.

**Builds on:** None.

**Show on video:**

- [ ] A 32 by 32 icon can be drawn from nothing and used on a button
- [ ] Mask and selected image can be made from the picture
- [ ] Every stroke undoes

### Step 462: Design each form state

**Issue:** [#918](https://github.com/KenSuenobu/rust-pushrod/issues/918) `chassis: [24.3] Design each form state`

**Effort:** M

**Delivers:** Choose a state above the design surface, and your changes apply to that state only.

**Builds on:** Step 456 (24.2), step 331 (#624).

**Show on video:**

- [ ] Editing in `loading` leaves the normal look alone
- [ ] All states can be seen together
- [ ] A misspelled state name doesn't compile

### Step 463: Save and open recordings

**Issue:** [#925](https://github.com/KenSuenobu/rust-pushrod/issues/925) `chassis: [26.3] Save and open recordings`

**Effort:** S

**Delivers:** Save a recording to a file, send it with a bug report, and open it in another Chassis.

**Builds on:** step 449 (26.2), step 396 (#846).

**Show on video:**

- [ ] A recording opens on another computer
- [ ] The text can be reviewed or removed before saving
- [ ] A recording can become a UI test

### Step 464: Import Qt Designer forms

**Issue:** [#930](https://github.com/KenSuenobu/rust-pushrod/issues/930) `chassis: [27.4] Import Qt Designer forms`

**Effort:** S

**Delivers:** Read Qt `.ui` files with their layouts, widgets and connections.

**Builds on:** Step 430 (27.1); step 331 (#624) for connections.

**Show on video:**

- [ ] Layouts resize like the original
- [ ] Tab order comes across
- [ ] Unsupported connections are listed

### Step 465: Form from a sketch or screenshot

**Issue:** [#933](https://github.com/KenSuenobu/rust-pushrod/issues/933) `chassis: [27.7] Form from a sketch or screenshot`

**Effort:** S

**Delivers:** Give the assistant a picture, and it builds a draft form with real widgets and a layout.

**Builds on:** step 241 (#315), step 243 (#317), step 244 (#318).

**Show on video:**

- [ ] A photographed sketch of a login form gives a usable draft
- [ ] The whole draft is one undo step
- [ ] Nothing is sent before the user agrees

### Step 466: Card board

**Issue:** [#938](https://github.com/KenSuenobu/rust-pushrod/issues/938) `extra-widgets: [28.5] Card board`

**Effort:** M

**Delivers:** Columns of cards that can be dragged between them, for tasks and stages.

**Builds on:** None (uses drag and drop, #100).

**Show on video:**

- [ ] Every move can be made with the keyboard
- [ ] 1,000 cards scroll smoothly
- [ ] A refused move returns the card

### Step 467: Treemap

**Issue:** [#939](https://github.com/KenSuenobu/rust-pushrod/issues/939) `extra-widgets: [28.6] Treemap`

**Effort:** S

**Delivers:** Nested boxes sized by value: what is taking up the space?

**Builds on:** None.

**Show on video:**

- [ ] Areas match values within one pixel's rounding
- [ ] Every box can be reached by keyboard and read aloud
- [ ] 10,000 items draw in under 50 ms

### Step 468: Curve editor

**Issue:** [#940](https://github.com/KenSuenobu/rust-pushrod/issues/940) `extra-widgets: [28.7] Curve editor`

**Effort:** M

**Delivers:** Edit a line by dragging points and handles, for easing, volume and color curves.

**Builds on:** None (uses the canvas view).

**Show on video:**

- [ ] A curve can be edited with the keyboard alone
- [ ] Values never leave the limits
- [ ] The result can be used as an animation easing

### Step 469: Check for updates

**Issue:** [#943](https://github.com/KenSuenobu/rust-pushrod/issues/943) `pushrod: [29.1] Check for updates`

**Effort:** M

**Delivers:** Tell users about a new version and install it, with signed downloads.

**Builds on:** None; Chassis packaging for the signing step.

**Show on video:**

- [ ] A changed download is refused
- [ ] An older version is refused
- [ ] No request is made before the user agrees

### Step 470: Crash reports the user can read

**Issue:** [#944](https://github.com/KenSuenobu/rust-pushrod/issues/944) `pushrod: [29.2] Crash reports the user can read`

**Effort:** M

**Delivers:** After a crash, show what happened, let the user read the report, and send it only if they choose to.

**Builds on:** None.

**Show on video:**

- [ ] The report shown is exactly what is sent
- [ ] Nothing is sent without a click
- [ ] Works after a crash during start-up

### Step 471: Use an application with a gamepad

**Issue:** [#945](https://github.com/KenSuenobu/rust-pushrod/issues/945) `pushrod: [29.3] Use an application with a gamepad`

**Effort:** S

**Delivers:** Move between widgets, press, go back and scroll with a controller.

**Builds on:** None; #802 is related.

**Show on video:**

- [ ] Every page of the Showcase can be used with a controller
- [ ] Moving in a direction and back returns to the same widget
- [ ] Off unless the application turns it on

### Step 472: Spell check in text fields

**Issue:** [#946](https://github.com/KenSuenobu/rust-pushrod/issues/946) `pushrod: [29.4] Spell check in text fields`

**Effort:** M

**Delivers:** Underline misspelled words and suggest others, using the dictionaries already on the computer.

**Builds on:** None.

**Show on video:**

- [ ] Typing in a 100-page text stays smooth
- [ ] Passwords and code are never checked
- [ ] Works offline

### Step 473: Checkpoint: Chassis v4 V4.3: Flow view, form states in the designer, more widgets, finished applications

**Video:** Read a handler as a diagram, then show everything in phase V4.3 working together.

### Step 475: Sheet

**Issue:** [#936](https://github.com/KenSuenobu/rust-pushrod/issues/936) `extra-widgets: [28.3] Sheet`

**Effort:** L

**Delivers:** A small spreadsheet: cells, formulas, ranges, and copy and paste with other programs.

**Builds on:** Step 290 (#276).

**Show on video:**

- [ ] Changing a cell updates everything that depends on it
- [ ] Copying to and from LibreOffice keeps rows and columns
- [ ] 10,000 formulas recalculate in under 50 ms

### Step 476: PDF view

**Issue:** [#941](https://github.com/KenSuenobu/rust-pushrod/issues/941) `extra-widgets: [28.8] PDF view`

**Effort:** L

**Delivers:** Show a PDF: pages, zoom, search and selecting text.

**Builds on:** None.

**Show on video:**

- [ ] The comparison is written and a library is chosen
- [ ] A 500-page file opens in under a second
- [ ] Damaged files show a message

### Step 477: Map view

**Issue:** [#942](https://github.com/KenSuenobu/rust-pushrod/issues/942) `extra-widgets: [28.9] Map view`

**Effort:** M

**Delivers:** A map that pans and zooms, with markers, lines and areas.

**Builds on:** None (uses the canvas view).

**Show on video:**

- [ ] Works offline from files
- [ ] The credit line is always visible
- [ ] Nothing is requested until the application names a source

### Step 478: Scripts for your users

**Issue:** [#947](https://github.com/KenSuenobu/rust-pushrod/issues/947) `pushrod: [29.5] Scripts for your users`

**Effort:** M

**Delivers:** Let users automate your program: the actions you allow, in a small safe language.

**Builds on:** None (uses actions, #97).

**Show on video:**

- [ ] A script can't do anything not allowed
- [ ] An endless script is stopped and the window stays usable
- [ ] A recorded macro does the same thing again

### Step 479: Checkpoint: Chassis v4 V4.4: The large ones, once the rest has proved itself

**Video:** Fill in a small budget in the sheet, then show everything in phase V4.4 working together, and release Chassis v4.

## Part 20: Research backlog

Ideas that are not scheduled. Each issue says what would have to change before it is reopened. Nothing above depends on them.

### Step 321: Research: Atari ST / TOS backend

**Issue:** [#108](https://github.com/KenSuenobu/rust-pushrod/issues/108) `pushrod: [10.4] Research: Atari ST / TOS backend`

**Effort:** XL

**Delivers:** Research only: run Pushrod applications on an Atari ST. Reopen when Rust's m68k target reliably builds `core` and `alloc` for a plain 68000 (see the issue's research status).

**Builds on:** step 5, step 161.

**Show on video:**

- [ ] A Pushrod form with a button and callback runs in the Hatari emulator
- [ ] Size and speed measured and documented
- [ ] Runs on real ST hardware

### Step 352: Print preview, page setup and print dialogs

**Issue:** [#788](https://github.com/KenSuenobu/rust-pushrod/issues/788) `extra-widgets: [7.14] Print preview, page setup and print dialogs`

**Effort:** L

**Delivers:** Preview pages, choose paper and margins, and print, once Pushrod can print.

**Reopens when:** printing exists. **Builds on:** Chassis v3 14.6 (printing), not yet in this document.

**Show on video:**

- [ ] Preview shows the pages the report will print
- [ ] Page setup changes are reflected in the preview
- [ ] Printing works on Linux, macOS and Windows

