// Color Picker Page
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

//! The Color Picker page: the roadmap mockup's well, a second one to drag colors to and from, a
//! disabled one, a picker placed on the page with hue, saturation, and value sliders, and a line
//! that reports what they do.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::color_picker::{ColorChanged, ColorModel, ColorPicker, ColorWell};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("color_picker.rs")));

/// The Color Picker page.
#[derive(Debug)]
pub struct ColorPickerPage;

impl Page for ColorPickerPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Color Picker"`.
    fn name(&self) -> &'static str {
        "Color Picker"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.color_picker", "extra.color_well"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.color_picker", "extra.color_well"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "A swatch button that opens a color picker, and the picker on its own."
    }

    /// Builds the page: the mockup's well, one to drag to, a disabled one, a picker, and a
    /// status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 500));
        let (red, green) = (Color::RGB(170, 40, 40), Color::RGB(70, 120, 70));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click a well to choose its color, or drag a color from one well to another.",
        );

        // As in the mockup: green, with red used before.
        label(ui, root, 20, 51, 34, "Fill:");
        let fill = ui
            .widgets()
            .add_child(root, Box::new(ColorWell::new(green).at(54, 46)));
        let picker = ui.get::<ColorWell>(fill).and_then(ColorWell::picker);

        if let Some(picker) = picker.and_then(|id| ui.get_mut::<ColorPicker>(id)) {
            picker.set_recent([red]);
        }

        label(ui, root, 140, 51, 40, "Line:");
        ui.widgets()
            .add_child(root, Box::new(ColorWell::new(Color::BLACK).at(180, 46)));

        label(ui, root, 266, 51, 34, "Off:");
        let mut off = ColorWell::new(red).at(300, 46);

        off.set_enabled(false);
        ui.widgets().add_child(root, Box::new(off));

        label(
            ui,
            root,
            20,
            110,
            520,
            "The picker on its own, with hue, saturation, and value:",
        );
        let picker = ColorPicker::new(Color::RGB(60, 140, 160))
            .model(ColorModel::Hsv)
            .recent([red, green])
            .at(20, 132);

        ui.widgets().add_child(root, Box::new(picker));

        let mut status = Text::new("Nothing changed yet.").at(10, 466).size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the color just chosen, edited, or dropped.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(&ColorChanged { id, color }) = event.payload::<ColorChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            let Color { r, g, b, .. } = color;

            status.set_text(format!("Color set to #{r:02X}{g:02X}{b:02X}"));
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}
