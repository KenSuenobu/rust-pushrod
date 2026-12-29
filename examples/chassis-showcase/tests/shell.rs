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

//! The main window: the page list, search, selection, the remembered page, the source view,
//! Reset, and resizing; and that the project is sound as Chassis sees it.

use chassis_showcase::app::{self, AppState, WINDOW_H, WINDOW_W};
use chassis_showcase::generated::ids;
use chassis_showcase::pages::PAGES;
use chassis_showcase::settings;
use chassis_showcase::source_view::Code;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, Property};
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::layout::Spacer;
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::custom_paint::CustomPaint;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use std::path::{Path, PathBuf};

/// A window tall enough to show every page button without scrolling the list.
const TALL: Size = Size { w: 1180, h: 1700 };

/// Builds the window without a display and runs the first idle pass.
fn start(settings_path: Option<PathBuf>) -> (Engine<AppState>, AppState) {
    let mut engine: Engine<AppState> = Engine::new(TALL, 30);
    let mut state = app::build(&mut engine, settings_path).expect("the forms load");

    engine.run_idle(&mut state);
    settle(&mut engine, TALL);
    (engine, state)
}

/// Draws frames until the layout settles, so widgets have their places.
fn settle(engine: &mut Engine<AppState>, window: Size) {
    let mut backend = HeadlessBackend::new(window);

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }
}

/// Returns a widget's rectangle in window coordinates.
fn bounds(engine: &mut Engine<AppState>, id: WidgetId) -> Rect {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    Rect::new(origin.x, origin.y, extent.w, extent.h)
}

/// Returns the center of a widget, in window coordinates.
fn center(engine: &mut Engine<AppState>, id: WidgetId) -> Point {
    let area = bounds(engine, id);

    point(area.x + area.w as i32 / 2, area.y + area.h as i32 / 2)
}

/// Clicks a widget with the left mouse button.
fn click(engine: &mut Engine<AppState>, state: &mut AppState, id: WidgetId) {
    let position = center(engine, id);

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
    settle(engine, TALL);
}

/// Returns the page button that opens a page.
fn button_for(state: &AppState, name: &str) -> WidgetId {
    state
        .buttons
        .iter()
        .copied()
        .find(|(_, index)| state.pages[*index].info.name == name)
        .map(|(button, _)| button)
        .unwrap_or_else(|| panic!("no button for {name}"))
}

/// Returns the title shown above the page.
fn title(engine: &mut Engine<AppState>, state: &AppState) -> String {
    engine
        .widgets()
        .get_as::<Text>(state.shell.title)
        .unwrap()
        .get_text()
}

/// The project's folder.
fn project_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_pages_are_those_of_the_hand_written_showcase_in_its_order() {
    let ours: Vec<&str> = PAGES.iter().map(|page| page.name).collect();

    assert_eq!(ours, pushrod_showcase::tour::page_names());

    let mut hand_written = pushrod_showcase::registry::Registry::new();

    pushrod_showcase::pages::register_all(&mut hand_written);

    for (index, page) in PAGES.iter().enumerate() {
        let twin = hand_written.get(index).unwrap();

        assert_eq!(page.description, twin.description(), "{}", page.name);
        assert_eq!(page.widget_types, twin.widget_types(), "{}", page.name);
        assert_eq!(
            format!("{:?}", page.group),
            format!("{:?}", twin.group()),
            "{}",
            page.name
        );
        assert!(!page.source.is_empty(), "{} has no source", page.name);
    }
}

#[test]
fn every_page_is_a_form_of_the_resource_file() {
    let file = FormFile::from_bytes(app::RESOURCES).unwrap();

    assert!(file.form("MainWindow").is_some());
    assert!(file.form("ContactForm").is_some());
    assert_eq!(file.forms.len(), PAGES.len() + 2);

    for page in PAGES {
        let form = file
            .form_by_id(page.form.get())
            .unwrap_or_else(|| panic!("{} has no form", page.name));

        assert!(form.name.ends_with("Page"), "{}", form.name);
    }
}

#[test]
fn every_registered_widget_type_has_a_page() {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    assert_eq!(
        chassis_showcase::pages::missing_pages(&registry.names()),
        Vec::<&str>::new()
    );
}

#[test]
fn chassis_check_finds_nothing() {
    let project = chassis::project::open_project(project_dir()).expect("the project opens");
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    let problems: Vec<String> = chassis::cli::check(&project, &registry)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(problems, Vec::<String>::new(), "run: chassis generate");
}

#[test]
fn the_resource_file_names_no_file_of_the_computer_it_was_made_on() {
    let file = FormFile::from_bytes(app::RESOURCES).unwrap();

    for object in &file.objects {
        for property in &object.properties {
            if let Property::Named {
                name,
                value: FormValue::Text(text),
            } = property
            {
                // A lone "/" is a label, such as a calculator's divide key, not a file.
                assert!(
                    text == "/" || !Path::new(text).is_absolute(),
                    "{name} of a {} holds the path {text}",
                    object.type_name
                );
            }
        }
    }
}

