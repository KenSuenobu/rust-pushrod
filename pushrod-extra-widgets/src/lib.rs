// Pushrod Extra Widgets
// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! # pushrod-extra-widgets
//!
//! Larger and compound widgets for [Pushrod](https://docs.rs/pushrod): pickers, trees, property
//! grids, panels, and ready-made dialogs.  The standard widgets in `pushrod-widgets` stay
//! deliberately simple; anything bigger lives here, so applications that don't need it never pay
//! for it.
//!
//! The crate follows three rules:
//!
//! - **Only public APIs.** It depends on `pushrod` and `pushrod-widgets` alone, like any
//!   third-party widget library.  Anything it needs that the core doesn't expose is added to the
//!   core first.
//! - **Same look.** Flat fills, one-pixel borders, and text, as in the standard widgets: no
//!   bevels, gradients, shadows, glass, or rounded corners.
//! - **Built from parts.** Compound widgets reuse standard widgets as parts that applications can
//!   retrieve and restyle, rather than redrawing them.
//!
//! Register the standard widgets first, then the extra widgets, so form files can load both:
//!
//! ```rust
//! use pushrod::registry::WidgetRegistry;
//!
//! let mut registry = WidgetRegistry::new();
//!
//! pushrod_widgets::register(&mut registry);
//! pushrod_extra_widgets::register(&mut registry);
//!
//! assert!(registry.contains("pushrod.button"));
//! ```
//!
//! Every extra widget is registered under the `extra.` type-name prefix (`extra.popover`), so it
//! never replaces a standard widget.
//!
//! | Widget | Type name | Module |
//! |---|---|---|
//! | [`AboutDialog`] | `extra.about_dialog` | [`about_dialog`] |
//! | [`Accordion`] | `extra.accordion` | [`accordion`] |
//! | [`ActivityList`] | `extra.activity_list` | [`activity_list`] |
//! | [`BreadcrumbBar`] | `extra.breadcrumb_bar` | [`breadcrumb_bar`] |
//! | [`Calendar`] | `extra.calendar` | [`calendar`] |
//! | [`CanvasView`] | `extra.canvas_view` | [`canvas_view`] |
//! | [`CharacterPicker`] | `extra.character_picker` | [`character_picker`] |
//! | [`Chart`] | `extra.charts` | [`charts`] |
//! | [`CheckList`] | `extra.check_list` | [`check_list`] |
//! | [`ColorPicker`] | `extra.color_picker` | [`color_picker`] |
//! | [`ColorWell`] | `extra.color_well` | [`color_picker`] |
//! | [`ColumnBrowser`] | `extra.column_browser` | [`column_browser`] |
//! | [`CommandPalette`] | `extra.command_palette` | [`command_palette`] |
//! | [`DataGrid`] | `extra.data_grid` | [`data_grid`] |
//! | [`DatePicker`] | `extra.date_picker` | [`date_picker`] |
//! | [`DateTimeField`] | `extra.date_time_field` | [`time_field`] |
//! | [`Dial`] | `extra.dial` | [`dial`] |
//! | [`Gauge`] | `extra.gauge` | [`dial`] |
//! | [`DiffView`] | `extra.diff_view` | [`diff_view`] |
//! | [`DockLayout`] | `extra.dock_layout` | [`dock_layout`] |
//! | [`DonutChart`] | `extra.donut_chart` | [`charts`] |
//! | [`DocumentTabs`] | `extra.document_tabs` | [`document_tabs`] |
//! | [`DragValue`] | `extra.drag_value` | [`drag_value`] |
//! | [`Drawer`] | `extra.drawer` | [`drawer`] |
//! | [`DualList`] | `extra.dual_list` | [`dual_list`] |
//! | [`EditableList`] | `extra.editable_list` | [`editable_list`] |
//! | [`FilterField`] | `extra.filter_field` | [`filter_field`] |
//! | [`FindBar`] | `extra.find_bar` | [`find_bar`] |
//! | [`FontButton`] | `extra.font_button` | [`font_chooser`] |
//! | [`FontChooser`] | `extra.font_chooser` | [`font_chooser`] |
//! | [`HelpView`] | `extra.help_view` | [`help_view`] |
//! | [`HexView`] | `extra.hex_view` | [`hex_view`] |
//! | [`IconGrid`] | `extra.icon_grid` | [`icon_grid`] |
//! | [`ImageViewer`] | `extra.image_viewer` | [`image_viewer`] |
//! | [`ImageWell`] | `extra.image_well` | [`image_well`] |
//! | [`InputDialog`] | `extra.input_dialog` | [`input_dialog`] |
//! | [`LevelIndicator`] | `extra.level_indicator` | [`level_indicator`] |
//! | [`LogView`] | `extra.log_view` | [`log_view`] |
//! | [`MenuButton`] | `extra.menu_button` | [`menu_button`] |
//! | [`NewPassword`] | `extra.new_password` | [`new_password`] |
//! | [`NodeGraph`] | `extra.node_graph` | [`node_graph`] |
//! | [`OnscreenKeyboard`] | `extra.onscreen_keyboard` | [`onscreen_keyboard`] |
//! | [`Pagination`] | `extra.pagination` | [`pagination`] |
//! | [`PathField`] | `extra.path_field` | [`path_field`] |
//! | [`Popover`] | `extra.popover` | [`popover`] |
//! | [`ProgressDialog`] | `extra.progress_dialog` | [`progress_dialog`] |
//! | [`PropertyGrid`] | `extra.property_grid` | [`property_grid`] |
//! | [`RangeSlider`] | `extra.range_slider` | [`range_slider`] |
//! | [`Rating`] | `extra.rating` | [`rating`] |
//! | [`RecentFiles`] | `extra.recent_files_menu` | [`recent_files_menu`] |
//! | [`RecordNavigator`] | `extra.record_navigator` | [`record_navigator`] |
//! | [`RichTextEditor`] | `extra.rich_text_editor` | [`rich_text_editor`] |
//! | [`RichTextView`] | `extra.rich_text_view` | [`rich_text_view`] |
//! | [`RuleEditor`] | `extra.rule_editor` | [`rule_editor`] |
//! | [`Ruler`] | `extra.ruler` | [`ruler`] |
//! | [`Scheduler`] | `extra.scheduler` | [`scheduler`] |
//! | [`SegmentedControl`] | `extra.segmented_control` | [`segmented_control`] |
//! | [`SettingsDialog`] | `extra.settings_dialog` | [`settings_dialog`] |
//! | [`ShortcutField`] | `extra.shortcut_field` | [`shortcut_field`] |
//! | [`ShortcutsEditor`] | `extra.shortcuts_editor` | [`shortcuts_editor`] |
//! | [`Sidebar`] | `extra.sidebar` | [`sidebar`] |
//! | [`Sparkline`] | `extra.sparkline` | [`sparkline`] |
//! | [`SplitButton`] | `extra.split_button` | [`menu_button`] |
//! | [`Stepper`] | `extra.stepper` | [`stepper`] |
//! | [`TaskDialog`] | `extra.task_dialog` | [`task_dialog`] |
//! | [`TerminalView`] | `extra.terminal_view` | [`terminal_view`] |
//! | [`TimeField`] | `extra.time_field` | [`time_field`] |
//! | [`Timeline`] | `extra.timeline` | [`timeline`] |
//! | [`ToastHost`] | `extra.toasts` | [`toasts`] |
//! | [`TokenField`] | `extra.token_field` | [`token_field`] |
//! | [`ToolPalette`] |`extra.tool_palette` | [`tool_palette`] |
//! | [`TreeView`] | `extra.tree_view` | [`tree_view`] |
//! | [`Waveform`] | `extra.waveform` | [`waveform`] |
//! | [`Wizard`] | `extra.wizard` | [`wizard`] |

#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
// A library never writes to the console; it logs through the `log` facade instead.
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]
// Widgets are built on the public, safe APIs of the core and the standard widgets only; `unsafe`
// can never be allowed here.
#![forbid(unsafe_code)]

pub mod about_dialog;
pub mod accordion;
pub mod activity_list;
pub mod breadcrumb_bar;
pub mod calendar;
pub mod canvas_view;
pub mod character_picker;
pub mod charts;
pub mod check_list;
pub mod color_picker;
pub mod column_browser;
pub mod command_palette;
pub mod data_grid;
pub mod date_picker;
pub mod dial;
pub mod diff_view;
pub mod dock_layout;
pub mod document_tabs;
pub mod drag_value;
pub mod drawer;
pub mod dual_list;
pub mod editable_list;
pub mod filter_field;
pub mod find_bar;
pub mod font_chooser;
pub mod help_view;
pub mod hex_view;
pub mod icon_grid;
pub mod image_viewer;
pub mod image_well;
pub mod input_dialog;
pub mod level_indicator;
pub mod log_view;
pub mod menu_button;
pub mod new_password;
pub mod node_graph;
pub mod onscreen_keyboard;
pub mod pagination;
pub mod path_field;
pub mod popover;
pub mod progress_dialog;
pub mod property_grid;
pub mod range_slider;
pub mod rating;
pub mod recent_files_menu;
pub mod record_navigator;
pub mod rich_text_editor;
pub mod rich_text_view;
pub mod rule_editor;
pub mod ruler;
pub mod scheduler;
pub mod segmented_control;
pub mod settings_dialog;
pub mod shortcut_field;
pub mod shortcuts_editor;
pub mod sidebar;
pub mod sparkline;
pub mod stepper;
pub mod task_dialog;
pub mod terminal_view;
pub mod time_field;
pub mod timeline;
pub mod toasts;
pub mod token_field;
pub mod tool_palette;
pub mod tree_view;
pub mod waveform;
pub mod wizard;

