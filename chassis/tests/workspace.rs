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

//! Tests for the three-pane workspace: the panes' widths, dragging and collapsing the dividers,
//! F4, and resizing the window, driven headless.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command};
use chassis::workspace::{
    self, DRAWER, DRAWER_MIN, DRAWER_W, EDITOR, EDITOR_MIN, INSPECTOR, INSPECTOR_MIN, INSPECTOR_W,
    PALETTE_MIN, PROJECT_H, PROJECT_MIN,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Size, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::split_view::SplitView;
use pushrod_widgets::text::Text;

/// The window size the acceptance criteria name.
const MOCKUP: Size = Size { w: 1200, h: 760 };

/// Builds the window at a size and lays it out.
fn start_at(window: Size) -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(window, 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state, window);
    (engine, state)
}

/// Draws and runs a few frames, so layout and parts are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState, window: Size) {
    let mut backend = HeadlessBackend::new(window);

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Returns a split view's pane sizes.
fn sizes(engine: &mut Engine<ChassisState>, split: WidgetId) -> Vec<u32> {
    engine.widgets().get_as::<SplitView>(split).unwrap().sizes()
}

/// Returns the center of a split view's divider, in window coordinates.
fn divider_center(engine: &mut Engine<ChassisState>, split: WidgetId, divider: usize) -> Point {
    let id = engine
        .widgets()
        .get_as::<SplitView>(split)
        .unwrap()
        .dividers()[divider];
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// Drags the pointer from one point to another with the left button held.
fn drag(engine: &mut Engine<ChassisState>, state: &mut ChassisState, from: Point, to: Point) {
    engine.dispatch(InputEvent::MouseMove { position: from }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    engine.dispatch(InputEvent::MouseMove { position: to }, state);
    engine.dispatch(
        InputEvent::MouseUp {
            position: to,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state, MOCKUP);
}

/// Double-clicks a point.
fn double_click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, at: Point) {
    engine.dispatch(InputEvent::MouseMove { position: at }, state);

    for clicks in 1..=2 {
        engine.dispatch(
            InputEvent::MouseDown {
                position: at,
                button: MouseButton::Left,
                clicks,
            },
            state,
        );
        engine.dispatch(
            InputEvent::MouseUp {
                position: at,
                button: MouseButton::Left,
                clicks,
            },
            state,
        );
    }

    settle(engine, state, MOCKUP);
}

/// Presses and releases F4.
fn press_f4(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::F(4),
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        state,
    );
    engine.dispatch(
        InputEvent::KeyUp {
            key: Key::F(4),
            modifiers: Modifiers::empty(),
        },
        state,
    );
    settle(engine, state, MOCKUP);
}

#[test]
fn the_panes_open_at_the_mockup_widths_and_the_editor_takes_the_rest() {
    let (mut engine, state) = start_at(MOCKUP);
    let ws = state.ids.workspace;
    let widths = sizes(&mut engine, ws.split);

    assert_eq!(widths[DRAWER], DRAWER_W);
    assert_eq!(widths[INSPECTOR], INSPECTOR_W);
    // The border and two dividers take the rest of the window's width.
    assert_eq!(
        widths.iter().sum::<u32>() + 2 + 2 * 6,
        MOCKUP.w,
        "the panes fill the window"
    );
    assert!(widths[EDITOR] > DRAWER_W + INSPECTOR_W);

    // The drawer is split into Project, at its opening height, and the Palette below it.
    let heights = sizes(&mut engine, ws.drawer);

    assert_eq!(heights[0], PROJECT_H);
    assert!(heights[1] > PALETTE_MIN);
}

#[test]
fn the_panes_sit_left_to_right_with_their_captions() {
    let (mut engine, state) = start_at(MOCKUP);
    let ws = state.ids.workspace;
    let x = |engine: &mut Engine<ChassisState>, id| engine.widgets().absolute_origin(id).x;
    let (project, editor, inspector) = (
        x(&mut engine, ws.project),
        x(&mut engine, ws.editor),
        x(&mut engine, ws.inspector),
    );

    assert!(project < editor && editor < inspector);

    let project_y = engine.widgets().absolute_origin(ws.project).y;
    let palette_y = engine.widgets().absolute_origin(ws.palette).y;

    assert!(project_y < palette_y, "Project sits above the Palette");

    for (pane, caption) in [
        (ws.project, "PROJECT"),
        (ws.palette, "PALETTE"),
        (ws.inspector, "INSPECTOR"),
    ] {
        let children = engine.widgets().children_of(pane).to_vec();
        let text = engine
            .widgets()
            .get_as::<Text>(children[0])
            .unwrap()
            .get_text();

        assert_eq!(text, caption);
    }
}

#[test]
fn a_wider_window_only_widens_the_editor() {
    let (mut narrow, narrow_state) = start_at(MOCKUP);
    let wide_size = size(1600, 1000);
    let (mut wide, wide_state) = start_at(wide_size);
    let before = sizes(&mut narrow, narrow_state.ids.workspace.split);
    let after = sizes(&mut wide, wide_state.ids.workspace.split);

    assert_eq!(after[DRAWER], before[DRAWER]);
    assert_eq!(after[INSPECTOR], before[INSPECTOR]);
    assert_eq!(after[EDITOR], before[EDITOR] + 400);

    // A taller window lengthens the Palette, not Project.
    let before = sizes(&mut narrow, narrow_state.ids.workspace.drawer);
    let after = sizes(&mut wide, wide_state.ids.workspace.drawer);

    assert_eq!(after[0], before[0]);
    assert_eq!(after[1], before[1] + 240);
}

#[test]
fn resizing_the_window_gives_the_change_to_the_editor() {
    let (mut engine, mut state) = start_at(MOCKUP);
    let before = sizes(&mut engine, state.ids.workspace.split);

    engine.dispatch(InputEvent::Resized(size(1500, 760)), &mut state);
    settle(&mut engine, &mut state, size(1500, 760));

    let after = sizes(&mut engine, state.ids.workspace.split);

    assert_eq!(after[DRAWER], before[DRAWER]);
    assert_eq!(after[INSPECTOR], before[INSPECTOR]);
    assert_eq!(after[EDITOR], before[EDITOR] + 300);
}

#[test]
fn dragging_a_divider_resizes_its_neighbors() {
    let (mut engine, mut state) = start_at(MOCKUP);
    let split = state.ids.workspace.split;
    let before = sizes(&mut engine, split);
    let from = divider_center(&mut engine, split, 0);

    drag(&mut engine, &mut state, from, point(from.x + 40, from.y));

    let after = sizes(&mut engine, split);

    assert_eq!(after[DRAWER], before[DRAWER] + 40);
    assert_eq!(after[EDITOR], before[EDITOR] - 40);
    assert_eq!(after[INSPECTOR], before[INSPECTOR]);
}

#[test]
fn dragging_stops_at_the_minimum_widths() {
    let (mut engine, mut state) = start_at(MOCKUP);
    let split = state.ids.workspace.split;

    // The drawer cannot be dragged narrower than its minimum.
    let from = divider_center(&mut engine, split, 0);

    drag(&mut engine, &mut state, from, point(0, from.y));
    assert_eq!(sizes(&mut engine, split)[DRAWER], DRAWER_MIN);

    // Nor the inspector.
    let from = divider_center(&mut engine, split, 1);

    drag(
        &mut engine,
        &mut state,
        from,
        point(MOCKUP.w as i32, from.y),
    );
    assert_eq!(sizes(&mut engine, split)[INSPECTOR], INSPECTOR_MIN);

    // Nor the editor, from either side.
    let from = divider_center(&mut engine, split, 1);

    drag(&mut engine, &mut state, from, point(0, from.y));
    assert_eq!(sizes(&mut engine, split)[EDITOR], EDITOR_MIN);

    // Nor Project.
    let drawer = state.ids.workspace.drawer;
    let from = divider_center(&mut engine, drawer, 0);

    drag(&mut engine, &mut state, from, point(from.x, 0));
    assert_eq!(sizes(&mut engine, drawer)[0], PROJECT_MIN);
}

#[test]
fn double_clicking_a_divider_collapses_and_restores_the_drawer() {
    let (mut engine, mut state) = start_at(MOCKUP);
    let split = state.ids.workspace.split;
    let before = sizes(&mut engine, split);
    let at = divider_center(&mut engine, split, 0);

    double_click(&mut engine, &mut state, at);

    let collapsed = sizes(&mut engine, split);

    assert_eq!(collapsed[DRAWER], 0);
    assert_eq!(collapsed[EDITOR], before[EDITOR] + before[DRAWER]);

    let at = divider_center(&mut engine, split, 0);

    double_click(&mut engine, &mut state, at);
    assert_eq!(sizes(&mut engine, split), before);
}

#[test]
fn double_clicking_the_drawer_divider_collapses_project() {
    let (mut engine, mut state) = start_at(MOCKUP);
    let drawer = state.ids.workspace.drawer;
    let at = divider_center(&mut engine, drawer, 0);

    double_click(&mut engine, &mut state, at);
    assert!(
        engine
            .widgets()
            .get_as::<SplitView>(drawer)
            .unwrap()
            .is_collapsed(0)
    );
}

#[test]
fn f4_hides_and_shows_the_inspector() {
    let (mut engine, mut state) = start_at(MOCKUP);
    let ws = state.ids.workspace;
    let before = sizes(&mut engine, ws.split);

    assert!(workspace::inspector_visible(engine.widgets(), &ws));

    press_f4(&mut engine, &mut state);

    let hidden = sizes(&mut engine, ws.split);

    assert!(!workspace::inspector_visible(engine.widgets(), &ws));
    assert_eq!(hidden[INSPECTOR], 0);
    assert_eq!(hidden[EDITOR], before[EDITOR] + before[INSPECTOR]);
    assert!(engine.widgets().get(ws.inspector).unwrap().is_hidden());
    assert_eq!(state.last_command, Some(Command::ToggleInspector));

    press_f4(&mut engine, &mut state);
    assert!(workspace::inspector_visible(engine.widgets(), &ws));
    assert_eq!(sizes(&mut engine, ws.split), before);
}

#[test]
fn the_view_menu_command_toggles_the_inspector() {
    let (mut engine, mut state) = start_at(MOCKUP);
    let ws = state.ids.workspace;
    let action = state.action(Command::ToggleInspector).unwrap();

    assert!(engine.trigger_action(action));
    settle(&mut engine, &mut state, MOCKUP);
    assert!(!workspace::inspector_visible(engine.widgets(), &ws));
    // It is a real command now, not a stub: no "not available yet" message.
    assert!(state.message.is_empty());
}

#[test]
fn f4_hides_the_inspector_even_when_it_is_wider_than_the_editor() {
    let (mut engine, mut state) = start_at(MOCKUP);
    let ws = state.ids.workspace;
    let from = divider_center(&mut engine, ws.split, 1);

    // Make the inspector wider than the editor.
    drag(&mut engine, &mut state, from, point(0, from.y));

    let widths = sizes(&mut engine, ws.split);

    assert!(widths[INSPECTOR] > widths[EDITOR]);

    assert!(workspace::toggle_inspector(engine.widgets(), &ws));
    settle(&mut engine, &mut state, MOCKUP);
    assert!(!workspace::inspector_visible(engine.widgets(), &ws));
    assert!(sizes(&mut engine, ws.split)[EDITOR] > 0);
}

#[test]
fn the_base_sizes_add_up() {
    assert_eq!(
        workspace::base_width(),
        DRAWER_W + EDITOR_MIN + INSPECTOR_W + 2 * 6 + 2
    );
    assert_eq!(workspace::base_height(), PROJECT_H + PALETTE_MIN + 6 + 2);
}
