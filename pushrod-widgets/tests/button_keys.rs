//! Space and Return activate the focused button (added with issue #424).

use pushrod::cache::WidgetCache;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_widgets::prelude::*;

/// Presses a key and returns the clicks, toggles, and activations the application hears.
fn press(cache: &mut WidgetCache, key: Key, modifiers: Modifiers, repeat: bool) -> Vec<Event> {
    cache
        .handle_event(InputEvent::KeyDown {
            key,
            modifiers,
            repeat,
        })
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                Event::Clicked { .. } | Event::Toggled { .. } | Event::Activated { .. }
            )
        })
        .collect()
}

/// Presses a key with no modifiers.
fn tap(cache: &mut WidgetCache, key: Key) -> Vec<Event> {
    press(cache, key, Modifiers::empty(), false)
}

/// Adds a focusable widget to the root.
fn add(cache: &mut WidgetCache, mut widget: impl Widget + 'static) -> WidgetId {
    widget.set_behavior(widget.behavior() | Behavior::FOCUSABLE);
    cache.add_child(0, Box::new(widget))
}

/// A form with a default button, a cancel button, and a toggle button.
fn form() -> (WidgetCache, [WidgetId; 3]) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(300, 100))));

    let ok = add(&mut cache, Button::new("OK").default_action());
    let cancel = add(&mut cache, Button::new("Cancel").cancel_action());
    let bold = add(&mut cache, Button::new("Bold").toggle());

    (cache, [ok, cancel, bold])
}

/// Returns whether the events hold a click from a widget.
fn clicked(events: &[Event], widget: WidgetId) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::Clicked { id, .. } if *id == widget))
}

#[test]
fn space_and_return_toggle_the_focused_toggle_button() {
    let (mut cache, [_, _, bold]) = form();

    assert!(cache.set_focus(bold));

    for (key, checked) in [
        (Key::Char(' '), true),
        (Key::Return, false),
        (Key::KpEnter, true),
    ] {
        let events = tap(&mut cache, key);

        // Only the toggle: the default button must not be pressed too.
        assert!(
            matches!(events[..], [Event::Toggled { id, checked: c }] if id == bold && c == checked),
            "{events:?}"
        );
    }
}

#[test]
fn return_on_a_focused_cancel_button_presses_it_and_not_the_default() {
    let (mut cache, [ok, cancel, _]) = form();

    assert!(cache.set_focus(cancel));

    let events = tap(&mut cache, Key::Return);

    assert!(clicked(&events, cancel));
    assert!(!clicked(&events, ok));
}

#[test]
fn return_on_the_focused_default_button_activates_it_once() {
    let (mut cache, [ok, _, _]) = form();

    assert!(cache.set_focus(ok));

    let events = tap(&mut cache, Key::Return);

    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Activated { id } if *id == ok))
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Clicked { .. }))
            .count(),
        1
    );
    assert!(clicked(&tap(&mut cache, Key::Char(' ')), ok));
}

#[test]
fn return_with_no_button_focused_still_presses_the_default() {
    let (mut cache, [ok, _, _]) = form();

    assert!(clicked(&tap(&mut cache, Key::Return), ok));
    assert!(tap(&mut cache, Key::Char(' ')).is_empty());
}

#[test]
fn repeats_and_command_keys_do_not_activate() {
    let (mut cache, [_, _, bold]) = form();

    assert!(cache.set_focus(bold));
    assert!(press(&mut cache, Key::Char(' '), Modifiers::empty(), true).is_empty());
    assert!(press(&mut cache, Key::Char(' '), Modifiers::CTRL, false).is_empty());
    assert!(press(&mut cache, Key::Return, Modifiers::CTRL, false).is_empty());
}

#[test]
fn image_and_glyph_buttons_activate_too() {
    let (mut cache, _) = form();
    let image = add(&mut cache, ImageButton::new("open.png", "Open"));
    let glyph = add(&mut cache, GlyphButton::new('+'));

    for id in [image, glyph] {
        assert!(cache.set_focus(id));

        for key in [Key::Char(' '), Key::Return] {
            let events = tap(&mut cache, key);

            assert!(clicked(&events, id));
            assert_eq!(events.len(), 1);
        }
    }
}
