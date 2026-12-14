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

//! The Pointer shapes page: Pushrod's own pointer set, shapes per region, drag feedback, busy
//! states, hiding the pointer while typing, and the system pointer style.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::dnd::{DragPayload, DragSource, DropTarget};
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Rect, size};
use pushrod::paint::{self, Painter, TextJustify};
use pushrod::pointer::{Busy, POINTER_SIZE, PointerShape, PointerStyle, artwork};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The index of the split view among the page's children.
const SPLIT: usize = 3;

/// The index of the "Use system pointers" check box among the page's children.
const SYSTEM: usize = 11;

/// The index of the "Hide the pointer while typing" check box among the page's children.
const HIDE: usize = 12;

/// The index of the "Progress over the whole window" check box among the page's children.
const PROGRESS: usize = 13;

/// The index of the "Wait over the split view" check box among the page's children.
const WAIT: usize = 14;

/// The index of the line that shows the last `PointerShapeChanged`.
const READOUT: usize = 15;

/// The number of shapes in each row of the pointer set.
const COLUMNS: usize = 5;

/// The width and height of one cell of the pointer set.
const CELL: (u32, u32) = (104, 58);

/// The light gray behind the pointer artwork, so its white outline shows.
const SWATCH: Color = Color::RGB(236, 236, 236);

/// A file dragged in the drag demonstration.
#[derive(Debug)]
struct SampleFile;

/// Draws one shape of Pushrod's pointer set at 1x inside a bordered box.
#[derive(Debug)]
struct PointerArt {
    core: WidgetCore,
    shape: PointerShape,
}

impl PointerArt {
    /// Creates the box for a shape.
    ///
    /// # Arguments
    ///
    /// * `shape` - The shape drawn.
    /// * `x` - The left edge, relative to the parent.
    /// * `y` - The top edge, relative to the parent.
    ///
    /// # Returns
    ///
    /// The box, two pixels larger than the artwork on each side.
    fn new(shape: PointerShape, x: i32, y: i32) -> Self {
        let side = POINTER_SIZE + 4;

        Self {
            core: WidgetCore::new(pushrod::geometry::point(x, y), size(side, side)),
            shape,
        }
    }
}

impl Widget for PointerArt {
    /// Returns the box's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the box's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Fills the box light gray, draws its border, and draws the shape's 1x artwork pixel by
    /// pixel.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the box.
    fn paint(&self, p: &mut dyn Painter) {
        let art = artwork(self.shape, 1.0);

        paint::fill(p, SWATCH);
        paint::border(p, self.get_size(), Color::RGB(160, 160, 160), 1);

        for y in 0..art.height {
            for x in 0..art.width {
                if let Some([r, g, b, 255]) = art.pixel(x, y) {
                    p.fill_rect(
                        Rect::new(x as i32 + 2, y as i32 + 2, 1, 1),
                        Color::RGB(r, g, b),
                    );
                }
            }
        }
    }
}

/// Pointer shapes: Pushrod's own pointer set, and how widgets pick shapes.
pub struct PointerShapesPage;

impl Page for PointerShapesPage {
    fn name(&self) -> &'static str {
        "Pointer Shapes"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Pushrod draws its own pointer set; widgets pick a shape per region, drags show copy or no-drop, and busy states show wait or progress."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 676));

        label(
            ui,
            root,
            10,
            10,
            500,
            "The same artwork on every system (hover a shape)",
        );

        let rows = PointerShape::ALL.len().div_ceil(COLUMNS) as u32;
        let grid = ui.widgets().add_child(
            root,
            Box::new(
                Panel::new()
                    .at(10, 34)
                    .size(CELL.0 * COLUMNS as u32, CELL.1 * rows),
            ),
        );

        for (i, shape) in PointerShape::ALL.into_iter().enumerate() {
            let (column, row) = ((i % COLUMNS) as i32, (i / COLUMNS) as i32);
            let mut cell = Panel::new()
                .at(column * CELL.0 as i32, row * CELL.1 as i32)
                .size(CELL.0 - 6, CELL.1 - 4);

            cell.set_cursor(Some(shape));

            let cell = ui.widgets().add_child(grid, Box::new(cell));
            let left = (CELL.0 as i32 - 6 - (POINTER_SIZE as i32 + 4)) / 2;

            ui.widgets()
                .add_child(cell, Box::new(PointerArt::new(shape, left, 0)));
            ui.widgets().add_child(
                cell,
                Box::new(
                    Text::new(caption(shape))
                        .at(0, 34)
                        .size(CELL.0 - 6, 18)
                        .justify(TextJustify::Center),
                ),
            );
        }

        label(
            ui,
            root,
            10,
            336,
            250,
            "Column-resize over the divider only",
        );

        let split = SplitView::new(SplitDirection::Horizontal)
            .at(10, 360)
            .size(250, 100)
            .pane(Pane::new(110).min(50))
            .pane(Pane::new(130).min(50));
        let split = ui.widgets().add_child(root, Box::new(split));
        let panes = ui
            .widgets()
            .get_as::<SplitView>(split)
            .map(SplitView::panes)
            .unwrap_or_default();

        for (pane, title) in panes.into_iter().zip(["Files", "Preview"]) {
            ui.widgets()
                .add_child(pane, Box::new(Text::new(title).at(8, 6).size(100, 20)));
        }

