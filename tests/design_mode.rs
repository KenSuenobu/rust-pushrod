// Design mode tests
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

//! Design mode: no widget of the designed form reacts, the pointer selects, moves, resizes, and
//! reparents with undo, and run mode gets the behavior back.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::design::{
    DESIGN_FILTER, DesignChangeKind, DesignEdit, DesignMode, Handle, selection_outline,
};
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event, EventCtx, EventKind, EventMask, Propagation};
use pushrod::form::LayoutSpec;
use pushrod::geometry::{Point, Rect, point, rect, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::direction::LayoutDirection;
use pushrod::layout::{Align, Alignment, Column, LayoutParams, Margin, Row};
use pushrod::paint::Painter;
use pushrod::pointer::PointerShape;
use pushrod::properties::Property;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use std::cell::RefCell;
use std::rc::Rc;

/// What the widgets received, in order, as `"who:kind"`.
type Log = Rc<RefCell<Vec<String>>>;

/// The application state.
#[derive(Default)]
struct State {
    log: Log,
    engine: Vec<EngineEvent>,
}

/// A widget that logs every event it receives and has one property, `text`.
struct Probe {
    core: WidgetCore,
    name: &'static str,
    text: String,
    mnemonic: Option<char>,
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
        if !matches!(event, Event::Engine(_)) {
            self.log
                .borrow_mut()
                .push(format!("{}:{:?}", self.name, event.kind()));
        }

        Propagation::Continue
    }

    fn mnemonic(&self) -> Option<char> {
        self.mnemonic
    }

    fn properties(&self) -> Vec<Property> {
        vec![Property::text("text", self.text.clone())]
    }

    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool, Error> {
        match (name, value) {
            ("text", PropertyValue::Text(text)) => {
                let changed = self.text != *text;

                self.text = text.clone();
                Ok(changed)
            }
            _ => Err(Error::property(name, "unknown property")),
        }
    }
}

/// A composite with one part that fills it.
struct Pair {
    core: WidgetCore,
    parts: PartList,
    log: Log,
}

impl Widget for Pair {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Pair {
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add("inner", probe("inner", point(0, 0), &self.log));
    }

    fn part_list(&self) -> &PartList {
        &self.parts
    }

    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        self.parts
            .ids()
            .into_iter()
            .map(|id| (id, rect(0, 0, 80, 24)))
            .collect()
    }
}

/// Builds a focusable probe, 80 by 24.
fn probe(name: &'static str, origin: Point, log: &Log) -> Probe {
    let mut core = WidgetCore::new(origin, size(80, 24));

    core.set_event_mask(EventMask::ALL);

    let mut probe = Probe {
        core,
        name,
        text: name.to_string(),
        mnemonic: None,
        log: log.clone(),
    };

    probe.set_behavior(Behavior::FOCUSABLE);
    probe
}

/// A designer window: a form with two fields and a box, and a tool button outside the form.
///
/// In window coordinates: the form is at (50, 40), 200 by 150; `ok` is at (70, 60) and `cancel`
/// (disabled) at (70, 100), both 80 by 24; `boxed` is at (170, 60), 60 by 100; `tool` is at
/// (300, 10).
struct Designer {
    engine: Engine<State>,
    state: State,
    backend: HeadlessBackend,
    form: WidgetId,
    ok: WidgetId,
    cancel: WidgetId,
    boxed: WidgetId,
    tool: WidgetId,
}

/// Builds the window in run mode.
fn designer() -> Designer {
    let mut engine: Engine<State> = Engine::new(size(400, 300), 30);
    let state = State::default();
    let log = &state.log;
    let mut form = probe("form", point(50, 40), log);

    form.set_size(size(200, 150));
    form.set_behavior(Behavior::empty());

    let form = engine.add_widget(form);
    let ok = engine.add_child_widget(form, probe("ok", point(20, 20), log));
    let mut cancel = probe("cancel", point(20, 60), log);

    cancel.set_enabled(false);

    let cancel = engine.add_child_widget(form, cancel);
    let mut boxed = probe("boxed", point(120, 20), log);

    boxed.set_size(size(60, 100));
    boxed.set_behavior(Behavior::empty());

    let boxed = engine.add_child_widget(form, boxed);
    let tool = engine.add_widget(probe("tool", point(300, 10), log));

    engine.on_engine_event(|state, _ui, event| state.engine.push(event.clone()));

    let mut designer = Designer {
        engine,
        state,
        backend: HeadlessBackend::new(size(400, 300)),
        form,
        ok,
        cancel,
        boxed,
        tool,
    };

    designer.draw();
    designer.take();
    designer.state.engine.clear();
    designer
}

impl Designer {
    /// Turns design mode on for the form.
    fn design(&mut self) {
        self.engine
            .set_design_mode(Some(DesignMode::new(self.form)))
            .expect("the form exists");
    }

