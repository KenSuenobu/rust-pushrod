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

//! The File Chooser page's switch between Pushrod's chooser and the system's dialogs, on a system
//! whose dialogs are scripted.

#[path = "../../pushrod-widgets/tests/support/native_backend.rs"]
mod native_backend;

use native_backend::NativeBackend;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::{Engine, EventLoop};
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_showcase::shell::{self, ShowcaseState, WINDOW_H, WINDOW_W};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use std::path::PathBuf;

/// A window tall enough to show every page button without scrolling the list.
const TALL_H: u32 = WINDOW_H * 3;

/// The path the system's dialog answers with.
const CHOSEN: &str = "/home/user/notes.txt";

/// The Showcase, showing the File Chooser page.
struct Harness {
    engine: Engine<ShowcaseState>,
    state: ShowcaseState,
    events: EventLoop,
}

impl Harness {
    /// Opens the page on a system with or without dialogs of its own.
    fn new(available: bool) -> Self {
        let window = size(WINDOW_W, TALL_H);
        let mut engine: Engine<ShowcaseState> = Engine::new(window, 30);
        let mut state = shell::build(&mut engine, None);
        let mut backend = NativeBackend::new(window, available, [Ok(Some(PathBuf::from(CHOSEN)))]);

        backend.inner.stay_open = true;

        let events = engine.event_loop(Box::new(backend));

        engine.run_idle(&mut state);

        let mut harness = Self {
            engine,
            state,
            events,
        };

        harness.settle();

        let index = harness.state.registry.find("File Chooser").unwrap();
        let (button, _) = harness
            .state
            .buttons
            .iter()
            .copied()
            .find(|(_, i)| *i == index)
            .unwrap();

        harness.click(button);
        harness
    }

    /// Draws frames until the layout settles.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, TALL_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
        }
    }

    /// Finds the page's widgets of one type.
    fn on_page<T: Widget>(&mut self) -> Vec<WidgetId> {
        let root = self.state.page_root.unwrap();
        let cache = self.engine.widgets();

        cache
            .children_of(root)
            .iter()
            .copied()
            .filter(|id| cache.get_as::<T>(*id).is_some())
            .collect()
    }

    /// Returns the center of a widget, in window coordinates.
    fn center(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// Clicks a widget, then lets the layout settle.
    fn click(&mut self, id: WidgetId) {
        let position = self.center(id);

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
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }
}

#[test]
fn the_switch_is_offered_only_where_the_system_has_dialogs() {
    assert!(Harness::new(false).on_page::<CheckBox>().is_empty());
    assert_eq!(Harness::new(true).on_page::<CheckBox>().len(), 1);
}

#[test]
fn the_page_switches_to_the_systems_dialogs() {
    let mut h = Harness::new(true);
    let switch = h.on_page::<CheckBox>()[0];
    let open = h.on_page::<Button>()[0];

    // Off, the default: Pushrod's chooser opens in the window.
    h.click(open);

    let chooser = h.engine.widgets().top_modal().expect("a chooser is open");
    let cancel = h.engine.widgets().part(chooser, "button:1").unwrap();

    h.click(cancel);
    assert_eq!(h.engine.widgets().top_modal(), None);

    // On: the system's dialog opens instead, and the page shows the path it answers.
    h.click(switch);
    h.click(open);
    assert_eq!(h.engine.widgets().top_modal(), None);

    while let Some(event) = h.engine.next_event_with(&mut h.events, &mut h.state) {
        if matches!(event, Event::Engine(EngineEvent::FileChooserClosed { .. })) {
            break;
        }
    }

    let result = *h.on_page::<Text>().last().unwrap();

    assert_eq!(
        h.engine
            .widgets()
            .get_as::<Text>(result)
            .unwrap()
            .get_text(),
        CHOSEN
    );
}
