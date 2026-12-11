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

//! Input-method (IME) composition: routing to the focused widget, the composition engine events,
//! and the caret rectangle handed to the backend.  Sample text is fictional.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::backend::{Backend, Waker};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Rect, Size, point, rect, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton, TextInputPurpose};
use pushrod::paint::{CachePolicy, Painter};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Log = Rc<RefCell<Vec<String>>>;

/// A focusable text editor stand-in that logs composition and typed text.
struct Editor {
    core: WidgetCore,
    log: Log,
    purpose: TextInputPurpose,
}

impl Editor {
    /// Creates an editor at `x`, `y`, 40 by 20 pixels.
    fn new(x: i32, y: i32, log: &Log, mask: EventMask) -> Self {
        let mut core = WidgetCore::new(point(x, y), size(40, 20));

        core.set_event_mask(mask);

        let mut editor = Self {
            core,
            log: log.clone(),
            purpose: TextInputPurpose::Text,
        };

        editor.set_behavior(Behavior::FOCUSABLE);
        editor
    }

    /// Makes the editor take the given kind of text.
    fn with_purpose(mut self, purpose: TextInputPurpose) -> Self {
        self.purpose = purpose;
        self
    }
}

impl Widget for Editor {
    /// Returns the shared state.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws nothing.
    ///
    /// # Arguments
    ///
    /// * `_p` - The painter.
    fn paint(&self, _p: &mut dyn Painter) {}

    /// Takes text input while focused.
    fn accepts_text_input(&self) -> bool {
        true
    }

    /// Reports a fixed caret rectangle.
    fn text_input_rect(&self) -> Option<Rect> {
        Some(rect(3, 4, 1, 12))
    }

    /// Reports the editor's purpose.
    fn text_input_purpose(&self) -> TextInputPurpose {
        self.purpose
    }

    /// Logs composition and typed text.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - The context.
    ///
    /// # Returns
    ///
    /// `Stop` for text events, otherwise `Continue`.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::TextComposing { id, text, cursor } => {
                self.log
                    .borrow_mut()
                    .push(format!("composing {id} {text} {cursor:?}"));
                Propagation::Stop
            }
            Event::TextEntered { id, text } => {
                self.log.borrow_mut().push(format!("entered {id} {text}"));
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

/// A cache with two editors, side by side under a root widget.
fn form(mask: EventMask) -> (WidgetCache, Log, WidgetId, WidgetId) {
    let log = Log::default();
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(200, 100))));

    let a = cache.add_child(0, Box::new(Editor::new(0, 0, &log, mask)));
    let b = cache.add_child(0, Box::new(Editor::new(60, 0, &log, mask)));

    (cache, log, a, b)
}

fn composition(text: &str, start: i32, length: i32) -> InputEvent {
    InputEvent::Composition {
        text: text.to_string(),
        start,
        length,
    }
}

/// The composition engine events queued so far.
fn engine_events(cache: &mut WidgetCache) -> Vec<EngineEvent> {
    cache
        .take_pending_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Engine(engine) => Some(engine),
            _ => None,
        })
        .filter(|event| {
            matches!(
                event,
                EngineEvent::CompositionStarted { .. }
                    | EngineEvent::CompositionUpdated { .. }
                    | EngineEvent::CompositionEnded { .. }
            )
        })
        .collect()
}

#[test]
fn composition_goes_to_the_focused_widget_only() {
    let (mut cache, log, a, _b) = form(EventMask::ALL);

    cache.handle_event(composition("にほ", 2, 0));
    assert!(log.borrow().is_empty(), "nothing is focused");

    cache.set_focus(a);
    cache.handle_event(composition("にほ", 2, 0));
    assert_eq!(*log.borrow(), [format!("composing {a} にほ Some((2, 0))")]);
}

#[test]
fn an_empty_composition_reports_no_cursor() {
    let (mut cache, log, a, _b) = form(EventMask::ALL);

    cache.set_focus(a);
    cache.handle_event(composition("", 0, 0));
    assert_eq!(*log.borrow(), [format!("composing {a}  None")]);
}

#[test]
fn a_widget_without_the_text_class_does_not_receive_composition() {
    let (mut cache, log, a, _b) = form(EventMask::KEYBOARD);

    cache.set_focus(a);
    cache.handle_event(composition("に", 1, 0));
    assert!(log.borrow().is_empty());
}

