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

//! Tests for the inspector's property grid: its rows and headers for any widget, the layout
//! sections, and edits that show on the surface at once, are written to the resource file, and
//! undo, driven headless.

use std::time::Instant;

use acme_widgets::Rating;
use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::designer::layouts::{self, LayoutKind};
use chassis::inspector::grid::{
    self, ALIGN, ALIGN_ITEMS, APPEARANCE, BEHAVIOR, CELL_COLUMN, CELL_SPAN, DesignedProperties,
    IDENTITY, LABEL_ALIGN, LAYOUT, MARGIN, MARGINS, NAME, SPACING, STRETCH, Snapshot, WRAP_BELOW,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::form::{
    ChildLayout, FormFile, FormValue, LayoutSpec, ObjectRecord, Property, SymbolKind,
};
use pushrod::geometry::size;
use pushrod::properties::Property as Introspected;
use pushrod::registry::PropertyValue;
use pushrod::root_widget::RootWidget;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::{
    GridProperty, PropertyEditor, PropertyGrid, PropertySource,
};
use pushrod_widgets::button::Button;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// The OK button's object.
const OK: u32 = 1;

/// The Row layout's object.
const ROW: u32 = 2;

/// The Cancel button's object, inside the row.
const CANCEL: u32 = 3;

/// A dialog with an OK button placed by position, and a Row layout holding a Cancel button.
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 400;
    dialog.height = 300;

    let dialog = file.add_object(None, dialog);
    let mut ok = ObjectRecord::new("pushrod.button");

    ok.x = 200;
    ok.y = 150;
    ok.width = 90;
    ok.height = 28;
    ok.properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    file.add_object(Some(dialog), ok);

    let mut row = ObjectRecord::new(layouts::LAYOUT_PANEL);

    row.y = 220;
    row.width = 300;
    row.height = 40;
    layouts::set_spec(&mut row, Some(LayoutKind::Row.default_spec()));

    let row = file.add_object(Some(dialog), row);
    let mut cancel = ObjectRecord::new("pushrod.button");

    cancel.width = 90;
    cancel.height = 28;
    cancel
        .properties
        .push(Property::named("text", FormValue::Text("Cancel".into())));
    layouts::set_child_layout(&mut cancel, layouts::child_settings(0, 1, [0; 4]));
    file.add_object(Some(row), cancel);

    file.add_symbol(SymbolKind::Id, OK, "OkButton");
    file.add_symbol(SymbolKind::Id, ROW, "Row1");
    file.add_symbol(SymbolKind::Id, CANCEL, "CancelButton");
    file.add_form(FORM, dialog);
    file
}

/// Builds the window and opens [`contact_file`]'s form.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    state.resources = Some(contact_file());
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 3,
        }),
    );
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Draws and runs a few frames, so layout, parts, and posted events are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Returns a widget on the surface by object number.
fn widget(state: &ChassisState, object: u32) -> WidgetId {
    state.designer.form().unwrap().id(object).unwrap()
}

/// Returns an object's record in the edited resource file.
fn record(state: &ChassisState, object: u32) -> &ObjectRecord {
    &state.resources.as_ref().unwrap().objects[object as usize]
}

/// Returns an object's named property in the edited resource file.
fn named(state: &ChassisState, object: u32, name: &str) -> Option<FormValue> {
    record(state, object)
        .properties
        .iter()
        .find_map(|property| match property {
            Property::Named { name: n, value } if n == name => Some(value.clone()),
            _ => None,
        })
}

/// Selects one widget on the surface.
fn select(engine: &mut Engine<ChassisState>, state: &mut ChassisState, object: u32) {
    let id = widget(state, object);

    assert!(engine.widgets().set_design_selection(&[id]));
    settle(engine, state);
}

/// Returns the property grid.
fn grid<'a>(engine: &'a mut Engine<ChassisState>, state: &ChassisState) -> &'a PropertyGrid {
    engine
        .widgets()
        .get_as::<PropertyGrid>(state.ids.inspector.grid)
        .unwrap()
}

