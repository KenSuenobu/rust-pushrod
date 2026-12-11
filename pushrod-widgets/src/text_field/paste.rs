// Paste settings and text normalizing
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

//! # Paste
//!
//! What a single-line editor does with inserted text (a paste or an input method commit) before
//! it judges it: [`normalize`] turns line breaks, tabs and other control characters into text one
//! line can hold, and [`PasteLineBreaks`] and [`PasteOverflow`] are the settings that steer it.
//!
//! [`TextField`](super::TextField) uses these; other text widgets can share them.
//!
//! # Examples
//!
//! ```rust
//! use pushrod_widgets::text_field::paste::{PasteLineBreaks, normalize};
//!
//! assert_eq!(normalize("Anytown\nSuite 4", PasteLineBreaks::Space), "Anytown Suite 4");
//! assert_eq!(normalize("Anytown\r\nSuite 4", PasteLineBreaks::FirstLine), "Anytown");
//! assert_eq!(normalize("Anytown\rSuite 4", PasteLineBreaks::Remove), "AnytownSuite 4");
//! assert_eq!(normalize("a\tb", PasteLineBreaks::Space), "a b");
//! ```

/// What a single-line editor does with the line breaks in inserted text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PasteLineBreaks {
    /// Each line break (`\r\n`, `\n` or `\r`) becomes one space: `Anytown Suite 4`.  The default.
    #[default]
    Space,
    /// Only the first line is kept: `Anytown`.
    FirstLine,
    /// Line breaks are dropped, joining the lines: `AnytownSuite 4`.
    Remove,
}

impl PasteLineBreaks {
    /// Returns the setting's property name.
    ///
    /// # Returns
    ///
    /// `space`, `first_line`, or `remove`.
    pub fn name(self) -> &'static str {
        match self {
            PasteLineBreaks::Space => "space",
            PasteLineBreaks::FirstLine => "first_line",
            PasteLineBreaks::Remove => "remove",
        }
    }

    /// Reads a setting from its property name.
    ///
    /// # Arguments
    ///
    /// * `name` - `space`, `first_line`, or `remove`.
    ///
    /// # Returns
    ///
    /// The setting, or `None` for any other text.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "space" => Some(PasteLineBreaks::Space),
            "first_line" => Some(PasteLineBreaks::FirstLine),
            "remove" => Some(PasteLineBreaks::Remove),
            _ => None,
        }
    }
}

/// What a single-line editor does when inserted text would go past its maximum length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PasteOverflow {
    /// Keep as much of the text as fits.  The default.
    #[default]
    Truncate,
    /// Insert nothing: the text and the caret stay as they were.
    Reject,
}

impl PasteOverflow {
    /// Returns the setting's property name.
    ///
    /// # Returns
    ///
    /// `truncate` or `reject`.
    pub fn name(self) -> &'static str {
        match self {
            PasteOverflow::Truncate => "truncate",
            PasteOverflow::Reject => "reject",
        }
    }

    /// Reads a setting from its property name.
    ///
    /// # Arguments
    ///
    /// * `name` - `truncate` or `reject`.
    ///
    /// # Returns
    ///
    /// The setting, or `None` for any other text.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "truncate" => Some(PasteOverflow::Truncate),
            "reject" => Some(PasteOverflow::Reject),
            _ => None,
        }
    }
}

/// Turns inserted text into text one line can hold.
///
/// * Line breaks (`\r\n`, `\n`, `\r`) at the very end are dropped: they separate nothing.
/// * Other line breaks follow `line_breaks`; `\r\n` counts as one break.
/// * Tabs become spaces.
/// * Any other control character is removed.
///
/// # Arguments
///
/// * `text` - The text to insert, such as the clipboard's.
/// * `line_breaks` - What to do with line breaks.
///
/// # Returns
///
/// The text, on one line.
pub fn normalize(text: &str, line_breaks: PasteLineBreaks) -> String {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    // A line break at the very end separates nothing (a copied cell or line ends with one).
    let unified = unified.trim_end_matches('\n');
    let joined = match line_breaks {
        PasteLineBreaks::Space => unified.replace('\n', " "),
        PasteLineBreaks::FirstLine => unified.split('\n').next().unwrap_or_default().to_string(),
        PasteLineBreaks::Remove => unified.replace('\n', ""),
    };

    joined
        .chars()
        .filter_map(|c| match c {
            '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_line_break_follows_the_setting() {
        for text in ["Anytown\nSuite 4", "Anytown\r\nSuite 4", "Anytown\rSuite 4"] {
            assert_eq!(normalize(text, PasteLineBreaks::Space), "Anytown Suite 4");
            assert_eq!(normalize(text, PasteLineBreaks::FirstLine), "Anytown");
            assert_eq!(normalize(text, PasteLineBreaks::Remove), "AnytownSuite 4");
        }
    }

    #[test]
    fn tabs_become_spaces_and_other_controls_go() {
        assert_eq!(
            normalize("a\tb\u{7}c\u{1b}", PasteLineBreaks::Space),
            "a bc"
        );
    }

    #[test]
    fn trailing_line_breaks_are_dropped() {
        for setting in [
            PasteLineBreaks::Space,
            PasteLineBreaks::FirstLine,
            PasteLineBreaks::Remove,
        ] {
            assert_eq!(normalize("11/24/2026\r\n", setting), "11/24/2026");
            assert_eq!(normalize("11/24/2026\n\n", setting), "11/24/2026");
            assert_eq!(normalize("11/24/2026\r", setting), "11/24/2026");
        }

        assert_eq!(
            normalize("Anytown\nSuite 4\r\n", PasteLineBreaks::Space),
            "Anytown Suite 4"
        );
    }

    #[test]
    fn a_leading_line_break_leaves_no_first_line() {
        assert_eq!(normalize("\nSuite 4", PasteLineBreaks::FirstLine), "");
    }

    #[test]
    fn names_round_trip() {
        for setting in [
            PasteLineBreaks::Space,
            PasteLineBreaks::FirstLine,
            PasteLineBreaks::Remove,
        ] {
            assert_eq!(PasteLineBreaks::from_name(setting.name()), Some(setting));
        }

        for setting in [PasteOverflow::Truncate, PasteOverflow::Reject] {
            assert_eq!(PasteOverflow::from_name(setting.name()), Some(setting));
        }

        assert_eq!(PasteLineBreaks::from_name("tab"), None);
        assert_eq!(PasteOverflow::from_name("wrap"), None);
        assert_eq!(PasteLineBreaks::default(), PasteLineBreaks::Space);
        assert_eq!(PasteOverflow::default(), PasteOverflow::Truncate);
    }
}