pub use about_dialog::AboutDialog;
pub use accordion::Accordion;
pub use activity_list::ActivityList;
pub use breadcrumb_bar::BreadcrumbBar;
pub use calendar::Calendar;
pub use canvas_view::CanvasView;
pub use character_picker::CharacterPicker;
pub use charts::{Chart, DonutChart};
pub use check_list::CheckList;
pub use color_picker::{ColorPicker, ColorWell};
pub use column_browser::ColumnBrowser;
pub use command_palette::CommandPalette;
pub use data_grid::DataGrid;
pub use date_picker::DatePicker;
pub use dial::{Dial, Gauge};
pub use diff_view::DiffView;
pub use dock_layout::DockLayout;
pub use document_tabs::DocumentTabs;
pub use drag_value::DragValue;
pub use drawer::Drawer;
pub use dual_list::DualList;
pub use editable_list::EditableList;
pub use filter_field::FilterField;
pub use find_bar::FindBar;
pub use font_chooser::{FontButton, FontChooser};
pub use help_view::HelpView;
pub use hex_view::HexView;
pub use icon_grid::IconGrid;
pub use image_viewer::ImageViewer;
pub use image_well::ImageWell;
pub use input_dialog::InputDialog;
pub use level_indicator::LevelIndicator;
pub use log_view::LogView;
pub use menu_button::{MenuButton, SplitButton};
pub use new_password::NewPassword;
pub use node_graph::NodeGraph;
pub use onscreen_keyboard::OnscreenKeyboard;
pub use pagination::Pagination;
pub use path_field::PathField;
pub use popover::Popover;
pub use progress_dialog::ProgressDialog;
pub use property_grid::PropertyGrid;
pub use range_slider::RangeSlider;
pub use rating::Rating;
pub use recent_files_menu::RecentFiles;
pub use record_navigator::RecordNavigator;
pub use rich_text_editor::RichTextEditor;
pub use rich_text_view::RichTextView;
pub use rule_editor::RuleEditor;
pub use ruler::{Ruler, RulerOrientation, RulerUnit};
pub use scheduler::Scheduler;
pub use segmented_control::SegmentedControl;
pub use settings_dialog::{SettingsDialog, SettingsLayout, SettingsOutcome, SettingsPage};
pub use shortcut_field::ShortcutField;
pub use shortcuts_editor::ShortcutsEditor;
pub use sidebar::Sidebar;
pub use sparkline::Sparkline;
pub use stepper::Stepper;
pub use task_dialog::{TaskChoice, TaskDialog};
pub use terminal_view::TerminalView;
pub use time_field::{DateTimeField, TimeField};
pub use timeline::Timeline;
pub use toasts::ToastHost;
pub use token_field::TokenField;
pub use tool_palette::ToolPalette;
pub use tree_view::TreeView;
pub use waveform::Waveform;
pub use wizard::{Wizard, WizardOutcome, WizardPage};

use canvas_view::CanvasGrid;
use color_picker::ColorModel;
use data_grid::{CellEditor, GridColumn};
use drawer::DrawerSide;
use icon_grid::IconItem;
use level_indicator::{LevelStyle, TextPlacement};
use pushrod::action::Actions;
use pushrod::color::Color;
use pushrod::error::Error;
use pushrod::font::Font;
use pushrod::geometry::size;
use pushrod::registry::{Properties, PropertyValue, WidgetRegistry};
use pushrod::widget::Widget;
use pushrod_widgets::alert::AlertKind;
use pushrod_widgets::list_view::VecModel;
use pushrod_widgets::menu::Menu;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::table_view::{DEFAULT_COLUMN_WIDTH, TableColumn, VecTable, column_titles};
use segmented_control::{Segment, SegmentMode};
use tool_palette::{ToolLayout, ToolMode};
use tree_view::VecTree;