/// Returns the grid's row of a property.
fn row(engine: &mut Engine<ChassisState>, state: &ChassisState, name: &str) -> GridProperty {
    grid(engine, state)
        .property(name)
        .cloned()
        .unwrap_or_else(|| panic!("no row {name}"))
}

/// Commits a value in the grid, as the user would, and lets the edit go through.
fn edit(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    name: &str,
    value: PropertyValue,
) {
    engine
        .widgets()
        .get_as_mut::<PropertyGrid>(state.ids.inspector.grid)
        .unwrap()
        .set_value(name, value);
    settle(engine, state);
}

/// Runs a command through its action, as its menu item does.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

#[test]
fn a_selected_widget_shows_its_properties_under_the_mockups_headers() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, OK);

    let categories = grid(&mut engine, &state).categories().to_vec();

    // Identity, Layout, Behavior, Appearance, in that order, as in the mockup, then the
    // button's own properties under its type.
    assert_eq!(
        categories,
        [IDENTITY, LAYOUT, BEHAVIOR, APPEARANCE, "Button"]
    );

    let name = row(&mut engine, &state, NAME);

    assert_eq!(name.value, PropertyValue::Text("OkButton".into()));
    assert!(!name.read_only);
    assert_eq!(row(&mut engine, &state, "text").category, IDENTITY);
    assert_eq!(
        row(&mut engine, &state, "text").value,
        PropertyValue::Text("OK".into())
    );
    assert_eq!(row(&mut engine, &state, "x").value, PropertyValue::Int(200));
    assert_eq!(row(&mut engine, &state, "width").category, LAYOUT);
    assert!(!row(&mut engine, &state, "x").read_only);
    assert_eq!(row(&mut engine, &state, "hidden").category, BEHAVIOR);
    assert_eq!(row(&mut engine, &state, "color").category, APPEARANCE);

    // Outside a layout, there are no layout settings.
    for name in ["stretch", "margin_left", "align_vertical", STRETCH, ALIGN] {
        assert!(grid(&mut engine, &state).property(name).is_none(), "{name}");
    }
}

#[test]
fn values_changed_from_their_defaults_are_marked() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, OK);

    // A fresh button's text is its display name, so "OK" is changed; "hidden" is not.
    assert!(row(&mut engine, &state, "text").is_changed());
    assert!(!row(&mut engine, &state, "hidden").is_changed());
}

#[test]
fn an_edit_shows_on_the_surface_at_once_and_undoes() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, OK);

    select(&mut engine, &mut state, OK);

    let steps = engine.undo_stack().undo_len();

    edit(
        &mut engine,
        &mut state,
        "text",
        PropertyValue::Text("Save".into()),
    );

    assert_eq!(
        engine.widgets().get_as::<Button>(ok).unwrap().get_text(),
        "Save"
    );
    assert_eq!(
        named(&state, OK, "text"),
        Some(FormValue::Text("Save".into()))
    );
    assert_eq!(engine.undo_stack().undo_len(), steps + 1);
    assert!(state.can_undo);
    assert_eq!(
        row(&mut engine, &state, "text").value,
        PropertyValue::Text("Save".into())
    );

    run(&mut engine, &mut state, Command::Undo);

    assert_eq!(
        engine.widgets().get_as::<Button>(ok).unwrap().get_text(),
        "OK"
    );
    assert_eq!(
        named(&state, OK, "text"),
        Some(FormValue::Text("OK".into()))
    );
    assert_eq!(
        row(&mut engine, &state, "text").value,
        PropertyValue::Text("OK".into())
    );

    run(&mut engine, &mut state, Command::Redo);

    assert_eq!(
        engine.widgets().get_as::<Button>(ok).unwrap().get_text(),
        "Save"
    );
    assert_eq!(
        named(&state, OK, "text"),
        Some(FormValue::Text("Save".into()))
    );
}

