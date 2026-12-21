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

//! Sample data at design time (#628): reading CSV and JSON files, filling lists and tables on
//! the design surface, the inspector's settings, generation, and what is shipped.

use std::fs;
use std::path::Path;
use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::designer::sample_data::{self, Sample};
use chassis::project::io::new_project;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{
    FormFile, FormValue, ObjectRecord, Property, SymbolKind, loader::load as load_form,
};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_widgets::list_view::{ListModel, ListView, VecModel};
use pushrod_widgets::table_view::{TableModel, TableView, VecTable};

/// The form's name.
const FORM: &str = "DIALOG";

/// The object number and symbol of the widget under test.
const WIDGET: u32 = 1;

/// Returns the standard widgets' registry.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// A dialog with one list or table, with the given text properties.
fn file(type_name: &str, properties: &[(&str, &str)]) -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 440;
    dialog.height = 300;

    let dialog = file.add_object(None, dialog);
    let mut widget = ObjectRecord::new(type_name);

    widget.x = 20;
    widget.y = 20;
    widget.width = 400;
    widget.height = 200;

    for (name, value) in properties {
        widget
            .properties
            .push(Property::named(name, FormValue::Text((*value).to_string())));
    }

    file.add_object(Some(dialog), widget);
    file.add_symbol(SymbolKind::Id, WIDGET, "PeopleTable");
    file.add_form(FORM, dialog);
    file
}

/// Writes a file into the project folder.
fn put(root: &Path, name: &str, text: &str) {
    let path = root.join(name);

    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Draws and runs a few frames.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Opens a new project in `root` holding `resources`, with the form's list or table selected.
fn start(root: &Path, resources: FormFile) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);
    let project = new_project(root, &registry()).unwrap();

    settle(&mut engine, &mut state);
    app::set_project(&mut state, &mut engine, project);
    state.resources = Some(resources);
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 1,
        }),
    );
    settle(&mut engine, &mut state);
    select(&mut engine, &mut state);
    (engine, state)
}

/// Runs a command as its menu item would.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

/// Selects the list or table on the design surface.
fn select(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let id = state.designer.form().unwrap().id(WIDGET).unwrap();

    assert!(engine.widgets().set_design_selection(&[id]));
    settle(engine, state);
}

