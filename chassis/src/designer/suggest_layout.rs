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

//! # Suggest a Layout
//!
//! **Form ▸ Suggest a Layout** puts the widgets of the selected container, or of the form, in
//! rows and columns where they already line up, as one undo step.  It suits a form whose
//! positions are fixed, such as an [imported](crate::import) one.
//!
//! The widgets are cut apart where a straight line passes between them: first into rows, then
//! each row into columns, and so on until each part is one widget.  A part with several widgets
//! becomes a panel with a Row or Column layout.  The usual gap between them becomes the layout's
//! spacing, a larger gap or an indent becomes a spacer, and a label beside something keeps its width in
//! a panel of its own, so the widgets stay close to where
//! they were.
//!
//! ```mermaid
//! flowchart TD
//!     widgets[The container's widgets] --> rows{A line between rows?}
//!     rows -->|yes| column[Column layout, each row cut again]
//!     rows -->|no| columns{A line between columns?}
//!     columns -->|yes| row[Row layout, each column cut again]
//!     columns -->|no| overlap[They overlap: nothing changes]
//! ```

use std::collections::HashSet;

use pushrod::engine::Ui;
use pushrod::form::{FormFile, LayoutSpec, NO_OBJECT, ObjectRecord, SymbolKind};

use super::inheritance::{any_inherited, inherited_from};
use super::layouts::{
    LABEL_TYPE, LAYOUT_PANEL, LayoutKind, SPACER_TYPE, can_have_layout, child_settings, kind_of,
    set_child_layout, set_spec,
};
use super::selection::object_of;
use crate::app::{self, ChassisState};
use crate::resource_commands;

/// The deepest panels are put inside each other.
const MAX_DEPTH: usize = 12;

/// How far a widget may be from the middle of its row and still count as centered, in pixels.
const SLACK: i32 = 4;

/// The code of an alignment to the start.
const START: i32 = 0;

/// The code of a centered alignment.
const CENTER: i32 = 1;

/// The area a widget or a group covers, by axis: `0` across and `1` down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    /// The left and top edges.
    start: [i32; 2],
    /// The edges past the right and the bottom.
    end: [i32; 2],
}

/// What is laid out.
enum Node {
    /// A widget: its object.
    Widget(u32, Area),
    /// Widgets or groups along an axis.
    Group {
        /// The axis they follow: `0` for a row and `1` for a column.
        axis: usize,
        /// What is in it, in order.
        items: Vec<Node>,
        /// The area it covers.
        area: Area,
    },
}

impl Node {
    /// Returns the area the node covers.
    ///
    /// # Returns
    ///
    /// The area.
    fn area(&self) -> Area {
        match self {
            Node::Widget(_, area) | Node::Group { area, .. } => *area,
        }
    }
}

/// Returns the area around several.
///
/// # Arguments
///
/// * `areas` - The areas; at least one.
///
/// # Returns
///
/// The smallest area that covers them.
fn around(areas: impl Iterator<Item = Area>) -> Area {
    areas.fold(
        Area {
            start: [i32::MAX; 2],
            end: [i32::MIN; 2],
        },
        |all, one| Area {
            start: [0, 1].map(|a| all.start[a].min(one.start[a])),
            end: [0, 1].map(|a| all.end[a].max(one.end[a])),
        },
    )
}

/// Cuts widgets into groups along an axis, where no widget crosses the cut.
///
/// # Arguments
///
/// * `widgets` - The widgets; they are sorted along the axis.
/// * `axis` - The axis.
///
/// # Returns
///
/// The groups, in order.
fn cut(widgets: &mut [(u32, Area)], axis: usize) -> Vec<Vec<(u32, Area)>> {
    let mut groups: Vec<Vec<(u32, Area)>> = Vec::new();
    let mut end = i32::MIN;

    widgets.sort_by_key(|(_, area)| area.start[axis]);

    for &mut (number, area) in widgets {
        match groups.last_mut() {
            Some(group) if area.start[axis] < end => group.push((number, area)),
            _ => groups.push(vec![(number, area)]),
        }

        end = end.max(area.end[axis]);
    }

    groups
}

