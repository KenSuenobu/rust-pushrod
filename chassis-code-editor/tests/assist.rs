//! Tests for code assistance in the `CodeEditor`: the completion list, hover text, signature
//! help, and errors and warnings drawn as underlines and gutter markers, in a headless window.

#![cfg(feature = "view")]

use std::time::{Duration, Instant};

use chassis_code_editor::gutter::gutter_width;
use chassis_code_editor::style::{ERROR_COLOR, INSET, TEXT_PADDING, TOP_PADDING, WARNING_COLOR};
use chassis_code_editor::{
    AssistPopup, CodeEditor, CompletionItem, CompletionRequested, DecorationKind, Gutter,
    HOVER_DELAY, HoverRequested, InfoKind, SignatureRequested,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::text::KeyBindings;
use pushrod::widget::{Widget, WidgetId};

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// The editor's position in the window.
const AT: i32 = 10;

/// The headless painter's character width for the 13-point code font.
const CHAR: i32 = 6;

/// The line height.
const LINE: i32 = 18;

/// A window with one focused 400 by 200 editor at (10, 10) that logs the assistance requests.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
}

impl Fixture {
    /// Builds the window around an editor on `text`, focuses it, and draws the first frames.
    fn new(text: &str) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(500, 300), 60);

        engine.set_key_bindings(KeyBindings::pc());

        let id = engine.add_widget(CodeEditor::from_text(text).at(AT, AT).size(400, 200));

        engine.on_custom::<CompletionRequested, _>(|log, _, _, asked| {
            log.push(format!("completion {}", asked.offset));
        });
        engine.on_custom::<HoverRequested, _>(|log, _, _, asked| {
            log.push(format!("hover {}", asked.offset));
        });
        engine.on_custom::<SignatureRequested, _>(|log, _, _, asked| {
            log.push(format!("signature {}", asked.offset));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(500, 300)),
            log: Log::new(),
            id,
        };

        fixture.engine.widgets().set_focus(id);
        fixture.frame();
        fixture.frame();
        fixture.log.clear();
        fixture
    }

    /// Draws a frame and delivers the events it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.run_idle(&mut self.log);
    }

    /// Sends an input event, then draws a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Presses a key with modifiers.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Types text.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.into()));
    }

    /// The window point over a line and display column of the text.
    fn point_at(&mut self, line: usize, column: usize) -> Point {
        let lines = self.editor().line_count();
        let left = AT + (INSET + gutter_width(lines)) as i32 + TEXT_PADDING;
        let top = AT + (INSET + TOP_PADDING) as i32;

        point(
            left + column as i32 * CHAR + CHAR / 2,
            top + line as i32 * LINE + LINE / 2,
        )
    }

    /// The editor.
    fn editor(&mut self) -> &mut CodeEditor {
        self.engine
            .widgets()
            .get_as_mut::<CodeEditor>(self.id)
            .unwrap()
    }

    /// The labels the completion list shows.
    fn labels(&mut self) -> Vec<String> {
        self.editor()
            .completions()
            .into_iter()
            .map(|item| item.label.clone())
            .collect()
    }

    /// A popup part, and whether it is hidden.
    fn popup(&mut self, info: bool) -> (Vec<(String, String)>, bool) {
        let parts = self.editor().typed_parts();
        let id = if info { parts.info } else { parts.completion };
        let widget = self.engine.widgets().get_as::<AssistPopup>(id).unwrap();

        (widget.rows().to_vec(), widget.is_hidden())
    }
}

/// Some completions of a `String`.
fn items() -> Vec<CompletionItem> {
    vec![
        CompletionItem::new("len").with_detail("fn(&self) -> usize"),
        CompletionItem::new("push").with_detail("fn(&mut self, char)"),
        CompletionItem::new("push_str").with_detail("fn(&mut self, &str)"),
    ]
}

#[test]
fn typing_a_dot_or_a_path_separator_asks_for_completions() {
    let mut f = Fixture::new("");

    f.type_text("name.");
    assert_eq!(f.log, vec!["completion 5"]);

    f.log.clear();
    f.type_text("x Vec:");
    assert!(f.log.is_empty());
    f.type_text(":");
    assert_eq!(f.log, vec!["completion 12"]);

    f.log.clear();
    f.key(Key::Char(' '), Modifiers::CTRL);
    assert_eq!(f.log, vec!["completion 12"]);
    assert_eq!(f.editor().text(), "name.x Vec::");
}

#[test]
fn the_list_follows_typing_and_return_puts_the_choice_in_place() {
    let mut f = Fixture::new("name.");

    f.key(Key::End, Modifiers::empty());
    f.editor().show_completions(5, items());
    f.frame();
    assert_eq!(f.labels(), vec!["len", "push", "push_str"]);

    let (rows, hidden) = f.popup(false);

    assert!(!hidden);
    assert_eq!(rows[0], ("len".into(), "fn(&self) -> usize".into()));

    f.type_text("pu");
    assert_eq!(f.labels(), vec!["push", "push_str"]);

    f.key(Key::Down, Modifiers::empty());
    assert_eq!(
        f.editor().selected_completion().map(|i| i.label.clone()),
        Some("push_str".into())
    );

    f.key(Key::Return, Modifiers::empty());
    assert_eq!(f.editor().text(), "name.push_str");
    assert!(f.editor().completions().is_empty());
    assert!(f.popup(false).1);
}

