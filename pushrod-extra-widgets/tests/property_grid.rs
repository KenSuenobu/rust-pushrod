// Property Grid Tests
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

//! Tests that drive a property grid through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which syncs the parts), and the
//! queued events reach the callbacks.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::{
    BIND_BUTTON, CustomEditor, GridProperty, GridRow, PropertyBindRequested, PropertyEditor,
    PropertyGrid, PropertyGridCallbacks, PropertyList, WidgetProperties,
};
use pushrod_widgets::button::Button;
use pushrod_widgets::menu::Menu;
use pushrod_widgets::text_field::TextField;

/// The window's width and height.
const WINDOW: (u32, u32) = (400, 300);

/// Where the grid is, in the window.
const GRID_AT: Point = Point { x: 10, y: 10 };

/// A percentage stored as a fraction: shown as `25%`, typed as `25` or `25%`.
#[derive(Debug)]
struct Percent;

impl CustomEditor for Percent {
    /// Formats a fraction as a percentage.
    fn format(&self, value: &PropertyValue) -> String {
        match value {
            PropertyValue::Float(f) => format!("{}%", (f * 100.0).round()),
            other => format!("{other:?}"),
        }
    }

    /// Reads a percentage as a fraction.
    fn parse(&self, text: &str, _current: &PropertyValue) -> Option<PropertyValue> {
        let number = text.trim().trim_end_matches('%').parse::<f64>().ok()?;

        Some(PropertyValue::Float(number / 100.0))
    }
}

/// The properties the mockup shows, with an opacity using the custom editor.
fn mockup() -> PropertyList {
    PropertyList::new([
        GridProperty::new("Identity", "Name", PropertyValue::Text("SaveButton".into())),
        GridProperty::new("Appearance", "Text", PropertyValue::Text("Save".into()))
            .default_value(PropertyValue::Text(String::new())),
        GridProperty::new(
            "Appearance",
            "Background",
            PropertyValue::Color(Color::RGBA(50, 80, 160, 255)),
        ),
        GridProperty::new("Appearance", "Align", PropertyValue::Text("Center".into()))
            .editor(PropertyEditor::choice(["Start", "Center", "End"])),
        GridProperty::new("Appearance", "Opacity", PropertyValue::Float(0.5))
            .editor(PropertyEditor::Custom("percent".into())),
        GridProperty::new("Behavior", "Default", PropertyValue::Bool(true))
            .default_value(PropertyValue::Bool(false)),
        GridProperty::new("Behavior", "Disabled", PropertyValue::Bool(false)),
        GridProperty::new("Behavior", "Tab order", PropertyValue::Int(3))
            .editor(PropertyEditor::Integer { min: 0, max: 99 }),
        GridProperty::new("Behavior", "Kind", PropertyValue::Text("push".into())).read_only(true),
    ])
}

/// A window holding a property grid at (10, 10), with the changes it reported.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    grid: WidgetId,
}

impl Fixture {
    /// Builds the window around a grid and draws it.
    ///
    /// # Arguments
    ///
    /// * `grid` - The grid, not yet placed.
    fn new(grid: PropertyGrid) -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let grid = engine.add_widget(grid.at(GRID_AT.x, GRID_AT.y).size(266, 260));

        engine.on_property_change(grid, |log: &mut Vec<String>, _ui, _id, change| {
            log.push(format!("{} {:?} {:?}", change.name, change.old, change.new));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Vec::new(),
            grid,
        };

        fixture.frame();
        fixture
    }

