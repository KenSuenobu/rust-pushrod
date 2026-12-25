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

//! # The Assistant panel
//!
//! Clicking **Assistant connected** in the status bar opens a panel down the right of the
//! window, over the inspector, drawn flat as every Pushrod panel:
//!
//! ```text
//!   Panel (hidden until opened)
//!    ├── caption   Text          ASSISTANT                                ×  (close)
//!    ├── client    Text          Claude Code
//!    ├── policy    Text          Review on · Confirms deletes · This computer · Token
//!    ├── list      ActivityList  each turn with Undo, its tool calls, each that changed the
//!    │                           project with Undo, and the changes waiting for review, each
//!    │                           with a check box
//!    ├── review    CheckBox      Review changes before applying
//!    └── stop      Button        Stop
//! ```
//!
//! While changes wait for review, a banner over the top of the Designer says how many, with
//! **Apply** and **Discard**:
//!
//! ```text
//!   The assistant proposes 1 change to ContactDialog.        [Apply] [Discard]
//! ```
//!
//! The list is an [`ActivityList`]: it draws its rows itself, and a click on a turn's or a
//! call's **Undo**, or on a change's check box, posts [`UndoClicked`] or [`ChangeToggled`].  [`show`] brings
//! the panel, the banner, and the canvas's outlines up to date after every call.
//!
//! ```mermaid
//! flowchart LR
//!     indicator[Assistant connected, in the status bar] -->|click| open[open]
//!     open --> panel[Panel: turns, calls, Undo]
//!     panel -->|a turn's or a call's Undo| undo[activity::undo]
//!     panel -->|check box| toggle[Review::toggle]
//!     panel -->|Stop| stop[Activity::stop]
//!     banner[Banner] -->|Apply| apply[review::apply]
//!     banner -->|Discard| discard[review::discard]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventMask, EventTarget, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::layout::LayoutParams;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;

use super::activity::{self, Activity};
use super::chat;
use super::policy;
use super::review::{self, ProposedKind, Review};
use super::settings::{AssistantSettings, KeepLog, Protection, ReviewChanges};
use crate::app::{self, ChassisState, FLOATING, SHELL_COLOR, STATUS_FIELDS};

/// The panel's width, in pixels.
pub const PANEL_W: u32 = 300;

/// The banner's height, in pixels.
pub const BANNER_H: u32 = 44;

/// The panel's caption.
pub const CAPTION: &str = "ASSISTANT";

/// The label of the check box that turns review mode on and off.
pub const REVIEW_LABEL: &str = "Review changes before applying";

/// The heading over the changes waiting for review.
pub const WAITING_HEADING: &str = "Waiting for review:";

/// The space around the panel's contents, in pixels.
const INSET: i32 = 16;

/// The height of a turn's row, in pixels.
const TURN_H: u32 = 32;

/// The height of every other row, in pixels.
const ROW_H: u32 = 26;

/// How far a tool call's line is set in, in pixels.
const CALL_INDENT: i32 = 32;

/// How far a change's text is set in, after its check box, in pixels.
const CHANGE_INDENT: i32 = 40;

/// The side of a change's check box, in pixels.
const BOX: u32 = 14;

/// The width of the strip at a turn's or a call's row's right end that a click on **Undo**
/// lands in, in pixels.
const UNDO_W: u32 = 72;

/// The color of the panel's caption, a tool call's line, and an undone turn's note.
pub const QUIET_INK: Color = Color::RGB(96, 96, 96);

/// The color of the **Undo** link.
pub const LINK_INK: Color = Color::RGB(51, 85, 187);

/// The size of the client's name, in points.
const TITLE_SIZE: u16 = 20;

/// The size of the panel's buttons, in pixels.
const BUTTON: (u32, u32) = (96, 30);

