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

//! What the pages keep between events: the state a handler needs that no widget holds.

use pushrod::desktop::Tray;
use pushrod::geometry::Rect;
use pushrod::preferences::{Preferences, SystemPreferences};

/// The pages' own state, kept in [`AppState`](crate::app::AppState).
#[derive(Debug, Default)]
pub struct PageData {
    /// System Preferences: what the system reported and what the application followed when the
    /// page was shown, so leaving the page puts both back.
    pub saved_preferences: Option<(SystemPreferences, Preferences)>,
    /// Layers: how many partial redraws were seen, and the area of the last one.
    pub partial_redraws: (usize, Option<Rect>),
    /// Tray Icon: the tray while the page shows it.
    pub tray: Option<Tray>,
    /// Tray Icon: whether the pretend syncing is paused.
    pub tray_paused: bool,
}
