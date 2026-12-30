# Roadmap: Extensible Widget Library

## Description

> Make Pushrod's widget library as flexible and easy to extend as possible, so that more features can be added and the library can be extended naturally. Draw widget inspiration from Atari TOS 2.06 (GEM AES), NeXTSTEP, and Mac OS / macOS. Widget design stays simple and is drawn the way it is today. Skinning and themes are a feature for the distant future. Pushrod's premise is to be small, simple, lightweight, and easy to maintain and use.
>
> A future product, **Chassis**, will be a point-and-click, drag-and-drop interface designer. Like the Atari RSC workflow (and Shift's *Interface* editor, which was much harder to use), forms will be saved to a binary resource file and built on the fly, so that code doesn't need to be rewritten to match the design: only the callbacks are written, and they refer to widgets by ID. This is why Pushrod gives every widget an ID.

> Inspiration also comes from Motif, Intergraph, classic Mac OS, and AmigaOS for the base widgets, and from Qt, GTK, and other operating systems for widgets, events, and callbacks, to make the design as complete as possible. The focus is usability: not implementing everything under the sun just because we can. The *ideas* matter, not the old naming conventions (GEM's names were shaped by the compiler limits of the time): Pushrod uses its own modern names for functions and events.
>
> Rust applications are meant to be self-contained, so Pushrod must not rely on OS-specific functionality such as native menus: menus and every other control are drawn by Pushrod so that design, look, and feel stay consistent. SDL2 provides graphics and input, and its GPU textures store each widget's drawing so that frames are composed by blitting, with all drawing done by the GPU rather than the CPU wherever possible.

This roadmap builds on the core modernization in #10 (`dyn Widget` tree, `WidgetCore`, `paint` helpers, mutable `handle_event`, `Engine<S>` callbacks).

## Guiding principles

- **Small and simple.** Every widget is a `WidgetCore` plus a `paint` function composed from `fill`, `border`, and `text`. No new runtime dependencies without a strong reason.
- **Shared behavior lives in the core.** Flags, states, focus, clipping, and events are implemented once (Epic 1, Epic 5), so a new widget gets them for free.
- **IDs are the contract.** Widgets are addressed by stable IDs, like the numbered objects in classic resource files. Forms, generated constants, and callbacks all key off IDs.
- **Runtime first, designer second.** Epic 6 builds everything Chassis needs (registry, properties, form file format, loader/writer, design-mode hooks) into Pushrod itself.
- **Keep it stupid simple.** Widgets are flat: fills, one-pixel borders, and text. No glass, no bevels, no shadows, no rounded corners. Fancy looks are up to the application (custom paint, 2.10 (#36); theming hooks, Epic 8, not scheduled). See [`DESIGN_PHILOSOPHY.md`](../DESIGN_PHILOSOPHY.md).
- **Modern names.** Older systems are credited for ideas only. Pushrod's flags, events, and callbacks use plain, modern names, collected in the *Naming* section so they can be reviewed in one place.
- **Retained, with stable identity.** Widgets persist and keep stable IDs, which is what accessibility trees, caching, incremental updates, and form files all need.
- **Engine separate from design.** The engine (tree, events, invalidation, paint API) and the design layer (widgets, defaults, appearance, themes) are separate modules with written specs (7.6 (#114)).
- **Use shared foundations.** Text layout (Parley) and accessibility (AccessKit) come from the ecosystem's well-tested crates rather than being reinvented.
- **Layouts are optional and extensible.** Containers can stay absolutely positioned, as designed forms were on classic systems, or use simple layout managers (row, column, form, grid, stack, flow) and custom ones, so forms resize and adapt to text and fonts.
- **Fictional sample data only.** Demos, examples, tests, mockups, documentation, and issue text never contain real names or personal information; use placeholders such as Jane Doe, jane.doe@example.com, Anytown, and /home/user (see CONTRIBUTING.md).
- **Documented as it's built.** The Docusaurus site in `pushrod-docs/` has a five-minute quick start, guides for applications, events, and widgets, and one page per widget under **Widgets**. Every issue lists the pages it adds or updates, and the docs ship in the same PR as the code.
- **Core and widgets are separate crates.** `pushrod` is the core (engine, tree, events, paint helpers); `pushrod-widgets` holds the standard widgets and uses only public core API. Other widget libraries can extend or replace it (1.22), so a fancier look never requires changing the core.
- **Backends are crates.** The core and the widgets never name SDL. `pushrod-sdl2` implements the backend today; `pushrod-sdl3` (10.5) plugs in the same way, so applications switch by changing one dependency. (An Atari ST backend, 10.4, is in the research backlog.)
- **Documentation ships with the code.** Every user-visible change includes its Docusaurus pages, rustdoc, screenshots, and changelog entry in the same pull request; outdated documentation is a bug (CONTRIBUTING.md).
- **Chassis components are labeled.** Work that exists for the Chassis designer (the code editor, Epic 11) carries the `chassis` label and a "Chassis:" title, and lives in `chassis-*` crates that any Pushrod application can still use.
- **Usability first.** A control is added because it makes ordinary applications easier to use, not because another toolkit had it. Ideas that didn't meet that bar are listed under *Parked*.
- **Self-contained and GPU-first.** Pushrod draws everything itself through SDL2: no OS-native menus, menu bars, dialogs, or controls, so applications look and behave the same everywhere. Each widget paints into its own GPU texture only when invalidated; frames are composed by blitting cached textures; text comes from a glyph atlas texture. SDL2 does the heavy lifting for graphics and input.

## MVP Definition

The MVP (v1 release candidate, published to crates.io) is a version of Pushrod in which an application can:

1. Build a complete dialog: labels, boxed labels, separators, buttons with default/cancel/toggle behavior, check boxes, radio groups, text fields with validation, images, sliders, scroll bars, progress bars, group boxes, and alerts.
2. Use the keyboard: focus, Tab order, mnemonics, Return for the default button, Escape to cancel.
3. Handle events with a modern event model (clear event names, capture/bubble propagation, reusable input controllers) and Visual Basic-style callbacks (`on_click`, `on_toggle`, `on_value_change`, `on_text_change`, custom events, timers).
4. Compose new widgets from paint helpers or from other widgets (composites), with children clipped to their parents.
5. **Load a form from a binary form file by ID**, with generated ID constants, and run it as a modal dialog, which is the runtime foundation that Chassis needs.
6. Rely on CI, golden-image tests, a widget gallery, a reference application built only with Pushrod, a guide for writing widgets, and documentation for everything.
7. Draw everything through a backend crate (SDL2 today, SDL3 later) into GPU textures, with no OS-native UI, no per-frame CPU pixel work, sharp rendering on high-DPI displays, and no SDL types in the core or widget APIs.

MVP scope: **68 of 134 active issues**, delivered in two release stages. The MVP column shows each issue's stage, and GitHub milestones match.

- **v0.1: dialog applications** (55 issues): Build and ship real dialog-style applications: core, backends, events, focus, the core widgets, composition, layouts, high-DPI, modal dialogs, CI, docs, and the first crates.io release.
- **v0.2: forms (MVP complete)** (13 issues): Forms and form files (the runtime foundation for Chassis), plus input methods, mnemonics, accessibility, and written specs. Completes the MVP.

Everything else (actions and shortcuts, bindings, drag and drop, lists, tables, tabs, menus, toolbars, file chooser, text areas, multiple windows, the SDL3 backend, Chassis design mode, theming) follows the MVP.

## Release 1.0

The MVP stages above are complete (v0.1 and v0.2 closed; the crates are at 0.4.x on crates.io). **Pushrod 1.0** is the first release with a semver promise. It ships **first, on its own**; the Chassis MVP ([`ROADMAP_CHASSIS.md`](ROADMAP_CHASSIS.md#mvp-definition)) follows on Pushrod 1.x. Decided in the 1.0 scope review of 2026-12-13, which replaces the plan of 2026-12-09 (1.0 together with the Chassis MVP). The GitHub milestone is **Pushrod 1.0**, and the work order is in [Release plan: Pushrod 1.0, then the Chassis MVP](OOE.md#release-plan-pushrod-10-then-the-chassis-mvp).

**In 1.0:** the open work up to Order of Execution step 164, the API freeze, and the hardening fixes. It is cut by scope, not by step number.

- **Fixes to MVP widgets (done):** #431, #432, #434, #436, #437, #438, #439, #457.
- **Safety-critical hardening (done):** GPU reset recovery 1.30 (#452), grapheme editing (#453), texture lifetime safety 7.11 (#454), panic boundaries 7.13 (#456), fuzzing form files 7.16 (#461), security policy 7.17 (#462). The checks by hand for #452 (Windows) and #439 (Windows, macOS, Linux) are done before the tag.
- **API freeze:** application lifecycle 1.11 (#26, done), the multi-window API shape 1.36 (#484), and the API freeze review 7.18 (#485, done), last before the tag.
- **Core:** layers and invalidation 1.20 (#113, done), event filters 9.3 (#95, done), drawing modes 10.1 (#105, done), flow layout 5.10 (#121, done), and design-mode hooks 6.9 (#68, done). The design-mode hooks are in 1.0 because they change how events reach widgets, which is the change most likely to break the API once Chassis is built on it.
- **Widgets:** tooltips 2.13 (#77, done).
- **Polish:** pointer shapes 9.9 (#101, done), keyboard-only focus ring 1.31 (#465, done), form validation 6.14 (#466), remembered window and layout state 1.32 (#467, done), locale 1.33 (#468, done).

**What holds the tag:** #484, #68, #485, the checks by hand, and any open issue labeled `1.0-blocker` (a crash, lost data, or a widget that doesn't work). The other open items only add to the API: one that isn't finished when the release is cut moves to 1.0.1 or 1.1. Bugs found before the tag without the `1.0-blocker` label go to 1.0.1.

**In 1.1** (milestone **Pushrod 1.1**): the standard widgets the Chassis MVP needs, each an addition to 1.0: choice button 3.6 (#44, done), multi-line text area 2.18 (#87, done), context menus 2.19 (#88, done), and the text field's menu 2.26 (#443, done).

**Decisions.**

- **Multiple windows** shipped in 1.0.43 (1.16 (#82)); 1.0 settled only the API shape (1.36 (#484)) so they could be added without breaking changes.
- **SDL3** is a separate backend crate, `pushrod-sdl3`, shipped in 1.0.46 (10.5 (#135)). The backend trait grows only through methods with default implementations.
- **no_std** is dropped: the core requires `std` (10.3 (#107), closed as not planned).
- **Form file format** version 1 is frozen at 1.0. 1.x may only add to it, never remove or change; larger changes wait for 2.0 and come with converters ([`FORM_FORMAT.md`](FORM_FORMAT.md#compatibility-promise)).
- **Semver:** `cargo semver-checks` runs in CI from 1.0 on (7.18 (#485)). The minimum Rust version stays near the latest stable; raising it is allowed in a minor release.
- **Accessibility:** the screen-reader adapters for each platform come in 1.x. The API freeze review (#485) confirms that the accessibility API (`AccessUpdate`, the `accesskit` feature) can take them without changing.

**Deferred to 1.x** (each is an addition, so it doesn't break 1.0): combo box 4.6 (#53, done), spin box 4.2 (#49, done), animation 1.34 (#469, done), system preferences 8.3 (#470, done), right-to-left layout 5.11 (#471, done), gestures 9.12 (#472, done), rendering a widget to an image 1.35 (#473, done), the SDL3 backend 10.5 (#135, done), multiple windows 1.16 (#82, done), and the rest of the backlog. Animation, system preferences, right-to-left layout, gestures, and widget images are numbered before step 164 in the Order of Execution but are not part of 1.0. Logging 7.12 (#455), feature CI 7.14 (#459), Miri 7.15 (#460), Showcase pages (#458), platform key bindings 1.28 (#440), the Caps Lock indicator 2.25 (#441), and primary selection 1.29 (#442) were deferred too and are already done.

## Epics

| Epic | Title | Summary | Issues | MVP issues |
|---|---|---|---|---|
| 1 (#11) | Core: behavior flags, focus, timing, and performance | Shared behavior every widget gets for free: behavior flags and visual states, event masks, keyboard focus and mnemonics, timers, GPU text, and tree editing. | 36 | 21 |
| 2 (#12) | Core dialog widgets | The widgets every dialog needs: labels, buttons, check boxes, radio groups, text fields, images, alerts, menus, tooltips, toolbars, and more. | 27 | 10 |
| 3 (#13) | Value and choice controls | Scroll bar, slider, group box, choice button, split view, and expander. | 6 | 3 |
| 4 (#14) | Lists, tables, progress, spin boxes, and tabs | Progress bar, spin box, tab view, list view, table view, and combo box. | 9 | 1 |
| 5 (#15) | Composition, clipping, and layout managers | Clip children to parents, composite widgets with retrievable parts, a scrollable Container with its own content area, autoresizing, and simple, extensible layout managers. | 11 | 6 |
| 6 (#16) | Forms and form files (foundation for Chassis) | Widget registry, property introspection, a binary form file format, loader and writer, generated ID constants, modal dialogs, named actions, and design-mode hooks. | 14 | 10 |
| 7 (#17) | Quality, documentation, and release | CI, golden-image tests, a widget gallery, a guide for writing widgets, a changelog, and the crates.io release. | 18 | 10 |
| 8 (#18) | Theming and skins (distant future) | Placeholder: an optional theme layer for pushrod-widgets. Not scheduled; different looks can already be built as separate widget libraries (1.22). | 3 | 0 |
| 9 (#79) | Event model and callbacks | A modern event vocabulary, capture/bubble propagation, reusable input controllers, event filters, actions and shortcuts, property bindings, callback handles, and drag and drop. | 12 | 5 |
| 10 (#103) | Rendering backends, drawing modes, and vintage hardware | Backend crates (SDL2 now, SDL3 later) with no SDL in the core, a backend-neutral paint API, high-DPI, live vs. outline drawing for slow and vintage machines, a no_std core, future desktop integration (tray icon and system notifications), and an Atari ST backend kept for research. | 8 | 2 |
| 11 (#141) | Chassis: code editor (chassis-code-editor) | A lightweight code editor component ("Monaco lite", Tier 1 features only) for Chassis's code-behind view, built as its own crate on Pushrod. | 9 | 0 |
| 12 (#288) | Pushrod Showcase: an interactive demo of every widget | One application that shows every widget Pushrod provides, live: try it, change its properties, watch its events, and read the code. | 7 | 0 |

```mermaid
flowchart LR
  PR10["#10 core modernization"] --> E9["9 Event model and callbacks"]
  E9 --> E1["1 Core"]
  PR10 --> E7["7 Quality and release"]
  E1 --> E5["5 Composition and clipping"]
  E1 --> E2["2 Core dialog widgets"]
  E5 --> E3["3 Value and choice controls"]
  E5 --> E4["4 Lists, tables, progress, tabs"]
  E2 --> E6["6 Forms and form files"]
  E1 --> E6
  E6 --> CH([Chassis designer])
  E11["11 Chassis code editor"] --> CH
  E5 --> E11
  E7 --> REL([crates.io v1])
  E6 --> REL
  E8["8 Theming (future)"] -.-> E2
```

### How it fits together

```text
        Chassis (future product: drag-and-drop designer)
                 | writes                    ^ drives design mode (6.9)
                 v                           |
  form file  -- 6.4 loader --> WidgetCache (ID tree) <-- 6.5 writer
  (6.3 format)                    |   ^
      |                           |   | widgets created by type name (6.1)
      +-- 6.6 codegen --> ids.rs  |   | and configured by property (6.2)
                          |       v
  application code:  engine.on_click(form.id(main::OK), |state, ui| ...)
```

## Widget roadmaps

Each widget has its own roadmap in [`docs/widgets/`](widgets/README.md), the specification for what it is, what it does, how it looks, and how it responds. This file keeps the core, event, form, and release work, and the order everything is built in.

[Boxed Label](widgets/boxed-label.md) · [Glyph Button](widgets/glyph-button.md) · [Button](widgets/button.md) · [Check Box](widgets/check-box.md) · [Radio Button](widgets/radio-button.md) · [Text Field](widgets/text-field.md) · [Image](widgets/image.md) · [Icon](widgets/icon.md) · [Alert](widgets/alert.md) · [Custom Paint](widgets/custom-paint.md) · [Menu Bar and Menus](widgets/menu-bar-and-menus.md) · [File Chooser](widgets/file-chooser.md) · [Tooltip](widgets/tooltip.md) · [Separator](widgets/separator.md) · [Toolbar](widgets/toolbar.md) · [Status Bar](widgets/status-bar.md) · [Switch](widgets/switch.md) · [Text Area](widgets/text-area.md) · [Context Menu](widgets/context-menu.md) · [Message Bar](widgets/message-bar.md) · [Image Button](widgets/image-button.md) · [Link Label](widgets/link-label.md) · [Scroll Bar](widgets/scroll-bar.md) · [Slider](widgets/slider.md) · [Group Box](widgets/group-box.md) · [Choice Button](widgets/choice-button.md) · [Split View](widgets/split-view.md) · [Expander](widgets/expander.md) · [Progress Bar](widgets/progress-bar.md) · [Spin Box](widgets/spin-box.md) · [Tab View](widgets/tab-view.md) · [List View](widgets/list-view.md) · [Combo Box](widgets/combo-box.md) · [Table View](widgets/table-view.md) · [Spinner](widgets/spinner.md) · [Container](widgets/container.md)

## Modern foundations

Findings from Raph Levien's *Advice for the Next 100 Rust GUIs* (Linebender, 2026), applied to Pushrod:

| Finding | Applied in |
|---|---|
| Text layout is largely solved by shared crates (Parley; Cosmic Text as an alternative) | 1.18 (#111), 1.7 (#3) |
| Accessibility via AccessKit, done well rather than box-ticking, without per-frame cost | 1.14 (#80) (now MVP) |
| Input methods (IME) are hard and often incomplete | 1.19 (#112), 2.6 (#32) |
| Layers avoid re-rendering but cost memory; use hints like repaint boundaries | 1.20 (#113), 10.2 (#106) |
| Retained mode needs stable identity and reliable caching | Stable `WidgetId`s throughout; layout and atlas caching |
| Clear module boundaries with specs; separate the design layer from the engine | 7.6 (#114) (10.3 (#107), a `no_std` core, was dropped for 1.0) |
| Virtualized lists need an incremental data-model interface | 4.5 (#52) |
| Precompute the static parts of a design | 6.4 (#63) |
| Performance gaps signal missed optimizations; measure | 7.7 (#115) |
| Adapt web specs rather than copy them (curated style subset) | 8.1 (#74) |

Not adopted for now: system-compositor video layers (outside SDL2's scope) and mobile platforms (the article recommends native UI there).

## Inspiration

Where each idea comes from. Pushrod takes the common, proven core of these systems and keeps it small.

| Idea | Atari GEM / classic Mac OS | AmigaOS, Motif, NeXTSTEP, Intergraph | Qt, GTK, Windows, Haiku |
|---|---|---|---|
| Widgets addressed by stable numbers; forms stored in files | GEM resource files; classic Mac dialog item numbers; Amiga gadget IDs | NeXTSTEP and Mac interface files with tags | Qt Designer files; GTK builder files |
| Behavior and state flags on each widget | GEM object flags and states | Disabled ghosting (Mac, Amiga, Motif); default-button emphasis | GTK state flags; Qt widget attributes |
| Keyboard use | GEM/Mac: Return = default, Escape/Cmd-. = cancel | Motif tab groups; Amiga/Motif underlined keys | Qt/GTK mnemonics, focus chains, shortcuts |
| Waiting only for wanted events | GEM multi-event wait with a mask |  | Event masks/controllers in GTK |
| Commands shared by menus, toolbars, keys |  | NeXTSTEP target/action | Qt actions; GTK actions |
| Event routing | Single target (GEM, classic Mac) | Fixed mouse-button roles (Intergraph workstations) | Capture/bubble (GTK); accept/ignore + filters (Qt) |
| Reusable input handling |  |  | GTK event controllers |
| Keeping values in sync |  |  | GTK property bindings; Qt property notifications |
| Layout on resize | Fixed-size forms (GEM, AmigaOS) | Motif form attachments; NeXTSTEP autoresizing | Qt/GTK layout managers (adopted as simple, extensible layouts) |
| Value controls | Hand-built sliders (GEM) | Amiga sliders/scrollers/cycle gadgets; Motif scale/spin box | Qt/GTK sliders, spin buttons, switches |
| Lists, tables, and hierarchies |  | Amiga list views; Motif lists; NeXTSTEP column browser | Qt/GTK item models and views; Mac Finder column view; Windows report lists |
| Dialogs and notices | GEM/Mac alerts and modal dialogs | Motif message and file dialogs | GTK info bars; Qt/GTK dialogs |
| Drawing while moving | Outline dragging (GEM, classic Mac) |  | 'Show contents while dragging' options (later desktops) |
| Modern foundations |  |  | Shared text layout (Parley), AccessKit, repaint boundaries (Flutter), drawing groups (SwiftUI), engine/design-layer split (Xilem/Masonry) |

Intergraph is thinly represented: public documentation for the Environ V forms toolkit is scarce, so it needs first-hand input before it informs more issues.

## Naming

Pushrod's vocabulary, defined in 9.1 (#93) and 1.1 (#19). Edit here and in those issues to change a name everywhere.

**Behavior flags:** `FOCUSABLE`, `TOGGLE`, `DEFAULT_ACTION`, `CANCEL_ACTION`, `DISMISSES_DIALOG`, `ACTIVATE_ON_PRESS`, `EXCLUSIVE`, `HIDDEN`

**Visual states:** `PRESSED`, `CHECKED`, `INDETERMINATE`, `DISABLED`, `FOCUSED`, `HOVERED`, `DRAG_OVER`

**Event mask classes:** `POINTER_BUTTONS`, `POINTER_MOTION`, `HOVER`, `SCROLL`, `KEYBOARD`, `TEXT`, `FOCUS`, `WINDOW`, `LIFECYCLE`, `TIMER`, `CUSTOM`, `ENGINE`

**Events:** `PointerEntered`, `PointerExited`, `PointerMoved`, `PointerPressed`, `PointerReleased`, `Clicked`, `Scrolled`, `KeyPressed`, `KeyReleased`, `TextEntered`, `FocusGained`, `FocusLost`, `Activated`, `Toggled`, `ValueChanged`, `SelectionChanged`, `TextChanged`, `GuardedEditBlocked`, `FindChanged`, `CaretMoved`, `AccessoryClicked`, `EditingFinished`, `Triggered`, `ContextMenuRequested`, `PropertyChanged`, `ViewportChanged`, `Dropped`, `Shown`, `Hidden`, `Resized`, `Moved`, `Removed`, `WindowResized`, `WindowFocusChanged`, `CloseRequested`, `Tick`, `Engine`, `Custom`, `Raw`

**Callbacks:** `on_click`, `on_press`, `on_release`, `on_hover`, `on_activate`, `on_toggle`, `on_value_change`, `on_viewport_change`, `on_selection_change`, `on_text_change`, `on_editing_finished`, `on_key_press`, `on_focus_change`, `on_context_menu`, `on_drop`, `on_action`, `on_custom::<T>`, `on_event`, `on_timer`, `on_idle`, `on_start`, `on_close_request`, `on_engine_event`, `next_event (event-loop style)`

**Drawing modes:** `Live`, `Outline`, `Auto`

**Engine events:** `DrawingModeChanged`, `EventMaskChanged`, `FocusChanged`, `ModalOpened`, `ModalClosed`, `MenuOpened`, `MenuClosed`, `WidgetAdded`, `WidgetRemoved`, `WidgetReparented`, `FormLoaded`, `DragStarted`, `DragEnded`, `TooltipShown`, `TooltipHidden`, `TimerFired`, `WindowOpened`, `WindowClosed`, `ScaleFactorChanged`, `ActionChanged`, `IdleStarted`, `IdleEnded`

**Widget types (decided in 1.23 (#136)):** the `Widget` suffix is dropped: `Button`, `Text`, `Frame` (a bare `Box` would shadow `std::boxed::Box`), `Panel`; modules match (`button`, `text`, `frame`, `panel`). The core keeps `RootWidget`.

**Crates:** `pushrod`, `pushrod-widgets`, `pushrod-sdl2`, `pushrod-sdl3`, `chassis-code-editor`, `chassis`

## Epic 1: Core: behavior flags, focus, timing, and performance (#11)

Shared behavior every widget gets for free: behavior flags and visual states, event masks, keyboard focus and mnemonics, timers, GPU text, and tree editing.

**Problem.** PR #10 gives Pushrod a widget tree, mutable event handling, and callbacks, but widgets can't yet express common behavior (toggle, default button, disabled), there is no keyboard focus, events can't be filtered, and text is re-rasterized from disk on every repaint.

**Scope.** Implement shared behavior once, in the core, so every widget inherits it: behavior flags and visual states, run-loop and widget event masks, keyboard focus, mnemonics, timers and idle callbacks, a GPU glyph atlas, tree editing, accessibility, undo, and multiple windows.

**Dependencies.** Starts right after #10 and 9.1 (#93). 1.1 (#19), 1.2 (#6), 1.6 (#22), 1.7 (#3), 1.13 (#78) are parallel; focus (1.4 (#20)) needs propagation (9.2 (#94)).

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 1.3 (#7) | Broadcast events to all interested widgets | Window-level and application-wide events go to every widget whose mask includes them. | `core`, `enhancement`, `mvp`, `parallelizable`, `size/S` | Y | v0.1 | S | `src/cache.rs`, `src/engine.rs` |
| 1.4 (#20) | Keyboard focus, Tab order, and Return/Escape | Focusable widgets take keyboard focus; Tab moves it; Return and Escape trigger the default and cancel buttons. | `chassis`, `core`, `enhancement`, `mvp`, `size/M`, `usability` | N | v0.1 | M | `src/cache.rs`, `src/engine.rs`, `src/widget.rs` |
| 1.6 (#22) | Callback registry for every widget event | on_click, on_press, on_release, on_hover, on_toggle, on_value_change, on_selection_change, on_text_change, on_editing_finished, on_activate, on_key_press, on_focus_change. | `core`, `enhancement`, `mvp`, `parallelizable`, `size/S` | Y | v0.1 | S | `src/engine.rs` |
| 1.7 (#3) | GPU text: font cache with a glyph atlas texture | Load each font once, rasterize glyphs once into a GPU atlas, and draw text by blitting glyphs. | `core`, `enhancement`, `mvp`, `parallelizable`, `performance`, `size/M` | Y | v0.1 | M | `src/font.rs`, `src/paint.rs`, `src/cache.rs`, `src/engine.rs` |
| 1.9 (#24) | Dirty-rectangle redraw | Only re-blit the screen regions that changed. | `core`, `parallelizable`, `performance`, `size/M` | Y | N | M | `src/cache.rs`, `src/engine.rs` |
| 1.11 (#26) | Application lifecycle: startup and close-request callbacks | Run code before the first frame; confirm or veto closing the window. | `core`, `enhancement`, `parallelizable`, `size/S`, `usability` | Y | N | S | `src/engine.rs` |
| 1.13 (#78) | Custom application events with payloads | Applications and widgets fire their own typed events; the core ignores them but delivers them to handle_event and callbacks. | `core`, `enhancement`, `events`, `mvp`, `parallelizable`, `size/M` | Y | v0.1 | M | `src/event.rs`, `src/engine.rs`, `src/cache.rs` |
| 1.14 (#80) | Accessibility: expose widgets to screen readers | Publish roles, names, states, and actions of widgets to the platform accessibility APIs. | `core`, `enhancement`, `mvp`, `parallelizable`, `size/L`, `usability` | Y | v0.2 | L | `src/accessibility.rs (new)`, `src/widget.rs`, `src/engine.rs` |
| 1.15 (#81) | Undo and redo command stack | An application-level undo stack that text fields and actions can use. | `chassis`, `core`, `enhancement`, `parallelizable`, `size/M`, `usability` | Y | N | M | `src/undo.rs (new)`, `src/engine.rs` |
| 1.16 (#82) | Multiple windows: separate OS windows, each with its own engine | Open additional operating-system windows (dialogs, palettes, inspectors), each driven by its own engine instance and widget tree. | `core`, `enhancement`, `parallelizable`, `size/L` | Y | N | L | `src/engine.rs`, `src/cache.rs` |
| 1.17 (#104) | Per-state appearance: colors, border, and font for each visual state | Every widget carries appearance attributes for normal, pressed, hovered, focused, disabled, and drag-over, so the look changes automatically as the state changes. | `core`, `enhancement`, `mvp`, `size/M`, `usability` | N | v0.1 | M | `src/widget.rs`, `src/paint.rs`, `pushrod-widgets (all widgets)` |
| 1.18 (#111) | Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate) | Lay out text with a real layout engine and feed its glyph runs into the GPU glyph atlas. | `core`, `enhancement`, `mvp`, `size/M`, `usability` | N | v0.1 | M | `text/layout.rs (new)`, `src/font.rs`, `src/paint.rs` |
| 1.20 (#113) | Layers and invalidation: cache hints, texture memory budget, incremental pipeline | Decide which widgets get their own GPU texture, cap texture memory, and invalidate layout, paint, and compositing separately. | `core`, `parallelizable`, `performance`, `size/M` | Y | N | M | `src/cache.rs`, `src/texture.rs`, `src/widget.rs` |
| 1.21 (#130) | Split the standard widgets into the pushrod-widgets crate | Make Pushrod a Cargo workspace: `pushrod` is the core, and the standard widgets move to their own crate, `pushrod-widgets`. | `architecture`, `enhancement`, `mvp`, `size/S` | N | v0.1 | S | `Cargo.toml (workspace)`, `src/root_widget.rs (new)`, `pushrod-widgets/ (new crate)` |
| 1.22 (#131) | Widget libraries: extend or replace pushrod-widgets | Make it straightforward for a separate crate to add widgets alongside pushrod-widgets, or to replace it with a different look. | `architecture`, `chassis`, `enhancement`, `extensibility`, `parallelizable`, `size/M` | Y | N | M | `src/registry.rs`, `pushrod-widgets/src/lib.rs`, `examples/widget-library/ (new crate)` |
| 1.28 (#440) | Text editing key bindings per platform, replaceable by the application | Edit commands with Windows/Linux and macOS key maps that applications can replace; AltGr no longer triggers shortcuts. | `core`, `enhancement`, `input`, `macos`, `platform`, `size/M`, `usability` | Y | N | M | `src/text/` (new), `src/engine.rs`, `pushrod-widgets/src/text_field.rs` |
| 1.29 (#442) | Primary selection on X11 and Wayland: select to copy, middle-click to paste | Select to copy and middle-click to paste on X11 and Wayland, never from masked fields. | `core`, `enhancement`, `input`, `platform`, `size/S` | Y | N | S | `src/backend/`, `pushrod-sdl2/src/backend.rs`, `pushrod-widgets/src/text_field.rs` |
| 1.30 (#452) | Recover from GPU render target and device resets | Redraw every widget after a render-target reset and rebuild GPU resources after a device reset. | `bug`, `core`, `platform`, `reliability`, `rendering`, `size/M` | N | N | M | `src/engine.rs`, `pushrod-sdl2/src/{input,texture,compositor,font,image_cache}.rs` |
| 1.31 (#465) | Keyboard-only focus ring: show the focus outline after keyboard navigation, hide it after mouse clicks | Show the focus outline after keyboard navigation and hide it after mouse clicks. | `enhancement`, `parallelizable`, `size/S`, `usability` | Y | N | S | `src/focus.rs`, `src/paint.rs`, `src/engine.rs` |
| 1.32 (#467) | Remember window and layout state: size, position, split positions, column widths, and more | Save and restore window size and position, split positions, column widths, tabs, and expanded nodes. | `enhancement`, `parallelizable`, `size/M`, `usability` | Y | N | M | `src/state.rs` (new), `src/engine.rs`, `pushrod-widgets` |
| 1.33 (#468) | Locale: number and date formatting, and translations of Pushrod's own text | Locale-aware numbers and dates, and translations of Pushrod's own text. | `enhancement`, `parallelizable`, `size/M`, `text`, `usability` | Y | N | M | `src/locale.rs` (new), `pushrod-widgets` |
| 1.34 (#469) | Animation: move and resize widgets smoothly over time, with easing, and turn it off for reduced motion | Smooth position and size changes with easing, finishing at once for reduced motion. | `enhancement`, `parallelizable`, `rendering`, `size/M` | Y | N | M | `src/animation.rs` (new), `src/engine.rs` |
| 1.35 (#473) | Render a widget to an image | Render any widget to an RGBA image or PNG, with or without a window. | `api`, `enhancement`, `parallelizable`, `rendering`, `size/S` | Y | N | S | `src/engine.rs`, `src/backend/`, `pushrod-sdl2/src/backend.rs` |
| 1.36 (#484) | Multiple windows: settle the application and window API before 1.0 | Design the multi-window API now, with today's single-window start-up as its one-window case, so multiple windows (#82) ship in 1.x without breaking changes. | `architecture`, `core`, `enhancement`, `parallelizable`, `size/M` | Y | 1.0 | M | `src/engine.rs`, `pushrod-sdl2`, `docs/specs/` |

### 1.1 (#19): Widget behavior flags and visual states

**Status:** done (#19).

**Problem Statement.** Every classic system stored what an object can do and how it currently looks as flags on the object itself, so selection, default buttons, and disabled appearance worked the same everywhere and could be saved in form files. Pushrod widgets only have `hidden`, so each widget would reinvent these behaviors and the form file (6.3 (#62)) would have nothing generic to store.

**Solution / Scope.** Add two bitflag types to `WidgetCore`. `Behavior`: `FOCUSABLE`, `TOGGLE` (stays pressed after a click), `DEFAULT_ACTION` (activated by Return), `CANCEL_ACTION` (activated by Escape), `DISMISSES_DIALOG` (closes the enclosing modal dialog and reports itself, 6.7 (#66)), `ACTIVATE_ON_PRESS` (fires on press, not release), `EXCLUSIVE` (one-of-many among siblings, 2.5 (#31)), `HIDDEN`. `VisualState`: `PRESSED` (shown while the mouse button is held on it; no flags = normal), `CHECKED`, `INDETERMINATE` (mixed/tri-state), `DISABLED`, `FOCUSED`, `HOVERED` (pointer inside), `DRAG_OVER` (a drag is over it, 9.8 (#100)). Default trait methods `behavior()`, `set_behavior()`, `state()`, `set_state()`, `is_enabled()`, `set_enabled()`. `HIDDEN` backs the existing `set_hidden`. `paint::state_overlay` draws DISABLED (a cached 50% dither texture copied with alpha), FOCUSED (dotted outline), and INDETERMINATE generically. Disabled widgets receive no input.

```text
Behavior (what it does)          VisualState (how it looks now)
FOCUSABLE                        PRESSED
TOGGLE                           CHECKED
DEFAULT_ACTION   (Return)        INDETERMINATE
CANCEL_ACTION    (Escape)        DISABLED
DISMISSES_DIALOG                 FOCUSED
ACTIVATE_ON_PRESS                HOVERED
EXCLUSIVE        (radio groups)  DRAG_OVER
HIDDEN
```

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**The same button in each visual state**

![1.1 step set 1: The same button in each visual state](mockups/1.1-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `StateChanged { id }` | Optional, for observers; widgets emit their semantic events (Toggled, ...) instead | `on_event(..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- `Behavior` and `VisualState` exist on `WidgetCore` with default trait accessors
- `set_hidden`/`is_hidden` are implemented on `HIDDEN` (no API break)
- Disabled widgets are skipped by input routing and focus
- `paint::state_overlay` draws DISABLED, FOCUSED, and INDETERMINATE after `paint()`, using a cached GPU dither texture
- Tests for flags, states, and disabled routing

**Parallelism / Dependencies.** Not parallelizable. Requires PR #10 and 9.1 (#93). Blocks 1.4 (#20), 2.3 (#29), 2.4 (#30), 2.5 (#31), 6.2 (#61).

**Technical Stack.** Rust, SDL2 render API

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/widget-behavior-flags-and-visual-states.md` ("Widget behavior flags and visual states", Concepts, new). Guides: 'Behavior and state' section with the table above. Rustdoc: `widget::Behavior`, `widget::VisualState`, `paint::state_overlay`. Examples: Disabled and default buttons in `examples/base.rs`. Screenshots: Gallery tile per state (7.3 (#71)).

**Sources.** [GEM AES object structure (flags, states, object tree)](https://www.seasip.info/Gem/aestruct.html)

### 1.2 (#6): Event masks for the run loop and for widgets

*Reuses existing issue #6.*

**Problem Statement.** Classic event loops waited only for the kinds of events an application asked for, which kept them fast and idle when nothing relevant happened. Pushrod's run loop processes every SDL event, and every pointer event is routed even to widgets that never handle events. (Original issue #6.)

**Solution / Scope.** One `EventMask` type with classes `POINTER_BUTTONS`, `POINTER_MOTION`, `HOVER`, `SCROLL`, `KEYBOARD`, `TEXT`, `FOCUS`, `WINDOW`, `LIFECYCLE`, `TIMER`, `CUSTOM`. **Run-loop mask:** `Engine::set_event_mask` / `Ui::set_event_mask` (changeable at run time). Events outside the mask are dropped before routing and callbacks; SDL event types that only feed masked-out classes are disabled at the source with `EventPump::disable_event`, so SDL never queues them. Close requests are always delivered (1.11 (#26)). With no `TIMER` class and nothing animating, the loop blocks on `wait_event_timeout` instead of polling, so idle applications use no CPU. **Widget mask:** default trait method `event_mask()` returning `EventMask::NONE`; routing, propagation (9.2 (#94)), and broadcasts skip widgets whose mask excludes the event. An event is handled only if it passes both masks. Changing either mask emits `Engine(EventMaskChanged { scope, old, new })` (9.10 (#109)).

```text
SDL2 ──(types disabled at source for masked classes)──> event pump
                                         │
                 run-loop mask ── not in mask: dropped
                                         │
           routing / propagation (9.2) / broadcast (1.3)
                                         │
                 widget mask ── not in mask: skipped
                                         │
            Widget::handle_event -> queue -> callbacks
```

**Acceptance Criteria.**

- Run-loop mask filters before routing and callbacks; changes apply on the next event
- Masked SDL event types are disabled in SDL and re-enabled when the mask changes
- Close requests are always delivered
- Idle loop blocks on `wait_event_timeout` (near-zero idle CPU)
- Widgets never receive events outside their mask; a `Frame` receives nothing while a button still clicks

**Status:** done (#6).

**Parallelism / Dependencies.** Not parallelizable. Requires 9.1 (#93). Blocks 1.3 (#7).

**Technical Stack.** Rust, SDL2 event subsystem

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/event-masks-for-the-run-loop-and-for-widgets.md` ("Event masks for the run loop and for widgets", Concepts, new). Guides: 'Event masks' section. Rustdoc: `event::EventMask`, `Engine::set_event_mask`, `Widget::event_mask`. Examples: Example disables pointer motion when no hover effects are needed. Screenshots: n/a.

**Sources.** [GEM AES object structure (flags, states, object tree)](https://www.seasip.info/Gem/aestruct.html)

### 1.3 (#7): Broadcast events to all interested widgets

*Reuses existing issue #7.*

**Problem Statement.** Some events aren't tied to a pointer position or the focused widget: window focus changes, window resize, theme or locale changes, and application-defined broadcasts. They should reach every widget that wants them. (Original issue #7.)

**Solution / Scope.** Add `WidgetCache::broadcast(event)`, delivering to every visible, enabled widget whose `event_mask` includes the event's class, in draw order. Window focus, window resize, and `EventTarget::Broadcast` custom events (1.13 (#78)) use it. Keyboard events are *not* broadcast: they go to the focused widget and bubble (9.2 (#94)).

**Acceptance Criteria.**

- Window focus and resize events reach widgets with `WINDOW` in their mask
- Order is deterministic (draw order) and tested

**Status:** done (#7).

**Parallelism / Dependencies.** Parallelizable. Requires 1.2 (#6).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/broadcast-events-to-all-interested-widgets.md` ("Broadcast events to all interested widgets", Concepts, new). Guides: Event flow diagram updated. Rustdoc: `WidgetCache::broadcast`. Examples: n/a. Screenshots: n/a.

### 1.4 (#20): Keyboard focus, Tab order, and Return/Escape

**Status:** done (#20). Focus groups are sibling `EXCLUSIVE` widgets; `Widget::accepts_text_input` starts SDL text input.

**Problem Statement.** There is no keyboard focus. Every desktop system lets users move between fields with Tab, use arrow keys within a group, press Return for the default button, and press Escape to cancel.

**Solution / Scope.** Track `focused` in `WidgetCache`. Clicking a `FOCUSABLE` widget focuses it. Tab/Shift-Tab moves between focus groups in ID order (the order designed in the form); arrow keys move within a group (for example a radio group). Return activates the `DEFAULT_ACTION` widget of the current form; Escape (and Cmd-. on macOS) activates `CANCEL_ACTION`. Focus changes emit `FocusLost` then `FocusGained`. SDL text input starts and stops with focus on text widgets. `Ui::set_focus(id)`, `Ui::focused()`. Emits its engine event (9.10 (#109)).

**Acceptance Criteria.**

- Focus moves by click, Tab, Shift-Tab, and arrows within groups
- Return/Escape activate default/cancel
- `FocusGained`/`FocusLost` delivered and tested
- `Ui::set_focus`/`Ui::focused`
- Emits the corresponding `EngineEvent` (9.10 (#109))

**Parallelism / Dependencies.** Not parallelizable. Requires 1.1 (#19), 9.1 (#93), 9.2 (#94).

**Technical Stack.** Rust, SDL2 text input

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/keyboard-and-focus.md` ("Keyboard and Focus", Guides, new). Guides: Keyboard section. Rustdoc: Focus API. Examples: Form with two fields and OK/Cancel. Screenshots: Focused field in gallery.

**Sources.** [O'Reilly Motif Programming Manual: keyboard traversal](https://www.oreilly.com/library/view/volume-6a-motif/9780596000431/chapter-44.html)

### 1.5 (#21): Timers and idle callbacks

**Status:** done (#21). `Engine::on_timer`, `Engine::on_idle`, `Ui::cancel_timer`, `EventCtx::request_animation`; four new engine events.

**Problem Statement.** Applications and widgets need time-based events: caret blinking, auto-repeat on arrow buttons, indeterminate progress, clocks. Work that should run when nothing else is pending (deferred layout, incremental loading) needs an idle hook.

**Solution / Scope.** `Engine::on_timer(interval, repeat, |state, ui| ..) -> TimerId`, `Ui::cancel_timer(id)`. Widgets with `TIMER` in their mask receive `Tick { elapsed }` once per frame while they request animation (`ctx.request_animation()`). `Engine::on_idle(|state, ui| ..)` runs once per loop iteration when the event queue is empty. Timers fire from the run loop based on `Instant`. Emits its engine event (9.10 (#109)).

**Acceptance Criteria.**

- One-shot and repeating timers fire within one frame of their interval
- Timers can be cancelled from callbacks
- `Tick` only flows while a widget requests animation
- Idle callbacks run only when no events are pending
- Emits the corresponding `EngineEvent` (9.10 (#109))

**Parallelism / Dependencies.** Parallelizable. Requires 1.2 (#6).

**Technical Stack.** Rust std::time

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/timers-and-idle-callbacks.md` ("Timers and idle callbacks", Concepts, new). Guides: Timers section. Rustdoc: `on_timer`, `on_idle`, `TimerId`, `Tick`. Examples: Clock label updated every second. Screenshots: n/a.

### 1.6 (#22): Callback registry for every widget event

**Problem Statement.** `on_click` and the catch-all `on_event` only cover buttons. Value controls, text fields, lists, and focus all need their own clearly named callbacks.

**Solution / Scope.** Add per-widget registration methods mapping one-to-one onto the event vocabulary (9.1 (#93)): `on_click`, `on_press` (mouse button went down on the widget), `on_release` (went up, inside or outside), `on_activate`, `on_toggle(|state, ui, checked|)`, `on_value_change`, `on_viewport_change`, `on_selection_change`, `on_text_change`, `on_editing_finished`, `on_key_press`, `on_focus_change(|state, ui, gained|)`, `on_hover(|state, ui, inside|)`. All share one internal map keyed by `(WidgetId, EventKind)` and return a `CallbackId` (9.7 (#99)).

**Acceptance Criteria.**

- Each method fires only for its widget and event kind
- Callbacks run in registration order after the widget updated itself
- Tests for each kind

**Status:** done (#22).

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 (#93).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/handling-events.md` ("Handling events", Guides, update). Guides: Table of callbacks (see Naming in the roadmap). Rustdoc: All `on_*` methods. Examples: Check box with `on_toggle` in the example. Screenshots: n/a.

**Status:** done (#97). `src/action.rs`, `Engine::add_action`/`bind_widget`/`on_action`; tests in `pushrod-widgets/tests/actions.rs`; example `pushrod-widgets/examples/actions.rs`. Docs: `pushrod-docs/docs/events/actions-and-keyboard-shortcuts.md`. Menu and toolbar binding follows with their widgets.

**Sources.** [Qt: QAction (shared commands for menus, toolbars, shortcuts)](https://doc.qt.io/qt-6/qaction.html); [Apple: Target-Action](https://developer.apple.com/library/archive/documentation/General/Devpedia-CocoaApp-MOSX/TargetAction.html)

### 1.7 (#3): GPU text: font cache with a glyph atlas texture

**Status:** done (#3).

*Reuses existing issue #3.*

**Problem Statement.** `FontCache::render_text` reloads the font from disk and rasterizes a new surface on the CPU for every repaint of every text widget. Original issue #3 also asked for the font cache to live with the `WidgetCache`.

**Solution / Scope.** Load fonts once per `(path, size, style)` (the TTF context lives for the process). Rasterize each glyph once with SDL_ttf into a glyph atlas texture on the GPU; draw strings by copying glyph rectangles with `Canvas::copy`, colored with `set_color_mod`, using SDL_ttf metrics for kerning and wrapping. Changing text or its color never rasterizes again. Move ownership of the font cache into `WidgetCache`, as #3 requested. Glyph runs come from the text layout engine (1.18 (#111)); the atlas stays the drawing path.

**Acceptance Criteria.**

- Each font is loaded at most once per process
- After warm-up, repainting text performs only texture copies
- Text color changes use color modulation
- `FontCache` is owned by `WidgetCache`

**Parallelism / Dependencies.** Parallelizable. Requires 1.18 (#111).

**Technical Stack.** Rust, sdl2::ttf, SDL2 render API

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/gpu-text.md` ("GPU text", Concepts, new). Guides: n/a. Rustdoc: `font::FontCache`, atlas notes. Examples: n/a. Screenshots: n/a.

### 1.8 (#23): Edit the widget tree at run time: remove, reparent, reorder

**Status:** done (#23). `WidgetCache::remove(id)` removes a subtree and leaves tombstones, so other IDs never change; each removed widget emits `EngineEvent::WidgetRemoved` and `Event::Removed`, its texture is destroyed through `Backend::release_widget` before the next frame, and focus, hover, capture, and its callbacks are cleared. `reparent(id, parent)` emits `WidgetReparented`; `set_stacking_index(id, index)` emits `WidgetRestacked`; invalid edits return `Error::Tree`. Docs: `pushrod-docs/docs/concepts/edit-the-widget-tree-at-run-time.md`; example: `pushrod-sdl2/examples/tree_editing.rs`.

**Problem Statement.** Widgets can only be added. Opening and closing dialogs, list rows, and Chassis editing need removal, reparenting, and stacking-order changes.

**Solution / Scope.** `WidgetCache::remove(id)` removes a subtree, leaves a tombstone so other IDs stay stable, destroys its textures, and emits `Removed`. `reparent(id, parent)` and `set_stacking_index(id, index)` among siblings. Focus, hover, and pointer capture pointing into a removed subtree are cleared. Emits its engine event (9.10 (#109)).

**Acceptance Criteria.**

- Remaining IDs never change
- Removed textures are destroyed
- Focus/hover/capture cleared safely
- Tests for remove, reparent, reorder
- Emits the corresponding `EngineEvent` (9.10 (#109))

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 (#93).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/edit-the-widget-tree-at-run-time.md` ("Edit the widget tree at run time", Concepts, new). Guides: n/a. Rustdoc: New `WidgetCache` methods. Examples: Button that adds and removes a widget. Screenshots: n/a.

### 1.9 (#24): Dirty-rectangle redraw

**Status:** done (#24). `WidgetCache::draw_loop` remembers where each cached texture was copied, and redraws only the union of the rectangles of textures repainted, moved, shown or hidden since the last frame: the new `Backend::begin_partial_frame` keeps the last frame, clips to the area on the GPU and clears it, and only intersecting textures are copied, emitting `EngineEvent::PartialRedraw`. Full blit on the first frame, expose, resize, any full redraw request, a stacking change, modal backdrops, the design overlay and the drag outline. `pushrod-sdl2` and `pushrod-sdl3` keep their offscreen frame texture; `HeadlessBackend::partial_redraw` opts in for tests. Benchmarks `frame_dirty_rect_us` and `frame_full_blit_us`. Tests in `tests/dirty_rectangles.rs`, `pushrod-sdl2/tests/dirty_rectangles.rs` and `pushrod-sdl3/tests/dirty_rectangles.rs`. Docs: `pushrod-docs/docs/concepts/dirty-rectangle-redraw.md`.

**Problem Statement.** Any change re-blits every widget texture. That's correct and cheap for small forms but scales with widget count.

**Solution / Scope.** Track the union of changed rectangles per frame; clip the canvas to it and copy only intersecting cached textures. Full blit on expose/resize. All on the GPU. Merge only if it beats a full blit on the gallery.

**Acceptance Criteria.**

- One changed widget copies only intersecting textures
- Golden tests (7.2 (#70)) pass
- Benchmark in the PR

**Parallelism / Dependencies.** Parallelizable. Requires 7.2 (#70).

**Technical Stack.** Rust, SDL2 clip rect

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/dirty-rectangle-redraw.md` ("Dirty-rectangle redraw", Concepts, new). Guides: n/a. Rustdoc: `draw_loop` docs. Examples: n/a. Screenshots: n/a.

### 1.10 (#25): High-DPI rendering and window resize

**Status:** done (#25). Widgets stay in logical pixels; `pushrod-sdl2` opens high-DPI aware windows, sizes each widget texture at logical size times the scale (`geometry::to_physical_size`), rasterizes text at the scaled font size, and draws one-pixel lines and borders `geometry::stroke_width` physical pixels thick. `Painter::scale_factor` and `Engine::scale_factor` expose the scale; `InputEvent::ScaleChanged` repaints every widget and emits `EngineEvent::ScaleFactorChanged`. A window resize resizes the root so its layout re-arranges, and the root layout's minimum size goes to `Backend::set_minimum_window_size` with `EngineEvent::MinimumWindowSizeChanged`. Docs: `pushrod-docs/docs/concepts/window-resize-and-high-dpi-rendering.md`; example: `pushrod-sdl2/examples/resizable.rs`.

**Problem Statement.** The root widget keeps its initial size when the window is resized, and high-DPI displays get a scaled, blurry image.

**Solution / Scope.** **High-DPI (MVP):** widgets work in logical coordinates; windows are created high-DPI aware, and each widget's texture is rendered at physical resolution (logical size times the window's scale factor), so text and lines stay sharp. One-pixel borders scale to whole physical pixels (1 px at 1x, 2 px at 2x). The scale factor is available to `paint` and changes when a window moves to a different display (engine event, 9.10 (#109)). **Resize:** on window resize, resize the root; containers with a layout (5.5 (#116)) re-arrange, and the window's minimum size comes from the root layout's minimum size hint. Autoresizing anchors (5.4 (#59)) apply after the MVP.

**Acceptance Criteria.**

- Sharp text and lines at 1x, 1.5 (#21)x, and 2x
- Moving a window between displays re-renders at the new scale
- Resizing re-runs layouts and respects minimum size

**Parallelism / Dependencies.** Parallelizable. Requires 5.5 (#116), 10.2 (#106). Pairs with 5.4 (#59) (autoresizing) after the MVP.

**Technical Stack.** Rust, SDL2 window/high-DPI API

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/window-resize-and-high-dpi-rendering.md` ("Window resize and high-DPI rendering", Concepts, new). Guides: High-DPI notes. Rustdoc: Resize behavior. Examples: Resizable example. Screenshots: n/a.

### 1.11 (#26): Application lifecycle: startup and close-request callbacks

**Status:** done (#26). `Engine::on_start` runs once before the first frame (`Engine::run`, or the first `dispatch` or `next_event_with`) and emits `EngineEvent::Started`. `Engine::on_close_request` returns a `CloseDecision` (`Close` or `Stay`); one `Stay` vetoes and emits `EngineEvent::CloseVetoed`, and `Ui::quit` bypasses it. Tests in `tests/close_and_title.rs`. Docs: `pushrod-docs/docs/concepts/application-lifecycle.md`.

**Problem Statement.** There is no hook to run code before the first frame, and no way to ask 'Save changes?' before the window closes.

**Solution / Scope.** `Engine::on_start(|state, ui| ..)` runs once before the first frame. `Engine::on_close_request(|state, ui| -> CloseDecision)` runs when the user closes the window; `CloseDecision::Stay` keeps the application running (for example while an alert asks to save). `ui.quit()` bypasses it.

**Acceptance Criteria.**

- `on_start` runs once before the first draw
- `on_close_request` can veto
- Tests via `Engine::dispatch`

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 (#93).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/application-lifecycle.md` ("Application lifecycle", Concepts, new). Guides: Lifecycle section. Rustdoc: `on_start`, `on_close_request`. Examples: Quit confirmation using an alert (2.9 (#35)). Screenshots: n/a.

### 1.12 (#76): Keyboard mnemonics: underlined shortcut letters

**Status:** done (#76). `paint::parse_mnemonic` and `paint::mnemonic_of` read the `_` marker (`__` is a literal underscore); `paint::text` omits it and underlines the character. `Widget::mnemonic` and `Widget::mnemonic_activates` let a widget declare one; `Button`, `CheckBox` and `Text` do. The core searches the top modal dialog (or the window) on Alt+letter, or the bare letter when no text editor has focus: buttons click, check boxes toggle, and a label focuses the next focusable widget. It emits `EngineEvent::MnemonicActivated`, and debug builds emit `EngineEvent::MnemonicConflict` for a duplicate; `WidgetCache::mnemonic_conflicts` lists duplicates in any build. See `pushrod-widgets/examples/mnemonics.rs`.

**Problem Statement.** Keyboard users need a direct way to reach a control without tabbing through every field. Most desktop toolkits mark a letter in the label as its keyboard equivalent.

**Solution / Scope.** Labels may contain `_` before a character (`"_Save"`); `__` is a literal underscore. `paint::text` draws the character underlined and omits the marker. Each form has a mnemonic table: Alt+letter (or the letter alone when no text field has focus) activates the control: buttons click, check boxes toggle, and a label moves focus to the next focusable widget. Duplicates are reported in debug builds.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Labels with mnemonics: `_` marks the letter, drawn underlined**

![1.12 step set 1: Labels with mnemonics: `_` marks the letter, drawn underlined](mockups/1.12-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Clicked { id }` | Mnemonic activates a button | `on_click(id, ..)` |
| `Toggled { id, checked }` | Mnemonic toggles a check box | `on_toggle(id, ..)` |
| `FocusGained { id }` | Mnemonic on a label focuses the next field | `on_focus_change(id, ..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- Markers are underlined, not drawn
- Alt+letter activates buttons and toggles check boxes; labels focus the next field
- Scoped to the topmost modal dialog
- Duplicate detection in debug builds

**Parallelism / Dependencies.** Not parallelizable. Requires 1.4 (#20).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/keyboard-mnemonics.md` ("Keyboard mnemonics", Concepts, new). Guides: Keyboard section. Rustdoc: Mnemonic syntax. Examples: Mnemonics on example buttons. Screenshots: Gallery tile.

**Sources.** [AmigaOS GadTools autodoc (gadget kinds, underlined keyboard equivalents)](https://amigadev.grimore.org/Includes_and_Autodocs_2._guide/node05a3.html); [ICS: Motif widget descriptions](https://motif.ics.com/book/export/html/341)

### 1.13 (#78): Custom application events with payloads

**Problem Statement.** Applications need their own events ('document saved', 'download 40% done', 'refresh the list') that widgets and callbacks can react to without the library knowing about them, and background threads need a safe way to notify the UI thread.

**Solution / Scope.** `Event::Custom(CustomEvent)` with `CustomEvent { source: Option<WidgetId>, target: EventTarget, payload: Rc<dyn Any> }`; `EventTarget` is `Widget(id)`, `Subtree(id)`, `Broadcast`, or `ApplicationOnly`. Fire with `ui.post(target, payload)` from callbacks or `ctx.post(target, payload)` from widgets; `event.payload::<T>()` downcasts. The core never interprets custom events (no focus, capture, selection, or redraw side effects). They are queued and delivered in order to (1) `handle_event` of each targeted widget with `CUSTOM` in its mask, then (2) `on_custom::<T>(|state, ui, source, payload: &T| ..)`, then (3) `on_event`. Posting during delivery appends to the same queue, with a per-frame cap against runaway loops. `engine.sender()` returns a `Send` handle whose `post` pushes an SDL2 user event (thread-safe) that the run loop turns into a `Custom` event on the UI thread.

```text
 app callback ──ui.post(target, Payload)──┐
 widget ──ctx.post(target, Payload)───────┤
 other thread ──sender.post(..)─> SDL user event ─┤
                                          v
                               event queue (FIFO)  (core ignores Custom)
             ┌────────────────────────────┼──────────────────────────┐
             v                            v                          v
 Widget::handle_event(&Custom)   on_custom::<Payload>(..)      on_event(..)
```

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**No visual; usage sketch**

```rust
 struct DownloadProgress { percent: u8 }

 // background thread
 sender.post(EventTarget::Widget(progress_id), DownloadProgress { percent: 40 });

 // the progress bar's handle_event receives Event::Custom with the payload,
 // and the application can react too:
 engine.on_custom::<DownloadProgress>(|state, ui, _source, p| state.last = p.percent);
```

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Custom(CustomEvent)` | Posted by `ui.post`, `ctx.post`, or `sender().post` | `Widget::handle_event` (targets), `on_custom::<T>(..)`, `on_event(..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- `ui.post`, `ctx.post`, and `sender().post` deliver the payload intact
- Only targeted widgets receive it in `handle_event`
- `on_custom::<T>` fires only for payload type T
- No core side effects
- Runaway re-posting is capped
- Tests for each target and cross-thread posting

**Status:** done (#78).

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 (#93) and 1.2 (#6).

**Technical Stack.** Rust (`std::any`, `Rc`), SDL2 user events

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/custom-events.md` ("Custom Events", Events, new). Guides: 'Custom events' section. Rustdoc: `CustomEvent`, `EventTarget`, `Ui::post`, `EventCtx::post`, `Engine::on_custom`, `Engine::sender`. Examples: Background thread updates a progress bar. Screenshots: n/a.

**Sources.** [Qt: The Event System (accept/ignore, event filters, posting custom events)](https://doc.qt.io/qt-6/eventsandfilters.html)

### 1.14 (#80): Accessibility: expose widgets to screen readers

**Status:** done (#80), except the platform adapter in `pushrod-sdl2`. `Widget::accessibility` returns an `AccessInfo` (role, name, value, numeric range, toggled, selection, actions); the standard widgets override it. `AccessTree` publishes incremental `AccessUpdate`s keyed by `WidgetId`, built only after `InputEvent::AccessibilityActivated(true)`. `AccessAction`s (`Click`, `Focus`, `SetValue`, `SetText`) run the same callbacks as user input and emit `EngineEvent::AccessActionPerformed`; `AccessibilityChanged` reports activation. The optional `accesskit` feature converts updates with `AccessUpdate::to_accesskit` and requests with `from_request`. See `pushrod-widgets/examples/accessibility.rs`.

**Problem Statement.** Because Pushrod draws everything itself, screen readers can't see its controls. Native-widget toolkits get accessibility from the OS; self-drawn toolkits must publish an accessibility tree.

**Solution / Scope.** Give each widget an accessibility role, label, value, and state (default trait method with sensible defaults per widget), and publish the tree with the AccessKit crate, which bridges to Windows, macOS, and Linux accessibility APIs while Pushrod keeps drawing everything through SDL2. Focus changes and value changes update the tree; accessibility actions (press, focus, set value) map onto normal Pushrod events. Do it well, not as box-ticking: build the AccessKit tree from stable `WidgetId`s and send only incremental updates for widgets whose role, name, value, or state changed, never a full rebuild per frame; activate it lazily so applications pay nothing when no assistive technology is running. Composite parts (5.2 (#57)) appear as children, and text fields expose their text and selection.

**Acceptance Criteria.**

- A screen reader announces focused buttons, check boxes, and text fields with name and state
- Accessibility actions trigger the same callbacks as user input
- Updates are incremental (changed nodes only) and the tree is only built when assistive technology is active

**Parallelism / Dependencies.** Parallelizable. Requires 1.1 (#19), 1.4 (#20), 6.2 (#61).

**Technical Stack.** Rust, AccessKit (new optional dependency)

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/accessibility.md` ("Accessibility", Concepts, new). Guides: Accessibility section. Rustdoc: Accessibility trait methods. Examples: Example works with a screen reader. Screenshots: n/a.

**Sources.** [Raph Levien, "Advice for the Next 100 Rust GUIs" (Linebender blog, 2026)](https://linebender.org/blog/next-100-guis/); [AccessKit: cross-platform accessibility infrastructure](https://github.com/AccessKit/accesskit)

### 1.15 (#81): Undo and redo command stack

**Problem Statement.** Users expect Undo/Redo. Without a shared mechanism each application and widget implements its own, and text fields can't participate in application undo.

**Solution / Scope.** `UndoStack` of `Command` objects (`apply`, `revert`, optional `merge` for typing runs) owned by the application state or a form. Text fields push edits by default; Undo/Redo actions (9.5 (#97)) are enabled from `can_undo`/`can_redo`. Chassis uses the same stack for design edits.

**Acceptance Criteria.**

- [x] Undo/redo of text edits and application commands
- [x] Consecutive typing merges into one undo step
- [x] Undo/Redo actions enable and disable automatically

**Parallelism / Dependencies.** Parallelizable. Requires 9.5 (#97).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/undo-and-redo-command-stack.md` ("Undo and redo command stack", Concepts, new). Guides: Undo section. Rustdoc: `undo` module. Examples: Text field with undo. Screenshots: n/a.

**Status:** done (#81). `src/undo.rs`, `Engine::push_command`/`undo`/`redo`/`add_undo_actions`; tests in `pushrod-widgets/tests/undo.rs`; example `pushrod-widgets/examples/undo.rs`. Docs: `pushrod-docs/docs/concepts/undo-and-redo-command-stack.md`.

### 1.16 (#82): Multiple windows: separate OS windows, each with its own engine

**Problem Statement.** Pushrod drives one window. Tool palettes, inspectors (Chassis), and secondary documents need more.

**Solution / Scope.** Each window is a real OS window (an SDL window) driven by its own `Engine` instance with its own widget tree, IDs, focus, and drawing; Pushrod draws everything inside it, while the frame (title bar, close, resize) belongs to the operating system. An `Application` owns the SDL context and a set of engines keyed by window ID, routes each SDL event to the engine for its window, and runs them in one loop (callbacks or `next_event`, 9.11 (#124)). Application state is shared: callbacks receive the state and a `Ui` for their own window, plus `ui.app()` to open, find, or close other windows (`open_window(title, size) -> WindowId`). Closing a window emits `CloseRequested` for that window (vetoable, 1.11 (#26)) and `WindowClosed` (9.10 (#109)); the application ends when the last window closes unless configured otherwise. Modal dialogs can be separate windows or in-window forms (6.7 (#66)).

**Acceptance Criteria.**

- Two OS windows, each with its own engine and widget tree, render and receive input independently
- Shared application state; callbacks can open, find, and close other windows
- Closing one window doesn't end the application unless it's the last
- Works in both callback and event-loop styles

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 (#93).

**Technical Stack.** Rust, SDL2 windows

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/multiple-windows.md` ("Multiple windows", Concepts, new). Guides: Windows section. Rustdoc: Window API. Examples: Example with a second window. Screenshots: n/a.

**Design.** Implement against [`docs/specs/windows.md`](specs/windows.md) (1.36 (#484)), which settles the shape for 1.0: `pushrod_sdl2::Application<S>` owns the windows and the state, `pushrod::window::WindowId`, `Ui::window()` and `Ui::app()`, `EngineEvent::WindowOpened` and `WindowClosed`, `Application::set_quit_on_last_window_closed`, and a separate-window dialog opened with a parent. `pushrod_sdl2::run` and `event_loop` stay the one-window case with the same signatures, and events gain no window field, so it ships in 1.x without breaking changes.

**Status:** done (#82). `pushrod::window` has `WindowId`, `WindowOptions`, `App` (from `Ui::app`: `open_window`, `window`, `windows`, `close_window`), `WindowSet` (the loop, for any `WindowSystem`), and `HeadlessWindows` for tests; `pushrod_sdl2::Application` is the SDL2 application, and `run` its one-window form. `open_window` takes the new window's `Engine` and its settings. Events: `WindowOpened`, `WindowClosed`. Tests: `tests/windows.rs`, `tests/conformance/windows.rs`, `pushrod-sdl2/tests/windows.rs`. Example: `pushrod-sdl2/examples/multiple_windows.rs`. Docs: `pushrod-docs/docs/concepts/multiple-windows.md`.

### 1.17 (#104): Per-state appearance: colors, border, and font for each visual state

**Status:** done (#104). `WidgetCache` sets `HOVERED` and `PRESSED`; the `DRAG_OVER` flag and form-file storage wait for drag and drop and 6.2 (#61).

**Problem Statement.** Today a widget's look is hard-coded per state (the button inverts when pressed). Applications can't say 'this button turns blue on hover' or 'this field gets a thicker border when focused', and every widget re-implements its own state colors.

**Solution / Scope.** Add `StateStyle { background, foreground, border_color, border_width, font: Option<TextStyle> }` and an `Appearance` on `WidgetCore` holding one `StateStyle` per visual state: `normal`, `pressed`, `hovered`, `focused`, `disabled`, `checked`, `drag_over`. Unset fields fall back to `normal`, and `normal` falls back to the built-in defaults (today's look: pressed = inverted). `paint` helpers read the *effective* style for the current state (`self.style()`), so widgets get state-dependent appearance without code. API: `set_style(VisualState::HOVERED, StateStyle { background: Some(..), .. })`, `appearance_mut()`. State changes (pointer enter/exit, press/release, drag in/out, focus) invalidate only when the effective style actually changes. Appearance is a property (6.2 (#61)), so form files and Chassis store it, and parts of composites (5.2 (#57)) have their own.

```text
state change ──> effective style = appearance[state] ⟶ falls back to appearance.normal ⟶ built-in default
                  │
                  └─> repaint only if the effective style changed
```

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**One button through its states with a custom appearance (hover = blue, pressed = dark blue)**

![1.17 step set 1: One button through its states with a custom appearance (hover = blue, pressed = dark blue)](mockups/1.17-1.png)

**A drop target in its drag-over state**

![1.17 step set 2: A drop target in its drag-over state](mockups/1.17-2.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PointerEntered / PointerExited { id }` | Pointer moves in or out (hover state) | `on_hover(id, ..)` |
| `PointerPressed / PointerReleased { id }` | Mouse button down / up on the widget (pressed state) | `on_press(id, ..)`, `on_release(id, ..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- `StateStyle` and `Appearance` on every widget with fallback to normal and built-in defaults
- Hover, press/release, focus, disabled, checked, and drag-over switch the effective style automatically
- Default look unchanged (golden images identical)
- Repaint only when the effective style changes
- Stored in form files

**Parallelism / Dependencies.** Not parallelizable. Requires 1.1 (#19), 9.1 (#93).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/per-state-appearance.md` ("Per-state appearance", Concepts, new). Guides: 'Appearance and states' section. Rustdoc: `StateStyle`, `Appearance`, `Widget::style`. Examples: Example: hover color on a button. Screenshots: Gallery tile per state.

**Sources.** [GEM AES object structure (flags, states, object tree)](https://www.seasip.info/Gem/aestruct.html)

### 1.18 (#111): Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate)

**Status:** done (#111). The spike passes the gate; Parley ships behind the off-by-default `parley` feature until the glyph atlas (#3) moves the painter onto glyph runs.

**Problem Statement.** SDL_ttf renders strings but doesn't handle complex scripts, right-to-left text, proper line breaking, font fallback for missing glyphs, or the caret and selection geometry that text fields need. Writing that ourselves would be a large, error-prone project; the ecosystem has converged on shared solutions.

**Solution / Scope.** Use Parley for layout only: it computes glyph positions, line breaks, bidi, and font fallback, and provides caret and selection geometry; it does not draw. Pushrod keeps drawing: each glyph from Parley's glyph runs is rasterized once (with swash) into a CPU bitmap, uploaded into the SDL2 glyph-atlas texture (1.7 (#3)), and drawn by copying atlas rectangles with color modulation, so the GPU-first design is unchanged and steady-state text drawing does no CPU rasterization. **Compatibility gate (first step):** a spike in `examples/parley_spike.rs` renders labels and a text field through Parley → glyph bitmap → SDL2 atlas texture. It must show (a) no per-frame CPU rasterization after warm-up, (b) the same texture/blit path as other widgets, and (c) acceptable binary size and startup time. If the spike fails, Parley stays behind an off-by-default `parley` Cargo feature and the default `TextLayout` remains SDL_ttf-based until it passes. Text layouts are cached per widget and recomputed only when text, font, or width changes, and they supply size hints to layout managers (5.5 (#116)). The `TextLayout` trait allows Cosmic Text or a bitmap-font layout (vintage targets, 10.4 (#108); Parley can also build without std via its `libm` feature).

**Acceptance Criteria.**

- Spike passes the compatibility gate (or Parley is feature-gated off by default with the reason recorded in the issue)
- Glyphs rasterized once into the SDL2 atlas; steady-state drawing is texture copies only
- RTL, CJK, and emoji fallback render correctly; caret/selection geometry drives text fields
- Layouts cached; recomputed only on text/font/width change; provide size hints
- `TextLayout` trait with Parley as default once the gate passes

**Parallelism / Dependencies.** Not parallelizable. Requires 10.2 (#106).

**Technical Stack.** Rust, Parley (new dependency), SDL2 render API

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/text.md` ("Text", Concepts, new). Guides: 'Text' section. Rustdoc: `TextLayout`, layout caching. Examples: International text sample in the gallery. Screenshots: Gallery tile.

**Sources.** [Raph Levien, "Advice for the Next 100 Rust GUIs" (Linebender blog, 2026)](https://linebender.org/blog/next-100-guis/); [Parley (Linebender): rich text layout library](https://github.com/linebender/parley)

### 1.19 (#112): Input method (IME) support: composition text and candidate window

**Status:** done (#112) for `TextField`, and for `TextArea` (#87). `InputEvent::Composition` and `Event::TextComposing` carry the composition to the focused widget, which draws it underlined and keeps it out of its text; `CompositionStarted/Updated/Ended` engine events report it; `Widget::text_input_rect` and `Backend::set_text_input_rect` place the platform candidate window at the caret. Headless tests cover the logic; a Japanese and Chinese IME check on real platforms is still to be done by hand with the gallery.

**Problem Statement.** Chinese, Japanese, and Korean users type through an input method: keystrokes produce composition (pre-edit) text that is shown underlined until committed, and the platform shows a candidate list near the caret. Without this, text fields are unusable for a large share of users.

**Solution / Scope.** Handle SDL's text-editing events: show composition text inline at the caret with an underline (and the IME's own cursor/selection within it), replace it on each update, and insert it on commit (`TextEntered`). Report the caret rectangle with SDL's text-input rectangle so the platform candidate window appears next to the caret. Emit `CompositionStarted/Updated/Ended` engine events (9.10 (#109)). Works for single-line fields and the text area.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Composing Japanese in a text field**

![1.19 step set 1: Composing Japanese in a text field](mockups/1.19-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Engine(CompositionStarted / CompositionUpdated / CompositionEnded)` | Input method composition begins, changes, or ends | `on_engine_event(..)` |
| `TextChanged { id }` | Only when the composition is committed | `on_text_change(id, ..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- Japanese and Chinese input methods compose and commit correctly in a text field
- Candidate window appears at the caret and follows it
- Composition never fires `TextChanged` until committed

**Parallelism / Dependencies.** Not parallelizable. Requires 1.4 (#20), 1.18 (#111).

**Technical Stack.** Rust, SDL2 text input/editing events

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/text-input-and-ime.md` ("Text Input and IME", Guides, new). Guides: 'Text input' section. Rustdoc: IME behavior in text widget docs. Examples: Gallery field tested with an IME. Screenshots: Gallery tile.

**Sources.** [Raph Levien, "Advice for the Next 100 Rust GUIs" (Linebender blog, 2026)](https://linebender.org/blog/next-100-guis/)

### 1.20 (#113): Layers and invalidation: cache hints, texture memory budget, incremental pipeline

**Status:** done (#113). `pushrod::cache::CacheHint { Own, Parent, Auto }` (`Widget::cache_hint`, `set_cache_hint`); `WidgetCache::texture_count`, `texture_memory`, `texture_budget`, `set_texture_budget`, `has_own_texture`; `pushrod::widget::Invalidation { Composite, Paint, Layout }` (`Widget::invalidate`, `invalidation`); `set_origin` and `set_hidden` only re-composite; engine events `LayersChanged` and `TextureEvicted`; benchmarks `gallery_textures` and `gallery_textures_own`. Tests in `tests/layers.rs` and `pushrod-sdl2/tests/layers.rs`; a Showcase page (Layers). Docs: `pushrod-docs/docs/concepts/layers-and-invalidation.md`.

**Problem Statement.** Pushrod gives every widget its own texture. Cached layers avoid re-rendering unchanged content, but they cost GPU memory, and too many small layers can be slower than drawing into a parent. A toolkit is at heart an incremental computation engine: work should be redone only at the level that changed.

**Solution / Scope.** Add `CacheHint { Own, Parent, Auto }` per widget: `Own` keeps a texture (a repaint boundary), `Parent` paints into the nearest ancestor's texture, `Auto` uses heuristics (size, repaint frequency, child count). A texture memory budget with LRU eviction frees textures of hidden or rarely changing widgets. Split invalidation into three levels: layout (size/position or text layout changed), paint (appearance changed), and composite (only position or visibility changed, so no repaint, just a re-blit). Report texture memory in benchmarks (7.7 (#115)).

**Acceptance Criteria.**

- Cache hints honored; Auto measurably reduces texture count on the gallery
- Memory budget enforced with eviction
- Moving a widget re-composites without repainting
- Golden images unchanged

**Parallelism / Dependencies.** Parallelizable. Requires 10.2 (#106), 7.7 (#115).

**Technical Stack.** Rust, SDL2

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/layers-and-invalidation.md` ("Layers and invalidation", Concepts, new). Guides: 'Performance' section. Rustdoc: `CacheHint`, invalidation levels. Examples: n/a. Screenshots: n/a.

**Sources.** [Raph Levien, "Advice for the Next 100 Rust GUIs" (Linebender blog, 2026)](https://linebender.org/blog/next-100-guis/)

### 1.21 (#130): Split the standard widgets into the pushrod-widgets crate

**Problem Statement.** With the widgets inside the core crate, the core and the look are tied together. Anyone wanting a different look (shadows, gradients) or specialized widgets (tree view, graph view, 3D container) would have to change Pushrod itself.

**Solution / Scope.** A Cargo workspace with two crates. **`pushrod`** (the core, repository root): engine, widget tree and IDs, events and callbacks, `paint` helpers, texture and font caches, and shared widget behavior. Its only widget is `RootWidget`, the window's ID-0 background, so the engine doesn't depend on any widget library; `Engine::set_background(color)` recolors it. **`pushrod-widgets`** (`pushrod-widgets/`): the standard KISS widget set (`Panel`, `Frame`, `Text`, `Button` today; every widget in this roadmap's widget epics lands here). It depends on `pushrod` and uses only its public API, so the crate boundary itself guarantees another library can do anything it does. The example and the widget tests move with the widgets; the core keeps tests that need no widgets. Both crates are versioned and published together (7.5 (#73)).

**Acceptance Criteria.**

- `cargo test --workspace`, clippy, and docs pass
- The core builds and runs with no widget crate (root widget only)
- `pushrod-widgets` uses only public core API
- Docs, README, and examples show both dependencies

**Parallelism / Dependencies.** Not parallelizable. Requires PR #10. Do before the widget epics, so new widgets land in `pushrod-widgets`.

**Technical Stack.** Rust, Cargo workspace

**Documentation.** Docusaurus page: `pushrod-docs/docs/getting-started/installation.md` ("Installation", Getting started, update). Guides: update the guide or concept page covering: installation (two crates), Widget libraries. Rustdoc: crate-level docs for both crates; `RootWidget`, `Engine::set_background`. Examples: `cargo run -p pushrod-sdl2 --example base`. Screenshots: n/a.

### 1.22 (#131): Widget libraries: extend or replace pushrod-widgets

**Problem Statement.** pushrod-widgets is deliberately plain. Applications that want drop shadows, gradients, or rounded corners, or specialized widgets such as a tree view, a graph view, or a 3D container, need a supported way to build them without forking Pushrod, and forms designed in Chassis need to load them.

**Solution / Scope.** **Extending:** a crate depends on `pushrod` (and `pushrod-widgets` if it reuses or wraps standard widgets) and defines new widgets; they share the tree, IDs, events, callbacks, and shared behavior with every other widget. **Replacing:** a crate depends on `pushrod` alone and supplies its own widget set, drawing however it likes into each widget's texture. **Registration (forms and Chassis):** each library exposes `register(&mut WidgetRegistry)` (6.1 (#60)) under its own type-name prefix (`pushrod.button`, `acme.tree_view`). A replacement library may register the standard type names (`pushrod.button`, ...) so existing form files load with its look, without changing the forms. **Rules:** pushrod-widgets uses only public core API (enforced by the crate boundary); anything a library needs that the core doesn't expose is a core issue. **Example:** `examples/widget-library/`, a small crate that adds one new widget and one restyled replacement of a standard widget (deliberately outside pushrod-widgets, so it can break the KISS rules there), with a test that loads a form using it.

**Acceptance Criteria.**

- A separate crate adds a widget that works with IDs, events, callbacks, and focus like a standard one
- A replacement library registers standard type names and a form loads with its look
- Docs page explains extending and replacing

**Status:** done (#131). Example crate `examples/widget-library/` (`acme-widgets`, depends on `pushrod` alone): `acme_widgets::register` adds `acme.rating` (`Rating`: focusable, arrow, Home and End keys and clicks, emits `ValueChanged`); `acme_widgets::register_replacements` registers `ShadowButton` (drop shadow, gradient, rounded corners) as `pushrod.button`, so standard forms load with its look; `register_form_types` saves both. Tests in `examples/widget-library/tests/form.rs` load a form mixing standard and library widgets. Docs: `pushrod-docs/docs/concepts/widget-libraries.md`.

**Parallelism / Dependencies.** Parallelizable. Requires 1.21 (#130), 6.1 (#60).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/widget-libraries.md` ("Widget libraries", Concepts, update). Guides: update the guide or concept page covering: Widget libraries. Rustdoc: `WidgetRegistry` registration per library. Examples: `examples/widget-library/`. Screenshots: n/a.

### 1.23 (#136): Public API polish before publishing: builders, prelude, and stability

**Status:** done (#136). Widget types drop the `Widget` suffix (`Button`, `Text`, `Frame`, `Panel`); constructors take at most one required argument and are configured with chained setters (`at`, `size`, `font`, ...); public enums are `#[non_exhaustive]`; `pushrod::prelude` and `pushrod_widgets::prelude` exist; `cargo-semver-checks` is wired into CI for pull requests once the crates are published (set the repository variable `SEMVER_CHECKS` to `true`).

**Problem Statement.** Constructors take many positional arguments (`ButtonWidget::new` takes nine), and every new event or option would be a breaking change. With two crates and third-party widget libraries, the core's public API is a contract.

**Solution / Scope.** **Construction:** short constructors with sensible defaults plus chained setters (`Button::new("OK").at(20, 60).size(120, 24)`), or a builder where a widget has many options; the default font, colors, and size come from the engine (1.24 (#137)). **Names:** decide once whether widget types keep the `Widget` suffix (`ButtonWidget`) or drop it (`Button`), and apply it across the crates and the roadmap. **Stability:** `#[non_exhaustive]` on public enums (events, keys) and option structs; `#[must_use]` where results matter; `Debug` on public types. **Preludes:** `pushrod::prelude` and `pushrod_widgets::prelude` export what applications normally use. **Policy:** semantic versioning; after the first release, `cargo-semver-checks` runs in CI.

**Acceptance Criteria.**

- [x] No public constructor needs more than three required arguments
- [x] Public enums are `#[non_exhaustive]`
- [x] Quick start uses the preludes
- [x] Naming decision recorded in the roadmap's Naming section

**Parallelism / Dependencies.** Parallelizable. Requires 1.21 (#130), 9.1 (#93), 1.24 (#137), 1.25 (#138).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/creating-an-application.md` ("Creating an application", Guides, update). Guides: update the guide or concept page covering: quick start, creating an application, every widget page's Creating it section. Rustdoc: constructors, builders, preludes. Examples: all examples updated. Screenshots: n/a.

### 1.24 (#137): Fonts: shared font handles and a built-in default font

**Status:** done (#137). `pushrod::font::{Font, FontRegistry}`; `engine.fonts().load(family, path)` and `load_bytes`; Open Sans Regular is embedded with its license (`assets/OFL.txt`) and is the default; widget constructors take a `Font`.

**Problem Statement.** Every text widget takes a font file path, size, and style, so applications repeat them everywhere and the quick start fails unless it runs from a directory containing `assets/`.

**Solution / Scope.** A `Font { family, size, style }` handle, cheap to clone, resolved by the font cache (1.7 (#3)). Fonts are registered once (`engine.fonts().load("Body", path)` or from bytes). The core embeds one default font (an OFL-licensed sans serif, with its license file) so `Font::default()` works with no files at all; applications can change the default. Widgets use the engine's default font unless given one.

**Acceptance Criteria.**

- [x] Quick start runs from any directory with no font files
- [x] Widgets accept a `Font` handle; no file paths in widget constructors
- [x] Embedded font's license included and noted in the docs

**Parallelism / Dependencies.** Parallelizable. Requires 1.7 (#3).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/text-and-fonts.md` ("Text and fonts", Concepts, new). Guides: update the guide or concept page covering: a new Text and fonts page, quick start. Rustdoc: `Font`, `FontCache::load`, default font. Examples: examples drop font paths. Screenshots: n/a.

### 1.25 (#138): Errors: return Result instead of panicking

**Status:** done (#138). `pushrod::error::Error` and `Result`; `Sdl2Backend::new`, `run`, `event_loop`, `Painter::image`, `FontCache::layout` and `draw`, and `WidgetCache::try_add_child` return `Result`; failures inside the run loop arrive as `EngineEvent::Error`. `clippy::unwrap_used` and `clippy::expect_used` are denied outside tests.

**Problem Statement.** Library code calls `unwrap()` on font loading, texture creation, and SDL initialization, so a missing file or driver problem crashes the application instead of letting it recover or report the problem.

**Solution / Scope.** A `pushrod::Error` enum (backend initialization, font, image, texture, unknown widget ID, form file) implementing `std::error::Error`, and `Result` on every fallible public function. No `unwrap`/`expect` in library code except documented invariants, enforced with `clippy::unwrap_used` and `clippy::expect_used` outside tests. Errors that happen inside the event loop are reported through an `Error` engine event (9.10 (#109)) rather than a panic.

**Acceptance Criteria.**

- No `unwrap`/`expect` in library code (lints enforced)
- Missing font or image returns an error, not a panic
- Error event delivered for failures during the run loop

**Parallelism / Dependencies.** Parallelizable. Requires 9.10 (#109).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/creating-an-application.md` ("Creating an application", Guides, update). Guides: update the guide or concept page covering: a new Errors section in creating an application. Rustdoc: `pushrod::Error`, fallible functions. Examples: examples handle errors with `?`. Screenshots: n/a.

### 1.26 (#289): Text truncation: shorten text that doesn't fit with an ellipsis

**Status:** done (#289). `paint::text` takes a `Truncate` mode; `Text` and `Button` default to `End`.

**Problem Statement.** Text that doesn't fit its widget is currently clipped mid-letter or drawn over its neighbors. Buttons, labels, list rows, table cells, tabs, and breadcrumbs all meet text that is too long sooner or later, and every toolkit handles it the same way: shorten it and show an ellipsis.

**Solution / Scope.** `paint::text` and the text layout (1.18 (#111)) take a `Truncate` mode: `None` (clip, as today), `End` ("Quarterly rep…"), `Start` ("…report.txt"), or `Middle` ("Quart…t.txt", for paths and file names). The cut falls on a grapheme boundary and the ellipsis is measured in the same font. `Text` and `Button` get a `truncate` property (default `End`); every later widget that draws text uses the same helper, so list rows, table cells, tabs, and menu items behave alike. `is_truncated()` reports whether text was shortened, so a tooltip (2.13 (#77)) can show the full text. Truncated layouts are cached with the rest of the text layout.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**A label in a narrow space: clipped today, then End, Start, and Middle truncation**

![1.26 step set 1: A label in a narrow space: clipped today, then End, Start, and Middle truncation](mockups/1.26-1.png)

**Acceptance Criteria.**

- End, Start, and Middle modes cut on grapheme boundaries and never overflow the widget
- Text that fits is drawn unchanged
- `is_truncated()` reports shortening
- Text and Button widgets default to End; paint tests cover all modes

**Parallelism / Dependencies.** Parallelizable. Requires 1.18 (#111), 1.7 (#3).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/text.md` ("Text", Concepts, update). Guides: update the guide or concept page covering: Text (truncation section). Rustdoc: `Truncate`, `paint::text`. Examples: Truncation modes in the showcase. Screenshots: Text page screenshot.

### 1.27 (#290): Wrapped text: multi-line labels that reflow

**Status:** done (#290). `Text` has `wrap`, `max_lines` and `height_for_width`; layouts call `height_for_width` once 5.5 (#116) lands.

**Problem Statement.** Alert messages, explanations beside options, and help text are sentences, not single lines. Today a label draws one line; long text is cut off, so dialogs with real messages can't be built.

**Solution / Scope.** `Text` gets `wrap: Wrap` (`None`, `Word`, `Anywhere`) and `max_lines`. With wrapping on, the text layout (1.18 (#111)) breaks lines to the widget's width, honoring explicit `\n`; alignment (left, center, right) applies per line. If `max_lines` is set and the text needs more, the last line is truncated with an ellipsis (1.26 (#289)). The widget reports its height for a given width (`height_for_width`), which the layout managers (5.5 (#116)) use so a wrapped label pushes the widgets below it down. The boxed label (2.1 (#27)), check box and radio labels, and the alert (2.9 (#35)) use the same wrapping when they are built.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**A paragraph label: one clipped line today, wrapped, narrower (reflowed), and limited to two lines**

![1.27 step set 1: A paragraph label: one clipped line today, wrapped, narrower (reflowed), and limited to two lines](mockups/1.27-1.png)

**Acceptance Criteria.**

- Text wraps at word boundaries and reflows when the width changes
- `max_lines` truncates the last line with an ellipsis
- `height_for_width` is reported and used by layouts once 5.5 (#116) lands
- Explicit line breaks and per-line alignment

**Parallelism / Dependencies.** Parallelizable. Requires 1.18 (#111), 1.7 (#3), 1.26 (#289).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/text.md` ("Text", Concepts, update). Guides: update the guide or concept page covering: Text (wrapping section). Rustdoc: `Wrap`, `Text::wrap`. Examples: Wrapped paragraph in the showcase. Screenshots: Text page screenshot.

### 1.28 (#440): Text editing key bindings per platform, replaceable by the application

**Problem Statement.** `TextField::on_key` hard-codes its keys. Any key with Ctrl or GUI (Cmd) is a command for `a`, `c`, `x`, and `v`, and Ctrl or Alt means "by word". That doesn't match any one platform:

- **macOS:**
  - Ctrl+A selects all, where it should move to the start of the line.
  - Cmd+Left and Cmd+Right move one character, where they should go to the start and end of the line.
  - Cmd+Delete does nothing, where it should delete to the start of the line.
- **Windows and Linux:**
  - Alt+Left and Alt+Right move by word, which is not the convention there.
  - Ctrl+Insert, Shift+Delete, and Shift+Insert (copy, cut, paste) do nothing. Qt supports them.
- **AltGr layouts:** on Windows, AltGr arrives as Ctrl+Alt. On Polish, German, and other layouts, AltGr+C or AltGr+V types a character, and today that same press also runs Copy or Paste.
- **No way to change them:** an application can't change or add bindings, and the text area (#87), the selectable label (#291), and the code editor (#144) would each have to repeat this logic.

**Solution / Scope.**

- **Shared commands.** Add `pushrod::text::EditCommand`: move (character, word, line start and end), each with a select variant, plus delete back and forward (character, word, to line start and end), SelectAll, Copy, Cut, Paste, Undo, and Redo.
- **Key maps.** Add `pushrod::text::KeyBindings`, a map from `(Key, Modifiers)` to `EditCommand`. Presets: `KeyBindings::pc()`, `KeyBindings::mac()`, and `KeyBindings::platform()`, which picks by `target_os` and is the default. The defaults are the table in the mockup, including the macOS Emacs keys (Ctrl+A, Ctrl+E, Ctrl+K).
- **Engine-wide and per field.** `Engine::set_key_bindings` sets the bindings for the whole application; `TextField::key_bindings(..)` overrides them for one field. Both can replace, add, or remove single bindings.
- **AltGr.** On Windows and Linux, a key with both Ctrl and Alt is never a command.
- **The text field looks up commands** instead of matching keys:
  - Undo and Redo go to the engine's Undo and Redo actions (#81, #97), so the field's edits stay on the one undo stack.
  - Word commands still follow the password rules from the password editing fix (#436).
- **Menus show the right keys.** Shortcut labels (in menus and in the context menu, #443) come from the active bindings, so macOS shows Cmd and the others show Ctrl.

**Acceptance Criteria.**

- With `KeyBindings::mac()`: Option+Left and Option+Right move by word; Cmd+Left and Cmd+Right go to the line ends; Cmd+Delete deletes to the start; Ctrl+A goes to the start; Cmd+A selects all.
- With `KeyBindings::pc()`: Ctrl+Left and Ctrl+Right move by word; Alt+Left does nothing in the field; Ctrl+Insert, Shift+Delete, and Shift+Insert copy, cut, and paste.
- Ctrl+Alt+V types the character from the text event and doesn't paste.
- An application can rebind Select All to F2 for one field without affecting others.
- Tests drive every row of the default table for both presets.

**Parallelism / Dependencies.** Parallelizable. After the password editing fix (#436) and "Paste is one edit" (#437). Uses actions (#97) and undo (#81), both done. The text area (#87), selectable label (#291), and code editor (#144) use it when they are built.

**Technical Stack.** Rust, `src/text/` (new module), `src/engine.rs`, `pushrod-widgets/src/text_field.rs`.

**Documentation.** Update `pushrod-docs/docs/widgets/text-field.md` (and `pushrod-docs/docs/guides/text-input-and-ime.md` where it applies) for the behavior that changed, including every new setting and its default.


### 1.29 (#442): Primary selection on X11 and Wayland: select to copy, middle-click to paste

**Problem Statement.** On Linux and the BSDs, users expect two clipboards. Selecting text puts it in the *primary selection*, and a middle click pastes it, separately from Ctrl+C and Ctrl+V. Pushrod fields support neither, so selecting in a Pushrod field and middle-clicking in a terminal pastes something else, and middle-clicking in a Pushrod field does nothing.

SDL added primary selection support for X11 and Wayland in 2.26 (`SDL_SetPrimarySelectionText` and `SDL_GetPrimarySelectionText`). The `sdl2` crate Pushrod uses (0.38) exposes it as `ClipboardUtil::set_primary_selection_text` and `primary_selection_text`.

**Solution / Scope.**

- **Backend:** add `Backend::set_primary_selection_text` and `primary_selection_text`, with defaults that do nothing, implemented in `pushrod-sdl2`.
- **When a selection is finished,** the text field offers it as the primary selection: on mouse release after a drag, after a double or triple click, after a Shift+key selection, and after Select All. Never on every drag move.
- **A middle click** in an enabled, editable field moves the caret to the click and inserts the primary selection there. The engine reads the primary selection only in response to that click, using the request-then-deliver path from #438, and inserts it as one edit with `insert_text`.
- **Masked fields** never offer their text as the primary selection unless `masked_copy(true)` is set (#436).
- **Setting:** `Engine::set_primary_selection(bool)`, default `true` on Linux and the BSDs and `false` elsewhere (where it does nothing anyway).

**Acceptance Criteria.**

- Under X11, selecting `Anytown` in a field makes `xclip -selection primary -o` print `Anytown`; a middle click in another Pushrod field inserts it there, with one `TextChanged`.
- Text selected in another application middle-click pastes into a Pushrod field.
- Selecting in a masked password field leaves the primary selection unchanged.
- With `set_primary_selection(false)`, nothing is offered and a middle click does nothing.
- The headless backend records primary selection writes and reads for tests, and nothing is read until a middle click.

**Parallelism / Dependencies.** Parallelizable. After "Paste is one edit" (#437) and "Clipboard: read it when the user pastes" (#438). Uses the masked-copy setting from the password editing fix.

**Technical Stack.** Rust, `src/backend/`, `pushrod-sdl2/src/backend.rs`, `src/engine.rs`, `pushrod-widgets/src/text_field.rs`.

**Documentation.** Update `pushrod-docs/docs/widgets/text-field.md` (and `pushrod-docs/docs/guides/text-input-and-ime.md` where it applies) for the behavior that changed, including every new setting and its default.


### 1.30 (#452): Recover from GPU render target and device resets

**Status:** done (#452). `InputEvent::RenderTargetsReset` and `InputEvent::RenderDeviceReset` are never masked; the engine repaints every widget (`WidgetCache::repaint_all`, since a targets reset loses texture contents and `invalidate_all` only recomposes) and emits `EngineEvent::RenderReset { device }`. On a device reset `Sdl2Backend` forgets, without destroying, the widget textures, the compositor's frame, the glyph atlas, and the image cache before delivering the event. Test hooks: `HeadlessBackend::simulate_render_targets_reset`, `simulate_render_device_reset` (with `textures_created`, `textures_destroyed`, `textures_forgotten`, `live_textures`) and `Sdl2Backend::simulate_render_reset` (with `texture_count`); tests in `tests/render_reset.rs` and `pushrod-sdl2/tests/render_reset.rs`. Docs: the "GPU resets" section of `pushrod-docs/docs/platforms/backends.md`. The checks by hand on Windows are pending.

**Problem Statement.** Pushrod caches every widget in an SDL render-target texture and redraws a widget only when it is invalidated. SDL can take those textures away:

- **`SDL_RENDER_TARGETS_RESET`:** render-target contents are lost and must be redrawn. Direct3D doesn't keep a copy of render-target memory, so it happens on Windows with Alt+Enter, the screensaver, Win+L, another program going full-screen, a driver update, sleep and resume, and remote desktop.
- **`SDL_RENDER_DEVICE_RESET`:** the device itself was reset, and every texture must be recreated (Direct3D 11, Android).

Neither the engine nor `pushrod-sdl2` handles either event. `to_input_event` (`pushrod-sdl2/src/input.rs`) drops both. After a reset, cached widgets show black or garbage until something happens to invalidate them, and after a device reset the texture handles Pushrod holds are dead.

**Solution / Scope.**

- **New input events.** Add `InputEvent::RenderTargetsReset` and `InputEvent::RenderDeviceReset`, translated in `to_input_event` and passed through the event mask.
- **Targets reset.** The engine calls `WidgetCache::invalidate_all()` and redraws everything on the next frame. Textures are kept.
- **Device reset.** The backend rebuilds every GPU resource:
  - each widget texture in the `TextureStore`;
  - the compositor's textures;
  - the glyph atlas in `FontCache`;
  - the `ImageCache`.

  Forget the old handles **without** destroying them, because SDL already freed them; destroying them would be a double free with `unsafe_textures`. Then invalidate everything.
- **Engine event.** Emit an engine event (`EngineEvent::RenderReset { device }`) so applications that draw their own textures can rebuild them, per the event rule (9.10, #109).
- **Test hook.** Add a backend method to simulate each event, and use it in tests.

**Acceptance Criteria.**

- Under the headless backend, a simulated targets reset invalidates every widget, and the next frame repaints them all.
- A simulated device reset rebuilds the texture store, the compositor, the glyph atlas, and the image cache. A texture-count check shows no leak, and no old handle is destroyed (counted by the headless backend). The AddressSanitizer job from #454 later runs resets too.
- By hand on Windows, the Showcase and the extra-widgets Showcase draw correctly after Win+L and unlock, after toggling full screen, and after sleep and resume.
- Applications receive `EngineEvent::RenderReset`.

**Parallelism / Dependencies.** Not parallelizable. 

**Technical Stack.** 

**Documentation.** Add a "GPU resets" section to `pushrod-docs/docs/platforms/backends.md`: when the events happen, what Pushrod does, and what an application that keeps its own textures must do.


### 1.31 (#465): Keyboard-only focus ring: show the focus outline after keyboard navigation, hide it after mouse clicks

**Problem Statement.** Pushrod draws a dotted focus outline whenever a widget has focus, including right after it was clicked with the mouse. Users who click don't need it, and it makes buttons look selected; users who navigate with the keyboard need it. macOS, Windows, and web browsers show the focus indicator only after keyboard navigation.

**Solution / Scope.**

- **Track how focus moved:** the engine records whether the last focus change came from the keyboard (Tab, Shift+Tab, arrow keys between controls, mnemonics, Return or Escape moving focus) or from the pointer.
- **Show the outline** (`paint::state_overlay`, after #424) only when the focus came from the keyboard. A pointer click on any widget hides it; the next keyboard navigation shows it again.
- **Text fields and text areas** always show their caret and focus ring when focused, because typing needs them.
- **Setting:** `Engine::set_focus_ring(FocusRing::Keyboard)` (default), `FocusRing::Always` (today's behavior), or `FocusRing::Never`.
- **Accessibility is unchanged:** screen readers still get every focus change.
- **Engine event:** `FocusRingVisibilityChanged { visible }`.

**Acceptance Criteria.**

- Clicking a button gives it focus without an outline
- Pressing Tab shows the outline on the next control; clicking hides it again
- Mnemonics and arrow-key navigation show the outline
- Text fields always show their caret and ring when focused
- `FocusRing::Always` and `Never` work
- Golden images for each case

**Parallelism / Dependencies.** Parallelizable. Requires 1.4 (#20) and the focus outline fix (#424).

**Technical Stack.** Rust, Pushrod

**Documentation.** Add `pushrod-docs/docs/concepts/focus.md` ("Focus", in **Concepts**)


### 1.32 (#467): Remember window and layout state: size, position, split positions, column widths, and more

**Problem Statement.** Users expect an application to reopen the way they left it: the same window size and position, the same pane sizes, column widths, and selected tab. Every application has to write this by hand today, and most don't.

**Solution / Scope.**

- **`Persist` trait** for widgets with layout state users change: window (size, position, maximized, which display), split view (divider positions), table view (column widths and order, sort), tab view (selected tab), tree view and expander (expanded nodes), list view (scroll position, optional). Keyed by widget name, so it survives form edits that keep names.
- **`ui.save_state()` and `ui.restore_state()`**, called automatically on close and after loading a form (setting, default on), storing a small file in the platform's configuration directory under the application's name (or a path the application chooses).
- **Safe restore:** a window restored onto a display that no longer exists, or off-screen, is moved onto the nearest visible display; sizes are clamped to the minimum sizes.
- **Opt out** per widget (`persist(false)`) or entirely.
- **Engine events:** `StateSaved`, `StateRestored`.

**Acceptance Criteria.**

- Resizing the window, moving a split divider, widening a column, and choosing a tab are all restored on the next launch
- A window saved on a second display that has since been unplugged opens on the main display
- Widgets with `persist(false)` aren't saved
- Renamed widgets fall back to defaults without errors
- Headless tests cover save, restore, and clamping

**Parallelism / Dependencies.** Parallelizable. Requires 1.10 (#25), 3.9 (#47), 4.9 (#92), and 4.4 (#51).

**Technical Stack.** Rust, Pushrod, `serde`, `directories` (configuration paths)

**Documentation.** Add `pushrod-docs/docs/guides/remembering-state.md` ("Remembering window and layout state", in **Guides**)


### 1.33 (#468): Locale: number and date formatting, and translations of Pushrod's own text

**Status:** done (#468). `pushrod::locale::Locale` formats and reads numbers and dates (ICU4X behind the `locale` feature, English formats without it); `Engine::set_locale` and `Ui::set_locale` override the system locale from `Backend::system_locale`, tell every widget (`Widget::locale_changed`), and emit `LocaleChanged`. Numeric text fields display and parse with the locale's separators; the file chooser, alerts and accessibility names use the string table in `pushrod-widgets/resources/strings/` (English, German, French, Spanish), replaceable with `Engine::set_string` or resource strings (`StringChanged`). Spin boxes and the date and time widgets (extra widgets 3.1 to 3.3) don't exist yet; they use `Locale` when built. Docs: `pushrod-docs/docs/guides/localization.md`; Showcase: Localization page.

**Problem Statement.** Pushrod formats every number with a decimal point and every date month-first, and its own text (OK, Cancel, the file chooser, context menus) is English only. A German user typing `1.234,56` gets an error; a French user sees a calendar starting on Sunday and buttons in English.

**Solution / Scope.**

- **Locale** detected from the operating system at start-up and overridable with `Engine::set_locale("de-DE")`; changing it emits `LocaleChanged` (already a broadcast event) and re-renders text.
- **Numbers:** numeric text fields (2.6) and spin boxes display and parse with the locale's decimal and grouping separators; the stored value is unchanged.
- **Dates and times:** date order, separators, month and day names, and the first day of the week for the date picker, calendar, and time fields (extra widgets 3.1 to 3.3).
- **Pushrod's own text** (button captions, file chooser, alerts, context menus, accessibility descriptions) comes from a built-in string table, shipped in English with contributed translations, replaceable by the application's own resources (6.11).
- **Implementation:** ICU4X (`icu_decimal`, `icu_datetime`, `icu_calendar`) behind a `locale` feature, with a small built-in fallback (English formats) when the feature is off.

**Acceptance Criteria.**

- With `de-DE`, a numeric field shows and accepts `1.234,56`; with `en-US`, `1,234.56`
- Dates follow the locale's order; the first day of the week follows the locale
- Pushrod's own buttons and dialogs appear translated for each shipped language
- An application can override any built-in string
- Changing the locale at run time updates visible text
- Without the `locale` feature, English formats are used and everything still builds

**Parallelism / Dependencies.** Parallelizable. Requires 2.6 (#32), 6.11 (#154), and 1.18 (#111).

**Technical Stack.** Rust, Pushrod, ICU4X (optional feature)

**Documentation.** Add `pushrod-docs/docs/guides/localization.md` ("Localization", in **Guides**)


### 1.34 (#469): Animation: move and resize widgets smoothly over time, with easing, and turn it off for reduced motion

**Status:** done (#469). `pushrod::animation` has `Easing` (`Linear`, `EaseIn`, `EaseOut`, `EaseInOut`), `AnimationId`, and `DEFAULT_DURATION` (180 ms). `Ui::animate`, `Engine::animate`, `WidgetCache::animate` and `EventCtx::animate` change an `Int` or `Float` property each frame through property introspection, invalidating only that widget; `cancel_animation` stops at the current value; a new animation of the same property replaces the running one; removed widgets end their animations. `Engine::set_reduced_motion` (and `Ui::set_reduced_motion`) finishes every animation at once. Events: `AnimationStarted` and `AnimationFinished { cancelled }`. The run loop sleeps again when no animation runs. The drawer (`shown_width`) and the expander (`height`) slide open and closed. The accordion, busy spinner (4.10) and toasts (extra widgets 6.11) don't exist yet; they use it when built. Docs: `pushrod-docs/docs/concepts/animation.md`; Showcase: a **Reduce motion** check box on the Expander and Drawer pages.

**Problem Statement.** Pushrod can deliver a tick each frame (1.5), but nothing builds on it: drawers, expanders, and accordions snap open, which is hard to follow, and each widget that wants motion has to write its own timing code.

**Solution / Scope.**

- **`ui.animate(id, property, to, duration, easing)`** changes a numeric, size, or position property over time through property introspection (6.2 (#61)), invalidating only the animated widget each frame; returns a handle to cancel. Easing: `Linear`, `EaseIn`, `EaseOut`, `EaseInOut`.
- **Within the design philosophy:** position and size only, so no fades: translucency isn't allowed. Short by default (150 to 200 ms).
- **Reduced motion:** `Engine::set_reduced_motion(true)` makes every animation finish at once (8.3 (#470) sets it from the system preference).
- **Built-in uses:** drawer, expander, and accordion opening and closing; busy spinner (4.10) frames; toasts sliding in (extra widgets 6.11).
- **Events:** `AnimationStarted`, `AnimationFinished { id, property, cancelled }`.

**Acceptance Criteria.**

- A drawer opens over about 180 ms with ease-out, repainting only the drawer and the area it reveals
- Cancelling stops at the current value
- With reduced motion on, the drawer opens at once and `AnimationFinished` still fires
- Animations stop cleanly when their widget is removed
- The engine sleeps again when no animation is running

**Parallelism / Dependencies.** Parallelizable. Requires 1.5 (#21) and 6.2 (#61).

**Technical Stack.** Rust, Pushrod

**Documentation.** Add `pushrod-docs/docs/concepts/animation.md` ("Animation", in **Concepts**)


### 1.35 (#473): Render a widget to an image

**Problem Statement.** Applications need a widget's picture for several things: exporting a chart, making thumbnails, showing the dragged item under the pointer (9.8), or attaching a screenshot to a bug report. Pushrod renders widgets this way internally for golden tests but offers no public API.

**Solution / Scope.**

- **`ui.render_to_image(id, scale) -> Result<Image>`**: the widget and its children, at a scale factor, as RGBA pixels, including state overlays.
- **`Image::save_png(path)`** and access to the raw pixels.
- **Works headless** (the headless backend), so applications can export without a window.
- **Drag images:** drag and drop (9.8 (#100)) can use it to show the dragged item.
- **Event:** `WidgetRendered { id }`.

**Acceptance Criteria.**

- A form renders to a PNG identical to what is on screen (compared with the golden-image harness)
- Scale 2 doubles the resolution
- Rendering a hidden or off-screen widget works
- Works with the headless backend

**Parallelism / Dependencies.** Parallelizable. Requires 10.2 (#106) and 7.2 (#70).

**Technical Stack.** Rust, Pushrod, `png`

**Documentation.** Add `pushrod-docs/docs/guides/rendering-to-images.md` ("Rendering widgets to images", in **Guides**)

**Status:** done (#473). `Engine::render_to_image(backend, id, scale)` (and `WidgetCache::render_to_image`) returns a `pushrod::image::Image` (RGBA pixels, `pixels()`, `pixel(x, y)`, `save_png(path)`, `encode_png()`) of a widget and its visible descendants, state overlays included, and queues `EngineEvent::WidgetRendered { id }`. A new `Backend::render_to_image` hook draws offscreen: `pushrod-sdl2` uses a render-target texture with its own painter, and the headless backend uses the `RasterPainter` software rasterizer (fills, outlines, lines and dithers; no text or images). The dragged-item image for drag and drop (9.8) can call it. Docs: `pushrod-docs/docs/guides/rendering-to-images.md`; example: `cargo run --example render_to_image`.


### 1.36 (#484): Multiple windows: settle the application and window API before 1.0

**Problem Statement.** Multiple windows (1.16 (#82)) give each OS window its own engine, which changes how an application starts and how the run loop owns windows. If 1.0 freezes today's single-window entry point, adding multiple windows in a 1.x would break it.

**Solution / Scope.** Design the multi-window API before 1.0, with today's single-window start-up as its one-window case; shipping multiple windows stays in 1.x (#82). Decide how an application owns windows and how the run loop dispatches events by window; how callbacks reach state shared across windows and learn their window; per-window close requests, with the application quitting when the last window closes (aligns with 1.11 (#26)); modal dialogs owned by a parent window. Types that will gain window-related fields or variants become `#[non_exhaustive]` now.

**Acceptance Criteria.**

- A written design in `docs/specs/`, with the single-window case shown as a subset
- Any public type or signature that would have to change for multiple windows is changed (or made `#[non_exhaustive]`) before 1.0
- Examples, the Showcase and Chassis build unchanged, or with changes listed in the changelog
- #82 is updated to implement against this design in 1.x without breaking changes

**Parallelism / Dependencies.** Parallelizable. Requires 1.11 (#26). Enables 1.16 (#82) and 7.18 (#485).

**Technical Stack.** Rust, `src/engine.rs`, `pushrod-sdl2`

**Documentation.** A `docs/specs/` page for the application and window model; update the application guide in `pushrod-docs/` if start-up code changes.

**Status:** done (#484). The design is [`docs/specs/windows.md`](specs/windows.md): one `Engine` per window, one shared state, per-window close requests, `Ui::shutdown` closes a window and `Ui::quit` ends the application, and an `Application` with `WindowId` arrives in 1.x. `CloseDecision` is now `#[non_exhaustive]`; nothing else had to change, and start-up code is unchanged. Conformance: `tests/conformance/windows.rs`.

## Epic 2: Core dialog widgets (#12)

The widgets every dialog needs: labels, buttons, check boxes, radio groups, text fields, images, alerts, menus, tooltips, toolbars, and more.

**Problem.** Pushrod has four widgets (base, box, text, button). Real dialogs need the rest of the everyday vocabulary that every desktop system, from GEM and the classic Mac to Qt and GTK, converged on.

**Scope.** Implement the everyday dialog widgets, each composed from `paint` helpers and drawn in Pushrod's current flat style. Ideas come from GEM, classic Mac OS, AmigaOS, Motif, NeXTSTEP, Qt, GTK, Windows, and Haiku; names are Pushrod's own.

**Dependencies.** Needs behavior flags (1.1 (#19)) and callbacks (1.6 (#22)); text entry needs focus (1.4 (#20)). Simple widgets (2.1 (#27), 2.7 (#33), 2.10 (#36), 2.14 (#83)) can start right after #10.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 2.8 (#34) | Icon widget (picture with caption) | Picture with a caption, selectable and double-clickable, like desktop icons. | `chassis`, `enhancement`, `parallelizable`, `size/S`, `widget` | Y | N | S | `pushrod-widgets/src/icon_widget.rs (new)` |
| 2.11 (#37) | Menu bar and drop-down menus (drawn by Pushrod) | Menu bar with drop-down menus, separators, check marks, submenus, shortcuts, and mnemonics. | `chassis`, `enhancement`, `parallelizable`, `size/L`, `widget` | Y | N | L | `pushrod-widgets/src/menu.rs (new)`, `src/cache.rs`, `src/engine.rs` |
| 2.12 (#38) | File chooser dialog (drawn by Pushrod) | Choose a file or directory with a consistent look on every platform. | `chassis`, `enhancement`, `forms`, `parallelizable`, `size/L`, `widget` | Y | N | L | `pushrod-widgets/src/file_chooser.rs (new)` |
| 2.13 (#77) | Tooltips | Short help text shown after the pointer rests on a widget. | `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `src/cache.rs`, `pushrod-widgets/src/tooltip.rs (new)` |
| 2.15 (#84) | Toolbar | A row of icon/text buttons bound to actions. | `chassis`, `enhancement`, `parallelizable`, `size/M`, `widget` | Y | N | M | `pushrod-widgets/src/toolbar.rs (new)` |
| 2.16 (#85) | Status bar | A strip at the bottom of the window for messages and status fields. | `chassis`, `enhancement`, `parallelizable`, `size/S`, `widget` | Y | N | S | `pushrod-widgets/src/status_bar.rs (new)` |
| 2.17 (#86) | Switch (on/off slide toggle) | A sliding on/off switch for settings that take effect immediately. | `enhancement`, `parallelizable`, `size/S`, `widget` | Y | N | S | `pushrod-widgets/src/switch.rs (new)` |
| 2.18 (#87) | Multi-line text area | Multi-line plain-text editing with scrolling, selection, clipboard, and undo. | `enhancement`, `size/L`, `widget` | N | N | L | `pushrod-widgets/src/text_area.rs (new)` |
| 2.19 (#88) | Context menus | Right-click (or long-press) pop-up menus for a widget. | `chassis`, `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/menu.rs`, `src/cache.rs` |
| 2.20 (#89) | Message bar (non-modal inline notice) | A dismissible banner for warnings and information that doesn't block the window. | `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/message_bar.rs (new)` |
| 2.21 (#125) | Image button | A button that shows an image, or an image with a text label, with the full button behavior. | `enhancement`, `parallelizable`, `size/S`, `widget` | Y | N | S | `pushrod-widgets/src/image_button.rs (new)` |
| 2.22 (#126) | Link label | Clickable text that looks like a link and opens a URL or runs a callback. | `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/link_label.rs (new)` |
| 2.23 (#291) | Selectable label text | Text in labels can be selected with the mouse or keyboard and copied. | `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/text.rs` |
| 2.24 (#292) | Count badge on buttons, tabs, and rows | A small count or dot drawn on a corner of a button, tab, or list row. | `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `src/paint.rs`, `pushrod-widgets/src/image_button.rs`, `pushrod-widgets/src/tab_view.rs`, `pushrod-widgets/src/list_view.rs` |
| 2.25 (#441) | Caps Lock indicator in password fields | A masked field shows when Caps Lock is on. | `enhancement`, `input`, `size/S`, `usability`, `widget` | Y | N | S | `src/input.rs`, `src/event.rs`, `pushrod-widgets/src/text_field.rs` |
| 2.26 (#443) | Text field context menu: Cut, Copy, Paste, Delete, Select All | Cut, Copy, Paste, Delete, and Select All on right-click, with Cut and Copy disabled while masked. | `enhancement`, `input`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/text_field.rs`, `pushrod-widgets/src/menu.rs` |
| 2.27 (#488) | File chooser: optional native chooser on Windows and macOS, Pushrod's everywhere else | Opt-in system Open and Save dialogs on Windows and macOS; the Pushrod chooser stays the default, and Linux and other systems always use it. | `chassis`, `enhancement`, `macos`, `parallelizable`, `platform`, `size/M`, `widget` | Y | N | M | `pushrod-widgets/src/file_chooser.rs`, `pushrod-sdl2/src/native_dialogs/` (new), `pushrod-docs` |

### 2.1 (#27): Boxed label widget

**Status:** done (#27). `pushrod_widgets::boxed_label::BoxedLabel`: `new(text)` with `at`, `size`, `font`, `font_color`, `border_color`, `border_width`; display only (empty event mask); the gallery shows it.

Text with background and border. **Widget roadmap:** [`docs/widgets/boxed-label.md`](widgets/boxed-label.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires PR #10.

### 2.2 (#28): Glyph button (small single-character button)

**Status:** done (#28). `pushrod_widgets::glyph_button::GlyphButton`: `new(glyph)` with `at`, `size`, `font`, `font_color`, `activate_on_press`; with `Behavior::ACTIVATE_ON_PRESS` it fires on press and repeats after 400 ms, then every 100 ms, driven by `Event::Tick`; the gallery shows it.

A small box with an arrow or symbol, used for scroll arrows, close boxes, and spin buttons. **Widget roadmap:** [`docs/widgets/glyph-button.md`](widgets/glyph-button.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.1 (#19), 1.5 (#21).

### 2.3 (#29): Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog

**Status:** done (#29). `Button` builders `default_action`, `cancel_action`, `toggle`, `activate_on_press`, `dismisses_dialog`; the core delivers `Activated` to the widget Return/Escape picks; `EngineEvent::DialogDismissRequested` is emitted for dismissing buttons, and closes the enclosing modal dialog (6.7 (#66)); pressed colors come from `paint::pressed_colors`; the gallery shows it.

A push button that runs an action when clicked; it can also be a dialog's default or cancel button, a toggle, or a button that closes a dialog. **Widget roadmap:** [`docs/widgets/button.md`](widgets/button.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.1 (#19), 1.6 (#22).

### 2.4 (#30): Check box with indeterminate state

**Status:** done (#30), including the mnemonic toggle (#76). `pushrod_widgets::check_box::CheckBox`: `new(label)` with `at`, `size`, `font`, `font_color`, `checked`, `indeterminate`; click on the box or label, or Space when focused, toggles and emits `Toggled`; an indeterminate box becomes checked; the dash is drawn by the widget (the core's `INDETERMINATE` overlay spans the whole widget); the gallery shows it.

Box with a check mark and label; toggles checked; optional mixed state. **Widget roadmap:** [`docs/widgets/check-box.md`](widgets/check-box.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.1 (#19), 1.6 (#22).

### 2.5 (#31): Radio buttons and radio groups

**Status:** done (#31). `pushrod_widgets::radio_button::{RadioButton, RadioGroup}`: `RadioButton::new(label)` has the core's `EXCLUSIVE` behavior; the core clears the checked siblings when one emits `Toggled { checked: true }` (and emits `Toggled { checked: false }` for each), so it works for any `EXCLUSIVE` widget; `RadioGroup::new(labels)` with `at`, `item_size`, `gap`, `selected`, `none_selected` and `add_to(cache, parent)`; `ui.checked_in_group(parent)`; arrow keys move the focus within the group and check the member that receives it; the gallery shows it.

One-of-many selection among sibling widgets. **Widget roadmap:** [`docs/widgets/radio-button.md`](widgets/radio-button.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.1 (#19), 1.6 (#22).

### 2.6 (#32): Text field: single-line entry with input masks, validation, and numeric mode

**Status:** done (#32). `pushrod_widgets::text_field::TextField`: caret (blinks on `Event::Tick`), selection (Shift+arrows, mouse drag, double and triple click), word movement, clipboard through `EventCtx::clipboard_text` / `set_clipboard_text` (the engine syncs it with the backend), `max_length`, `placeholder`, `password`, `with_label`, `with_mask`, and `with_validator` (`text_field::validate`: `Validator`, `Validity`, `Mask`, `IntegerValidator`, `NumberValidator`); `IntegerField::range` / `NumberField::range` presets; accessories `Clear`, `Search`, `RevealPassword`, `Custom(char)` via `with_leading` / `with_trailing`, and `TextField::search()`. It emits `TextChanged`, `EditingFinished` (Return, focus loss) and the new core event `AccessoryClicked { id, which: AccessorySide }`; the gallery shows it.

Single-line text entry with caret, selection, clipboard, input mask, validator, and numeric mode. **Widget roadmap:** [`docs/widgets/text-field.md`](widgets/text-field.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.4 (#20), 1.5 (#21), 1.6 (#22). Pairs with 1.19 (#112) (input-method composition arrives in v0.2; plain typing works in v0.1).

### 2.7 (#33): Image widget

**Status:** done (#33). `pushrod_widgets::image_widget::ImageWidget`: `new(path)` with `at`, `size`, `fit(FitMode)`, `clickable`, `missing_color`; `FitMode::{Center, Stretch, Fit, Tile}`; the backend caches one texture per path (`Painter::image_size` / `image_part`); the gallery shows it.

Display a PNG/BMP image centered, stretched, scaled to fit, or tiled. **Widget roadmap:** [`docs/widgets/image.md`](widgets/image.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires PR #10.

### 2.8 (#34): Icon widget (picture with caption)

Picture with a caption, selectable and double-clickable, like desktop icons. **Widget roadmap:** [`docs/widgets/icon.md`](widgets/icon.md) (look, behavior, events, acceptance criteria).

**Status:** done (#34). `pushrod_widgets::icon_widget::IconWidget`: `IconWidget::new(path, caption).at(x, y).size(w, h).selected(bool)`; a click selects it (caption inverted) and emits `Clicked`; a double-click or Return emits `Activated`; `set_selected`, `is_selected`, `set_path`, `set_caption`. The picture keeps its size and scales down only to fit. Tests in `pushrod-widgets/tests/icon_widget.rs`; an example and a showcase page. Docs: `pushrod-docs/docs/widgets/icon-widget.md`.

**Dependencies.** Requires 1.6 (#22), 2.7 (#33).

### 2.9 (#35): Alert dialog

**Status:** done (#35). `pushrod_widgets::alert`: `ui.alert(AlertKind, title, message, buttons, default, |state, ui, choice| ..)` (the `AlertExt` trait on `Ui`) builds an `Alert` composite, centers it, and opens it with `ui.open_modal`; Return chooses the default button, Escape the last given button, and the alert is removed before the completion closure gets the index. Parts: `AlertParts { icon, title, message, buttons }`; `AlertHandle::add_button` (placed at the lower left), `remove_button`, `set_default_button`. Docs: `pushrod-docs/docs/widgets/alert.md`; example: `pushrod-sdl2/examples/alert.rs` (with a quit confirmation).

One-call modal alert with icon, message, and up to three buttons. **Widget roadmap:** [`docs/widgets/alert.md`](widgets/alert.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 2.3 (#29), 6.7 (#66), 5.2 (#57).

### 2.10 (#36): Custom paint widget (closure-drawn)

**Status:** done (#36). `pushrod_widgets::custom_paint::CustomPaint`: `new(origin, size, |painter, size, data| ..)` or `with_data`, plus an optional `on_event` closure; the gallery draws a bar chart with it.

One-off custom drawing without writing a widget struct. **Widget roadmap:** [`docs/widgets/custom-paint.md`](widgets/custom-paint.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires PR #10.

### 2.11 (#37): Menu bar and drop-down menus (drawn by Pushrod)

Menu bar with drop-down menus, separators, check marks, submenus, shortcuts, and mnemonics. **Widget roadmap:** [`docs/widgets/menu-bar-and-menus.md`](widgets/menu-bar-and-menus.md) (look, behavior, events, acceptance criteria).

**Status:** done (#37). `pushrod_widgets::menu::{MenuBar, Menu, MenuItem, MenuItemKind}`: composites whose titles (`"title:N"`), menus (`"menu:N"`), items (`"item:N"`), and submenus (`"submenu:N"`) are parts with their own text, font, and color. `MenuBar::new().menu(Menu::new("_File").item(MenuItem::new("_Save").shortcut_text("Ctrl+S")).separator())`; items are ordinary, `checkable`, `radio` (grouped by run), `submenu`, disabled, or `MenuItem::from_action(&action)` (bound with `bind_widget`). `MenuBar::menus`/`titles`/`open_menu`/`show_menu`/`add_menu`/`remove_menu`; `Menu::items`/`add_item`/`insert_item`/`remove_item`/`add_separator`. Menus open on a press, track the pointer, switch on hover, and choose on release; the arrow keys, Home, End, Return, Space, Escape, and mnemonics work from the keyboard. Choosing an item closes the menus and emits `Clicked` or `Toggled`, then `Triggered { id, action }`. Core: `Behavior::OVERLAY` widgets are now drawn (and hit-tested) after every other widget of their layer, and `WidgetCache::open_popup(popup, owner)`/`close_popup`/`close_popups`/`open_popups`/`top_popup`/`is_popup_open` (also on `Ui`) keep a stack of open pop-ups that receive the keys and close on a press outside them and their owners; emits `EngineEvent::MenuOpened { id, owner }` and `MenuClosed { id }`. Tests in `tests/popup.rs` and `pushrod-widgets/tests/menu.rs`; example `pushrod-widgets/examples/menu.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/menu-bar-and-menus.md`.

**Dependencies.** Requires 1.1 (#19), 1.12 (#76), 5.1 (#56), 5.2 (#57), 9.5 (#97).

### 2.12 (#38): File chooser dialog (drawn by Pushrod)

Choose a file or directory with a consistent look on every platform. **Widget roadmap:** [`docs/widgets/file-chooser.md`](widgets/file-chooser.md) (look, behavior, events, acceptance criteria).

**Status:** done (#38). `pushrod_widgets::file_chooser`: `ui.file_chooser(FileChooserMode::{Open, Save}, start, filter, |state, ui, Option<PathBuf>| ..)` (the `FileChooserExt` trait on `Ui`) builds a `FileChooser` composite, centers it, opens it with `ui.open_modal`, and removes it before the completion closure gets the path (`None` on Cancel or Escape). The default button, Return, or a double-click enters a folder or chooses a file; Open needs an existing file, Save only a name (overwriting is the application's decision). The filter is comma-separated `*`/`?` patterns. Parts: `FileChooserParts { folder, filter, list, name, buttons }` plus `title`, the labels, and `filter_choice:N`; `add_button` (lower left), `add_filter_choice` (a button beside the Filter field), `reload`. Folder mode is not included. Tests in `pushrod-widgets/tests/file_chooser.rs`; example `pushrod-sdl2/examples/file_chooser.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/file-chooser.md`.

**Dependencies.** Requires 2.6 (#32), 4.5 (#52), 6.7 (#66), 5.2 (#57).

### 2.13 (#77): Tooltips

**Status:** done (#77). `pushrod_widgets::tooltip::{Tooltip, TooltipExt}`: `engine.enable_tooltips()` once, then `set_tooltip` or an action's tooltip. The core times the pointer's rest (600 ms, `set_tooltip_delay`), places the box inside the window clear of the pointer, draws it above dialogs and menus, and hides it on movement, a press, a key, or a scroll. Emits `TooltipShown { id }` and `TooltipHidden { id }`. Tests in `pushrod-widgets/tests/tooltip.rs`; an example and a showcase page. Docs: `pushrod-docs/docs/widgets/tooltip.md`.

Short help text shown after the pointer rests on a widget. **Widget roadmap:** [`docs/widgets/tooltip.md`](widgets/tooltip.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.5 (#21), 5.1 (#56).

### 2.14 (#83): Separator line

**Status:** done (#83). `pushrod_widgets::separator::Separator`: `horizontal(width)` / `vertical(height)` with `at`, `line_color`, `etched`; display only (empty event mask); the gallery shows it.

Horizontal or vertical divider line. **Widget roadmap:** [`docs/widgets/separator.md`](widgets/separator.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires PR #10.

### 2.15 (#84): Toolbar

A row of icon/text buttons bound to actions. **Widget roadmap:** [`docs/widgets/toolbar.md`](widgets/toolbar.md) (look, behavior, events, acceptance criteria).

**Status:** done (#84). `pushrod_widgets::toolbar::{Toolbar, ToolButtonStyle, ToolbarParts}`: `Toolbar::new().size(w, h).action(&action)` (`.separator()` before an action draws a group line, as in the mockup); each tool button is an `ImageButton` part (`item:N`) made from an `Action` (icon, label, tooltip, enabled, checked) and kept in step by `Engine::bind_widget` (`Toolbar::bindings`); `Auto`, `IconOnly`, `TextOnly`, `IconAndText` styles; `items`, `Toolbar::add_action`, `insert_action`, `remove_item`; buttons that do not fit move into a `>>` pop-up menu. Emits `Clicked`/`Toggled` then `Triggered { id, action }`. Tests in `pushrod-widgets/tests/toolbar.rs`; an example and a showcase page. Docs: `pushrod-docs/docs/widgets/toolbar.md`.

**Dependencies.** Requires 9.5 (#97), 5.2 (#57), 2.21 (#125).

### 2.16 (#85): Status bar

A strip at the bottom of the window for messages and status fields. **Widget roadmap:** [`docs/widgets/status-bar.md`](widgets/status-bar.md) (look, behavior, events, acceptance criteria).

**Status:** done (#85). `pushrod_widgets::status_bar::{StatusBar, StatusBarParts}`: `StatusBar::new().at(x, y).size(w, h).message(text).field(text, width)`; parts are a `message` `Text` and `field:N` `Text`s; `StatusBar::show_message(cache, bar, text, timeout)` (timed messages clear themselves on animation ticks), `clear_message`; `set_hint` / `set_action_hint` with `follow_hover` (from `Engine::on_event`) show a hovered widget's or action's status text; `fields`, `add_field`, `remove_field`, `set_field_text`. Displays only, so it emits no events. Tests in `pushrod-widgets/tests/status_bar.rs`; an example and a showcase page. Docs: `pushrod-docs/docs/widgets/status-bar.md`.

**Dependencies.** Requires 1.5 (#21), 5.2 (#57).

### 2.17 (#86): Switch (on/off slide toggle)

A sliding on/off switch for settings that take effect immediately. **Widget roadmap:** [`docs/widgets/switch.md`](widgets/switch.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.1 (#19), 1.6 (#22).

### 2.18 (#87): Multi-line text area

**Status:** done (#87). `pushrod_widgets::text_area::{TextArea, TextPosition}`: the text is a list of lines, each wrapped into rows after spaces (`text_area::wrap`); a line is wrapped again only when it changes (or the width or font does), and only the rows in view are drawn, so 10,000 lines scroll smoothly. Caret and selection across lines, the key bindings' editing commands plus Return, Up/Down (keeping the column), Page Up/Down and the text's ends; clipboard and primary selection; undo through the engine's stack and the `text` property; input-method composition drawn at the caret; `read_only` mode and `append` for logs (the view follows the end while it shows). The area scrolls itself with a scroll bar drawn at its right edge. Emits `TextChanged`, `EditingFinished` (focus loss), and `ViewportChanged`. Tests in `pushrod-widgets/tests/text_area.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/text-area.md`.

Multi-line plain-text editing with scrolling, selection, clipboard, and undo. **Widget roadmap:** [`docs/widgets/text-area.md`](widgets/text-area.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 2.6 (#32), 5.3 (#58), 1.7 (#3).

### 2.19 (#88): Context menus

**Status:** done (#88). `pushrod_widgets::menu::{ContextMenus, open_context_menu}`: `Engine::set_context_menu(id, menu)` and `Engine::on_context_menu(id, |state, ui, at| -> Option<Menu>)` open a `Menu` at the pointer in the overlay layer. The core emits `ContextMenuRequested { id, position }` on a secondary click, on a long press on a touch screen (`TouchGesture::LongPress`, half a second), and on the new `Key::Menu` (or Shift+F10); `Engine::on_context_request` runs a callback for it, and a request over a widget with none goes to its nearest ancestor that has one. A context menu moves itself to stay inside the window. Tests in `pushrod-widgets/tests/context_menu.rs` and `src/cache/touch.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/context-menu.md`.

Right-click (or long-press) pop-up menus for a widget. **Widget roadmap:** [`docs/widgets/context-menu.md`](widgets/context-menu.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 2.11 (#37), 9.4 (#96).

### 2.20 (#89): Message bar (non-modal inline notice)

A dismissible banner for warnings and information that doesn't block the window. **Widget roadmap:** [`docs/widgets/message-bar.md`](widgets/message-bar.md) (look, behavior, events, acceptance criteria).

**Status:** done (#89). `pushrod_widgets::message_bar::{MessageBar, MessageBarParts}`: `MessageBar::new(text).button(label)`; `MessageBar::show` and `hide` slide the height; the close box dismisses it.

**Dependencies.** Requires 1.5 (#21), 2.3 (#29), 5.2 (#57).

### 2.21 (#125): Image button

A button that shows an image, or an image with a text label, with the full button behavior. **Widget roadmap:** [`docs/widgets/image-button.md`](widgets/image-button.md) (look, behavior, events, acceptance criteria).

**Status:** done (#125). `pushrod_widgets::image_button::{ImageButton, ImagePosition, ImageButtonParts}`: `ImageButton::new(image, label).position(ImagePosition::Above)`; `Only`, `Left`, `Right`, `Above`, `Below`; `pressed_image`/`hovered_image`/`disabled_image` per-state pictures, else pressed inverts (picture included, through the new `Painter::image_inverted`) and disabled dithers; `default_action`, `cancel_action`, `toggle`, `activate_on_press`, `dismisses_dialog`, and `_` mnemonics as for `Button`. A composite with hidden `image` (`ImageWidget`) and `label` (`Text`) parts. Registered as `pushrod.image_button`. Tests in `pushrod-widgets/tests/image_button.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/image-button.md`.

**Dependencies.** Requires 2.3 (#29), 2.7 (#33), 5.2 (#57).

### 2.22 (#126): Link label

Clickable text that looks like a link and opens a URL or runs a callback. **Widget roadmap:** [`docs/widgets/link-label.md`](widgets/link-label.md) (look, behavior, events, acceptance criteria).

**Status:** done (#126). `pushrod_widgets::link_label::LinkLabel`: `LinkLabel::new(text)` or `LinkLabel::with_target(text, url)`; underlined text in the link color (visited color once activated, `track_visited(false)` to opt out), the `PointerShape::Link` hand on hover, a dotted focus outline, and activation by click, Return, or Space, which emits `Activated`. A URL target is opened with the backend's `open_url` after the `on_activate` callbacks have run, through the new `EventCtx::request_open_url`; a callback stops it with the new `Ui::cancel_open_url`. Registered as `pushrod.link_label`. Tests in `pushrod-widgets/tests/link_label.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/link-label.md`.

**Dependencies.** Requires 1.4 (#20), 1.6 (#22).

### 2.23 (#291): Selectable label text

**Problem Statement.** Users need to copy what an application tells them: an error message, a version number, a path, an ID. Text they can read but can't copy forces retyping.

**Solution / Scope.** `Text::selectable(true)`: drag selects, double-click selects a word, triple-click a line, Ctrl+A all; Ctrl+C copies through the clipboard; the pointer becomes an I-beam (9.9 (#101)). The selection is inverted like a text field's. Not focusable by Tab unless `focusable(true)`; no caret, no editing. Works with wrapped text (1.27 (#290)). The boxed label and link label inherit it.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**A selectable label: idle, dragging a selection, and copied**

![2.23 step set 1: A selectable label: idle, dragging a selection, and copied](mockups/2.23-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id }` | Selected text changed | `on_selection_change(id, ..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- Mouse and keyboard selection, copy to the clipboard
- Works across wrapped lines
- No caret or editing; off by default

**Status:** done (#291). `Text::selectable(true)` selects by drag, double-click, triple-click, and Ctrl+A, copies with Ctrl+C, and emits `SelectionChanged`; `focusable(true)` adds it to the Tab order. The boxed label and link label do not yet inherit it.

**Parallelism / Dependencies.** Parallelizable. Requires 1.27 (#290), 2.6 (#32), 9.9 (#101).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/widgets/text.md` ("Text", Widgets, update). Guides: none beyond the pages listed; link it from related guides where useful. Rustdoc: `Text::selectable`. Examples: Copyable error text in the showcase. Screenshots: Text page screenshot.

### 2.24 (#292): Count badge on buttons, tabs, and rows

**Problem Statement.** Unread counts, pending changes, and "something new here" markers are shown on the control that leads to them. Each widget otherwise invents its own.

**Solution / Scope.** A shared `Badge` (`Count(n)`, `Dot`, or `Text`) that image buttons, toolbar buttons, tabs, and list rows can carry: a small filled box (flat, square corners) with inverted text at the top-right corner, or right-aligned in a row. Counts above `max` show as "99+"; zero hides the badge. One `paint::badge` helper draws it everywhere.

*Ideas from:* Info badges in WinUI, badges in Material and Ant Design, and GTK and macOS sidebar counts. Names are Pushrod's own.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Badges: a count on a toolbar button, a dot on a tab, and counts on list rows**

![2.24 step set 1: Badges: a count on a toolbar button, a dot on a tab, and counts on list rows](mockups/2.24-1.png)

**Acceptance Criteria.**

- Count, dot, and text badges on image buttons, tabs, and list rows
- Zero hides it; large counts are capped
- Same look everywhere through one paint helper

**Parallelism / Dependencies.** Parallelizable. Requires 2.21 (#125), 4.4 (#51), 4.5 (#52).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/badges.md` ("Badges", Concepts, new). Guides: none beyond the pages listed; link it from related guides where useful. Rustdoc: `Badge`. Examples: Badges in the showcase. Screenshots: Badge screenshot.

### 2.25 (#441): Caps Lock indicator in password fields

**Problem Statement.** A masked field gives no sign that Caps Lock is on, so a user can type a wrong password over and over without seeing why. macOS and Windows password fields both warn about Caps Lock. Pushrod can't tell either: `Modifiers` (`src/input.rs`) has Shift, Ctrl, Alt, and GUI, but no lock state.

**Solution / Scope.**

**1. Know the lock state.**
- Add `Modifiers::CAPS_LOCK`, set from SDL's `KMOD_CAPS` on key events.
- Add `EventCtx::caps_lock()`, which returns the current state from the backend, so a field that gains focus knows the state before any key is pressed.

**2. The indicator.** While a masked field has focus and Caps Lock is on, draw a 14 x 16 px indicator inside the edit box's trailing edge, before any accessories:
- an up-pointing triangle over a short bar, in the dark gray of the other accessory glyphs;
- text never runs under it, the same rule as for accessories.

It is hidden when focus leaves.

**3. Tooltip and accessibility.**
- Hovering over the indicator shows a "Caps Lock is on" tooltip, once tooltips (#77) exist.
- The field's accessibility description gains "Caps Lock is on" while the indicator shows.

**4. Setting.** `TextField::caps_lock_warning(bool)`, default `true` for password fields and `false` otherwise. Any field may turn it on. List it in `properties()`.

**Acceptance Criteria.**

- With Caps Lock on, a focused password field shows the indicator, and toggling Caps Lock while focused shows and hides it immediately.
- Focusing a password field while Caps Lock is already on shows the indicator before any key is pressed.
- The indicator never overlaps text or the reveal accessory.
- `caps_lock_warning(false)` hides it.
- The tooltip appears on hover when #77 is present.
- Goldens: `text-field-password-caps-lock`.

**Parallelism / Dependencies.** Parallelizable. After the text field look fix (#426), which changes the edit box geometry. The tooltip part waits for #77.

**Technical Stack.** Rust, `src/input.rs`, `src/event.rs`, `pushrod-sdl2/src/input.rs`, `pushrod-widgets/src/text_field.rs` and `text_field/glyphs.rs`.

**Documentation.** Update `pushrod-docs/docs/widgets/text-field.md` (and `pushrod-docs/docs/guides/text-input-and-ime.md` where it applies) for the behavior that changed, including every new setting and its default.


### 2.26 (#443): Text field context menu: Cut, Copy, Paste, Delete, Select All

**Problem Statement.** Every platform's text fields have a context menu with the clipboard commands: Windows, macOS, GTK, and Qt (whose line edit builds one with `createStandardContextMenu`). A Pushrod text field has none, so a right-click does nothing, and users who work with the mouse have no way to copy or paste.

**Solution / Scope.** Once context menus (#88) exist, give `TextField` a standard menu: **Cut**, **Copy**, **Paste**, **Delete**, a separator, then **Select All**.

**Opening:**
- It opens the way #88 opens context menus: secondary click, long-press, the Menu key, and Shift+F10.
- A right-click outside the selection first moves the caret to the click, as on the other platforms.

**When each item is enabled:**
- **Cut, Copy, Delete:** need a selection. Cut and Copy are also disabled while the field is masked, unless `masked_copy(true)` (#436).
- **Paste:** enabled when `Backend::has_clipboard_text()` says there is text. That call checks without reading the contents (#438), so opening the menu never triggers a pasteboard privacy prompt.
- **Read-only and disabled fields:** Cut, Paste, and Delete are disabled.

**What the items do:**
- The shortcut column comes from the active key bindings (#440).
- Each item runs the same `EditCommand` as its key, so Paste inserts with the single-edit path.

**Settings and extension:**
- `TextField::context_menu(bool)`, default `true`, listed in `properties()`.
- Applications can add items through #88's `on_context_menu`.

**Acceptance Criteria.**

- Right-clicking a selection in a normal field opens the menu at the pointer; Copy puts the selection on the system clipboard.
- In a masked field, Cut and Copy are disabled; Paste and Select All work.
- Paste is disabled when the clipboard holds no text, and opening the menu reads no clipboard contents (checked with the headless backend's read counter).
- Shortcuts show Cmd on macOS and Ctrl elsewhere.
- `context_menu(false)` opens nothing.
- Goldens for both menus in the mockup.

**Parallelism / Dependencies.** Parallelizable. After context menus (#88), "Paste is one edit" (#437) and "Clipboard: read it when the user pastes" (#438), and key bindings (#440).

**Technical Stack.** Rust, `pushrod-widgets/src/text_field.rs`, `pushrod-widgets/src/menu.rs`.

**Documentation.** Update `pushrod-docs/docs/widgets/text-field.md` (and `pushrod-docs/docs/guides/text-input-and-ime.md` where it applies) for the behavior that changed, including every new setting and its default.

**Status:** done (#443). `TextField` is a composite whose `menu` part is a `Menu` (Cut, Copy, Paste, Delete, separator, Select All); `TextField::context_menu(bool)` and the `context_menu` property turn it off. The field receives `ContextMenuRequested` (the engine offers it unless the application answers it with `set_context_menu` or `on_context_menu`), and `EventCtx::request_clipboard_check` makes the engine call `Backend::has_clipboard_text` (never a read). Tests in `pushrod-widgets/tests/text_field_context_menu.rs`. Docs: `pushrod-docs/docs/widgets/text-field.md`.

### 2.27 (#488): File chooser: optional native chooser on Windows and macOS, Pushrod's everywhere else

**Problem Statement.** Pushrod's own file chooser (2.12 (#38)) keeps Open and Save the same everywhere. On Windows and macOS, though, users expect the system panels, with iCloud, OneDrive and network locations.

Decided 2026-12-09:
- The Pushrod chooser stays the default everywhere.
- An application may opt into the native chooser on systems that have one (Windows and macOS).
- Every other system (Linux, the BSDs) always uses Pushrod's chooser.

Milestone: Chassis v2.

**Solution / Scope.**

- `FileChooserStyle::{Pushrod, NativeWhereAvailable}` per application, default `Pushrod`. `FileChooser::open` and `save` keep their signatures and completion closures.
- Native backends live behind the backend crate:
  - `IFileOpenDialog` and `IFileSaveDialog` on Windows;
  - `NSOpenPanel` and `NSSavePanel` on macOS;
  - both modal to the parent window, with filters, folder and name mapped.
- On Linux and other systems, `NativeWhereAvailable` uses the Pushrod chooser (no portal, no GTK or Qt dialog). If a native dialog fails to open, Pushrod's is used and a warning is logged.
- Parts, extra buttons and restyling apply only to the Pushrod chooser. Engine events fire for both.
- `DESIGN_PHILOSOPHY.md` records this as the one opt-in exception to "no OS-native dialogs".

**Acceptance Criteria.**

- The default style shows the Pushrod chooser on every platform, unchanged.
- `NativeWhereAvailable` shows the system dialogs on Windows and macOS, with the same filters and results.
- `NativeWhereAvailable` shows the Pushrod chooser on Linux.
- Headless and golden tests force the Pushrod style.

**Parallelism / Dependencies.** Parallelizable. Requires 2.12 (#38) and 10.6 (#134). Enables Chassis 6.7 (#489).

**Technical Stack.** Rust, `windows` (COM dialogs), `objc2-app-kit`.

**Documentation.** Update `pushrod-docs/docs/widgets/file-chooser.md` (section "Native chooser on Windows and macOS") and the design philosophy page. Screenshots: `file-chooser-native-windows.png`, `file-chooser-native-macos.png`.

**Status:** done (#488), except the two screenshots, which a person has to take. `pushrod::file_dialog` holds `FileChooserStyle` and `FileDialog`; `Engine::set_file_chooser_style` (and `Ui`'s) sets the style for the whole application. The entry point is the existing `ui.file_chooser(..)`, unchanged: it calls `Ui::open_file_dialog`, which queues the dialog, and the run loop shows it with `Backend::show_file_dialog` where `Backend::has_native_file_dialog` is `true`. The dialogs are in `pushrod-sdl2/src/native_dialogs/`; `pushrod-sdl3` has none and uses Pushrod's chooser. New engine events: `FileChooserOpened` and `FileChooserClosed`. Tests in `pushrod-widgets/tests/native_file_chooser.rs` and `pushrod-showcase/tests/file_chooser.rs`, with a scripted system dialog. Docs: `pushrod-docs/docs/widgets/file-chooser.md`.

## Epic 3: Value and choice controls (#13)

Scroll bar, slider, group box, choice button, split view, and expander.

**Problem.** Picking a value from a range, scrolling, and choosing one of several options are needed everywhere. Older systems made applications build these by hand; later toolkits provide a small set of consistent controls.

**Scope.** Implement a small set of value and choice controls, using composite widgets (5.2 (#57)) where a control has parts. Value controls emit `ValueChanged` and are wired with `on_value_change`. Several more specialized controls were considered and parked.

**Dependencies.** Needs composite widgets (5.2 (#57)) for the scroll bar, and callbacks (1.6 (#22)). The slider (3.2 (#40)) and group box (3.3 (#41)) can start early.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 3.6 (#44) | Choice button: pop-up list and click-to-cycle modes | Pick one of several options compactly, as a pop-up list or a click-to-cycle button. | `chassis`, `enhancement`, `parallelizable`, `size/M`, `usability`, `widget` | Y | N | M | `pushrod-widgets/src/choice_button.rs (new)` |
| 3.9 (#47) | Split view (panes with draggable dividers) | Two or more panes side by side or stacked, separated by dividers the user drags to resize them. | `chassis`, `enhancement`, `layout`, `parallelizable`, `size/M`, `usability`, `widget` | Y | N | M | `pushrod-widgets/src/split_view.rs (new)` |
| 3.10 (#90) | Expander (collapsible section) | A titled section that shows or hides its contents when clicked. | `chassis`, `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/expander.rs (new)` |

### 3.1 (#39): Scroll bar

**Status:** done (#39). `pushrod_widgets::scroll_bar::ScrollBar`: a `Composite` built from `"track"` and `"thumb"` (`Frame`s) and `"up"` and `"down"` (`GlyphButton`s, activate-on-press with auto-repeat), returned by `TypedParts` as `ScrollBarParts { up, down, track, thumb }`; `ScrollBar::vertical()` / `horizontal()` with `at`, `size`, `value`, `page_size`, `step`, and `set_proportion(visible, total)`; arrows step, track presses page, the thumb drags, and every change emits `ValueChanged`; `Widget::request_arrange_parts()` (new in the core) lets a composite move its own parts before the next frame; `GlyphButton` gains `set_font` and `set_font_color`; the gallery shows it.

Vertical/horizontal scroll bar with arrows and a proportional thumb. **Widget roadmap:** [`docs/widgets/scroll-bar.md`](widgets/scroll-bar.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.5 (#21), 1.6 (#22), 2.2 (#28), 5.2 (#57).

### 3.2 (#40): Slider

**Status:** done (#40). `pushrod_widgets::slider::Slider`: `Slider::new(min, max)` with `at`, `size`, `vertical`, `value`, `step`, `ticks`, `show_value`; drag or click sets the value (clamped, snapped to `step`), arrow, page, Home and End keys adjust it; it emits `ValueChanged` whenever the value changes and `EditingFinished` on mouse release; `EventCtx::origin()` (new in the core) gives widgets their window position to convert pointer coordinates; the gallery shows it.

Horizontal/vertical slider with range, optional ticks, and value label. **Widget roadmap:** [`docs/widgets/slider.md`](widgets/slider.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.6 (#22).

### 3.3 (#41): Group box (titled frame)

**Status:** done (#41). `pushrod_widgets::group_box::GroupBox`: `new(title)` with `at`, `size`, `font`, `font_color`, `border_color`, `border_width`; display only (empty event mask); children are added with `add_child_widget`; the gallery shows it.

A frame with a title in its top border, grouping related controls. **Widget roadmap:** [`docs/widgets/group-box.md`](widgets/group-box.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires PR #10.

### 3.6 (#44): Choice button: pop-up list and click-to-cycle modes

**Status:** done (#44). `pushrod_widgets::choice_button::{ChoiceButton, ChoiceMode, ChoiceButtonParts}`: a `Composite` whose `"list"` part is a `Menu` with one `MenuItem` row per option, so every option can be retrieved and restyled (`items()`, `add_item`, `insert_item`, `remove_item`, `set_item_text`). `ChoiceMode::Popup` opens the list with the selected row centered on the button (under the pointer), kept inside the window; press-drag-release or click-then-click chooses, the keyboard opens it with Space, Up, or Down. `ChoiceMode::Cycle` advances on each click and goes back on Shift-click (Space, the arrow keys too). Emits `SelectionChanged { id }`. Tests in `pushrod-widgets/tests/choice_button.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/choice-button.md`.

Pick one of several options compactly, as a pop-up list or a click-to-cycle button. **Widget roadmap:** [`docs/widgets/choice-button.md`](widgets/choice-button.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.6 (#22), 5.1 (#56), 5.2 (#57).

### 3.9 (#47): Split view (panes with draggable dividers)

Two or more panes side by side or stacked, separated by dividers the user drags to resize them. **Widget roadmap:** [`docs/widgets/split-view.md`](widgets/split-view.md) (look, behavior, events, acceptance criteria).

**Status:** done (#47). `pushrod_widgets::split_view::{SplitView, SplitDirection, SplitViewParts}` with `sizing::Pane`: `SplitView::new(SplitDirection::Horizontal | Vertical).at(x, y).size(w, h).pane(Pane::new(px).min(px).max(px).stretch(n).collapsible())`; panes are `Panel` parts (`pane:N`) the application adds widgets to, dividers are `SplitDivider` parts (`divider:N`). Dragging resizes the two neighbors within their limits; double-click collapses the smaller collapsible neighbor and restores it; resizing shares space by stretch factor (the last pane by default). `positions()`, `set_position(divider, px)`, `sizes()`, `is_collapsed`, `toggle_collapse`. Outline mode follows the engine-wide drawing mode (10.1, #105); `set_outline_mode(bool)` gives a split view outline mode of its own (a `DragOutline` part follows the pointer and the panes resize on release). Emits `ValueChanged { id }`. Tests in `pushrod-widgets/tests/split_view.rs`; example `pushrod-sdl2/examples/split_view.rs` (list and detail); a showcase page. Docs: `pushrod-docs/docs/widgets/split-view.md`.

**Dependencies.** Requires 5.2 (#57), 5.5 (#116), 9.4 (#96).

### 3.10 (#90): Expander (collapsible section)

**Status:** done (#90). `pushrod_widgets::expander::{Expander, HEADER_HEIGHT, CONTENT_PART}`: `Expander::new(title)` with `at`, `size` (the expanded height), `expanded`, `font`, and `font_color`; a `Composite` with one `"content"` `Panel` part for the controls. A click on the header, Space, or the title's mnemonic toggles it, resizes it (header only, or header plus content; a parent `Column` moves the siblings after it), hides or shows the content, and emits `Toggled { id, checked }` (`on_toggle`). `is_expanded`, `set_expanded`, `content`, `content_height`, `set_content_height`, and the `title` and `expanded` properties. Tests in `pushrod-widgets/tests/expander.rs`; example `pushrod-widgets/examples/expander.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/expander.md`.

A titled section that shows or hides its contents when clicked. **Widget roadmap:** [`docs/widgets/expander.md`](widgets/expander.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.1 (#19), 5.4 (#59).

## Epic 4: Lists, tables, progress, spin boxes, and tabs (#14)

Progress bar, spin box, tab view, list view, table view, and combo box.

**Problem.** Everyday applications show progress, enter numbers, page settings into tabs, and browse lists and tables.

**Scope.** Implement the controls ordinary applications use constantly. Lists and tables share a data-source model and only paint visible rows.

**Dependencies.** Mostly post-MVP. The progress bar (4.1 (#48)) is MVP. Lists and tables need the scroll view (5.3 (#58)).

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 4.2 (#49) | Spin box | Numeric field with up/down arrows, range, and step. | `enhancement`, `parallelizable`, `size/S`, `widget` | Y | N | S | `pushrod-widgets/src/spin_box.rs (new)` |
| 4.4 (#51) | Tab view | Tabs that switch between pages of controls. | `chassis`, `enhancement`, `layout`, `parallelizable`, `size/M`, `widget` | Y | N | M | `pushrod-widgets/src/tab_view.rs (new)` |
| 4.5 (#52) | List view | Scrolling list with single/multiple selection, backed by a data source. | `chassis`, `enhancement`, `size/L`, `widget` | N | N | L | `pushrod-widgets/src/list_view.rs (new)` |
| 4.6 (#53) | Combo box | Text field with a drop-down list of suggestions. | `enhancement`, `parallelizable`, `size/M`, `widget` | Y | N | M | `pushrod-widgets/src/combo_box.rs (new)` |
| 4.9 (#92) | Table view | Multi-column list with headers, column resizing, and sorting. | `chassis`, `enhancement`, `parallelizable`, `size/L`, `widget` | Y | N | L | `pushrod-widgets/src/table_view.rs (new)` |
| 4.10 (#128) | Busy spinner | A small animated indicator for work of unknown length, for use inline or on buttons. | `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/spinner.rs (new)` |
| 4.11 (#293) | Empty-state text for list, table, and other views | A message shown in the middle of a view when it has no rows. | `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/list_view.rs`, `pushrod-widgets/src/table_view.rs` |
| 4.12 (#294) | Arithmetic in number fields | Type a simple calculation into a number field and it is replaced by the result. | `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `pushrod-widgets/src/spin_box.rs`, `pushrod-widgets/src/text_field.rs`, `src/expr.rs (new)` |

### 4.1 (#48): Progress bar

**Status:** done (#48). `pushrod_widgets::progress_bar::ProgressBar`: `ProgressBar::new(max)` (determinate, `value`) and `ProgressBar::indeterminate()`; `set_value(Option<f64>)` / `set_indeterminate()`; the busy block sweeps over `SWEEP` (1.5 s) each way on `Event::Tick` (the first tick is requested with `engine.widgets().request_animation(id)`); the busy bar draws static stripes and stops ticking in outline drawing mode (the engine's, 10.1 (#105), or its own `set_outline_mode(true)`); it emits no events; the gallery shows it.

A bar showing how far along a task is; with no value it shows a busy animation (like HTML's progress element). **Widget roadmap:** [`docs/widgets/progress-bar.md`](widgets/progress-bar.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.5 (#21).

### 4.2 (#49): Spin box

**Status:** done (#49). `pushrod_widgets::spin_box::SpinBox`: `SpinBox::new(min, max)` with `step`, `decimals`, and `value`; a composite of a `TextField` (`field`) and two auto-repeating `GlyphButton`s (`up`, `down`), returned by `typed_parts()` as `SpinBoxParts`; arrows, Up/Down/Page keys, and the wheel adjust within the range, and typed text is clamped when editing finishes; it emits `ValueChanged`; the Showcase has a Spin Box page.

Numeric field with up/down arrows, range, and step. **Widget roadmap:** [`docs/widgets/spin-box.md`](widgets/spin-box.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 2.2 (#28), 2.6 (#32), 5.2 (#57).

### 4.4 (#51): Tab view

**Status:** done (#51). `pushrod_widgets::tab_view::{TabView, TabViewParts}`: `TabView::new()` with `at`, `size`, and `with_page(title)`; a `Composite` of toggle-`Button` tabs (`tab:0` ...) and `Panel` pages (`page:0` ...). Switching hides the other pages (their controls keep IDs and state); a click on a tab, Ctrl+Tab and Ctrl+Shift+Tab (wrapping), or `select_page` emits `SelectionChanged`, read with `selected_page()`. `tabs()`, `pages()`, `TabView::add_page(cache, id, title) -> (tab, page)`, `remove_page`, and `set_page_title`. The core's focus check no longer treats a composite's parts as hidden while its `sync_parts` runs, so a view can move the focus out of a page it hides. Tests in `pushrod-widgets/tests/tab_view.rs`; example `pushrod-widgets/examples/tab_view.rs`. Docs: `pushrod-docs/docs/widgets/tab-view.md`.

Tabs that switch between pages of controls. **Widget roadmap:** [`docs/widgets/tab-view.md`](widgets/tab-view.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.1 (#19), 5.2 (#57).

### 4.5 (#52): List view

**Status:** done (#52). `pushrod_widgets::list_view::{ListView, ListModel, ModelChange, VecModel, SelectionMode, RowStyle, ListViewParts}`: `ListView::new(model)` with `at`, `size`, `selection_mode`, `row_height`, `max_visible_rows`, `type_ahead_timeout`, and `row_style`; a `Composite` of a recycled pool of `ListRow` parts (`row:0` ...) and a `"scroll"` `ScrollBar`, so 10,000 rows cost one screenful of widgets. Models report `Inserted`, `Removed`, `Changed`, and `Reset` ranges that the view applies to its selection and scroll position; single, range, and multiple selection (Shift and Ctrl clicks), arrows, Page, Home, End, type-ahead, Return and double-click activate; emits `SelectionChanged`, `Activated`, and `ViewportChanged`. The core gained `InputEvent::ModifiersChanged` and `EventCtx::modifiers()` (the SDL backend reports the held keys before each press), since pointer events carried no modifiers. Tests in `pushrod-widgets/tests/list_view.rs`; example `pushrod-widgets/examples/list_view.rs`. Docs: `pushrod-docs/docs/widgets/list-view.md`.

Scrolling list with single/multiple selection, backed by a data source. **Widget roadmap:** [`docs/widgets/list-view.md`](widgets/list-view.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.6 (#22), 5.3 (#58), 5.2 (#57).

### 4.6 (#53): Combo box

**Status:** done (#53). `pushrod_widgets::combo_box::{ComboBox, ComboBoxParts}`: a `Composite` of a `"field"` (`TextField`), a `"button"` (`GlyphButton`), and a `"list"` (`ListView`) that opens as a pop-up. Typing lists the items that start with the text, the arrow lists them all, and choosing one fills the field; `add_item`, `remove_item`, `text`, `selected`, `show_list`. Emits `TextChanged { id }` and `SelectionChanged { id }`. The core gained `open_passive_popup`, a pop-up that leaves the keys with the focused widget. Tests in `pushrod-widgets/tests/combo_box.rs`; a showcase page. Docs: `pushrod-docs/docs/widgets/combo-box.md`.

Text field with a drop-down list of suggestions. **Widget roadmap:** [`docs/widgets/combo-box.md`](widgets/combo-box.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 2.6 (#32), 4.5 (#52), 5.1 (#56), 5.2 (#57).

### 4.9 (#92): Table view

**Status:** done (#92). `pushrod_widgets::table_view::{TableView, TableModel, VecTable, TableColumn, TableViewParts, HeaderCell, TableRow, SortChanged, ColumnResized}`: `TableView::new(model)` with `at`, `size`, `column`, `max_columns`, `selection_mode`, `row_height`, `header_height`, `max_visible_rows`, and `row_style`; a `Composite` of `HeaderCell` parts (`header:0` ...), a recycled pool of `TableRow` parts (`row:0` ...) that fetch only the columns in view, and a `"scroll"` `ScrollBar`. A click on a sortable header calls `TableModel::sort` (ascending, then alternating) and posts the custom event `SortChanged`; dragging a header's right edge resizes the column (never below its `min_width`) and posts `ColumnResized`; per-column alignment; selection, keys, wheel, and `SelectionChanged`, `Activated`, and `ViewportChanged` as in the list view. `columns()`, `add_column`, `remove_column`, and the header cells are parts. Tests in `pushrod-widgets/tests/table_view.rs`; example `pushrod-widgets/examples/table_view.rs`; a Table View page in the showcase. Docs: `pushrod-docs/docs/widgets/table-view.md`.

Multi-column list with headers, column resizing, and sorting. **Widget roadmap:** [`docs/widgets/table-view.md`](widgets/table-view.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 4.5 (#52), 5.2 (#57).

### 4.10 (#128): Busy spinner

A small animated indicator for work of unknown length, for use inline or on buttons. **Widget roadmap:** [`docs/widgets/spinner.md`](widgets/spinner.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 1.5 (#21).

### 4.11 (#293): Empty-state text for list, table, and other views

**Problem Statement.** An empty list looks broken: users can't tell whether it is loading, filtered to nothing, or truly empty.

**Solution / Scope.** List view and table view (and the views built on them) get `placeholder: Option<String>` and an optional placeholder widget: shown centered, in gray wrapped text (1.27 (#290)), whenever the data source has no rows; table headers stay visible. Typical text: "No files yet", "No matches". Views in other widget libraries use the same property name.

*Ideas from:* Empty states in Ant Design and Material, placeholder pages in GTK and libadwaita, and empty-list messages in AppKit and WinUI. Names are Pushrod's own.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**A list with rows, the same list empty with its message, and an empty table**

![4.11 step set 1: A list with rows, the same list empty with its message, and an empty table](mockups/4.11-1.png)

**Acceptance Criteria.**

- Placeholder shown only when there are no rows
- Table headers stay visible
- Custom placeholder widget supported

**Parallelism / Dependencies.** Parallelizable. Requires 4.5 (#52), 4.9 (#92), 1.27 (#290).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/widgets/list-view.md` ("List View", Widgets, update). Guides: none beyond the pages listed; link it from related guides where useful. Rustdoc: `placeholder`. Examples: Empty list in the showcase. Screenshots: Empty-state screenshot.

### 4.12 (#294): Arithmetic in number fields

**Problem Statement.** Sizes and positions are often derived: half of 730, 48 plus a 12-pixel margin. Reaching for a calculator breaks the flow.

**Solution / Scope.** Numeric text fields (2.6 (#32)) and the spin box (4.2 (#49)) get `accepts_expressions(true)`: on Return or focus loss, input such as `730/2`, `48+12`, or `(16+4)*3` is evaluated (+, -, *, /, parentheses, decimals) and replaced by the result, then range-checked as usual. Invalid input is marked like any invalid value. A small evaluator in the core, with no dependency.

*Ideas from:* Inline calculations in WinUI's number box, and in design and 3D tools' numeric fields. Names are Pushrod's own.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Typing 730/2 in a width field, then Return**

![4.12 step set 1: Typing 730/2 in a width field, then Return](mockups/4.12-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | The result is committed | `on_value_change(id, ..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- +, -, *, / and parentheses evaluated on commit
- Result clamped and validated like typed numbers
- Off by default; invalid expressions marked

**Parallelism / Dependencies.** Parallelizable. Requires 2.6 (#32), 4.2 (#49).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/widgets/spin-box.md` ("Spin Box", Widgets, update). Guides: none beyond the pages listed; link it from related guides where useful. Rustdoc: `accepts_expressions`. Examples: Expression field in the showcase. Screenshots: n/a.

## Epic 5: Composition, clipping, and layout managers (#15)

Clip children to parents, composite widgets with retrievable parts, a scrollable Container with its own content area, autoresizing, and simple, extensible layout managers.

**Problem.** Children draw outside their parents, interactive widgets can't be reused as parts, and nothing adapts when a window or parent is resized. Classic systems (GEM, AmigaOS) had no layout managers: forms were fixed-size, and putting a resizable form in a window was very difficult. Modern applications expect forms that resize, adapt to different fonts and translations, and size themselves to their content.

**Scope.** Clip children, add composites with retrievable parts, a scroll view, and autoresizing for absolutely positioned forms. Add a small `Layout` trait with simple built-in managers (row and column, form, then grid, stack, and flow) that applications can extend with their own. Absolute positioning stays available: a container without a layout behaves exactly as today.

**Dependencies.** Clipping (5.1 (#56)) and composites (5.2 (#57)) are MVP and block the complex controls.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 5.4 (#59) | Autoresizing (keep margins or stretch on resize) | Children keep margins or stretch when their parent is resized. | `enhancement`, `layout`, `parallelizable`, `size/S` | Y | N | S | `src/widget.rs`, `src/cache.rs` |
| 5.8 (#119) | Grid layout | Rows and columns of cells with spans, per-row/column stretch, and alignment. | `enhancement`, `layout`, `parallelizable`, `size/M` | Y | N | M | `layout/grid.rs (new)` |
| 5.9 (#120) | Stack layout (one child visible at a time) | Children occupy the same area; one is shown at a time (pages, wizards, tab contents). | `enhancement`, `layout`, `parallelizable`, `size/S` | Y | N | S | `layout/stack.rs (new)` |
| 5.10 (#121) | Flow layout (wrapping rows) | Children placed left to right, wrapping to the next row when the width runs out. | `enhancement`, `layout`, `parallelizable`, `size/S` | Y | N | S | `layout/flow.rs (new)` |
| 5.11 (#471) | Right-to-left layout: mirror rows, forms, scroll bars, menus, and dialog buttons | Mirror rows, forms, scroll bars, menus, and dialog buttons for right-to-left languages. | `enhancement`, `layout`, `parallelizable`, `size/M`, `text` | Y | N | M | `src/layout/`, `pushrod-widgets` |

### 5.1 (#56): Clip children to their parent's bounds

**Status:** done (#56). `WidgetCache::visible_rect(id)` is a widget's rectangle intersected with its ancestors'; `draw_loop` blits only the cropped source and destination rectangles (`Backend::draw_widget(id, source, dest)`) and `widget_at` hit-tests the visible rectangle; `Behavior::OVERLAY` opts menus, tooltips, and pop-ups out; `examples/clipping.rs` demonstrates it.

**Problem Statement.** A child partly outside its parent draws over neighbors and receives input outside the parent; containers need clipping.

**Solution / Scope.** Each widget's visible rectangle is its rectangle intersected with its ancestors'. Blits use cropped source/destination rectangles; hit testing uses the visible rectangle. Overlays (menus, tooltips, pop-ups) opt out.

**Acceptance Criteria.**

- [x] Partly outside children are cropped
- [x] Hit testing ignores cropped parts
- [x] Golden test

**Parallelism / Dependencies.** Not parallelizable. Requires PR #10.

**Technical Stack.** Rust, SDL2 rects

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/clip-children-to-their-parent-s-bounds.md` ("Clip children to their parent's bounds", Concepts, new). Guides: Tree section. Rustdoc: Draw/hit rules in `cache` docs. Examples: n/a. Screenshots: n/a.

### 5.2 (#57): Composite widgets: build widgets from parts that applications can retrieve and modify

**Status:** done (#57). `pushrod::composite::Composite` (`build`, `part_list`, `parts`, `part`, `layout_parts`, `handle_part_event`) and `TypedParts`; parts are ordinary children named in a `PartList`; `WidgetCache::add_part`, `insert_part`, `remove_part`, `insert_list_part`, `remove_list_part`, and `arrange_parts` change and re-lay them out, emitting `WidgetAdded`, `WidgetRemoved`, and `PartsArranged`; part events reach the composite before the application; `pushrod-sdl2/examples/composite.rs` demonstrates it. The scroll bar (step 44) and alert (step 52) are built on it later, and the form round trip of part overrides is completed with the form writer (6.6, step 65).

**Problem Statement.** Complex controls (alert, scroll bar, spin box, combo box, menu, file chooser) are naturally made from simpler widgets. `paint` made drawing reusable, but interactive widgets can't yet be reused as parts of another widget. And because every widget that displays elements must be customizable, an application must be able to reach those elements: change the font or color of an alert's message, add a Help button to an alert, restyle one menu item, or recolor a scroll bar's thumb.

**Solution / Scope.** `Composite` trait: `build(&mut self, parts: &mut PartsBuilder)` runs when the widget is added and creates its parts as ordinary child widgets with their own IDs. **Parts are public, not hidden.** Every composite provides (1) `parts() -> Vec<(PartName, WidgetId)>` listing every part by a stable name (`"message"`, `"button:0"`, `"thumb"`), (2) `part(name) -> Option<WidgetId>`, and (3) typed accessors for its own structure (for example `AlertParts { icon, title, message, buttons: Vec<WidgetId> }`). Applications change parts through the normal API: `ui.get_mut::<Text>(parts.message)?.set_font(..)`, `set_font_color`, `set_color`, `set_text`, any property (6.2 (#61)). Composites whose structure is a list (alert buttons, menu items, toolbar items, tabs, list columns) also provide `add_*`, `insert_*`, and `remove_*` methods that create or remove parts and re-lay them out (for example `alert.add_button("Help") -> WidgetId`). Part events reach the composite's `handle_part_event` first, so it can translate them (an arrow's `Clicked` into the scroll bar's `ValueChanged`); applications can also attach callbacks directly to a part's ID. Form files (6.5 (#64)) store a composite as its type plus part overrides (changed properties) and added or removed parts, so customizations survive save and load. Chassis selects a composite as one object and lets the user drill into its parts.

```text
Alert (composite, id 40)
 ├── icon     (ImageWidget, id 41)   "icon"
 ├── title    (Text,  id 42)   "title"
 ├── message  (Text,  id 43)   "message"   <- app: set_font(bold), set_font_color(..)
 ├── button 0 (Button,id 44)   "button:0"  Delete
 ├── button 1 (Button,id 45)   "button:1"  Cancel
 └── button 2 (Button,id 46)   "button:2"  Help   <- app: alert.add_button("Help")
```

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**An alert customized through its parts: bold red message, an extra Help button**

![5.2 step set 1: An alert customized through its parts: bold red message, an extra Help button](mockups/5.2-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| (part events) | A part emits an event; the composite may translate it | `on_click(part_id, ..)` on a part, or the composite's own callbacks |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- [x] Composites create parts as ordinary widgets with IDs
- [ ] `parts()`, `part(name)`, and typed part accessors exist on every built-in composite (deferred: the trait provides them; the scroll bar and alert get theirs in steps 44 and 52)
- [x] Changing a part's font, color, or text through `ui.get_mut` repaints it
- [x] List-structured composites support add/insert/remove of parts with automatic re-layout
- [x] Composite translates part events; callbacks on part IDs also work
- [ ] Form round trip preserves part overrides and added/removed parts (deferred to the form writer, step 65)
- [ ] Scroll bar and alert built on it (scroll bar done in step 44, #39; alert deferred to step 52)

**Parallelism / Dependencies.** Not parallelizable. Requires 1.6 (#22), 9.2 (#94).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/composite-widgets.md` ("Composite Widgets", Guides, new). Guides: 'Writing a composite widget' guide. Rustdoc: `composite` module. Examples: Composite example. Screenshots: n/a.

### 5.3 (#58): Container: a scrollable viewport onto fixed-size content

**Status:** done (#58). `pushrod_widgets::container::Container`: a `Composite` built from `"content"` (a `Panel` the size of the viewport, which holds the children), `"vertical"` and `"horizontal"` (`ScrollBar`s), and `"corner"` (a `Frame`), returned by `TypedParts` as `ContainerParts { content, vertical, horizontal, corner }`; `Container::new(origin, viewport_size, content_size)` with `scroll_bars(ScrollBars::Auto/Always/Never)` and `content_mode(ContentSize::Fixed/FitChildren/FollowWidth { fit_height })`; `scroll_offset`, `scroll_to`, `scroll_by`, `ensure_visible`, `viewport`, `content_size`/`set_content_size`; the wheel, Page Up/Down, Home/End, and the arrow keys pan; a focused child is scrolled into view; emits `ViewportChanged` on pan and resize. The core gained what it needs: `Widget::child_offset` and `child_area` (set with `WidgetCache::set_child_offset` / `set_child_area`), so children are drawn, cropped, hit-tested, and laid out through a viewport without one content-sized texture; wheel input delivered as `Scrolled`; `Composite::sync_parts`; `Widget::descendant_changed`; and a composite's parts arranged again when it is resized. Placing a form loaded from a file in a container waits for the form loader (6.4 (#63)).

A widget whose children live on a content area with its own size and 0,0 origin; the container's frame is a viewport panned by scroll bars. **Widget roadmap:** [`docs/widgets/container.md`](widgets/container.md) (look, behavior, events, acceptance criteria).

**Dependencies.** Requires 3.1 (#39), 5.1 (#56), 5.2 (#57).

### 5.4 (#59): Autoresizing (keep margins or stretch on resize)

**Status:** done (#59). `pushrod::layout::Anchors` (`LEFT`, `RIGHT`, `TOP`, `BOTTOM`, `STRETCH_WIDTH`, `STRETCH_HEIGHT`), `Widget::set_anchors`/`anchors`; `WidgetCache::draw_loop` applies them before layout to children of resized containers without a layout, and emits `AnchorsApplied { container, children }`; the form loader and writer store them in the object's `anchors` field; tests in `tests/anchors.rs` and `pushrod-widgets/tests/form_writer.rs`; example `pushrod-widgets/examples/anchors.rs`. Docs: `pushrod-docs/docs/concepts/autoresizing.md`. Window resize reaches anchors through the root, which `Engine` resizes.

**Problem Statement.** Designed forms are absolutely positioned, which is simple, but nothing adapts when a window or pane is resized.

**Solution / Scope.** An `Anchors` setting on `WidgetCore` (left, right, top, bottom, plus stretch width/height), applied when the parent's size changes. Absolute positioning remains the default; no constraint solver. Sibling-relative attachments can be revisited only if real forms need them. Anchors apply to containers without a layout manager; containers with a layout (5.5 (#116)) are arranged by the layout instead.

**Acceptance Criteria.**

- [x] Children follow their anchors on parent resize
- [x] Stored in form files

**Parallelism / Dependencies.** Parallelizable. Requires PR #10.

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/autoresizing.md` ("Autoresizing", Concepts, new). Guides: Layout section. Rustdoc: `Anchors`. Examples: Resizable example. Screenshots: n/a.

**Sources.** [Motif reference: form attachments](https://man.archlinux.org/man/XmForm.3.en)

### 5.5 (#116): Layout manager foundation: Layout trait, size hints, measure and arrange

**Status:** done (#116). `pushrod::layout` has `SizeHint`, `LayoutParams` (`stretch`, `Alignment`, `Margin`), `ChildInfo`, the `Layout` trait (`measure`, `arrange`), and `place_in_slot`; `Widget::set_layout`, `remove_layout`, `size_hint`, `set_size_hint`, `set_layout_params`, and `request_layout` give any container a layout; `WidgetCache::draw_loop` measures bottom-up (stopping at containers whose hint is unchanged) and arranges top-down once per frame, a move re-blits without repainting, and `LayoutChanged { container }` is emitted; `Text` measures through the painter; `pushrod-sdl2/examples/custom_layout.rs` shows an application-defined layout. Window resize does not resize the root yet.

**Problem Statement.** Pushrod only supports absolute positions. Resizable windows, translated text of different lengths, user font sizes, and dialogs that size themselves to their content all need layout managers. Classic Atari and Amiga forms couldn't resize at all, which is a big part of why their dialogs felt rigid.

**Solution / Scope.** Add `SizeHint { min, preferred, max }` (each widget reports it; text widgets measure through the text layout, 1.18 (#111)) and a per-widget `LayoutParams { stretch, alignment, margin }`. Add `trait Layout { fn measure(&self, children: &[ChildInfo], available: Size) -> SizeHint; fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect>; }`; any container widget can hold `Option<Box<dyn Layout>>` (`set_layout`). Layout runs as its own invalidation level: changing a child's size hint, text, font, or visibility, or resizing the container, marks layout dirty up to the nearest container whose own size doesn't change; measure and arrange run once per frame before painting, and arrange only moves widgets (re-blit) unless their size changed. Without a layout, a container keeps absolute positioning and autoresizing (5.4 (#59)). Applications extend the system by implementing `Layout` for their own managers. Emits `Engine(LayoutChanged { container })` (9.10 (#109)).

```text
            measure (bottom-up)                   arrange (top-down)
window  <- SizeHint{min,pref,max} --   window  -- Rect --> 
  column <- hints of children --        column -- Rects for each child -->
    label   (text layout size)            label    (moved, re-blit only)
    field   (min width 120)               field    (resized -> repaint)
```

**Acceptance Criteria.**

- `SizeHint`, `LayoutParams`, and the `Layout` trait
- Containers with a layout are measured and arranged once per frame when dirty
- Layout invalidation stops at containers whose size doesn't change
- Moving without resizing doesn't repaint
- Absolute positioning unchanged when no layout is set
- An application-defined layout works

**Parallelism / Dependencies.** Not parallelizable. Requires 1.18 (#111), 9.10 (#109).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/layouts/layouts-overview.md` ("Layouts Overview", Layouts, new). Guides: 'Layouts' section. Rustdoc: `layout` module, `Layout` trait, `SizeHint`. Examples: Custom layout example. Screenshots: n/a.

**Sources.** [Motif reference: form attachments](https://man.archlinux.org/man/XmForm.3.en)

### 5.6 (#117): Row and column layouts

**Problem Statement.** Most dialogs are rows and columns: a column of fields, a row of buttons aligned to the right.

**Solution / Scope.** `Row` and `Column` layouts with `spacing`, `margins`, cross-axis alignment, and per-child `stretch` (children with stretch share extra space proportionally; others keep their preferred size). A `Spacer` widget (`Spacer::stretch()`) pushes items apart, for example to right-align OK/Cancel. Children respect min/max sizes.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**A column of fields above a right-aligned button row, at two window widths**

![5.6 step set 1: A column of fields above a right-aligned button row, at two window widths](mockups/5.6-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Engine(LayoutChanged { container })` | Children re-arranged | `on_engine_event(..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- Row and column with spacing, margins, alignment, stretch
- Spacer for right/bottom alignment
- Min/max respected while resizing

**Parallelism / Dependencies.** Not parallelizable. Requires 5.5 (#116).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/layouts/row-and-column.md` ("Row and Column", Layouts, new). Guides: 'Layouts' section. Rustdoc: `Row`, `Column`, `Spacer`. Examples: Example dialog built with rows and columns. Screenshots: Gallery tile.

**Status:** done (#117). `pushrod::layout::{Row, Column}` take `spacing`, `margins`, and a cross-axis `align`; stretch shares extra space in proportion and passes on what a capped child cannot take, too little room shrinks children toward their minimum, and min/max are kept on both axes; `Spacer::stretch()` pushes children apart; `pushrod-sdl2/examples/row_and_column.rs` resizes a dialog between two widths, and the gallery has a Row and Column tile.

### 5.7 (#118): Form layout: aligned label and field rows

**Problem Statement.** Data-entry forms are label/field rows. Aligning labels by hand breaks when text is translated or fonts change.

**Solution / Scope.** `FormLayout::add_row(label, field)`: labels right- (Mac style) or left-aligned in a column sized to the widest label; fields stretch; optional full-width rows (check boxes, group boxes); rows wrap the label above the field when the form gets too narrow. Clicking a label focuses its field (works with mnemonics, 1.12 (#76)).

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Form layout: wide window, then narrow window (labels move above fields)**

![5.7 step set 1: Form layout: wide window, then narrow window (labels move above fields)](mockups/5.7-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Engine(LayoutChanged { container })` | Rows re-arranged | `on_engine_event(..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- Labels align to the widest label
- Fields stretch with the window
- Narrow mode puts labels above fields
- Label click focuses its field

**Parallelism / Dependencies.** Not parallelizable. Requires 5.5 (#116).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/layouts/form-layout.md` ("Form Layout", Layouts, new). Guides: 'Layouts' section. Rustdoc: `FormLayout`. Examples: Settings form example. Screenshots: Gallery tile.

**Status:** done (#118). `pushrod::layout::FormLayout` places `add_row(label, field)` rows with labels right- (default) or left-aligned in a column as wide as the widest label, fields that fill the rest, and `add_full_row` rows; too narrow a form puts labels above fields; `Layout::focus_target` lets a label click focus its field; `pushrod-sdl2/examples/form_layout.rs` is a settings form that resizes between two widths, and the gallery has a Form Layout tile.

### 5.8 (#119): Grid layout

**Status:** done (#119). `pushrod::layout::Grid` places children with `place(child, row, column, row_span, column_span)`, with `row_min`, `column_min`, `row_stretch`, `column_stretch`, `spacing` (`row_spacing`, `column_spacing`), `margins`, and `align` for every cell; rows and columns are sized from the cells' minimum and preferred sizes, spanning cells included. Docs: `pushrod-docs/docs/layouts/grid.md`; tests in `tests/grid_layout.rs`; Showcase: Grid Layout page; example: `calculator`.

**Problem Statement.** Calculator keypads, property sheets, and dashboards need cells aligned in both directions.

**Solution / Scope.** `Grid::place(child, row, col, row_span, col_span)` with per-row and per-column min sizes and stretch factors, spacing, and cell alignment.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Grid with a spanning cell, at two window widths**

![5.8 step set 1: Grid with a spanning cell, at two window widths](mockups/5.8-1.png)

**Acceptance Criteria.**

- Spans, stretch, alignment, spacing
- Correct min/preferred sizes from cell hints

**Parallelism / Dependencies.** Parallelizable. Requires 5.5 (#116).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/layouts/grid.md` ("Grid", Layouts, new). Guides: 'Layouts' section. Rustdoc: `Grid`. Examples: Calculator example. Screenshots: Gallery tile.

### 5.9 (#120): Stack layout (one child visible at a time)

**Status:** done (#120). `pushrod::layout::Stack` puts a container's children in one area and shows one; `WidgetCache::set_current` and `current` switch and read the page, `Stack::size_to` chooses `StackSize::Largest` or `Current`, and `PageChanged { container, index }` is emitted. Docs: `pushrod-docs/docs/layouts/stack.md`; tests in `tests/stack_layout.rs`; example `wizard`. The tab view keeps its own page switching.

**Problem Statement.** Tab views, wizards, and settings pages switch between pages in the same space.

**Solution / Scope.** `Stack` sized to its largest child (or the current one), showing one child; `set_current(index)` hides the others. Used by the tab view (4.4 (#51)).

**Acceptance Criteria.**

- Switching pages hides others and keeps their state
- Size policy: largest or current

**Parallelism / Dependencies.** Parallelizable. Requires 5.5 (#116).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/layouts/stack.md` ("Stack", Layouts, new). Guides: 'Layouts' section. Rustdoc: `Stack`. Examples: Wizard example. Screenshots: n/a.

### 5.10 (#121): Flow layout (wrapping rows)

**Status:** done (#121). `pushrod::layout::Flow` wraps children onto rows with `column_spacing`, `row_spacing`, `margins`, `align` (within a row), and `row_align`; `height_for_width` and `measure` report the height for a width, and the layout pass measures a container again when its width changes. Docs: `pushrod-docs/docs/layouts/flow.md`; Showcase: Flow Layout page; example: `tag_list`.

**Problem Statement.** Tag lists, icon views, and toolbars that wrap need content to reflow as the width changes.

**Solution / Scope.** `Flow` with horizontal and vertical spacing and row alignment; measure reports the height needed for a given width.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Flow layout reflowing tags at two widths**

![5.10 step set 1: Flow layout reflowing tags at two widths](mockups/5.10-1.png)

**Acceptance Criteria.**

- Reflows on resize
- Height-for-width measurement

**Parallelism / Dependencies.** Parallelizable. Requires 5.5 (#116).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/layouts/flow.md` ("Flow", Layouts, new). Guides: 'Layouts' section. Rustdoc: `Flow`. Examples: Tag list example. Screenshots: Gallery tile.

### 5.11 (#471): Right-to-left layout: mirror rows, forms, scroll bars, menus, and dialog buttons

**Status:** done (#471). `pushrod::layout::LayoutDirection` (`Ltr`, `Rtl`, `FromLocale`, the default, from `Locale::is_rtl`) is set with `Engine::set_layout_direction` and per subtree with `Widget::set_layout_direction`, `WidgetCache::set_widget_direction` or `Widget::set_no_mirror`; the cache resolves `Widget::is_rtl` and emits `LayoutDirectionChanged`. Layout rectangles are mirrored in right-to-left containers (`Layout::mirrors`), composites opt in with `Composite::mirrors_parts` (list view, container, alert, menu bar), `Align::Leading`/`Trailing` and `TextJustify::Leading`/`Trailing` are the logical names (the old ones are aliases), and the slider, text field, menus, table view and expander mirror themselves. The tour renders every Showcase page right to left (`*-rtl.png` goldens). No tree view exists yet; it mirrors its indentation when built. Docs: `pushrod-docs/docs/concepts/right-to-left.md`; Showcase: Right-to-left Layout page.

**Problem Statement.** Parley (1.18) shapes Arabic and Hebrew text correctly, but the layout around it stays left to right: labels on the left, scroll bars on the right, menus opening rightward. To a right-to-left reader the whole form reads backwards.

**Solution / Scope.**

- **`LayoutDirection`:** `Ltr`, `Rtl`, or `FromLocale` (default, from 1.33 (#468)'s locale), set on the engine and overridable per subtree.
- **Mirrored in RTL:** row layouts (first child on the right), form layouts (labels on the right), alignment (`Leading`/`Trailing` replace `Left`/`Right` in the API, with the old names kept as aliases), scroll bars (vertical bar on the left), menu bars (right to left) and submenus (open leftward), dialog button order, tree indentation, sliders (values increase leftward), text field alignment, and the expander arrow.
- **Not mirrored:** numbers, clocks, media controls, images, and anything the application marks `no_mirror`.
- **Golden tests** render each standard widget in both directions.
- **Event:** `LayoutDirectionChanged`.

**Acceptance Criteria.**

- A form in RTL places labels on the right, fields to their left, and the scroll bar on the left
- Menus and submenus open leftward; dialog buttons reverse
- Text fields align text to the right
- Every standard widget has an RTL golden image
- `FromLocale` picks RTL for Arabic and Hebrew locales

**Parallelism / Dependencies.** Parallelizable. Requires 1.18 (#111), 5.5 (#116), 5.6 (#117), 5.7 (#118), and 1.33 (#468).

**Technical Stack.** Rust, Pushrod, Parley

**Documentation.** Add `pushrod-docs/docs/concepts/right-to-left.md` ("Right-to-left layout", in **Concepts**)


## Epic 6: Forms and form files (foundation for Chassis) (#16)

Widget registry, property introspection, a binary form file format, loader and writer, generated ID constants, modal dialogs, named actions, and design-mode hooks.

**Problem.** Forms are built in code. The goal is to design a form visually, save it to a binary file, and load it at run time, so only callbacks are hand-written and they refer to widgets by ID. Every classic system converged on this idea (numbered objects in GEM resource files, numbered dialog items on the classic Mac, gadget IDs on the Amiga, tags in NeXTSTEP nib files). Chassis will be Pushrod's visual designer; Pushrod needs the runtime side first.

**Scope.** Add a widget registry, property introspection, a versioned binary form format, loader and writer, generated ID constants, modal dialogs, actions bound by name, and design-mode hooks for Chassis.

**Dependencies.** Needs behavior flags (1.1 (#19)) and the registry/properties (6.1 (#60), 6.2 (#61)) first; modal dialogs need focus (1.4 (#20)) and tree editing (1.8 (#23)). Chassis design mode (6.9 (#68)) is post-MVP.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 6.3 (#62) | Form file format (binary, versioned) | The binary file that stores forms: object table by ID, string and image pools, symbols. | `chassis`, `enhancement`, `forms`, `mvp`, `size/L` | N | v0.2 | L | `docs/FORM_FORMAT.md (new)`, `form/format.rs (new)` |
| 6.4 (#63) | Form loader: build a form from a file with stable IDs | Load a form and attach callbacks by ID or name. | `chassis`, `enhancement`, `forms`, `mvp`, `size/M` | N | v0.2 | M | `form/loader.rs (new)`, `src/engine.rs` |
| 6.5 (#64) | Form writer: save a widget subtree to a file | Serialize any subtree into the form format. | `chassis`, `enhancement`, `forms`, `mvp`, `parallelizable`, `size/M` | Y | v0.2 | M | `form/writer.rs (new)` |
| 6.6 (#65) | Generate ID constants from a form file | build.rs helper and CLI that emit Rust constants for named objects. | `chassis`, `enhancement`, `forms`, `mvp`, `parallelizable`, `size/S` | Y | v0.2 | S | `form/codegen.rs (new)` |
| 6.8 (#67) | Bind actions by name from form files | Form files name the action a control triggers; applications register handlers by name. | `chassis`, `enhancement`, `forms`, `parallelizable`, `size/S` | Y | N | S | `src/engine.rs`, `form/loader.rs` |
| 6.9 (#68) | Design-mode hooks for Chassis | Select, move, resize, and edit widgets without triggering their behavior. | `chassis`, `enhancement`, `forms`, `parallelizable`, `size/L` | Y | N | L | `src/cache.rs`, `src/engine.rs`, `src/design.rs (new)` |
| 6.10 (#153) | Resource manager: load resource sets and get resources by ID | Load a resource file (from disk or embedded in the executable) and get its forms, strings, images, icons, files, menus, and alerts by ID. | `chassis`, `enhancement`, `forms`, `mvp`, `parallelizable`, `resources`, `size/M` | Y | v0.2 | M | `src/resource/mod.rs (new)`, `src/resource/set.rs (new)`, `src/engine.rs` |
| 6.11 (#154) | Resource kinds: strings, images, icons, files, menus, and alerts | Extend the resource file format beyond forms: string tables, images, icons, arbitrary files, menus, and alerts, each with a stable ID. | `chassis`, `enhancement`, `forms`, `mvp`, `parallelizable`, `resources`, `size/M` | Y | v0.2 | M | `src/form/format.rs`, `docs/FORM_FORMAT.md` |
| 6.12 (#155) | Typed resource IDs: generated constants per resource kind | Generate typed ID constants for every resource kind and for the widgets inside each form, so code refers to resources by name. | `chassis`, `codegen`, `enhancement`, `forms`, `mvp`, `parallelizable`, `resources`, `size/S` | Y | v0.2 | S | `src/resource/id.rs (new)`, `src/form/codegen.rs` |
| 6.13 (#156) | Event metadata in the widget registry | Each registered widget type declares the events it emits, its default event, and each event's payload, so tools like Chassis can list them. | `chassis`, `enhancement`, `events`, `forms`, `parallelizable`, `size/M` | Y | N | M | `src/registry.rs`, `pushrod-widgets (all widgets)` |
| 6.14 (#466) | Form validation: field errors, an error summary, and OK only when the form is valid | Field error marks and messages, an error summary, and OK enabled only when the form is valid. | `enhancement`, `forms`, `parallelizable`, `size/M`, `usability` | Y | N | M | `src/form/validation.rs` (new), `pushrod-widgets` |
| 6.15 (#977) | A custom check with no function must not pass | A form's custom check with nothing behind it stops the build or refuses to open the form, instead of accepting every value. | `bug`, `forms`, `reliability`, `size/M` | N | N | M | `src/form/validation.rs`, `src/form/loader.rs`, `chassis/src/codegen/` |
| 6.16 (#989) | First deprecation: `missing_check_message`, and a check that every deprecation has a date | A function that should never have been public gets a warning with the date of its removal, and CI refuses a deprecation without one. | `forms`, `size/S` | Y | N | S | `src/form/validation.rs`, `scripts/`, CI |

### 6.1 (#60): Widget registry and factory

**Status:** done (#60). `pushrod::registry::WidgetRegistry` (`register`, `create`, `contains`, `names`) maps type names to constructors taking `Properties` (a name-to-`PropertyValue` map: bool, int, float, text, color); `create` applies the common `x`, `y`, `width`, `height`, `color`, and `hidden` properties. `pushrod_widgets::register` adds fourteen `pushrod.*` types. Unknown names are `Error::UnknownWidgetType`, bad properties `Error::Property`. Property introspection (get/set/list) is 6.2 (#61).

**Problem Statement.** A form file stores 'a button with these properties'. Loading it needs to construct widgets from a type name, including application-defined widgets.

**Solution / Scope.** `WidgetRegistry` maps stable type names (`"pushrod.button"`) to constructors from properties. Each widget library registers its own types (`pushrod_widgets::register(&mut registry)` for the standard set); applications and other widget libraries (1.22 (#131)) register theirs. A library may re-register a standard type name to replace its look in existing forms. Chassis uses it for its palette.

**Acceptance Criteria.**

- All built-ins registered
- Custom widgets registrable
- Unknown names are errors, not panics

**Parallelism / Dependencies.** Not parallelizable. Requires PR #10.

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/widget-registry-and-factory.md` ("Widget registry and factory", Forms, new). Guides: Forms section. Rustdoc: `registry` module. Examples: n/a. Screenshots: n/a.

### 6.2 (#61): Property introspection: list, get, and set widget properties by name

**Status:** done (#61). `Widget::properties()` lists `Property { name, kind, value }` and `Widget::set_property(name, &PropertyValue) -> Result<bool>` sets one (`true` when it changed); every standard widget implements both, with the core properties from `pushrod::properties`. `Engine::set_widget_property` (and `Ui::set_widget_property`) emit `EngineEvent::PropertyChanged { id, name }` when the value changed. `anchors` are the widget's layout parameters (`stretch`, margins, alignments); `tooltip` is stored on `WidgetCore`, and showing it is not part of this step.

**Problem Statement.** Saving and loading forms, property bindings (9.6 (#98)), and Chassis's inspector need to enumerate and change properties without knowing the concrete type.

**Solution / Scope.** `Property { name, kind, value }` and trait methods `properties()` / `set_property(name, value)`; `WidgetCore` properties (origin, size, color, behavior, state, anchors, tooltip) come by default. Setting a property emits `PropertyChanged { id, name }` (used by bindings). Hand-written per widget; a derive macro can follow if boilerplate grows.

**Acceptance Criteria.**

- Every built-in lists and sets all properties
- Round-trip test
- `PropertyChanged` emitted on change

**Parallelism / Dependencies.** Not parallelizable. Requires 1.1 (#19), 6.1 (#60).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/property-introspection.md` ("Property introspection", Forms, new). Guides: Forms section. Rustdoc: `properties` module. Examples: n/a. Screenshots: n/a.

### 6.3 (#62): Form file format (binary, versioned)

**Status:** done (#62). `pushrod::form` (`FormFile`, `ObjectRecord`, `Property`, `FormError`) writes and reads the `PRSC` version 1 format specified in `docs/FORM_FORMAT.md`: header with section offsets, form table, object table, tag-length-value property blocks (named values, container layout, child layout), string and image pools, and ID and action symbols. Unknown tags and value kinds are skipped, a newer version is rejected, and damaged files are errors, never panics. Loading, writing from widgets, and ID constants are 6.4 through 6.6.

**Problem Statement.** Designed forms must be stored compactly and loaded quickly, with programs referring to objects only by number, as every classic system did.

**Solution / Scope.** Header (magic `PRSC`, version, offsets); form table (name, root); object table (type, parent, first child, next sibling, origin, size, behavior, state, anchors, property offset); tag-length-value property blocks so new properties don't break old readers; string pool; image pool; symbol table (names for IDs and actions). Little-endian, std only. Specified in `docs/FORM_FORMAT.md`. Layouts are stored too: a container's layout kind and parameters, and each child's layout parameters (stretch, alignment, margins, grid cell).

```text
+---------------------------+
| Header  'PRSC' v1 offsets |
+---------------------------+
| Form table   name -> root |
+---------------------------+
| Object table (per widget) |
|  type, parent, child, next|
|  x, y, w, h, behavior,    |
|  state, anchors, props    |
+---------------------------+
| Property blocks (TLV)     |
| String pool | Image pool  |
| Symbols (ID and action    |
|   names)                  |
+---------------------------+
```

**Acceptance Criteria.**

- Spec merged
- Reader/writer with tests on hand-built bytes
- Unknown property tags skipped
- Versioned

**Parallelism / Dependencies.** Not parallelizable. Requires 6.1 (#60), 6.2 (#61).

**Technical Stack.** Rust (std only)

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/form-file-format.md` ("Form file format", Forms, new). Guides: Forms section linking the spec. Rustdoc: `form` module. Examples: n/a. Screenshots: n/a.

**Sources.** [GEM AES object structure (flags, states, object tree)](https://www.seasip.info/Gem/aestruct.html); [FreeMiNT AES docs: object tree fundamentals](https://freemint.github.io/tos.hyp/en/aes_fundamentals.html); [Shift Interface resource editor (Atari)](https://atariuptodate.de/en/1277/interface)

### 6.4 (#63): Form loader: build a form from a file with stable IDs

**Status:** done (#63). `Engine::load_form(&file, "main")` and `load_form_into(parent, ..)` create widgets through the engine's `widget_registry()`, apply properties, geometry, flags, and layout (`pushrod::form::loader`), and return a `FormHandle` (`id(number)`, `named(symbol)`, `action(symbol)`, `root`). Loading is all or nothing, and errors name the object, type, and property. Emits `EngineEvent::FormLoaded`. Layout kind codes: `1` column, `2` row; grid cells and anchors are stored, not applied. Not done: precomputing static text layouts and textures at load. See `pushrod-widgets/examples/form.rs`.

**Problem Statement.** The point of form files is that code doesn't rebuild the UI: the application loads the form and attaches callbacks.

**Solution / Scope.** `Engine::load_form(file, "main") -> FormHandle` creates widgets via the registry, applies properties, and maps form-local object numbers to `WidgetId`s (`form.id(main::OK)`). Emits its engine event (9.10 (#109)). Forms are mostly static: at load, precompute what can't change (text layouts of fixed labels, static textures) so the dynamic work at run time is only what the application actually changes. Forms are normally obtained through the resource manager (`resources.form(ids::forms::MAIN)`, 6.10 (#153)).

**Acceptance Criteria.**

- Loaded form renders identically to the code-built version (golden)
- IDs resolve via generated constants
- Errors name object and property
- Emits the corresponding `EngineEvent` (9.10 (#109))

**Parallelism / Dependencies.** Not parallelizable. Requires 6.3 (#62).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/loading-forms.md` ("Loading Forms", Forms, new). Guides: Forms quick start. Rustdoc: `load_form`, `FormHandle`. Examples: `examples/form.rs`. Screenshots: Form screenshot.

### 6.5 (#64): Form writer: save a widget subtree to a file

**Status:** done (#64). `pushrod::form::FormWriter`: `register_type::<T>(name)` (`pushrod_widgets::register_form_types` for the standard widgets), `add_form(name, &cache, root)` returns each widget's object number, `add_image` (deduplicated), `image_property`, `add_symbol`, `write(path)`, `to_bytes()`. Writes geometry, flags, properties from `Widget::properties()`, `Column`/`Row` layouts (`Layout::form_spec`), and non-default child layout; composite parts are skipped. The loader now also offers each named property to `set_property`, so values such as `checked` round-trip. Not done: part overrides and added/removed parts of composites, and an engine event (the writer only reads the tree). See `pushrod-widgets/examples/form_writer.rs`.

**Problem Statement.** Chassis must save designs, and tests need files produced from code-built forms.

**Solution / Scope.** `FormWriter::add_form(name, &cache, root)` + `write(path)`; skips composite parts; properties via introspection; deduplicates strings and images.

**Acceptance Criteria.**

- Round trip preserves properties and pixels
- Composite parts not written

**Parallelism / Dependencies.** Parallelizable. Requires 6.3 (#62).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/form-writer.md` ("Form writer", Forms, new). Guides: Forms section. Rustdoc: `FormWriter`. Examples: n/a. Screenshots: n/a.

### 6.6 (#65): Generate ID constants from a form file

**Status:** done (#65). `pushrod::form::codegen`: `generate_ids(&FormFile)` returns the source, `write_ids(file, out_rs)` (for `build.rs`, rewrites only on change) writes it, and the `pushrod-form-ids <form-file> <out.rs>` command does the same. One `pub mod` per form (`snake_case`) with one `pub const NAME: FormIndex` per ID symbol of an object in that form; deterministic and rustfmt-clean; unusable or colliding names are errors. New `FormIndex` newtype and `FormHandle::widget(FormIndex)`. `pushrod-widgets/build.rs` generates the constants the `form` example uses. No engine event (offline build step). Docs: `pushrod-docs/docs/forms/generate-id-constants-from-a-form-file.md`.

**Problem Statement.** Callbacks attach by ID; names keep code readable, and renaming in the designer should break the build rather than silently attach to the wrong widget.

**Solution / Scope.** `pushrod::form::codegen::write_ids(file, out_rs)` for build.rs plus a small CLI; generates `pub mod main { pub const OK: FormIndex = FormIndex(5); }`. Extended to every resource kind, with typed IDs, by 6.12 (#155).

**Acceptance Criteria.**

- build.rs integration used by the form example
- Deterministic, rustfmt-clean output

**Parallelism / Dependencies.** Parallelizable. Requires 6.3 (#62), 6.4 (#63).

**Technical Stack.** Rust, build.rs

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/generate-id-constants-from-a-form-file.md` ("Generate ID constants from a form file", Forms, new). Guides: Forms quick start. Rustdoc: `form::codegen`. Examples: Example uses generated constants. Screenshots: n/a.

**Sources.** [Shift Interface resource editor (Atari)](https://atariuptodate.de/en/1277/interface)

### 6.7 (#66): Modal dialogs: run a form until a dismissing control is chosen

**Status:** done (#66). `ui.open_modal(root, |state, ui, dismissed_by| ..)` shows and raises the dialog's root; while open, widgets outside the top modal are drawn but inert (no input, hover, or focus; `WidgetCache::is_inert`), focus starts on the dialog's first focusable widget, and Return/Escape search only the dialog. Clicking or activating a `DISMISSES_DIALOG` widget inside it hides the dialog, restores focus, and runs the callback with the dismissing ID. Modals nest. Each open dialog is drawn as its own layer over a GPU backdrop that darkens and blurs everything beneath it, inside a GEM-style outlined border (`ModalStyle`, `Backend::draw_backdrop`, `Backend::fill_frame_rect`), so nested dialogs show layers of modality. Emits `EngineEvent::ModalOpened`, `DialogDismissRequested`, and `ModalClosed`. `Ui` takes the state type as a defaulted parameter (`Ui<'a, S = ()>`). Docs: `pushrod-docs/docs/forms/modal-dialogs.md`; example: `pushrod-sdl2/examples/settings_dialog.rs`.

**Problem Statement.** Alerts, file choosers, and settings dialogs need modal behavior: input goes only to the dialog until it is dismissed.

**Solution / Scope.** `ui.open_modal(root, |state, ui, dismissed_by| ..)`. While open, input goes only to the modal subtree (the rest is drawn but inert), focus starts on the first focusable widget, Return/Escape map to default/cancel, and a `DISMISSES_DIALOG` control closes it. Modals nest. Emits its engine event (9.10 (#109)).

**Acceptance Criteria.**

- Input blocked outside the top modal
- Dismissing control reported
- Nested modals
- Emits the corresponding `EngineEvent` (9.10 (#109))

**Parallelism / Dependencies.** Not parallelizable. Requires 1.4 (#20), 1.8 (#23), 2.3 (#29).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/modal-dialogs.md` ("Modal dialogs", Forms, new). Guides: Dialogs section. Rustdoc: `Ui::open_modal`. Examples: Settings dialog example. Screenshots: Modal screenshot.

### 6.8 (#67): Bind actions by name from form files

**Status:** done (#67). A form object's `action` property (text) names an action. `Action::named("save")` gives a registered action its name; `Engine::load_form` binds each such widget to the action of that name (`FormHandle::action_names`), queues `EngineEvent::FormActionBound { form, widget, action }`, and reports each unknown name once with `EngineEvent::FormActionUnbound { form, name }` and `FormHandle::unbound_actions`. Actions registered after the load are not bound. Tests in `pushrod-widgets/tests/form_actions.rs`; the `form` example binds one. Docs: `pushrod-docs/docs/forms/bind-actions-by-name-from-form-files.md`.

**Problem Statement.** A designer should be able to connect a button to 'save' without code changes.

**Solution / Scope.** Any widget may carry an `action` name; loading a form binds it to the named action (9.5 (#97)). Unbound names are reported once.

**Acceptance Criteria.**

- [x] Actions bind at load time
- [x] Missing actions reported

**Parallelism / Dependencies.** Parallelizable. Requires 6.4 (#63), 9.5 (#97).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/bind-actions-by-name-from-form-files.md` ("Bind actions by name from form files", Forms, new). Guides: Forms section. Rustdoc: Action binding. Examples: Form example uses actions. Screenshots: n/a.

**Sources.** [Apple: Target-Action](https://developer.apple.com/library/archive/documentation/General/Devpedia-CocoaApp-MOSX/TargetAction.html)

### 6.9 (#68): Design-mode hooks for Chassis

**Status:** done (#68). `pushrod::design::{DesignMode, DesignEdit, Handle, Placement, DesignChangeKind, DESIGN_FILTER}`; `Engine::set_design_mode(Some(DesignMode::new(form)))` / `Ui::set_design_mode` (and `None` for run mode) on one form, the rest of the window keeps working. A design filter ahead of the event filters swallows the form's input (`EventFiltered` with `DESIGN_FILTER`), and the form's widgets are inert (`WidgetCache::is_inert`, `in_design_mode`). `WidgetCache::design_hit` finds disabled widgets and returns the composite for a part; `design_selection` / `set_design_selection`, `design_handle_at`, `design_guides`, `set_design_container`. The pointer selects (Shift adds), moves with a dotted outline and snapping guides, resizes by eight handles, reparents on a drop over a container, and reorders inside a row or column; each drag is one `DesignEdit` on the undo stack. `DesignEdit::{move_to, resize, geometry, reparent, restack, property, layout, layout_params}` and `Group` for the designer's own edits; `WidgetCache::apply_design_edit`. The overlay is drawn over the composed frame. Emits `DesignModeChanged`, `DesignSelectionChanged`, and `DesignChanged { id, kind }`. Not done: a grid layout's cells (the core has no grid layout yet), and keys in design mode (a designer adds them as actions). Tests in `tests/design_mode.rs`; example `pushrod-sdl2/examples/design_mode.rs`; the Showcase Design Mode page. Docs: `pushrod-docs/docs/forms/design-mode-hooks-for-chassis.md`.

**Problem Statement.** Chassis will be a drag-and-drop form designer built on Pushrod. It must hit-test every object, draw selection handles, and edit widgets without them reacting.

**Solution / Scope.** `DesignMode` on `WidgetCache`: an event filter (9.3 (#95)) intercepts all input; `design_hit` includes disabled widgets; an overlay draws handles and alignment guides; edits go through the undo stack (1.15 (#81)) and emit `DesignChanged`. Composite parts aren't separately selectable. The designer edits layouts as well: choose a container's layout, drag children between cells or rows, and edit spacing, stretch, and alignment.

**Acceptance Criteria.**

- No widget reacts in design mode
- Select/move/resize/reparent, undoable
- Back to run mode restores behavior

**Parallelism / Dependencies.** Parallelizable. Requires 1.8 (#23), 1.15 (#81), 5.2 (#57), 6.2 (#61), 9.3 (#95).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/design-mode-hooks-for-chassis.md` ("Design-mode hooks for Chassis", Forms, new). Guides: Chassis section. Rustdoc: `design` module. Examples: Minimal designer example. Screenshots: Design-mode screenshot.

**Sources.** [Shift Interface resource editor (Atari)](https://atariuptodate.de/en/1277/interface)

### 6.10 (#153): Resource manager: load resource sets and get resources by ID

**Problem Statement.** An application's dialogs, text, pictures, icons, and data files belong together with its user interface, not scattered across the file system or hard-coded. On the Atari ST, an application loaded one resource file and asked for each piece by ID; the Mac and Windows worked the same way. Pushrod's form file (6.3 (#62)) stores forms, but there is no runtime API to load a resource file as a whole and pull any kind of resource out of it by ID.

**Solution / Scope.** A `Resources` set, loaded once and owned by the `Engine` (`engine.resources()`, and `ui.resources()` in callbacks):

- **Loading:** `Resources::load(path)` from a file, or `Resources::from_bytes(include_bytes!("app.prsc"))` for a resource file embedded in the executable (the self-contained default for Rust applications: one binary, nothing to install beside it). Data is validated once at load and returns `Result` (1.25 (#138)); dropping the set frees it.
- **Getting by ID:** one typed getter per kind: `form(FormId) -> FormHandle` (builds the widget tree through the registry, 6.4 (#63)), `string(StringId) -> &str`, `image(ImageId) -> ImageHandle` (decoded once and uploaded as a GPU texture on first use), `icon(IconId) -> IconHandle`, `file(FileId) -> &[u8]`, `menu(MenuId)`, `alert(AlertId)`. IDs are typed per kind (6.12 (#155)), so asking for an image with a string's ID doesn't compile, where AES used a bare number plus a type code.
- **Several sets:** applications can stack resource sets (application, then shared or library sets); lookups search them in order, like the Mac's chain of open resource files, so a library can ship default icons that an application overrides.
- **By name:** `resources.find::<ImageId>("logo")` for tools such as Chassis and for debugging; applications use the generated constants.
- **Widgets use resource IDs:** properties can reference resources (an Image widget's `image: ImageId`, a Label's `text: StringId`), resolved when the form is built, so forms never carry duplicate copies of shared images or text.
- Emits engine events for loading and freeing (9.10 (#109)). Hot reload while developing is a later addition.

**Status:** done (#153). `pushrod::resource::Resources` loads from `load(path)` or `from_bytes(..)` (errors, never panics), stacks sets with `with_fallback` (searched in order), and has typed getters (`string`, `image`, `icon`, `file`, `menu`, `alert`, `form`) plus `find::<Id>(name)`. `Engine::set_resources` / `clear_resources` / `resources()` / `load_resource_form(FormId)` and `Ui::resources()`; emits `ResourcesLoaded` and `ResourcesFreed`. Images are shared `ImageHandle`s with a texture cache key. Not done: widget properties that reference resource IDs (needs a form-format extension) and the backend upload of image bytes (the painter draws images by path). Docs: `pushrod-docs/docs/forms/resources.md`, `examples/resources.rs`.

**Acceptance Criteria.**

- Load from a file and from embedded bytes; same results
- Every kind retrievable by typed ID; wrong-kind IDs fail to compile
- Stacked sets resolve in order; an application set overrides a library set
- Images upload once and are shared by every widget that uses them
- Malformed files return an error, never panic

**Parallelism / Dependencies.** Parallelizable. Requires 6.3 (#62), 6.4 (#63), 6.11 (#154), 1.25 (#138).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/resources.md` ("Resources", Forms, new). Guides: update the guide or concept page covering: a new Resources page (loading, embedding, getting by ID). Rustdoc: `Resources`, typed getters, `ImageHandle`, `IconHandle`. Examples: `examples/resources.rs`. Screenshots: n/a.

### 6.11 (#154): Resource kinds: strings, images, icons, files, menus, and alerts

**Status:** done (#154). `pushrod::form::resources`: `FormFile::resources` holds a `ResourceTable` per kind (strings, images, icons, files, menus, alerts); each entry has a stable ID (from 1, never reused or renumbered, the next ID is saved) and a unique name. Stored as an optional tag-length-value resource section (64-byte header; a file without resources keeps the 56-byte header), so readers skip unknown tables and menu item kinds. Icons refer to image IDs and alerts to string IDs. Format-only, so no engine event. Docs: `docs/FORM_FORMAT.md`, `pushrod-docs/docs/forms/form-file-format.md`.

**Problem Statement.** Forms reference text, pictures, and icons, and applications ship other data (license text, templates, sample files). Keeping them in the same resource file, under IDs, keeps the application self-contained and lets Chassis edit them in one place.

**Solution / Scope.** Add tables to the format (6.3 (#62)), each entry with a stable numeric ID and a name:

- **Strings:** UTF-8 text, for labels, messages, and localization later (one table per language is a future extension).
- **Images:** PNG data, decoded on first use.
- **Icons:** an image plus optional mask, optional selected-state image, and a caption, the modern counterpart of an AES icon block. Drawn flat by the Icon widget (2.8 (#34)).
- **Files:** named, opaque byte blobs with a MIME type, for anything else the application needs.
- **Menus:** menu bars and context menus (items, separators, shortcuts, action names, 6.8 (#67)).
- **Alerts:** an alert's kind, title, message string, and button strings, shown with one call (2.9 (#35)).

IDs are assigned once and never renumbered when other resources are added or removed (unlike classic resource editors that renumbered objects), so code and saved settings that use an ID stay valid. Unknown tables are skipped by older readers (tag-length-value, as for properties).

**Acceptance Criteria.**

- Round trip (write, read) for every kind
- IDs stay stable when resources are added, removed, or reordered
- Older readers skip unknown kinds
- `docs/FORM_FORMAT.md` documents every table

**Parallelism / Dependencies.** Parallelizable. Requires 6.3 (#62).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/form-file-format.md` ("Form file format", Forms, update). Guides: update the guide or concept page covering: Form file format (resource kinds), Resources. Rustdoc: format tables. Examples: n/a. Screenshots: n/a.

### 6.12 (#155): Typed resource IDs: generated constants per resource kind

**Status:** done (#155). `pushrod::resource` holds the ID newtypes `FormId`, `StringId`, `ImageId`, `IconId`, `FileId`, `MenuId`, `AlertId` (and re-exports `FormIndex`); using one kind as another does not compile. `generate_ids` / `write_ids` / `pushrod-form-ids` now also write a `forms` module (`FormId`, position in the file from 1), and a `strings`, `images`, `icons`, `files`, `menus`, or `alerts` module for each non-empty resource table. A form cannot be named like one of those modules. Deterministic and rustfmt-clean; no engine event (offline build step). The `form` example uses `forms::MAIN` and `strings::GREETING`. Docs: `pushrod-docs/docs/forms/generate-id-constants-from-a-form-file.md`.

**Problem Statement.** Numbers in code are unreadable and fragile. The resource editor should produce named constants, and the type system should stop an ID of one kind being used as another.

**Solution / Scope.** ID newtypes `FormId`, `StringId`, `ImageId`, `IconId`, `FileId`, `MenuId`, `AlertId` (and `FormIndex` for widgets inside a form). Code generation (extending 6.6 (#65), for `build.rs` or the CLI) writes one module per kind and one per form:

```rust
pub mod forms { pub const CONTACT_DIALOG: FormId = FormId(1); }
pub mod contact_dialog { pub const OK_BUTTON: FormIndex = FormIndex(7); }
pub mod strings { pub const SAVE_FAILED: StringId = StringId(3); }
pub mod images { pub const LOGO: ImageId = ImageId(1); }
pub mod files { pub const LICENSE: FileId = FileId(1); }
```

Names come from the resource file's symbol table (converted to `SCREAMING_SNAKE_CASE`). Output is deterministic, so regenerating doesn't churn version control.

**Acceptance Criteria.**

- Constants generated for every kind and every named widget
- Passing an ID of the wrong kind is a compile error
- Generated output identical across runs

**Parallelism / Dependencies.** Parallelizable. Requires 6.6 (#65), 6.11 (#154).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/generate-id-constants-from-a-form-file.md` ("Generate ID constants from a form file", Forms, update). Guides: update the guide or concept page covering: Generate ID constants, Resources. Rustdoc: ID types, generated modules. Examples: examples use generated IDs. Screenshots: n/a.

### 6.13 (#156): Event metadata in the widget registry

**Problem Statement.** Chassis lists every event a widget supports (right-click menu, inspector Events tab) and creates handler stubs with the right parameters. The registry (6.1 (#60)) only knows how to construct widgets, not what they emit.

**Solution / Scope.** Registry entries gain `events: &'static [EventInfo]`: name, one-line description, payload fields with types, whether it is the default event, and the callback registration it maps to (`on_click`, `on_toggle`, ...). Shared events (focus, pointer, key) come from the core; each widget adds its own (`Clicked`, `Toggled`, `TextChanged`). Widget libraries declare theirs the same way (1.22 (#131)). A test checks every standard widget's declared events against the events it actually emits.

**Acceptance Criteria.**

- [x] Every standard widget declares its events and default event
- [x] Declared events match emitted events (test)
- [x] Third-party widget libraries can declare theirs

**Parallelism / Dependencies.** Parallelizable. Requires 6.1 (#60), 9.1 (#93).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/forms/widget-registry-and-factory.md` ("Widget registry and factory", Forms, update). Guides: update the guide or concept page covering: Widget registry (events section). Rustdoc: `EventInfo`. Examples: n/a. Screenshots: n/a.

**Status:** done (#156). `EventInfo` and `PayloadField` are in `src/registry.rs`; `WidgetRegistry::register_with_events` declares a widget's own events, `events`, `all_events` (own, then the core's `SHARED_EVENTS`), and `default_event` read them. `pushrod_widgets::register` declares `Clicked` (button, glyph button), `Toggled` (check box, radio button), `ValueChanged` and `EditingFinished` (slider), and `TextChanged` and `EditingFinished` (text field). Widgets with no events of their own (text, labels, group box, progress bar, separator, frame, panel) and the display-only image declare none. The test is `declared_events_match_the_events_a_widget_emits` in `pushrod-widgets/tests/registry.rs`.

### 6.14 (#466): Form validation: field errors, an error summary, and OK only when the form is valid

**Status:** done (#466). `pushrod::form::validation` (`Validator`, `FormValidation`, `When`), `Engine::set_validation`, `WidgetCache::validate_form`, `pushrod_widgets::validation_summary::ValidationSummary`, the text field's error marks, `Color::ERROR`, form file property tags 4 and 5, and the `ValidationChanged` and `ValidationFailed` engine events.

**Problem Statement.** Each text field can check its own input (2.6), but nothing ties a form together: there is no standard way to mark a field as wrong, explain why, list every problem, or keep OK from closing a dialog with bad data. Every application reinvents it, differently.

**Solution / Scope.**

- **Validators** attach to any widget with a value: `Required`, `Length(min, max)`, `Pattern(regex)`, `Range(min, max)`, `Matches(other_field)`, and `Custom(fn)`, each with a message (from a string resource, so it can be translated, 1.33 (#468)).
- **When to check:** `on_leave` (default: not while the user is still typing), `on_change`, or `on_submit`, per form, overridable per field.
- **Marking a field:** a 2-pixel error outline around the edit box in the error color (a new palette entry, dark red by default, replaceable by themes) and the message below the field in small text, as in the mockup. Accessibility: the field's description includes the message.
- **`ValidationSummary` widget:** a box listing every current error; clicking one focuses its field. Optional.
- **Dialogs (6.7 (#66)):** the default button (OK) is disabled while the form is invalid (setting: `disable_default_when_invalid`, default on), or, with the setting off, pressing it runs `on_submit` checks, shows the summary, focuses the first invalid field, and keeps the dialog open.
- **Form files:** validators are stored with the form (6.3) so Chassis can edit them in the inspector.
- **Events:** `ValidationChanged { id, valid, message }` and `ValidationFailed { count }`.

**Acceptance Criteria.**

- Leaving an invalid field marks it and shows its message; typing doesn't
- The summary lists every error; clicking one focuses its field
- OK stays disabled until the form is valid; with the setting off, OK shows the summary and keeps the dialog open
- All six validator kinds work, with translatable messages
- Validators round-trip through form files
- Screen readers hear the error message on the field
- Golden images for each mockup frame

**Parallelism / Dependencies.** Parallelizable. Requires 2.6 (#32), 6.7 (#66), 5.7 (#118), and 6.3 (#62).

**Technical Stack.** Rust, Pushrod, `regex`

**Documentation.** Add `pushrod-docs/docs/concepts/validation.md` ("Form validation", in **Concepts**)


### 6.15 (#977): A custom check with no function must not pass

**Status:** done (#977). `Rule::accepts` refuses every value for a custom check with no function; `Engine::register_check` and `form::loader::load_with_checks` bind checks before loading and fail naming each one still missing; the form's first check reports the rest as `EngineEvent::Error`; Chassis's generated wiring binds each check to a `check_<name>` function, and Save adds a stub for a new one. Unbound actions stay as they are: a widget with no action does nothing, which is safe.

**Problem Statement.** A form file stores a custom check by name, and the program gives it a function after loading (`FormValidation::bind_custom`). When nobody does, or the name is misspelled, **every value passes**: `Rule::accepts` answers `true` for a check with no function, and a test expects it. A forgotten password check accepts any password, and nothing says so.

**Solution / Scope.** From [decision 1](decisions/0001-the-form-describes-rust-decides.md):

- In Chassis, the generated code connects each named check to a function, so a missing one doesn't compile. A new custom check gets a function to fill in, the way an event gets a handler.
- In Pushrod, a check with no function never passes. A way to give the functions before the form is loaded, and an error from loading that names every check still missing.
- For programs that load first and connect afterwards, as today: the form's first check reports the missing names as an engine error, the field shows that its check is missing, and OK stays off.
- Decide the same for actions with nothing behind them (`unbound_actions()`), which are listed today but not reported. Write the reason if they stay as they are.
- This changes what a published function does. Say so in the changelog, with what to do about it.

**Acceptance Criteria.**

- A custom check with no function never accepts a value
- The error names the form, the field and the check
- In Chassis, a missing function stops the build
- The test `custom_runs_the_function_and_unbound_accepts` expects the opposite, and a form file saved by 1.0 still loads

**Parallelism / Dependencies.** Not parallelizable. Builds on 6.14 (#466).

**Technical Stack.** Rust, Pushrod, Chassis

**Documentation.** The form validation page, `docs/FORM_FORMAT.md`, and a changelog entry.

### 6.16 (#989): First deprecation: missing_check_message, and a check that every deprecation has a date

**Problem Statement.** `missing_check_message` became public in 1.0.82, and only the core calls it. It is also Pushrod's first deprecation, and nothing checks that a deprecation says when it ends.

**Solution / Scope.** From [decision 4](decisions/0004-deprecate-wait-six-months-remove.md): deprecate the function, with the date, and use a `pub(crate)` one in the core. `scripts/check_deprecations.py` fails when a deprecation in a published crate has no version, no reason or replacement, or no date at least six months away, and lists those whose date has passed.

**Acceptance Criteria.**

- A program that calls the function still compiles, with a warning that names the date
- A deprecation without a date, or with one that is too near, fails CI
- Forms show the same text as before

**Parallelism / Dependencies.** Parallelizable. Builds on 6.15 (#977).

**Technical Stack.** Rust, Python

**Documentation.** The CI page and a changelog entry.

## Epic 7: Quality, documentation, and release (#17)

CI, golden-image tests, a widget gallery, a guide for writing widgets, a changelog, and the crates.io release.

**Problem.** There is no CI or automated rendering check, and the crates.io release is out of date (#1, #8). Cargo.toml's repository and documentation URLs point at the old `pushrod-widgets` crate.

**Scope.** Add CI with SDL2 and Xvfb, golden-image tests, a gallery example, a widget-authoring guide, a changelog, and publish to crates.io.

**Dependencies.** CI (7.1 (#69)) first, in parallel with 9.1 (#93). The release (7.5 (#73)) is last.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 7.3 (#71) | Widget gallery example | One window showing every widget and state. | `documentation`, `enhancement`, `good first issue`, `mvp`, `parallelizable`, `size/S` | Y | v0.1 | S | `pushrod-sdl2/examples/gallery.rs (new)` |
| 7.11 (#454) | Texture lifetime safety: leak soak test, AddressSanitizer, and documented unsafe | A texture leak soak test, an AddressSanitizer job, documented `unsafe`, and no `unsafe` in the widget crates. | `ci`, `quality`, `reliability`, `rendering`, `size/M` | Y | N | M | `pushrod-sdl2`, `.github/workflows/ci.yml` |
| 7.12 (#455) | Logging through the `log` facade: no stray prints, no silently dropped errors | The `log` facade, no prints in library code, and no silently dropped errors. | `core`, `quality`, `reliability`, `size/S` | Y | N | S | all library crates |
| 7.13 (#456) | Panic boundaries: no unwinding across FFI, and a written panic policy | No application panic can unwind across a C or Objective-C call; a written panic policy. | `core`, `macos`, `platform`, `quality`, `reliability`, `size/S` | Y | N | S | `pushrod-sdl2`, `pushrod-docs` |
| 7.14 (#459) | CI: build and test every optional feature, and minimal dependency versions | CI tests each optional feature and combination, minimal dependency versions, and the docs.rs build. | `build`, `ci`, `quality`, `size/S` | Y | N | S | `.github/workflows/ci.yml` |
| 7.15 (#460) | Run the core crate's tests under Miri | The core crate's tests run under Miri in CI. | `ci`, `quality`, `reliability`, `size/S` | Y | N | S | `.github/workflows/ci.yml`, `src/` |
| 7.16 (#461) | Fuzz and property tests for form files, resources, masks, validators, and text editing | Fuzz targets for form files, resources, masks, and validators, and property tests for text editing. | `forms`, `quality`, `reliability`, `size/M`, `text` | Y | N | M | `fuzz/` (new), `pushrod-widgets/tests/` |
| 7.17 (#462) | Security policy and supply chain: SECURITY.md, cargo-deny, and Dependabot | `SECURITY.md`, `cargo-deny`, and Dependabot. | `ci`, `documentation`, `quality`, `release`, `size/S` | Y | N | S | `SECURITY.md` (new), `deny.toml` (new), `.github/` |
| 7.18 (#485) | API freeze review for 1.0: backend trait, form format promise, and semver checks | One review of the public API and the form format before the 1.0 tag, so planned 1.x work is additive; `cargo semver-checks` in CI. | `architecture`, `quality`, `release`, `size/M` | N | 1.0 | M | `src/`, `pushrod-widgets`, `pushrod-sdl2`, `docs/FORM_FORMAT.md` |

### 7.1 (#69): CI: build, test, clippy, fmt, doc with SDL2

**Status:** done (#69).

**Problem Statement.** There is no CI.

**Solution / Scope.** **Done in #133:** GitHub Actions running `cargo fmt --check`, `clippy -D warnings`, tests, and rustdoc with `-D warnings` on Ubuntu with Rust 1.100.0 (the minimum supported version) and latest stable, plus a sample-data check for e-mail addresses outside example.com/.org/.net. **Remaining:** macOS and Windows runners; extend the sample-data check to home-directory paths containing user names; keep `rust-version` at the latest stable Rust as new releases ship.

**Acceptance Criteria.**

- Runs on PRs and main
- Fails on warnings, formatting, or tests
- README badge
- Sample-data check flags real-looking e-mail addresses and user home paths

**Parallelism / Dependencies.** Parallelizable. Independent; do first.

**Technical Stack.** GitHub Actions

**Documentation.** Docusaurus page: `pushrod-docs/docs/contributing/ci.md` ("CI", Contributing, new). Guides: CI badge. Rustdoc: n/a. Examples: n/a. Screenshots: n/a.

### 7.2 (#70): Golden-image rendering tests

**Status:** done (#70). `pushrod-sdl2/tests/visual.rs` paints every widget in each visual state with SDL's software renderer (dummy video driver, or Xvfb in CI), reads the pixels, and compares them with `pushrod-sdl2/tests/golden/*.png` (3 per channel, 0.2% of pixels); `UPDATE_GOLDEN=1` regenerates; mismatches write actual, expected, and diff PNGs to `target/golden-diff`, which CI uploads. The harness lives in the SDL backend crate because the core crate has no SDL dependency.

**Problem Statement.** Rendering was verified by hand in PR #10; it should be automatic.

**Solution / Scope.** Harness renders widgets under Xvfb with SDL's software renderer (tests only, for determinism; applications use the GPU), reads pixels, compares with `tests/golden/` with tolerance; `UPDATE_GOLDEN=1` regenerates; CI uploads diff images.

**Acceptance Criteria.**

- Goldens for every widget and state
- Runs in CI
- Diffs uploaded on failure

**Parallelism / Dependencies.** Not parallelizable. Requires 7.1 (#69).

**Technical Stack.** Rust, SDL2, Xvfb

**Documentation.** Docusaurus page: `pushrod-docs/docs/contributing/golden-image-rendering-tests.md` ("Golden-image rendering tests", Contributing, new). Guides: Testing section. Rustdoc: n/a. Examples: n/a. Screenshots: n/a.

### 7.3 (#71): Widget gallery example

**Problem Statement.** There is no single place to see every widget.

**Solution / Scope.** `pushrod-sdl2/examples/gallery.rs` with labeled tiles; each widget issue adds its tile; README screenshot comes from it. All sample data in the gallery is fictional (CONTRIBUTING.md).

**Status:** done (#71). `cargo run -p pushrod-sdl2 --example gallery`; `-- --screenshot <file.png>` saves the frame used in the README and docs.

**Acceptance Criteria.**

- Shows every merged widget
- README screenshot from it

**Parallelism / Dependencies.** Parallelizable. Requires PR #10.

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/intro.md` ("Introduction (gallery screenshot)", Introduction, update). Guides: Screenshot + run command. Rustdoc: n/a. Examples: This is the example. Screenshots: Gallery screenshot.

### 7.4 (#72): Guide: writing widgets and composites

**Status:** done (#72). [`docs/WRITING_WIDGETS.md`](WRITING_WIDGETS.md) maps the guide and its rules; the documentation site's *Creating widgets* page has a `rust checked` sample for every section (paint-only, events and callbacks, behavior and state, controllers, composites, custom events, testing with `Engine::dispatch` and `RecordingPainter`), compiled by `pushrod-doc-samples`. Linked from the README and the crate docs. The registry and properties chapter is filled in with 6.2 (#61) in v0.2.

**Problem Statement.** Extending Pushrod is the point of the redesign; it needs end-to-end docs.

**Solution / Scope.** Guide: paint-only widget, interactive widget with events and callbacks, behavior and state, input controllers (9.4 (#96)), composites, custom events, registry and properties, testing with `Engine::dispatch` and goldens. Includes the sample-data rule: fictional placeholders only, no real names or PII. Covers where code goes: shared behavior in the `pushrod` core, standard widgets in `pushrod-widgets`, and anything fancier in a separate widget library (1.22 (#131)).

**Acceptance Criteria.**

- Compiling examples for each section
- Linked from README and crate docs

**Parallelism / Dependencies.** Parallelizable. Requires 5.2 (#57), 9.4 (#96). Pairs with 6.2 (#61) (the registry and properties chapter is added in v0.2).

**Technical Stack.** Markdown, rustdoc

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/creating-widgets.md` ("Creating widgets", Guides, update). Guides: Link. Rustdoc: Crate docs link. Examples: n/a. Screenshots: n/a.

### 7.5 (#73): Changelog, Cargo metadata, and crates.io release

**Status:** done (#73). All three crates are at 0.1.0 with `homepage` set to the documentation site and docs.rs metadata; `CHANGELOG.md` (Keep a Changelog) starts at #10; CI runs `scripts/check_release.py` and `cargo publish --workspace --dry-run` on every pull request; the Release workflow publishes on a `v*` tag with `CARGO_REGISTRY_TOKEN`. `cargo publish --workspace` uploads `pushrod`, `pushrod-widgets`, then `pushrod-sdl2` (its dev-dependency on the widgets sets the order). `pushrod-sdl2` is reserved by the first release; `pushrod-sdl3` waits for the SDL3 backend.

**Problem Statement.** #1 and #8 asked about crates.io; metadata points at the old crate; no changelog.

**Solution / Scope.** Fix URLs, add `CHANGELOG.md` starting with PR #10, choose a version above previously published ones, `cargo publish --dry-run` in CI, publish after the MVP. Publish the crates in dependency order (`pushrod`, `pushrod-sdl2`, `pushrod-widgets`) with matching versions. The names `pushrod` and `pushrod-widgets` already exist on crates.io: confirm ownership (`cargo owner --list`) before publishing, and reserve `pushrod-sdl2` and `pushrod-sdl3`. Publish v0.1 (dialog applications) and v0.2 (forms); v1.0 follows once the MVP has been used in real applications.

**Acceptance Criteria.**

- Metadata correct
- Changelog complete
- docs.rs builds

**Parallelism / Dependencies.** Not parallelizable. Requires all MVP issues.

**Technical Stack.** Cargo

**Documentation.** Docusaurus page: `pushrod-docs/docs/contributing/changelog-cargo-metadata-and-crates-io-release.md` ("Changelog, Cargo metadata, and crates.io release", Contributing, new). Guides: Install from crates.io. Rustdoc: docs.rs build. Examples: n/a. Screenshots: n/a.

### 7.6 (#114): Module boundaries and written specs with conformance tests

**Status:** done (#114). Specs for modules, widgets, events, painting, and forms are in `docs/specs/`; `tests/conformance/` holds 27 conformance tests that run in CI with `cargo test --workspace`. The engine and design layer are separated by crate (`pushrod` and `pushrod-widgets`) and, inside `pushrod`, by a rule that the engine modules never use `appearance`, enforced by `boundaries.rs`. The form file format is specified in `docs/FORM_FORMAT.md` (#62).

**Problem Statement.** Contributors (human or AI-assisted) work best against modules with clear boundaries and written contracts. Pushrod's contracts (what a widget must do, how events are routed, what a painter must provide, the form file format) live only in code and issue text.

**Solution / Scope.** Write short specs in `docs/specs/`: `widget.md` (core, paint, events, parts, properties), `events.md` (vocabulary, phases, masks, engine events, ordering guarantees), `paint.md` (Painter trait and cache policy), `forms.md` (links to the form format). Keep the engine (tree, events, invalidation, paint API) separate from the design layer (widget defaults, appearance, theme) in both docs and module layout. Add conformance tests in `tests/conformance/` that check each guarantee (event order, propagation, mask filtering, engine-event emission) so alternative widgets and backends can prove compliance. Specs and conformance tests use fictional sample data only.

**Acceptance Criteria.**

- Specs for widget, events, paint, and forms
- Engine and design layer separated in module layout
- Conformance tests for each stated guarantee run in CI

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 (#93), 7.1 (#69).

**Technical Stack.** Markdown, Rust tests

**Documentation.** Docusaurus page: `pushrod-docs/docs/contributing/specs.md` ("Specifications", Contributing, new). Guides: Contributing section links the specs. Rustdoc: Links from crate docs. Examples: n/a. Screenshots: n/a.

**Sources.** [Raph Levien, "Advice for the Next 100 Rust GUIs" (Linebender blog, 2026)](https://linebender.org/blog/next-100-guis/)

### 7.7 (#115): Performance benchmarks and budgets

**Status:** done (#115). `pushrod-sdl2/benches/performance.rs` (built-in timing, headless; the text benchmark uses SDL's dummy driver) measures event dispatch, interactive and full gallery frames, text atlas warm-up and cached layout, form load, and texture bytes per widget; `scripts/check_benchmarks.py` adds the gallery's release size and compares with `benches/baseline.json` (per platform): a budget over 10% fails, a timing over 2.5x warns. The CI `benchmarks` job runs it and uploads the results; the README has a Performance section with the numbers and the low-end target. The Linux baseline is recorded from the first CI artifact.

**Problem Statement.** Pushrod's premise is small and fast, but nothing measures it, so regressions go unnoticed.

**Solution / Scope.** Benchmarks (headless where possible): event dispatch throughput, frame time for the gallery under interaction, text layout and atlas warm-up, form load time, texture memory per widget, and binary size. Record a baseline; CI flags regressions beyond a tolerance. Publish numbers in the README, including a low-end target.

**Acceptance Criteria.**

- Benchmarks run in CI with a stored baseline
- Regressions beyond tolerance fail or warn
- README shows current numbers

**Parallelism / Dependencies.** Parallelizable. Requires 7.1 (#69).

**Technical Stack.** Rust (criterion or built-in timing), GitHub Actions

**Documentation.** Docusaurus page: `pushrod-docs/docs/contributing/performance-benchmarks-and-budgets.md` ("Performance benchmarks and budgets", Contributing, new). Guides: 'Performance' section with numbers. Rustdoc: n/a. Examples: n/a. Screenshots: n/a.

**Sources.** [Raph Levien, "Advice for the Next 100 Rust GUIs" (Linebender blog, 2026)](https://linebender.org/blog/next-100-guis/)

### 7.8 (#122): Documentation site: build pushrod-docs in CI and publish it

**Status:** done (#122).

**Problem Statement.** The `pushrod-docs` Docusaurus site exists, but nothing builds it automatically, so broken links or stale pages could merge, and it isn't published anywhere.

**Solution / Scope.** **Done in #133:** `npm ci && npm run build` in `pushrod-docs` on every PR. **Remaining:** deploy `main` to GitHub Pages at `/rust-pushrod/`. Publish rustdoc output alongside it (`/rust-pushrod/api/`) and link it from the navbar. Add a check that every widget module in `src/` has a page in `pushrod-docs/docs/widgets/`, and that code samples marked as checked compile (a doc-sample test crate).

**Acceptance Criteria.**

- PRs fail when the docs build fails
- `main` deploys to GitHub Pages
- API reference published and linked
- Missing widget pages are reported
- Checked code samples compile in CI

**Parallelism / Dependencies.** Parallelizable. Requires 7.1 (#69).

**Technical Stack.** GitHub Actions, Node (Docusaurus), rustdoc

**Documentation.** Docusaurus page: `pushrod-docs/docs/writing-documentation.md` ("Writing documentation", Writing documentation, update). Guides: Writing documentation page: how CI checks docs. Rustdoc: API reference linked from the site. Examples: n/a. Screenshots: n/a.

### 7.9 (#139): Easy installation: bundled SDL, static linking, and platform guides

**Status:** done (#139). The CI `bundled` job builds `pushrod-sdl2` with `bundled` on macOS and Windows (with `CMAKE_POLICY_VERSION_MINIMUM=3.5` for CMake 4). `bundled` with `static-link` doesn't link: `sdl2-sys` 0.38 then links no SDL2_ttf or SDL2_image, which the docs note. `getting-started/installation.md` is the overview and feature table; `installation-linux.md`, `installation-macos.md`, and `installation-windows.md` are step-by-step guides with a check and troubleshooting. `bundled` is still not self-contained: SDL2_ttf and SDL2_image come from the system (and load a system SDL2), so a follow-up must replace them (swash text, Rust image decoding) before the third criterion holds.

**Problem Statement.** Installing the SDL2, SDL2_ttf, and SDL2_image system libraries is the biggest hurdle for new users, especially on Windows and macOS.

**Solution / Scope.** **Done in #133:** `bundled` and `static-link` features passed through to `sdl2`, and documented. `bundled` builds SDL2 only; SDL2_ttf and SDL2_image still come from the system. **Remaining:** a CI job that builds with `bundled` on macOS and Windows; step-by-step installation pages per platform; after 10.6 (#134), the features live on the backend crate, and once text and images no longer need SDL2_ttf/SDL2_image (10.6 (#134)), `bundled` produces a fully self-contained build.

**Acceptance Criteria.**

- CI builds with `bundled` on macOS and Windows
- Installation pages for Linux, macOS, and Windows tested from a clean machine
- With 10.6 (#134) complete, `bundled` needs no system libraries

**Parallelism / Dependencies.** Parallelizable. Requires 7.1 (#69).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/getting-started/installation.md` ("Installation", Getting started, update). Guides: update the guide or concept page covering: installation. Rustdoc: feature flags. Examples: n/a. Screenshots: n/a.

### 7.10 (#140): Reference application: a real app built only with Pushrod

**Status:** done for v0.1 (#140). `cargo run -p pushrod-sdl2 --example contacts` (in `pushrod-sdl2/examples/contacts/`, next to the other runnable examples, because `pushrod-widgets` has no backend): a contact-card editor built in code with a scrolling `Container` list, validated text fields, radio buttons, check boxes, a slider, default and cancel buttons, a delete alert, Tab access to every control, a resizable layout, and high-DPI drawing. `tests/contacts.rs` drives it from the keyboard headlessly and compares its four main screens with golden images in the CI `golden` job. The v0.2 criterion, loading the same window from a form file, waits for the form loader, 6.4 (#63).

**Problem Statement.** The gallery shows widgets one at a time. Problems with focus, layout, dialogs, resizing, and API ergonomics only show up when widgets are combined into a real application.

**Solution / Scope.** A contact-card editor with fictional data (Jane Doe, jane.doe@example.com, Anytown): a scrollable list of contacts in a Container, text fields with validation, check boxes and radio buttons, a slider, default and cancel buttons, an alert to confirm deletion, keyboard navigation, window resizing with layouts, and high-DPI rendering. Each MVP stage updates it: v0.1 builds its window in code; v0.2 loads the same window from a form file. Golden-image tests cover its main screens. Every friction found while building it is filed as an issue.

**Acceptance Criteria.**

- Runs on Linux, macOS, and Windows
- Fully usable with the keyboard alone
- v0.2 version loads its window from a form file
- Golden images in CI

**Parallelism / Dependencies.** Parallelizable. Requires 2.6 (#32), 2.9 (#35), 5.3 (#58), 5.6 (#117), 1.10 (#25).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/reference-application.md` ("Reference application", Guides, new). Guides: update the guide or concept page covering: a new Reference application tutorial that walks through it. Rustdoc: n/a. Examples: the app itself. Screenshots: Screenshots of its main screens.

### 7.11 (#454): Texture lifetime safety: leak soak test, AddressSanitizer, and documented unsafe

**Status.** Done. Each texture holder reports `texture_count()` and `Backend::live_textures()` adds them up; the texture ledger (`pushrod_sdl2::ledger`) counts every texture created and not yet freed; the soak test is `pushrod-sdl2/tests/soak.rs`; the CI jobs are the soak step of the golden-image job and the AddressSanitizer job. Docs: `pushrod-docs/docs/contributing/memory-and-safety.md`. Making the AddressSanitizer job required for merging is a branch-protection setting, pending.

**Problem Statement.** `pushrod-sdl2` uses the `sdl2` crate's `unsafe_textures` feature: textures are not freed when dropped, and Pushrod frees them by hand (`TextureStore`, `compositor::destroy_all`, `Sdl2Painter`). That is fast, but a missed `destroy` is a GPU memory leak and an extra one is a use-after-free, and nothing tests for either. Of the 22 `unsafe` sites in `pushrod-sdl2`, only 9 have a `SAFETY` comment. `pushrod-widgets` and `pushrod-extra-widgets` have no `unsafe` at all, but nothing stops it from being added.

**Solution / Scope.**

- **Live texture count.** `TextureStore`, the compositor, the font cache, and the image cache each report how many textures they hold, and a test-only `Backend::live_textures()` adds them up.
- **Soak test** (`pushrod-sdl2/tests/soak.rs`, under Xvfb in CI). For 5,000 iterations:
  - add and remove widgets and dialogs;
  - resize widgets and the window;
  - change fonts and scale factors;
  - open and close menus and popovers.
  - simulate render-target and device resets (#452).

  Afterwards the live texture count is back at its baseline.
- **AddressSanitizer job** in CI (nightly, `-Zsanitizer=address`, Linux) running the SDL tests and the soak test.
- **Documented `unsafe`:** a `// SAFETY:` comment on every `unsafe` block in `pushrod-sdl2`, enforced with `#[warn(clippy::undocumented_unsafe_blocks)]`.
- **No `unsafe` in the widget crates:** add `#[forbid(unsafe_code)]` to `pushrod-widgets` and `pushrod-extra-widgets`. For the core crate's one `unsafe` (in `form/codegen.rs`), document it or remove it, then add `#[deny(unsafe_code)]` with a single allowed site.

**Acceptance Criteria.**

- The soak test passes, with the texture count back at baseline, and runs in CI.
- The AddressSanitizer job passes and is required for merging.
- `clippy::undocumented_unsafe_blocks` is clean.
- Both widget crates `forbid(unsafe_code)`.
- Deliberately skipping one `destroy` makes the soak test fail, which shows the test works; revert the change afterwards.

**Parallelism / Dependencies.** Parallelizable. 

**Technical Stack.** 

**Documentation.** Add an "Engineering: memory and safety" page under the contributor docs in `pushrod-docs/docs/` that explains `unsafe_textures`, the soak test, and the sanitizer job.


### 7.12 (#455): Logging through the `log` facade: no stray prints, no silently dropped errors

**Status.** Done.

**Problem Statement.** - **A stray debug print.** `pushrod-sdl2/src/texture.rs` still prints a `[create_or_resize_texture]` line with `eprintln!` every time it creates a texture. A library should never write to the console on its own.
- **Dropped errors.** `pushrod-sdl2/src/backend.rs` discards four results (`push_custom_event`, `set_size`, the painter's `take_errors`, and `set_clipboard_text`), and `drawable.rs` discards one. When these fail, nobody finds out.
- **No log output.** There is no logging facade, so an application can't see what Pushrod is doing when something goes wrong in the field.

**Solution / Scope.**

- **Add the `log` crate** (a facade: it prints nothing unless the application installs a logger) to `pushrod`, `pushrod-widgets`, `pushrod-sdl2`, and `pushrod-extra-widgets`.
- **Remove every `eprintln!` and `println!`** from library code. Only the `pushrod-form-ids` binary may print.
- **Handle each discarded result:**
  - return it where the caller can act on it;
  - otherwise log it with `log::warn!` and a `[module::function]` prefix, matching the existing message style.
  - The painter's errors (`take_errors`) are logged at `warn`.
- **Log levels:**
  - `debug` for texture creation, font loading, and backend start;
  - `trace` for per-frame details;
  - `info` only for start and stop.
- **Guard the rule:** a CI check (a small script or `clippy::print_stdout` and `clippy::print_stderr` set to deny in the library crates) keeps prints out.

**Acceptance Criteria.**

- Running the Showcase without a logger prints nothing to stdout or stderr.
- With `env_logger` installed in the Showcase, `RUST_LOG=pushrod=debug` shows texture and font activity.
- No `let _ =` or `.ok();` on a `Result` remains in library code without a comment explaining why it is safe to ignore.
- `clippy::print_stdout` and `clippy::print_stderr` are denied in the library crates.

**Parallelism / Dependencies.** Parallelizable. 

**Technical Stack.** 

**Documentation.** Add a "Logging" section to the troubleshooting or backends page in `pushrod-docs/docs/`: install a logger, then filter by target.


### 7.13 (#456): Panic boundaries: no unwinding across FFI, and a written panic policy

**Status.** Done.

**Problem Statement.** Applications run their own code inside Pushrod callbacks (`on_click`, `on_text_change`, event filters, timers). A panic there unwinds through Pushrod's frames, which is normal Rust behavior. But if any of those frames are inside an `extern "C"` call, unwinding is undefined behavior and, since Rust 1.81, aborts the process. The candidates:

- the Objective-C message sends in `pushrod-sdl2/src/drawable.rs` (macOS);
- any SDL callback Pushrod registers (event watches, hints, timers).

Nothing documents what happens when an application's code panics, or which Pushrod methods panic (`WidgetCache::add_child` and composite part names do, and both have `try_` versions).

**Solution / Scope.**

- **Audit every FFI boundary** in `pushrod-sdl2` where Rust code can be called back from C or Objective-C. Make sure no application callback runs inside one. If one must, wrap it in `catch_unwind`, store the panic, and resume it with `resume_unwind` once control is back in Rust.
- **A test** with a callback that panics during each kind of dispatch: the panic reaches the application's `run` call as a normal panic, not an abort, on Linux and macOS.
- **The panic policy page:**
  - application panics propagate out of `run`;
  - Pushrod methods that panic are listed, each with its `try_` alternative;
  - state after a caught panic is not guaranteed.
- **The `clippy::missing_panics_doc` lint** stays on, and every public panicking method links its `try_` version.

**Acceptance Criteria.**

- An audit table of every FFI callback site, and how each is protected, is in the PR body.
- Panic tests pass on Linux and macOS in CI.
- The policy page is published, and every panicking public method links its `try_` alternative.

**Parallelism / Dependencies.** Parallelizable. 

**Technical Stack.** 

**Documentation.** Add `pushrod-docs/docs/guides/errors-and-panics.md` with the panic policy and the list of panicking methods.


### 7.14 (#459): CI: build and test every optional feature, and minimal dependency versions

**Problem Statement.** CI builds and tests only the default features. The optional ones never get tested on their own:

- `parley` (with `swash`), the alternative text engine, which docs.rs documents;
- `accesskit`;
- `pushrod-sdl2`'s `bundled`, which is only built.

A change can break a feature, or a combination of features, without CI noticing. The `Cargo.toml` version requirements are also never tested at their lower bounds, so a published crate can claim to work with a dependency version it doesn't actually build with.

**Solution / Scope.**

- **Every feature, alone and together.** Add `cargo hack --each-feature --no-dev-deps check` and `cargo hack --feature-powerset --depth 2 test` for `pushrod`, `pushrod-widgets`, and `pushrod-sdl2` on Linux.
- **Minimal versions:** a `cargo +nightly update -Z minimal-versions && cargo check --workspace` job. Raise any version requirement that turns out to be too low.
- **docs.rs:** build the docs with the docs.rs feature set (`--features parley`) and `RUSTDOCFLAGS=--cfg docsrs`.

**Acceptance Criteria.**

- The feature jobs pass and are required for merging.
- The minimal-versions job passes, with any raised requirements noted in the CHANGELOG.
- The docs build with docs.rs's settings passes.

**Parallelism / Dependencies.** Parallelizable. 

**Technical Stack.** 

**Documentation.** Add a "Features" table (what each optional feature does and costs) to the installation page in `pushrod-docs/docs/`.


### 7.15 (#460): Run the core crate's tests under Miri

**Problem Statement.** The core `pushrod` crate doesn't depend on SDL. Its widget cache, geometry, undo stack, layout, form reader and writer, and resource sets are pure Rust, and its tests could run under Miri, which detects undefined behavior and memory errors that ordinary tests miss. Nothing runs Miri today.

**Solution / Scope.**

- **CI job:** `cargo +nightly miri test -p pushrod`, on Linux.
- **Skip what Miri can't run** (file I/O beyond what Miri supports, tests that are very slow under Miri) with `#[cfg_attr(miri, ignore)]`, each with a one-line reason.
- **The core crate's one `unsafe`** (`form/codegen.rs`) is covered by at least one test that runs under Miri.

**Acceptance Criteria.**

- The Miri job passes and is required for merging.
- Every Miri-ignored test has a reason, and fewer than 10% of the core tests are ignored.

**Parallelism / Dependencies.** Parallelizable. 

**Technical Stack.** 

**Documentation.** Mention the Miri job in the contributor guide's testing section in `pushrod-docs/docs/`.


### 7.16 (#461): Fuzz and property tests for form files, resources, masks, validators, and text editing

**Status:** done (#461). Four `cargo-fuzz` targets in `fuzz/` (`form_load`, `form_roundtrip`, `resource_set`, `mask_and_validate`), seeded by `fuzz/examples/seed_corpus.rs` and run for ten minutes each night by `.github/workflows/fuzz.yml`, which uploads crashing inputs. Text editing property tests in `pushrod-widgets/tests/text_field_properties.rs` (256 cases each). The reader limits decoded strings and properties to `MAX_DECODED_SIZE` (64 MiB), and a validated field now keeps to `max_length`, both with regression tests. Docs: `pushrod-docs/docs/contributing/fuzzing.md`.

**Problem Statement.** Pushrod reads form files and resource sets that applications ship and that Chassis writes, and its text field runs masks and validators on whatever the user types or pastes. The form format already enforces size limits (`FormError::TooLarge`), but no fuzzing or property testing shows that malformed input always produces an error rather than a panic, a hang, or a huge allocation.

**Solution / Scope.**

**`cargo-fuzz` targets** in `fuzz/`, each run for 10 minutes in a scheduled nightly CI job, with a corpus seeded from the test fixtures:
- `form_load`: bytes into the form reader (`src/form/loader.rs`, `format.rs`).
- `form_roundtrip`: load, write, and load again, with equal results.
- `resource_set`: resource sets and resource IDs.
- `mask_and_validate`: random mask templates and input, through the mask and validator code.

**Property tests** (`proptest`) for text editing: random sequences of typing, pasting, deleting, moving, and selecting on random Unicode text, with and without masks, `max_length`, and the password setting. Each step checks:
- the caret and selection are in range and on a cluster boundary (see #453);
- the text satisfies the mask and length;
- nothing panics.

**Limits:** document the reader's limits, and make sure a fuzz input can't allocate more than the documented maximum.

**Regressions:** every crash found gets a test.

**Acceptance Criteria.**

- Four fuzz targets build, and each runs 10 minutes without a crash.
- The nightly job uploads crashing inputs as artifacts.
- The text editing property tests run in normal `cargo test` with a fixed case count.
- Each crash found during this work is fixed and has a regression test.

**Parallelism / Dependencies.** Parallelizable. 

**Technical Stack.** 

**Documentation.** Add a "Fuzzing" section to the contributor guide's testing section in `pushrod-docs/docs/`.


### 7.17 (#462): Security policy and supply chain: SECURITY.md, cargo-deny, and Dependabot

**Problem Statement.** A public library needs a way to report vulnerabilities privately and checks on what it depends on. The repository has:
- no `SECURITY.md`;
- no license or advisory checking of dependencies;
- no automated dependency updates.

Pushrod is Apache-2.0 and ships the Open Sans font under the OFL, so dependency licenses matter.

**Solution / Scope.**

- **`SECURITY.md`:**
  - the supported versions (the latest 0.x minor);
  - how to report privately (GitHub private vulnerability reporting, with a fictional placeholder contact in examples);
  - the response time to expect;
  - how fixes are released.
- **`deny.toml` with `cargo-deny` in CI:**
  - `advisories` (RustSec): fail on vulnerabilities, warn on unmaintained crates;
  - `licenses`: allow Apache-2.0, MIT, BSD, Zlib, ISC, Unicode, and the OFL for the bundled font; fail on anything else;
  - `bans`: report duplicate versions;
  - `sources`: crates.io only.
- **`.github/dependabot.yml`:** weekly updates for Cargo, the GitHub Actions, and `pushrod-docs`'s npm packages, with grouped minor updates.
- **Repository settings:** turn on private vulnerability reporting (a step for the maintainer; list it in the PR).

**Acceptance Criteria.**

- `SECURITY.md` is in the repository root and linked from the README and the docs site.
- The `cargo-deny` job passes and is required for merging, with every exception commented in `deny.toml`.
- Dependabot opens its first update pull requests.

**Parallelism / Dependencies.** Parallelizable. 

**Technical Stack.** 

**Documentation.** Link `SECURITY.md` from the docs site's footer or about page in `pushrod-docs/`.


### 7.18 (#485): API freeze review for 1.0: backend trait, form format promise, and semver checks

**Problem Statement.** Pushrod 1.0 promises semantic versioning: nothing public may break until 2.0. Before the tag, the public API of `pushrod`, `pushrod-widgets` and `pushrod-sdl2`, and the form file format, need one deliberate review so that planned 1.x work can be added without breaking changes.

**Solution / Scope.**

- **Backend trait:** can grow only through methods with default implementations, so `pushrod-sdl3` (10.5 (#135)) arrives in a 1.x without breaking 1.0 backends or applications; no SDL types in the core or widget APIs.
- **Form file format:** version 1 is frozen at 1.0; 1.x may only add (records, properties or widget types that older loaders skip), never remove or change; larger changes wait for 2.0 with a converter from version 1. Written into `FORM_FORMAT.md` and tested against committed version-1 sample forms.
- **Planned 1.x additions:** confirm each can be added without breaking changes, or change the API now. This covers multiple windows (#82, shape in 1.36 (#484); its review is the "1.0 API review" table in [`docs/specs/windows.md`](specs/windows.md)), combo box (#53), spin box (#49), callback handles (#99), bindings (#98), right-to-left layout (#471) and theming (Epic 8).
- **Mechanics:** `#[non_exhaustive]` enums and option structs where they will grow, builders instead of public fields, sealed traits where outside implementations aren't supported, no unintended public dependency types, and `cargo semver-checks` in CI.
- **MSRV policy:** stays near the latest stable; raising it is allowed in a minor release.
- **Out of scope:** a `no_std` core (10.3 (#107)) is dropped.

**Acceptance Criteria.**

- A written review lists every public item changed for 1.0 and why
- The backend trait's growth rule is documented, and a test backend implements only the required methods
- `FORM_FORMAT.md` states the 1.x compatibility promise, and a test loads the committed version-1 sample forms
- `cargo semver-checks` runs in CI against the latest published version
- The MSRV policy is in the README and the docs site

**Parallelism / Dependencies.** Not parallelizable: last before the 1.0 tag. Requires 1.36 (#484), 6.9 (#68), 1.11 (#26), 7.16 (#461).

**Technical Stack.** Rust, `cargo semver-checks`

**Documentation.** A stability and versioning page in `pushrod-docs/` (semver, MSRV, form format promise).

## Epic 8: Theming and skins (distant future) (#18)

Placeholder: an optional theme layer for pushrod-widgets. Not scheduled; different looks can already be built as separate widget libraries (1.22).

**Problem.** Themes and skins are planned for the distant future. Pushrod's premise is small, simple, and easy to maintain.

**Scope.** Record the direction so today's work doesn't block it. Completely different looks don't need this epic: they belong in separate widget libraries that extend or replace pushrod-widgets (1.22 (#131)). This epic is only about letting pushrod-widgets itself take colors and metrics from a theme; all its drawing goes through the `paint` module, so a theme can be introduced there without changing widgets.

**Dependencies.** Not scheduled.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 8.1 (#74) | Theme for colors and metrics (future) | Move hard-coded colors and metrics into a theme; the default reproduces today's look. | `future`, `parallelizable`, `size/M`, `theming` | Y | N | M | `src/paint.rs`, `src/theme.rs (new)` |
| 8.2 (#75) | Skins: image-based widget rendering (future) | Let a skin replace paint with nine-slice images. | `future`, `parallelizable`, `size/L`, `theming` | Y | N | L | `src/theme.rs`, `src/paint.rs` |
| 8.3 (#470) | Follow system preferences: high contrast, reduced motion, text size, and dark mode | Follow the system's high contrast, reduced motion, text size, and (with theming) dark mode. | `enhancement`, `platform`, `size/M`, `theming`, `usability` | Y | N | M | `src/preferences.rs` (new), `pushrod-sdl2` |

### 8.1 (#74): Theme for colors and metrics (future)

**Status:** done (#74). `pushrod_widgets::theme` has `Theme` (colors for faces, text, borders, placeholders, secondary text, errors, surfaces, tab pages, dividers, separators, table grids, tooltips, message bars and links; `border_width`; `font`), `Theme::classic()` (the default, drawing exactly what the widgets drew before: the `pushrod-sdl2` widget and contacts goldens pass unchanged), and `set_theme`/`theme` for the current theme, kept per thread. Widgets copy their default colors and font from the theme when built and read it while painting; their own setters and `Widget::set_style` win. The core stays neutral: the pressed and selected inversion and the focus outline stay `paint`'s. Tests in `pushrod-widgets/tests/theme.rs`; Showcase: the **Themes** page. Docs: `pushrod-docs/docs/concepts/theme-for-colors-and-metrics.md`.

**Problem Statement.** Colors, borders, and fonts are hard-coded. Theming is planned for the distant future.

**Solution / Scope.** When scheduled: `Theme` passed to `paint`, with `Theme::classic()` pixel-identical to today's goldens. Until then, new widgets take colors from `paint` helpers, not literals. If theming adopts style rules, use a small curated subset designed for incremental evaluation rather than full CSS. The theme belongs to pushrod-widgets; the core stays neutral.

**Acceptance Criteria.**

- (Future) classic theme matches goldens

**Parallelism / Dependencies.** Parallelizable. Not scheduled. Requires 7.2 (#70).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/theme-for-colors-and-metrics.md` ("Theme for colors and metrics", Concepts, new). Guides: (Future). Rustdoc: (Future). Examples: n/a. Screenshots: n/a.

### 8.2 (#75): Skins: image-based widget rendering (future)

**Status:** done (#75). `pushrod::paint` has `NineSlice` (an image and four margins) and `nine_slice`, which draws it stretched to a rectangle through `Painter::image_part`, so the backend keeps one GPU texture per image. `pushrod_widgets::skin` has `Skin` (a picture per `SkinPart` and `SkinState`), carried by `Theme::skin`; a widget copies it from the theme when built. Parts: `Button` (`Button`, `GlyphButton`, `ImageButton`), `CheckBox`, `TextField`, `ProgressTrack` and `ProgressFill`; states: `Normal`, `Focused`, `Checked`, `Pressed`, `Disabled` (no hovered state: the core repaints on hover only when the style changes). A part or state without a picture, a picture that cannot be loaded, high contrast, and a background set with `Widget::set_style` all fall back to classic painting; the classic theme's skin is empty. Tests in `pushrod-widgets/tests/skin.rs`; Showcase: the **Skins** page, with the sample skin "Pebble" (`assets/skin/`, drawn by `scripts/generate_skin_images.py`). Docs: `pushrod-docs/docs/concepts/skins.md`.

**Problem Statement.** Skins are a long-term goal.

**Solution / Scope.** When scheduled: nine-slice GPU textures per widget kind and state, falling back to classic painting.

**Acceptance Criteria.**

- (Future) sample skin renders the gallery

**Parallelism / Dependencies.** Parallelizable. Not scheduled. Requires 8.1 (#74).

**Technical Stack.** Rust, SDL2_image

**Documentation.** Docusaurus page: `pushrod-docs/docs/concepts/skins.md` ("Skins", Concepts, new). Guides: (Future). Rustdoc: (Future). Examples: n/a. Screenshots: n/a.

### 8.3 (#470): Follow system preferences: high contrast, reduced motion, text size, and dark mode

**Status:** done (#470). `pushrod::preferences` has `Preferences` (the flags `HIGH_CONTRAST`, `REDUCED_MOTION`, `TEXT_SCALE`, `DARK`) and `SystemPreferences` (the reading). Backends read the system with `Backend::watch_system_preferences` when the run loop starts and deliver changes as `InputEvent::PreferencesChanged`; `pushrod-sdl2` reads `defaults` on macOS, `reg query` on Windows, and the XDG desktop portal through `gdbus` on Linux, again every 2 seconds on a thread of its own. `Engine::follow_preferences` (all by default) chooses what is applied, `Engine::set_system_preferences` applies a reading by hand, and `EngineEvent::PreferencesChanged { changed, preferences }` reports every change. High contrast draws every color black or white, gives `Widget::style()` a 2-pixel black border beneath the widget's own appearance, draws the focus outline solid, and (`Widget::is_high_contrast`) gives the check box a solid mark and the text field a 2-pixel border; reduced motion sets `Engine::set_reduced_motion`; the text scale multiplies every font size and lays every layout out again; dark is reported only until 8.1 (#74). Docs: `pushrod-docs/docs/guides/system-preferences.md`; Showcase: the **System Preferences** page.

**Problem Statement.** People set preferences in their operating system because they need them: higher contrast, less motion, larger text, a dark appearance. A Pushrod application ignores all of them today.

**Solution / Scope.**

- **Read the preferences** at start-up and when they change: high contrast, reduced motion, text scale, and light or dark appearance, using a small module per platform (Windows UI settings, macOS appearance and accessibility settings, the XDG desktop portal on Linux; SDL3's system theme where available, 10.5 (#135)).
- **Apply them, drawn by Pushrod:**
  - **High contrast:** borders become 2 pixels, colors pure black and white, and the focus outline solid (per the mockup), through per-state appearance (1.17 (#104)).
  - **Reduced motion:** turns on 1.34 (#469)'s reduced motion.
  - **Text scale:** multiplies font sizes (1.24 (#137)) and lays forms out again.
  - **Dark:** switches to a dark theme once theming exists (8.1 (#74)); until then, reported only.
- **Every preference can be ignored** by the application (`Engine::follow_preferences(Preferences::all())` by default; remove any).
- **Event:** `PreferencesChanged { .. }` (broadcast).

**Acceptance Criteria.**

- Turning on high contrast in the OS redraws the application with 2-pixel borders and pure black and white
- Reduced motion stops animations
- A larger system text size enlarges text and forms adjust
- Preferences are read on Linux, macOS, and Windows, and changes apply without restarting
- An application can opt out of each preference
- Dark mode is reported and applied once 8.1 exists

**Parallelism / Dependencies.** Parallelizable. Requires 1.17 (#104), 1.24 (#137), and 1.34 (#469). Dark mode waits for 8.1 (#74).

**Technical Stack.** Rust, Pushrod, platform settings APIs

**Documentation.** Add `pushrod-docs/docs/guides/system-preferences.md` ("System preferences", in **Guides**)


## Epic 9: Event model and callbacks (#79)

A modern event vocabulary, capture/bubble propagation, reusable input controllers, event filters, actions and shortcuts, property bindings, callback handles, and drag and drop.

**Problem.** PR #10 has three events (`BoundsChange`, `Clicked`, `SystemEvent`) delivered to a single widget, plus `on_click`/`on_event`. Modern toolkits show what a complete, easy-to-use event model needs: clear event names, propagation from the target widget up through its parents with a way to mark events handled (Qt, GTK), interception by filters (Qt), reusable input handlers (GTK event controllers), shared commands for menus, toolbars, and shortcuts (Qt actions), and bindings that keep two properties in sync (GTK).

**Scope.** Define Pushrod's event and callback vocabulary once (9.1 (#93)) and build propagation, controllers, filters, actions, bindings, callback handles, and drag and drop on top of it. All of it stays inside Pushrod's own run loop on top of SDL2.

**Dependencies.** 9.1 (#93) comes first of all: every other issue uses its names. Propagation (9.2 (#94)) and input controllers (9.4 (#96)) are MVP; filters, actions, bindings, callback handles, drag and drop, and cursors follow.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 9.2 (#94) | Event propagation: capture, target, and bubble phases with handled/ignored | Input events travel from the window down to the target widget and back up to its parents, and any widget can mark them handled. | `core`, `enhancement`, `events`, `mvp`, `size/M` | N | v0.1 | M | `src/cache.rs`, `src/widget.rs`, `src/event.rs` |
| 9.3 (#95) | Event filters: observe or intercept another widget's events | Install a filter that sees a widget's (or the whole application's) events first and can stop them. | `enhancement`, `events`, `parallelizable`, `size/S` | Y | N | S | `src/cache.rs`, `src/engine.rs` |
| 9.4 (#96) | Reusable input controllers: click, drag, scroll, hover, long-press, key | Composable input handlers that widgets attach instead of re-implementing press/drag/release logic. | `core`, `enhancement`, `events`, `mvp`, `size/M` | N | v0.1 | M | `src/controllers.rs (new)`, `src/widget.rs`, `pushrod-widgets/src/button.rs` |
| 9.5 (#97) | Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons | One action object drives every menu item, toolbar button, and shortcut that performs the same command, keeping enabled/checked state in sync. | `chassis`, `core`, `enhancement`, `events`, `size/M`, `usability` | N | N | M | `src/action.rs (new)`, `src/engine.rs`, `pushrod-widgets/src/menu.rs`, `pushrod-widgets/src/toolbar.rs` |
| 9.6 (#98) | Property bindings: keep two properties in sync | Bind a source widget property to a target property, one-way or two-way, with optional conversion. | `enhancement`, `events`, `parallelizable`, `size/M` | Y | N | M | `src/binding.rs (new)`, `src/engine.rs` |
| 9.7 (#99) | Callback handles: disconnect, block, and unblock | Every registration returns a handle to remove or temporarily silence the callback. | `enhancement`, `events`, `parallelizable`, `size/S` | Y | N | S | `src/engine.rs` |
| 9.8 (#100) | Drag and drop within the application | Drag data between widgets (list to list, file icon to drop zone) with drop targets and feedback. | `chassis`, `enhancement`, `events`, `parallelizable`, `size/L`, `usability` | Y | N | L | `src/dnd.rs (new)`, `src/cache.rs` |
| 9.9 (#101) | Pointer shapes: Pushrod's own pointer set, shapes per region, and drag feedback | Pushrod's own pointer artwork, shapes per region of a widget, drag feedback, busy states, custom shapes, and hiding while typing. | `enhancement`, `events`, `parallelizable`, `size/M`, `usability` | Y | N | M | `src/pointer.rs` (new), `src/widget.rs`, `src/cache.rs`, `pushrod-sdl2/src/cursor.rs` (new) |
| 9.12 (#472) | Touch and trackpad gestures: pinch, two-finger pan, and kinetic scrolling | Pinch, two-finger pan, and kinetic scrolling, recognized by Pushrod for the same behavior everywhere. | `enhancement`, `events`, `input`, `parallelizable`, `size/M` | Y | N | M | `src/input/gestures.rs` (new), `src/controllers.rs`, `src/container.rs` |

### 9.1 (#93): Event vocabulary: modern event names and structure

**Status:** done (#93).

**Problem Statement.** PR #10 inherited `BoundsChange`, `Clicked(u32, u8)`, and `SystemEvent`. Names should say what happened in plain modern terms, carry named fields, and cover pointer, keyboard, focus, semantic, lifecycle, window, time, and custom events consistently, so every other issue uses the same words.

**Solution / Scope.** Replace `PushrodEvent` with `pushrod::Event` (struct variants, named fields). **Pointer:** `PointerEntered`, `PointerExited`, `PointerMoved`, `PointerPressed`, `PointerReleased`, `Clicked { id, button, count }`, `Scrolled { id, delta }`. **Keyboard:** `KeyPressed { id, key, modifiers, repeat }`, `KeyReleased`, `TextEntered { id, text }`. **Focus:** `FocusGained`, `FocusLost`. **Semantic (emitted by widgets):** `Activated`, `Toggled { checked }`, `ValueChanged`, `SelectionChanged`, `TextChanged`, `EditingFinished`, `Triggered { action }`, `ContextMenuRequested { position }`, `PropertyChanged { name }`, `ViewportChanged { offset }`. **Lifecycle:** `Shown`, `Hidden`, `Resized`, `Moved`, `Removed`. **Window:** `WindowResized`, `WindowFocusChanged`, `CloseRequested`. **Time:** `Tick { elapsed }`. **Engine:** `Engine(EngineEvent)` for actions Pushrod performs internally (9.10 (#109)). **Extension:** `Custom(CustomEvent)` (1.13 (#78)), `Raw(sdl2::event::Event)` for anything not yet mapped. `BoundsChange` becomes `PointerExited` + `PointerEntered`. Each event has `kind() -> EventKind` (used by masks and the callback registry) and `widget() -> Option<WidgetId>`.

```text
PR #10                     ->  this issue
BoundsChange(from, to)     ->  PointerExited { id: from } + PointerEntered { id: to }
Clicked(id, clicks)        ->  Clicked { id, button, count }
SystemEvent(id, sdl_event) ->  PointerPressed / PointerReleased / PointerMoved { id, .. }
                               (Raw(sdl_event) for unmapped SDL events)
```

**Acceptance Criteria.**

- `pushrod::Event` with the variants above; `EventKind`; `widget()`
- PR #10 behavior and tests ported to the new names
- `Button` uses `PointerPressed/Released/Entered/Exited`
- Rustdoc lists every event with when it is emitted

**Parallelism / Dependencies.** Not parallelizable. Requires PR #10. Blocks every issue that names events.

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/event-reference.md` ("Event Reference", Events, new). Guides: 'Events' table (see Naming in the roadmap). Rustdoc: `event` module: every variant documented. Examples: Example updated. Screenshots: n/a.

**Sources.** [Qt: The Event System (accept/ignore, event filters, posting custom events)](https://doc.qt.io/qt-6/eventsandfilters.html); [GTK 4: input handling (event controllers, capture/target/bubble phases)](https://docs.gtk.org/gtk4/input-handling.html)

### 9.2 (#94): Event propagation: capture, target, and bubble phases with handled/ignored

**Status:** done (#94).

**Problem Statement.** Today an input event goes to exactly one widget. Containers can't react to keys their children ignore (Return in a dialog, arrow keys in a group), can't intercept clicks before children (a list selecting a row whose label was clicked), and composites can't see their parts' input.

**Solution / Scope.** Pointer events target the top-most widget under the pointer (or the captured widget); key events target the focused widget. Delivery runs in three phases: **capture** from the root down to the target's parent (widgets opt in with `handles_capture()`), **target**, then **bubble** from the target's parent up to the root. `handle_event` returns `Propagation::Stop` or `Propagation::Continue`. Semantic events (`Clicked`, `ValueChanged`, ...) don't propagate; they go to callbacks. Disabled and hidden widgets are skipped, as are widgets whose mask excludes the event.

```text
          window (root)
   capture │        ▲ bubble
           v        │
         dialog ────┘   (sees Return the text field ignored -> default button)
   capture │        ▲ bubble
           v        │
        text field  (target: handles letters, ignores Return)
```

**Acceptance Criteria.**

- Capture, target, bubble order tested
- `Propagation::Stop` ends delivery
- Return in a text field reaches the dialog's default-button handling

**Parallelism / Dependencies.** Not parallelizable. Requires 9.1 (#93).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/event-propagation.md` ("Event propagation", Events, new). Guides: Event flow section. Rustdoc: `Propagation`, phases in `event` docs. Examples: n/a. Screenshots: n/a.

**Sources.** [GTK 4: input handling (event controllers, capture/target/bubble phases)](https://docs.gtk.org/gtk4/input-handling.html); [Qt: The Event System (accept/ignore, event filters, posting custom events)](https://doc.qt.io/qt-6/eventsandfilters.html)

### 9.3 (#95): Event filters: observe or intercept another widget's events

**Status:** done (#95).

**Problem Statement.** Sometimes one object must watch or change another's input without subclassing it: a dialog changing Return handling in a field, a global shortcut layer, Chassis design mode, input recording for tests.

**Solution / Scope.** `engine.add_event_filter(target: FilterTarget, |state, ui, &Event| -> Propagation) -> FilterId` where `FilterTarget` is a widget, a subtree, or `Application`. Filters run before capture, in installation order; `Stop` swallows the event. `remove_event_filter(id)`.

**Acceptance Criteria.**

- Widget, subtree, and application filters
- Stop prevents delivery
- Removal works

**Parallelism / Dependencies.** Parallelizable. Requires 9.2 (#94).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/event-filters.md` ("Event filters", Events, new). Guides: Event flow section. Rustdoc: Event filter API. Examples: Example logs all key presses. Screenshots: n/a.

**Sources.** [Qt: The Event System (accept/ignore, event filters, posting custom events)](https://doc.qt.io/qt-6/eventsandfilters.html)

### 9.4 (#96): Reusable input controllers: click, drag, scroll, hover, long-press, key

**Status:** done (#96). `DragController` is ready for the slider and scroll bar, which adopt it when they are built.

**Problem Statement.** Buttons, check boxes, sliders, scroll bars, and list rows all re-implement 'press, track, release inside', dragging thresholds, double-click counting, and long-press. Duplicated input logic is the most common source of inconsistent behavior.

**Solution / Scope.** Controllers own an input pattern and report high-level results to the widget: `ClickController` (press/release inside, count, capture while pressed), `DragController` (threshold, start/update/end with offsets), `ScrollController`, `HoverController` (enter/exit), `LongPressController`, `KeyController`. A widget holds controllers in a `Controllers` list in its core; the default `handle_event` feeds them; widgets implement small hooks (`on_controller_event`). `Button` is ported to `ClickController` as the reference.

**Acceptance Criteria.**

- Controllers for click, drag, scroll, hover, long-press, key
- Button ported with identical behavior (PR #10 tests pass)
- Slider and scroll bar use DragController

**Parallelism / Dependencies.** Not parallelizable. Requires 9.1 (#93), 9.2 (#94).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/reusable-input-controllers.md` ("Reusable input controllers", Events, new). Guides: 'Writing a widget' guide section. Rustdoc: `controllers` module. Examples: Custom widget using DragController. Screenshots: n/a.

**Sources.** [GTK 4: input handling (event controllers, capture/target/bubble phases)](https://docs.gtk.org/gtk4/input-handling.html)

### 9.5 (#97): Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons

**Problem Statement.** The same command (Save, Bold, Undo) appears in a menu, a toolbar, a button, and a keyboard shortcut. Without a shared object, applications must keep their enabled and checked states in sync by hand.

**Solution / Scope.** `Action { id, label, icon, shortcut, tooltip, status_text, checkable, checked, enabled }` registered with `engine.add_action(..)`. Menus, toolbars, and buttons created from an action reflect its state automatically; changing `enabled` or `checked` updates every control. Triggering any of them emits `Triggered { action }` and runs `on_action(action, |state, ui| ..)`. Shortcuts are scoped to the application, window, or a widget subtree, with standard platform shortcuts (`StandardShortcut::Save` = Ctrl+S / Cmd+S). Action groups make checkable actions exclusive. Emits its engine event (9.10 (#109)).

**Acceptance Criteria.**

- [x] A Bold action toggled from the toolbar checks the Bold menu item (any bound controls; menu and toolbar widgets bind in their own tickets)
- [x] Disabling an action disables every control
- [x] Shortcuts trigger actions; platform-standard keys map correctly
- [x] Exclusive action groups
- [x] Emits the corresponding `EngineEvent` (9.10 (#109))

**Parallelism / Dependencies.** Not parallelizable. Requires 9.1 (#93), 1.6 (#22).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/actions-and-keyboard-shortcuts.md` ("Actions and keyboard shortcuts", Events, new). Guides: Actions section. Rustdoc: `action` module. Examples: Example with Save/Bold actions in a menu, toolbar, and shortcut. Screenshots: n/a.

**Sources.** [Qt: QAction (shared commands for menus, toolbars, shortcuts)](https://doc.qt.io/qt-6/qaction.html); [Apple: Target-Action](https://developer.apple.com/library/archive/documentation/General/Devpedia-CocoaApp-MOSX/TargetAction.html)

### 9.6 (#98): Property bindings: keep two properties in sync

**Status:** done (#98). `src/binding.rs`: `Engine::bind(source, property, target, property)` returns a `BindingBuilder` with `transform`, `two_way`, `transform_back`, and `build() -> BindingId`; `Engine::unbind` and `Ui::unbind` take a binding out, as does removing either widget. Building copies the source's value at once. Values follow `PropertyChanged` and the events widgets emit when the user changes them. Engine events: `BindingAdded`, `BindingRemoved`. Example: `pushrod-sdl2/examples/bindings.rs`. Tests: `pushrod-widgets/tests/bindings.rs`.

**Problem Statement.** Much callback code only copies one value to another ('slider value shows in the label', 'check box enables the field'). Bindings declare that once.

**Solution / Scope.** `engine.bind(source_id, "value", target_id, "text").transform(|v| ..).two_way().build() -> BindingId`. Implemented on `PropertyChanged` (6.2 (#61)); values are only propagated when they actually change (avoids loops). `ui.unbind(id)`.

**Acceptance Criteria.**

- [x] One-way and two-way bindings with transforms
- [x] No infinite loops
- [x] Unbind

**Parallelism / Dependencies.** Parallelizable. Requires 6.2 (#61).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/property-bindings.md` ("Property bindings", Events, new). Guides: Bindings section. Rustdoc: `binding` module. Examples: Slider bound to a label. Screenshots: n/a.

**Sources.** [GObject: property bindings (GBinding)](https://docs.gtk.org/gobject/class.Binding.html)

### 9.7 (#99): Callback handles: disconnect, block, and unblock

**Problem Statement.** Callbacks can't be removed, and code that sets a value programmatically often needs to suppress its own change callback to avoid feedback.

**Solution / Scope.** All `on_*` methods return `CallbackId`; `engine.disconnect(id)`, `ui.block(id)`, `ui.unblock(id)`, and a scoped `ui.blocked(id, || ..)`.

**Status:** done (#99). `Engine::disconnect`, `Ui::disconnect`, `Ui::block`, `Ui::unblock`, `Ui::is_blocked`, and `Ui::blocked(id, |ui| ..)` (the closure takes the `Ui`, so it can change widgets; the callback is restored on early return and on panic). Engine events: `CallbackDisconnected`, `CallbackBlocked`, `CallbackUnblocked`. Tests: `pushrod-widgets/tests/callback_handles.rs`.

**Acceptance Criteria.**

- Disconnect removes; block suppresses until unblock
- Scoped blocking restores state even on early return

**Parallelism / Dependencies.** Parallelizable. Requires 1.6 (#22).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/callback-handles.md` ("Callback handles", Events, new). Guides: Callbacks section. Rustdoc: `CallbackId` API. Examples: n/a. Screenshots: n/a.

**Sources.** [GObject: property bindings (GBinding)](https://docs.gtk.org/gobject/class.Binding.html)

### 9.8 (#100): Drag and drop within the application

**Problem Statement.** Moving items by dragging is a basic desktop interaction.

**Solution / Scope.** `DragSource` and `DropTarget` controllers (9.4 (#96)): the source provides a typed payload and a drag image (a GPU texture following the pointer); targets declare accepted types, highlight on hover, and receive `Dropped { id, payload }`. Escape cancels. Files dropped onto the window from the OS arrive as `Dropped` with paths (via SDL's drop events). Emits its engine event (9.10 (#109)).

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**1. Drag starts 2. Over an accepting target (highlighted) 3. Dropped**

![9.8 step set 1: 1. Drag starts 2. Over an accepting target (highlighted) 3. Dropped](mockups/9.8-1.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Dropped { id, payload }` | Payload dropped on an accepting target | `on_drop(id, ..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- [x] Drag between two lists
- [x] Drop highlighting and cancel
- [x] OS file drops delivered
- [x] Emits the corresponding `EngineEvent` (9.10 (#109))

**Parallelism / Dependencies.** Parallelizable. Requires 9.4 (#96), 5.1 (#56).

**Technical Stack.** Rust, SDL2 drop events

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/drag-and-drop-within-the-application.md` ("Drag and drop within the application", Events, new). Guides: Drag and drop section. Rustdoc: `dnd` module. Examples: Reorder a list by dragging. Screenshots: Gallery tile.

**Status:** done (#100). `src/dnd.rs`, `src/cache/dnd.rs`, `Engine::set_drag_source`/`set_drop_target`/`on_drop`, `InputEvent::FilesDropped` (SDL `DropFile`); tests in `pushrod-widgets/tests/drag_and_drop.rs`; example `pushrod-widgets/examples/drag_and_drop.rs`. Docs: `pushrod-docs/docs/events/drag-and-drop-within-the-application.md`. There is no list widget yet; the "lists" are any widgets.

### 9.9 (#101): Pointer shapes: Pushrod's own pointer set, shapes per region, and drag feedback

**Status:** done (#101). `pushrod::pointer` (`PointerShape`, `PointerStyle`, `Busy`, `artwork`), `Widget::pointer_shape` and the `cursor` property, `Ui::set_busy`, `Engine::set_pointer_style`, and `pushrod_sdl2::cursor`; four new engine events.

**Problem Statement.** The pointer's shape tells users what will happen: text can be selected, a divider can be dragged, a link can be followed, a drop will be refused. Three things are missing today:

- **No shapes at all:** the pointer is always the system arrow.
- **One shape per widget isn't enough:** a split view needs a resize arrow over its divider and a normal arrow over its panes; a text field needs an I-beam over its text and an arrow over its clear button; a table needs column-resize arrows only at header edges.
- **System cursors differ by platform:** each operating system draws its own set, and SDL2 offers only twelve shapes. Using them would make a Pushrod application look different on every system, against Pushrod's goal of consistency.

**Solution / Scope.**

**Pushrod draws its own pointer set**, so the pointer looks the same on every system:

- **`PointerShape`** (in `pushrod`): `Arrow`, `Text`, `Link`, `Wait`, `Progress` (busy but still responsive), `Crosshair`, `Move`, `ResizeEW`, `ResizeNS`, `ResizeNWSE`, `ResizeNESW`, `ColumnResize`, `RowResize`, `NotAllowed`, `NoDrop`, `Copy`, `Grab`, `Grabbing`, `ZoomIn`, `ZoomOut`, `Help`, `Cell`, and `Custom(ResourceId)`.
- **Artwork:** each shape is drawn by Pushrod in the flat style (black with a one-pixel white outline, per the mockup) at the display's scale factor (1x, 2x, ...), and handed to the backend as a hardware cursor (SDL's color-cursor API), so it moves as smoothly as a system cursor. Redrawn when the scale factor changes (1.10 (#25)).
- **Setting:** `Engine::set_pointer_style(PointerStyle::Pushrod)` (default) or `PointerStyle::System`, which maps each shape to the closest SDL system cursor (SDL2's twelve, SDL3's larger set) for applications that prefer native pointers.

**Shapes per region:**
- `Widget::pointer_shape(&self, point) -> Option<PointerShape>` is asked when the pointer moves over a widget; `None` falls back to the widget's `cursor` property, then to the parent's.
- **Pointer capture:** while a widget has captured the pointer (dragging a divider or a thumb), its shape stays until release, even outside the widget.

**Feedback during drag and drop (9.8 (#100)):** `Copy`, `Move` (the item's own pointer), `NoDrop` over targets that refuse, decided by the target's `accepts` answer.

**Busy:** `ui.set_busy(Busy::Wait)` blocks input and shows `Wait`; `Busy::Progress` keeps input and shows `Progress`; both can be limited to one widget subtree.

**Custom shapes:** `PointerShape::Custom(id)` from an image resource with a hotspot (6.11 (#154)); 1x and 2x images if supplied, otherwise scaled.

**Hide while typing** (as macOS and Windows do): the pointer hides on the first key typed into a text field and reappears when the mouse moves. A setting, default on.

**Defaults for existing widgets:** text field and text area `Text` over the edit area and `Arrow` over accessories; link label `Link`; split view `ColumnResize` or `RowResize` over dividers; table view `ColumnResize` at header edges; disabled widgets `Arrow`. Extra widgets add theirs (canvas `Grab`/`Grabbing`, image viewer `ZoomIn`, data grid `Cell`).

**Engine event:** `PointerShapeChanged { shape }`.

**Acceptance Criteria.**

- Every shape in the mockup is drawn by Pushrod and looks identical on Linux, macOS, and Windows (golden images of the artwork at 1x and 2x)
- A split view shows column-resize only over its divider, and keeps it while dragging outside the divider
- A text field shows an I-beam over its text and an arrow over its clear button
- Dragging over a target that refuses shows no-drop; over one that accepts, copy or move
- `ui.set_busy(Busy::Wait)` and `Busy::Progress` show the right shapes and restore afterwards
- A custom shape from an image resource appears with its hotspot
- The pointer hides while typing and returns on mouse movement; the setting turns it off
- `PointerStyle::System` uses the platform's cursors instead
- `PointerShapeChanged` is emitted

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 (#93). Uses 9.8 (#100) for drag feedback, 1.10 (#25) for scale factors, and 6.11 (#154) for custom shapes.

**Technical Stack.** Rust, SDL2 color cursors (`SDL_CreateColorCursor`) and system cursors; SDL3 equivalents in 10.5 (#135)

**Documentation.** Add `pushrod-docs/docs/events/pointer-shapes.md` ("Pointer shapes", in **Events**)

### 9.10 (#109): Engine events: every internal action Pushrod performs emits an event

**Problem Statement.** Applications can only react to what they can observe. Today Pushrod changes things internally (moves focus, opens a modal dialog, switches drawing mode, adds or removes widgets) without telling anyone, so applications can't keep a status line, log, preference, or custom widget in sync.

**Solution / Scope.** Add `Event::Engine(EngineEvent)`: one variant per internal action, each with the details an application needs. Initial set: `DrawingModeChanged { old, new, reason }` (10.1 (#105)), `EventMaskChanged { scope, old, new }` (1.2 (#6)), `FocusChanged { old, new }` (1.4 (#20)), `ModalOpened { root }` / `ModalClosed { root, dismissed_by }` (6.7 (#66)), `MenuOpened` / `MenuClosed` (2.11 (#37)), `WidgetAdded` / `WidgetRemoved` / `WidgetReparented` (1.8 (#23)), `FormLoaded { form, root }` (6.4 (#63)), `DragStarted` / `DragEnded { dropped }` (9.8 (#100)), `TooltipShown` / `TooltipHidden` (2.13 (#77)), `TimerFired { timer }` (1.5 (#21)), `WindowOpened` / `WindowClosed` (1.16 (#82)), `ScaleFactorChanged` (1.10 (#25)), `ActionChanged { action }` (9.5 (#97)), `IdleStarted` / `IdleEnded`. Engine events are broadcast after the action has completed: to widgets whose mask includes the `ENGINE` class (with an optional filter by kind), then to `engine.on_engine_event(|state, ui, &EngineEvent| ..)` and `on_event`. They never trigger further internal actions by themselves, so they can't loop. **Standing rule for the project:** any issue that adds an internal action must add its `EngineEvent` variant and emit it; the guide (7.4 (#72)) and review checklist say so.

```text
internal action (e.g. ui.set_drawing_mode(Outline))
        │ completes
        v
Engine(DrawingModeChanged { old: Live, new: Outline, reason: Application })
        │ broadcast (after the action, never re-entrant)
        ├──> widgets with ENGINE in their mask (optionally filtered by kind)
        ├──> on_engine_event(|state, ui, ev| ..)
        └──> on_event(..)
```

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Engine(EngineEvent)` | After any internal action completes | `on_engine_event(..)`, widgets with the ENGINE mask, `on_event(..)` |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- `EngineEvent` enum with the initial variants above (those whose features exist are emitted now; the rest are added by their issues)
- Broadcast after completion to masked widgets and `on_engine_event`
- Kind filter for widgets and callbacks
- No re-entrant loops (engine events never trigger internal actions on their own)
- Guide and PR checklist state the rule

**Status:** done (#109).

**Parallelism / Dependencies.** Not parallelizable. Requires 9.1 (#93), 1.2 (#6).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/events/engine-events.md` ("Engine events", Events, new). Guides: 'Engine events' section with the full list. Rustdoc: `EngineEvent` (every variant documented with when it fires). Examples: Example status line that shows focus and drawing-mode changes. Screenshots: n/a.

**Sources.** [Qt: The Event System (accept/ignore, event filters, posting custom events)](https://doc.qt.io/qt-6/eventsandfilters.html)

### 9.11 (#124): Event-loop style: keep parity with callbacks

**Problem Statement.** Pushrod now supports two styles: callbacks (`engine.run`) and an application-driven loop (`engine.event_loop` + `next_event`). As the event system grows (engine events, custom events, timers, masks, actions), the loop style could fall behind.

**Solution / Scope.** Rule: every event that reaches callbacks is also returned by `next_event`, in the same order: semantic events, `Engine(..)` events (9.10 (#109)), `Custom(..)` events (1.13 (#78)), timer events (1.5 (#21)), and action triggers (9.5 (#97)). The run-loop mask (1.2 (#6)) applies to both. Add `next_event_with(&mut events, &mut state)`, which also runs registered callbacks for each event before returning it, so an application can mix styles (for example callbacks for most widgets, a loop for the main window logic). Add conformance tests (7.6 (#114)) that run the same scripted input through both styles and compare the event sequences.

**Acceptance Criteria.**

- Every event kind is delivered by both styles in the same order
- `next_event_with` runs callbacks then returns the event
- Conformance test compares both styles on the same input

**Status:** done (#124).

**Parallelism / Dependencies.** Parallelizable. Requires 9.1 (#93).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/handling-events.md` ("Handling events", Guides, update). Guides: Two ways to handle events (events guide). Rustdoc: `Engine::event_loop`, `next_event`, `next_event_with`. Examples: Quick start shows both styles. Screenshots: n/a.

**Sources.** [GEM AES object structure (flags, states, object tree)](https://www.seasip.info/Gem/aestruct.html)

### 9.12 (#472): Touch and trackpad gestures: pinch, two-finger pan, and kinetic scrolling

**Status:** done (#472). Backends deliver `InputEvent::Touch` (finger, phase, position, `TouchDevice::Direct` or `Indirect`) and wheel events with a fractional `precise` distance; the engine routes every finger of a touch to the widget under the first one as `Event::Touch` (class `EventMask::TOUCH`), turns a still single-finger tap on a touch screen into a left click, and emits `TouchRecognized` (`Tap`, `Drag`, `MultiFinger`). `pushrod::input::gestures::GestureController` reports `Pinch`, `Rotate`, `Pan`, `LongPress` and `Swipe`; `KineticScroller` and `KineticSettings` give `Container`, `ListView` and `TableView` smooth, touch-drag and kinetic scrolling, stopped by `Engine::set_reduced_motion` (`ReducedMotionChanged`) until 1.34 (#469) and 8.3 (#470) supply the system setting. `GestureRecording` records, saves and replays gestures headless. `pushrod-sdl2` converts finger events and precise wheel deltas; SDL3 follows with its backend (#135). The image viewer and canvas view (extra widgets 4.12, 4.14) don't exist yet; the Showcase's zoomable picture shows the pattern they use. Docs: `pushrod-docs/docs/events/gestures.md`; Showcase: Gestures page.

**Problem Statement.** Trackpads and touch screens are how many people scroll and zoom, and Pushrod only understands mouse wheels and clicks: no pinch to zoom an image, no smooth trackpad scrolling, and scrolling that stops dead instead of coasting after a flick.

**Solution / Scope.**

- **Raw input:** SDL touch-finger events and precise (fractional) wheel deltas, from both SDL2 and SDL3.
- **Recognized by Pushrod itself**, so behavior is the same on every platform: `Pinch { scale, center }`, `Rotate { angle }`, `Pan { delta }` (two fingers), `LongPress`, and `Swipe`, as input controllers (9.4 (#96)) any widget can attach.
- **Smooth and kinetic scrolling** in containers, list views, and table views: precise trackpad deltas, and after a flick the content keeps moving and slows down (deceleration configurable; off with reduced motion, 1.34 (#469)).
- **Touch:** a single finger on a scrollable area scrolls it rather than selecting.
- **Users:** the image viewer and canvas view (extra widgets 4.12, 4.14) use pinch and pan; maps and charts can too.

**Acceptance Criteria.**

- Pinching over an image viewer zooms around the pinch center
- Two-finger trackpad scrolling is smooth (fractional), and a flick coasts and slows
- Reduced motion stops coasting
- Gestures work the same on Linux, macOS, and Windows with a touch screen or trackpad
- Gesture events can be recorded and replayed in headless tests

**Parallelism / Dependencies.** Parallelizable. Requires 9.4 (#96) and 5.3 (#58).

**Technical Stack.** Rust, Pushrod, SDL touch and wheel events

**Documentation.** Add `pushrod-docs/docs/events/gestures.md` ("Gestures", in **Events**)


## Epic 10: Rendering backends, drawing modes, and vintage hardware (#103)

Backend crates (SDL2 now, SDL3 later) with no SDL in the core, a backend-neutral paint API, high-DPI, live vs. outline drawing for slow and vintage machines, a no_std core, future desktop integration (tray icon and system notifications), and an Atari ST backend kept for research.

**Problem.** Pushrod should run well on slow GPUs and, ideally, on vintage hardware such as the Atari ST. Two things stand in the way: dragging and resizing redraw content continuously (expensive on slow hardware), and widgets paint directly onto an SDL2 canvas, which ties every widget to SDL2.

**Scope.** Add a feedback mode (live or outline) for anything that moves or resizes; route all painting through a small backend-neutral `Painter` trait whose default backend is SDL2 with GPU texture caching; split out a `no_std` + `alloc` core; and, after the SDL3 backend, add a tray icon (10.7) and system notifications (10.8). The Atari ST/TOS backend (10.4) is parked as research until Rust's m68k support is reliable. SDL2 remains the default and does the heavy lifting on modern systems.

**Dependencies.** The backend-neutral paint API (10.2 (#106)) is MVP and should land before the widget count grows. Drawing modes (10.1 (#105)) follow the input controllers (9.4 (#96)). The no_std core (10.3 (#107)) was dropped in the 1.0 scope review: the core requires `std`. The tray icon (10.7 (#481)) and system notifications (10.8 (#482)) need the SDL3 backend (10.5 (#135)). The Atari ST backend (10.4 (#108)) is research only and nothing depends on it.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 10.1 (#105) | Drawing modes: live or outline feedback while moving and resizing | Live mode redraws content as things move; outline mode shows only a dotted rectangle until the move ends. Switchable at run time, with a system-wide event. | `chassis`, `core`, `enhancement`, `parallelizable`, `performance`, `portability`, `size/M` | Y | N | M | `src/engine.rs`, `src/cache.rs`, `src/controllers.rs` |
| 10.3 (#107) | no_std + alloc core crate | Split the widget tree, events, and widgets into a core crate that builds without the standard library. | `core`, `enhancement`, `future`, `parallelizable`, `portability`, `size/L` | Y | Dropped | L | `src/lib.rs`, `Cargo.toml`, `pushrod-widgets/Cargo.toml` |
| 10.4 (#108) | Research: Atari ST / TOS backend | Research only: run Pushrod applications on an Atari ST. Reopen when Rust's m68k target reliably builds `core` and `alloc` for a plain 68000. | `enhancement`, `future`, `portability`, `research`, `size/L` | Y | N | L | `pushrod-tos (new crate)` |
| 10.5 (#135) | SDL3 backend (pushrod-sdl3) | A second backend crate on SDL3, a drop-in replacement for pushrod-sdl2. | `enhancement`, `parallelizable`, `platform`, `rendering`, `size/M` | Y | N | M | `pushrod-sdl3/ (new crate)` |
| 10.7 (#481) | Tray icon with Pushrod's own artwork and a Pushrod-drawn menu (SDL3) | A tray icon with Pushrod's artwork and a Pushrod-drawn menu, on the SDL3 backend. | `enhancement`, `future`, `platform`, `size/M` | Y | N | M | `src/desktop/tray.rs` (new), `pushrod-sdl3/src/tray.rs` (new) |
| 10.8 (#482) | System notifications: one notify call that uses a toast when the window is visible and the system's notification when it isn't | One `notify` call: a toast while the window is visible, the system's notification while it isn't. | `enhancement`, `future`, `platform`, `size/M` | Y | N | M | `src/desktop/notify.rs` (new), `pushrod-sdl3/src/notify.rs` (new) |
| 10.9 (#789) | Mesh primitive in the painter | Draw triangles with colors and an optional texture through the backend-neutral painter, on SDL2, SDL3 and the headless backend. | `core`, `enhancement`, `parallelizable`, `rendering`, `size/M` | Y | N | M | `src/paint.rs`, `pushrod-sdl2/src/painter.rs`, `pushrod-sdl3/src/painter.rs`, `src/backend/headless.rs` |
| 10.10 (#790) | SDL canvas: draw with the SDL renderer inside a widget | A widget in each backend crate that hands code the SDL renderer, aimed at the widget's texture and clipped to it. | `core`, `enhancement`, `parallelizable`, `rendering`, `size/M` | Y | N | M | `pushrod-sdl2/src/sdl_canvas.rs (new)`, `pushrod-sdl3/src/sdl_canvas.rs (new)` |
| 10.11 (#791) | pushrod-egui: egui inside a Pushrod widget | An adapter crate that runs an egui context in a widget, drawing through the mesh primitive and translating Pushrod input to egui. | `core`, `enhancement`, `parallelizable`, `rendering`, `size/M` | Y | N | M | `pushrod-egui (new crate)`, `examples/egui_panel.rs (new)` |
| 10.12 (#792) | GPU canvas: 3D through SDL3's GPU API | A widget that renders 3D with SDL3's GPU API into its own texture, composed with the rest of the window without a copy. | `core`, `enhancement`, `parallelizable`, `rendering`, `size/L` | Y | N | L | `pushrod-sdl3/src/gpu_canvas.rs (new)`, `examples/gpu_cube.rs (new)` |
| 10.13 (#793) | 3D on SDL2: offscreen rendering copied into the canvas | On SDL2, render 3D offscreen (OpenGL or wgpu) and copy each frame into the widget, slower but safe. | `core`, `enhancement`, `parallelizable`, `rendering`, `size/M` | Y | N | M | `pushrod-sdl2/src/gl_canvas.rs (new)` |

### 10.1 (#105): Drawing modes: live or outline feedback while moving and resizing

**Status:** done (#105). `pushrod::drawing_mode::{DrawingMode, DrawingModeReason, DrawingModeState, FrameTimer}`; `Engine::set_drawing_mode` / `Ui::set_drawing_mode` (any time; an interaction in progress keeps its starting mode), `Widget::set_drawing_mode(Option<DrawingMode>)` per widget, `Engine::set_drawing_mode_threshold` for Auto (average of the last eight drawn frames, back to live below half the threshold). `DragController` reports `DragOutline` while dragging in outline mode and one `DragUpdated` on release; the engine draws the dotted outline over every layer (`EventCtx::show_drag_outline`, `Widget::drag_outline`). Split view dividers, table view column edges, slider knobs and scroll-bar thumbs (`ValueChanged` on release) and the busy progress bar follow it. Every change emits `DrawingModeChanged { old, new, reason }`. The outline is black, not inverted. Tests in `tests/drawing_mode.rs` and the widget tests; the Showcase Split View page toggles it. Docs: `pushrod-docs/docs/platforms/drawing-modes.md`.

**Problem Statement.** Moving or resizing something (a dragged item, a split divider, a column width, a window or panel, objects in Chassis) normally repaints content continuously. On slow GPUs, software renderers, and vintage machines that's too slow and looks jerky.

**Solution / Scope.** `Engine::set_drawing_mode(DrawingMode::Live | DrawingMode::Outline | DrawingMode::Auto)`, overridable per widget. **Live:** content follows the pointer and repaints as it moves. **Outline:** only a dotted (inverted where the backend supports it) rectangle is drawn in the overlay layer while dragging; the real move or resize, and its repaint, happen once on release. Value controls follow the same rule: in outline mode the slider and scroll-bar thumbs still move, but `ValueChanged` and dependent repaints (for example scrolled content) happen on release. **Auto** measures frame time and switches to outline when frames take longer than a threshold. Drag controllers (9.4 (#96)) implement it, so every widget that drags gets it for free. **Run-time switching:** `ui.set_drawing_mode(mode)` (and `Engine::set_drawing_mode` at startup) can be called at any time, for example from a preferences check box; an interaction already in progress finishes in the mode it started in. Every change, whether by the application or by Auto, broadcasts `Engine(DrawingModeChanged { old, new, reason: Application | Auto })` (9.10 (#109)) to all widgets with the `ENGINE` mask class and to `on_engine_event` callbacks, so applications and widgets can respond (for example turn off animations or show an indicator).

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Live mode: the dragged panel repaints at every position**

![10.1 step set 1: Live mode: the dragged panel repaints at every position](mockups/10.1-1.png)

**Outline mode: only an outline moves; the panel repaints once on release**

![10.1 step set 2: Outline mode: only an outline moves; the panel repaints once on release](mockups/10.1-2.png)

#### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `Moved / Resized { id }` | Live: continuously; Outline: once on release | `on_event(..)` |
| `Engine(DrawingModeChanged { old, new, reason })` | Mode switched by the application or by Auto | `on_engine_event(..)`; widgets with the ENGINE mask |

Like every widget, it can also receive application-defined custom events in `handle_event` and emit its own (1.13 (#78)).

**Acceptance Criteria.**

- Live, Outline, and Auto modes for drag, resize, divider, and column-width interactions
- Outline mode performs no content repaint until release
- Value controls defer change events and dependent repaints in outline mode
- Auto switches based on measured frame time
- `ui.set_drawing_mode` switches at run time; in-progress interactions finish in their starting mode
- Each change broadcasts `DrawingModeChanged { old, new, reason }`

**Parallelism / Dependencies.** Parallelizable. Requires 9.4 (#96), 9.10 (#109).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/platforms/drawing-modes.md` ("Drawing modes", Platforms, new). Guides: 'Slow hardware' section. Rustdoc: `DrawingMode`. Examples: Example toggles the mode at run time. Screenshots: n/a.

### 10.2 (#106): Backend-neutral paint API (SDL2 backend by default)

**Status:** done (#106).

**Problem Statement.** `Widget::paint` takes `&mut sdl2::render::Canvas<Window>`, so every widget depends on SDL2. Changing that signature after dozens of widgets exist would be expensive, and it is the main obstacle to software rendering and vintage targets.

**Solution / Scope.** Introduce `trait Painter { fn fill(&mut self, color); fn fill_rect(..); fn rect(..); fn line(..); fn text(..) -> Size; fn image(..); fn dither(..); fn clip(..) }` (kept small: only what `paint` helpers need) and change `Widget::paint(&self, p: &mut dyn Painter)`. The default `Sdl2Painter` keeps today's design exactly: each widget paints into its own GPU texture when invalidated and frames are blits of cached textures. A backend also declares a `CachePolicy` (`TextureCache` on GPUs; `DirectDraw` on memory-poor systems, painting invalidated widgets straight to the screen with clipping). The SDL2 backend remains the default; nothing changes for applications. `Widget::paint` takes Pushrod's own `Painter`, never an SDL type, so widget libraries never compile against a specific SDL version (10.6 (#134)).

**Acceptance Criteria.**

- All widgets paint through `Painter`; no widget imports `sdl2::render`
- SDL2 backend renders pixel-identical goldens
- A headless test backend records paint calls for unit tests
- Cache policy is backend-selected

**Parallelism / Dependencies.** Not parallelizable. Requires PR #10. Gate: must land before the widget epics and before v1, together with 10.6 (#134).

**Technical Stack.** Rust

**Documentation.** Docusaurus page: `pushrod-docs/docs/platforms/backend-neutral-paint-api.md` ("Backend-neutral paint API", Platforms, new). Guides: 'Backends' section. Rustdoc: `Painter` trait, `Sdl2Painter`, `CachePolicy`. Examples: Test backend used in widget tests. Screenshots: n/a.

### 10.3 (#107): no_std + alloc core crate

**Status (2026-12-09).** Dropped in the 1.0 scope review and closed as not planned: the core requires `std`. Kept for the record.

**Problem Statement.** Vintage targets have no Rust standard library; Rust's m68k bare-metal target builds only `core` and `alloc`.

**Solution / Scope.** Once SDL lives only in backend crates (10.6 (#134)), make the `pushrod` core itself `#![no_std]` + `alloc`, with `std` as a default feature; time, files, and threads go through the `Backend` trait. `pushrod-widgets` follows (default `std` feature). This is what lets the Atari ST backend (10.4 (#108)) reuse the core and the standard widgets unchanged. The split follows the module boundaries and specs in 7.6 (#114).

**Acceptance Criteria.**

- `pushrod-core` builds for a `no_std` target with `alloc`
- `pushrod` API unchanged

**Parallelism / Dependencies.** Parallelizable. Requires 10.6 (#134), 7.6 (#114).

**Technical Stack.** Rust (core, alloc)

**Documentation.** Docusaurus page: `pushrod-docs/docs/platforms/no-std-alloc-core-crate.md` ("no_std + alloc core crate", Platforms, new). Guides: 'Backends' section. Rustdoc: Crate layout. Examples: n/a. Screenshots: n/a.

**Sources.** [Rust platform support: m68k-unknown-none-elf](https://doc.rust-lang.org/rustc/platform-support/m68k-unknown-none-elf.html)

### 10.4 (#108): Research: Atari ST / TOS backend

**Research status (2026-12-08).** Moved to the research backlog: not scheduled, and nothing in Pushrod or Chassis depends on it. Reopen when Rust's m68k support can reliably build `core` and `alloc` for a plain 68000 (today `m68k-unknown-none-elf` is a Tier 3 target with no guaranteed builds) and a Rust hello-world `.PRG` runs in Hatari. Until then, 10.3 (#107) checks the `no_std` build in CI on a Tier 2 embedded target.

**Problem Statement.** It would be ideal for a Pushrod application to run on the Atari ST. Rust can already produce TOS programs for the 68000, but SDL2 isn't available there and an 8 MHz 68000 with 512 KB to 4 MB of RAM can't afford a texture per widget.

**Solution / Scope.** A `pushrod-tos` platform crate on top of `pushrod-core` (10.3 (#107)), built for Rust's `m68k-unknown-none-elf` target with `build-std` (core, alloc) and linked into a `.PRG`. Backend options to evaluate: (a) draw directly into screen memory (monochrome 640x400 first, then low/medium resolution bitplanes) with a fixed bitmap font; (b) use the VDI; (c) use SDL 1.2 (#6)'s Atari port. Input from the IKBD/GEMDOS. Defaults for the platform: `DrawingMode::Outline`, `CachePolicy::DirectDraw`, bitmap font instead of the glyph atlas. Start with a hello-world form (label + button + callback) running in Hatari, then on hardware.

**Acceptance Criteria.**

- A Pushrod form with a button and callback runs in the Hatari emulator
- Size and speed measured and documented
- Runs on real ST hardware

**Parallelism / Dependencies.** Parallelizable. Requires 10.1 (#105), 10.2 (#106), 10.3 (#107).

**Technical Stack.** Rust nightly (`build-std`), m68k, TOS, Hatari

**Documentation.** Docusaurus page: `pushrod-docs/docs/platforms/experimental.md` ("Experimental", Platforms, new). Guides: 'Vintage hardware' section. Rustdoc: `pushrod-tos` README. Examples: Hello-world form PRG. Screenshots: n/a.

**Sources.** [Rust platform support: m68k-unknown-none-elf](https://doc.rust-lang.org/rustc/platform-support/m68k-unknown-none-elf.html); [RuST: Rust 'hello world' for Atari TOS / EmuTOS (toslibc toslink)](https://github.com/DominoTree/RuST); [SDL 1.2 README.MiNT (Atari TOS/MiNT video, keyboard, mouse drivers)](https://sources.debian.org/src/libsdl1.2/1.2.15%2Bdfsg2-6/README.MiNT)

### 10.6 (#134): Backend crates: keep SDL out of the core and the widgets

**Status:** done (#134). `pushrod-sdl2` holds `Sdl2Backend`, `Sdl2Painter`, `run` and `event_loop`; the core has the `Backend` trait, `pushrod::input` types and `HeadlessBackend`. SDL2_ttf and SDL2_image stay in `pushrod-sdl2`; moving to swash and Rust image decoding is a follow-up.

**Problem Statement.** SDL2 types appear throughout the public API: `Widget::paint` takes `&mut Canvas<Window>`, `PushrodEvent::SystemEvent` wraps `sdl2::event::Event`, `Engine::run` takes `Sdl` and `Window`, and widgets use `sdl2::pixels::Color`. Every widget library would compile against SDL2 directly, so moving to SDL3 (or to the Atari ST, 10.4 (#108)) would break all of them. The Rust SDL3 bindings are still being migrated, so the switch isn't urgent, but the API has to be ready before v1 freezes it.

**Solution / Scope.** **Core (`pushrod`):** no SDL dependency. It defines the `Painter` trait (10.2 (#106)), a `Backend` trait (create and resize windows, deliver input, manage widget textures, clock, clipboard, open URLs), and its own value types: `Color`, `Point`/`Size`/`Rect`, `Key`/`Modifiers`/`MouseButton`, and the input events of the event vocabulary (9.1 (#93)). No `sdl2` type appears in any public signature. **`pushrod-sdl2`:** implements `Backend` and `Painter` with SDL2, keeping today's design exactly: one GPU texture per widget, repainted only when invalidated, frames composed by blitting, text from the glyph atlas. The `bundled` and `static-link` features move here. **`pushrod-widgets`:** depends on `pushrod` only. **Applications** pick a backend: `pushrod_sdl2::run(engine, WindowSettings { title, size, .. }, state)` (and the event-loop style, 9.11 (#124)). **Testing:** a `HeadlessBackend` in the core (no window, records paint calls) replaces SDL in unit tests, so tests run without a display. With text rasterized by swash (1.18 (#111)) and images decoded in Rust, the SDL2_ttf and SDL2_image libraries are no longer needed, so the backend needs only SDL itself: simpler to port, and `bundled` becomes fully self-contained.

**Acceptance Criteria.**

- `cargo tree -p pushrod` and `cargo tree -p pushrod-widgets` show no `sdl2`
- No SDL type in any public signature of the core or the widgets
- `pushrod-sdl2` reproduces today's rendering (golden images unchanged)
- Tests run on the headless backend without a display

**Parallelism / Dependencies.** Parallelizable. Requires 10.2 (#106), 9.1 (#93), 1.21 (#130). Do before the widget count grows.

**Technical Stack.** Rust, SDL2 (backend crate only)

**Documentation.** Docusaurus page: `pushrod-docs/docs/platforms/backends.md` ("Backends", Platforms, new). Guides: update the guide or concept page covering: installation (choosing a backend), Widget libraries, a new Backends page. Rustdoc: `Backend`, `Painter`, `pushrod_sdl2::run`, `HeadlessBackend`. Examples: examples use `pushrod_sdl2::run`. Screenshots: n/a.

### 10.5 (#135): SDL3 backend (pushrod-sdl3)

**Problem Statement.** SDL3 is SDL's current major version. Pushrod should be able to move to it without changing applications or widget libraries.

**Solution / Scope.** Implement `Backend` and `Painter` (10.6 (#134)) on the `sdl3` crate with the same texture-per-widget design. Switching an application is a one-line `Cargo.toml` change plus `pushrod_sdl3::run`. Start when the Rust SDL3 bindings have a stable release; until then, track their migration status. The golden-image tests (7.2 (#70)) must pass unchanged on both backends.

**Acceptance Criteria.**

- The gallery and reference application run on SDL3 unchanged
- Golden images match the SDL2 backend
- pushrod-sdl2 keeps working; applications choose either
- Text input parity: a password field on SDL3 starts text input with the password type, so no input method composes or shows candidates (checked by hand on Windows, macOS, and Linux with a Japanese input method)
- The text input audit's headless tests (#438, #439, #441, #442) pass on both backends
- The IME guide has an SDL2 vs SDL3 table for password fields, filled in from #439's per-platform results

**Text input parity (from the [text input audit](LOOK_AND_FEEL_AUDIT.md#text-input-audit-2026-11-28)).** SDL2 can't turn the input method off for password fields on every platform; SDL3 can. In `pushrod-sdl3`:

| Need | SDL3 backend must |
|---|---|
| Input method off in password fields (#439) | Map `TextInputPurpose` to `SDL_StartTextInputWithProperties` with `SDL_TEXTINPUT_TYPE_TEXT_PASSWORD_HIDDEN` (or `..._VISIBLE` when revealed); restart text input when the purpose changes |
| Caret position for the candidate window | `SDL_SetTextInputArea`, never for a password purpose |
| Clipboard read only on paste (#438) | `SDL_GetClipboardText` on request only; `SDL_HasClipboardText` to check without reading |
| Primary selection (#442) | `SDL_SetPrimarySelectionText`, `SDL_GetPrimarySelectionText` |
| Caps Lock state (#441) | `SDL_KMOD_CAPS`, `SDL_GetModState` |
| macOS secure event input (#439) | Pushrod's own call, as on SDL2; don't double up if SDL3 already turns it on |

**Status:** done (#135). `pushrod-sdl3` has the API of `pushrod-sdl2` with `Sdl3` names; the same golden images pass on both. SDL3 passes the password type to the input method on Wayland only, so on Windows the backend also detaches the input method, and on macOS Pushrod's secure event input stays (SDL3 never turns it on). The checks by hand with a Japanese input method are pending.

**Parallelism / Dependencies.** Parallelizable. Requires 10.6 (#134), 7.2 (#70). Text input parity follows #438, #439, #441, and #442.

**Technical Stack.** Rust, SDL3 (sdl3 crate)

**Documentation.** Docusaurus page: `pushrod-docs/docs/platforms/backends.md` ("Backends", Platforms, update). Guides: update the guide or concept page covering: Backends. Rustdoc: `pushrod_sdl3::run`. Examples: examples run with either backend. Screenshots: n/a.

### 10.7 (#481): Tray icon with Pushrod's own artwork and a Pushrod-drawn menu (SDL3)

**Status:** done (#481), except the Pushrod-drawn menu. `pushrod::desktop` has `Tray` (a handle: `new(icon, tooltip)`, `set_icon`, `set_tooltip`, `set_menu` with the core `MenuItem`s of menu resources, `is_supported`) and `TrayIcon` (an image at 1x and `with_high_density` at 2x, picked by `image_for_scale`). `Engine::set_tray`/`remove_tray` and `set_window_visible` (and `Ui`'s) hand them to the backend through `Backend::show_tray`, `remove_tray` and `set_window_visible` (defaults: unsupported). A chosen item (`InputEvent::TrayItemChosen`) triggers the registered action of its name and emits `Event::Triggered`; new engine events `TrayUpdated`, `TrayRemoved`, `TrayClicked`, `TrayDoubleClicked` and `WindowVisibilityChanged`. `pushrod-sdl3/src/tray.rs` binds SDL3's tray API; SDL 3.4 reports no left click on the icon, so the menu is the OS tray menu built from the same items, and the borderless Pushrod-drawn menu waits for an SDL release that reports left clicks. Tests in `tests/tray.rs` and `pushrod-showcase/tests/tray_page.rs`; example `cargo run -p pushrod-sdl3 --example sync_tool`; Showcase: the **Tray Icon** page. Docs: `pushrod-docs/docs/guides/tray-and-notifications.md`.

**Problem Statement.** Applications that keep running in the background (sync tools, timers, monitors, chat) need a way to be reached while their window is closed: an icon in the system tray (the notification area on Windows, the menu bar extras on macOS, status icons on Linux). Pushrod has none.

The tray lives outside the application's window, where the operating system is in charge. Under the design philosophy's boundary rule, Pushrod works with the OS there and supplies its own artwork where it can.

**Solution / Scope.**

- **`Tray::new(icon, tooltip)`** with Pushrod's own icon artwork (an image resource, sharp at each scale factor), a tooltip, and `set_icon` for status changes (syncing, paused, error).
- **Menu drawn by Pushrod:** where the platform reports left clicks (SDL's tray left-click callback), Pushrod suppresses the OS menu and opens its own menu (2.11 (#37)) in a small borderless window next to the icon, so the menu looks like the rest of the application. Where the platform can't, the same menu definition is shown as the OS tray menu. Menus come from the same action and menu resources as the application's other menus (9.5 (#97), 6.11 (#154)).
- **Events:** `TrayClicked { button }`, `TrayDoubleClicked`, and the actions' own `Triggered`.
- **SDL3 only:** SDL's tray API arrived in SDL 3.2, so this needs the SDL3 backend (10.5 (#135)); the SDL2 backend reports it as unsupported.
- **Linux:** tray support varies by desktop (some hide status icons without an extension); `Tray::is_supported()` lets applications fall back to keeping a window open.

**Acceptance Criteria.**

- The tray icon shows Pushrod's artwork at 1x and 2x and changes with `set_icon`
- Left-click opens Pushrod's own menu next to the icon on platforms that report left clicks; elsewhere the OS menu shows the same items
- Menu items run their actions; `TrayClicked` is emitted
- `is_supported()` is false on the SDL2 backend and on desktops without a tray
- A sample "sync tool" example runs with its window closed

**Parallelism / Dependencies.** Parallelizable. Requires 10.5 (#135), 2.11 (#37), 9.5 (#97), and 6.11 (#154).

**Technical Stack.** Rust, Pushrod, SDL3 tray API

**Documentation.** Add `pushrod-docs/docs/guides/tray-and-notifications.md` ("Tray icon and notifications", in **Guides**)


### 10.8 (#482): System notifications: one notify call that uses a toast when the window is visible and the system's notification when it isn't

**Status:** done (#482). `pushrod::desktop::notify` has `Notification` (title, body, icon, actions), `NotificationId` and `NotificationRoute` (`Automatic`, `ToastsOnly`, `SystemOnly`); `Ui::notify` queues a notification, and the engine delivers it after the callback: a toast while the window has the keyboard focus (through `Engine::on_notification_toast`, which `install_toasts` in `pushrod-extra-widgets` sets), otherwise `Backend::send_notification`. A notification the backend can't send (none, refused, or past the limit of 5 in 30 seconds) is a toast. `EngineEvent::NotificationSent` and `EngineEvent::NotificationActivated` report it; a click arrives as `InputEvent::NotificationActivated`, after the backend has raised the window, and runs the button's action. `pushrod-sdl3`'s `notifications` feature sends them through `notify-rust` (`pushrod-sdl3/src/notify.rs`): clicks and buttons on Linux and Windows, the notification only on macOS. Tests in `tests/notifications.rs`; Extra Showcase: the **Toasts** page's **Notify in 5 s** button (`--features notifications` for SDL3). Docs: `pushrod-docs/docs/guides/tray-and-notifications.md`.

**Problem Statement.** Toasts (extra widgets 6.11) only reach users while the application's window is visible. A background application finishing a long task, or receiving a message, needs the operating system's notifications to get attention while hidden or minimized.

Notifications are drawn by the operating system, outside the window, so under the design philosophy's boundary rule Pushrod supplies the content and its own icon, and lets the system draw them.

**Solution / Scope.**

- **`ui.notify(Notification { title, body, icon, actions })`:** while the window is visible and focused, shows a toast (extra widgets 6.11, drawn by Pushrod); otherwise sends a system notification with the application's icon. A setting can force either.
- **Actions:** clicking the notification raises the window and emits `NotificationActivated { id, action }`; action buttons where the platform supports them.
- **Implementation:** a cross-platform notification crate (for example `notify-rust`, or SDL's notification API if one becomes available) behind a `notifications` feature; Windows needs the application to be registered with an app ID (documented, and done by packaging, Chassis 7.4).
- **Respect the system:** no notifications when the user has turned them off for the application; never more than the platform's rate limits.

**Acceptance Criteria.**

- With the window visible, `ui.notify` shows a toast
- With the window hidden or minimized, a system notification appears on Linux, macOS, and Windows
- Clicking it raises the window and emits `NotificationActivated`
- A setting forces toasts only or system notifications only
- Without the `notifications` feature, `notify` falls back to toasts

**Parallelism / Dependencies.** Parallelizable. Requires 10.5 (#135) and extra widgets 6.11 (#477).

**Technical Stack.** Rust, Pushrod, a notification crate (optional feature)

**Documentation.** Add `pushrod-docs/docs/guides/tray-and-notifications.md` ("Tray icon and notifications", in **Guides**)


**Canvases for other libraries and 3D** (added 2026-12-20): a mesh primitive in the painter (10.9), an SDL canvas in both backend crates (10.10), an egui adapter crate (10.11), a 3D canvas on SDL3's GPU API (10.12), and an offscreen 3D fallback on SDL2 (10.13). The core stays free of SDL: the canvases live in the backend crates and in `pushrod-egui`.

### 10.9 (#789): Mesh primitive in the painter

**Status:** done (#789). `Painter::draw_mesh(vertices, indices, texture)` draws `MeshVertex` triangles (position, straight-alpha color, texture coordinate) blended by alpha and clipped to the widget and the painter's clip; `create_mesh_texture`, `update_mesh_texture` and `free_mesh_texture` manage `MeshTexture`s, kept by the backend across paints (and remade from memory after a GPU device reset in `pushrod-sdl2` and `pushrod-sdl3`). SDL2 and SDL3 draw with `SDL_RenderGeometry`; the headless `RasterPainter` follows SDL's software renderer, and `RecordingPainter` records `PaintCall::Mesh`. Every method has a default, so other painters keep compiling. Golden tests `pushrod-sdl2/tests/mesh.rs` and `pushrod-sdl3/tests/mesh.rs` (1x and 2x, `mesh.png` and `mesh-2x.png`), widget-tree tests in `tests/mesh.rs`, a **Meshes** Showcase page, mockup `docs/mockups/10.9-1.png`. Docs: `pushrod-docs/docs/guides/canvases.md`.

**Problem Statement.** Libraries such as egui produce triangle meshes. A mesh primitive lets them draw inside a Pushrod widget on every backend, including the headless one used in tests.

**Solution / Scope.**

- `Painter::draw_mesh(vertices, indices, texture)`: positions, colors and texture coordinates, clipped to the widget.
- SDL2 and SDL3 draw it with the renderer's geometry call; the headless backend rasterises it in software for golden tests.
- Textures for meshes are created and updated through the painter.

**Acceptance Criteria.**

- The same mesh draws identically on SDL2, SDL3 and headless (golden images)
- Clipping to the widget holds

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod, SDL2 or SDL3

**Documentation.** Add `pushrod-docs/docs/guides/canvases.md` ("Canvases: SDL, egui and 3D", in **Guides**).


### 10.10 (#790): SDL canvas: draw with the SDL renderer inside a widget

**Status:** done (#790). `pushrod_sdl2::sdl_canvas::SdlCanvas` and `pushrod_sdl3::sdl_canvas::SdlCanvas`: `SdlCanvas::new(origin, size, |canvas, size, scale, data| ..)` / `with_data`, `on_event` (pointer, scroll, keyboard, text and focus input; makes the canvas focusable, so it is a Tab stop), `with_event_mask`, `continuous()` / `set_continuous` / `is_continuous`, `data` / `data_mut` / `set_data`. The closure gets the backend's `Canvas<Window>` with the widget's texture as its target (physical pixels, cleared to white), and the canvas puts back the renderer's draw color, blend mode, scale, viewport and clip afterward. It reaches the renderer through the new `Painter::native_target` (default `None`); a canvas always keeps a texture of its own. Continuous mode repaints and asks for the next tick on every `Event::Tick`; the first is asked for with `request_animation`. On the headless backend it draws a placeholder with its name, or "SDL canvas". Tests in `pushrod-sdl2/src/sdl_canvas.rs`, `pushrod-sdl2/tests/sdl_canvas.rs` and the SDL3 twins; the Showcase SDL Canvas page. Docs: `pushrod-docs/docs/guides/canvases.md`.

**Problem Statement.** Existing SDL drawing code, and libraries that draw with the SDL renderer, should work inside a Pushrod window.

*Ideas from:* Drawing areas that hand the application the native renderer: GTK's `GtkDrawingArea` and `GtkGLArea`, Qt's `QOpenGLWidget`, and render targets in SDL itself. Names, look, and behavior are Pushrod's own.

**Solution / Scope.**

- `SdlCanvas` in `pushrod-sdl2` and `pushrod-sdl3`: a draw callback receives the renderer with the widget's texture as its target, its size and scale factor.
- On-demand and continuous redraw (continuous opts out of texture caching while it runs).
- Pointer, keyboard and text input reach the callback's owner like any widget's; focus and Tab order work.
- The headless backend draws a labelled placeholder.

**Acceptance Criteria.**

- SDL drawing code renders inside the widget on both backends
- Continuous mode animates at the display rate
- Input and focus behave like other widgets

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod, SDL2 or SDL3

**Documentation.** Add `pushrod-docs/docs/guides/canvases.md` ("Canvases: SDL, egui and 3D", in **Guides**).

#### Look and behavior

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**SDL drawing inside the widget, continuous redraw, focus, and the headless placeholder**

![10.10 step set 1: SDL drawing inside the widget, continuous redraw, focus, and the headless placeholder](mockups/10.10-1.png)


### 10.11 (#791): pushrod-egui: egui inside a Pushrod widget

**Status:** done (#791). `pushrod_egui::EguiWidget::new(origin, size, |ui| ..)` / `with_data`, with `context`, `data` and `data_mut`; `pushrod_egui::egui` is the version it uses. egui runs on `Event::Tick` after input arrives, when it asks to repaint, and when the data, size or scale changes; the panel emits `Event::ValueChanged` for clicks and changes inside it. Pointer, scroll, keys, text, input methods and the text clipboard go both ways; Tab moves through egui's widgets and then leaves the panel; egui's cursors become `PointerShape`s. Drawn with `Painter::draw_mesh` (10.9) in Pushrod's flat style with Open Sans; letters are cut so that SDL copies them pixel for pixel, which keeps SDL2, SDL3 and headless the same. Paint callbacks and egui's accessibility tree are not supported. The crate is in the workspace and not published yet. Tests: `pushrod-egui/tests/egui_widget.rs`, golden tests `pushrod-sdl2/tests/egui.rs` and its SDL3 twin (1x, 1.5x, 2x), and SDL events and clipboard in both `tests/egui_input.rs`; the `egui_panel` and `egui_panel_sdl3` examples; the Showcase egui page. Docs: `pushrod-docs/docs/guides/canvases.md`.

**Problem Statement.** Developers with egui code, or who want an immediate-mode panel inside a Pushrod app, should not have to choose one library.

*Ideas from:* Immediate-mode panels inside another toolkit's window: egui's own integrations and Dear ImGui's backends. Names, look, and behavior are Pushrod's own.

**Solution / Scope.**

- `pushrod-egui` crate: an `EguiWidget` that runs an `egui::Context` each frame, draws its meshes and textures through 10.9, and translates pointer, keys, text, scroll and clipboard both ways.
- High-DPI scale passed to egui; the cursor shapes egui asks for mapped to Pushrod's pointer shapes.
- An example: an egui panel beside Pushrod widgets.

**Acceptance Criteria.**

- An egui demo window works inside a Pushrod widget, with text input and clipboard
- It looks the same on SDL2 and SDL3

**Parallelism / Dependencies.** Parallelizable. After 10.9 (#789).

**Technical Stack.** Rust, Pushrod, SDL2 or SDL3, egui

**Documentation.** Add `pushrod-docs/docs/guides/canvases.md` ("Canvases: SDL, egui and 3D", in **Guides**).

#### Look and behavior

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**An egui panel beside Pushrod widgets, typing, the clipboard, an egui window, and the placeholder**

![10.11 step set 1: an egui panel beside Pushrod widgets, typing, the clipboard, an egui window, and the placeholder](mockups/10.11-1.png)


### 10.12 (#792): GPU canvas: 3D through SDL3's GPU API

**Status:** done (#792). `pushrod_sdl3::gpu_canvas`: `use_gpu_device(formats)`, called before the first window opens, draws every window with SDL3's GPU renderer on one `sdl3::gpu::Device` shared by the process (`SDL_CreateGPURenderer`); if no device can be created, a warning is logged and the usual renderer is used. `GpuCanvas::new(origin, size, |frame, data| ..)` / `with_data`, with `on_event`, `with_event_mask`, `continuous()` / `set_continuous` / `is_continuous`, `data` / `data_mut` / `set_data` as for `SdlCanvas`. The closure gets a `GpuFrame` (`device`, `color`, `depth`, `size`, `pixel_size`, `scale`), records its own render pass into the canvas's color texture (`COLOR_FORMAT`, with a `DEPTH_FORMAT` depth buffer of the same size) and submits it; the canvas flushes the renderer first, then hands the color texture to the renderer as an `SDL_Texture` and draws it over the widget, so nothing is copied through memory. The textures follow the canvas's size and the scale factor. Without a device it draws a placeholder with its name, or "GPU canvas". Tests in `pushrod-sdl3/src/gpu_canvas.rs` and `pushrod-sdl3/tests/gpu_canvas.rs` (renders the cube on a real device where there is one); the `gpu_cube` example (`pushrod-sdl3/examples/gpu_cube`, with its shaders in SPIR-V, MSL and DXIL, compiled from HLSL); the Showcase GPU Canvas page. Docs: `pushrod-docs/docs/guides/canvases.md`.

> **Decided:** the `wgpu` trial was run first, and the canvas stays on SDL3's GPU API. See [The GPU canvas](ROADMAP_CHASSIS_WEB.md#the-gpu-canvas-decide-before-building) for the measurements.

**Problem Statement.** Viewers, editors and tools need 3D inside an application window.

*Ideas from:* 3D viewports that hand the application the GPU: Qt's `QRhiWidget` and `QOpenGLWidget`, and GTK's `GtkGLArea`. Names, look, and behavior are Pushrod's own.

**Solution / Scope.**

- On `pushrod-sdl3`, create the renderer on a GPU device and expose it to a `GpuCanvas` callback, which records its own passes into the widget's texture; flush the renderer before GPU drawing, as SDL requires.
- Shaders: the app supplies them in the formats the device asks for (SPIR-V, MSL, DXIL); an example ships a small cross-compiled set.
- Depth buffer, resize, scale factor, continuous and on-demand redraw; input as for 10.10.
- **Size L: split into device and texture setup, then the drawing callback, then the example.**

**Acceptance Criteria.**

- A spinning textured cube renders inside the widget on Linux, macOS and Windows
- Resizing and high-DPI work
- Other widgets draw over and around it correctly

**Parallelism / Dependencies.** Parallelizable. After 10.10 (#790) and the SDL3 backend (10.5, #135).

**Technical Stack.** Rust, Pushrod, SDL2 or SDL3

**Documentation.** Add `pushrod-docs/docs/guides/canvases.md` ("Canvases: SDL, egui and 3D", in **Guides**).

#### Look and behavior

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**3D inside the widget, continuous redraw, another widget drawn over it, and the placeholder**

![10.12 step set 1: 3D inside the widget, continuous redraw, another widget drawn over it, and the placeholder](mockups/10.12-1.png)


### 10.13 (#793): 3D on SDL2: offscreen rendering copied into the canvas

**Status:** done (#793). `pushrod_sdl2::gl_canvas`: `GlCanvas::new(origin, size, |frame, data| ..)` / `with_data`, with `on_event`, `with_event_mask`, `continuous()` / `set_continuous` / `is_continuous`, `data` / `data_mut` / `set_data` as for `SdlCanvas`, and `frame_time()` (a `FrameTime` of `render` and `copy`, with `total()`). The canvas creates an OpenGL 3.2 core profile context of its own on a hidden window, the first time it is painted, and keeps it for its life; the closure gets a `GlFrame` (`get_proc_address`, `framebuffer`, `size`, `pixel_size`, `scale`) with the canvas's framebuffer object (RGBA8, depth 24 and stencil 8) bound and the viewport over it. Afterward the canvas reads the picture back with `glReadPixels`, makes the context that was current before current again (SDL2's OpenGL renderer relies on it), uploads the pixels into a texture of the window's renderer, and draws it flipped over the widget, on any SDL2 renderer. The OpenGL functions it calls are loaded through SDL2, so it adds no dependency. Without OpenGL 3.2 it draws a placeholder with its name, or "GL canvas", and logs a warning once. Tests in `pushrod-sdl2/src/gl_canvas.rs` and `pushrod-sdl2/tests/gl_canvas.rs` (renders the cube where there is OpenGL); the `gl_cube` example (`pushrod-sdl2/examples/gl_cube`, with `--measure`); the Showcase GL Canvas page. Measured frame times and when to move to SDL3: `pushrod-docs/docs/guides/canvases.md#gl-canvas`.

> **Decided:** OpenGL, not `wgpu`: the copy costs about the same, and OpenGL adds nothing to the build. See [The GPU canvas](ROADMAP_CHASSIS_WEB.md#the-gpu-canvas-decide-before-building).

**Problem Statement.** SDL2 apps can't safely mix raw OpenGL with SDL's renderer, but some still need a 3D view.

*Ideas from:* OpenGL views that render into a framebuffer object of their own and are composed with the window: Qt's `QOpenGLWidget` and `QQuickWidget`, and GTK's `GtkGLArea`. Names, look, and behavior are Pushrod's own.

**Solution / Scope.**

- A `GlCanvas` fallback: render into an offscreen OpenGL framebuffer (or a wgpu texture) on a separate context, read back, and upload into the widget's texture each frame.
- Documented as slower than the SDL3 GPU canvas, with guidance on when to move to SDL3.

**Acceptance Criteria.**

- [x] The cube example runs on SDL2 through the fallback
- [x] Frame time is measured and documented

**Parallelism / Dependencies.** Parallelizable. After 10.10 (#790).

**Technical Stack.** Rust, Pushrod, SDL2 or SDL3

**Documentation.** Add `pushrod-docs/docs/guides/canvases.md` ("Canvases: SDL, egui and 3D", in **Guides**).

#### Look and behavior

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**3D drawn offscreen with OpenGL, copied in every frame, another widget drawn over it, and the placeholder**

![10.13 step set 1: 3D drawn offscreen with OpenGL, copied in every frame, another widget drawn over it, and the placeholder](mockups/10.13-1.png)

## Epic 11: Chassis: code editor (chassis-code-editor) (#141)

A lightweight code editor component ("Monaco lite", Tier 1 features only) for Chassis's code-behind view, built as its own crate on Pushrod.

**Problem.** Chassis, the visual form designer, works like the classic rapid-application-development IDEs: draw a form, double-click a control, and land in its event-handler stub to write code. That needs an embedded code editor, and none of the existing Rust code-editor components can be used in Pushrod: each is tied to its own toolkit's drawing and input.

**Scope.** A `chassis-code-editor` crate: a Pushrod widget library (1.22 (#131)) providing a `CodeEditor` widget with Tier 1 features only. **In scope:** a rope text buffer, cursors and selections, clipboard, undo and redo with typing grouped, line numbers, syntax highlighting (tree-sitter), scrolling that lays out and draws only visible lines, find, auto-indent, bracket matching, and an API that lets Chassis insert and navigate to generated code and protect it from edits. **Out of scope (Tier 2 and 3):** multiple cursors, folding, minimap, regex replace, language servers (completion, hover, diagnostics), diff view. It follows the design philosophy (flat, simple) and is usable by any Pushrod application, not only Chassis.

**Dependencies.** After the MVP. Starts once widget libraries (1.22 (#131)) exist; the view needs the glyph atlas (1.7 (#3)), Parley (1.18 (#111)), layers (1.20 (#113)), and the Container (5.3 (#58)). The designer API (11.8 (#149)) pairs with Chassis design mode (6.9 (#68)).

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 11.1 (#142) | Chassis: Code editor crate and editing core | Create `chassis-code-editor` with its text buffer, cursor and selection model, and edit commands, independent of drawing. | `architecture`, `chassis`, `code-editor`, `enhancement`, `parallelizable`, `size/M` | Y | N | M | `chassis-code-editor/ (new crate)`, `chassis-code-editor/src/buffer.rs (new)`, `chassis-code-editor/src/selection.rs (new)`, `chassis-code-editor/src/command.rs (new)` |
| 11.2 (#143) | Chassis: Code editor view: gutter, visible-line rendering, caret | The `CodeEditor` widget: draws line numbers, the visible lines, the current line, and the caret, and scrolls through files of any length. | `chassis`, `code-editor`, `enhancement`, `parallelizable`, `rendering`, `size/L`, `widget` | Y | N | L | `chassis-code-editor/src/view.rs (new)`, `chassis-code-editor/src/gutter.rs (new)` |
| 11.3 (#144) | Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods | Editing with the keyboard and mouse the way users expect from a code editor. | `chassis`, `code-editor`, `enhancement`, `input`, `parallelizable`, `size/M`, `usability`, `widget` | Y | N | M | `chassis-code-editor/src/input.rs (new)` |
| 11.4 (#145) | Chassis: Code editor undo and redo | Undo and redo every edit, with consecutive typing grouped into one step. | `chassis`, `code-editor`, `enhancement`, `parallelizable`, `size/S`, `usability` | Y | N | S | `chassis-code-editor/src/history.rs (new)` |
| 11.5 (#146) | Chassis: Code editor syntax highlighting with tree-sitter | Highlight code incrementally as it is edited, with a small, flat color scheme. | `chassis`, `code-editor`, `enhancement`, `parallelizable`, `size/M`, `text` | Y | N | M | `chassis-code-editor/src/highlight.rs (new)` |
| 11.6 (#147) | Chassis: Code editor find | A find bar inside the editor: type to search, step through matches. | `chassis`, `code-editor`, `enhancement`, `parallelizable`, `size/S`, `usability`, `widget` | Y | N | S | `chassis-code-editor/src/find.rs (new)` |
| 11.7 (#148) | Chassis: Code editor auto-indent and bracket matching | New lines keep and adjust indentation, and the bracket matching the one at the caret is boxed. | `chassis`, `code-editor`, `enhancement`, `parallelizable`, `size/S`, `usability` | Y | N | S | `chassis-code-editor/src/indent.rs (new)` |
| 11.8 (#149) | Chassis: Code editor API for the Chassis designer | Let Chassis insert, find, and protect generated code: double-click a control and land in its event handler. | `api`, `chassis`, `code-editor`, `enhancement`, `parallelizable`, `size/M` | Y | N | M | `chassis-code-editor/src/api.rs (new)` |
| 11.9 (#150) | Chassis: Code editor documentation, example, and tests | Document the code editor on the site, ship an example editor, and cover it with golden-image tests. | `chassis`, `code-editor`, `documentation`, `parallelizable`, `quality`, `size/S` | Y | N | S | `chassis-code-editor/examples/editor.rs (new)`, `chassis-code-editor/tests/ (new)`, `pushrod-docs/docs/chassis/ (new)` |

### 11.1 (#142): Chassis: Code editor crate and editing core

Create `chassis-code-editor` with its text buffer, cursor and selection model, and edit commands, independent of drawing. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Dependencies.** Requires 1.21 (#130), 1.22 (#131).

**Status:** done (#142). The `chassis-code-editor` crate with its editing core on `ropey`: `Document`, `Selection`, `Transaction`, and `EditorState` commands; no drawing code.

### 11.2 (#143): Chassis: Code editor view: gutter, visible-line rendering, caret

The `CodeEditor` widget: draws line numbers, the visible lines, the current line, and the caret, and scrolls through files of any length. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Dependencies.** Requires 11.1 (#142), 1.7 (#3), 1.18 (#111), 1.20 (#113), 5.3 (#58), 1.10 (#25), 1.24 (#137).

**Status:** done (#143). The `CodeEditor` widget in `chassis-code-editor` (`view` feature, on by default): a `Gutter` of line numbers and a pool of `EditorLine` widgets, each with its own texture, so only visible lines are drawn and typing repaints one line; current-line band, blinking 2 px caret, scroll bars, and `ViewportChanged`.

### 11.3 (#144): Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods

Editing with the keyboard and mouse the way users expect from a code editor. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Dependencies.** Requires 11.2 (#143), 1.4 (#20), 1.19 (#112), 9.4 (#96), 9.5 (#97).

**Status:** done (#144). `chassis-code-editor/src/input.rs`: the editing keys from `KeyBindings` plus Up/Down, Page Up/Down, Ctrl+Home/End, Home toggling to the first non-blank, Tab/Shift+Tab indenting selected lines, and Return; click, Shift+click, double- and triple-click, and drag selection; the clipboard through the backend; input-method composition drawn inline; `TextChanged`/`SelectionChanged` with `EditorTextChanged`/`EditorSelectionChanged` carrying the byte ranges.

### 11.4 (#145): Chassis: Code editor undo and redo

Undo and redo every edit, with consecutive typing grouped into one step. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Dependencies.** Requires 11.1 (#142), 1.15 (#81).

**Status:** done (#145). `chassis-code-editor/src/history.rs` (`History`, `EditKind`) and `EditorState::undo`, `redo`, `grouped`: consecutive typing is one step, and a pause, caret move, deletion, paste, or programmatic edit starts a new one; the selection is restored; groups make Chassis's generated edits undo with the designer change. Ctrl+Z and Ctrl+Y in the `CodeEditor` run on this history, which is the core's own: the core does not depend on the Pushrod engine, so it does not use `UndoStack`.

### 11.5 (#146): Chassis: Code editor syntax highlighting with tree-sitter

Highlight code incrementally as it is edited, with a small, flat color scheme. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Dependencies.** Requires 11.2 (#143).

**Status:** done (#146). `chassis-code-editor/src/highlight.rs` (`Highlighter`, `HighlightKind`, `HighlightSpan`, `HighlightTheme`, `register_language`) with the built-in Rust query in `chassis-code-editor/queries/rust/highlights.scm`: each transaction edits the highlighter's copy of the text and its tree-sitter tree, the next paint re-parses incrementally, and only the visible lines are queried. `CodeEditor::set_language`/`language` pick the language (plain text by default) and `set_highlight_theme` the colors; types default to the text color and only function definitions are colored, as in the mockup.

### 11.6 (#147): Chassis: Code editor find

A find bar inside the editor: type to search, step through matches. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Dependencies.** Requires 11.3 (#144), 2.6 (#32), 2.2 (#28).

**Status:** done (#147). `chassis-code-editor/src/find.rs` (`FindState`, `FindOptions`, `find_all`, `MAX_MATCHES`) searches the rope line by line with match-case and whole-word options and steps with wrap-around; the `CodeEditor` opens a find bar (a panel with the count, a `TextField`, and previous, next, and close `GlyphButton`s, sized and placed as in the mockup) with Ctrl+F, outlines the matches, selects and reveals the current one, steps with Return/Shift+Return and F3/Shift+F3, toggles the options with Alt+C and Alt+W while the editor has the focus, closes with Escape, and posts `FindChanged`. API: `open_find`, `close_find`, `set_find_text`, `find_next`, `find_previous`, `find_matches`, `set_find_options`. Docs: `pushrod-docs/docs/chassis/code-editor.md`.

### 11.7 (#148): Chassis: Code editor auto-indent and bracket matching

New lines keep and adjust indentation, and the bracket matching the one at the caret is boxed. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Dependencies.** Requires 11.3 (#144), 11.5 (#146).

**Status:** done (#148). `chassis-code-editor/src/indent.rs` (`IndentUnit`, `new_line`, `close_bracket`, `match_bracket`) holds the rules; `EditorState` adds `Command::NewLine` (Return: keeps the line's indentation, one `IndentUnit` deeper after an opening bracket, and splits `{|}` onto three lines), `Command::Type` (a closing bracket typed on a line of only indentation outdents it), and `indent_unit`/`set_indent_unit` per document. `Highlighter::is_code` uses the parse tree so brackets in strings, character literals, and comments are ignored. The `CodeEditor` boxes the bracket next to the caret and its partner with a 1 px outline (`matching_brackets`) and adds `set_indent_unit`. Example: `examples/editor.rs`. Docs: `pushrod-docs/docs/chassis/code-editor.md`.

### 11.8 (#149): Chassis: Code editor API for the Chassis designer

Let Chassis insert, find, and protect generated code: double-click a control and land in its event handler. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Dependencies.** Requires 11.4 (#145), 11.5 (#146). Pairs with 6.9 (#68) (Chassis design-mode hooks).

**Status:** done (#149). `chassis-code-editor/src/api.rs` (`Anchor`, `GuardId`, `Decoration`, `DecorationKind`, `map_range`) adds `insert_text`, `replace_range`, `insert_function`, `find_function` (tree-sitter parse tree), `select_range`, `set_caret`, guarded ranges, and decorations to `EditorState`; `EditorState::try_execute` refuses commands that would change guarded text. The `CodeEditor` adds `reveal_range` and `focus`, draws guards on a light gray band, highlights on a pale band, and gutter markers, posts `GuardedEditBlocked` for refused user edits, and reports API edits and selection changes with `TextChanged`/`SelectionChanged`. Programmatic API edits are not refused by guards. Example: `examples/designer.rs`. Docs: `pushrod-docs/docs/chassis/code-editor-api.md`.

### 11.9 (#150): Chassis: Code editor documentation, example, and tests

Document the code editor on the site, ship an example editor, and cover it with golden-image tests. **Specification:** [`docs/chassis/code-editor.md`](chassis/code-editor.md).

**Status:** done (#150). The Code editor page documents the example (`--file <path>`, Ctrl+S saves), `chassis-code-editor/tests/golden.rs` compares each mockup state of 11.2, 11.3, 11.5, 11.6, and 11.8 (nine goldens) with `tests/golden/` (11.7's states follow with #148), and `chassis-code-editor/benches/editor.rs` (opening and scrolling 100,000 lines) runs in the CI benchmark job.

**Dependencies.** Requires 11.6 (#147), 11.7 (#148), 11.8 (#149), 7.2 (#70).

## Epic 12: Pushrod Showcase: an interactive demo of every widget (#288)

One application that shows every widget Pushrod provides, live: try it, change its properties, watch its events, and read the code.

**Problem.** Pushrod is growing to dozens of standard widgets and dozens more extra widgets. Small separate examples don't scale: nobody can see everything in one place, try a widget before using it, or check that a change didn't break another widget.

**Scope.** A `pushrod-showcase` application in the workspace, growing out of the widget gallery example (7.3 (#71)): a searchable list of every widget and core feature, a live page for each with a property panel, an event log, and the source code, and a scripted run that produces the documentation screenshots. Every widget, standard or extra, must have a page; a test enforces it.

**Dependencies.** Starts once the container (5.3 (#58)), row and column layouts (5.6 (#117)), and text field (2.6 (#32)) exist; the shell (12.1 (#295)) comes first, then the other issues in parallel. Needs only MVP features, so it follows the MVP release directly.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 12.1 (#295) | Showcase application shell | The showcase window: a searchable list of pages on the left and the selected page on the right. | `documentation`, `example`, `showcase`, `size/M` | N | N | M | `pushrod-showcase/ (new crate)`, `pushrod-showcase/src/main.rs`, `pushrod-showcase/src/page.rs`, `Cargo.toml` |
| 12.2 (#296) | Showcase pages for every standard widget, with a completeness test | One page per standard widget showing its states and variations, and a test that fails when a widget has no page. | `documentation`, `example`, `parallelizable`, `showcase`, `size/M` | Y | N | M | `pushrod-showcase/src/pages/ (one file per widget)`, `pushrod-showcase/tests/completeness.rs` |
| 12.3 (#297) | Showcase property panel: change any property live | A panel listing the selected demo widget's properties; editing one updates the widget immediately. | `documentation`, `example`, `parallelizable`, `showcase`, `size/M` | Y | N | M | `pushrod-showcase/src/property_panel.rs` |
| 12.4 (#298) | Showcase event log | A panel that lists every event the demo widgets emit, as it happens. | `documentation`, `example`, `parallelizable`, `showcase`, `size/M` | Y | N | M | `pushrod-showcase/src/event_log.rs` |
| 12.5 (#299) | Showcase source view: the code for each page | Each page shows the code that builds it, checked by the compiler, with a Copy button. | `documentation`, `example`, `parallelizable`, `showcase`, `size/M` | Y | N | M | `pushrod-showcase/src/source_view.rs`, `pushrod-showcase/build.rs` |
| 12.6 (#300) | Showcase pages for core features: text, layouts, focus, dialogs, forms, and resources | Pages that demonstrate what isn't a widget: text, layouts, focus and keys, modal dialogs, forms loaded from files, and resources by ID. | `documentation`, `example`, `parallelizable`, `showcase`, `size/M` | Y | N | M | `pushrod-showcase/src/pages/core/` |
| 12.7 (#301) | Showcase in CI: scripted tour, golden screenshots, and documentation images | CI opens every page, compares it with its golden image, and publishes the screenshots the documentation uses. | `ci`, `documentation`, `example`, `parallelizable`, `showcase`, `size/M` | Y | N | M | `pushrod-showcase/tests/tour.rs`, `.github/workflows/ci.yml`, `pushrod-docs/static/img/screenshots/` |

### 12.1 (#295): Showcase application shell

**Problem Statement.** There is no single place to see what Pushrod can do. The gallery example (7.3 (#71)) is one fixed screen and will not hold dozens of widgets.

**Solution / Scope.** A `pushrod-showcase` binary crate (`cargo run -p pushrod-showcase`). Left: a search field and the list of pages, grouped (Core, Standard widgets, Layouts, Forms and resources, Extra widgets). Right: the selected page inside a scrolling container, with its title and one-line description. A `Page` trait (`name`, `group`, `description`, `build(&mut Ui) -> WidgetId`, `source()`), so adding a page is one small file. Search filters by name and description. The window is resizable; the last page is remembered. Built only from MVP widgets (buttons in a column inside a container, a text field) so it works from v0.1; it adopts the list view, split view, and tab view as they land. The gallery example's content moves into pages and `gallery.rs` becomes a thin launcher.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**The showcase: page list with search on the left, the Button page on the right**

![12.1 step set 1: The showcase: page list with search on the left, the Button page on the right](mockups/12.1-1.png)

**Typing in the search field filters the pages**

![12.1 step set 2: Typing in the search field filters the pages](mockups/12.1-2.png)

**Status:** done (#295). `pushrod-showcase` is a new workspace crate (`cargo run -p pushrod-showcase`): a `Page` trait (`name`, `group`, `description`, `build`, `source`), a `Registry` with name-and-description search, a shell with a page list and a scrolling page area, and the last page remembered in `$XDG_CONFIG_HOME/pushrod-showcase/last_page`. Eleven pages exist so far (nine gallery tiles, Row and Column, Text Field); the rest of the gallery moves in 12.2 (#296). `gallery.rs` stays a full example until then, because the benchmarks measure it.

**Acceptance Criteria.**

- [x] `cargo run -p pushrod-showcase` opens the shell with grouped pages
- [x] Search filters the page list
- [x] Adding a page needs only an implementation of `Page` and one registration line
- [ ] Gallery example content available as pages (partly: see 12.2 (#296))

**Parallelism / Dependencies.** Not parallelizable. Requires 5.3 (#58), 5.6 (#117), 2.6 (#32), 7.3 (#71).

**Technical Stack.** Rust, pushrod, pushrod-widgets

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/showcase.md` ("The Pushrod Showcase", Guides, new). Guides: update the guide or concept page covering: Introduction, Quick start (run the showcase). Rustdoc: `Page` trait. Examples: the showcase itself. Screenshots: Shell screenshot.

### 12.2 (#296): Showcase pages for every standard widget, with a completeness test

**Problem Statement.** A demo is only "all inclusive" if nothing can be left out. As widgets are added by many pull requests, pages will be forgotten unless something checks.

**Solution / Scope.** A page for each widget in `pushrod-widgets`: its common variations side by side (normal, pressed or selected, focused, disabled; sizes and options), each one live. A test walks the widget registry (6.1 (#60)) and fails if any registered widget type has no showcase page; the same test covers every widget library that registers itself, including `pushrod-extra-widgets`. From this issue on, a pull request that adds a widget adds its page (CONTRIBUTING.md).

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**The Check Box page: every state, live**

![12.2 step set 1: The Check Box page: every state, live](mockups/12.2-1.png)

**Status:** done (#296). Every type `pushrod_widgets::register` adds has a page (Glyph Button, Slider, Image, and Panel are new); a page lists its types in `Page::widget_types`, and `pushrod-showcase/tests/completeness.rs` fails, naming the type, when one has none. A new widget library adds its `register` call to that test. Widgets that are not registered (Container, Scroll Bar, Alert, Custom Paint) are outside the test. The Image page shows the missing-file box, as no sample bitmap ships.

**Acceptance Criteria.**

- [x] Every registered standard widget has a page
- [x] The completeness test fails when a registered type has no page
- [x] CONTRIBUTING.md states the rule

**Parallelism / Dependencies.** Parallelizable. Requires 12.1 (#295), 6.1 (#60).

**Technical Stack.** Rust, pushrod, pushrod-widgets

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/showcase.md` ("The Pushrod Showcase", Guides, update). Guides: update the guide or concept page covering: Contributing (every widget has a showcase page). Rustdoc: n/a. Examples: one page per widget. Screenshots: Per-widget screenshots.

### 12.3 (#297): Showcase property panel: change any property live

**Problem Statement.** Seeing fixed variations doesn't answer "what happens if I set this?". Trying a property should not require writing code.

**Solution / Scope.** Clicking a widget on a page selects it (outlined). A panel lists its properties from introspection (6.2 (#61)), each with a simple editor: text field, check box, number field, or choice by cycling. Edits apply at once; Reset restores the page. When `pushrod-extra-widgets` is present, the panel uses its property grid (extra-widgets 4.5 (#52)) instead.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**A button selected on its page; its text and disabled flag changed in the property panel**

![12.3 step set 1: A button selected on its page; its text and disabled flag changed in the property panel](mockups/12.3-1.png)

**Status:** done (#297). Pressing a widget on a page selects it: the page root (`PageRoot`) sees the press in the capture phase, so widgets that consume their own press still work, and posts a `PickRequest`. The selected widget gets a blue outline and `pushrod-showcase/src/property_panel.rs` lists `Widget::properties` with a check box (bool), a text field (number, text, `#rrggbb[aa]` color), or a cycling button (`align_*`); edits go through `Ui::set_widget_property` and emit `PropertyChanged`. **Reset** rebuilds the page. `pushrod-extra-widgets` does not exist yet, so its property grid (4.5 (#52)) is not used.

**Acceptance Criteria.**

- [x] Selecting a demo widget lists its properties
- [x] Edits apply immediately; Reset restores
- [x] Works for any registered widget without per-widget code

**Parallelism / Dependencies.** Parallelizable. Requires 12.2 (#296), 6.2 (#61).

**Technical Stack.** Rust, pushrod, pushrod-widgets

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/showcase.md` ("The Pushrod Showcase", Guides, update). Guides: none beyond the pages listed; link it from related guides where useful. Rustdoc: n/a. Examples: the property panel. Screenshots: Panel screenshot.

### 12.4 (#298): Showcase event log

**Problem Statement.** Pushrod's widgets are driven by events and callbacks; learning which event fires when is half of learning a widget.

**Solution / Scope.** A panel at the bottom of the window: each widget event (`Clicked`, `Toggled`, `ValueChanged`, ...) and, optionally, each engine event (9.10 (#109)) is appended with its widget ID and payload. Filter by kind; Clear; pause. Clicking a line outlines the widget that emitted it.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**Clicking and toggling on a page; the events appear in the log**

![12.4 step set 1: Clicking and toggling on a page; the events appear in the log](mockups/12.4-1.png)

**Status:** done (#298). `pushrod-showcase/src/event_log.rs` adds the log under the page: each widget event (`Clicked`, `Toggled`, `ValueChanged`, ...) is appended with its widget ID and payload, newest last, for the last 200 events. *Engine events* switches on the engine events that follow from what you do on the page (`FocusChanged`, `PropertyChanged`, ...); the ones the log itself causes are never offered. **Kind** cycles a filter, **Clear** empties the log, **Pause** stops recording, and clicking a line selects and outlines the widget that emitted it.

**Acceptance Criteria.**

- [x] Widget events appear as they happen with ID and payload
- [x] Engine events can be switched on
- [x] Filter, clear, and pause

**Parallelism / Dependencies.** Parallelizable. Requires 12.1 (#295), 9.10 (#109).

**Technical Stack.** Rust, pushrod, pushrod-widgets

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/showcase.md` ("The Pushrod Showcase", Guides, update). Guides: none beyond the pages listed; link it from related guides where useful. Rustdoc: n/a. Examples: the event log. Screenshots: Log screenshot.

### 12.5 (#299): Showcase source view: the code for each page

**Problem Statement.** A demo that shows a widget but not how to create it sends people to the documentation to find the same thing again.

**Solution / Scope.** A Source toggle on every page shows the page's own `build` function, embedded at compile time from the page's source file (so it cannot go stale), in a monospaced, scrolling, selectable label. Copy puts it on the clipboard. The same snippets are what the documentation site's widget pages include.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**The Source toggle shows the code that builds the page**

![12.5 step set 1: The Source toggle shows the code that builds the page](mockups/12.5-1.png)

**Status:** done (#299). `pushrod-showcase/build.rs` copies each page's `build` function out of its file at compile time (`src/extract.rs`); `src/source_view.rs` shows it in a scrolling code view with a **Copy** button, behind a **Source** toggle in the page header. Ctrl/Command+A selects the code and Ctrl/Command+C copies it. The built-in font is proportional, so indentation is kept by position rather than by a monospaced face.

**Acceptance Criteria.**

- [x] Every page shows its real source
- [x] Copy places it on the clipboard
- [x] Documentation pages include the same snippets

**Parallelism / Dependencies.** Parallelizable. Requires 12.2 (#296), 1.27 (#290).

**Technical Stack.** Rust, pushrod, pushrod-widgets

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/showcase.md` ("The Pushrod Showcase", Guides, update). Guides: update the guide or concept page covering: Writing documentation (snippets come from showcase pages). Rustdoc: n/a. Examples: the source view. Screenshots: n/a.

### 12.6 (#300): Showcase pages for core features: text, layouts, focus, dialogs, forms, and resources

**Problem Statement.** Much of Pushrod is behavior rather than widgets. Layouts, keyboard focus, modal dialogs, and resource loading need to be seen working as much as buttons do.

**Solution / Scope.** Pages for: text (fonts, truncation 1.26 (#289), wrapping 1.27 (#290)), per-state appearance, focus and Tab order, row, column, and form layouts (resize the page to watch them reflow), modal dialogs and alerts, a form loaded from a resource file with typed IDs, and images and strings by ID. Later features (drag and drop, undo, actions, more layouts, multiple windows) add their page in their own pull request.

#### Look and behavior (proposed)

Each image shows the widget step by step, drawn in Pushrod's current style; blue notes name the event emitted. Mockups come from [`docs/mockups/generate.py`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/mockups/generate.py): edit a frame there and re-run it to change the design, and update this section.

**The Form layout page at two window widths**

![12.6 step set 1: The Form layout page at two window widths](mockups/12.6-1.png)

**Status:** done (#300). New pages: Appearance, Focus and Tab, Dialogs and Alerts (Core); Form Layout (Layouts); Form from a Resource File, Strings and Images by ID (Forms and resources). Text and Row and Column already existed. The form page's width slider stands in for resizing the window. The forms come from `pushrod-showcase/resources/showcase.prsc`, written by `resources::build` (`cargo run -p pushrod-showcase --example make_resources`). Pages live flat in `src/pages/`, like the others, not in a `core/` folder.

**Acceptance Criteria.**

- [x] A page for each MVP core feature listed
- [x] Layout pages reflow when resized
- [x] The forms page loads a real resource file

**Parallelism / Dependencies.** Parallelizable. Requires 12.1 (#295), 5.7 (#118), 6.7 (#66), 6.10 (#153).

**Technical Stack.** Rust, pushrod, pushrod-widgets

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/showcase.md` ("The Pushrod Showcase", Guides, update). Guides: none beyond the pages listed; link it from related guides where useful. Rustdoc: n/a. Examples: core feature pages. Screenshots: Per-page screenshots.

### 12.7 (#301): Showcase in CI: scripted tour, golden screenshots, and documentation images

**Problem Statement.** An all-inclusive demo is also the best regression test: if every page renders as before, every widget still draws correctly. And the documentation needs a screenshot of each widget that is never out of date.

**Solution / Scope.** `--tour` runs the showcase headless with the test painter: it visits every page, renders it, and compares it with a golden image (7.2 (#70)). `--screenshots <dir>` writes the page images that the documentation site's widget pages show. CI runs the tour on every pull request and uploads differing images as artifacts.

**Status:** done (#301). `pushrod-showcase --tour` renders every page with SDL's software renderer (the test painter of 7.2 (#70)) and compares it with `pushrod-showcase/tests/golden/showcase-<page>.png`; `--tour --update-golden` rewrites them. `--screenshots <dir>` writes `showcase-page-<page>.png`, which are in `pushrod-docs/static/img/screenshots/`. The tour runs in the CI **golden** job and its diffs go to the `golden-diff` artifact. The tour is `src/tour.rs` and its tests are `tests/tour.rs`.

**Acceptance Criteria.**

- [x] The tour visits every page and compares golden images in CI
- [x] Documentation screenshots are generated, not hand-made
- [x] Differences are uploaded as artifacts

**Parallelism / Dependencies.** Parallelizable. Requires 12.2 (#296), 7.2 (#70).

**Technical Stack.** Rust, pushrod, pushrod-widgets

**Documentation.** Docusaurus page: `pushrod-docs/docs/guides/showcase.md` ("The Pushrod Showcase", Guides, update). Guides: update the guide or concept page covering: Contributing (CI), Writing documentation (screenshots). Rustdoc: n/a. Examples: n/a. Screenshots: all widget screenshots.

## Epic 13: Competitive readiness (#795)

Added 2026-12-20. Make Pushrod's case against egui, iced and Slint in public, and close the gaps they win on.

**Problem.** egui is the easiest to learn and runs on the web; iced has a clear state model; Slint has live preview, a stable API and embedded reach. Reviews check accessibility and input methods first. Pushrod has a visual designer none of them has, but nothing proves its platform support in one place, its state model is callbacks and bindings, and there are no published numbers.

**Scope.** Prove (13.1 conformance, 13.2 the survey task, 13.6 benchmarks) in Chassis v2; then a reactive state layer (13.3, 13.4) before Chassis v3's data epic, and embedding in existing SDL apps (13.5) and kiosks without a desktop (13.7) in v3's integration phase. Not pursued: microcontrollers (Slint's ground; SDL can't go there).

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| 13.1 (#796) | Platform conformance, tested and published | A table of what Pushrod supports on each platform (screen readers, input methods, high-DPI, right-to-left, Wayland, X11), each cell backed by a test in CI. | `accessibility`, `enhancement`, `parallelizable`, `quality`, `size/M` | Y | N | M | `docs/conformance/ (new)`, `scripts/conformance.py (new)`, `pushrod-docs` |
| 13.2 (#797) | The survey task: Pushrod's answer to the standard Rust GUI comparison | Build the small app that Rust GUI surveys use to compare libraries, in Pushrod and in Chassis, and publish the result. | `documentation`, `enhancement`, `parallelizable`, `size/S` | Y | N | S | `examples/survey_task.rs (new)`, `pushrod-docs` |
| 13.3 (#798) | Reactive state: signals and computed values | Optional signals and computed values that update bound widget properties automatically, on top of property bindings. | `core`, `enhancement`, `parallelizable`, `size/M` | Y | N | M | `src/state/ (new)`, `pushrod-docs` |
| 13.4 (#799) | Observable lists bound to list, table and tree views | A model whose inserts, removes and moves update list, table and tree views by themselves. | `core`, `enhancement`, `parallelizable`, `size/M` | Y | N | M | `src/state/list.rs (new)`, `pushrod-widgets`, `pushrod-extra-widgets` |
| 13.5 (#800) | Embed Pushrod in an existing SDL application | Draw Pushrod widgets into a renderer and window the application already owns, and feed it the application's events. | `enhancement`, `parallelizable`, `rendering`, `size/M` | Y | N | M | `pushrod-sdl2/src/embed.rs (new)`, `pushrod-sdl3/src/embed.rs (new)`, `examples/embedded_menu.rs (new)` |
| 13.6 (#801) | Published benchmarks against egui, iced and Slint | The same small app in each library, measured for startup time, memory, binary size and frame time, in CI, with results published. | `enhancement`, `parallelizable`, `performance`, `size/M` | Y | N | M | `benches/compare/ (new)`, `pushrod-docs` |
| 13.7 (#802) | Kiosks and single-board computers without a desktop | Run Pushrod full screen on Linux with no desktop (SDL's KMSDRM), documented for Raspberry Pi and similar boards. | `enhancement`, `parallelizable`, `platform`, `portability`, `size/M` | Y | N | M | `pushrod-docs`, `.github/workflows` |

### 13.1 (#796): Platform conformance, tested and published

**Problem Statement.** Reviews of Rust GUI libraries check accessibility and input methods first. Pushrod has the features (accessibility, input methods, high-DPI, right-to-left), but nothing proves them in one place.

**Solution / Scope.**

- A conformance page in the docs: rows (screen reader exposure, Narrator, VoiceOver, Orca; input methods for Japanese, Chinese, Korean; high-DPI and fractional scaling; right-to-left layout; Wayland and X11; keyboard-only use) and columns (Linux, macOS, Windows).
- Each cell links to the test that proves it (headless tests, golden images, accessibility-tree snapshots) or is marked "checked by hand" with the date and version.
- CI regenerates the table; a regression turns a cell red in the pull request.

**Acceptance Criteria.**

- The table is generated from tests in CI
- Every "yes" links to a test or a dated hand check
- A deliberate regression shows in the pull request

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod

**Documentation.** The page or guide for the feature in `pushrod-docs/`.

### 13.2 (#797): The survey task: Pushrod's answer to the standard Rust GUI comparison

**Problem Statement.** People choosing a Rust GUI library read surveys that build the same small app in each one. Pushrod should be there, passing.

**Solution / Scope.**

- Build the survey's standard task (a small form with text input, a list and a button, with accessibility and input-method checks) as an example, once by hand and once in Chassis.
- A docs page with screenshots, the code, and how it meets each check; submit a pull request to areweguiyet.com's listing with a link.

**Acceptance Criteria.**

- The example passes each of the survey's checks
- The page and the listing are published

**Parallelism / Dependencies.** Parallelizable. After 13.1 (#796).

**Technical Stack.** Rust, Pushrod

**Documentation.** The page or guide for the feature in `pushrod-docs/`.

### 13.3 (#798): Reactive state: signals and computed values

**Problem Statement.** State-heavy apps in Pushrod are written with callbacks and bindings. iced and Slint win developers with a clear state model; Pushrod needs an equally clear, optional one.

**Solution / Scope.**

- `Signal<T>` (read, set, update), `Computed<T>` (derived from other signals, recalculated on change), and effects; all on the UI thread, no runtime.
- Bind a signal to any widget property (two-way where it makes sense) through the existing bindings (9.6, #98).
- Batching so many changes repaint once; no cycles (detected and reported).
- Opt-in: callbacks keep working unchanged.

**Acceptance Criteria.**

- A counter, a form with computed totals, and an enabled-when rule need no callbacks
- Many changes in one handler repaint once
- Cycles are reported, not looped

**Parallelism / Dependencies.** Parallelizable. After property bindings (9.6, #98).

**Technical Stack.** Rust, Pushrod

**Documentation.** The page or guide for the feature in `pushrod-docs/`.

### 13.4 (#799): Observable lists bound to list, table and tree views

**Problem Statement.** Keeping a list view in step with a `Vec` by hand is the most common state bug in GUI code.

**Solution / Scope.**

- `ObservableVec<T>` and a tree equivalent, emitting insert, remove, move and update changes.
- List, table, tree and data grid views take one as their model and apply changes incrementally, keeping selection and scroll position.
- Sorting and filtering as views on the model.

**Acceptance Criteria.**

- Inserts, removes and moves update the views without a full reload
- Selection and scroll position survive changes
- 10,000 changes in a batch stay responsive

**Parallelism / Dependencies.** Parallelizable. After 13.3 (#798).

**Technical Stack.** Rust, Pushrod

**Documentation.** The page or guide for the feature in `pushrod-docs/`.

### 13.5 (#800): Embed Pushrod in an existing SDL application

**Problem Statement.** Games and media apps built on SDL want menus, inventories, editors and tools without giving up their own window and loop. The other Rust GUI libraries want to own the window.

**Solution / Scope.**

- An embedding API in `pushrod-sdl2` and `pushrod-sdl3`: create an engine on the app's window and renderer, pass it the app's SDL events, and call `draw` inside the app's frame (with a target rectangle, over or under the app's own drawing).
- Pushrod never polls events or presents frames itself in this mode.
- An example: a small SDL game with a Pushrod pause menu and settings dialog.

**Acceptance Criteria.**

- The example game draws Pushrod menus inside its own loop on SDL2 and SDL3
- Input goes to Pushrod only when it should (focus and capture rules)
- Pushrod never presents or polls in embedded mode

**Parallelism / Dependencies.** Parallelizable. None.

**Technical Stack.** Rust, Pushrod

**Documentation.** The page or guide for the feature in `pushrod-docs/`.

### 13.6 (#801): Published benchmarks against egui, iced and Slint

**Problem Statement.** Claims of being light and fast persuade no one without numbers measured the same way for everyone.

**Solution / Scope.**

- A benchmark app (the survey task plus a 10,000-row list and an animated view) written in Pushrod, egui, iced and Slint, in a separate repository folder that doesn't ship.
- Measures: cold start to first frame, resident memory, release binary size, frame time while scrolling and animating; on Linux in CI, macOS and Windows by hand.
- A results page regenerated from CI, with the method and the versions; Pushrod's weak spots shown as plainly as its strong ones.

**Acceptance Criteria.**

- All four apps build and run in CI
- The page shows each measure with method and versions
- Results regenerate on each release

**Parallelism / Dependencies.** Parallelizable. After 13.2 (#797).

**Technical Stack.** Rust, Pushrod

**Documentation.** The page or guide for the feature in `pushrod-docs/`.

### 13.7 (#802): Kiosks and single-board computers without a desktop

**Problem Statement.** Kiosks, instrument panels and appliances run one app on a small Linux board, often with no desktop. SDL supports this; Pushrod should document and test it.

**Solution / Scope.**

- Run with SDL's KMSDRM video driver (no X11 or Wayland), touch input, and the on-screen keyboard (extra widgets 7.12).
- A guide for Raspberry Pi OS Lite: install, autostart with systemd, screen rotation, touch calibration, hiding the pointer.
- A CI build for `aarch64` Linux, and a checked-by-hand entry in the conformance table (13.1).

**Acceptance Criteria.**

- An example runs full screen on a Raspberry Pi with no desktop
- Touch and the on-screen keyboard work
- The guide is published

**Parallelism / Dependencies.** Parallelizable. After 13.1 (#796) and extra widgets 7.12 (#786).

**Technical Stack.** Rust, Pushrod

**Documentation.** The page or guide for the feature in `pushrod-docs/`.


## Work Order

Work in this order. Items in the same step can be done in parallel unless their dependencies say otherwise.

**1. Foundation (do first, mostly parallel)**

- 1.21 (#130) Split the standard widgets into the pushrod-widgets crate — MVP v0.1
- 7.1 (#69) CI: build, test, clippy, fmt, doc with SDL2 — MVP v0.1
- 7.8 (#122) Documentation site: build pushrod-docs in CI and publish it — MVP v0.1
- 9.1 (#93) Event vocabulary: modern event names and structure — MVP v0.1
- 10.2 (#106) Backend-neutral paint API (SDL2 backend by default) — MVP v0.1
- 1.1 (#19) Widget behavior flags and visual states — MVP v0.1
- 1.2 (#6) Event masks for the run loop and for widgets — MVP v0.1
- 9.10 (#109) Engine events: every internal action Pushrod performs emits an event — MVP v0.1
- 9.11 (#124) Event-loop style: keep parity with callbacks — MVP v0.1
- 1.3 (#7) Broadcast events to all interested widgets — MVP v0.1
- 1.6 (#22) Callback registry for every widget event — MVP v0.1
- 1.13 (#78) Custom application events with payloads — MVP v0.1
- 1.18 (#111) Text layout engine: Parley for shaping, bidi, line breaking, and font fallback (with an SDL2 compatibility gate) — MVP v0.1
- 1.7 (#3) GPU text: font cache with a glyph atlas texture — MVP v0.1
- 7.3 (#71) Widget gallery example — MVP v0.1
- 7.6 (#114) Module boundaries and written specs with conformance tests — MVP v0.2

**2. Input model**

- 9.2 (#94) Event propagation: capture, target, and bubble phases with handled/ignored — MVP v0.1
- 9.4 (#96) Reusable input controllers: click, drag, scroll, hover, long-press, key — MVP v0.1
- 1.4 (#20) Keyboard focus, Tab order, and Return/Escape — MVP v0.1
- 1.19 (#112) Input method (IME) support: composition text and candidate window — MVP v0.2
- 1.17 (#104) Per-state appearance: colors, border, and font for each visual state — MVP v0.1
- 1.26 (#289) Text truncation: shorten text that doesn't fit with an ellipsis — MVP v0.1
- 1.27 (#290) Wrapped text: multi-line labels that reflow — MVP v0.1
- 1.12 (#76) Keyboard mnemonics: underlined shortcut letters — MVP v0.2
- 1.5 (#21) Timers and idle callbacks — MVP v0.1
- 10.6 (#134) Backend crates: keep SDL out of the core and the widgets — MVP v0.1
- 1.25 (#138) Errors: return Result instead of panicking — MVP v0.1
- 1.24 (#137) Fonts: shared font handles and a built-in default font — MVP v0.1
- 1.23 (#136) Public API polish before publishing: builders, prelude, and stability — MVP v0.1

**3. Core dialog widgets**

- 2.10 (#36) Custom paint widget (closure-drawn) — MVP v0.1
- 2.1 (#27) Boxed label widget — MVP v0.1
- 2.14 (#83) Separator line — MVP v0.1
- 3.3 (#41) Group box (titled frame) — MVP v0.1
- 2.7 (#33) Image widget — MVP v0.1
- 2.2 (#28) Glyph button (small single-character button) — MVP v0.1
- 2.3 (#29) Button behaviors: default, cancel, toggle, activate-on-press, dismiss dialog — MVP v0.1
- 2.4 (#30) Check box with indeterminate state — MVP v0.1
- 2.5 (#31) Radio buttons and radio groups — MVP v0.1
- 4.1 (#48) Progress bar — MVP v0.1
- 3.2 (#40) Slider — MVP v0.1
- 2.6 (#32) Text field: single-line entry with input masks, validation, and numeric mode — MVP v0.1

**4. Composition**

- 5.1 (#56) Clip children to their parent's bounds — MVP v0.1
- 5.2 (#57) Composite widgets: build widgets from parts that applications can retrieve and modify — MVP v0.1
- 5.5 (#116) Layout manager foundation: Layout trait, size hints, measure and arrange — MVP v0.1
- 5.6 (#117) Row and column layouts — MVP v0.1
- 5.7 (#118) Form layout: aligned label and field rows — MVP v0.1
- 3.1 (#39) Scroll bar — MVP v0.1
- 5.3 (#58) Container: a scrollable viewport onto fixed-size content — MVP v0.1
- 7.2 (#70) Golden-image rendering tests — MVP v0.1
- 7.7 (#115) Performance benchmarks and budgets — MVP v0.1
- 1.10 (#25) High-DPI rendering and window resize — MVP v0.1
- 7.9 (#139) Easy installation: bundled SDL, static linking, and platform guides — MVP v0.1

**5. Forms runtime**

- 6.1 (#60) Widget registry and factory — MVP v0.2
- 6.2 (#61) Property introspection: list, get, and set widget properties by name — MVP v0.2
- 1.14 (#80) Accessibility: expose widgets to screen readers — MVP v0.2
- 6.3 (#62) Form file format (binary, versioned) — MVP v0.2
- 6.4 (#63) Form loader: build a form from a file with stable IDs — MVP v0.2
- 6.5 (#64) Form writer: save a widget subtree to a file — MVP v0.2
- 6.6 (#65) Generate ID constants from a form file — MVP v0.2
- 6.11 (#154) Resource kinds: strings, images, icons, files, menus, and alerts — MVP v0.2
- 6.12 (#155) Typed resource IDs: generated constants per resource kind — MVP v0.2
- 6.10 (#153) Resource manager: load resource sets and get resources by ID — MVP v0.2
- 1.8 (#23) Edit the widget tree at run time: remove, reparent, reorder — MVP v0.1
- 6.7 (#66) Modal dialogs: run a form until a dismissing control is chosen — MVP v0.1
- 2.9 (#35) Alert dialog — MVP v0.1

**6. MVP release**

- 7.10 (#140) Reference application: a real app built only with Pushrod — MVP v0.1
- 7.4 (#72) Guide: writing widgets and composites — MVP v0.1
- 7.5 (#73) Changelog, Cargo metadata, and crates.io release — MVP v0.1

**7. Showcase (right after the MVP; pages keep growing with each widget)**

- 12.1 (#295) Showcase application shell
- 12.2 (#296) Showcase pages for every standard widget, with a completeness test
- 12.3 (#297) Showcase property panel: change any property live
- 12.4 (#298) Showcase event log
- 12.5 (#299) Showcase source view: the code for each page
- 12.6 (#300) Showcase pages for core features: text, layouts, focus, dialogs, forms, and resources
- 12.7 (#301) Showcase in CI: scripted tour, golden screenshots, and documentation images

**8. After MVP: events and commands**

- 9.3 (#95) Event filters: observe or intercept another widget's events
- 9.5 (#97) Actions and keyboard shortcuts: shared commands for menus, toolbars, and buttons
- 9.6 (#98) Property bindings: keep two properties in sync
- 9.7 (#99) Callback handles: disconnect, block, and unblock
- 9.8 (#100) Drag and drop within the application
- 9.9 (#101) Pointer cursor per widget
- 1.11 (#26) Application lifecycle: startup and close-request callbacks
- 1.15 (#81) Undo and redo command stack
- 10.1 (#105) Drawing modes: live or outline feedback while moving and resizing

**9. After MVP: widgets**

- 5.4 (#59) Autoresizing (keep margins or stretch on resize)
- 5.8 (#119) Grid layout
- 5.9 (#120) Stack layout (one child visible at a time)
- 5.10 (#121) Flow layout (wrapping rows)
- 4.5 (#52) List view
- 4.2 (#49) Spin box
- 4.4 (#51) Tab view
- 4.6 (#53) Combo box
- 4.9 (#92) Table view
- 3.6 (#44) Choice button: pop-up list and click-to-cycle modes
- 3.10 (#90) Expander (collapsible section)
- 2.11 (#37) Menu bar and drop-down menus (drawn by Pushrod)
- 2.13 (#77) Tooltips
- 2.21 (#125) Image button
- 2.15 (#84) Toolbar
- 2.16 (#85) Status bar
- 2.17 (#86) Switch (on/off slide toggle)
- 2.18 (#87) Multi-line text area
- 2.19 (#88) Context menus
- 2.20 (#89) Message bar (non-modal inline notice)
- 2.8 (#34) Icon widget (picture with caption)
- 2.12 (#38) File chooser dialog (drawn by Pushrod)
- 2.22 (#126) Link label
- 4.10 (#128) Busy spinner
- 3.9 (#47) Split view (panes with draggable dividers)
- 2.23 (#291) Selectable label text
- 2.24 (#292) Count badge on buttons, tabs, and rows
- 4.11 (#293) Empty-state text for list, table, and other views
- 4.12 (#294) Arithmetic in number fields

**10. After MVP: platform and Chassis**

- 1.9 (#24) Dirty-rectangle redraw
- 1.16 (#82) Multiple windows: separate OS windows, each with its own engine
- 6.8 (#67) Bind actions by name from form files
- 6.9 (#68) Design-mode hooks for Chassis
- 10.3 (#107) no_std + alloc core crate (dropped)
- 1.20 (#113) Layers and invalidation: cache hints, texture memory budget, incremental pipeline
- 1.22 (#131) Widget libraries: extend or replace pushrod-widgets
- 10.5 (#135) SDL3 backend (pushrod-sdl3)
- 6.13 (#156) Event metadata in the widget registry

**11. Public release hardening, text input, and polish**

- 1.30 (#452) Recover from GPU render target and device resets
- 7.12 (#455) Logging through the `log` facade: no stray prints, no silently dropped errors
- 7.11 (#454) Texture lifetime safety: leak soak test, AddressSanitizer, and documented unsafe
- 7.13 (#456) Panic boundaries: no unwinding across FFI, and a written panic policy
- 7.14 (#459) CI: build and test every optional feature, and minimal dependency versions
- 7.15 (#460) Run the core crate's tests under Miri
- 7.16 (#461) Fuzz and property tests for form files, resources, masks, validators, and text editing
- 7.17 (#462) Security policy and supply chain: SECURITY.md, cargo-deny, and Dependabot
- 1.28 (#440) Text editing key bindings per platform, replaceable by the application
- 1.29 (#442) Primary selection on X11 and Wayland: select to copy, middle-click to paste
- 2.25 (#441) Caps Lock indicator in password fields
- 2.26 (#443) Text field context menu: Cut, Copy, Paste, Delete, Select All
- 1.31 (#465) Keyboard-only focus ring: show the focus outline after keyboard navigation, hide it after mouse clicks
- 6.14 (#466) Form validation: field errors, an error summary, and OK only when the form is valid
- 1.32 (#467) Remember window and layout state: size, position, split positions, column widths, and more
- 1.33 (#468) Locale: number and date formatting, and translations of Pushrod's own text
- 1.34 (#469) Animation: move and resize widgets smoothly over time, with easing, and turn it off for reduced motion
- 8.3 (#470) Follow system preferences: high contrast, reduced motion, text size, and dark mode
- 5.11 (#471) Right-to-left layout: mirror rows, forms, scroll bars, menus, and dialog buttons
- 9.12 (#472) Touch and trackpad gestures: pinch, two-finger pan, and kinetic scrolling
- 1.35 (#473) Render a widget to an image

**12. After MVP: Chassis code editor**

- 11.1 (#142) Chassis: Code editor crate and editing core
- 11.2 (#143) Chassis: Code editor view: gutter, visible-line rendering, caret
- 11.3 (#144) Chassis: Code editor input: keyboard, mouse selection, clipboard, input methods
- 11.4 (#145) Chassis: Code editor undo and redo
- 11.5 (#146) Chassis: Code editor syntax highlighting with tree-sitter
- 11.6 (#147) Chassis: Code editor find
- 11.7 (#148) Chassis: Code editor auto-indent and bracket matching
- 11.8 (#149) Chassis: Code editor API for the Chassis designer
- 11.9 (#150) Chassis: Code editor documentation, example, and tests

**13. Distant future**

- 10.7 (#481) Tray icon with Pushrod's own artwork and a Pushrod-drawn menu (SDL3)
- 10.8 (#482) System notifications (toast while visible, the system's notification while hidden)
- 8.1 (#74) Theme for colors and metrics (future)
- 8.2 (#75) Skins: image-based widget rendering (future)

## Parked

Considered and closed as *not planned*, to keep Pushrod focused on usability. Each can be reopened if real applications need it.

| Issue | Title | Why parked |
|---|---|---|
| 3.5 (#43) | Labeled field rows | Text fields with built-in labels (2.6 (#32)) cover this. |

### Research backlog

Open issues that are not scheduled. Each says what would have to change before work starts.

| Issue | Title | Reopen when |
|---|---|---|
| 10.4 (#108) | Research: Atari ST / TOS backend | Rust's m68k target reliably builds `core` and `alloc` for a plain 68000, and a Rust `.PRG` runs in Hatari. |

### Moved to pushrod-extra-widgets

Larger and compound widgets live in the separate `pushrod-extra-widgets` crate, outside the Pushrod MVP, so the standard set stays simple ([extra widgets roadmap](ROADMAP_EXTRA_WIDGETS.md)). Their issues keep their numbers.

| Widget | Now | Issue |
|---|---|---|
| [Segmented control](extra-widgets/segmented-control.md) | extra-widgets 2.2 | [#50](https://github.com/KenSuenobu/rust-pushrod/issues/50) |
| [Dial (rotary knob)](extra-widgets/dial.md) | extra-widgets 2.4 | [#127](https://github.com/KenSuenobu/rust-pushrod/issues/127) |
| [Level indicator (meter)](extra-widgets/level-indicator.md) | extra-widgets 2.5 | [#54](https://github.com/KenSuenobu/rust-pushrod/issues/54) |
| [Tool palette (grid of tool buttons)](extra-widgets/tool-palette.md) | extra-widgets 2.6 | [#42](https://github.com/KenSuenobu/rust-pushrod/issues/42) |
| [Date picker](extra-widgets/date-picker.md) | extra-widgets 3.2 | [#91](https://github.com/KenSuenobu/rust-pushrod/issues/91) |
| [Color well and color picker](extra-widgets/color-picker.md) | extra-widgets 3.4 | [#46](https://github.com/KenSuenobu/rust-pushrod/issues/46) |
| [Font chooser](extra-widgets/font-chooser.md) | extra-widgets 3.5 | [#129](https://github.com/KenSuenobu/rust-pushrod/issues/129) |
| [Tree view (outline)](extra-widgets/tree-view.md) | extra-widgets 4.1 | [#55](https://github.com/KenSuenobu/rust-pushrod/issues/55) |
| [Column browser](extra-widgets/column-browser.md) | extra-widgets 4.2 | [#45](https://github.com/KenSuenobu/rust-pushrod/issues/45) |

## Existing issues

| Issue | Status |
|---|---|
| #4 Create Button | Closed by #10 |
| #9 Add mutability to handle_event | Closed by #10 |
| #6 Add event mask to widgets | Reformatted as 1.2 (#6) |
| #7 Add broadcast of specific events | Reformatted as 1.3 (#7) |
| #3 Move FontCache to WidgetCache | Reformatted as 1.7 (#3) (now a GPU glyph atlas) |
| #10 core modernization | Event names will be modernized by 9.1 (#93) |
| #1, #8 crates.io releases | Answered by 7.5 (#73) |

## Sources

- [GEM AES object structure (flags, states, object tree)](https://www.seasip.info/Gem/aestruct.html)
- [FreeMiNT AES docs: object tree fundamentals](https://freemint.github.io/tos.hyp/en/aes_fundamentals.html)
- [Shift Interface resource editor (Atari)](https://atariuptodate.de/en/1277/interface)
- [OpenStep specification: controls and target/action](https://www.ict.griffith.edu.au/teaching/2501ICT/archive/resources/OpenStepSpec/ApplicationKit/Classes/NSControl.html)
- [Apple: Target-Action](https://developer.apple.com/library/archive/documentation/General/Devpedia-CocoaApp-MOSX/TargetAction.html)
- [AmigaOS GadTools autodoc (gadget kinds, underlined keyboard equivalents)](https://amigadev.grimore.org/Includes_and_Autodocs_2._guide/node05a3.html)
- [ICS: Motif widget descriptions](https://motif.ics.com/book/export/html/341)
- [Motif reference: form attachments](https://man.archlinux.org/man/XmForm.3.en)
- [O'Reilly Motif Programming Manual: keyboard traversal](https://www.oreilly.com/library/view/volume-6a-motif/9780596000431/chapter-44.html)
- [MAME wiki: Intergraph InterPro / CLIX / Environ V](https://wiki.mamedev.org/index.php/Driver:InterPro)
- [Qt: The Event System (accept/ignore, event filters, posting custom events)](https://doc.qt.io/qt-6/eventsandfilters.html)
- [Qt: QAction (shared commands for menus, toolbars, shortcuts)](https://doc.qt.io/qt-6/qaction.html)
- [GTK 4: input handling (event controllers, capture/target/bubble phases)](https://docs.gtk.org/gtk4/input-handling.html)
- [GObject: property bindings (GBinding)](https://docs.gtk.org/gobject/class.Binding.html)
- [Rust platform support: m68k-unknown-none-elf](https://doc.rust-lang.org/rustc/platform-support/m68k-unknown-none-elf.html)
- [RuST: Rust 'hello world' for Atari TOS / EmuTOS (toslibc toslink)](https://github.com/DominoTree/RuST)
- [SDL 1.2 README.MiNT (Atari TOS/MiNT video, keyboard, mouse drivers)](https://sources.debian.org/src/libsdl1.2/1.2.15%2Bdfsg2-6/README.MiNT)
- [Raph Levien, "Advice for the Next 100 Rust GUIs" (Linebender blog, 2026)](https://linebender.org/blog/next-100-guis/)
- [Parley: rich text layout (Linebender)](https://github.com/linebender/parley)
- [AccessKit: cross-platform accessibility infrastructure](https://github.com/AccessKit/accesskit)
- [Parley (Linebender): rich text layout library](https://github.com/linebender/parley)
- Apple AppKit documentation for NSStepper, NSSegmentedControl, NSTabView, NSProgressIndicator, NSLevelIndicator, NSComboBox, NSOutlineView (Mac OS X successors of the NeXTSTEP Application Kit)