#[test]
fn position_edits_go_to_the_objects_own_fields() {
    let (mut engine, mut state) = start();
    let ok = widget(&state, OK);

    select(&mut engine, &mut state, OK);
    edit(&mut engine, &mut state, "x", PropertyValue::Int(120));

    assert_eq!(engine.widgets().get(ok).unwrap().get_origin().x, 120);
    assert_eq!(record(&state, OK).x, 120);
    assert_eq!(named(&state, OK, "x"), None);

    run(&mut engine, &mut state, Command::Undo);

    assert_eq!(engine.widgets().get(ok).unwrap().get_origin().x, 200);
    assert_eq!(record(&state, OK).x, 200);
}

#[test]
fn a_widget_in_a_row_has_an_in_row_section() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, CANCEL);

    let categories = grid(&mut engine, &state).categories().to_vec();

    // The In Row section comes last, as in the layout mockup.
    assert_eq!(categories.last().map(String::as_str), Some("In Row"));
    assert_eq!(
        row(&mut engine, &state, STRETCH).value,
        PropertyValue::Int(0)
    );
    // Align is the row's cross axis: vertical, stored as center.
    assert_eq!(row(&mut engine, &state, ALIGN).value, PropertyValue::Int(1));
    assert_eq!(
        row(&mut engine, &state, MARGIN).value,
        PropertyValue::Int(0)
    );
    assert!(grid(&mut engine, &state).property(CELL_COLUMN).is_none());
    // The row places it, so its position and size are read-only.
    assert!(row(&mut engine, &state, "x").read_only);
    assert!(row(&mut engine, &state, "width").read_only);
}

#[test]
fn in_row_settings_apply_to_the_layout_and_undo() {
    let (mut engine, mut state) = start();
    let cancel = widget(&state, CANCEL);

    select(&mut engine, &mut state, CANCEL);
    edit(&mut engine, &mut state, STRETCH, PropertyValue::Int(1));

    let child = layouts::child_layout_of(record(&state, CANCEL))
        .unwrap()
        .clone();

    assert_eq!(child.stretch, 1);
    assert_eq!(
        engine
            .widgets()
            .get(cancel)
            .unwrap()
            .layout_params()
            .stretch,
        1
    );
    // Stretched, it takes the row's spare width.
    assert!(engine.widgets().get(cancel).unwrap().get_size().w > 90);

    edit(&mut engine, &mut state, MARGIN, PropertyValue::Int(4));

    assert_eq!(
        layouts::child_layout_of(record(&state, CANCEL))
            .unwrap()
            .margins,
        [4; 4]
    );

    run(&mut engine, &mut state, Command::Undo);
    run(&mut engine, &mut state, Command::Undo);

    assert_eq!(
        layouts::child_layout_of(record(&state, CANCEL))
            .unwrap()
            .stretch,
        0
    );
    assert_eq!(
        engine
            .widgets()
            .get(cancel)
            .unwrap()
            .layout_params()
            .stretch,
        0
    );
    assert_eq!(
        row(&mut engine, &state, STRETCH).value,
        PropertyValue::Int(0)
    );
}

#[test]
fn a_selected_layout_shows_and_edits_its_own_settings() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, ROW);

    assert!(
        grid(&mut engine, &state)
            .categories()
            .contains(&"Row Layout".to_string())
    );
    assert_eq!(
        row(&mut engine, &state, SPACING).value,
        PropertyValue::Int(8)
    );
    assert_eq!(
        row(&mut engine, &state, MARGINS).value,
        PropertyValue::Int(0)
    );
    assert_eq!(
        row(&mut engine, &state, ALIGN_ITEMS).value,
        PropertyValue::Int(1)
    );
    assert!(!row(&mut engine, &state, SPACING).is_changed());

    edit(&mut engine, &mut state, SPACING, PropertyValue::Int(16));

    assert_eq!(
        layouts::spec_of(state.resources.as_ref().unwrap(), ROW),
        Some(&LayoutSpec::new(2, vec![16, 0, 1]))
    );
    assert!(row(&mut engine, &state, SPACING).is_changed());

    run(&mut engine, &mut state, Command::Undo);

    assert_eq!(
        layouts::spec_of(state.resources.as_ref().unwrap(), ROW),
        Some(&LayoutSpec::new(2, vec![8, 0, 1]))
    );
}

