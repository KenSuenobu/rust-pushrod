// Sidebar Widget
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

//! # Sidebar
//!
//! A list of sections down the left of a window that switches the page beside it: settings
//! windows and tools with more pages than a row of tabs holds.
//!
//! A [`Sidebar`] shows [`SidebarItem`]s: items with an optional icon and count, grouped under
//! headings that cannot be chosen.  One item is always selected, the first to begin with.
//! Items are numbered from 0, headings not counted.
//!
//! - **Pages:** [`Sidebar::stack`] binds the sidebar to a container with a
//!   [`Stack`](pushrod::layout::Stack) layout.  Item 0 shows the container's first child, item 1
//!   its second, and so on.  Choose pages with the sidebar, not with
//!   `WidgetCache::set_current`: the sidebar does not follow the container.
//! - **Mouse:** clicking an item selects it.  The wheel scrolls a list taller than the sidebar.
//! - **Keys:** Up and Down move to the previous and next item, Page Up and Page Down by a
//!   screenful, Home and End to the first and last.
//! - **Filter:** [`Sidebar::filter_field`] adds a search field above the list, which shows only
//!   the items whose label contains its text, whatever the case.  Up and Down work from the
//!   field too.
//!
//! | Event | When | Callback |
//! |---|---|---|
//! | `SelectionChanged { id }` | the user chooses an item | `Engine::on_selection_change` |
//! | [`SelectionChanged`] `{ id, index }` (custom payload) | the same | `Engine::on_custom::<SelectionChanged, _>` |
//!
//! Selecting from code emits nothing.
//!
//! # Parts
//!
//! `filter` (a [`TextField`], hidden unless asked for), `list` (the rows, which take the keyboard
//! focus), and `scroll` (a [`ScrollBar`], shown when the rows do not fit).
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod::layout::Stack;
//! use pushrod_extra_widgets::sidebar::{Sidebar, SidebarItem};
//! use pushrod_widgets::panel::Panel;
//!
//! let mut engine: Engine<Option<usize>> = Engine::new(size(360, 200), 30);
//! let pages = engine.add_widget(Panel::new().at(170, 10).size(180, 180));
//!
//! for _ in 0..2 {
//!     engine.add_child_widget(pages, Panel::new().size(180, 180));
//! }
//!
//! if let Some(panel) = engine.widgets().get_mut(pages) {
//!     panel.set_layout(Box::new(Stack::new()));
//! }
//!
//! let id = engine.add_widget(
//!     Sidebar::new([
//!         SidebarItem::heading("Personal"),
//!         SidebarItem::new("Appearance"),
//!         SidebarItem::new("Updates").count(3),
//!     ])
//!     .stack(pages)
//!     .at(10, 10),
//! );
//!
//! engine.on_selection_change(id, move |chosen, ui| {
//!     *chosen = ui
//!         .widgets()
//!         .get_as::<Sidebar>(id)
//!         .and_then(Sidebar::selected);
//! });
//! ```

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_bool, expect_text, set_core_property};
use pushrod::registry::{EventInfo, PropertyValue};
use pushrod::resource::image_list;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};
use pushrod_widgets::text_field::TextField;

/// The height of a heading row.
const HEADING_HEIGHT: u32 = 20;

/// The height of an item's row.
const ITEM_HEIGHT: u32 = 22;

/// The space above the first row, the box's one-pixel border included.
const TOP_INSET: u32 = 2;

/// The height of the filter field.
const FILTER_HEIGHT: u32 = 24;

/// The space between the filter field and the box below it.
const FILTER_GAP: u32 = 4;

/// The left edge of an item's icon.
const ICON_X: i32 = 8;

/// The width and height of an item's icon.
const ICON_SIDE: u32 = 12;

/// Where an item's label starts when the sidebar has icons.
const LABEL_X: i32 = 26;

/// Where a heading starts.
const HEADING_X: i32 = 6;

/// The space between a count and the right edge of its row.
const COUNT_INSET: i32 = 21;

/// The widest a count is drawn.
const COUNT_WIDTH: u32 = 40;

/// The text size of an item's label.
const LABEL_SIZE: u16 = 13;

/// The text size of a heading.
const HEADING_SIZE: u16 = 10;

