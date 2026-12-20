// LinkLabel tests: painting goes to a RecordingPainter, input through the WidgetCache or a
// headless engine, so no window is opened.

use pushrod::accessibility::AccessAction;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::event::Event;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::pointer::PointerShape;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, Widget};
use pushrod_widgets::link_label::{LINK_COLOR, LinkLabel, VISITED_COLOR};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::prelude::LinkLabel as PreludeLinkLabel;

const URL: &str = "https://example.com/docs";

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();
    widget.paint(&mut p);
    p.calls
}

fn key(key: Key, repeat: bool) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat,
    }
}

fn click() -> Vec<InputEvent> {
    vec![
        InputEvent::MouseMove {
            position: point(80, 20),
        },
        InputEvent::MouseDown {
            position: point(80, 20),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position: point(80, 20),
            button: MouseButton::Left,
            clicks: 1,
        },
    ]
}

fn activations(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Activated { .. }))
        .count()
}

/// A cache with a link at (10, 10) under a root panel.
fn with_link(link: LinkLabel) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(300, 200)));

    let id = cache.add_child(0, Box::new(link.at(10, 10)));

    (cache, id)
}

/// Runs a headless engine over scripted input; `cancel` makes the activation callback cancel the
/// browser.  Returns the URLs opened and how many times the callback ran.
fn run(link: LinkLabel, input: Vec<InputEvent>, focus: bool, cancel: bool) -> (Vec<String>, u32) {
    let mut engine: Engine<u32> = Engine::new(size(300, 200), 60);
    let mut backend = HeadlessBackend::new(size(300, 200));
    let id = engine.add_widget(link.at(10, 10));

    if focus {
        engine.widgets().set_focus(id);
    }

    engine.on_activate(id, move |count, ui| {
        *count += 1;

        if cancel {
            ui.cancel_open_url();
        }
    });

    for event in input {
        backend.push_event(event);
    }

    let count = engine.run(&mut backend, 0);

    (backend.opened_urls.clone(), count)
}

#[test]
fn it_is_focusable_with_the_hand_pointer_and_the_prelude_exports_it() {
    let link: PreludeLinkLabel = LinkLabel::new("Learn more");

    assert!(link.behavior().contains(Behavior::FOCUSABLE));
    assert_eq!(link.pointer_shape(point(1, 1)), Some(PointerShape::Link));
}

#[test]
fn it_draws_underlined_text_in_the_link_color_and_the_visited_color_once_visited() {
    let mut link = LinkLabel::new("Learn more");
    let calls = painted(&link);

    assert!(
        calls
            .iter()
            .any(|c| matches!(c, PaintCall::Text(_, _, color) if *color == LINK_COLOR))
    );
    assert!(
        calls
            .iter()
            .any(|c| matches!(c, PaintCall::FillRect(_, color) if *color == LINK_COLOR))
    );

    link.set_visited(true);

    let calls = painted(&link);

    assert!(
        calls
            .iter()
            .any(|c| matches!(c, PaintCall::Text(_, _, color) if *color == VISITED_COLOR))
    );
}

#[test]
fn clicking_emits_activated_and_marks_it_visited() {
    let (mut cache, id) = with_link(LinkLabel::new("Learn more"));
    let mut events = Vec::new();

    for input in click() {
        events.extend(cache.handle_event(input));
    }

    assert_eq!(activations(&events), 1);
    assert!(cache.get_as::<LinkLabel>(id).unwrap().is_visited());
}

#[test]
fn tracking_can_be_turned_off() {
    let (mut cache, id) = with_link(LinkLabel::new("Learn more").track_visited(false));

    for input in click() {
        cache.handle_event(input);
    }

    assert!(!cache.get_as::<LinkLabel>(id).unwrap().is_visited());
}

