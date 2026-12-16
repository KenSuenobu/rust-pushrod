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

//! The Design Mode page: a small form that a check box switches between run mode and design
//! mode, where its widgets are selected, moved, resized, and dropped into a box without reacting.
//! A moved widget snaps to its neighbors, with dotted guides, and otherwise to an 8-pixel grid;
//! holding Alt turns snapping off.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::design::{DesignEdit, DesignMode};
use pushrod::event::{EngineEvent, Event};
use pushrod::form::LayoutSpec;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The index of the Design mode check box among the page's children.
pub const DESIGN: usize = 1;

/// The index of the button that gives the box a column layout, or takes it away.
pub const ARRANGE: usize = 2;

/// The index of the form among the page's children.
pub const FORM: usize = 3;

/// The index of the selection readout among the page's children.
pub const READOUT: usize = 4;

/// The index of the box among the form's children.
pub const BOX: usize = 3;

/// The grid a moved widget snaps to, in pixels.
pub const GRID: u32 = 8;

/// The layout the Arrange button gives the box: a column with spacing 4 and margin 6.
const COLUMN: (u8, [i32; 2]) = (1, [4, 6]);

/// Design Mode: select, move, and resize a form's widgets without triggering them.
pub struct DesignModePage;

/// Describes the selection for the readout.
///
/// # Arguments
///
/// * `selection` - The selected widgets.
///
/// # Returns
///
/// The readout text, such as `Selected: widget 41` or `Selected: nothing`.
pub fn readout(selection: &[WidgetId]) -> String {
    match selection {
        [] => "Selected: nothing".to_string(),
        [one] => format!("Selected: widget {one}"),
        many => format!("Selected: {} widgets", many.len()),
    }
}

impl Page for DesignModePage {
    fn name(&self) -> &'static str {
        "Design Mode"
    }

    fn group(&self) -> Group {
        Group::Forms
    }

    fn description(&self) -> &'static str {
        "Select, move, and resize a form's widgets without triggering them, with undo."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 290));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Tick Design mode, then click, drag, and resize the widgets of the form",
        );

        ui.widgets().add_child(
            root,
            Box::new(CheckBox::new("Design mode").at(10, 36).size(140, 20)),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                Button::new("Arrange box as column")
                    .at(160, 34)
                    .size(190, 24),
            ),
        );

        let mut form = Panel::new().at(10, 70).size(500, 170);

        form.set_color(Color::RGBA(235, 235, 235, 255));

        let form = ui.widgets().add_child(root, Box::new(form));

        ui.widgets()
            .add_child(form, Box::new(Text::new("Name:").at(20, 20).size(60, 20)));
        ui.widgets()
            .add_child(form, Box::new(Button::new("OK").at(20, 56).size(90, 24)));
        ui.widgets().add_child(
            form,
            Box::new(
                CheckBox::new("Send me product updates")
                    .at(20, 96)
                    .size(220, 20),
            ),
        );

        let mut boxed = Panel::new().at(280, 16).size(200, 138);

        boxed.set_color(Color::WHITE);

        let boxed = ui.widgets().add_child(form, Box::new(boxed));

        for (y, text) in [(10, "First"), (44, "Second")] {
            ui.widgets()
                .add_child(boxed, Box::new(Button::new(text).at(10, y).size(90, 24)));
        }

        label(ui, root, 10, 252, 500, &readout(&[]));

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let (Some(&form), Some(&readout_id)) = (children.get(FORM), children.get(READOUT)) else {
            return;
        };

        match event {
            Event::Toggled { id, checked } if children.get(DESIGN) == Some(id) => {
                let mode = checked.then(|| DesignMode::new(form).with_grid(GRID));

                // The form was built by this page, so it exists.
                let _ = ui.set_design_mode(mode);
            }
            Event::Clicked { id, .. } if children.get(ARRANGE) == Some(id) => {
                let Some(&boxed) = ui.widgets().children_of(form).get(BOX) else {
                    return;
                };
                let arranged = ui.widgets().get(boxed).is_some_and(|w| w.has_layout());
                let layout = if arranged {
                    LayoutSpec::default()
                } else {
                    LayoutSpec::new(COLUMN.0, COLUMN.1.to_vec())
                };

                // The same undoable edit a designer makes when a layout is chosen.
                if let Ok(edit) = DesignEdit::layout(ui.widgets(), boxed, layout)
                    && ui.widgets().apply_design_edit(&edit).is_ok()
                {
                    ui.record_command(edit);
                }
            }
            Event::Engine(EngineEvent::DesignSelectionChanged { selection }) => {
                let text = readout(selection);

                if let Some(line) = ui.get_mut::<Text>(readout_id) {
                    line.set_text(text);
                }
            }
            _ => {}
        }
    }

    fn leave(&self, ui: &mut ShowcaseUi<'_>, _root: WidgetId) {
        // The other pages run.
        let _ = ui.set_design_mode(None);
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("design_mode.rs")
    }
}
