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

//! Tests for snapping and alignment on the design surface: snapping to the grid and to
//! neighbors with guides, Alt turning snapping off, and the **Form** menu's align, size, and
//! distribute commands, driven headless.

use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::commands::Command;
use chassis::designer::snap::{Arrange, SNAP_DISTANCE, SNAP_HINT, arranged, snap_rect, snapping};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::tool_palette::ToolPalette;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// The Button entry's index in the palette's Basic section.
const BUTTON: usize = 2;

/// The three buttons on the form, as object 1, 2, and 3: x, y, width, height.
const BUTTONS: [(i32, i32, u32, u32); 3] =
    [(16, 16, 90, 28), (44, 64, 120, 28), (200, 120, 50, 40)];

/// A resource file with one 320 by 240 form holding [`BUTTONS`].
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 320;
    dialog.height = 240;

    let dialog = file.add_object(None, dialog);

    for (index, (x, y, width, height)) in BUTTONS.into_iter().enumerate() {
        let mut button = ObjectRecord::new("pushrod.button");

        button.x = x;
        button.y = y;
        button.width = width;
        button.height = height;
        button.properties.push(Property::named(
            "text",
            FormValue::Text(format!("Button {index}")),
        ));
        file.add_object(Some(dialog), button);
    }

    file.add_form(FORM, dialog);
    file
}

/// Builds the window, lays it out, and opens [`contact_file`]'s form.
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

/// Draws and runs a few frames, so layout and parts are up to date.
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

/// Returns an object's place in the edited resource file.
fn record(state: &ChassisState, object: u32) -> Rect {
    let record = &state.resources.as_ref().unwrap().objects[object as usize];

    Rect::new(record.x, record.y, record.width, record.height)
}

/// Selects objects on the surface, as the pointer would.
fn select(engine: &mut Engine<ChassisState>, state: &mut ChassisState, objects: &[u32]) {
    let ids: Vec<WidgetId> = objects.iter().map(|&o| widget(state, o)).collect();

    engine.widgets().set_design_selection(&ids);
    settle(engine, state);
}

/// Runs a command through its action, as its menu item does.
fn run(engine: &mut Engine<ChassisState>, state: &mut ChassisState, command: Command) {
    assert!(engine.trigger_action(state.action(command).unwrap()));
    settle(engine, state);
}

/// Returns whether a command's action is enabled.
fn enabled(engine: &Engine<ChassisState>, state: &ChassisState, command: Command) -> bool {
    engine
        .action(state.action(command).unwrap())
        .unwrap()
        .enabled
}

/// Returns a point on the form, from its upper left-hand corner, in window coordinates.
fn on_form(engine: &mut Engine<ChassisState>, state: &ChassisState, x: i32, y: i32) -> Point {
    let origin = engine
        .widgets()
        .absolute_origin(state.designer.form().unwrap().root());

    point(origin.x + x, origin.y + y)
}

/// Sends one input event, then settles.
fn send(engine: &mut Engine<ChassisState>, state: &mut ChassisState, event: InputEvent) {
    engine.dispatch(event, state);
    settle(engine, state);
}

/// Moves the pointer.
fn motion(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    send(engine, state, InputEvent::MouseMove { position: at });
}

/// Presses the left button.
fn press(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    motion(engine, state, at);
    send(
        engine,
        state,
        InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        },
    );
}

/// Releases the left button.
fn release(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    send(
        engine,
        state,
        InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        },
    );
}

/// Moves from one point to another in four steps, with the button held.
fn steps(engine: &mut Engine<ChassisState>, state: &mut ChassisState, from: Point, to: Point) {
    for step in 1..=4 {
        motion(
            engine,
            state,
            point(
                from.x + (to.x - from.x) * step / 4,
                from.y + (to.y - from.y) * step / 4,
            ),
        );
    }
}

