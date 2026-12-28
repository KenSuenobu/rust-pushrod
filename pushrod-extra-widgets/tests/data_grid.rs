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

//! Tests that drive a data grid through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::data_grid::{
    CellEditor, DataGrid, DataGridCallbacks, GridColumn, GridSource,
};
use pushrod_extra_widgets::date_picker::DatePicker;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::list_view::ModelChange;
use pushrod_widgets::table_view::{TableModel, TableView, VecTable};
use pushrod_widgets::text_field::TextField;

/// The widths of the mockup's columns: Item, Qty, Price, and Paid.
const WIDTHS: [i32; 4] = [140, 60, 80, 48];

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    events: Vec<String>,
}

/// The mockup's order.
fn order() -> VecTable {
    VecTable::new([
        ["Paper", "4", "12.00", "true"],
        ["Pens", "10", "8.50", "false"],
        ["Stapler", "1", "15.25", "true"],
    ])
}

/// The mockup's grid over a source: a quantity must be positive.
fn grid_over(source: impl GridSource) -> DataGrid {
    DataGrid::new(source)
        .column(GridColumn::new("Item", 140))
        .column(GridColumn::new("Qty", 60).editor(CellEditor::Number))
        .column(GridColumn::new("Price", 80).editor(CellEditor::Number))
        .column(GridColumn::new("Paid", 48).editor(CellEditor::CheckBox))
        .validate(|_row, column, text| {
            if column == 1 && text.parse::<f64>().is_ok_and(|qty| qty <= 0.0) {
                return Err("Qty must be positive".to_string());
            }

            Ok(())
        })
        .new_row(true)
        .deletable(true)
        .size(330, 126)
}

/// A window with a data grid at (10, 10), 330 by 126: a 24-pixel header and five rows of 20.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    grid: WidgetId,
}

impl Fixture {
    /// Builds the window around the mockup's grid.
    fn new() -> Self {
        Self::with(grid_over(order()))
    }

