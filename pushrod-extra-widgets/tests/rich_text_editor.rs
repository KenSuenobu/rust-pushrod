// Rich Text Editor Tests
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

//! Tests that drive two rich text editors through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which lays the text out with the
//! painter and arranges the scroll bars), and the queued events reach the callbacks.

use std::sync::Mutex;
use std::time::Instant;

use pushrod::accessibility::Role;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::TextJustify;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::rich_text_editor::{Document, Image, ParagraphKind, RichTextEditor};
use pushrod_extra_widgets::rich_text_view::RichTextView;
use pushrod_widgets::link_label::LINK_COLOR;

/// The window's width and height.
const WINDOW: (u32, u32) = (440, 440);

/// Where the first editor is in the window; the second is 210 pixels below it.
const AT: Point = Point { x: 10, y: 10 };

/// How far below the first editor the second one is.
const SECOND: i32 = 210;

/// A document that uses everything Markdown can say of one.
const NOTES: &str = "# Meeting notes\n\n\
                     Bring the **signed forms** and the *slides*: see the \
                     [agenda](https://example.com/agenda) and run `cargo doc`.\n\n\
                     - Budget\n\
                     - Schedule\n  1. Design\n  2. Build\n\n\
                     ```\nlet total = 42;\n```\n\n\
                     ---\n\n\
                     ## Next\n\n\
                     ![the plan](images/plan.png) is attached.";

/// The editors of this test program share the memory of what was last copied: the tests that
/// copy hold this while they do.
static CLIPBOARD: Mutex<()> = Mutex::new(());

/// What the application's callbacks counted.
#[derive(Default)]
struct Log {
    /// How many times the first editor's document was edited.
    edits: usize,
    /// How many times its caret, selection, or format changed.
    selections: usize,
}

/// A window holding two rich text editors, one above the other.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    first: WidgetId,
    second: WidgetId,
}

impl Fixture {
    /// Builds the window, and draws it.
    ///
    /// # Arguments
    ///
    /// * `markdown` - The first editor's document; the second one is empty.
    fn new(markdown: &str) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let first = engine.add_widget(
            RichTextEditor::markdown(markdown)
                .at(AT.x, AT.y)
                .size(420, 200),
        );
        let second =
            engine.add_widget(RichTextEditor::new().at(AT.x, AT.y + SECOND).size(420, 200));

        engine.on_text_change(first, |log: &mut Log, _ui| log.edits += 1);
        engine.on_selection_change(first, |log: &mut Log, _ui| log.selections += 1);

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Log::default(),
            first,
            second,
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Returns an editor.
    fn editor(&mut self, id: WidgetId) -> &mut RichTextEditor {
        self.engine
            .widgets()
            .get_as_mut::<RichTextEditor>(id)
            .unwrap()
    }

    /// Returns the first editor.
    fn first(&mut self) -> &mut RichTextEditor {
        self.editor(self.first)
    }

    /// Returns the second editor.
    fn second(&mut self) -> &mut RichTextEditor {
        self.editor(self.second)
    }

    /// Gives an editor the keyboard focus.
    fn focus(&mut self, id: WidgetId) {
        assert!(self.engine.widgets().set_focus(id));
        self.frame();
    }