    /// Builds the window around a grid of the mockup's properties.
    fn mockup() -> Self {
        Self::new(PropertyGrid::new(mockup()).with_editor("percent", Percent))
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Returns the grid.
    fn grid(&mut self) -> &mut PropertyGrid {
        self.engine
            .widgets()
            .get_as_mut::<PropertyGrid>(self.grid)
            .unwrap()
    }

    /// Returns the window position of a point in a property's value cell.
    ///
    /// # Arguments
    ///
    /// * `name` - The property.
    /// * `dx` - How far into the cell.
    fn value_at(&mut self, name: &str, dx: i32) -> Point {
        let cell = self.grid().value_rect(name).unwrap();

        point(
            GRID_AT.x + cell.x + dx,
            GRID_AT.y + cell.y + cell.h as i32 / 2,
        )
    }

    /// Returns the window position of the middle of a row's left end.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    fn row_at(&mut self, row: GridRow) -> Point {
        let rect = self.grid().row_rect(row).unwrap();

        point(
            GRID_AT.x + rect.x + 30,
            GRID_AT.y + rect.y + rect.h as i32 / 2,
        )
    }

    /// Clicks the left button at a window position.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    fn click_at(&mut self, position: Point) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.log);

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
            self.engine.dispatch(event, &mut self.log);
            self.frame();
        }
    }

    /// Clicks a property's value.
    ///
    /// # Arguments
    ///
    /// * `name` - The property.
    fn click_value(&mut self, name: &str) {
        let at = self.value_at(name, 10);

        self.click_at(at);
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    fn key(&mut self, key: Key) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }

    /// Types text into the focused widget.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    fn type_text(&mut self, text: &str) {
        self.engine
            .dispatch(InputEvent::Text(text.to_string()), &mut self.log);
        self.frame();
    }

    /// Replaces what the open text editor holds.
    ///
    /// # Arguments
    ///
    /// * `text` - The new text.
    fn set_editor_text(&mut self, text: &str) {
        let editor = self.grid().editor().unwrap();

        self.engine
            .widgets()
            .get_as_mut::<TextField>(editor)
            .unwrap()
            .set_text(text);
    }

    /// Returns whether the text editor is shown.
    fn editor_shown(&mut self) -> bool {
        let editor = self.grid().editor().unwrap();

        !self.engine.widgets().get(editor).unwrap().is_hidden()
    }

    /// Clicks an item of the open menu.
    ///
    /// # Arguments
    ///
    /// * `index` - The item's position.
    fn choose(&mut self, index: usize) {
        let menu = self.grid().menu().unwrap();
        let item = self.engine.widgets().get_as::<Menu>(menu).unwrap().items()[index];
        let origin = self.engine.widgets().absolute_origin(item);
        let extent = self.engine.widgets().get(item).unwrap().get_size();

        self.click_at(point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        ));
    }

    /// Returns a property's value.
    ///
    /// # Arguments
    ///
    /// * `name` - The property.
    fn value(&mut self, name: &str) -> PropertyValue {
        self.grid().value(name).cloned().unwrap()
    }
}

#[test]
fn the_source_is_listed_under_its_categories_when_added() {
    let mut fixture = Fixture::mockup();

    assert_eq!(
        fixture.grid().categories(),
        ["Identity", "Appearance", "Behavior"]
    );
    assert_eq!(fixture.grid().properties().len(), 9);
    assert!(!fixture.editor_shown());
}

#[test]
fn clicking_a_text_value_edits_it_in_place_and_return_commits() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Text");
    assert_eq!(fixture.grid().editing(), Some("Text"));
    assert_eq!(fixture.grid().selected(), Some("Text"));
    assert!(fixture.editor_shown());

    // The editor holds the value, so typing adds to it, as in the mockup.
    fixture.key(Key::End);
    fixture.type_text(" all");
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().editing(), None);
    assert!(!fixture.editor_shown());
    assert_eq!(
        fixture.value("Text"),
        PropertyValue::Text("Save all".into())
    );
    assert_eq!(fixture.log, [r#"Text Text("Save") Text("Save all")"#]);
}

#[test]
fn escape_cancels_an_edit() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Name");
    fixture.set_editor_text("Other");
    fixture.key(Key::Escape);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(
        fixture.value("Name"),
        PropertyValue::Text("SaveButton".into())
    );
    assert!(fixture.log.is_empty());
}