    /// Dispatches one input event.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.state);
    }

    /// Presses the left button.
    fn press(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Moves the pointer.
    fn motion(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseMove {
            position: point(x, y),
        });
    }

    /// Releases the left button.
    fn release(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Presses at one point, drags to another, and releases there.
    fn drag(&mut self, from: Point, to: Point) {
        self.press(from.x, from.y);
        self.motion(to.x, to.y);
        self.release(to.x, to.y);
    }

    /// Lays out and draws a frame.
    fn draw(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Delivers the queued engine events, with a pointer motion over the empty window.
    fn pump(&mut self) {
        self.motion(5, 290);
    }

    /// Turns design mode on for the form, without snapping.
    fn design_unsnapped(&mut self) {
        self.engine
            .set_design_mode(Some(DesignMode::new(self.form).with_snap_distance(0)))
            .expect("the form exists");
    }

    /// Takes what the widgets received.
    fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut *self.state.log.borrow_mut())
    }

    /// Returns a widget's origin and size, relative to its parent.
    fn geometry(&mut self, id: WidgetId) -> Rect {
        let widget = self.engine.widgets().get(id).expect("widget");
        let (origin, extent) = (widget.get_origin(), widget.get_size());

        rect(origin.x, origin.y, extent.w, extent.h)
    }

    /// Returns a widget's parent.
    fn parent(&mut self, id: WidgetId) -> WidgetId {
        self.engine.widgets().get(id).expect("widget").get_parent()
    }

    /// Returns a widget's visual state.
    fn visual(&mut self, id: WidgetId) -> VisualState {
        self.engine.widgets().get(id).expect("widget").state()
    }

    /// Returns the kinds of design changes reported, with the widget each was for.
    fn changes(&self) -> Vec<(WidgetId, DesignChangeKind)> {
        self.state
            .engine
            .iter()
            .filter_map(|event| match event {
                EngineEvent::DesignChanged { id, kind } => Some((*id, *kind)),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn no_widget_reacts_in_design_mode() {
    let mut d = designer();

    d.design();
    d.motion(80, 70);
    d.press(80, 70);
    d.release(80, 70);
    d.send(InputEvent::Wheel {
        delta: point(0, 3),
        precise: pushrod::geometry::vector(0.0, 3.0),
    });
    d.send(InputEvent::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::empty(),
        repeat: false,
    });

    // Nothing in the form heard a thing, looks hovered or pressed, or took the focus.  (Tab
    // moved the focus to the tool button outside the form.)
    assert_eq!(d.take(), vec!["tool:FocusGained".to_string()]);
    assert!(
        !d.visual(d.ok)
            .intersects(VisualState::HOVERED | VisualState::PRESSED | VisualState::FOCUSED)
    );
    assert_ne!(d.engine.widgets().focused(), Some(d.ok));
    assert!(d.engine.widgets().is_inert(d.ok));
    assert!(!d.engine.widgets().set_focus(d.ok));

    // Each swallowed event is reported under the design filter's ID.
    assert!(d.state.engine.contains(&EngineEvent::EventFiltered {
        filter: DESIGN_FILTER,
        target: d.ok,
        kind: EventKind::PointerPressed,
    }));
}

#[test]
fn widgets_outside_the_form_keep_working() {
    let mut d = designer();

    d.design();
    d.press(310, 20);
    d.release(310, 20);

    let log = d.take();

    assert!(log.contains(&"tool:PointerPressed".to_string()));
    assert!(log.contains(&"tool:PointerReleased".to_string()));
    assert_eq!(d.engine.widgets().focused(), Some(d.tool));
    assert!(!d.engine.widgets().is_inert(d.tool));
    assert!(d.engine.widgets().design_selection().is_empty());
}

#[test]
fn entering_design_mode_takes_focus_and_hover_from_the_form() {
    let mut d = designer();

    d.motion(80, 70);
    d.press(80, 70);
    d.release(80, 70);
    assert_eq!(d.engine.widgets().focused(), Some(d.ok));
    assert!(d.visual(d.ok).contains(VisualState::HOVERED));

    d.design();
    d.pump();

    assert_eq!(d.engine.widgets().focused(), None);
    assert!(!d.visual(d.ok).contains(VisualState::HOVERED));
    assert!(
        d.state
            .engine
            .contains(&EngineEvent::DesignModeChanged { root: Some(d.form) })
    );
}

#[test]
fn back_in_run_mode_the_widgets_behave_again() {
    let mut d = designer();

    d.design();
    d.press(80, 70);
    d.release(80, 70);
    assert_eq!(d.engine.widgets().design_selection(), &[d.ok]);
    d.take();

    assert!(d.engine.set_design_mode(None).unwrap());
    assert!(!d.engine.set_design_mode(None).unwrap());
    assert!(d.engine.design_mode().is_none());
    assert!(d.engine.widgets().design_selection().is_empty());

    d.press(80, 70);
    d.release(80, 70);

    let log = d.take();

    d.pump();
    assert!(log.contains(&"ok:PointerPressed".to_string()));
    assert!(log.contains(&"ok:PointerReleased".to_string()));
    assert_eq!(d.engine.widgets().focused(), Some(d.ok));
    assert!(!d.engine.widgets().is_inert(d.ok));
    assert!(
        d.state
            .engine
            .contains(&EngineEvent::DesignModeChanged { root: None })
    );
}

#[test]
fn design_hit_finds_disabled_widgets_and_nothing_outside_the_form() {
    let mut d = designer();

    assert_eq!(d.engine.widgets().design_hit(80, 110), None); // run mode

    d.design();

    let (ok, cancel, form) = (d.ok, d.cancel, d.form);
    let widgets = d.engine.widgets();

    assert_eq!(widgets.design_hit(80, 70), Some(ok));
    assert_eq!(widgets.design_hit(80, 110), Some(cancel));
    assert_eq!(widgets.design_hit(60, 180), Some(form));
    assert_eq!(widgets.design_hit(310, 20), None);
    assert_eq!(widgets.design_hit(5, 5), None);

    // A press selects the disabled widget too.
    d.press(80, 110);
    d.release(80, 110);
    assert_eq!(d.engine.widgets().design_selection(), &[d.cancel]);
}

#[test]
fn a_press_selects_and_shift_adds_or_removes() {
    let mut d = designer();

    d.design();
    d.press(80, 70);
    d.release(80, 70);
    assert_eq!(d.engine.widgets().design_selection(), &[d.ok]);
    assert!(
        d.state
            .engine
            .contains(&EngineEvent::DesignSelectionChanged {
                selection: vec![d.ok]
            })
    );

    let shift = InputEvent::ModifiersChanged(Modifiers::SHIFT);

    d.send(shift);
    d.press(80, 110);
    d.release(80, 110);
    assert_eq!(d.engine.widgets().design_selection(), &[d.ok, d.cancel]);

    d.press(80, 70);
    d.release(80, 70);
    assert_eq!(d.engine.widgets().design_selection(), &[d.cancel]);

    // Without Shift, a press on the form selects only the form.
    d.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    d.press(60, 180);
    d.release(60, 180);
    assert_eq!(d.engine.widgets().design_selection(), &[d.form]);

    // A click that never became a drag edits nothing.
    assert!(!d.engine.undo_stack().can_undo());
    assert!(d.changes().is_empty());
}

#[test]
fn the_application_sets_the_selection() {
    let mut d = designer();

    d.design();

    let (ok, tool, cancel) = (d.ok, d.tool, d.cancel);

    // Widgets outside the form and repeats are left out.
    assert!(
        d.engine
            .widgets()
            .set_design_selection(&[ok, tool, ok, cancel])
    );
    assert_eq!(d.engine.widgets().design_selection(), &[ok, cancel]);
    assert!(!d.engine.widgets().set_design_selection(&[ok, cancel]));
    assert!(d.engine.widgets().set_design_selection(&[]));
}

#[test]
fn a_drag_moves_the_widget_and_undo_takes_it_back() {
    let mut d = designer();

    d.design_unsnapped();
    d.press(80, 70);
    d.motion(90, 100);

    // Nothing moves until the release; the outline shows where it would go.
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
    assert_eq!(
        d.engine.widgets().design_drag_outline(),
        Some(rect(80, 90, 80, 24))
    );

    d.release(90, 100);

    assert_eq!(d.geometry(d.ok), rect(30, 50, 80, 24));
    assert_eq!(d.engine.widgets().design_drag_outline(), None);
    assert_eq!(d.changes(), vec![(d.ok, DesignChangeKind::Moved)]);
    assert_eq!(
        d.engine.undo_stack().undo_description(),
        Some("Move".to_string())
    );
    assert_eq!(d.engine.undo_stack().undo_len(), 1);

    assert!(d.engine.undo(&mut d.state));
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));

    assert!(d.engine.redo(&mut d.state));
    assert_eq!(d.geometry(d.ok), rect(30, 50, 80, 24));

    // The widget itself never heard about any of it.
    assert_eq!(d.take(), Vec::<String>::new());
}