    /// Builds the window around a grid, placed at (10, 10).
    fn with(grid: DataGrid) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 30);
        let grid = engine.add_widget(grid.at(10, 10));

        engine.on_cell_edit(grid, |log: &mut Log, _ui, edited| {
            log.events
                .push(format!("edited {} {}", edited.row, edited.column));
        });
        engine.on_rows_change(grid, |log: &mut Log, _ui, _id| {
            log.events.push("rows".into());
        });
        engine.on_cell_refuse(grid, |log: &mut Log, _ui, refused| {
            log.events.push(format!(
                "refused {} {}: {}",
                refused.row, refused.column, refused.message
            ));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::default(),
            grid,
        };

        fixture.frame();
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs two frames: what a request does may ask for more.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
        self.frame();
    }

    /// Clicks at a window position.
    fn click_at(&mut self, at: Point, clicks: u8) {
        self.send(InputEvent::MouseMove { position: at });
        self.send(InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks,
        });
        self.send(InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Clicks at a window position with keys held.
    fn click_with(&mut self, at: Point, modifiers: Modifiers) {
        self.send(InputEvent::ModifiersChanged(modifiers));
        self.click_at(at, 1);
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Returns the window position of the middle of a cell.
    fn cell_at(row: usize, column: usize) -> Point {
        let left: i32 = WIDTHS[..column].iter().sum();

        point(
            11 + left + WIDTHS[column] / 2,
            10 + 25 + row as i32 * 20 + 10,
        )
    }

    /// Clicks the middle of a cell.
    fn click_cell(&mut self, row: usize, column: usize) {
        self.click_at(Self::cell_at(row, column), 1);
    }

    /// Double-clicks the middle of a cell.
    fn double_click_cell(&mut self, row: usize, column: usize) {
        self.click_at(Self::cell_at(row, column), 1);
        self.click_at(Self::cell_at(row, column), 2);
    }

    /// Presses a key, with keys held.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Types text into the widget with the keyboard.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.to_string()));
    }

    /// Returns the grid.
    fn grid(&mut self) -> &mut DataGrid {
        let id = self.grid;

        self.engine.widgets().get_as_mut::<DataGrid>(id).unwrap()
    }

    /// Returns one of the grid's parts.
    fn part(&mut self, name: &str) -> WidgetId {
        self.grid().part(name).unwrap()
    }

    /// Returns the table the grid shows its rows in.
    fn table(&mut self) -> &mut TableView {
        let id = self.part("table");

        self.engine.widgets().get_as_mut::<TableView>(id).unwrap()
    }

    /// Returns the text editor.
    fn editor(&mut self) -> &mut TextField {
        let id = self.part("editor");

        self.engine.widgets().get_as_mut::<TextField>(id).unwrap()
    }

    /// Returns whether a part is shown.
    fn shown(&mut self, name: &str) -> bool {
        let id = self.part(name);

        !self.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// Replaces what the text editor holds, as selecting it all and typing does.
    fn retype(&mut self, text: &str) {
        self.key_with(Key::Char('a'), command());
        self.type_text(text);
    }

    /// Returns whether the grid has the keyboard.
    fn grid_focused(&mut self) -> bool {
        self.engine.widgets().focused() == Some(self.grid)
    }
}

/// A source that refuses every change.
struct Locked(VecTable);

impl TableModel for Locked {
    fn row_count(&self) -> usize {
        self.0.row_count()
    }

    fn cell(&self, row: usize, column: usize) -> String {
        self.0.cell(row, column)
    }

    fn take_changes(&mut self) -> Vec<ModelChange> {
        self.0.take_changes()
    }
}

impl GridSource for Locked {
    fn set_cell(&mut self, _row: usize, _column: usize, _text: &str) -> bool {
        false
    }
}

/// Returns the modifier the platform's shortcuts use: Cmd on macOS, Ctrl elsewhere.
///
/// # Returns
///
/// The modifier to hold with a key.
fn command() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::GUI
    } else {
        Modifiers::CTRL
    }
}

#[test]
fn a_grid_shows_the_sources_rows_and_the_new_row_line() {
    let mut fixture = Fixture::new();

    assert_eq!(fixture.grid().row_count(), 3);
    assert_eq!(fixture.grid().cell(1, 0), "Pens");
    assert_eq!(fixture.grid().columns().len(), 4);
    assert_eq!(fixture.table().row_count(), 4);
    assert_eq!(
        fixture.table().model::<VecTable>().map(|_| ()),
        None,
        "the table reads the source through the grid"
    );
    assert_eq!(fixture.grid().cursor(), None);
    assert!(!fixture.shown("cursor:0"));
}

#[test]
fn a_click_moves_the_cell_cursor_without_selecting_the_row() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 2);

    assert_eq!(fixture.grid().cursor(), Some((1, 2)));
    assert!(fixture.grid_focused());
    assert!(fixture.table().selected_rows().is_empty());
    assert!(fixture.shown("cursor:0"));
    assert_eq!(fixture.grid().editing(), None);

    // The cursor's four sides are around the Price cell of the second row.
    let top = fixture.part("cursor:0");
    let top = fixture.engine.widgets().get(top).unwrap();

    assert_eq!(top.get_origin(), point(201, 45));
    assert_eq!(top.get_size(), size(80, 2));
}

#[test]
fn the_arrow_keys_move_the_cell_cursor_and_shift_selects_rows() {
    let mut fixture = Fixture::new();

    fixture.click_cell(0, 0);
    fixture.key(Key::Right);
    fixture.key(Key::Down);

    assert_eq!(fixture.grid().cursor(), Some((1, 1)));

    fixture.key(Key::End);
    assert_eq!(fixture.grid().cursor(), Some((1, 3)));

    fixture.key(Key::Home);
    fixture.key(Key::Left);
    assert_eq!(fixture.grid().cursor(), Some((1, 0)));

    fixture.key_with(Key::Down, Modifiers::SHIFT);
    assert_eq!(fixture.grid().cursor(), Some((2, 0)));
    assert_eq!(fixture.table().selected_rows(), [1, 2]);

    // The new-row line is the last place the cursor goes.
    fixture.key(Key::Down);
    fixture.key(Key::Down);
    assert_eq!(fixture.grid().cursor(), Some((3, 0)));
    assert!(fixture.table().selected_rows().is_empty());

    fixture.key(Key::PageUp);
    assert_eq!(fixture.grid().cursor(), Some((0, 0)));
}

