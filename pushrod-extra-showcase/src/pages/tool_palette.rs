// Tool Palette Page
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

//! The Tool Palette page, as in the roadmap mockup: a two-column tool box in Select mode, a
//! "Shapes" grid in Click mode with a filter field and a check box that widens it so it reflows,
//! and Chassis's widget palette (a list in Drag mode) beside a form to drop items on.  A line
//! at the bottom reports the last event.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::dnd::DropTarget;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::tool_palette::{
    DEFAULT_CELL_SIZE, ToolActivated, ToolDrag, ToolDragStarted, ToolItem, ToolLayout, ToolMode,
    ToolPalette, ToolSelectionChanged,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("tool_palette.rs")));

/// The folder holding the tool icons (black, on a transparent background).
macro_rules! icon {
    ($name:literal) => {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/tool-palette/",
            $name,
            ".png"
        )
    };
}

/// The drawing tools of the mockup, in order: name and icon.
fn drawing_tools() -> Vec<ToolItem> {
    vec![
        ToolItem::new("Arrow", icon!("arrow")),
        ToolItem::new("Pencil", icon!("pencil")),
        ToolItem::new("Line", icon!("line")),
        ToolItem::new("Rectangle", icon!("rectangle")),
        ToolItem::new("Ellipse", icon!("ellipse")),
        ToolItem::new("Filled Rectangle", icon!("filled-rectangle")),
        ToolItem::text("Text", "A"),
        ToolItem::text("Label", "Ab"),
    ]
}

/// The width of the "Shapes" grid with two columns.
const NARROW: u32 = 2 * DEFAULT_CELL_SIZE + 1;

/// The width of the "Shapes" grid with four columns.
const WIDE: u32 = 4 * DEFAULT_CELL_SIZE + 1;

/// The Tool Palette page.
#[derive(Debug)]
pub struct ToolPalettePage;

impl Page for ToolPalettePage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Tool Palette"`.
    fn name(&self) -> &'static str {
        "Tool Palette"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.tool_palette"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.tool_palette"]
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
        "A grid of small picture buttons, one selected at a time, with names as tooltips."
    }

    /// Builds the page: the tool box, the "Shapes" grid with its filter and width check box,
    /// the widget palette and its form, and a line reporting the last event.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 300));

        label(ui, root, 10, 10, 80, "Select");
        label(ui, root, 100, 10, 160, "Click, with a filter");
        label(ui, root, 290, 10, 260, "Drag a widget onto the form");

        // 1. Select mode: one tool at a time, the arrow to start with.
        let mut tools = ToolPalette::new().mode(ToolMode::Select).at(10, 34);

        for item in drawing_tools() {
            tools.add_item(item);
        }

        tools.set_selected(Some(0));
        ui.widgets().add_child(root, Box::new(tools));

        // 2. Click mode, under a group header; the filter narrows it, the check box widens it.
        let filter = TextField::new().at(100, 34).size(WIDE, 24);

        ui.widgets().add_child(root, Box::new(filter));

        let mut shapes = ToolPalette::new()
            .mode(ToolMode::Click)
            .group("Shapes")
            .at(100, 64)
            .size(NARROW, 200);

        for item in drawing_tools() {
            shapes.add_item(item);
        }

        ui.widgets().add_child(root, Box::new(shapes));

        let wide = CheckBox::new("Wider").at(100, 270).size(WIDE, 20);

        ui.widgets().add_child(root, Box::new(wide));

        // 3. Drag mode: Chassis's widget palette, and a form that accepts its items.
        let widgets = ToolPalette::new()
            .layout(ToolLayout::List)
            .mode(ToolMode::Drag)
            .group("Basic")
            .item(ToolItem::text("Label", "Ab"))
            .item(ToolItem::new("Button", icon!("button")))
            .item(ToolItem::new("Check Box", icon!("check-box")))
            .item(ToolItem::new("Text Field", icon!("text-field")))
            .at(290, 34);

        ui.widgets().add_child(root, Box::new(widgets));

        let mut form = Panel::new().at(440, 34).size(110, 160);

        form.set_color(Color::WHITE);
        let form = ui.widgets().add_child(root, Box::new(form));
        let mut caption = Text::new("Form").at(6, 4).size(100, 18);

        caption.set_color(Color::WHITE);
        caption.set_font_color(Color::GRAY);
        ui.widgets().add_child(form, Box::new(caption));
        ui.widgets()
            .set_drop_target(form, DropTarget::new().accepts::<ToolDrag>());

        let mut status = Text::new("Nothing chosen yet.").at(290, 270).size(260, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Filters and widens the "Shapes" grid, and reports each selection, activation, drag, and
    /// drop on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let palettes: Vec<WidgetId> = children
            .iter()
            .copied()
            .filter(|&id| ui.get::<ToolPalette>(id).is_some())
            .collect();
        // The "Shapes" grid is the second palette.
        let Some(&shapes) = palettes.get(1) else {
            return;
        };
        let name = |ui: &mut ShowcaseUi<'_>, palette: WidgetId, index: usize| {
            ui.get::<ToolPalette>(palette)
                .and_then(|p| p.get_item(index))
                .map(|item| item.name.clone())
                .unwrap_or_default()
        };

        let message = match event {
            // Only this page's own filter field and check box drive the "Shapes" grid.
            Event::TextChanged { id } if children.contains(id) => {
                let text = ui
                    .get::<TextField>(*id)
                    .map(TextField::text)
                    .unwrap_or_default();

                if let Some(palette) = ui.get_mut::<ToolPalette>(shapes) {
                    palette.set_filter(&text);
                }

                return;
            }
            Event::Toggled { id, checked }
                if children.contains(id) && ui.get::<CheckBox>(*id).is_some() =>
            {
                if let Some(palette) = ui.get_mut::<ToolPalette>(shapes) {
                    palette.set_size(size(if *checked { WIDE } else { NARROW }, 200));
                }

                return;
            }
            Event::Dropped { payload, .. } => match payload.get::<ToolDrag>() {
                Some(drag) => format!("Dropped a {} on the form.", drag.name),
                None => return,
            },
            Event::Custom(custom) => {
                if let Some(changed) = custom.payload::<ToolSelectionChanged>() {
                    format!("Selected {}.", name(ui, changed.id, changed.index))
                } else if let Some(activated) = custom.payload::<ToolActivated>() {
                    format!("Clicked {}.", name(ui, activated.id, activated.index))
                } else if let Some(started) = custom.payload::<ToolDragStarted>() {
                    format!("Dragging {}.", name(ui, started.id, started.index))
                } else {
                    return;
                }
            }
            _ => return,
        };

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
