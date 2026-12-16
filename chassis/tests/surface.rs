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

//! Tests for the design surface: the model, and the open form on the Designer page in design
//! mode.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, OpenForm, WINDOW_H, WINDOW_W};
use chassis::designer::surface::{
    self, CANVAS_COLOR, DEFAULT_GRID, DesignSurface, FORM_BACKGROUND, FORM_MARGIN, FRAME_BORDER,
    FormFrame, GRID_SIZES, MIN_CONTENT, TITLE_H, ZOOM,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::backend::raster::RasterPainter;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Modifiers, MouseButton};
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_extra_widgets::canvas_view::{CanvasGrid, CanvasView, GRID_DOT};
use pushrod_widgets::button::Button;

/// The form the tests design.
const FORM: &str = "ContactDialog";

/// Builds the window and lays it out.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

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

/// A resource file with one form: a 320 by 200 panel holding an OK button that is the form's
/// default button.
fn contact_file() -> FormFile {
    let mut file = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 320;
    dialog.height = 200;

    let dialog = file.add_object(None, dialog);
    let mut ok = ObjectRecord::new("pushrod.button");

    ok.x = 200;
    ok.y = 150;
    ok.width = 90;
    ok.height = 28;
    ok.behavior = u32::from(Behavior::DEFAULT_ACTION.bits());
    ok.properties
        .push(Property::named("text", FormValue::Text("OK".into())));

    file.add_object(Some(dialog), ok);
    file.add_form(FORM, dialog);
    file
}

/// Opens [`contact_file`]'s form in the window.
fn open_contact(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    state.resources = Some(contact_file());
    app::set_open_form(
        state,
        engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 1,
        }),
    );
    settle(engine, state);
}

/// Returns the OK button on the surface.
fn ok_button(state: &ChassisState) -> WidgetId {
    state.designer.form().unwrap().id(1).unwrap()
}

/// Presses and releases the left button over the middle of a widget.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let position = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