#[test]
fn the_first_page_opens_and_clicking_another_replaces_it() {
    let (mut engine, mut state) = start(None);

    assert_eq!(title(&mut engine, &state), "Text");
    assert_eq!(state.buttons.len(), PAGES.len());

    let first = state.page_root.unwrap();
    let button = button_for(&state, "Button");

    click(&mut engine, &mut state, button);

    assert_eq!(state.selected, state.find_page("Button"));
    assert_eq!(title(&mut engine, &state), "Button");

    // The first page went back to the shelf: it is kept, not built again.
    assert_ne!(state.page_root, Some(first));
    assert_eq!(
        engine.widgets().get(first).unwrap().get_parent(),
        state.shell.shelf
    );
    assert_eq!(
        engine
            .widgets()
            .get(state.page_root.unwrap())
            .unwrap()
            .get_parent(),
        state.shell.page_area
    );
}

#[test]
fn every_page_opens_with_its_title_and_description() {
    let (mut engine, mut state) = start(None);

    for page in PAGES {
        let button = button_for(&state, page.name);

        click(&mut engine, &mut state, button);

        assert_eq!(title(&mut engine, &state), page.name);
        assert_eq!(
            engine
                .widgets()
                .get_as::<Text>(state.shell.description)
                .unwrap()
                .get_text(),
            page.description
        );
        assert!(state.showing(page.name));
    }
}

#[test]
fn typing_in_search_filters_the_list() {
    let (mut engine, mut state) = start(None);
    let search = state.shell.search;

    // The form's field is wired by Chassis to `on_search_text_changed`.
    click(&mut engine, &mut state, search);
    engine.dispatch(InputEvent::Text("radio".into()), &mut state);
    settle(&mut engine, TALL);

    assert_eq!(state.buttons.len(), 1);
    assert_eq!(state.pages[state.buttons[0].1].info.name, "Radio Button");

    // A search with no match shows no page buttons.
    engine.dispatch(InputEvent::Text("zzzz".into()), &mut state);

    assert!(state.buttons.is_empty());
}

#[test]
fn the_last_page_is_remembered() {
    let dir = std::env::temp_dir().join(format!("chassis-showcase-test-{}", std::process::id()));
    let path = dir.join("last_page");

    assert_eq!(settings::load_last_page(&path), None);

    let (mut engine, mut state) = start(Some(path.clone()));
    let button = button_for(&state, "Frame");

    click(&mut engine, &mut state, button);

    assert_eq!(settings::load_last_page(&path).as_deref(), Some("Frame"));

    let (mut again, state) = start(Some(path));

    assert_eq!(title(&mut again, &state), "Frame");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_source_toggle_swaps_the_page_for_its_handler_file_and_back() {
    let (mut engine, mut state) = start(None);
    let page = state.page_root.unwrap();
    let source = state.shell.source;

    assert!(engine.widgets().get(state.shell.copy).unwrap().is_hidden());

    click(&mut engine, &mut state, source);

    assert!(state.showing_source);
    assert!(!engine.widgets().get(state.shell.copy).unwrap().is_hidden());
    assert_eq!(
        engine.widgets().get(page).unwrap().get_parent(),
        state.shell.shelf
    );

    let view = engine
        .widgets()
        .get_as::<CustomPaint<Code>>(state.page_root.unwrap())
        .unwrap();

    assert_eq!(view.data().text, PAGES[0].source);
    assert!(view.data().text.contains("pub fn setup"));

    click(&mut engine, &mut state, source);

    assert!(!state.showing_source);
    assert_eq!(state.page_root, Some(page));
}

#[test]
fn reset_puts_the_page_back_as_its_form_has_it() {
    let (mut engine, mut state) = start(None);
    let button = button_for(&state, "Check Box");

    click(&mut engine, &mut state, button);

    // Find a check box on the page and note how the form has it.
    let root = state.page_root.unwrap();
    let boxes: Vec<WidgetId> = descendants(&mut engine, root)
        .into_iter()
        .filter(|id| engine.widgets().get_as::<CheckBox>(*id).is_some())
        .collect();
    let checked = |engine: &mut Engine<AppState>| -> Vec<bool> {
        boxes
            .iter()
            .map(|id| {
                engine
                    .widgets()
                    .get_as::<CheckBox>(*id)
                    .unwrap()
                    .is_checked()
            })
            .collect()
    };
    let before = checked(&mut engine);

    assert!(!boxes.is_empty());

    for id in &boxes {
        if let Some(check) = engine.widgets().get_as_mut::<CheckBox>(*id) {
            let now = check.is_checked();

            check.set_checked(!now);
        }
    }

    assert_ne!(checked(&mut engine), before);

    let reset = state.widget(ids::main_window::RESET).unwrap();

    click(&mut engine, &mut state, reset);

    assert_eq!(checked(&mut engine), before);
    assert_eq!(title(&mut engine, &state), "Check Box");
}

/// Returns every widget under a widget, parents before children.
fn descendants(engine: &mut Engine<AppState>, id: WidgetId) -> Vec<WidgetId> {
    let mut found = Vec::new();
    let mut stack = vec![id];

    while let Some(next) = stack.pop() {
        for &child in engine.widgets().children_of(next).iter().rev() {
            stack.push(child);
        }

        if next != id {
            found.push(next);
        }
    }

    found
}

/// Runs the window's event loop at a size, as a display would, then stops it.
///
/// # Returns
///
/// The engine and the state, laid out at that size, and the window's minimum size.
fn run_at(window: Size) -> (Engine<AppState>, AppState, Size) {
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let state = app::build(&mut engine, None).expect("the forms load");
    let mut backend = HeadlessBackend::new(window);

    backend.push_event(InputEvent::Resized(window));
    backend.end_batch();
    backend.push_event(InputEvent::Quit);

    let state = engine.run(&mut backend, state);

    settle(&mut engine, window);

    let minimum = engine
        .minimum_window_size()
        .expect("the window's layout gives it a minimum size");

    (engine, state, minimum)
}

/// Returns whether two rectangles share a pixel.
fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w as i32
        && b.x < a.x + a.w as i32
        && a.y < b.y + b.h as i32
        && b.y < a.y + a.h as i32
}