/// Returns the middle of the Button entry in the palette's Basic section.
fn button_entry(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Point {
    let tools = state.widget_palette.sections[0].tools;
    let rect = engine
        .widgets()
        .get_as::<ToolPalette>(tools)
        .unwrap()
        .item_rect(BUTTON)
        .unwrap();
    let origin = engine.widgets().absolute_origin(tools);

    point(
        origin.x + rect.x + rect.w as i32 / 2,
        origin.y + rect.y + rect.h as i32 / 2,
    )
}

/// The three buttons as rectangles.
fn rects() -> Vec<Rect> {
    BUTTONS
        .iter()
        .map(|&(x, y, w, h)| Rect::new(x, y, w, h))
        .collect()
}

#[test]
fn aligning_lines_up_edges_and_centers() {
    let lefts: Vec<i32> = arranged(&rects(), Arrange::AlignLeft)
        .iter()
        .map(|r| r.x)
        .collect();

    assert_eq!(lefts, [16, 16, 16]);

    // The rightmost edge is 250.
    let rights: Vec<i32> = arranged(&rects(), Arrange::AlignRight)
        .iter()
        .map(|r| r.x + r.w as i32)
        .collect();

    assert_eq!(rights, [250, 250, 250]);

    let tops: Vec<i32> = arranged(&rects(), Arrange::AlignTop)
        .iter()
        .map(|r| r.y)
        .collect();

    assert_eq!(tops, [16, 16, 16]);

    let bottoms: Vec<i32> = arranged(&rects(), Arrange::AlignBottom)
        .iter()
        .map(|r| r.y + r.h as i32)
        .collect();

    assert_eq!(bottoms, [160, 160, 160]);

    // The selection runs from 16 to 250 across: its center is 133.
    let centers: Vec<i32> = arranged(&rects(), Arrange::AlignCenters)
        .iter()
        .map(|r| r.x + r.w as i32 / 2)
        .collect();

    assert_eq!(centers, [133, 133, 133]);

    // And from 16 to 160 down: its middle is 88.
    let middles: Vec<i32> = arranged(&rects(), Arrange::AlignMiddles)
        .iter()
        .map(|r| r.y + r.h as i32 / 2)
        .collect();

    assert_eq!(middles, [88, 88, 88]);

    // Aligning changes no size.
    for arrange in [
        Arrange::AlignLeft,
        Arrange::AlignBottom,
        Arrange::AlignCenters,
    ] {
        for (before, after) in rects().iter().zip(arranged(&rects(), arrange)) {
            assert_eq!((before.w, before.h), (after.w, after.h));
        }
    }
}

#[test]
fn same_size_takes_the_first_selected() {
    let widths = arranged(&rects(), Arrange::SameWidth);
    let heights = arranged(&rects(), Arrange::SameHeight);

    assert!(widths.iter().all(|r| r.w == 90));
    assert!(heights.iter().all(|r| r.h == 28));
    // Their corners stay put.
    assert_eq!(widths[2], Rect::new(200, 120, 90, 40));
}

#[test]
fn distributing_spaces_evenly_and_keeps_the_ends() {
    // Down: 16 to 160, 96 pixels of buttons, two gaps of 24.
    let down = arranged(&rects(), Arrange::DistributeVertically);

    assert_eq!(down.iter().map(|r| r.y).collect::<Vec<_>>(), [16, 68, 120]);

    // Across, in any selection order: the outermost stay, the gaps are equal; the odd pixel
    // goes to the first gap.
    let spans = [
        Rect::new(100, 0, 10, 10),
        Rect::new(0, 0, 10, 10),
        Rect::new(15, 0, 10, 10),
        Rect::new(41, 0, 10, 10),
    ];
    let across = arranged(&spans, Arrange::DistributeHorizontally);

    // 0 to 110 holds 40 pixels: 70 over three gaps is 24, 23, 23.
    assert_eq!(
        across.iter().map(|r| r.x).collect::<Vec<_>>(),
        [100, 0, 34, 67]
    );
}

#[test]
fn too_few_widgets_change_nothing() {
    let two = &rects()[..2];
    let one = &rects()[..1];

    assert_eq!(arranged(two, Arrange::DistributeHorizontally), two);
    assert_eq!(arranged(one, Arrange::AlignLeft), one);
    assert_eq!(Arrange::AlignLeft.minimum(), 2);
    assert_eq!(Arrange::DistributeVertically.minimum(), 3);
}

#[test]
fn a_rectangle_snaps_to_a_neighbor_with_a_guide_or_else_to_the_grid() {
    let neighbor = Rect::new(100, 100, 80, 20);

    // 2 pixels right of the neighbor's left edge: it lines up, with a guide down to it.
    let snapped = snap_rect(
        Rect::new(102, 150, 40, 20),
        point(0, 0),
        &[neighbor],
        8,
        SNAP_DISTANCE,
    );

    assert_eq!(snapped.rect, Rect::new(100, 152, 40, 20));
    assert_eq!(snapped.guides, vec![Rect::new(100, 100, 1, 72)]);

    // Far from anything: the corner goes to the grid of a container at 4, 4.
    let snapped = snap_rect(
        Rect::new(25, 31, 40, 20),
        point(4, 4),
        &[neighbor],
        8,
        SNAP_DISTANCE,
    );

    assert_eq!(snapped.rect, Rect::new(28, 28, 40, 20));
    assert!(snapped.guides.is_empty());

    // No grid and no distance: nothing moves.
    let snapped = snap_rect(Rect::new(25, 31, 40, 20), point(0, 0), &[neighbor], 0, 0);

    assert_eq!(snapped.rect, Rect::new(25, 31, 40, 20));
}

#[test]
fn alt_turns_snapping_off() {
    assert!(snapping(Modifiers::empty()));
    assert!(snapping(Modifiers::SHIFT));
    assert!(!snapping(Modifiers::ALT));
    assert!(!snapping(Modifiers::ALT | Modifiers::SHIFT));
}

#[test]
fn the_form_menu_holds_the_align_size_and_distribute_commands() {
    let form = chassis::commands::MENUS
        .iter()
        .find(|(title, _)| *title == "Form")
        .unwrap();
    let labels: Vec<&str> = form
        .1
        .iter()
        .filter_map(|entry| match entry {
            chassis::commands::MenuEntry::Item(command) => Some(command.label()),
            chassis::commands::MenuEntry::Separator
            | chassis::commands::MenuEntry::Recent
            | chassis::commands::MenuEntry::Languages
            | chassis::commands::MenuEntry::EditorThemes
            | chassis::commands::MenuEntry::Assistant => None,
        })
        .collect();

    for label in [
        "Align Left",
        "Align Right",
        "Align Top",
        "Align Bottom",
        "Align Centers",
        "Align Middles",
        "Make Same Width",
        "Make Same Height",
        "Distribute Horizontally",
        "Distribute Vertically",
    ] {
        assert!(labels.contains(&label), "{label}");
    }
}

#[test]
fn align_and_distribute_enable_with_enough_widgets() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, &[1]);
    assert!(!enabled(&engine, &state, Command::AlignLeft));

    select(&mut engine, &mut state, &[1, 2]);
    assert_eq!(state.arrangeable, 2);
    assert!(enabled(&engine, &state, Command::AlignLeft));
    assert!(enabled(&engine, &state, Command::SameWidth));
    assert!(!enabled(&engine, &state, Command::DistributeHorizontally));

    select(&mut engine, &mut state, &[1, 2, 3]);
    assert!(enabled(&engine, &state, Command::DistributeHorizontally));

    // The form itself is never arranged.
    let root = state.designer.form().unwrap().root();

    engine
        .widgets()
        .set_design_selection(&[root, widget(&state, 1)]);
    settle(&mut engine, &mut state);
    assert!(!enabled(&engine, &state, Command::AlignLeft));
}

