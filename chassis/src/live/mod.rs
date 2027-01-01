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

//! # The live inspector
//!
//! While an application Chassis started with **Run** is running, the project drawer has a **Live**
//! tab: the application's widgets as they are now, by the names the form file gives them.
//! Selecting one shows its values and events in the inspector drawer, where a change goes to the
//! running application at once.
//!
//! ```text
//!   Project drawer                      Inspector drawer
//!   ┌ PROJECT        contacts.prsc ┐    ┌ OkButton (live)                  ┐
//!   │ [Resources|Live]             │    │ Button · ID 7 · window 1         │
//!   │ contacts, pid 4120    [Pick] │    │ • live: only in the running …    │
//!   │ ▼ RootWidget                 │    │ • text        Send               │
//!   │   ▼ ContactDialog (Panel)    │    │   width       90                 │
//!   │       OkButton (Button)      │    │ [Apply to form]                  │
//!   └──────────────────────────────┘    │ EVENTS        [Filter          ] │
//!                                       │ Clicked { id: 7, … }             │
//!                                       └──────────────────────────────────┘
//! ```
//!
//! * **The tree** follows the application: a widget it adds or removes appears or goes within
//!   [`client::POLL`].
//! * **Pick Widget** (**Ctrl+Shift+C**) lets the person click a widget in the application, which
//!   outlines the one under the pointer; the click selects it here and does nothing there.
//! * **A live edit** is marked with [`inspector::MARK`].  **Apply to form** copies the marked
//!   values into the form file as one undo step ([`apply`](mod@apply)).
//!
//! | Module | What it does |
//! |---|---|
//! | [`protocol`] | reads what the agent says |
//! | [`client`] | the worker thread that talks to the agent |
//! | [`pane`] | the Live tab |
//! | [`inspector`] | the live values and the event log |
//! | [`performance`] | the Performance panel: frame times, repaints, and texture memory |
//! | [`apply`](mod@apply) | **Apply to form** |
//! | [`hot_reload`] | saving to the running application |
//!
//! ```mermaid
//! flowchart LR
//!     run[Run: the application starts] --> started --> client[Worker thread]
//!     client <-->|JSON lines| agent[Devtools agent]
//!     client -->|LiveMessage| handle
//!     handle --> pane[Live tab] & inspector[Live inspector]
//!     pane & inspector -->|Request| client
//!     inspector -->|Apply to form| undo[Undo stack, form file]
//! ```

pub mod apply;
pub mod client;
pub mod hot_reload;
pub mod inspector;
pub mod pane;
pub mod performance;
pub mod protocol;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Instant;

use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};

use crate::app::{self, ChassisState};
use client::{Link, LiveEvent, LiveMessage, Request};
use inspector::LiveValues;
use performance::Performance;
use protocol::{LiveNode, LiveWindow, Target};

/// The most events the log keeps.
pub const LOG_LINES: usize = 1000;

/// The running application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveApp {
    /// Its package's name.
    pub name: String,
    /// Its process ID.
    pub pid: u32,
    /// The project it was built from; its values are only applied to that project's forms.
    pub root: PathBuf,
}

/// What the Live tab and the live inspector show.
#[derive(Debug, Clone, Default)]
pub struct LiveState {
    /// The run, so what an earlier one still posts is passed over.
    session: u64,
    /// The worker that talks to the application; `None` when none runs.
    link: Option<Link>,
    /// The application; `None` when none runs.
    app: Option<LiveApp>,
    /// Its agent has answered.
    connected: bool,
    /// The Live tab shows.
    showing: bool,
    /// A pick is under way in the application.
    picking: bool,
    /// The application's widgets.
    windows: Vec<LiveWindow>,
    /// The selected widget.
    selected: Option<Target>,
    /// The selected widget's values, shared with the property grid.
    pub values: LiveValues,
    /// The selected widget's events, oldest first.
    log: VecDeque<String>,
    /// What the shown events contain, in any case; empty shows them all.
    filter: String,
    /// What the Performance panel shows.
    pub performance: Performance,
}

impl LiveState {
    /// Returns the application whose agent has answered.
    ///
    /// # Returns
    ///
    /// The application; `None` while there is nothing to inspect.
    pub fn app(&self) -> Option<&LiveApp> {
        self.app.as_ref().filter(|_| self.connected)
    }

    /// Returns whether the Live tab shows.
    ///
    /// # Returns
    ///
    /// `true` while it does, instead of the project's resources.
    pub fn is_showing(&self) -> bool {
        self.showing
    }

    /// Returns whether the person is picking a widget in the application.
    ///
    /// # Returns
    ///
    /// `true` from **Pick Widget** until one is picked, or it is cancelled.
    pub fn is_picking(&self) -> bool {
        self.picking
    }

    /// Returns whether the live inspector takes the inspector drawer.
    ///
    /// # Returns
    ///
    /// `true` while the Live tab shows and a widget is selected in it.
    pub fn is_inspecting(&self) -> bool {
        self.showing && self.selected.is_some()
    }

