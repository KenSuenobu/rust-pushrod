// Task Dialog Page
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

//! The Task Dialog page: the mockup's two dialogs.  "Save changes..." offers commands with a
//! "don't ask again" box, and "Open file..." reports an error whose details can be copied.  A
//! line at the bottom reports the choice.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::LayoutParams;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::task_dialog::{TaskChoice, TaskDialog};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::{FLOATING, ShowcaseState, ShowcaseUi};
use pushrod_widgets::alert::AlertKind;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("task_dialog.rs")));

/// The buttons' labels, one for each dialog.
const BUTTONS: [&str; 2] = ["Save changes...", "Open file..."];

/// Writes the choice on the page's status line, if the page is still there.
fn report(ui: &mut ShowcaseUi<'_>, status: WidgetId, line: String) {
    if let Some(status) = ui.get_mut::<Text>(status) {
        status.set_text(line);
    }
}

/// Opens the dialog a button asks for.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `button` - Which of [`BUTTONS`] was clicked.
/// * `status` - The status line.
fn ask(ui: &mut ShowcaseUi<'_>, button: usize, status: WidgetId) {
    let dialog = if button == 0 {
        TaskDialog::new("Save changes to \u{201c}notes.md\u{201d}?")
            .title("Sample App")
            .icon(AlertKind::Warning)
            .message("Your changes will be lost if you don't save them.")
            .command("Save", "Write the changes to the file")
            .command("Don't save", "Close and discard the changes")
            .check("Don't ask again")
            .button("Cancel")
            .open(ui, move |_: &mut ShowcaseState, ui, choice, checked| {
                let chosen = match choice {
                    TaskChoice::Command(0) => "Save",
                    TaskChoice::Command(_) => "Don't save",
                    TaskChoice::Button(_) => "Cancel",
                };
                let again = if checked { ", don't ask again" } else { "" };

                report(ui, status, format!("Chose {chosen}{again}."));
            })
    } else {
        TaskDialog::new("The file couldn't be opened.")
            .title("Sample App")
            .icon(AlertKind::Error)
            .details("Error: permission denied\npath: /home/user/notes.md")
            .button("OK")
            .open(ui, move |_: &mut ShowcaseState, ui, _, _| {
                report(ui, status, "Chose OK.".to_string());
            })
    };

    // The dialog places itself; the window's row must leave it alone.
    if let Some(dialog) = ui.widgets().get_mut(dialog) {
        dialog.set_layout_params(LayoutParams {
            stretch: FLOATING,
            ..LayoutParams::default()
        });
    }
}

/// The Task Dialog page.
#[derive(Debug)]
pub struct TaskDialogPage;

impl Page for TaskDialogPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Task Dialog"`.
    fn name(&self) -> &'static str {
        "Task Dialog"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.task_dialog"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.task_dialog"]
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
        "An alert with details, a check box, and command choices."
    }

    /// Builds the page: a button for each dialog and a line reporting the choice.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 100));

        label(ui, root, 10, 10, 440, "Open a task dialog:");

        for (index, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name)
                .at(10 + 130 * index as i32, 34)
                .size(120, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("No choice yet.").at(10, 74).size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Opens a dialog when one of the page's buttons is clicked.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Clicked { id, .. } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        let button = ui
            .get::<Button>(*id)
            .map(Button::get_text)
            .and_then(|text| BUTTONS.iter().position(|&name| name == text));
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let (Some(button), Some(status)) = (button, status) {
            ask(ui, button, status);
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
