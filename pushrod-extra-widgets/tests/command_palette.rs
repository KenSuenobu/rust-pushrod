// Command Palette Tests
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

//! Tests that drive a command palette through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which arranges the parts), and
//! the queued events reach the callbacks.

use std::time::Instant;

use pushrod::action::{Action, ActionId, Shortcut};
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::command_palette::{
    CommandPalette, CommandPaletteCallbacks, DIM, PaletteCommand, SourceItem, WIDTH,
};
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    /// One entry per event: `"action <label>"`, `"run <command>"`, or `"closed"`.
    events: Vec<String>,
}

/// A 640 by 400 window with a text field, five actions (one disabled), and a palette.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    palette: WidgetId,
    editor: WidgetId,
    save_all: ActionId,
    save_as: ActionId,
}

impl Fixture {
    /// Builds the window.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(640, 400), 30);
        let editor = engine.add_widget(TextField::new().at(20, 40).size(200, 24));
        let save_all = engine.add_action(Action::new("Save All").shortcut(Shortcut::new(
            Key::Char('s'),
            Modifiers::CTRL | Modifiers::SHIFT,
        )));
        let save_as = engine.add_action(Action::new("Save As…"));
        let select_all = engine.add_action(
            Action::new("Select All").shortcut(Shortcut::new(Key::Char('a'), Modifiers::CTRL)),
        );
        let build = engine.add_action(Action::new("Build and Run"));
        let front = engine.add_action(Action::new("Bring to Front").enabled(false));
        let mut palette = CommandPalette::new(engine.actions())
            .category(save_all, "File")
            .category(save_as, "File")
            .category(select_all, "Edit")
            .category(build, "Run")
            .category(front, "Edit")
            .top(22);

        palette.add_source(
            '@',
            "File",
            vec![
                SourceItem::new("contacts.prsc", "~/forms"),
                SourceItem::new("settings.prsc", "~/forms"),
            ],
        );

        let palette = engine.add_widget(palette);

        engine.install_command_palette(palette);

        for (id, label) in [
            (save_all, "Save All"),
            (save_as, "Save As"),
            (front, "Bring to Front"),
        ] {
            engine.on_action(id, move |log: &mut Log, _ui| {
                log.events.push(format!("action {label}"));
            });
        }

        engine.on_command_run(palette, |log: &mut Log, _ui, _id, command| {
            log.events.push(format!("run {command:?}"));
        });
        CommandPaletteCallbacks::on_close(&mut engine, palette, |log: &mut Log, _ui, _id| {
            log.events.push("closed".into());
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 400)),
            log: Log::default(),
            palette,
            editor,
            save_all,
            save_as,
        };

        fixture.engine.widgets().set_focus(editor);
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued, as one turn of `Engine::run`.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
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

    /// Presses a key with no modifiers.
    fn press(&mut self, key: Key) {
        self.key(key, Modifiers::empty());
    }

    /// Opens the palette with Ctrl+Shift+P.
    fn open(&mut self) {
        self.key(Key::Char('p'), Modifiers::CTRL | Modifiers::SHIFT);
    }

    /// Types text into the focused field.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.into()));
    }

    /// Returns the palette.
    fn palette(&mut self) -> &CommandPalette {
        let id = self.palette;

        self.engine.widgets().get_as::<CommandPalette>(id).unwrap()
    }

    /// Returns the labels of the rows shown, in order.
    fn labels(&mut self) -> Vec<String> {
        let palette = self.palette();

        palette
            .rows()
            .iter()
            .map(|row| palette.entries()[row.entry].label.clone())
            .collect()
    }
}

#[test]
fn the_shortcut_opens_it_at_the_top_center_with_the_field_focused() {
    let mut f = Fixture::new();

    assert!(!f.palette().is_open());
    f.open();

    let field = f.palette().field().unwrap();
    let origin = f.palette().get_origin();

    assert!(f.palette().is_open());
    assert!(f.engine.widgets().is_popup_open(f.palette));
    assert_eq!(f.engine.widgets().focused(), Some(field));
    assert_eq!(origin, point(((640 - WIDTH) / 2) as i32, 22));
}

#[test]
fn it_lists_every_action_with_its_shortcut_but_not_its_own() {
    let mut f = Fixture::new();

    f.open();

    assert_eq!(
        f.labels(),
        vec![
            "Save All",
            "Save As…",
            "Select All",
            "Build and Run",
            "Bring to Front"
        ]
    );

    let palette = f.palette();
    let save_all = &palette.entries()[0];
    let front = &palette.entries()[4];

    assert_eq!(save_all.category, "File");
    assert_eq!(save_all.detail, "Ctrl+Shift+S");
    assert!(!front.enabled);
    assert!(
        palette
            .entries()
            .iter()
            .all(|e| e.label != "Command Palette")
    );
}

#[test]
fn typing_filters_by_fuzzy_match_best_first() {
    let mut f = Fixture::new();

    f.open();
    f.type_text("sa");

    assert_eq!(f.labels(), vec!["Save All", "Save As…", "Select All"]);
    assert_eq!(f.palette().rows()[2].marks, vec![0, 7]);
    assert_eq!(f.palette().get_size().h, 40 + 3 * 24);
}

