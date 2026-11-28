// Pushrod Extra Showcase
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

//! The Pushrod Extra Showcase: an interactive demo of every widget in `pushrod-extra-widgets`.
//!
//! Run it with `cargo run -p pushrod-extra-showcase`.  It uses the Pushrod Showcase's shell
//! (`pushrod_showcase::shell::build_with`): a searchable page list on the left, the selected
//! page on the right with its title and description, the event log under it, the property panel
//! at the far right, and a **Source** button that shows the page's `build` function.
//!
//! To add a page for a new extra widget, implement `pushrod_showcase::page::Page` (group
//! `Group::Extra`) in a new file under `pages/` and add one line to [`pages::register_all`].
//! The completeness test fails while a widget `pushrod_extra_widgets::register` adds has no page.

#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod pages;

use std::path::PathBuf;

use pushrod::engine::Engine;
use pushrod_extra_widgets::popover::{PopoverCloseReason, PopoverClosed, PopoverOpened};
use pushrod_showcase::event_log::{self, Described};
use pushrod_showcase::registry::Registry;
use pushrod_showcase::shell::{self, ShowcaseState};

/// The window's title.
pub const TITLE: &str = "Pushrod Extra Showcase";

/// Builds the extra showcase: the showcase shell listing the extra widget pages, with the extra
/// widgets registered and their events shown in the event log.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
/// * `settings_path` - Where the last page is remembered; `None` to not remember it.
///
/// # Returns
///
/// The application state to run the engine with.
pub fn build(engine: &mut Engine<ShowcaseState>, settings_path: Option<PathBuf>) -> ShowcaseState {
    let mut registry = Registry::new();

    pages::register_all(&mut registry);

    let widgets = engine.widget_registry();

    pushrod_widgets::register(widgets);
    pushrod_extra_widgets::register(widgets);

    let state = shell::build_with(engine, settings_path, registry);

    // Extra widgets report through custom events, which the shell's log does not know about.
    engine.on_custom::<PopoverOpened, _>(|state, ui, _source, opened| {
        event_log::record(state, ui, logged("PopoverOpened", opened.id, None), false);
    });
    engine.on_custom::<PopoverClosed, _>(|state, ui, _source, closed| {
        event_log::record(
            state,
            ui,
            logged("PopoverClosed", closed.id, Some(closed.reason)),
            false,
        );
    });

    state
}

/// Describes a popover event for the event log.
///
/// # Arguments
///
/// * `kind` - The event's name.
/// * `id` - The popover.
/// * `reason` - Why it closed, for `PopoverClosed`.
///
/// # Returns
///
/// The log entry.
fn logged(
    kind: &str,
    id: pushrod::widget::WidgetId,
    reason: Option<PopoverCloseReason>,
) -> Described {
    Described {
        kind: kind.to_string(),
        ids: vec![id],
        payload: reason.map_or_else(String::new, |r| format!("reason: {r:?}")),
    }
}
