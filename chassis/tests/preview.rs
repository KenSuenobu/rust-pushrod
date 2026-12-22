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

//! Tests for the form preview (issue #202): **Form ▸ Preview** (Ctrl+R) opens the open form in
//! a window of its own with live widgets and no handlers, the Tab key follows the form's tab
//! order, resizing moves anchored widgets, and closing returns to the designer.

use chassis::app::{self, ChassisState, Command, OpenForm, WINDOW_H, WINDOW_W};
use chassis::commands::{CommandContext, MENUS, MenuEntry};
use chassis::designer::preview::{self, FILL_WINDOW, PREVIEW_KEY};
use chassis::designer::surface::FORM_BACKGROUND;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::layout::Anchors;
use pushrod::widget::WidgetId;
use pushrod::window::headless::HeadlessWindows;
use pushrod::window::{WindowId, WindowOptions, WindowSet};
use pushrod_widgets::text_field::TextField;

/// The form the tests preview.
const FORM: &str = "ContactDialog";

/// The form's size.
const FORM_W: u32 = 300;

/// The form's height.
const FORM_H: u32 = 160;

/// The object numbers of the form's widgets: the dialog, then the fields and the button.
const NAME_FIELD: u32 = 1;

/// The second field, next in tab order after the name.
const EMAIL_FIELD: u32 = 2;

/// The OK button, anchored to the lower right-hand corner.
const OK_BUTTON: u32 = 3;

/// The application under test.
type Windows = WindowSet<ChassisState, HeadlessWindows>;

/// Builds a resource file with a 300 by 160 dialog: two text fields and an OK button anchored
/// to the lower right-hand corner.
fn resources() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    (dialog.width, dialog.height) = (FORM_W, FORM_H);

    let dialog = file.add_object(None, dialog);

    for (type_name, text, [x, y, w, h]) in [
        ("pushrod.text_field", "Jane Doe", [20, 20, 200, 22]),
        ("pushrod.text_field", "jane@example.com", [20, 56, 200, 22]),
        ("pushrod.button", "OK", [200, 120, 80, 28]),
    ] {
        let mut widget = ObjectRecord::new(type_name);

        (widget.x, widget.y) = (x, y);
        (widget.width, widget.height) = (w as u32, h as u32);
        widget
            .properties
            .push(Property::named("text", FormValue::Text(text.into())));

        if type_name == "pushrod.button" {
            widget.anchors = u32::from((Anchors::RIGHT | Anchors::BOTTOM).bits());
        }

        file.add_object(Some(dialog), widget);
    }

    file.add_form(FORM, dialog);
    file
}

/// Builds the Chassis window with [`resources`] open on [`FORM`].
fn chassis() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let file = resources();
    let widgets = file.objects.len() - 1;

    state.resources = Some(file);
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets,
        }),
    );
    (engine, state)
}

/// Opens Chassis in a headless application.
///
/// # Returns
///
/// The application and the Chassis window's ID.
fn application() -> (Windows, WindowId) {
    let (engine, state) = chassis();
    let mut windows = WindowSet::new(HeadlessWindows::new(), state);
    let main = windows
        .open_window(
            engine,
            WindowOptions::new(app::TITLE, size(WINDOW_W, WINDOW_H)),
        )
        .unwrap();

    assert!(windows.step());
    (windows, main)
}

/// Delivers input to one window and runs a pass.
fn send(windows: &mut Windows, id: WindowId, events: impl IntoIterator<Item = InputEvent>) {
    let backend = windows.backend(id).expect("the window is open");

    for event in events {
        backend.push_event(event);
    }

    windows.step();
}

/// Returns a key press and its release, with modifiers.
fn key(key: Key, modifiers: Modifiers) -> [InputEvent; 2] {
    [
        InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        },
        InputEvent::KeyUp { key, modifiers },
    ]
}

/// Presses Preview's shortcut in the Chassis window and returns the preview window.
fn open_preview(windows: &mut Windows, main: WindowId) -> WindowId {
    let shortcut = Command::Preview.shortcut().unwrap();

    send(windows, main, key(shortcut.key, shortcut.modifiers));

    let preview = windows
        .windows()
        .into_iter()
        .find(|window| window.id() != main)
        .expect("the preview window is open");

    windows.step();
    preview.id()
}

/// Returns a widget of the previewed form, found by where it sits on the form.
fn widget(windows: &mut Windows, preview: WindowId, number: u32) -> WidgetId {
    let file = resources();
    let record = &file.objects[number as usize];
    let at = point(record.x, record.y);
    let cache = windows.engine(preview).unwrap().widgets();

    (1..cache.len() as WidgetId)
        .find(|&id| {
            cache.get(id).is_some_and(|widget| {
                widget.get_origin() == at && widget.get_size().w == record.width
            })
        })
        .expect("the widget is in the preview")
}

#[test]
fn preview_is_in_the_form_menu_with_ctrl_r() {
    assert_eq!(Command::Preview.label(), "Preview");
    assert_eq!(Command::Preview.category(), "Form");
    assert!(Command::ALL.contains(&Command::Preview));

    let shortcut = Command::Preview.shortcut().unwrap();
    let command = if cfg!(target_os = "macos") {
        Modifiers::GUI
    } else {
        Modifiers::CTRL
    };

    assert_eq!(shortcut.key, PREVIEW_KEY);
    assert_eq!(shortcut.key, Key::Char('r'));
    assert_eq!(shortcut.modifiers, command);

    // No other command has the same shortcut.
    for other in Command::ALL {
        if other != Command::Preview {
            assert_ne!(other.shortcut(), Some(shortcut), "{other:?}");
        }
    }

    let form = MENUS.iter().find(|(title, _)| *title == "Form").unwrap();

    assert!(form.1.contains(&MenuEntry::Item(Command::Preview)));
}

