//! The Settings dialog example, driven through `Engine::dispatch` on the headless backend: the
//! Settings button opens the modal dialog, OK and Apply copy the values to the application state,
//! Cancel and Escape discard them, Return presses the default button, Tab walks the controls in
//! order, and the project is sound as Chassis sees it (`chassis check`).

use chassis_settings_dialog::app::{self, AppState};
use chassis_settings_dialog::generated::ids::strings;
use chassis_settings_dialog::{CheckState, Settings, TextSize, WINDOW_H, WINDOW_W};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;

/// A window without a display, and the ID of each button the tests press.
struct Window {
    engine: Engine<AppState>,
    state: AppState,
    ok: WidgetId,
    apply: WidgetId,
    cancel: WidgetId,
}

impl Window {
    /// Builds the window, lays it out, and finds the dialog's buttons.
    fn new() -> Self {
        let (mut engine, mut state) = app::build().expect("the forms load");

        engine.run_idle(&mut state);

        // The dialog's buttons are the last three children of its root, in Tab order.
        let children = engine.widgets().children_of(state.dialog.root);
        let [apply, cancel, ok] = children[children.len() - 3..] else {
            panic!("the dialog has Apply, Cancel, and OK");
        };
        let mut window = Self {
            engine,
            state,
            ok,
            apply,
            cancel,
        };

        window.settle();
        window
    }