#[test]
fn clicking_another_row_commits_the_edit() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Name");
    fixture.set_editor_text("CancelButton");

    let elsewhere = fixture.row_at(GridRow::Property(1));

    fixture.click_at(elsewhere);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().selected(), Some("Text"));
    assert_eq!(
        fixture.value("Name"),
        PropertyValue::Text("CancelButton".into())
    );
    assert_eq!(fixture.log.len(), 1);
}

#[test]
fn clicking_one_value_after_another_moves_the_editor() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Name");
    fixture.set_editor_text("Renamed");
    fixture.click_value("Text");

    assert_eq!(fixture.value("Name"), PropertyValue::Text("Renamed".into()));
    assert_eq!(fixture.grid().editing(), Some("Text"));
    assert!(fixture.editor_shown());

    fixture.set_editor_text("Go");
    fixture.key(Key::Return);

    assert_eq!(fixture.value("Text"), PropertyValue::Text("Go".into()));
    assert_eq!(fixture.log.len(), 2);
}

#[test]
fn numbers_are_kept_in_range_and_bad_text_is_dropped() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Tab order");
    fixture.set_editor_text("250");
    fixture.key(Key::Return);
    assert_eq!(fixture.value("Tab order"), PropertyValue::Int(99));

    fixture.click_value("Tab order");
    fixture.set_editor_text("many");
    fixture.key(Key::Return);
    assert_eq!(fixture.value("Tab order"), PropertyValue::Int(99));
    assert_eq!(fixture.log, ["Tab order Int(3) Int(99)"]);
}

#[test]
fn colors_are_edited_as_hex() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Background");
    fixture.set_editor_text("#FF8000");
    fixture.key(Key::Return);

    assert_eq!(
        fixture.value("Background"),
        PropertyValue::Color(Color::RGBA(255, 128, 0, 255))
    );
}

#[test]
fn a_custom_editor_formats_and_parses_its_kind() {
    let mut fixture = Fixture::mockup();
    let shown = {
        let grid = fixture.grid();
        let property = grid.property("Opacity").unwrap().clone();

        grid.display_text(&property)
    };

    assert_eq!(shown, "50%");

    fixture.click_value("Opacity");
    fixture.set_editor_text("25%");
    fixture.key(Key::Return);

    assert_eq!(fixture.value("Opacity"), PropertyValue::Float(0.25));
}

#[test]
fn clicking_a_check_box_toggles_it_at_once() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Disabled");

    assert_eq!(fixture.value("Disabled"), PropertyValue::Bool(true));
    assert_eq!(fixture.log, ["Disabled Bool(false) Bool(true)"]);
    assert_eq!(fixture.grid().editing(), None);
}

#[test]
fn an_enumeration_is_chosen_from_a_list() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Align");

    let menu = fixture.grid().menu().unwrap();

    assert!(fixture.engine.widgets().is_popup_open(menu));

    fixture.choose(2);

    assert!(!fixture.engine.widgets().is_popup_open(menu));
    assert_eq!(fixture.value("Align"), PropertyValue::Text("End".into()));
    assert_eq!(fixture.log, [r#"Align Text("Center") Text("End")"#]);
}

#[test]
fn read_only_values_are_not_edited() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Kind");

    assert_eq!(fixture.grid().selected(), Some("Kind"));
    assert_eq!(fixture.grid().editing(), None);
    assert!(fixture.log.is_empty());
}

#[test]
fn clicking_a_category_header_collapses_and_expands_it() {
    let mut fixture = Fixture::mockup();
    let header = fixture.row_at(GridRow::Category(1));

    fixture.click_at(header);
    assert!(fixture.grid().is_collapsed("Appearance"));
    assert_eq!(fixture.grid().value_rect("Text"), None);

    fixture.click_at(header);
    assert!(!fixture.grid().is_collapsed("Appearance"));
    assert!(fixture.grid().value_rect("Text").is_some());
}