/// The text size of a count.
const COUNT_SIZE: u16 = 11;

/// A heading's gray.
const HEADING_COLOR: Color = Color::RGB(90, 90, 90);

/// How many rows one notch of the wheel scrolls.
const WHEEL_ROWS: f32 = 3.0;

/// The events a sidebar emits, for the widget registry.
pub(crate) const SIDEBAR_EVENTS: &[EventInfo] = &[EventInfo::new(
    "SelectionChanged",
    "The user chose an item.",
    EventKind::SelectionChanged,
    &[],
)
.default_event()
.with_callback("on_selection_change")];

/// Payload of the custom event posted when the user chooses an item, beside the standard
/// `SelectionChanged { id }`.  Receive it with `Engine::on_custom::<SelectionChanged, _>` when
/// the callback needs the item's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionChanged {
    /// The sidebar.
    pub id: WidgetId,
    /// The chosen item, counting from 0, headings not counted.
    pub index: usize,
}

/// One row of a [`Sidebar`]: an item that can be chosen, or a heading over the items after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarItem {
    label: String,
    heading: bool,
    icon: Option<String>,
    count: Option<u32>,
}

impl SidebarItem {
    /// Creates an item that can be chosen.
    ///
    /// # Arguments
    ///
    /// * `label` - The item's text.
    ///
    /// # Returns
    ///
    /// The item, without an icon or a count.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            heading: false,
            icon: None,
            count: None,
        }
    }

    /// Creates a heading, which names the group of items after it and cannot be chosen.  It is
    /// drawn in capitals.
    ///
    /// # Arguments
    ///
    /// * `title` - The heading's text.
    ///
    /// # Returns
    ///
    /// The heading.
    pub fn heading(title: impl Into<String>) -> Self {
        Self {
            heading: true,
            ..Self::new(title)
        }
    }

    /// Gives an item an icon, drawn 12 pixels square before its label.  Headings show none.
    ///
    /// # Arguments
    ///
    /// * `path` - An image file or installed icon name.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn icon(mut self, path: impl Into<String>) -> Self {
        self.icon = Some(path.into()).filter(|path: &String| !path.is_empty());
        self
    }

    /// Gives an item a count, drawn at its right: unread messages, waiting updates.  Headings
    /// show none.
    ///
    /// # Arguments
    ///
    /// * `count` - The number shown.
    ///
    /// # Returns
    ///
    /// The item, for chaining.
    #[must_use]
    pub fn count(mut self, count: u32) -> Self {
        self.count = Some(count);
        self
    }

    /// Returns the height of the item's row.
    fn height(&self) -> u32 {
        if self.heading {
            HEADING_HEIGHT
        } else {
            ITEM_HEIGHT
        }
    }

    /// Writes the item as a line of the `items` property.
    fn line(&self) -> String {
        if self.heading {
            return format!("# {}", self.label);
        }

        let count = self
            .count
            .map(|count| count.to_string())
            .unwrap_or_default();

        match (&self.icon, self.count) {
            (Some(icon), _) => format!("{}\t{count}\t{icon}", self.label),
            (None, Some(_)) => format!("{}\t{count}", self.label),
            (None, None) => self.label.clone(),
        }
    }

    /// Reads a line of the `items` property: `# Title` for a heading, otherwise the label, then
    /// optionally a tab and a count, then a tab and an icon.
    fn parse(line: &str) -> Self {
        if let Some(title) = line.strip_prefix("# ") {
            return Self::heading(title.trim_start());
        }

        let mut fields = line.split('\t');
        let mut item = Self::new(fields.next().unwrap_or_default());

        item.count = fields.next().and_then(|count| count.trim().parse().ok());

        match fields.next() {
            Some(path) => item.icon(path),
            None => item,
        }
    }
}

/// A row as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    item: SidebarItem,
    y: i32,
    selected: bool,
}

/// The sidebar's box and the rows in view: the part that takes the keyboard focus.
#[derive(Debug)]
struct Rows {
    core: WidgetCore,
    lines: Vec<Line>,
    /// The selected item's label, whether or not its row is in view.
    selected_label: String,
    /// Whether the labels leave room for icons.
    icons: bool,
    /// Whether the scroll bar covers the right edge.
    bar: bool,
}