#[test]
fn nothing_selected_shows_the_form_and_its_position_is_read_only() {
    let (mut engine, mut state) = start();

    engine.widgets().set_design_selection(&[]);
    settle(&mut engine, &mut state);

    assert_eq!(
        row(&mut engine, &state, "width").value,
        PropertyValue::Int(400)
    );
    assert!(row(&mut engine, &state, "x").read_only);
    assert!(!row(&mut engine, &state, "width").read_only);
}

/// Selects several widgets on the surface, in order.
fn select_all(engine: &mut Engine<ChassisState>, state: &mut ChassisState, objects: &[u32]) {
    let ids: Vec<WidgetId> = objects.iter().map(|&o| widget(state, o)).collect();

    assert!(engine.widgets().set_design_selection(&ids));
    settle(engine, state);
}

/// Returns a button's text on the surface.
fn button_text(engine: &mut Engine<ChassisState>, state: &ChassisState, object: u32) -> String {
    let id = widget(state, object);

    engine
        .widgets()
        .get_as::<Button>(id)
        .unwrap()
        .get_text()
        .to_string()
}

#[test]
fn several_widgets_show_their_shared_properties_with_differing_values_blank() {
    let (mut engine, mut state) = start();

    select_all(&mut engine, &mut state, &[OK, CANCEL]);

    let grid = grid(&mut engine, &state);
    let text = grid.property("text").cloned().unwrap();
    let width = grid.property("width").cloned().unwrap();

    // "OK" and "Cancel" differ: shown blank.
    assert!(text.mixed);
    assert_eq!(grid.display_text(&text), "");
    // Both are 90 wide; the Cancel button's is set by its row, so neither is edited here.
    assert!(!width.mixed);
    assert_eq!(width.value, PropertyValue::Int(90));
    assert!(width.read_only);
    // Each has its own name, and only the Cancel button is in the row.
    assert!(grid.property(NAME).is_none());
    assert!(grid.property(STRETCH).is_none());
}

#[test]
fn one_edit_applies_to_every_selected_widget_and_undoes_in_one_step() {
    let (mut engine, mut state) = start();

    select_all(&mut engine, &mut state, &[OK, CANCEL]);

    let steps = engine.undo_stack().undo_len();

    edit(
        &mut engine,
        &mut state,
        "text",
        PropertyValue::Text("Close".into()),
    );

    for object in [OK, CANCEL] {
        assert_eq!(button_text(&mut engine, &state, object), "Close");
        assert_eq!(
            named(&state, object, "text"),
            Some(FormValue::Text("Close".into()))
        );
    }

    assert_eq!(engine.undo_stack().undo_len(), steps + 1);

    let text = row(&mut engine, &state, "text");

    assert!(!text.mixed);
    assert_eq!(text.value, PropertyValue::Text("Close".into()));

    run(&mut engine, &mut state, Command::Undo);

    assert_eq!(button_text(&mut engine, &state, OK), "OK");
    assert_eq!(button_text(&mut engine, &state, CANCEL), "Cancel");
    assert_eq!(
        named(&state, OK, "text"),
        Some(FormValue::Text("OK".into()))
    );
    assert_eq!(
        named(&state, CANCEL, "text"),
        Some(FormValue::Text("Cancel".into()))
    );
    assert!(row(&mut engine, &state, "text").mixed);

    run(&mut engine, &mut state, Command::Redo);

    for object in [OK, CANCEL] {
        assert_eq!(button_text(&mut engine, &state, object), "Close");
    }
}