    /// Returns the application's widgets.
    ///
    /// # Returns
    ///
    /// One tree per window.
    pub fn windows(&self) -> &[LiveWindow] {
        &self.windows
    }

    /// Returns the selected widget.
    ///
    /// # Returns
    ///
    /// The widget; `None` when none is selected.
    pub fn selected(&self) -> Option<Target> {
        self.selected
    }

    /// Finds a widget of the application.
    ///
    /// # Arguments
    ///
    /// * `target` - The widget.
    ///
    /// # Returns
    ///
    /// The widget; `None` when the application no longer has it.
    pub fn node(&self, target: Target) -> Option<&LiveNode> {
        self.windows
            .iter()
            .find(|window| window.id == target.window)?
            .node(target.widget)
    }

    /// Returns the selected widget's events that the filter lets through.
    ///
    /// # Returns
    ///
    /// The events, oldest first.
    pub fn shown_events(&self) -> impl Iterator<Item = &str> {
        self.log
            .iter()
            .map(String::as_str)
            .filter(|event| passes(event, &self.filter))
    }

    /// Asks something of the application, if one runs.
    ///
    /// # Arguments
    ///
    /// * `request` - What to ask.
    pub(crate) fn ask(&self, request: Request) {
        if let Some(link) = &self.link {
            link.ask(request);
        }
    }
}

/// Returns whether an event passes the filter.
///
/// # Arguments
///
/// * `event` - The event's text.
/// * `filter` - What the person typed.
///
/// # Returns
///
/// `true` if the event has every word of the filter in it, in any case.
fn passes(event: &str, filter: &str) -> bool {
    let event = event.to_lowercase();

    filter
        .to_lowercase()
        .split_whitespace()
        .all(|word| event.contains(word))
}

/// Starts looking for the agent of the application that has just started.  The Live tab appears
/// once the agent answers; until then, and for an application without one, nothing changes.
///
/// # Arguments
///
/// * `state` - The application state; its project is the one that runs.
/// * `program` - The application's program file.
/// * `pid` - Its process ID.
pub fn started(state: &mut ChassisState, program: &Path, pid: u32) {
    let Some(project) = &state.project else {
        return;
    };
    let app = LiveApp {
        name: project.package().name.clone(),
        pid,
        root: project.root().to_path_buf(),
    };
    let session = state.live.session + 1;

    // Without a worker the application runs all the same, only without a Live tab.
    if let Ok(link) = Link::start(state.build.sender(), session, program, pid) {
        state.live = LiveState {
            session,
            link: Some(link),
            app: Some(app),
            values: state.live.values.clone(),
            filter: std::mem::take(&mut state.live.filter),
            ..LiveState::default()
        };
        state.live.values.clear();
        hot_reload::started(state);
    }
}

/// Lets go of the application, which has ended: the Live tab goes, and the drawers show the
/// project again.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn ended(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(link) = state.live.link.take() else {
        return;
    };

    link.stop();
    hot_reload::ended(state);
    state.live = LiveState {
        // What the worker still posts belongs to no run.
        session: state.live.session + 1,
        values: state.live.values.clone(),
        filter: std::mem::take(&mut state.live.filter),
        ..LiveState::default()
    };
    state.live.values.clear();
    pane::show_tree(ui.widgets(), state);
    inspector::show_log(ui.widgets(), state);
    show(ui.widgets(), state);
    app::refresh(ui, state);
}

/// Applies what the worker says.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `message` - What it says.
pub fn handle(state: &mut ChassisState, ui: &mut Ui<ChassisState>, message: &LiveMessage) {
    if message.session != state.live.session {
        return;
    }

    match &message.event {
        LiveEvent::Connected => {
            state.live.connected = true;
            crate::build::restart::connected(state);
            show(ui.widgets(), state);
            app::refresh(ui, state);
        }
        LiveEvent::Tree(windows) => receive_tree(state, ui, windows),
        LiveEvent::Properties(target, properties) => {
            if state.live.selected == Some(*target) {
                state.live.values.receive(properties);
                inspector::refresh(ui.widgets(), state);
            }
        }
        LiveEvent::Answered {
            target,
            name,
            refused,
        } => {
            state.live.values.answered(*target, name, refused.is_some());

            if let Some(reason) = refused {
                say(state, ui, format!("{name} was not changed: {reason}"));
            }
        }
        LiveEvent::Picked(picked) => {
            state.live.picking = false;

            match picked {
                Some(target) => {
                    select(state, ui, Some(*target));

                    if let Some(label) = state.live.node(*target).map(LiveNode::label) {
                        say(state, ui, format!("Picked {label}"));
                    }
                }
                None => say(state, ui, "Nothing was picked".to_string()),
            }
        }
        LiveEvent::PickRefused(reason) => {
            state.live.picking = false;
            say(state, ui, format!("Pick Widget: {reason}"));
        }
        LiveEvent::Stats(windows) => {
            if state.live.performance.is_showing() {
                state.live.performance.receive(windows, Instant::now());
                performance::show(ui.widgets(), &state.ids.performance, &state.live);
                performance::show_hot(ui.widgets(), state);
            }
        }
        LiveEvent::OverlayRefused(reason) => {
            state.live.performance.refuse_overlay();
            performance::show(ui.widgets(), &state.ids.performance, &state.live);
            say(state, ui, format!("Flash Repaints: {reason}"));
        }
        LiveEvent::Events(target, events) => {
            if state.live.selected == Some(*target) {
                receive_events(state, ui, events);
            }
        }
        LiveEvent::Reloaded(outcome) => hot_reload::receive(state, ui.widgets(), outcome),
        LiveEvent::Snapshot(outcome) => crate::build::restart::received(state, outcome),
        LiveEvent::Restored(outcome) => {
            crate::build::restart::restored(state, ui.widgets(), outcome)
        }
        LiveEvent::Closed => ended(state, ui),
    }
}