#[test]
fn preview_applies_only_with_a_form_open() {
    let mut context = CommandContext {
        project_open: true,
        ..CommandContext::default()
    };

    assert!(!Command::Preview.applies(&context));

    context.form_open = true;
    assert!(Command::Preview.applies(&context));

    // The Code tab doesn't take Ctrl+R, so the preview opens from there too.
    context.code = true;
    assert!(Command::Preview.applies(&context));
}

#[test]
fn build_loads_the_form_as_the_running_application_does() {
    let (built, problems) = preview::build(&resources(), FORM, None).unwrap();
    let mut engine = built.engine;
    let root = built.form.root();
    let form = engine.widgets().get(root).unwrap();

    assert!(problems.is_empty());
    assert_eq!(built.options.title, "Preview: ContactDialog");
    assert_eq!(built.options.size, size(FORM_W, FORM_H));
    assert!(built.options.resizable);
    assert_eq!(built.options.parent, None);
    assert_eq!(form.get_origin(), point(0, 0));
    assert_eq!(form.get_size(), size(FORM_W, FORM_H));
    assert_eq!(form.get_color(), FORM_BACKGROUND);
    assert_eq!(form.anchors(), FILL_WINDOW);
    assert_eq!(engine.get_size(), size(FORM_W, FORM_H));
    assert_eq!(built.form.len(), 4);
    assert!(
        engine
            .widgets()
            .get(built.form.id(OK_BUTTON).unwrap())
            .is_some()
    );
}

#[test]
fn build_reports_a_missing_form() {
    assert!(preview::build(&resources(), "NoSuchForm", None).is_err());
    assert_eq!(preview::form_size(&resources(), "NoSuchForm"), size(1, 1));
    assert_eq!(preview::form_size(&resources(), FORM), size(FORM_W, FORM_H));
}

#[test]
fn ctrl_r_opens_the_preview_as_a_dialog_of_chassis() {
    let (mut windows, main) = application();
    let preview = open_preview(&mut windows, main);
    let info = windows.window(preview).unwrap();

    assert_eq!(windows.windows().len(), 2);
    assert_eq!(info.title(), preview::title(FORM));
    assert_eq!(info.parent(), Some(main));
    assert_eq!(windows.state().last_command, Some(Command::Preview));
    assert_eq!(windows.state().message, preview::message(FORM));
    assert_eq!(
        windows.engine(preview).unwrap().get_size(),
        size(FORM_W, FORM_H)
    );
}

#[test]
fn widgets_respond_to_input_and_tab_follows_the_tab_order() {
    let (mut windows, main) = application();
    let preview = open_preview(&mut windows, main);
    let name = widget(&mut windows, preview, NAME_FIELD);
    let email = widget(&mut windows, preview, EMAIL_FIELD);
    let focused = |windows: &mut Windows| windows.engine(preview).unwrap().widgets().focused();

    // Tab visits the fields in the form's order, and wraps around; the button doesn't take
    // the keyboard.
    send(&mut windows, preview, key(Key::Tab, Modifiers::empty()));
    assert_eq!(focused(&mut windows), Some(name));
    send(&mut windows, preview, key(Key::Tab, Modifiers::empty()));
    assert_eq!(focused(&mut windows), Some(email));
    send(&mut windows, preview, key(Key::Tab, Modifiers::empty()));
    assert_eq!(focused(&mut windows), Some(name));
    send(&mut windows, preview, key(Key::Tab, Modifiers::SHIFT));
    assert_eq!(focused(&mut windows), Some(email));

    // The field is live: it takes text.
    send(&mut windows, preview, [InputEvent::Text("!".into())]);

    let text = windows
        .engine(preview)
        .unwrap()
        .widgets()
        .get_as::<TextField>(email)
        .unwrap()
        .text();

    assert!(text.contains('!'), "{text}");

    // The designer's copy of the form is unchanged.
    let file = windows.state().resources.clone().unwrap();

    assert_eq!(file, resources());
}

#[test]
fn resizing_the_preview_moves_anchored_widgets() {
    let (mut windows, main) = application();
    let preview = open_preview(&mut windows, main);
    let ok = widget(&mut windows, preview, OK_BUTTON);
    let origin = |windows: &mut Windows| {
        windows
            .engine(preview)
            .unwrap()
            .widgets()
            .get(ok)
            .unwrap()
            .get_origin()
    };

    assert_eq!(origin(&mut windows), point(200, 120));

    send(
        &mut windows,
        preview,
        [InputEvent::Resized(size(FORM_W + 100, FORM_H + 40))],
    );
    windows.step();

    assert_eq!(origin(&mut windows), point(300, 160));
}

#[test]
fn closing_the_preview_returns_to_the_designer() {
    let (mut windows, main) = application();
    let preview = open_preview(&mut windows, main);

    assert!(windows.close_window(preview));
    windows.step();

    assert_eq!(windows.windows().len(), 1);
    assert!(windows.window(main).is_some());
    assert!(windows.window(preview).is_none());

    // The designer takes Ctrl+R again.
    let again = open_preview(&mut windows, main);

    assert_ne!(again, preview);
    assert_eq!(windows.windows().len(), 2);
}

#[test]
fn preview_does_nothing_without_a_form() {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let state = app::build(&mut engine);
    let mut windows = WindowSet::new(HeadlessWindows::new(), state);
    let main = windows
        .open_window(
            engine,
            WindowOptions::new(app::TITLE, size(WINDOW_W, WINDOW_H)),
        )
        .unwrap();

    windows.step();

    let shortcut = Command::Preview.shortcut().unwrap();

    send(&mut windows, main, key(shortcut.key, shortcut.modifiers));

    assert_eq!(windows.windows().len(), 1);
}
