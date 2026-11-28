// Popover Tests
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

//! Tests that drive a popover through a headless engine, frame by frame, the way `Engine::run`
//! does: input is dispatched, the frame is drawn (which settles closes), and the queued events
//! reach the callbacks.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::engine::Engine;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::Painter;
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_extra_widgets::popover::{self, BORDER, NOTCH, Popover, PopoverCallbacks, Side};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    /// One entry per popover event: `"opened"` or the close reason.
    events: Vec<String>,
    /// Clicks on the page button, behind the popover.
    page_clicks: u32,
}

/// A content `Widget` that closes its popover when it receives the key `x`.
#[derive(Debug)]
struct Closer {
    core: WidgetCore,
    popover: WidgetId,
}

impl Widget for Closer {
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

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::KeyPressed {
            key: Key::Char('x'),
            ..
        } = event
        {
            popover::request_close(ctx, self.popover);
            return Propagation::Stop;
        }

        Propagation::Continue
    }
}

/// A 400 by 300 window: the anchor button, a page button far from it, and a popover holding a
/// text field.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    anchor: WidgetId,
    page: WidgetId,
    popover: WidgetId,
    field: WidgetId,
}

impl Fixture {
    /// Builds the window with the anchor at `(40, anchor_y)`.
    ///
    /// # Arguments
    ///
    /// * `anchor_y` - The anchor's top edge.
    /// * `modal` - Whether the popover is modal.
    fn new(anchor_y: i32, modal: bool) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 30);
        let mut due = Button::new("Due").at(40, anchor_y).size(120, 24);

        // Buttons take no focus by default; this anchor does, so the focus can come back to it.
        due.set_behavior(due.behavior() | Behavior::FOCUSABLE);
        let anchor = engine.add_widget(due);
        let page = engine.add_widget(Button::new("Page").at(280, 140).size(100, 24));
        let popover = engine.add_widget(
            Popover::new(Box::new(Panel::new()))
                .anchor(anchor)
                .modal(modal)
                .size(180, 100),
        );
        let content = content_of(&mut engine, popover);
        let field = engine.add_child_widget(content, TextField::new().at(10, 10).size(150, 24));

        engine.on_open(popover, |log: &mut Log, _ui, _id| {
            log.events.push("opened".into());
        });
        engine.on_close(popover, |log: &mut Log, _ui, _id, reason| {
            log.events.push(format!("{reason:?}"));
        });
        engine.on_click(page, |log: &mut Log, _ui| log.page_clicks += 1);

        Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::default(),
            anchor,
            page,
            popover,
            field,
        }
    }

    /// Opens the popover and runs a frame.
    fn open(&mut self) {
        Popover::open(self.engine.widgets(), self.popover).unwrap();
        self.frame();
    }

    /// Draws a frame and delivers what it queued, as one turn of `Engine::run`.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Clicks the left button at a window position.
    fn click(&mut self, x: i32, y: i32) {
        let position = point(x, y);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Returns the popover.
    fn popover(&mut self) -> &Popover {
        let id = self.popover;

        self.engine.widgets().get_as::<Popover>(id).unwrap()
    }

    /// Returns and clears the popover events seen so far.
    fn events(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log.events)
    }
}

/// Returns a popover's content part.
fn content_of(engine: &mut Engine<Log>, popover: WidgetId) -> WidgetId {
    engine
        .widgets()
        .get_as::<Popover>(popover)
        .and_then(Popover::content)
        .unwrap()
}

#[test]
fn opens_below_its_anchor_announces_it_and_focuses_the_content() {
    let mut f = Fixture::new(20, false);

    f.open();

    let origin = f.popover().get_origin();

    assert!(f.popover().is_open());
    assert!(!f.popover().is_hidden());
    assert_eq!(f.popover().side(), Side::Below);
    // Centered on the anchor (x 40 + 60 = 100), directly under it (y 20 + 24 = 44).
    assert_eq!(origin, point(10, 44));
    assert_eq!(f.events(), vec!["opened"]);
    assert_eq!(f.engine.widgets().focused(), Some(f.field));
}

