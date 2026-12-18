// Log View Page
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

//! The Log View page: build output as in the roadmap mockup, with buttons that append lines of
//! each level, a burst of 100,000 lines, and a "Clear" button.  Scroll up to stop following the
//! tail, double-click a line to report it.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::log_view::{LineActivated, LogLevel, LogView};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The lines the view starts with: the mockup's build output.
const SAMPLE: [(&str, LogLevel); 5] = [
    ("   Compiling contact-dialog v0.1.0", LogLevel::Plain),
    ("warning: unused variable `count`", LogLevel::Warning),
    ("    --> src/forms/main.rs:14:9", LogLevel::Plain),
    ("error: mismatched types", LogLevel::Error),
    ("    --> src/forms/main.rs:22:18", LogLevel::Plain),
];

/// The buttons, left to right: their labels.
const BUTTONS: [&str; 5] = ["Info", "Warning", "Error", "100,000 lines", "Clear"];

/// The most lines the page's view keeps.
const MAX_LINES: usize = 5_000;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("log_view.rs")));

/// The Log View page.
#[derive(Debug)]
pub struct LogViewPage;

impl Page for LogViewPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Log View"`.
    fn name(&self) -> &'static str {
        "Log View"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.log_view"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.log_view"]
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
        "Append-only output that follows the newest line, marks warnings and errors, and keeps the latest lines."
    }

    /// Builds the page: a log view with the mockup's build output, a button for each kind of
    /// line, and a line reporting the last activated line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 280));

        label(
            ui,
            root,
            10,
            10,
            440,
            "Scroll up to stop following; double-click a line; Ctrl+C copies.",
        );

        let mut view = LogView::new(MAX_LINES).at(10, 36).size(440, 142);

        for (text, level) in SAMPLE {
            view.append(text, level);
        }

        ui.widgets().add_child(root, Box::new(view));

        for (n, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name).at(10 + n as i32 * 88, 190).size(82, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("No line activated yet.")
            .at(10, 240)
            .size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Follows the buttons: each appends a line of its level, "100,000 lines" appends a burst,
    /// and "Clear" empties the view.  A line activated in the view is reported on the status
    /// line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let view = children
            .iter()
            .copied()
            .find(|&id| ui.get::<LogView>(id).is_some());
        let Some(view) = view else {
            return;
        };

        match event {
            Event::Clicked { id, .. } if children.contains(id) => {
                let Some(name) = ui.get::<Button>(*id).map(Button::get_text) else {
                    return;
                };

                if let Some(log) = ui.get_mut::<LogView>(view) {
                    append_for(log, &name);
                }
            }
            Event::Custom(custom) => {
                let Some(activated) = custom.payload::<LineActivated>() else {
                    return;
                };
                let status = children
                    .into_iter()
                    .rev()
                    .find(|&id| ui.get::<Text>(id).is_some());

                if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
                    status.set_text(format!(
                        "Line {}: {}",
                        activated.line,
                        activated.text.trim()
                    ));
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

/// Does what a button of the page does to the view.
///
/// # Arguments
///
/// * `log` - The view.
/// * `name` - The button's label.
fn append_for(log: &mut LogView, name: &str) {
    match name {
        "Info" => log.append("info: formatted 12 files", LogLevel::Info),
        "Warning" => log.append("warning: unused import `std::fmt`", LogLevel::Warning),
        "Error" => log.append("error: could not compile `contact-dialog`", LogLevel::Error),
        "100,000 lines" => {
            for n in 0..100_000 {
                log.append(&format!("   Compiling crate-{n} v0.1.0"), LogLevel::Plain);
            }
        }
        "Clear" => log.clear(),
        _ => {}
    }
}
