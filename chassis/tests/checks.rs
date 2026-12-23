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

//! Tests for the accessibility and usability checks (issue #221): each check finds its problem
//! on a test form, `chassis check` reports them, and the checks panel lists them and selects
//! each problem's widget, driven headless.  All sample data is fictional.

use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::cli::{ACCESSIBILITY_PREFIX, run};
use chassis::commands::Command;
use chassis::designer::checks::{self, CheckKind, CheckProblem, MIN_TARGET};
use chassis::designer::checks_panel::{self, ChecksLayout};
use chassis::editor_tabs::EditorTab;
use chassis::output_panel;
use chassis::project::{new_project, open_project, save_project};
use chassis::search;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, LayoutSpec, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::layout::{ChildInfo, Layout, LayoutParams, SizeHint};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{Behavior, WidgetId};
use pushrod_widgets::list_view::{DEFAULT_ROW_HEIGHT, ListModel, ListView, VecModel};
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The test dialog's name.
const DIALOG: &str = "ContactDialog";

/// The registry of every Pushrod widget.
fn registry() -> WidgetRegistry {
    app::registry()
}

/// Adds a widget to a form, with its text, bounds, an ID name, and stored flags (`0` keeps the
/// type's own).
///
/// # Returns
///
/// The widget's object number.
fn add(
    file: &mut FormFile,
    parent: u32,
    type_name: &str,
    text: Option<&str>,
    name: &str,
    bounds: (i32, i32, u32, u32),
    behavior: Behavior,
) -> u32 {
    let mut record = ObjectRecord::new(type_name);

    (record.x, record.y, record.width, record.height) = bounds;
    record.behavior = u32::from(behavior.bits());

    if let Some(text) = text {
        record
            .properties
            .push(Property::named("text", FormValue::Text(text.to_string())));
    }

    let object = file.add_object(Some(parent), record);

    file.add_symbol(SymbolKind::Id, object, name);
    object
}

/// Adds a label whose text marks a mnemonic, such as `_Name`.
fn add_label(file: &mut FormFile, parent: u32, text: &str, name: &str, y: i32) -> u32 {
    let object = add(
        file,
        parent,
        "pushrod.text",
        Some(text),
        name,
        (20, y, 100, 24),
        Behavior::empty(),
    );

    file.objects[object as usize]
        .properties
        .push(Property::named("mnemonic", FormValue::Bool(true)));
    object
}

/// The objects of the problem dialog.
struct Objects {
    /// The form's root.
    root: u32,
    /// A field after the `_Name` label: labelled.
    name_field: u32,
    /// A field right after another field: unlabelled.
    email_field: u32,
    /// `_Save`.
    save: u32,
    /// `_Send`: Alt+S, as Save's.
    send: u32,
    /// A check box whose stored flags turn Focusable off.
    remember: u32,
    /// The default button, too small.
    ok: u32,
}

/// Adds a form with one of each problem but the default button: an unlabelled field, a
/// mnemonic used twice, a check box out of the Tab order, and a tiny OK button; there is no
/// cancel button.
fn problem_form(file: &mut FormFile, name: &str) -> Objects {
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form(name, root);
    add_label(file, root, "_Name", "NameLabel", 20);

    let name_field = add(
        file,
        root,
        "pushrod.text_field",
        None,
        "NameField",
        (130, 20, 200, 24),
        Behavior::empty(),
    );
    let email_field = add(
        file,
        root,
        "pushrod.text_field",
        None,
        "EmailField",
        (130, 50, 200, 24),
        Behavior::empty(),
    );
    let save = add(
        file,
        root,
        "pushrod.button",
        Some("_Save"),
        "SaveButton",
        (20, 90, 90, 28),
        Behavior::empty(),
    );
    let send = add(
        file,
        root,
        "pushrod.button",
        Some("_Send"),
        "SendButton",
        (120, 90, 90, 28),
        Behavior::empty(),
    );
    let remember = add(
        file,
        root,
        "pushrod.check_box",
        Some("Remember me"),
        "RememberBox",
        (20, 130, 150, 20),
        Behavior::TOGGLE,
    );
    let ok = add(
        file,
        root,
        "pushrod.button",
        Some("OK"),
        "OkButton",
        (220, 130, 12, 10),
        Behavior::FOCUSABLE | Behavior::DEFAULT_ACTION,
    );

    Objects {
        root,
        name_field,
        email_field,
        save,
        send,
        remember,
        ok,
    }
}