/// The IDs of the panel's and the banner's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssistantPanelIds {
    /// The panel.
    pub root: WidgetId,
    /// The `ASSISTANT` caption.
    pub caption: WidgetId,
    /// The `×` button that closes the panel.
    pub close: WidgetId,
    /// The connected client's name.
    pub client: WidgetId,
    /// The [policy](super::policy::AssistantPolicy) now, in one line.
    pub policy: WidgetId,
    /// The turns, their calls, and the changes waiting for review.
    pub list: WidgetId,
    /// **Review changes before applying**.
    pub review: WidgetId,
    /// **Stop**.
    pub stop: WidgetId,
    /// The banner over the Designer while changes wait for review.
    pub banner: WidgetId,
    /// What the banner says.
    pub banner_text: WidgetId,
    /// **Apply**, on the banner.
    pub apply: WidgetId,
    /// **Discard**, on the banner.
    pub discard: WidgetId,
}

/// A click on a turn's or a call's **Undo**, posted to the application by the
/// [`ActivityList`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UndoClicked {
    /// The turn's position in [`Activity::turns`].
    pub turn: usize,
    /// The call's position in the turn's calls; `None` for the turn's own **Undo**.
    pub call: Option<usize>,
}

/// A click on a change's check box, posted to the application by the [`ActivityList`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeToggled {
    /// The change's position in [`Review::changes`].
    pub change: usize,
}

/// What a turn's or a call's row offers on its right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoLink {
    /// **Undo**: the turn or call changed the project, and its edits are still in it.
    Available,
    /// `Undone`: its edits have been taken back.
    Undone,
    /// Nothing: it changed nothing it can undo on its own.
    None,
}

/// What one row of the [`ActivityList`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    /// A turn: its request, on a gray band.
    Turn {
        /// The turn's position in [`Activity::turns`].
        turn: usize,
        /// What its right end offers.
        undo: UndoLink,
    },
    /// One of the turn's tool calls, set in.
    Call {
        /// The turn's position in [`Activity::turns`].
        turn: usize,
        /// The call's position in the turn's calls.
        call: usize,
        /// What its right end offers.
        undo: UndoLink,
    },
    /// A heading, such as [`WAITING_HEADING`].
    Heading,
    /// A change waiting for review, with its check box.
    Change {
        /// The change's position in [`Review::changes`].
        change: usize,
        /// The person leaves it ticked.
        checked: bool,
    },
    /// A line of a handler's body, before or after, under its change.
    Code,
}

/// One row of the [`ActivityList`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What the row is.
    pub kind: RowKind,
    /// Its text.
    pub text: String,
}

impl Row {
    /// Returns the row's height.
    ///
    /// # Returns
    ///
    /// The height in pixels.
    fn height(&self) -> u32 {
        match self.kind {
            RowKind::Turn { .. } => TURN_H,
            _ => ROW_H,
        }
    }
}

/// Returns the rows the panel lists: each turn with its calls, then, while changes wait for
/// review, [`WAITING_HEADING`] and each change, with a handler's body before and after.
///
/// # Arguments
///
/// * `activity` - What the assistant did.
/// * `review` - The changes waiting for review.
/// * `log` - Whether the turns are listed; the person can turn the log off.
///
/// # Returns
///
/// The rows, top to bottom.
pub fn rows(activity: &Activity, review: &Review, log: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    // A turn whose calls were forgotten is not listed.
    let turns = activity
        .turns()
        .iter()
        .enumerate()
        .filter(|(_, turn)| log && !turn.calls.is_empty());

    for (index, turn) in turns {
        let undo = if turn.can_undo() {
            UndoLink::Available
        } else if turn.changed() {
            UndoLink::Undone
        } else {
            UndoLink::None
        };

        rows.push(Row {
            kind: RowKind::Turn { turn: index, undo },
            text: if turn.stopped {
                format!("{} (stopped)", turn.title())
            } else {
                turn.title()
            },
        });
        rows.extend(turn.calls.iter().enumerate().map(|(call, entry)| {
            let undo = if turn.can_undo_call(call) {
                UndoLink::Available
            } else if turn.call_changed(call) {
                UndoLink::Undone
            } else {
                UndoLink::None
            };

            Row {
                kind: RowKind::Call {
                    turn: index,
                    call,
                    undo,
                },
                text: entry.line(),
            }
        }));
    }

    if review.is_pending() {
        rows.push(Row {
            kind: RowKind::Heading,
            text: WAITING_HEADING.to_string(),
        });

        for (index, change) in review.changes.iter().enumerate() {
            rows.push(Row {
                kind: RowKind::Change {
                    change: index,
                    checked: change.included,
                },
                text: change.summary.clone(),
            });

            if let ProposedKind::Code { before, after, .. } = &change.kind {
                rows.extend(code_rows("Before:", before));
                rows.extend(code_rows("After:", after));
            }
        }
    }

    rows
}