#[test]
fn the_run_loop_mask_drops_composition() {
    let log = Log::default();
    let mut engine: Engine<()> = Engine::new(size(200, 100), 30);
    let id = engine.add_widget(Editor::new(0, 0, &log, EventMask::ALL));

    engine.widgets().set_focus(id);
    engine.set_event_mask(EventMask::KEYBOARD);
    engine.dispatch(composition("に", 1, 0), &mut ());
    assert!(log.borrow().is_empty());

    engine.set_event_mask(EventMask::ALL);
    engine.dispatch(composition("に", 1, 0), &mut ());
    assert_eq!(log.borrow().len(), 1);
}

#[test]
fn a_commit_after_composing_ends_it_as_committed() {
    let (mut cache, _log, a, _b) = form(EventMask::ALL);

    cache.set_focus(a);
    engine_events(&mut cache);
    cache.handle_event(composition("に", 1, 0));
    cache.handle_event(composition("にほ", 2, 0));
    // The platform clears the composition, then sends the committed text.
    cache.handle_event(composition("", 0, 0));
    cache.handle_event(InputEvent::Text("日".to_string()));

    assert_eq!(
        engine_events(&mut cache),
        vec![
            EngineEvent::CompositionStarted { id: a },
            EngineEvent::CompositionUpdated {
                id: a,
                text: "に".to_string(),
                cursor: Some((1, 0))
            },
            EngineEvent::CompositionUpdated {
                id: a,
                text: "にほ".to_string(),
                cursor: Some((2, 0))
            },
            EngineEvent::CompositionEnded {
                id: a,
                committed: true
            },
        ]
    );
    assert_eq!(cache.composing(), None);
}

#[test]
fn a_cleared_composition_followed_by_another_event_was_cancelled() {
    let (mut cache, _log, a, _b) = form(EventMask::ALL);

    cache.set_focus(a);
    engine_events(&mut cache);
    cache.handle_event(composition("に", 1, 0));
    cache.handle_event(composition("", 0, 0));
    assert_eq!(cache.composing(), Some(a), "undecided until the next event");

    cache.handle_event(InputEvent::KeyDown {
        key: Key::Escape,
        modifiers: Modifiers::empty(),
        repeat: false,
    });

    let events = engine_events(&mut cache);

    assert_eq!(
        events.last(),
        Some(&EngineEvent::CompositionEnded {
            id: a,
            committed: false
        })
    );
    assert_eq!(cache.composing(), None);
}

#[test]
fn keys_while_composing_do_not_cancel_the_composition() {
    let (mut cache, _log, a, _b) = form(EventMask::ALL);

    cache.set_focus(a);
    cache.handle_event(composition("に", 1, 0));
    cache.handle_event(InputEvent::KeyDown {
        key: Key::Left,
        modifiers: Modifiers::empty(),
        repeat: false,
    });
    assert_eq!(cache.composing(), Some(a));
}

#[test]
fn moving_the_focus_cancels_the_composition() {
    let (mut cache, _log, a, b) = form(EventMask::ALL);

    cache.set_focus(a);
    engine_events(&mut cache);
    cache.handle_event(composition("に", 1, 0));
    cache.set_focus(b);

    let events = engine_events(&mut cache);

    assert_eq!(
        events.last(),
        Some(&EngineEvent::CompositionEnded {
            id: a,
            committed: false
        })
    );
}

#[test]
fn typing_without_composing_emits_no_composition_events() {
    let (mut cache, _log, a, _b) = form(EventMask::ALL);

    cache.set_focus(a);
    engine_events(&mut cache);
    cache.handle_event(InputEvent::Text("a".to_string()));
    assert!(engine_events(&mut cache).is_empty());
}

#[test]
fn the_focused_editors_caret_is_in_window_coordinates() {
    let (mut cache, _log, _a, b) = form(EventMask::ALL);

    assert_eq!(cache.focused_text_input_rect(), None);
    cache.set_focus(b);
    assert_eq!(cache.focused_text_input_rect(), Some(rect(63, 4, 1, 12)));
}

#[test]
fn the_engine_gives_the_backend_the_caret_rectangle() {
    let log = Log::default();
    let mut engine: Engine<()> = Engine::new(size(200, 100), 30);
    let mut backend = HeadlessBackend::new(size(200, 100));

    engine.add_widget(Editor::new(10, 10, &log, EventMask::ALL));
    assert_eq!(backend.text_input_rect, None);

    backend.push_event(InputEvent::MouseDown {
        position: point(12, 12),
        button: MouseButton::Left,
        clicks: 1,
    });
    backend.push_event(InputEvent::MouseUp {
        position: point(12, 12),
        button: MouseButton::Left,
        clicks: 1,
    });
    engine.run(&mut backend, ());

    assert_eq!(backend.text_input_rect, Some(rect(13, 14, 1, 12)));
}