    /// Sends one input event and draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Presses a key with modifier keys held.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Types text, as the keyboard's input method delivers it.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.to_string()));
    }

    /// Returns what the first editor paints.
    fn painted(&mut self) -> Vec<PaintCall> {
        let mut painter = RecordingPainter::default();

        self.first().paint(&mut painter);
        painter.calls
    }

    /// Finds where a piece of the first editor's text is drawn.
    ///
    /// # Returns
    ///
    /// The middle of its first character, in window coordinates.
    fn find(&mut self, text: &str) -> Point {
        self.painted()
            .iter()
            .find_map(|call| match call {
                PaintCall::Text(bounds, msg, _) if msg.starts_with(text) => Some(point(
                    AT.x + bounds.x + 3,
                    AT.y + bounds.y + bounds.h as i32 / 2,
                )),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{text:?} is not drawn"))
    }

    /// Presses the left button at one position and releases it at another.
    ///
    /// # Arguments
    ///
    /// * `from` - Where the button goes down, in window coordinates.
    /// * `to` - Where it goes up.
    /// * `clicks` - The click count: 2 for a double-click.
    fn drag(&mut self, from: Point, to: Point, clicks: u8) {
        self.send(InputEvent::MouseMove { position: from });
        self.send(InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks,
        });
        self.send(InputEvent::MouseMove { position: to });
        self.send(InputEvent::MouseUp {
            position: to,
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Copies the first editor's selection with Ctrl+C, and pastes it into the second with
    /// Ctrl+V, standing in for the system clipboard between the two.
    ///
    /// # Arguments
    ///
    /// * `paste` - The modifier keys held with V.
    ///
    /// # Returns
    ///
    /// The plain text that went through the clipboard.
    fn copy_across(&mut self, paste: Modifiers) -> String {
        self.focus(self.first);
        self.key(Key::Char('c'), Modifiers::CTRL);

        let text = self
            .engine
            .widgets()
            .take_clipboard_write()
            .expect("Ctrl+C puts the selection on the clipboard");

        self.focus(self.second);
        self.key(Key::Char('v'), paste);
        assert_eq!(self.engine.widgets().take_paste_requests(), [self.second]);

        // The engine answers the request with the clipboard's text.
        self.engine
            .widgets()
            .deliver_paste(self.second, text.clone());
        self.frame();
        text
    }
}

#[test]
fn typing_return_and_backspace_edit_the_document_and_tell_the_application() {
    let mut fixture = Fixture::new("");

    fixture.focus(fixture.first);
    fixture.type_text("Hello");
    fixture.key(Key::Return, Modifiers::empty());
    fixture.type_text("World");
    fixture.key(Key::Backspace, Modifiers::empty());

    assert_eq!(fixture.first().text(), "Hello\nWorl");
    assert_eq!(fixture.first().caret(), 10);
    assert_eq!(fixture.first().document().paragraphs().len(), 2);
    assert_eq!(fixture.log.edits, 4);
    assert_eq!(fixture.log.selections, 4);

    // Shift+Return starts a line, not a paragraph; Ctrl+Backspace erases a word.
    fixture.key(Key::Return, Modifiers::SHIFT);
    fixture.type_text("more words");
    fixture.key(Key::Backspace, Modifiers::CTRL);

    assert_eq!(fixture.first().text(), "Hello\nWorl\nmore ");
    assert_eq!(fixture.first().document().paragraphs().len(), 2);

    fixture.key(Key::Home, Modifiers::CTRL);
    fixture.key(Key::Delete, Modifiers::empty());
    assert_eq!(fixture.first().text(), "ello\nWorl\nmore ");
}

#[test]
fn styles_lists_and_links_are_applied_and_undone() {
    const PLAIN: &str = "Bring the forms\n\nAgenda\n\nBudget";

    let mut fixture = Fixture::new(PLAIN);

    fixture.focus(fixture.first);

    // A character style, from the keyboard: "forms" bold and underlined.
    fixture.first().select(10, 15);
    fixture.key(Key::Char('b'), Modifiers::CTRL);
    assert_eq!(
        fixture.first().to_markdown(),
        "Bring the **forms**\n\nAgenda\n\nBudget"
    );

    fixture.key(Key::Char('u'), Modifiers::CTRL);
    assert!(fixture.first().format().underline);
    assert!(fixture.first().to_html().contains("<b><u>forms</u></b>"));

    // A list, as a toolbar button makes one: the two paragraphs the selection touches.
    fixture.first().select(18, 25);
    fixture.first().set_kind(ParagraphKind::Numbered);
    assert_eq!(
        fixture.first().to_markdown(),
        "Bring the **forms**\n\n1. Agenda\n2. Budget"
    );

    // A link.
    fixture.first().select(0, 5);
    fixture.first().set_link(Some("https://example.com/bring"));

    let formatted = "[Bring](https://example.com/bring) the **forms**\n\n1. Agenda\n2. Budget";

    assert_eq!(fixture.first().to_markdown(), formatted);
    assert_eq!(
        fixture.first().format().link.as_deref(),
        Some("https://example.com/bring")
    );

    // Each is one step back, whether the keyboard or a method made it.
    fixture.key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(
        fixture.first().to_markdown(),
        "Bring the **forms**\n\n1. Agenda\n2. Budget"
    );

    fixture.key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(
        fixture.first().to_markdown(),
        "Bring the **forms**\n\nAgenda\n\nBudget"
    );

    fixture.key(Key::Char('z'), Modifiers::CTRL);
    assert!(!fixture.first().to_html().contains("<u>"));

    fixture.key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(fixture.first().to_markdown(), PLAIN);
    assert!(!fixture.first().can_undo());

    // And forward again, with Ctrl+Y and Ctrl+Shift+Z.
    fixture.key(Key::Char('y'), Modifiers::CTRL);
    fixture.key(Key::Char('y'), Modifiers::CTRL);
    fixture.key(Key::Char('z'), Modifiers::CTRL | Modifiers::SHIFT);
    fixture.key(Key::Char('z'), Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(fixture.first().to_markdown(), formatted);
    assert!(fixture.first().to_html().contains("<u>"));
    assert!(!fixture.first().can_redo());

    // The keyboard's edits reached the application: two styles, four undos, four redos.
    assert_eq!(fixture.log.edits, 10);
}

#[test]
fn copy_and_paste_keep_the_formatting_between_two_editors() {
    let _clipboard = CLIPBOARD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut fixture = Fixture::new(NOTES);

    // Formatting Markdown cannot say travels too.
    fixture.first().select(0, 7);
    fixture.first().set_color(Some(Color::RGB(176, 0, 0)));
    fixture.first().set_font_size(Some(26));
    fixture.first().set_alignment(TextJustify::Center);

    fixture.first().select_all();

    let text = fixture.copy_across(Modifiers::CTRL);

    // The clipboard holds plain text, for every other application.
    assert!(text.starts_with("Meeting notes\nBring the signed forms and the slides"));
    assert!(text.contains("the plan is attached."));

    let copied = fixture.first().document().clone();

    assert_eq!(fixture.second().document(), &copied);
    assert!(fixture.second().to_html().contains("color: #b00000"));

    // A part of a paragraph goes into a paragraph, with its styles.
    let start = fixture.first().text().find("signed").unwrap();

    fixture
        .second()
        .set_document(Document::from_markdown("Remember:"));
    fixture.second().select(9, 9);
    fixture.first().select(start - 5, start + 12);
    fixture.copy_across(Modifiers::CTRL);

    assert_eq!(
        fixture.second().to_markdown(),
        "Remember: the **signed forms**"
    );

    // Pasting it formatted is one step to undo.
    fixture.key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(fixture.second().to_markdown(), "Remember:");
}

#[test]
fn text_from_elsewhere_and_ctrl_shift_v_paste_plain() {
    let _clipboard = CLIPBOARD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut fixture = Fixture::new("Some **bold** text");

    fixture.first().select_all();
    fixture.copy_across(Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(fixture.second().to_markdown(), "Some bold text");

    // Text another application copied has no formatting to remember: each line is a paragraph.
    let second = fixture.second;

    fixture
        .engine
        .widgets()
        .deliver_paste(second, " and\r\nmore".to_string());
    fixture.frame();

    assert_eq!(fixture.second().text(), "Some bold text and\nmore");
    assert_eq!(fixture.second().document().paragraphs().len(), 2);

    // Ctrl+X copies, and erases.
    fixture.second().select(0, 5);
    fixture.key(Key::Char('x'), Modifiers::CTRL);
    assert_eq!(
        fixture.engine.widgets().take_clipboard_write().as_deref(),
        Some("Some ")
    );
    assert_eq!(fixture.second().text(), "bold text and\nmore");
}

#[test]
fn markdown_round_trips_for_the_supported_subset() {
    let mut fixture = Fixture::new(NOTES);

    assert_eq!(fixture.first().to_markdown(), NOTES);

    // An edited document reads back as itself, too.
    fixture.focus(fixture.first);
    fixture.key(Key::End, Modifiers::CTRL);
    fixture.key(Key::Return, Modifiers::empty());
    fixture.key(Key::Char('b'), Modifiers::CTRL);
    fixture.type_text("Done *soon*");

    let markdown = fixture.first().to_markdown();

    assert!(markdown.ends_with("is attached.\n\n**Done \\*soon\\***"));
    assert_eq!(
        &Document::from_markdown(&markdown),
        fixture.first().document()
    );

    // What the editor holds, the rich text view shows.
    let view = RichTextView::blocks(fixture.first().document().to_blocks());

    assert!(
        view.text()
            .starts_with("Meeting notes\nBring the signed forms")
    );
}

#[test]
fn html_carries_everything_the_document_holds() {
    let mut fixture = Fixture::new(NOTES);

    fixture.first().select(0, 7);
    fixture.first().toggle_underline();
    fixture.first().set_font_family(Some("Serif"));
    fixture.first().set_alignment(TextJustify::Trailing);

    let html = fixture.first().to_html();
    let document = fixture.first().document().clone();

    assert!(html.starts_with(
        "<h1 style=\"text-align: right\"><span style=\"font-family: Serif\"><u>Meeting</u></span> notes</h1>"
    ));

    fixture.second().set_html(&html);
    assert_eq!(fixture.second().document(), &document);
}

#[test]
fn the_mouse_places_the_caret_and_selects() {
    let mut fixture = Fixture::new("First paragraph here\n\nSecond one");
    let second = fixture.find("Second");
    let paragraph = fixture.find("paragraph");

    fixture.drag(second, second, 1);
    assert_eq!(fixture.first().caret(), 21);
    assert_eq!(fixture.first().selection(), None);

    // A drag selects; the caret is where the button went up.
    fixture.drag(paragraph, second, 1);
    assert_eq!(fixture.first().selection(), Some((6, 21)));
    assert_eq!(
        fixture.first().selected_text().as_deref(),
        Some("paragraph here\n")
    );

    // A double-click selects the word, a triple-click the paragraph.
    fixture.drag(paragraph, paragraph, 2);
    assert_eq!(
        fixture.first().selected_text().as_deref(),
        Some("paragraph")
    );

    fixture.drag(paragraph, paragraph, 3);
    assert_eq!(
        fixture.first().selected_text().as_deref(),
        Some("First paragraph here")
    );

    // Shift-click extends from where the selection started.
    fixture.drag(paragraph, paragraph, 1);
    fixture.send(InputEvent::ModifiersChanged(Modifiers::SHIFT));
    fixture.drag(second, second, 1);
    fixture.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    assert_eq!(fixture.first().selection(), Some((6, 21)));
}

#[test]
fn the_keyboard_moves_the_caret_and_selects() {
    let mut fixture = Fixture::new("one two\n\nthree four five");

    fixture.focus(fixture.first);

    let moves = fixture.log.selections;

    fixture.key(Key::Right, Modifiers::empty());
    fixture.key(Key::Right, Modifiers::CTRL);
    assert_eq!(fixture.first().caret(), 3);
    assert_eq!(fixture.log.selections, moves + 2);

    fixture.key(Key::End, Modifiers::empty());
    assert_eq!(fixture.first().caret(), 7);

    // Down keeps the horizontal place; Up comes back to it.
    fixture.key(Key::Down, Modifiers::empty());
    assert_eq!(fixture.first().caret(), 15);
    fixture.key(Key::Up, Modifiers::empty());
    assert_eq!(fixture.first().caret(), 7);

    fixture.key(Key::Home, Modifiers::empty());
    fixture.key(Key::Right, Modifiers::SHIFT | Modifiers::CTRL);
    assert_eq!(fixture.first().selected_text().as_deref(), Some("one"));

    // An arrow without Shift goes to that end of the selection.
    fixture.key(Key::Right, Modifiers::empty());
    assert_eq!(fixture.first().caret(), 3);
    assert_eq!(fixture.first().selection(), None);

    fixture.key(Key::End, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(
        fixture.first().selected_text().as_deref(),
        Some(" two\nthree four five")
    );

    fixture.key(Key::Char('a'), Modifiers::CTRL);
    assert_eq!(fixture.first().selection(), Some((0, 23)));

    // Typing replaces the selection.
    fixture.type_text("x");
    assert_eq!(fixture.first().text(), "x");
}

#[test]
fn tab_nests_a_list_item_and_shift_tab_brings_it_out() {
    let mut fixture = Fixture::new("- one\n- two");

    fixture.focus(fixture.first);
    fixture.key(Key::End, Modifiers::CTRL);
    fixture.key(Key::Tab, Modifiers::empty());
    assert_eq!(fixture.first().paragraph().depth, 1);
    assert_eq!(fixture.first().to_markdown(), "- one\n  - two");

    fixture.key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(fixture.first().paragraph().depth, 0);

    fixture.key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(fixture.first().paragraph().kind, ParagraphKind::Body);
    assert_eq!(fixture.first().to_markdown(), "- one\n\ntwo");

    // Outside a list, Tab is not the editor's: the focus moves on.
    fixture.key(Key::Tab, Modifiers::empty());
    assert_eq!(fixture.first().text(), "one\ntwo");
    assert_eq!(fixture.engine.widgets().focused(), Some(fixture.second));
}

#[test]
fn the_document_is_drawn_with_its_styles_selection_and_caret() {
    let mut fixture = Fixture::new(NOTES);

    fixture.first().select(0, 0);
    fixture.first().set_alignment(TextJustify::Center);
    fixture.focus(fixture.first);

    let calls = fixture.painted();
    let texts = calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, msg, _) => Some(msg.as_str()),
            _ => None,
        })
        .collect::<String>();

    assert!(texts.contains("Meeting"));
    assert!(texts.contains("signed"));
    assert!(texts.contains("•"));
    assert!(texts.contains("1."));

    // The link is underlined in the link color.
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, PaintCall::Line(_, _, color) if *color == LINK_COLOR))
    );

    // The centered heading starts to the right of the body text.
    let left = |text: &str| {
        calls.iter().find_map(|call| match call {
            PaintCall::Text(bounds, msg, _) if msg.starts_with(text) => Some(bounds.x),
            _ => None,
        })
    };

    assert!(left("Meeting") > left("Bring"));

    // With the focus, the caret is a one-pixel line, where the heading starts.
    let caret = calls.iter().find_map(|call| match call {
        PaintCall::FillRect(bounds, color) if bounds.w == 1 && *color == Color::BLACK => {
            Some(*bounds)
        }
        _ => None,
    });

    assert_eq!(caret.map(|bounds| bounds.x), left("Meeting"));
    assert_eq!(fixture.first().accessibility().role, Role::TextInput);

    // Selected text is drawn again, inverted.
    fixture.first().select(0, 7);

    let inverted = fixture.painted().iter().any(
        |call| matches!(call, PaintCall::Text(_, msg, color) if msg == "Meeting" && *color == Color::WHITE),
    );

    assert!(inverted);
}