/// Returns the rows of one side of a handler's before and after view: a label, then each line.
///
/// # Arguments
///
/// * `label` - `Before:` or `After:`.
/// * `body` - The handler's body; empty for none.
///
/// # Returns
///
/// The rows.
fn code_rows(label: &str, body: &str) -> Vec<Row> {
    let mut rows = vec![Row {
        kind: RowKind::Code,
        text: if body.trim().is_empty() {
            format!("{label} (empty)")
        } else {
            label.to_string()
        },
    }];

    rows.extend(
        body.lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| Row {
                kind: RowKind::Code,
                text: format!("  {line}"),
            }),
    );
    rows
}

/// The list in the Assistant panel: each turn on a gray band with its **Undo**, its tool calls
/// set in below it, each with its own **Undo** when it changed the project, and the changes
/// waiting for review with their check boxes.  It draws its rows itself, keeps the newest in
/// view, and posts [`UndoClicked`] and [`ChangeToggled`] when they are clicked.
#[derive(Debug)]
pub struct ActivityList {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The rows, top to bottom.
    rows: Vec<Row>,
}

impl ActivityList {
    /// Creates an empty list.
    ///
    /// # Returns
    ///
    /// The list, listening for mouse buttons.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(PANEL_W, 200));

        core.set_event_mask(EventMask::POINTER_BUTTONS);
        Self {
            core,
            rows: Vec::new(),
        }
    }

    /// Returns the rows.
    ///
    /// # Returns
    ///
    /// The rows, top to bottom.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Replaces the rows, and redraws the list when they changed.
    ///
    /// # Arguments
    ///
    /// * `rows` - The rows, top to bottom.
    pub fn set_rows(&mut self, rows: Vec<Row>) {
        if self.rows != rows {
            self.rows = rows;
            self.set_invalidated(true);
        }
    }

    /// Returns the first row shown: the newest rows are kept in view, so older ones scroll off
    /// the top once the list is full.
    ///
    /// # Returns
    ///
    /// The row's position.
    fn first_shown(&self) -> usize {
        let mut room = self.get_size().h;
        let mut first = self.rows.len();

        for row in self.rows.iter().rev() {
            if row.height() > room {
                break;
            }

            room -= row.height();
            first -= 1;
        }

        first
    }

    /// Returns the rows shown, with their tops.
    ///
    /// # Returns
    ///
    /// Each shown row's position and its top, relative to the list.
    fn shown(&self) -> Vec<(usize, i32)> {
        let mut top = 0;

        (self.first_shown()..self.rows.len())
            .map(|index| {
                let at = top;

                top += self.rows[index].height() as i32;
                (index, at)
            })
            .collect()
    }

    /// Returns what a click at a place asks for.
    ///
    /// # Arguments
    ///
    /// * `x` - Across the list, in pixels from its left.
    /// * `y` - Down the list, in pixels from its top.
    ///
    /// # Returns
    ///
    /// The turn or call to undo, or the change to tick or untick; `None` for a click on none.
    pub fn hit(&self, x: i32, y: i32) -> Option<Result<UndoClicked, ChangeToggled>> {
        let (index, _) = self
            .shown()
            .into_iter()
            .take_while(|&(_, top)| top <= y)
            .last()?;
        let row = &self.rows[index];

        if y >= self.shown_bottom() {
            return None;
        }

        let on_link = x >= self.get_size().w as i32 - UNDO_W as i32;

        match row.kind {
            RowKind::Turn {
                turn,
                undo: UndoLink::Available,
            } if on_link => Some(Ok(UndoClicked { turn, call: None })),
            RowKind::Call {
                turn,
                call,
                undo: UndoLink::Available,
            } if on_link => Some(Ok(UndoClicked {
                turn,
                call: Some(call),
            })),
            RowKind::Change { change, .. } => Some(Err(ChangeToggled { change })),
            _ => None,
        }
    }

    /// Returns where the last shown row ends.
    ///
    /// # Returns
    ///
    /// Its bottom, relative to the list.
    fn shown_bottom(&self) -> i32 {
        self.shown()
            .last()
            .map_or(0, |&(index, top)| top + self.rows[index].height() as i32)
    }
}