/// Groups widgets into rows and columns.
///
/// # Arguments
///
/// * `widgets` - The widgets; at least one.
/// * `depth` - How many groups they are in.
///
/// # Returns
///
/// The group, or the one widget.
///
/// # Errors
///
/// Two widgets that keep the others from being cut apart, or `None` when the groups would be
/// too deep.
fn group(mut widgets: Vec<(u32, Area)>, depth: usize) -> Result<Node, Option<(u32, u32)>> {
    if let [(number, area)] = widgets[..] {
        return Ok(Node::Widget(number, area));
    }

    if depth >= MAX_DEPTH {
        return Err(None);
    }

    for axis in [1, 0] {
        let groups = cut(&mut widgets, axis);

        if groups.len() > 1 {
            let items = groups
                .into_iter()
                .map(|widgets| group(widgets, depth + 1))
                .collect::<Result<Vec<Node>, _>>()?;
            let area = around(items.iter().map(Node::area));

            return Ok(Node::Group { axis, items, area });
        }
    }

    Err(Some((widgets[0].0, widgets[1].0)))
}

/// Writes the groups into a resource file.
struct Writer<'a> {
    /// The resource file.
    file: &'a mut FormFile,
    /// The names of the file's symbols.
    names: HashSet<String>,
    /// The next number to try for a panel's name.
    next: usize,
}