        label(ui, root, 270, 336, 250, "Shape per region of one widget");
        ui.widgets().add_child(
            root,
            Box::new(
                TextField::search()
                    .with_text("Jane Doe")
                    .at(270, 360)
                    .size(240, 30),
            ),
        );
        label(ui, root, 270, 396, 250, "Arrow over the clear button");

        label(
            ui,
            root,
            10,
            472,
            500,
            "Drag a.prsc: copy over Trash, no-drop over Read-only",
        );

        let source = ui.widgets().add_child(
            root,
            Box::new(
                Frame::new()
                    .at(10, 496)
                    .size(90, 26)
                    .border_color(Color::BLACK)
                    .border_width(1),
            ),
        );

        ui.widgets()
            .add_child(source, Box::new(Text::new("a.prsc").at(6, 4).size(80, 18)));

        let trash = ui.widgets().add_child(
            root,
            Box::new(
                Frame::new()
                    .at(110, 496)
                    .size(150, 80)
                    .border_color(Color::BLACK)
                    .border_width(1),
            ),
        );
        let mut read_only = Frame::new()
            .at(270, 496)
            .size(150, 80)
            .border_color(Color::RGB(160, 160, 160))
            .border_width(1);

        read_only.set_color(SWATCH);

        let read_only = ui.widgets().add_child(root, Box::new(read_only));

        ui.widgets()
            .add_child(trash, Box::new(Text::new("Trash").at(8, 6).size(120, 20)));
        ui.widgets().add_child(
            read_only,
            Box::new(Text::new("Read-only").at(8, 6).size(120, 20)),
        );
        ui.widgets()
            .set_drag_source(source, DragSource::new(|| DragPayload::new(SampleFile)));
        ui.widgets()
            .set_drop_target(trash, DropTarget::new().accepts::<SampleFile>());
        ui.widgets()
            .set_drop_target(read_only, DropTarget::new().accepts::<String>());

        for (x, y, text, checked) in [
            (10, 588, "Use system pointers", false),
            (10, 614, "Hide the pointer while typing", true),
            (260, 588, "Progress over the whole window", false),
            (260, 614, "Wait over the split view", false),
        ] {
            ui.widgets().add_child(
                root,
                Box::new(CheckBox::new(text).at(x, y).size(250, 22).checked(checked)),
            );
        }

        label(
            ui,
            root,
            10,
            648,
            500,
            "Move the pointer over the page to see PointerShapeChanged",
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let child = |index: usize| children.get(index).copied();

        match event {
            Event::Engine(EngineEvent::PointerShapeChanged { shape }) => {
                if let Some(readout) = child(READOUT)
                    && let Some(line) = ui.get_mut::<Text>(readout)
                {
                    line.set_text(format!("PointerShapeChanged({shape})"));
                }
            }
            Event::Toggled { id, checked } => {
                let id = Some(*id);

                if id == child(SYSTEM) {
                    ui.set_pointer_style(if *checked {
                        PointerStyle::System
                    } else {
                        PointerStyle::Pushrod
                    });
                } else if id == child(HIDE) {
                    ui.widgets().set_hide_pointer_while_typing(*checked);
                } else if id == child(PROGRESS) {
                    ui.set_busy(if *checked { Busy::Progress } else { Busy::Idle });
                } else if id == child(WAIT)
                    && let Some(split) = child(SPLIT)
                {
                    ui.set_busy_subtree(split, if *checked { Busy::Wait } else { Busy::Idle });
                }
            }
            _ => {}
        }
    }

    fn leave(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId) {
        if let Some(&split) = ui.widgets().children_of(root).get(SPLIT) {
            ui.set_busy_subtree(split, Busy::Idle);
        }

        ui.set_busy(Busy::Idle);
        ui.set_pointer_style(PointerStyle::Pushrod);
        ui.widgets().set_hide_pointer_while_typing(true);
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("pointer_shapes.rs")
    }
}

/// Returns the caption shown under a shape, as in the mockup.
///
/// # Arguments
///
/// * `shape` - The shape.
///
/// # Returns
///
/// The caption, such as `"Resize E-W"`.
fn caption(shape: PointerShape) -> &'static str {
    match shape {
        PointerShape::Text => "Text",
        PointerShape::Link => "Link",
        PointerShape::Wait => "Wait",
        PointerShape::Progress => "Progress",
        PointerShape::Crosshair => "Crosshair",
        PointerShape::Move => "Move",
        PointerShape::ResizeEW => "Resize E-W",
        PointerShape::ResizeNS => "Resize N-S",
        PointerShape::ResizeNWSE => "Resize NW-SE",
        PointerShape::ResizeNESW => "Resize NE-SW",
        PointerShape::ColumnResize => "Column",
        PointerShape::RowResize => "Row",
        PointerShape::NotAllowed => "Not allowed",
        PointerShape::NoDrop => "No drop",
        PointerShape::Copy => "Copy",
        PointerShape::Grab => "Grab",
        PointerShape::Grabbing => "Grabbing",
        PointerShape::ZoomIn => "Zoom in",
        PointerShape::ZoomOut => "Zoom out",
        PointerShape::Help => "Help",
        PointerShape::Cell => "Cell",
        _ => "Arrow",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_has_a_caption() {
        let captions: Vec<&str> = PointerShape::ALL.into_iter().map(caption).collect();

        for (i, a) in captions.iter().enumerate() {
            assert!(!captions[i + 1..].contains(a), "{a} twice");
        }
    }
}