#[test]
fn the_content_fills_the_panel_below_the_notch() {
    let mut f = Fixture::new(20, false);

    f.open();

    let content = content_of(&mut f.engine, f.popover);
    let part = f.engine.widgets().get(content).unwrap();

    assert_eq!(part.get_origin(), point(1, NOTCH as i32 + 1));
    assert_eq!(part.get_size(), size(178, 100 - NOTCH - 2));
}

#[test]
fn flips_above_its_anchor_near_the_bottom_of_the_window() {
    let mut f = Fixture::new(260, false);

    f.open();

    assert_eq!(f.popover().side(), Side::Above);
    assert_eq!(f.popover().get_origin(), point(10, 160));

    // The content sits at the top now; the notch strip is along the bottom.
    let content = content_of(&mut f.engine, f.popover);

    assert_eq!(
        f.engine.widgets().get(content).unwrap().get_origin(),
        point(1, 1)
    );
}

#[test]
fn escape_closes_it_and_gives_the_focus_back_to_the_anchor() {
    let mut f = Fixture::new(20, false);

    f.open();
    f.events();
    f.key(Key::Escape);

    assert!(!f.popover().is_open());
    assert!(f.popover().is_hidden());
    assert!(!f.engine.widgets().is_popup_open(f.popover));
    assert_eq!(f.events(), vec!["Escape"]);
    assert_eq!(f.engine.widgets().focused(), Some(f.anchor));
}

#[test]
fn a_click_outside_closes_it_and_gives_the_focus_back_to_the_anchor() {
    let mut f = Fixture::new(20, false);

    f.open();
    f.events();
    f.click(330, 150);

    assert!(!f.popover().is_open());
    assert_eq!(f.events(), vec!["Outside"]);
    assert_eq!(f.engine.widgets().focused(), Some(f.anchor));
    // Modeless: the click also reached the page button.
    assert_eq!(f.log.page_clicks, 1);
}

#[test]
fn a_click_on_the_anchor_leaves_it_open() {
    let mut f = Fixture::new(20, false);

    f.open();
    f.events();
    f.click(60, 30);

    assert!(f.popover().is_open());
    assert!(f.events().is_empty());
}

#[test]
fn hiding_the_anchor_closes_it() {
    let mut f = Fixture::new(20, false);

    f.open();
    f.events();
    f.engine
        .widgets()
        .get_mut(f.anchor)
        .unwrap()
        .set_hidden(true);
    f.frame();

    assert!(!f.popover().is_open());
    assert_eq!(f.events(), vec!["AnchorHidden"]);
}

#[test]
fn the_application_closes_it_with_close() {
    let mut f = Fixture::new(20, false);

    f.open();
    f.events();

    assert!(Popover::close(f.engine.widgets(), f.popover));
    f.frame();

    assert!(!f.popover().is_open());
    assert!(f.popover().is_hidden());
    assert_eq!(f.events(), vec!["Programmatic"]);
    assert_eq!(f.engine.widgets().focused(), Some(f.anchor));
    // Closing a closed popover does nothing.
    assert!(!Popover::close(f.engine.widgets(), f.popover));
}

#[test]
fn the_content_closes_it_with_request_close() {
    let mut f = Fixture::new(20, false);
    let content = content_of(&mut f.engine, f.popover);
    let mut core = WidgetCore::new(point(10, 40), size(40, 20));

    core.set_event_mask(EventMask::KEYBOARD);
    let closer = f.engine.add_child_widget(
        content,
        Closer {
            core,
            popover: f.popover,
        },
    );

    f.open();
    f.events();
    f.engine.widgets().set_focus(closer);
    f.key(Key::Char('x'));

    assert!(!f.popover().is_open());
    assert_eq!(f.events(), vec!["Programmatic"]);
}

