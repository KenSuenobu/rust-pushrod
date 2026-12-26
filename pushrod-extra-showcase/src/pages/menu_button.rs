// Menu Button Page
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

//! The Menu Button page: the roadmap mockup's "Sort by" menu button and "Save" split button,
//! with a line that reports what was chosen.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::action::{Action, Shortcut};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::input::{Key, Modifiers};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::menu_button::{MenuButton, SplitButton};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::menu::{Menu, MenuItem};
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("menu_button.rs")));

/// The Menu Button page.
#[derive(Debug)]
pub struct MenuButtonPage;

impl Page for MenuButtonPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Menu Button"`.
    fn name(&self) -> &'static str {
        "Menu Button"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.menu_button", "extra.split_button"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.menu_button", "extra.split_button"]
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
        "A button that opens a menu, and a split button with a default action and an arrow."
    }

    /// Builds the page: the "Sort by" menu button, the "Save" split button, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 330));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click a button, or Tab to it and press Space or Alt+Down.",
        );

        let sort = Menu::new("")
            .item(MenuItem::new("Name"))
            .item(MenuItem::new("Date"))
            .item(MenuItem::new("Size"))
            .separator()
            .item(MenuItem::new("Descending"));

        ui.widgets()
            .add_child(root, Box::new(MenuButton::new("Sort by", sort).at(10, 44)));

        // Menu items made from actions show the action's label and shortcut.
        let ctrl = |letter, modifiers| Shortcut::new(Key::Char(letter), modifiers);
        let save = Menu::new("")
            .item(MenuItem::from_action(
                &Action::new("Save").shortcut(ctrl('s', Modifiers::CTRL)),
            ))
            .item(MenuItem::from_action(
                &Action::new("Save As…").shortcut(ctrl('s', Modifiers::CTRL | Modifiers::SHIFT)),
            ))
            .item(MenuItem::from_action(&Action::new("Save a Copy…")));

        ui.widgets()
            .add_child(root, Box::new(SplitButton::new("Save", save).at(200, 44)));

        let mut status = Text::new("Nothing chosen yet.").at(10, 300).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports a menu item chosen, or the split button's label part clicked.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let message = match event {
            Event::Triggered { id, .. } if is_on_page(ui, root, *id) => {
                let Some(item) = ui.get::<MenuItem>(*id) else {
                    return;
                };

                format!("Chosen: {}", item.get_text())
            }
            Event::Clicked { id, .. } if ui.get::<SplitButton>(*id).is_some() => {
                "Clicked: the default action, Save.".to_string()
            }
            _ => return,
        };
        let children = ui.widgets().children_of(root).to_vec();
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

/// Returns whether a widget is inside the page.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `id` - The widget.
///
/// # Returns
///
/// `true` if `root` is one of its ancestors.
fn is_on_page(ui: &mut ShowcaseUi<'_>, root: WidgetId, id: WidgetId) -> bool {
    let cache = ui.widgets();
    let mut current = id;

    while let Some(parent) = cache.get(current).map(Widget::get_parent) {
        if parent == root {
            return true;
        }

        if parent == current {
            break;
        }

        current = parent;
    }

    false
}