#[test]
fn a_mixed_value_set_to_the_first_widgets_value_still_applies_to_all() {
    let (mut engine, mut state) = start();

    select_all(&mut engine, &mut state, &[OK, CANCEL]);
    edit(
        &mut engine,
        &mut state,
        "text",
        PropertyValue::Text("OK".into()),
    );

    assert_eq!(button_text(&mut engine, &state, CANCEL), "OK");
    assert_eq!(
        named(&state, CANCEL, "text"),
        Some(FormValue::Text("OK".into()))
    );
}

#[test]
fn shared_rows_keep_what_every_widget_has_and_blank_what_differs() {
    let first = vec![
        GridProperty::new(IDENTITY, NAME, PropertyValue::Text("OkButton".into())),
        GridProperty::new(APPEARANCE, "text", PropertyValue::Text("OK".into()))
            .default_value(PropertyValue::Text(String::new())),
        GridProperty::new(BEHAVIOR, "count", PropertyValue::Int(1))
            .default_value(PropertyValue::Int(0)),
        GridProperty::new(LAYOUT, "width", PropertyValue::Int(90)),
        GridProperty::new("Slider", "value", PropertyValue::Int(5)),
        GridProperty::new(APPEARANCE, "icon", PropertyValue::Text(String::new()))
            .editor(PropertyEditor::Picker),
    ];
    let other = vec![
        GridProperty::new(IDENTITY, NAME, PropertyValue::Text("CancelButton".into())),
        GridProperty::new(APPEARANCE, "text", PropertyValue::Text("Cancel".into()))
            .default_value(PropertyValue::Text(String::new())),
        GridProperty::new(BEHAVIOR, "count", PropertyValue::Int(1))
            .default_value(PropertyValue::Int(2)),
        GridProperty::new(LAYOUT, "width", PropertyValue::Int(90)).read_only(true),
        GridProperty::new("Slider", "value", PropertyValue::Float(5.0)),
        GridProperty::new(APPEARANCE, "icon", PropertyValue::Text(String::new()))
            .editor(PropertyEditor::Picker),
    ];
    let rows = grid::shared_rows(first, &[other]);
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();

    // The names are each widget's own, the values of different kinds are left out, and so is
    // the picker.
    assert_eq!(names, ["text", "count", "width"]);
    assert!(rows[0].mixed);
    assert_eq!(rows[0].default, Some(PropertyValue::Text(String::new())));
    assert!(!rows[1].mixed);
    assert_eq!(rows[1].default, None);
    assert!(rows[2].read_only);
}

#[test]
fn a_widget_and_a_layout_share_only_their_common_rows() {
    let (mut engine, mut state) = start();

    select_all(&mut engine, &mut state, &[OK, ROW]);

    let grid = grid(&mut engine, &state);

    assert!(!grid.properties().is_empty());
    assert!(grid.property(NAME).is_none());
    assert!(grid.property(SPACING).is_none());
    assert!(grid.property("text").is_none());
}

#[test]
fn a_third_party_widget_shows_its_own_properties_under_its_type() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(200, 100))));

    let id = cache.add(Box::new(Rating::new(5)));
    let mut source = DesignedProperties::new(Snapshot {
        widget: Some(id),
        name: "Stars".into(),
        type_name: "acme.rating".into(),
        ..Snapshot::default()
    });
    let rows = source.properties(&cache);
    let category = |name: &str| {
        rows.iter()
            .find(|row| row.name == name)
            .map(|row| row.category.clone())
    };

    assert_eq!(category(NAME).as_deref(), Some(IDENTITY));
    assert_eq!(category("max").as_deref(), Some("Rating"));
    assert_eq!(category("value").as_deref(), Some("Rating"));
    assert_eq!(category("width").as_deref(), Some(LAYOUT));

    // The type's own header follows the four standard ones.
    let first_rating = rows
        .iter()
        .position(|row| row.category == "Rating")
        .unwrap();

    assert!(
        rows[..first_rating]
            .iter()
            .all(|row| row.category != "Rating")
    );
    assert!(
        rows[first_rating..]
            .iter()
            .all(|row| row.category == "Rating")
    );

    source
        .set_property(&mut cache, "value", &PropertyValue::Int(4))
        .unwrap();

    assert!(
        cache
            .get(id)
            .unwrap()
            .properties()
            .contains(&Introspected::int("value", 4))
    );
    assert!(
        source
            .set_property(&mut cache, NAME, &PropertyValue::Text("x".into()))
            .is_err()
    );
}