/// Returns the rows the designed table shows.
fn table_rows(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<Vec<String>> {
    let id = state.designer.form().unwrap().id(WIDGET).unwrap();
    let table = engine.widgets().get_as::<TableView>(id).unwrap();
    let model = table.model::<VecTable>().unwrap();

    (0..model.row_count())
        .map(|row| {
            (0..table.columns().len())
                .map(|column| model.cell(row, column))
                .collect()
        })
        .collect()
}

/// Returns a stored property of the widget under test.
fn stored(state: &ChassisState, name: &str) -> Option<FormValue> {
    state.resources.as_ref().unwrap().objects[WIDGET as usize]
        .properties
        .iter()
        .find_map(|p| match p {
            Property::Named { name: n, value } if n == name => Some(value.clone()),
            _ => None,
        })
}

/// Clicks a row's value in the property grid.
fn click_row(engine: &mut Engine<ChassisState>, state: &mut ChassisState, row: &str) {
    let grid = state.ids.inspector.grid;

    // The sections above are closed, so the sample-data rows are in view.
    for section in ["Layout", "Behavior", "Appearance"] {
        engine
            .widgets()
            .get_as_mut::<PropertyGrid>(grid)
            .unwrap()
            .set_collapsed(section, true);
    }

    settle(engine, state);

    let cell = engine
        .widgets()
        .get_as::<PropertyGrid>(grid)
        .unwrap()
        .value_rect(row)
        .unwrap_or_else(|| panic!("the {row} row is in view"));
    let origin = engine.widgets().absolute_origin(grid);
    let at = point(origin.x + cell.x + 9, origin.y + cell.y + cell.h as i32 / 2);

    for event in [
        InputEvent::MouseMove { position: at },
        InputEvent::MouseDown {
            button: MouseButton::Left,
            position: at,
            clicks: 1,
        },
        InputEvent::MouseUp {
            button: MouseButton::Left,
            position: at,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, state);
    }

    settle(engine, state);
}

#[test]
fn csv_fields_may_be_quoted() {
    assert_eq!(
        sample_data::parse_csv("a,b\r\n\"x, y\",\"say \"\"hi\"\"\"\n\n1,\"two\nlines\""),
        [
            vec!["a", "b"],
            vec!["x, y", "say \"hi\""],
            vec!["1", "two\nlines"]
        ]
    );
}

#[test]
fn json_and_csv_files_load() {
    let dir = tempfile::tempdir().unwrap();

    put(
        dir.path(),
        "o.json",
        r#"[{"Name": "Jane Doe", "Qty": 2}, {"Name": "John Doe"}]"#,
    );
    put(dir.path(), "a.json", r#"["one", ["two", true]]"#);
    put(dir.path(), "c.csv", "\u{feff}Name\nJane\tDoe\n");

    let objects = sample_data::load(dir.path(), "o.json").unwrap();

    assert_eq!(objects.header, ["Name", "Qty"]);
    assert_eq!(objects.rows, [["Jane Doe", "2"], ["John Doe", ""]]);
    assert_eq!(
        sample_data::load(dir.path(), "a.json").unwrap().rows,
        [vec!["one"], vec!["two", "true"]]
    );
    assert_eq!(
        sample_data::load(dir.path(), "c.csv").unwrap(),
        Sample {
            header: vec!["Name".into()],
            rows: vec![vec!["Jane Doe".into()]],
        }
    );
}

#[test]
fn json_keys_keep_the_order_of_the_file() {
    let dir = tempfile::tempdir().unwrap();

    put(
        dir.path(),
        "o.json",
        r#"[{"Name": "Jane Doe", "Email": "jane.doe@example.com"}, {"City": "Anytown"}]"#,
    );

    let sample = sample_data::load(dir.path(), "o.json").unwrap();

    assert_eq!(sample.header, ["Name", "Email", "City"]);
    assert_eq!(sample.rows[0], ["Jane Doe", "jane.doe@example.com", ""]);
}

#[test]
fn only_whole_words_make_a_generated_column_numeric() {
    let titles = ["Country", "Paid", "Width", "Message", "Stage"];
    let columns: Vec<String> = titles.iter().map(|t| (*t).to_string()).collect();
    let rows = sample_data::parse_csv(&sample_data::generate(&columns, 1));

    assert_eq!(rows[1], titles.map(|t| format!("{t} 1")));

    let columns = ["Qty", "Order ID", "item_count", "Age"].map(String::from);
    let rows = sample_data::parse_csv(&sample_data::generate(&columns, 1));

    assert_eq!(rows[1], ["1", "1", "1", "1"]);
}

#[test]
fn only_data_files_inside_the_project_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("project");

    put(&root, "bad.json", "{}");
    put(&root, "notes.txt", "a");
    put(dir.path(), "outside.csv", "a\n1\n");

    for file in [
        "../outside.csv",
        "notes.txt",
        "bad.json",
        "missing.csv",
        dir.path().join("outside.csv").to_str().unwrap(),
    ] {
        assert!(sample_data::load(&root, file).is_err(), "{file}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_project_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("project");

    fs::create_dir_all(&root).unwrap();
    put(dir.path(), "outside.csv", "a\n1\n");
    std::os::unix::fs::symlink(dir.path().join("outside.csv"), root.join("in.csv")).unwrap();

    assert!(sample_data::load(&root, "in.csv").is_err());
}

#[test]
fn cells_go_to_columns_by_title_or_else_by_position() {
    let sample = Sample {
        header: vec!["city".into(), "name".into()],
        rows: vec![vec!["Anytown".into(), "Jane Doe".into()]],
    };

    assert_eq!(
        sample_data::rows_for(&sample, &["Name".into(), "City".into()]),
        [["Jane Doe", "Anytown"]]
    );
    assert_eq!(
        sample_data::rows_for(&sample, &["Who".into()]),
        [["Anytown", "Jane Doe"]]
    );
}

#[test]
fn generated_values_are_fictional_and_files_are_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let table = file("pushrod.table_view", &[("columns", "Name, E-mail, Phone")]);
    let record = &table.objects[WIDGET as usize];
    let first = sample_data::write_generated(dir.path(), "People", record).unwrap();
    let second = sample_data::write_generated(dir.path(), "People", record).unwrap();

    assert_eq!(first, "sample-data/people.csv");
    assert_eq!(second, "sample-data/people_2.csv");

    let sample = sample_data::load(dir.path(), &first).unwrap();

    assert_eq!(sample.header, ["Name", "E-mail", "Phone"]);
    assert_eq!(sample.rows.len(), sample_data::GENERATED_ROWS);
    assert_eq!(sample.rows[0][0], "Jane Doe");

    for row in &sample.rows {
        assert!(row[1].ends_with("@example.com"), "{}", row[1]);
        assert!(row[2].starts_with("555-01"), "{}", row[2]);
    }
}

#[test]
fn the_designer_fills_a_table_from_its_file_without_shipping_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo");
    let table = file(
        "pushrod.table_view",
        &[("columns", "Name, City"), ("sample_data", "people.csv")],
    );

    fs::create_dir_all(&root).unwrap();

    let (mut engine, mut state) = start(&root, table.clone());

    // The file is written after the project is made, so the form is opened again.
    put(&root, "people.csv", "City,Name\nAnytown,Jane Doe\n");
    app::set_open_form(&mut state, &mut engine, None);
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 1,
        }),
    );
    settle(&mut engine, &mut state);

    assert_eq!(table_rows(&mut engine, &state), [["Jane Doe", "Anytown"]]);
    run(&mut engine, &mut state, Command::Save);

    let saved = fs::read(state.project.as_ref().unwrap().resource_path().unwrap()).unwrap();

    assert!(!String::from_utf8_lossy(&saved).contains("Jane Doe"));
}