/// Registers every extra widget with a registry, under the `extra.` type-name prefix, so form
/// files and Chassis can load them by type name.
///
/// Call it after `pushrod_widgets::register`.  It only adds `extra.` names, so it never replaces a
/// standard widget or one registered by another library.
///
/// | Type name | Built from | Properties |
/// |---|---|---|
/// | `extra.about_dialog` | [`AboutDialog::new`]; the application opens it with `Ui::open_modal` | `name` (text, default `Application`), `version` (text), `copyright` (text), `website` (text), `credits` (text), `license` (text), `icon` (text, an image path; none by default) |
/// | `extra.accordion` | [`Accordion::new`]; the application adds each section's controls | `sections` (text, one title per line), `multiple` (bool, default `false`), `open` (int, the open section, -1 for none, default 0) |
/// | `extra.activity_list` | [`ActivityList::new`] with an empty [`ActivityModel`](activity_list::ActivityModel); the application takes a clone with `model()` and adds its jobs | none |
/// | `extra.breadcrumb_bar` | [`BreadcrumbBar::new`] | `segments` (text, one segment per line, outermost first) |
/// | `extra.calendar` | [`Calendar::new`] | `mode` (text: `single` or `range`; default `single`), `first_weekday` (text such as `monday`; the locale's by default), `min` and `max` (text, a date such as `2026-11-24`; none by default), `start` and `end` (text, the first and last selected date; none by default), `month` (text, any date in the month shown; the current month by default), `marks` (text, one date per line) |
/// | `extra.canvas_view` | [`CanvasView::new`] with no items; the application adds them | `content_width` (int, default 800), `content_height` (int, default 600), `zoom` (float, default 1), `grid` (text: `none`, `dots`, or `lines`; default `none`), `grid_spacing` (int, default 20), `snap` (bool, default `false`) |
/// | `extra.character_picker` | [`CharacterPicker::new`] | `font_family` (text; empty by default, for the default family), `font_style` (text: `regular`, `italic`, `bold`, or `bold italic`; default `regular`), `value` (text, one character; the first of Latin-1 by default), `recent` (text, the characters used last, one after the other) |
/// | `extra.charts` | [`Chart::new`] | `categories` (text, one label per line), `lines`, `bars`, and `areas` (text, one series per line: a name, a colon, and the values, separated by commas or spaces), `stacked` (bool, default `false`), `legend` (bool, default `false`), `table` (bool, shows the values as a table; default `false`), `range` (text, the bottom and top of the value axis; empty by default, to fit the values) |
/// | `extra.check_list` | [`CheckList::new`] with a [`VecModel`] | `items` (text, one row per line), `header` (text; none by default) |
/// | `extra.color_picker` | [`ColorPicker::new`] | `model` (text: `rgb` or `hsv`; default `rgb`), `value` (color, default black) |
/// | `extra.color_well` | [`ColorWell::new`] | `model` (text: `rgb` or `hsv`; default `rgb`), `value` (color, default black) |
/// | `extra.column_browser` | [`ColumnBrowser::new`] with a [`VecTree`] | `items` (text, one item per line, with a tab before it for each level), `column_width` (int, default 140) |
/// | `extra.command_palette` | [`CommandPalette::new`] with no actions; it reads the application's actions each time it opens | `top` (int, default 0) |
/// | `extra.data_grid` | [`DataGrid::new`] with a [`VecTable`] | `columns` (text, the titles separated by commas, each optionally followed by a colon and its editor: `text`, `number`, `check`, or `date`; such as `Item, Qty:number, Paid:check`), `rows` (text, one row per line, its cells separated by tabs), `new_row` (bool, default `false`), `deletable` (bool, default `false`) |
/// | `extra.date_picker` | [`DatePicker::new`] | `format` (text such as `dd.mm.yyyy`; the locale's by default), `min` and `max` (text, a date such as `2026-11-24`; none by default), `value` (text, a date; none by default) |
/// | `extra.date_time_field` | [`DateTimeField::new`] | `format` (text: `12` or `24`; default `12`), `seconds` (bool, default `false`), `step` (int, minutes, default 1), `value` (text such as `2026-11-24 09:45`; default today at midnight) |
/// | `extra.dial` | [`Dial::new`] | `min` (float, default 0), `max` (float, default 100), `step` (float, default 1), `value` (float, default `min`), `wrapping` (bool, default `false`), `notches` (int, default 11), `show_value` (bool, default `false`), `prefix` (text) |
/// | `extra.gauge` | [`Gauge::new`] | `min` (float, default 0), `max` (float, default 100), `value` (float, default `min`), `warning` (float, none by default), `danger` (float, none by default), `ticks` (int 0 to 20, default 5), `label` (text), `unit` (text), `smoothing` (bool, default `false`) |
/// | `extra.diff_view` | [`DiffView::new`]; the application compares folders with [`DiffView::set_folders`] or [`DiffView::set_folder_items`] | `old` and `new` (text, the two texts compared; empty by default), `old_title` and `new_title` (text; default `Old` and `New`), `mode` (text: `side_by_side` or `inline`; default `side_by_side`) |
/// | `extra.dock_layout` | [`DockLayout::new`] with the panes listed; the application fills each pane's `pane:N` part | `panes` (text, one pane per line: an area (`left`, `right`, `top`, `bottom`, or `center`), a name, a colon, and the title, such as `left project: Project`), `closable` (text, the names of the panes with a close glyph, separated by commas; none by default) |
/// | `extra.donut_chart` | [`DonutChart::new`] | `slices` (text, one slice per line: a label, a colon, and the value), `legend` (bool, default `true`), `table` (bool, shows the values as a table; default `false`) |
/// | `extra.document_tabs` | [`DocumentTabs::new`]; the application puts its editor in the `page` part | `tabs` (text, one title per line), `active` (int, the active tab, default 0), `modified` (text, the positions of the modified tabs separated by commas, such as `1, 3`; none by default) |
/// | `extra.drag_value` | [`DragValue::new`] | `value` (float, default 0), `min` (float, default -1000000000), `max` (float, default 1000000000), `speed` (float, default 1), `decimals` (int 0 to 10, default 0), `prefix` (text), `suffix` (text) |
/// | `extra.drawer` | [`Drawer::new`] with an empty `Panel` as its content | `side` (text: `left`, `right`, or `bottom`; default `left`), `title` (text), `collapsed` (bool, default `false`), `width` (int, default 160) |
/// | `extra.dual_list` | [`DualList::new`] | `available` (text, one item per line), `chosen` (text, one item per line), `available_label` (text, default `Available`), `chosen_label` (text, default `Chosen`), `filters` (bool, default `false`) |
/// | `extra.editable_list` | [`EditableList::new`] | `items` (text, one item per line), `unique` (bool, default `false`) |
/// | `extra.filter_field` | [`FilterField::new`]; the application binds it with `view`, and wraps the view's data in [`FilteredList`](filter_field::FilteredList), [`FilteredTable`](filter_field::FilteredTable), or [`FilteredTree`](filter_field::FilteredTree) | `view` (int, the view's widget ID; negative for none, the default), `no_match_text` (text, default `No matches`) |
/// | `extra.find_bar` | [`FindBar::new`]; the application binds it with `target`, a `TextArea` | `target` (int, the text area's widget ID; negative for none, the default), `replace` (bool, shows the replace row; default `false`) |
/// | `extra.font_button` | [`FontButton::new`]; the application gives it its fonts with `set_fonts` | `font_family` (text; empty by default, for the default family), `font_size` (int 1 to 288, default 14), `font_style` (text: `regular`, `italic`, `bold`, or `bold italic`; default `regular`) |
/// | `extra.font_chooser` | [`FontChooser::new`]; the application gives it its fonts with `set_fonts` | `font_family`, `font_size`, and `font_style`, as for `extra.font_button` |
/// | `extra.help_view` | [`HelpView::new`]; the `markdown` property becomes its `index` page, and the application adds more with `add_page` | `markdown` (text, the `index` page's Markdown; none by default), `open_links` (bool, default `true`) |
/// | `extra.hex_view` | [`HexView::new`] with no data; the application sets it with `set_data` or `set_source` | `bytes_per_row` (int, 1 to 64, default 16), `editable` (bool, default `false`), `mode` (text: `overwrite` or `insert`; default `overwrite`) |
/// | `extra.icon_grid` | [`IconGrid::new`] with a `Vec` of [`IconItem`]s | `items` (text, one icon per line: the caption, optionally followed by a tab and the picture's path), `cell_width` (int, at least 16, default 80), `cell_height` (int, at least 16, default 64) |
/// | `extra.image_viewer` | [`ImageViewer::new`] | `image` (text, an image file's path; empty by default), `zoom_mode` (text: `fit`, `fill`, `actual`, or `factor`; default `fit`), `zoom` (float, a factor from 0.05 to 16; when given, it wins over `zoom_mode`), `zoom_bar` (bool, default `false`) |
/// | `extra.image_well` | [`ImageWell::new`] | `image` (text, an image file's path; none by default), `square_crop` (bool, default `false`) |
/// | `extra.input_dialog` | [`InputDialog::text`], [`InputDialog::number`], or [`InputDialog::choice`]; the application opens it with `Ui::open_modal` | `kind` (text: `text`, `number`, or `choice`; default `text`), `title` (text), `label` (text), `value` (text, what a `text` dialog starts with), `number` (float, default `min`), `min` (float, default 0), `max` (float, default 100), `items` (text, one item per line), `editable` (bool, default `false`) |
/// | `extra.level_indicator` | [`LevelIndicator::new`] | `min` (float, default 0), `max` (float, default 100), `value` (float, default `min`), `warning` (float, none by default), `critical` (float, none by default), `segments` (int 0 to 100, default 0: one continuous bar), `text` (text), `text_placement` (text: `below`, `inside`, or `beside`; default `below`), `editable` (bool, default `false`) |
/// | `extra.log_view` | [`LogView::new`] | `max_lines` (int, default 10000), `wrap` (bool, default `false`), `timestamps` (bool, default `false`) |
/// | `extra.menu_button` | [`MenuButton::new`] with an empty menu; the application adds its items | `text` (text) |
/// | `extra.new_password` | [`NewPassword::new`]; the application adds its rules | `min_length` (int, at least 1, default 10) |
/// | `extra.node_graph` | [`NodeGraph::new`] with no nodes; the application adds its nodes and wires with `add_node` and `add_wire` | `content_width`, `content_height` (int, default 4000 by 3000), `zoom` (float, default 1), `grid` (text: `none`, `dots`, or `lines`; default `none`), `grid_spacing` (int, default 20), `snap` (bool, default `false`), `minimap` (bool, default `true`) |
/// | `extra.onscreen_keyboard` | [`OnscreenKeyboard::new`] with [`KeyboardLayout::us_english`](onscreen_keyboard::KeyboardLayout::us_english) | `layout` (text: `us_english`, `numeric_keypad`, or a layout in the [`KeyboardLayout`](onscreen_keyboard::KeyboardLayout) format; default `us_english`), `follow_focus` (bool, default `false`) |
/// | `extra.pagination` | [`Pagination::new`] | `pages` (int, default 1), `page` (int, default 1), `rows_per_page` (int, default 0: no field) |
/// | `extra.path_field` | [`PathField::new`] | `kind` (text: `open`, `save`, or `folder`; default `open`), `filters` (text, patterns separated by commas), `must_exist` (bool, default `false`), `completion` (bool, default `false`), `path` (text) |
/// | `extra.popover` | [`Popover::new`] with an empty `Panel` as its content | `modal` (bool, default `false`) |
/// | `extra.progress_dialog` | [`ProgressDialog::new`], hidden until [`ProgressDialog::start`] uses it | none |
/// | `extra.property_grid` | [`PropertyGrid::new`] with an empty [`PropertyList`](property_grid::PropertyList); the application sets the source | `divider` (int, default 110) |
/// | `extra.range_slider` | [`RangeSlider::new`] | `min` (float, default 0), `max` (float, default 100), `low` (float, default `min`), `high` (float, default `max`), `step` (float, default 0: no snapping), `min_gap` (float, default 0), `ticks` (float, default 0: none), `show_value` (bool, default `false`) |
/// | `extra.rating` | [`Rating::new`] | `max` (int 1 to 100, default 5), `half_steps` (bool, default `false`), `value` (float, default 0), `read_only` (bool, default `false`) |
/// | `extra.recent_files_menu` | [`RecentFiles::new`]; the application attaches it to a submenu | `max` (int, default 10), `application` (text, the name the list is saved under; none by default, so it is not saved) |
/// | `extra.record_navigator` | [`RecordNavigator::new`] over a source that allows nothing, so every button is disabled; the application builds the bar with its own source instead | none besides the core properties |
/// | `extra.rich_text_editor` | [`RichTextEditor::markdown`] | `markdown` (text, the document), `read_only` (bool, default `false`) |
/// | `extra.rich_text_view` | [`RichTextView::markdown`] | `markdown` (text, the document), `open_links` (bool, default `true`) |
/// | `extra.rule_editor` | [`RuleEditor::new`] | `fields` (text, one field per line: `Name: kind`, the kind `text`, `number`, `date`, or `choice` followed by its options separated by commas; none by default), `groups` (bool, default `false`) |
/// | `extra.ruler` | [`Ruler::new`] | `orientation` (text: `horizontal` or `vertical`; default `horizontal`), `unit` (text: `pixels`, `points`, `millimeters`, or `inches`; default `pixels`), `zero` (float, default 0), `scale` (float, default 1), `markers` (text, numbers separated by commas) |
/// | `extra.scheduler` | [`Scheduler::new`] over a source with no events that refuses every change; the application gives it its events with `set_source` | `view` (text: `day`, `week`, or `month`; default `week`), `date` (text, a day such as `2026-11-24`; today by default), `snap` (int, minutes from 1 to 720, default 30), `time_format` (text: `12` or `24`; default `12`), `first_weekday` (text: `monday` to `sunday`, or empty for the locale's) |
/// | `extra.segmented_control` | [`SegmentedControl::new`] | `segments` (text, one label per line), `mode` (text: `one` or `many`; default `one`), `fit_labels` (bool, default `false`) |
/// | `extra.settings_dialog` | [`SettingsDialog::new`] with an empty page for each category, to add controls to; the application opens it with `Ui::open_modal` and, for OK, calls [`SettingsDialog::apply_changes`] | `title` (text, default `Settings`), `pages` (text, one category per line), `layout` (text: `sidebar` or `tabs`; default `sidebar`), `search` (bool, default `true`) |
/// | `extra.shortcut_field` | [`ShortcutField::new`]; the application sets what conflicts with [`ShortcutField::set_conflicts`] | `value` (text such as `Ctrl+Shift+S`; none by default) |
/// | `extra.shortcuts_editor` | [`ShortcutsEditor::new`] with no actions; the application gives it them with [`ShortcutsEditor::set_actions`] | none besides the core properties |
/// | `extra.sidebar` | [`Sidebar::new`]; bind its pages with [`Sidebar::stack`] | `items` (text, one row per line: `# Title` for a heading, otherwise the label, optionally followed by a tab and a count, then a tab and an icon), `selected` (int, default 0), `filter` (bool, default `false`) |
/// | `extra.sparkline` | [`Sparkline::new`] | `values` (text, numbers separated by commas or spaces), `bars` (bool, default `false`), `min_max` (bool, default `false`), `reference` (float, none by default), `range` (text, the bottom and top of the scale; empty by default, to fit the values) |
/// | `extra.split_button` | [`SplitButton::new`] with an empty menu; the application adds its items | `text` (text) |
/// | `extra.stepper` | [`Stepper::new`] | `min` (float, default 0), `max` (float, default 100), `step` (float, default 1), `value` (float, default `min`), `wraps` (bool, default `false`) |
/// | `extra.task_dialog` | [`TaskDialog::new`]; the application opens it with `Ui::open_modal` | `title` (text), `instruction` (text), `icon` (text: `info`, `warning`, `error`, or `question`; none by default), `message` (text), `details` (text), `check` (text, the check box's label), `commands` (text, one per line: the title, a tab, and the description), `buttons` (text, one label per line) |
/// | `extra.terminal_view` | [`TerminalView::new`] with an empty screen; the application writes its cells | `columns` (int, default 80), `rows` (int, default 24), `scrollback` (int, lines kept above the screen, default 1000), `cursor` (text: `block`, `bar`, or `underline`; default `block`), `blinking` (bool, default `false`) |
/// | `extra.time_field` | [`TimeField::new`] | `format` (text: `12` or `24`; default `12`), `seconds` (bool, default `false`), `step` (int, minutes, default 1), `value` (text such as `21:05`; default `00:00`) |
/// | `extra.timeline` | [`Timeline::new`] with no rows; the application gives it its tasks and milestones with `set_items` | `zoom` (text: `hours`, `days`, `weeks`, `months`, or `years`; default `days`), `editable` (bool, default `false`), `list_width` (int, pixels from 40 to 400, default 150) |
/// | `extra.toasts` | [`ToastHost::new`] | `corner` (text: `top_left`, `top_right`, `bottom_left`, or `bottom_right`; default `bottom_right`), `max` (int, at least 1, default 3) |
/// | `extra.token_field` | [`TokenField::new`] | `separators` (text, the characters that end a token; default `,`), `unique` (bool, default `false`), `suggestions` and `tokens` (text, entries separated by a separator) |
/// | `extra.tool_palette` |[`ToolPalette::new`] with no items; the application adds them | `layout` (text: `grid` or `list`; default `grid`), `columns` (int, default 2), `cell_size` (int, default 30), `mode` (text: `select`, `click`, or `drag`; default `select`) |
/// | `extra.tree_view` | [`TreeView::new`] with a [`VecTree`] | `items` (text, one item per line, with a tab before it for each level and between its columns), `columns` (text, titles separated by commas; none by default), `selection_mode` (text: `single`, `range`, or `multiple`; default `single`), `row_height` (int, default 20), `draggable` (bool, default `false`) |
/// | `extra.waveform` | [`Waveform::new`] with no audio; the application gives it its samples with `set_audio` | `looping` (bool, default `false`) |
/// | `extra.wizard` | [`Wizard::new`] with an empty `Panel` for each page, to add controls to; the application opens it with `Ui::open_modal` | `title` (text), `pages` (text, one page per line: the step's name, optionally followed by a tab and the page's title; the step's name is the title when there is none), `step_list` (bool, default `true`) |
///
/// # Arguments
///
/// * `registry` - The registry to add the extra widgets to, usually
///   `engine.widget_registry()`.
pub fn register(registry: &mut WidgetRegistry) {
    registry.register_with_events(
        "extra.activity_list",
        activity_list::ACTIVITY_LIST_EVENTS,
        |_| {
            Ok(Box::new(ActivityList::new(
                activity_list::ActivityModel::new(),
            )))
        },
    );
    registry.register_with_events("extra.accordion", accordion::ACCORDION_EVENTS, |p| {
        let sections = p.get_text("sections").unwrap_or_default();
        let multiple = p.get_bool("multiple").unwrap_or(false);
        let mut accordion = Accordion::new(sections.lines()).multiple(multiple);

        if p.get_int("open") == Some(-1) {
            accordion.set_open(0, false);
        }

        let open = p
            .get_int("open")
            .and_then(|open| usize::try_from(open).ok())
            .filter(|&open| open < sections.lines().count());

        if let Some(open) = open {
            // In multiple mode too, `open` names the section shown, not one more.
            accordion.set_open(0, false);
            accordion.set_open(open, true);
        }

        Ok(Box::new(accordion))
    });
    registry.register_with_events("extra.sidebar", sidebar::SIDEBAR_EVENTS, |p| {
        let mut sidebar = Sidebar::new([]);

        if let Some(items) = p.get_text("items") {
            sidebar.set_property("items", &PropertyValue::Text(items.to_string()))?;
        }

        if let Some(selected) = p.get_int("selected").filter(|&selected| selected >= 0) {
            sidebar.set_property("selected", &PropertyValue::Int(selected))?;
        }

        let filter = p.get_bool("filter").unwrap_or(false);

        Ok(Box::new(sidebar.filter_field(filter)))
    });
    registry.register_with_events("extra.calendar", calendar::CALENDAR_EVENTS, |p| {
        let mut calendar = Calendar::new();

        for name in calendar::PROPERTY_NAMES {
            if let Some(text) = p.get_text(name) {
                calendar.set_property(name, &PropertyValue::Text(text.to_string()))?;
            }
        }

        Ok(Box::new(calendar))
    });
    registry.register_with_events("extra.charts", charts::CHART_EVENTS, |p| {
        let mut chart: Box<dyn Widget> = Box::new(Chart::new());

        for name in charts::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                chart.set_property(name, value)?;
            }
        }

        Ok(chart)
    });
    registry.register_with_events("extra.dock_layout", dock_layout::DOCK_LAYOUT_EVENTS, |p| {
        let panes = p.get_text("panes").unwrap_or_default();
        let closable = p.get_text("closable").unwrap_or_default();

        Ok(Box::new(DockLayout::from_lines(panes, closable)?))
    });
    registry.register_with_events("extra.donut_chart", charts::DONUT_CHART_EVENTS, |p| {
        let mut chart: Box<dyn Widget> = Box::new(DonutChart::new());

        for name in charts::DONUT_PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                chart.set_property(name, value)?;
            }
        }

        Ok(chart)
    });
    registry.register_with_events("extra.check_list", check_list::CHECK_LIST_EVENTS, |p| {
        let items = p.get_text("items").unwrap_or_default();
        let header = p.get_text("header").unwrap_or_default();

        Ok(Box::new(
            CheckList::new(VecModel::new(items.lines())).header(header),
        ))
    });
    registry.register_with_events(
        "extra.column_browser",
        column_browser::COLUMN_BROWSER_EVENTS,
        |p| {
            let items = VecTree::outline(p.get_text("items").unwrap_or_default());
            let mut browser = ColumnBrowser::new(items);

            for name in column_browser::PROPERTY_NAMES {
                if let Some(value) = p.get(name) {
                    browser.set_property(name, value)?;
                }
            }

            Ok(Box::new(browser))
        },
    );
    registry.register_with_events("extra.dual_list", dual_list::DUAL_LIST_EVENTS, |p| {
        let available = p.get_text("available").unwrap_or_default();
        let chosen = p.get_text("chosen").unwrap_or_default();
        let mut list = DualList::new(available.lines(), chosen.lines())
            .filters(p.get_bool("filters").unwrap_or(false));

        for name in ["available_label", "chosen_label"] {
            if let Some(text) = p.get_text(name) {
                list.set_property(name, &PropertyValue::Text(text.to_string()))?;
            }
        }

        Ok(Box::new(list))
    });
    registry.register_with_events(
        "extra.editable_list",
        editable_list::EDITABLE_LIST_EVENTS,
        |p| {
            let items = p.get_text("items").unwrap_or_default();
            let unique = p.get_bool("unique").unwrap_or(false);

            Ok(Box::new(EditableList::new(items.lines()).unique(unique)))
        },
    );
    registry.register_with_events(
        "extra.data_grid",
        data_grid::DATA_GRID_EVENTS,
        data_grid_from,
    );
    registry.register_with_events("extra.date_picker", date_picker::DATE_PICKER_EVENTS, |p| {
        let mut picker = DatePicker::new();

        for name in date_picker::PROPERTY_NAMES {
            if let Some(text) = p.get_text(name) {
                picker.set_property(name, &PropertyValue::Text(text.to_string()))?;
            }
        }

        Ok(Box::new(picker))
    });
    registry.register_with_events(
        "extra.color_picker",
        color_picker::COLOR_PICKER_EVENTS,
        |p| {
            let (color, model) = color_and_model(p)?;

            Ok(Box::new(ColorPicker::new(color).model(model)))
        },
    );
    registry.register_with_events("extra.color_well", color_picker::COLOR_PICKER_EVENTS, |p| {
        let (color, model) = color_and_model(p)?;

        Ok(Box::new(ColorWell::new(color).model(model)))
    });
    registry.register_with_events(
        "extra.character_picker",
        character_picker::CHARACTER_PICKER_EVENTS,
        |p| {
            let mut picker: Box<dyn Widget> = Box::new(CharacterPicker::new(Font::default()));

            for name in character_picker::PROPERTY_NAMES {
                if let Some(value) = p.get(name) {
                    picker.set_property(name, value)?;
                }
            }

            Ok(picker)
        },
    );
    registry.register_with_events(
        "extra.font_button",
        font_chooser::FONT_CHOOSER_EVENTS,
        |p| with_font(Box::new(FontButton::new(Font::default())), p),
    );
    registry.register_with_events(
        "extra.font_chooser",
        font_chooser::FONT_CHOOSER_EVENTS,
        |p| with_font(Box::new(FontChooser::new(Font::default())), p),
    );
    registry.register_with_events(
        "extra.filter_field",
        filter_field::FILTER_FIELD_EVENTS,
        |p| {
            let mut field = FilterField::new();

            for name in filter_field::PROPERTY_NAMES {
                if let Some(value) = p.get(name) {
                    field.set_property(name, value)?;
                }
            }

            Ok(Box::new(field))
        },
    );
    registry.register_with_events("extra.find_bar", find_bar::FIND_BAR_EVENTS, |p| {
        let mut bar = FindBar::new();

        for name in find_bar::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                bar.set_property(name, value)?;
            }
        }

        Ok(Box::new(bar))
    });
    registry.register_with_events("extra.hex_view", hex_view::HEX_VIEW_EVENTS, |p| {
        let mode = match p.get_text("mode") {
            Some(name) => hex_view::EditMode::from_name(name)
                .ok_or_else(|| Error::property("mode", "must be overwrite or insert"))?,
            None => hex_view::EditMode::Overwrite,
        };
        let bytes_per_row = p
            .get_int("bytes_per_row")
            .map_or(hex_view::DEFAULT_BYTES_PER_ROW, |n| {
                n.clamp(1, hex_view::MAX_BYTES_PER_ROW as i64) as usize
            });

        let mut view = HexView::new()
            .bytes_per_row(bytes_per_row)
            .editable(p.get_bool("editable").unwrap_or(false))
            .edit_mode(mode);
        let height = view.get_size().h;

        view.set_size(size(view.fitting_width(), height));
        Ok(Box::new(view))
    });
    registry.register_with_events("extra.icon_grid", icon_grid::ICON_GRID_EVENTS, |p| {
        let items: Vec<IconItem> = p
            .get_text("items")
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let (caption, image) = line.split_once('\t').unwrap_or((line, ""));

                IconItem::new(image, caption)
            })
            .collect();
        let mut grid = IconGrid::new(items);

        for name in icon_grid::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                grid.set_property(name, value)?;
            }
        }

        Ok(Box::new(grid))
    });
    registry.register("extra.input_dialog", input_dialog_from);
    registry.register_with_events(
        "extra.image_viewer",
        image_viewer::IMAGE_VIEWER_EVENTS,
        |p| {
            let mut viewer: Box<dyn Widget> = Box::new(ImageViewer::new(""));

            for name in image_viewer::PROPERTY_NAMES {
                if let Some(value) = p.get(name) {
                    viewer.set_property(name, value)?;
                }
            }

            Ok(viewer)
        },
    );
    registry.register_with_events("extra.image_well", image_well::IMAGE_WELL_EVENTS, |p| {
        let mut well: Box<dyn Widget> = Box::new(ImageWell::new());

        for name in image_well::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                well.set_property(name, value)?;
            }
        }

        Ok(well)
    });
    registry.register("extra.task_dialog", task_dialog_from);
    registry.register_with_events("extra.pagination", pagination::PAGINATION_EVENTS, |p| {
        let mut pager: Box<dyn Widget> = Box::new(Pagination::new(1));

        for name in pagination::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                pager.set_property(name, value)?;
            }
        }

        Ok(pager)
    });
    registry.register_with_events("extra.rating", rating::RATING_EVENTS, |p| {
        let mut stars: Box<dyn Widget> = Box::new(Rating::new(5));

        for name in rating::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                stars.set_property(name, value)?;
            }
        }

        Ok(stars)
    });
    registry.register_with_events("extra.path_field", path_field::PATH_FIELD_EVENTS, |p| {
        let mut field: Box<dyn Widget> = Box::new(PathField::new());

        for name in path_field::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                field.set_property(name, value)?;
            }
        }

        Ok(field)
    });
    registry.register_with_events("extra.rule_editor", rule_editor::RULE_EDITOR_EVENTS, |p| {
        let mut editor: Box<dyn Widget> =
            Box::new(RuleEditor::new([]).groups(p.get_bool("groups").unwrap_or(false)));

        if let Some(fields) = p.get("fields") {
            editor.set_property("fields", fields)?;
        }

        Ok(editor)
    });
    registry.register_with_events("extra.ruler", ruler::RULER_EVENTS, |p| {
        let mut scale: Box<dyn Widget> = Box::new(Ruler::new(RulerOrientation::Horizontal));

        for name in ruler::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                scale.set_property(name, value)?;
            }
        }

        Ok(scale)
    });
    registry.register_with_events("extra.scheduler", scheduler::SCHEDULER_EVENTS, |p| {
        let mut planner: Box<dyn Widget> = Box::new(Scheduler::detached());

        for name in scheduler::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                planner.set_property(name, value)?;
            }
        }

        Ok(planner)
    });
    registry.register_with_events(
        "extra.shortcut_field",
        shortcut_field::SHORTCUT_FIELD_EVENTS,
        |p| {
            let mut field: Box<dyn Widget> = Box::new(ShortcutField::new());

            if let Some(value) = p.get("value") {
                field.set_property("value", value)?;
            }

            Ok(field)
        },
    );
    registry.register_with_events(
        "extra.shortcuts_editor",
        shortcuts_editor::SHORTCUTS_EDITOR_EVENTS,
        |_| Ok(Box::new(ShortcutsEditor::new(&Actions::default()))),
    );
    registry.register_with_events(
        "extra.new_password",
        new_password::NEW_PASSWORD_EVENTS,
        |p| {
            let mut fields: Box<dyn Widget> = Box::new(NewPassword::new());

            if let Some(value) = p.get("min_length") {
                fields.set_property("min_length", value)?;
            }

            Ok(fields)
        },
    );
    registry.register_with_events(
        "extra.onscreen_keyboard",
        onscreen_keyboard::ONSCREEN_KEYBOARD_EVENTS,
        |p| {
            let mut keyboard: Box<dyn Widget> = Box::new(OnscreenKeyboard::new(
                onscreen_keyboard::KeyboardLayout::us_english(),
            ));

            for name in onscreen_keyboard::PROPERTY_NAMES {
                if let Some(value) = p.get(name) {
                    keyboard.set_property(name, value)?;
                }
            }

            Ok(keyboard)
        },
    );
    registry.register_with_events("extra.toasts", toasts::TOAST_EVENTS, |p| {
        let mut host: Box<dyn Widget> = Box::new(ToastHost::new());

        for name in toasts::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                host.set_property(name, value)?;
            }
        }

        Ok(host)
    });
    registry.register_with_events("extra.token_field", token_field::TOKEN_FIELD_EVENTS, |p| {
        let mut field: Box<dyn Widget> = Box::new(TokenField::new());

        for name in token_field::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                field.set_property(name, value)?;
            }
        }

        Ok(field)
    });
    registry.register_with_events(
        "extra.record_navigator",
        record_navigator::RECORD_NAVIGATOR_EVENTS,
        |_| Ok(Box::new(RecordNavigator::detached())),
    );
    registry.register_with_events(
        "extra.terminal_view",
        terminal_view::TERMINAL_VIEW_EVENTS,
        |p| {
            let cells = |name: &str, default: usize| {
                p.get_int(name)
                    .map_or(default, |n| n.clamp(1, 1000) as usize)
            };
            let cursor = match p.get_text("cursor") {
                Some(name) => terminal_view::CursorStyle::from_name(name)
                    .ok_or_else(|| Error::property("cursor", "must be block, bar, or underline"))?,
                None => terminal_view::CursorStyle::Block,
            };
            let scrollback = p
                .get_int("scrollback")
                .map_or(terminal_view::DEFAULT_SCROLLBACK, |n| {
                    n.clamp(0, 1_000_000) as usize
                });

            Ok(Box::new(
                TerminalView::new(
                    cells("columns", terminal_view::DEFAULT_COLUMNS),
                    cells("rows", terminal_view::DEFAULT_ROWS),
                )
                .scrollback(scrollback)
                .cursor_style(cursor)
                .blinking(p.get_bool("blinking").unwrap_or(false)),
            ))
        },
    );
    registry.register_with_events("extra.time_field", time_field::TIME_FIELD_EVENTS, |p| {
        configured(Box::new(TimeField::new()), p)
    });
    registry.register_with_events(
        "extra.date_time_field",
        time_field::TIME_FIELD_EVENTS,
        |p| configured(Box::new(DateTimeField::new()), p),
    );
    registry.register_with_events("extra.timeline", timeline::TIMELINE_EVENTS, |p| {
        let mut chart: Box<dyn Widget> = Box::new(Timeline::new());

        for name in timeline::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                chart.set_property(name, value)?;
            }
        }

        Ok(chart)
    });
    registry.register_with_events("extra.canvas_view", canvas_view::CANVAS_VIEW_EVENTS, |p| {
        let pixels = |name: &str, default: u32| {
            p.get_int(name)
                .map_or(default, |v| v.clamp(1, i64::from(u16::MAX)) as u32)
        };
        let spacing = pixels("grid_spacing", canvas_view::DEFAULT_GRID_SPACING);
        let grid = match p.get_text("grid") {
            Some(name) => CanvasGrid::from_name(name, spacing)
                .ok_or_else(|| Error::property("grid", "must be none, dots, or lines"))?,
            None => CanvasGrid::None,
        };
        let content = size(
            pixels("content_width", canvas_view::DEFAULT_CONTENT_SIZE.w),
            pixels("content_height", canvas_view::DEFAULT_CONTENT_SIZE.h),
        );

        Ok(Box::new(
            CanvasView::new(content)
                .grid(grid)
                .snap(p.get_bool("snap").unwrap_or(false))
                .zoom(p.get_float("zoom").map_or(1.0, |zoom| zoom as f32)),
        ))
    });
    registry.register_with_events("extra.node_graph", node_graph::NODE_GRAPH_EVENTS, |p| {
        let pixels = |name: &str, default: u32| {
            p.get_int(name)
                .map_or(default, |v| v.clamp(1, i64::from(u16::MAX)) as u32)
        };
        let spacing = pixels("grid_spacing", canvas_view::DEFAULT_GRID_SPACING);
        let grid = match p.get_text("grid") {
            Some(name) => CanvasGrid::from_name(name, spacing)
                .ok_or_else(|| Error::property("grid", "must be none, dots, or lines"))?,
            None => CanvasGrid::None,
        };
        let content = size(
            pixels("content_width", node_graph::DEFAULT_CONTENT_SIZE.w),
            pixels("content_height", node_graph::DEFAULT_CONTENT_SIZE.h),
        );

        Ok(Box::new(
            NodeGraph::new(content)
                .grid(grid)
                .snap(p.get_bool("snap").unwrap_or(false))
                .minimap(p.get_bool("minimap").unwrap_or(true))
                .zoom(p.get_float("zoom").map_or(1.0, |zoom| zoom as f32)),
        ))
    });
    registry.register_with_events(
        "extra.breadcrumb_bar",
        breadcrumb_bar::BREADCRUMB_BAR_EVENTS,
        |p| {
            let segments = p.get_text("segments").unwrap_or_default();

            Ok(Box::new(BreadcrumbBar::new(segments.lines())))
        },
    );
    registry.register_with_events(
        "extra.command_palette",
        command_palette::COMMAND_PALETTE_EVENTS,
        |p| {
            let top = p.get_int("top").map_or(0, |t| {
                t.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
            });

            Ok(Box::new(CommandPalette::new(&Actions::default()).top(top)))
        },
    );
    registry.register_with_events("extra.diff_view", diff_view::DIFF_VIEW_EVENTS, |p| {
        let mode = match p.get_text("mode") {
            Some(name) => diff_view::DiffMode::from_name(name)
                .ok_or_else(|| Error::property("mode", "must be side_by_side or inline"))?,
            None => diff_view::DiffMode::SideBySide,
        };

        Ok(Box::new(
            DiffView::new()
                .mode(mode)
                .titles(
                    p.get_text("old_title").unwrap_or("Old"),
                    p.get_text("new_title").unwrap_or("New"),
                )
                .texts(
                    p.get_text("old").unwrap_or_default(),
                    p.get_text("new").unwrap_or_default(),
                ),
        ))
    });
    registry.register_with_events("extra.dial", dial::DIAL_EVENTS, |p| {
        let min = p.get_float("min").unwrap_or(0.0);
        let mut dial = Dial::new(min, p.get_float("max").unwrap_or(100.0))
            .step(p.get_float("step").unwrap_or(1.0))
            .wrapping(p.get_bool("wrapping").unwrap_or(false))
            .value(p.get_float("value").unwrap_or(min))
            .show_value(p.get_bool("show_value").unwrap_or(false))
            .prefix(p.get_text("prefix").unwrap_or_default());

        if let Some(notches) = p.get_int("notches") {
            dial = dial.notches(notches.clamp(0, i64::from(u32::MAX)) as u32);
        }

        Ok(Box::new(dial))
    });
    registry.register("extra.gauge", |p| {
        let min = p.get_float("min").unwrap_or(0.0);
        let mut gauge = Gauge::new(min, p.get_float("max").unwrap_or(100.0))
            .value(p.get_float("value").unwrap_or(min))
            .label(p.get_text("label").unwrap_or_default())
            .unit(p.get_text("unit").unwrap_or_default())
            .smoothing(p.get_bool("smoothing").unwrap_or(false));

        if let Some(warning) = p.get_float("warning") {
            gauge = gauge.warning(warning);
        }

        if let Some(danger) = p.get_float("danger") {
            gauge = gauge.danger(danger);
        }

        if let Some(ticks) = p.get_int("ticks") {
            gauge = gauge.ticks(ticks.clamp(0, i64::from(u32::MAX)) as u32);
        }

        Ok(Box::new(gauge))
    });
    registry.register_with_events(
        "extra.document_tabs",
        document_tabs::DOCUMENT_TABS_EVENTS,
        |p| {
            let tabs = p.get_text("tabs").unwrap_or_default();
            let mut bar = DocumentTabs::new(tabs.lines());

            for index in p.get_text("modified").unwrap_or_default().split(',') {
                let index = index.trim();

                if index.is_empty() {
                    continue;
                }

                let index = index.parse::<usize>().ok().filter(|&i| i < bar.tab_count());
                let Some(index) = index else {
                    return Err(pushrod::error::Error::property(
                        "modified",
                        "must list tab positions separated by commas",
                    ));
                };

                bar.set_modified(index, true);
            }

            if let Some(active) = p.get_int("active").and_then(|a| usize::try_from(a).ok()) {
                bar.set_active(active);
            }

            Ok(Box::new(bar))
        },
    );
    registry.register_with_events(
        "extra.level_indicator",
        level_indicator::LEVEL_INDICATOR_EVENTS,
        |p| {
            let min = p.get_float("min").unwrap_or(0.0);
            let segments = p
                .get_int("segments")
                .map_or(0, |n| n.clamp(0, i64::from(u32::MAX)) as u32);
            let placement = match p.get_text("text_placement") {
                Some(name) => TextPlacement::from_name(name)?,
                None => TextPlacement::Below,
            };
            let mut indicator = LevelIndicator::new(min, p.get_float("max").unwrap_or(100.0))
                .value(p.get_float("value").unwrap_or(min))
                .level_style(LevelStyle::Discrete(segments))
                .text(p.get_text("text").unwrap_or_default())
                .text_placement(placement)
                .editable(p.get_bool("editable").unwrap_or(false));

            if let Some(warning) = p.get_float("warning") {
                indicator = indicator.warning(warning);
            }

            if let Some(critical) = p.get_float("critical") {
                indicator = indicator.critical(critical);
            }

            Ok(Box::new(indicator))
        },
    );
    registry.register_with_events("extra.drag_value", drag_value::DRAG_VALUE_EVENTS, |p| {
        let decimals = p
            .get_int("decimals")
            .map_or(0, |d| d.clamp(0, i64::from(drag_value::MAX_DECIMALS)) as u8);
        let drag_value = DragValue::new(p.get_float("value").unwrap_or(0.0))
            .range(
                p.get_float("min").unwrap_or(drag_value::DEFAULT_MIN),
                p.get_float("max").unwrap_or(drag_value::DEFAULT_MAX),
            )
            .speed(p.get_float("speed").unwrap_or(drag_value::DEFAULT_SPEED))
            .decimals(decimals)
            .prefix(p.get_text("prefix").unwrap_or_default())
            .suffix(p.get_text("suffix").unwrap_or_default());

        Ok(Box::new(drag_value))
    });
    registry.register_with_events("extra.drawer", drawer::DRAWER_EVENTS, |p| {
        let side = match p.get_text("side") {
            Some(name) => DrawerSide::from_name(name)
                .ok_or_else(|| Error::property("side", "must be left, right, or bottom"))?,
            None => DrawerSide::Left,
        };
        let width = p.get_int("width").map_or(drawer::DEFAULT_WIDTH, |w| {
            w.clamp(0, i64::from(u32::MAX)) as u32
        });
        let drawer = Drawer::new(
            side,
            p.get_text("title").unwrap_or_default(),
            Box::new(Panel::new()),
        )
        .width(width)
        .collapsed(p.get_bool("collapsed").unwrap_or(false));

        Ok(Box::new(drawer))
    });
    registry.register_with_events("extra.log_view", log_view::LOG_VIEW_EVENTS, |p| {
        let max_lines = p
            .get_int("max_lines")
            .map_or(log_view::DEFAULT_MAX_LINES, |m| {
                m.clamp(1, i64::from(u32::MAX)) as usize
            });

        Ok(Box::new(
            LogView::new(max_lines)
                .wrap(p.get_bool("wrap").unwrap_or(false))
                .timestamps(p.get_bool("timestamps").unwrap_or(false)),
        ))
    });
    registry.register_with_events(
        "extra.segmented_control",
        segmented_control::SEGMENTED_CONTROL_EVENTS,
        |p| {
            let mode = match p.get_text("mode") {
                Some(name) => SegmentMode::from_name(name)
                    .ok_or_else(|| Error::property("mode", "must be one or many"))?,
                None => SegmentMode::One,
            };
            let segments = p.get_text("segments").unwrap_or_default();

            Ok(Box::new(
                SegmentedControl::new(mode, segments.lines().map(Segment::new))
                    .fit_labels(p.get_bool("fit_labels").unwrap_or(false)),
            ))
        },
    );
    registry.register("extra.sparkline", |p| {
        let mut sparkline: Box<dyn Widget> = Box::new(Sparkline::new([]));

        for name in sparkline::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                sparkline.set_property(name, value)?;
            }
        }

        Ok(sparkline)
    });
    registry.register_with_events("extra.stepper", stepper::STEPPER_EVENTS, |p| {
        let min = p.get_float("min").unwrap_or(0.0);
        let stepper = Stepper::new(min, p.get_float("max").unwrap_or(100.0))
            .step(p.get_float("step").unwrap_or(1.0))
            .value(p.get_float("value").unwrap_or(min))
            .wraps(p.get_bool("wraps").unwrap_or(false));

        Ok(Box::new(stepper))
    });
    registry.register_with_events("extra.menu_button", menu_button::MENU_BUTTON_EVENTS, |p| {
        let text = p.get_text("text").unwrap_or_default();

        Ok(Box::new(MenuButton::new(text, Menu::new(""))))
    });
    registry.register_with_events(
        "extra.split_button",
        menu_button::SPLIT_BUTTON_EVENTS,
        |p| {
            let text = p.get_text("text").unwrap_or_default();

            Ok(Box::new(SplitButton::new(text, Menu::new(""))))
        },
    );
    registry.register_with_events("extra.popover", popover::POPOVER_EVENTS, |p| {
        let popover =
            Popover::new(Box::new(Panel::new())).modal(p.get_bool("modal").unwrap_or(false));

        Ok(Box::new(popover))
    });
    registry.register_with_events(
        "extra.progress_dialog",
        progress_dialog::PROGRESS_DIALOG_EVENTS,
        |_| Ok(Box::new(ProgressDialog::new())),
    );
    registry.register_with_events(
        "extra.property_grid",
        property_grid::PROPERTY_GRID_EVENTS,
        |p| {
            let divider = p
                .get_int("divider")
                .map_or(property_grid::DEFAULT_DIVIDER, |d| {
                    d.clamp(0, i64::from(u16::MAX)) as u32
                });

            Ok(Box::new(
                PropertyGrid::new(property_grid::PropertyList::default()).divider(divider),
            ))
        },
    );
    registry.register_with_events(
        "extra.range_slider",
        range_slider::RANGE_SLIDER_EVENTS,
        |p| {
            let min = p.get_float("min").unwrap_or(0.0);
            let max = p.get_float("max").unwrap_or(100.0);
            let slider = RangeSlider::new(min, max)
                .step(p.get_float("step").unwrap_or(0.0))
                .min_gap(p.get_float("min_gap").unwrap_or(0.0))
                .values(
                    p.get_float("low").unwrap_or(f64::NAN),
                    p.get_float("high").unwrap_or(f64::NAN),
                )
                .ticks(p.get_float("ticks").unwrap_or(0.0))
                .show_value(p.get_bool("show_value").unwrap_or(false));

            Ok(Box::new(slider))
        },
    );
    registry.register_with_events(
        "extra.recent_files_menu",
        recent_files_menu::RECENT_FILES_EVENTS,
        |p| {
            let max = p
                .get_int("max")
                .map_or(recent_files_menu::DEFAULT_MAX, |max| {
                    max.clamp(1, i64::from(u16::MAX)) as usize
                });
            let recent = RecentFiles::new(max);

            Ok(Box::new(match p.get_text("application") {
                Some(name) => recent.application(name),
                None => recent,
            }))
        },
    );
    registry.register_with_events("extra.help_view", help_view::HELP_VIEW_EVENTS, |p| {
        let mut view = HelpView::new().open_links(p.get_bool("open_links").unwrap_or(true));

        if let Some(markdown) = p.get_text("markdown") {
            view.add_page("index", markdown);
        }

        Ok(Box::new(view))
    });
    registry.register_with_events(
        "extra.rich_text_editor",
        rich_text_editor::RICH_TEXT_EDITOR_EVENTS,
        |p| {
            let markdown = p.get_text("markdown").unwrap_or_default();

            Ok(Box::new(
                RichTextEditor::markdown(markdown)
                    .read_only(p.get_bool("read_only").unwrap_or(false)),
            ))
        },
    );
    registry.register_with_events(
        "extra.rich_text_view",
        rich_text_view::RICH_TEXT_VIEW_EVENTS,
        |p| {
            let markdown = p.get_text("markdown").unwrap_or_default();

            Ok(Box::new(
                RichTextView::markdown(markdown)
                    .open_links(p.get_bool("open_links").unwrap_or(true)),
            ))
        },
    );
    registry.register_with_events(
        "extra.tool_palette",
        tool_palette::TOOL_PALETTE_EVENTS,
        |p| {
            let columns = p
                .get_int("columns")
                .map_or(tool_palette::DEFAULT_COLUMNS, |c| {
                    c.clamp(1, i64::from(u16::MAX)) as u32
                });
            let layout = match p.get_text("layout") {
                Some(name) => ToolLayout::from_name(name, columns)
                    .ok_or_else(|| Error::property("layout", "must be grid or list"))?,
                None => ToolLayout::Grid { columns },
            };
            let mode = match p.get_text("mode") {
                Some(name) => ToolMode::from_name(name)
                    .ok_or_else(|| Error::property("mode", "must be select, click, or drag"))?,
                None => ToolMode::Select,
            };
            let cell_size = p
                .get_int("cell_size")
                .map_or(tool_palette::DEFAULT_CELL_SIZE, |c| {
                    c.clamp(0, i64::from(u16::MAX)) as u32
                });

            Ok(Box::new(
                ToolPalette::new()
                    .layout(layout)
                    .mode(mode)
                    .cell_size(cell_size),
            ))
        },
    );
    registry.register_with_events("extra.tree_view", tree_view::TREE_VIEW_EVENTS, |p| {
        let items = VecTree::outline(p.get_text("items").unwrap_or_default());
        let mut view = TreeView::new(items);

        for title in column_titles(p.get_text("columns").unwrap_or_default()) {
            view = view.column(TableColumn::new(title, DEFAULT_COLUMN_WIDTH));
        }

        for name in tree_view::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                view.set_property(name, value)?;
            }
        }

        Ok(Box::new(view))
    });
    registry.register_with_events(
        "extra.settings_dialog",
        settings_dialog::SETTINGS_DIALOG_EVENTS,
        settings_dialog_from,
    );
    registry.register("extra.about_dialog", about_dialog_from);
    registry.register_with_events("extra.waveform", waveform::WAVEFORM_EVENTS, |p| {
        let mut waveform: Box<dyn Widget> = Box::new(Waveform::new());

        for name in waveform::PROPERTY_NAMES {
            if let Some(value) = p.get(name) {
                waveform.set_property(name, value)?;
            }
        }

        Ok(waveform)
    });
    registry.register_with_events("extra.wizard", wizard::WIZARD_EVENTS, wizard_from);
}

