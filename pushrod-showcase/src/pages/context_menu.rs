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

//! The Context Menu page: a list whose rows open a menu at the pointer on a right click, a
//! long press, or the Menu key.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::event::Event;
use pushrod::geometry::{Point, size};
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::menu::{Menu, MenuItem, open_context_menu};
use pushrod_widgets::text::Text;

/// Fictional names for the list.
const FRUIT: [&str; 5] = ["Apple", "Banana", "Cherry", "Date", "Elderberry"];

/// The commands in the menu, in order, as the status line names them.
const COMMANDS: [&str; 4] = ["Open", "Rename", "Delete", "Properties"];

/// The name of the status line, to find it again.
const STATUS: &str = "context_menu.status";

/// Context Menu: commands for one object, in a menu where the user clicked.
pub struct ContextMenuPage;

impl ContextMenuPage {
    /// Finds the page's menu among the children of its root.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root widget.
    ///
    /// # Returns
    ///
    /// The menu's ID, or `None` if the page has none.
    fn menu(ui: &mut ShowcaseUi<'_>, root: WidgetId) -> Option<WidgetId> {
        let children = ui.widgets().children_of(root).to_vec();

        children
            .into_iter()
            .find(|&id| ui.widgets().get_as::<Menu>(id).is_some())
    }

    /// Shows a line of text on the page's status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root widget.
    /// * `text` - The text to show.
    fn say(ui: &mut ShowcaseUi<'_>, root: WidgetId, text: &str) {
        let children = ui.widgets().children_of(root).to_vec();

        for id in children {
            if ui.widgets().get(id).and_then(|w| w.name()) == Some(STATUS)
                && let Some(status) = ui.widgets().get_as_mut::<Text>(id)
            {
                status.set_text(text.to_string());
            }
        }
    }
}

impl Page for ContextMenuPage {
    fn name(&self) -> &'static str {
        "Context Menu"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A menu that opens where you click: right-click a row, press and hold on a touch screen, or press the Menu key."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 220));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Right-click a row (or press Menu, or Shift+F10)",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                ListView::new(VecModel::new(FRUIT))
                    .at(10, 34)
                    .size(200, 110),
            ),
        );

        let mut menu = Menu::new("");

        for command in COMMANDS {
            menu = menu.item(MenuItem::new(command));

            if command == "Rename" {
                menu = menu.separator();
            }
        }

        ui.widgets().add_child(root, Box::new(menu));

        let status = label(ui, root, 10, 160, 500, "Chosen: nothing yet");

        if let Some(widget) = ui.widgets().get_mut(status) {
            widget.set_name(Some(STATUS));
        }

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        match event {
            // A request over the page opens its menu there.
            Event::ContextMenuRequested { position, .. } => {
                let origin = ui.widgets().absolute_origin(root);
                let Some(page) = ui.widgets().get(root).map(|w| w.get_size()) else {
                    return;
                };
                let Point { x, y } = *position;
                let inside = x >= origin.x
                    && y >= origin.y
                    && x < origin.x + page.w as i32
                    && y < origin.y + page.h as i32;

                if inside && let Some(menu) = Self::menu(ui, root) {
                    // The menu exists, so opening cannot fail.
                    let _ = open_context_menu(ui.widgets(), menu, *position);
                }
            }
            // A chosen item names itself on the status line.
            Event::Clicked { id, .. } => {
                let Some(menu) = Self::menu(ui, root) else {
                    return;
                };
                let items = ui
                    .widgets()
                    .get_as::<Menu>(menu)
                    .map(Menu::items)
                    .unwrap_or_default();

                if let Some(index) = items.iter().position(|item| item == id) {
                    // The separator is an item too, after "Rename".
                    let command = COMMANDS[index - usize::from(index > 2)];

                    Self::say(ui, root, &format!("Chosen: {command}"));
                }
            }
            _ => {}
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("context_menu.rs")
    }
}
