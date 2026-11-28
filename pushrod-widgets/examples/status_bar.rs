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

//! A status bar driven headlessly: it shows a timed message that clears itself, then moves the
//! pointer over a Save button to show the action's status text, then moves it away.  It prints
//! what the message area showed at each step.  Run it with
//! `cargo run -p pushrod-widgets --example status_bar`.

use pushrod::action::Action;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::InputEvent;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::status_bar::StatusBar;
use std::time::{Duration, Instant};

/// Prints what the message area shows.
fn show(engine: &mut Engine<()>, bar: WidgetId, step: &str) {
    let text = engine
        .widgets()
        .get_as::<StatusBar>(bar)
        .map(|bar| bar.displayed().to_string())
        .unwrap_or_default();

    println!("{step}: {text:?}");
}

/// Draws frames and delivers the events they queue.
fn frame(engine: &mut Engine<()>, backend: &mut HeadlessBackend) {
    for _ in 0..3 {
        engine.widgets().draw_loop(backend);
        engine.run_idle(&mut ());
    }
}

fn main() {
    let mut engine: Engine<()> = Engine::new(size(480, 320), 30);
    let mut backend = HeadlessBackend::new(size(480, 320));
    let save = Action::new("Save").status_text("Writes the document to disk");
    let button = engine.add_widget(Button::new("Save").at(20, 20).size(80, 30));
    let bar = engine.add_widget(
        StatusBar::new()
            .at(10, 286)
            .size(460, 24)
            .field("Ln 12, Col 4", 110),
    );

    // The action's status text is the button's hint; the application forwards events to the bar.
    if StatusBar::set_action_hint(engine.widgets(), bar, button, &save).is_err() {
        return;
    }

    engine.on_event(move |_, ui, event| {
        StatusBar::follow_hover(ui.widgets(), bar, event);
    });
    frame(&mut engine, &mut backend);

    // A message that clears itself after two seconds.
    let start = Instant::now();

    let _ = StatusBar::show_message(
        engine.widgets(),
        bar,
        "Saved report.txt",
        Some(Duration::from_secs(2)),
    );
    engine.advance(start, &mut ());
    show(&mut engine, bar, "just saved");

    engine.advance(start + Duration::from_secs(3), &mut ());
    frame(&mut engine, &mut backend);
    show(&mut engine, bar, "three seconds later");

    // The hovered action's status text.
    for (step, position) in [
        ("pointer over Save", point(60, 35)),
        ("pointer away", point(300, 150)),
    ] {
        engine.dispatch(InputEvent::MouseMove { position }, &mut ());
        frame(&mut engine, &mut backend);
        show(&mut engine, bar, step);
    }
}
