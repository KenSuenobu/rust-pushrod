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

//! # Align and anchors
//!
//! Delphi resizes controls in two ways.  `Align` makes one fill an edge of what it is in, or
//! what the others leave; `Anchors` keep a control's distance to some edges.
//!
//! When everything in a container is aligned, [`arrange`] gives the container layouts that do the
//! same.  The edges come first, as in Delphi, so what is beside the middle is a row of its own:
//!
//! ```text
//! +-------------------+
//! | alTop             |   column: alTop,
//! +------+------------+           row: alLeft, alClient
//! |alLeft| alClient   |           alBottom
//! +------+------------+
//! | alBottom          |
//! +-------------------+
//! ```
//!
//! A layout never makes a widget smaller than the size it is stored with.  So the sizes that a
//! layout works out are stored as one pixel, and the widgets can shrink as in the original.
//!
//! Everywhere else, aligned and anchored controls get Pushrod's [`Anchors`], which move each edge
//! by as much as Delphi does: a layout would move the controls that are not aligned too.  They
//! measure how much a container grew from the size it is stored with, so what holds anchored
//! controls keeps its size, and has no layout around it.

use pushrod::layout::Anchors;

use super::super::model::{ImportedLayout, ImportedSlot, ImportedWidget};
use super::type_of;
use crate::designer::structure::is_container_type;

/// The edge of its container a control fills.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Align {
    /// None: it is where its position says.
    #[default]
    None,
    /// The top edge.
    Top,
    /// The bottom edge.
    Bottom,
    /// The left edge.
    Left,
    /// The right edge.
    Right,
    /// What the others leave.
    Client,
}

impl Align {
    /// Returns the anchors that resize a control as this does.
    ///
    /// # Returns
    ///
    /// The anchors; none for [`Align::None`].
    fn anchors(self) -> Anchors {
        let all = Anchors::LEFT | Anchors::TOP | Anchors::RIGHT | Anchors::BOTTOM;

        match self {
            Align::None => Anchors::empty(),
            Align::Top => all - Anchors::BOTTOM,
            Align::Bottom => all - Anchors::TOP,
            Align::Left => all - Anchors::RIGHT,
            Align::Right => all - Anchors::LEFT,
            Align::Client => all,
        }
    }
}

/// How what is in a container follows its size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mode {
    /// Not at all.
    #[default]
    Still,
    /// Each has anchors.
    Anchored,
    /// Layouts arrange them.
    LaidOut,
}

/// A widget, and how it follows the size of what it is in.
#[derive(Debug, Clone, Default)]
pub(super) struct Item {
    /// The widget, without what is in it.
    pub(super) widget: ImportedWidget,
    /// The edge it fills.
    pub(super) align: Align,
    /// The edges it keeps its distance to, when it fills none.
    pub(super) anchors: Anchors,
    /// Whether it cannot be seen.
    pub(super) hidden: bool,
    /// Whether a layout must leave it alone, since its size is the size of its text.
    pub(super) measured: bool,
    /// What is in it.
    pub(super) items: Vec<Item>,
    /// How that follows its size, which [`arrange`] settles.
    pub(super) mode: Mode,
}

impl Item {
    /// Returns the edges of the widget.
    ///
    /// # Returns
    ///
    /// The left, top, right, and bottom edges, in pixels.
    fn edges(&self) -> [i64; 4] {
        let w = &self.widget;

        [w.x, w.y, w.x + w.width, w.y + w.height]
    }

    /// Returns whether what is in the widget stays in it.
    ///
    /// # Returns
    ///
    /// `false` when its type holds nothing in Pushrod, so what was in it goes beside it.
    fn holds(&self) -> bool {
        type_of(&self.widget.class).is_none_or(is_container_type)
    }
}

/// Gives the widgets of a form their layouts and anchors.
///
/// # Arguments
///
/// * `name` - The form's name, which the names of added panels start with.
/// * `items` - The widgets, back to front.
/// * `size` - The form's width and height, in pixels.
///
/// # Returns
///
/// The widgets, and the form's layout.
pub(super) fn arrange(
    name: &str,
    mut items: Vec<Item>,
    size: (i64, i64),
) -> (Vec<ImportedWidget>, Option<ImportedLayout>) {
    let mode = settle(&mut items, size);

    finish(name, items, size, mode, (false, false))
}