#[test]
fn f2_edits_a_cell_and_return_keeps_the_value_and_moves_down() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 1);
    fixture.key(Key::F(2));

    assert_eq!(fixture.grid().editing(), Some((1, 1)));
    assert!(fixture.shown("editor"));
    assert!(!fixture.shown("cursor:0"));
    assert_eq!(fixture.editor().text(), "10");
    assert_eq!(fixture.editor().selected_text(), "10");

    // The edit box covers the cell: the field keeps two pixels around it for its ring.
    let editor = fixture.part("editor");
    let field = fixture.engine.widgets().get(editor).unwrap();

    assert_eq!(field.get_origin(), point(139, 43));
    assert_eq!(field.get_size(), size(64, 24));

    fixture.type_text("12");
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(1, 1), "12");
    assert_eq!(fixture.grid().cursor(), Some((2, 1)));
    assert!(!fixture.shown("editor"));
    assert!(fixture.grid_focused());
    assert!(fixture.shown("cursor:0"));
    assert_eq!(fixture.log.events, ["edited 1 1"]);
}

#[test]
fn tab_keeps_the_value_and_moves_right_and_shift_tab_left() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 1);
    fixture.key(Key::F(2));
    fixture.type_text("12");
    fixture.key(Key::Tab);

    assert_eq!(fixture.grid().cell(1, 1), "12");
    assert_eq!(fixture.grid().cursor(), Some((1, 2)));
    assert_eq!(fixture.grid().editing(), None);
    assert!(fixture.grid_focused());

    fixture.key(Key::F(2));
    fixture.key_with(Key::Tab, Modifiers::SHIFT);

    assert_eq!(fixture.grid().cursor(), Some((1, 1)));
    // Nothing was typed, so nothing was edited.
    assert_eq!(fixture.log.events, ["edited 1 1"]);

    // Before the first column, Shift+Tab goes on at the end of the row above.
    fixture.click_cell(1, 0);
    fixture.key(Key::F(2));
    fixture.key_with(Key::Tab, Modifiers::SHIFT);

    assert_eq!(fixture.grid().cursor(), Some((0, 3)));
}

#[test]
fn tab_in_the_last_column_goes_on_at_the_start_of_the_next_row() {
    let grid = DataGrid::new(VecTable::new([["Paper", "4"], ["Pens", "10"]]))
        .column(GridColumn::new("Item", 140))
        .column(GridColumn::new("Qty", 60))
        .size(330, 126);
    let mut fixture = Fixture::with(grid);

    fixture.click_cell(0, 1);
    fixture.key(Key::F(2));
    fixture.key(Key::Tab);

    assert_eq!(fixture.grid().cursor(), Some((1, 0)));

    // In the last cell, Tab and Return keep the value and stay.
    fixture.click_cell(1, 1);
    fixture.key(Key::F(2));
    fixture.type_text("12");
    fixture.key(Key::Tab);

    assert_eq!(fixture.grid().cell(1, 1), "12");
    assert_eq!(fixture.grid().cursor(), Some((1, 1)));
    assert_eq!(fixture.grid().editing(), None);
}