/// Adds a dialog with no problems: a labelled field, a default button, and a cancel button.
fn sound_form(file: &mut FormFile, name: &str) -> u32 {
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form(name, root);
    add_label(file, root, "_City", "CityLabel", 20);
    add(
        file,
        root,
        "pushrod.text_field",
        None,
        "CityField",
        (130, 20, 200, 24),
        Behavior::empty(),
    );
    add(
        file,
        root,
        "pushrod.button",
        Some("OK"),
        "CityOk",
        (130, 60, 90, 28),
        Behavior::FOCUSABLE | Behavior::DEFAULT_ACTION,
    );
    add(
        file,
        root,
        "pushrod.button",
        Some("Cancel"),
        "CityCancel",
        (230, 60, 90, 28),
        Behavior::FOCUSABLE | Behavior::CANCEL_ACTION,
    );
    root
}

/// Checks the problem dialog.
fn problem_dialog() -> (Objects, Vec<CheckProblem>) {
    let mut file = FormFile::new();
    let objects = problem_form(&mut file, DIALOG);
    let problems = checks::check_form(&file, &registry(), DIALOG, true);

    (objects, problems)
}

/// The objects of the problems of one kind.
fn of_kind(problems: &[CheckProblem], kind: CheckKind) -> Vec<u32> {
    problems
        .iter()
        .filter(|p| p.kind == kind)
        .map(|p| p.object)
        .collect()
}

#[test]
fn a_field_with_no_label_before_it_is_found() {
    let (objects, problems) = problem_dialog();

    // The name field follows its label; the email field follows the name field.
    assert_eq!(
        of_kind(&problems, CheckKind::NoLabel),
        [objects.email_field]
    );
    assert!(!of_kind(&problems, CheckKind::NoLabel).contains(&objects.name_field));
}

#[test]
fn a_widget_that_shows_its_own_text_needs_no_label() {
    let (objects, problems) = problem_dialog();
    let unlabelled = of_kind(&problems, CheckKind::NoLabel);

    for button in [objects.save, objects.send, objects.ok] {
        assert!(!unlabelled.contains(&button));
    }
}

#[test]
fn a_focusable_type_with_focusable_turned_off_is_out_of_the_tab_order() {
    let (objects, problems) = problem_dialog();

    assert_eq!(
        of_kind(&problems, CheckKind::NotInTabOrder),
        [objects.remember]
    );
}

#[test]
fn a_mnemonic_used_twice_is_found_on_the_later_widget() {
    let (objects, problems) = problem_dialog();
    let found: Vec<&CheckProblem> = problems
        .iter()
        .filter(|p| p.kind == CheckKind::DuplicateMnemonic)
        .collect();

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].object, objects.send);
    assert_eq!(found[0].message, "mnemonic Alt+S is also SaveButton's");
}

#[test]
fn a_dialog_without_a_cancel_button_is_found_on_the_form() {
    let (objects, problems) = problem_dialog();

    assert_eq!(
        of_kind(&problems, CheckKind::NoCancelButton),
        [objects.root]
    );
    // OK is the default button.
    assert!(of_kind(&problems, CheckKind::NoDefaultButton).is_empty());
}

#[test]
fn a_dialog_without_a_default_button_is_found_on_the_form() {
    let mut file = FormFile::new();
    let objects = problem_form(&mut file, DIALOG);

    file.objects[objects.ok as usize].behavior = u32::from(Behavior::FOCUSABLE.bits());

    let problems = checks::check_form(&file, &registry(), DIALOG, true);

    assert_eq!(
        of_kind(&problems, CheckKind::NoDefaultButton),
        [objects.root]
    );
}

