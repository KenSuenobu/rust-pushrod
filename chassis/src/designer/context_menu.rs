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

//! # The widget context menu
//!
//! Right-clicking a widget on the design surface selects it and opens a menu with the widget's
//! events first, then the commands that act on it:
//!
//! ```text
//!   EVENTS
//!   ● Clicked          on_ok_button_clicked      a dot and the handler: it has code
//!     FocusGained                                no dot: choosing it creates the handler
//!     ...
//!   ─────────────
//!   Break on Event ▸                           a check by each event with a breakpoint
//!   Go to Handler in VS Code                   while there is a preferred IDE
//!   ─────────────
//!   Cut  Copy  Delete
//!   ─────────────
//!   Bring to Front  Send to Back
//!   ─────────────
//!   Inspector
//! ```
//!
//! * **Exactly the widget's events** ([`entries`]), from the widget registry's metadata, with the
//!   default event first and the others in the registry's order.
//! * **Dots follow the code file.**  An event has a dot, and shows its handler's name, when the
//!   form's handler file has the handler (or the one an event with the same registration method
//!   shares).
//! * **Choosing an event** runs [`handlers::open`]: the Code tab
//!   shows the handler, which is added first if it is missing.
//! * **It floats.**  The menu opens at the pointer, sized to its items, and moves in if it would
//!   leave the window.  It is [`FLOATING`], so the window's column leaves the menu out and the bars
//!   stay where they are.
//! * **Break on Event** lists the events that have a handler; checking one stops the debugger in
//!   it ([`event_breakpoints`]).  A disabled last line says why the others aren't listed: they
//!   have no handler.  Listing only those keeps the submenu short enough to stay in the window.
//!   It is not offered in a browser.
//! * **Go to Handler in the IDE** ([`open_in_ide::go_to_handler`]) is listed after the events
//!   while there is a preferred IDE, and enabled once the widget has a handler.
//! * **Choosing a command** triggers the command's action, so it behaves as its menu item does.
//!
//! ```mermaid
//! flowchart TD
//!     right[Right-click a widget] --> select[Select it]
//!     select --> entries[entries: events, then commands]
//!     entries --> menu[Open the menu]
//!     menu -->|event| open[handlers::open]
//!     menu -->|command| action[Trigger its action]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};
use pushrod::event::Event;
use pushrod::form::FormFile;
use pushrod::geometry::Point;
use pushrod::layout::LayoutParams;
use pushrod::registry::WidgetRegistry;
use pushrod::widget::Widget;
use pushrod_widgets::menu::{ContextMenus, Menu, MenuItem, shortcut_label};

use super::{breadcrumb, selection, structure};
use crate::app::{self, ChassisState, FLOATING};
use crate::code::handlers;
use crate::codegen::wiring::handler_names;
use crate::commands::Command;
use crate::debug::{Ide, event_breakpoints, open_in_ide};
use crate::web;

/// The commands below the events, in groups.
pub const COMMAND_GROUPS: [&[Command]; 3] = [
    &[Command::Cut, Command::Copy, Command::Delete],
    &[Command::BringToFront, Command::SendToBack],
    &[Command::ToggleInspector],
];

/// The prefix of the action name of an event's item.
const EVENT_PREFIX: &str = "chassis.event:";

/// The prefix of the action name of a command's item.
const COMMAND_PREFIX: &str = "chassis.command:";

/// The prefix of the action name of the item that opens a handler in the IDE, followed by the
/// event's name.
const IDE_PREFIX: &str = "chassis.ide.handler:";

/// The prefix of the action name of the item that turns an event's breakpoint on or off,
/// followed by the event's name.
const BREAK_PREFIX: &str = "chassis.break:";

/// The title of the submenu that sets event breakpoints.
pub const BREAK_TITLE: &str = "Break on Event";

/// The disabled line of the [`BREAK_TITLE`] submenu that says why events without a handler
/// aren't listed.
pub const NO_HANDLER: &str = "Events without a handler can't break";

/// One event line of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventEntry {
    /// The event's name, such as `Clicked`.
    pub event: String,
    /// The handler that has its code, if the handler file has one.
    pub handler: Option<String>,
    /// The widget type's default event.
    pub default: bool,
}

