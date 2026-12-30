// Toast Notification Tests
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

//! Tests that drive toasts through a headless engine, frame by frame, with a clock the test sets.

use std::time::{Duration, Instant};

use pushrod::accessibility::Role;
use pushrod::action::{Action, ActionId, Shortcut};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::desktop::notify::Notification;
use pushrod::engine::Engine;
use pushrod::event::EventTarget;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{VisualState, WidgetId};
use pushrod_extra_widgets::toasts::{
    Toast, ToastCallbacks, ToastCloseReason, ToastCorner, ToastHost, ToastId, ToastUi,
};
use pushrod_widgets::text_field::TextField;

/// The × and the action of the newest toast, in the window [`Fixture::new`] makes.
const CLOSE: (i32, i32) = (396, 180);
const ACTION: (i32, i32) = (357, 180);

/// The text of the newest toast, and a point on none.
const MESSAGE: (i32, i32) = (200, 180);
const ELSEWHERE: (i32, i32) = (40, 90);

/// What the callbacks saw.
#[derive(Default)]
struct Seen {
    ids: Vec<Option<ToastId>>,
    shown: Vec<ToastId>,
    closed: Vec<(ToastId, ToastCloseReason)>,
    undone: u32,
}

/// Asks the fixture's window to show a toast.
struct Show(Toast);

/// A 420 by 220 window, as in the mockup, with a text field, an Undo action, and a host.
struct Fixture {
    engine: Engine<Seen>,
    backend: HeadlessBackend,
    seen: Seen,
    now: Instant,
    host: WidgetId,
    field: WidgetId,
    undo: ActionId,
}

impl Fixture {
    fn new() -> Self {
        Self::with(ToastHost::new())
    }

    fn with(host: ToastHost) -> Self {
        let mut engine: Engine<Seen> = Engine::new(size(420, 220), 30);
        let field = engine.add_widget(TextField::new().at(10, 10).size(120, 24));
        let host = engine.add_widget(host);
        let undo = engine.add_action(Action::new("_Undo"));

        engine.install_toasts(host);
        engine.on_action(undo, |seen, _| seen.undone += 1);
        engine.on_toast_shown(|seen, _, id| seen.shown.push(id));
        engine.on_toast_closed(|seen, _, id, reason| seen.closed.push((id, reason)));
        engine.on_custom::<Show, _>(|seen, ui, _, show| {
            let id = ui.toast(show.0.clone());

            seen.ids.push(id);
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(420, 220)),
            seen: Seen::default(),
            now: Instant::now(),
            host,
            field,
            undo,
        };

        fixture.wait(0);
        fixture
    }

    /// Shows a toast from a callback, and lets it finish sliding in.
    fn show(&mut self, toast: impl Into<Toast>) -> ToastId {
        self.start(toast);
        // The first frame starts the toast's time.
        self.wait(0);
        self.wait(200);
        self.seen.ids.last().copied().flatten().expect("a toast")
    }

    /// Shows a toast from a callback, without waiting for it.
    fn start(&mut self, toast: impl Into<Toast>) {
        self.engine
            .sender()
            .post(EventTarget::ApplicationOnly, Show(toast.into()));
        self.engine.run_idle(&mut self.seen);
    }

    /// Draws a frame `millis` after the last one.
    fn wait(&mut self, millis: u64) {
        self.now += Duration::from_millis(millis);
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(self.now, &mut self.seen);
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.run_idle(&mut self.seen);
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.seen);
        self.wait(10);
    }

    fn point_at(&mut self, (x, y): (i32, i32)) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    fn click(&mut self, (x, y): (i32, i32)) {
        let position = point(x, y);
        let button = MouseButton::Left;

        self.point_at((x, y));
        self.send(InputEvent::MouseDown {
            position,
            button,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button,
            clicks: 1,
        });
    }

    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// The bounds and text of each toast on screen, from the top down.
    fn on_screen(&mut self) -> Vec<(Rect, String)> {
        let cache = self.engine.widgets();
        let mut found: Vec<(Rect, String)> = cache
            .parts(self.host)
            .into_iter()
            .filter(|(_, card)| !cache.get(*card).unwrap().is_hidden())
            .map(|(_, card)| {
                let origin = cache.absolute_origin(card);
                let bounds = cache.get(card).unwrap().get_size();
                let message = cache.part(card, "message").unwrap();

                (
                    Rect::new(origin.x, origin.y, bounds.w, bounds.h),
                    cache.get(message).unwrap().accessibility().name,
                )
            })
            .collect();

        found.sort_by_key(|(rect, _)| rect.y);
        found
    }

    fn texts(&mut self) -> Vec<String> {
        self.on_screen().into_iter().map(|(_, text)| text).collect()
    }

    fn focused_name(&mut self) -> Option<String> {
        let cache = self.engine.widgets();
        let focused = cache.focused()?;

        Some(cache.get(focused)?.accessibility().name)
    }
}

