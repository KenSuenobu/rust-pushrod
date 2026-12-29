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

//! # Pushrod's own text
//!
//! The text the widgets show of their own (button captions, dialog labels, accessibility
//! descriptions) comes from a built-in string table, one file per language in
//! `resources/strings/`: English, German, French and Spanish.  [`text`] looks a string up in
//! the language of the current [`Locale`](pushrod::locale::Locale), in this order:
//!
//! 1. the application's replacement, from
//!    [`Engine::set_string`](pushrod::engine::Engine::set_string) or a resource set;
//! 2. the translation for the locale's language;
//! 3. the English text.
//!
//! ```
//! use pushrod_widgets::strings::{self, CANCEL};
//!
//! // Until the engine detects or is given another locale, the text is English.
//! assert_eq!(strings::text(CANCEL), "Cancel");
//! assert_eq!(strings::text_in("de", CANCEL), "Abbrechen");
//! assert_eq!(strings::text_in("fr", CANCEL), "Annuler");
//! ```

use std::collections::HashMap;
use std::sync::OnceLock;

/// The caption of a button that accepts: `OK`.
pub const OK: &str = "pushrod.ok";
/// The caption of a button that dismisses without acting: `Cancel`.
pub const CANCEL: &str = "pushrod.cancel";
/// The title and default button of a file chooser that opens a file: `Open`.
pub const OPEN: &str = "pushrod.open";
/// The title and default button of a file chooser that saves a file: `Save`.
pub const SAVE: &str = "pushrod.save";
/// The title and default button of a file chooser that picks a folder.
pub const CHOOSE: &str = "pushrod.choose";
/// The label of a file chooser's folder field: `Folder:`.
pub const FILE_CHOOSER_FOLDER: &str = "pushrod.file_chooser.folder";
/// The label of a file chooser's filter field: `Filter:`.
pub const FILE_CHOOSER_FILTER: &str = "pushrod.file_chooser.filter";
/// The label of a file chooser's name field: `Name:`.
pub const FILE_CHOOSER_NAME: &str = "pushrod.file_chooser.name";
/// What a screen reader is told while a text field shows the Caps Lock indicator.
pub const CAPS_LOCK_ON: &str = "pushrod.caps_lock_on";
/// The message under a numeric field whose typed calculation cannot be used.
pub const EXPRESSION_INVALID: &str = "pushrod.expression_invalid";
/// The accessible name of a menu bar.
pub const MENU_BAR: &str = "pushrod.menu_bar";
/// The accessible name of a status bar.
pub const STATUS_BAR: &str = "pushrod.status_bar";
/// The accessible name of a toolbar.
pub const TOOLBAR: &str = "pushrod.toolbar";
/// The accessible name of a toolbar's overflow menu button.
pub const MORE_TOOLS: &str = "pushrod.more_tools";

/// The languages with a built-in translation, and their string files.
const TABLES: [(&str, &str); 4] = [
    ("en", include_str!("../resources/strings/en.txt")),
    ("de", include_str!("../resources/strings/de.txt")),
    ("fr", include_str!("../resources/strings/fr.txt")),
    ("es", include_str!("../resources/strings/es.txt")),
];

/// Returns the languages Pushrod's own text is translated into.
///
/// # Returns
///
/// The language codes, English first: `en`, `de`, `fr`, `es`.
pub fn languages() -> Vec<&'static str> {
    TABLES.iter().map(|(language, _)| *language).collect()
}

/// Reads a string file: one `key = text` per line, `#` starting a comment line.
///
/// # Arguments
///
/// * `source` - The file's text.
///
/// # Returns
///
/// The strings, by key.  A line without `=` is skipped.
fn parse(source: &'static str) -> HashMap<&'static str, &'static str> {
    source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, text)| (key.trim(), text.trim()))
        .collect()
}

/// Returns the built-in table of a language, read once.
///
/// # Arguments
///
/// * `language` - The language code, such as `de`.
///
/// # Returns
///
/// The strings, or `None` when the language has no built-in translation.
fn table(language: &str) -> Option<&'static HashMap<&'static str, &'static str>> {
    static PARSED: OnceLock<Vec<(&'static str, HashMap<&'static str, &'static str>)>> =
        OnceLock::new();

    PARSED
        .get_or_init(|| {
            TABLES
                .iter()
                .map(|(language, source)| (*language, parse(source)))
                .collect()
        })
        .iter()
        .find(|(name, _)| *name == language)
        .map(|(_, strings)| strings)
}

/// Returns the built-in text of a string in a language, without the application's
/// replacement.
///
/// # Arguments
///
/// * `language` - The language code, such as `fr`.
/// * `key` - The string's key, such as [`CANCEL`].
///
/// # Returns
///
/// The translation, the English text when the language has none, or the key itself when the
/// key is unknown.
pub fn text_in(language: &str, key: &str) -> String {
    table(language)
        .and_then(|strings| strings.get(key))
        .or_else(|| table("en").and_then(|strings| strings.get(key)))
        .map_or_else(|| key.to_string(), |text| (*text).to_string())
}

/// Returns one of Pushrod's own strings in the current locale's language.  See the
/// [module documentation](self).
///
/// # Arguments
///
/// * `key` - The string's key, such as [`CANCEL`].
///
/// # Returns
///
/// The application's replacement, the translation, or the English text.
pub fn text(key: &str) -> String {
    pushrod::locale::string_override(key)
        .unwrap_or_else(|| text_in(pushrod::locale::current().language(), key))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key, in the order of the English file.
    const KEYS: [&str; 14] = [
        OK,
        CANCEL,
        OPEN,
        SAVE,
        CHOOSE,
        FILE_CHOOSER_FOLDER,
        FILE_CHOOSER_FILTER,
        FILE_CHOOSER_NAME,
        CAPS_LOCK_ON,
        EXPRESSION_INVALID,
        MENU_BAR,
        STATUS_BAR,
        TOOLBAR,
        MORE_TOOLS,
    ];

    #[test]
    fn every_language_translates_every_key() {
        for language in languages() {
            let strings = table(language).unwrap();

            for key in KEYS {
                assert!(strings.contains_key(key), "{language} lacks {key}");
            }

            assert_eq!(strings.len(), KEYS.len(), "{language} has unknown keys");
        }
    }

    #[test]
    fn the_mockup_captions_are_translated() {
        assert_eq!(text_in("en", OPEN), "Open");
        assert_eq!(text_in("de", OPEN), "Öffnen");
        assert_eq!(text_in("fr", OPEN), "Ouvrir");
        assert_eq!(text_in("de", CANCEL), "Abbrechen");
        assert_eq!(text_in("fr", CANCEL), "Annuler");
    }

    #[test]
    fn an_unknown_language_or_key_falls_back() {
        assert_eq!(text_in("ja", CANCEL), "Cancel");
        assert_eq!(text_in("de", "pushrod.unknown"), "pushrod.unknown");
    }

    #[test]
    fn the_file_format_skips_comments_and_blank_lines() {
        let strings = parse("# comment\n\n a.b = One = two \nno equals sign\n");

        assert_eq!(strings.len(), 1);
        assert_eq!(strings["a.b"], "One = two");
    }

    #[test]
    fn text_follows_the_current_language() {
        assert_eq!(text(CANCEL), "Cancel");
    }
}
