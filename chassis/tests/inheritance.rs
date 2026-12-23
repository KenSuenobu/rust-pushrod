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

//! Tests for visual form inheritance: deriving a form, keeping it up to date with its base,
//! keeping its overrides, marking its inherited widgets, and the Add Derived Form command,
//! driven headless.

use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::commands::{Command, CommandContext, MENUS, MenuEntry};
use chassis::designer::history::{self, subtree};
use chassis::designer::inheritance::{
    self, BASE_PROPERTY, INHERITS_PROPERTY, InheritedMarker, MARKER_INSET, OVERRIDES_PROPERTY,
    Snapshot,
};
use chassis::designer::preview;
use chassis::project::resources::{self, ResourceKind};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::codegen::generate_ids;
use pushrod::form::{FormFile, FormValue, NO_OBJECT, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers};
use tempfile::TempDir;

/// The base form's name.
const BASE: &str = "BaseDialog";

/// The derived form's name.
const DERIVED: &str = "OrderDialog";

/// Adds a button to a form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `parent` - The container.
/// * `name` - The button's name and text.
/// * `x` - Its left edge.
///
/// # Returns
///
/// The button's object number.
fn button(file: &mut FormFile, parent: u32, name: &str, x: i32) -> u32 {
    let mut record = ObjectRecord::new("pushrod.button");

    (record.x, record.y, record.width, record.height) = (x, 200, 80, 30);
    record
        .properties
        .push(Property::named("text", FormValue::Text(name.to_string())));

    let number = file.add_object(Some(parent), record);

    file.add_symbol(SymbolKind::Id, number, name);
    number
}

/// Adds a panel to a form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `parent` - The container.
/// * `name` - The panel's name.
///
/// # Returns
///
/// The panel's object number.
fn panel(file: &mut FormFile, parent: u32, name: &str) -> u32 {
    let mut record = ObjectRecord::new("pushrod.panel");

    (record.x, record.y, record.width, record.height) = (10, 10, 300, 60);

    let number = file.add_object(Some(parent), record);

    file.add_symbol(SymbolKind::Id, number, name);
    number
}

/// A file with a base form: a `Header` panel holding a `Logo` button, and `OkButton` and
/// `CancelButton` on the form.
///
/// # Returns
///
/// The file and the base form's root.
fn base_file() -> (FormFile, u32) {
    let mut file = FormFile::new();

    resources::add(&mut file, ResourceKind::Forms, BASE).unwrap();

    let root = file.form(BASE).unwrap().root;
    let header = panel(&mut file, root, "Header");

    button(&mut file, header, "Logo", 4);
    button(&mut file, root, "OkButton", 100);
    button(&mut file, root, "CancelButton", 200);
    file.objects[root as usize]
        .properties
        .push(Property::named("title", FormValue::Text("Base".into())));
    (file, root)
}

/// A file with the base form and a form derived from it.
///
/// # Returns
///
/// The file, the base form's root, and the derived form's root.
fn derived_file() -> (FormFile, u32, u32) {
    let (mut file, base) = base_file();

    inheritance::derive_form(&mut file, BASE, DERIVED).unwrap();

    let derived = file.form(DERIVED).unwrap().root;

    (file, base, derived)
}

/// Takes an object out of its parent's children, as deleting a widget does.
fn take_out(file: &mut FormFile, object: u32) {
    let parent = file.objects[object as usize].parent;
    let next = file.objects[object as usize].next_sibling;
    let siblings = file.children(parent);

    match siblings.iter().position(|&child| child == object) {
        Some(0) => file.objects[parent as usize].first_child = next,
        Some(at) => file.objects[siblings[at - 1] as usize].next_sibling = next,
        None => {}
    }

    file.objects[object as usize].parent = NO_OBJECT;
    file.objects[object as usize].next_sibling = NO_OBJECT;
}

/// Returns the object of a form with a name.
fn named(file: &FormFile, root: u32, name: &str) -> u32 {
    subtree(file, root)
        .into_iter()
        .find(|&n| {
            file.symbols
                .iter()
                .any(|s| s.kind == SymbolKind::Id && s.id == n && s.name == name)
        })
        .unwrap_or_else(|| panic!("no {name}"))
}

/// Returns the names of a container's children, in order.
fn child_names(file: &FormFile, parent: u32) -> Vec<String> {
    file.children(parent)
        .into_iter()
        .map(|n| chassis::editors::references::widget_name(file, n))
        .collect()
}

