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

//! # The inspector's Events tab
//!
//! Every event of the selected widget, beside its properties, as in the mockup:
//!
//! ```text
//!   Events (2)                    the tab's label counts the events with code
//!   EVENTS  (dot = has code)
//!   • Clicked      on_ok_clicked      a dot and the handler's name when code exists
//!   • FocusGained  on_ok_focus_gained
//!     FocusLost    add...             "add..." when it does not
//!   ! Changed      on_name_changed   1 error    "!" when the last build found errors in it
//!   • Activated    on_open_activated   show form Settings, modal    a common action Chassis wrote
//!   • Toggled      on_agree_toggled    edited in code               one someone changed since
//! ```
//!
//! * **Breakpoints.**  A row with code has a ring at its left; a click on it turns the event's
//!   [breakpoint](event_breakpoints) on, and the ring becomes a red dot.  A click at the left of
//!   a row without code says why it can't have one.
//! * **The events are the registry's** ([`WidgetRegistry::all_events`]), the information the
//!   context menu lists, so the two agree.
//! * **A click on a row** opens the [Action dialog](super::action_dialog) when an action can
//!   be written for the event: it has no code, an empty handler, or a handler Chassis wrote for
//!   a common action.  Otherwise it runs [`handlers::open`], which opens the handler in the Code
//!   tab.
//! * **Common actions are told apart from code** ([`behaviors::read`]): a handler Chassis
//!   wrote shows its action after its name, and one someone changed shows
//!   [`behaviors::EDITED`].
//! * **Events that share a registration method share a handler**, so `FocusLost` shows the
//!   handler of `FocusGained` when that exists, as [`handlers::open`]
//!   would open it.
//! * **Errors are marked.**  An event whose handler has errors from the last build shows `!`
//!   instead of the dot, and how many errors it has; see the [error
//!   list](crate::build::errors).
//! * **The count follows the code**: it is worked out again whenever the inspector refreshes, so
//!   adding a handler, or deleting one, changes it.
//!
//! ```mermaid
//! flowchart LR
//!     target[InspectorTarget] --> rows[rows: registry events and the file's functions]
//!     rows --> list[Event list: dot, event, handler or add...]
//!     rows --> label[Tab label: Events with the count]
//!     list -->|click a row| choose{Can take an action?}
//!     choose -->|yes| dialog[Action dialog]
//!     choose -->|no| open[handlers::open] --> code[Code tab]
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::event::{Event, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::form::FormFile;
use pushrod::geometry::{Rect, Size, size};
use pushrod::input::MouseButton;
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::{ListModel, ListRow, ListView, RowStyle, VecModel};
use pushrod_widgets::tab_view::TabView;

use super::{InspectorTab, InspectorTarget};
use crate::app::{self, ChassisState};
use crate::assets;
use crate::build::errors::handler_errors;
use crate::code::{handlers, view};
use crate::codegen::wiring::handler_names;
use crate::debug::event_breakpoints;
use crate::inspector::action_dialog;
use crate::inspector::behaviors::{self, HandlerCode};
use crate::project::form_module;
use crate::web;

/// The mark before an event that has code: a bullet, the filled dot that the UI font (Open Sans)
/// has.
pub const DOT: &str = "•";

/// The mark before an event whose handler has errors from the last build.
pub const ERROR_MARK: &str = "!";

/// What a row says for an event with no code.
pub const ADD: &str = "add...";

/// The height the event list is built with, in pixels: the opening window's.  The list makes its
/// row widgets for this height and never adds more, so it must be at least as tall as the page
/// ever needs; the page's layout then sizes it.
const LIST_H: u32 = app::WINDOW_H;

/// The height of the line above the list, in pixels.
pub const HEADER_H: u32 = 30;

/// The width at the left of a row that turns its breakpoint on and off, in pixels: the icon and
/// the space before it.
pub const GUTTER_W: i32 = 20;

/// What a row's icon says about the event's breakpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// The event has a breakpoint: a red dot.
    On,
    /// It can have one: a gray ring.
    Off,
    /// It can't, as it has no code, or there is no debugger: nothing.
    Blank,
}

/// The marks of the rows the list shows, shared with the list, which draws them.
pub type Marks = Rc<RefCell<Vec<Mark>>>;