#[test]
fn a_toast_appears_in_the_corner_and_closes_after_five_seconds() {
    let mut f = Fixture::new();
    let id = f.show("Saved contacts.prsc");

    assert_eq!(
        f.on_screen(),
        [(
            Rect::new(120, 160, 290, 40),
            "Saved contacts.prsc".to_string()
        )]
    );
    assert_eq!(f.seen.shown, [id]);
    f.wait(4_700);
    assert_eq!(f.texts().len(), 1);
    f.wait(200);
    assert!(f.texts().is_empty());
    assert_eq!(f.seen.closed, [(id, ToastCloseReason::Timeout)]);
}

#[test]
fn a_toast_with_an_action_stays_ten_seconds_and_a_timeout_can_be_set() {
    let mut f = Fixture::new();

    f.show(Toast::new("Contact deleted").action(f.undo));
    f.wait(9_700);
    assert_eq!(f.texts().len(), 1);
    f.wait(200);
    assert!(f.texts().is_empty());

    f.show(Toast::new("Quick").timeout(Duration::from_millis(500)));
    f.wait(400);
    assert!(f.texts().is_empty());
}

#[test]
fn choosing_the_action_runs_it_once_and_closes_the_toast() {
    let mut f = Fixture::new();

    // A second install changes nothing, so the action still runs once.
    let first = f.engine.install_toasts(f.host);

    assert_eq!(f.engine.install_toasts(f.host), first);

    let id = f.show(Toast::new("Contact deleted").action(f.undo));

    f.click(ACTION);
    assert_eq!(f.seen.undone, 1);
    assert_eq!(f.seen.closed, [(id, ToastCloseReason::Action)]);
    assert!(f.texts().is_empty());
}

#[test]
fn an_action_s_mnemonic_chooses_it_only_while_the_toast_shows() {
    let mut f = Fixture::new();

    f.show(Toast::new("Contact deleted").action(f.undo));
    f.key(Key::Char('u'));
    assert_eq!(f.seen.undone, 1);
    f.key(Key::Char('u'));
    assert_eq!(f.seen.undone, 1);
}

#[test]
fn an_unknown_action_is_left_out() {
    let mut f = Fixture::new();

    f.show(Toast::new("Contact deleted").action(ActionId(999)));

    let cache = f.engine.widgets();
    let card = cache.part(f.host, "toast:0").unwrap();
    let action = cache.part(card, "action").unwrap();

    assert!(cache.get(action).unwrap().is_hidden());
}

#[test]
fn a_disabled_action_is_left_out() {
    let mut f = Fixture::new();

    f.engine.set_action_enabled(f.undo, false);

    let id = f.show(Toast::new("Contact deleted").action(f.undo));

    // Where the action would be, a click does nothing, and the toast stays.
    f.click(ACTION);
    assert_eq!(f.texts(), ["Contact deleted"]);
    f.click(CLOSE);
    assert_eq!(f.seen.closed, [(id, ToastCloseReason::Dismissed)]);
    assert_eq!(f.seen.undone, 0);
}

#[test]
fn an_action_disabled_while_its_toast_shows_goes_away() {
    let mut f = Fixture::new();
    let id = f.show(Toast::new("Contact deleted").action(f.undo));

    f.key(Key::F(8));
    assert_eq!(f.focused_name().as_deref(), Some("Undo"));
    f.engine.set_action_enabled(f.undo, false);
    f.wait(0);
    assert_eq!(f.focused_name().as_deref(), Some("Close"));

    f.click(ACTION);
    f.key(Key::Char('u'));
    assert_eq!(f.texts(), ["Contact deleted"]);
    f.click(CLOSE);
    assert_eq!(f.seen.closed, [(id, ToastCloseReason::Dismissed)]);
    assert_eq!(f.seen.undone, 0);
}

#[test]
fn the_close_button_dismisses() {
    let mut f = Fixture::new();
    let id = f.show("Saved");

    f.click(CLOSE);
    assert_eq!(f.seen.closed, [(id, ToastCloseReason::Dismissed)]);
    assert!(f.texts().is_empty());
}

