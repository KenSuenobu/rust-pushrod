// Input Dialog Tests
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

//! Tests that drive input dialogs through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::input_dialog::InputDialog;
use pushrod_widgets::button::Button;
use pushrod_widgets::spin_box::SpinBox;

/// What the completion closures received.
#[derive(Debug, Default)]
struct Log {
    texts: Vec<Option<String>>,
    numbers: Vec<Option<f64>>,
}

/// A 480 by 320 window, in which a dialog's upper left-hand corner is at (70, 85).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    dialog: WidgetId,
}

/// The buttons' centers in the window.
const CANCEL: (i32, i32) = (256, 206);
const OK: (i32, i32) = (350, 206);

/// Opens a text or choice dialog from the first idle moment.
fn text(dialog: InputDialog<String>) -> Fixture {
    Fixture::new(move |engine, id| {
        let mut dialog = Some(dialog);

        engine.on_idle(move |_, ui| {
            if let Some(dialog) = dialog.take() {
                *id.borrow_mut() = dialog.open(ui, |log: &mut Log, _, value| log.texts.push(value));
            }
        });
    })
}

/// Opens a number dialog from the first idle moment.
fn number(dialog: InputDialog<f64>) -> Fixture {
    Fixture::new(move |engine, id| {
        let mut dialog = Some(dialog);

        engine.on_idle(move |_, ui| {
            if let Some(dialog) = dialog.take() {
                *id.borrow_mut() =
                    dialog.open(ui, |log: &mut Log, _, value| log.numbers.push(value));
            }
        });
    })
}

impl Fixture {
    /// Builds the window, lets `setup` arrange for a dialog to open, and draws it.
    fn new(
        setup: impl FnOnce(&mut Engine<Log>, std::rc::Rc<std::cell::RefCell<WidgetId>>),
    ) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(480, 320), 30);
        let id = std::rc::Rc::new(std::cell::RefCell::new(0));

        setup(&mut engine, id.clone());

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(480, 320)),
            log: Log::default(),
            dialog: 0,
        };

        fixture.engine.run_idle(&mut fixture.log);
        fixture.frame();
        fixture.frame();
        fixture.dialog = *id.borrow();
        assert_eq!(fixture.engine.widgets().top_modal(), Some(fixture.dialog));
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
        self.frame();
    }

    /// Clicks at a window position.
    fn click(&mut self, (x, y): (i32, i32)) {
        let position = point(x, y);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// The event for a key press.
    fn press(key: Key) -> InputEvent {
        InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        }
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(Self::press(key));
    }

    /// Types text into the focused field.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.into()));
    }

    /// Selects all of the focused field's text.
    fn select_all(&mut self) {
        self.key(Key::Home);
        self.send(InputEvent::KeyDown {
            key: Key::End,
            modifiers: Modifiers::SHIFT,
            repeat: false,
        });
    }

    /// Returns a part of the dialog.
    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.dialog, name).unwrap()
    }

    /// Whether OK is enabled.
    fn ok_enabled(&mut self) -> bool {
        let ok = self.part("ok");

        self.engine.widgets().get(ok).unwrap().is_enabled()
    }

    /// Whether the dialog is still in the window.
    fn open(&mut self) -> bool {
        self.engine.widgets().top_modal() == Some(self.dialog)
    }
}

/// A folder name that must not be blank.
fn folder() -> InputDialog<String> {
    InputDialog::text("Name for the new folder:", "")
        .title("New Folder")
        .validate(|name: &String| !name.trim().is_empty())
}

#[test]
fn validation_disables_ok_until_the_value_is_accepted() {
    let mut f = text(folder());

    assert!(!f.ok_enabled());
    f.click(OK);
    f.key(Key::Return);
    assert!(f.open());
    assert!(f.log.texts.is_empty());

    f.type_text("Invoices");
    assert!(f.ok_enabled());
    f.key(Key::Return);
    assert!(!f.open());
    assert_eq!(f.log.texts, [Some("Invoices".to_string())]);
    assert!(f.engine.widgets().get(f.dialog).is_none());
}

#[test]
fn ok_gives_the_value_and_cancel_and_escape_give_none() {
    let mut f = text(InputDialog::text("Name:", "Drafts"));

    f.click(OK);
    assert_eq!(f.log.texts, [Some("Drafts".to_string())]);

    let mut f = text(InputDialog::text("Name:", "Drafts"));

    f.click(CANCEL);
    assert_eq!(f.log.texts, [None]);

    let mut f = text(folder());

    f.key(Key::Escape);
    assert_eq!(f.log.texts, [None]);
}

#[test]
fn a_value_emptied_just_before_return_is_not_accepted() {
    let mut f = text(InputDialog::text("Name:", "a").validate(|name: &String| !name.is_empty()));

    f.key(Key::End);
    f.engine
        .dispatch(Fixture::press(Key::Backspace), &mut f.log);
    f.engine.dispatch(Fixture::press(Key::Return), &mut f.log);
    f.frame();
    f.frame();

    assert!(f.log.texts.is_empty());
    assert!(f.open());
    assert!(!f.ok_enabled());

    f.key(Key::Escape);
    assert_eq!(f.log.texts, [None]);
}