impl Writer<'_> {
    /// Makes an object's children a list.
    ///
    /// # Arguments
    ///
    /// * `parent` - The object.
    /// * `children` - The children, in order.
    fn attach(&mut self, parent: u32, children: &[u32]) {
        let mut next = NO_OBJECT;

        for &child in children.iter().rev() {
            let record = &mut self.file.objects[child as usize];

            record.parent = parent;
            record.next_sibling = next;
            next = child;
        }

        self.file.objects[parent as usize].first_child = next;
    }

    /// Adds a spacer.
    ///
    /// # Arguments
    ///
    /// * `axis` - The axis it takes room along.
    /// * `length` - How much, in pixels.
    ///
    /// # Returns
    ///
    /// Its object.
    fn spacer(&mut self, axis: usize, length: i32) -> u32 {
        let mut record = ObjectRecord::new(SPACER_TYPE);
        let length = length.unsigned_abs();

        (record.width, record.height) = if axis == 0 { (length, 1) } else { (1, length) };
        set_child_layout(&mut record, child_settings(0, 0, [0; 4]));
        self.file.add_object(None, record)
    }

    /// Adds a panel with a layout around objects.
    ///
    /// # Arguments
    ///
    /// * `spec` - The layout; kind `0` for none.
    /// * `(width, height)` - The panel's size.
    /// * `children` - The objects.
    ///
    /// # Returns
    ///
    /// The panel's object.
    fn panel(&mut self, spec: LayoutSpec, (width, height): (i32, i32), children: &[u32]) -> u32 {
        let base = match LayoutKind::from_code(spec.kind) {
            None | Some(LayoutKind::None) => "Cell",
            Some(kind) => kind.name(),
        };
        let mut record = ObjectRecord::new(LAYOUT_PANEL);

        record.width = width.unsigned_abs();
        record.height = height.unsigned_abs();
        set_spec(&mut record, Some(spec));
        set_child_layout(&mut record, child_settings(0, 0, [0; 4]));

        let number = self.file.add_object(None, record);
        let name = loop {
            let name = format!("{base}{}", self.next);

            self.next += 1;

            if self.names.insert(name.to_ascii_uppercase()) {
                break name;
            }
        };

        self.file.add_symbol(SymbolKind::Id, number, &name);
        self.attach(number, children);
        number
    }

    /// Puts a widget in a panel of its size, with no layout.
    ///
    /// # Arguments
    ///
    /// * `number` - The widget's object.
    ///
    /// # Returns
    ///
    /// The panel's object.
    fn cell(&mut self, number: u32) -> u32 {
        let record = &mut self.file.objects[number as usize];
        let extent = [record.width, record.height].map(|v| i32::try_from(v).unwrap_or(i32::MAX));

        (record.x, record.y) = (0, 0);
        self.panel(
            LayoutKind::None.default_spec(),
            (extent[0], extent[1]),
            &[number],
        )
    }

    /// Writes the items of a group, with spacers for the larger gaps and the indents.
    ///
    /// # Arguments
    ///
    /// * `axis` - The axis they follow.
    /// * `items` - The items.
    /// * `origin` - Where the inside of their container begins.
    /// * `centered` - Whether items near the middle may be centered.
    ///
    /// # Returns
    ///
    /// The objects in order, and the layout, with no margin.
    fn items(
        &mut self,
        axis: usize,
        items: &[Node],
        origin: [i32; 2],
        centered: bool,
    ) -> (Vec<u32>, LayoutSpec) {
        let across = 1 - axis;
        let areas: Vec<Area> = items.iter().map(Node::area).collect();
        let all = around(areas.iter().copied());
        let gaps: Vec<i32> = areas
            .windows(2)
            .map(|pair| pair[1].start[axis] - pair[0].end[axis])
            .collect();
        let mut sorted = gaps.clone();

        sorted.sort_unstable();

        // The usual gap; of an even number, the smaller of the middle two.
        let spacing = sorted
            .get(sorted.len().saturating_sub(1) / 2)
            .copied()
            .unwrap_or(0);
        let middle = all.start[across] + all.end[across];
        let centered = centered
            && areas
                .iter()
                .all(|a| (a.start[across] + a.end[across] - middle).abs() <= 2 * SLACK);
        let mut out = Vec::new();
        let lead = areas[0].start[axis] - origin[axis] - spacing;

        if lead > 0 {
            out.push(self.spacer(axis, lead));
        }

        for (index, item) in items.iter().enumerate() {
            // A spacer has the layout's spacing on both sides.
            if index > 0 && gaps[index - 1] > 2 * spacing {
                out.push(self.spacer(axis, gaps[index - 1] - 2 * spacing));
            }

            let area = areas[index];
            let mut number = self.node(item);

            // A label is only as wide as its text in a layout, so what follows it would move: a
            // panel of its own keeps its width.
            if axis == 0
                && index + 1 < items.len()
                && self.file.objects[number as usize].type_name == LABEL_TYPE
            {
                number = self.cell(number);
            }

            let indent = area.start[across] - origin[across];

            if centered || indent <= 0 {
                out.push(number);
                continue;
            }

            // An indent is a spacer beside the item, in a panel of their own.
            let spacer = self.spacer(across, indent);
            let mut extent = [0, 1].map(|a| area.end[a] - area.start[a]);

            extent[across] += indent;
            out.push(self.panel(
                spec(across, 0, START),
                (extent[0], extent[1]),
                &[spacer, number],
            ));
        }

        let align = if centered { CENTER } else { START };

        (out, spec(axis, spacing, align))
    }

    /// Writes a widget or a group.
    ///
    /// # Arguments
    ///
    /// * `node` - The widget or group.
    ///
    /// # Returns
    ///
    /// Its object.
    fn node(&mut self, node: &Node) -> u32 {
        match node {
            Node::Widget(number, _) => {
                let record = &mut self.file.objects[*number as usize];

                set_child_layout(record, child_settings(0, 0, [0; 4]));
                *number
            }
            Node::Group { axis, items, area } => {
                let (children, spec) = self.items(*axis, items, area.start, true);
                let extent = [0, 1].map(|a| area.end[a] - area.start[a]);

                self.panel(spec, (extent[0], extent[1]), &children)
            }
        }
    }
}

