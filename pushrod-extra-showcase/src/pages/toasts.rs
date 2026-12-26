// Toasts Page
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

//! The Toasts page: a button for each kind of toast, as in the roadmap mockup, and a line
//! reporting the last toast that closed.  The `ToastHost` belongs to the window (see
//! [`crate::build`]), so toasts stay when another page opens, as in an application.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::toasts::{Toast, ToastClosed, ToastKind, ToastUi};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("toasts.rs")));

/// The name of the action the "Contact deleted" toast offers; [`crate::build`] registers it.
pub const UNDO: &str = "toasts.undo";

/// Each button's label, and the toast it shows.
const BUTTONS: [(&str, &str, ToastKind); 5] = [
    ("Save", "Saved contacts.prsc", ToastKind::Info),
    ("Delete", "Contact deleted", ToastKind::Info),
    ("Export", "Exported 40 contacts", ToastKind::Success),
    ("Check Disk", "Disk almost full", ToastKind::Warning),
    ("Upload", "Upload failed", ToastKind::Error),
];

/// The Toasts page.
#[derive(Debug)]
pub struct ToastsPage;

impl Page for ToastsPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Toasts"`.
    fn name(&self) -> &'static str {
        "Toasts"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.toasts"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.toasts"]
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
        "Short-lived messages in the window's corner, with an optional action such as Undo."
    }

    /// Builds the page: a button for each toast, what to try, and a line reporting the last
    /// toast that closed.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 170));

        label(ui, root, 10, 10, 540, "Show a toast:");

        for (index, (name, ..)) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name)
                .at(10 + 108 * index as i32, 34)
                .size(100, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        for (y, text) in [
            (
                74,
                "Point at a toast to keep it.  Show four, and the oldest leaves.",
            ),
            (
                94,
                "Press F8 to go to the newest: Tab, Return, and Escape work there.",
            ),
        ] {
            label(ui, root, 10, y, 540, text);
        }

        let mut status = Text::new("No toast has closed yet.")
            .at(10, 134)
            .size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Shows a toast when one of the page's buttons is clicked, and reports each one that closes.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();

        if let Event::Clicked { id, .. } = event {
            let clicked = children
                .iter()
                .filter(|&&child| ui.get::<Button>(child).is_some())
                .position(|child| child == id);
            let Some(&(name, text, kind)) = clicked.and_then(|index| BUTTONS.get(index)) else {
                return;
            };
            let undo = ui.actions().find_by_name(UNDO);
            let toast = Toast::new(text).kind(kind);

            ui.toast(match undo {
                Some(undo) if name == "Delete" => toast.action(undo),
                _ => toast,
            });
        } else if let Event::Custom(custom) = event
            && let Some(closed) = custom.payload::<ToastClosed>()
        {
            // The status line is the page's last text.
            let status = children
                .into_iter()
                .rev()
                .find(|&id| ui.get::<Text>(id).is_some());

            if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
                status.set_text(format!("Closed: {:?}", closed.reason));
            }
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