impl Default for ActivityList {
    /// Creates an empty list; the same as [`ActivityList::new`].
    ///
    /// # Returns
    ///
    /// The list.
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for ActivityList {
    /// Returns the list's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the list's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the rows, flat: a gray band behind each turn, with **Undo** in the link color on
    /// its right; the calls set in, in gray, each with its **Undo** on its right; each change
    /// with a square check box.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the list.
    fn paint(&self, p: &mut dyn Painter) {
        let width = self.get_size().w;

        paint::fill(p, Color::WHITE);

        let style = TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left);
        let right = TextStyle::new(Font::default(), Color::BLACK, TextJustify::Right);

        for (index, top) in self.shown() {
            let row = &self.rows[index];
            let height = row.height();
            let line = |x: i32| {
                Rect::new(
                    x,
                    top,
                    width.saturating_sub(x as u32 + INSET as u32),
                    height,
                )
            };

            let link = Rect::new(
                width.saturating_sub(UNDO_W) as i32,
                top,
                UNDO_W - INSET as u32,
                height,
            );
            let before_link =
                |x: i32| Rect::new(x, top, width.saturating_sub(UNDO_W + x as u32), height);
            let draw_link = |p: &mut dyn Painter, undo: &UndoLink| match undo {
                UndoLink::Available => {
                    paint::text(p, link, &right, LINK_INK, "Undo", Truncate::End);
                }
                UndoLink::Undone => {
                    paint::text(p, link, &right, QUIET_INK, "Undone", Truncate::End);
                }
                UndoLink::None => {}
            };

            match &row.kind {
                RowKind::Turn { undo, .. } => {
                    p.fill_rect(Rect::new(0, top, width, height), SHELL_COLOR);
                    paint::text(
                        p,
                        before_link(INSET),
                        &style,
                        Color::BLACK,
                        &row.text,
                        Truncate::End,
                    );
                    draw_link(p, undo);
                }
                RowKind::Call { undo, .. } => {
                    let text = if *undo == UndoLink::None {
                        line(CALL_INDENT)
                    } else {
                        before_link(CALL_INDENT)
                    };

                    paint::text(p, text, &style, QUIET_INK, &row.text, Truncate::End);
                    draw_link(p, undo);
                }
                RowKind::Heading => {
                    paint::text(
                        p,
                        line(INSET),
                        &style,
                        Color::BLACK,
                        &row.text,
                        Truncate::End,
                    );
                }
                RowKind::Change { checked, .. } => {
                    let y = top + (height - BOX) as i32 / 2;
                    let last = BOX as i32 - 1;

                    p.fill_rect(Rect::new(INSET, y, BOX, 1), Color::BLACK);
                    p.fill_rect(Rect::new(INSET, y + last, BOX, 1), Color::BLACK);
                    p.fill_rect(Rect::new(INSET, y, 1, BOX), Color::BLACK);
                    p.fill_rect(Rect::new(INSET + last, y, 1, BOX), Color::BLACK);

                    if *checked {
                        let (x, mid) = (INSET + 3, y + BOX as i32 / 2);

                        p.line(point(x, mid), point(x + 3, mid + 3), Color::BLACK);
                        p.line(point(x + 3, mid + 3), point(x + 8, y + 3), Color::BLACK);
                    }

                    paint::text(
                        p,
                        line(CHANGE_INDENT),
                        &style,
                        Color::BLACK,
                        &row.text,
                        Truncate::End,
                    );
                }
                RowKind::Code => {
                    paint::text(
                        p,
                        line(CHANGE_INDENT),
                        &style,
                        QUIET_INK,
                        &row.text,
                        Truncate::End,
                    );
                }
            }
        }
    }

