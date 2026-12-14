// Focus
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

//! When the focus outline shows: the [`FocusRing`] setting and the [`FocusSource`] it reads.
//!
//! macOS, Windows, and web browsers draw the focus indicator only after keyboard navigation, so a
//! clicked button does not look selected.  Pushrod does the same by default.  The engine records
//! whether the last focus change (or key press that acts on focus) came from the keyboard or from
//! the pointer, and [`FocusRing::Keyboard`] shows the outline only for the keyboard.
//!
//! Text fields and text areas (any `Widget` whose
//! [`accepts_text_input`](crate::widget::Widget::accepts_text_input) is `true`) always show their
//! caret and ring while focused, because typing needs them.  Screen readers are told of every
//! focus change whatever the setting.

/// When the focus outline is drawn around the focused `Widget`.
///
/// Set it with [`Engine::set_focus_ring`](crate::engine::Engine::set_focus_ring).  When the
/// outline appears or disappears, [`EngineEvent::FocusRingVisibilityChanged`](crate::event::EngineEvent::FocusRingVisibilityChanged)
/// is queued.
///
/// # Examples
///
/// ```rust
/// use pushrod::focus::FocusRing;
///
/// assert_eq!(FocusRing::default(), FocusRing::Keyboard);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FocusRing {
    /// Show the outline only after keyboard navigation (Tab, Shift-Tab, arrow keys between
    /// controls, mnemonics, Return, Escape); a pointer click hides it.  The default.
    #[default]
    Keyboard,
    /// Always show the outline on the focused `Widget`, even right after a click.
    Always,
    /// Never show the outline.  Text fields still show their caret and ring.
    Never,
}

/// How the focus last moved, or what last acted on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FocusSource {
    /// A key press: Tab, an arrow key, a mnemonic, Return, or Escape.
    Keyboard,
    /// A pointer press.  This is the state before anything has happened.
    #[default]
    Pointer,
}

impl FocusRing {
    /// Returns whether the outline shows for the focus source under this setting.
    ///
    /// # Arguments
    ///
    /// * `source` - How the focus last moved.
    ///
    /// # Returns
    ///
    /// `true` if the focused `Widget` draws its outline.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::focus::{FocusRing, FocusSource};
    ///
    /// assert!(FocusRing::Keyboard.visible(FocusSource::Keyboard));
    /// assert!(!FocusRing::Keyboard.visible(FocusSource::Pointer));
    /// assert!(FocusRing::Always.visible(FocusSource::Pointer));
    /// assert!(!FocusRing::Never.visible(FocusSource::Keyboard));
    /// ```
    pub fn visible(self, source: FocusSource) -> bool {
        match self {
            FocusRing::Keyboard => source == FocusSource::Keyboard,
            FocusRing::Always => true,
            FocusRing::Never => false,
        }
    }
}