#[test]
fn dragging_the_divider_resizes_the_columns() {
    let mut fixture = Fixture::mockup();
    let divider = fixture.grid().get_divider() as i32;
    let from = point(GRID_AT.x + divider, GRID_AT.y + 30);
    let to = point(GRID_AT.x + 150, GRID_AT.y + 30);

    for event in [
        InputEvent::MouseMove { position: from },
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseMove { position: to },
        InputEvent::MouseUp {
            position: to,
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        fixture.engine.dispatch(event, &mut fixture.log);
        fixture.frame();
    }

    assert_eq!(fixture.grid().get_divider(), 150);
    assert_eq!(fixture.grid().editing(), None);
}

#[test]
fn the_keyboard_selects_edits_toggles_and_resets() {
    let mut fixture = Fixture::mockup();

    assert!(fixture.engine.widgets().set_focus(fixture.grid));
    fixture.frame();

    fixture.key(Key::Down);
    assert_eq!(fixture.grid().selected(), Some("Name"));

    // Down to Default, then Space unchecks it: back to its default, so no longer bold.
    for _ in 0..5 {
        fixture.key(Key::Down);
    }
    assert_eq!(fixture.grid().selected(), Some("Default"));
    fixture.key(Key::Char(' '));
    assert_eq!(fixture.value("Default"), PropertyValue::Bool(false));
    assert!(!fixture.grid().property("Default").unwrap().is_changed());

    // Up to Text; Delete resets it to its default.
    for _ in 0..4 {
        fixture.key(Key::Up);
    }
    assert_eq!(fixture.grid().selected(), Some("Text"));
    fixture.key(Key::Delete);
    assert_eq!(fixture.value("Text"), PropertyValue::Text(String::new()));

    // F2 opens the editor; Left collapses the category.
    fixture.key(Key::F(2));
    assert_eq!(fixture.grid().editing(), Some("Text"));
    fixture.key(Key::Escape);
    fixture.key(Key::Left);
    assert!(fixture.grid().is_collapsed("Appearance"));
    assert_eq!(fixture.log.len(), 2);
}

#[test]
fn a_picker_value_asks_the_application_and_opens_no_editor() {
    let mut fixture = Fixture::mockup();
    let grid = fixture.grid;

    fixture
        .grid()
        .set_source(PropertyList::new([GridProperty::new(
            "Appearance",
            "Icon",
            PropertyValue::Text("icon:save".into()),
        )
        .editor(PropertyEditor::Picker)]));
    fixture
        .engine
        .on_property_pick(grid, |log: &mut Vec<String>, _ui, _id, request| {
            log.push(format!("pick {}", request.name));
        });
    fixture.frame();
    fixture.click_value("Icon");
    fixture.frame();
    fixture.key(Key::Return);
    fixture.frame();

    assert_eq!(fixture.log, ["pick Icon", "pick Icon"]);
    assert!(!fixture.editor_shown());
    assert_eq!(
        fixture.value("Icon"),
        PropertyValue::Text("icon:save".into())
    );
    assert!(!PropertyEditor::Picker.is_typed());
}

#[test]
fn set_value_applies_and_reports_for_undo() {
    let mut fixture = Fixture::mockup();

    fixture
        .grid()
        .set_value("Name", PropertyValue::Text("Undone".into()));
    fixture.frame();

    assert_eq!(fixture.value("Name"), PropertyValue::Text("Undone".into()));
    assert_eq!(fixture.log, [r#"Name Text("SaveButton") Text("Undone")"#]);
    assert!(!fixture.grid().reset("Name"));
}

#[test]
fn a_widget_is_inspected_through_property_introspection() {
    let mut engine_fixture = Fixture::mockup();
    let button = engine_fixture
        .engine
        .add_widget(Button::new("OK").at(300, 10).size(60, 24));
    let source = WidgetProperties::new(button).defaults_from(&Button::new("OK"));

    engine_fixture.grid().set_source(source);
    engine_fixture.frame();

    let grid = engine_fixture.grid();

    assert_eq!(grid.categories()[0], "Identity");
    assert!(grid.categories().iter().any(|c| c == "Layout"));
    assert!(grid.categories().iter().any(|c| c == "Behavior"));
    assert!(grid.property("x").unwrap().is_changed());
    assert!(!grid.property("enabled").unwrap().is_changed());

    // Make room, then edit the button's width through the grid.
    grid.set_collapsed("Appearance", true);
    grid.set_collapsed("Behavior", true);
    engine_fixture.frame();
    engine_fixture.click_value("width");
    engine_fixture.set_editor_text("90");
    engine_fixture.key(Key::Return);

    assert_eq!(
        engine_fixture
            .engine
            .widgets()
            .get(button)
            .unwrap()
            .get_size()
            .w,
        90
    );
    assert_eq!(engine_fixture.log, ["width Int(60) Int(90)"]);

    // The widget's name is listed and editable too.
    engine_fixture
        .grid()
        .set_value("name", PropertyValue::Text("okButton".into()));
    engine_fixture.frame();
    assert_eq!(
        engine_fixture.engine.widgets().get(button).unwrap().name(),
        Some("okButton")
    );
}

#[test]
fn moving_the_focus_out_of_the_grid_commits_the_edit() {
    let mut fixture = Fixture::mockup();
    let field = fixture
        .engine
        .add_widget(TextField::new().at(300, 200).size(80, 24));

    fixture.frame();
    fixture.click_value("Name");
    fixture.set_editor_text("Moved");
    fixture.click_at(point(320, 210));

    assert_eq!(fixture.engine.widgets().focused(), Some(field));
    assert_eq!(fixture.grid().editing(), None);
    assert!(!fixture.editor_shown());
    assert_eq!(fixture.value("Name"), PropertyValue::Text("Moved".into()));
}

/// A grid with a position shown as a drag value.
fn drag_fixture() -> Fixture {
    Fixture::new(PropertyGrid::new(PropertyList::new([
        GridProperty::new("Layout", "X", PropertyValue::Int(100))
            .editor(PropertyEditor::Drag { min: 0, max: 200 }),
        GridProperty::new("Layout", "Locked", PropertyValue::Int(5))
            .editor(PropertyEditor::Drag { min: 0, max: 200 })
            .read_only(true),
    ])))
}

/// Presses at a window position, moves sideways through `steps`, and releases at the last.
fn drag_through(fixture: &mut Fixture, from: Point, steps: &[i32]) {
    fixture
        .engine
        .dispatch(InputEvent::MouseMove { position: from }, &mut fixture.log);
    fixture.engine.dispatch(
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut fixture.log,
    );

    let mut at = from;

    for dx in steps {
        at = point(from.x + dx, from.y);
        fixture
            .engine
            .dispatch(InputEvent::MouseMove { position: at }, &mut fixture.log);
    }

    fixture.engine.dispatch(
        InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut fixture.log,
    );
    fixture.frame();
}

#[test]
fn dragging_a_drag_value_changes_it_once_on_release() {
    let mut fixture = drag_fixture();
    let from = fixture.value_at("X", 10);

    drag_through(&mut fixture, from, &[2, 10, 25]);

    assert_eq!(fixture.value("X"), PropertyValue::Int(125));
    assert_eq!(fixture.log, ["X Int(100) Int(125)"]);
    assert_eq!(fixture.grid().scrubbing(), None);
    assert!(!fixture.editor_shown());

    // Kept in range.
    let from = fixture.value_at("X", 10);

    drag_through(&mut fixture, from, &[50, 150]);
    assert_eq!(fixture.value("X"), PropertyValue::Int(200));
}

#[test]
fn clicking_a_drag_value_types_it_with_arithmetic() {
    let mut fixture = drag_fixture();

    fixture.click_value("X");
    assert!(fixture.editor_shown());

    fixture.set_editor_text("12*4+2");
    fixture.key(Key::Return);

    assert_eq!(fixture.value("X"), PropertyValue::Int(50));
    assert!(!fixture.editor_shown());
}

#[test]
fn a_read_only_drag_value_is_not_dragged() {
    let mut fixture = drag_fixture();
    let from = fixture.value_at("Locked", 10);

    drag_through(&mut fixture, from, &[10, 40]);

    assert_eq!(fixture.value("Locked"), PropertyValue::Int(5));
    assert!(fixture.log.is_empty());
}

#[test]
fn invalid_text_is_marked_and_the_editor_stays_open() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Tab order");
    fixture.set_editor_text("many");
    fixture.key(Key::Return);

    // Not applied, marked, and still open to be corrected.
    assert_eq!(fixture.value("Tab order"), PropertyValue::Int(3));
    assert_eq!(fixture.grid().invalid(), Some("Tab order"));
    assert!(fixture.editor_shown());

    fixture.set_editor_text("7");
    fixture.key(Key::Return);

    assert_eq!(fixture.value("Tab order"), PropertyValue::Int(7));
    assert_eq!(fixture.grid().invalid(), None);
    assert!(!fixture.editor_shown());
}

/// The refused values, in a [`Fixture`]'s log.
fn log_refused(fixture: &mut Fixture) {
    let grid = fixture.grid;

    fixture
        .engine
        .on_property_refused(grid, |log: &mut Vec<String>, _ui, _id, refused| {
            log.push(format!("refused {} {:?}", refused.name, refused.text));
        });
}

#[test]
fn a_refused_value_is_reported_with_its_text() {
    let mut fixture = Fixture::mockup();

    log_refused(&mut fixture);
    fixture.click_value("Tab order");
    fixture.set_editor_text("many");
    fixture.key(Key::Return);

    assert_eq!(fixture.log, ["refused Tab order \"many\""]);
}

#[test]
fn escape_clears_the_invalid_mark() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Background");
    fixture.set_editor_text("blue");
    fixture.key(Key::Return);
    assert_eq!(fixture.grid().invalid(), Some("Background"));

    fixture.key(Key::Escape);

    assert_eq!(fixture.grid().invalid(), None);
    assert!(!fixture.editor_shown());
    assert!(fixture.log.is_empty());
}

#[test]
fn invalid_text_left_by_a_click_elsewhere_is_marked_and_closed() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Tab order");
    fixture.set_editor_text("many");
    fixture.click_value("Text");

    assert_eq!(fixture.value("Tab order"), PropertyValue::Int(3));
    assert_eq!(fixture.grid().invalid(), Some("Tab order"));
    assert_eq!(fixture.grid().editing(), Some("Text"));
}