#[test]
fn escape_and_non_name_characters_close_the_list() {
    let mut f = Fixture::new("name.");

    f.key(Key::End, Modifiers::empty());
    f.editor().show_completions(5, items());
    f.frame();
    f.key(Key::Escape, Modifiers::empty());
    assert!(f.editor().completions().is_empty());
    // Escape closed the list; it did not reach the text.
    assert_eq!(f.editor().text(), "name.");

    f.editor().show_completions(5, items());
    f.frame();
    f.type_text(" ");
    assert!(f.editor().completions().is_empty());

    // Nothing that matches: nothing opens.
    f.editor().show_completions(6, vec![]);
    f.frame();
    assert!(f.editor().completions().is_empty());
}

#[test]
fn a_click_on_the_list_chooses_an_item() {
    let mut f = Fixture::new("name.");

    f.key(Key::End, Modifiers::empty());
    f.editor().show_completions(5, items());
    f.frame();

    // The list is below the line, one row per item: the second row is `push`.
    let at = f.point_at(2, 6);

    f.send(InputEvent::MouseDown {
        position: at,
        button: MouseButton::Left,
        clicks: 1,
    });
    assert_eq!(f.editor().text(), "name.push");
}

#[test]
fn typing_a_parenthesis_asks_for_the_signature_and_closing_it_hides_it() {
    let mut f = Fixture::new("");

    f.type_text("call(");
    assert_eq!(f.log, vec!["signature 5"]);

    f.editor()
        .show_info(5, "fn call(a: u32, b: u32)", InfoKind::Signature);
    f.frame();
    assert_eq!(
        f.editor().info(),
        Some(("fn call(a: u32, b: u32)", InfoKind::Signature))
    );
    assert!(!f.popup(true).1);

    f.log.clear();
    f.type_text("1,");
    assert_eq!(f.log, vec!["signature 7"]);
    assert!(f.editor().info().is_some());

    f.type_text(" 2)");
    assert!(f.editor().info().is_none());
    assert!(f.popup(true).1);
}

#[test]
fn a_resting_pointer_asks_for_hover_text() {
    let mut f = Fixture::new("let total = price;");
    let at = f.point_at(0, 5);

    f.send(InputEvent::MouseMove { position: at });

    let start = Instant::now();

    f.engine.advance(start, &mut f.log);
    f.engine
        .advance(start + HOVER_DELAY + Duration::from_millis(50), &mut f.log);
    assert_eq!(f.log, vec!["hover 6"]);

    // Asked once while it rests over the same name.
    f.engine.advance(start + 3 * HOVER_DELAY, &mut f.log);
    assert_eq!(f.log.len(), 1);

    f.editor().show_info(6, "let total: u32", InfoKind::Hover);
    f.frame();
    assert_eq!(
        f.popup(true).0,
        vec![("let total: u32".into(), String::new())]
    );

    // Moving onto another name closes it.
    let away = f.point_at(0, 14);

    f.send(InputEvent::MouseMove { position: away });
    assert!(f.editor().info().is_none());
}

#[test]
fn errors_and_warnings_are_underlined_and_marked_in_the_gutter() {
    let mut f = Fixture::new("let a = 1;\nlet b = 2;\nlet c = 3;");

    f.editor()
        .add_decoration(4..5, DecorationKind::ErrorUnderline);
    f.editor().add_decoration(4..5, DecorationKind::ErrorMarker);
    f.editor()
        .add_decoration(15..15, DecorationKind::WarningUnderline);
    f.editor()
        .add_decoration(15..15, DecorationKind::WarningMarker);
    // A plain marker on the error's line gives way to the error's.
    f.editor()
        .add_decoration(0..1, DecorationKind::GutterMarker);
    f.frame();

    let gutter_id = f.editor().gutter();
    let gutter = f.engine.widgets().get_as::<Gutter>(gutter_id).unwrap();

    assert_eq!(gutter.markers(), &[0, 1]);
    assert_eq!(gutter.marker_color(0), Some(ERROR_COLOR));
    assert_eq!(gutter.marker_color(1), Some(WARNING_COLOR));
    assert_eq!(gutter.marker_color(2), None);

    let lines = f.editor().text_area();
    let underlined: Vec<_> = lines
        .into_iter()
        .filter_map(|id| {
            let line = f
                .engine
                .widgets()
                .get_as::<chassis_code_editor::EditorLine>(id)?;

            Some((line.line_index()?, line.underlined_columns().to_vec()))
        })
        .filter(|(_, underlines)| !underlines.is_empty())
        .collect();

    assert!(underlined.contains(&(0, vec![(4..5, ERROR_COLOR)])));
    assert!(underlined.contains(&(1, vec![(4..4, WARNING_COLOR)])));
    assert_eq!(underlined.len(), 2);
}