/// One event of the selected widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRow {
    /// The event's name, such as `Clicked`.
    pub event: String,
    /// The handler's name: the function that exists, or the one a click adds.
    pub handler: String,
    /// Whether the handler exists in the form's code.
    pub has_code: bool,
    /// How many errors the last build found in the handler.
    pub errors: usize,
    /// What the row says after the handler's name: the common action Chassis wrote, or
    /// [`behaviors::EDITED`]; empty for code someone wrote.
    pub note: String,
    /// Whether the Action dialog can write the handler: it has no code, an empty body, or a
    /// common action nobody changed.
    pub takes_action: bool,
}

impl EventRow {
    /// Returns the row's text in the list.
    ///
    /// # Returns
    ///
    /// The dot (or blank space), the event, the handler's name or `add...`, and the note.  A
    /// handler with errors has [`ERROR_MARK`] instead of the dot, and the number of errors after
    /// its name.
    pub fn text(&self) -> String {
        let (mark, handler) = if self.has_code {
            (DOT, self.handler.as_str())
        } else {
            (" ", ADD)
        };
        let mut text = match self.errors {
            0 => format!("{mark}  {}   {handler}", self.event),
            1 => format!("{ERROR_MARK}  {}   {handler}   1 error", self.event),
            n => format!("{ERROR_MARK}  {}   {handler}   {n} errors", self.event),
        };

        if !self.note.is_empty() {
            text.push_str("   ");
            text.push_str(&self.note);
        }

        text
    }
}

/// Lists a widget's events with their handlers.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `registry` - The widget registry that knows each type's events.
/// * `object` - The widget's object number.
/// * `known` - Whether the form's code has a function of a name.
///
/// # Returns
///
/// One row per event, in the registry's order, with no errors; empty when the widget has no name
/// (a handler is named after it) or its type is unknown.
pub fn rows(
    file: &FormFile,
    registry: &WidgetRegistry,
    object: u32,
    known: impl Fn(&str) -> bool,
) -> Vec<EventRow> {
    let names: Vec<_> = handler_names(file, registry)
        .into_iter()
        .filter(|(number, _, _)| *number == object)
        .collect();

    names
        .iter()
        .map(|(_, name, wiring)| {
            // Another event with the same registration method: its handler serves both.
            let shared = names.iter().find(|(_, other, w)| {
                !wiring.callback.is_empty() && w.callback == wiring.callback && known(other)
            });
            let (handler, has_code) = match shared {
                Some(_) if known(name) => (name.clone(), true),
                Some((_, other, _)) => (other.clone(), true),
                None => (name.clone(), false),
            };

            EventRow {
                event: wiring.event.clone(),
                handler,
                has_code,
                errors: 0,
                note: String::new(),
                takes_action: !has_code,
            }
        })
        .collect()
}

/// Counts the events that have code.
///
/// # Arguments
///
/// * `rows` - The widget's events.
///
/// # Returns
///
/// How many have a handler.
pub fn count(rows: &[EventRow]) -> usize {
    rows.iter().filter(|row| row.has_code).count()
}

/// Returns the Events tab's label.
///
/// # Arguments
///
/// * `count` - How many events have code.
///
/// # Returns
///
/// `Events` when none do, otherwise `Events (2)`, for two.
pub fn label(count: usize) -> String {
    match count {
        0 => InspectorTab::Events.title().to_string(),
        n => format!("{} ({n})", InspectorTab::Events.title()),
    }
}

/// Works out the rows the inspector shows for a target.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `target` - What the inspector shows.
///
/// # Returns
///
/// The events of the one widget the target is, with the open form's errors from the last build;
/// empty for anything else.
pub fn rows_for(state: &ChassisState, target: &InspectorTarget) -> Vec<EventRow> {
    let mut rows = code_rows_for(state, target);
    let form = state
        .editor
        .form()
        .and_then(|name| state.resources.as_ref()?.form(name));

    if let Some(form) = form {
        let errors = handler_errors(&state.build.errors, form.id);

        for row in rows.iter_mut().filter(|row| row.has_code) {
            row.errors = errors.get(&row.handler).copied().unwrap_or_default();
        }
    }

    rows
}

