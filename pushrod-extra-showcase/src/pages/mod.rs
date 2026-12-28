// Pushrod Extra Showcase Pages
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

//! The extra showcase's pages, one per extra widget, and the helpers they share.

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
pub mod gauge;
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

use pushrod::geometry::Size;
use pushrod::widget::WidgetId;
use pushrod_showcase::property_panel::PageRoot;
use pushrod_showcase::registry::Registry;
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// Adds every page to the registry, in list order.
///
/// # Arguments
///
/// * `registry` - The page registry.
pub fn register_all(registry: &mut Registry) {
    registry.register(canvas_view::CanvasViewPage);
    registry.register(command_palette::CommandPalettePage);
    registry.register(drag_value::DragValuePage);
    registry.register(drawer::DrawerPage);
    registry.register(popover::PopoverPage);
    registry.register(property_grid::PropertyGridPage);
    registry.register(tool_palette::ToolPalettePage);
    registry.register(breadcrumb_bar::BreadcrumbBarPage);
    registry.register(log_view::LogViewPage);
    registry.register(menu_button::MenuButtonPage);
    registry.register(rich_text_view::RichTextViewPage);
    registry.register(segmented_control::SegmentedControlPage);
    registry.register(stepper::StepperPage);
    registry.register(dial::DialPage);
    registry.register(gauge::GaugePage);
    registry.register(level_indicator::LevelIndicatorPage);
    registry.register(sparkline::SparklinePage);
    registry.register(pagination::PaginationPage);
    registry.register(rating::RatingPage);
    registry.register(range_slider::RangeSliderPage);
    registry.register(ruler::RulerPage);
    registry.register(shortcut_field::ShortcutFieldPage);
    registry.register(new_password::NewPasswordPage);
    registry.register(character_picker::CharacterPickerPage);
    registry.register(calendar::CalendarPage);
    registry.register(date_picker::DatePickerPage);
    registry.register(time_field::TimeFieldPage);
    registry.register(color_picker::ColorPickerPage);
    registry.register(font_chooser::FontChooserPage::default());
    registry.register(path_field::PathFieldPage);
    registry.register(image_well::ImageWellPage);
    registry.register(image_viewer::ImageViewerPage);
    registry.register(token_field::TokenFieldPage);
    registry.register(tree_view::TreeViewPage);
    registry.register(check_list::CheckListPage);
    registry.register(column_browser::ColumnBrowserPage);
    registry.register(icon_grid::IconGridPage);
    registry.register(data_grid::DataGridPage);
    registry.register(filter_field::FilterFieldPage);
    registry.register(dual_list::DualListPage);
    registry.register(rule_editor::RuleEditorPage);
    registry.register(editable_list::EditableListPage);
    registry.register(accordion::AccordionPage);
    registry.register(sidebar::SidebarPage);
    registry.register(document_tabs::DocumentTabsPage);
    registry.register(input_dialog::InputDialogPage);
    registry.register(progress_dialog::ProgressDialogPage);
    registry.register(task_dialog::TaskDialogPage);
    registry.register(wizard::WizardPage);
    registry.register(settings_dialog::SettingsDialogPage::default());
    registry.register(about_dialog::AboutDialogPage);
    registry.register(find_bar::FindBarPage);
    registry.register(shortcuts_editor::ShortcutsEditorPage::default());
    registry.register(charts::ChartsPage);
    registry.register(dock_layout::DockLayoutPage::default());
    registry.register(toasts::ToastsPage);
    registry.register(recent_files_menu::RecentFilesMenuPage);
    registry.register(terminal_view::TerminalViewPage);
    registry.register(hex_view::HexViewPage);
    registry.register(activity_list::ActivityListPage);
    registry.register(diff_view::DiffViewPage);
    registry.register(record_navigator::RecordNavigatorPage);
    registry.register(help_view::HelpViewPage);
    registry.register(rich_text_editor::RichTextEditorPage);
    registry.register(scheduler::SchedulerPage);
    registry.register(timeline::TimelinePage);
    registry.register(node_graph::NodeGraphPage);
    registry.register(waveform::WaveformPage);
    registry.register(onscreen_keyboard::OnscreenKeyboardPage);
}

/// Adds a page's root: a transparent panel that lets the property panel pick the widget under
/// the pointer.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `page_size` - The page's width and height.
///
/// # Returns
///
/// The root's ID.
pub fn page_root(ui: &mut ShowcaseUi<'_>, page_size: Size) -> WidgetId {
    ui.widgets().add(Box::new(PageRoot::new(page_size)))
}

/// Adds a one-line label.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `parent` - The widget to add it to.
/// * `x` - Left edge, relative to the parent.
/// * `y` - Top edge, relative to the parent.
/// * `width` - Width in pixels.
/// * `text` - The label.
///
/// # Returns
///
/// The label's ID.
pub fn label(
    ui: &mut ShowcaseUi<'_>,
    parent: WidgetId,
    x: i32,
    y: i32,
    width: u32,
    text: &str,
) -> WidgetId {
    ui.widgets()
        .add_child(parent, Box::new(Text::new(text).at(x, y).size(width, 18)))
}