#[test]
fn a_new_source_clears_the_invalid_mark() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Tab order");
    fixture.set_editor_text("many");
    fixture.click_value("Text");
    assert_eq!(fixture.grid().invalid(), Some("Tab order"));

    // Another object with a row of the same name was not typed into.
    fixture.grid().set_source(mockup());
    fixture.frame();

    assert_eq!(fixture.grid().invalid(), None);
}

#[test]
fn a_refresh_keeps_the_invalid_mark_on_a_row_still_listed() {
    let mut fixture = Fixture::mockup();

    fixture.click_value("Tab order");
    fixture.set_editor_text("many");
    fixture.key(Key::Return);
    assert_eq!(fixture.grid().invalid(), Some("Tab order"));

    // Listing the same source again keeps the mark on a row still there.
    fixture.grid().refresh();
    fixture.frame();
    assert_eq!(fixture.grid().invalid(), Some("Tab order"));
}

/// Returns the grid's scroll bar part.
fn scroll_bar(fixture: &mut Fixture) -> WidgetId {
    use pushrod::composite::Composite;
    use pushrod_extra_widgets::property_grid::SCROLL_PART;

    fixture.grid().part_list().get(SCROLL_PART).unwrap()
}

/// Returns whether the grid's scroll bar is shown, and its value.
fn bar_state(fixture: &mut Fixture) -> (bool, f64) {
    use pushrod_widgets::scroll_bar::ScrollBar;

    let bar = scroll_bar(fixture);
    let widgets = fixture.engine.widgets();
    let hidden = widgets.get(bar).unwrap().is_hidden();
    let value = widgets.get_as::<ScrollBar>(bar).unwrap().get_value();

    (!hidden, value)
}

