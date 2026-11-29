// StatusBar tests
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

//! Tests for the `StatusBar`: timed messages, hints, and the parts.  Time is driven by hand
//! through `Engine::advance`, so nothing waits.

use pushrod::action::Action;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::Event;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::InputEvent;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::status_bar::{StatusBar, StatusBarParts};
use pushrod_widgets::text::Text;
use std::time::{Duration, Instant};

/// A 400-pixel bar at the bottom of a window, with a message and one field.
fn fixture() -> (Engine<()>, WidgetId) {
    let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
    let bar = engine.add_widget(
        StatusBar::new()
            .at(0, 276)
            .size(400, 24)
            .field("Ln 12, Col 4", 110),
    );

    (engine, bar)
}

/// The text of a `Text` part.
fn text_of(engine: &mut Engine<()>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

/// The status bar's parts by role.
fn parts(engine: &mut Engine<()>, bar: WidgetId) -> StatusBarParts {
    engine
        .widgets()
        .get_as::<StatusBar>(bar)
        .unwrap()
        .typed_parts()
}

/// Draws a frame, which is when a bar that changed on its own updates its parts.
fn draw(engine: &mut Engine<()>) {
    let mut backend = HeadlessBackend::new(size(400, 300));

    engine.widgets().draw_loop(&mut backend);
}

/// The text the message area shows.
fn shown(engine: &mut Engine<()>, bar: WidgetId) -> String {
    let message = parts(engine, bar).message;

    text_of(engine, message)
}

#[test]
fn the_bar_has_a_message_part_and_the_fields_it_was_given() {
    let (mut engine, bar) = fixture();
    let found = parts(&mut engine, bar);

    assert_ne!(found.message, bar);
    assert_eq!(found.fields.len(), 1);
    assert_eq!(text_of(&mut engine, found.fields[0]), "Ln 12, Col 4");
    assert_eq!(shown(&mut engine, bar), "");
}

#[test]
fn a_message_set_while_building_is_shown() {
    let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
    let bar = engine.add_widget(StatusBar::new().message("Ready"));

    assert_eq!(shown(&mut engine, bar), "Ready");
}

#[test]
fn show_message_replaces_the_message() {
    let (mut engine, bar) = fixture();

    StatusBar::show_message(engine.widgets(), bar, "Saved report.txt", None).unwrap();
    assert_eq!(shown(&mut engine, bar), "Saved report.txt");

    StatusBar::show_message(engine.widgets(), bar, "Opened", None).unwrap();
    assert_eq!(shown(&mut engine, bar), "Opened");
}

#[test]
fn a_message_without_a_timeout_stays() {
    let (mut engine, bar) = fixture();
    let start = Instant::now();

    StatusBar::show_message(engine.widgets(), bar, "Saved", None).unwrap();
    engine.advance(start, &mut ());
    engine.advance(start + Duration::from_secs(60), &mut ());

    assert_eq!(shown(&mut engine, bar), "Saved");
}

#[test]
fn a_timed_message_clears_itself() {
    let (mut engine, bar) = fixture();
    let start = Instant::now();

    StatusBar::show_message(engine.widgets(), bar, "Saved", Some(Duration::from_secs(2))).unwrap();

    // The first tick only starts the clock.
    engine.advance(start, &mut ());
    assert_eq!(shown(&mut engine, bar), "Saved");

    engine.advance(start + Duration::from_secs(1), &mut ());
    assert_eq!(shown(&mut engine, bar), "Saved");
    assert!(engine.widgets().animation_requested());

    engine.advance(start + Duration::from_secs(3), &mut ());
    draw(&mut engine);
    assert_eq!(shown(&mut engine, bar), "");
    assert_eq!(
        engine
            .widgets()
            .get_as::<StatusBar>(bar)
            .unwrap()
            .current_message(),
        ""
    );
}

#[test]
fn a_cleared_message_stops_asking_for_ticks() {
    let (mut engine, bar) = fixture();
    let start = Instant::now();

    StatusBar::show_message(engine.widgets(), bar, "Saved", Some(Duration::from_secs(1))).unwrap();
    engine.advance(start, &mut ());
    engine.advance(start + Duration::from_secs(2), &mut ());
    engine.advance(start + Duration::from_secs(3), &mut ());

    assert!(!engine.widgets().animation_requested());
}

#[test]
fn a_new_message_restarts_the_timeout() {
    let (mut engine, bar) = fixture();
    let start = Instant::now();

    StatusBar::show_message(engine.widgets(), bar, "One", Some(Duration::from_secs(2))).unwrap();
    engine.advance(start, &mut ());
    engine.advance(start + Duration::from_millis(1500), &mut ());

    StatusBar::show_message(engine.widgets(), bar, "Two", Some(Duration::from_secs(2))).unwrap();
    engine.advance(start + Duration::from_millis(1600), &mut ());
    engine.advance(start + Duration::from_millis(3000), &mut ());

    assert_eq!(shown(&mut engine, bar), "Two");

    engine.advance(start + Duration::from_millis(4000), &mut ());
    draw(&mut engine);
    assert_eq!(shown(&mut engine, bar), "");
}

#[test]
fn a_message_that_stays_cancels_a_pending_timeout() {
    let (mut engine, bar) = fixture();
    let start = Instant::now();

    StatusBar::show_message(engine.widgets(), bar, "One", Some(Duration::from_secs(1))).unwrap();
    StatusBar::show_message(engine.widgets(), bar, "Two", None).unwrap();
    engine.advance(start, &mut ());
    engine.advance(start + Duration::from_secs(10), &mut ());

    assert_eq!(shown(&mut engine, bar), "Two");
    assert_eq!(
        engine
            .widgets()
            .get_as::<StatusBar>(bar)
            .unwrap()
            .time_left(),
        None
    );
}

#[test]
fn clear_message_clears_at_once() {
    let (mut engine, bar) = fixture();

    StatusBar::show_message(engine.widgets(), bar, "Saved", Some(Duration::from_secs(5))).unwrap();
    StatusBar::clear_message(engine.widgets(), bar).unwrap();

    assert_eq!(shown(&mut engine, bar), "");
}

#[test]
fn show_message_rejects_a_widget_that_is_not_a_status_bar() {
    let (mut engine, _) = fixture();
    let other = engine.add_widget(Text::new("x"));

    assert!(matches!(
        StatusBar::show_message(engine.widgets(), other, "x", None),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        StatusBar::show_message(engine.widgets(), 9999, "x", None),
        Err(Error::UnknownWidget { .. })
    ));
}

/// A bar and a button with a hint.
fn hover_fixture() -> (Engine<()>, HeadlessBackend, WidgetId, WidgetId) {
    let (mut engine, bar) = fixture();
    let button = engine.add_widget(Button::new("Save").at(10, 10).size(80, 30));

    StatusBar::set_hint(engine.widgets(), bar, button, "Writes the document").unwrap();

    engine.on_event(move |_, ui, event| {
        StatusBar::follow_hover(ui.widgets(), bar, event);
    });

    let mut backend = HeadlessBackend::new(size(400, 300));

    engine.widgets().draw_loop(&mut backend);
    (engine, backend, bar, button)
}

/// Moves the pointer and delivers the events it generates.
fn move_to(engine: &mut Engine<()>, backend: &mut HeadlessBackend, x: i32, y: i32) {
    engine.dispatch(
        InputEvent::MouseMove {
            position: point(x, y),
        },
        &mut (),
    );

    for _ in 0..3 {
        engine.widgets().draw_loop(backend);
        engine.run_idle(&mut ());
    }
}

#[test]
fn a_hint_shows_while_the_pointer_is_over_the_widget() {
    let (mut engine, mut backend, bar, _) = hover_fixture();

    move_to(&mut engine, &mut backend, 50, 25);
    assert_eq!(shown(&mut engine, bar), "Writes the document");

    move_to(&mut engine, &mut backend, 300, 150);
    assert_eq!(shown(&mut engine, bar), "");
}

#[test]
fn a_hint_hides_the_message_and_then_gives_it_back() {
    let (mut engine, mut backend, bar, _) = hover_fixture();

    StatusBar::show_message(engine.widgets(), bar, "Saved report.txt", None).unwrap();
    move_to(&mut engine, &mut backend, 50, 25);
    assert_eq!(shown(&mut engine, bar), "Writes the document");

    move_to(&mut engine, &mut backend, 300, 150);
    assert_eq!(shown(&mut engine, bar), "Saved report.txt");
}

#[test]
fn a_widget_without_a_hint_changes_nothing() {
    let (mut engine, bar) = fixture();
    let button = engine.add_widget(Button::new("Open").at(10, 10).size(80, 30));
    let entered = Event::PointerEntered { id: button };

    assert!(!StatusBar::follow_hover(engine.widgets(), bar, &entered));
    assert_eq!(shown(&mut engine, bar), "");
}

#[test]
fn an_action_hint_is_the_actions_status_text() {
    let (mut engine, bar) = fixture();
    let button = engine.add_widget(Button::new("Save").at(10, 10).size(80, 30));
    let action = Action::new("Save").status_text("Writes the document to disk");

    StatusBar::set_action_hint(engine.widgets(), bar, button, &action).unwrap();

    assert!(StatusBar::follow_hover(
        engine.widgets(),
        bar,
        &Event::PointerEntered { id: button }
    ));
    assert_eq!(shown(&mut engine, bar), "Writes the document to disk");

    assert!(StatusBar::follow_hover(
        engine.widgets(),
        bar,
        &Event::PointerExited { id: button }
    ));
    assert_eq!(shown(&mut engine, bar), "");
}

#[test]
fn an_empty_hint_removes_the_hint() {
    let (mut engine, bar) = fixture();
    let button = engine.add_widget(Button::new("Save"));

    StatusBar::set_hint(engine.widgets(), bar, button, "Writes").unwrap();
    StatusBar::set_hint(engine.widgets(), bar, button, "").unwrap();

    assert!(!StatusBar::follow_hover(
        engine.widgets(),
        bar,
        &Event::PointerEntered { id: button }
    ));
}

#[test]
fn fields_can_be_added_changed_and_removed() {
    let (mut engine, bar) = fixture();
    let utf = StatusBar::add_field(engine.widgets(), bar, "UTF-8", 70).unwrap();

    let fields = engine.widgets().get_as::<StatusBar>(bar).unwrap().fields();

    assert_eq!(fields.len(), 2);
    assert_eq!(fields[1], utf);
    assert_eq!(text_of(&mut engine, utf), "UTF-8");

    StatusBar::set_field_text(engine.widgets(), bar, 0, "Ln 13, Col 1").unwrap();
    assert_eq!(text_of(&mut engine, fields[0]), "Ln 13, Col 1");

    let removed = StatusBar::remove_field(engine.widgets(), bar, 0).unwrap();

    assert_eq!(removed, fields[0]);
    assert_eq!(
        engine.widgets().get_as::<StatusBar>(bar).unwrap().fields(),
        vec![utf]
    );
}

#[test]
fn a_field_that_does_not_exist_is_an_error() {
    let (mut engine, bar) = fixture();

    assert!(matches!(
        StatusBar::remove_field(engine.widgets(), bar, 5),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        StatusBar::set_field_text(engine.widgets(), bar, 5, "x"),
        Err(Error::Composite { .. })
    ));
}

#[test]
fn a_field_can_be_widened_to_fill_the_bar() {
    let (mut engine, bar) = fixture();
    let field = parts(&mut engine, bar).fields[0];

    // The one field takes the whole bar inside the border, so it starts at the left.
    StatusBar::set_field_width(engine.widgets(), bar, 0, 398).unwrap();

    assert_eq!(
        engine
            .widgets()
            .get_as::<StatusBar>(bar)
            .unwrap()
            .field_widths(),
        &[398]
    );
    assert_eq!(
        engine.widgets().get(field).unwrap().get_origin(),
        point(1 + 1 + 11, 1)
    );
    assert!(matches!(
        StatusBar::set_field_width(engine.widgets(), bar, 3, 10),
        Err(Error::Composite { .. })
    ));
}

#[test]
fn the_message_fills_the_space_the_fields_leave() {
    let (mut engine, bar) = fixture();
    let found = parts(&mut engine, bar);
    let (message_at, message_size) = {
        let message = engine.widgets().get(found.message).unwrap();

        (message.get_origin(), message.get_size())
    };
    let field_at = engine.widgets().get(found.fields[0]).unwrap().get_origin();

    // 400 wide, one border each side, a 110-pixel field.
    assert_eq!(message_at, point(8, 1));
    assert_eq!(message_size, size(400 - 110 - 1 - 7 - 2, 22));
    assert_eq!(field_at, point(400 - 1 - 110 + 1 + 11, 1));
}

#[test]
fn the_bar_paints_a_border_and_a_divider_before_each_field() {
    let (mut engine, bar) = fixture();
    let mut p = RecordingPainter::default();

    engine.widgets().get(bar).unwrap().paint(&mut p);

    let divider = 400 - 1 - 110;

    assert!(
        p.calls.iter().any(|call| matches!(call,
            PaintCall::Line(from, to, color)
                if from.x == divider && to.x == divider && *color == Color::BLACK)),
        "no divider at {divider}: {:?}",
        p.calls
    );
    assert!(
        p.calls
            .iter()
            .any(|call| matches!(call, PaintCall::Fill(c) if *c == Color::WHITE))
    );
    assert!(
        p.calls
            .iter()
            .any(|call| matches!(call, PaintCall::Rect(r, c)
                if *r == Rect::new(0, 0, 400, 24) && *c == Color::BLACK))
    );
}

#[test]
fn parts_can_be_restyled() {
    let (mut engine, bar) = fixture();
    let found = parts(&mut engine, bar);

    engine
        .widgets()
        .get_as_mut::<Text>(found.message)
        .unwrap()
        .set_font_color(Color::RGB(200, 0, 0));

    assert_eq!(
        engine
            .widgets()
            .get_as::<Text>(found.message)
            .unwrap()
            .get_font_color(),
        Color::RGB(200, 0, 0)
    );
}