#[test]
fn a_window_needs_no_default_or_cancel_button() {
    let mut file = FormFile::new();

    problem_form(&mut file, DIALOG);

    let problems = checks::check_form(&file, &registry(), DIALOG, false);

    assert!(of_kind(&problems, CheckKind::NoCancelButton).is_empty());
    assert!(of_kind(&problems, CheckKind::NoDefaultButton).is_empty());
}

#[test]
fn a_control_smaller_than_the_minimum_is_found() {
    let (objects, problems) = problem_dialog();
    let found: Vec<&CheckProblem> = problems
        .iter()
        .filter(|p| p.kind == CheckKind::TooSmall)
        .collect();

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].object, objects.ok);
    assert_eq!(
        found[0].message,
        format!("is 12 × 10 pixels, smaller than {MIN_TARGET} × {MIN_TARGET}")
    );
}

#[test]
fn a_control_sized_by_a_layout_is_not_measured() {
    let mut file = FormFile::new();
    let root = sound_form(&mut file, DIALOG);

    file.objects[root as usize]
        .properties
        .push(Property::Layout(LayoutSpec::new(1, vec![4, 4])));
    // The OK button, after the label and the field.
    file.objects[root as usize + 3].width = 4;

    let problems = checks::check_form(&file, &registry(), DIALOG, true);

    assert!(of_kind(&problems, CheckKind::TooSmall).is_empty());
}

#[test]
fn a_sound_dialog_has_no_problems() {
    let mut file = FormFile::new();

    sound_form(&mut file, DIALOG);

    assert_eq!(
        checks::check_form(&file, &registry(), DIALOG, true),
        Vec::new()
    );
}

#[test]
fn problems_name_the_form_and_the_widget() {
    let (_, problems) = problem_dialog();
    let lines: Vec<String> = problems.iter().map(ToString::to_string).collect();

    assert_eq!(
        lines,
        [
            "ContactDialog ▸ EmailField: has no label: put a label just before it in Tab order, or give it text of its own",
            "ContactDialog ▸ RememberBox: takes the keyboard, but its Focusable flag is off, so Tab never reaches it",
            "ContactDialog ▸ SendButton: mnemonic Alt+S is also SaveButton's",
            "ContactDialog: the dialog has no cancel button, which Escape activates",
            "ContactDialog ▸ OkButton: is 12 × 10 pixels, smaller than 16 × 16",
        ]
    );
}

#[test]
fn a_form_that_cannot_be_loaded_is_reported_as_not_checked() {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form(DIALOG, root);
    file.add_object(Some(root), ObjectRecord::new("demo.unknown"));

    let problems = checks::check_form(&file, &registry(), DIALOG, true);

    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, CheckKind::NotChecked);
    assert_eq!(problems[0].object, root);
}

#[test]
fn every_form_of_a_file_is_checked_in_order() {
    let mut file = FormFile::new();

    sound_form(&mut file, "CityDialog");
    problem_form(&mut file, DIALOG);

    let problems = checks::check_file(&file, &registry(), |_| true);

    assert!(!problems.is_empty());
    assert!(problems.iter().all(|p| p.form == DIALOG));
}

#[test]
fn rows_group_the_problems_under_one_heading_per_form() {
    let (_, problems) = problem_dialog();
    let rows = checks_panel::rows(&problems);

    assert_eq!(rows[0], ("ContactDialog · 5".to_string(), None));
    assert_eq!(rows.len(), 6);
    assert_eq!(
        rows[3],
        (
            "  SendButton: mnemonic Alt+S is also SaveButton's".to_string(),
            Some(2)
        )
    );
    assert_eq!(
        rows[4].0,
        "  the dialog has no cancel button, which Escape activates"
    );
}

#[test]
fn the_caption_counts_the_problems() {
    assert_eq!(checks_panel::caption(false, 0), "CHECKS");
    assert_eq!(checks_panel::caption(true, 0), "CHECKS · No problems");
    assert_eq!(checks_panel::caption(true, 1), "CHECKS · 1 problem");
    assert_eq!(checks_panel::caption(true, 3), "CHECKS · 3 problems");
}

