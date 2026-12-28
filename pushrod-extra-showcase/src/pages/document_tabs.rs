// Document Tabs Page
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

//! The Document Tabs page: the mockup's main.rs, lib.rs (modified), and notes.md in a wide bar,
//! and the same documents with plan.md in a narrow bar that overflows.  The page answers the
//! bars as an editor would: it closes a tab when asked, unless the document is modified.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::document_tabs::{CloseRequested, DocumentTabs, TabActivated, TabMoved};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The documents the wide bar opens with; the second is modified.
const DOCUMENTS: [&str; 3] = ["main.rs", "lib.rs", "notes.md"];

/// The documents the narrow bar opens with.
const MORE_DOCUMENTS: [&str; 4] = ["main.rs", "lib.rs", "notes.md", "plan.md"];

/// The label of the button that opens a new document.
const NEW_LABEL: &str = "New Tab";

/// The label of the button that saves the active document.
const SAVE_LABEL: &str = "Save";

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("document_tabs.rs")));

/// The Document Tabs page.
#[derive(Debug)]
pub struct DocumentTabsPage;

impl Page for DocumentTabsPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Document Tabs"`.
    fn name(&self) -> &'static str {
        "Document Tabs"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.document_tabs"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.document_tabs"]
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
        "A tab bar for open documents: close buttons, a modified mark, drag to reorder, and overflow."
    }

    /// Builds the page: a wide bar with a line of text in its page, a narrow bar that overflows,
    /// "New Tab" and "Save" buttons, and a line reporting the last tab event.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 400));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Click × or middle-click to close, drag a tab, right-click for more.",
        );

        let mut wide = DocumentTabs::new(DOCUMENTS).at(10, 36).size(500, 150);

        wide.set_modified(1, true);

        let wide = ui.widgets().add_child(root, Box::new(wide));
        let page = ui.get::<DocumentTabs>(wide).and_then(DocumentTabs::page);

        if let Some(page) = page {
            let editor = Text::new("Editing main.rs").at(10, 10).size(470, 18);

            ui.widgets().add_child(page, Box::new(editor));
        }

        label(
            ui,
            root,
            10,
            196,
            500,
            "Narrow: arrows scroll, ▼ lists every tab.",
        );

        let mut narrow = DocumentTabs::new(MORE_DOCUMENTS).at(10, 220).size(300, 90);

        narrow.set_modified(1, true);
        ui.widgets().add_child(root, Box::new(narrow));

        for (x, text) in [(10, NEW_LABEL), (110, SAVE_LABEL)] {
            let button = Button::new(text).at(x, 322).size(90, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("No tab event yet.").at(10, 362).size(500, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Follows the bars' events, as an editor would: an activated tab is shown in the page, a
    /// close request removes the tab unless its document is modified, and a move is reported.
    /// "New Tab" opens and activates a document in the wide bar; "Save" clears the active tab's
    /// modified mark.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(&wide) = children
            .iter()
            .find(|&&id| ui.get::<DocumentTabs>(id).is_some())
        else {
            return;
        };

        if let Event::Clicked { id, .. } = *event
            && children.contains(&id)
            && let Some(text) = ui.get::<Button>(id).map(Button::get_text)
        {
            let message = if text == NEW_LABEL {
                new_document(ui, wide)
            } else {
                save_document(ui, wide)
            };

            set_status(ui, &children, message);
            return;
        }

        let message = if let Some(&TabActivated { id, index }) = event.payload::<TabActivated>() {
            let Some(title) = title_of(ui, id, index) else {
                return;
            };

            if id == wide {
                show_document(ui, wide, &title);
            }

            format!("Activated {title}.")
        } else if let Some(&CloseRequested { id, index }) = event.payload::<CloseRequested>() {
            let Some(bar) = ui.get_mut::<DocumentTabs>(id) else {
                return;
            };
            let title = bar.title(index).unwrap_or_default().to_string();

            // The application's `can_close`: unsaved changes keep the document open.
            if bar.is_modified(index) {
                format!("{title} has unsaved changes: press Save first.")
            } else {
                bar.remove_tab(index);
                format!("Closed {title}.")
            }
        } else if let Some(&TabMoved { id, from, to }) = event.payload::<TabMoved>() {
            let title = title_of(ui, id, to).unwrap_or_default();

            format!("Moved {title} from {from} to {to}.")
        } else {
            return;
        };

        set_status(ui, &children, message);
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

/// Returns a tab's title.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `bar` - The document tabs.
/// * `index` - The tab.
///
/// # Returns
///
/// The title, or `None` if `bar` is not document tabs or has no such tab.
fn title_of(ui: &mut ShowcaseUi<'_>, bar: WidgetId, index: usize) -> Option<String> {
    ui.get::<DocumentTabs>(bar)?.title(index).map(String::from)
}

/// Opens a new document in a bar and makes it active.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `bar` - The document tabs.
///
/// # Returns
///
/// The line to report.
fn new_document(ui: &mut ShowcaseUi<'_>, bar: WidgetId) -> String {
    let Some(bar) = ui.get_mut::<DocumentTabs>(bar) else {
        return String::new();
    };
    let title = format!("untitled-{}.txt", bar.tab_count() + 1);
    let index = bar.add_tab(title.clone());

    bar.set_active(index);
    format!("Opened {title}.")
}

/// Clears the active document's modified mark.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `bar` - The document tabs.
///
/// # Returns
///
/// The line to report.
fn save_document(ui: &mut ShowcaseUi<'_>, bar: WidgetId) -> String {
    let Some(bar) = ui.get_mut::<DocumentTabs>(bar) else {
        return String::new();
    };
    let Some(active) = bar.active() else {
        return "Nothing to save.".to_string();
    };
    let title = bar.title(active).unwrap_or_default().to_string();

    bar.set_modified(active, false);
    format!("Saved {title}.")
}

/// Shows a document's name in the wide bar's page, as an editor would show its text.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `bar` - The wide document tabs.
/// * `title` - The document's title.
fn show_document(ui: &mut ShowcaseUi<'_>, bar: WidgetId, title: &str) {
    let Some(page) = ui.get::<DocumentTabs>(bar).and_then(DocumentTabs::page) else {
        return;
    };
    let editor = ui.widgets().children_of(page).first().copied();

    if let Some(editor) = editor.and_then(|id| ui.get_mut::<Text>(id)) {
        editor.set_text(format!("Editing {title}"));
    }
}

/// Writes the status line, the page's last text.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `children` - The page root's children.
/// * `message` - The line.
fn set_status(ui: &mut ShowcaseUi<'_>, children: &[WidgetId], message: String) {
    let status = children
        .iter()
        .rev()
        .copied()
        .find(|&id| ui.get::<Text>(id).is_some());

    if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
        status.set_text(message);
    }
}
