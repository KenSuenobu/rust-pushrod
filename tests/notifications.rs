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

//! `Ui::notify` (#482): a toast while the window has the focus, the system's notification while
//! it doesn't, a route that forces either, and clicks on a system notification.  The system is
//! a scripted backend, so no real notification is ever sent.

use pushrod::action::{Action, ActionId, Shortcut};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::backend::{Backend, Waker};
use pushrod::color::Color;
use pushrod::desktop::notify::{Notification, NotificationId, NotificationRoute};
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EngineEventKind, EventMask};
use pushrod::geometry::{Rect, Size, size};
use pushrod::input::{InputEvent, Key, Modifiers, TextInputPurpose};
use pushrod::paint::{CachePolicy, Painter};
use pushrod::widget::WidgetId;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// The key that sends the notification: F5.
fn send_key() -> Shortcut {
    Shortcut::new(Key::F(5), Modifiers::empty())
}

/// Pressing [`send_key`].
fn press_send() -> InputEvent {
    InputEvent::KeyDown {
        key: Key::F(5),
        modifiers: Modifiers::empty(),
        repeat: false,
    }
}

/// What the scripted system was sent: each notification's ID, title, body, and buttons.
type Sent = Rc<RefCell<Vec<(NotificationId, String, String, Vec<(ActionId, String)>)>>>;

/// A headless window on a system that may send notifications, and may refuse them.
struct NotifyingBackend {
    inner: HeadlessBackend,
    available: bool,
    refuse: bool,
    sent: Sent,
}

impl NotifyingBackend {
    /// Creates a window on a system that sends notifications if `available`.
    fn new(available: bool) -> Self {
        Self {
            inner: HeadlessBackend::new(size(200, 100)),
            available,
            refuse: false,
            sent: Sent::default(),
        }
    }

    /// Queues input for the next poll of its own.
    fn script(&mut self, events: impl IntoIterator<Item = InputEvent>) {
        for event in events {
            self.inner.push_event(event);
        }

        self.inner.end_batch();
    }
}

impl Backend for NotifyingBackend {
    fn has_system_notifications(&self) -> bool {
        self.available
    }

    fn send_notification(
        &mut self,
        id: NotificationId,
        notification: &Notification,
        buttons: &[(ActionId, String)],
    ) -> Result<(), String> {
        if self.refuse {
            return Err("notifications are off".to_string());
        }

        self.sent.borrow_mut().push((
            id,
            notification.title.clone(),
            notification.body.clone(),
            buttons.to_vec(),
        ));
        Ok(())
    }

    fn set_window_visible(&mut self, visible: bool) {
        self.inner.set_window_visible(visible);
    }

    fn cache_policy(&self) -> CachePolicy {
        self.inner.cache_policy()
    }

    fn window_size(&self) -> Size {
        self.inner.window_size()
    }

    fn resize_window(&mut self, size: Size) {
        self.inner.resize_window(size);
    }

    fn set_event_mask(&mut self, mask: EventMask) {
        self.inner.set_event_mask(mask);
    }

    fn set_text_input(&mut self, active: bool, purpose: TextInputPurpose) {
        self.inner.set_text_input(active, purpose);
    }

    fn poll_events(&mut self, wait: Option<Duration>) -> Vec<InputEvent> {
        self.inner.poll_events(wait)
    }

    fn waker(&self) -> Option<Waker> {
        self.inner.waker()
    }

    fn paint_widget(&mut self, id: WidgetId, size: Size, paint: &mut dyn FnMut(&mut dyn Painter)) {
        self.inner.paint_widget(id, size, paint);
    }

    fn measure(&mut self, measure: &mut dyn FnMut(&mut dyn Painter)) {
        self.inner.measure(measure);
    }

    fn begin_frame(&mut self, clear: Color) {
        self.inner.begin_frame(clear);
    }

    fn draw_widget(&mut self, id: WidgetId, source: Rect, dest: Rect) {
        self.inner.draw_widget(id, source, dest);
    }

    fn present(&mut self) {
        self.inner.present();
    }

    fn take_notices(&mut self) -> Vec<EngineEvent> {
        self.inner.take_notices()
    }

    fn clipboard_text(&mut self) -> Option<String> {
        self.inner.clipboard_text()
    }