/// Lists a widget's events for the menu: the default event first, then the others as the
/// registry lists them.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `registry` - The widget registry.
/// * `object` - The widget's object number.
/// * `has_handler` - Whether the form's handler file has a function of the given name.
///
/// # Returns
///
/// The events; empty for a widget with no name, whose handlers have none to be named after, or a
/// type the registry does not know.
pub fn entries(
    file: &FormFile,
    registry: &WidgetRegistry,
    object: u32,
    has_handler: &dyn Fn(&str) -> bool,
) -> Vec<EventEntry> {
    let Some(type_name) = file.objects.get(object as usize).map(|o| &o.type_name) else {
        return Vec::new();
    };
    let Some(events) = registry.all_events(type_name) else {
        return Vec::new();
    };
    let names: Vec<_> = handler_names(file, registry)
        .into_iter()
        .filter(|(number, _, _)| *number == object)
        .collect();
    let mut list: Vec<EventEntry> = events
        .iter()
        .map(|info| {
            let own = names.iter().find(|(_, _, w)| w.event == info.name);
            let handler = own.and_then(|(_, name, wiring)| {
                if has_handler(name) {
                    return Some(name.clone());
                }

                // An event with the same registration method shares one handler.
                names
                    .iter()
                    .find(|(_, other, w)| {
                        !wiring.callback.is_empty()
                            && w.callback == wiring.callback
                            && has_handler(other)
                    })
                    .map(|(_, other, _)| other.clone())
            });

            EventEntry {
                event: info.name.to_string(),
                handler,
                default: info.is_default,
            }
        })
        .collect();

    // A stable sort keeps the registry's order among the rest.
    list.sort_by_key(|entry| !entry.default);
    list
}

/// Lists the events of a widget of the open form, with the handlers its code file has.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The events, as [`entries`] lists them; empty without a resource file.
pub(crate) fn entries_of(state: &ChassisState, object: u32) -> Vec<EventEntry> {
    let Some(file) = state.resources.as_ref() else {
        return Vec::new();
    };
    let known = |name: &str| {
        state
            .code
            .buffer()
            .is_some_and(|buffer| buffer.functions.iter().any(|f| f.name == name))
    };

    entries(file, &app::registry(), object, &known)
}

/// Returns the submenu that sets the breakpoints of a widget's events.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `list` - The widget's events.
///
/// # Returns
///
/// The item that opens it.
fn break_item(state: &ChassisState, list: &[EventEntry]) -> MenuItem {
    let mut submenu = Menu::new(BREAK_TITLE);

    for entry in list {
        let Some(handler) = &entry.handler else {
            continue;
        };
        let item = MenuItem::new(entry.event.clone())
            .action_name(format!("{BREAK_PREFIX}{}", entry.event))
            .checkable(event_breakpoints::is_set(state, handler));

        submenu = submenu.item(item);
    }

    if list.iter().any(|entry| entry.handler.is_none()) {
        submenu = submenu.item(MenuItem::new(NO_HANDLER).enabled(false));
    }

    MenuItem::new(BREAK_TITLE).submenu(submenu)
}

/// Builds the menu for a widget.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The menu.
pub fn build(state: &ChassisState, object: u32) -> Menu {
    let context = state.context();
    let mut menu = Menu::new("");

    if state.resources.is_some() {
        let list = entries_of(state, object);

        if !list.is_empty() {
            menu = menu.item(MenuItem::new("EVENTS").enabled(false));
        }

        let ide = state.settings.debugging.preferred;
        // The first event with a handler, the default event first.
        let handled = list
            .iter()
            .find(|entry| entry.handler.is_some())
            .map(|entry| entry.event.clone());
        let offers_ide = !list.is_empty() && ide != Ide::None && !web::BROWSER;
        let breaks = (!list.is_empty() && !web::BROWSER).then(|| break_item(state, &list));

        for entry in list {
            // The dot is the menu's own radio mark, drawn in the gutter, not a font glyph that
            // a font may lack.
            let mut item = MenuItem::new(entry.event.clone())
                .action_name(format!("{EVENT_PREFIX}{}", entry.event));

            if let Some(handler) = &entry.handler {
                item = item.radio(true).shortcut_text(handler.clone());
            }

            menu = menu.item(item);
        }

        if breaks.is_some() || offers_ide {
            menu = menu.separator();
        }

        if let Some(item) = breaks {
            menu = menu.item(item);
        }

        if offers_ide {
            let item = MenuItem::new(format!("Go to Handler in {}", open_in_ide::name(ide)))
                .enabled(handled.is_some())
                .action_name(format!("{IDE_PREFIX}{}", handled.unwrap_or_default()));

            menu = menu.item(item);
        }
    }

    for group in COMMAND_GROUPS {
        menu = menu.separator();

        for &command in group {
            let mut item = MenuItem::new(command.label())
                .enabled(command.applies(&context))
                .action_name(format!("{COMMAND_PREFIX}{}", command.label()));

            if let Some(shortcut) = command.shortcut() {
                item = item.shortcut_text(shortcut_label(&shortcut));
            }

            menu = menu.item(item);
        }
    }

    menu
}