#[test]
fn return_and_space_activate_when_focused_but_not_when_repeating() {
    let (mut cache, id) = with_link(LinkLabel::new("Learn more"));

    cache.set_focus(id);

    assert_eq!(activations(&cache.handle_event(key(Key::Return, false))), 1);
    assert_eq!(
        activations(&cache.handle_event(key(Key::Char(' '), false))),
        1
    );
    assert_eq!(
        activations(&cache.handle_event(key(Key::Char(' '), true))),
        0
    );
    assert_eq!(
        activations(&cache.handle_event(key(Key::Char('a'), false))),
        0
    );
}

#[test]
fn keys_do_nothing_without_focus() {
    let (mut cache, _) = with_link(LinkLabel::new("Learn more"));

    assert_eq!(activations(&cache.handle_event(key(Key::Return, false))), 0);
}

#[test]
fn a_target_opens_in_the_browser_after_the_callback_runs() {
    let (urls, count) = run(
        LinkLabel::with_target("Learn more", URL),
        click(),
        false,
        false,
    );

    assert_eq!(count, 1);
    assert_eq!(urls, vec![URL.to_string()]);
}

#[test]
fn return_opens_the_target_too() {
    let (urls, count) = run(
        LinkLabel::with_target("Learn more", URL),
        vec![key(Key::Return, false)],
        true,
        false,
    );

    assert_eq!(count, 1);
    assert_eq!(urls, vec![URL.to_string()]);
}

#[test]
fn the_callback_can_cancel_the_browser() {
    let (urls, count) = run(
        LinkLabel::with_target("Learn more", URL),
        click(),
        false,
        true,
    );

    assert_eq!(count, 1);
    assert!(urls.is_empty());
}

#[test]
fn without_a_target_it_only_emits_activated() {
    let (urls, count) = run(LinkLabel::new("Forgot password?"), click(), false, false);

    assert_eq!(count, 1);
    assert!(urls.is_empty());
}

#[test]
fn properties_read_and_write_text_target_and_visited() {
    let mut link = LinkLabel::new("Learn more");

    assert_eq!(link.target(), None);
    assert!(
        link.set_property("target", &PropertyValue::Text(URL.into()))
            .unwrap()
    );
    assert_eq!(link.target(), Some(URL));
    assert!(
        link.set_property("target", &PropertyValue::Text(String::new()))
            .unwrap()
    );
    assert_eq!(link.target(), None);
    assert!(
        link.set_property("visited", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(link.is_visited());
    assert!(
        link.set_property("text", &PropertyValue::Text("More".into()))
            .unwrap()
    );
    assert_eq!(link.get_text(), "More");
    assert!(
        link.set_property("nope", &PropertyValue::Bool(true))
            .is_err()
    );
}

#[test]
fn the_focus_outline_surrounds_the_painted_text() {
    let link = LinkLabel::new("Learn more");

    assert!(link.focus_rect().is_none());
    painted(&link);
    assert!(link.focus_rect().is_some());
}

#[test]
fn a_screen_reader_click_opens_the_target_and_runs_the_callback_once() {
    let mut engine: Engine<u32> = Engine::new(size(300, 200), 60);
    let mut backend = HeadlessBackend::new(size(300, 200));
    let id = engine.add_widget(LinkLabel::with_target("Learn more", URL).at(10, 10));

    engine.on_activate(id, |count, _ui| *count += 1);
    backend.push_event(InputEvent::AccessAction {
        id,
        action: AccessAction::Click,
    });

    let count = engine.run(&mut backend, 0);

    assert_eq!(count, 1);
    assert_eq!(backend.opened_urls, vec![URL.to_string()]);
}

#[test]
fn return_opens_the_target_when_the_link_is_the_forms_default_action() {
    let mut link = LinkLabel::with_target("Learn more", URL);

    link.set_behavior(link.behavior() | Behavior::DEFAULT_ACTION);

    let (urls, count) = run(link, vec![key(Key::Return, false)], true, false);

    assert_eq!(count, 1);
    assert_eq!(urls, vec![URL.to_string()]);
}