#[test]
fn selection_only_selects_but_never_moves_or_resizes() {
    let mut d = designer();

    d.engine
        .set_design_mode(Some(DesignMode::new(d.form).selection_only()))
        .expect("the form exists");
    assert!(
        !d.engine
            .widgets()
            .design_mode()
            .is_some_and(|mode| mode.is_editable())
    );

    // A drag selects the widget but leaves it where it was.
    d.drag(point(80, 70), point(110, 100));
    assert_eq!(d.engine.widgets().design_selection(), &[d.ok]);
    assert_eq!(d.engine.widgets().design_drag_outline(), None);
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));

    // Its handle resizes nothing.
    let handle = Handle::BottomRight.rect(rect(70, 60, 80, 24));
    let grab = point(handle.x + 2, handle.y + 2);

    d.drag(grab, point(grab.x + 30, grab.y + 30));
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));

    assert!(!d.engine.undo_stack().can_undo());
    assert!(d.changes().is_empty());
}

#[test]
fn a_small_wobble_is_not_a_drag() {
    let mut d = designer();

    d.design();
    d.drag(point(80, 70), point(82, 71));

    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
    assert!(!d.engine.undo_stack().can_undo());
}

/// The widgets `DesignActivated` was reported for.
fn activated(d: &Designer) -> Vec<WidgetId> {
    d.state
        .engine
        .iter()
        .filter_map(|event| match event {
            EngineEvent::DesignActivated { id } => Some(*id),
            _ => None,
        })
        .collect()
}

/// Presses the left button a second time, drags to a point, and releases there.
fn second_click(d: &mut Designer, from: Point, to: Point) {
    let button = MouseButton::Left;

    d.press(from.x, from.y);
    d.release(from.x, from.y);
    d.send(InputEvent::MouseDown {
        position: from,
        button,
        clicks: 2,
    });
    d.motion(to.x, to.y);
    d.send(InputEvent::MouseUp {
        position: to,
        button,
        clicks: 2,
    });
}

#[test]
fn a_double_click_activates_the_widget() {
    let mut d = designer();

    d.design();
    d.press(80, 70);
    d.release(80, 70);
    assert!(activated(&d).is_empty());

    second_click(&mut d, point(80, 70), point(81, 70));
    assert_eq!(activated(&d), [d.ok]);
    assert_eq!(d.engine.widgets().design_selection(), &[d.ok]);
    assert!(!d.engine.undo_stack().can_undo());

    // The form's background activates the form.
    second_click(&mut d, point(60, 180), point(60, 180));
    assert_eq!(activated(&d), [d.ok, d.form]);
}

#[test]
fn a_second_click_that_drags_moves_instead() {
    let mut d = designer();

    d.design_unsnapped();
    second_click(&mut d, point(80, 70), point(90, 80));
    d.pump();
    assert!(activated(&d).is_empty());
    assert_eq!(d.geometry(d.ok), rect(30, 30, 80, 24));
}

#[test]
fn a_double_click_activates_when_nothing_can_be_dragged() {
    let mut d = designer();

    d.engine
        .set_design_mode(Some(DesignMode::new(d.form).selection_only()))
        .unwrap();
    second_click(&mut d, point(80, 70), point(80, 70));
    d.pump();
    assert_eq!(activated(&d), [d.ok]);
}

#[test]
fn a_handle_resizes_and_undo_takes_it_back() {
    let mut d = designer();

    d.design();
    d.press(80, 70);
    d.release(80, 70);

    // `ok` is at (70, 60) in the window; its lower right-hand handle straddles the outline.
    let handle = Handle::BottomRight.rect(rect(70, 60, 80, 24));
    let grab = point(handle.x + 2, handle.y + 2);

    assert_eq!(
        d.engine.widgets().design_handle_at(grab.x, grab.y),
        Some((d.ok, Handle::BottomRight))
    );

    d.motion(grab.x, grab.y);
    assert_eq!(d.engine.widgets().pointer_shape(), PointerShape::ResizeNWSE);

    d.drag(grab, point(grab.x + 10, grab.y + 6));

    assert_eq!(d.geometry(d.ok), rect(20, 20, 90, 30));
    assert_eq!(d.changes(), vec![(d.ok, DesignChangeKind::Resized)]);
    assert_eq!(
        d.engine.undo_stack().undo_description(),
        Some("Resize".to_string())
    );

    assert!(d.engine.undo(&mut d.state));
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
}