#[test]
fn clicking_a_toast_gives_the_focus_back_to_the_field() {
    let mut f = Fixture::new();
    let field = f.field;

    f.engine.widgets().set_focus(field);
    f.wait(0);
    f.show("Saved");
    f.click(CLOSE);
    assert_eq!(f.engine.widgets().focused(), Some(field));
}

#[test]
fn hovering_pauses_the_timeout_over_every_part() {
    for place in [MESSAGE, CLOSE, ACTION, (122, 162)] {
        let mut f = Fixture::new();

        f.show(Toast::new("Contact deleted").action(f.undo));
        f.point_at(place);
        f.wait(60_000);
        f.wait(60_000);
        assert_eq!(f.texts().len(), 1, "{place:?}");

        // The time goes on from where it stood.
        f.point_at(ELSEWHERE);
        f.wait(0);
        f.wait(9_000);
        assert_eq!(f.texts().len(), 1, "{place:?}");
        f.wait(1_000);
        assert!(f.texts().is_empty(), "{place:?}");
    }
}

#[test]
fn a_toast_pushed_from_under_a_resting_pointer_goes_on() {
    let mut f = Fixture::new();
    let first = f.show("One");

    f.point_at(MESSAGE);
    f.wait(60_000);
    assert_eq!(f.texts(), ["One"]);

    // "Two" pushes "One" up, and the mouse doesn't move.
    f.show(Toast::new("Two").timeout(Duration::from_secs(60)));
    f.wait(4_000);
    assert_eq!(f.texts(), ["One", "Two"]);
    f.wait(1_000);
    assert_eq!(f.texts(), ["Two"]);
    assert_eq!(f.seen.closed, [(first, ToastCloseReason::Timeout)]);
}

#[test]
fn a_toast_that_comes_back_under_a_resting_pointer_is_paused_again() {
    let mut f = Fixture::new();

    f.show("One");
    f.point_at(MESSAGE);
    f.show(Toast::new("Two").timeout(Duration::from_secs(1)));
    f.wait(1_000);
    assert_eq!(f.texts(), ["One"]);
    f.wait(60_000);
    f.wait(60_000);
    assert_eq!(f.texts(), ["One"]);
}

#[test]
fn toasts_stack_with_the_newest_at_the_bottom_and_the_oldest_leaves_first() {
    let mut f = Fixture::new();
    let first = f.show("One");

    f.show("Two");
    f.show("Three");
    assert_eq!(f.texts(), ["One", "Two", "Three"]);
    assert_eq!(
        f.on_screen().iter().map(|(r, _)| r.y).collect::<Vec<_>>(),
        [64, 112, 160]
    );

    f.show("Four");
    assert_eq!(f.texts(), ["Two", "Three", "Four"]);
    assert_eq!(f.seen.closed, [(first, ToastCloseReason::Replaced)]);

    // The rest time out in order, and the widgets are used again.
    f.wait(4_500);
    assert_eq!(f.texts(), ["Three", "Four"]);

    for _ in 0..10 {
        f.show("Again");
    }

    assert_eq!(f.engine.widgets().parts(f.host).len(), 4);
}

#[test]
fn several_toasts_from_one_callback_all_show() {
    let mut f = Fixture::with(ToastHost::new().max(2));

    f.start("One");
    f.start("Two");
    f.start("Three");
    f.wait(0);
    assert_eq!(f.texts(), ["Two", "Three"]);
    assert_eq!(f.seen.shown.len(), 3);
}

#[test]
fn the_corner_can_be_chosen() {
    let mut f = Fixture::with(ToastHost::new().corner(ToastCorner::TopLeft));

    f.show("One");
    f.show("Two");
    assert_eq!(
        f.on_screen(),
        [
            (Rect::new(10, 20, 290, 40), "One".to_string()),
            (Rect::new(10, 68, 290, 40), "Two".to_string()),
        ]
    );
}

#[test]
fn toasts_follow_the_window_s_size() {
    let mut f = Fixture::new();

    f.show("Saved");
    f.engine
        .dispatch(InputEvent::Resized(size(600, 400)), &mut f.seen);
    f.wait(10);
    assert_eq!(f.on_screen()[0].0, Rect::new(300, 340, 290, 40));
}

