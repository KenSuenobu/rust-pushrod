---
sidebar_position: 1.5
title: Design philosophy
---

# Design philosophy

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
read instantly and at any size or resolution. The pointer follows the same rules: Pushrod draws
its own [pointer set](./events/pointer-shapes.md), black with a white outline, and its shape
says what will happen (an I-beam over text, a resize arrow over a divider, no-drop over a
target that refuses).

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
[`docs/widgets/`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/widgets/README.md), with mockups.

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
  the system's own Open and Save dialogs instead of Pushrod's [file chooser](./widgets/file-chooser.md#native-chooser-on-windows-and-macos)
  (`FileChooserStyle::NativeWhereAvailable`), because users expect their cloud and network
  locations there, and a sandboxed application may see no other files. Pushrod's chooser stays the
  default everywhere, and every other system always uses it.
- No widget added just because another toolkit has it. If ordinary applications don't need it,
  it is parked.

## If you want it fancier

That's up to the application, and Pushrod stays out of the way:

- **Draw it yourself.** A widget's `paint` function is yours: [write your own widget](./guides/creating-widgets.md),
  or use the Custom Paint widget for one-off drawing.
- **Change colors, border, and font per state.** Per-state appearance lets an application restyle
  a widget within the flat style.
- **Theming hooks may come later.** Themes and skins are a distant-future epic and are not
  scheduled. Until then, the core stays simple.

## The same rule beyond looks

KISS applies to the whole library, not just to drawing:

- **Few dependencies.** Nothing new at run time without a strong reason.
- **Self-contained.** SDL2 for graphics and input; Pushrod draws everything else.
- **One event model.** Every internal action emits an event. Handle events with callbacks
  registered by widget ID, or with your own event loop; both use the same events.
- **IDs are the contract.** Widgets are addressed by stable IDs, so forms built in a designer
  and code written by hand work the same way.
- **Fictional sample data.** Demos, examples, tests, mockups, and documentation never contain
  real names or personal information (see [CONTRIBUTING.md](https://github.com/KenSuenobu/rust-pushrod/blob/main/CONTRIBUTING.md)).

## Where the designs come from

Pushrod's widgets are not invented from nothing, and credit belongs where it is due. The overall
look and the object model come from Atari TOS 2.06 (GEM AES), NeXTSTEP, and Mac OS; the base
widgets also draw on Motif, Intergraph workstations, classic Mac OS, and AmigaOS; and widgets,
events, and callbacks draw on Qt, GTK, and other systems. Pushrod takes the *ideas* only: every
widget is drawn in Pushrod's own flat style, under Pushrod's own names, with Pushrod's own
behavior.

The tables list each widget and the designs that inspired it. The same credit appears at the end
of each widget's documentation page. Every new widget adds its row here when it is added.

### Standard widgets (`pushrod-widgets`)

| Widget | Status | Inspired by |
|---|---|---|
| [Alert](./widgets/alert.md) | Shipped | Alerts on GEM, the classic Mac, Motif, Qt, and GTK. |
| [Boxed Label](./widgets/boxed-label.md) | Shipped | Boxed text objects in GEM; framed labels in most toolkits. |
| [Button](./widgets/button.md) | Shipped | Default and cancel buttons on the classic Mac, GEM, Motif, Windows, Qt, and GTK; toggle buttons everywhere. |
| [Check Box](./widgets/check-box.md) | Shipped | Check boxes on every system; tri-state check boxes in Qt, GTK, and Windows. |
| [Choice Button](./widgets/choice-button.md) | Shipped | Pop-up buttons on NeXTSTEP and the Mac; option menus in Motif; cycle gadgets on AmigaOS; combo boxes in Qt and GTK. |
| [Combo Box](./widgets/combo-box.md) | Shipped | Combo boxes in Motif, Windows, Qt, and GTK. |
| [Container](./widgets/container.md) | Shipped | Scrolling windows and panes on every desktop system; designed forms with their own 0,0 origin. |
| [Context Menu](./widgets/context-menu.md) | Shipped | Contextual menus on the Mac, Windows, Qt, and GTK; fixed mouse-button roles on Intergraph workstations. |
| [Custom Paint](./widgets/custom-paint.md) | Shipped | Program-drawn objects in GEM; paint callbacks in Qt and GTK drawing areas. |
| [Expander](./widgets/expander.md) | Shipped | Disclosure triangles on the Mac; GTK expanders. |
| [File Chooser](./widgets/file-chooser.md) | Shipped | File selectors on TOS, Motif, AmigaOS, Qt, and GTK. |
| [Frame](./widgets/frame.md) | Shipped | Box objects in GEM; framed boxes in every toolkit. |
| [Glyph Button](./widgets/glyph-button.md) | Shipped | Character boxes in GEM; arrow buttons in Motif. |
| [Group Box](./widgets/group-box.md) | Shipped | Titled frames on NeXTSTEP, Motif, Windows, Qt, and GTK. |
| [Icon](./widgets/icon-widget.md) | Shipped | Desktop icons on TOS, the classic Mac Finder, AmigaOS Workbench, and Windows. |
| [Image](./widgets/image-widget.md) | Shipped | Image objects in GEM; image views in Qt and GTK. |
| [Image Button](./widgets/image-button.md) | Shipped | Icon buttons in toolbars on every desktop system. |
| [Link Label](./widgets/link-label.md) | Shipped | Link labels in Windows, Qt, and GTK. |
| [List View](./widgets/list-view.md) | Shipped | Scrolling lists on AmigaOS, Motif, the Mac, Qt, and GTK; item models in Qt and GTK. |
| [Menu Bar and Menus](./widgets/menu-bar-and-menus.md) | Shipped | Menus on every desktop system; shared actions from Qt. |
| [Message Bar](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/widgets/message-bar.md) | Planned | GTK info bars; inline notifications in modern applications. |
| [Panel](./widgets/panel.md) | Shipped | Filled and invisible boxes in GEM that hold other objects; panels in Qt and GTK. |
| [Progress Bar](./widgets/progress-bar.md) | Shipped | The HTML progress element; progress bars on every desktop system. |
| [Radio Button](./widgets/radio-button.md) | Shipped | Radio button groups on every system. |
| [Scroll Bar](./widgets/scroll-bar.md) | Shipped | Proportional scroll bars on AmigaOS, Motif, NeXTSTEP, and later the Mac. |
| [Separator](./widgets/separator.md) | Shipped | Separators in Qt, GTK, Windows, and the classic Mac. |
| [Slider](./widgets/slider.md) | Shipped | Sliders on AmigaOS, Motif, NeXTSTEP, Qt, and GTK. |
| [Spin Box](./widgets/spin-box.md) | Shipped | Spin buttons in Motif, Windows, Qt, and GTK; little arrows on the Mac; numeric fields on AmigaOS. |
| [Spinner](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/widgets/spinner.md) | Planned | Busy spinners on the Mac, in Qt and GTK, and the indeterminate HTML progress element. |
| [Split View](./widgets/split-view.md) | Shipped | Split views on NeXTSTEP and the Mac, paned windows in Motif, splitters in Qt and GTK. |
| [Status Bar](./widgets/status-bar.md) | Shipped | Status bars in Windows, Qt, and GTK. |
| [Switch](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/widgets/switch.md) | Planned | GTK switches; mobile settings switches. |
| [Tab View](./widgets/tab-view.md) | Shipped | Tabbed pages in Motif, NeXTSTEP, Windows, Qt, and GTK. |
| [Table View](./widgets/table-view.md) | Shipped | Report-style lists in Windows; table views in Qt, GTK, and the Mac. |
| [Text](./widgets/text.md) | Shipped | String and text objects in GEM; labels in every toolkit. |
| [Text Area](./widgets/text-area.md) | Shipped | Plain-text editors in Qt, GTK, the classic Mac, and Windows. |
| [Text Field](./widgets/text-field.md) | Shipped | Template-and-validation fields in GEM; numeric fields on AmigaOS; validators and input masks in Qt; combined label+field controls in Haiku. |
| [Toolbar](./widgets/toolbar.md) | Shipped | Toolbars in Windows, the Mac, Qt, and GTK. |
| [Tooltip](./widgets/tooltip.md) | Shipped | Balloon Help on the classic Mac; tooltips in Windows, Qt, and GTK. |
| [Validation Summary](./widgets/validation-summary.md) | Shipped | The ASP.NET validation summary; error lists at the top of web forms. |

### Extra widgets (`pushrod-extra-widgets`)

| Widget | Status | Inspired by |
|---|---|---|
| [About dialog](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/about-dialog.md) | Planned | GTK GtkAboutDialog, KDE's About dialog, the macOS standard about panel, Qt's about box, the Atari and Amiga "About" requesters. |
| [Accordion (one section open at a time)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/accordion.md) | Planned | Qt QToolBox, Delphi TCategoryPanelGroup, MUI register-style groups, the side panels of many design tools. |
| [Breadcrumb bar (path control)](./extra-widgets/breadcrumb-bar.md) | Shipped | macOS NSPathControl, KDE KUrlNavigator, the GTK file chooser's path bar, Windows Explorer's address bar. |
| [Calendar (month view)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/calendar.md) | Planned | GTK GtkCalendar, Qt QCalendarWidget, KDE KDatePicker, AmigaOS datebrowser.gadget, macOS graphical NSDatePicker, Win32 month calendar control. |
| [Canvas view (zoomable surface of items)](./extra-widgets/canvas-view.md) | Shipped | Tk's Canvas, Qt's Graphics View, JavaFX's scene graph, the node canvases of egui and Dear ImGui add-ons. |
| [Character picker](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/character-picker.md) | Planned | KDE KCharSelect, the Windows Character Map, the macOS character viewer, GTK's emoji chooser. |
| [Charts: line, bar, area, and donut](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/charts.md) | Planned | Qt Charts, Swift Charts, Excel's chart types, Edward Tufte's data-ink guidance. |
| [Check list](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/check-list.md) | Planned | Delphi TCheckListBox, Qt checkable list items, Win32 list views with check boxes, macOS tables with a check column, KDE settings lists. |
| [Color well and color picker](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/color-picker.md) | Planned | macOS NSColorWell and the color panel, GTK GtkColorButton and GtkColorChooser, Qt QColorDialog, KDE KColorButton, AmigaOS colorwheel.gadget and getcolor.gadget, Motif XmColorSelector. |
| [Column browser](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/column-browser.md) | Planned | NeXTSTEP NSBrowser, the macOS Finder's column view, Motif-era file managers. |
| [Command palette](./extra-widgets/command-palette.md) | Shipped | The command palettes of VS Code and Sublime Text, Search Everywhere in JetBrains tools, Blender's operator search, the locator in Qt Creator. |
| [Data grid (editable table)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/data-grid.md) | Planned | Delphi TStringGrid and TDBGrid, Qt QTableView with item delegates, Win32 grid controls, GTK editable cell renderers. |
| [Date picker](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/date-picker.md) | Planned | Qt QDateEdit, KDE KDateComboBox, Win32 date and time picker, GTK date entries, the Mac OS 8 clock control. |
| [Dial (rotary knob)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/dial.md) | Planned | Qt QDial, MUI Knob, macOS circular NSSlider, and audio software. |
| [Dock layout: tabbed panes that can be rearranged and pulled out](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/dock-layout.md) | Planned | Qt dock widgets, Visual Studio and JetBrains tool windows, Delphi docking. |
| [Document tabs (closable and reorderable)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/document-tabs.md) | Planned | Qt QTabBar (closable, movable), GTK notebooks and libadwaita's tab bar, KDE editors, macOS window tabs, code editors. |
| [Drag value (numeric scrubber)](./extra-widgets/drag-value.md) | Shipped | egui's DragValue, Dear ImGui's drag fields, numeric fields in Blender, Figma, Unity, and Godot inspectors. |
| [Drawer (collapsible side panel)](./extra-widgets/drawer.md) | Shipped | macOS NSDrawer and collapsible split-view sidebars, Delphi TSplitView, Qt QDockWidget, libadwaita's overlay split view. |
| [Dual list (list builder)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/dual-list.md) | Planned | KDE KActionSelector, Windows column choosers, toolbar customizers in many toolkits. |
| [Editable list (add, remove, reorder)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/editable-list.md) | Planned | KDE KEditListWidget, the macOS add/remove button bar under tables, Qt Designer's string list editor, GTK preferences lists. |
| [Filter field (live filter for lists, tables, and trees)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/filter-field.md) | Planned | KDE KTreeWidgetSearchLine, GTK GtkSearchEntry with filter models, macOS search fields in source lists. |
| [Find and replace bar](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/find-bar.md) | Planned | KDE's search bars in Kate and Okular, GTK GtkSearchBar, macOS NSTextFinder's find bar, browser find bars. |
| [Font chooser](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/font-chooser.md) | Planned | GTK GtkFontButton and GtkFontChooser, Qt QFontDialog and QFontComboBox, KDE KFontRequester and KFontChooser, AmigaOS getfont.gadget, GEM's font selector (fnts), Motif XmFontSelector. |
| [Icon grid view](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/icon-grid.md) | Planned | macOS NSCollectionView, GTK GtkIconView and GtkGridView, Qt QListView in icon mode, KDE file views, Motif XmContainer (spatial mode), Win32 list view in icon mode, the Atari and Amiga desktops. |
| [Image viewer (zoom and pan)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/image-viewer.md) | Planned | Qt QGraphicsView image viewers, GTK GtkPicture in a scrolled window, macOS image views in Preview, KDE Gwenview. |
| [Image well](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/image-well.md) | Planned | macOS editable NSImageView, the Mac OS 8 image well, KDE KPixmapRegionSelector, avatar pickers in GTK and KDE settings. |
| [Input dialog (ask for one value)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/input-dialog.md) | Planned | Qt QInputDialog, Motif prompt and selection dialogs (XmSelectionBox), KDE input dialogs, Delphi InputBox, Java JOptionPane. |
| [Level indicator (meter)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/level-indicator.md) | Planned | macOS NSLevelIndicator, GTK GtkLevelBar, KDE KCapacityBar, AmigaOS fuelgauge.gadget, MUI Levelmeter. |
| [Log view (append-only output)](./extra-widgets/log-view.md) | Shipped | Output panels in VS Code and Qt Creator, Dear ImGui's console and log examples, plain-text log widgets in Qt. |
| [Menu button and split button](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/menu-button.md) | Planned | Qt QToolButton menu modes, GTK GtkMenuButton and libadwaita's split button, macOS pull-down buttons and NSComboButton, Win32 split buttons, the Mac OS 8 bevel button with a pop-up arrow. |
| [New password (enter, confirm, strength)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/new-password.md) | Planned | KDE KNewPasswordWidget, the macOS password assistant, account setup screens in GTK and Windows. |
| [Pagination (page navigator)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/pagination.md) | Planned | Web and data-table pagination controls. |
| [Path field (file or folder with Browse)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/path-field.md) | Planned | KDE KUrlRequester, AmigaOS getfile.gadget and MUI Popasl, GTK file chooser buttons, Delphi TButtonedEdit. |
| [Popover: a floating panel anchored to a control](./extra-widgets/popover.md) | Shipped | macOS NSPopover, GTK GtkPopover, MUI Popobject, and the pop-up panels of KDE's date and color buttons. |
| [Progress dialog](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/progress-dialog.md) | Planned | Qt QProgressDialog, KDE job progress dialogs, the Windows progress dialog, BeOS/Haiku BStatusBar windows. |
| [Property grid (name and value inspector)](./extra-widgets/property-grid.md) | Shipped | Delphi's Object Inspector and TValueListEditor, the Qt property browser used by Qt Designer, NeXTSTEP Interface Builder inspectors, Visual Studio's property window. |
| [Range slider (two thumbs)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/range-slider.md) | Planned | Qt Quick's RangeSlider, Flutter's RangeSlider, Material and Ant Design sliders in range mode. |
| [Rating (stars)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/rating.md) | Planned | Media library and review ratings across platforms. |
| [Recent files menu](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/recent-files-menu.md) | Planned | KDE's recent-files action, Open Recent on macOS, most-recently-used lists in Win32 and Delphi, GTK's recent manager. |
| [Rich text view (formatted, read-only)](./extra-widgets/rich-text-view.md) | Shipped | Qt's text browser, GTK's text view with tags, Tk's text widget, Markdown viewers for egui, WinUI, and Flutter. |
| [Rule editor (query builder)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/rule-editor.md) | Planned | macOS NSPredicateEditor and NSRuleEditor (smart folders), mail-filter editors in KDE and GTK applications, Windows advanced search. |
| [Ruler](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/ruler.md) | Planned | macOS NSRulerView, KDE KRuler, MUI Scale, word-processor and layout-program rulers. |
| [Segmented control](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/segmented-control.md) | Planned | macOS NSSegmentedControl, GTK linked button boxes and GtkStackSwitcher, Qt exclusive QButtonGroup of tool buttons, Delphi TButtonGroup. |
| [Settings dialog](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/settings-dialog.md) | Planned | KDE KPageDialog and KConfigDialog, libadwaita's preferences dialog, Windows property sheets, macOS Settings windows. |
| [Shortcut field (key combination recorder)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/shortcut-field.md) | Planned | Qt QKeySequenceEdit, KDE KKeySequenceWidget, Win32 hotkey control, Delphi THotKey. |
| [Keyboard shortcuts editor](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/shortcuts-editor.md) | Planned | KDE KShortcutsEditor, the Qt Creator and GTK keyboard shortcut settings, macOS keyboard shortcut preferences. |
| [Sidebar (navigation list)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/sidebar.md) | Planned | macOS source lists, GTK GtkStackSidebar, KDE KPageWidget's list mode, libadwaita's sidebar, Windows navigation panes. |
| [Sparkline (word-sized trend line)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/sparkline.md) | Planned | Edward Tufte's sparklines, Excel sparklines. |
| [Stepper (up and down arrows)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/stepper.md) | Planned | macOS NSStepper, the Mac OS 8 little arrows control, Win32 up-down control, Delphi TUpDown. |
| [Task dialog (alert with details and options)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/task-dialog.md) | Planned | Windows task dialogs and command links, Qt QMessageBox detailed text and check box, macOS NSAlert suppression and accessory views, GEM form_alert. |
| [Time field and date-time field](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/time-field.md) | Planned | Qt QTimeEdit and QDateTimeEdit, KDE KTimeComboBox and KDateTimeEdit, macOS textual NSDatePicker, the Mac OS 8 clock control, Delphi TTimePicker. |
| [Toast notifications](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/toasts.md) | Planned | Android snackbars, Windows and macOS in-app notifications, web toast libraries. |
| [Token field (tags in a field)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/token-field.md) | Planned | macOS NSTokenField, tag modes of Ant Design's Select and Material's Autocomplete, Fluent's tag picker, Flutter's input chips. |
| [Tool palette (grid of tool buttons)](./extra-widgets/tool-palette.md) | Shipped | Delphi's component palette, AmigaOS palette.gadget and ReAction speedbar, NeXTSTEP NSMatrix, paint-program tool boxes (GEM paint programs, MacPaint), Win32 toolbars in check-group mode. |
| [Tree view (outline)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/tree-view.md) | Planned | Qt QTreeView, GTK tree views, macOS NSOutlineView, KDE, Motif XmContainer (outline mode), AmigaOS hierarchical listbrowser, Win32 tree view. |
| [Wizard (step-by-step assistant)](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/extra-widgets/wizard.md) | Planned | GTK GtkAssistant, Qt QWizard, KDE KAssistantDialog, Windows wizards, Mac OS X setup assistants. |

## Checking a proposal

Before proposing a widget, a feature, or a visual change, ask:

1. Can it be drawn with fills, one-pixel borders, text, and simple glyphs?
2. Does it behave like the other widgets: same states, keyboard handling, events, and callbacks?
3. Does it work in outline drawing mode and on slow hardware?
4. Would ordinary applications use it, or is it there because another toolkit has it?
5. Does it add a dependency? If so, why is that worth it?

If the answers point toward "fancier", the feature probably belongs in the application, not in
Pushrod.