#[test]
fn typing_reaches_a_text_field_inside_it() {
    let mut f = Fixture::new(20, false);

    f.open();
    f.send(InputEvent::Text("Lunch".into()));

    let field = f.engine.widgets().get_as::<TextField>(f.field).unwrap();

    assert_eq!(field.text(), "Lunch");
    assert!(f.popover().is_open());
}

#[test]
fn a_modal_popover_blocks_outside_clicks_and_keeps_the_focus() {
    let mut f = Fixture::new(20, true);

    f.open();
    f.events();
    f.click(330, 150);

    assert!(f.popover().is_open());
    assert!(f.events().is_empty());
    assert_eq!(f.log.page_clicks, 0);
    assert!(f.engine.widgets().is_inert(f.page));

    // Tab cycles inside the popover; the anchor and the page are out of reach.
    f.key(Key::Tab);
    assert_ne!(f.engine.widgets().focused(), Some(f.page));
    assert_ne!(f.engine.widgets().focused(), Some(f.anchor));

    // Escape still closes it, and the window is usable again.
    f.key(Key::Escape);

    assert_eq!(f.events(), vec!["Escape"]);
    assert!(!f.engine.widgets().is_inert(f.page));
    assert_eq!(f.engine.widgets().focused(), Some(f.anchor));
}

#[test]
fn a_modeless_popover_leaves_the_rest_of_the_window_usable() {
    let mut f = Fixture::new(20, false);

    f.open();

    assert!(!f.engine.widgets().is_inert(f.page));
    assert!(!f.engine.widgets().is_inert(f.anchor));
}

#[test]
fn it_reopens_after_closing() {
    let mut f = Fixture::new(20, false);

    f.open();
    f.key(Key::Escape);
    f.open();

    assert!(f.popover().is_open());
    assert_eq!(f.events(), vec!["opened", "Escape", "opened"]);
}

#[test]
fn opening_twice_or_without_an_anchor_is_an_error() {
    let mut f = Fixture::new(20, false);

    f.open();
    assert!(Popover::open(f.engine.widgets(), f.popover).is_err());

    let loose = f
        .engine
        .add_widget(Popover::new(Box::new(Panel::new())).size(100, 60));

    assert!(Popover::open(f.engine.widgets(), loose).is_err());
    assert!(Popover::open(f.engine.widgets(), f.page).is_err());
}

#[test]
fn it_is_drawn_flat_with_a_border_and_a_notch_and_no_shadow() {
    let mut f = Fixture::new(20, false);

    f.open();

    let mut p = RecordingPainter::default();

    f.popover().paint(&mut p);

    let panel = Rect::new(0, NOTCH as i32, 180, 100 - NOTCH);

    assert!(p.calls.contains(&PaintCall::Rect(panel, BORDER)));
    // The notch's tip is one outlined point at the top of the strip, over the anchor's center.
    let tip = Point::new(90, 0);

    assert!(p.calls.contains(&PaintCall::Line(tip, tip, BORDER)));
    // Nothing is filled outside the panel but the backdrop: no shadow.
    assert!(p.calls.iter().all(|call| match call {
        PaintCall::FillRect(rect, _) => *rect == panel,
        _ => true,
    }));
}

#[test]
fn it_is_an_overlay_and_starts_hidden() {
    let popover = Popover::new(Box::new(Panel::new()));

    assert!(popover.behavior().contains(Behavior::OVERLAY));
    assert!(popover.is_hidden());
    assert!(!popover.is_open());
    assert!(!popover.is_modal());
    assert_eq!(popover.get_anchor(), None);
}

#[test]
fn closing_moves_the_focus_out_of_the_content_when_the_anchor_cannot_take_it() {
    let mut f = Fixture::new(20, false);

    f.engine
        .widgets()
        .get_mut(f.anchor)
        .unwrap()
        .set_behavior(Behavior::empty());
    f.open();
    assert_eq!(f.engine.widgets().focused(), Some(f.field));

    f.key(Key::Escape);

    assert_eq!(f.engine.widgets().focused(), None);
}
