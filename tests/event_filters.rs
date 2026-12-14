// Event filter tests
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

//! Event filters see, and may swallow, input before any widget does.

use pushrod::action::{Action, Shortcut};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::dnd::{DragPayload, DragSource};
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event, EventCtx, EventKind, EventMask, Propagation};
use pushrod::filter::{FilterId, FilterTarget};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton, TouchDevice, TouchPhase};
use pushrod::paint::Painter;
use pushrod::pointer::PointerShape;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use std::cell::RefCell;
use std::rc::Rc;

/// What filters and widgets saw, in order, as `"who:kind"`.
type Log = Rc<RefCell<Vec<String>>>;

/// The application state.
#[derive(Default)]
struct State {
    log: Log,
    engine: Vec<EngineEvent>,
}

/// A widget that logs every input event it receives.
struct Probe {
    core: WidgetCore,
    name: &'static str,
    log: Log,
}

impl Widget for Probe {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        if is_input(event) {
            self.log
                .borrow_mut()
                .push(format!("{}:{:?}", self.name, event.kind()));
        }

        Propagation::Continue
    }
}

/// A form of two focusable fields, `first` and `second`, inside `group`.
struct Form {
    engine: Engine<State>,
    state: State,
    group: WidgetId,
    first: WidgetId,
    second: WidgetId,
}

/// Returns whether an event is input, rather than focus or engine traffic.
fn is_input(event: &Event) -> bool {
    matches!(
        event,
        Event::PointerPressed { .. }
            | Event::PointerReleased { .. }
            | Event::PointerMoved { .. }
            | Event::PointerEntered { .. }
            | Event::PointerExited { .. }
            | Event::Scrolled { .. }
            | Event::Touch { .. }
            | Event::KeyPressed { .. }
            | Event::KeyReleased { .. }
            | Event::TextEntered { .. }
    )
}

/// Builds the form; `first` is at (10, 10) and `second` at (10, 50).
fn form() -> Form {
    let mut engine: Engine<State> = Engine::new(size(200, 200), 30);
    let state = State::default();
    let mut add = |parent, name, origin, extent, behavior| {
        let mut core = WidgetCore::new(origin, extent);

        core.set_event_mask(EventMask::ALL);

        let mut probe = Probe {
            core,
            name,
            log: state.log.clone(),
        };

        probe.set_behavior(behavior);
        engine.add_child_widget(parent, probe)
    };
    let field = size(100, 30);
    let group = add(0, "group", point(0, 0), size(150, 100), Behavior::empty());
    let first = add(group, "first", point(10, 10), field, Behavior::FOCUSABLE);
    let second = add(group, "second", point(10, 50), field, Behavior::FOCUSABLE);

    engine.on_engine_event(|state, _ui, event| state.engine.push(event.clone()));

    Form {
        engine,
        state,
        group,
        first,
        second,
    }
}

impl Form {
    /// Installs a filter that logs as `name` and answers `answer` for events of `swallow`.
    fn filter(
        &mut self,
        name: &'static str,
        target: FilterTarget,
        swallow: Option<EventKind>,
    ) -> FilterId {
        self.engine
            .add_event_filter(target, move |state, _ui, event| {
                state
                    .log
                    .borrow_mut()
                    .push(format!("{name}:{:?}", event.kind()));

                if swallow == Some(event.kind()) {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            })
    }

    /// Dispatches one input event.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.state);
    }

    /// Takes the log.
    fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut *self.state.log.borrow_mut())
    }

    /// Returns a widget's visual state.
    fn visual(&mut self, id: WidgetId) -> VisualState {
        self.engine.widgets().get(id).expect("widget").state()
    }
}

/// A key press.
fn key(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat: false,
    }
}

