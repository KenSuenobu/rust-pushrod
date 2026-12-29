// Switch tests: painting goes to a RecordingPainter and input through the WidgetCache, so no
// window is opened.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::{Rect, point};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Behavior, VisualState, Widget};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::prelude::Switch as PreludeSwitch;
use pushrod_widgets::switch::Switch;

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();
    widget.paint(&mut p);
    p.calls
}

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

fn key(key: Key, repeat: bool) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat,
    }
}

/// A cache with a 150x24 switch at (10, 10) under a root panel.  Its track spans x 109..159 in
/// window coordinates, so its middle is at x 134.
fn with_switch(switch: Switch) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(300, 200)));

    let id = cache.add_child(0, Box::new(switch.at(10, 10)));

    (cache, id)
}

fn toggles(events: &[Event]) -> Vec<bool> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Toggled { checked, .. } => Some(*checked),
            _ => None,
        })
        .collect()
}

fn click_at(cache: &mut WidgetCache, x: i32, y: i32) -> Vec<Event> {
    let mut events = cache.handle_event(motion(x, y));

    events.extend(cache.handle_event(down(x, y)));
    events.extend(cache.handle_event(up(x, y)));
    events
}

fn is_on(cache: &WidgetCache, id: u32) -> bool {
    cache.get_as::<Switch>(id).unwrap().is_checked()
}

#[test]
fn starts_off_and_is_focusable() {
    let switch = Switch::new("Wi-Fi");

    assert!(!switch.is_checked());
    assert!(switch.behavior().contains(Behavior::FOCUSABLE));
    assert_eq!(switch.get_text(), "Wi-Fi");
}

#[test]
fn is_exported_in_the_prelude() {
    assert!(!PreludeSwitch::new("x").is_checked());
}

#[test]
fn set_checked_mirrors_the_visual_state_and_emits_nothing() {
    let mut switch = Switch::new("Wi-Fi");

    switch.set_checked(true);
    assert!(switch.is_checked());
    assert!(switch.state().contains(VisualState::CHECKED));
    switch.set_checked(false);
    assert!(!switch.state().contains(VisualState::CHECKED));
}

#[test]
fn clicking_toggles_and_emits_toggled() {
    let (mut cache, id) = with_switch(Switch::new("Wi-Fi"));
    let events = click_at(&mut cache, 130, 20);

    assert_eq!(toggles(&events), vec![true]);
    assert!(is_on(&cache, id));

    let events = click_at(&mut cache, 130, 20);

    assert_eq!(toggles(&events), vec![false]);
    assert!(!is_on(&cache, id));
}

#[test]
fn clicking_the_label_toggles() {
    let (mut cache, id) = with_switch(Switch::new("Wi-Fi"));

    assert_eq!(toggles(&click_at(&mut cache, 20, 20)), vec![true]);
    assert!(is_on(&cache, id));
}

#[test]
fn space_toggles_when_focused_and_ignores_repeats() {
    let (mut cache, id) = with_switch(Switch::new("Wi-Fi"));

    assert!(cache.set_focus(id));

    assert_eq!(
        toggles(&cache.handle_event(key(Key::Char(' '), false))),
        vec![true]
    );
    assert!(toggles(&cache.handle_event(key(Key::Char(' '), true))).is_empty());
    assert!(is_on(&cache, id));
}

#[test]
fn dragging_past_the_middle_turns_it_on() {
    let (mut cache, id) = with_switch(Switch::new("Wi-Fi"));

    cache.handle_event(motion(115, 20));
    cache.handle_event(down(115, 20));
    cache.handle_event(motion(125, 20));
    cache.handle_event(motion(150, 20));

    // The knob follows the pointer, but nothing has changed until the release.
    assert!(!is_on(&cache, id));

    let events = cache.handle_event(up(150, 20));

    assert_eq!(toggles(&events), vec![true]);
    assert!(is_on(&cache, id));
}

#[test]
fn dragging_back_to_the_start_side_changes_nothing() {
    let (mut cache, id) = with_switch(Switch::new("Wi-Fi"));

    cache.handle_event(motion(115, 20));
    cache.handle_event(down(115, 20));
    cache.handle_event(motion(150, 20));
    cache.handle_event(motion(112, 20));

    let events = cache.handle_event(up(112, 20));

    assert!(toggles(&events).is_empty());
    assert!(!is_on(&cache, id));
}

#[test]
fn dragging_a_switch_that_is_on_to_the_left_turns_it_off() {
    let (mut cache, id) = with_switch(Switch::new("Wi-Fi").checked(true));

    cache.handle_event(motion(150, 20));
    cache.handle_event(down(150, 20));
    cache.handle_event(motion(112, 20));

    let events = cache.handle_event(up(112, 20));

    assert_eq!(toggles(&events), vec![false]);
    assert!(!is_on(&cache, id));
}

#[test]
fn releasing_outside_without_dragging_does_nothing() {
    let (mut cache, id) = with_switch(Switch::new("Wi-Fi"));

    cache.handle_event(motion(130, 20));
    cache.handle_event(down(130, 20));
    // Within the drag threshold in x, but off the widget in y.
    let events = cache.handle_event(up(131, 90));

    assert!(toggles(&events).is_empty());
    assert!(!is_on(&cache, id));
}

#[test]
fn a_disabled_switch_does_not_toggle() {
    let mut switch = Switch::new("Wi-Fi");

    switch.set_enabled(false);

    let (mut cache, id) = with_switch(switch);

    assert!(toggles(&click_at(&mut cache, 130, 20)).is_empty());
    assert!(!is_on(&cache, id));
}

#[test]
fn off_is_a_white_track_and_on_is_a_black_track() {
    let off = painted(&Switch::new("Wi-Fi"));
    let on = painted(&Switch::new("Wi-Fi").checked(true));
    let fills = |calls: &[PaintCall]| -> Vec<Color> {
        calls
            .iter()
            .filter_map(|c| match c {
                PaintCall::FillRect(rect, color) if rect.w == 50 && rect.h == 22 => Some(*color),
                _ => None,
            })
            .collect()
    };

    assert_eq!(fills(&off), vec![Color::WHITE]);
    assert_eq!(fills(&on), vec![Color::BLACK]);
}

#[test]
fn the_knob_is_at_the_left_when_off_and_the_right_when_on() {
    let knob = |calls: &[PaintCall]| -> Rect {
        calls
            .iter()
            .filter_map(|c| match c {
                PaintCall::FillRect(rect, _) if rect.w == 20 && rect.h == 18 => Some(*rect),
                _ => None,
            })
            .next()
            .unwrap()
    };

    // The track is at x 99, y 1 in a 150x24 switch.
    assert_eq!(knob(&painted(&Switch::new("Wi-Fi"))).x, 101);
    assert_eq!(knob(&painted(&Switch::new("Wi-Fi").checked(true))).x, 127);
}

#[test]
fn the_focus_outline_surrounds_the_track() {
    // The track is at x 99, y 1: two pixels of margin, clipped to the widget at the top and right.
    assert_eq!(
        Switch::new("Wi-Fi").focus_rect(),
        Some(Rect::new(97, 0, 53, 24))
    );
}