/// Builds the settings dialog a form describes: an empty page for each category.
fn settings_dialog_from(p: &Properties) -> Result<Box<dyn Widget>, Error> {
    let layout = match p.get_text("layout") {
        None | Some("sidebar") => SettingsLayout::Sidebar,
        Some("tabs") => SettingsLayout::Tabs,
        Some(_) => return Err(Error::property("layout", "must be sidebar or tabs")),
    };
    let pages = p
        .get_text("pages")
        .unwrap_or_default()
        .lines()
        .map(SettingsPage::new)
        .collect();
    let dialog = SettingsDialog::new(pages)
        .title(p.get_text("title").unwrap_or("Settings"))
        .layout(layout)
        .search(p.get_bool("search").unwrap_or(true));

    Ok(Box::new(dialog))
}

/// Builds the About dialog a form describes.
fn about_dialog_from(p: &Properties) -> Result<Box<dyn Widget>, Error> {
    let text = |key| p.get_text(key).unwrap_or_default();
    let mut dialog = AboutDialog::new(p.get_text("name").unwrap_or("Application"))
        .version(text("version"))
        .copyright(text("copyright"))
        .website(text("website"))
        .credits(text("credits"))
        .license(text("license"));

    if let Some(icon) = p.get_text("icon").filter(|icon| !icon.is_empty()) {
        dialog = dialog.icon(icon);
    }

    Ok(Box::new(dialog))
}