#[test]
fn shift_and_ctrl_clicks_select_rows_and_nothing_else_reports_a_selection() {
    let mut fixture = Fixture::new();
    let grid = fixture.grid;
    let table = fixture.part("table");

    fixture
        .engine
        .on_selection_change(table, |log: &mut Log, _ui| {
            log.events.push("selection".into());
        });
    fixture
        .engine
        .on_selection_change(grid, |log: &mut Log, _ui| {
            log.events.push("grid selection".into());
        });

    fixture.click_cell(0, 0);
    fixture.click_cell(2, 1);

    assert!(fixture.table().selected_rows().is_empty());
    assert!(fixture.log.events.is_empty());

    fixture.click_with(Fixture::cell_at(0, 1), Modifiers::SHIFT);

    assert_eq!(fixture.table().selected_rows(), [0, 1, 2]);
    assert_eq!(fixture.grid().cursor(), Some((0, 1)));
    assert_eq!(fixture.grid().editing(), None);

    // On a selected row, which is drawn inverted, the cell cursor is white.
    let side = fixture.part("cursor:0");

    assert_eq!(
        fixture.engine.widgets().get(side).unwrap().get_color(),
        Color::WHITE
    );

    fixture.click_with(Fixture::cell_at(1, 0), Modifiers::CTRL);

    assert_eq!(fixture.table().selected_rows(), [0, 2]);

    // A plain click moves the cursor and selects nothing.
    fixture.click_cell(1, 2);
    fixture.click_cell(1, 0);

    assert!(fixture.table().selected_rows().is_empty());
    assert_eq!(
        fixture.engine.widgets().get(side).unwrap().get_color(),
        Color::BLACK
    );
    assert_eq!(fixture.log.events, ["selection"], "the Ctrl-click's");
}

#[test]
fn escape_leaves_the_cell_as_it_was() {
    let mut fixture = Fixture::new();

    fixture.click_cell(0, 0);
    fixture.key(Key::F(2));
    fixture.type_text("Envelopes");
    fixture.key(Key::Escape);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(0, 0), "Paper");
    assert_eq!(fixture.grid().cursor(), Some((0, 0)));
    assert!(fixture.grid_focused());
    assert!(fixture.log.events.is_empty());
}

#[test]
fn a_double_click_edits_and_a_click_elsewhere_keeps_the_value() {
    let mut fixture = Fixture::new();

    fixture.double_click_cell(2, 0);

    assert_eq!(fixture.grid().editing(), Some((2, 0)));
    assert_eq!(fixture.editor().text(), "Stapler");

    fixture.retype("Staples");
    fixture.click_cell(0, 1);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(2, 0), "Staples");
    assert_eq!(fixture.grid().cursor(), Some((0, 1)));
    assert_eq!(fixture.log.events, ["edited 2 0"]);
}

#[test]
fn typing_starts_editing_and_replaces_what_the_cell_holds() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 0);
    fixture.type_text("P");

    assert_eq!(fixture.grid().editing(), Some((1, 0)));
    assert_eq!(fixture.editor().text(), "P");

    fixture.type_text("encils");
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().cell(1, 0), "Pencils");
}

#[test]
fn a_value_the_rule_rejects_keeps_the_editor_open_and_marks_the_cell() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 1);
    fixture.key(Key::F(2));
    fixture.type_text("-3");
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().editing(), Some((1, 1)));
    assert_eq!(fixture.grid().refused(), Some("Qty must be positive"));
    assert_eq!(fixture.grid().cell(1, 1), "10");
    assert!(fixture.shown("editor"));
    assert!(fixture.shown("cursor:0"), "the cell is marked");
    assert_eq!(fixture.log.events, ["refused 1 1: Qty must be positive"]);

    // A value the rule accepts clears the mark.
    fixture.retype("3");
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().refused(), None);
    assert_eq!(fixture.grid().cell(1, 1), "3");
    assert_eq!(fixture.grid().editing(), None);
}

#[test]
fn a_refused_value_is_dropped_by_escape_and_by_a_click_elsewhere() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 1);
    fixture.key(Key::F(2));
    fixture.type_text("-3");
    fixture.key(Key::Return);
    fixture.key(Key::Escape);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().refused(), None);
    assert_eq!(fixture.grid().cell(1, 1), "10");

    fixture.key(Key::F(2));
    fixture.type_text("-3");
    fixture.click_cell(0, 0);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(1, 1), "10");
    assert_eq!(fixture.grid().cursor(), Some((0, 0)));
}