/// Presses the left button over the middle of a widget, moves the pointer by `(dx, dy)` in
/// small steps, and releases it there.
fn drag(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    id: WidgetId,
    (dx, dy): (i32, i32),
) {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let start = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position: start }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: start,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );

    for step in 1..=4 {
        let position = point(start.x + dx * step / 4, start.y + dy * step / 4);

        engine.dispatch(InputEvent::MouseMove { position }, state);
        settle(engine, state);
    }

    engine.dispatch(
        InputEvent::MouseUp {
            position: point(start.x + dx, start.y + dy),
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

/// Returns the frame's grid.
fn frame_grid(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Option<u32> {
    engine
        .widgets()
        .get_as::<FormFrame>(state.ids.surface.frame)
        .unwrap()
        .grid()
}

/// Returns the canvas's grid.
fn grid(engine: &mut Engine<ChassisState>, state: &ChassisState) -> CanvasGrid {
    engine
        .widgets()
        .get_as::<CanvasView>(state.ids.surface.canvas)
        .unwrap()
        .get_grid()
}

#[test]
fn a_new_surface_shows_an_8_px_dotted_grid() {
    let surface = DesignSurface::new();

    assert_eq!(DEFAULT_GRID, 8);
    assert_eq!(surface.grid(), DEFAULT_GRID);
    assert!(surface.grid_visible());
    assert_eq!(surface.canvas_grid(), CanvasGrid::Dots { spacing: 8 });
    assert!(surface.form().is_none());
}

#[test]
fn the_grid_hides_and_shows() {
    let mut surface = DesignSurface::new();

    assert!(!surface.toggle_grid());
    assert_eq!(surface.canvas_grid(), CanvasGrid::None);
    // Hiding keeps the size.
    assert_eq!(surface.grid(), DEFAULT_GRID);
    assert!(surface.toggle_grid());
    assert_eq!(surface.canvas_grid(), CanvasGrid::Dots { spacing: 8 });
}

#[test]
fn the_grid_steps_through_its_sizes_and_stops_at_the_ends() {
    let mut surface = DesignSurface::new();

    while surface.larger_grid() {}
    assert_eq!(surface.grid(), *GRID_SIZES.last().unwrap());
    assert!(!surface.larger_grid());

    let mut seen = vec![surface.grid()];

    while surface.smaller_grid() {
        seen.push(surface.grid());
    }

    seen.reverse();
    assert_eq!(seen, GRID_SIZES);
    assert!(!surface.smaller_grid());
}

#[test]
fn the_canvas_covers_the_form_and_its_margin() {
    assert_eq!(surface::content_size(None), MIN_CONTENT);
    assert_eq!(surface::content_size(Some(size(320, 200))), MIN_CONTENT);

    let wide = surface::content_size(Some(size(3000, 100)));

    assert_eq!(wide.w, 3000 + 2 * FRAME_BORDER + 2 * FORM_MARGIN as u32);
    assert_eq!(wide.h, MIN_CONTENT.h);

    // The form sits in its frame, under the title strip.
    let frame = surface::frame_bounds(size(320, 200));
    let origin = surface::form_origin();

    assert_eq!((frame.x, frame.y), (FORM_MARGIN, FORM_MARGIN));
    assert_eq!(frame.w, 320 + 2 * FRAME_BORDER);
    assert_eq!(frame.h, 200 + 2 * FRAME_BORDER + TITLE_H);
    assert_eq!(origin.x, FORM_MARGIN + FRAME_BORDER as i32);
    assert_eq!(origin.y, FORM_MARGIN + (FRAME_BORDER + TITLE_H) as i32);
}

#[test]
fn the_designer_page_holds_a_gray_dotted_canvas() {
    let (mut engine, state) = start();
    let canvas = state.ids.surface.canvas;
    let page = state.ids.editor_tabs.designer;

    assert_eq!(
        Some(engine.widgets().get(canvas).unwrap().get_parent()),
        Some(page)
    );
    assert_eq!(
        engine.widgets().get(canvas).unwrap().get_color(),
        CANVAS_COLOR
    );
    assert_eq!(
        engine.widgets().get(canvas).unwrap().get_size(),
        engine.widgets().get(page).unwrap().get_size()
    );
    assert_eq!(grid(&mut engine, &state), CanvasGrid::Dots { spacing: 8 });
    assert!(engine.widgets().design_mode().is_none());
}

#[test]
fn the_open_form_is_built_on_the_canvas_in_design_mode() {
    let (mut engine, mut state) = start();

    open_contact(&mut engine, &mut state);

    let handle = state.designer.form().unwrap().clone();
    let root = handle.root();
    let cache = engine.widgets();

    assert_eq!(handle.name(), FORM);
    assert_eq!(
        Some(cache.get(root).unwrap().get_parent()),
        Some(state.ids.surface.content)
    );
    assert_eq!(
        cache.get(root).unwrap().get_origin(),
        surface::form_origin()
    );
    assert_eq!(cache.get(root).unwrap().get_size(), size(320, 200));
    assert_eq!(cache.design_mode().map(|m| m.root()), Some(root));

    // The frame is shown around the form, under it, titled with the form's name.
    let frame_id = state.ids.surface.frame;
    let frame = cache.get_as::<FormFrame>(frame_id).unwrap();
    let bounds = surface::frame_bounds(size(320, 200));

    assert!(!frame.is_hidden());
    assert_eq!(frame.title(), FORM);
    assert_eq!(frame.get_origin(), point(bounds.x, bounds.y));
    assert_eq!(frame.get_size(), size(bounds.w, bounds.h));
    assert!(!cache.in_design_mode(frame_id));

    // Built through the registry, with its properties: exactly as at run time.
    let ok = ok_button(&state);
    let button = engine.widgets().get_as::<Button>(ok).unwrap();

    assert_eq!(button.get_origin(), point(200, 150));
    assert_eq!(button.get_size(), size(90, 28));
    assert!(button.behavior().contains(Behavior::DEFAULT_ACTION));
}

#[test]
fn a_click_selects_a_widget_instead_of_pressing_it() {
    let (mut engine, mut state) = start();

    open_contact(&mut engine, &mut state);

    let ok = ok_button(&state);

    engine.on_click(ok, |state: &mut ChassisState, _ui| {
        state.message = "clicked".into();
    });
    click(&mut engine, &mut state, ok);

    assert_eq!(engine.widgets().design_selection(), &[ok]);
    assert_ne!(state.message, "clicked");
    assert_ne!(engine.widgets().focused(), Some(ok));
    // Still the default button: it keeps its look.
    assert!(
        engine
            .widgets()
            .get(ok)
            .unwrap()
            .behavior()
            .contains(Behavior::DEFAULT_ACTION)
    );
}

#[test]
fn the_view_menu_changes_the_grid() {
    let (mut engine, mut state) = start();

    open_contact(&mut engine, &mut state);

    for (command, expected, label) in [
        (
            Command::LargerGrid,
            CanvasGrid::Dots { spacing: 12 },
            "Grid 12 px",
        ),
        (
            Command::SmallerGrid,
            CanvasGrid::Dots { spacing: 8 },
            "Grid 8 px",
        ),
        (
            Command::SmallerGrid,
            CanvasGrid::Dots { spacing: 4 },
            "Grid 4 px",
        ),
        (Command::ToggleGrid, CanvasGrid::None, "Grid 4 px"),
        (
            Command::ToggleGrid,
            CanvasGrid::Dots { spacing: 4 },
            "Grid 4 px",
        ),
    ] {
        assert!(engine.trigger_action(state.action(command).unwrap()));
        settle(&mut engine, &mut state);
        assert_eq!(state.last_command, Some(command));
        assert_eq!(grid(&mut engine, &state), expected, "{command:?}");
        assert_eq!(state.status.fields()[3], label, "{command:?}");
    }
}

#[test]
fn the_grid_commands_need_a_form() {
    let (mut engine, mut state) = start();

    for command in [
        Command::ToggleGrid,
        Command::LargerGrid,
        Command::SmallerGrid,
    ] {
        assert!(!engine.trigger_action(state.action(command).unwrap()));
        assert_eq!(command.category(), "View");
    }

    open_contact(&mut engine, &mut state);

    for command in [
        Command::ToggleGrid,
        Command::LargerGrid,
        Command::SmallerGrid,
    ] {
        assert!(
            engine
                .action(state.action(command).unwrap())
                .unwrap()
                .enabled
        );
    }
}

#[test]
fn closing_the_form_empties_the_surface() {
    let (mut engine, mut state) = start();

    open_contact(&mut engine, &mut state);

    let root = state.designer.form().unwrap().root();

    app::set_open_form(&mut state, &mut engine, None);
    settle(&mut engine, &mut state);

    assert!(state.designer.form().is_none());
    assert!(engine.widgets().get(root).is_none());
    assert!(engine.widgets().design_mode().is_none());
    assert!(
        engine
            .widgets()
            .get(state.ids.surface.frame)
            .unwrap()
            .is_hidden()
    );
}

#[test]
fn opening_another_form_replaces_the_one_shown() {
    let (mut engine, mut state) = start();

    open_contact(&mut engine, &mut state);

    let first = state.designer.form().unwrap().root();
    let mut file = contact_file();
    let mut main = ObjectRecord::new("pushrod.panel");

    main.width = 640;
    main.height = 480;

    let main = file.add_object(None, main);

    file.add_form("MainWindow", main);
    state.resources = Some(file);
    assert!(app::open_resource(
        &mut state,
        &mut engine,
        chassis::project_drawer::ResourceKind::Forms,
        "MainWindow"
    ));
    settle(&mut engine, &mut state);

    let second = state.designer.form().unwrap().root();

    assert!(engine.widgets().get(first).is_none());
    assert_eq!(
        engine.widgets().get(second).unwrap().get_size(),
        size(640, 480)
    );
    assert_eq!(
        engine.widgets().design_mode().map(|m| m.root()),
        Some(second)
    );
}

#[test]
fn a_form_that_cannot_be_built_leaves_the_surface_empty() {
    let (mut engine, mut state) = start();
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("acme.unknown"));

    file.add_form(FORM, root);
    state.resources = Some(file);
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: FORM.into(),
            widgets: 0,
        }),
    );

    assert!(state.designer.form().is_none());
    assert!(engine.widgets().design_mode().is_none());
    assert!(state.message.starts_with(FORM), "{}", state.message);
}

