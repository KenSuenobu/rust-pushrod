# Pushrod design philosophy

Pushrod is meant to be small, simple, lightweight, and easy to use and maintain. This document
explains the rule behind every widget, event, and API decision, so contributors and application
developers know what to expect and what to propose.

## Keep It Stupid Simple

> Everything in Pushrod is simple, straightforward, and uncomplicated. While we could make
> buttons, sliders, and everything else look fancy, that's up to the developer to implement. We
> may add hooks to make this easier in future releases, but the current core design philosophy is
> the KISS method: **Keep It Stupid Simple.**
>
> Why? Performance, a clean and consistent look, usability, and predictable behavior.
>
> No glass. No beveled edges. No rounded corners.

## Why

**Performance.** A flat widget is a fill, a border, and some text. That is cheap on any GPU and
on SDL2's software renderer, and it stays cheap on slow and vintage hardware (the outline drawing
mode, and the Atari ST target being researched, depend on it). Each widget paints into a texture (its own or its parent's) only
when it changes, and frames are composed by blitting those textures. There is no per-frame
shading, blurring, or blending to pay for, apart from the one modal backdrop described below.

**A clean, consistent look.** Every widget is drawn from the same few primitives, so a dialog
looks like one piece no matter who wrote its widgets. Pushrod draws everything itself, with no
OS-native controls, so an application looks the same on every platform.

**Usability.** State is shown by contrast, not by subtle shading: pressed and selected items
are inverted, disabled items are dithered, and the focused item has a dotted outline. These
read instantly and at any size or resolution.

**Predictable behavior.** Every widget follows the same rules: the same visual states, the same
keyboard handling, the same events and callbacks. Once you know one Pushrod widget, you know how
the rest respond.

## What a Pushrod widget looks like

| Element | How it's drawn |
|---|---|
| Body | A rectangle with a flat fill |
| Frame | A one-pixel border (the default button gets a two-pixel ring) |
| Text | Plain text in the widget's font, clipped to the widget |
| Symbols | Simple glyphs: arrows, check marks, the × of a clear button, a magnifier |
| Pressed or selected | Inverted colors |
| Disabled | Dithered |
| Keyboard focus | A dotted outline |
| Pop-up menus | The same white body and one-pixel border as any other widget, drawn above what they cover |

Widget frames are rectangles. A shape may be round only when the roundness *is* the control:
the radio button's circle, the dial, the busy spinner.

Each widget's exact look and behavior is specified in its own roadmap file under
[`docs/widgets/`](docs/widgets/README.md), with mockups.

## What Pushrod doesn't do

- No glass, translucency, or blur, with one deliberate exception: behind a modal dialog, the
  window is lightly darkened and softened so the dialog stands out. It is done on the GPU by
  scaling the frame down and back up, with no CPU pixel work, and an application can turn it off
  (`ModalStyle`). The dialog itself stays flat, with GEM's outlined frame.
- No beveled edges, 3D shading, or embossing.
- No rounded corners on widgets.
- No gradients and no shadows, including under menus and pop-ups. (Pop-up shadows may be
  reconsidered after the MVP; they aren't needed for the look.)
- No decorative animation. Animation only where it carries information (a progress bar's busy
  mode, the busy spinner), and it stops when nothing is happening. Short transitions that show
  where something goes (a drawer or expander opening, a toast arriving) are allowed: they move or
  resize, never fade, and are off when the user asks for reduced motion.
- No OS-native menus, dialogs, or controls. **Inside the window, Pushrod draws everything,** so an
  application looks and behaves the same on every system: controls, menus, dialogs, pointer
  shapes, and notifications such as toasts. **Outside the window, Pushrod works with the
  operating system** and supplies its own artwork where it can: the window frame, the taskbar or
  dock icon, the clipboard, and, in the future, a tray icon and system notifications.
  There is one exception, which an application must opt in to: on **Windows and macOS** it can show
  the system's own Open and Save dialogs instead of Pushrod's file chooser
  (`FileChooserStyle::NativeWhereAvailable`), because users expect their cloud and network
  locations there, and a sandboxed application may see no other files. Pushrod's chooser stays the
  default everywhere, and every other system always uses it.
- No widget added just because another toolkit has it. If ordinary applications don't need it,
  it is parked.

## Core and widgets

Pushrod is split in two so the look can change without touching the core:

- **`pushrod`, the core:** the engine, the widget tree and IDs, events and callbacks, the
  `paint` helpers, and texture and font caches. It has no opinion about how widgets look and
  contains no widgets except the window's root.
- **`pushrod-widgets`, the standard widgets:** the KISS widget set described here. It uses only
  the core's public API.

KISS is the rule for both. The core stays small and neutral; `pushrod-widgets` stays flat and
simple. Anything more graphically ambitious belongs in a separate crate.

## If you want it fancier

That's up to the application, or to another widget library, and Pushrod stays out of the way:

- **Build a widget library.** A separate crate can extend `pushrod-widgets` with new widgets
  (a tree view, a graph view, a 3D container) or replace it with a different look (drop
  shadows, gradients, rounded corners). It uses the same public core API as `pushrod-widgets`,
  and an application picks the library it wants in `Cargo.toml`.

- **Draw it yourself.** A widget's `paint` function is yours: write your own widget, or use the
  Custom Paint widget for one-off drawing.
- **Change colors, border, and font per state.** Per-state appearance lets an application restyle
  a widget within the flat style.
- **Theming hooks may come later.** Themes and skins are a distant-future epic and are not
  scheduled. Until then, `pushrod-widgets` stays simple.

## The same rule beyond looks

KISS applies to the whole library, not just to drawing:

- **Few dependencies.** Nothing new at run time without a strong reason.
- **Self-contained.** SDL2 or SDL3 for graphics and input; Pushrod draws everything else.
- **Backends are crates.** The core and the widgets don't name SDL; a backend crate
  (`pushrod-sdl2` or `pushrod-sdl3`) supplies windows, input, and textures, so moving
  to a new SDL version doesn't touch applications or widget libraries.
- **One event model.** Every internal action emits an event. Handle events with callbacks
  registered by widget ID, or with your own event loop; both use the same events.
- **IDs are the contract.** Widgets are addressed by stable IDs, so forms built in a designer
  and code written by hand work the same way.
- **Documentation ships with the code.** Every user-visible change includes its documentation
  in the same pull request (see [CONTRIBUTING.md](CONTRIBUTING.md)).
- **Fictional sample data.** Demos, examples, tests, mockups, and documentation never contain
  real names or personal information (see [CONTRIBUTING.md](CONTRIBUTING.md)).

## Where the designs come from

Pushrod's widgets are not invented from nothing, and credit belongs where it is due. The overall
look and the object model come from Atari TOS 2.06 (GEM AES), NeXTSTEP, and Mac OS; the base
widgets also draw on Motif, Intergraph workstations, classic Mac OS, and AmigaOS; and widgets,
events, and callbacks draw on Qt, GTK, and other systems. Pushrod takes the *ideas* only: every
widget is drawn in Pushrod's own flat style, under Pushrod's own names, with Pushrod's own
behavior.

The tables list each widget and the designs that inspired it. The same credit appears at the end
of each widget's documentation page and in its roadmap file's *Ideas from* line. Every new
widget adds its row here when it is added.

### Standard widgets (`pushrod-widgets`)

| Widget | Status | Inspired by |
|---|---|---|
| [Alert](docs/widgets/alert.md) | Shipped | Alerts on GEM, the classic Mac, Motif, Qt, and GTK. |
| [Badges](pushrod-docs/docs/concepts/badges.md) | Shipped | Info badges in WinUI, badges in Material and Ant Design, and GTK and macOS sidebar counts. |
| [Boxed Label](docs/widgets/boxed-label.md) | Shipped | Boxed text objects in GEM; framed labels in most toolkits. |
| [Button](docs/widgets/button.md) | Shipped | Default and cancel buttons on the classic Mac, GEM, Motif, Windows, Qt, and GTK; toggle buttons everywhere. |
| [Check Box](docs/widgets/check-box.md) | Shipped | Check boxes on every system; tri-state check boxes in Qt, GTK, and Windows. |
| [Choice Button](docs/widgets/choice-button.md) | Shipped | Pop-up buttons on NeXTSTEP and the Mac; option menus in Motif; cycle gadgets on AmigaOS; combo boxes in Qt and GTK. |
| [Combo Box](docs/widgets/combo-box.md) | Shipped | Combo boxes in Motif, Windows, Qt, and GTK. |
| [Container](docs/widgets/container.md) | Shipped | Scrolling windows and panes on every desktop system; designed forms with their own 0,0 origin. |
| [Context Menu](docs/widgets/context-menu.md) | Shipped | Contextual menus on the Mac, Windows, Qt, and GTK; fixed mouse-button roles on Intergraph workstations. |
| [Custom Paint](docs/widgets/custom-paint.md) | Shipped | Program-drawn objects in GEM; paint callbacks in Qt and GTK drawing areas. |
| [egui Panel](pushrod-docs/docs/guides/canvases.md#egui) | Shipped | Immediate-mode panels inside another toolkit's window: egui's own integrations and Dear ImGui's backends. |
| [Empty states](docs/widgets/list-view.md#empty-state) | Shipped | Empty states in Ant Design and Material, placeholder pages in GTK and libadwaita, and empty-list messages in AppKit and WinUI. |
| [Expander](docs/widgets/expander.md) | Shipped | Disclosure triangles on the Mac; GTK expanders. |
| [File Chooser](docs/widgets/file-chooser.md) | Shipped | File selectors on TOS, Motif, AmigaOS, Qt, and GTK. |
| [Frame](pushrod-docs/docs/widgets/frame.md) | Shipped | Box objects in GEM; framed boxes in every toolkit. |
| [GL Canvas](pushrod-docs/docs/guides/canvases.md#gl-canvas) | Shipped | OpenGL views that render into a framebuffer object of their own and are composed with the window: Qt's QOpenGLWidget and QQuickWidget, and GTK's GtkGLArea. |
| [Glyph Button](docs/widgets/glyph-button.md) | Shipped | Character boxes in GEM; arrow buttons in Motif. |
| [GPU Canvas](pushrod-docs/docs/guides/canvases.md#gpu-canvas) | Shipped | 3D viewports that hand the application the GPU: Qt's QRhiWidget and QOpenGLWidget, and GTK's GtkGLArea. |
| [Group Box](docs/widgets/group-box.md) | Shipped | Titled frames on NeXTSTEP, Motif, Windows, Qt, and GTK. |
| [Icon](docs/widgets/icon.md) | Shipped | Desktop icons on TOS, the classic Mac Finder, AmigaOS Workbench, and Windows. |
| [Image](docs/widgets/image.md) | Shipped | Image objects in GEM; image views in Qt and GTK. |
| [Image Button](docs/widgets/image-button.md) | Shipped | Icon buttons in toolbars on every desktop system. |
| [Link Label](docs/widgets/link-label.md) | Shipped | Link labels in Windows, Qt, and GTK. |
| [List View](docs/widgets/list-view.md) | Shipped | Scrolling lists on AmigaOS, Motif, the Mac, Qt, and GTK; item models in Qt and GTK. |
| [Menu Bar and Menus](docs/widgets/menu-bar-and-menus.md) | Shipped | Menus on every desktop system; shared actions from Qt. |
| [Message Bar](docs/widgets/message-bar.md) | Shipped | GTK info bars; inline notifications in modern applications. |
| [Panel](pushrod-docs/docs/widgets/panel.md) | Shipped | Filled and invisible boxes in GEM that hold other objects; panels in Qt and GTK. |
| [Progress Bar](docs/widgets/progress-bar.md) | Shipped | The HTML progress element; progress bars on every desktop system. |
| [Radio Button](docs/widgets/radio-button.md) | Shipped | Radio button groups on every system. |
| [Scroll Bar](docs/widgets/scroll-bar.md) | Shipped | Proportional scroll bars on AmigaOS, Motif, NeXTSTEP, and later the Mac. |
| [SDL Canvas](pushrod-docs/docs/guides/canvases.md#sdl-canvas) | Shipped | Drawing areas that hand the application the native renderer: GTK's GtkDrawingArea and GtkGLArea, Qt's QOpenGLWidget, and render targets in SDL itself. |
| [Separator](docs/widgets/separator.md) | Shipped | Separators in Qt, GTK, Windows, and the classic Mac. |
| [Slider](docs/widgets/slider.md) | Shipped | Sliders on AmigaOS, Motif, NeXTSTEP, Qt, and GTK. |
| [Spin Box](docs/widgets/spin-box.md) | Shipped | Spin buttons in Motif, Windows, Qt, and GTK; little arrows on the Mac; numeric fields on AmigaOS; inline calculations in WinUI's number box and in design and 3D tools' numeric fields. |
| [Spinner](docs/widgets/spinner.md) | Shipped | Busy spinners on the Mac, in Qt and GTK, and the indeterminate HTML progress element. |
| [Split View](docs/widgets/split-view.md) | Shipped | Split views on NeXTSTEP and the Mac, paned windows in Motif, splitters in Qt and GTK. |
| [Status Bar](docs/widgets/status-bar.md) | Shipped | Status bars in Windows, Qt, and GTK. |
| [Switch](docs/widgets/switch.md) | Shipped | GTK switches; mobile settings switches. |
| [Tab View](docs/widgets/tab-view.md) | Shipped | Tabbed pages in Motif, NeXTSTEP, Windows, Qt, and GTK. |
| [Table View](docs/widgets/table-view.md) | Shipped | Report-style lists in Windows; table views in Qt, GTK, and the Mac. |
| [Text](pushrod-docs/docs/widgets/text.md) | Shipped | String and text objects in GEM; labels in every toolkit; selectable labels in GTK, text interaction flags in Qt, selectable text in AppKit, SwiftUI, and egui. |
| [Text Area](docs/widgets/text-area.md) | Shipped | Plain-text editors in Qt, GTK, the classic Mac, and Windows. |
| [Text Field](docs/widgets/text-field.md) | Shipped | Template-and-validation fields in GEM; numeric fields on AmigaOS; validators and input masks in Qt; combined label+field controls in Haiku. |
| [Toolbar](docs/widgets/toolbar.md) | Shipped | Toolbars in Windows, the Mac, Qt, and GTK. |
| [Tooltip](docs/widgets/tooltip.md) | Shipped | Balloon Help on the classic Mac; tooltips in Windows, Qt, and GTK. |
| [Validation Summary](pushrod-docs/docs/widgets/validation-summary.md) | Shipped | The ASP.NET validation summary; error lists at the top of web forms. |

### Extra widgets (`pushrod-extra-widgets`)

| Widget | Status | Inspired by |
|---|---|---|
| [About dialog](docs/extra-widgets/about-dialog.md) | Shipped | GTK GtkAboutDialog, KDE's About dialog, the macOS standard about panel, Qt's about box, the Atari and Amiga "About" requesters. |
| [Accordion (one section open at a time)](docs/extra-widgets/accordion.md) | Shipped | Qt QToolBox, Delphi TCategoryPanelGroup, MUI register-style groups, the side panels of many design tools. |
| [Activity list (jobs with progress)](docs/extra-widgets/activity-list.md) | Shipped | the Firefox and Chrome download managers, the macOS Finder copy window, the Windows file-copy dialog's details, FileZilla's transfer queue, KDE's notification job tracker. |
| [Breadcrumb bar (path control)](docs/extra-widgets/breadcrumb-bar.md) | Shipped | macOS NSPathControl, KDE KUrlNavigator, the GTK file chooser's path bar, Windows Explorer's address bar. |
| [Calendar (month view)](docs/extra-widgets/calendar.md) | Shipped | GTK GtkCalendar, Qt QCalendarWidget, KDE KDatePicker, AmigaOS datebrowser.gadget, macOS graphical NSDatePicker, Win32 month calendar control. |
| [Canvas view (zoomable surface of items)](docs/extra-widgets/canvas-view.md) | Shipped | Tk's Canvas, Qt's Graphics View, JavaFX's scene graph, the node canvases of egui and Dear ImGui add-ons. |
| [Character picker](docs/extra-widgets/character-picker.md) | Shipped | KDE KCharSelect, the Windows Character Map, the macOS character viewer, GTK's emoji chooser. |
| [Charts: line, bar, area, and donut](docs/extra-widgets/charts.md) | Shipped | Qt Charts, Swift Charts, Excel's chart types, Edward Tufte's data-ink guidance. |
| [Check list](docs/extra-widgets/check-list.md) | Shipped | Delphi TCheckListBox, Qt checkable list items, Win32 list views with check boxes, macOS tables with a check column, KDE settings lists. |
| [Color well and color picker](docs/extra-widgets/color-picker.md) | Shipped | macOS NSColorWell and the color panel, GTK GtkColorButton and GtkColorChooser, Qt QColorDialog, KDE KColorButton, AmigaOS colorwheel.gadget and getcolor.gadget, Motif XmColorSelector. |
| [Column browser](docs/extra-widgets/column-browser.md) | Shipped | NeXTSTEP NSBrowser, the macOS Finder's column view, Motif-era file managers. |
| [Command palette](docs/extra-widgets/command-palette.md) | Shipped | The command palettes of VS Code and Sublime Text, Search Everywhere in JetBrains tools, Blender's operator search, the locator in Qt Creator. |
| [Data grid (editable table)](docs/extra-widgets/data-grid.md) | Shipped | Delphi TStringGrid and TDBGrid, Qt QTableView with item delegates, Win32 grid controls, GTK editable cell renderers. |
| [Date picker](docs/extra-widgets/date-picker.md) | Shipped | Qt QDateEdit, KDE KDateComboBox, Win32 date and time picker, GTK date entries, the Mac OS 8 clock control. |
| [Dial (rotary knob)](docs/extra-widgets/dial.md) | Shipped | Qt QDial, MUI Knob, macOS circular NSSlider, and audio software. |
| [Diff view (text and folders)](docs/extra-widgets/diff-view.md) | Shipped | Meld, WinMerge, KDiff3, KDE's Kompare, the side-by-side and inline diff editors of VS Code and JetBrains IDEs, and the unified output of GNU diff. |
| [Dock layout: tabbed panes that can be rearranged and pulled out](docs/extra-widgets/dock-layout.md) | Shipped | Qt dock widgets, Visual Studio and JetBrains tool windows, Delphi docking. |
| [Document tabs (closable and reorderable)](docs/extra-widgets/document-tabs.md) | Shipped | Qt QTabBar (closable, movable), GTK notebooks and libadwaita's tab bar, KDE editors, macOS window tabs, code editors. |
| [Drag value (numeric scrubber)](docs/extra-widgets/drag-value.md) | Shipped | egui's DragValue, Dear ImGui's drag fields, numeric fields in Blender, Figma, Unity, and Godot inspectors. |
| [Drawer (collapsible side panel)](docs/extra-widgets/drawer.md) | Shipped | macOS NSDrawer and collapsible split-view sidebars, Delphi TSplitView, Qt QDockWidget, libadwaita's overlay split view. |
| [Dual list (list builder)](docs/extra-widgets/dual-list.md) | Shipped | KDE KActionSelector, Windows column choosers, toolbar customizers in many toolkits. |
| [Editable list (add, remove, reorder)](docs/extra-widgets/editable-list.md) | Shipped | KDE KEditListWidget, the macOS add/remove button bar under tables, Qt Designer's string list editor, GTK preferences lists. |
| [Filter field (live filter for lists, tables, and trees)](docs/extra-widgets/filter-field.md) | Shipped | KDE KTreeWidgetSearchLine, GTK GtkSearchEntry with filter models, macOS search fields in source lists. |
| [Find and replace bar](docs/extra-widgets/find-bar.md) | Shipped | KDE's search bars in Kate and Okular, GTK GtkSearchBar, macOS NSTextFinder's find bar, browser find bars. |
| [Font chooser](docs/extra-widgets/font-chooser.md) | Shipped | GTK GtkFontButton and GtkFontChooser, Qt QFontDialog and QFontComboBox, KDE KFontRequester and KFontChooser, AmigaOS getfont.gadget, GEM's font selector (fnts), Motif XmFontSelector. |
| [Gauge](docs/extra-widgets/gauge.md) | Shipped | the analog meters of car and aircraft instrument panels, National Instruments LabVIEW's Meter and Gauge indicators, Grafana's gauge panel, and the Windows Forms AGauge control. |
| [Help and Markdown view](docs/extra-widgets/help-view.md) | Shipped | the Windows HTML Help viewer and its contents pane, Apple Help Viewer, GNOME Yelp and KDE's KHelpCenter, Qt Assistant, and Markdown viewers in Visual Studio Code and GitHub. |
| [Hex view and hex editor](docs/extra-widgets/hex-view.md) | Shipped | HxD, Hex Fiend, KDE Okteta, GNU Emacs hexl-mode, the xxd and hexdump dumps, debugger memory windows such as Visual Studio's. |
| [Icon grid view](docs/extra-widgets/icon-grid.md) | Shipped | macOS NSCollectionView, GTK GtkIconView and GtkGridView, Qt QListView in icon mode, KDE file views, Motif XmContainer (spatial mode), Win32 list view in icon mode, the Atari and Amiga desktops. |
| [Image viewer (zoom and pan)](docs/extra-widgets/image-viewer.md) | Shipped | Qt QGraphicsView image viewers, GTK GtkPicture in a scrolled window, macOS image views in Preview, KDE Gwenview. |
| [Image well](docs/extra-widgets/image-well.md) | Shipped | macOS editable NSImageView, the Mac OS 8 image well, KDE KPixmapRegionSelector, avatar pickers in GTK and KDE settings. |
| [Input dialog (ask for one value)](docs/extra-widgets/input-dialog.md) | Shipped | Qt QInputDialog, Motif prompt and selection dialogs (XmSelectionBox), KDE input dialogs, Delphi InputBox, Java JOptionPane. |
| [Level indicator (meter)](docs/extra-widgets/level-indicator.md) | Shipped | macOS NSLevelIndicator, GTK GtkLevelBar, KDE KCapacityBar, AmigaOS fuelgauge.gadget, MUI Levelmeter. |
| [Log view (append-only output)](docs/extra-widgets/log-view.md) | Shipped | Output panels in VS Code and Qt Creator, Dear ImGui's console and log examples, plain-text log widgets in Qt. |
| [Menu button and split button](docs/extra-widgets/menu-button.md) | Shipped | Qt QToolButton menu modes, GTK GtkMenuButton and libadwaita's split button, macOS pull-down buttons and NSComboButton, Win32 split buttons, the Mac OS 8 bevel button with a pop-up arrow. |
| [New password (enter, confirm, strength)](docs/extra-widgets/new-password.md) | Shipped | KDE KNewPasswordWidget, the macOS password assistant, account setup screens in GTK and Windows. |
| [Node graph editor](docs/extra-widgets/node-graph.md) | Shipped | The node editors of Blender and of Unreal Engine's Blueprints, the QtNodes library for Qt, the node editor add-ons of Dear ImGui and egui, and the patchers of Max and Pure Data. |
| [On-screen keyboard and numeric keypad](docs/extra-widgets/onscreen-keyboard.md) | Shipped | the touch keyboards of iOS, Android, and Windows tablet mode, GNOME's Onboard and Caribou, the Qt Virtual Keyboard, and the numeric keypads of kiosks, ATMs, and point-of-sale terminals. |
| [Pagination (page navigator)](docs/extra-widgets/pagination.md) | Shipped | Web and data-table pagination controls. |
| [Path field (file or folder with Browse)](docs/extra-widgets/path-field.md) | Shipped | KDE KUrlRequester, AmigaOS getfile.gadget and MUI Popasl, GTK file chooser buttons, Delphi TButtonedEdit. |
| [Popover: a floating panel anchored to a control](docs/extra-widgets/popover.md) | Shipped | macOS NSPopover, GTK GtkPopover, MUI Popobject, and the pop-up panels of KDE's date and color buttons. |
| [Progress dialog](docs/extra-widgets/progress-dialog.md) | Shipped | Qt QProgressDialog, KDE job progress dialogs, the Windows progress dialog, BeOS/Haiku BStatusBar windows. |
| [Property grid (name and value inspector)](docs/extra-widgets/property-grid.md) | Shipped | Delphi's Object Inspector and TValueListEditor, the Qt property browser used by Qt Designer, NeXTSTEP Interface Builder inspectors, Visual Studio's property window. |
| [Range slider (two thumbs)](docs/extra-widgets/range-slider.md) | Shipped | Qt Quick's RangeSlider, Flutter's RangeSlider, Material and Ant Design sliders in range mode. |
| [Rating (stars)](docs/extra-widgets/rating.md) | Shipped | Media library and review ratings across platforms. |
| [Recent files menu](docs/extra-widgets/recent-files-menu.md) | Shipped | KDE's recent-files action, Open Recent on macOS, most-recently-used lists in Win32 and Delphi, GTK's recent manager. |
| [Record navigator](docs/extra-widgets/record-navigator.md) | Shipped | Delphi's TDBNavigator and Lazarus's DBNavigator, the record buttons of Microsoft Access forms, Visual Basic's Data control, the navigation bar of Qt's data-widget-mapper examples. |
| [Rich text editor](docs/extra-widgets/rich-text-editor.md) | Shipped | Qt's QTextEdit, GTK's text view with tags, the Windows rich edit control and Delphi's TRichEdit, macOS's NSTextView, and the small editors built on them: WordPad and TextEdit. |
| [Rich text view (formatted, read-only)](docs/extra-widgets/rich-text-view.md) | Shipped | Qt's text browser, GTK's text view with tags, Tk's text widget, Markdown viewers for egui, WinUI, and Flutter. |
| [Rule editor (query builder)](docs/extra-widgets/rule-editor.md) | Shipped | macOS NSPredicateEditor and NSRuleEditor (smart folders), mail-filter editors in KDE and GTK applications, Windows advanced search. |
| [Ruler](docs/extra-widgets/ruler.md) | Shipped | macOS NSRulerView, KDE KRuler, MUI Scale, word-processor and layout-program rulers. |
| [Scheduler (day, week, month)](docs/extra-widgets/scheduler.md) | Shipped | the day, week, and month views of Microsoft Outlook's calendar, Apple Calendar, KDE KOrganizer's agenda view, GNOME Calendar, and Mozilla Thunderbird's calendar. |
| [Segmented control](docs/extra-widgets/segmented-control.md) | Shipped | macOS NSSegmentedControl, GTK linked button boxes and GtkStackSwitcher, Qt exclusive QButtonGroup of tool buttons, Delphi TButtonGroup. |
| [Settings dialog](docs/extra-widgets/settings-dialog.md) | Shipped | KDE KPageDialog and KConfigDialog, libadwaita's preferences dialog, Windows property sheets, macOS Settings windows. |
| [Shortcut field (key combination recorder)](docs/extra-widgets/shortcut-field.md) | Shipped | Qt QKeySequenceEdit, KDE KKeySequenceWidget, Win32 hotkey control, Delphi THotKey. |
| [Keyboard shortcuts editor](docs/extra-widgets/shortcuts-editor.md) | Shipped | KDE KShortcutsEditor, the Qt Creator and GTK keyboard shortcut settings, macOS keyboard shortcut preferences. |
| [Sidebar (navigation list)](docs/extra-widgets/sidebar.md) | Shipped | macOS source lists, GTK GtkStackSidebar, KDE KPageWidget's list mode, libadwaita's sidebar, Windows navigation panes. |
| [Sparkline (word-sized trend line)](docs/extra-widgets/sparkline.md) | Shipped | Edward Tufte's sparklines, Excel sparklines. |
| [Stepper (up and down arrows)](docs/extra-widgets/stepper.md) | Shipped | macOS NSStepper, the Mac OS 8 little arrows control, Win32 up-down control, Delphi TUpDown. |
| [Task dialog (alert with details and options)](docs/extra-widgets/task-dialog.md) | Shipped | Windows task dialogs and command links, Qt QMessageBox detailed text and check box, macOS NSAlert suppression and accessory views, GEM form_alert. |
| [Terminal view (cell grid, cursor, selection, scrollback)](docs/extra-widgets/terminal-view.md) | Shipped | xterm, the DEC VT100 and VT220 terminals, Alacritty, GNOME Terminal (VTE), Windows Terminal, macOS Terminal. |
| [Timeline and Gantt chart](docs/extra-widgets/timeline.md) | Shipped | the Gantt Chart view of Microsoft Project, GanttProject, KDE's Calligra Plan (KPlato), OmniPlan, and Frappe Gantt. |
| [Time field and date-time field](docs/extra-widgets/time-field.md) | Shipped | Qt QTimeEdit and QDateTimeEdit, KDE KTimeComboBox and KDateTimeEdit, macOS textual NSDatePicker, the Mac OS 8 clock control, Delphi TTimePicker. |
| [Toast notifications](docs/extra-widgets/toasts.md) | Shipped | Android snackbars, Windows and macOS in-app notifications, web toast libraries. |
| [Token field (tags in a field)](docs/extra-widgets/token-field.md) | Shipped | macOS NSTokenField, tag modes of Ant Design's Select and Material's Autocomplete, Fluent's tag picker, Flutter's input chips. |
| [Tool palette (grid of tool buttons)](docs/extra-widgets/tool-palette.md) | Shipped | Delphi's component palette, AmigaOS palette.gadget and ReAction speedbar, NeXTSTEP NSMatrix, paint-program tool boxes (GEM paint programs, MacPaint), Win32 toolbars in check-group mode. |
| [Tree view (outline)](docs/extra-widgets/tree-view.md) | Shipped | Qt QTreeView, GTK tree views, macOS NSOutlineView, KDE, Motif XmContainer (outline mode), AmigaOS hierarchical listbrowser, Win32 tree view. |
| [Waveform view and transport bar](docs/extra-widgets/waveform.md) | Shipped | the waveform views of Audacity, Ardour, Adobe Audition, and Apple's Logic Pro and GarageBand, and the transport controls of media players and tape decks. |
| [Wizard (step-by-step assistant)](docs/extra-widgets/wizard.md) | Shipped | GTK GtkAssistant, Qt QWizard, KDE KAssistantDialog, Windows wizards, Mac OS X setup assistants. |

## Checking a proposal

Before proposing a widget, a feature, or a visual change, ask:

1. Can it be drawn with fills, one-pixel borders, text, and simple glyphs?
2. Does it behave like the other widgets: same states, keyboard handling, events, and callbacks?
3. Does it work in outline drawing mode and on slow hardware?
4. Would ordinary applications use it, or is it there because another toolkit has it?
5. Does it add a dependency? If so, why is that worth it?

If the answers point toward "fancier", the feature probably belongs in the application or in a
separate widget library, not in `pushrod-widgets`. If a widget library needs something the core
doesn't expose, that's a core issue worth opening.
