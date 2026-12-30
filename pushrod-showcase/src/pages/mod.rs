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

//! The showcase's pages: one file per widget or feature.

use crate::property_panel::PageRoot;
use crate::registry::Registry;
use crate::shell::ShowcaseUi;
use pushrod::geometry::Size;
use pushrod::widget::WidgetId;
use pushrod_widgets::text::Text;

mod appearance;
mod badges;
mod boxed_label;
mod button;
mod check_box;
mod choice_button;
mod combo_box;
mod context_menu;
mod design_mode;
mod dialogs;
mod egui_widget;
mod expander;
mod file_chooser;
mod flow;
mod focus;
mod form_layout;
mod form_validation;
mod frame;
mod gestures;
mod gl_canvas;
mod glyph_button;
mod gpu_canvas;
mod grid;
mod group_box;
mod icon_widget;
mod image_button;
mod image_list;
mod image_widget;
mod layers;
mod link_label;
mod list_view;
mod localization;
mod menu;
mod mesh;
mod message_bar;
mod panel;
mod pointer_shapes;
mod progress_bar;
mod radio_button;
mod resource_form;
mod resources_by_id;
mod right_to_left;
mod row_and_column;
mod scroll_bar;
mod sdl_canvas;
mod separator;
mod skins;
mod slider;
mod spin_box;
mod spinner;
mod split_view;
mod status_bar;
mod switch;
mod system_preferences;
mod tab_view;
mod table_view;
mod text;
mod text_area;
mod text_field;
mod themes;
mod toolbar;
mod tooltip;
mod tray;

/// Registers every page.  Adding a page is one line here.
///
/// # Arguments
///
/// * `registry` - The registry to add the pages to.
pub fn register_all(registry: &mut Registry) {
    registry.register(text::TextPage);
    registry.register(appearance::AppearancePage);
    registry.register(focus::FocusPage);
    registry.register(layers::LayersPage);
    registry.register(sdl_canvas::SdlCanvasPage);
    registry.register(gpu_canvas::GpuCanvasPage);
    registry.register(gl_canvas::GlCanvasPage);
    registry.register(pointer_shapes::PointerShapesPage);
    registry.register(mesh::MeshPage);
    registry.register(egui_widget::EguiPage);
    registry.register(dialogs::DialogsPage);
    registry.register(localization::LocalizationPage);
    registry.register(gestures::GesturesPage);
    registry.register(system_preferences::SystemPreferencesPage::default());
    registry.register(tray::TrayPage::default());
    registry.register(button::ButtonPage);
    registry.register(check_box::CheckBoxPage);
    registry.register(choice_button::ChoiceButtonPage);
    registry.register(combo_box::ComboBoxPage);
    registry.register(context_menu::ContextMenuPage);
    registry.register(radio_button::RadioButtonPage);
    registry.register(progress_bar::ProgressBarPage);
    registry.register(spinner::SpinnerPage);
    registry.register(separator::SeparatorPage);
    registry.register(group_box::GroupBoxPage);
    registry.register(boxed_label::BoxedLabelPage);
    registry.register(frame::FramePage);
    registry.register(glyph_button::GlyphButtonPage);
    registry.register(slider::SliderPage);
    registry.register(switch::SwitchPage);
    registry.register(message_bar::MessageBarPage);
    registry.register(spin_box::SpinBoxPage);
    registry.register(table_view::TableViewPage);
    registry.register(list_view::ListViewPage);
    registry.register(tab_view::TabViewPage);
    registry.register(scroll_bar::ScrollBarPage);
    registry.register(expander::ExpanderPage);
    registry.register(menu::MenuPage);
    registry.register(image_button::ImageButtonPage);
    registry.register(link_label::LinkLabelPage);
    registry.register(image_widget::ImageWidgetPage);
    registry.register(panel::PanelPage);
    registry.register(row_and_column::RowAndColumnPage);
    registry.register(form_layout::FormLayoutPage);
    registry.register(flow::FlowPage);
    registry.register(grid::GridPage);
    registry.register(right_to_left::RightToLeftPage);
    registry.register(resource_form::ResourceFormPage);
    registry.register(form_validation::FormValidationPage);
    registry.register(resources_by_id::ResourcesByIdPage);
    registry.register(image_list::ImageListPage);
    registry.register(design_mode::DesignModePage);
    registry.register(text_field::TextFieldPage);
    registry.register(text_area::TextAreaPage);
    registry.register(status_bar::StatusBarPage);
    registry.register(icon_widget::IconWidgetPage);
    registry.register(file_chooser::FileChooserPage);
    registry.register(split_view::SplitViewPage);
    registry.register(toolbar::ToolbarPage);
    registry.register(tooltip::TooltipPage);
    registry.register(badges::BadgesPage);
    registry.register(themes::ThemesPage);
    registry.register(skins::SkinsPage);
}

/// Adds the root panel of a page.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `page_size` - The page's width and height in pixels.
///
/// # Returns
///
/// The panel's ID.
pub(crate) fn page_root(ui: &mut ShowcaseUi<'_>, page_size: Size) -> WidgetId {
    ui.widgets().add(Box::new(PageRoot::new(page_size)))
}

/// Names a widget so its layout state (split positions, column widths, the selected tab, an
/// expander's state) is remembered between launches; see `pushrod::state`.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `id` - The widget.
/// * `name` - Its name, unique in the Showcase, such as `split_view.mail`.
pub(crate) fn remember(ui: &mut ShowcaseUi<'_>, id: WidgetId, name: &str) {
    if let Some(widget) = ui.widgets().get_mut(id) {
        widget.set_name(Some(name));
    }
}

/// Adds a plain text label.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `parent` - The widget to add the label to.
/// * `x`, `y` - The label's upper left-hand corner, relative to the parent.
/// * `width` - The label's width in pixels.
/// * `text` - The label's text.
///
/// # Returns
///
/// The label's ID.
pub(crate) fn label(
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

/// What a 3D canvas draws where it can't render, for the pages that show one on a backend that
/// has no such canvas, or in the tour: a white box with a one-pixel black border and the
/// canvas's name in the middle, as the canvases' own placeholders draw it.
#[derive(Debug)]
pub(crate) struct CanvasPlaceholder {
    core: pushrod::widget::WidgetCore,
    label: &'static str,
}

impl CanvasPlaceholder {
    /// Creates the placeholder.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `label` - The text in the middle, such as "GPU canvas".
    ///
    /// # Returns
    ///
    /// The new `CanvasPlaceholder`.
    pub(crate) fn new(origin: pushrod::geometry::Point, size: Size, label: &'static str) -> Self {
        Self {
            core: pushrod::widget::WidgetCore::new(origin, size),
            label,
        }
    }
}

impl pushrod::widget::Widget for CanvasPlaceholder {
    fn core(&self) -> &pushrod::widget::WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut pushrod::widget::WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn pushrod::paint::Painter) {
        use pushrod::color::Color;
        use pushrod::geometry::Rect;
        use pushrod::paint::{self, TextJustify, TextStyle, Truncate};

        let size = self.get_size();
        let style = TextStyle::new(Default::default(), Color::BLACK, TextJustify::Center);
        let inside = Rect::new(4, 0, size.w.saturating_sub(8), size.h);

        p.fill(Color::WHITE);
        paint::text(p, inside, &style, Color::BLACK, self.label, Truncate::End);
        paint::border(p, size, Color::BLACK, 1);
    }
}