    /// Posts [`UndoClicked`] for a click on a turn's or a call's **Undo**, and
    /// [`ChangeToggled`] for a click on a change.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Where the click lands, and where the post goes.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a click that asked for something.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let Event::PointerPressed {
            button: MouseButton::Left,
            position,
            ..
        } = event
        else {
            return Propagation::Continue;
        };
        let origin = ctx.origin();

        match self.hit(position.x - origin.x, position.y - origin.y) {
            Some(Ok(undo)) => ctx.post(EventTarget::ApplicationOnly, undo),
            Some(Err(toggle)) => ctx.post(EventTarget::ApplicationOnly, toggle),
            None => return Propagation::Continue,
        }

        Propagation::Stop
    }
}

/// Adds a line of text to a panel.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `root` - The panel.
/// * `text` - What it says.
/// * `font` - Its font.
/// * `color` - Its color.
///
/// # Returns
///
/// Its ID.
pub(super) fn add_text<S: 'static>(
    engine: &mut Engine<S>,
    root: WidgetId,
    text: &str,
    font: Font,
    color: Color,
) -> WidgetId {
    engine.add_child_widget(root, Text::new(text).font(font).font_color(color))
}

/// Adds a hidden, floating white panel to the window.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// Its ID.
fn add_panel<S: 'static>(engine: &mut Engine<S>) -> WidgetId {
    let mut panel = Panel::new();

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);
    panel.set_layout_params(LayoutParams {
        stretch: FLOATING,
        ..panel.layout_params()
    });
    engine.add_widget(panel)
}

/// Builds the panel and the banner, hidden, as children of the window's root, floating so the
/// window's column leaves them where [`show`] puts them.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// Their IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> AssistantPanelIds {
    let root = add_panel(engine);
    let caption = add_text(
        engine,
        root,
        CAPTION,
        Font::default().with_size(12),
        QUIET_INK,
    );
    let close = engine.add_child_widget(root, Button::new("×"));
    let client = add_text(
        engine,
        root,
        "",
        Font::default().with_size(TITLE_SIZE),
        Color::BLACK,
    );
    let policy = add_text(engine, root, "", Font::default().with_size(12), QUIET_INK);
    let list = engine.add_child_widget(root, ActivityList::new());
    let review = engine.add_child_widget(root, CheckBox::new(REVIEW_LABEL));
    let stop = engine.add_child_widget(root, Button::new("Stop"));

    let banner = add_panel(engine);
    let banner_text = add_text(engine, banner, "", Font::default(), Color::BLACK);
    let apply = engine.add_child_widget(banner, Button::new("Apply"));
    let discard = engine.add_child_widget(banner, Button::new("Discard"));

    AssistantPanelIds {
        root,
        caption,
        close,
        client,
        policy,
        list,
        review,
        stop,
        banner,
        banner_text,
        apply,
        discard,
    }
}

/// Moves and sizes a widget.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The widget.
/// * `bounds` - Where it goes, relative to its parent.
pub(super) fn place(cache: &mut WidgetCache, id: WidgetId, bounds: Rect) {
    if let Some(widget) = cache.get_mut(id) {
        if widget.get_origin() != point(bounds.x, bounds.y) {
            widget.set_origin(point(bounds.x, bounds.y));
        }

        if widget.get_size() != size(bounds.w, bounds.h) {
            widget.set_size(size(bounds.w, bounds.h));
        }
    }
}

/// Shows or hides a widget, when it is not so already.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The widget.
/// * `hidden` - `true` to hide it.
pub(super) fn set_hidden(cache: &mut WidgetCache, id: WidgetId, hidden: bool) {
    if let Some(widget) = cache.get_mut(id)
        && widget.is_hidden() != hidden
    {
        widget.set_hidden(hidden);
    }
}

/// Changes a line of text, when it says something else.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The text.
/// * `text` - What it says.
pub(super) fn set_text(cache: &mut WidgetCache, id: WidgetId, text: &str) {
    if let Some(label) = cache.get_as_mut::<Text>(id)
        && label.get_text() != text
    {
        label.set_text(text.to_string());
    }
}

/// Returns what the banner says.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The text, such as `The assistant proposes 1 change to ContactDialog.`
pub fn banner_text(state: &ChassisState) -> String {
    let count = state.assistant.review.count();
    let noun = if count == 1 { "change" } else { "changes" };

    match &state.status.form {
        Some(form) => format!("The assistant proposes {count} {noun} to {}.", form.name),
        None => format!("The assistant proposes {count} {noun}."),
    }
}