/// Checks that the children of every laid-out panel of the main window sit inside it and do
/// not overlap.  The page area, and what scrolls, are left out: a page larger than the page
/// area scrolls.
fn assert_laid_out(engine: &mut Engine<AppState>, state: &AppState, window: Size) {
    let mut stack = vec![ROOT_WIDGET_ID];

    while let Some(parent) = stack.pop() {
        let area = if parent == ROOT_WIDGET_ID {
            Rect::new(0, 0, window.w, window.h)
        } else {
            bounds(engine, parent)
        };
        let all: Vec<WidgetId> = engine.widgets().children_of(parent).to_vec();
        let children: Vec<WidgetId> = all
            .into_iter()
            .filter(|id| {
                let widget = engine.widgets().get(*id).unwrap();

                !widget.is_hidden() && *id != state.shell.shelf
            })
            .collect();
        let placed: Vec<(WidgetId, Rect)> = children
            .iter()
            .map(|id| (*id, bounds(engine, *id)))
            .collect();

        for (index, (id, rect)) in placed.iter().enumerate() {
            assert!(
                rect.x >= area.x
                    && rect.y >= area.y
                    && rect.x + rect.w as i32 <= area.x + area.w as i32
                    && rect.y + rect.h as i32 <= area.y + area.h as i32,
                "at {window:?}, widget {id} at {rect:?} is cut off by its parent at {area:?}"
            );
            // A spring, or a line with nothing to say yet, may take no room.
            let filler = engine.widgets().get_as::<Spacer>(*id).is_some()
                || engine
                    .widgets()
                    .get_as::<Text>(*id)
                    .is_some_and(|text| text.get_text().is_empty());

            assert!(
                filler || (rect.w > 0 && rect.h > 0),
                "at {window:?}, widget {id} at {rect:?} in {parent} at {area:?} has no size"
            );

            for (other, other_rect) in &placed[index + 1..] {
                assert!(
                    !overlap(rect, other_rect),
                    "at {window:?}, widgets {id} at {rect:?} and {other} at {other_rect:?} overlap"
                );
            }
        }

        for id in children {
            let is_panel = engine.widgets().get_as::<Panel>(id).is_some();

            if is_panel && id != state.shell.page_area {
                stack.push(id);
            }
        }
    }
}

#[test]
fn the_window_resizes_from_its_minimum_size_to_full_screen() {
    let (_, _, minimum) = run_at(size(WINDOW_W, WINDOW_H));

    assert!(
        minimum.w <= WINDOW_W && minimum.h <= WINDOW_H,
        "the window opens smaller than its minimum size {minimum:?}"
    );

    for window in [
        minimum,
        size(minimum.w + 37, minimum.h + 53),
        size(WINDOW_W, WINDOW_H),
        size(1920, 1080),
        size(2560, 1440),
        size(3840, 2160),
    ] {
        let (mut engine, state, _) = run_at(window);

        assert_laid_out(&mut engine, &state, window);

        // The middle column takes the extra width, and the page area the extra height.
        let page_area = bounds(&mut engine, state.shell.page_area);
        let list = bounds(&mut engine, state.shell.list);

        assert!(
            page_area.w >= 200 && page_area.h >= 100,
            "{window:?}: {page_area:?}"
        );
        assert!(list.h >= 100, "{window:?}: {list:?}");
    }
}