/// Queues a click at a window position, as its own batch.
fn click(backend: &mut HeadlessBackend, x: i32, y: i32) {
    backend.push_event(InputEvent::MouseDown {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    });
    backend.push_event(InputEvent::MouseUp {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    });
    backend.end_batch();
}

/// An engine with a hidden password editor at (10, 10) and a normal editor at (60, 10).
fn password_form() -> Engine<()> {
    let log = Log::default();
    let mut engine: Engine<()> = Engine::new(size(200, 100), 30);

    engine.add_widget(
        Editor::new(10, 10, &log, EventMask::ALL).with_purpose(TextInputPurpose::PasswordHidden),
    );
    engine.add_widget(Editor::new(60, 10, &log, EventMask::ALL));
    engine
}

#[test]
fn a_password_editor_passes_its_purpose_and_never_sends_the_caret() {
    let mut engine = password_form();
    let mut backend = HeadlessBackend::new(size(200, 100));

    click(&mut backend, 12, 12);
    engine.run(&mut backend, ());

    assert_eq!(
        backend.text_input_calls,
        vec![(true, TextInputPurpose::PasswordHidden)]
    );
    assert!(backend.text_input_rects.is_empty());
}

#[test]
fn moving_from_a_password_to_a_normal_editor_turns_text_input_back_to_text() {
    let mut engine = password_form();
    let mut backend = HeadlessBackend::new(size(200, 100));

    click(&mut backend, 12, 12);
    click(&mut backend, 62, 12);
    engine.run(&mut backend, ());

    assert_eq!(
        backend.text_input_calls,
        vec![
            (true, TextInputPurpose::PasswordHidden),
            (true, TextInputPurpose::Text),
        ]
    );
    // Only the normal editor's caret is sent.
    assert_eq!(backend.text_input_rects, vec![rect(63, 14, 1, 12)]);
}

#[test]
fn a_normal_editor_after_a_password_editor_sends_its_caret_again() {
    let mut engine = password_form();
    let mut backend = HeadlessBackend::new(size(200, 100));

    click(&mut backend, 62, 12);
    click(&mut backend, 12, 12);
    click(&mut backend, 62, 12);
    engine.run(&mut backend, ());

    assert_eq!(
        backend.text_input_rects,
        vec![rect(63, 14, 1, 12), rect(63, 14, 1, 12)]
    );
}

#[test]
fn secure_input_follows_the_focus_and_the_window() {
    let mut engine = password_form();
    let mut backend = HeadlessBackend::new(size(200, 100));

    // On with the hidden password focused.
    click(&mut backend, 12, 12);
    // Off while the window is inactive, on again when it is active.
    backend.push_event(InputEvent::FocusChanged(false));
    backend.end_batch();
    backend.push_event(InputEvent::FocusChanged(true));
    backend.end_batch();
    // Off when the focus moves to a normal editor, on when it comes back.
    click(&mut backend, 62, 12);
    click(&mut backend, 12, 12);
    // Off when the run loop ends.
    engine.run(&mut backend, ());

    assert_eq!(
        backend.secure_input_calls,
        vec![true, false, true, false, true, false]
    );
    assert!(!backend.secure_input);
}

#[test]
fn secure_input_follows_the_window_even_with_window_events_masked() {
    let mut engine = password_form();
    let mut backend = HeadlessBackend::new(size(200, 100));

    engine.set_event_mask(EventMask::ALL & !EventMask::WINDOW);
    click(&mut backend, 12, 12);
    backend.push_event(InputEvent::FocusChanged(false));
    backend.end_batch();
    engine.run(&mut backend, ());

    assert_eq!(backend.secure_input_calls, vec![true, false]);
}

#[test]
fn a_visible_password_or_normal_text_never_turns_secure_input_on() {
    let log = Log::default();
    let mut engine: Engine<()> = Engine::new(size(200, 100), 30);
    let mut backend = HeadlessBackend::new(size(200, 100));

    engine.add_widget(
        Editor::new(10, 10, &log, EventMask::ALL).with_purpose(TextInputPurpose::PasswordVisible),
    );
    engine.add_widget(Editor::new(60, 10, &log, EventMask::ALL));
    click(&mut backend, 12, 12);
    click(&mut backend, 62, 12);
    engine.run(&mut backend, ());

    assert!(backend.secure_input_calls.is_empty());
    assert_eq!(
        backend.text_input_calls,
        vec![
            (true, TextInputPurpose::PasswordVisible),
            (true, TextInputPurpose::Text),
        ]
    );
}

