// Keyboard-only focus ring tests (issue #465): the outline shows after keyboard navigation, hides
// after a click, and follows the `FocusRing` setting; text widgets always show it.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::event::{EngineEvent, Event, EventMask};
use pushrod::focus::FocusRing;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};

/// A focusable 20x20 widget that can accept text and has a mnemonic.
struct Probe {
    core: WidgetCore,
    text: bool,
    mnemonic: Option<char>,
}

impl Widget for Probe {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn accepts_text_input(&self) -> bool {
        self.text
    }

    fn mnemonic(&self) -> Option<char> {
        self.mnemonic
    }
}

/// A root with two focusable probes at x = 0 and x = 30.
fn form(text_second: bool) -> (WidgetCache, WidgetId, WidgetId) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(300, 100))));

    let mut ids = Vec::new();

    for (x, text, mnemonic) in [(0, false, None), (30, text_second, Some('b'))] {
        let mut core = WidgetCore::new(point(x, 0), size(20, 20));

        core.set_event_mask(EventMask::ALL);

        let id = cache.add_child(
            0,
            Box::new(Probe {
                core,
                text,
                mnemonic,
            }),
        );

        cache.get_mut(id).unwrap().set_behavior(Behavior::FOCUSABLE);
        ids.push(id);
    }

    (cache, ids[0], ids[1])
}

fn click(cache: &mut WidgetCache, x: i32) {
    cache.handle_event(InputEvent::MouseDown {
        position: point(x, 5),
        button: MouseButton::Left,
        clicks: 1,
    });
    cache.handle_event(InputEvent::MouseUp {
        position: point(x, 5),
        button: MouseButton::Left,
        clicks: 1,
    });
}

fn press(cache: &mut WidgetCache, key: Key, modifiers: Modifiers) {
    cache.handle_event(InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    });
}

/// The number of dotted outline edges the state overlay draws for a widget: 4 with an outline,
/// 0 without.
fn outline_edges(cache: &WidgetCache, id: WidgetId) -> usize {
    let mut p = RecordingPainter::default();

    paint::state_overlay(&mut p, cache.get(id).unwrap());

    p.calls
        .iter()
        .filter(|c| matches!(c, PaintCall::DitherOverlay(..)))
        .count()
}

fn ring_events(cache: &mut WidgetCache) -> Vec<bool> {
    cache
        .take_pending_events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Engine(EngineEvent::FocusRingVisibilityChanged { visible }) => Some(visible),
            _ => None,
        })
        .collect()
}

#[test]
fn clicking_focuses_without_an_outline() {
    let (mut cache, a, _) = form(false);

    click(&mut cache, 5);

    assert_eq!(cache.focused(), Some(a));
    assert!(cache.get(a).unwrap().state().contains(VisualState::FOCUSED));
    assert_eq!(outline_edges(&cache, a), 0);
    assert!(!cache.focus_ring_visible());
}

#[test]
fn tab_shows_the_outline_and_a_click_hides_it_again() {
    let (mut cache, a, b) = form(false);

    click(&mut cache, 5);
    press(&mut cache, Key::Tab, Modifiers::empty());

    assert_eq!(cache.focused(), Some(b));
    assert_eq!(outline_edges(&cache, b), 4);

    click(&mut cache, 5);

    assert_eq!(cache.focused(), Some(a));
    assert_eq!(outline_edges(&cache, a), 0);
    assert_eq!(outline_edges(&cache, b), 0);
}

#[test]
fn clicking_the_focused_widget_hides_its_outline() {
    let (mut cache, a, _) = form(false);

    click(&mut cache, 5);
    press(&mut cache, Key::Tab, Modifiers::SHIFT);
    press(&mut cache, Key::Tab, Modifiers::empty());
    assert_eq!(outline_edges(&cache, a), 4);

    click(&mut cache, 5);
    assert_eq!(outline_edges(&cache, a), 0);
}

