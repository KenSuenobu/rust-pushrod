// Status bar example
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

//! An icon driven headlessly: a click selects it, a double-click activates it, and Return
//! activates it while it has the keyboard focus.  It prints the events each step produces.  Run it
//! with `cargo run -p pushrod-widgets --example icon_widget`.

use pushrod::cache::WidgetCache;
use pushrod::event::Event;
use pushrod::geometry::point;
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod_widgets::icon_widget::IconWidget;
use pushrod_widgets::panel::Panel;

/// Presses and releases the left button over the icon.
fn click(cache: &mut WidgetCache, clicks: u8) -> Vec<Event> {
    let position = point(30, 30);

    cache.handle_event(InputEvent::MouseMove { position });
    cache.handle_event(InputEvent::MouseDown {
        position,
        button: MouseButton::Left,
        clicks,
    });
    cache.handle_event(InputEvent::MouseUp {
        position,
        button: MouseButton::Left,
        clicks,
    })
}

/// Prints the semantic events in `events`.
fn show(step: &str, events: &[Event]) {
    let names: Vec<String> = events
        .iter()
        .filter_map(|event| match event {
            Event::Clicked { count, .. } => Some(format!("Clicked (count {count})")),
            Event::Activated { .. } => Some("Activated".to_string()),
            _ => None,
        })
        .collect();

    println!("{step}: {}", names.join(", "));
}

fn main() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(300, 200)));

    let disk = cache.add_child(
        0,
        Box::new(IconWidget::new("assets/icon-disk.png", "Disk A").at(10, 10)),
    );

    show("click", &click(&mut cache, 1));
    show("double-click", &click(&mut cache, 2));

    cache.set_focus(disk);
    show(
        "Return",
        &cache.handle_event(InputEvent::KeyDown {
            key: Key::Return,
            modifiers: Modifiers::empty(),
            repeat: false,
        }),
    );

    let selected = cache
        .get_as::<IconWidget>(disk)
        .is_some_and(IconWidget::is_selected);

    println!("selected: {selected}");
}
