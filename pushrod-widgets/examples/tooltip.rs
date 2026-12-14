// Tooltip example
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

//! Tooltips on two buttons, driven headlessly: the pointer rests on each, waits out the delay,
//! and moves away.  It prints each tooltip engine event and where the box was drawn.  Run it
//! with `cargo run -p pushrod-widgets --example tooltip`.

use pushrod::action::Action;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::geometry::{point, size};
use pushrod::input::InputEvent;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::tooltip::TooltipExt;
use std::time::{Duration, Instant};

fn main() {
    let mut engine: Engine<()> = Engine::new(size(480, 320), 30);
    let mut backend = HeadlessBackend::new(size(480, 320));

    // Once, at startup: from here on, any widget with tooltip text shows it.
    let Ok(tooltip) = engine.enable_tooltips() else {
        return;
    };

    // One button sets its own text; the other takes its action's.
    let mut save = Button::new("Save").at(20, 20).size(70, 26);

    save.set_tooltip("Save the current file");
    engine.add_widget(save);

    let open = engine.add_widget(Button::new("Open").at(100, 20).size(70, 26));
    let action = engine.add_action(Action::new("Open").tooltip("Open a file"));

    if !engine.bind_widget(action, open) {
        return;
    }

    engine.on_engine_event(|_, ui, event| match event {
        EngineEvent::TooltipShown { id } => {
            let text = ui.widgets().get(*id).map(|w| w.tooltip().to_string());

            println!("shown for widget {id}: {text:?}");
        }
        EngineEvent::TooltipHidden { id } => println!("hidden for widget {id}"),
        _ => {}
    });
    engine.widgets().draw_loop(&mut backend);

    let mut now = Instant::now();

    for position in [point(78, 34), point(150, 34), point(300, 200)] {
        engine.dispatch(InputEvent::MouseMove { position }, &mut ());

        // The first tick starts the clock; the second is past the 600 ms delay.
        engine.advance(now, &mut ());
        now += Duration::from_millis(700);
        engine.advance(now, &mut ());

        engine.widgets().draw_loop(&mut backend);

        if engine.widgets().tooltip_owner().is_some()
            && let Some(bounds) = engine.widgets().visible_rect(tooltip)
        {
            println!("  box at {bounds:?}");
        }
    }
}