impl Rows {
    /// Creates an empty box.
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(150, 200));

        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::SCROLL);

        let mut rows = Self {
            core,
            lines: Vec::new(),
            selected_label: String::new(),
            icons: false,
            bar: false,
        };

        rows.set_behavior(Behavior::FOCUSABLE);
        rows
    }

    /// Shows other rows, repainting only on a change.
    fn show(&mut self, lines: Vec<Line>, selected_label: &str, icons: bool, bar: bool) {
        if self.lines != lines
            || self.selected_label != selected_label
            || self.icons != icons
            || self.bar != bar
        {
            self.lines = lines;
            selected_label.clone_into(&mut self.selected_label);
            self.icons = icons;
            self.bar = bar;
            self.set_invalidated(true);
        }
    }

    /// Draws one heading or item.
    fn paint_line(&self, p: &mut dyn Painter, line: &Line) {
        let width = self.get_size().w;
        let right = if self.bar {
            width.saturating_sub(DEFAULT_THICKNESS)
        } else {
            width.saturating_sub(1)
        };
        // Right to left, everything within the row is mirrored.
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };
        let span = |x: i32, end: u32, y: i32, height: u32| {
            Rect::new(x, y, end.saturating_sub(x as u32), height)
        };
        let style = self.style();
        let font = style
            .font
            .as_ref()
            .map_or_else(Font::default, |style| style.font.clone());
        let foreground = style.foreground.unwrap_or(Color::BLACK);
        let text_style =
            |size: u16| TextStyle::new(font.with_size(size), foreground, TextJustify::Left);
        let height = line.item.height();

        if line.item.heading {
            paint::text(
                p,
                place(span(HEADING_X, right, line.y, height)),
                &text_style(HEADING_SIZE),
                HEADING_COLOR,
                &line.item.label.to_uppercase(),
                Truncate::End,
            );
            return;
        }

        let ink = if line.selected {
            p.fill_rect(place(span(1, right, line.y, height)), foreground);
            Color::WHITE
        } else {
            foreground
        };

        if let Some(icon) = &line.item.icon {
            let square = Rect::new(ICON_X, line.y + 5, ICON_SIDE, ICON_SIDE);

            // A missing image draws nothing: the row still shows its label.
            let _ = image_list::draw(p, icon, place(square), ink, line.selected);
        }

        let mut end = right.saturating_sub(4);

        if let Some(count) = line.item.count {
            let x = width as i32 - COUNT_INSET - COUNT_WIDTH as i32;
            let mut count_style = text_style(COUNT_SIZE);

            count_style.justification = TextJustify::Right;

            let drawn = paint::text(
                p,
                place(Rect::new(x, line.y, COUNT_WIDTH, height)),
                &count_style,
                ink,
                &count.to_string(),
                Truncate::End,
            );

            end = (width.saturating_sub(COUNT_INSET as u32)).saturating_sub(drawn.size.w + 4);
        }

        let start = if self.icons { LABEL_X } else { ICON_X };

        paint::text(
            p,
            place(span(start, end, line.y, height)),
            &text_style(LABEL_SIZE),
            ink,
            &line.item.label,
            Truncate::End,
        );
    }
}

impl Widget for Rows {
    /// Returns the rows' shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the rows' shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Keeps the focus outline black: the box is white.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Describes the list to assistive technology: a group whose value is the selected label.
    ///
    /// # Returns
    ///
    /// The role, value, and actions.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
            .with_value(self.selected_label.as_str())
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws the white box, the rows in view, and the one-pixel border.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the rows.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();

        paint::fill(p, style.background.unwrap_or(Color::WHITE));

        for line in &self.lines {
            self.paint_line(p, line);
        }

        let border = style.border_width.unwrap_or(1);

        if border > 0 {
            paint::border(
                p,
                self.get_size(),
                style.border_color.unwrap_or(Color::BLACK),
                border,
            );
        }
    }
}