/// A child of a layout, visible, with its stretch.
fn child(id: WidgetId) -> ChildInfo {
    ChildInfo {
        id,
        hint: SizeHint::default(),
        params: LayoutParams::default(),
    }
}

#[test]
fn the_panel_puts_close_on_the_right_and_the_list_below() {
    let bounds = Rect::new(0, 0, 600, 160);
    let places = ChecksLayout.arrange(&[child(1), child(2), child(3)], bounds);

    assert_eq!(places[1].x + places[1].w as i32 + 4, 600);
    assert_eq!(places[2].y, checks_panel::HEADER_H as i32);
    assert_eq!(places[2].w, 600);
}

/// A project whose second form, a dialog, has the problems; `MainWindow` is the window.
struct Fixture {
    /// Keeps the project's folder.
    dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
    /// The problem dialog's objects.
    objects: Objects,
}

impl Fixture {
    /// Creates and opens the project.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let objects = problem_form(&mut file, DIALOG);

        save_project(&mut project, file, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            dir,
            engine,
            state,
            objects,
        };

        fixture.settle();
        fixture
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Runs a command, as its menu item does.
    fn run(&mut self, command: Command) {
        let action = self.state.action(command).unwrap();

        assert!(self.engine.trigger_action(action), "{command:?}");
        self.settle();
    }

    /// Whether the checks panel shows.
    fn panel_open(&mut self) -> bool {
        checks_panel::is_open(self.engine.widgets(), &self.state)
    }

    /// Whether the pane below the editor is open.
    fn pane_open(&mut self) -> bool {
        output_panel::visible(self.engine.widgets(), &self.state.ids.workspace)
    }

    /// The rows of the problems list.
    fn rows(&mut self) -> Vec<String> {
        let id = self.state.ids.checks.list;
        let list = self.engine.widgets().get_as::<ListView>(id).unwrap();
        let model = list.model::<VecModel>().unwrap();

        (0..model.len()).map(|i| model.item(i)).collect()
    }