#[test]
fn the_scroll_bar_shows_only_while_the_rows_do_not_fit() {
    // The mockup's twelve rows fit in the full-height grid: no scroll bar.
    let mut fixture = Fixture::mockup();

    assert!(!fixture.grid().scroll_bar_shown());
    assert!(!bar_state(&mut fixture).0);

    // Seven rows tall, the same rows do not fit: the scroll bar shows by itself, and the rows
    // end at its left edge.
    let mut fixture = Fixture::mockup();
    let grid = fixture.grid;

    fixture
        .engine
        .widgets()
        .get_mut(grid)
        .unwrap()
        .set_size(size(266, 142));
    fixture.engine.widgets().arrange_parts(grid).unwrap();
    fixture.frame();

    assert!(fixture.grid().scroll_bar_shown());
    assert_eq!(bar_state(&mut fixture), (true, 0.0));

    let row = fixture.grid().row_rect(GridRow::Category(0)).unwrap();
    let bar = scroll_bar(&mut fixture);
    let bar_x = fixture.engine.widgets().get(bar).unwrap().get_origin().x;

    assert_eq!(row.x + row.w as i32, bar_x);

    // The wheel scrolls the rows, and the thumb follows.
    let middle = point(GRID_AT.x + 40, GRID_AT.y + 40);

    fixture
        .engine
        .dispatch(InputEvent::MouseMove { position: middle }, &mut fixture.log);
    fixture
        .engine
        .dispatch(InputEvent::wheel(point(0, -1)), &mut fixture.log);
    fixture.frame();

    assert!(fixture.grid().get_scroll() > 0);
    assert!(bar_state(&mut fixture).1 > 0.0);

    // Clicking the scroll bar's track below the thumb pages down, to the last rows.
    let track = point(
        GRID_AT.x + bar_x + 8,
        GRID_AT.y + 142 - pushrod_widgets::scroll_bar::DEFAULT_THICKNESS as i32 - 4,
    );

    for _ in 0..4 {
        fixture.click_at(track);
    }

    let last = fixture.grid().rows().len() - 7;

    assert_eq!(fixture.grid().get_scroll(), last);
    assert_eq!(bar_state(&mut fixture), (true, 1.0));

    // Collapsing enough rows to fit hides the scroll bar again.
    for category in ["Appearance", "Behavior"] {
        fixture.grid().set_collapsed(category, true);
    }

    fixture.frame();

    assert_eq!(fixture.grid().get_scroll(), 0);
    assert!(!bar_state(&mut fixture).0);
}

