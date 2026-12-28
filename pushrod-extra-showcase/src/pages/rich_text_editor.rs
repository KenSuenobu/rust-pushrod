// Rich Text Editor Page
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

//! The Rich Text Editor page: the roadmap mockup's meeting notes in an editor, the buttons that
//! format them, a second editor to paste into, and a status line reporting the format at the
//! caret.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::rich_text_editor::{
    Document, Paragraph, ParagraphKind, RichTextEditor, Run,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The document the first editor starts with: the mockup's meeting notes.
pub const NOTES: &str = "# Meeting notes

Bring the signed forms and the [slides](https://example.com/slides).

Agenda

Budget";

/// The text the second editor starts with, ending in the space the pasted words follow.
pub const REMINDER: &str = "Do not forget the ";

/// The address the Link button gives the selection.
pub const LINK: &str = "https://example.com";

/// The buttons above the editor, in the mockup's order: five to a row.
pub const BUTTONS: [&str; 9] = [
    "Bold",
    "Italic",
    "Underline",
    "Heading",
    "Bullets",
    "Numbers",
    "Link",
    "Undo",
    "Redo",
];

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("rich_text_editor.rs")));

/// The Rich Text Editor page.
#[derive(Debug)]
pub struct RichTextEditorPage;

impl Page for RichTextEditorPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Rich Text Editor"`.
    fn name(&self) -> &'static str {
        "Rich Text Editor"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.rich_text_editor"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.rich_text_editor"]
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
        "Editable formatted text: styles, headings, lists, links, undo, and a formatted clipboard."
    }

    /// Builds the page: the buttons that format the selection, an editor of the meeting notes,
    /// a second editor to paste into, and a line reporting the format at the caret.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(470, 372));

        label(
            ui,
            root,
            10,
            10,
            450,
            "Select text, then press a button; Ctrl+B, I, U, Z, and Y work too.",
        );

        // The editor has no toolbar of its own: these buttons call its methods.
        for (n, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name)
                .at(10 + (n % 5) as i32 * 90, 36 + (n / 5) as i32 * 30)
                .size(86, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let notes = RichTextEditor::markdown(NOTES).at(10, 100).size(450, 130);

        ui.widgets().add_child(root, Box::new(notes));
        label(ui, root, 10, 238, 450, "Ctrl+C above, Ctrl+V below");

        // A document made in code keeps the space the pasted words follow.
        let paragraph = Paragraph::new(ParagraphKind::Body).with(Run::new(REMINDER));
        let reminder = RichTextEditor::with_document(Document::from_paragraphs([paragraph]))
            .at(10, 262)
            .size(450, 70);

        ui.widgets().add_child(root, Box::new(reminder));

        let mut status = Text::new("Heading 1").at(10, 344).size(450, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Runs a clicked button on the first editor and gives the editor the keyboard back, then
    /// reports the format at the caret of the editor that changed.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(notes) = children
            .iter()
            .copied()
            .find(|&id| ui.get::<RichTextEditor>(id).is_some())
        else {
            return;
        };
        let changed = match event {
            Event::Clicked { id, .. } if children.contains(id) => {
                let Some(name) = ui.get::<Button>(*id).map(Button::get_text) else {
                    return;
                };

                if let Some(editor) = ui.get_mut::<RichTextEditor>(notes) {
                    press(editor, &name);
                }

                ui.widgets().set_focus(notes);
                notes
            }
            Event::TextChanged { id } | Event::SelectionChanged { id }
                if children.contains(id) && ui.get::<RichTextEditor>(*id).is_some() =>
            {
                *id
            }
            _ => return,
        };
        let Some(format) = ui.get::<RichTextEditor>(changed).map(describe) else {
            return;
        };
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format);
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

/// Does what a button says to the editor: a character style on the selection, a paragraph kind
/// on the paragraphs it touches (pressed again, body text), a link, or undo and redo.
///
/// # Arguments
///
/// * `editor` - The editor.
/// * `name` - The button's text, one of [`BUTTONS`].
fn press(editor: &mut RichTextEditor, name: &str) {
    let kind = editor.paragraph().kind;
    let toggled = |wanted: ParagraphKind| {
        if kind == wanted {
            ParagraphKind::Body
        } else {
            wanted
        }
    };

    match name {
        "Bold" => editor.toggle_bold(),
        "Italic" => editor.toggle_italic(),
        "Underline" => editor.toggle_underline(),
        "Heading" => editor.set_kind(toggled(ParagraphKind::Heading(1))),
        "Bullets" => editor.set_kind(toggled(ParagraphKind::Bullet)),
        "Numbers" => editor.set_kind(toggled(ParagraphKind::Numbered)),
        "Link" => {
            let linked = editor.format().link.is_some();

            editor.set_link((!linked).then_some(LINK));
        }
        "Undo" => {
            editor.undo();
        }
        "Redo" => {
            editor.redo();
        }
        _ => {}
    }
}

/// Describes the format at an editor's caret, as a toolbar would show it.
///
/// # Arguments
///
/// * `editor` - The editor.
///
/// # Returns
///
/// The paragraph's kind, then the character styles that are on: such as
/// `Bullet item, bold, link https://example.com`.
fn describe(editor: &RichTextEditor) -> String {
    let format = editor.format();
    let mut parts = vec![match editor.paragraph().kind {
        ParagraphKind::Body => "Body text".to_string(),
        ParagraphKind::Heading(level) => format!("Heading {level}"),
        ParagraphKind::Bullet => "Bullet item".to_string(),
        ParagraphKind::Numbered => "Numbered item".to_string(),
        ParagraphKind::Code => "Code".to_string(),
        ParagraphKind::Rule => "Rule".to_string(),
    }];

    for (on, name) in [
        (format.bold, "bold"),
        (format.italic, "italic"),
        (format.underline, "underline"),
        (format.code, "code"),
    ] {
        if on {
            parts.push(name.to_string());
        }
    }

    if let Some(link) = format.link {
        parts.push(format!("link {link}"));
    }

    parts.join(", ")
}
