//! Tests for auto-indent and bracket matching: the editing core's rules and the `CodeEditor`
//! that applies them to Return and typing and boxes the brackets, in a headless window.

use chassis_code_editor::{Command, EditorState, Highlighter, IndentUnit, Movement, RUST};

/// An editor on `text` with the caret at the end.
fn editor_at_end(text: &str) -> EditorState {
    let mut editor = EditorState::from_text(text);

    editor.execute(Command::Move(Movement::DocumentEnd));
    editor
}

#[test]
fn return_copies_the_indentation() {
    let mut editor = editor_at_end("fn f() {\n    let x = 1;");

    editor.execute(Command::NewLine);
    assert_eq!(editor.document().text(), "fn f() {\n    let x = 1;\n    ");
    assert_eq!(editor.selection().caret(), editor.document().len());
}

#[test]
fn return_after_an_opening_bracket_indents_one_level() {
    for (text, expected) in [
        ("fn f() {", "fn f() {\n    "),
        ("    call(", "    call(\n        "),
        ("let a = [  ", "let a = [  \n    "),
    ] {
        let mut editor = editor_at_end(text);

        editor.execute(Command::NewLine);
        assert_eq!(editor.document().text(), expected);
    }
}

#[test]
fn the_indent_unit_is_set_per_document() {
    let mut tabs = editor_at_end("if x {");
    let mut two = editor_at_end("if x {");

    tabs.set_indent_unit(IndentUnit::Tab);
    two.set_indent_unit(IndentUnit::Spaces(2));
    tabs.execute(Command::NewLine);
    two.execute(Command::NewLine);

    assert_eq!(tabs.document().text(), "if x {\n\t");
    assert_eq!(two.document().text(), "if x {\n  ");
    assert_eq!(EditorState::default().indent_unit(), IndentUnit::Spaces(4));
}

#[test]
fn return_between_a_bracket_pair_puts_the_closer_on_its_own_line() {
    let mut editor = EditorState::from_text("    if x {}");

    editor.execute(Command::Move(Movement::DocumentEnd));
    editor.execute(Command::Move(Movement::CharLeft));
    editor.execute(Command::NewLine);

    assert_eq!(editor.document().text(), "    if x {\n        \n    }");
    assert_eq!(editor.selection().caret(), 19);
}

#[test]
fn a_closing_bracket_on_a_blank_line_outdents_it() {
    let mut editor = editor_at_end("fn f() {\n    ");

    editor.execute(Command::Type("}".into()));
    assert_eq!(editor.document().text(), "fn f() {\n}");
    assert_eq!(editor.selection().caret(), editor.document().len());

    // Anywhere else it is typed as it is.
    let mut editor = editor_at_end("    x ");

    editor.execute(Command::Type("}".into()));
    assert_eq!(editor.document().text(), "    x }");

    let mut editor = editor_at_end("fn f() {\n    ");

    editor.execute(Command::Type("x".into()));
    assert_eq!(editor.document().text(), "fn f() {\n    x");
}

#[test]
fn undo_reverts_an_auto_indented_return_in_one_step() {
    let mut editor = editor_at_end("fn f() {");

    editor.execute(Command::NewLine);
    editor.undo();
    assert_eq!(editor.document().text(), "fn f() {");
    assert_eq!(editor.selection().caret(), 8);
}

#[test]
fn guarded_text_refuses_auto_indent() {
    let mut editor = editor_at_end("fn f() {");

    editor.add_guarded_range(0..8);
    editor.execute(Command::Move(Movement::CharLeft));
    assert!(editor.try_execute(Command::NewLine).is_err());
    assert_eq!(editor.document().text(), "fn f() {");
}

#[test]
fn brackets_in_strings_and_comments_are_ignored() {
    let text = "fn f() {\n    let s = \"{\";\n    // }\n    let c = '}';\n}";
    let mut state = EditorState::from_text(text);
    let mut highlighter = Highlighter::new(state.document());

    highlighter.set_language(Some(RUST)).unwrap();

    // Return after a bracket in a string does not indent.
    let string_brace = text.find("\"{\"").unwrap() + 2;
    let quoted = EditorState::from_text("let s = \"{\"");
    let mut quoted_highlighter = Highlighter::new(quoted.document());

    quoted_highlighter.set_language(Some(RUST)).unwrap();

    let mut quoted = quoted;

    quoted.execute(Command::Move(Movement::DocumentEnd));
    quoted
        .try_execute_in(Command::NewLine, &mut |at| quoted_highlighter.is_code(at))
        .unwrap();
    assert_eq!(quoted.document().text(), "let s = \"{\"\n");
    assert!(!highlighter.is_code(string_brace));

    // The braces of the function pair up across the string, comment, and char literal.
    state.set_selection(chassis_code_editor::Selection::caret_at(8));
    assert_eq!(
        chassis_code_editor::indent::match_bracket(state.document(), 8, &mut |at| {
            highlighter.is_code(at)
        }),
        Some((7, text.len() - 1))
    );
}