#[test]
fn align_left_moves_the_selection_and_the_file_in_one_undo_step() {
    let (mut engine, mut state) = start();
    let steps = engine.undo_stack().undo_len();

    select(&mut engine, &mut state, &[1, 2, 3]);
    run(&mut engine, &mut state, Command::AlignLeft);

    for object in 1..=3 {
        assert_eq!(record(&state, object).x, 16, "object {object}");
        assert_eq!(
            engine
                .widgets()
                .get(widget(&state, object))
                .unwrap()
                .get_origin()
                .x,
            16
        );
    }

    assert_eq!(engine.undo_stack().undo_len(), steps + 1);

    engine.undo(&mut state);
    settle(&mut engine, &mut state);

    for (object, (x, ..)) in (1..=3).zip(BUTTONS) {
        assert_eq!(record(&state, object).x, x, "object {object}");
    }
}

#[test]
fn distribute_and_same_size_write_back_to_the_file() {
    let (mut engine, mut state) = start();

    select(&mut engine, &mut state, &[1, 2, 3]);
    run(&mut engine, &mut state, Command::DistributeVertically);
    assert_eq!(record(&state, 2).y, 68);

    run(&mut engine, &mut state, Command::SameHeight);

    for object in 1..=3 {
        assert_eq!(record(&state, object).h, 28, "object {object}");
    }
}