#[test]
fn the_forms_own_handles_resize_it_from_outside() {
    let mut d = designer();

    d.design();
    d.press(60, 180);
    d.release(60, 180);
    assert_eq!(d.engine.widgets().design_selection(), &[d.form]);

    // The form's right-hand handle lies partly outside the form, over the window.
    let handle = Handle::Right.rect(rect(50, 40, 200, 150));
    let grab = point(handle.x + 4, handle.y + 2);

    assert!(grab.x >= 250);
    d.drag(grab, point(grab.x + 20, grab.y));

    assert_eq!(d.geometry(d.form), rect(50, 40, 220, 150));

    // Dragging the form itself does not move it.
    d.drag(point(60, 180), point(100, 200));
    assert_eq!(d.geometry(d.form), rect(50, 40, 220, 150));
}

#[test]
fn dropping_on_a_container_reparents_and_undo_restores_the_place() {
    let mut d = designer();

    d.design();

    let boxed = d.boxed;

    d.engine.widgets().set_design_container(boxed, true);
    assert!(d.engine.widgets().is_design_container(boxed));

    // Drag `ok` by (100, 40): the pointer ends over the box at (180, 110).
    d.drag(point(80, 70), point(180, 110));

    assert_eq!(d.parent(d.ok), d.boxed);
    // The window position (170, 100) is (0, 40) inside the box at (170, 60).
    assert_eq!(d.geometry(d.ok), rect(0, 40, 80, 24));
    assert_eq!(d.changes(), vec![(d.ok, DesignChangeKind::Reparented)]);
    assert!(d.state.engine.iter().any(|event| matches!(
        event,
        EngineEvent::WidgetReparented { id, .. } if *id == d.ok
    )));

    assert!(d.engine.undo(&mut d.state));
    assert_eq!(d.parent(d.ok), d.form);
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
    assert_eq!(d.engine.widgets().stacking_index(d.ok), Some(0));

    assert!(d.engine.redo(&mut d.state));
    assert_eq!(d.parent(d.ok), d.boxed);
}

#[test]
fn a_leaf_under_the_pointer_is_not_a_container() {
    let mut d = designer();

    d.design();

    // Dropped over `cancel`, `ok` stays in the form: a field is not a container.
    d.drag(point(80, 70), point(84, 108));

    assert_eq!(d.parent(d.ok), d.form);
    assert_eq!(d.changes(), vec![(d.ok, DesignChangeKind::Moved)]);
}

#[test]
fn a_drag_inside_a_layout_reorders_the_children() {
    let mut d = designer();
    let (form, ok, cancel, boxed) = (d.form, d.ok, d.cancel, d.boxed);

    d.engine
        .widgets()
        .get_mut(form)
        .unwrap()
        .set_layout(Box::new(Column::new().spacing(4)));
    d.draw();
    d.design();

    // The column stacks ok, cancel, boxed from the top of the form.
    assert_eq!(d.geometry(ok).y, 0);
    assert_eq!(d.geometry(cancel).y, 28);

    // Drop `ok` below the middle of `cancel` and above the middle of the box.
    d.drag(point(60, 50), point(60, 95));

    assert_eq!(d.engine.widgets().children_of(form), &[cancel, ok, boxed]);
    assert_eq!(d.changes(), vec![(ok, DesignChangeKind::Restacked)]);
    assert_eq!(
        d.engine.undo_stack().undo_description(),
        Some("Reorder".to_string())
    );

    d.draw();
    assert_eq!(d.geometry(cancel).y, 0);
    assert_eq!(d.geometry(ok).y, 28);

    assert!(d.engine.undo(&mut d.state));
    assert_eq!(d.engine.widgets().children_of(form), &[ok, cancel, boxed]);
}

#[test]
fn a_selection_moves_together_as_one_undo_step() {
    let mut d = designer();

    d.design();

    let (ok, cancel) = (d.ok, d.cancel);

    d.engine.widgets().set_design_selection(&[ok, cancel]);
    d.drag(point(80, 70), point(80, 80));

    assert_eq!(d.geometry(ok), rect(20, 30, 80, 24));
    assert_eq!(d.geometry(cancel), rect(20, 70, 80, 24));
    assert_eq!(d.engine.undo_stack().undo_len(), 1);
    assert_eq!(
        d.engine.undo_stack().undo_description(),
        Some("Edit 2 widgets".to_string())
    );

    assert!(d.engine.undo(&mut d.state));
    assert_eq!(d.geometry(ok), rect(20, 20, 80, 24));
    assert_eq!(d.geometry(cancel), rect(20, 60, 80, 24));
}

#[test]
fn a_moved_widget_snaps_to_its_siblings_and_shows_guides() {
    let mut d = designer();

    d.design();

    // Move `ok` down and 2 pixels right: its left edge is near `cancel`'s, and its bottom edge
    // one pixel short of `cancel`'s top.
    d.press(80, 70);
    d.motion(82, 85);

    assert_eq!(
        d.engine.widgets().design_drag_outline(),
        Some(rect(70, 76, 80, 24))
    );

    // A vertical guide along the shared left edge, and a horizontal one where the bottom of
    // `ok` meets the top of `cancel`.
    let guides = d.engine.widgets().design_guides().to_vec();

    assert!(guides.contains(&rect(70, 76, 1, 48)));
    assert!(guides.contains(&rect(70, 100, 80, 1)));

    d.release(82, 85);
    assert_eq!(d.geometry(d.ok), rect(20, 36, 80, 24));
    assert!(d.engine.widgets().design_guides().is_empty());
}

#[test]
fn snapping_can_be_turned_off() {
    let mut d = designer();
    let form = d.form;

    d.engine
        .set_design_mode(Some(DesignMode::new(form).with_snap_distance(0)))
        .unwrap();
    d.press(80, 70);
    d.motion(82, 85);

    assert_eq!(
        d.engine.widgets().design_drag_outline(),
        Some(rect(72, 75, 80, 24))
    );
    assert!(d.engine.widgets().design_guides().is_empty());
}