    /// The panel's caption.
    fn caption(&mut self) -> String {
        let id = self.state.ids.checks.caption;

        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// The row of the list whose text holds some text.
    fn row_of(&mut self, text: &str) -> usize {
        self.rows()
            .iter()
            .position(|row| row.contains(text))
            .unwrap_or_else(|| panic!("no row holds {text}"))
    }

    /// Clicks a row of the problems list with the mouse.
    fn click_row(&mut self, row: usize) {
        let id = self.state.ids.checks.list;
        let origin = self.engine.widgets().absolute_origin(id);
        let y = row as u32 * DEFAULT_ROW_HEIGHT + DEFAULT_ROW_HEIGHT / 2;
        let position = point(origin.x + 20, origin.y + y as i32);
        let button = MouseButton::Left;

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// The widget built for an object of the open form.
    fn widget(&self, object: u32) -> WidgetId {
        self.state.designer.form().unwrap().id(object).unwrap()
    }
}

#[test]
fn check_accessibility_is_in_the_form_menu_and_needs_a_project() {
    assert_eq!(Command::CheckAccessibility.category(), "Form");
    assert_eq!(Command::CheckAccessibility.label(), "Check Accessibility");
    assert_eq!(Command::CheckAccessibility.shortcut(), None);
}

#[test]
fn the_command_opens_the_panel_below_the_editor_with_the_problems() {
    let mut f = Fixture::new();

    assert!(!f.panel_open());
    assert!(!f.pane_open());

    f.run(Command::CheckAccessibility);

    assert!(f.panel_open());
    assert!(f.pane_open());
    assert_eq!(f.state.last_command, Some(Command::CheckAccessibility));
    assert_eq!(f.caption(), "CHECKS · 5 problems");

    let rows = f.rows();

    assert_eq!(rows[0], "ContactDialog · 5");
    assert!(
        rows.iter()
            .any(|row| row.contains("EmailField: has no label"))
    );
}

#[test]
fn a_problem_selects_its_widget_on_its_form() {
    let mut f = Fixture::new();

    f.state.editor.select(EditorTab::Code);
    f.run(Command::CheckAccessibility);

    let row = f.row_of("SendButton");

    f.click_row(row);

    assert_eq!(f.state.designer.form().unwrap().name(), DIALOG);
    assert_eq!(f.state.editor.active(), EditorTab::Designer);
    let send = f.widget(f.objects.send);

    assert_eq!(f.engine.widgets().design_selection(), [send]);
    // The panel stays open for the next problem.
    assert!(f.panel_open());
}

#[test]
fn a_problem_of_the_whole_form_selects_the_form() {
    let mut f = Fixture::new();

    f.run(Command::CheckAccessibility);

    // The row is below the list's visible rows in the test window, so it is chosen as a click
    // on it chooses it.
    let row = f.row_of("cancel button");

    assert!(checks_panel::go_to_row(&mut f.state, &mut f.engine, row));
    f.settle();

    let root = f.widget(f.objects.root);

    assert_eq!(f.state.designer.form().unwrap().name(), DIALOG);
    assert_eq!(f.engine.widgets().design_selection(), [root]);
}

#[test]
fn a_heading_row_selects_nothing() {
    let mut f = Fixture::new();

    f.run(Command::CheckAccessibility);
    f.click_row(0);

    assert!(f.engine.widgets().design_selection().is_empty());
}

#[test]
fn close_brings_the_output_back_and_collapses_the_pane_it_opened() {
    let mut f = Fixture::new();

    f.run(Command::CheckAccessibility);
    assert!(f.panel_open());

    let close = f.state.ids.checks.close;

    checks_panel::close(&mut f.state, &mut f.engine);
    f.settle();

    assert!(f.engine.widgets().get(close).is_some());
    assert!(!f.panel_open());
    assert!(!f.pane_open());
}

#[test]
fn find_in_project_and_toggle_output_take_the_panels_place() {
    let mut f = Fixture::new();

    f.run(Command::CheckAccessibility);
    f.run(Command::FindInProject);

    assert!(!f.panel_open());
    assert!(search::is_open(f.engine.widgets(), &f.state));

    f.run(Command::CheckAccessibility);

    assert!(f.panel_open());
    assert!(!search::is_open(f.engine.widgets(), &f.state));

    f.run(Command::ToggleOutput);
    f.run(Command::ToggleOutput);

    assert!(f.pane_open());
    assert!(!f.panel_open());
}

#[test]
fn checking_again_sees_the_form_as_it_is_now() {
    let mut f = Fixture::new();

    f.run(Command::CheckAccessibility);
    assert_eq!(f.caption(), "CHECKS · 5 problems");

    // The tiny OK button grows, unsaved.
    let ok = f.objects.ok as usize;

    if let Some(file) = f.state.resources.as_mut() {
        file.objects[ok].width = 90;
        file.objects[ok].height = 28;
    }

    f.run(Command::CheckAccessibility);

    assert_eq!(f.caption(), "CHECKS · 4 problems");
}

#[test]
fn chassis_check_prints_the_problems_as_warnings() {
    let f = Fixture::new();
    let path = f.dir.path().join("sample-app");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(
        ["chassis", "check", path.to_str().unwrap()],
        &registry(),
        &mut out,
        &mut err,
    );
    let err = String::from_utf8(err).unwrap();
    let warnings: Vec<&str> = err
        .lines()
        .filter(|line| line.starts_with(ACCESSIBILITY_PREFIX))
        .collect();

    // Warnings do not fail the check: the project itself is sound.
    assert_eq!(code, 0, "{err}");
    assert_eq!(String::from_utf8(out).unwrap(), "ok\n");
    assert_eq!(warnings.len(), 5, "{err}");
    assert!(warnings.contains(
        &"accessibility: ContactDialog ▸ SendButton: mnemonic Alt+S is also SaveButton's"
    ));
    assert!(warnings.contains(
        &"accessibility: ContactDialog: the dialog has no cancel button, which Escape activates"
    ));
}
