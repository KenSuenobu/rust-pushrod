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

//! Following the operating system's display preferences.
//!
//! ```text
//! reading ──> set_system_preferences ──> changed? ── no ──> nothing
//!                                           │
//!                                           yes ──> apply the followed ones ──> PreferencesChanged
//!                                                    ├─ high contrast: mark every Widget, repaint
//!                                                    ├─ text scale: lay out again, repaint
//!                                                    └─ reduced motion: set_reduced_motion
//! ```

use super::WidgetCache;
use crate::event::{EngineEvent, Event};
use crate::preferences::{DEFAULT_TEXT_SCALE, PaintAdjust, Preferences, SystemPreferences};

/// The preferences the application follows, the last reading, and what is applied.
#[derive(Debug, Default)]
pub(super) struct PreferenceState {
    /// The preferences the application follows.
    followed: Preferences,
    /// The last reading.
    system: SystemPreferences,
    /// What painting is adjusted for: high contrast and the text scale, as applied.
    applied: PaintAdjust,
}

impl WidgetCache {
    /// Returns the operating system's display preferences, as last read.  See
    /// [`Engine::system_preferences`](crate::engine::Engine::system_preferences).
    ///
    /// # Returns
    ///
    /// The last reading; the defaults until one arrives.
    pub fn system_preferences(&self) -> SystemPreferences {
        self.preferences.system
    }

    /// Returns the preferences the application follows.  See
    /// [`Engine::follow_preferences`](crate::engine::Engine::follow_preferences).
    ///
    /// # Returns
    ///
    /// The followed preferences; [`Preferences::all`] by default.
    pub fn followed_preferences(&self) -> Preferences {
        self.preferences.followed
    }

    /// Returns whether high contrast is applied: the system asks for it and it is followed.
    ///
    /// # Returns
    ///
    /// `true` while high contrast is on.
    pub fn high_contrast(&self) -> bool {
        self.preferences.applied.high_contrast
    }

    /// Returns the text scale applied, in percent: the system's when it is followed, else 100.
    ///
    /// # Returns
    ///
    /// The text scale.
    pub fn text_scale_percent(&self) -> u16 {
        self.preferences.applied.text_scale_percent
    }

    /// Returns how painting is adjusted for the applied preferences.
    ///
    /// # Returns
    ///
    /// The adjustment.
    pub(crate) fn paint_adjust(&self) -> PaintAdjust {
        self.preferences.applied
    }

    /// Chooses which preferences the application follows, and applies the change at once: a
    /// preference no longer followed goes back to Pushrod's default (no high contrast, 100
    /// percent text), and one followed again takes the system's value.  Reduced motion is the
    /// application's to set ([`WidgetCache::set_reduced_motion`]) while it is not followed, so it
    /// is left as it is when it stops being followed.
    ///
    /// # Arguments
    ///
    /// * `follow` - The preferences to follow.
    ///
    /// # Returns
    ///
    /// `true` if the followed set changed.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::preferences::{Preferences, SystemPreferences};
    ///
    /// let mut cache = WidgetCache::new();
    ///
    /// cache.set_system_preferences(SystemPreferences::new().with_high_contrast(true));
    /// assert!(cache.high_contrast());
    ///
    /// assert!(cache.follow_preferences(Preferences::all() - Preferences::HIGH_CONTRAST));
    /// assert!(!cache.high_contrast());
    /// ```
    pub fn follow_preferences(&mut self, follow: Preferences) -> bool {
        let before = self.preferences.followed;

        if before == follow {
            return false;
        }

        self.preferences.followed = follow;

        let system = self.preferences.system;

        // Reduced motion is taken from the system only when it starts being followed.
        if follow.contains(Preferences::REDUCED_MOTION)
            && !before.contains(Preferences::REDUCED_MOTION)
        {
            self.set_reduced_motion(system.reduced_motion);
        }

        self.apply_paint_preferences();
        true
    }

    /// Records a reading of the operating system's display preferences, applies the ones the
    /// application follows, and queues [`EngineEvent::PreferencesChanged`] if anything changed.
    ///
    /// High contrast and the text scale repaint every `Widget` (the text scale also lays every
    /// layout out again); reduced motion is set with [`WidgetCache::set_reduced_motion`] only
    /// when the system's value changed, so an application's own choice stands until then.
    ///
    /// # Arguments
    ///
    /// * `preferences` - The reading.
    ///
    /// # Returns
    ///
    /// `true` if the reading differs from the last one.
    pub fn set_system_preferences(&mut self, preferences: SystemPreferences) -> bool {
        // Keep the text scale in range, however the reading was built.
        let preferences = preferences.with_text_scale_percent(preferences.text_scale_percent);
        let changed = self.preferences.system.differences(&preferences);

        if changed.is_empty() {
            return false;
        }

        self.preferences.system = preferences;

        if changed.contains(Preferences::REDUCED_MOTION)
            && self
                .preferences
                .followed
                .contains(Preferences::REDUCED_MOTION)
        {
            self.set_reduced_motion(preferences.reduced_motion);
        }

        self.apply_paint_preferences();
        self.queue_event(Event::Engine(EngineEvent::PreferencesChanged {
            changed,
            preferences,
        }));
        true
    }

    /// Applies high contrast and the text scale as the reading and the followed set say,
    /// marking every `Widget` and repainting (and laying out again) only when they change.
    fn apply_paint_preferences(&mut self) {
        let followed = self.preferences.followed;
        let system = self.preferences.system;
        let high_contrast = followed.contains(Preferences::HIGH_CONTRAST) && system.high_contrast;
        let text_scale_percent = if followed.contains(Preferences::TEXT_SCALE) {
            system.text_scale_percent
        } else {
            DEFAULT_TEXT_SCALE
        };
        let before = self.preferences.applied;

        self.preferences.applied = PaintAdjust {
            high_contrast,
            text_scale_percent,
        };

        if before.high_contrast != high_contrast {
            for widget in &mut self.cache {
                widget.core_mut().high_contrast = high_contrast;
            }
        }

        if before.text_scale_percent != text_scale_percent {
            // Every text measurement changes: lay every layout out again.
            for widget in &mut self.cache {
                if widget.has_layout() {
                    widget.request_layout();
                }
            }
        }

        if before != self.preferences.applied {
            self.repaint_all();
        }
    }
}
