// Toolbar example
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

//! A toolbar of four actions, driven headlessly: it clicks New and Bold, shows that a disabled
//! Paste does nothing, narrows the toolbar so Find moves into the `>>` menu, and chooses Find
//! from it.  It prints what the application was told.  Run it with
//! `cargo run -p pushrod-widgets --example toolbar`.

use pushrod::action::Action;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::Event;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::toolbar::{ToolButtonStyle, Toolbar};

/// What the toolbar told the application.
#[derive(Default)]
struct Log(Vec<String>);

/// Draws frames and delivers the events they queue.
fn frame(engine: &mut Engine<Log>, backend: &mut HeadlessBackend, log: &mut Log) {
    for _ in 0..3 {
        engine.widgets().draw_loop(backend);
        engine.run_idle(log);
    }
}

/// Returns the middle of a widget, in window coordinates.
fn middle(engine: &mut Engine<Log>, id: WidgetId) -> Point {
    let origin = engine.widgets().absolute_origin(id);
    let size = engine
        .widgets()
        .get(id)
        .map(|w| w.get_size())
        .unwrap_or_default();

    point(origin.x + size.w as i32 / 2, origin.y + size.h as i32 / 2)
}

/// Clicks the middle of a widget.
fn click(engine: &mut Engine<Log>, backend: &mut HeadlessBackend, log: &mut Log, id: WidgetId) {
    let position = middle(engine, id);

    for event in [
        InputEvent::MouseMove { position },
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
        engine.dispatch(event, log);
        frame(engine, backend, log);
    }
}

fn main() {
    let mut engine: Engine<Log> = Engine::new(size(480, 320), 30);
    let mut backend = HeadlessBackend::new(size(480, 320));
    let mut log = Log::default();

    let actions = [
        engine.add_action(Action::new("New").tooltip("New document")),
        engine.add_action(Action::new("Bold").checkable(false)),
        engine.add_action(Action::new("Paste").enabled(false)),
        engine.add_action(Action::new("Find")),
    ];
    let mut toolbar = Toolbar::new()
        .size(480, 28)
        .button_style(ToolButtonStyle::TextOnly);

    for id in actions {
        if let Some(action) = engine.action(id) {
            toolbar = toolbar.action(action);
        }
    }

    let bar = engine.add_widget(toolbar);

    // Bind each button to its action: the button then follows the action's state, and a click
    // runs the action's callback.
    let (bindings, items) = engine
        .widgets()
        .get_as::<Toolbar>(bar)
        .map(|bar| (bar.bindings(), bar.items()))
        .unwrap_or_default();

    for (action, button) in bindings {
        engine.bind_widget(action, button);
    }

    for (name, id) in ["new", "bold", "paste", "find"].into_iter().zip(actions) {
        engine.on_action(id, move |log: &mut Log, _| {
            log.0.push(format!("on_action: {name}"))
        });
    }

    engine.on_event(|log: &mut Log, _, event| match event {
        Event::Triggered { action, .. } => {
            log.0.push(format!("Triggered {{ action: {action:?} }}"))
        }
        Event::Toggled { checked, .. } => log.0.push(format!("Toggled {{ checked: {checked} }}")),
        _ => {}
    });
    frame(&mut engine, &mut backend, &mut log);

    // New, then Bold (which stays pressed), then the disabled Paste (which does nothing).
    for button in &items[..3] {
        click(&mut engine, &mut backend, &mut log, *button);
    }

    // Too narrow for every button: the last ones move into the >> menu.
    if let Some(bar) = engine.widgets().get_mut(bar) {
        bar.set_size(size(150, 28));
    }

    frame(&mut engine, &mut backend, &mut log);

    let parts = engine
        .widgets()
        .get_as::<Toolbar>(bar)
        .map(pushrod::composite::TypedParts::typed_parts);

    if let Some(parts) = parts {
        log.0.push("-- narrowed: Find is in the >> menu --".into());
        click(&mut engine, &mut backend, &mut log, parts.overflow);

        if let Some((_, row)) = engine.widgets().parts(parts.overflow_menu).last().cloned() {
            click(&mut engine, &mut backend, &mut log, row);
        }
    }

    for line in &log.0 {
        println!("{line}");
    }
}
