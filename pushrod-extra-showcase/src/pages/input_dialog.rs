// Input Dialog Page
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

//! The Input Dialog page: one button for each form of the dialog.  "New Folder" asks for a name
//! that must not be blank, "Print" for a number of copies, as in the roadmap mockup, and "Paper"
//! for an item of a list.  A line at the bottom reports the answer.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::LayoutParams;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::input_dialog::InputDialog;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::{FLOATING, ShowcaseState, ShowcaseUi};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("input_dialog.rs")));

/// The buttons' labels, one for each form of the dialog.
const BUTTONS: [&str; 3] = ["New Folder...", "Print...", "Paper..."];

/// Writes the answer on the page's status line, if the page is still there.
fn report(ui: &mut ShowcaseUi<'_>, status: WidgetId, answer: Option<String>) {
    let line = answer.map_or_else(
        || "Canceled.".to_string(),
        |value| format!("Chose {value}."),
    );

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
    let dialog = match button {
        0 => InputDialog::text("Name for the new folder:", "")
            .title("New Folder")
            .validate(|name: &String| !name.trim().is_empty())
            .open(ui, move |_: &mut ShowcaseState, ui, name| {
                report(ui, status, name);
            }),
        1 => InputDialog::number("Copies:", 2.0, 1.0, 99.0)
            .title("Print")
            .open(ui, move |_: &mut ShowcaseState, ui, copies| {
                report(ui, status, copies.map(|n| format!("{n} copies")));
            }),
        _ => InputDialog::choice("Paper size:", ["A4", "Letter", "Legal"], false)
            .title("Paper")
            .open(ui, move |_: &mut ShowcaseState, ui, paper| {
                report(ui, status, paper);
            }),
    };

    // The dialog places itself; the window's row must leave it alone.
    if let Some(dialog) = ui.widgets().get_mut(dialog) {
        dialog.set_layout_params(LayoutParams {
            stretch: FLOATING,
            ..LayoutParams::default()
        });
    }
}

/// The Input Dialog page.
#[derive(Debug)]
pub struct InputDialogPage;

impl Page for InputDialogPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Input Dialog"`.
    fn name(&self) -> &'static str {
        "Input Dialog"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.input_dialog"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.input_dialog"]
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
        "A one-call modal dialog that asks for a text, a number, or a choice."
    }

    /// Builds the page: a button for each form of the dialog and a line reporting the answer.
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

        label(ui, root, 10, 10, 440, "Ask for one value:");

        for (index, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name)
                .at(10 + 130 * index as i32, 34)
                .size(120, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("No answer yet.").at(10, 74).size(440, 18);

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