/// Selects the widget under a right click and returns the menu for it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `at` - Where the menu was asked for, in window coordinates.
///
/// # Returns
///
/// The menu; `None` when the point is not over a widget of the open form.
fn request(state: &mut ChassisState, ui: &mut Ui<ChassisState>, at: Point) -> Option<Menu> {
    let form = state.designer.form()?.clone();
    let target = structure::object_at(ui.widgets(), &form, at)?;
    let object = selection::object_of(state.resources.as_ref()?, &form, target)?;

    if !ui.widgets().design_selection().contains(&target) {
        breadcrumb::select(state, ui, target, false);
    }

    app::refresh(ui, state);
    state.context_object = Some(object);

    let mut menu = build(state, object);

    // The menu is added to the window's root; floating keeps the window's column from laying it
    // out as a full-width row, so it stays where it opens.
    menu.set_layout_params(LayoutParams {
        stretch: FLOATING,
        ..LayoutParams::default()
    });
    Some(menu)
}

/// Runs the choice an item stands for.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `item` - The item's ID.
///
/// # Returns
///
/// The item's action name; `None` if it is not one of this menu's.
fn choice(cache: &WidgetCache, item: pushrod::widget::WidgetId) -> Option<String> {
    let name = cache.get_as::<MenuItem>(item)?.get_action_name();

    [EVENT_PREFIX, COMMAND_PREFIX, IDE_PREFIX, BREAK_PREFIX]
        .iter()
        .any(|prefix| name.starts_with(prefix))
        .then_some(name)
}

/// Opens the widget menu on a right click over the design surface and carries out what is
/// chosen in it.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `canvas` - The design surface's canvas, whose descendants are the form's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, canvas: pushrod::widget::WidgetId) {
    engine.on_context_menu(canvas, |state: &mut ChassisState, ui, at| {
        request(state, ui, at)
    });

    engine.on_event(|state: &mut ChassisState, ui, event| {
        // A breakpoint's item has a check mark, so choosing it toggles it.
        let (id, toggled) = match event {
            Event::Clicked { id, .. } => (id, false),
            Event::Toggled { id, .. } => (id, true),
            _ => return,
        };
        let Some(name) = choice(ui.widgets(), *id) else {
            return;
        };

        if toggled && !name.starts_with(BREAK_PREFIX) {
            return;
        }

        if let Some(event_name) = name.strip_prefix(EVENT_PREFIX) {
            if let Some(object) = state.context_object {
                handlers::open(state, ui, object, event_name);
            }
        } else if let Some(event_name) = name.strip_prefix(IDE_PREFIX) {
            if let Some(object) = state.context_object {
                open_in_ide::go_to_handler(state, ui, object, event_name);
            }
        } else if let Some(event_name) = name.strip_prefix(BREAK_PREFIX) {
            if let Some(object) = state.context_object {
                event_breakpoints::toggle_event(state, ui, object, event_name);
            }
        } else if let Some(label) = name.strip_prefix(COMMAND_PREFIX)
            && let Some(command) = Command::ALL.iter().find(|c| c.label() == label)
            && let Some(action) = state.action(*command)
        {
            ui.trigger_action(action);
        }
    });
}
