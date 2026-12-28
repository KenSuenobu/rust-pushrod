// On-screen Keyboard Page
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

//! The On-screen Keyboard page: the roadmap mockup's Name and Amount fields, a numeric keypad
//! beside them, a US English keyboard below that shows itself while a field has the focus, a
//! check box that turns that on and off, and a line that shows what the fields hold.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::onscreen_keyboard::{KeyboardLayout, OnscreenKeyboard};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("onscreen_keyboard.rs")));

/// The On-screen Keyboard page.
#[derive(Debug)]
pub struct OnscreenKeyboardPage;

impl Page for OnscreenKeyboardPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"On-screen Keyboard"`.
    fn name(&self) -> &'static str {
        "On-screen Keyboard"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.onscreen_keyboard"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.onscreen_keyboard"]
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
        "Touch keyboards for kiosks: a full keyboard and a numeric keypad."
    }

    /// Builds the page: two fields, a keypad, a keyboard that follows the focus, a check box
    /// for that, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(580, 430));

        // Click a field, then tap the keys: they type into it as a physical keyboard would.
        label(ui, root, 10, 11, 70, "Name");
        ui.widgets().add_child(
            root,
            Box::new(
                TextField::new()
                    .placeholder("Jane Doe")
                    .at(90, 8)
                    .size(250, 24),
            ),
        );
        label(ui, root, 10, 45, 70, "Amount");
        ui.widgets()
            .add_child(root, Box::new(TextField::new().at(90, 42).size(120, 24)));

        let follow = CheckBox::new("Show the keyboard with the focus")
            .checked(true)
            .at(10, 80)
            .size(330, 20);

        ui.widgets().add_child(root, Box::new(follow));

        // The keypad is always shown; the keyboard only while a field has the focus.
        let keypad = OnscreenKeyboard::new(KeyboardLayout::numeric_keypad()).at(370, 8);
        let keyboard = OnscreenKeyboard::new(KeyboardLayout::us_english())
            .follow_focus(true)
            .at(10, 206);

        ui.widgets().add_child(root, Box::new(keypad));
        ui.widgets().add_child(root, Box::new(keyboard));

        let mut status = Text::new("Click a field to show the keyboard.")
            .at(10, 404)
            .size(560, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Shows what the fields hold when one changes, and turns following the focus on or off
    /// with the check box.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();

        match event {
            Event::TextChanged { id } if children.contains(id) => {
                // The fields are the page's first two; the status line is the text after the
                // keyboards.  Pop-ups the fields open may be added after it.
                let fields: Vec<String> = children
                    .iter()
                    .filter_map(|&child| ui.get::<TextField>(child).map(TextField::text))
                    .take(2)
                    .collect();
                let [name, amount] = fields.as_slice() else {
                    return;
                };
                let line = format!("Name: {name}. Amount: {amount}.");
                let after_keyboards = children
                    .iter()
                    .rposition(|&child| ui.get::<OnscreenKeyboard>(child).is_some())
                    .map_or(0, |index| index + 1);
                let status = children[after_keyboards..]
                    .iter()
                    .copied()
                    .find(|&child| ui.get::<Text>(child).is_some());

                if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
                    status.set_text(line);
                }
            }
            Event::Toggled { id, checked } if children.contains(id) => {
                // The keyboard is the page's second keyboard; the keypad is the first.
                let keyboard = children
                    .iter()
                    .copied()
                    .filter(|&child| ui.get::<OnscreenKeyboard>(child).is_some())
                    .nth(1);

                if let Some(keyboard) = keyboard.and_then(|id| ui.get_mut::<OnscreenKeyboard>(id)) {
                    keyboard.set_follow_focus(*checked);
                }
            }
            _ => {}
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