/// Returns a Row or Column layout.
///
/// # Arguments
///
/// * `axis` - `0` for a row and `1` for a column.
/// * `spacing` - The space between its items, in pixels.
/// * `align` - Where they sit across it: [`START`] or [`CENTER`].
///
/// # Returns
///
/// The layout, with no margin.
fn spec(axis: usize, spacing: i32, align: i32) -> LayoutSpec {
    let kind = if axis == 0 {
        LayoutKind::Row
    } else {
        LayoutKind::Column
    };

    LayoutSpec::new(kind.code(), vec![spacing, 0, align])
}

/// Returns how a message names an object.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `number` - The object.
///
/// # Returns
///
/// Its ID's name, or `a widget`.
fn name_of(file: &FormFile, number: u32) -> String {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == number)
        .map_or_else(|| "a widget".to_string(), |s| s.name.clone())
}

/// Puts a container's widgets in rows and columns.
///
/// # Arguments
///
/// * `file` - The resource file; it is not changed.
/// * `container` - The container's object, or a form's root.
///
/// # Returns
///
/// The file with the layouts.
///
/// # Errors
///
/// Why there is nothing to suggest: the container has a layout, fewer than two widgets, widgets
/// that overlap, or widgets that come from a base form.
pub fn suggest(file: &FormFile, container: u32) -> Result<FormFile, String> {
    if kind_of(file, container) != LayoutKind::None {
        return Err("It has a layout already: choose No Layout first".to_string());
    }

    let children = file.children(container);

    if children.len() < 2 {
        return Err("A layout needs two widgets or more".to_string());
    }

    if any_inherited(file, &children) || inherited_from(file, container).is_some() {
        return Err("Its widgets come from a base form: change them there".to_string());
    }

    let widgets = children
        .iter()
        .map(|&number| {
            let record = &file.objects[number as usize];
            let extent = |v: u32| i32::try_from(v.max(1)).unwrap_or(i32::MAX);

            (
                number,
                Area {
                    start: [record.x, record.y],
                    end: [
                        record.x.saturating_add(extent(record.width)),
                        record.y.saturating_add(extent(record.height)),
                    ],
                },
            )
        })
        .collect();
    let tree = group(widgets, 0).map_err(|pair| match pair {
        Some((a, b)) => format!(
            "{} and {} overlap: move them apart first",
            name_of(file, a),
            name_of(file, b)
        ),
        None => "Its widgets do not line up in rows and columns".to_string(),
    })?;
    let Node::Group { axis, items, area } = tree else {
        return Err("A layout needs two widgets or more".to_string());
    };
    let mut after = file.clone();
    let mut writer = Writer {
        names: after
            .symbols
            .iter()
            .map(|s| s.name.to_ascii_uppercase())
            .collect(),
        file: &mut after,
        next: 1,
    };
    let margin = area.start[0].min(area.start[1]).max(0);
    // The container keeps its size, so its items are never centered across it.
    let (children, mut spec) = writer.items(axis, &items, [margin; 2], false);

    // The margin, after the spacing.
    spec.params[1] = margin;
    writer.attach(container, &children);
    set_spec(&mut after.objects[container as usize], Some(spec));

    Ok(after)
}

/// Runs **Form ▸ Suggest a Layout** on the selected container, or the form when nothing is
/// selected.  The status bar says why when there is nothing to suggest.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn run(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return;
    };
    let target = match ui.widgets().design_selection() {
        [] => Some(form.root()),
        [one] => Some(*one),
        _ => None,
    };
    let container = target
        .and_then(|id| object_of(file, form, id))
        .filter(|&number| can_have_layout(file, form, number));
    let suggested = match container {
        Some(number) => suggest(file, number).map(|after| (number, after)),
        None => Err("Select one group box, frame, or panel, or nothing for the form".to_string()),
    };

    match suggested {
        Ok((number, after)) => {
            let name = name_of(file, number);
            let name = if name == "a widget" {
                form.name().to_string()
            } else {
                name
            };

            resource_commands::push_edit(
                state,
                ui,
                format!("Suggested layout on {name}"),
                after,
                None,
            );
            state.message = format!("{name} is in rows and columns; Undo puts it back");
        }
        Err(message) => state.message = message,
    }

    app::refresh_status(ui.widgets(), state);
}