/// Builds the wizard a form describes: an empty `Panel` for each page.
fn wizard_from(p: &Properties) -> Result<Box<dyn Widget>, Error> {
    let pages = p
        .get_text("pages")
        .unwrap_or_default()
        .lines()
        .map(|line| {
            let (step, title) = line.split_once('\t').unwrap_or((line, line));
            let mut page = Panel::new();

            page.set_color(Color::RGB(236, 236, 236));
            WizardPage::new(step, title, Box::new(page))
        })
        .collect();
    let wizard = Wizard::new(pages)
        .title(p.get_text("title").unwrap_or_default())
        .step_list(p.get_bool("step_list").unwrap_or(true));

    Ok(Box::new(wizard))
}

/// Builds the task dialog a form describes.
fn task_dialog_from(p: &Properties) -> Result<Box<dyn Widget>, Error> {
    let text = |name| p.get_text(name).unwrap_or_default();
    let mut dialog = TaskDialog::new(text("instruction"))
        .title(text("title"))
        .message(text("message"))
        .details(text("details"));

    dialog = match p.get_text("icon") {
        None => dialog,
        Some("info") => dialog.icon(AlertKind::Info),
        Some("warning") => dialog.icon(AlertKind::Warning),
        Some("error") => dialog.icon(AlertKind::Error),
        Some("question") => dialog.icon(AlertKind::Question),
        Some(_) => {
            return Err(Error::property(
                "icon",
                "must be info, warning, error, or question",
            ));
        }
    };

    if let Some(label) = p.get_text("check") {
        dialog = dialog.check(label);
    }

    for line in text("commands").lines() {
        let (title, description) = line.split_once('\t').unwrap_or((line, ""));

        dialog = dialog.command(title, description);
    }

    for label in text("buttons").lines() {
        dialog = dialog.button(label);
    }

    Ok(Box::new(dialog))
}