#[test]
fn nothing_inspected_lists_nothing() {
    let cache = WidgetCache::new();
    let source = DesignedProperties::new(Snapshot::default());

    assert!(source.properties(&cache).is_empty());
}

#[test]
fn layout_sections_name_their_layout() {
    assert_eq!(grid::in_layout_title(LayoutKind::Row), "In Row");
    assert_eq!(grid::in_layout_title(LayoutKind::Form), "In Form");
    assert_eq!(grid::layout_title(LayoutKind::Column), "Column Layout");
}

#[test]
fn a_form_layout_lists_its_label_alignment_and_wrap_width() {
    let rows = grid::layout_rows(LayoutKind::Form, &LayoutKind::Form.default_spec());
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();

    assert_eq!(
        names,
        [
            SPACING,
            MARGINS,
            grid::COLUMN_SPACING,
            LABEL_ALIGN,
            WRAP_BELOW
        ]
    );
    assert!(rows.iter().all(|row| row.category == "Form Layout"));
    assert_eq!(rows[4].value, PropertyValue::Int(280));
    assert!(grid::layout_rows(LayoutKind::None, &LayoutSpec::default()).is_empty());
}

#[test]
fn a_child_of_a_form_layout_lists_its_cell() {
    let child = layouts::child_settings(0, 0, [1, 0, 1, 1]);
    let rows = grid::in_layout_rows(LayoutKind::Form, &child);
    let value = |name: &str| {
        rows.iter()
            .find(|row| row.name == name)
            .unwrap()
            .value
            .clone()
    };

    assert_eq!(value(CELL_COLUMN), PropertyValue::Int(1));
    assert_eq!(value(CELL_SPAN), PropertyValue::Int(1));
    assert!(grid::in_layout_rows(LayoutKind::None, &child).is_empty());
}

#[test]
fn child_settings_follow_the_layouts_axis() {
    let mut child = ChildLayout::default();

    grid::set_child_setting(&mut child, LayoutKind::Row, ALIGN, &PropertyValue::Int(2)).unwrap();
    assert_eq!((child.horizontal, child.vertical), (0, 2));

    grid::set_child_setting(
        &mut child,
        LayoutKind::Column,
        ALIGN,
        &PropertyValue::Int(3),
    )
    .unwrap();
    assert_eq!((child.horizontal, child.vertical), (3, 2));

    assert!(
        grid::set_child_setting(&mut child, LayoutKind::Row, ALIGN, &PropertyValue::Int(4))
            .is_err()
    );
    assert!(
        grid::set_child_setting(
            &mut child,
            LayoutKind::Row,
            STRETCH,
            &PropertyValue::Int(-1)
        )
        .is_err()
    );
    // A row has no cells.
    assert!(
        grid::set_child_setting(
            &mut child,
            LayoutKind::Row,
            CELL_COLUMN,
            &PropertyValue::Int(1)
        )
        .is_err()
    );
    grid::set_child_setting(
        &mut child,
        LayoutKind::Form,
        CELL_SPAN,
        &PropertyValue::Int(2),
    )
    .unwrap();
    assert_eq!(child.cell[2], 2);
}