/// Works out the rows for a target, without the errors; see [`rows_for`].
///
/// # Arguments
///
/// * `state` - The application state.
/// * `target` - What the inspector shows.
///
/// # Returns
///
/// The rows.
fn code_rows_for(state: &ChassisState, target: &InspectorTarget) -> Vec<EventRow> {
    let (InspectorTarget::Widget(summary)
    | InspectorTarget::HandlerWidget {
        widget: summary, ..
    }) = target
    else {
        return Vec::new();
    };
    let (Some(object), Some(file)) = (summary.object, state.resources.as_ref()) else {
        return Vec::new();
    };
    let Some(buffer) = state.code.buffer() else {
        return rows(file, &app::registry(), object, |_| false);
    };
    let mut rows = rows(file, &app::registry(), object, |name| {
        buffer.functions.iter().any(|f| f.name == name)
    });

    if let Some(form) = state.editor.form() {
        with_code(&mut rows, &buffer.text, &form_module(form));
    }

    rows
}

/// Tells each row with code what its handler holds: a common action Chassis wrote, one someone
/// changed, an empty body, or code.
///
/// # Arguments
///
/// * `rows` - The widget's events.
/// * `source` - The form's code.
/// * `module` - The form's module.
pub fn with_code(rows: &mut [EventRow], source: &str, module: &str) {
    for row in rows.iter_mut().filter(|row| row.has_code) {
        let code = behaviors::read(source, module, &row.handler).unwrap_or(HandlerCode::Code);

        row.note = code.note();
        row.takes_action = code.replaceable();
    }
}

/// Replaces the rows of a list of text and clears its selection, unless it has those rows already.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `list` - A [`ListView`] with a [`VecModel`].
/// * `items` - The rows.
pub(crate) fn set_items(cache: &mut WidgetCache, list: WidgetId, items: Vec<String>) {
    let Some(list) = cache.get_as_mut::<ListView>(list) else {
        return;
    };
    let same = list.model::<VecModel>().is_some_and(|model| {
        model.len() == items.len() && items.iter().enumerate().all(|(i, t)| model.item(i) == *t)
    });

    if same {
        return;
    }

    let changes = list.model_mut::<VecModel>().map(|model| {
        model.reset(items);
        model.take_changes()
    });

    for change in changes.unwrap_or_default() {
        list.apply_change(change);
    }

    list.clear_selection();
}

/// Shows a target's events: the list, and the count on the tab.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
/// * `target` - What the inspector shows.
pub fn show(cache: &mut WidgetCache, state: &ChassisState, target: &InspectorTarget) {
    let rows = rows_for(state, target);
    let items: Vec<String> = rows.iter().map(EventRow::text).collect();
    let ids = &state.ids.inspector;

    let marks: Vec<Mark> = rows.iter().map(|row| mark(state, row)).collect();
    let changed = *state.event_marks.borrow() != marks;

    if changed {
        *state.event_marks.borrow_mut() = marks;
    }

    set_items(cache, ids.event_list, items);

    // The list draws its rows again, with their new icons.
    if changed && let Some(list) = cache.get_as_mut::<ListView>(ids.event_list) {
        list.clear_selection();
    }

    let _ = TabView::set_page_title(
        cache,
        ids.tabs,
        InspectorTab::Events.index(),
        label(count(&rows)),
    );
}

/// Returns the mark of an event's row.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `row` - The event.
///
/// # Returns
///
/// The mark.
pub fn mark(state: &ChassisState, row: &EventRow) -> Mark {
    if !row.has_code || web::BROWSER {
        Mark::Blank
    } else if event_breakpoints::is_set(state, &row.handler) {
        Mark::On
    } else {
        Mark::Off
    }
}

/// The Events page's layout: the line of text on top, and the list under it.
#[derive(Debug)]
pub struct EventsLayout;

impl Layout for EventsLayout {
    /// Measures the page: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The page's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places the text and the list.
    ///
    /// # Arguments
    ///
    /// * `children` - The text, then the list.
    /// * `bounds` - The page's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        (0..children.len())
            .map(|i| match i {
                0 => Rect::new(bounds.x, bounds.y, bounds.w, HEADER_H),
                _ => Rect::new(
                    bounds.x,
                    bounds.y + HEADER_H as i32,
                    bounds.w,
                    bounds.h.saturating_sub(HEADER_H),
                ),
            })
            .collect()
    }
}

