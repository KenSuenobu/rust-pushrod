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

//! # View ▸ Editor Theme
//!
//! The submenu that picks the colors of the Code tab's editor: one entry per built-in theme
//! ([`themes::BUILT_IN`]), Pushrod's own first, then those with the colors of VS Code and
//! IntelliJ IDEA. The theme drawn is marked. A theme whose text, line numbers, selection, or find
//! matches fall short of WCAG AA contrast is listed with [`LOW_CONTRAST`] after its name.
//!
//! ```text
//!   View
//!    └── Editor Theme ▸
//!         ● Light (low contrast)
//!         ○ Dark
//!         ○ High contrast
//!         ○ Dark+
//!         ○ …
//! ```
//!
//! Choosing an entry recolors the Code tab at once, without reopening the file
//! ([`code::view::set_editor_theme`](crate::code::view::set_editor_theme)), and saves the choice
//! in the user's settings ([`settings`](crate::settings)), never in the project. Only the editor
//! is themed: the rest of Chassis keeps Pushrod's look.
//!
//! ```mermaid
//! flowchart LR
//!     choose[Choose a theme] --> editor[Code tab redrawn in its colors]
//!     choose --> settings[settings.json in the configuration folder]
//!     start[Chassis starts] --> settings --> editor
//! ```

use chassis_code_editor::EditorTheme;
use chassis_code_editor::themes;
use pushrod::cache::WidgetCache;
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{Menu, MenuItem};

/// The submenu's title, in the **View** menu.
pub const TITLE: &str = "Editor Theme";

/// What follows the name of a theme that falls short of WCAG AA contrast.
pub const LOW_CONTRAST: &str = " (low contrast)";

/// Returns the text of a theme's entry: its name, with [`LOW_CONTRAST`] after it when the theme
/// falls short of WCAG AA ([`EditorTheme::meets_aa`]).
///
/// # Arguments
///
/// * `theme` - The theme.
///
/// # Returns
///
/// The entry's text, such as `"Dark"` or `"Monokai (low contrast)"`.
pub fn label(theme: &EditorTheme) -> String {
    if theme.meets_aa() {
        theme.name.to_string()
    } else {
        format!("{}{LOW_CONTRAST}", theme.name)
    }
}

/// Returns the **Editor Theme** entry for the **View** menu: an item with a submenu of one
/// entry per built-in theme, in the order of [`themes::BUILT_IN`], the first (Light) marked.
///
/// # Returns
///
/// The menu item.
pub fn item() -> MenuItem {
    let submenu = themes::BUILT_IN
        .iter()
        .enumerate()
        .fold(Menu::new(TITLE), |menu, (slot, theme)| {
            menu.item(MenuItem::new(label(theme)).radio(slot == 0))
        });

    MenuItem::new(TITLE).submenu(submenu)
}

/// Returns the theme a saved id names.
///
/// # Arguments
///
/// * `id` - The theme's id, as the settings keep it; `None` for the default.
///
/// # Returns
///
/// The built-in theme with that id, or [`themes::LIGHT`] when there is none.
pub fn theme_of(id: Option<&str>) -> EditorTheme {
    id.and_then(themes::find).unwrap_or(themes::LIGHT)
}

/// Returns the theme an entry of the submenu chooses.
///
/// # Arguments
///
/// * `slot` - The entry's position, from `0`.
///
/// # Returns
///
/// The theme, or `None` for a position past the last entry.
pub fn theme_at(slot: usize) -> Option<EditorTheme> {
    themes::BUILT_IN.get(slot).copied()
}

/// Marks the entry of the theme drawn, and only it.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `items` - The entries of the submenu, first to last.
/// * `current` - The theme drawn.
pub fn show(cache: &mut WidgetCache, items: &[WidgetId], current: &EditorTheme) {
    for (slot, &id) in items.iter().enumerate() {
        let checked = theme_at(slot).is_some_and(|theme| theme.id == current.id);

        if let Some(item) = cache.get_as_mut::<MenuItem>(id) {
            item.set_checked(checked);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_mark_the_themes_below_aa() {
        assert_eq!(label(&themes::DARK), "Dark");
        assert_eq!(label(&themes::HIGH_CONTRAST), "High contrast");
        assert_eq!(label(&themes::LIGHT), "Light (low contrast)");
    }

    #[test]
    fn unknown_or_missing_ids_give_light() {
        assert_eq!(theme_of(None), themes::LIGHT);
        assert_eq!(theme_of(Some("no-such-theme")), themes::LIGHT);
        assert_eq!(theme_of(Some("darcula")), themes::DARCULA);
        assert_eq!(theme_at(1), Some(themes::DARK));
        assert_eq!(theme_at(themes::BUILT_IN.len()), None);
    }
}