#[test]
fn a_list_shows_the_first_column() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo");
    let list = file("pushrod.list_view", &[("items", "Authored")]);

    fs::create_dir_all(&root).unwrap();

    let (mut engine, mut state) = start(&root, list);

    click_row(&mut engine, &mut state, "Data");

    let id = state.designer.form().unwrap().id(WIDGET).unwrap();
    let view = engine.widgets().get_as::<ListView>(id).unwrap();
    let model = view.model::<VecModel>().unwrap();

    assert_eq!(model.len(), sample_data::GENERATED_ROWS);
    assert_eq!(model.item(0), "Item 1");

    // Undo names no file again, and the authored items return.
    run(&mut engine, &mut state, Command::Undo);

    let view = engine.widgets().get_as::<ListView>(id).unwrap();

    assert_eq!(view.model::<VecModel>().unwrap().item(0), "Authored");
}

#[test]
fn generate_then_ship_from_the_inspector() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo");

    fs::create_dir_all(&root).unwrap();

    let (mut engine, mut state) = start(&root, file("pushrod.table_view", &[]));

    assert!(table_rows(&mut engine, &state).is_empty());
    click_row(&mut engine, &mut state, "Data");

    assert_eq!(
        stored(&state, "sample_data"),
        Some(FormValue::Text("sample-data/peopletable.csv".into()))
    );
    assert_eq!(table_rows(&mut engine, &state)[0][0], "Jane Doe");
    assert_eq!(stored(&state, "sample_rows"), None);

    click_row(&mut engine, &mut state, "Ship with app");

    assert_eq!(
        stored(&state, "ship_sample_data"),
        Some(FormValue::Bool(true))
    );
    assert!(matches!(
        stored(&state, "sample_rows"),
        Some(FormValue::Text(rows)) if rows.starts_with("Jane Doe\t")
    ));

    // A file edited outside Chassis leaves the shipped rows stale, which Run saves first.
    let stale = |state: &ChassisState| {
        sample_data::shipped_is_stale(
            state.resources.as_ref().unwrap(),
            state.project.as_ref().unwrap().root(),
        )
    };

    run(&mut engine, &mut state, Command::Save);
    assert!(!stale(&state));
    put(&root, "sample-data/peopletable.csv", "Name\nCustomer 9\n");
    assert!(!state.status.modified);
    assert!(stale(&state));

    // Save reads the file again, and the built form shows its rows with no file at all.
    run(&mut engine, &mut state, Command::Save);
    assert!(!stale(&state));

    let resources = state.resources.clone().unwrap();
    let mut running: Engine<()> = Engine::new(size(500, 400), 30);
    let form = load_form(running.widgets(), &registry(), 0, &resources, FORM).unwrap();
    let table = running
        .widgets()
        .get_as::<TableView>(form.id(WIDGET).unwrap())
        .unwrap();

    assert_eq!(table.row_count(), 1);
    assert_eq!(table.model::<VecTable>().unwrap().cell(0, 0), "Customer 9");

    // Unticking takes the rows out again.
    click_row(&mut engine, &mut state, "Ship with app");
    assert_eq!(stored(&state, "sample_rows"), None);
}

#[test]
fn a_file_that_cannot_be_read_is_reported_and_the_form_still_opens() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo");

    fs::create_dir_all(&root).unwrap();

    let (mut engine, state) = start(
        &root,
        file("pushrod.table_view", &[("sample_data", "gone.csv")]),
    );

    assert!(table_rows(&mut engine, &state).is_empty());
    assert!(state.message.contains("gone.csv"), "{}", state.message);
}