/// A list of sections, under headings, that switches the page beside it.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::sidebar::{Sidebar, SidebarItem};
///
/// let mut sidebar = Sidebar::new([
///     SidebarItem::heading("System"),
///     SidebarItem::new("Storage"),
///     SidebarItem::new("Updates").count(3),
/// ])
/// .at(10, 10)
/// .size(150, 154);
///
/// assert_eq!(sidebar.selected(), Some(0));
///
/// sidebar.select(1);
///
/// assert_eq!(sidebar.selected(), Some(1));
/// ```
#[derive(Debug)]
pub struct Sidebar {
    core: WidgetCore,
    parts: PartList,
    items: Vec<SidebarItem>,
    selected: Option<usize>,
    filtered: bool,
    /// The filter field's text, lowercased.
    filter: String,
    /// The filter field changed and has not been read.
    filter_changed: bool,
    /// The container whose pages follow the selection.
    pages: Option<WidgetId>,
    /// The selected page has not been shown yet.
    page_pending: bool,
    /// The first row in view, counted among the rows the filter leaves.
    top: usize,
    /// Scroll the selected row into view at the next sync.
    reveal: bool,
    /// The scroll bar was moved.
    scroll_moved: bool,
    /// Wheel travel, in rows, short of a whole row.
    wheel: f32,
}

impl Sidebar {
    /// Creates a sidebar with its first item selected.
    ///
    /// It is 150 by 200 pixels at the upper left-hand corner of its parent, without a filter
    /// field and bound to no pages.
    ///
    /// # Arguments
    ///
    /// * `items` - The items and headings, from the top.
    ///
    /// # Returns
    ///
    /// The new sidebar.
    pub fn new(items: impl IntoIterator<Item = SidebarItem>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(150, 200));

