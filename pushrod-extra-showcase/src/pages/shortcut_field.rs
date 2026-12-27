// Shortcut Field Page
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

//! The Shortcut Field page: the roadmap mockup's Save field, which rejects the combination Open
//! uses, an empty field, a disabled one, and a line that reports what the user records.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::action::Shortcut;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::input::{Key, Modifiers};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::shortcut_field::{ShortcutChanged, ShortcutField};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::menu::shortcut_label;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("shortcut_field.rs")));

/// The Shortcut Field page.
#[derive(Debug)]
pub struct ShortcutFieldPage;

impl Page for ShortcutFieldPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Shortcut Field"`.
    fn name(&self) -> &'static str {
        "Shortcut Field"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.shortcut_field"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.shortcut_field"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "A field that records a key combination."
    }

    /// Builds the page: three labelled shortcut fields and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 250));
        let ctrl = |letter| Shortcut::new(Key::Char(letter), Modifiers::CTRL);
        // Ctrl+O belongs to Open, so the Save field refuses it.
        let open = ctrl('o');
        let save = ShortcutField::new()
            .value(Some(ctrl('s')))
            .conflicts(move |combo| (*combo == open).then(|| "Open".to_string()));
        let mut disabled = ShortcutField::new().value(Some(ctrl('p')));

        disabled.set_enabled(false);

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click a field and press keys. Escape cancels, Backspace clears.",
        );

        for (row, (name, field)) in [
            ("Save:", save),
            ("Find:", ShortcutField::new()),
            ("Print:", disabled),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 44 + 56 * row as i32;

            label(ui, root, 10, y + 4, 60, name);
            ui.widgets().add_child(root, Box::new(field.at(80, y)));
        }

        let mut status = Text::new("Nothing recorded yet.").at(10, 222).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the combination just recorded or cleared.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(&ShortcutChanged { id, combo }) = event.payload::<ShortcutChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        let message = combo.map_or_else(
            || "Cleared.".to_string(),
            |combo| format!("Recorded {}", shortcut_label(&combo)),
        );
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message);
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}
