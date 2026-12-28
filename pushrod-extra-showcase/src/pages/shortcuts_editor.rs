// Shortcuts Editor Page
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

//! The Shortcuts Editor page, as in the roadmap mockup: the Showcase's own actions in a table
//! with a filter, a shortcut field for the selected one, Reassign, Reset, and Reset All.  The
//! changes go to the Showcase's actions, so a new shortcut works at once.  The shortcuts the
//! actions had when the page was first opened stay the defaults while the Showcase runs.  A line
//! at the bottom reports each change.

use std::cell::RefCell;
use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::action::{ActionId, Shortcut};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::shortcuts_editor::{ShortcutsChanged, ShortcutsEditor};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("shortcuts_editor.rs")));

/// The category of each of the Showcase's actions, by label (without the mnemonic marker).
const CATEGORIES: [(&str, &str); 13] = [
    ("Save All", "File"),
    ("Save As…", "File"),
    ("Undo", "Edit"),
    ("Redo", "Edit"),
    ("Find", "Edit"),
    ("Replace", "Edit"),
    ("Select All", "Edit"),
    ("Bring to Front", "Edit"),
    ("Toggle drawers", "View"),
    ("Toggle Inspector", "View"),
    ("Command Palette", "View"),
    ("Go to Notification", "View"),
    ("Build and Run", "Run"),
];

/// Each action and the shortcut Reset puts back.
type Defaults = Vec<(ActionId, Option<Shortcut>)>;

/// The Shortcuts Editor page.
#[derive(Debug, Default)]
pub struct ShortcutsEditorPage {
    /// The shortcuts the actions had when the page was first opened: what Reset puts back.
    defaults: RefCell<Option<Defaults>>,
}

impl Page for ShortcutsEditorPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Shortcuts Editor"`.
    fn name(&self) -> &'static str {
        "Shortcuts Editor"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.shortcuts_editor"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.shortcuts_editor"]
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
        "A filterable table of actions and their shortcuts, with conflicts and reset."
    }

    /// Builds the page: an editor of the Showcase's actions, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 300));

        label(
            ui,
            root,
            10,
            10,
            440,
            "Type save, pick Save As..., then press Ctrl+Shift+S in the field",
        );

        let mut editor = ShortcutsEditor::new(ui.actions()).at(10, 34);
        let defaults = self
            .defaults
            .borrow_mut()
            .get_or_insert_with(|| editor.shortcuts())
            .clone();

        for action in ui.actions().iter() {
            let name = pushrod::paint::parse_mnemonic(&action.label).0;

            if let Some((_, category)) = CATEGORIES.iter().find(|(label, _)| *label == name) {
                editor = editor.category(action.id, category);
            }
        }

        for (action, shortcut) in defaults {
            editor = editor.default_shortcut(action, shortcut);
        }

        ui.widgets().add_child(root, Box::new(editor));

        let mut status = Text::new("Pick an action, then record its shortcut.")
            .at(10, 272)
            .size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Gives the Showcase's actions the editor's shortcuts, and reports it on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Custom(custom) = event else {
            return;
        };
        let Some(changed) = custom.payload::<ShortcutsChanged>() else {
            return;
        };
        let message = match ShortcutsEditor::apply(ui, changed.id) {
            1 => "ShortcutsChanged: 1 action has a new shortcut".to_string(),
            n => format!("ShortcutsChanged: {n} actions have new shortcuts"),
        };
        // The status line is the page's last text.
        let status = ui
            .widgets()
            .children_of(root)
            .to_vec()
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