/// Brings the panel, the banner, and the canvas's outlines up to date with the state: places
/// the panel down the right of the workspace and the banner over the top of the Designer, and
/// fills them in.  The [chat](chat::show) follows too.  Call it after anything they show has
/// changed.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show(cache: &mut WidgetCache, state: &ChassisState) {
    let ids = state.ids.assistant;
    let open = state.assistant.panel_open;

    set_hidden(cache, ids.root, !open);

    if let Some(area) = cache.visible_rect(state.ids.workspace.split) {
        let width = PANEL_W.min(area.w);
        let height = area.h;
        let inner = width.saturating_sub(2 * INSET as u32);
        let bottom = height as i32 - INSET;

        place(
            cache,
            ids.root,
            Rect::new(area.x + (area.w - width) as i32, area.y, width, height),
        );
        place(cache, ids.caption, Rect::new(INSET, 10, inner, 18));
        place(cache, ids.close, Rect::new(width as i32 - 38, 8, 24, 22));
        place(cache, ids.client, Rect::new(INSET, 34, inner, 28));
        place(
            cache,
            ids.stop,
            Rect::new(INSET, bottom - BUTTON.1 as i32, BUTTON.0, BUTTON.1),
        );
        place(
            cache,
            ids.review,
            Rect::new(INSET, bottom - BUTTON.1 as i32 - 40, inner, 24),
        );

        place(cache, ids.policy, Rect::new(INSET, 62, inner, 18));

        let list_top = 88;
        let list_bottom = bottom - BUTTON.1 as i32 - 52;

        place(
            cache,
            ids.list,
            Rect::new(0, list_top, width, (list_bottom - list_top).max(0) as u32),
        );
    }

    let client = match state.assistant.activity.client() {
        Some("") => "MCP client",
        Some(client) => client,
        None if state.assistant.chat.is_on() => "Built in",
        None => "Not connected",
    };

    let policy = policy::of(state);

    set_text(cache, ids.client, client);
    set_text(cache, ids.policy, &policy.summary());

    if let Some(list) = cache.get_as_mut::<ActivityList>(ids.list) {
        list.set_rows(rows(
            &state.assistant.activity,
            &state.assistant.review,
            policy.keep_log != KeepLog::Off,
        ));
    }

    let reviews = policy.review_changes != ReviewChanges::Off;

    if let Some(check) = cache.get_as_mut::<CheckBox>(ids.review)
        && check.is_checked() != reviews
    {
        check.set_checked(reviews);
    }

    if let Some(stop) = cache.get_mut(ids.stop) {
        let enabled = state.assistant.activity.can_stop();

        if stop.is_enabled() != enabled {
            stop.set_enabled(enabled);
        }
    }

    // The banner sits over the Designer, so it shows only while the Designer does.
    let canvas = cache
        .visible_rect(state.ids.surface.canvas)
        .filter(|_| state.assistant.review.is_pending());

    set_hidden(cache, ids.banner, canvas.is_none());

    if let Some(canvas) = canvas {
        let right = canvas.w as i32 - INSET;
        let y = (BANNER_H - BUTTON.1) as i32 / 2;
        let discard = Rect::new(right - BUTTON.0 as i32, y, BUTTON.0, BUTTON.1);
        let apply = Rect::new(discard.x - 8 - BUTTON.0 as i32, y, BUTTON.0, BUTTON.1);

        place(
            cache,
            ids.banner,
            Rect::new(canvas.x, canvas.y, canvas.w, BANNER_H),
        );
        place(
            cache,
            ids.banner_text,
            Rect::new(INSET, y, (apply.x - 2 * INSET).max(0) as u32, BUTTON.1),
        );
        place(cache, ids.apply, default_button_bounds(apply));
        place(cache, ids.discard, discard);
        set_text(cache, ids.banner_text, &banner_text(state));
    }

    review::show_outlines(cache, state);
    chat::show(cache, state);
}

/// Opens the panel.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    state.assistant.panel_open = true;
    show(ui.widgets(), state);
}

/// Brings the panel and the status bar up to date after the activity or the review changed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn refresh(state: &ChassisState, ui: &mut Ui<ChassisState>) {
    show(ui.widgets(), state);
    app::refresh_status(ui.widgets(), state);
}

