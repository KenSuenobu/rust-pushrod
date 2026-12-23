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

//! # View ▸ Preview Language
//!
//! The submenu that picks the language the designer shows forms in, so a long translation that
//! breaks a layout shows up while designing.  Its first entry, **Default Text**, shows the
//! string table's text; one entry follows per project language
//! ([`languages`](crate::project::languages)).  The entry shown is marked.
//!
//! ```text
//!   View
//!    └── Preview Language ▸
//!         ● Default Text
//!         ○ fr
//!         ○ de
//! ```
//!
//! Choosing an entry rebuilds the open form in that language
//! ([`app::set_preview_language`](crate::app::set_preview_language)).  The Strings editor edits
//! the previewed language's column, and **Form ▸ Preview** opens the form in it too.
//!
//! ```mermaid
//! flowchart LR
//!     choose[Choose a language] --> surface[Design surface rebuilt in that language]
//!     choose --> strings[Strings editor edits its column]
//!     choose --> preview[Form ▸ Preview opens in it]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::menu::{Menu, MenuItem};

use crate::project::languages::MAX_LANGUAGES;

/// The submenu's title, in the **View** menu.
pub const TITLE: &str = "Preview Language";

/// The first entry, which shows the string table's default text.
pub const DEFAULT_TEXT: &str = "Default Text";

/// Returns the **Preview Language** entry for the **View** menu: an item with a submenu of one
/// entry for the default text and [`MAX_LANGUAGES`] entries for languages, which [`show`] fills.
///
/// # Returns
///
/// The menu item.
pub fn item() -> MenuItem {
    let mut submenu = Menu::new(TITLE).item(MenuItem::new(DEFAULT_TEXT).radio(true));

    for _ in 0..MAX_LANGUAGES {
        submenu = submenu.item(MenuItem::new("").radio(false));
    }

    MenuItem::new(TITLE).submenu(submenu)
}

/// Returns the entries of the submenu of an item made by [`item`].
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `item` - The **Preview Language** item, once it is in the menu.
///
/// # Returns
///
/// The IDs of the submenu's entries, first to last; empty if `item` has no submenu.
pub fn entries(cache: &WidgetCache, item: WidgetId) -> Vec<WidgetId> {
    cache
        .get_as::<MenuItem>(item)
        .and_then(MenuItem::submenu_id)
        .and_then(|id| cache.get_as::<Menu>(id).map(Menu::items))
        .unwrap_or_default()
}

/// Returns the language an entry of the submenu shows.
///
/// # Arguments
///
/// * `slot` - The entry's position: `0` is **Default Text**, `1` the first language.
/// * `languages` - The project's languages.
///
/// # Returns
///
/// `Some(None)` for **Default Text**, `Some(Some(tag))` for a language, and `None` for an entry
/// with no language.
pub fn language_of(slot: usize, languages: &[String]) -> Option<Option<String>> {
    match slot {
        0 => Some(None),
        n => languages.get(n - 1).cloned().map(Some),
    }
}

/// Fills the submenu's entries with the project's languages, hides the entries left over, and
/// marks the entry shown.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `items` - The entries of the submenu, first to last.
/// * `languages` - The project's languages.
/// * `current` - The language shown; `None` for the default text.
pub fn show(
    cache: &mut WidgetCache,
    items: &[WidgetId],
    languages: &[String],
    current: Option<&str>,
) {
    for (slot, &id) in items.iter().enumerate() {
        let language = language_of(slot, languages);
        let checked = match &language {
            Some(None) => current.is_none(),
            Some(Some(tag)) => current.is_some_and(|c| c.eq_ignore_ascii_case(tag)),
            None => false,
        };

        if let Some(item) = cache.get_as_mut::<MenuItem>(id) {
            let text = language.clone().flatten().unwrap_or_default();

            if slot > 0 && item.get_text() != text {
                item.set_text(text);
            }

            item.set_hidden(language.is_none());
            item.set_checked(checked);
        }
    }
}
