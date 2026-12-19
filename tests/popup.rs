// Pop-up tests: the overlay layer, the stack of open pop-ups, closing on an outside press, key
// routing, and the engine events.
//
// Headless: raw input events are built by hand and given to the cache.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::Painter;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use std::cell::RefCell;
use std::rc::Rc;

/// What the probes saw, in order.
type Log = Rc<RefCell<Vec<String>>>;

/// A widget that logs the presses and keys it receives as the target.
struct Probe {
    core: WidgetCore,
    log: Log,
    stops_keys: bool,
}

impl Widget for Probe {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn is_focusable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        let id = self.get_id();

        match event {
            Event::PointerPressed { id: target, .. } if *target == id => {
                self.log.borrow_mut().push(format!("press {id}"));
            }
            Event::KeyPressed { id: target, .. } => {
                self.log.borrow_mut().push(format!("key {id} for {target}"));

                if self.stops_keys {
                    return Propagation::Stop;
                }
            }
            _ => {}
        }

        Propagation::Continue
    }
}

/// A window with a "bar" probe along the top, a pop-up under the bar, a nested pop-up inside
/// the first, and a "page" probe added last, which covers the area the pop-ups open over.
struct Fixture {
    cache: WidgetCache,
    log: Log,
    bar: WidgetId,
    menu: WidgetId,
    submenu: WidgetId,
    page: WidgetId,
}

/// Builds a probe.
fn probe(log: &Log, x: i32, y: i32, w: u32, h: u32, overlay: bool) -> Box<Probe> {
    let mut core = WidgetCore::new(point(x, y), size(w, h));

    core.set_event_mask(EventMask::ALL);

    let mut probe = Probe {
        core,
        log: log.clone(),
        stops_keys: overlay,
    };

    if overlay {
        probe.set_behavior(Behavior::OVERLAY);
        probe.set_hidden(true);
    }

    Box::new(probe)
}

impl Fixture {
    /// Builds the window.
    fn new() -> Self {
        let log = Log::default();
        let mut cache = WidgetCache::new();

        cache.add(Box::new(RootWidget::new(size(400, 300))));

        let bar = cache.add(probe(&log, 0, 0, 400, 20, false));
        // Relative to the bar: the menu hangs under it, outside its bounds.
        let menu = cache.add_child(bar, probe(&log, 10, 20, 100, 80, true));
        let submenu = cache.add_child(menu, probe(&log, 100, 30, 100, 40, true));
        let page = cache.add(probe(&log, 0, 20, 400, 280, false));

        cache.take_pending_events();

        Self {
            cache,
            log,
            bar,
            menu,
            submenu,
            page,
        }
    }