#[test]
fn a_dragged_widget_snaps_to_a_neighbor_and_alt_turns_it_off() {
    let (mut engine, mut state) = start();
    let third = widget(&state, 3);
    let at = engine.widgets().absolute_origin(third);
    let from = point(at.x + 30, at.y + 20);
    // 154 to the left puts its left edge at 46, 2 pixels from the second button's 44.
    let to = point(from.x - 154, from.y + 3);

    press(&mut engine, &mut state, from);
    steps(&mut engine, &mut state, from, to);
    assert!(!engine.widgets().design_guides().is_empty());
    release(&mut engine, &mut state, to);
    assert!(engine.widgets().design_guides().is_empty());
    assert_eq!(record(&state, 3).x, 44);

    // With Alt held, it goes exactly where the pointer puts it.
    engine.undo(&mut state);
    settle(&mut engine, &mut state);
    press(&mut engine, &mut state, from);
    send(
        &mut engine,
        &mut state,
        InputEvent::ModifiersChanged(Modifiers::ALT),
    );
    steps(&mut engine, &mut state, from, to);
    assert!(engine.widgets().design_guides().is_empty());
    release(&mut engine, &mut state, to);
    send(
        &mut engine,
        &mut state,
        InputEvent::ModifiersChanged(Modifiers::empty()),
    );
    assert_eq!((record(&state, 3).x, record(&state, 3).y), (46, 123));
}

#[test]
fn a_grid_change_changes_what_a_drag_snaps_to() {
    let (mut engine, mut state) = start();

    assert_eq!(
        engine.widgets().design_mode().map(|mode| mode.grid()),
        Some(state.designer.grid())
    );

    run(&mut engine, &mut state, Command::LargerGrid);
    assert_eq!(
        engine.widgets().design_mode().map(|mode| mode.grid()),
        Some(state.designer.grid())
    );
}

#[test]
fn a_palette_drag_shows_guides_where_it_lines_up() {
    let (mut engine, mut state) = start();
    let entry = button_entry(&mut engine, &state);
    // The new button is 100 by 24; centered here, its left edge is at 18, near the first
    // button's 16, and nothing lines up down.
    let target = on_form(&mut engine, &state, 68, 200);

    press(&mut engine, &mut state, entry);
    steps(&mut engine, &mut state, entry, target);

    assert!(!engine.widgets().design_guides().is_empty());
    assert!(state.message.ends_with(SNAP_HINT), "{}", state.message);

    let origin = on_form(&mut engine, &state, 0, 0);
    let outline = engine.widgets().drag_outline().unwrap();

    assert_eq!(outline.x - origin.x, 16);

    release(&mut engine, &mut state, target);
    assert!(engine.widgets().design_guides().is_empty());

    let placed = state.resources.as_ref().unwrap().objects.len() as u32 - 1;

    assert_eq!(record(&state, placed).x, 16);
}
