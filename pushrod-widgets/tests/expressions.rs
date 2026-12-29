// Calculations in numeric fields and spin boxes: `accepts_expressions`.

use pushrod::backend::headless::{HeadlessBackend, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::event::Event;
use pushrod::geometry::point;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::text::KeyBindings;
use pushrod::widget::Widget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::spin_box::SpinBox;
use pushrod_widgets::text_field::{IntegerField, NumberField, TextField};
use std::time::Instant;

fn key(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat: false,
    }
}

fn focused(field: TextField) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let id = cache.add_child(0, Box::new(field.at(10, 10)));

    repaint(&mut cache, id);
    cache.handle_event(InputEvent::MouseDown {
        position: point(12, 20),
        button: MouseButton::Left,
        clicks: 1,
    });
    cache.handle_event(InputEvent::MouseUp {
        position: point(12, 20),
        button: MouseButton::Left,
        clicks: 1,
    });
    (cache, id)
}

fn repaint(cache: &mut WidgetCache, id: u32) {
    let mut painter = RecordingPainter::default();

    cache.get_as::<TextField>(id).unwrap().paint(&mut painter);
}

fn field(cache: &WidgetCache, id: u32) -> &TextField {
    cache.get_as::<TextField>(id).unwrap()
}

/// Types `text` and presses Return, returning the events of the Return.
fn enter(cache: &mut WidgetCache, id: u32, text: &str) -> Vec<Event> {
    cache.get_as_mut::<TextField>(id).unwrap().set_text("");
    cache.handle_event(InputEvent::Text(text.to_string()));
    repaint(cache, id);

    let events = cache.handle_event(key(Key::Return));

    repaint(cache, id);
    events
}

fn values(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::ValueChanged { .. }))
        .count()
}

#[test]
fn a_calculation_is_replaced_by_its_result() {
    let (mut cache, id) = focused(IntegerField::range(0, 2000).accepts_expressions(true));

    for (typed, shown) in [("730/2", "365"), ("48+12", "60"), ("(16+4)*3", "60")] {
        let events = enter(&mut cache, id, typed);

        assert_eq!(field(&cache, id).text(), shown, "{typed}");
        assert_eq!(values(&events), 1, "{typed}");
        assert!(field(&cache, id).validation_message().is_none());
    }
}

#[test]
fn decimals_follow_the_number_field() {
    let (mut cache, id) = focused(NumberField::range(0.0, 100.0, 2).accepts_expressions(true));

    enter(&mut cache, id, "10/4");
    assert_eq!(field(&cache, id).text(), "2.50");
    assert_eq!(field(&cache, id).value_f64(), Some(2.5));
}

#[test]
fn the_focus_leaving_works_the_calculation_out_too() {
    let (mut cache, id) = focused(IntegerField::range(0, 2000).accepts_expressions(true));

    cache.handle_event(InputEvent::Text("730/2".to_string()));

    let events = cache.handle_event(InputEvent::MouseDown {
        position: point(500, 500),
        button: MouseButton::Left,
        clicks: 1,
    });
    let _ = events;
    cache.clear_focus();

    assert_eq!(field(&cache, id).text(), "365");
}

#[test]
fn a_result_out_of_range_is_marked() {
    let (mut cache, id) = focused(IntegerField::range(0, 100).accepts_expressions(true));
    let events = enter(&mut cache, id, "50*3");

    assert_eq!(values(&events), 0);
    assert_eq!(field(&cache, id).text(), "50*3");
    assert_eq!(
        field(&cache, id).validation_message(),
        Some("Not a valid calculation")
    );
}

#[test]
fn an_invalid_calculation_is_marked_until_the_next_edit() {
    let (mut cache, id) = focused(IntegerField::range(0, 100).accepts_expressions(true));
    let events = enter(&mut cache, id, "5/0");

    assert_eq!(values(&events), 0);
    assert_eq!(field(&cache, id).text(), "5/0");
    assert!(field(&cache, id).validation_message().is_some());

    cache.handle_event(InputEvent::Text("1".to_string()));
    assert!(field(&cache, id).validation_message().is_none());

    let events = enter(&mut cache, id, "(2+");

    assert_eq!(values(&events), 0);
    assert!(field(&cache, id).validation_message().is_some());

    enter(&mut cache, id, "6*7");
    assert_eq!(field(&cache, id).text(), "42");
    assert!(field(&cache, id).validation_message().is_none());
}

#[test]
fn it_is_off_by_default() {
    let (mut cache, id) = focused(IntegerField::range(0, 2000));

    // The validator refuses the whole calculation, as it always has.
    cache.handle_event(InputEvent::Text("730/2".to_string()));
    assert_eq!(field(&cache, id).text(), "");

    let events = cache.handle_event(key(Key::Return));

    assert_eq!(values(&events), 0);
    assert!(field(&cache, id).validation_message().is_none());
}