    /// Presses the left mouse button at a point in the window.
    fn press(&mut self, x: i32, y: i32) {
        self.cache.handle_event(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.cache.handle_event(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Returns and clears the probes' log.
    fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.log.borrow_mut())
    }

    /// Returns and clears the queued engine events about pop-ups.
    fn popup_events(&mut self) -> Vec<EngineEvent> {
        self.cache
            .take_pending_events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Engine(e @ EngineEvent::MenuOpened { .. })
                | Event::Engine(e @ EngineEvent::MenuClosed { .. }) => Some(e),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn an_open_popup_is_shown_and_found_above_widgets_added_after_it() {
    let mut f = Fixture::new();

    // Closed, the page is what is under the pointer.
    assert_eq!(f.cache.widget_at(20, 40), f.page);

    f.cache.open_popup(f.menu, f.bar).unwrap();

    assert!(!f.cache.get(f.menu).unwrap().is_hidden());
    assert_eq!(f.cache.widget_at(20, 40), f.menu);
    assert_eq!(f.cache.widget_at(300, 40), f.page);
    assert_eq!(
        f.popup_events(),
        vec![EngineEvent::MenuOpened {
            id: f.menu,
            owner: f.bar
        }]
    );
}

#[test]
fn a_popup_inside_a_popup_is_above_it() {
    let mut f = Fixture::new();

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.cache.open_popup(f.submenu, f.menu).unwrap();

    // (120, 60) is inside the submenu only; the submenu starts at x 110, y 50.
    assert_eq!(f.cache.widget_at(120, 60), f.submenu);
    assert_eq!(f.cache.open_popups(), vec![f.menu, f.submenu]);
    assert_eq!(f.cache.top_popup(), Some(f.submenu));
}

#[test]
fn closing_a_popup_closes_the_ones_opened_after_it_last_first() {
    let mut f = Fixture::new();

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.cache.open_popup(f.submenu, f.menu).unwrap();
    f.popup_events();

    assert!(f.cache.close_popup(f.menu));
    assert!(f.cache.get(f.menu).unwrap().is_hidden());
    assert!(f.cache.get(f.submenu).unwrap().is_hidden());
    assert!(f.cache.open_popups().is_empty());
    assert_eq!(
        f.popup_events(),
        vec![
            EngineEvent::MenuClosed { id: f.submenu },
            EngineEvent::MenuClosed { id: f.menu }
        ]
    );
    assert!(!f.cache.close_popup(f.menu));
    assert!(!f.cache.close_popups());
}

#[test]
fn closing_only_the_top_popup_leaves_the_one_beneath_open() {
    let mut f = Fixture::new();

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.cache.open_popup(f.submenu, f.menu).unwrap();

    assert!(f.cache.close_popup(f.submenu));
    assert!(f.cache.is_popup_open(f.menu));
    assert!(!f.cache.is_popup_open(f.submenu));
}

#[test]
fn a_press_outside_closes_every_popup_and_is_still_delivered() {
    let mut f = Fixture::new();

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.cache.open_popup(f.submenu, f.menu).unwrap();
    f.press(300, 200);

    assert!(f.cache.open_popups().is_empty());
    assert_eq!(f.take_log(), vec![format!("press {}", f.page)]);
}

#[test]
fn a_press_inside_a_popup_or_its_owner_leaves_it_open() {
    let mut f = Fixture::new();

    f.cache.open_popup(f.menu, f.bar).unwrap();

    f.press(20, 40);
    assert!(f.cache.is_popup_open(f.menu));

    f.press(300, 10);
    assert!(f.cache.is_popup_open(f.menu));
    assert_eq!(
        f.take_log(),
        vec![format!("press {}", f.menu), format!("press {}", f.bar)]
    );
}

#[test]
fn keys_go_to_the_top_popup_instead_of_the_focused_widget() {
    let mut f = Fixture::new();

    assert!(f.cache.set_focus(f.page));
    f.key(Key::Down);
    assert_eq!(f.take_log(), vec![format!("key {0} for {0}", f.page)]);

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.key(Key::Down);

    assert_eq!(f.take_log(), vec![format!("key {0} for {0}", f.menu)]);
    assert_eq!(f.cache.focused(), Some(f.page));

    f.cache.close_popup(f.menu);
    f.key(Key::Down);
    assert_eq!(f.take_log(), vec![format!("key {0} for {0}", f.page)]);
}

#[test]
fn opening_an_invalid_popup_is_an_error() {
    let mut f = Fixture::new();

    assert!(matches!(
        f.cache.open_popup(999, f.bar),
        Err(Error::UnknownWidget { id: 999 })
    ));
    assert!(matches!(
        f.cache.open_popup(f.menu, 999),
        Err(Error::UnknownWidget { id: 999 })
    ));
    assert!(matches!(
        f.cache.open_popup(ROOT_WIDGET_ID, f.bar),
        Err(Error::Tree { .. })
    ));

    f.cache.open_popup(f.menu, f.bar).unwrap();
    assert!(matches!(
        f.cache.open_popup(f.menu, f.bar),
        Err(Error::Tree { .. })
    ));
}

#[test]
fn removing_an_open_popup_forgets_it() {
    let mut f = Fixture::new();

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.cache.open_popup(f.submenu, f.menu).unwrap();
    f.cache.remove(f.menu).unwrap();

    assert!(f.cache.open_popups().is_empty());
    assert_eq!(f.cache.top_popup(), None);
}

#[test]
fn opening_a_modal_dialog_closes_the_popups() {
    let mut f = Fixture::new();
    let dialog = f.cache.add(Box::new(RootWidget::new(size(100, 100))));

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.cache.open_modal(dialog).unwrap();

    assert!(f.cache.open_popups().is_empty());
}

#[test]
fn a_modal_popup_blocks_outside_presses_instead_of_closing() {
    let mut f = Fixture::new();

    f.cache.open_modal_popup(f.menu, f.bar).unwrap();
    f.popup_events();
    f.take_log();

    assert_eq!(f.cache.top_modal_popup(), Some(f.menu));
    assert!(f.cache.is_inert(f.page));
    assert!(f.cache.is_inert(f.bar));
    assert!(!f.cache.is_inert(f.menu));

    // A press on the page neither closes the pop-up nor reaches the page.
    f.press(300, 200);

    assert!(f.cache.is_popup_open(f.menu));
    assert!(f.popup_events().is_empty());
    assert!(f.take_log().is_empty());

    // Inside the pop-up, presses arrive as usual.
    f.press(20, 40);

    assert_eq!(f.take_log(), vec![format!("press {}", f.menu)]);
}

#[test]
fn a_modal_popup_only_closes_explicitly_and_then_unblocks_the_window() {
    let mut f = Fixture::new();

    f.cache.open_modal_popup(f.menu, f.bar).unwrap();
    f.popup_events();

    assert!(f.cache.close_popup(f.menu));
    assert_eq!(
        f.popup_events(),
        vec![EngineEvent::MenuClosed { id: f.menu }]
    );
    assert_eq!(f.cache.top_modal_popup(), None);
    assert!(!f.cache.is_inert(f.page));
}

#[test]
fn a_modeless_popup_leaves_the_window_responsive() {
    let mut f = Fixture::new();

    f.cache.open_popup(f.menu, f.bar).unwrap();

    assert_eq!(f.cache.top_modal_popup(), None);
    assert!(!f.cache.is_inert(f.page));
}

#[test]
fn a_modal_popup_keeps_the_focus_inside_it() {
    let mut f = Fixture::new();

    f.cache.open_modal_popup(f.menu, f.bar).unwrap();

    assert!(!f.cache.set_focus(f.page));
    assert!(f.cache.set_focus(f.menu));
    assert_eq!(f.cache.focused(), Some(f.menu));
}

#[test]
fn keys_go_to_the_focused_widget_when_it_is_inside_the_top_popup() {
    let mut f = Fixture::new();
    // A plain (non-overlay) probe inside the menu, like a text field inside a popover.
    let field = f
        .cache
        .add_child(f.menu, probe(&f.log, 5, 5, 50, 20, false));

    f.cache.open_popup(f.menu, f.bar).unwrap();
    assert!(f.cache.set_focus(field));
    f.take_log();

    f.key(Key::Char('a'));

    // The field receives the key first; it bubbles to the menu, which stops it.
    assert_eq!(
        f.take_log(),
        vec![
            format!("key {field} for {field}"),
            format!("key {} for {field}", f.menu),
        ]
    );
}

#[test]
fn keys_still_go_to_the_popup_when_the_focus_is_outside_it() {
    let mut f = Fixture::new();

    assert!(f.cache.set_focus(f.page));
    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.take_log();

    f.key(Key::Down);

    assert_eq!(f.take_log(), vec![format!("key {0} for {0}", f.menu)]);
}

#[test]
fn a_passive_popup_leaves_the_keys_with_the_focused_widget() {
    let mut f = Fixture::new();

    assert!(f.cache.set_focus(f.page));
    f.cache.open_passive_popup(f.menu, f.bar).unwrap();

    assert_eq!(f.cache.top_popup(), Some(f.menu));
    assert!(!f.cache.get(f.menu).unwrap().is_hidden());

    f.key(Key::Down);
    assert_eq!(f.take_log(), vec![format!("key {0} for {0}", f.page)]);

    // An outside press closes it like any other pop-up.
    f.press(300, 250);
    assert!(!f.cache.is_popup_open(f.menu));
}

#[test]
fn a_passive_popup_over_a_popup_leaves_the_keys_with_the_one_beneath() {
    let mut f = Fixture::new();

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.cache.open_passive_popup(f.submenu, f.menu).unwrap();
    f.key(Key::Down);
    assert_eq!(f.take_log(), vec![format!("key {0} for {0}", f.menu)]);

    // A normal pop-up opened over a passive one takes the keys.
    f.cache.close_popups();
    f.cache.open_passive_popup(f.menu, f.bar).unwrap();
    f.cache.open_popup(f.submenu, f.menu).unwrap();
    f.take_log();
    f.key(Key::Down);
    assert_eq!(f.take_log(), vec![format!("key {0} for {0}", f.submenu)]);
}

#[test]
fn hiding_the_owner_closes_its_popup_on_the_next_frame() {
    let mut f = Fixture::new();
    let mut backend = HeadlessBackend::new(size(400, 300));

    f.cache.open_popup(f.menu, f.bar).unwrap();
    f.cache.draw_loop(&mut backend);
    f.popup_events();

    // Still shown: nothing closes while the owner is visible.
    assert!(f.cache.is_popup_open(f.menu));

    f.cache.get_mut(f.bar).unwrap().set_hidden(true);
    f.cache.draw_loop(&mut backend);

    assert!(!f.cache.is_popup_open(f.menu));
    assert_eq!(
        f.popup_events(),
        vec![EngineEvent::MenuClosed { id: f.menu }]
    );
}