#[cfg(feature = "view")]
mod view {
    use chassis_code_editor::{CodeEditor, EditorLine, IndentUnit};
    use pushrod::backend::headless::HeadlessBackend;
    use pushrod::engine::Engine;
    use pushrod::geometry::size;
    use pushrod::input::{InputEvent, Key, Modifiers};
    use pushrod::widget::WidgetId;

    /// What the callbacks saw.
    type Log = Vec<String>;

    /// A window with one focused editor on Rust text.
    struct Fixture {
        engine: Engine<Log>,
        backend: HeadlessBackend,
        log: Log,
        id: WidgetId,
    }

    impl Fixture {
        fn new(text: &str) -> Self {
            let mut engine: Engine<Log> = Engine::new(size(500, 300), 60);
            let id = engine.add_widget(
                CodeEditor::from_text(text)
                    .language("rust")
                    .at(10, 10)
                    .size(400, 200),
            );

            engine.on_text_change(id, |log, _| log.push("TextChanged".into()));
            engine.widgets().set_focus(id);

            let mut fixture = Self {
                engine,
                backend: HeadlessBackend::new(size(500, 300)),
                log: Log::new(),
                id,
            };

            fixture.frame();
            fixture.frame();
            fixture
        }

        fn frame(&mut self) {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.log);
        }

        fn send(&mut self, event: InputEvent) {
            self.engine.dispatch(event, &mut self.log);
            self.frame();
        }

        fn key(&mut self, key: Key) {
            self.send(InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            });
        }

        fn editor(&mut self) -> &mut CodeEditor {
            self.engine
                .widgets()
                .get_as_mut::<CodeEditor>(self.id)
                .unwrap()
        }

        /// The boxed columns on a line.
        fn boxed(&mut self, line: usize) -> Vec<std::ops::Range<usize>> {
            let ids = self.editor().text_area();

            for id in ids {
                let widget = self.engine.widgets().get_as::<EditorLine>(id).unwrap();

                if widget.line_index() == Some(line) {
                    return widget.bracket_columns().to_vec();
                }
            }
            panic!("line {line} is not shown");
        }
    }

    #[test]
    fn return_and_closing_bracket_in_the_window() {
        let mut f = Fixture::new("fn f() {");

        f.key(Key::End);
        f.key(Key::Return);
        assert_eq!(f.editor().text(), "fn f() {\n    ");
        assert!(f.log.contains(&"TextChanged".to_string()));

        f.send(InputEvent::Text("}".into()));
        assert_eq!(f.editor().text(), "fn f() {\n}");
    }

    #[test]
    fn the_indent_unit_follows_the_tab_width_until_set() {
        let mut f = Fixture::new("x {");

        f.editor().set_tab_width(2);
        assert_eq!(f.editor().get_indent_unit(), IndentUnit::Spaces(2));
        f.editor().set_indent_unit(IndentUnit::Tab);
        f.editor().set_tab_width(8);
        assert_eq!(f.editor().get_indent_unit(), IndentUnit::Tab);

        f.key(Key::End);
        f.key(Key::Return);
        assert_eq!(f.editor().text(), "x {\n\t");
    }

    #[test]
    fn the_bracket_at_the_caret_and_its_partner_are_boxed() {
        let mut f = Fixture::new("fn f() {\n    g(\"}\");\n}");

        // Caret after the opening brace on line 0.
        f.key(Key::Right);
        for _ in 0..7 {
            f.key(Key::Right);
        }
        assert_eq!(f.editor().matching_brackets(), Some((7, 21)));
        assert_eq!(f.boxed(0), vec![7..8]);
        assert_eq!(f.boxed(2), vec![0..1]);
        assert!(f.boxed(1).is_empty());

        // Moving away clears the boxes.
        f.key(Key::Home);
        assert!(f.boxed(0).is_empty());
        assert!(f.boxed(2).is_empty());
    }
}
