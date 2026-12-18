//! Tests for the widget context menu: its events, its dots, and what choosing an item does.

use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::designer::context_menu;
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod_widgets::menu::{Menu, MenuItem};
use tempfile::TempDir;

/// The window with a form that has one named button, object 1.
fn window() -> (TempDir, Engine<ChassisState>, ChassisState) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("sample-app");
    let mut project = new_project(&root, &app::registry()).unwrap();
    let mut file = project.resource_file().unwrap().clone();
    let mut widget = ObjectRecord::new("pushrod.button");

    (widget.x, widget.y, widget.width, widget.height) = (20, 44, 120, 36);
    widget
        .properties
        .push(Property::named("text", FormValue::Text("OK".to_string())));
    assert_eq!(file.add_object(Some(0), widget), 1);
    file.add_symbol(SymbolKind::Id, 1, "OkButton");
    save_project(&mut project, file, &app::registry()).unwrap();

    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    app::set_project(&mut state, &mut engine, open_project(&root).unwrap());
    (dir, engine, state)
}

/// Draws and runs a few frames.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Presses and releases a button at a point.
fn click(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    position: Point,
    button: MouseButton,
) {
    for event in [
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
        engine.dispatch(event, state);
    }

    settle(engine, state);
}

/// The middle of the button, in window coordinates.
fn middle(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Point {
    let id = state.designer.form().unwrap().id(1).unwrap();
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// The labels of the open menu's items.
fn labels(engine: &mut Engine<ChassisState>) -> Vec<String> {
    let popup = engine.widgets().open_popups()[0];

    engine
        .widgets()
        .get_as::<Menu>(popup)
        .unwrap()
        .items()
        .into_iter()
        .filter_map(|id| {
            engine
                .widgets()
                .get_as::<MenuItem>(id)
                .map(MenuItem::get_text)
        })
        .collect()
}

#[test]
fn lists_exactly_the_widgets_events_default_first() {
    let (_dir, _engine, state) = window();
    let file = state.resources.as_ref().unwrap();
    let registry = app::registry();
    let list = context_menu::entries(file, &registry, 1, &|_| false);
    let expected = registry.all_events("pushrod.button").unwrap();

    assert_eq!(list.len(), expected.len());
    assert_eq!(list[0].event, "Clicked");
    assert!(list[0].default);
    assert!(list.iter().skip(1).all(|e| !e.default));
    assert!(list.iter().all(|e| e.handler.is_none()));
}

#[test]
fn dots_follow_the_handler_file() {
    let (_dir, _engine, state) = window();
    let file = state.resources.as_ref().unwrap();
    let list = context_menu::entries(file, &app::registry(), 1, &|n| n == "on_ok_button_clicked");

    assert_eq!(list[0].handler.as_deref(), Some("on_ok_button_clicked"));
    assert!(list[1..].iter().all(|e| e.handler.is_none()));
}

#[test]
fn right_click_selects_and_opens_the_menu() {
    let (_dir, mut engine, mut state) = window();

    settle(&mut engine, &mut state);

    let at = middle(&mut engine, &state);

    click(&mut engine, &mut state, at, MouseButton::Right);

    assert_eq!(engine.widgets().open_popups().len(), 1);
    assert_eq!(engine.widgets().design_selection().len(), 1);

    let items = labels(&mut engine);

    assert_eq!(items[0], "EVENTS");
    assert!(items[1] == "Clicked");
    for command in ["Cut", "Copy", "Delete", "Bring to Front", "Send to Back"] {
        assert!(items.iter().any(|l| l == command), "{command}");
    }
}

#[test]
fn choosing_an_event_creates_its_handler() {
    let (_dir, mut engine, mut state) = window();

    settle(&mut engine, &mut state);

    let at = middle(&mut engine, &state);

    click(&mut engine, &mut state, at, MouseButton::Right);

    let popup = engine.widgets().open_popups()[0];
    let item = engine.widgets().get_as::<Menu>(popup).unwrap().items()[1];
    let origin = engine.widgets().absolute_origin(item);

    let target = point(origin.x + 10, origin.y + 5);

    engine.dispatch(InputEvent::MouseMove { position: target }, &mut state);
    settle(&mut engine, &mut state);
    click(&mut engine, &mut state, target, MouseButton::Left);

    let buffer = state.code.buffer().unwrap();

    assert!(
        buffer
            .functions
            .iter()
            .any(|f| f.name == "on_ok_button_clicked")
    );
}

#[test]
fn menu_opens_at_the_pointer_without_moving_the_window_layout() {
    let (_dir, mut engine, mut state) = window();

    settle(&mut engine, &mut state);

    let status = state.ids.status_bar;
    let status_origin = engine.widgets().absolute_origin(status);
    let status_size = engine.widgets().get(status).unwrap().get_size();
    let at = middle(&mut engine, &state);

    click(&mut engine, &mut state, at, MouseButton::Right);

    let popup = engine.widgets().open_popups()[0];
    let origin = engine.widgets().absolute_origin(popup);
    let extent = engine.widgets().get(popup).unwrap().get_size();

    // At the pointer (moved in only if it would leave the window), sized to its items.
    assert_eq!(origin, at);
    assert!(extent.w > 0 && extent.h > 0);
    assert!(extent.w < WINDOW_W / 2, "the menu is not full width");
    assert!(extent.h < WINDOW_H);

    // The bars stay where they were.
    assert_eq!(engine.widgets().absolute_origin(status), status_origin);
    assert_eq!(
        engine.widgets().get(status).unwrap().get_size(),
        status_size
    );

    // Closing it changes nothing either.
    click(
        &mut engine,
        &mut state,
        point(WINDOW_W as i32 - 5, WINDOW_H as i32 / 2),
        MouseButton::Left,
    );
    assert!(engine.widgets().open_popups().is_empty());
    assert_eq!(engine.widgets().absolute_origin(status), status_origin);
    assert_eq!(
        engine.widgets().get(status).unwrap().get_size(),
        status_size
    );
}