#[test]
fn layout_settings_fill_missing_parameters_and_refuse_bad_values() {
    let mut spec = LayoutSpec::new(3, vec![4]);

    grid::set_layout_setting(
        &mut spec,
        LayoutKind::Form,
        WRAP_BELOW,
        &PropertyValue::Int(300),
    )
    .unwrap();
    // The parameters between come from the Form layout's starting settings.
    assert_eq!(spec.params, vec![4, 0, 8, 2, 300]);

    assert!(
        grid::set_layout_setting(
            &mut spec,
            LayoutKind::Form,
            SPACING,
            &PropertyValue::Int(-2)
        )
        .is_err()
    );
    assert!(
        grid::set_layout_setting(
            &mut spec,
            LayoutKind::Form,
            ALIGN_ITEMS,
            &PropertyValue::Int(1)
        )
        .is_err()
    );
    assert!(
        grid::set_layout_setting(
            &mut spec,
            LayoutKind::Form,
            LABEL_ALIGN,
            &PropertyValue::Int(9)
        )
        .is_err()
    );
    assert_eq!(grid::param_index(LayoutKind::Row, ALIGN_ITEMS), Some(2));
    assert_eq!(grid::param_index(LayoutKind::None, SPACING), None);
}

#[test]
fn record_changes_go_where_the_loader_reads_them() {
    let mut record = ObjectRecord::new("pushrod.button");

    grid::record_change(&mut record, None, "width", &PropertyValue::Int(120)).unwrap();
    grid::record_change(&mut record, None, "behavior", &PropertyValue::Int(3)).unwrap();
    grid::record_change(&mut record, None, "text", &PropertyValue::Text("Go".into())).unwrap();
    grid::record_change(
        &mut record,
        None,
        "text",
        &PropertyValue::Text("Stop".into()),
    )
    .unwrap();

    assert_eq!((record.width, record.behavior), (120, 3));
    assert_eq!(
        record.properties,
        vec![Property::named("text", FormValue::Text("Stop".into()))]
    );

    assert!(
        grid::record_change(&mut record, None, NAME, &PropertyValue::Text("A".into())).is_err()
    );
    assert!(grid::record_change(&mut record, None, STRETCH, &PropertyValue::Int(1)).is_err());
    assert!(grid::record_change(&mut record, None, SPACING, &PropertyValue::Int(1)).is_err());
    assert!(grid::record_change(&mut record, None, "width", &PropertyValue::Int(-1)).is_err());

    grid::record_change(
        &mut record,
        Some(LayoutKind::Column),
        STRETCH,
        &PropertyValue::Int(2),
    )
    .unwrap();
    assert_eq!(layouts::child_layout_of(&record).unwrap().stretch, 2);

    layouts::set_spec(&mut record, Some(LayoutKind::Column.default_spec()));
    grid::record_change(&mut record, None, MARGINS, &PropertyValue::Int(6)).unwrap();
    assert_eq!(
        pushrod::form::loader::stored_spec(&record).unwrap().params,
        vec![8, 6, 3]
    );
}

#[test]
fn categories_put_the_types_own_properties_under_its_name() {
    let own = |name: &str, value: PropertyValue| {
        grid::category_of(&Introspected::new(name, value), false, "Slider")
    };

    assert_eq!(own("text", PropertyValue::Text(String::new())), IDENTITY);
    assert_eq!(own("vertical", PropertyValue::Bool(true)), BEHAVIOR);
    assert_eq!(own("font", PropertyValue::Text(String::new())), APPEARANCE);
    assert_eq!(own("track_color", PropertyValue::Int(0)), APPEARANCE);
    assert_eq!(own("max", PropertyValue::Int(10)), "Slider");
    assert_eq!(
        grid::category_of(&Introspected::int("max", 1), false, ""),
        APPEARANCE
    );
    assert_eq!(
        grid::category_of(&Introspected::bool("hidden", false), true, "Slider"),
        BEHAVIOR
    );
    assert_eq!(
        grid::stored_value(&PropertyValue::Int(3)),
        Some(FormValue::Int(3))
    );
}

#[test]
fn the_grid_keeps_its_keys_from_the_designers_commands() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, OK);
    assert!(chassis::designer::history::designer_has_keyboard(
        engine.widgets(),
        &state
    ));

    assert!(engine.widgets().set_focus(state.ids.inspector.grid));

    // Delete belongs to the grid (it resets a value), not to the designer's Delete command.
    assert!(!chassis::designer::history::designer_has_keyboard(
        engine.widgets(),
        &state
    ));
}
