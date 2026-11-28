// Pushrod Widgets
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

//! A form with an "Advanced options" expander, driven headlessly: it clicks the header, presses
//! Space, and prints how the expander and the button under it move.  Run it with
//! `cargo run -p pushrod-widgets --example expander`.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::{Column, Margin};
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::expander::Expander;
use pushrod_widgets::panel::Panel;

/// What the expander told the application.
#[derive(Default)]
struct Log(Vec<String>);

fn main() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 30);
    let mut backend = HeadlessBackend::new(size(400, 300));
    let mut log = Log::default();

    // A column lays out the expander and the button under it, so the button follows the
    // expander as it grows and shrinks.
    let mut form = Panel::new().at(0, 0).size(300, 200);

    form.set_layout(Box::new(Column::new().spacing(6).margins(Margin::all(10))));

    let form = engine.add_widget(form);
    let advanced = engine.add_child_widget(form, Expander::new("_Advanced options").size(260, 90));
    let save = engine.add_child_widget(form, Button::new("Save").size(80, 24));

    engine.on_toggle(advanced, |log, _, expanded| {
        log.0.push(format!("toggled: expanded = {expanded}"));
    });

    let frame = |engine: &mut Engine<Log>, backend: &mut HeadlessBackend, log: &mut Log| {
        engine.widgets().draw_loop(backend);
        engine.run_idle(log);
    };

    frame(&mut engine, &mut backend, &mut log);

    // Controls go in the content panel like in any widget; collapsing hides them.
    if let Some(content) = engine
        .widgets()
        .get_as::<Expander>(advanced)
        .and_then(Expander::content)
    {
        engine.add_child_widget(content, CheckBox::new("Verbose log").at(8, 8).size(160, 20));
        engine.add_child_widget(
            content,
            CheckBox::new("Keep backups").at(8, 36).size(160, 20),
        );
    }

    let report = |engine: &mut Engine<Log>, what: &str| {
        let height = engine.widgets().get(advanced).map_or(0, |w| w.get_size().h);
        let button = engine.widgets().get(save).map_or(0, |w| w.get_origin().y);

        println!("{what}: expander is {height} tall, Save is at y = {button}");
    };

    frame(&mut engine, &mut backend, &mut log);
    report(&mut engine, "Collapsed");

    // Click the header (the title is at the left; the first row of the form starts at y = 10).
    for event in [
        InputEvent::MouseDown {
            position: point(60, 20),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position: point(60, 20),
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, &mut log);
    }

    frame(&mut engine, &mut backend, &mut log);
    report(&mut engine, "After a click");

    // Alt+A is the mnemonic marked with the underscore in "_Advanced options".
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Char('a'),
            modifiers: Modifiers::ALT,
            repeat: false,
        },
        &mut log,
    );
    frame(&mut engine, &mut backend, &mut log);
    report(&mut engine, "After Alt+A");

    for line in &log.0 {
        println!("{line}");
    }
}