#[test]
fn a_moved_widget_snaps_to_the_grid_where_nothing_lines_up() {
    let mut d = designer();
    let form = d.form;

    d.engine
        .set_design_mode(Some(
            DesignMode::new(form).with_snap_distance(0).with_grid(8),
        ))
        .unwrap();

    // 5 across and 3 down puts `ok` at 25, 23 in the form: the nearest grid point is 24, 24.
    d.press(80, 70);
    d.motion(85, 73);

    assert_eq!(
        d.engine.widgets().design_drag_outline(),
        Some(rect(74, 64, 80, 24))
    );
    assert!(d.engine.widgets().design_guides().is_empty());

    d.release(85, 73);
    assert_eq!(d.geometry(d.ok), rect(24, 24, 80, 24));
}

#[test]
fn a_neighbor_wins_over_the_grid() {
    let mut d = designer();
    let form = d.form;

    d.engine
        .set_design_mode(Some(DesignMode::new(form).with_grid(8)))
        .unwrap();

    // As in the sibling test: the left edge lines up with `cancel`, and the bottom meets its
    // top at 36, which is off the grid.
    d.press(80, 70);
    d.motion(82, 85);

    assert_eq!(
        d.engine.widgets().design_drag_outline(),
        Some(rect(70, 76, 80, 24))
    );
    assert_eq!(d.engine.widgets().design_guides().len(), 2);
}

#[test]
fn holding_alt_turns_snapping_off_while_dragging() {
    let mut d = designer();
    let form = d.form;

    d.engine
        .set_design_mode(Some(DesignMode::new(form).with_grid(8)))
        .unwrap();
    d.press(80, 70);
    d.send(InputEvent::ModifiersChanged(Modifiers::ALT));
    d.motion(82, 85);

    assert_eq!(
        d.engine.widgets().design_drag_outline(),
        Some(rect(72, 75, 80, 24))
    );
    assert!(d.engine.widgets().design_guides().is_empty());

    // Letting go of Alt snaps again at the next motion.
    d.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    d.motion(82, 86);

    assert_eq!(
        d.engine.widgets().design_drag_outline(),
        Some(rect(70, 76, 80, 24))
    );
}

#[test]
fn the_guides_are_drawn_dotted() {
    let mut d = designer();

    d.design();
    d.press(80, 70);
    d.motion(82, 85);
    d.backend.frame_fills.clear();
    d.draw();

    // The vertical guide at x 70 from y 76: every other pixel.
    assert!(
        d.backend
            .frame_fills
            .contains(&(rect(70, 76, 1, 1), Color::GRAY))
    );
    assert!(
        d.backend
            .frame_fills
            .contains(&(rect(70, 78, 1, 1), Color::GRAY))
    );
    assert!(
        !d.backend
            .frame_fills
            .contains(&(rect(70, 77, 1, 1), Color::GRAY))
    );
    assert!(
        !d.backend
            .frame_fills
            .contains(&(rect(70, 76, 1, 48), Color::GRAY))
    );
}

#[test]
fn the_designer_shows_its_own_guides_between_drags() {
    let mut d = designer();
    let guide = rect(70, 40, 1, 150);

    // Not in run mode.
    assert!(!d.engine.widgets().show_design_guides(vec![guide]));

    d.design();
    assert!(d.engine.widgets().show_design_guides(vec![guide]));
    assert_eq!(d.engine.widgets().design_guides(), &[guide]);

    // A drag in progress keeps its own guides.
    d.press(80, 70);
    d.motion(82, 85);
    assert!(!d.engine.widgets().show_design_guides(Vec::new()));
    assert_eq!(d.engine.widgets().design_guides().len(), 2);
}

#[test]
fn the_overlay_draws_the_outline_and_handles_over_the_frame() {
    let mut d = designer();

    d.design();
    d.press(80, 70);
    d.release(80, 70);
    d.backend.frame_fills.clear();
    d.backend.painted.clear();
    d.draw();

    let bounds = rect(70, 60, 80, 24);

    for bar in selection_outline(bounds) {
        assert!(d.backend.frame_fills.contains(&(bar, Color::BLACK)));
    }

    for handle in Handle::ALL {
        assert!(
            d.backend
                .frame_fills
                .contains(&(handle.rect(bounds), Color::BLACK))
        );
    }

    // Selecting repainted no widget: the overlay goes over the cached textures.
    assert!(d.backend.painted.is_empty());

    // In run mode the overlay is gone.
    d.engine.set_design_mode(None).unwrap();
    d.backend.frame_fills.clear();
    d.draw();
    assert!(d.backend.frame_fills.is_empty());
}

#[test]
fn a_composites_part_selects_the_composite() {
    let mut d = designer();
    let form = d.form;
    let pair = d.engine.add_child_widget(
        form,
        Pair {
            core: WidgetCore::new(point(20, 100), size(80, 24)),
            parts: PartList::new(),
            log: d.state.log.clone(),
        },
    );
    let inner = d.engine.widgets().part(pair, "inner").expect("the part");

    d.draw();
    d.design();

    assert!(d.engine.widgets().is_part(inner));
    assert_eq!(d.engine.widgets().design_hit(80, 150), Some(pair));

    d.press(80, 150);
    d.release(80, 150);
    assert_eq!(d.engine.widgets().design_selection(), &[pair]);

    // A part cannot be selected or moved out of its composite.
    assert!(!d.engine.widgets().set_design_selection(&[pair, inner]));
    assert!(matches!(
        DesignEdit::reparent(d.engine.widgets(), inner, form, None, point(0, 0)),
        Err(Error::Tree { .. })
    ));
}