    /// Draws frames until the layout settles, so widgets have their places.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
        }
    }

    /// Returns the center of a widget, in window coordinates.
    fn center(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// Clicks a widget with the left mouse button.
    fn click(&mut self, id: WidgetId) {
        let position = self.center(id);

        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.state);
        for event in [
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }
        self.settle();
    }

    /// Presses and releases a key.
    fn key(&mut self, key: Key) {
        for event in [
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            InputEvent::KeyUp {
                key,
                modifiers: Modifiers::empty(),
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }
        self.settle();
    }

    /// Clicks the Settings button.
    fn open(&mut self) {
        let button = self.state.settings_button;
        self.click(button);
    }

    /// Returns whether the dialog is open.
    fn is_open(&mut self) -> bool {
        self.engine.widgets().top_modal() == Some(self.state.dialog.root)
    }

    /// Returns the text of a label.
    fn text(&mut self, id: WidgetId) -> String {
        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// Returns whether a radio button is checked.
    fn radio(&mut self, id: WidgetId) -> bool {
        self.engine
            .widgets()
            .get_as::<RadioButton>(id)
            .unwrap()
            .is_checked()
    }

    /// Returns the check box with this ID.
    fn check(&mut self, id: WidgetId) -> &CheckBox {
        self.engine.widgets().get_as::<CheckBox>(id).unwrap()
    }

    /// Returns the slider's value.
    fn spacing(&mut self) -> f64 {
        let id = self.state.dialog.line_spacing;

        self.engine
            .widgets()
            .get_as::<Slider>(id)
            .unwrap()
            .get_value()
    }

    /// Changes the dialog: unchecks the first box, chooses Large, and sets the slider to 8.
    fn change_everything(&mut self) {
        let dialog = self.state.dialog;

        self.click(dialog.open_last_file);
        self.click(dialog.large);
        self.engine
            .widgets()
            .get_as_mut::<Slider>(dialog.line_spacing)
            .unwrap()
            .set_value(8.0);
    }
}

/// What the three changes of `change_everything` make of the defaults.
fn changed() -> Settings {
    Settings {
        open_last_file: false,
        check_updates: CheckState::Mixed,
        text_size: TextSize::Large,
        line_spacing: 8,
    }
}

#[test]
fn the_window_starts_with_the_dialog_closed_and_the_defaults_shown() {
    let mut window = Window::new();
    let labels = window.state.summary;

    assert!(!window.is_open());
    assert_eq!(window.state.settings, Settings::default());
    assert_eq!(window.text(labels[0]), "Open the last file at startup: yes");
    assert_eq!(
        window.text(labels[1]),
        "Check for sample updates: not decided"
    );
    assert_eq!(window.text(labels[2]), "Text size: Medium");
    assert_eq!(window.text(labels[3]), "Line spacing: 4");
}

#[test]
fn the_settings_button_opens_the_modal_dialog_with_the_mockups_values() {
    let mut window = Window::new();

    window.open();
    assert!(window.is_open());

    let dialog = window.state.dialog;

    assert!(window.check(dialog.open_last_file).is_checked());
    assert!(window.check(dialog.check_updates).is_indeterminate());
    assert!(!window.radio(dialog.small));
    assert!(window.radio(dialog.medium));
    assert!(!window.radio(dialog.large));
    assert_eq!(window.spacing(), 4.0);
}

#[test]
fn the_main_window_is_inert_while_the_dialog_is_open() {
    let mut window = Window::new();
    let button = window.state.settings_button;

    window.open();
    assert!(window.engine.widgets().is_inert(button));
}

#[test]
fn a_mixed_check_box_becomes_checked_when_clicked() {
    let mut window = Window::new();

    window.open();

    let id = window.state.dialog.check_updates;

    window.click(id);
    assert!(window.check(id).is_checked());
    assert!(!window.check(id).is_indeterminate());
}

#[test]
fn clicking_a_radio_button_clears_the_others_in_its_group() {
    let mut window = Window::new();

    window.open();

    let dialog = window.state.dialog;

    window.click(dialog.large);
    assert!(window.radio(dialog.large));
    assert!(!window.radio(dialog.medium));
    assert!(!window.radio(dialog.small));
}

#[test]
fn apply_copies_the_values_and_leaves_the_dialog_open() {
    let mut window = Window::new();

    window.open();
    window.change_everything();

    let apply = window.apply;

    window.click(apply);
    assert!(window.is_open());
    assert_eq!(window.state.settings, changed());

    let labels = window.state.summary;

    assert_eq!(window.text(labels[2]), "Text size: Large");
    assert_eq!(window.text(labels[3]), "Line spacing: 8");
}

#[test]
fn ok_copies_the_values_and_closes_the_dialog() {
    let mut window = Window::new();

    window.open();
    window.change_everything();

    let ok = window.ok;

    window.click(ok);
    assert!(!window.is_open());
    assert_eq!(window.state.settings, changed());

    let labels = window.state.summary;

    assert_eq!(window.text(labels[0]), "Open the last file at startup: no");
}

#[test]
fn cancel_discards_the_changes_and_the_dialog_reopens_with_the_saved_values() {
    let mut window = Window::new();

    window.open();
    window.change_everything();

    let cancel = window.cancel;

    window.click(cancel);
    assert!(!window.is_open());
    assert_eq!(window.state.settings, Settings::default());

    window.open();

    let dialog = window.state.dialog;

    assert!(window.check(dialog.open_last_file).is_checked());
    assert!(window.radio(dialog.medium));
    assert!(!window.radio(dialog.large));
    assert_eq!(window.spacing(), 4.0);
}

#[test]
fn escape_cancels_and_return_presses_the_default_button() {
    let mut window = Window::new();

    window.open();
    window.change_everything();
    window.key(Key::Escape);
    assert!(!window.is_open());
    assert_eq!(window.state.settings, Settings::default());

    window.open();
    window.change_everything();
    window.key(Key::Return);
    assert!(!window.is_open());
    assert_eq!(window.state.settings, changed());
}

#[test]
fn tab_moves_focus_through_the_controls_in_order() {
    let mut window = Window::new();

    window.open();

    let dialog = window.state.dialog;
    let first = window.engine.widgets().focused();

    assert_eq!(first, Some(dialog.open_last_file));
    window.key(Key::Tab);
    assert_eq!(
        window.engine.widgets().focused(),
        Some(dialog.check_updates)
    );
}

#[test]
fn every_label_is_a_string_resource() {
    let file = FormFile::from_bytes(app::RESOURCES).unwrap();

    for (id, text) in [
        (strings::MAIN_TITLE.0, "Settings example"),
        (strings::SETTINGS_TITLE.0, "Settings"),
        (strings::GENERAL_TITLE.0, "General"),
        (strings::APPEARANCE_TITLE.0, "Appearance"),
        (strings::OK_BUTTON.0, "OK"),
        (strings::CANCEL_BUTTON.0, "Cancel"),
    ] {
        assert_eq!(file.resources.strings.get(id).unwrap().value, text);
    }
}

#[test]
fn chassis_check_finds_nothing() {
    let project = chassis::project::open_project(env!("CARGO_MANIFEST_DIR")).expect("it opens");
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    let problems: Vec<String> = chassis::cli::check(&project, &registry)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(problems.is_empty(), "{problems:#?}");
}