/// Returns a widget's text.
fn text(file: &FormFile, object: u32) -> String {
    file.objects[object as usize]
        .properties
        .iter()
        .find_map(|p| match p {
            Property::Named {
                name,
                value: FormValue::Text(t),
            } if name == "text" => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Sets a widget's text.
fn set_text(file: &mut FormFile, object: u32, value: &str) {
    for p in &mut file.objects[object as usize].properties {
        if let Property::Named { name, value: v } = p
            && name == "text"
        {
            *v = FormValue::Text(value.to_string());
        }
    }
}

#[test]
fn a_derived_form_copies_the_base_widgets_with_their_names() {
    let (file, base, derived) = derived_file();

    file.validate().unwrap();
    assert_eq!(
        inheritance::base_of(&file, file.form(DERIVED).unwrap().id),
        Some(file.form(BASE).unwrap().id)
    );
    assert_eq!(
        inheritance::base_name(&file, DERIVED).as_deref(),
        Some(BASE)
    );
    assert_eq!(inheritance::base_name(&file, BASE), None);
    assert_eq!(
        child_names(&file, derived),
        ["Header", "OkButton", "CancelButton"]
    );

    let header = named(&file, derived, "Header");

    assert_eq!(child_names(&file, header), ["Logo"]);
    assert_eq!(
        (
            file.objects[derived as usize].width,
            file.objects[derived as usize].height
        ),
        (
            file.objects[base as usize].width,
            file.objects[base as usize].height
        )
    );

    let ok = named(&file, derived, "OkButton");

    assert_eq!(
        inheritance::inherited_from(&file, ok),
        Some(named(&file, base, "OkButton"))
    );
    assert_eq!(text(&file, ok), "OkButton");
    assert_eq!(file.objects[ok as usize].x, 100);
    assert!(inheritance::overrides(&file.objects[ok as usize]).is_empty());
}

#[test]
fn the_name_must_be_a_new_form_name() {
    let (mut file, _) = base_file();

    assert!(inheritance::derive_form(&mut file, BASE, BASE).is_err());
    assert!(inheritance::derive_form(&mut file, "Missing", DERIVED).is_err());
    assert!(file.form(DERIVED).is_none());
}

#[test]
fn derived_forms_update_when_the_base_changes() {
    let (mut file, base, derived) = derived_file();
    let snapshot = Snapshot::of(&file);
    let ok = named(&file, base, "OkButton");

    set_text(&mut file, ok, "Accept");
    file.objects[ok as usize].x = 120;
    button(&mut file, base, "HelpButton", 300);

    let changed = inheritance::sync(&mut file, Some(&snapshot));

    assert_eq!(changed, vec![file.form(DERIVED).unwrap().id]);

    let copy = named(&file, derived, "OkButton");

    assert_eq!(text(&file, copy), "Accept");
    assert_eq!(file.objects[copy as usize].x, 120);
    assert_eq!(
        child_names(&file, derived),
        ["Header", "OkButton", "CancelButton", "HelpButton"]
    );
    file.validate().unwrap();

    // Nothing changes a second time.
    let snapshot = Snapshot::of(&file);

    assert!(inheritance::sync(&mut file, Some(&snapshot)).is_empty());
}

#[test]
fn the_base_widgets_come_before_the_derived_forms_own() {
    let (mut file, base, derived) = derived_file();

    button(&mut file, derived, "SubmitButton", 10);
    button(&mut file, base, "HelpButton", 300);
    inheritance::sync(&mut file, None);

    assert_eq!(
        child_names(&file, derived),
        [
            "Header",
            "OkButton",
            "CancelButton",
            "HelpButton",
            "SubmitButton"
        ]
    );
}

#[test]
fn the_derived_form_follows_the_bases_sibling_order() {
    let (mut file, base, derived) = derived_file();
    let header = named(&file, base, "Header");
    let ok = named(&file, base, "OkButton");
    let cancel = named(&file, base, "CancelButton");

    button(&mut file, derived, "SubmitButton", 10);

    let snapshot = Snapshot::of(&file);

    // Send CancelButton to the back of the base: it becomes the first child.
    file.objects[base as usize].first_child = cancel;
    file.objects[cancel as usize].next_sibling = header;
    file.objects[ok as usize].next_sibling = NO_OBJECT;
    file.validate().unwrap();

    let changed = inheritance::sync(&mut file, Some(&snapshot));

    assert_eq!(changed, vec![file.form(DERIVED).unwrap().id]);
    assert_eq!(
        child_names(&file, derived),
        ["CancelButton", "Header", "OkButton", "SubmitButton"]
    );
    file.validate().unwrap();

    // Bring it back to the front: the derived form follows again.
    let snapshot = Snapshot::of(&file);

    file.objects[base as usize].first_child = header;
    file.objects[ok as usize].next_sibling = cancel;
    file.objects[cancel as usize].next_sibling = NO_OBJECT;
    inheritance::sync(&mut file, Some(&snapshot));

    assert_eq!(
        child_names(&file, derived),
        ["Header", "OkButton", "CancelButton", "SubmitButton"]
    );
    file.validate().unwrap();

    // Nothing changes a second time.
    let snapshot = Snapshot::of(&file);

    assert!(inheritance::sync(&mut file, Some(&snapshot)).is_empty());
}

#[test]
fn overrides_survive_base_changes() {
    let (mut file, base, derived) = derived_file();
    let copy = named(&file, derived, "OkButton");
    let snapshot = Snapshot::of(&file);

    // The derived form changes its OK button's text: an override.
    set_text(&mut file, copy, "Place Order");
    inheritance::sync(&mut file, Some(&snapshot));
    assert_eq!(
        inheritance::overrides(&file.objects[copy as usize])
            .into_iter()
            .collect::<Vec<_>>(),
        ["text"]
    );

    // The base changes the text and the place: the text stays, the place follows.
    let snapshot = Snapshot::of(&file);
    let ok = named(&file, base, "OkButton");

    set_text(&mut file, ok, "Accept");
    file.objects[ok as usize].x = 140;
    inheritance::sync(&mut file, Some(&snapshot));

    assert_eq!(text(&file, copy), "Place Order");
    assert_eq!(file.objects[copy as usize].x, 140);

    // The override is stored in the resource file and read back.
    let read = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();

    assert_eq!(
        inheritance::overrides(&read.objects[copy as usize])
            .into_iter()
            .collect::<Vec<_>>(),
        ["text"]
    );
}

#[test]
fn an_override_set_back_to_the_base_value_is_dropped() {
    let (mut file, base, derived) = derived_file();
    let copy = named(&file, derived, "OkButton");
    let snapshot = Snapshot::of(&file);

    file.objects[copy as usize].y = 220;
    inheritance::sync(&mut file, Some(&snapshot));
    assert!(inheritance::overrides(&file.objects[copy as usize]).contains("y"));

    let snapshot = Snapshot::of(&file);

    file.objects[copy as usize].y = 200;
    inheritance::sync(&mut file, Some(&snapshot));
    assert!(inheritance::overrides(&file.objects[copy as usize]).is_empty());

    // The base moves it again, and the copy follows.
    let ok = named(&file, base, "OkButton");
    let snapshot = Snapshot::of(&file);

    file.objects[ok as usize].y = 260;
    inheritance::sync(&mut file, Some(&snapshot));
    assert_eq!(file.objects[copy as usize].y, 260);
}

#[test]
fn renaming_an_inherited_widget_overrides_its_name() {
    let (mut file, base, derived) = derived_file();
    let copy = named(&file, derived, "CancelButton");
    let snapshot = Snapshot::of(&file);
    let at = file
        .symbols
        .iter()
        .position(|s| s.kind == SymbolKind::Id && s.id == copy)
        .unwrap();

    file.symbols[at].name = "CloseButton".into();
    inheritance::sync(&mut file, Some(&snapshot));
    assert!(inheritance::overrides(&file.objects[copy as usize]).contains("name"));

    // The base renames its button; the derived form keeps its own name.
    let cancel = named(&file, base, "CancelButton");
    let at = file
        .symbols
        .iter()
        .position(|s| s.kind == SymbolKind::Id && s.id == cancel)
        .unwrap();
    let snapshot = Snapshot::of(&file);

    file.symbols[at].name = "DismissButton".into();
    inheritance::sync(&mut file, Some(&snapshot));
    assert_eq!(named(&file, derived, "CloseButton"), copy);
}

#[test]
fn a_base_widget_named_like_a_derived_one_gets_a_number() {
    let (mut file, base, derived) = derived_file();

    button(&mut file, derived, "HelpButton", 10);
    button(&mut file, base, "HelpButton", 300);
    inheritance::sync(&mut file, None);

    assert_eq!(
        child_names(&file, derived),
        [
            "Header",
            "OkButton",
            "CancelButton",
            "HelpButton2",
            "HelpButton"
        ]
    );
    generate_ids(&file).unwrap();
}

#[test]
fn a_widget_removed_from_the_base_leaves_the_derived_form() {
    let (mut file, base, derived) = derived_file();
    let header = named(&file, base, "Header");
    let header_copy = named(&file, derived, "Header");
    let own = button(&mut file, header_copy, "Badge", 5);

    take_out(&mut file, header);
    inheritance::sync(&mut file, None);

    assert_eq!(
        child_names(&file, derived),
        ["OkButton", "CancelButton", "Badge"]
    );
    // The derived form's own widget moved to the form, where it was on the screen.
    assert_eq!(file.objects[own as usize].x, 10 + 5);
    assert_eq!(file.objects[own as usize].parent, derived);
    assert!(!subtree(&file, derived).contains(&header_copy));
    file.validate().unwrap();
    generate_ids(&file).unwrap();
}

#[test]
fn a_widget_moved_into_another_container_in_the_base_moves_in_the_derived_form() {
    let (mut file, base, derived) = derived_file();
    let header = named(&file, base, "Header");
    let ok = named(&file, base, "OkButton");

    take_out(&mut file, ok);

    // Linked as the header's last child.
    let last = *file.children(header).last().unwrap();

    file.objects[last as usize].next_sibling = ok;
    file.objects[ok as usize].parent = header;
    file.validate().unwrap();
    inheritance::sync(&mut file, None);

    let header_copy = named(&file, derived, "Header");

    assert_eq!(child_names(&file, header_copy), ["Logo", "OkButton"]);
    assert_eq!(child_names(&file, derived), ["Header", "CancelButton"]);
}

#[test]
fn a_form_derived_from_a_derived_form_follows_both() {
    let (mut file, base, derived) = derived_file();

    inheritance::derive_form(&mut file, DERIVED, "RushOrderDialog").unwrap();
    button(&mut file, derived, "SubmitButton", 10);

    let ok = named(&file, base, "OkButton");
    let snapshot = Snapshot::of(&file);

    set_text(&mut file, ok, "Accept");
    inheritance::sync(&mut file, Some(&snapshot));

    let third = file.form("RushOrderDialog").unwrap().root;

    assert_eq!(
        child_names(&file, third),
        ["Header", "OkButton", "CancelButton", "SubmitButton"]
    );
    assert_eq!(text(&file, named(&file, third, "OkButton")), "Accept");

    // Its copies copy the derived form's widgets, not the base's.
    let middle = named(&file, derived, "OkButton");

    assert_eq!(
        inheritance::inherited_from(&file, named(&file, third, "OkButton")),
        Some(middle)
    );
}

#[test]
fn forms_whose_bases_loop_are_left_alone() {
    let (mut file, _, derived) = derived_file();
    let base_id = file.form(BASE).unwrap().id;
    let derived_id = file.form(DERIVED).unwrap().id;
    let base_root = file.form(BASE).unwrap().root;

    file.objects[base_root as usize]
        .properties
        .push(Property::named(
            BASE_PROPERTY,
            FormValue::Int(derived_id as i64),
        ));

    let before = file.clone();

    assert!(inheritance::sync(&mut file, None).is_empty());
    assert_eq!(file, before);
    assert_eq!(inheritance::base_of(&file, base_id), Some(derived_id));
    assert!(subtree(&file, derived).len() > 1);
}

#[test]
fn a_derived_form_whose_base_is_gone_keeps_its_widgets() {
    let (mut file, _, derived) = derived_file();
    let before = subtree(&file, derived);

    file.remove_form(BASE);
    inheritance::sync(&mut file, None);

    assert_eq!(subtree(&file, derived), before);
}

#[test]
fn a_base_form_cannot_be_deleted_while_a_form_derives_from_it() {
    let (mut file, _, _) = derived_file();

    assert_eq!(
        resources::users(&file, ResourceKind::Forms, BASE),
        [format!("form {DERIVED}")]
    );

    let error = resources::delete(&mut file, ResourceKind::Forms, BASE).unwrap_err();

    assert!(error.to_string().contains(DERIVED), "{error}");
    resources::delete(&mut file, ResourceKind::Forms, DERIVED).unwrap();
    resources::delete(&mut file, ResourceKind::Forms, BASE).unwrap();
}

#[test]
fn the_marks_are_kept_by_the_file_and_ignored_by_the_loader() {
    let (mut file, _, derived) = derived_file();
    let copy = named(&file, derived, "OkButton");
    let snapshot = Snapshot::of(&file);

    set_text(&mut file, copy, "Place Order");
    inheritance::sync(&mut file, Some(&snapshot));

    let read = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();

    assert_eq!(read, file);
    assert!(inheritance::is_mark(BASE_PROPERTY));
    assert!(inheritance::is_mark(INHERITS_PROPERTY));
    assert!(inheritance::is_mark(OVERRIDES_PROPERTY));
    assert!(!inheritance::is_mark("text"));

    // The derived form loads as any form, with the derived form's own text.
    let (built, _) = preview::build(&file, DERIVED, None).unwrap();

    drop(built);

    // Its ID constants are the base's names, in a module of its own.
    let ids = generate_ids(&file).unwrap();

    assert!(ids.contains("pub mod order_dialog"), "{ids}");
    assert!(ids.contains(&format!(
        "pub const OK_BUTTON: FormIndex = FormIndex({copy});"
    )));
}

#[test]
fn a_pasted_copy_is_the_forms_own() {
    let (file, _, derived) = derived_file();
    let mut record = file.objects[named(&file, derived, "OkButton") as usize].clone();

    assert!(
        record
            .properties
            .iter()
            .any(|p| matches!(p, Property::Named { name, .. } if name == INHERITS_PROPERTY))
    );
    inheritance::detach(&mut record);
    assert!(
        !record
            .properties
            .iter()
            .any(|p| matches!(p, Property::Named { name, .. } if inheritance::is_mark(name)))
    );
}

#[test]
fn a_second_copy_of_a_base_widget_becomes_the_forms_own() {
    let (mut file, _, derived) = derived_file();
    let copy = named(&file, derived, "CancelButton");
    let mut record = file.objects[copy as usize].clone();

    record.parent = NO_OBJECT;

    let second = file.add_object(Some(derived), record);

    file.add_symbol(SymbolKind::Id, second, "CancelButton2");
    inheritance::sync(&mut file, None);

    assert!(inheritance::inherited_from(&file, copy).is_some());
    assert_eq!(inheritance::inherited_from(&file, second), None);
    assert!(subtree(&file, derived).contains(&second));
}

#[test]
fn add_derived_form_is_in_the_project_menu_and_needs_an_open_form() {
    let (_, entries) = MENUS.iter().find(|(title, _)| *title == "Project").unwrap();

    assert!(entries.contains(&MenuEntry::Item(Command::AddDerivedForm)));
    assert_eq!(Command::AddDerivedForm.label(), "Add Derived Form…");
    assert_eq!(Command::AddDerivedForm.category(), "Project");
    assert!(Command::AddDerivedForm.shortcut().is_none());
    assert!(!Command::AddDerivedForm.applies(&CommandContext {
        project_open: true,
        ..CommandContext::default()
    }));
    assert!(Command::AddDerivedForm.applies(&CommandContext {
        project_open: true,
        form_open: true,
        ..CommandContext::default()
    }));
}

/// The window with a project open on the base form.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project whose resource file has the base form only, open in the designer.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("orders");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let first = file.forms[0].name.clone();

        resources::rename(&mut file, ResourceKind::Forms, &first, BASE).unwrap();

        let form = file.form(BASE).unwrap().root;

        button(&mut file, form, "OkButton", 100);
        button(&mut file, form, "CancelButton", 200);
        save_project(&mut project, file, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            engine,
            state,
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

    /// Runs a command, as its menu item would.
    fn run(&mut self, command: Command) {
        assert!(
            self.engine
                .trigger_action(self.state.action(command).unwrap()),
            "{command:?}"
        );
        self.settle();
    }

    /// Adds the derived form through the command and the name prompt.
    fn add_derived(&mut self) {
        self.run(Command::AddDerivedForm);
        assert_eq!(
            self.engine.widgets().top_modal(),
            Some(self.state.ids.name_prompt.root)
        );
        self.engine
            .dispatch(InputEvent::Text(DERIVED.into()), &mut self.state);
        self.settle();
        self.engine.dispatch(
            InputEvent::KeyDown {
                key: Key::Return,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut self.state,
        );
        self.settle();
    }

    /// Opens a form in the designer.
    fn open(&mut self, form: &str) {
        assert!(app::open_resource(
            &mut self.state,
            &mut self.engine,
            ResourceKind::Forms,
            form
        ));
        self.settle();
    }

    /// The inheritance marks on the surface: where each is, and whether it is hollow.
    fn marks(&mut self) -> Vec<(pushrod::geometry::Point, bool)> {
        let content = self.state.ids.surface.content;
        let cache = self.engine.widgets();

        cache
            .children_of(content)
            .iter()
            .filter_map(|&id| {
                let marker = cache.get_as::<InheritedMarker>(id)?;

                Some((cache.absolute_origin(id), marker.overridden()))
            })
            .collect()
    }

    /// The upper left-hand corner of a widget of the open form, in window coordinates.
    fn corner(&mut self, object: u32) -> pushrod::geometry::Point {
        let id = self.state.designer.form().unwrap().id(object).unwrap();
        let visible = self.engine.widgets().visible_rect(id).unwrap();

        point(visible.x, visible.y)
    }

    /// The edited resource file.
    fn file(&self) -> &FormFile {
        self.state.resources.as_ref().unwrap()
    }

    /// Changes the edited resource file as an editor does, then tells the window.
    fn edit(&mut self, change: impl FnOnce(&mut FormFile)) {
        change(self.state.resources.as_mut().unwrap());
        app::set_modified(&mut self.state, &mut self.engine, true);
        self.settle();
    }
}

#[test]
fn add_derived_form_derives_from_the_open_form_and_marks_its_inherited_widgets() {
    let mut f = Fixture::new();

    assert!(f.marks().is_empty());
    f.add_derived();

    let file = f.file().clone();
    let derived = file.form(DERIVED).expect("the derived form").root;

    assert_eq!(
        inheritance::base_name(&file, DERIVED).as_deref(),
        Some(BASE)
    );
    assert_eq!(child_names(&file, derived), ["OkButton", "CancelButton"]);

    f.open(DERIVED);

    let ok = named(&file, derived, "OkButton");
    let cancel = named(&file, derived, "CancelButton");
    let expected: Vec<_> = [ok, cancel]
        .into_iter()
        .map(|object| {
            let corner = f.corner(object);

            (
                point(corner.x + MARKER_INSET, corner.y + MARKER_INSET),
                false,
            )
        })
        .collect();

    assert_eq!(f.marks(), expected);

    // The base form has no marks.
    f.open(BASE);
    assert!(f.marks().is_empty());
}

#[test]
fn an_edit_to_an_inherited_widget_is_an_override_and_its_mark_turns_hollow() {
    let mut f = Fixture::new();

    f.add_derived();
    f.open(DERIVED);

    let derived = f.file().form(DERIVED).unwrap().root;
    let ok = named(f.file(), derived, "OkButton");

    f.edit(|file| set_text(file, ok, "Place Order"));
    app::open_resource(&mut f.state, &mut f.engine, ResourceKind::Forms, DERIVED);
    f.settle();

    assert!(inheritance::overrides(&f.file().objects[ok as usize]).contains("text"));
    assert!(f.marks().iter().any(|&(_, hollow)| hollow));

    // The base changes its OK button: the derived form keeps its text.
    f.open(BASE);

    let base_ok = named(f.file(), f.file().form(BASE).unwrap().root, "OkButton");

    f.edit(|file| {
        set_text(file, base_ok, "Accept");
        file.objects[base_ok as usize].x = 120;
    });

    assert_eq!(text(f.file(), ok), "Place Order");
    assert_eq!(f.file().objects[ok as usize].x, 120);
}

#[test]
fn an_inherited_widget_cannot_be_deleted() {
    let mut f = Fixture::new();

    f.add_derived();
    f.open(DERIVED);

    let derived = f.file().form(DERIVED).unwrap().root;
    let ok = named(f.file(), derived, "OkButton");
    let id = f.state.designer.form().unwrap().id(ok).unwrap();

    f.engine.widgets().set_design_selection(&[id]);
    f.settle();
    f.run(Command::Delete);

    assert!(subtree(f.file(), derived).contains(&ok));
    assert_eq!(f.state.message, history::INHERITED_LOCKED);
}

#[test]
fn saving_writes_the_derived_form_up_to_date() {
    let mut f = Fixture::new();

    f.add_derived();
    f.run(Command::Save);

    let root = f.state.project.as_ref().unwrap().root().to_path_buf();
    let project = open_project(&root).unwrap();
    let saved = project.resource_file().unwrap();
    let derived = saved.form(DERIVED).unwrap().root;

    assert_eq!(child_names(saved, derived), ["OkButton", "CancelButton"]);
    assert_eq!(
        inheritance::base_name(saved, DERIVED).as_deref(),
        Some(BASE)
    );
}