#[test]
fn the_designer_edits_properties_with_undo() {
    let mut d = designer();
    let ok = d.ok;

    d.design();

    let edit = DesignEdit::property(
        d.engine.widgets(),
        ok,
        "text",
        PropertyValue::Text("Save".to_string()),
    )
    .unwrap();

    assert_eq!(edit.describe(), "Change text");
    d.engine.push_command(edit, &mut d.state);

    let text = |d: &mut Designer| d.engine.widgets().get(ok).unwrap().properties()[0].clone();

    d.pump();
    assert_eq!(text(&mut d), Property::text("text", "Save"));
    assert_eq!(d.changes(), vec![(ok, DesignChangeKind::Property)]);

    d.engine.undo(&mut d.state);
    assert_eq!(text(&mut d), Property::text("text", "ok"));

    assert!(matches!(
        DesignEdit::property(d.engine.widgets(), ok, "nope", PropertyValue::Bool(true)),
        Err(Error::Property { .. })
    ));
}

#[test]
fn the_designer_chooses_a_layout_and_its_settings_with_undo() {
    let mut d = designer();
    let (form, ok) = (d.form, d.ok);

    d.design();

    // A row with spacing 6 and margin 10.
    let row = LayoutSpec::new(2, vec![6, 10]);
    let edit = DesignEdit::layout(d.engine.widgets(), form, row.clone()).unwrap();

    d.engine.push_command(edit, &mut d.state);
    d.draw();

    assert!(d.engine.widgets().get(form).unwrap().has_layout());
    assert_eq!(d.geometry(ok), rect(10, 10, 80, 24));
    assert_eq!(d.geometry(d.cancel).x, 96);

    // Change the spacing: the edit reads the row as the state before.
    let wider = LayoutSpec::new(2, vec![20, 10]);
    let edit = DesignEdit::layout(d.engine.widgets(), form, wider).unwrap();

    assert!(matches!(&edit, DesignEdit::Layout { before, .. } if *before == row));
    d.engine.push_command(edit, &mut d.state);
    d.draw();
    assert_eq!(d.geometry(d.cancel).x, 110);

    // Stretch and alignment of one child.
    let params = LayoutParams {
        stretch: 1,
        alignment: Alignment::new(Align::Fill, Align::End),
        margin: Margin::all(2),
    };
    let edit = DesignEdit::layout_params(d.engine.widgets(), ok, params).unwrap();

    d.engine.push_command(edit, &mut d.state);
    d.pump();
    assert_eq!(d.engine.widgets().get(ok).unwrap().layout_params(), params);
    assert_eq!(
        d.changes(),
        vec![
            (form, DesignChangeKind::Layout),
            (form, DesignChangeKind::Layout),
            (ok, DesignChangeKind::LayoutParams),
        ]
    );

    d.engine.undo(&mut d.state);
    assert_eq!(
        d.engine.widgets().get(ok).unwrap().layout_params(),
        LayoutParams::default()
    );

    d.engine.undo(&mut d.state);
    d.engine.undo(&mut d.state);
    assert!(!d.engine.widgets().get(form).unwrap().has_layout());

    // The children are back where they were before the row arranged them.
    d.draw();
    assert_eq!(d.geometry(ok), rect(20, 20, 80, 24));
    assert_eq!(d.geometry(d.cancel), rect(20, 60, 80, 24));
    assert_eq!(d.geometry(d.boxed), rect(120, 20, 60, 100));

    // Redo arranges them as the row did the first time, and undo takes it back again.
    assert!(d.engine.redo(&mut d.state));
    d.draw();
    assert_eq!(d.geometry(ok), rect(10, 10, 80, 24));
    assert_eq!(d.geometry(d.cancel).x, 96);

    assert!(d.engine.undo(&mut d.state));
    d.draw();
    assert_eq!(d.geometry(ok), rect(20, 20, 80, 24));
    assert_eq!(d.geometry(d.cancel), rect(20, 60, 80, 24));

    // An unknown layout kind is refused, and the container keeps no layout.
    let bad =
        DesignEdit::layout(d.engine.widgets(), form, LayoutSpec::new(99, Vec::new())).unwrap();

    assert!(matches!(
        d.engine.widgets().apply_design_edit(&bad),
        Err(Error::Property { .. })
    ));
}

#[test]
fn a_removed_widget_leaves_the_selection() {
    let mut d = designer();

    d.design();

    let (ok, cancel) = (d.ok, d.cancel);

    d.engine.widgets().set_design_selection(&[ok, cancel]);
    d.engine.widgets().remove(ok).unwrap();

    assert_eq!(d.engine.widgets().design_selection(), &[cancel]);
}

#[test]
fn an_unknown_form_is_refused() {
    let mut d = designer();

    assert!(matches!(
        d.engine.set_design_mode(Some(DesignMode::new(999))),
        Err(Error::UnknownWidget { id: 999 })
    ));
    assert!(d.engine.design_mode().is_none());
}

#[test]
fn edits_undo_after_leaving_design_mode() {
    let mut d = designer();

    d.design();
    d.drag(point(80, 70), point(90, 100));
    d.engine.set_design_mode(None).unwrap();

    assert!(d.engine.undo(&mut d.state));
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
}

#[test]
fn a_designed_form_answers_no_mnemonic() {
    let mut d = designer();
    let (ok, boxed) = (d.ok, d.boxed);

    for id in [ok, boxed] {
        d.engine
            .widgets()
            .get_as_mut::<Probe>(id)
            .expect("a probe")
            .mnemonic = Some('o');
    }

    // In run mode the two widgets share a mnemonic; in design mode neither has one.
    assert_eq!(
        d.engine.widgets().mnemonic_conflicts(),
        vec![('o', vec![ok, boxed])]
    );

    d.design();
    assert!(d.engine.widgets().mnemonic_conflicts().is_empty());

    d.send(InputEvent::KeyDown {
        key: Key::Char('o'),
        modifiers: Modifiers::ALT,
        repeat: false,
    });
    assert_eq!(d.take(), Vec::<String>::new());
    assert_eq!(d.engine.widgets().focused(), None);
}