/// A grid of two rows standing for several values that differ: a count and a check box.
fn mixed_fixture() -> Fixture {
    Fixture::new(PropertyGrid::new(PropertyList::new([
        GridProperty::new("Behavior", "Count", PropertyValue::Int(3))
            .editor(PropertyEditor::Integer { min: 0, max: 99 })
            .default_value(PropertyValue::Int(0))
            .mixed(true),
        GridProperty::new("Behavior", "Visible", PropertyValue::Bool(true)).mixed(true),
    ])))
}

#[test]
fn a_mixed_value_is_shown_blank_and_never_bold() {
    let mut fixture = mixed_fixture();
    let grid = fixture.grid();
    let count = grid.property("Count").unwrap().clone();

    assert!(count.mixed);
    assert!(!count.is_changed());
    assert_eq!(grid.display_text(&count), "");
    assert!(!GridProperty::new("A", "B", PropertyValue::Int(1)).mixed);
}

#[test]
fn any_value_committed_to_a_mixed_row_is_applied_and_reported() {
    let mut fixture = mixed_fixture();

    // The value the row holds is applied too, as the others differ from it.
    fixture.grid().set_value("Count", PropertyValue::Int(3));
    fixture.frame();

    assert_eq!(fixture.log, ["Count Int(3) Int(3)"]);
    let grid = fixture.grid();
    let count = grid.property("Count").unwrap().clone();

    assert!(!count.mixed);
    assert_eq!(grid.display_text(&count), "3");
}