#[test]
fn a_number_column_refuses_text_that_is_not_a_number() {
    let mut fixture = Fixture::new();

    fixture.click_cell(0, 2);
    fixture.key(Key::F(2));
    fixture.type_text("cheap");
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().editing(), Some((0, 2)));
    assert_eq!(fixture.grid().refused(), Some("Not a number"));
    assert_eq!(fixture.grid().cell(0, 2), "12.00");
    assert_eq!(fixture.log.events, ["refused 0 2: Not a number"]);
}

#[test]
fn a_check_box_changes_with_a_click_on_the_box_and_with_space() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 3);

    assert_eq!(fixture.grid().cell(1, 3), "true");
    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.log.events, ["edited 1 3"]);

    fixture.key(Key::Char(' '));
    fixture.type_text(" ");

    assert_eq!(fixture.grid().cell(1, 3), "false");

    // A click beside the box only moves the cursor.
    let beside = Fixture::cell_at(0, 3);

    fixture.click_at(point(beside.x - 16, beside.y), 1);

    assert_eq!(fixture.grid().cursor(), Some((0, 3)));
    assert_eq!(fixture.grid().cell(0, 3), "true");

    // Typing does not change a check box.
    fixture.type_text("x");

    assert_eq!(fixture.grid().cell(0, 3), "true");
    assert_eq!(fixture.grid().editing(), None);
}

#[test]
fn editing_the_new_row_line_adds_a_row_and_edits_it() {
    let mut fixture = Fixture::new();

    fixture.click_cell(3, 0);

    assert_eq!(fixture.grid().cursor(), Some((3, 0)));
    assert_eq!(fixture.grid().row_count(), 3, "a click adds nothing");

    fixture.key(Key::F(2));

    assert_eq!(fixture.grid().row_count(), 4);
    assert_eq!(fixture.grid().editing(), Some((3, 0)));
    assert_eq!(fixture.table().row_count(), 5);
    assert_eq!(fixture.log.events, ["rows"]);

    fixture.type_text("Tape");
    fixture.key(Key::Tab);
    fixture.type_text("2");
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().cell(3, 0), "Tape");
    assert_eq!(fixture.grid().cell(3, 1), "2");
    assert_eq!(fixture.grid().cursor(), Some((4, 1)), "on the new-row line");
    assert_eq!(fixture.log.events, ["rows", "edited 3 0", "edited 3 1"]);
}

#[test]
fn delete_removes_the_cursors_row_or_the_selected_rows() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 0);
    fixture.key(Key::Delete);

    assert_eq!(fixture.grid().row_count(), 2);
    assert_eq!(fixture.grid().cell(1, 0), "Stapler");
    assert_eq!(fixture.grid().cursor(), Some((1, 0)));
    assert_eq!(fixture.log.events, ["rows"]);

    fixture.click_cell(0, 0);
    fixture.click_with(Fixture::cell_at(1, 0), Modifiers::SHIFT);

    assert_eq!(fixture.table().selected_rows(), [0, 1]);

    fixture.key(Key::Delete);

    assert_eq!(fixture.grid().row_count(), 0);
    assert_eq!(fixture.grid().cursor(), Some((0, 0)), "on the new-row line");
    assert!(fixture.table().selected_rows().is_empty());
    assert_eq!(fixture.log.events, ["rows", "rows"]);

    // The new-row line itself is never deleted.
    fixture.key(Key::Delete);

    assert_eq!(fixture.table().row_count(), 1);
    assert_eq!(fixture.log.events.len(), 2);
}