#[test]
fn dragging_a_selected_child_of_a_selected_container_moves_the_container() {
    let mut d = designer();
    let (ok, boxed) = (d.ok, d.boxed);
    let mut inner = probe("inner", point(10, 10), &d.state.log);

    inner.set_size(size(40, 20));

    let inner = d.engine.add_child_widget(boxed, inner);

    d.draw();
    d.design_unsnapped();
    d.engine.widgets().set_design_selection(&[boxed, inner]);

    // `inner` is at (180, 70) in the window.  It moves with the box, which keeps its size.
    d.drag(point(185, 75), point(165, 85));

    assert_eq!(d.geometry(boxed), rect(100, 30, 60, 100));
    assert_eq!(d.geometry(inner), rect(10, 10, 40, 20));
    assert_eq!(d.parent(inner), boxed);
    assert_eq!(d.changes(), vec![(boxed, DesignChangeKind::Moved)]);

    assert!(d.engine.undo(&mut d.state));
    assert_eq!(d.geometry(boxed), rect(120, 20, 60, 100));

    // With the form's root selected too, a child still moves: the root itself never does.
    let form = d.form;

    d.engine.widgets().set_design_selection(&[form, ok]);
    d.drag(point(80, 70), point(80, 90));

    assert_eq!(d.geometry(ok), rect(20, 40, 80, 24));
    assert_eq!(d.geometry(form), rect(50, 40, 200, 150));
}

#[test]
fn undoing_a_drop_into_a_layout_restores_the_size() {
    let mut d = designer();
    let (ok, boxed) = (d.ok, d.boxed);

    // The box is a column, and `ok` stretches to the height of whatever column it is in.
    d.engine
        .widgets()
        .get_mut(boxed)
        .unwrap()
        .set_layout(Box::new(Column::new()));
    d.engine
        .widgets()
        .get_mut(ok)
        .unwrap()
        .set_layout_params(LayoutParams {
            stretch: 1,
            alignment: Alignment::new(Align::Fill, Align::Fill),
            margin: Margin::all(0),
        });
    d.draw();
    d.design_unsnapped();

    d.drag(point(80, 70), point(180, 110));
    d.draw();

    assert_eq!(d.parent(ok), boxed);
    assert_eq!(d.geometry(ok), rect(0, 0, 80, 100));

    assert!(d.engine.undo(&mut d.state));
    d.draw();
    assert_eq!(d.parent(ok), d.form);
    assert_eq!(d.geometry(ok), rect(20, 20, 80, 24));

    assert!(d.engine.redo(&mut d.state));
    d.draw();
    assert_eq!(d.geometry(ok), rect(0, 0, 80, 100));
}

#[test]
fn a_covered_handle_leaves_the_press_to_what_covers_it() {
    let mut d = designer();
    let ok = d.ok;

    // A palette of the designer, drawn after the form, over `ok`'s lower right-hand corner.
    let cover = probe("cover", point(140, 75), &d.state.log);

    d.engine.add_widget(cover);
    d.draw();
    d.design();
    d.engine.widgets().set_design_selection(&[ok]);

    let handle = Handle::BottomRight.rect(rect(70, 60, 80, 24));
    let grab = point(handle.x + 2, handle.y + 2);

    assert_eq!(d.engine.widgets().design_handle_at(grab.x, grab.y), None);

    d.motion(grab.x, grab.y);
    assert_eq!(d.engine.widgets().pointer_shape(), PointerShape::Arrow);

    d.take();
    d.drag(grab, point(grab.x + 10, grab.y + 6));

    assert!(d.take().iter().any(|line| line.starts_with("cover:")));
    assert_eq!(d.geometry(ok), rect(20, 20, 80, 24));
    assert_eq!(d.engine.undo_stack().undo_len(), 0);

    // A handle nothing covers still works, until a modal dialog shuts the form out.
    let free = Handle::TopLeft.rect(rect(70, 60, 80, 24));

    assert_eq!(
        d.engine.widgets().design_handle_at(free.x + 2, free.y + 2),
        Some((ok, Handle::TopLeft))
    );

    let tool = d.tool;

    d.engine.widgets().open_modal(tool).unwrap();
    assert_eq!(
        d.engine.widgets().design_handle_at(free.x + 2, free.y + 2),
        None
    );
}

#[test]
fn a_rejected_layout_keeps_the_layout_the_container_had() {
    let mut d = designer();
    let form = d.form;

    d.design();

    let row = LayoutSpec::new(2, vec![6, 10]);
    let edit = DesignEdit::layout(d.engine.widgets(), form, row.clone()).unwrap();

    d.engine.push_command(edit, &mut d.state);

    for bad in [
        LayoutSpec::new(99, Vec::new()),
        LayoutSpec::new(1, vec![-1, 0]),
    ] {
        let edit = DesignEdit::layout(d.engine.widgets(), form, bad).unwrap();

        assert!(matches!(
            d.engine.widgets().apply_design_edit(&edit),
            Err(Error::Property { .. })
        ));

        // Still the row, with its spacing and margin.
        let now = DesignEdit::layout(d.engine.widgets(), form, LayoutSpec::default()).unwrap();

        assert!(matches!(&now, DesignEdit::Layout { before, .. } if *before == row));
    }
}

#[test]
fn a_selection_dragged_inside_a_layout_stays_where_the_layout_put_it() {
    let mut d = designer();
    let (form, ok, cancel) = (d.form, d.ok, d.cancel);

    d.engine
        .widgets()
        .get_mut(form)
        .unwrap()
        .set_layout(Box::new(Column::new().spacing(4)));
    d.draw();
    d.design();
    d.engine.widgets().set_design_selection(&[ok, cancel]);

    let (ok_before, cancel_before) = (d.geometry(ok), d.geometry(cancel));

    d.drag(point(60, 50), point(90, 60));
    d.draw();

    assert_eq!(d.geometry(ok), ok_before);
    assert_eq!(d.geometry(cancel), cancel_before);
    assert_eq!(d.engine.undo_stack().undo_len(), 0);
    assert!(d.changes().is_empty());
}