/// Shows the application's widgets as they are now.  A selected widget it no longer has is no
/// longer selected, and what was edited on widgets that are gone is forgotten.
fn receive_tree(state: &mut ChassisState, ui: &mut Ui<ChassisState>, windows: &[LiveWindow]) {
    let selected = state
        .live
        .selected
        .map(|target| (target, state.live.node(target).map(LiveNode::label)));

    state.live.windows = windows.to_vec();

    let live = &state.live;

    live.values.keep(|target| live.node(target).is_some());
    pane::show_tree(ui.widgets(), state);

    if let Some((target, label)) = selected
        && state.live.node(target).is_none()
    {
        select(state, ui, None);
        say(
            state,
            ui,
            format!("{} was removed", label.unwrap_or_default()),
        );
    } else {
        // Its name may have changed.
        show(ui.widgets(), state);
    }
}

/// Adds events of the selected widget to the log.
fn receive_events(state: &mut ChassisState, ui: &mut Ui<ChassisState>, events: &[String]) {
    let live = &mut state.live;

    live.log.extend(events.iter().cloned());

    while live.log.len() > LOG_LINES {
        live.log.pop_front();
    }

    let shown = events.iter().filter(|event| passes(event, &live.filter));

    inspector::append(ui.widgets(), &state.ids.inspector.live, shown);
}

/// Shows a message in the status bar.
fn say(state: &mut ChassisState, ui: &mut Ui<ChassisState>, message: String) {
    state.message = message;
    app::refresh_status(ui.widgets(), state);
}

/// Shows the Live tab, or the project's resources.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `live` - `true` for the Live tab, which only shows while an application is connected.
pub fn show_tab(state: &mut ChassisState, ui: &mut Ui<ChassisState>, live: bool) {
    let live = live && state.live.app().is_some();

    if state.live.showing != live {
        state.live.showing = live;
        state.live.picking &= live;
        state.live.ask(Request::Watch(live));
    }

    show(ui.widgets(), state);
}

/// Runs **Pick Widget**: the next click in the application selects the widget it is on, in the
/// Live tab.  Run again before that, it stops picking.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn pick(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(name) = state.live.app().map(|app| app.name.clone()) else {
        return;
    };

    show_tab(state, ui, true);
    state.live.picking = !state.live.picking;
    state.live.ask(Request::Pick(state.live.picking));

    let message = if state.live.picking {
        format!("Click a widget in {name} to select it here; Escape cancels")
    } else {
        String::new()
    };

    say(state, ui, message);
}

/// Selects a widget of the application: the Live tab's tree, the live inspector, and the outline
/// in the application follow.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `target` - The widget; `None` selects nothing.
pub fn select(state: &mut ChassisState, ui: &mut Ui<ChassisState>, target: Option<Target>) {
    let target = target.filter(|&target| state.live.node(target).is_some());

    if state.live.selected != target {
        let type_name = target
            .and_then(|target| state.live.node(target))
            .map(|node| node.type_name.clone())
            .unwrap_or_default();

        state.live.selected = target;
        state.live.log.clear();
        state.live.values.select(target, type_name);
        state.live.ask(Request::Select(target));
        inspector::reset(ui.widgets(), state);
        inspector::show_log(ui.widgets(), state);
    }

    show(ui.widgets(), state);
}

/// Brings the Live tab and the live inspector up to date with the state.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show(cache: &mut WidgetCache, state: &ChassisState) {
    pane::show(cache, state);
    performance::show(cache, &state.ids.performance, &state.live);
    inspector::show(cache, state);
    // It decides which of the inspector drawer's contents shows.
    crate::assistant::chat::show(cache, state);
}

/// Connects the worker's messages, the Live tab, and the live inspector to the window.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `state` - The application state, for the widgets' IDs.
pub fn connect(engine: &mut Engine<ChassisState>, state: &ChassisState) {
    engine.on_custom::<LiveMessage, _>(|state, ui, _, message| handle(state, ui, message));
    pane::connect(engine, &state.ids.project_drawer);
    inspector::connect(engine, &state.ids.inspector.live);
    performance::connect(engine, state.ids.performance);
    hot_reload::connect(engine);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_matches_every_word_in_any_case() {
        let event = "Clicked { id: 3, button: Left }";

        assert!(passes(event, ""));
        assert!(passes(event, "clicked LEFT"));
        assert!(!passes(event, "clicked right"));
    }
}