#[test]
fn delete_and_the_new_row_line_are_off_until_asked_for() {
    let grid = DataGrid::new(order())
        .column(GridColumn::new("Item", 140))
        .size(330, 126);
    let mut fixture = Fixture::with(grid);

    assert_eq!(fixture.table().row_count(), 3);

    fixture.click_cell(0, 0);
    fixture.key(Key::Delete);

    assert_eq!(fixture.grid().row_count(), 3);
    assert!(fixture.log.events.is_empty());

    assert!(
        fixture
            .grid()
            .set_property("new_row", &PropertyValue::Bool(true))
            .unwrap()
    );
    fixture.frame();

    assert_eq!(fixture.table().row_count(), 4);
}

#[test]
fn a_source_can_refuse_every_change() {
    let mut fixture = Fixture::with(grid_over(Locked(order())));

    fixture.click_cell(0, 0);
    fixture.key(Key::F(2));
    fixture.type_text("Envelopes");
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().editing(), Some((0, 0)));
    assert_eq!(fixture.grid().refused(), Some("The value was refused"));
    assert_eq!(fixture.grid().cell(0, 0), "Paper");

    fixture.key(Key::Escape);
    fixture.click_cell(1, 3);

    assert_eq!(fixture.grid().cell(1, 3), "false");

    // It adds no row and deletes none.
    fixture.click_cell(3, 0);
    fixture.key(Key::F(2));

    assert_eq!(fixture.grid().row_count(), 3);
    assert_eq!(fixture.grid().editing(), None);

    fixture.click_cell(0, 0);
    fixture.key(Key::Delete);

    assert_eq!(fixture.grid().row_count(), 3);
    assert!(fixture.log.events.iter().all(|e| e.starts_with("refused")));
}

#[test]
fn a_read_only_column_is_never_edited() {
    let grid = DataGrid::new(order())
        .column(GridColumn::new("Item", 140).read_only(true))
        .column(GridColumn::new("Qty", 60))
        .column(GridColumn::new("Price", 80))
        .column(
            GridColumn::new("Paid", 48)
                .editor(CellEditor::CheckBox)
                .read_only(true),
        )
        .size(330, 126);
    let mut fixture = Fixture::with(grid);

    fixture.double_click_cell(0, 0);
    assert_eq!(fixture.grid().editing(), None);

    fixture.type_text("x");
    assert_eq!(fixture.grid().editing(), None);

    fixture.click_cell(1, 3);
    fixture.key(Key::Char(' '));
    assert_eq!(fixture.grid().cell(1, 3), "false");

    assert!(!fixture.grid().start_editing(0, 0));
    assert!(fixture.grid().start_editing(0, 1));
    fixture.frame();
    fixture.frame();
    assert_eq!(fixture.grid().editing(), Some((0, 1)));

    // Editing another cell from code keeps what the first one's editor holds.
    fixture.type_text("6");
    assert!(fixture.grid().start_editing(1, 2));
    fixture.frame();
    fixture.frame();

    assert_eq!(fixture.grid().cell(0, 1), "6");
    assert_eq!(fixture.grid().editing(), Some((1, 2)));
    assert_eq!(fixture.editor().text(), "8.50");
}

