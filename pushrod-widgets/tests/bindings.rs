// Property Binding Tests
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

//! Tests for property bindings between the standard widgets, driven by user input and by name.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::binding::BindingId;
use pushrod::error::Error;
use pushrod::event::EngineEvent;
use pushrod::input::Modifiers;
use pushrod::prelude::*;
use pushrod::registry::PropertyValue;
use pushrod_widgets::prelude::*;
use std::time::Instant;

/// The application state: every engine event delivered.
type Log = Vec<EngineEvent>;

/// Returns an engine that logs its engine events.
fn engine() -> Engine<Log> {
    let mut engine = Engine::new(size(400, 300), 30);

    engine.on_engine_event(|log: &mut Log, _ui, event| log.push(event.clone()));
    engine
}

/// Adds a slider from 0 to 100.
fn slider(engine: &mut Engine<Log>, y: i32) -> WidgetId {
    engine.add_widget(Slider::new(0.0, 100.0).at(0, y).size(200, 20))
}

/// Delivers what is waiting and returns the engine events seen.
fn settle(engine: &mut Engine<Log>) -> Log {
    let mut log = Log::new();

    engine.advance(Instant::now(), &mut log);
    log
}

/// Returns a property's value.
fn value(engine: &mut Engine<Log>, id: WidgetId, name: &str) -> PropertyValue {
    let widget = engine.widgets().get(id).unwrap();

    widget
        .properties()
        .into_iter()
        .find(|p| p.name == name)
        .unwrap()
        .value
}

/// Sets a property by name and delivers the change.
fn set(engine: &mut Engine<Log>, id: WidgetId, name: &str, value: PropertyValue) -> Log {
    engine.set_widget_property(id, name, &value).unwrap();
    settle(engine)
}

/// Presses a key on the focused widget.
fn press(engine: &mut Engine<Log>, key: Key) {
    engine.dispatch(
        InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut Log::new(),
    );
}

/// Shorthand for a fractional value.
fn float(value: f64) -> PropertyValue {
    PropertyValue::Float(value)
}

/// Shorthand for a text value.
fn text(value: &str) -> PropertyValue {
    PropertyValue::Text(value.to_string())
}

/// Writes a number as whole-number text.
fn to_text(value: &PropertyValue) -> PropertyValue {
    match value {
        PropertyValue::Float(n) => text(&format!("{n:.0}")),
        other => other.clone(),
    }
}

/// Reads a number from text; `None` when it is not one.
fn to_number(value: &PropertyValue) -> Option<PropertyValue> {
    match value {
        PropertyValue::Text(t) => t.parse().ok().map(PropertyValue::Float),
        _ => None,
    }
}

/// Adds to a fractional value.
fn plus_one(value: &PropertyValue) -> PropertyValue {
    match value {
        PropertyValue::Float(n) => float(n + 1.0),
        other => other.clone(),
    }
}

/// Counts the errors in a log.
fn errors(log: &Log) -> usize {
    log.iter()
        .filter(|e| matches!(e, EngineEvent::Error { .. }))
        .count()
}

#[test]
fn a_slider_moved_by_the_user_shows_in_a_label() {
    let mut engine = engine();
    let slider = slider(&mut engine, 0);
    let label = engine.add_widget(Text::new("?").at(0, 40).size(100, 20));
    let binding = engine
        .bind(slider, "value", label, "text")
        .transform(to_text)
        .build();

    // Building copies the current value.
    assert_eq!(value(&mut engine, label, "text"), text("0"));
    assert!(settle(&mut engine).contains(&EngineEvent::BindingAdded {
        binding,
        source: slider,
        target: label,
    }));

    // Callbacks already see the copied value.
    engine.on_value_change(slider, move |_log, ui| {
        assert_ne!(ui.get::<Text>(label).unwrap().get_text(), "0");
    });
    engine.widgets().set_focus(slider);
    press(&mut engine, Key::End);

    assert_eq!(value(&mut engine, slider, "value"), float(100.0));
    assert_eq!(value(&mut engine, label, "text"), text("100"));

    // One-way: the label does not change the slider.
    set(&mut engine, label, "text", text("7"));
    assert_eq!(value(&mut engine, slider, "value"), float(100.0));
}