#[test]
fn an_image_is_drawn_at_its_size_and_written_to_markdown() {
    let mut fixture = Fixture::new("Logo");

    fixture.first().select(4, 4);
    fixture.first().insert_image(Image {
        path: "images/logo.png".to_string(),
        alt: "Pushrod".to_string(),
        size: Some(size(48, 24)),
    });

    assert_eq!(
        fixture.first().to_markdown(),
        "Logo![Pushrod](images/logo.png)"
    );
    assert_eq!(fixture.first().caret(), 5);

    let drawn = fixture.painted().iter().any(|call| {
        matches!(call, PaintCall::Image(path, bounds)
            if path == "images/logo.png" && (bounds.w, bounds.h) == (48, 24))
    });

    assert!(drawn);

    // It is one character: Backspace erases it, and undo brings it back.
    fixture.focus(fixture.first);
    fixture.key(Key::Backspace, Modifiers::empty());
    assert_eq!(fixture.first().to_markdown(), "Logo");
    fixture.key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(
        fixture.first().selected_text(),
        None,
        "the caret is back after the image"
    );
    assert!(fixture.first().to_markdown().contains("![Pushrod]"));
}

#[test]
fn a_read_only_editor_selects_and_copies_but_does_not_change() {
    let _clipboard = CLIPBOARD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut fixture = Fixture::new("Fixed **text**");

    fixture.first().set_read_only(true);
    fixture.focus(fixture.first);
    fixture.type_text("typed");
    fixture.key(Key::Backspace, Modifiers::empty());
    fixture.key(Key::Char('b'), Modifiers::CTRL);
    fixture.key(Key::Return, Modifiers::empty());

    assert_eq!(fixture.first().to_markdown(), "Fixed **text**");
    assert_eq!(fixture.log.edits, 0);

    fixture.key(Key::Char('a'), Modifiers::CTRL);
    fixture.key(Key::Char('c'), Modifiers::CTRL);
    assert_eq!(
        fixture.engine.widgets().take_clipboard_write().as_deref(),
        Some("Fixed text")
    );

    // No caret is drawn.
    let caret = fixture
        .painted()
        .iter()
        .any(|call| matches!(call, PaintCall::FillRect(bounds, _) if bounds.w == 1));

    assert!(!caret);
}

#[test]
fn a_long_document_scrolls_and_keeps_the_caret_in_view() {
    let long = (0..40)
        .map(|n| format!("Paragraph {n} of the minutes."))
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut fixture = Fixture::new(&long);
    let max = fixture.first().max_scroll();

    assert!(max > 0);
    assert_eq!(fixture.first().scroll_offset(), 0);

    fixture.focus(fixture.first);
    fixture.key(Key::End, Modifiers::CTRL);
    assert_eq!(fixture.first().scroll_offset(), max);

    fixture.key(Key::PageUp, Modifiers::empty());
    assert!(fixture.first().scroll_offset() < max);

    fixture.key(Key::Home, Modifiers::CTRL);
    assert_eq!(fixture.first().scroll_offset(), 0);

    // The wheel scrolls without moving the caret.
    let middle = point(AT.x + 100, AT.y + 60);

    fixture.send(InputEvent::MouseMove { position: middle });
    fixture.send(InputEvent::wheel(point(0, -1)));
    assert!(fixture.first().scroll_offset() > 0);
    assert_eq!(fixture.first().caret(), 0);

    // Typing brings the caret back into view.
    fixture.type_text("x");
    assert_eq!(fixture.first().scroll_offset(), 0);
}