#[test]
fn the_zoom_stays_at_100_percent() {
    let (mut engine, mut state) = start();

    open_contact(&mut engine, &mut state);

    let canvas = state.ids.surface.canvas;
    let origin = engine.widgets().absolute_origin(canvas);
    let position: Point = point(origin.x + 8, origin.y + 8);

    engine.dispatch(InputEvent::MouseMove { position }, &mut state);
    engine.dispatch(InputEvent::ModifiersChanged(Modifiers::CTRL), &mut state);
    engine.dispatch(InputEvent::wheel(point(0, 1)), &mut state);
    engine.dispatch(InputEvent::ModifiersChanged(Modifiers::empty()), &mut state);
    settle(&mut engine, &mut state);

    assert_eq!(
        engine
            .widgets()
            .get_as::<CanvasView>(canvas)
            .unwrap()
            .get_zoom(),
        ZOOM
    );
}

#[test]
fn dragging_selects_without_moving_or_recording_an_edit() {
    let (mut engine, mut state) = start();

    open_contact(&mut engine, &mut state);

    let ok = ok_button(&state);
    let steps = engine.undo_stack().undo_len();

    assert!(
        !engine
            .widgets()
            .design_mode()
            .is_some_and(|mode| mode.is_editable())
    );

    drag(&mut engine, &mut state, ok, (40, 24));

    assert_eq!(engine.widgets().design_selection(), &[ok]);
    assert_eq!(
        engine.widgets().get(ok).unwrap().get_origin(),
        point(200, 150)
    );
    assert_eq!(engine.undo_stack().undo_len(), steps);

    // A selection handle resizes nothing either: drag the lower right-hand one.
    let origin = engine.widgets().absolute_origin(ok);
    let corner = point(origin.x + 90 + 3, origin.y + 28 + 3);

    engine.dispatch(InputEvent::MouseMove { position: corner }, &mut state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: corner,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    engine.dispatch(
        InputEvent::MouseMove {
            position: point(corner.x + 30, corner.y + 30),
        },
        &mut state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position: point(corner.x + 30, corner.y + 30),
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert_eq!(engine.widgets().get(ok).unwrap().get_size(), size(90, 28));
    assert_eq!(engine.undo_stack().undo_len(), steps);
}

#[test]
fn the_frame_follows_the_grid() {
    let (mut engine, mut state) = start();

    assert_eq!(frame_grid(&mut engine, &state), None);

    open_contact(&mut engine, &mut state);
    assert_eq!(frame_grid(&mut engine, &state), Some(DEFAULT_GRID));

    for (command, expected) in [
        (Command::LargerGrid, Some(12)),
        (Command::ToggleGrid, None),
        (Command::ToggleGrid, Some(12)),
        (Command::SmallerGrid, Some(8)),
    ] {
        assert!(engine.trigger_action(state.action(command).unwrap()));
        settle(&mut engine, &mut state);
        assert_eq!(frame_grid(&mut engine, &state), expected, "{command:?}");
    }
}

#[test]
fn the_frame_draws_dots_lined_up_with_the_canvas() {
    let extent = surface::frame_bounds(size(320, 200));
    let pixel = |frame: &FormFrame, x: u32, y: u32| {
        let mut painter = RasterPainter::new(size(extent.w, extent.h), 1.0).unwrap();

        frame.paint(&mut painter);

        let (width, _, rgba) = painter.finish();
        let at = ((y * width + x) * 4) as usize;

        (rgba[at], rgba[at + 1], rgba[at + 2])
    };
    let mut frame = FormFrame::new();

    frame.set_origin(point(extent.x, extent.y));
    frame.set_size(size(extent.w, extent.h));
    frame.set_grid(Some(8));

    // The frame sits at (48, 48), a multiple of 8, so the canvas's dots fall on (8n, 8n) inside
    // it; (64, 104) is in the form's body, below the title strip.
    let dot = (GRID_DOT.r, GRID_DOT.g, GRID_DOT.b);
    let body = (FORM_BACKGROUND.r, FORM_BACKGROUND.g, FORM_BACKGROUND.b);

    assert_eq!(pixel(&frame, 64, 104), dot);
    assert_eq!(pixel(&frame, 65, 104), body);

    frame.set_grid(None);
    assert_eq!(pixel(&frame, 64, 104), body);

    // Moved off the grid by 3 pixels, the dots move the other way to stay on the canvas's.
    frame.set_origin(point(extent.x + 3, extent.y));
    frame.set_grid(Some(8));
    assert_eq!(pixel(&frame, 61, 104), dot);
    assert_eq!(pixel(&frame, 64, 104), body);
}

#[test]
fn ctrl_wheel_does_not_scroll_the_canvas() {
    let (mut engine, mut state) = start();

    open_contact(&mut engine, &mut state);

    let canvas = state.ids.surface.canvas;

    engine
        .widgets()
        .get_as_mut::<CanvasView>(canvas)
        .unwrap()
        .scroll_to(point(500, 400));
    settle(&mut engine, &mut state);

    let offset = engine
        .widgets()
        .get_as::<CanvasView>(canvas)
        .unwrap()
        .offset();

    assert_eq!(offset, point(500, 400));

    let origin = engine.widgets().absolute_origin(canvas);
    let position: Point = point(origin.x + 8, origin.y + 8);

    engine.dispatch(InputEvent::MouseMove { position }, &mut state);
    engine.dispatch(InputEvent::ModifiersChanged(Modifiers::CTRL), &mut state);

    for _ in 0..3 {
        engine.dispatch(InputEvent::wheel(point(0, 1)), &mut state);
        settle(&mut engine, &mut state);
    }

    engine.dispatch(InputEvent::ModifiersChanged(Modifiers::empty()), &mut state);
    settle(&mut engine, &mut state);

    let view = engine.widgets().get_as::<CanvasView>(canvas).unwrap();

    assert_eq!(view.get_zoom(), ZOOM);
    assert_eq!(view.offset(), offset);
}