/// Settles how the widgets in a container follow its size, from the inside out.
///
/// # Arguments
///
/// * `items` - The widgets.
/// * `size` - The container's width and height, in pixels.
///
/// # Returns
///
/// How they do.
fn settle(items: &mut [Item], size: (i64, i64)) -> Mode {
    for item in items.iter_mut() {
        let mode = settle(&mut item.items, (item.widget.width, item.widget.height));

        // Nothing resizes what does not stay in it.
        item.mode = if item.holds() { mode } else { Mode::Still };
    }

    let moves =
        |i: &Item| i.align != Align::None || i.anchors.intersects(Anchors::RIGHT | Anchors::BOTTOM);

    if can_lay_out(items, size) {
        Mode::LaidOut
    } else if items.iter().any(moves) {
        Mode::Anchored
    } else {
        Mode::Still
    }
}

/// Returns whether layouts put widgets where they are.
///
/// # Arguments
///
/// * `items` - The widgets of a container.
/// * `size` - The container's width and height, in pixels.
///
/// # Returns
///
/// `true` if all of them are aligned, without gaps a layout cannot have.
fn can_lay_out(items: &[Item], size: (i64, i64)) -> bool {
    let is_page = |i: &Item| i.align == Align::Client;
    let fits = |i: &Item| {
        i.align != Align::None
            && !i.measured
            && i.mode != Mode::Anchored
            // A layout would arrange what goes beside it too.
            && (i.items.is_empty() || i.holds())
            && i.widget.width > 0
            && i.widget.height > 0
            // The pages of a page control are in the same place, and one of them is seen.
            && (is_page(i) || !i.hidden)
    };
    let seen = items.iter().filter(|i| is_page(i) && !i.hidden).count();

    if items.is_empty() || !items.iter().all(fits) || seen != 1 && items.iter().any(is_page) {
        return false;
    }

    let all: Vec<&Item> = items.iter().collect();

    Bands::of(&all, size).is_some()
}

/// The widgets of a container in the order a layout has them, as indexes, with their margins.
struct Bands {
    /// Those at the top.
    top: Vec<(usize, [u32; 4])>,
    /// Those at the left.
    left: Vec<(usize, [u32; 4])>,
    /// Those that take what the others leave.
    client: Vec<(usize, [u32; 4])>,
    /// Those at the right.
    right: Vec<(usize, [u32; 4])>,
    /// Those at the bottom.
    bottom: Vec<(usize, [u32; 4])>,
    /// The left, top, right, and bottom edges of what they leave.
    rest: [i64; 4],
}

impl Bands {
    /// Sorts aligned widgets, and works out the space around each.
    ///
    /// # Arguments
    ///
    /// * `items` - The widgets.
    /// * `size` - The container's width and height, in pixels.
    ///
    /// # Returns
    ///
    /// The bands; `None` when some are over each other or reach outside, or there is no room for
    /// what has to push the last ones to their edge.
    fn of(items: &[&Item], size: (i64, i64)) -> Option<Self> {
        let sorted = |align: Align, edge: usize, back: bool| {
            let mut at: Vec<usize> = (0..items.len())
                .filter(|i| items[*i].align == align)
                .collect();

            at.sort_by_key(|i| items[*i].edges()[edge]);

            if back {
                at.reverse();
            }

            at
        };
        // Each widget is put against the edge that is left, which moves in.
        let mut rest = [0, 0, size.0, size.1];
        let mut band = |align: Align, edge: usize, back: bool| {
            let mut out = Vec::new();

            for at in sorted(align, edge, back) {
                let of = items[at].edges();
                let mut margins = [0; 4];

                for side in 0..4 {
                    let gap = if side < 2 {
                        of[side] - rest[side]
                    } else {
                        rest[side] - of[side]
                    };

                    margins[side] = u32::try_from(gap).ok()?;
                }

                match align {
                    Align::Top => (margins[3], rest[1]) = (0, of[3]),
                    Align::Bottom => (margins[1], rest[3]) = (0, of[1]),
                    Align::Left => (margins[2], rest[0]) = (0, of[2]),
                    Align::Right => (margins[0], rest[2]) = (0, of[0]),
                    Align::Client | Align::None => {}
                }

                out.push((at, margins));
            }

            if back {
                out.reverse();
            }

            Some(out)
        };
        let top = band(Align::Top, 1, false)?;
        let bottom = band(Align::Bottom, 3, true)?;
        let left = band(Align::Left, 0, false)?;
        let right = band(Align::Right, 2, true)?;
        let client = band(Align::Client, 0, false)?;
        let has_room = rest[2] > rest[0] && rest[3] > rest[1];

        (has_room || !client.is_empty()).then_some(Self {
            top,
            left,
            client,
            right,
            bottom,
            rest,
        })
    }
}

