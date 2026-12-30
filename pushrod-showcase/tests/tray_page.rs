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

//! The Tray Icon page: showing the icon, a status change from its menu, and the backend without
//! a tray.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::MenuItem;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_showcase::shell::{self, ShowcaseState};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The window's size: tall enough to show every page button.
const WINDOW: (u32, u32) = (1100, 2000);

/// Builds the Showcase headlessly and opens the Tray Icon page.
fn open_page() -> (Engine<ShowcaseState>, ShowcaseState) {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
    let mut state = shell::build(&mut engine, None);

    engine.run_idle(&mut state);
    settle(&mut engine);

    let (button, _) = state
        .buttons
        .iter()
        .copied()
        .find(|(_, index)| state.registry.get(*index).unwrap().name() == "Tray Icon")
        .expect("a Tray Icon page");

    for event in click(center(&mut engine, button)) {
        engine.dispatch(event, &mut state);
    }

    settle(&mut engine);
    (engine, state)
}

/// Draws frames until the layout settles.
fn settle(engine: &mut Engine<ShowcaseState>) {
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }
}

/// Returns the center of a widget, in window coordinates.
fn center(engine: &mut Engine<ShowcaseState>, id: WidgetId) -> Point {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// The press and release of a left click.
fn click(position: Point) -> [InputEvent; 2] {
    [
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
    ]
}

/// Returns the page's widgets of one type, in order.
fn on_page<T: pushrod::widget::Widget>(
    engine: &mut Engine<ShowcaseState>,
    state: &ShowcaseState,
) -> Vec<WidgetId> {
    let root = state.page_root.unwrap();
    let cache = engine.widgets();

    cache
        .children_of(root)
        .iter()
        .copied()
        .filter(|id| cache.get_as::<T>(*id).is_some())
        .collect()
}

/// Returns the text of a `Text` widget.
fn text_of(engine: &mut Engine<ShowcaseState>, id: WidgetId) -> String {
    engine
        .widgets()
        .get_as::<Text>(id)
        .unwrap()
        .get_text()
        .to_string()
}

#[test]
fn the_page_shows_the_icon_and_its_menu_changes_the_status() {
    let (mut engine, state) = open_page();
    let show = on_page::<Button>(&mut engine, &state)[0];
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));

    backend.tray_supported = true;

    for event in click(center(&mut engine, show)) {
        backend.push_event(event);
    }

    backend.end_batch();
    backend.push_event(InputEvent::TrayItemChosen {
        action: "tray.pause".into(),
    });
    backend.end_batch();

    let state = engine.run(&mut backend, state);
    let texts = on_page::<Text>(&mut engine, &state);

    assert!(backend.tray_showing);
    assert_eq!(backend.tray_tooltip.as_deref(), Some("Pushrod Showcase"));
    assert_eq!(
        backend.tray_images.len(),
        2,
        "shown, then the paused artwork"
    );
    assert_ne!(backend.tray_images[0], backend.tray_images[1]);
    assert_eq!(
        backend.tray_menu[1],
        MenuItem::command("Resume syncing", "tray.pause")
    );
    assert!(
        texts
            .iter()
            .any(|id| text_of(&mut engine, *id) == "tray.pause"),
        "the last choice is shown"
    );
    assert!(
        texts
            .iter()
            .any(|id| text_of(&mut engine, *id).starts_with("The tray icon is showing")),
    );
}

#[test]
fn without_a_tray_the_page_says_so() {
    let (mut engine, state) = open_page();
    let show = on_page::<Button>(&mut engine, &state)[0];
    // No tray, as on the SDL2 backend.
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));

    for event in click(center(&mut engine, show)) {
        backend.push_event(event);
    }

    backend.end_batch();

    let state = engine.run(&mut backend, state);
    let texts = on_page::<Text>(&mut engine, &state);

    assert!(!backend.tray_showing);
    assert!(
        texts
            .iter()
            .any(|id| text_of(&mut engine, *id).starts_with("This backend or desktop has no")),
    );
}
