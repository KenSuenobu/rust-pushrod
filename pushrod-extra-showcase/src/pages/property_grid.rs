// Property Grid Page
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

//! The Property Grid page: on the left, the mockup's properties of a "SaveButton" held in a
//! `PropertyList`, with a custom percentage editor; on the right, a real button's properties read
//! through property introspection, so editing them changes the button below.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::registry::PropertyValue;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::{
    CustomEditor, GridProperty, PropertyChanged, PropertyEditor, PropertyGrid, PropertyList,
    WidgetProperties, format_value,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("property_grid.rs")));

/// A fraction shown and typed as a percentage: `0.5` is `50%`.
#[derive(Debug)]
pub struct Percent;

impl CustomEditor for Percent {
    /// Formats a fraction as a whole percentage.
    ///
    /// # Arguments
    ///
    /// * `value` - The value: a fraction.
    ///
    /// # Returns
    ///
    /// The percentage, such as `50%`.
    fn format(&self, value: &PropertyValue) -> String {
        match value {
            PropertyValue::Float(f) => format!("{}%", (f * 100.0).round()),
            other => format_value(other),
        }
    }

    /// Reads a percentage from 0 to 100, with or without the `%`.
    ///
    /// # Arguments
    ///
    /// * `text` - What was typed.
    /// * `_current` - Not used.
    ///
    /// # Returns
    ///
    /// The fraction, or `None` for text that is not a percentage.
    fn parse(&self, text: &str, _current: &PropertyValue) -> Option<PropertyValue> {
        let percent = text
            .trim()
            .trim_end_matches('%')
            .trim()
            .parse::<f64>()
            .ok()?;

        (0.0..=100.0)
            .contains(&percent)
            .then_some(PropertyValue::Float(percent / 100.0))
    }
}

/// The Property Grid page.
#[derive(Debug)]
pub struct PropertyGridPage;

impl Page for PropertyGridPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Property Grid"`.
    fn name(&self) -> &'static str {
        "Property Grid"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.property_grid"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.property_grid"]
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
        "A name and value inspector with categories, typed editors, and a draggable divider."
    }

    /// Builds the page: the mockup's grid on the left, a grid inspecting the "Save" button on
    /// the right, and a line reporting the last change.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 330));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click a value to edit it; drag Width sideways; click a link mark to bind a row.",
        );

        let mockup = PropertyList::new([
            GridProperty::new("Identity", "Name", PropertyValue::Text("SaveButton".into())),
            GridProperty::new("Appearance", "Text", PropertyValue::Text("Save".into()))
                .default_value(PropertyValue::Text("Button".into())),
            GridProperty::new(
                "Appearance",
                "Background",
                PropertyValue::Color(Color::RGBA(50, 80, 160, 255)),
            ),
            GridProperty::new("Appearance", "Align", PropertyValue::Text("Center".into()))
                .editor(PropertyEditor::choice(["Left", "Center", "Right"])),
            GridProperty::new("Appearance", "Opacity", PropertyValue::Float(1.0))
                .editor(PropertyEditor::Custom("percent".into()))
                .default_value(PropertyValue::Float(1.0)),
            GridProperty::new("Appearance", "Width", PropertyValue::Int(100))
                .editor(PropertyEditor::Drag { min: 0, max: 400 })
                .default_value(PropertyValue::Int(100)),
            GridProperty::new("Behavior", "Default", PropertyValue::Bool(true))
                .default_value(PropertyValue::Bool(false)),
            GridProperty::new("Behavior", "Disabled", PropertyValue::Bool(false)),
            GridProperty::new("Behavior", "Tab order", PropertyValue::Int(1))
                .editor(PropertyEditor::Integer { min: 0, max: 99 }),
        ]);
        let mut left = PropertyGrid::new(mockup)
            .with_editor("percent", Percent)
            .at(10, 34)
            .size(266, 242);

        // Bind buttons on two rows; Text is drawn as already bound.
        left.set_bindable(["Text", "Disabled"]);
        left.set_linked(["Text"]);

        ui.widgets().add_child(root, Box::new(left));

        let save = Button::new("Save").at(290, 290).size(100, 26);
        let save = ui.widgets().add_child(root, Box::new(save));
        let inspector = WidgetProperties::new(save).defaults_from(&Button::new("Save"));
        let right = PropertyGrid::new(inspector).at(290, 34).size(266, 242);

        ui.widgets().add_child(root, Box::new(right));

        let mut status = Text::new("No property changed yet.")
            .at(10, 294)
            .size(270, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports each committed change on the status line, as an application recording undo
    /// steps would see it.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Custom(custom) = event else {
            return;
        };
        let Some(change) = custom.payload::<PropertyChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&change.id) {
            return;
        }

        let message = format!(
            "{}: {} \u{2192} {}",
            change.name,
            format_value(&change.old),
            format_value(&change.new)
        );
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message);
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