/// Makes a panel that is only there for a layout.
///
/// # Arguments
///
/// * `class` - What the report calls it.
/// * `name` - Its name.
/// * `edges` - Its left, top, right, and bottom edges, in pixels.
///
/// # Returns
///
/// The panel, which takes the space the others leave.
fn panel(class: &str, name: String, edges: [i64; 4]) -> ImportedWidget {
    let [left, top, right, bottom] = edges;

    ImportedWidget {
        class: class.to_string(),
        name,
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
        slot: Some(ImportedSlot {
            stretch: true,
            margins: [0; 4],
        }),
        ..ImportedWidget::default()
    }
}

/// Makes the widgets of a container, from the outside in.
///
/// # Arguments
///
/// * `name` - The container's name.
/// * `items` - The widgets.
/// * `size` - The container's width and height, in pixels.
/// * `mode` - How they follow its size.
/// * `keeps` - Whether a layout around the container needs its width, and its height, to be the
///   size of what is in it.
///
/// # Returns
///
/// The widgets, and the container's layout.
fn finish(
    name: &str,
    items: Vec<Item>,
    size: (i64, i64),
    mode: Mode,
    keeps: (bool, bool),
) -> (Vec<ImportedWidget>, Option<ImportedLayout>) {
    let refs: Vec<&Item> = items.iter().collect();
    let bands = match mode {
        Mode::LaidOut => Bands::of(&refs, size),
        Mode::Still | Mode::Anchored => None,
    };
    let Some(bands) = bands else {
        let widgets = items
            .into_iter()
            .map(|item| {
                let anchors = match (mode, item.align) {
                    (Mode::Anchored, Align::None) => item.anchors,
                    (Mode::Anchored, align) => align.anchors(),
                    _ => Anchors::empty(),
                };
                let mut widget = fill(item, (false, false));

                widget.anchors = anchors;
                widget
            })
            .collect();

        return (widgets, None);
    };
    let mut items: Vec<Option<Item>> = items.into_iter().map(Some).collect();
    let mut place = |band: Vec<(usize, [u32; 4])>, stretch: bool, keeps: (bool, bool)| {
        band.into_iter()
            .filter_map(|(at, margins)| {
                let mut widget = fill(items[at].take()?, keeps);

                // The layout works out the others.
                if !keeps.0 {
                    widget.width = 1;
                }

                if !keeps.1 {
                    widget.height = 1;
                }

                widget.slot = Some(ImportedSlot { stretch, margins });
                Some(widget)
            })
            .collect::<Vec<_>>()
    };
    let beside = !bands.left.is_empty() || !bands.right.is_empty();
    let mut middle = place(bands.client, true, keeps);

    if middle.is_empty() {
        let mut space = panel("Space", format!("{name}_Space"), bands.rest);

        if !keeps.0 {
            space.width = 1;
        }

        if !keeps.1 {
            space.height = 1;
        }

        middle.push(space);
    }

    if beside {
        let mut row = place(bands.left, false, (true, keeps.1));

        row.append(&mut middle);
        row.extend(place(bands.right, false, (true, keeps.1)));

        if bands.top.is_empty() && bands.bottom.is_empty() {
            return (row, Some(ImportedLayout::Row));
        }

        let [_, top, _, bottom] = bands.rest;
        let mut whole = panel("Row", format!("{name}_Middle"), [0, top, size.0, bottom]);

        // The margins at its top are inside it.
        whole.layout = Some(ImportedLayout::Row);
        whole.children = row;
        middle.push(whole);
    }

    let mut column = place(bands.top, false, (keeps.0, true));

    column.append(&mut middle);
    column.extend(place(bands.bottom, false, (keeps.0, true)));
    (column, Some(ImportedLayout::Column))
}