/// Builds the input dialog a form describes.
fn input_dialog_from(p: &Properties) -> Result<Box<dyn Widget>, Error> {
    let title = p.get_text("title").unwrap_or_default();
    let label = p.get_text("label").unwrap_or_default();

    match p.get_text("kind").unwrap_or("text") {
        "text" => {
            let value = p.get_text("value").unwrap_or_default();

            Ok(Box::new(InputDialog::text(label, value).title(title)))
        }
        "number" => {
            let min = p.get_float("min").unwrap_or(0.0);
            let max = p.get_float("max").unwrap_or(100.0);
            let value = p.get_float("number").unwrap_or(min);

            Ok(Box::new(
                InputDialog::number(label, value, min, max).title(title),
            ))
        }
        "choice" => {
            let items = p.get_text("items").unwrap_or_default();
            let editable = p.get_bool("editable").unwrap_or(false);

            Ok(Box::new(
                InputDialog::choice(label, items.lines(), editable).title(title),
            ))
        }
        _ => Err(Error::property("kind", "must be text, number, or choice")),
    }
}

/// Reads the color and the slider model a form gives a color well or picker.
fn color_and_model(p: &Properties) -> Result<(Color, ColorModel), Error> {
    let model = match p.get_text("model") {
        Some(name) => ColorModel::from_name(name)
            .ok_or_else(|| Error::property("model", "must be rgb or hsv"))?,
        None => ColorModel::default(),
    };

    Ok((p.get_color("value").unwrap_or(Color::BLACK), model))
}