    fn has_clipboard_text(&mut self) -> bool {
        self.inner.has_clipboard_text()
    }

    fn set_clipboard_text(&mut self, text: &str) {
        self.inner.set_clipboard_text(text);
    }

    fn open_url(&mut self, url: &str) -> Result<(), String> {
        self.inner.open_url(url)
    }
}

/// What the application saw.
#[derive(Default)]
struct Seen {
    /// The IDs `notify` returned.
    ids: Vec<NotificationId>,
    /// The notification engine events, in order.
    events: Vec<EngineEvent>,
    /// How many times the Open action ran.
    opened: u32,
}

/// An engine that sends "Sync finished", with an Open button, each time [`send_key`] is pressed,
/// and records the toasts it shows.
fn engine() -> (Engine<Seen>, ActionId, Rc<RefCell<Vec<String>>>) {
    let mut engine: Engine<Seen> = Engine::new(size(200, 100), 30);
    let open = engine.add_action(Action::new("_Open"));
    let send = engine.add_action(Action::new("Send").shortcut(send_key()));
    let toasts = Rc::new(RefCell::new(Vec::new()));
    let shown = Rc::clone(&toasts);

    engine.on_action(open, |seen, _| seen.opened += 1);
    engine.on_notification_toast(move |_, notification| {
        shown
            .borrow_mut()
            .push(notification.toast_text().to_string());
        true
    });
    engine.on_action(send, move |seen, ui| {
        let id = ui.notify(Notification::new("Sync Tool", "Sync finished").action(open));

        seen.ids.push(id);
    });
    engine.on_engine_event_filtered(
        &[
            EngineEventKind::NotificationSent,
            EngineEventKind::NotificationActivated,
        ],
        |seen, _, event| seen.events.push(event.clone()),
    );

    (engine, open, toasts)
}

#[test]
fn with_the_window_in_front_a_notification_is_a_toast() {
    let (mut engine, _, toasts) = engine();
    let mut backend = NotifyingBackend::new(true);

    backend.script([InputEvent::FocusChanged(true), press_send()]);

    let seen = engine.run(&mut backend, Seen::default());

    assert_eq!(*toasts.borrow(), vec!["Sync finished"]);
    assert!(backend.sent.borrow().is_empty());
    assert!(seen.events.is_empty());
}

#[test]
fn with_the_window_in_the_background_the_system_shows_it_and_a_click_raises_the_window() {
    let (mut engine, open, toasts) = engine();
    let mut backend = NotifyingBackend::new(true);

    backend.script([InputEvent::FocusChanged(false), press_send()]);
    backend.script([InputEvent::NotificationActivated {
        id: NotificationId(1),
        action: None,
    }]);
    backend.script([InputEvent::NotificationActivated {
        id: NotificationId(1),
        action: Some(open),
    }]);

    let seen = engine.run(&mut backend, Seen::default());

    assert!(engine.has_system_notifications());
    assert!(toasts.borrow().is_empty());
    assert_eq!(
        *backend.sent.borrow(),
        vec![(
            NotificationId(1),
            "Sync Tool".to_string(),
            "Sync finished".to_string(),
            vec![(open, "Open".to_string())]
        )]
    );
    assert_eq!(seen.ids, vec![NotificationId(1)]);
    assert_eq!(
        seen.events,
        vec![
            EngineEvent::NotificationSent {
                id: NotificationId(1)
            },
            EngineEvent::NotificationActivated {
                id: NotificationId(1),
                action: None
            },
            EngineEvent::NotificationActivated {
                id: NotificationId(1),
                action: Some(open)
            },
        ]
    );
    assert_eq!(seen.opened, 1, "the button's action runs");
}

/// Adds an action that hides (F6) or shows (F7) the window and sends a notification at once, before
/// the backend can report the change of focus; returns its key press.
fn add_visibility_action(engine: &mut Engine<Seen>, visible: bool) -> InputEvent {
    let key = Key::F(if visible { 7 } else { 6 });
    let action = engine
        .add_action(Action::new("Visibility").shortcut(Shortcut::new(key, Modifiers::empty())));

    engine.on_action(action, move |_, ui| {
        ui.set_window_visible(visible);
        ui.notify("Still running");
    });

    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat: false,
    }
}

