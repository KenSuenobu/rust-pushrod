# Changelog

All notable changes to the Pushrod crates (`pushrod`, `pushrod-widgets`, `pushrod-sdl2`, and
`pushrod-sdl3`) are recorded here. The crates are released together with matching versions. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/), except that a patch release may hold new features.

Each entry is one line: `- [#<issue>] <one-sentence summary> [<username>]`. `[0]` marks a change
with no issue. New entries go at the end of their section under **Unreleased**. When a release is
tagged, **Unreleased** becomes the version heading. See
[Changelog, Cargo metadata, and crates.io release](https://pushrod.nobudata.com/contributing/changelog-cargo-metadata-and-crates-io-release).

This changelog starts with the modernized core (pull request #10). Releases before that (up to
0.5.0) are not recorded here.

## [Unreleased]

### Added

- [#819] Chassis inspects the running app: widgets, live values, events [kenji]
- [#820] Chassis shows frame times, repaints and texture memory of the app [kenji]
- [#821] Debug builds of Chassis projects read the resource file from disk (`Resources::load_dev`) [kenji]
- [#822] `Engine::reload_form` swaps a changed form in, keeping typed text [kenji]
- [#823] Saving in Chassis reloads the running app, or asks for a rebuild [kenji]
- [#824] A Chassis rebuild returns the app to its form, window, focus and values [kenji]
- [#858] Chassis has a target catalog: the platforms SDL2 and SDL3 build for [kenji]

### Changed

- [#822] Devtools `reload_form` now reloads; it fails with `reload_failed` [kenji]

## [1.2.3] - 2026-12-31

### Added

- [#816] Chassis opens code, errors and handlers in your IDE, and can debug there [kenji]
- [#817] Chassis can have the debugger stop in the handler of a chosen event [kenji]
- [#818] Devtools agent: a debug-only channel into a running application [kenji]

## [1.2.2] - 2026-12-29

Version 1.2.1 was never published to crates.io: this release also holds everything listed under it.

### Added

- [#74] `pushrod_widgets::theme`: a `Theme` of colors, border width and font the standard widgets take their defaults from, with `Theme::classic()` drawing today's look [kenji]
- [#75] Skins: `Theme::skin` draws buttons, check boxes, text fields and progress bars from nine-slice pictures per state (`pushrod_widgets::skin`, `paint::nine_slice`), falling back to classic painting [kenji]
- [#481] SDL3 tray icon (`pushrod::desktop::Tray`): 1x/2x artwork and a menu of actions [kenji]
- [#790] `SdlCanvas` in `pushrod-sdl2` and `pushrod-sdl3` hands a closure the SDL renderer aimed at the widget's texture, redrawn on demand or every frame, through the new `Painter::native_target` [kenji]
- [#792] `GpuCanvas` in `pushrod-sdl3` renders 3D with SDL3's GPU API inside a widget, composed on the GPU, after `gpu_canvas::use_gpu_device` [kenji]
- [#793] `GlCanvas` in `pushrod-sdl2` renders 3D with OpenGL offscreen and copies each frame into the widget, with its frame time [kenji]
- [#815] Chassis writes and keeps current VS Code and RustRover debug configurations, with run arguments, environment, and working directory in **Run ▸ Debug Settings…** [kenji]
- [#789] `Painter::draw_mesh`: colored, textured triangles on SDL2, SDL3 and headless [kenji]
- [#791] `pushrod-egui`: `EguiWidget` runs egui inside a widget, with text input, the clipboard and Tab, the same on SDL2 and SDL3 [kenji]
- [#482] `ui.notify`: a toast while the window is in front, the system's notification (`pushrod-sdl3` feature `notifications`) while it isn't [kenji]

### Fixed

- [#791] `EventCtx::modifiers` is also right while a widget handles a focus change or a tick [kenji]
- [0] Chassis's palette lists Switch and Spinner with icons of their own, and its assistant knows the methods added in 1.2.1 [kenji]

### Examples, tests, and CI

- [0] The Chassis Showcase has every page of the hand-written Showcase again, and SDL3's mesh test has goldens of its own, so the release build passes [kenji]

## [1.2.1] - 2026-12-28

### Added

- [#99] Callbacks have handles: `Engine::disconnect`, `Ui::block`, `Ui::unblock`, and the scoped `Ui::blocked` [kenji]
- [#119] Grid layout: cells with spans, row and column stretch, spacing, and alignment [kenji]
- [#86] `Switch`: a sliding on/off toggle that click, drag, or Space changes, emitting `Toggled` [kenji]
- [#89] `MessageBar`: a dismissible, non-modal banner with an icon, text, action buttons, and a close box that slides open and closed [kenji]
- [#128] `Spinner`: a compact busy ring that animates only while running and visible, with a static hourglass in outline mode [kenji]
- [#291] `Text::selectable` lets the user drag, double-click, triple-click, or Ctrl+A to select label text and Ctrl+C to copy it, emitting `SelectionChanged` [kenji]
- [#292] `Badge` and `paint::badge`: a count, dot, or text marker on image buttons, buttons, tabs (`TabView::set_page_badge`), and list rows (`RowStyle::with_badge`), capped at 99+ and hidden at zero [kenji]
- [#293] `ListView` and `TableView` `placeholder` text and `placeholder_widget`: a centered gray message shown while the model has no rows, headers kept [kenji]
- [#294] `accepts_expressions` on numeric `TextField`s and `SpinBox`: a typed calculation such as `730/2` is worked out on Return or focus loss, using the new `pushrod::expr::evaluate` [kenji]
- [#24] Dirty-rectangle redraw: frames redraw only the part of the window that changed [kenji]

## [1.2.0] - 2026-12-28

### Fixed

- [0] Chassis's assistant knows `set_action_shortcut`, which its API summary left out [kenji]
- [0] Releases can carry a Linux download of Chassis: packaging it no longer fails over libraries that only the system's own need [kenji]
- [0] Releases can carry an Intel Mac download of Chassis, built with SDL's own libraries instead of Homebrew's [kenji]

### Examples, tests, and CI

- [0] The hex view's byte source passes the Clippy of Rust 1.100 [kenji]
- [0] The data grid and find bar tests press the shortcuts of the platform they run on, so they pass on macOS [kenji]

### Documentation and project

- [0] `./release.sh --level` makes the release you ask for, even with nothing waiting under Unreleased [kenji]
- [0] `./release.sh` says when the last release hasn't finished, and where to look, instead of asking for its tag [kenji]

## [1.1.4] - 2026-12-28

This release includes Chassis 1.0.0.

### Added

- [#45] `pushrod-extra-widgets` has a `ColumnBrowser`: columns of lists [kenji]
- [#45] `RowStyle::with_arrow` marks a list row that opens something [kenji]
- [#275] `pushrod-extra-widgets` has an `IconGrid`: a scrolling grid of icons [kenji]
- [#276] `pushrod-extra-widgets` has a `DataGrid`: a table edited in place [kenji]
- [#277] `pushrod-extra-widgets` has a `FilterField`: a search box that filters a list, table, or tree [kenji]
- [#278] `pushrod-extra-widgets` has a `DualList`: available and chosen lists with buttons to move and order items [kenji]
- [#279] `pushrod-extra-widgets` has a `RuleEditor`: field, operator, and value rows joined by All or Any [kenji]
- [#280] `pushrod-extra-widgets` has an `ImageViewer`: a picture with zoom to fit, fill, or a factor, and drag to pan [kenji]
- [#281] `pushrod-extra-widgets` has `DocumentTabs`: closable, reorderable tabs with a modified mark [kenji]
- [#282] `pushrod-extra-widgets` has a `Wizard`: pages one at a time with a step list, Back, Next, and Finish [kenji]
- [#283] `pushrod-extra-widgets` has a `SettingsDialog`: categories, pages of options, OK, Apply, and Restore Defaults [kenji]
- [#284] `pushrod-extra-widgets` has an `AboutDialog`: icon, name, version, website, credits and license pages, and `from_cargo!()` [kenji]
- [#285] `pushrod-extra-widgets` has a `FindBar`: find, next, previous, match options, and replace [kenji]
- [#286] `pushrod-extra-widgets` has a `ShortcutsEditor`: filter, reassign, and reset shortcuts [kenji]
- [#474] `pushrod-extra-widgets` has a `Chart` and a `DonutChart`: line, bar, area, and donut charts [kenji]
- [#476] `pushrod-extra-widgets` has a `DockLayout`: tabbed panes to move, group, float, and restore [kenji]
- [#775] `pushrod-extra-widgets` has a `TerminalView`: a terminal grid [kenji]
- [#776] `pushrod-extra-widgets` has a `HexView`: a paged hex view and editor [kenji]
- [#777] `pushrod-extra-widgets` has an `ActivityList`: jobs with progress [kenji]
- [#778] `pushrod-extra-widgets` has a `DiffView`: texts and folders compared [kenji]
- [#779] `pushrod-extra-widgets` has a `RecordNavigator`: buttons to move through records and save or cancel an edit [kenji]
- [#780] `pushrod-extra-widgets` has a `HelpView`: Markdown help pages with contents, links, history, and find [kenji]
- [#781] `pushrod-extra-widgets` has a `RichTextEditor`: formatted text editing with undo [kenji]
- [#782] `pushrod-extra-widgets` has a `Scheduler`: day, week, and month views edited by dragging [kenji]
- [#783] `pushrod-extra-widgets` has a `Timeline`: a Gantt chart with arrows, milestones, and zoom [kenji]
- [#784] `pushrod-extra-widgets` has a `NodeGraph`: nodes, typed ports, and wires [kenji]
- [#785] `pushrod-extra-widgets` has a `Waveform`: zoom, selection, markers, and a transport bar [kenji]
- [#786] `pushrod-extra-widgets` has an `OnscreenKeyboard` and numeric keypad; `pushrod` adds `EventCtx::send_input` [kenji]
- [#787] `pushrod-extra-widgets` has a `Gauge`: a read-only dial with ranges [kenji]

### Changed

- [#787] An animation tick asked for by a hidden or disabled widget now arrives when it can receive one, so remove the widget or check its state on `Tick` if it must not resume [kenji]

### Documentation and project

- [0] `./release-chassis.sh` releases a version of Chassis by name, such as 2.0.0 [kenji]

## [1.1.3] - 2026-12-27

### Added

- [#272] `pushrod-extra-widgets` has an `ImageWell`: a slot for a picture [kenji]
- [#272] Widgets can paste pictures from the clipboard on SDL3 [kenji]
- [#272] Files dragged in from the system are reported as they hover, on SDL3 [kenji]
- [#270] `pushrod-extra-widgets` has a `Ruler` with draggable markers [kenji]
- [#271] `pushrod-extra-widgets` has a `ShortcutField` that records key combos [kenji]
- [#271] `Widget::captures_shortcuts` lets a widget receive shortcut presses [kenji]
- [#273] `pushrod-extra-widgets` has a `NewPassword` widget [kenji]
- [#273] `TextField::set_revealed` shows or hides a password field [kenji]
- [#274] `pushrod-extra-widgets` has a `CharacterPicker` widget [kenji]

## [1.1.2] - 2026-12-26

### Added

- [#477] `pushrod-extra-widgets` has a `ToastHost`: brief corner messages [kenji]
- [#479] `pushrod-extra-widgets` has a `Rating`: stars to enter or show [kenji]
- [#309] `pushrod-extra-widgets` has `RecentFiles`: an Open Recent submenu [kenji]
- [#263] `pushrod-extra-widgets` has a `CheckList` with a check-all header [kenji]
- [#50] `pushrod-extra-widgets` has a `SegmentedControl`: joined buttons to pick or toggle [kenji]
- [#259] `pushrod-extra-widgets` has a `Stepper`: up and down arrows that step a value [kenji]
- [#259] `Ui::bind` binds properties from a callback [kenji]
- [#127] `pushrod-extra-widgets` has a `Dial`: a rotary knob for volume, pan, or angles [kenji]
- [#54] `pushrod-extra-widgets` has a `LevelIndicator` with warning marks [kenji]
- [#306] `pushrod-extra-widgets` has a `RangeSlider` with two thumbs [kenji]
- [#260] `pushrod-extra-widgets` has a `Calendar` for a day or a range [kenji]
- [#91] `pushrod-extra-widgets` has a `DatePicker`: a date field and calendar [kenji]
- [#91] `TextField::select` selects part of a field's text from code [kenji]
- [#261] `pushrod-extra-widgets` has a `TimeField` and a `DateTimeField` [kenji]
- [#46] `pushrod-extra-widgets` has a `ColorWell` and a `ColorPicker` [kenji]
- [#262] `pushrod-extra-widgets` has a `PathField`: a path with a Browse button [kenji]
- [#262] The file chooser has a `Folder` mode that chooses a folder [kenji]
- [#46] `ToolItem::color` adds a color swatch to a `ToolPalette` [kenji]
- [#129] `pushrod-extra-widgets` has a `FontButton` and a `FontChooser` [kenji]
- [#307] `pushrod-extra-widgets` has a `TokenField`: tags typed in a field [kenji]
- [#55] `pushrod-extra-widgets` has a `TreeView`: items inside items [kenji]
- [#264] `pushrod-extra-widgets` has an `EditableList` with add and remove buttons [kenji]
- [#265] `pushrod-extra-widgets` has an `Accordion` of collapsible sections [kenji]
- [#266] `pushrod-extra-widgets` has a `Sidebar` that switches the pages of a stack [kenji]
- [#267] `pushrod-extra-widgets` has an `InputDialog` that asks for one value [kenji]
- [#268] `pushrod-extra-widgets` has a `ProgressDialog` for long tasks, with Cancel [kenji]
- [#269] `pushrod-extra-widgets` has a `TaskDialog` with details and command choices [kenji]
- [#475] `pushrod-extra-widgets` has a `Sparkline`: a word-sized trend line [kenji]
- [#475] `TableView::cell_painter` draws a column's cells with a callback [kenji]
- [#478] `pushrod-extra-widgets` has a `Pagination`: a page navigator [kenji]

### Changed

- [#261] A composite hears a composite part's change made in `sync_parts`; ignore it if unwanted [kenji]

### Fixed

- [#91] Typing over a selection inside a masked text field now overwrites it [kenji]

## [1.1.1] - 2026-12-25

### Added

- [#322] Chassis's assistant checks, confirmations, and limits are settings with safe defaults, which a project's `assistant.toml` can only tighten [kenji]
- [#322] Assistants can read files in the project and listed folders with `read_file`, and run listed commands with `build` [kenji]
- [#320] Chassis has a chat with an assistant in the inspector's Assistant tab, with your own Claude API key kept in the system keychain [kenji]
- [#927] Chassis imports forms with a preview and a report (File ▸ Import Form…, `chassis import`), and Form ▸ Suggest a Layout puts widgets in rows and columns [kenji]
- [#488] Applications can opt in to the system's Open and Save dialogs on Windows and macOS (`pushrod-sdl2`) with `Engine::set_file_chooser_style`; Pushrod's chooser stays the default [kenji]
- [#488] Engine events `FileChooserOpened` and `FileChooserClosed` [kenji]
- [#960] `Backend::clipboard_writes` tells an application that text was copied, even text the clipboard already held [kenji]
- [#958] Chassis builds for the browser (experimental): design forms in a page, with **Try It** in place of **Run** [kenji]
- [#489] Chassis's Project ▸ Project Settings… chooses Pushrod's file chooser or the system's [kenji]
- [#490] Chassis packages a project as a Flatpak, each permission with its reason [kenji]
- [#928] Chassis imports Visual Basic 3 to 6 forms (`.frm`), with their menus, pictures, and Basic as comments [kenji]
- [#929] Chassis imports Delphi and Lazarus forms (`.dfm`, `.lfm`), text or binary [kenji]
- [#931] Chassis imports Atari and PC GEM resource files (`.rsc`), with their names [kenji]
- [#959] Chassis in the browser keeps your projects, and gives and takes them as zips [kenji]
- [#960] Chassis in the browser copies and pastes with other programs, and adds dropped files [kenji]
- [#962] Try Chassis: one link opens Chassis in the browser with a sample project [kenji]
- [#120] A `Stack` layout shows one child of a container at a time, for wizards and settings pages [kenji]
- [#258] `pushrod-extra-widgets` has a `MenuButton` and a `SplitButton`, whose menu items can be actions [kenji]

### Changed

- [#322] A Chassis assistant's request is one undo step, not one per call; turn off **Group each turn as one undo step** for the old way [kenji]
- [#322] Chassis asks before an assistant deletes a widget with others inside; set **Confirm destructive actions** to choose when [kenji]
- [#322] A Chassis assistant's pictures are at most 1024 px unless you raise the limit in its settings [kenji]
- [#322] Chassis's designer and preview show a gray panel for a widget type they don't have, instead of not opening the form [kenji]
- [#320] Chassis's **Apply** makes one undo step for each request whose changes waited, not one for all of them; undo each request on its own [kenji]
- [#958] Chassis lays out generated code itself, as `rustfmt` does, so it no longer needs `rustfmt` installed; nothing to do [kenji]
- [#960] Chassis in the browser: New, Try It, Switch Tab, and the palette are Alt+Shift+N, R, S, P [kenji]
- [#960] Web builds on a Mac take Cmd as Ctrl (`pushrod-sdl2`); match Ctrl there, as elsewhere [kenji]

### Fixed

- [#958] Escape closes a dialog of Chassis even while a widget is selected in the designer [kenji]

### Examples, tests, and CI

- [0] The new-project backend test reads `PUSHROD_VERSION` instead of a fixed version, so a release no longer breaks it [kenji]
- [#958] CI builds Chassis for the browser, reports the download size, and compares its generated code with the desktop's [kenji]

## [1.1.0] - 2026-12-24

### Added

- [#222] Chassis binds a property to another from the inspector, written as one line of Rust [kenji]
- [#222] The extra-widgets `PropertyGrid` can show bind buttons and link marks on its rows [kenji]
- [#221] Chassis checks forms for missing labels, Tab order gaps, duplicate mnemonics, dialogs without default or cancel buttons, and tiny controls, in a checks panel and in `chassis check` [kenji]
- [#223] Chassis's Code tab uses rust-analyzer, when installed, for completion, hover, signature help, and inline errors [kenji]
- [#624] Chassis's Events tab writes common actions (show or close a form, message, property, action, URL) as Rust [kenji]
- [#624] `Ui::open_url` opens a URL in the system browser from any callback [kenji]
- [#887] Chassis's Code tab has editor themes, chosen in View ▸ Editor Theme [kenji]
- [#224] Chassis chooses a project's backend, SDL2 or SDL3, next to Run [kenji]
- [#312] Chassis's command catalog runs designer commands by name with JSON arguments [kenji]
- [#313] Chassis serves MCP to AI assistants, local and token-protected, or over stdio [kenji]
- [#314] Chassis's MCP server has read-only tools and resources that show an assistant the project, its forms, and the widget types that exist [kenji]
- [#317] Chassis's assistant can see a form: `view.render_form` and `view.render_widget` return a PNG [kenji]
- [#319] Chassis's Connect dialog shows the MCP address and token, with setup to copy and a Test button [kenji]
- [#315] Chassis's assistant edits forms and resources with write tools, one undo step per request [kenji]
- [#316] Chassis's assistant lists events, writes handler bodies, and builds with errors tied to handlers [kenji]
- [#318] Chassis shows a connected assistant's turns and each change with its own Undo, reviews its changes before applying, has Stop, and refuses an assistant quitting Chassis or saving changes waiting for review [kenji]

### Deprecated

- [#989] `pushrod::form::validation::missing_check_message` is deprecated, has no replacement, and will be removed after 2027-07-15 [kenji]

### Examples, tests, and CI

- [0] The Windows and Linux builds pass again after #223: its tests compile on Windows, and its folder check is marked as allowed [kenji]
- [#989] `scripts/check_deprecations.py` fails CI for a `#[deprecated]` with no `since`, reason, or removal date, or a new one with a date less than six months away [kenji]
- [0] The memory check (Miri) passes again: the translations test that writes a file is skipped there, like the others that do [kenji]

## [1.0.85] - 2026-12-23

### Added

- [#220] Chassis forms can derive from a base form and keep overrides [kenji]

## [1.0.84] - 2026-12-23

### Examples, tests, and CI

- [#206] The palette test checks that each layout and standard type's icon is in the image store, now that Chassis's icons are compiled in [kenji]

## [1.0.83] - 2026-12-23

### Added

- [#206] Chassis is published to crates.io as `pushrod-chassis` (with pushrod-icons, pushrod-extra-widgets, and chassis-code-editor), and each release attaches Linux, macOS, and Windows builds with SDL packed in [kenji]

## [1.0.82] - 2026-12-23

### Changed

- [#977] A custom check with no function now accepts no value: register it with `Engine::register_check` before loading, or bind it with `FormValidation::bind_custom` [kenji]

## [1.0.81] - 2026-12-23

### Added

- [#219] Chassis marks changed and new resources with M and A, and shows the Git branch in the status bar [kenji]

## [1.0.80] - 2026-12-23

### Added

- [#218] Chassis translates string tables per language, previews forms in any language, and lists missing translations [kenji]

## [1.0.79] - 2026-12-23

### Added

- [#216] Chassis finds text in every form, resource, and handler file, and opens each result [kenji]

## [1.0.78] - 2026-12-23

### Added

- [#957] Chassis reads and writes projects through one storage, and zips whole projects [kenji]

## [1.0.77] - 2026-12-23

### Added

- [#217] Chassis projects can have several windows, opened by form ID, and choose the startup window [kenji]

## [1.0.76] - 2026-12-22

### Added

- [#205] Chassis starts a new project from a template: an empty application, a dialog application, or the contacts sample [kenji]

## [1.0.75] - 2026-12-22

### Added

- [#204] Chassis lists build errors, opens each at its line, and marks handler events [kenji]

## [1.0.74] - 2026-12-22

### Added

- [#203] Chassis's inspector edits the properties several selected widgets share, as one undo step [kenji]

## [1.0.73] - 2026-12-22

### Added

- [#202] Chassis previews the open form live in its own window with Ctrl+R [kenji]
- 
### Fixed

- [0] Chassis built on Windows inserts recipes with the same line endings as the rest of the handler file [kenji]
- [0] pushrod-derive and Chassis ask for the lowest proc-macro2 and quote versions they build with [kenji]
- [0] The temperature example's screenshot test allows the tiny color differences between computers, as the other screenshot tests do [kenji]

## [1.0.72] - 2026-12-22

### Added

- [#201] Chassis's menu editor designs menus, loaded at run time by ID and bound to actions by name [kenji]

## [1.0.71] - 2026-12-22

### Added

- [#200] Chassis remembers its window size, panes, last project, each project's form and tab, and lists recent projects in File > Open Recent [kenji]
- [0] The design philosophy lists where every widget's design came from, and each widget's documentation page credits its inspiration [kenji]

## [1.0.70] - 2026-12-21

### Added

- [#308] The rich text view shows Markdown with headings, lists, code, and links, with selection and link events [kenji]

## [1.0.69] - 2026-12-21

### Added

- [0] Chassis's File menu ends with Quit (Ctrl+Q, Cmd+Q on macOS) below a separator line, which asks to save unsaved changes before closing [kenji]

## [1.0.68] - 2026-12-21

### Fixed

- [0] Selecting the Showcase's 10,000-line log no longer freezes it: the property panel summarizes long text, and a text field paints long text in linear time [kenji]

## [1.0.67] - 2026-12-21

### Fixed

- [0] Chassis scrolls the Project, Palette, and Inspector panes, and the property grid shows a scroll bar only while its rows do not fit [kenji]

### Documentation and project

- [#630] Publish the web Showcase at /showcase/ and link it from the README [kenji]

## [1.0.66] - 2026-12-21

### Added

- [#626] Chassis makes an editable form, bound to it, from a struct in the project [kenji]

## [1.0.65] - 2026-12-21

### Added

- [#629] Experimental web build of the Showcase on SDL2 through Emscripten [kenji]

## [1.0.64] - 2026-12-20

### Added

- [#628] Chassis fills lists and tables from sample-data files at design time [kenji]

## [1.0.63] - 2026-12-20

### Added

- [#627] Chassis Code tab gets a searchable Recipes dialog of handler recipes [kenji]

## [1.0.62] - 2026-12-20

### Added

- [#625] `#[derive(Form)]` in the new pushrod-derive crate makes an edit form from a struct [kenji]

## [1.0.61] - 2026-12-20

### Added

- [#623] Chassis icon properties open a searchable picker that adds chosen icons [kenji]

## [1.0.60] - 2026-12-20

### Added

- [#622] Image lists in the resource file supply icons by name, plus the bundled pushrod-icons set [kenji]

## [1.0.59] - 2026-12-20

### Added

- [#621] The 60-second test: a timed UI test of new project, place, handler, F5, and a running click, with each stage reported [kenji]

## [1.0.58] - 2026-12-20

### Added

- [#67] Bind actions by name from form files: an `action` property binds at load, unknown names are reported once [kenji]

## [1.0.57] - 2026-12-20

### Added

- [#126] LinkLabel: underlined link text that activates on click, Return, or Space and can open a URL [kenji]
- [#126] EventCtx::request_open_url and Ui::cancel_open_url let a widget open a URL unless a callback cancels [kenji]

## [1.0.56] - 2026-12-20

### Added

- [#98] Property bindings: `Engine::bind` keeps two properties in sync [kenji]

## [1.0.55] - 2026-12-19

### Added

- [#213] Stopwatch: a Chassis example with a timer, a progress bar, and buttons enabled by state [kenji]

## [1.0.54] - 2026-12-19

### Added

- [#212] Image viewer: pictures by ID in a scrollable container, with Previous and Next [kenji]

## [1.0.53] - 2026-12-19

### Added

- [#211] Settings dialog: a modal preferences dialog with OK, Cancel, and Apply, as a Chassis example project [kenji]

## [1.0.52] - 2026-12-19

### Added

- [#210] Tip calculator: a Chassis example project with radio buttons, sliders and group boxes, in examples/chassis/tip-calculator [kenji]

## [1.0.51] - 2026-12-19

### Added

- [#209] Chassis example: a Temperature converter with linked Celsius, Fahrenheit, and slider [kenji]

## [1.0.50] - 2026-12-19

### Added

- [#215] Dice roller: a Chassis example project with icon resources, a slider, and a Row of faces, in examples/chassis/dice [kenji]

## [1.0.49] - 2026-12-19

### Added

- [#214] Quiz: a Chassis example project whose questions are a file resource, in examples/chassis/quiz [kenji]

## [1.0.48] - 2026-12-19

### Added

- [#208] Hello, Chassis: the smallest Chassis example project, in examples/chassis/hello [kenji]

## [1.0.47] - 2026-12-19

### Added

- [#49] SpinBox: a numeric field with up and down arrows, keys, wheel, and clamped typing [kenji]

## [1.0.46] - 2026-12-19

### Added

- [#135] SDL3 backend, pushrod-sdl3, with the same pixels as SDL2 [kenji]

## [1.0.45] - 2026-12-19

### Added

- [#253] showcase_pages lists every extra widget's page in the Showcase's Extra widgets group [kenji]

## [1.0.44] - 2026-12-19

### Added

- [#53] Combo box: a text field with a drop-down list of suggestions [kenji]
- [#53] open_passive_popup, a pop-up that leaves keys with the focus [kenji]

## [1.0.43] - 2026-12-18

### Added

- [#82] Applications with several windows that share one state [kenji]

## [1.0.42] - 2026-12-18

### Added

- [#199] The Showcase rebuilt as a Chassis project, examples/chassis-showcase [kenji]

## [1.0.41] - 2026-12-18

### Added

- [#198] Chassis tutorial builds a Showcase page, with a test that follows it [kenji]

### Fixed

- [#198] Chassis pages show current screenshots of Chassis, not mockups [kenji]

## [1.0.40] - 2026-12-18

### Added

- [#197] Golden images of Chassis's designer, events menu, and code view [kenji]

### Fixed

- [#197] Chassis design surface no longer draws a black patch over the form [kenji]
- [#197] Chassis Events tab shows every event, with its dot, not just one [kenji]

## [1.0.39] - 2026-12-18

### Added

- [#196] Chassis: Run (F5) builds and launches the project, with an output panel [kenji]

## [1.0.38] - 2026-12-18

### Added

- [#303] Log view widget: append-only output that follows the tail [kenji]

## [1.0.37] - 2026-12-18

### Fixed

- [#583] Chassis: the widget context menu floats at the pointer, not the window's bottom [kenji]

## [1.0.36] - 2026-12-17

### Added

- [#195] Chassis: deleting a widget keeps or deletes its handlers, as you choose [kenji]

## [1.0.35] - 2026-12-17

### Added

- [#194] Chassis: a triangle marks widgets that have handlers on the design surface [kenji]

## [1.0.34] - 2026-12-17

### Added

- [#193] Chassis: Events tab lists every event with its handler and a count [kenji]

## [1.0.33] - 2026-12-17

### Added

- [#192] Chassis: right-click a widget for its events, with dots for code, and commands [kenji]

## [1.0.32] - 2026-12-17

### Added

- [#191] Chassis: rename a widget with its ID constant and handlers [kenji]

## [1.0.31] - 2026-12-17

### Added

- [#190] Chassis: double-click a widget to create or open its event handler [kenji]

## [1.0.30] - 2026-12-17

### Added

- [#189] Chassis Code tab: edit handlers, read-only generated lines [kenji]

## [1.0.29] - 2026-12-17

### Added

- [#188] Chassis typed property editors: drag values, flag check boxes, resource refs [kenji]

## [1.0.28] - 2026-12-17

### Added

- [#187] Chassis property grid: grouped properties, layout sections, undoable edits [kenji]

## [1.0.27] - 2026-12-17

### Added

- [#186] Chassis inspector drawer: identity header, Properties and Events tabs, close button [kenji]

## [1.0.26] - 2026-12-17

### Added

- [#255] Property grid: categories, typed and custom editors, introspection [kenji]

## [1.0.25] - 2026-12-17

### Added

- [#302] Drag value (numeric scrubber) widget, extra.drag_value [kenji]

## [1.0.24] - 2026-12-17

### Added

- [#148] CodeEditor auto-indent, closing-bracket outdent, bracket matching [kenji]

## [1.0.23] - 2026-12-16

### Added

- [#150] Code editor: example open/save, goldens, 100k-line benchmarks [kenji]

## [1.0.22] - 2026-12-16

### Added

- [#147] CodeEditor find bar: Ctrl+F, match count, stepping, options [kenji]

## [1.0.21] - 2026-12-16

### Added

- [#149] CodeEditor API: insert/find functions, guards, decorations [kenji]

## [1.0.20] - 2026-12-16

### Added

- [#146] CodeEditor tree-sitter highlighting: incremental, Rust built in [kenji]

## [1.0.19] - 2026-12-16

### Added

- [#145] CodeEditor undo and redo: typing grouped, selection restored, groups [kenji]

## [1.0.18] - 2026-12-16

### Added

- [#144] CodeEditor input: keys, mouse selection, clipboard, IME, ranged events [kenji]

## [1.0.17] - 2026-12-16

### Added

- [#143] CodeEditor view: gutter, visible-line rendering, current line, caret [kenji]

## [1.0.16] - 2026-12-16

### Added

- [#142] chassis-code-editor crate: rope Document, Selection, Transaction, commands [kenji]

## [1.0.15] - 2026-12-16

### Added

- [#185] Chassis designer: Column, Row, Form layouts, spacers, breadcrumb [kenji]

## [1.0.14] - 2026-12-16

### Added

- [#184] Chassis designer: group box nesting, Bring to Front/Send to Back, Tab Order [kenji]

## [1.0.13] - 2026-12-16

### Added

- [#183] Chassis designer: cut, copy, paste, duplicate, delete; nudges merge on undo [kenji]

## [1.0.12] - 2026-12-16

### Added

- [#182] Chassis designer: snap to grid and neighbors with dotted guides; align and distribute [kenji]
- [#182] Design mode: `DesignMode::with_grid`, Alt disables snapping, `show_design_guides` [kenji]

## [1.0.11] - 2026-12-15

### Added

- [#181] Chassis designer: drag or click palette types onto the form, snapped and undoable [kenji]
- [#181] Drag and drop: `EngineEvent::DragMoved`; form loader: `load_object` and `FormHandle::insert` [kenji]

## [1.0.10] - 2026-12-16

### Added

- [#180] Chassis designer: select, marquee, move, resize, and nudge widgets, saved to the form [kenji]

## [1.0.9] - 2026-12-15

### Added

- [#179] Chassis widget palette: every registered widget type, searchable and grouped [kenji]
- [#179] Tool palette: `lines(false)` and `row_height` for a flat list [kenji]

## [1.0.8] - 2026-12-15

### Added

- [#87] Text area: multi-line text with wrapping, selection, clipboard, undo, and logs [kenji]

## [1.0.7] - 2026-12-15

### Added

- [#443] Text field context menu: Cut, Copy, Paste, Delete, and Select All [kenji]

## [1.0.6] - 2026-12-15

### Added

- [#88] Context menus: open a `Menu` on right click, long press, or the Menu key, static or built by a callback [kenji]

## [1.0.5] - 2026-12-15

### Added

- [#44] Choice button: pick one option from a pop-up list or by click-to-cycle [kenji]

## [1.0.4] - 2026-12-14

### Added

- [#178] Chassis design surface: the open form on a dotted grid, in design mode [kenji]
- [#178] Pushrod design mode: `DesignMode::selection_only`, which selects without moving or resizing [kenji]

## [1.0.3] - 2026-12-14

### Added

- [#304] Canvas view: a zoomable surface of items to select, move, and connect [kenji]

## [1.0.2] - 2026-12-14

### Added

- [#42] Tool palette: grid or list of tool buttons with select, click, and drag modes [kenji]
- [#256] Breadcrumb bar widget with sibling and overflow menus [kenji]

### Examples, tests, and CI

- [0] CI fails a pull request that changes code without bumping the version [kenji]

## [1.0.1] - 2026-12-14

### Added

- [#470] Follow the system's high contrast, reduced motion, text size, and dark mode [kenji]

## [1.0.0] - 2026-12-14

### Added

- [#95] Event filters: watch or swallow another widget's input [kenji]
- [#105] Drawing modes: live, outline, or auto feedback while dragging [kenji]
- [#68] Design mode: select, move, resize, and edit widgets that do not react, with undo [kenji]
- [#121] Flow layout: rows that wrap, with height-for-width measurement [kenji]
- [#77] Tooltips: help text shown when the pointer rests on a widget [kenji]

### Changed

- [0] Chassis v3 roadmap proposed in docs/ROADMAP_CHASSIS_V3.md for review, revised 2026-12-08: IDE debugging hand-off, IDE bridges, project targets, and the code editor tier 2 moved last [kenji]
- [0] Public release hardening review: issues #452 to #462 become Order of Execution Part 7, with #113 and #26 moved forward [kenji]
- [0] Polish and widget survey: pointer shapes (#101) and #465 to #479 added to the roadmaps and the Order of Execution [kenji]
- [0] Design decisions: keep the modal backdrop blur (#433 closed), allow short transitions, state the inside/outside-the-window rule; minimum Rust version stays near the latest stable; Atari ST (#108) moved to a research backlog and Chassis 6.6 (#224) narrowed to the backend choice; tray icon (#481) and system notifications (#482) recorded as future issues [kenji]
- [0] Pushrod 1.0 scope decided: released with the Chassis MVP; new issues #484 and #485, #107 dropped, and a release plan in the Order of Execution [kenji]
- [0] CI runs on the new runner images: Linux jobs pin `ubuntu-24.04` (the `ubuntu-latest` 26.04 image has no Ubuntu package archive configured), and Windows unpacks SDL with PowerShell (the Windows 2025 VS 2026 image has no `unzip`) [kenji]
- [0] Desktop app suite roadmap proposed in docs/ROADMAP_DESKTOP_APP_SUITE.md, and the Chassis sample project (#199) becomes the Pushrod Showcase rebuilt in Chassis [kenji]
- [0] File chooser decision: Pushrod's chooser by default, native optional on Windows and macOS only; #488, #489 and #490 added to Chassis v2, with Order of Execution steps 248 to 250 [kenji]
- [#455] Libraries log through the `log` facade: no stray prints, no silently dropped errors [kenji]
- [#454] Texture leak soak test, AddressSanitizer job, and documented `unsafe` [kenji]
- [#460] The core crate's tests run under Miri in CI, with file and process tests ignored under Miri [kenji]
- [#457] Images over the GPU's texture size are scaled or refused with `Error::ImageTooLarge` [kenji]
- [#458] List view, tab view and scroll bar are registered and have Showcase pages; a test finds any unregistered widget [kenji]
- [#113] Cache hints, texture memory budget, re-composite-only moves [kenji]
- [#26] `Engine::on_start`, and `on_close_request` returns `CloseDecision` (`Ui::quit` bypasses) [kenji]
- [#459] CI checks each feature alone, tests every feature pair, and builds with minimal versions and docs.rs settings [kenji]
- [#461] Nightly fuzzing, text editing property tests, and a 64 MiB form decode limit [kenji]
- [#462] SECURITY.md, cargo-deny job with deny.toml, and weekly Dependabot updates [kenji]
- [#456] Panic boundaries: a panic in a live-resize callback no longer unwinds through SDL, and the panic policy is written [kenji]
- [#465] Keyboard-only focus ring: `FocusRing`, `Engine::set_focus_ring`, and `FocusRingVisibilityChanged` [kenji]
- [0] Pushrod 1.0 scope revised (2026-12-13): 1.0 ships on its own before the Chassis MVP, with steps 150 to 153 and 160 to 164 and the API freeze (#484, #485); steps 154 to 158 stay in 1.x, four widgets move to 1.1, and the installation snippets now name 0.4 [kenji]
- [#484] Multi-window API settled in docs/specs/windows.md; `CloseDecision` is now `#[non_exhaustive]` [kenji]
- [#467] Remembered window and layout state: `Persist`, `save_state`, `restore_state` [kenji]
- [#468] Locale: number and date formats, and Pushrod's own text translated [kenji]
- [#471] Right-to-left layout mirrors rows, forms, scroll bars, menus and dialogs [kenji]
- [#472] Touch and trackpad gestures, smooth and kinetic scrolling, and gesture replay [kenji]
- [#473] Render a widget to an image: Engine::render_to_image, Image::save_png, headless export [kenji]
- [#466] Form validation: validators, field error marks, `ValidationSummary`, and OK only when valid [kenji]
- [#469] Animation: `ui.animate` with easing, reduced motion, sliding drawer and expander [kenji]
- [#485] 1.0 API freeze: non_exhaustive types, sealed traits, semver CI [kenji]
- [0] Pushrod 1.0.0: `pushrod`, `pushrod-widgets` and `pushrod-sdl2` bumped to 1.0.0, installation snippets name 1.0, and the Order of Execution lists the steps after 1.0 [kenji]

## [0.4.18] - 2026-12-13

### Added

- [#101] Pushrod draws its own pointer set: shapes per widget region, drag feedback, busy states, and hiding while typing [KenSuenobu]

## [0.4.17] - 2026-12-13

### Fixed

- [#453] Text field caret moves, deletes and counts by grapheme cluster [KenSuenobu]

## [0.4.16] - 2026-12-13

### Fixed

- [#452] Widgets repaint and GPU textures rebuild after GPU resets [KenSuenobu]

## [0.4.15] - 2026-12-11

### Added

- [#442] Primary selection on X11 and Wayland: select to copy, middle-click to paste [KenSuenobu]

## [0.4.14] - 2026-12-11

### Fixed

- [#437] A paste is one edit: one TextChanged, one undo step, checked as a whole [KenSuenobu]

## [0.4.13] - 2026-12-11

### Added

- [#440] Text editing keys follow per-platform bindings that apps can replace [KenSuenobu]

## [0.4.12] - 2026-12-11

### Fixed

- [#439] Password fields turn the input method off and send no caret [KenSuenobu]
- [#438] The clipboard is read only when the user pastes, never polled while a field has focus [KenSuenobu]
- [#436] Hidden passwords no longer stop the word keys between words [KenSuenobu]

### Added

- [#441] Password fields show an indicator while Caps Lock is on [KenSuenobu]

## [0.4.11] - 2026-12-10

### Fixed

- [#434] The warning alert icon is a yellow triangle, as in its mockup [KenSuenobu]

## [0.4.10] - 2026-12-10

### Fixed

- [#432] Glyph button draws the triangle arrows as filled shapes [KenSuenobu]

## [0.4.9] - 2026-12-10

### Fixed

- [#431] Progress bar fill sits 2 px inside the border [KenSuenobu]

## [0.4.8] - 2026-12-05

### Fixed

- [#430] Table header is white with black dividers and a sort triangle [KenSuenobu]

## [0.4.7] - 2026-12-05

### Fixed

- [#429] List and table views show a full 1 px frame around rows [KenSuenobu]

## [0.4.6] - 2026-12-05

### Fixed

- [#428] Transparent widgets show their parent, not a white box [KenSuenobu]
- [#428] Buttons and boxed labels now default to a white face [KenSuenobu]
- [#428] Disabled widgets no longer look pressed when clicked [KenSuenobu]

## [0.4.5] - 2026-12-05

### Fixed

- [#427] Check box and radio focus outline surrounds only the label [KenSuenobu]

## [0.4.4] - 2026-12-05

### Fixed

- [#426] Text field: solid focus ring and bullet password mask [KenSuenobu]
- [#426] Text fields default to 26 px high, to fit the ring [KenSuenobu]

## [0.4.3] - 2026-12-04

### Fixed

- [#425] Default button: 2 px ring outside the face's own border [KenSuenobu]

## [0.4.2] - 2026-12-04

### Fixed

- [#424] Focus outline is inset, shows on inverted faces, and can be moved [kenji]
- [#424] Space and Return activate the focused button [kenji]

## [0.4.1] - 2026-12-04

### Fixed

- [#423] Golden tests show states and parts; pressed looks follow VisualState [kenji]

### Changed

- [0] Look-and-feel audit: 12 widget corrections (#423 to #434) become Order of Execution Part 6, the next 0.4 work [kenji]
- [0] Text input audit: password, paste, clipboard, input method, and key binding issues (#436 to #443) join the Order of Execution [kenji]

## [0.4.0] - 2026-11-28

First Chassis checkpoint: the shell, project drawer, and string, image, icon, and file editors.

### Added

- [#175] Chassis string table: search, edit in place, string references [kenji]
- [#176] Chassis image and icon editors; widgets reference images by ID [kenji]
- [#177] Chassis file editor: add, replace, export, preview text files [kenji]

### Changed

- [#175] Text draws `_` literally; only interactive widgets read mnemonics [kenji]

## [0.3.35] - 2026-11-28

### Added

- [#174] Chassis resources: add, rename, duplicate, delete, Copy ID Constant [kenji]

## [0.3.34] - 2026-11-28

### Added

- [#173] Chassis project drawer: resource sections with counts and icons [kenji]

## [0.3.33] - 2026-11-28

### Added

- [#172] Chassis New, Open, and Save with unsaved-changes prompts [kenji]

## [0.3.32] - 2026-11-28

### Added

- [#171] Chassis Designer and Code tabs above the editor [kenji]

## [0.3.31] - 2026-11-28

### Added

- [#170] Chassis command shortcuts, enable rules, and command palette [kenji]

## [0.3.30] - 2026-11-28

### Added

- [#169] Chassis three-pane workspace; F4 toggles the inspector [kenji]

## [0.3.29] - 2026-11-28

### Added

- [#168] Chassis main window: menu bar, toolbar, and status bar [kenji]

## [0.3.28] - 2026-11-28

### Added

- [#305] Command palette: fuzzy-search and run any action [kenji]

## [0.3.27] - 2026-11-28

### Added

- [0] pushrod-extra-showcase: interactive demo app for the extra widgets [kenji]
- [#257] Drawer: collapsible side panel with resizable width and toggle action [kenji]

## [0.3.26] - 2026-11-28

### Added

- [#254] Popover: anchored panel that flips to fit; core modal pop-ups [kenji]

## [0.3.25] - 2026-11-28

### Added

- [#252] pushrod-extra-widgets crate with register() under extra. [kenji]

## [0.3.24] - 2026-11-28

### Added

- [#131] Widget library example crate: new widget plus restyled pushrod.button [kenji]

## [0.3.23] - 2026-11-28

### Added

- [#47] Split view: draggable dividers, collapsible panes, outline mode [kenji]

## [0.3.22] - 2026-11-28

### Added

- [#38] File chooser dialog: Open and Save modes, filter, folder navigation [kenji]

## [0.3.21] - 2026-11-28

### Added

- [#34] Icon widget: picture with caption, click selects, double-click activates [kenji]

## [0.3.20] - 2026-11-28

### Added

- [#85] Status bar with timed messages, hover hints, and permanent fields [kenji]

## [0.3.19] - 2026-11-28

### Added

- [#84] Toolbar of tool buttons made from actions, with a >> overflow menu [kenji]

## [0.3.18] - 2026-11-28

### Added

- [#125] Image button with five picture positions and per-state pictures [kenji]
- [#125] Painter::image_inverted draws a pressed image button's picture inverted [kenji]

## [0.3.17] - 2026-11-28

### Added

- [#37] Menu bar and drop-down menus, drawn in a new overlay layer [kenji]

## [0.3.16] - 2026-11-28

### Added

- [#90] Expander: a collapsible section that resizes and hides its content [kenji]

## [0.3.15] - 2026-11-28

### Added

- [#92] Table view: sortable, resizable columns over a recycled row pool [kenji]

## [0.3.14] - 2026-11-28

### Fixed

- [0] Window contents no longer bounce during a live resize on macOS with the Metal and software renderers, as already fixed for OpenGL [kenji]

## [0.3.13] - 2026-11-28

### Fixed

- [0] Window contents no longer bounce during a live resize on macOS: the last frame keeps its size, anchored top left, instead of being scaled to fit until the next frame arrives [kenji]

## [0.3.12] - 2026-11-28

### Added

- [#51] Tab view: tabs switch pages, Ctrl+Tab, hidden pages keep their controls [kenji]

## [0.3.11] - 2026-11-28

### Fixed

- [0] Windows resize live while the edge is dragged, via an SDL2 event watch, instead of stretching until release, presenting with vsync so the window does not wobble [kenji]

## [0.3.10] - 2026-11-28

### Added

- [#52] List view: virtualized, model-backed rows with selection and type-ahead [kenji]

## [0.3.9] - 2026-11-28

### Added

- [#59] Autoresizing: anchors keep margins or stretch children on resize [kenji]

## [0.3.8] - 2026-11-28

### Added

- [#81] Undo and redo command stack shared by text fields and commands [kenji]

## [0.3.7] - 2026-11-28

### Added

- [#100] Drag and drop within the window, and OS file drops [kenji]

## [0.3.6] - 2026-11-27

### Added

- [#97] Actions and keyboard shortcuts shared by controls [kenji]

## [0.3.5] - 2026-11-27

### Added

- [#167] chassis: `chassis generate` and `chassis check` command line [kenji]

## [0.3.4] - 2026-11-27

### Added

- [#166] chassis: generated event wiring registers handlers by widget ID [kenji]

## [0.3.3] - 2026-11-27

### Added

- [#165] chassis: code generation rules; bodies survive every edit [kenji]

## [0.3.2] - 2026-11-27

### Added

- [#164] chassis: project model with ownership rules, handler discovery [kenji]

## [0.3.1] - 2026-11-27

### Added

- [#156] Widget registry event metadata: EventInfo, default event, shared events [kenji]

## [0.3.0] - 2026-11-27

### Added

- [#295] pushrod-showcase: searchable page shell with a Page trait [kenji]
- [#296] Showcase pages for every standard widget, with a completeness test [kenji]

## [0.2.0] - 2026-11-27

### Added

- [#114] Specs in docs/specs and conformance tests in tests/conformance [kenji]
- [#112] IME: composition text, caret candidate window, composition events [kenji]
- [#76] Keyboard mnemonics: underlined letters, Alt+letter activation [kenji]
- [#60] WidgetRegistry: create widgets by type name; standard set registered [kenji]
- [#61] Property introspection: list and set widget properties by name [kenji]
- [#62] Versioned binary form file format with reader and writer (pushrod::form) [kenji]
- [#153] Resource manager: load resource sets and get resources by ID [kenji]

### Changed

- [0] Publish to crates.io when a version bump is merged to main [kenji]

## [0.1.0] - 2026-11-26

### Added

- [#10] Modernized core: dyn Widget tree, WidgetCore, paint helpers, VB-style callbacks [kenji]
- [#93] Event vocabulary: modern Event enum replaces PushrodEvent [kenji]
- [#106] Backend-neutral Painter API with SDL2 backend and headless test painter [kenji]
- [#19] Widget behavior flags and visual states, disabled input routing [kenji]
- [#6] Event masks for the run loop and widgets [kenji]
- [#109] Engine events: EngineEvent, ENGINE mask, on_engine_event [kenji]
- [#124] Event-loop parity: next_event_with runs callbacks; same order as run [kenji]
- [#7] Broadcast window focus and resize events to every interested widget [kenji]
- [#22] Callback registry: on_press, on_toggle, on_hover and more, returning CallbackId [kenji]
- [#78] Custom events: ui.post, ctx.post, on_custom, thread-safe Sender [kenji]
- [#111] TextLayout trait, layout cache, and Parley engine behind a feature [kenji]
- [#3] GPU text: glyph atlas, fonts load once, WidgetCache owns FontCache [kenji]
- [#94] Event propagation: capture, target, bubble phases, Propagation::Stop [kenji]
- [#96] Input controllers: click, drag, scroll, hover, long-press, key [kenji]
- [#20] Keyboard focus: click, Tab, arrows, Return/Escape, FocusChanged [kenji]
- [#104] Per-state appearance: StateStyle and Appearance per visual state [kenji]
- [#289] Text truncation with an ellipsis: End, Start, Middle [kenji]
- [#290] Wrapped text: Word/Anywhere wrap, max_lines, height_for_width [kenji]
- [#21] Timers and idle callbacks: on_timer, on_idle, cancel_timer, Tick [kenji]
- [#138] Errors: pushrod::Error, Result APIs, Error engine event [kenji]
- [#137] Font handles, engine font registry, embedded default font [kenji]
- [#36] CustomPaint widget: closure-drawn, optional event closure [kenji]
- [#27] BoxedLabel widget: fill, centered text, border [kenji]
- [#83] Separator widget: horizontal/vertical line, optionally etched [kenji]
- [#41] GroupBox widget: titled frame that holds child widgets [kenji]
- [#33] ImageWidget: PNG/BMP with center/stretch/fit/tile, missing-file box [kenji]
- [#28] GlyphButton widget: one-character button, activate-on-press repeat [kenji]
- [#29] Button behaviors: default ring, cancel, toggle, press, dismiss [kenji]
- [#30] CheckBox widget: toggle by click or Space, indeterminate state [kenji]
- [#31] RadioButton and RadioGroup: exclusive checking, arrow-key selection [kenji]
- [#48] ProgressBar widget: determinate fill, busy animation, outline mode [kenji]
- [#40] Slider widget: drag, click, keys, step, ticks, value text; EventCtx::origin [kenji]
- [#32] TextField: caret, selection, clipboard, masks, validators [kenji]
- [#56] Children are clipped to their parent: cropped blits and hit tests [kenji]
- [#57] Composite widgets: named parts, add/insert/remove, part events [kenji]
- [#116] Layout trait, SizeHint, LayoutParams; measure/arrange per frame [kenji]
- [#117] Row and Column layouts with spacing, margins, stretch; Spacer [kenji]
- [#118] FormLayout: aligned labels, stretching fields, narrow stacking [kenji]
- [#39] ScrollBar: repeating arrows, track paging, proportional thumb [kenji]
- [#58] Container: scrollable viewport onto content with its own 0,0 [kenji]
- [#25] High-DPI rendering and window resize that re-runs the root layout [kenji]
- [#23] Tree editing at run time: remove, reparent, set_stacking_index [kenji]
- [#66] Modal dialogs: ui.open_modal, dimmed blurred layers, GEM border [kenji]
- [#35] Alert dialog: one-call ui.alert with restylable parts [kenji]

### Changed

- [#134] pushrod-sdl2 backend crate; core and widgets are SDL-free [kenji]
- [#136] Short widget constructors, preludes, non_exhaustive enums, Debug [kenji]
- [#73] Version 0.1.0 for all three crates; crates.io metadata, publish workflow [kenji]

### Fixed

- [0] macOS uses the OpenGL renderer, fixing the 1-pixel view shift on click [kenji]

### Examples, tests, and CI

- [#69] CI also runs on macOS and Windows; sample-data check flags home paths [kenji]
- [#71] Widget gallery example with --screenshot, used for the README [kenji]
- [#70] Golden-image tests: widgets rendered and compared with PNGs in CI [kenji]
- [#115] Headless performance benchmarks with stored baseline checked in CI [kenji]
- [#139] Bundled-SDL CI build on macOS/Windows; per-platform install guides [kenji]
- [#140] Reference app: contacts example, keyboard-only, golden images [kenji]

### Documentation and project

- [0] Added AGENTS.md file with rules for AI agents. [kenji]
- [#122] Docs site deploys to GitHub Pages with API reference; widget-page and sample checks [kenji]
- [0] Updated build workflow for pushrod-docs so it publishes from secrets data [kenji]
- [0] Additional updates to AGENTS.md to indicate any new behavior must be part of an executable test [kenji]
- [0] Roadmap for pushrod-extra-widgets: 44 widget issues with mockups; nine larger widgets moved out of the standard set [kenji]
- [0] Roadmap: text truncation and wrapping in the MVP, the Pushrod Showcase (Epic 12), and eight more extra widgets [kenji]
- [0] Roadmap: Chassis AI assistant through MCP (Epic 9, nine issues, v2) [kenji]
- [#72] Guide: writing widgets and composites, compiled samples per section [kenji]
- [#80] Accessibility tree with incremental updates and actions via AccessKit [kenji]
- [#63] Form loader: Engine::load_form builds a form from a file with stable IDs [kenji]
- [#64] Form writer: FormWriter saves a widget subtree to a form file [kenji]
- [#65] Form codegen: write_ids and pushrod-form-ids emit FormIndex constants [kenji]
- [#154] Resource kinds: strings, images, icons, files, menus, alerts with stable IDs [kenji]
- [#153] Resource manager: load sets, stack them, get resources by typed ID [kenji]
- [#155] Typed IDs (StringId, ImageId...) and generated constants per resource kind [kenji]
- [#297] Showcase property panel: select a widget and change any property live [kenji]
- [#298] Showcase event log: widget and engine events, filter, clear, pause [kenji]
- [#298] Hidden widgets stay invalidated until painted: scroll bars no longer blank [kenji]
- [#299] Showcase source view: each page's build code, with Source toggle and Copy [kenji]
- [#300] Showcase core pages: appearance, focus, dialogs, form layout, resources [kenji]
- [#301] Showcase --tour golden comparison and --screenshots, run in CI [kenji]