/// Returns the status bar field that holds **Assistant connected**, or **Assistant: built in**,
/// while a client is connected or the [chat] is on, and the policy shows the indicator.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// The field's ID; `None` while there is no assistant, or the indicator is off.
pub fn indicator(cache: &WidgetCache, state: &ChassisState) -> Option<WidgetId> {
    let present = state.assistant.activity.client().is_some() || state.assistant.chat.is_on();

    if !present || !policy::of(state).show_indicator {
        return None;
    }

    cache
        .get_as::<StatusBar>(state.ids.status_bar)
        .and_then(|bar| bar.fields().get(STATUS_FIELDS - 1).copied())
}

/// Turns review on or off, as the panel's check box does.  Turning it off asks first, and says
/// what becomes possible.  While the open project's rules need review it stays on, and the
/// status bar says so.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `on` - `true` to review every change.
fn set_review(state: &mut ChassisState, ui: &mut Ui<ChassisState>, on: bool) {
    /// Keeps the choice and shows what the policy is then.
    fn choose(state: &mut ChassisState, ui: &mut Ui<ChassisState>, choice: ReviewChanges) {
        state.settings.assistant.review_changes = choice;

        if policy::of(state).review_changes != choice {
            state.message = format!("This project's {} needs review", policy::RULES_FILE);
        }

        // Saving never stops Chassis; the choice still holds until Chassis closes.
        let _ = state.settings.save();
        refresh(state, ui);
    }

    if on {
        choose(state, ui, ReviewChanges::On);
        return;
    }

    let lowered = AssistantSettings {
        review_changes: ReviewChanges::Off,
        ..state.settings.assistant.clone()
    };

    super::ask_dialog::open(
        state,
        ui,
        Protection::Review.question(&lowered),
        |state, ui, go_on| {
            if go_on {
                choose(state, ui, ReviewChanges::Off);
            }

            show(ui.widgets(), state);
        },
    );
}