        core.set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::SCROLL);

        let items: Vec<SidebarItem> = items.into_iter().collect();
        let selected = items.iter().any(|item| !item.heading).then_some(0);

        Self {
            core,
            parts: PartList::new(),
            items,
            selected,
            filtered: false,
            filter: String::new(),
            filter_changed: false,
            pages: None,
            page_pending: true,
            top: 0,
            reveal: false,
            scroll_moved: false,
            wheel: 0.0,
        }
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The sidebar, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, the filter field included.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The sidebar, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self
    }

    /// Sets whether a search field above the list narrows it to the matching items, for long
    /// lists.
    ///
    /// # Arguments
    ///
    /// * `shown` - `true` to show the field; `false` by default.
    ///
    /// # Returns
    ///
    /// The sidebar, for chaining.
    #[must_use]
    pub fn filter_field(mut self, shown: bool) -> Self {
        self.set_filtered(shown);
        self
    }

    /// Binds the sidebar to the pages it switches: selecting item `n` shows child `n` of the
    /// container, which must have a [`Stack`](pushrod::layout::Stack) layout.
    ///
    /// # Arguments
    ///
    /// * `container` - The container of the pages.
    ///
    /// # Returns
    ///
    /// The sidebar, for chaining.
    #[must_use]
    pub fn stack(mut self, container: WidgetId) -> Self {
        self.pages = Some(container);
        self.page_pending = true;
        self.changed();
        self
    }

    /// Returns the selected item.
    ///
    /// # Returns
    ///
    /// Its number, counting from 0 without the headings, or `None` if there are no items.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Selects an item, shows its page, and scrolls it into view, without emitting an event.
    ///
    /// # Arguments
    ///
    /// * `index` - The item, counting from 0 without the headings; ignored past the end.
    pub fn select(&mut self, index: usize) {
        if index < self.item_count() && self.selected != Some(index) {
            self.selected = Some(index);
            self.page_pending = true;
            self.reveal = true;
            self.changed();
        }
    }

    /// Changes the count shown beside an item.
    ///
    /// # Arguments
    ///
    /// * `index` - The item, counting from 0 without the headings; ignored past the end.
    /// * `count` - The number to show, or `None` for none.
    pub fn set_count(&mut self, index: usize, count: Option<u32>) {
        if let Some(item) = self.items.iter_mut().filter(|i| !i.heading).nth(index) {
            item.count = count;
            self.changed();
        }
    }

    /// Returns how many items can be chosen.
    fn item_count(&self) -> usize {
        self.items.iter().filter(|item| !item.heading).count()
    }

    /// Shows or removes the filter field.
    fn set_filtered(&mut self, shown: bool) {
        self.filtered = shown;
        self.filter_changed = true;
        self.changed();
    }

    /// Replaces the items with the lines of the `items` property.
    fn set_lines(&mut self, lines: &str) -> bool {
        let items: Vec<SidebarItem> = lines.lines().map(SidebarItem::parse).collect();

        if items == self.items {
            return false;
        }

        self.items = items;

        let count = self.item_count();

        self.selected = count
            .checked_sub(1)
            .map(|last| self.selected.unwrap_or(0).min(last));
        self.page_pending = true;
        self.top = 0;
        self.changed();
        true
    }

    /// Schedules the parts to be brought up to date, and a repaint.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the rows the filter leaves, each with its item's number: every row without a
    /// filter; otherwise the matching items and the headings over them.
    fn matching(&self) -> Vec<(Option<usize>, &SidebarItem)> {
        let mut rows = Vec::new();
        let mut heading = None;
        let mut index = 0;

        for item in &self.items {
            if item.heading {
                if self.filter.is_empty() {
                    rows.push((None, item));
                } else {
                    heading = Some(item);
                }
                continue;
            }

            if item.label.to_lowercase().contains(&self.filter) {
                if let Some(heading) = heading.take() {
                    rows.push((None, heading));
                }

                rows.push((Some(index), item));
            }

            index += 1;
        }

        rows
    }

    /// Returns where the box starts, below the filter field.
    fn box_top(&self) -> u32 {
        if self.filtered {
            FILTER_HEIGHT + FILTER_GAP
        } else {
            0
        }
    }

    /// Returns the height rows can take inside the box.
    fn room(&self) -> u32 {
        self.get_size()
            .h
            .saturating_sub(self.box_top() + TOP_INSET + 1)
    }

    /// Returns how many whole rows fit, starting at row `from`.
    fn fitting(&self, rows: &[(Option<usize>, &SidebarItem)], from: usize) -> usize {
        let mut left = self.room();

        rows.iter()
            .skip(from)
            .take_while(|(_, item)| {
                let fits = item.height() <= left;

                left = left.saturating_sub(item.height());
                fits
            })
            .count()
    }

    /// Returns the largest first row: the first from which the rest all fit.
    fn max_top(&self, rows: &[(Option<usize>, &SidebarItem)]) -> usize {
        (0..rows.len())
            .find(|&from| from + self.fitting(rows, from) >= rows.len())
            .unwrap_or_else(|| rows.len().saturating_sub(1))
    }

    /// Returns the first row in view that shows the selected item: its heading comes with it
    /// when scrolling up.
    fn revealing(&self, rows: &[(Option<usize>, &SidebarItem)]) -> usize {
        let Some(at) = rows
            .iter()
            .position(|(index, _)| index.is_some() && *index == self.selected)
        else {
            return self.top;
        };
        let start = if at > 0 && rows[at - 1].0.is_none() {
            at - 1
        } else {
            at
        };

        if start < self.top {
            return start;
        }

        let mut top = self.top;

        while top < at && at >= top + self.fitting(rows, top) {
            top += 1;
        }

        top
    }

    /// Selects an item for the user, emitting `SelectionChanged` if it is another one.
    fn choose(&mut self, index: usize, ctx: &mut EventCtx) {
        let changed = self.selected != Some(index);

        self.select(index);
        self.reveal = true;
        self.changed();

        if changed {
            let id = self.get_id();

            ctx.emit(Event::SelectionChanged { id });
            ctx.post(EventTarget::ApplicationOnly, SelectionChanged { id, index });
        }
    }

    /// Returns the item at a height in the box, or `None` on a heading or below the rows.
    fn item_at(&self, y: i32) -> Option<usize> {
        let rows = self.matching();
        let mut top = TOP_INSET as i32;

        for &(index, item) in rows
            .iter()
            .skip(self.top)
            .take(self.fitting(&rows, self.top))
        {
            let bottom = top + item.height() as i32;

            if (top..bottom).contains(&y) {
                return index;
            }

            top = bottom;
        }

        None
    }

    /// Moves the selection for a key, among the items the filter leaves.
    fn on_key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        let rows = self.matching();
        let shown: Vec<usize> = rows.iter().filter_map(|&(index, _)| index).collect();
        let page = self.fitting(&rows, self.top).saturating_sub(1).max(1);
        let Some(last) = shown.len().checked_sub(1) else {
            return Propagation::Continue;
        };
        // Where the selection is among the items shown; `None` while the filter hides it.
        let at = shown.iter().position(|&index| Some(index) == self.selected);
        let next = match key {
            Key::Up => at.map_or(last, |at| at.saturating_sub(1)),
            Key::Down => at.map_or(0, |at| (at + 1).min(last)),
            Key::PageUp => at.map_or(0, |at| at.saturating_sub(page)),
            Key::PageDown => at.map_or(0, |at| (at + page).min(last)),
            Key::Home => 0,
            Key::End => last,
            _ => return Propagation::Continue,
        };

        self.choose(shown[next], ctx);
        Propagation::Stop
    }

    /// Scrolls for the wheel, unless the rows are already at that end.
    fn on_wheel(&mut self, amount: f32) -> Propagation {
        let max = self.max_top(&self.matching());

        if !((amount > 0.0 && self.top < max) || (amount < 0.0 && self.top > 0)) {
            return Propagation::Continue;
        }

        self.wheel += amount;

        let whole = self.wheel.trunc();

        self.wheel -= whole;
        self.top = self.top.saturating_add_signed(whole as isize).min(max);
        self.changed();
        Propagation::Stop
    }
}