#[test]
fn a_choice_column_opens_a_list_and_keeps_the_choice() {
    let units = VecTable::new([["Paper", "box"], ["Pens", "each"]]);
    let grid = DataGrid::new(units)
        .column(GridColumn::new("Item", 140))
        .column(GridColumn::new("Unit", 100).editor(CellEditor::choice(["each", "box", "pallet"])))
        .size(330, 126);
    let mut fixture = Fixture::with(grid);

    fixture.click_at(point(11 + 140 + 50, 45), 1);
    fixture.key(Key::F(2));

    assert_eq!(fixture.grid().editing(), Some((0, 1)));
    assert!(fixture.shown("choice"));

    let choice = fixture.part("choice");
    let button = fixture
        .engine
        .widgets()
        .get_as::<ChoiceButton>(choice)
        .unwrap();

    assert_eq!(button.texts(), ["each", "box", "pallet"]);
    assert_eq!(button.selected_text().as_deref(), Some("box"));
    assert!(button.is_open(), "the list opens with the editor");
    assert_eq!(button.get_origin(), point(141, 25));
    assert_eq!(button.get_size(), size(100, 20));

    // Down goes to pallet, and Return chooses it.
    fixture.key(Key::Down);
    fixture.key(Key::Return);

    assert_eq!(fixture.grid().cell(0, 1), "pallet");
    assert_eq!(fixture.grid().editing(), None);
    assert!(!fixture.shown("choice"));
    assert!(fixture.grid_focused());
    assert_eq!(fixture.log.events, ["edited 0 1"]);

    // Another cell of the column starts from its own text.
    fixture.key(Key::Down);
    fixture.key(Key::F(2));

    let button = fixture
        .engine
        .widgets()
        .get_as::<ChoiceButton>(choice)
        .unwrap();

    assert_eq!(button.selected_text().as_deref(), Some("each"));

    // Escape closes the list, and Escape again ends the editing.
    fixture.key(Key::Escape);
    assert_eq!(fixture.grid().editing(), Some((1, 1)));
    fixture.key(Key::Escape);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(1, 1), "each");
    assert!(fixture.grid_focused());
    assert_eq!(fixture.log.events, ["edited 0 1"]);
}

#[test]
fn a_date_column_is_edited_in_a_date_picker() {
    let due = VecTable::new([["Paper", "2026-11-24"], ["Pens", ""]]);
    let grid = DataGrid::new(due)
        .column(GridColumn::new("Item", 140))
        .column(GridColumn::new("Due", 130).editor(CellEditor::Date))
        .size(330, 126);
    let mut fixture = Fixture::with(grid);

    fixture.click_at(point(11 + 140 + 50, 45), 1);
    fixture.key(Key::F(2));

    assert_eq!(fixture.grid().editing(), Some((0, 1)));
    assert!(fixture.shown("date"));

    let date = fixture.part("date");
    let picker = fixture.engine.widgets().get_as::<DatePicker>(date).unwrap();

    assert_eq!(picker.get_value(), Date::new(2026, 11, 24));
    assert_eq!(picker.get_origin(), point(139, 23));
    assert_eq!(picker.get_size(), size(134, 24));

    // Up in the field steps the part of the date under the caret.
    fixture.key(Key::Up);

    let stepped = fixture
        .engine
        .widgets()
        .get_as::<DatePicker>(date)
        .unwrap()
        .get_value()
        .unwrap();

    assert_ne!(Some(stepped), Date::new(2026, 11, 24));

    fixture.key(Key::Return);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(0, 1), stepped.to_string());
    assert_eq!(fixture.grid().cursor(), Some((1, 1)));
    assert!(!fixture.shown("date"));
    assert!(fixture.grid_focused());
    assert_eq!(fixture.log.events, ["edited 0 1"]);

    // An empty date stays empty when nothing is entered.
    fixture.key(Key::F(2));
    fixture.key(Key::Escape);

    assert_eq!(fixture.grid().cell(1, 1), "");
    assert_eq!(fixture.log.events, ["edited 0 1"]);

    // A click on another cell keeps the date the picker holds.
    fixture.key(Key::F(2));

    let picker = fixture
        .engine
        .widgets()
        .get_as_mut::<DatePicker>(date)
        .unwrap();

    picker.set_value(Date::new(2026, 12, 1));
    fixture.frame();
    fixture.click_at(point(60, 45), 1);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(1, 1), "2026-12-01");
    assert_eq!(fixture.grid().cursor(), Some((0, 0)));
    assert!(!fixture.shown("date"));
}