#[test]
fn plain_numbers_and_empty_text_are_left_alone() {
    let (mut cache, id) = focused(IntegerField::range(0, 2000).accepts_expressions(true));

    assert_eq!(values(&enter(&mut cache, id, "730")), 0);
    assert_eq!(field(&cache, id).text(), "730");
    assert_eq!(values(&enter(&mut cache, id, "")), 0);
    assert!(field(&cache, id).validation_message().is_none());
}

fn spin_engine(spin: SpinBox) -> (Engine<u32>, u32, pushrod_widgets::spin_box::SpinBoxParts) {
    let mut engine: Engine<u32> = Engine::new(size(300, 300), 60);
    let id = engine.add_widget(spin.at(10, 10));
    let parts = engine
        .widgets()
        .get_as::<SpinBox>(id)
        .unwrap()
        .typed_parts();

    engine.on_value_change(id, |count, _ui| *count += 1);
    (engine, id, parts)
}

fn draw(engine: &mut Engine<u32>) {
    let mut backend = HeadlessBackend::new(size(300, 300));

    engine.widgets().draw_loop(&mut backend);
}

fn commit(
    engine: &mut Engine<u32>,
    parts: pushrod_widgets::spin_box::SpinBoxParts,
    text: &str,
    count: &mut u32,
) {
    engine.widgets().set_focus(parts.field);
    draw(engine);
    engine
        .widgets()
        .get_as_mut::<TextField>(parts.field)
        .unwrap()
        .set_text(text);
    engine.dispatch(key(Key::Return), count);
    draw(engine);
    engine.advance(Instant::now(), count);
}

#[test]
fn a_spin_box_works_out_clamps_and_marks() {
    let (mut engine, id, parts) = spin_engine(SpinBox::new(0.0, 1000.0).accepts_expressions(true));
    let mut count = 0;

    commit(&mut engine, parts, "730/2", &mut count);
    assert_eq!(
        engine.widgets().get_as::<SpinBox>(id).unwrap().get_value(),
        365.0
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<TextField>(parts.field)
            .unwrap()
            .text(),
        "365"
    );
    assert_eq!(count, 1);

    // The result is clamped, as a typed number is.
    commit(&mut engine, parts, "(16+4)*100", &mut count);
    assert_eq!(
        engine.widgets().get_as::<SpinBox>(id).unwrap().get_value(),
        1000.0
    );

    // A calculation that cannot be worked out is marked, and the value stays.
    commit(&mut engine, parts, "3*", &mut count);

    let marked = engine.widgets().get_as::<TextField>(parts.field).unwrap();

    assert_eq!(marked.text(), "3*");
    assert_eq!(marked.validation_message(), Some("Not a valid calculation"));
    assert_eq!(
        engine.widgets().get_as::<SpinBox>(id).unwrap().get_value(),
        1000.0
    );

    // The next valid commit clears the mark.
    commit(&mut engine, parts, "48+12", &mut count);
    assert!(
        engine
            .widgets()
            .get_as::<TextField>(parts.field)
            .unwrap()
            .validation_message()
            .is_none()
    );
    assert_eq!(
        engine.widgets().get_as::<SpinBox>(id).unwrap().get_value(),
        60.0
    );
}

#[test]
fn a_step_clears_the_mark_on_a_spin_box() {
    let (mut engine, id, parts) = spin_engine(SpinBox::new(0.0, 1000.0).accepts_expressions(true));
    let mut count = 0;

    commit(&mut engine, parts, "3*", &mut count);
    assert!(
        engine
            .widgets()
            .get_as::<TextField>(parts.field)
            .unwrap()
            .validation_message()
            .is_some()
    );

    // The value is rewritten into the field, so what was marked is gone.
    engine
        .widgets()
        .get_as_mut::<SpinBox>(id)
        .unwrap()
        .set_value(5.0);
    draw(&mut engine);
    engine.advance(Instant::now(), &mut count);

    let field = engine.widgets().get_as::<TextField>(parts.field).unwrap();

    assert_eq!(field.text(), "5");
    assert!(field.validation_message().is_none());
}

#[test]
fn a_spin_box_without_the_option_puts_a_calculation_back() {
    let (mut engine, id, parts) = spin_engine(SpinBox::new(0.0, 1000.0).value(7.0));
    let mut count = 0;

    commit(&mut engine, parts, "730/2", &mut count);
    assert_eq!(
        engine.widgets().get_as::<SpinBox>(id).unwrap().get_value(),
        7.0
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<TextField>(parts.field)
            .unwrap()
            .text(),
        "7"
    );
    assert!(
        engine
            .widgets()
            .get_as::<TextField>(parts.field)
            .unwrap()
            .validation_message()
            .is_none()
    );
    assert_eq!(count, 0);
}