impl Widget for Sidebar {
    /// Returns the sidebar's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the sidebar's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the sidebar and its parts.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `false` to stop the user from choosing items.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Lists the widget's properties: the core properties, then `items` (one per line, as
    /// [`register`](crate::register) describes), `selected` (-1 for none), and `filter`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let lines: Vec<String> = self.items.iter().map(SidebarItem::line).collect();
        let selected = self
            .selected
            .and_then(|index| i64::try_from(index).ok())
            .unwrap_or(-1);

        list.push(Property::text("items", lines.join("\n")));
        list.push(Property::int("selected", selected));
        list.push(Property::bool("filter", self.filtered));
        list
    }

    /// Sets a property by name; `items`, `selected`, `filter`, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// [`Error::Property`](pushrod::error::Error::Property) for an unknown or read-only
    /// property, a value of the wrong kind, or a `selected` that is not an item.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> pushrod::error::Result<bool> {
        match name {
            "items" => Ok(self.set_lines(expect_text(name, value)?)),
            "selected" => {
                let index = match *value {
                    PropertyValue::Int(n) => usize::try_from(n).ok(),
                    _ => None,
                };
                let Some(index) = index.filter(|&index| index < self.item_count()) else {
                    return Err(pushrod::error::Error::property(
                        "selected",
                        "must be the number of an item",
                    ));
                };
                let changed = self.selected != Some(index);

                self.select(index);
                Ok(changed)
            }
            "filter" => {
                let shown = expect_bool(name, value)?;
                let changed = self.filtered != shown;

                self.set_filtered(shown);
                Ok(changed)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Draws nothing but the background: the parts draw the rest.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the sidebar.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.get_color());
    }

    /// Describes the sidebar to assistive technology: a group.
    ///
    /// # Returns
    ///
    /// The role.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Follows clicks, keys, and the wheel on the rows.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, bubbling up from a part.
    /// * `ctx` - Gives the sidebar's window position and queues the events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the sidebar handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            return Propagation::Continue;
        }

        let list = self.parts.get("list");

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if list == Some(*id) => {
                let y = position.y - ctx.origin().y - self.box_top() as i32;

                if let Some(index) = self.item_at(y) {
                    self.choose(index, ctx);
                }

                Propagation::Stop
            }
            Event::KeyPressed {
                id, key, modifiers, ..
            } if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) => {
                // The filter field keeps the other keys for its text.
                let from_filter =
                    self.parts.get("filter") == Some(*id) && matches!(key, Key::Up | Key::Down);

                if list == Some(*id) || from_filter {
                    self.on_key(*key, ctx)
                } else {
                    Propagation::Continue
                }
            }
            Event::Scrolled { id, precise, .. } if list == Some(*id) => {
                self.on_wheel(-precise.y * WHEEL_ROWS)
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the sidebar as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the sidebar as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Sidebar {
    /// Creates the filter field, the rows, and the scroll bar over them, in Tab order.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut filter = TextField::search().placeholder("Filter");

        filter.set_hidden(!self.filtered);
        parts.add("filter", filter);
        parts.add("list", Rows::new());

        let mut bar = ScrollBar::vertical();

        bar.set_hidden(true);
        parts.add("scroll", bar);
    }

    /// Returns the sidebar's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the sidebar's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Reads the filter and the scroll bar, shows the rows in view, and shows the selected page.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let (Some(filter), Some(list), Some(bar)) = (
            self.parts.get("filter"),
            self.parts.get("list"),
            self.parts.get("scroll"),
        ) else {
            return;
        };
        let enabled = self.is_enabled();

        if std::mem::take(&mut self.filter_changed) {
            let text = cache
                .get_as::<TextField>(filter)
                .filter(|_| self.filtered)
                .map(|field| field.text().to_lowercase())
                .unwrap_or_default();

            if text != self.filter {
                self.filter = text;
                self.top = 0;
                self.reveal = true;
            }
        }

        let scrolled = std::mem::take(&mut self.scroll_moved);
        let rows = self.matching();
        let max = self.max_top(&rows);
        let mut top = self.top;

        if scrolled && let Some(bar) = cache.get_as::<ScrollBar>(bar) {
            top = (bar.get_value() * max as f64).round() as usize;
        } else if self.reveal {
            top = self.revealing(&rows);
        }

        top = top.min(max);

        let mut y = TOP_INSET as i32;
        let lines = rows
            .iter()
            .skip(top)
            .take(self.fitting(&rows, top))
            .map(|&(index, item)| {
                let line = Line {
                    item: item.clone(),
                    y,
                    selected: index.is_some() && index == self.selected,
                };

                y += item.height() as i32;
                line
            })
            .collect();
        let total = rows.len();
        let icons = self.items.iter().any(|item| item.icon.is_some());
        let selected_label = self
            .selected
            .and_then(|at| self.items.iter().filter(|item| !item.heading).nth(at))
            .map_or("", |item| item.label.as_str());

        self.top = top;
        self.reveal = false;

        if let Some(rows) = cache.get_as_mut::<Rows>(list) {
            rows.show(lines, selected_label, icons, max > 0);
        }

        if let Some(widget) = cache.get_mut(filter)
            && widget.is_hidden() == self.filtered
        {
            widget.set_hidden(!self.filtered);
        }

        if let Some(widget) = cache.get_mut(bar)
            && widget.is_hidden() == (max > 0)
        {
            widget.set_hidden(max == 0);
        }

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(bar) {
            bar.set_proportion((total - max) as f64, total.max(1) as f64);

            if max > 0 {
                bar.set_step(1.0 / max as f64);
                bar.set_value(top as f64 / max as f64);
            }
        }

        for part in [filter, list, bar] {
            if let Some(widget) = cache.get_mut(part)
                && widget.is_enabled() != enabled
            {
                widget.set_enabled(enabled);
            }
        }

        // A page that is not there yet is tried again at the next sync.
        if self.page_pending
            && let (Some(pages), Some(selected)) = (self.pages, self.selected)
            && cache.set_current(pages, selected).is_ok()
        {
            self.page_pending = false;
        }
    }

    /// Places the filter field, the box below it, and the scroll bar on the box's right edge.
    ///
    /// # Returns
    ///
    /// The parts and their rectangles.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let top = self.box_top();
        let height = bounds.h.saturating_sub(top);
        let bar_x = bounds.w.saturating_sub(DEFAULT_THICKNESS) as i32;

        [
            ("filter", Rect::new(0, 0, bounds.w, FILTER_HEIGHT)),
            ("list", Rect::new(0, top as i32, bounds.w, height)),
            (
                "scroll",
                Rect::new(bar_x, top as i32, DEFAULT_THICKNESS, height),
            ),
        ]
        .into_iter()
        .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
        .collect()
    }

    /// Mirrors the parts in a right-to-left sidebar: the scroll bar moves to the left edge.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Notes that the filter text or the scroll bar changed.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some("filter"), Event::TextChanged { .. }) => self.filter_changed = true,
            (Some("scroll"), Event::ValueChanged { .. }) => self.scroll_moved = true,
            _ => return,
        }

        self.request_arrange_parts();
    }
}
