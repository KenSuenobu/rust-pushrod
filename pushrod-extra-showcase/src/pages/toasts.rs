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

//! The Toasts page: a button for each kind of toast, as in the roadmap mockup, a button that
//! sends a notification after a pause (`ui.notify`: a toast while the window is in front, the
//! system's notification while it isn't), and a line reporting the last toast that closed.  The
//! `ToastHost` belongs to the window (see [`crate::build`]), so toasts stay when another page
//! opens, as in an application.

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

/// The name of the action that sends a notification after [`NOTIFY_DELAY_SECONDS`];
/// [`crate::build`] registers it.
pub const NOTIFY: &str = "toasts.notify";

/// How long the Notify button waits, so there is time to switch to another window.
pub const NOTIFY_DELAY_SECONDS: u64 = 5;

/// Posted [`NOTIFY_DELAY_SECONDS`] after the Notify button is clicked; [`crate::build`] answers
/// it with `ui.notify`.
#[derive(Debug, Clone, Copy)]
pub struct NotifyNow;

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

    /// Builds the page: a button for each toast, what to try, the Notify button, and a line
    /// reporting the last toast that closed.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 236));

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

        label(
            ui,
            root,
            10,
            124,
            540,
            "Send a notification, then switch to another window:",
        );

        let notify = Button::new("Notify in 5 s").at(10, 148).size(120, 26);

        ui.widgets().add_child(root, Box::new(notify));

        let system = if ui.has_system_notifications() {
            "In front: a toast.  Behind: the system's notification."
        } else {
            "Always a toast here: run with --features notifications."
        };

        label(ui, root, 140, 152, 410, system);

        let mut status = Text::new("No toast has closed yet.")
            .at(10, 196)
            .size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Shows a toast when one of the page's toast buttons is clicked, starts the notification's
    /// pause when the Notify button is, and reports each toast that closes.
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

            // The Notify button comes after the toast buttons.
            if clicked == Some(BUTTONS.len()) {
                if let Some(notify) = ui.actions().find_by_name(NOTIFY) {
                    ui.trigger_action(notify);
                }

                return;
            }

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