#[test]
fn a_drop_in_a_right_to_left_row_counts_from_the_right() {
    let mut d = designer();
    let (form, ok, cancel, boxed) = (d.form, d.ok, d.cancel, d.boxed);

    {
        let widgets = d.engine.widgets();

        widgets.get_mut(boxed).unwrap().set_size(size(30, 100));
        widgets
            .get_mut(form)
            .unwrap()
            .set_layout(Box::new(Row::new()));
        widgets
            .set_widget_direction(form, Some(LayoutDirection::Rtl))
            .unwrap();
    }

    d.draw();
    d.design();

    // The row runs from the right: `ok`, then `cancel` to its left, then the box.
    assert_eq!(d.geometry(ok).x, 120);
    assert_eq!(d.geometry(cancel).x, 40);
    assert_eq!(d.geometry(boxed).x, 10);

    // Drop `ok` between `cancel` and the box: second from the right.
    d.drag(point(180, 50), point(100, 50));

    assert_eq!(d.engine.widgets().children_of(form), &[cancel, ok, boxed]);
}

#[test]
fn a_drag_on_the_forms_background_selects_what_the_rectangle_encloses() {
    let mut d = designer();

    d.design();
    d.press(60, 50);
    d.motion(160, 130);

    // `ok` and `cancel` lie wholly inside; `boxed` only partly, so it is left out.
    assert_eq!(
        d.engine.widgets().design_marquee_rect(),
        Some(rect(60, 50, 100, 80))
    );
    assert_eq!(d.engine.widgets().design_drag_outline(), None);
    assert_eq!(d.engine.widgets().design_selection(), &[d.ok, d.cancel]);

    d.release(160, 130);

    assert_eq!(d.engine.widgets().design_marquee_rect(), None);
    assert_eq!(d.engine.widgets().design_selection(), &[d.ok, d.cancel]);
    assert!(!d.engine.undo_stack().can_undo());
    assert!(d.changes().is_empty());
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
}

#[test]
fn a_rectangle_drawn_backwards_selects_the_same() {
    let mut d = designer();

    d.design();
    d.drag(point(160, 130), point(60, 50));

    assert_eq!(d.engine.widgets().design_selection(), &[d.ok, d.cancel]);
}

#[test]
fn a_rectangle_enclosing_nothing_selects_nothing() {
    let mut d = designer();

    d.design();
    d.drag(point(80, 70), point(80, 70));
    d.drag(point(60, 170), point(100, 185));

    assert!(d.engine.widgets().design_selection().is_empty());
}

#[test]
fn shift_adds_the_rectangle_to_the_selection() {
    let mut d = designer();

    d.design();
    d.drag(point(200, 100), point(200, 100));
    assert_eq!(d.engine.widgets().design_selection(), &[d.boxed]);

    d.send(InputEvent::ModifiersChanged(Modifiers::SHIFT));
    d.drag(point(60, 50), point(160, 90));
    d.send(InputEvent::ModifiersChanged(Modifiers::empty()));

    assert_eq!(d.engine.widgets().design_selection(), &[d.boxed, d.ok]);
}

#[test]
fn selection_only_still_draws_a_selection_rectangle() {
    let mut d = designer();

    d.engine
        .set_design_mode(Some(DesignMode::new(d.form).selection_only()))
        .expect("the form exists");
    d.drag(point(60, 50), point(160, 130));

    assert_eq!(d.engine.widgets().design_selection(), &[d.ok, d.cancel]);
}

#[test]
fn a_live_drag_moves_the_widget_with_the_pointer_and_records_one_edit() {
    let mut d = designer();

    d.engine
        .set_design_mode(Some(
            DesignMode::new(d.form)
                .with_snap_distance(0)
                .follow_drawing_mode(),
        ))
        .expect("the form exists");
    d.press(80, 70);
    d.motion(85, 80);
    d.motion(90, 100);

    // The widget follows the pointer, and the outline is not drawn.
    assert_eq!(d.geometry(d.ok), rect(30, 50, 80, 24));
    assert!(d.changes().is_empty());

    d.release(90, 100);

    assert_eq!(d.geometry(d.ok), rect(30, 50, 80, 24));
    assert_eq!(d.changes(), vec![(d.ok, DesignChangeKind::Moved)]);
    assert_eq!(d.engine.undo_stack().undo_len(), 1);

    assert!(d.engine.undo(&mut d.state));
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
}

#[test]
fn a_live_resize_follows_the_pointer() {
    let mut d = designer();

    d.engine
        .set_design_mode(Some(DesignMode::new(d.form).follow_drawing_mode()))
        .expect("the form exists");
    d.drag(point(80, 70), point(80, 70));

    let handle = Handle::BottomRight.rect(rect(70, 60, 80, 24));
    let grab = point(handle.x + 2, handle.y + 2);

    d.press(grab.x, grab.y);
    d.motion(grab.x + 20, grab.y + 10);
    assert_eq!(d.geometry(d.ok), rect(20, 20, 100, 34));

    d.release(grab.x + 20, grab.y + 10);
    assert_eq!(d.geometry(d.ok), rect(20, 20, 100, 34));
    assert_eq!(d.engine.undo_stack().undo_len(), 1);
}

#[test]
fn outline_drawing_mode_keeps_the_widget_still_until_the_release() {
    let mut d = designer();

    d.engine.set_drawing_mode(DrawingMode::Outline);
    d.engine
        .set_design_mode(Some(
            DesignMode::new(d.form)
                .with_snap_distance(0)
                .follow_drawing_mode(),
        ))
        .expect("the form exists");
    d.press(80, 70);
    d.motion(90, 100);

    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
    assert_eq!(
        d.engine.widgets().design_drag_outline(),
        Some(rect(80, 90, 80, 24))
    );

    d.release(90, 100);
    assert_eq!(d.geometry(d.ok), rect(30, 50, 80, 24));
}

#[test]
fn leaving_design_mode_during_a_live_drag_puts_the_widget_back() {
    let mut d = designer();

    d.engine
        .set_design_mode(Some(
            DesignMode::new(d.form)
                .with_snap_distance(0)
                .follow_drawing_mode(),
        ))
        .expect("the form exists");
    d.press(80, 70);
    d.motion(90, 100);
    assert_eq!(d.geometry(d.ok), rect(30, 50, 80, 24));

    d.engine.set_design_mode(None).expect("run mode");
    assert_eq!(d.geometry(d.ok), rect(20, 20, 80, 24));
}
