// New Password Page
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

//! The New Password page: the roadmap mockup's two fields and meter, an OK button bound to
//! `acceptable`, and a line that reports each edit.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_extra_widgets::new_password::{NewPassword, PasswordChanged};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("new_password.rs")));

/// The New Password page.
#[derive(Debug)]
pub struct NewPasswordPage;

impl Page for NewPasswordPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"New Password"`.
    fn name(&self) -> &'static str {
        "New Password"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.new_password"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.new_password"]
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
        "Choosing a password: two fields, a strength meter, and a match check."
    }

    /// Builds the page: the new password widget, an OK button that follows it, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 220));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Type the same password twice. OK follows the fields.",
        );

        let fields = ui
            .widgets()
            .add_child(root, Box::new(NewPassword::new().at(10, 44)));
        let mut ok = Button::new("OK").at(228, 152).size(80, 24);

        ok.set_behavior(Behavior::FOCUSABLE | Behavior::DEFAULT_ACTION);

        let ok = ui.widgets().add_child(root, Box::new(ok));

        ui.bind(fields, "acceptable", ok, "enabled").build();

        let mut status = Text::new("Nothing typed yet.").at(10, 192).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports whether the password just edited can be used.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(&PasswordChanged { id, acceptable }) = event.payload::<PasswordChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        let message = if acceptable {
            "The password can be used."
        } else {
            "The password cannot be used yet."
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message.to_string());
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