/// Makes a data grid from the columns, rows, and options a form gives.
fn data_grid_from(p: &Properties) -> Result<Box<dyn Widget>, Error> {
    let rows = p
        .get_text("rows")
        .unwrap_or_default()
        .lines()
        .map(|line| line.split('\t').map(str::to_string).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let mut grid = DataGrid::new(VecTable::new(rows))
        .new_row(p.get_bool("new_row").unwrap_or(false))
        .deletable(p.get_bool("deletable").unwrap_or(false));

    for column in column_titles(p.get_text("columns").unwrap_or_default()) {
        let (title, editor) = match column.split_once(':') {
            Some((title, editor)) => (title.trim(), editor.trim()),
            None => (column.as_str(), "text"),
        };
        let editor = match editor {
            "text" => CellEditor::Text,
            "number" => CellEditor::Number,
            "check" => CellEditor::CheckBox,
            "date" => CellEditor::Date,
            _ => {
                return Err(Error::property(
                    "columns",
                    format!("has no editor `{editor}`: use text, number, check, or date"),
                ));
            }
        };

        grid = grid.column(GridColumn::new(title, DEFAULT_COLUMN_WIDTH).editor(editor));
    }

    Ok(Box::new(grid))
}

/// Sets a new font button's or chooser's font from the properties a form gives.
fn with_font(mut widget: Box<dyn Widget>, p: &Properties) -> Result<Box<dyn Widget>, Error> {
    for name in font_chooser::PROPERTY_NAMES {
        if let Some(value) = p.get(name) {
            widget.set_property(name, value)?;
        }
    }

    Ok(widget)
}

/// Sets a new time or date-time field's properties from the ones a form gives.
fn configured(mut widget: Box<dyn Widget>, p: &Properties) -> Result<Box<dyn Widget>, Error> {
    for name in time_field::TIME_PROPERTY_NAMES {
        let value = match name {
            "seconds" => p.get_bool(name).map(PropertyValue::Bool),
            "step" => p.get_int(name).map(PropertyValue::Int),
            _ => p
                .get_text(name)
                .map(|text| PropertyValue::Text(text.to_string())),
        };

        if let Some(value) = value {
            widget.set_property(name, &value)?;
        }
    }

    Ok(widget)
}