#[test]
fn a_notification_sent_while_hiding_the_window_goes_to_the_system() {
    let (mut engine, _, toasts) = engine();
    let mut backend = NotifyingBackend::new(true);
    let hide = add_visibility_action(&mut engine, false);

    backend.script([InputEvent::FocusChanged(true), hide]);
    engine.run(&mut backend, Seen::default());

    assert!(backend.inner.window_hidden);
    assert!(toasts.borrow().is_empty());
    assert_eq!(backend.sent.borrow().len(), 1);
}

#[test]
fn once_the_window_is_shown_again_a_notification_is_a_toast() {
    let shown_by_a_click = InputEvent::NotificationActivated {
        id: NotificationId(1),
        action: None,
    };

    for click in [false, true] {
        let (mut engine, _, toasts) = engine();
        let mut backend = NotifyingBackend::new(true);
        let hide = add_visibility_action(&mut engine, false);
        let show = add_visibility_action(&mut engine, true);

        backend.script([InputEvent::FocusChanged(true), hide]);
        backend.script(if click {
            [shown_by_a_click.clone(), press_send()]
        } else {
            [show, InputEvent::Wake]
        });
        engine.run(&mut backend, Seen::default());

        assert_eq!(toasts.borrow().len(), 1, "shown by a click: {click}");
        assert_eq!(backend.sent.borrow().len(), 1, "shown by a click: {click}");
    }
}

#[test]
fn toasts_only_keeps_notifications_in_the_window() {
    let (mut engine, _, toasts) = engine();
    let mut backend = NotifyingBackend::new(true);

    engine.set_notification_route(NotificationRoute::ToastsOnly);
    backend.script([InputEvent::FocusChanged(false), press_send()]);
    engine.run(&mut backend, Seen::default());

    assert_eq!(engine.notification_route(), NotificationRoute::ToastsOnly);
    assert_eq!(*toasts.borrow(), vec!["Sync finished"]);
    assert!(backend.sent.borrow().is_empty());
}

#[test]
fn system_only_sends_notifications_while_the_window_is_in_front() {
    let (mut engine, _, toasts) = engine();
    let mut backend = NotifyingBackend::new(true);

    engine.set_notification_route(NotificationRoute::SystemOnly);
    backend.script([InputEvent::FocusChanged(true), press_send()]);
    engine.run(&mut backend, Seen::default());

    assert!(toasts.borrow().is_empty());
    assert_eq!(backend.sent.borrow().len(), 1);
}

#[test]
fn without_system_notifications_a_notification_is_a_toast() {
    let (mut engine, _, toasts) = engine();
    let mut backend = NotifyingBackend::new(false);

    engine.set_notification_route(NotificationRoute::SystemOnly);
    backend.script([InputEvent::FocusChanged(false), press_send()]);

    let seen = engine.run(&mut backend, Seen::default());

    assert!(!engine.has_system_notifications());
    assert_eq!(*toasts.borrow(), vec!["Sync finished"]);
    assert!(seen.events.is_empty());
}

#[test]
fn a_notification_the_system_refuses_is_a_toast() {
    let (mut engine, _, toasts) = engine();
    let mut backend = NotifyingBackend::new(true);

    backend.refuse = true;
    backend.script([InputEvent::FocusChanged(false), press_send()]);

    let seen = engine.run(&mut backend, Seen::default());

    assert_eq!(*toasts.borrow(), vec!["Sync finished"]);
    assert!(seen.events.is_empty(), "nothing was sent");
}

#[test]
fn past_the_rate_limit_notifications_are_toasts() {
    let (mut engine, _, toasts) = engine();
    let mut backend = NotifyingBackend::new(true);

    for _ in 0..7 {
        backend.script([InputEvent::FocusChanged(false), press_send()]);
    }

    engine.run(&mut backend, Seen::default());

    assert_eq!(backend.sent.borrow().len(), 5);
    assert_eq!(toasts.borrow().len(), 2);
}

#[test]
fn a_disabled_action_is_left_off_the_buttons() {
    let (mut engine, open, _) = engine();
    let mut backend = NotifyingBackend::new(true);

    engine.set_action_enabled(open, false);
    backend.script([InputEvent::FocusChanged(false), press_send()]);
    engine.run(&mut backend, Seen::default());

    assert!(backend.sent.borrow()[0].3.is_empty());
}
