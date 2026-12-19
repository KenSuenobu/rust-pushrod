// SpinBox tests: input goes through the Engine with a headless backend, so no window is opened.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::prelude::{SpinBox as PreludeSpinBox, SpinBoxParts};
use pushrod_widgets::spin_box::{ARROW_WIDTH, SpinBox};
use pushrod_widgets::text_field::TextField;
use std::time::{Duration, Instant};

fn down(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseDown {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

fn up(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseUp {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

fn motion(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseMove {
        position: point(x, y),
    }
}

fn key(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat: false,
    }
}

/// An engine holding `spin` at (10, 10), counting its `ValueChanged` events into the state.
fn engine_with(spin: SpinBox) -> (Engine<u32>, WidgetId, SpinBoxParts) {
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

/// Draws a frame, which brings the parts up to date.
fn draw(engine: &mut Engine<u32>) {
    let mut backend = HeadlessBackend::new(size(300, 300));

    engine.widgets().draw_loop(&mut backend);
}

/// Brings the parts up to date and delivers the events that produced.
fn settle(engine: &mut Engine<u32>, count: &mut u32) {
    draw(engine);
    engine.advance(Instant::now(), count);
}

fn value_of(engine: &mut Engine<u32>, id: WidgetId) -> f64 {
    draw(engine);
    engine.widgets().get_as::<SpinBox>(id).unwrap().get_value()
}

fn field_text(engine: &mut Engine<u32>, parts: SpinBoxParts) -> String {
    draw(engine);
    engine
        .widgets()
        .get_as::<TextField>(parts.field)
        .unwrap()
        .text()
}

fn rect_of(engine: &mut Engine<u32>, id: WidgetId) -> Rect {
    let widget = engine.widgets().get(id).unwrap();
    let (origin, bounds) = (widget.get_origin(), widget.get_size());

    Rect::new(origin.x, origin.y, bounds.w, bounds.h)
}

#[test]
fn defaults_and_clamping() {
    let spin = SpinBox::new(1.0, 50.0);

    assert_eq!(spin.get_size(), size(80, 24));
    assert_eq!(spin.get_value(), 1.0);
    assert_eq!(spin.get_step(), 1.0);
    assert_eq!(spin.get_decimals(), 0);
    assert_eq!(spin.clamp(99.0), 50.0);
    assert_eq!(spin.clamp(-4.0), 1.0);
    assert_eq!(spin.clamp(f64::NAN), 1.0);

    // Reversed or bad bounds are repaired.
    assert_eq!(SpinBox::new(9.0, 2.0).range(), (2.0, 9.0));
    assert_eq!(SpinBox::new(f64::NAN, f64::INFINITY).range(), (0.0, 100.0));

    let spin = PreludeSpinBox::new(0.0, 10.0)
        .step(0.5)
        .decimals(2)
        .value(2.5);

    assert_eq!(spin.value_text(), "2.50");
    assert_eq!(SpinBox::new(0.0, 1.0).step(-3.0).get_step(), 1.0);
    assert_eq!(SpinBox::new(0.0, 1.0).decimals(99).get_decimals(), 9);
}

#[test]
fn parts_are_named_typed_and_laid_out() {
    let (mut engine, id, parts) = engine_with(SpinBox::new(0.0, 50.0).value(3.0));

    assert_eq!(
        engine.widgets().parts(id),
        vec![
            ("field".to_string(), parts.field),
            ("up".to_string(), parts.up),
            ("down".to_string(), parts.down),
        ]
    );

    let arrows = ARROW_WIDTH as i32;

    assert_eq!(
        rect_of(&mut engine, parts.field),
        Rect::new(0, 0, 80 - ARROW_WIDTH, 24)
    );
    assert_eq!(
        rect_of(&mut engine, parts.up),
        Rect::new(80 - arrows, 0, ARROW_WIDTH, 13)
    );
    assert_eq!(
        rect_of(&mut engine, parts.down),
        Rect::new(80 - arrows, 12, ARROW_WIDTH, 12)
    );
    assert!(engine.widgets().get_as::<GlyphButton>(parts.up).is_some());
    assert_eq!(field_text(&mut engine, parts), "3");
}

#[test]
fn an_arrow_steps_at_once_and_repeats_while_held() {
    let (mut engine, id, _) = engine_with(SpinBox::new(0.0, 50.0).value(3.0));
    let mut count = 0;
    let start = Instant::now();
    let ms = Duration::from_millis;

    // The up arrow is at the upper right: window x 74..90, y 10..23.
    engine.advance(start, &mut count);
    engine.dispatch(motion(82, 14), &mut count);
    engine.dispatch(down(82, 14), &mut count);
    draw(&mut engine);

    assert_eq!(value_of(&mut engine, id), 4.0);

    engine.advance(start + ms(16), &mut count);
    engine.advance(
        start + ms(16) + pushrod_widgets::glyph_button::REPEAT_DELAY,
        &mut count,
    );

    assert_eq!(value_of(&mut engine, id), 5.0);

    engine.dispatch(up(82, 14), &mut count);
    engine.advance(start + Duration::from_secs(5), &mut count);
    assert_eq!(value_of(&mut engine, id), 5.0);
    assert!(count >= 2);

    // The lower arrow goes back.
    engine.dispatch(motion(82, 30), &mut count);
    engine.dispatch(down(82, 30), &mut count);
    engine.dispatch(up(82, 30), &mut count);
    assert_eq!(value_of(&mut engine, id), 4.0);
}

#[test]
fn arrows_stop_at_the_ends_without_an_event() {
    let (mut engine, id, _) = engine_with(SpinBox::new(0.0, 5.0).value(5.0));
    let mut count = 0;

    engine.dispatch(motion(82, 14), &mut count);
    engine.dispatch(down(82, 14), &mut count);
    engine.dispatch(up(82, 14), &mut count);

    assert_eq!(value_of(&mut engine, id), 5.0);
    assert_eq!(count, 0);
}

#[test]
fn keys_and_the_wheel_adjust_within_the_range() {
    let (mut engine, id, parts) = engine_with(SpinBox::new(0.0, 20.0).value(5.0));
    let mut count = 0;

    assert!(engine.widgets().set_focus(parts.field));
    engine.dispatch(key(Key::Up), &mut count);
    settle(&mut engine, &mut count);
    assert_eq!(value_of(&mut engine, id), 6.0);

    engine.dispatch(key(Key::Down), &mut count);
    engine.dispatch(key(Key::Down), &mut count);
    settle(&mut engine, &mut count);
    assert_eq!(value_of(&mut engine, id), 4.0);

    engine.dispatch(key(Key::PageUp), &mut count);
    settle(&mut engine, &mut count);
    assert_eq!(value_of(&mut engine, id), 14.0);

    engine.dispatch(key(Key::PageUp), &mut count);
    settle(&mut engine, &mut count);
    assert_eq!(value_of(&mut engine, id), 20.0);

    engine.dispatch(motion(30, 20), &mut count);
    engine.dispatch(InputEvent::wheel(point(0, -3)), &mut count);
    settle(&mut engine, &mut count);
    assert_eq!(value_of(&mut engine, id), 17.0);
    assert_eq!(field_text(&mut engine, parts), "17");
    assert_eq!(count, 5);
}

#[test]
fn typed_values_clamp_when_editing_finishes() {
    let (mut engine, id, parts) = engine_with(SpinBox::new(0.0, 50.0).value(3.0));
    let mut count = 0;

    assert!(engine.widgets().set_focus(parts.field));
    draw(&mut engine);
    engine
        .widgets()
        .get_as_mut::<TextField>(parts.field)
        .unwrap()
        .set_text("99");
    engine.dispatch(key(Key::Return), &mut count);
    settle(&mut engine, &mut count);

    assert_eq!(value_of(&mut engine, id), 50.0);
    assert_eq!(field_text(&mut engine, parts), "50");
    assert_eq!(count, 1);

    // Text that is not a number goes back to the value, with no event.
    engine
        .widgets()
        .get_as_mut::<TextField>(parts.field)
        .unwrap()
        .set_text("abc");
    engine.dispatch(key(Key::Return), &mut count);
    settle(&mut engine, &mut count);

    assert_eq!(value_of(&mut engine, id), 50.0);
    assert_eq!(field_text(&mut engine, parts), "50");
    assert_eq!(count, 1);

    // An in-range value is taken, a decimal one too.
    engine
        .widgets()
        .get_as_mut::<TextField>(parts.field)
        .unwrap()
        .set_text("12");
    engine.dispatch(key(Key::Return), &mut count);
    settle(&mut engine, &mut count);

    assert_eq!(value_of(&mut engine, id), 12.0);
    assert_eq!(count, 2);
}

#[test]
fn typed_values_round_to_the_decimals() {
    let (mut engine, id, parts) = engine_with(SpinBox::new(0.0, 50.0).value(3.0));
    let mut count = 0;

    assert!(engine.widgets().set_focus(parts.field));
    draw(&mut engine);
    engine
        .widgets()
        .get_as_mut::<TextField>(parts.field)
        .unwrap()
        .set_text("5.5");
    engine.dispatch(key(Key::Return), &mut count);
    settle(&mut engine, &mut count);

    // With no decimals, the value is the rounded number the field shows.
    assert_eq!(value_of(&mut engine, id), 6.0);
    assert_eq!(field_text(&mut engine, parts), "6");
    assert_eq!(count, 1);
}

#[test]
fn set_value_clamps_and_emits_nothing() {
    let (mut engine, id, parts) = engine_with(SpinBox::new(0.0, 10.0).decimals(1));
    let mut count = 0;

    engine
        .widgets()
        .get_as_mut::<SpinBox>(id)
        .unwrap()
        .set_value(12.34);
    engine.advance(Instant::now(), &mut count);

    assert_eq!(value_of(&mut engine, id), 10.0);
    assert_eq!(field_text(&mut engine, parts), "10.0");
    assert_eq!(count, 0);
}

#[test]
fn a_disabled_spin_box_ignores_input_and_disables_its_parts() {
    let (mut engine, id, parts) = engine_with(SpinBox::new(0.0, 10.0).value(2.0));
    let mut count = 0;

    engine.widgets().get_mut(id).unwrap().set_enabled(false);
    draw(&mut engine);

    assert!(!engine.widgets().get(parts.up).unwrap().is_enabled());
    assert!(!engine.widgets().get(parts.field).unwrap().is_enabled());

    engine.dispatch(motion(82, 14), &mut count);
    engine.dispatch(down(82, 14), &mut count);
    engine.dispatch(up(82, 14), &mut count);
    engine.dispatch(InputEvent::wheel(point(0, 1)), &mut count);

    assert_eq!(value_of(&mut engine, id), 2.0);
    assert_eq!(count, 0);

    engine.widgets().get_mut(id).unwrap().set_enabled(true);
    draw(&mut engine);
    assert!(engine.widgets().get(parts.up).unwrap().is_enabled());
}

#[test]
fn parts_are_restyled_through_the_normal_api() {
    let (mut engine, _, parts) = engine_with(SpinBox::new(0.0, 10.0));

    engine
        .widgets()
        .get_as_mut::<GlyphButton>(parts.up)
        .unwrap()
        .set_glyph('+');
    engine
        .widgets()
        .get_as_mut::<GlyphButton>(parts.down)
        .unwrap()
        .set_glyph('-');

    assert_eq!(
        engine
            .widgets()
            .get_as::<GlyphButton>(parts.up)
            .unwrap()
            .get_glyph(),
        '+'
    );
}

#[test]
fn properties_read_and_write() {
    use pushrod::registry::PropertyValue;

    let mut spin = SpinBox::new(0.0, 10.0);

    assert!(
        spin.set_property("max", &PropertyValue::Float(20.0))
            .unwrap()
    );
    assert!(
        spin.set_property("value", &PropertyValue::Float(15.0))
            .unwrap()
    );
    assert!(
        spin.set_property("step", &PropertyValue::Float(5.0))
            .unwrap()
    );
    assert!(
        spin.set_property("decimals", &PropertyValue::Int(1))
            .unwrap()
    );
    assert_eq!(spin.range(), (0.0, 20.0));
    assert_eq!(spin.get_value(), 15.0);
    assert_eq!(spin.get_step(), 5.0);
    assert_eq!(spin.get_decimals(), 1);
    assert!(spin.set_property("nope", &PropertyValue::Int(1)).is_err());
    assert!(spin.properties().iter().any(|p| p.name == "decimals"));
}