/// Connects the panel: clicking the status bar's indicator opens it, `×` closes it, the check
/// box turns review mode on and off (and saves the choice), **Stop** stops the turn, the list's
/// clicks undo a turn or a call or tick a change, and the banner's buttons apply or discard.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The panel's and the banner's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: AssistantPanelIds) {
    engine.on_click(ids.close, |state: &mut ChassisState, ui| {
        state.assistant.panel_open = false;
        show(ui.widgets(), state);
    });
    engine.on_toggle(ids.review, set_review);
    engine.on_click(ids.stop, |state: &mut ChassisState, ui| {
        state.assistant.activity.stop();
        chat::stop(state, ui);
        state.message = "Stopped:the assistant's further changes are refused".into();
        refresh(state, ui);
    });
    engine.on_click(ids.apply, |state: &mut ChassisState, ui| {
        review::apply(state, ui);
        refresh(state, ui);
    });
    engine.on_click(ids.discard, |state: &mut ChassisState, ui| {
        review::discard(state, ui);
        refresh(state, ui);
    });
    engine.on_custom::<UndoClicked, _>(|state: &mut ChassisState, ui, _source, click| {
        if activity::undo(state, ui, click.turn, click.call) > 0 {
            app::refresh(ui, state);
        }

        refresh(state, ui);
    });
    engine.on_custom::<ChangeToggled, _>(|state: &mut ChassisState, ui, _source, click| {
        state.assistant.review.toggle(click.change);
        refresh(state, ui);
    });
    engine.add_event_filter(
        FilterTarget::Subtree(ROOT_WIDGET_ID),
        |state: &mut ChassisState, ui, event| {
            if let Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } = event
                && let Some(field) = indicator(ui.widgets(), state)
                && ui
                    .widgets()
                    .visible_rect(field)
                    .is_some_and(|rect| rect.contains(position.x, position.y))
            {
                open(state, ui);
                return Propagation::Stop;
            }

            Propagation::Continue
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(rows: Vec<Row>) -> ActivityList {
        let mut list = ActivityList::new();

        list.set_size(size(PANEL_W, 400));
        list.set_rows(rows);
        list
    }

    #[test]
    fn rows_list_each_turn_and_its_calls() {
        let mut activity = Activity::default();

        activity
            .begin("get_form", &json!({ "name": "ContactDialog" }), false, 200)
            .unwrap();
        activity
            .begin(
                "add_widget",
                &json!({ "request": "add Help", "name": "HelpButton" }),
                true,
                200,
            )
            .unwrap();

        let rows = rows(&activity, &Review::default(), true);

        assert_eq!(
            rows,
            [
                Row {
                    kind: RowKind::Turn {
                        turn: 0,
                        undo: UndoLink::None
                    },
                    text: "Add Help".into()
                },
                Row {
                    kind: RowKind::Call {
                        turn: 0,
                        call: 0,
                        undo: UndoLink::None
                    },
                    text: "get_form  ContactDialog".into()
                },
                Row {
                    kind: RowKind::Call {
                        turn: 0,
                        call: 1,
                        undo: UndoLink::None
                    },
                    text: "add_widget  HelpButton".into()
                },
            ]
        );
    }

    #[test]
    fn a_stopped_turn_says_so() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true, 200)
            .unwrap();
        activity.stop();
        assert_eq!(
            rows(&activity, &Review::default(), true)[0].text,
            "Add Help (stopped)"
        );
        // With the log off, nothing is listed.
        assert!(rows(&activity, &Review::default(), false).is_empty());
    }

    #[test]
    fn code_shows_before_and_after() {
        let rows = code_rows("Before:", "");

        assert_eq!(rows[0].text, "Before: (empty)");

        let rows = code_rows("After:", "ui.close();\n\nlet x = 1;");

        assert_eq!(
            rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
            ["After:", "  ui.close();", "  let x = 1;"]
        );
    }

    #[test]
    fn a_click_on_undo_or_a_check_box_asks_for_it() {
        let list = list(vec![
            Row {
                kind: RowKind::Turn {
                    turn: 0,
                    undo: UndoLink::Available,
                },
                text: "Add Help".into(),
            },
            Row {
                kind: RowKind::Call {
                    turn: 0,
                    call: 0,
                    undo: UndoLink::Available,
                },
                text: "add_widget".into(),
            },
            Row {
                kind: RowKind::Call {
                    turn: 0,
                    call: 1,
                    undo: UndoLink::None,
                },
                text: "get_form".into(),
            },
            Row {
                kind: RowKind::Change {
                    change: 0,
                    checked: true,
                },
                text: "+ Button  HelpButton".into(),
            },
        ]);
        let right = PANEL_W as i32 - 20;

        assert_eq!(
            list.hit(right, 4),
            Some(Ok(UndoClicked {
                turn: 0,
                call: None
            }))
        );
        // The turn's title is not a link.
        assert_eq!(list.hit(20, 4), None);
        assert_eq!(list.hit(20, TURN_H as i32 + 4), None);
        // Each call that changed the project has an Undo of its own.
        assert_eq!(
            list.hit(right, TURN_H as i32 + 4),
            Some(Ok(UndoClicked {
                turn: 0,
                call: Some(0)
            }))
        );
        assert_eq!(list.hit(right, (TURN_H + ROW_H) as i32 + 4), None);
        assert_eq!(
            list.hit(20, (TURN_H + 2 * ROW_H) as i32 + 4),
            Some(Err(ChangeToggled { change: 0 }))
        );
        assert_eq!(list.hit(20, 390), None);
    }

    #[test]
    fn an_undone_turn_has_no_link() {
        let list = list(vec![Row {
            kind: RowKind::Turn {
                turn: 0,
                undo: UndoLink::Undone,
            },
            text: "Add Help".into(),
        }]);

        assert_eq!(list.hit(PANEL_W as i32 - 20, 4), None);
    }

    #[test]
    fn the_newest_rows_stay_in_view() {
        let rows = (0..40)
            .map(|n| Row {
                kind: RowKind::Call {
                    turn: 0,
                    call: n,
                    undo: UndoLink::None,
                },
                text: format!("call {n}"),
            })
            .collect();
        let list = list(rows);
        let shown = list.shown();

        assert_eq!(shown.last().map(|&(index, _)| index), Some(39));
        assert_eq!(shown.first().map(|&(_, top)| top), Some(0));
        assert_eq!(shown.len(), 400 / ROW_H as usize);
    }
}