#[test]
fn secure_input_can_be_turned_off() {
    let mut engine = password_form();
    let mut backend = HeadlessBackend::new(size(200, 100));

    assert!(engine.secure_input());
    engine.set_secure_input(false);
    assert!(!engine.secure_input());
    click(&mut backend, 12, 12);
    engine.run(&mut backend, ());

    assert!(backend.secure_input_calls.is_empty());
    assert_eq!(
        backend.text_input_calls,
        vec![(true, TextInputPurpose::PasswordHidden)]
    );
}

/// A backend the test keeps a handle to while the event loop owns it: every call goes to a
/// shared [`HeadlessBackend`].
struct Shared(Rc<RefCell<HeadlessBackend>>);

impl Backend for Shared {
    fn cache_policy(&self) -> CachePolicy {
        self.0.borrow().cache_policy()
    }

    fn window_size(&self) -> Size {
        self.0.borrow().window_size()
    }

    fn resize_window(&mut self, size: Size) {
        self.0.borrow_mut().resize_window(size);
    }

    fn set_event_mask(&mut self, mask: EventMask) {
        self.0.borrow_mut().set_event_mask(mask);
    }

    fn set_text_input(&mut self, active: bool, purpose: TextInputPurpose) {
        self.0.borrow_mut().set_text_input(active, purpose);
    }

    fn set_text_input_rect(&mut self, rect: Rect) {
        self.0.borrow_mut().set_text_input_rect(rect);
    }

    fn set_secure_input(&mut self, on: bool) {
        self.0.borrow_mut().set_secure_input(on);
    }

    fn poll_events(&mut self, wait: Option<Duration>) -> Vec<InputEvent> {
        self.0.borrow_mut().poll_events(wait)
    }

    fn poll_events_live(
        &mut self,
        wait: Option<Duration>,
        _live: &mut dyn FnMut(&mut dyn Backend, Vec<InputEvent>),
    ) -> Vec<InputEvent> {
        self.poll_events(wait)
    }

    fn waker(&self) -> Option<Waker> {
        self.0.borrow().waker()
    }

    fn paint_widget(&mut self, id: WidgetId, size: Size, paint: &mut dyn FnMut(&mut dyn Painter)) {
        self.0.borrow_mut().paint_widget(id, size, paint);
    }

    fn measure(&mut self, measure: &mut dyn FnMut(&mut dyn Painter)) {
        self.0.borrow_mut().measure(measure);
    }

    fn begin_frame(&mut self, clear: Color) {
        self.0.borrow_mut().begin_frame(clear);
    }

    fn draw_widget(&mut self, id: WidgetId, source: Rect, dest: Rect) {
        self.0.borrow_mut().draw_widget(id, source, dest);
    }

    fn present(&mut self) {
        self.0.borrow_mut().present();
    }

    fn take_notices(&mut self) -> Vec<EngineEvent> {
        self.0.borrow_mut().take_notices()
    }

    fn clipboard_text(&mut self) -> Option<String> {
        self.0.borrow_mut().clipboard_text()
    }

    fn has_clipboard_text(&mut self) -> bool {
        self.0.borrow_mut().has_clipboard_text()
    }

    fn set_clipboard_text(&mut self, text: &str) {
        self.0.borrow_mut().set_clipboard_text(text);
    }

    fn caps_lock(&self) -> bool {
        self.0.borrow().caps_lock()
    }

    fn open_url(&mut self, url: &str) -> Result<(), String> {
        self.0.borrow_mut().open_url(url)
    }
}

#[test]
fn the_event_loop_turns_secure_input_off_when_it_ends() {
    let mut engine = password_form();
    let shared = Rc::new(RefCell::new(HeadlessBackend::new(size(200, 100))));

    click(&mut shared.borrow_mut(), 12, 12);

    let mut events = engine.event_loop(Box::new(Shared(shared.clone())));

    while engine.next_event(&mut events).is_some() {}

    assert_eq!(shared.borrow().secure_input_calls, vec![true, false]);
    assert!(shared.borrow().text_input_rects.is_empty());
}

#[test]
fn the_focused_purpose_is_text_without_a_text_editor() {
    let (mut cache, _log, a, _b) = form(EventMask::ALL);

    assert_eq!(cache.focused_text_input_purpose(), TextInputPurpose::Text);
    cache.set_focus(a);
    assert_eq!(cache.focused_text_input_purpose(), TextInputPurpose::Text);
    assert!(!TextInputPurpose::Text.is_password());
    assert!(TextInputPurpose::PasswordHidden.is_password());
    assert!(TextInputPurpose::PasswordVisible.is_password());
    assert_eq!(TextInputPurpose::default(), TextInputPurpose::Text);
}