#[test]
fn down_then_return_runs_the_action_and_closes() {
    let mut f = Fixture::new();

    f.open();
    f.type_text("sa");
    f.press(Key::Down);
    f.press(Key::Return);

    assert!(!f.palette().is_open());
    assert_eq!(
        f.log.events,
        vec![
            format!("run {:?}", PaletteCommand::Action(f.save_as)),
            "action Save As".to_string()
        ]
    );
    assert_eq!(f.engine.widgets().focused(), Some(f.editor));
}

#[test]
fn recently_run_commands_come_first_when_the_field_is_empty() {
    let mut f = Fixture::new();

    f.open();
    f.type_text("build");
    f.press(Key::Return);
    f.open();
    f.type_text("save as");
    f.press(Key::Return);
    f.open();

    assert_eq!(
        f.labels()[..3],
        ["Save As…", "Build and Run", "Save All"].map(String::from)
    );
    let save_as = f.save_as;

    assert_eq!(f.palette().recent()[0], save_as);
}

#[test]
fn escape_closes_without_running() {
    let mut f = Fixture::new();

    f.open();
    f.press(Key::Escape);

    assert!(!f.palette().is_open());
    assert_eq!(f.log.events, vec!["closed"]);
    assert_eq!(f.engine.widgets().focused(), Some(f.editor));
}

#[test]
fn a_press_outside_closes_it() {
    let mut f = Fixture::new();

    f.open();
    f.send(InputEvent::MouseDown {
        position: point(10, 380),
        button: MouseButton::Left,
        clicks: 1,
    });

    assert!(!f.palette().is_open());
    assert_eq!(f.log.events, vec!["closed"]);
}

#[test]
fn a_disabled_action_is_dimmed_and_does_not_run() {
    let mut f = Fixture::new();

    f.open();
    f.type_text("front");

    let mut painter = RecordingPainter::default();

    f.palette().paint(&mut painter);

    assert!(
        painter
            .calls
            .iter()
            .any(|call| matches!(call, PaintCall::Text(_, text, color) if text == "Bring to " && *color == DIM))
    );

    f.press(Key::Return);

    assert!(f.palette().is_open());
    assert!(f.log.events.is_empty());
}

#[test]
fn disabling_an_action_shows_when_it_next_opens() {
    let mut f = Fixture::new();

    f.engine.set_action_enabled(f.save_all, false);
    f.open();

    assert!(!f.palette().entries()[0].enabled);
}

#[test]
fn the_selected_row_is_inverted_and_matched_letters_underlined() {
    let mut f = Fixture::new();

    f.open();
    f.type_text("sa");

    let mut painter = RecordingPainter::default();

    f.palette().paint(&mut painter);

    let calls = &painter.calls;

    assert!(calls.iter().any(|call| matches!(
        call,
        PaintCall::FillRect(rect, color) if rect.y == 38 && rect.h == 24 && *color == pushrod::color::Color::BLACK
    )));
    assert!(calls.iter().any(
        |call| matches!(call, PaintCall::Line(from, to, _) if from.y == 38 + 20 && to.y == 38 + 20)
    ));
}

#[test]
fn nothing_matching_shows_one_dimmed_row() {
    let mut f = Fixture::new();

    f.open();
    f.type_text("zzz");

    assert!(f.palette().rows().is_empty());
    assert_eq!(f.palette().get_size().h, 40 + 24);

    f.press(Key::Return);
    assert!(f.palette().is_open());
}

#[test]
fn a_source_prefix_lists_its_items_and_hands_back_the_choice() {
    let mut f = Fixture::new();

    f.open();
    f.type_text("@set");

    assert_eq!(f.labels(), vec!["settings.prsc"]);

    f.press(Key::Return);

    assert_eq!(
        f.log.events,
        vec![format!(
            "run {:?}",
            PaletteCommand::Item {
                prefix: '@',
                index: 1
            }
        )]
    );
}

#[test]
fn a_second_shortcut_press_while_open_is_ignored() {
    let mut f = Fixture::new();

    f.open();
    f.type_text("sa");
    f.open();

    assert!(f.palette().is_open());
    assert_eq!(f.labels().len(), 3);
}

#[test]
fn close_from_the_application_posts_palette_closed() {
    let mut f = Fixture::new();
    let id = f.palette;

    f.open();
    assert!(CommandPalette::close(f.engine.widgets(), id));
    f.frame();

    assert!(!f.palette().is_open());
    assert_eq!(f.log.events, vec!["closed"]);
    assert!(!CommandPalette::close(f.engine.widgets(), id));
}

#[test]
fn opening_twice_is_refused() {
    let mut f = Fixture::new();
    let id = f.palette;

    CommandPalette::open(f.engine.widgets(), id, &[]).unwrap();
    assert!(CommandPalette::open(f.engine.widgets(), id, &[]).is_err());
    assert!(CommandPalette::open(f.engine.widgets(), f.editor, &[]).is_err());
}
