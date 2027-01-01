// Chassis Fast Restart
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

//! # Fast restart: rebuild and return to the same form
//!
//! A change that needs the application's code to change needs a rebuild.  Fast restart makes the
//! rebuild cost only the build: before stopping the application, Chassis asks its devtools agent
//! for a snapshot (`snapshot`): the open forms, the window's position and size, the focused
//! widget, and the values of the named fields.  Once the new build runs and its agent answers,
//! Chassis hands the snapshot to it (`restore`), and the new instance restores what still
//! matches: a form that is gone, a widget that was renamed, or a value the widget refuses is
//! left as the new build made it.
//!
//! ```mermaid
//! sequenceDiagram
//!     participant C as Chassis
//!     participant Old as Running application
//!     participant New as Rebuilt application
//!     C->>Old: snapshot
//!     Old-->>C: forms, window, focus, values
//!     C->>Old: Stop
//!     C->>C: Build and run
//!     New-->>C: connected
//!     C->>New: restore (the snapshot)
//!     New-->>C: what was restored
//! ```
//!
//! The setting **Fast restart** in **Run ▸ Debug Settings…** turns it off, for an application that
//! must start clean.  Without it, or when the application has no agent that knows `snapshot`
//! (an older Pushrod), a rebuild stops the application at once and starts it as it always did.

use crate::app::{self, ChassisState};
use crate::build;
use pushrod::cache::WidgetCache;
use serde_json::Value;

/// What a restore did in the rebuilt application, added up over its windows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Restored {
    /// The forms of the snapshot that the new build has open.
    pub forms: usize,
    /// The values put back into fields.
    pub values: usize,
    /// Whether a window was put back where it was.
    pub window: bool,
    /// Whether the focus went back to the widget that had it.
    pub focus: bool,
}

impl Restored {
    /// Adds up the answers of the windows' `restore` requests.
    ///
    /// # Arguments
    ///
    /// * `answers` - The results of `restore`, one for each window.
    ///
    /// # Returns
    ///
    /// What was restored, in all.
    pub fn of(answers: &[Value]) -> Self {
        let mut total = Self::default();

        for answer in answers {
            total.forms += answer["forms"].as_array().map_or(0, Vec::len);
            total.values += answer["values"]
                .as_u64()
                .and_then(|count| usize::try_from(count).ok())
                .unwrap_or(0);
            total.window |= answer["window"].as_bool().unwrap_or(false);
            total.focus |= answer["focus"].as_bool().unwrap_or(false);
        }

        total
    }

    /// Says what was restored, for the status bar.
    ///
    /// # Returns
    ///
    /// Such as `Restored 1 form, 2 values, window, focus`.
    pub fn describe(&self) -> String {
        let plural = |count: usize, word: &str| {
            format!("{count} {word}{}", if count == 1 { "" } else { "s" })
        };
        let mut parts = vec![plural(self.forms, "form"), plural(self.values, "value")];

        if self.window {
            parts.push("window".to_string());
        }

        if self.focus {
            parts.push("focus".to_string());
        }

        format!("Restored {}", parts.join(", "))
    }
}

/// What a rebuild carries from the application that stops to the one that starts.
#[derive(Debug, Clone, Default)]
pub struct Restart {
    /// A snapshot has been asked of the running application, which stops once it is answered.
    taking: bool,
    /// The snapshot the next application to connect is given.
    snapshot: Option<Value>,
}

impl Restart {
    /// Returns whether a snapshot waits for the next application to connect.
    ///
    /// # Returns
    ///
    /// `true` between the snapshot and the restore.
    pub fn is_waiting(&self) -> bool {
        self.snapshot.is_some()
    }

    /// Forgets a snapshot that was asked for and never answered, because the application ended.
    /// One already taken stays, for the build that is coming.
    ///
    /// # Returns
    ///
    /// What is left to carry.
    pub(crate) fn ended(self) -> Self {
        Self {
            taking: false,
            ..self
        }
    }
}

/// Begins a rebuild's stop: asks the running application for a snapshot, when fast restart is
/// on and its agent is connected.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// `true` if a snapshot was asked: the application stops when it arrives
/// ([`received`]).  `false` if not, and the caller stops the application.
pub(crate) fn begin(state: &mut ChassisState) -> bool {
    if !state.settings.hot_reload.fast_restart || state.live.app().is_none() {
        return false;
    }

    state.hot_reload.restart.taking = true;
    state.live.ask(crate::live::client::Request::Snapshot);
    true
}

/// Takes the agent's answer to a snapshot, and stops the application it is about.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `outcome` - The snapshot, or why the agent gave none.  Without one the application
///   restarts as it always did.
pub(crate) fn received(state: &mut ChassisState, outcome: &Result<Value, String>) {
    if !std::mem::take(&mut state.hot_reload.restart.taking) {
        return;
    }

    if let Ok(snapshot) = outcome {
        state.hot_reload.restart.snapshot = Some(snapshot.clone());
    }

    build::stop(state);
}

/// Gives the snapshot to the application that has just connected, if one waits.
///
/// # Arguments
///
/// * `state` - The application state.
pub(crate) fn connected(state: &mut ChassisState) {
    if let Some(snapshot) = state.hot_reload.restart.snapshot.take() {
        state
            .live
            .ask(crate::live::client::Request::Restore(snapshot));
    }
}

/// Says in the status bar what the rebuilt application restored.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `outcome` - What it restored, or why it refused.
pub(crate) fn restored(
    state: &mut ChassisState,
    cache: &mut WidgetCache,
    outcome: &Result<Restored, String>,
) {
    state.message = match outcome {
        Ok(restored) => restored.describe(),
        Err(reason) => format!("Fast restart failed: {reason}"),
    };
    app::refresh_status(cache, state);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_answers_of_the_windows_add_up() {
        let restored = Restored::of(&[
            json!({ "forms": ["Main"], "values": 2, "window": true, "focus": false }),
            json!({ "forms": [], "values": 1, "window": false, "focus": true }),
        ]);

        assert_eq!(
            restored,
            Restored {
                forms: 1,
                values: 3,
                window: true,
                focus: true
            }
        );
    }

    #[test]
    fn what_was_restored_is_said_in_words() {
        let restored = Restored {
            forms: 1,
            values: 2,
            window: true,
            focus: true,
        };

        assert_eq!(
            restored.describe(),
            "Restored 1 form, 2 values, window, focus"
        );
        assert_eq!(Restored::default().describe(), "Restored 0 forms, 0 values");
    }
}