#[test]
fn a_check_box_enables_a_field_without_a_transform() {
    let mut engine = engine();
    let check = engine.add_widget(CheckBox::new("Nickname").at(0, 0).size(100, 20));
    let field = engine.add_widget(TextField::new().at(0, 40).size(100, 20));

    engine.bind(check, "checked", field, "enabled").build();
    assert!(!engine.widgets().get(field).unwrap().is_enabled());

    engine.widgets().set_focus(check);
    press(&mut engine, Key::Char(' '));
    engine.dispatch(
        InputEvent::KeyUp {
            key: Key::Char(' '),
            modifiers: Modifiers::empty(),
        },
        &mut Log::new(),
    );

    assert!(engine.widgets().get(field).unwrap().is_enabled());
}

#[test]
fn a_two_way_binding_follows_both_ends_and_does_not_echo() {
    let mut engine = engine();
    let slider = slider(&mut engine, 0);
    let field = engine.add_widget(TextField::new().at(0, 40).size(100, 20));

    engine
        .bind(slider, "value", field, "text")
        .transform(to_text)
        .two_way()
        .transform_back(to_number)
        .build();
    settle(&mut engine);

    // Rounded for the field, but the rounding is not copied back.
    let log = set(&mut engine, slider, "value", float(40.4));

    assert_eq!(value(&mut engine, field, "text"), text("40"));
    assert_eq!(value(&mut engine, slider, "value"), float(40.4));
    assert_eq!(log.len(), 2, "one change for each end: {log:?}");

    set(&mut engine, field, "text", text("25.0"));
    assert_eq!(value(&mut engine, slider, "value"), float(25.0));
    assert_eq!(value(&mut engine, field, "text"), text("25.0"));

    // `None` leaves the other end alone, and typing goes on from there.
    set(&mut engine, field, "text", text("2x"));
    assert_eq!(value(&mut engine, slider, "value"), float(25.0));
    set(&mut engine, field, "text", text("2"));
    assert_eq!(value(&mut engine, slider, "value"), float(2.0));
}

#[test]
fn two_way_without_transforms_copies_values_as_they_are() {
    let mut engine = engine();
    let (a, b) = (slider(&mut engine, 0), slider(&mut engine, 40));

    engine.bind(a, "value", b, "value").two_way().build();

    set(&mut engine, a, "value", float(10.0));
    assert_eq!(value(&mut engine, b, "value"), float(10.0));
    set(&mut engine, b, "value", float(20.0));
    assert_eq!(value(&mut engine, a, "value"), float(20.0));
}

#[test]
fn a_circle_whose_values_never_agree_ends_after_one_round() {
    let mut engine = engine();
    let (a, b) = (slider(&mut engine, 0), slider(&mut engine, 40));

    engine
        .bind(a, "value", b, "value")
        .transform(plus_one)
        .build();
    engine
        .bind(b, "value", a, "value")
        .transform(plus_one)
        .build();
    settle(&mut engine);

    set(&mut engine, a, "value", float(50.0));

    assert_eq!(value(&mut engine, b, "value"), float(51.0));
    assert_eq!(value(&mut engine, a, "value"), float(52.0));
    assert!(settle(&mut engine).is_empty());
}

#[test]
fn a_change_travels_through_a_chain_and_within_one_widget() {
    let mut engine = engine();
    let (a, b) = (slider(&mut engine, 0), slider(&mut engine, 40));
    let label = engine.add_widget(Text::new("").at(0, 80).size(100, 20));

    engine
        .bind(b, "value", label, "text")
        .transform(to_text)
        .build();
    engine.bind(a, "value", b, "value").build();
    engine.bind(label, "text", label, "tooltip").build();

    set(&mut engine, a, "value", float(30.0));

    assert_eq!(value(&mut engine, label, "text"), text("30"));
    assert_eq!(value(&mut engine, label, "tooltip"), text("30"));
}

