// Task Dialog Tests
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

//! Tests that drive task dialogs through a headless engine with real input.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::{Properties, WidgetRegistry};
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use pushrod_extra_widgets::task_dialog::{TaskChoice, TaskDialog};
use pushrod_widgets::alert::AlertKind;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;

/// What the completion closure reported, each time it ran.
type Answers = Vec<(TaskChoice, bool)>;

/// A window with a task dialog opened in it.
struct Fixture {
    engine: Engine<Answers>,
    backend: HeadlessBackend,
    answers: Answers,
    now: Instant,
    dialog: WidgetId,
}

impl Fixture {
    fn open(dialog: TaskDialog) -> Self {
        let mut engine: Engine<Answers> = Engine::new(size(640, 480), 30);
        let mut dialog = Some(dialog);

        engine.on_idle(move |_, ui| {
            if let Some(dialog) = dialog.take() {
                dialog.open(ui, |answers: &mut Answers, _, choice, checked| {
                    answers.push((choice, checked));
                });
            }
        });

        let mut answers = Vec::new();

        engine.run_idle(&mut answers);

        let dialog = engine.widgets().top_modal().expect("the dialog opened");
        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 480)),
            answers,
            now: Instant::now(),
            dialog,
        };

        fixture.frame();
        fixture
    }

    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(self.now, &mut self.answers);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.answers);
        self.frame();
    }

    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    fn part(&mut self, name: &str) -> Option<WidgetId> {
        self.engine.widgets().part(self.dialog, name)
    }

    /// Clicks the middle of a part.
    fn click(&mut self, name: &str) {
        let id = self.part(name).expect("the part");
        let widgets = self.engine.widgets();
        let size = widgets.get(id).unwrap().get_size();
        let mut at = point(size.w as i32 / 2, size.h as i32 / 2);
        let mut next = id;

        while next != ROOT_WIDGET_ID {
            let widget = widgets.get(next).unwrap();
            let origin = widget.get_origin();

            at = point(at.x + origin.x, at.y + origin.y);
            next = widget.get_parent();
        }

        self.send(InputEvent::MouseMove { position: at });
        self.send(InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn height(&mut self) -> u32 {
        self.engine.widgets().get(self.dialog).unwrap().get_size().h
    }

    fn is_hidden(&mut self, name: &str) -> bool {
        let id = self.part(name).expect("the part");

        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    fn is_gone(&mut self) -> bool {
        let widgets = self.engine.widgets();

        widgets.top_modal().is_none() && widgets.get(self.dialog).is_none()
    }
}

/// The mockup's "save changes" dialog.
fn save_changes() -> TaskDialog {
    TaskDialog::new("Save changes to \"notes.md\"?")
        .title("Sample App")
        .icon(AlertKind::Warning)
        .message("Your changes will be lost if you don't save them.")
        .command("Save", "Write the changes to the file")
        .command("Don't save", "Close and discard the changes")
        .check("Don't ask again")
        .button("Cancel")
}

/// The mockup's error dialog.
fn open_failed() -> TaskDialog {
    TaskDialog::new("The file couldn't be opened.")
        .icon(AlertKind::Error)
        .details("Error: permission denied\npath: /home/user/notes.md")
}

#[test]
fn clicking_a_command_reports_it_and_the_check_box() {
    let mut fixture = Fixture::open(save_changes());

    fixture.click("command:1");

    assert_eq!(fixture.answers, [(TaskChoice::Command(1), false)]);
    assert!(fixture.is_gone());

    let mut fixture = Fixture::open(save_changes());

    fixture.click("check");
    fixture.click("command:0");

    assert_eq!(fixture.answers, [(TaskChoice::Command(0), true)]);
}

#[test]
fn return_chooses_the_first_command_and_escape_the_last_button() {
    let mut fixture = Fixture::open(save_changes());

    fixture.key(Key::Return);

    assert_eq!(fixture.answers, [(TaskChoice::Command(0), false)]);
    assert!(fixture.is_gone());

    let mut fixture = Fixture::open(save_changes());

    fixture.key(Key::Escape);

    assert_eq!(fixture.answers, [(TaskChoice::Button(0), false)]);
}

#[test]
fn the_default_choice_can_be_another_one() {
    let dialog = save_changes().default_choice(TaskChoice::Command(1));
    let mut fixture = Fixture::open(dialog);

    fixture.key(Key::Return);

    assert_eq!(fixture.answers, [(TaskChoice::Command(1), false)]);

    // A choice the dialog does not have is ignored.
    let dialog = save_changes().default_choice(TaskChoice::Button(7));
    let mut fixture = Fixture::open(dialog);

    fixture.key(Key::Return);

    assert_eq!(fixture.answers, [(TaskChoice::Command(0), false)]);
}

#[test]
fn space_chooses_the_focused_command() {
    let mut fixture = Fixture::open(save_changes());
    let second = fixture.part("command:1").unwrap();

    fixture.engine.widgets().set_focus(second);
    fixture.key(Key::Char(' '));

    assert_eq!(fixture.answers, [(TaskChoice::Command(1), false)]);
}

#[test]
fn a_dialog_with_no_choices_has_an_ok_button() {
    let mut fixture = Fixture::open(TaskDialog::new("Done."));

    assert_eq!(fixture.part("icon"), None);
    assert_eq!(fixture.part("message"), None);
    assert_eq!(fixture.part("check"), None);

    fixture.click("button:0");

    assert_eq!(fixture.answers, [(TaskChoice::Button(0), false)]);
}

#[test]
fn a_locale_change_translates_the_ok_button_the_dialog_made() {
    let mut fixture = Fixture::open(TaskDialog::new("Done."));
    let ok = fixture.part("button:0").unwrap();

    fixture.engine.set_locale("es-ES").unwrap();
    fixture.frame();

    let widgets = fixture.engine.widgets();

    assert_eq!(widgets.get_as::<Button>(ok).unwrap().get_text(), "Aceptar");

    // A caption the application changed is its own, and stays.
    widgets
        .get_as_mut::<Button>(ok)
        .unwrap()
        .set_text("Close".to_string());
    fixture.engine.set_locale("en-US").unwrap();
    fixture.frame();

    let widgets = fixture.engine.widgets();

    assert_eq!(widgets.get_as::<Button>(ok).unwrap().get_text(), "Close");
}

#[test]
fn details_open_and_close_with_the_expander() {
    let mut fixture = Fixture::open(open_failed());
    let closed = fixture.height();

    assert!(fixture.is_hidden("details"));
    assert!(fixture.is_hidden("copy"));

    fixture.click("expander");

    assert!(!fixture.is_hidden("details"));
    assert!(!fixture.is_hidden("copy"));
    assert_eq!(fixture.height(), 260);

    fixture.click("expander");

    assert!(fixture.is_hidden("details"));
    assert_eq!(fixture.height(), closed);
    assert!(fixture.answers.is_empty());
}

#[test]
fn copy_puts_the_details_on_the_clipboard_and_keeps_the_dialog_open() {
    let mut fixture = Fixture::open(open_failed());

    fixture.click("expander");
    fixture.click("copy");

    assert_eq!(
        fixture.engine.widgets().take_clipboard_write().as_deref(),
        Some("Error: permission denied\npath: /home/user/notes.md")
    );
    assert!(fixture.answers.is_empty());
    assert!(!fixture.is_gone());
}

#[test]
fn a_form_builds_a_dialog_that_reports_its_choice() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.task_dialog",
            &Properties::new()
                .with_text("instruction", "Save changes?")
                .with_text("icon", "question")
                .with_text("commands", "Save\tWrite the file")
                .with_text("check", "Don't ask again")
                .with_text("buttons", "Cancel"),
        )
        .expect("a task dialog");
    let mut engine: Engine<()> = Engine::new(size(640, 480), 30);
    let id = engine.widgets().add_child(ROOT_WIDGET_ID, widget);
    let command = engine.widgets().part(id, "command:0").unwrap();
    let button = engine.widgets().part(id, "button:0").unwrap();
    let check = engine.widgets().part(id, "check").unwrap();
    let widgets = engine.widgets();

    widgets
        .get_as_mut::<CheckBox>(check)
        .unwrap()
        .set_checked(true);

    let dialog = widgets.get_as::<TaskDialog>(id).unwrap();

    assert_eq!(dialog.choice(command), Some(TaskChoice::Command(0)));
    assert_eq!(dialog.choice(button), Some(TaskChoice::Button(0)));
    assert_eq!(dialog.choice(check), None);
    assert!(dialog.is_checked(widgets));
    assert!(
        registry
            .create(
                "extra.task_dialog",
                &Properties::new().with_text("icon", "star")
            )
            .is_err()
    );
}