#[test]
fn a_number_is_what_the_field_shows_kept_in_its_range() {
    let mut f = number(InputDialog::number("Copies:", 2.0, 1.0, 50.0).title("Print"));

    f.click(OK);
    assert_eq!(f.log.numbers, [Some(2.0)]);

    for (typed, expected) in [("7", 7.0), ("900", 50.0)] {
        let mut f = number(InputDialog::number("Copies:", 2.0, 1.0, 50.0));

        f.select_all();
        f.type_text(typed);
        f.key(Key::Return);
        assert_eq!(f.log.numbers, [Some(expected)], "{typed}");
    }

    let mut f = number(InputDialog::number("Copies:", 2.0, 1.0, 50.0));

    f.click(CANCEL);
    assert_eq!(f.log.numbers, [None]);
}

#[test]
fn a_rejected_number_disables_ok_until_an_accepted_one() {
    let mut f = number(
        InputDialog::number("Copies (an even number):", 1.0, 1.0, 50.0)
            .validate(|n: &f64| n % 2.0 == 0.0),
    );

    assert!(!f.ok_enabled());
    f.key(Key::Up);
    assert!(f.ok_enabled());

    let field = f.part("field");

    assert_eq!(
        f.engine
            .widgets()
            .get_as::<SpinBox>(field)
            .unwrap()
            .get_value(),
        2.0
    );
    f.key(Key::Return);
    assert_eq!(f.log.numbers, [Some(2.0)]);
}

#[test]
fn a_choice_starts_at_the_first_item() {
    for editable in [true, false] {
        let mut f = text(InputDialog::choice("Paper:", ["A4", "Letter"], editable));

        f.click(OK);
        assert_eq!(f.log.texts, [Some("A4".to_string())], "editable {editable}");
    }
}

#[test]
fn an_editable_choice_takes_typed_text() {
    let mut f = text(
        InputDialog::choice("Paper:", ["A4", "Letter"], true)
            .validate(|paper: &String| paper != "A4"),
    );

    assert!(!f.ok_enabled());
    f.select_all();
    f.type_text("Legal");
    assert!(f.ok_enabled());
    f.key(Key::Return);
    assert_eq!(f.log.texts, [Some("Legal".to_string())]);
}

#[test]
fn a_choice_with_no_items_and_no_typing_cannot_be_accepted() {
    let mut f = text(InputDialog::choice("Paper:", Vec::<String>::new(), false));

    assert!(!f.ok_enabled());
    f.key(Key::Return);
    assert!(f.open());
    f.key(Key::Escape);
    assert_eq!(f.log.texts, [None]);
}

#[test]
fn a_dialog_the_application_built_reports_its_value_and_stays_in_place() {
    let mut engine: Engine<Log> = Engine::new(size(480, 320), 30);
    let dialog = engine.add_widget(InputDialog::text("Name:", "Drafts"));
    let mut backend = HeadlessBackend::new(size(480, 320));

    engine.widgets().draw_loop(&mut backend);

    let widgets = engine.widgets();
    let built = widgets.get_as::<InputDialog<String>>(dialog).unwrap();

    assert_eq!(built.value(widgets).as_deref(), Some("Drafts"));
    assert_eq!(built.get_origin(), point(0, 0));
}

#[test]
fn a_dialog_the_application_opened_counts_a_number_typed_just_before_return() {
    let mut f = Fixture::new(|engine, id| {
        let dialog = engine.add_widget(InputDialog::number("Copies:", 2.0, 1.0, 50.0));
        let mut opened = false;

        *id.borrow_mut() = dialog;
        engine.on_idle(move |_, ui| {
            if !std::mem::replace(&mut opened, true) {
                ui.open_modal(dialog, move |log: &mut Log, ui, _| {
                    let cache = ui.widgets();
                    let built = cache.get_as::<InputDialog<f64>>(dialog);

                    log.numbers.push(built.and_then(|d| d.value(cache)));
                })
                .unwrap();
            }
        });
    });

    f.select_all();
    f.type_text("7");
    f.engine.dispatch(Fixture::press(Key::Return), &mut f.log);

    assert_eq!(f.log.numbers, [Some(7.0)]);
}

#[test]
fn a_locale_change_translates_the_captions_the_application_left_alone() {
    let mut f = text(InputDialog::text("Name:", "Drafts"));
    let (cancel, ok) = (f.part("cancel"), f.part("ok"));

    f.engine
        .widgets()
        .get_as_mut::<Button>(ok)
        .unwrap()
        .set_text("Create".to_string());
    f.engine.set_locale("fr-FR").unwrap();
    f.frame();

    let widgets = f.engine.widgets();

    assert_eq!(
        widgets.get_as::<Button>(cancel).unwrap().get_text(),
        "Annuler"
    );
    assert_eq!(widgets.get_as::<Button>(ok).unwrap().get_text(), "Create");
}