#[test]
fn clicking_a_mixed_check_box_checks_it() {
    let mut fixture = mixed_fixture();

    fixture.click_value("Visible");

    assert_eq!(fixture.value("Visible"), PropertyValue::Bool(true));
    assert_eq!(fixture.log, ["Visible Bool(true) Bool(true)"]);
}

#[test]
fn a_mixed_row_with_a_default_can_be_reset() {
    let mut fixture = mixed_fixture();

    assert!(fixture.grid().reset("Count"));
    fixture.frame();

    assert_eq!(fixture.value("Count"), PropertyValue::Int(0));
    assert!(!fixture.grid().reset("Visible"));
}

/// Logs each bind request as `bind <name>`.
///
/// # Arguments
///
/// * `fixture` - The window.
fn log_binds(fixture: &mut Fixture) {
    fixture.engine.on_custom::<PropertyBindRequested, _>(
        |log: &mut Vec<String>, _ui, _source, request| {
            log.push(format!("bind {}", request.name));
        },
    );
}

#[test]
fn a_bind_button_asks_the_application_and_edits_nothing() {
    let mut fixture = Fixture::mockup();

    log_binds(&mut fixture);
    fixture.grid().set_bindable(["Text"]);
    fixture.frame();

    let button = fixture.grid().bind_rect("Text").unwrap();

    assert_eq!(button.w, BIND_BUTTON);
    assert!(button.x + button.w as i32 <= fixture.grid().get_divider() as i32);

    fixture.click_at(point(
        GRID_AT.x + button.x + button.w as i32 / 2,
        GRID_AT.y + button.y + button.h as i32 / 2,
    ));

    assert_eq!(fixture.log, ["bind Text"]);
    assert!(!fixture.editor_shown());
    assert_eq!(fixture.grid().selected(), Some("Text"));
}

#[test]
fn only_the_named_rows_have_a_bind_button() {
    let mut fixture = Fixture::mockup();

    log_binds(&mut fixture);
    fixture.grid().set_bindable(["Text"]);
    fixture.frame();

    assert!(fixture.grid().is_bindable("Text"));
    assert!(!fixture.grid().is_bindable("Name"));
    assert!(fixture.grid().bind_rect("Name").is_none());

    // Where Text's button is, the Name row is only a name.
    let text = fixture.grid().bind_rect("Text").unwrap();
    let name = fixture.grid().row_rect(GridRow::Property(0)).unwrap();

    fixture.click_at(point(
        GRID_AT.x + text.x + 4,
        GRID_AT.y + name.y + name.h as i32 / 2,
    ));

    assert!(fixture.log.is_empty());
    assert_eq!(fixture.grid().selected(), Some("Name"));
}

#[test]
fn a_linked_row_is_marked_without_a_button() {
    let mut fixture = Fixture::mockup();

    log_binds(&mut fixture);
    fixture.grid().set_linked(["Opacity"]);
    fixture.frame();

    assert!(fixture.grid().is_linked("Opacity"));
    assert!(!fixture.grid().is_linked("Text"));

    let mark = fixture.grid().bind_rect("Opacity").unwrap();

    fixture.click_at(point(
        GRID_AT.x + mark.x + 4,
        GRID_AT.y + mark.y + mark.h as i32 / 2,
    ));

    assert!(fixture.log.is_empty());

    fixture.grid().set_linked(Vec::<String>::new());
    assert!(fixture.grid().bind_rect("Opacity").is_none());
}