#[test]
fn unbinding_stops_the_copies() {
    let mut engine = engine();
    let (a, b) = (slider(&mut engine, 0), slider(&mut engine, 40));
    let first = engine.bind(a, "value", b, "value").build();
    let second = engine.bind(a, "value", b, "tooltip").build();

    assert_ne!(first, second);
    assert!(engine.unbind(first));
    assert!(!engine.unbind(first));
    assert!(settle(&mut engine).contains(&EngineEvent::BindingRemoved { binding: first }));

    set(&mut engine, a, "value", float(30.0));
    assert_eq!(value(&mut engine, b, "value"), float(0.0));
}

#[test]
fn a_callback_can_unbind() {
    let mut engine = engine();
    let (a, b) = (slider(&mut engine, 0), slider(&mut engine, 40));
    let binding: BindingId = engine.bind(a, "value", b, "value").build();

    // The change being delivered is still copied; later ones are not.
    engine.on_value_change(a, move |_log, ui| {
        ui.unbind(binding);
    });
    engine.widgets().set_focus(a);
    press(&mut engine, Key::End);
    press(&mut engine, Key::Home);

    assert_eq!(value(&mut engine, a, "value"), float(0.0));
    assert_eq!(value(&mut engine, b, "value"), float(100.0));
}

#[test]
fn removing_either_widget_removes_the_binding() {
    let mut engine = engine();
    let (a, b) = (slider(&mut engine, 0), slider(&mut engine, 40));
    let binding = engine.bind(a, "value", b, "value").build();

    engine.widgets().remove(b).unwrap();

    let log = settle(&mut engine);

    assert!(log.contains(&EngineEvent::BindingRemoved { binding }));
    assert!(!engine.unbind(binding));
    assert_eq!(errors(&set(&mut engine, a, "value", float(5.0))), 0);
}

#[test]
fn what_cannot_be_bound_is_reported() {
    let mut engine = engine();
    let slider = slider(&mut engine, 0);
    let label = engine.add_widget(Text::new("as is").at(0, 40).size(100, 20));

    engine.bind(999, "value", label, "text").build();
    assert!(settle(&mut engine).contains(&EngineEvent::Error {
        error: Error::UnknownWidget { id: 999 },
    }));

    engine.bind(slider, "nope", label, "text").build();
    assert_eq!(errors(&settle(&mut engine)), 1);

    // A number is not text, and there is no transform.
    engine.bind(slider, "value", label, "text").build();
    assert_eq!(errors(&settle(&mut engine)), 1);
    assert_eq!(value(&mut engine, label, "text"), text("as is"));

    engine.bind(slider, "value", 999, "value").build();
    assert_eq!(errors(&settle(&mut engine)), 1);
}

#[test]
fn not_a_number_is_copied_once() {
    let mut engine = engine();
    let (a, b) = (slider(&mut engine, 0), slider(&mut engine, 40));

    engine
        .bind(a, "value", b, "value")
        .transform(|_: &PropertyValue| float(f64::NAN))
        .transform_back(|_: &PropertyValue| float(f64::NAN))
        .build();

    // Delivering ends.
    set(&mut engine, a, "value", float(5.0));
    assert!(settle(&mut engine).is_empty());
}

#[test]
fn bindings_work_in_an_application_driven_loop() {
    let mut engine = engine();
    let (a, b) = (slider(&mut engine, 0), slider(&mut engine, 40));

    engine.bind(a, "value", b, "value").build();
    engine
        .set_widget_property(a, "value", &float(60.0))
        .unwrap();

    let mut events = engine.event_loop(Box::new(HeadlessBackend::new(size(400, 300))));

    // The headless window closes once its (empty) script has run.
    while engine.next_event(&mut events).is_some() {}

    assert_eq!(value(&mut engine, b, "value"), float(60.0));
}