#[test]
fn clicking_a_non_focusable_area_keeps_the_outline() {
    let (mut cache, a, _) = form(false);

    press(&mut cache, Key::Tab, Modifiers::empty());
    assert_eq!(cache.focused(), Some(a));
    assert_eq!(outline_edges(&cache, a), 4);

    click(&mut cache, 100);

    assert_eq!(cache.focused(), Some(a));
    assert_eq!(outline_edges(&cache, a), 4);
    assert!(cache.focus_ring_visible());
}

#[test]
fn a_mnemonic_shows_the_outline() {
    let (mut cache, a, _) = form(false);

    click(&mut cache, 5);
    assert_eq!(outline_edges(&cache, a), 0);

    // The mnemonic activates its widget without moving focus, but it is keyboard navigation.
    press(&mut cache, Key::Char('b'), Modifiers::empty());

    assert_eq!(cache.focused(), Some(a));
    assert!(cache.focus_ring_visible());
    assert_eq!(outline_edges(&cache, a), 4);
}

#[test]
fn return_does_not_move_focus_so_it_leaves_the_outline_hidden() {
    let (mut cache, a, _) = form(false);

    cache
        .get_mut(a)
        .unwrap()
        .set_behavior(Behavior::FOCUSABLE | Behavior::DEFAULT_ACTION);
    click(&mut cache, 5);
    press(&mut cache, Key::Return, Modifiers::empty());

    assert_eq!(outline_edges(&cache, a), 0);
}

#[test]
fn text_widgets_always_keep_their_focus_state() {
    let (mut cache, _, b) = form(true);

    click(&mut cache, 35);

    assert_eq!(cache.focused(), Some(b));
    assert!(
        !cache
            .get(b)
            .unwrap()
            .state()
            .contains(VisualState::FOCUS_HIDDEN)
    );
    assert_eq!(outline_edges(&cache, b), 4);
}

#[test]
fn always_shows_the_outline_after_a_click() {
    let (mut cache, a, _) = form(false);

    cache.set_focus_ring(FocusRing::Always);
    click(&mut cache, 5);

    assert_eq!(cache.focus_ring(), FocusRing::Always);
    assert_eq!(outline_edges(&cache, a), 4);
}

#[test]
fn never_hides_the_outline_after_keyboard_navigation() {
    let (mut cache, _, b) = form(false);

    cache.set_focus_ring(FocusRing::Never);
    press(&mut cache, Key::Tab, Modifiers::empty());
    press(&mut cache, Key::Tab, Modifiers::empty());

    assert_eq!(cache.focused(), Some(b));
    assert_eq!(outline_edges(&cache, b), 0);
}

#[test]
fn never_still_shows_a_text_widget() {
    let (mut cache, _, b) = form(true);

    cache.set_focus_ring(FocusRing::Never);
    click(&mut cache, 35);

    assert_eq!(outline_edges(&cache, b), 4);
}

#[test]
fn changing_the_setting_updates_the_focused_widget() {
    let (mut cache, a, _) = form(false);

    click(&mut cache, 5);
    assert_eq!(outline_edges(&cache, a), 0);

    cache.set_focus_ring(FocusRing::Always);
    assert_eq!(outline_edges(&cache, a), 4);

    cache.set_focus_ring(FocusRing::Keyboard);
    assert_eq!(outline_edges(&cache, a), 0);
}

#[test]
fn visibility_changes_queue_an_engine_event() {
    let (mut cache, _, _) = form(false);

    cache.take_pending_events();
    click(&mut cache, 5);
    assert!(ring_events(&mut cache).is_empty());

    press(&mut cache, Key::Tab, Modifiers::empty());
    assert_eq!(ring_events(&mut cache), [true]);

    // Another Tab changes nothing.
    press(&mut cache, Key::Tab, Modifiers::empty());
    assert!(ring_events(&mut cache).is_empty());

    click(&mut cache, 5);
    assert_eq!(ring_events(&mut cache), [false]);

    cache.set_focus_ring(FocusRing::Always);
    assert_eq!(ring_events(&mut cache), [true]);
}