/// Puts what is in a widget into it.
///
/// # Arguments
///
/// * `item` - The widget.
/// * `keeps` - Whether a layout around it needs its width, and its height, to be the size of what
///   is in it.
///
/// # Returns
///
/// The widget.
fn fill(item: Item, keeps: (bool, bool)) -> ImportedWidget {
    let mut widget = item.widget;
    let size = (widget.width, widget.height);

    (widget.children, widget.layout) = finish(&widget.name, item.items, size, item.mode, keeps);
    widget
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A widget at some edges.
    fn item(name: &str, align: Align, [x, y, width, height]: [i64; 4]) -> Item {
        Item {
            widget: ImportedWidget {
                name: name.to_string(),
                x,
                y,
                width,
                height,
                ..ImportedWidget::default()
            },
            align,
            ..Item::default()
        }
    }

    /// The names of widgets.
    fn names(widgets: &[ImportedWidget]) -> Vec<&str> {
        widgets.iter().map(|w| w.name.as_str()).collect()
    }

    #[test]
    fn aligned_widgets_are_a_column_with_a_row_in_it() {
        let (column, layout) = arrange(
            "Form1",
            vec![
                item("Rest", Align::Client, [52, 30, 140, 50]),
                item("Second", Align::Top, [0, 20, 200, 10]),
                item("First", Align::Top, [0, 0, 200, 20]),
                item("Side", Align::Left, [2, 30, 50, 50]),
                item("Status", Align::Bottom, [0, 80, 200, 20]),
            ],
            (200, 100),
        );
        let row = &column[2];

        assert_eq!(layout, Some(ImportedLayout::Column));
        assert_eq!(
            names(&column),
            ["First", "Second", "Form1_Middle", "Status"]
        );
        assert_eq!((column[0].width, column[0].height), (1, 20));
        assert_eq!(row.layout, Some(ImportedLayout::Row));
        assert_eq!(names(&row.children), ["Side", "Rest"]);
        assert_eq!((row.children[0].width, row.children[0].height), (50, 1));
        assert_eq!(row.children[0].slot.unwrap().margins, [2, 0, 0, 0]);
        assert_eq!(row.children[1].slot.unwrap().margins, [0, 0, 8, 0]);
        assert!(row.children[1].slot.unwrap().stretch);
    }

    #[test]
    fn one_that_is_not_aligned_gives_all_anchors() {
        let (widgets, layout) = arrange(
            "Form1",
            vec![
                item("Bar", Align::Top, [0, 0, 200, 20]),
                item("Loose", Align::None, [5, 30, 20, 20]),
            ],
            (200, 100),
        );

        assert_eq!(layout, None);
        assert_eq!(
            widgets[0].anchors,
            Anchors::LEFT | Anchors::TOP | Anchors::RIGHT
        );
        assert_eq!(widgets[0].width, 200);
        assert!(widgets[1].anchors.is_empty());
    }

    #[test]
    fn what_holds_anchored_widgets_keeps_its_size() {
        let mut client = item("Main", Align::Client, [0, 0, 200, 100]);
        let mut button = item("Go", Align::None, [150, 70, 40, 20]);

        button.anchors = Anchors::RIGHT | Anchors::BOTTOM;
        client.items.push(button);

        let (widgets, layout) = arrange("Form1", vec![client], (200, 100));

        assert_eq!(layout, None);
        assert_eq!(widgets[0].width, 200);
        assert_eq!(
            widgets[0].children[0].anchors,
            Anchors::RIGHT | Anchors::BOTTOM
        );
    }

    #[test]
    fn what_is_at_the_far_edge_is_pushed_there() {
        let (widgets, _) = arrange(
            "Form1",
            vec![item("Status", Align::Bottom, [0, 80, 200, 20])],
            (200, 100),
        );

        assert_eq!(names(&widgets), ["Form1_Space", "Status"]);

        // With no room between them, no layout does the same.
        let (widgets, layout) = arrange(
            "Form1",
            vec![
                item("Bar", Align::Top, [0, 0, 200, 80]),
                item("Status", Align::Bottom, [0, 80, 200, 20]),
            ],
            (200, 100),
        );

        assert_eq!((names(&widgets), layout), (vec!["Bar", "Status"], None));
    }
}