#[test]
fn a_toast_slides_in_from_the_side() {
    let mut f = Fixture::new();

    f.start("Saved");
    f.wait(0);

    let start = f.on_screen()[0].0.x;

    f.wait(60);

    let middle = f.on_screen()[0].0.x;

    f.wait(200);
    assert_eq!(start, 420);
    assert!((121..420).contains(&middle), "{middle}");
    assert_eq!(f.on_screen()[0].0.x, 120);
}

#[test]
fn with_reduced_motion_a_toast_appears_in_place() {
    let mut f = Fixture::new();

    f.engine.set_reduced_motion(true);
    f.start("Saved");
    assert_eq!(f.on_screen()[0].0.x, 120);
}

#[test]
fn f8_moves_to_the_newest_toast_and_escape_closes_it_and_goes_back() {
    let mut f = Fixture::new();
    let field = f.field;

    f.engine.widgets().set_focus(field);
    f.wait(0);
    f.key(Key::F(8));
    assert_eq!(f.engine.widgets().focused(), Some(field));

    f.show("Saved");

    let id = f.show(Toast::new("Contact deleted").action(f.undo));

    f.key(Key::F(8));
    assert_eq!(f.focused_name().as_deref(), Some("Undo"));

    // The focus shows, and stops the time.
    let cache = f.engine.widgets();
    let focused = cache.focused().unwrap();

    assert!(
        !cache
            .get(focused)
            .unwrap()
            .state()
            .contains(VisualState::FOCUS_HIDDEN)
    );
    f.wait(60_000);
    assert_eq!(f.texts(), ["Contact deleted"]);

    f.key(Key::Tab);
    assert_eq!(f.focused_name().as_deref(), Some("Close"));
    f.key(Key::Escape);
    assert_eq!(
        f.seen.closed.last(),
        Some(&(id, ToastCloseReason::Dismissed))
    );
    assert_eq!(f.engine.widgets().focused(), Some(field));
}

#[test]
fn space_and_return_choose_the_focused_button() {
    for key in [Key::Return, Key::Char(' ')] {
        let mut f = Fixture::new();

        f.show(Toast::new("Contact deleted").action(f.undo));
        f.key(Key::F(8));
        f.key(key);
        assert_eq!(f.seen.undone, 1);
        assert_eq!(f.engine.widgets().focused(), None);
    }
}

#[test]
fn a_toast_without_an_action_focuses_its_close_button() {
    let mut f =
        Fixture::with(ToastHost::new().shortcut(Shortcut::new(Key::F(9), Modifiers::empty())));

    f.show("Saved");
    f.key(Key::F(8));
    assert_eq!(f.engine.widgets().focused(), None);
    f.key(Key::F(9));
    assert_eq!(f.focused_name().as_deref(), Some("Close"));
}

#[test]
fn a_screen_reader_announces_the_text() {
    let mut f = Fixture::new();

    f.engine.set_accessibility_active(true);
    let _ = f.engine.accessibility_update();
    f.show("Saved __init__.py");

    let update = f.engine.accessibility_update().expect("an update");
    let announced: Vec<_> = update.nodes.iter().filter(|n| n.info.announced).collect();

    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].info.role, Role::Label);
    assert_eq!(announced[0].info.name, "Saved __init__.py");

    // The same text again, on another card, is a new node.
    f.show("Saved __init__.py");

    let again = f.engine.accessibility_update().expect("an update");

    assert!(
        again
            .nodes
            .iter()
            .any(|n| n.info.announced && n.id != announced[0].id)
    );
}

#[test]
fn without_a_host_there_is_no_toast() {
    let mut engine: Engine<Vec<Option<ToastId>>> = Engine::new(size(200, 100), 30);
    let mut seen = Vec::new();

    engine.on_idle(|seen, ui| seen.push(ui.toast("Saved")));
    engine.run_idle(&mut seen);
    assert_eq!(seen, [None]);
}

#[test]
fn a_notification_sent_while_the_window_is_in_front_is_a_toast() {
    let mut engine: Engine<Seen> = Engine::new(size(420, 220), 30);
    let host = engine.add_widget(ToastHost::new());
    let undo = engine.add_action(Action::new("_Undo"));

    engine.install_toasts(host);
    engine.on_toast_shown(|seen, _, id| seen.shown.push(id));
    engine.on_start(move |_, ui| {
        ui.notify(Notification::new("Sync Tool", "Sync finished").action(undo));
    });

    let seen = engine.run(&mut HeadlessBackend::new(size(420, 220)), Seen::default());

    assert_eq!(seen.shown.len(), 1, "the notification is a toast");
}