#[test]
fn a_header_click_sorts_and_ends_the_editing_first() {
    let mut fixture = Fixture::new();

    // The middle of the Item header.
    fixture.click_at(point(60, 22), 1);

    assert_eq!(fixture.table().sorted_by(), Some((0, true)));
    assert_eq!(fixture.grid().cell(0, 0), "Paper");
    assert_eq!(fixture.grid().cell(2, 0), "Stapler");

    fixture.click_at(point(60, 22), 1);
    assert_eq!(fixture.grid().cell(0, 0), "Stapler");

    // While a cell is edited, the click keeps its value and sorts nothing.
    fixture.click_cell(0, 0);
    fixture.key(Key::F(2));
    fixture.retype("Staples");
    fixture.click_at(point(60, 22), 1);

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(0, 0), "Staples");
    assert_eq!(fixture.table().sorted_by(), Some((0, false)));
}

#[test]
fn the_source_can_be_changed_from_code() {
    let mut fixture = Fixture::new();

    fixture.click_cell(2, 0);
    fixture.key(Key::F(2));

    assert!(
        fixture
            .grid()
            .update_source(|order: &mut VecTable| order.remove(1..3))
    );
    assert!(!fixture.grid().update_source(|_: &mut Locked| {}));
    fixture.frame();
    fixture.frame();

    assert_eq!(fixture.grid().row_count(), 1);
    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.table().row_count(), 2);
    assert_eq!(fixture.grid().cursor(), Some((1, 0)), "on the new-row line");
    assert!(fixture.log.events.is_empty());
}

#[test]
fn the_cursor_is_set_from_code_and_scrolls_into_view() {
    let rows: Vec<[String; 2]> = (1..=40)
        .map(|n| [format!("Item {n}"), n.to_string()])
        .collect();
    let grid = DataGrid::new(VecTable::new(rows))
        .column(GridColumn::new("Item", 140))
        .column(GridColumn::new("Qty", 60).editor(CellEditor::Number))
        .size(330, 126);
    let mut fixture = Fixture::with(grid);

    assert!(fixture.grid().set_cursor(30, 1));
    assert!(
        !fixture.grid().set_cursor(40, 0),
        "there is no new-row line"
    );
    assert!(!fixture.grid().set_cursor(0, 2));
    fixture.frame();
    fixture.frame();

    assert_eq!(fixture.grid().cursor(), Some((30, 1)));
    assert_eq!(fixture.table().top_row(), 26);

    // Scrolling the cell away ends its editing.
    assert!(fixture.grid().start_editing(30, 1));
    fixture.frame();
    fixture.frame();
    assert_eq!(fixture.grid().editing(), Some((30, 1)));

    fixture.table().scroll_to_row(0);
    fixture.frame();
    fixture.frame();

    assert_eq!(fixture.grid().editing(), None);
    assert_eq!(fixture.grid().cell(30, 1), "31");
}

#[test]
fn a_disabled_grid_ignores_the_keyboard_and_the_mouse() {
    let mut fixture = Fixture::new();

    fixture.click_cell(1, 1);
    fixture.key(Key::F(2));
    fixture.grid().set_enabled(false);
    fixture.frame();
    fixture.frame();

    assert_eq!(fixture.grid().editing(), None);

    fixture.click_cell(0, 3);
    fixture.key(Key::Delete);

    assert_eq!(fixture.grid().cell(0, 3), "true");
    assert_eq!(fixture.grid().row_count(), 3);
    assert!(fixture.log.events.is_empty());
}

#[test]
fn the_grid_describes_the_cursors_cell_and_lists_its_properties() {
    let mut fixture = Fixture::new();

    fixture.click_cell(2, 0);

    assert_eq!(
        fixture.grid().accessibility().value.as_deref(),
        Some("Stapler")
    );

    let names: Vec<String> = fixture
        .grid()
        .properties()
        .into_iter()
        .map(|property| property.name.to_string())
        .collect();

    assert!(names.contains(&"new_row".to_string()));
    assert!(names.contains(&"deletable".to_string()));
    assert!(
        fixture
            .grid()
            .set_property("deletable", &PropertyValue::Bool(false))
            .unwrap()
    );
    assert!(
        fixture
            .grid()
            .set_property("deletable", &PropertyValue::Int(1))
            .is_err()
    );
}