/// Adds the event list to the Events page, under its text.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `page` - The Events page.
/// * `marks` - The rows' breakpoint marks, which the list draws.
///
/// # Returns
///
/// The list's ID.
pub fn build<S: 'static>(engine: &mut Engine<S>, page: WidgetId, marks: Marks) -> WidgetId {
    if let Some(page) = engine.widgets().get_mut(page) {
        page.set_layout(Box::new(EventsLayout));
    }

    let on = assets::key("breakpoint_on.png");
    let off = assets::key("breakpoint_off.png");
    let blank = assets::key("breakpoint_blank.png");
    let list = ListView::new(VecModel::default())
        .size(1, LIST_H)
        .row_style(move |row| {
            let icon = match marks.borrow().get(row) {
                Some(Mark::On) => &on,
                Some(Mark::Off) => &off,
                _ => &blank,
            };

            RowStyle::default().with_icon(icon.clone())
        });

    engine.add_child_widget(page, list)
}

/// Makes a click on a row open its handler in the Code tab, and a click at its left turn the
/// event's breakpoint on or off.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `list` - The event list.
pub fn connect(engine: &mut Engine<ChassisState>, list: WidgetId) {
    // A press at a row's left is the breakpoint's, so the list never sees it.
    engine.add_event_filter(
        FilterTarget::Subtree(list),
        move |state: &mut ChassisState, ui, event| {
            let Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } = event
            else {
                return Propagation::Continue;
            };

            if web::BROWSER || position.x >= ui.widgets().absolute_origin(list).x + GUTTER_W {
                return Propagation::Continue;
            }

            let Some(row) = ui.widgets().get_as::<ListRow>(*id).and_then(ListRow::index) else {
                return Propagation::Continue;
            };
            let snapshot = state.properties.snapshot();
            let Some(object) = snapshot.widget.map(|_| snapshot.object) else {
                return Propagation::Continue;
            };

            if let Some(chosen) = rows_for_object(state, object).get(row) {
                let event = chosen.event.clone();

                event_breakpoints::toggle_event(state, ui, object, &event);
            }

            Propagation::Stop
        },
    );

    engine.on_selection_change(list, move |state: &mut ChassisState, ui| {
        let Some(view) = ui.widgets().get_as::<ListView>(list) else {
            return;
        };
        let Some(&row) = view.selected_rows().first() else {
            return;
        };
        let snapshot = state.properties.snapshot();
        let Some(object) = snapshot.widget.map(|_| snapshot.object) else {
            return;
        };
        let target = rows_for_object(state, object);
        let Some(chosen) = target.get(row).cloned() else {
            return;
        };

        if let Some(view) = ui.widgets().get_as_mut::<ListView>(list) {
            view.clear_selection();
        }

        let dialog =
            action_dialog::target_of(state, object, &chosen.event).filter(|_| chosen.takes_action);

        match dialog {
            Some(target) => {
                let current = chosen.has_code.then(|| {
                    let module = form_module(&target.form_name);
                    let source =
                        view::code_of(state, target.form, &target.form_name).unwrap_or_default();

                    behaviors::read(&source, &module, &chosen.handler).unwrap_or(HandlerCode::Code)
                });

                action_dialog::open(state, ui, target, current);
            }
            None => {
                handlers::open(state, ui, object, &chosen.event);
            }
        }
    });
}

/// Lists the events of a widget by its object number.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The rows, as [`rows_for`] lists them for a selected widget.
fn rows_for_object(state: &ChassisState, object: u32) -> Vec<EventRow> {
    let Some(file) = state.resources.as_ref() else {
        return Vec::new();
    };

    let mut rows = rows(file, &app::registry(), object, |name| {
        state
            .code
            .buffer()
            .is_some_and(|buffer| buffer.functions.iter().any(|f| f.name == name))
    });

    if let (Some(buffer), Some(form)) = (state.code.buffer(), state.editor.form()) {
        with_code(&mut rows, &buffer.text, &form_module(form));
    }

    rows
}