/// A left button press.
fn press(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseDown {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

/// A left button release.
fn release(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseUp {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

/// A pointer motion.
fn motion(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseMove {
        position: point(x, y),
    }
}

#[test]
fn widget_subtree_and_application_filters_see_their_own_events() {
    let mut form = form();
    let (group, first, second) = (form.group, form.first, form.second);

    form.filter("widget", FilterTarget::Widget(first), None);
    form.filter("subtree", FilterTarget::Subtree(group), None);
    form.filter("app", FilterTarget::Application, None);

    form.engine.widgets().set_focus(first);
    form.send(key(Key::Char('x')));
    assert_eq!(
        form.take(),
        [
            "widget:KeyPressed",
            "subtree:KeyPressed",
            "app:KeyPressed",
            "first:KeyPressed",
            "group:KeyPressed",
        ]
    );

    form.engine.widgets().set_focus(second);
    form.send(key(Key::Char('x')));
    assert_eq!(
        form.take(),
        [
            "subtree:KeyPressed",
            "app:KeyPressed",
            "second:KeyPressed",
            "group:KeyPressed",
        ]
    );
}

#[test]
fn a_widget_filter_on_a_parent_does_not_see_events_for_its_children() {
    let mut form = form();
    let (group, first) = (form.group, form.first);

    form.filter("widget", FilterTarget::Widget(group), None);
    form.engine.widgets().set_focus(first);
    form.send(key(Key::Char('x')));

    assert_eq!(form.take(), ["first:KeyPressed", "group:KeyPressed"]);
}

#[test]
fn filters_run_in_installation_order_and_stop_prevents_delivery() {
    let mut form = form();
    let first = form.first;

    form.filter("a", FilterTarget::Application, None);
    let stopper = form.filter(
        "b",
        FilterTarget::Widget(first),
        Some(EventKind::KeyPressed),
    );
    form.filter("c", FilterTarget::Application, None);
    form.engine.widgets().set_focus(first);
    form.send(key(Key::Char('x')));

    assert_eq!(form.take(), ["a:KeyPressed", "b:KeyPressed"]);
    assert!(form.state.engine.contains(&EngineEvent::EventFiltered {
        filter: stopper,
        target: first,
        kind: EventKind::KeyPressed,
    }));
}

#[test]
fn removal_takes_a_filter_out_and_is_reported() {
    let mut form = form();
    let first = form.first;
    let id = form.filter(
        "a",
        FilterTarget::Widget(first),
        Some(EventKind::KeyPressed),
    );

    assert!(form.engine.remove_event_filter(id));
    assert!(!form.engine.remove_event_filter(id));

    form.engine.widgets().set_focus(first);
    form.send(key(Key::Char('x')));

    assert_eq!(form.take(), ["first:KeyPressed", "group:KeyPressed"]);
    assert!(form.state.engine.contains(&EngineEvent::EventFilterAdded {
        filter: id,
        target: FilterTarget::Widget(first),
    }));
    assert_eq!(
        form.state
            .engine
            .iter()
            .filter(|&e| *e == EngineEvent::EventFilterRemoved { filter: id })
            .count(),
        1
    );
}

#[test]
fn removing_a_widget_takes_its_filters_out() {
    let mut form = form();
    let (group, first) = (form.group, form.first);
    let widget = form.filter("widget", FilterTarget::Widget(first), None);
    let subtree = form.filter("subtree", FilterTarget::Subtree(group), None);

    form.engine.widgets().remove(group).expect("removable");
    form.send(key(Key::Char('x')));

    for filter in [widget, subtree] {
        assert!(!form.engine.remove_event_filter(filter));
        assert!(
            form.state
                .engine
                .contains(&EngineEvent::EventFilterRemoved { filter })
        );
    }
}

#[test]
fn a_swallowed_key_moves_no_focus_and_runs_no_shortcut() {
    let mut form = form();
    let first = form.first;
    let runs = Rc::new(RefCell::new(0));
    let counted = runs.clone();
    let save = form
        .engine
        .add_action(Action::new("Save").shortcut(Shortcut::new(Key::Char('s'), Modifiers::CTRL)));

    form.engine
        .on_action(save, move |_state, _ui| *counted.borrow_mut() += 1);
    let swallow = form.filter("a", FilterTarget::Application, Some(EventKind::KeyPressed));
    form.engine.widgets().set_focus(first);

    let shortcut = InputEvent::KeyDown {
        key: Key::Char('s'),
        modifiers: Modifiers::CTRL,
        repeat: false,
    };

    form.send(shortcut.clone());
    form.send(key(Key::Tab));

    assert_eq!(*runs.borrow(), 0);
    assert_eq!(form.engine.widgets().focused(), Some(first));
    assert_eq!(form.take(), ["a:KeyPressed", "a:KeyPressed"]);

    assert!(form.engine.remove_event_filter(swallow));
    form.filter("b", FilterTarget::Application, None);
    form.send(shortcut);

    // The filter saw the shortcut once and let it through to the action.
    assert_eq!(*runs.borrow(), 1);
    assert_eq!(form.take(), ["b:KeyPressed"]);
}

#[test]
fn a_swallowed_press_changes_nothing_and_keeps_the_pointer() {
    let mut form = form();
    let (first, second) = (form.first, form.second);

    form.filter(
        "a",
        FilterTarget::Widget(first),
        Some(EventKind::PointerPressed),
    );
    form.send(motion(20, 20));
    form.take();
    form.send(press(20, 20));

    assert_eq!(form.take(), ["a:PointerPressed"]);
    assert_eq!(form.engine.widgets().focused(), None);
    assert!(!form.visual(first).contains(VisualState::PRESSED));

    // Dragging over `second` and back: the events still belong to `first`.
    form.send(motion(20, 60));
    assert!(form.take().contains(&"a:PointerMoved".to_string()));
    form.send(motion(20, 20));
    assert!(!form.visual(first).contains(VisualState::PRESSED));
    form.take();
    form.send(release(20, 60));
    assert_eq!(
        form.take(),
        [
            "a:PointerReleased",
            "first:PointerReleased",
            "group:PointerReleased"
        ]
    );

    // The next press, elsewhere, is delivered as usual.
    form.send(press(20, 60));
    assert_eq!(form.engine.widgets().focused(), Some(second));
    assert!(form.visual(second).contains(VisualState::PRESSED));
}

#[test]
fn a_swallowed_press_does_not_keep_an_earlier_press_shape() {
    let mut form = form();
    let (first, second) = (form.first, form.second);

    form.engine
        .widgets()
        .get_mut(first)
        .expect("widget")
        .set_cursor(Some(PointerShape::ColumnResize));
    form.filter(
        "a",
        FilterTarget::Widget(second),
        Some(EventKind::PointerPressed),
    );

    form.send(motion(20, 20));
    form.send(press(20, 20));
    form.send(release(20, 20));
    form.send(motion(20, 60));
    form.send(press(20, 60));

    assert_eq!(form.engine.widgets().pointer_shape(), PointerShape::Arrow);
}

#[test]
fn a_swallowed_entry_shows_no_hovered_look() {
    let mut form = form();
    let first = form.first;

    form.filter(
        "a",
        FilterTarget::Widget(first),
        Some(EventKind::PointerEntered),
    );
    form.send(motion(20, 20));

    assert!(!form.visual(first).contains(VisualState::HOVERED));
    assert!(!form.take().contains(&"first:PointerEntered".to_string()));
}

#[test]
fn the_wheel_text_key_release_and_touch_are_filtered() {
    let mut form = form();
    let first = form.first;
    let inputs = [
        (EventKind::Scrolled, InputEvent::wheel(point(0, 1))),
        (EventKind::TextEntered, InputEvent::Text("a".into())),
        (
            EventKind::KeyReleased,
            InputEvent::KeyUp {
                key: Key::Char('a'),
                modifiers: Modifiers::empty(),
            },
        ),
        (
            EventKind::Touch,
            InputEvent::Touch {
                finger: 1,
                phase: TouchPhase::Down,
                position: point(20, 20),
                device: TouchDevice::Direct,
            },
        ),
    ];

    form.send(motion(20, 20));
    form.engine.widgets().set_focus(first);

    for (kind, input) in inputs {
        let id = form.filter("a", FilterTarget::Application, Some(kind));

        form.take();
        form.send(input);

        assert_eq!(form.take(), [format!("a:{kind:?}")]);
        assert!(form.engine.remove_event_filter(id));
    }
}

#[test]
fn filters_do_not_see_events_the_run_loop_mask_excludes() {
    let mut form = form();

    form.filter("a", FilterTarget::Application, None);
    // Hover stays on, so motion is still routed for entry and exit.
    form.engine.set_event_mask(!EventMask::POINTER_MOTION);
    form.send(motion(20, 20));

    let seen = form.take();

    assert!(seen.contains(&"a:PointerEntered".to_string()));
    assert!(!seen.contains(&"a:PointerMoved".to_string()));
}

#[test]
fn a_filter_can_keep_escape_from_cancelling_a_drag() {
    let mut form = form();
    let first = form.first;

    form.engine
        .set_drag_source(first, DragSource::new(|| DragPayload::new(1_u8)));
    form.filter("a", FilterTarget::Application, Some(EventKind::KeyPressed));
    form.send(press(20, 20));
    form.send(motion(60, 20));
    assert!(form.engine.widgets().is_dragging());

    form.send(key(Key::Escape));

    assert!(form.engine.widgets().is_dragging());
}

#[test]
fn a_filter_can_change_the_application_and_the_widgets() {
    let mut form = form();
    let (first, second) = (form.first, form.second);

    // Return in the first field moves on to the second, in place of its usual handling.
    form.engine
        .add_event_filter(FilterTarget::Widget(first), move |_state, ui, event| {
            if let Event::KeyPressed {
                key: Key::Return, ..
            } = event
            {
                ui.widgets().set_focus(second);
                return Propagation::Stop;
            }

            Propagation::Continue
        });
    form.engine.widgets().set_focus(first);
    form.send(key(Key::Return));

    assert_eq!(form.engine.widgets().focused(), Some(second));
    assert!(form.take().is_empty());
}

#[test]
fn filters_run_in_an_application_driven_loop_only_with_state() {
    let mut form = form();
    let first = form.first;

    form.filter("a", FilterTarget::Widget(first), None);
    form.engine.widgets().set_focus(first);

    for with_state in [false, true] {
        let mut backend = HeadlessBackend::new(size(200, 200));

        backend.push_event(key(Key::Char('x')));
        backend.push_event(InputEvent::Quit);

        let mut events = form.engine.event_loop(Box::new(backend));

        if with_state {
            while form
                .engine
                .next_event_with(&mut events, &mut form.state)
                .is_some()
            {}
        } else {
            while form.engine.next_event(&mut events).is_some() {}
        }

        assert_eq!(
            form.take().contains(&"a:KeyPressed".to_string()),
            with_state
        );

        // A second loop needs the engine running again.
        if !with_state {
            form = self::form();
            form.filter("a", FilterTarget::Widget(form.first), None);
            form.engine.widgets().set_focus(form.first);
        }
    }
}
