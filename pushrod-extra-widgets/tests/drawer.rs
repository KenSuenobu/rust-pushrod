// Drawer Tests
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

//! Tests that drive a drawer through a headless engine, frame by frame, the way `Engine::run`
//! does: input is dispatched, the frame is drawn (which arranges the parts), and the queued
//! events reach the callbacks.

use std::time::{Duration, Instant};

use pushrod::action::{Action, Shortcut};
use pushrod::animation::DEFAULT_DURATION;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_extra_widgets::drawer::{
    self, Drawer, DrawerCallbacks, DrawerHeader, DrawerSide, GUTTER, HEADER_HEIGHT, SHOWN_WIDTH,
    STRIP,
};
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    /// One entry per drawer event: `"collapsed"`, `"expanded"`, or `"resized <width>"`.
    events: Vec<String>,
    /// One entry per animation event: `"started <property>"` or
    /// `"finished <property> <cancelled>"`.
    animations: Vec<String>,
}

/// A content `Widget` that asks its drawer to toggle when it receives the key `t`.
#[derive(Debug)]
struct Toggler {
    core: WidgetCore,
    drawer: WidgetId,
}

impl Widget for Toggler {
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
            key: Key::Char('t'),
            ..
        } = event
        {
            drawer::request_toggle(ctx, self.drawer);
            return Propagation::Stop;
        }

        Propagation::Continue
    }
}

/// A 400 by 200 window filled by a drawer whose pane is 150 pixels wide (or tall), holding a
/// text field, with Ctrl+D bound to toggling it.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    drawer: WidgetId,
    field: WidgetId,
}

impl Fixture {
    /// Builds the window.
    ///
    /// # Arguments
    ///
    /// * `side` - The side the pane is on.
    fn new(side: DrawerSide) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 200), 30);
        let drawer = engine.add_widget(
            Drawer::new(side, "Project", Box::new(Panel::new()))
                .size(400, 200)
                .width(if side == DrawerSide::Bottom { 80 } else { 150 }),
        );
        let content = engine
            .widgets()
            .get_as::<Drawer>(drawer)
            .and_then(Drawer::content)
            .unwrap();
        let field = engine.add_child_widget(content, TextField::new().at(4, 4).size(100, 24));
        let toggle = engine.add_action(
            Action::new("Toggle project drawer")
                .shortcut(Shortcut::new(Key::Char('d'), Modifiers::CTRL)),
        );

        engine.toggle_on_action(drawer, toggle);
        engine.on_toggle(drawer, |log: &mut Log, _ui, collapsed| {
            log.events
                .push(if collapsed { "collapsed" } else { "expanded" }.into());
        });
        engine.on_resize(drawer, |log: &mut Log, _ui, _id, width| {
            log.events.push(format!("resized {width}"));
        });
        engine.on_engine_event(|log: &mut Log, _ui, event| match event {
            EngineEvent::AnimationStarted { property, .. } => {
                log.animations.push(format!("started {property}"));
            }
            EngineEvent::AnimationFinished {
                property,
                cancelled,
                ..
            } => {
                log.animations
                    .push(format!("finished {property} {cancelled}"));
            }
            _ => {}
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 200)),
            log: Log::default(),
            drawer,
            field,
        };

        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued, as one turn of `Engine::run`, then lets any
    /// opening or closing animation arrive.
    fn frame(&mut self) {
        let now = Instant::now();

        self.step(now);

        if self.engine.widgets().is_animating() {
            self.step(now + DEFAULT_DURATION);
        }
    }

    /// Draws a frame and advances the engine's clock to `now`, without waiting for animations.
    fn step(&mut self, now: Instant) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(now, &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Toggles the drawer with Ctrl+D and runs one frame at `now`, leaving the pane sliding.
    fn toggle_without_settling(&mut self, now: Instant) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key: Key::Char('d'),
                modifiers: Modifiers::CTRL,
                repeat: false,
            },
            &mut self.log,
        );
        self.engine.run_idle(&mut self.log);
        self.step(now);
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

    /// Drags with the left button from one window position to another.
    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        let (start, end) = (point(from.0, from.1), point(to.0, to.1));

        self.send(InputEvent::MouseMove { position: start });
        self.send(InputEvent::MouseDown {
            position: start,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseMove { position: end });
        self.send(InputEvent::MouseUp {
            position: end,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Presses a key with modifiers.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Returns the drawer.
    fn drawer(&mut self) -> &Drawer {
        let id = self.drawer;

        self.engine.widgets().get_as::<Drawer>(id).unwrap()
    }

    /// Returns a part's bounds relative to the drawer (which is at the window's origin).
    fn bounds_of(&mut self, id: WidgetId) -> Rect {
        let widget = self.engine.widgets().get(id).unwrap();
        let (origin, extent) = (widget.get_origin(), widget.get_size());

        Rect::new(origin.x, origin.y, extent.w, extent.h)
    }

    /// Returns the center of the toggle button, in window coordinates.
    fn toggle_center(&mut self) -> (i32, i32) {
        let toggle = self.drawer().toggle_button().unwrap();
        let bounds = self.bounds_of(toggle);

        (
            bounds.x + bounds.w as i32 / 2,
            bounds.y + bounds.h as i32 / 2,
        )
    }

    /// Clicks the toggle button.
    fn click_toggle(&mut self) {
        let (x, y) = self.toggle_center();

        self.click(x, y);
    }

    /// Returns whether a part is hidden.
    fn is_hidden(&mut self, id: WidgetId) -> bool {
        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    /// Returns and clears the drawer events seen so far.
    fn events(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log.events)
    }
}

#[test]
fn the_toggle_button_collapses_it_to_a_strip_and_restores_its_width() {
    let mut f = Fixture::new(DrawerSide::Left);
    let content = f.drawer().content().unwrap();
    let work = f.drawer().work_area().unwrap();

    assert_eq!(f.bounds_of(work).x, 150 + GUTTER as i32 + 1);

    f.click_toggle();

    assert!(f.drawer().is_collapsed());
    assert_eq!(f.events(), vec!["collapsed"]);
    assert!(f.is_hidden(content));
    let divider = f.drawer().divider().unwrap();

    assert!(f.is_hidden(divider));
    // The work area takes the room the pane gave up.
    assert_eq!(f.bounds_of(work).x, (STRIP + GUTTER) as i32 + 1);

    f.click_toggle();

    assert!(!f.drawer().is_collapsed());
    assert_eq!(f.events(), vec!["expanded"]);
    assert_eq!(f.drawer().get_width(), 150);
    assert!(!f.is_hidden(content));
    assert_eq!(f.bounds_of(work).x, 150 + GUTTER as i32 + 1);
}

#[test]
fn a_click_on_the_strip_expands_it() {
    let mut f = Fixture::new(DrawerSide::Left);

    f.click_toggle();
    f.events();
    // Below the button, on the title written down the strip.
    f.click(12, 120);

    assert!(!f.drawer().is_collapsed());
    assert_eq!(f.events(), vec!["expanded"]);
}

#[test]
fn a_click_on_the_open_title_bar_does_nothing() {
    let mut f = Fixture::new(DrawerSide::Left);

    f.click(40, (HEADER_HEIGHT / 2) as i32);

    assert!(!f.drawer().is_collapsed());
    assert!(f.events().is_empty());
}

#[test]
fn the_toggle_glyph_points_the_way_the_drawer_moves() {
    let mut f = Fixture::new(DrawerSide::Left);
    let toggle = f.drawer().toggle_button().unwrap();
    let glyph = |f: &mut Fixture| {
        f.engine
            .widgets()
            .get_as::<GlyphButton>(toggle)
            .unwrap()
            .get_glyph()
    };

    assert_eq!(glyph(&mut f), '\u{2190}');
    f.click_toggle();
    assert_eq!(glyph(&mut f), '\u{2192}');
}

#[test]
fn the_action_shortcut_toggles_it() {
    let mut f = Fixture::new(DrawerSide::Left);

    f.key(Key::Char('d'), Modifiers::CTRL);
    f.frame();

    assert!(f.drawer().is_collapsed());
    assert_eq!(f.events(), vec!["collapsed"]);

    f.key(Key::Char('d'), Modifiers::CTRL);
    f.frame();

    assert!(!f.drawer().is_collapsed());
    assert_eq!(f.events(), vec!["expanded"]);
}

#[test]
fn the_content_toggles_it_with_request_toggle() {
    let mut f = Fixture::new(DrawerSide::Left);
    let content = f.drawer().content().unwrap();
    let drawer = f.drawer;
    let mut core = WidgetCore::new(point(4, 40), size(40, 20));

    core.set_event_mask(EventMask::KEYBOARD);
    let toggler = f.engine.add_child_widget(content, Toggler { core, drawer });

    assert!(f.engine.widgets().set_focus(toggler));
    f.key(Key::Char('t'), Modifiers::empty());
    f.frame();

    assert!(f.drawer().is_collapsed());
    assert_eq!(f.events(), vec!["collapsed"]);
}

#[test]
fn dragging_the_divider_resizes_it_and_reports_the_width() {
    let mut f = Fixture::new(DrawerSide::Left);
    let divider = f.drawer().divider().unwrap();
    let bounds = f.bounds_of(divider);
    let x = bounds.x + bounds.w as i32 / 2;

    f.drag((x, 100), (x + 50, 100));

    assert_eq!(f.drawer().get_width(), 200);
    assert_eq!(f.events(), vec!["resized 200"]);

    // Collapsing and expanding keeps the new width.
    f.click_toggle();
    f.click_toggle();
    assert_eq!(f.drawer().get_width(), 200);
}

#[test]
fn dragging_stops_at_the_limits() {
    let mut f = Fixture::new(DrawerSide::Left);
    let divider = f.drawer().divider().unwrap();
    let bounds = f.bounds_of(divider);
    let x = bounds.x + bounds.w as i32 / 2;

    f.drag((x, 100), (2, 100));
    assert_eq!(f.drawer().get_width(), drawer::DEFAULT_MIN_WIDTH);

    let divider = f.bounds_of(divider);
    let x = divider.x + divider.w as i32 / 2;

    f.drag((x, 100), (399, 100));
    assert_eq!(f.drawer().get_width(), 400 - GUTTER - drawer::MIN_WORK_AREA);
}

#[test]
fn a_right_drawer_widens_when_dragged_left() {
    let mut f = Fixture::new(DrawerSide::Right);
    let divider = f.drawer().divider().unwrap();
    let bounds = f.bounds_of(divider);
    let x = bounds.x + bounds.w as i32 / 2;

    let content = f.drawer().content().unwrap();

    assert_eq!(f.bounds_of(content).x, 251);

    f.drag((x, 100), (x - 30, 100));

    assert_eq!(f.drawer().get_width(), 180);
    assert_eq!(f.events(), vec!["resized 180"]);

    f.click_toggle();
    assert!(f.drawer().is_collapsed());
    // The strip is at the right edge, its button at its top.
    let toggle = f.drawer().toggle_button().unwrap();

    assert!(f.bounds_of(toggle).x >= (400 - STRIP) as i32);
}

#[test]
fn a_bottom_drawer_grows_upwards_and_collapses_to_a_strip_along_the_bottom() {
    let mut f = Fixture::new(DrawerSide::Bottom);
    let divider = f.drawer().divider().unwrap();
    let bounds = f.bounds_of(divider);
    let y = bounds.y + bounds.h as i32 / 2;
    let work = f.drawer().work_area().unwrap();

    f.drag((200, y), (200, y - 20));

    assert_eq!(f.drawer().get_width(), 100);
    assert_eq!(f.events(), vec!["resized 100"]);
    assert_eq!(f.bounds_of(work).h, 200 - 100 - GUTTER - 2);

    f.click_toggle();

    assert!(f.drawer().is_collapsed());
    assert_eq!(f.bounds_of(work).h, 200 - STRIP - GUTTER - 2);
    let header = f.engine.widgets().part(f.drawer, "header").unwrap();

    assert_eq!(
        f.bounds_of(header),
        Rect::new(0, (200 - STRIP) as i32, 400, STRIP)
    );
}

#[test]
fn set_collapsed_and_set_width_restore_a_saved_state_without_events() {
    let mut f = Fixture::new(DrawerSide::Left);
    let id = f.drawer;

    {
        let drawer = f.engine.widgets().get_as_mut::<Drawer>(id).unwrap();

        drawer.set_width(220);
        drawer.set_collapsed(true);
    }
    f.frame();

    assert!(f.drawer().is_collapsed());
    assert_eq!(f.drawer().get_width(), 220);
    assert!(f.events().is_empty());

    f.click_toggle();
    let work = f.drawer().work_area().unwrap();

    assert_eq!(f.bounds_of(work).x, 220 + GUTTER as i32 + 1);
}

#[test]
fn collapsing_moves_the_focus_out_of_the_content() {
    let mut f = Fixture::new(DrawerSide::Left);
    let field = f.field;

    assert!(f.engine.widgets().set_focus(field));
    f.click_toggle();

    assert_ne!(f.engine.widgets().focused(), Some(field));
}

#[test]
fn the_strip_draws_the_title_one_letter_at_a_time() {
    let mut f = Fixture::new(DrawerSide::Left);

    f.click_toggle();

    let header = f.engine.widgets().part(f.drawer, "header").unwrap();
    let mut p = RecordingPainter::default();

    f.engine
        .widgets()
        .get_as::<DrawerHeader>(header)
        .unwrap()
        .paint(&mut p);

    let letters: String = p
        .calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text.as_str()),
            _ => None,
        })
        .collect();

    assert_eq!(letters, "Project");
}

#[test]
fn it_is_drawn_flat_with_one_pixel_borders() {
    let mut f = Fixture::new(DrawerSide::Left);
    let mut p = RecordingPainter::default();

    f.drawer().paint(&mut p);

    let pane = Rect::new(0, 0, 150, 200);
    let work = Rect::new((150 + GUTTER) as i32, 0, 400 - 150 - GUTTER, 200);

    assert!(p.calls.contains(&PaintCall::Rect(pane, drawer::BORDER)));
    assert!(p.calls.contains(&PaintCall::Rect(work, drawer::BORDER)));
    // Nothing but flat fills, borders, and text: no dither, images, or lines.
    assert!(p.calls.iter().all(|call| matches!(
        call,
        PaintCall::Fill(_) | PaintCall::FillRect(..) | PaintCall::Rect(..) | PaintCall::Clip(_)
    )));
}

#[test]
fn opening_slides_the_pane_out_over_180_ms_with_ease_out() {
    let mut f = Fixture::new(DrawerSide::Left);
    let content = f.drawer().content().unwrap();
    let work = f.drawer().work_area().unwrap();

    f.click_toggle();
    f.events();
    f.log.animations.clear();

    let start = Instant::now();

    f.toggle_without_settling(start);

    // Expanded at once, still as narrow as the strip on the first frame.
    assert!(!f.drawer().is_collapsed());
    assert_eq!(f.events(), vec!["expanded"]);
    assert_eq!(f.drawer().shown_width(), STRIP);
    assert!(!f.is_hidden(content));
    assert!(f.engine.widgets().is_animating());

    // Halfway, ease-out is past halfway: 24 + 126 * 0.875 = 134.
    f.step(start + DEFAULT_DURATION / 2);

    assert_eq!(f.drawer().shown_width(), 134);
    assert_eq!(f.bounds_of(work).x, 134 + GUTTER as i32 + 1);

    f.step(start + DEFAULT_DURATION);

    assert_eq!(f.drawer().shown_width(), 150);
    assert_eq!(f.bounds_of(work).x, 150 + GUTTER as i32 + 1);
    assert!(!f.engine.widgets().is_animating());
    assert_eq!(
        f.log.animations,
        vec!["started shown_width", "finished shown_width false"]
    );
}

#[test]
fn closing_keeps_the_content_until_the_pane_is_down_to_the_strip() {
    let mut f = Fixture::new(DrawerSide::Left);
    let content = f.drawer().content().unwrap();
    let start = Instant::now();

    f.toggle_without_settling(start);
    f.step(start + Duration::from_millis(60));

    assert!(f.drawer().is_collapsed());
    assert!(f.drawer().shown_width() > STRIP);
    assert!(!f.is_hidden(content));

    f.step(start + DEFAULT_DURATION);

    assert_eq!(f.drawer().shown_width(), STRIP);
    assert!(f.is_hidden(content));
}

#[test]
fn toggling_while_sliding_turns_back_from_where_it_is() {
    let mut f = Fixture::new(DrawerSide::Left);
    let start = Instant::now();

    f.toggle_without_settling(start);
    f.step(start + DEFAULT_DURATION / 2);

    let reached = f.drawer().shown_width();

    f.toggle_without_settling(start + DEFAULT_DURATION / 2);

    // The closing animation was cancelled where it was; opening starts from there.
    assert_eq!(f.drawer().shown_width(), reached);
    assert_eq!(
        f.log.animations,
        vec![
            "started shown_width",
            "finished shown_width true",
            "started shown_width"
        ]
    );

    f.step(start + DEFAULT_DURATION / 2 + DEFAULT_DURATION);

    assert!(!f.drawer().is_collapsed());
    assert_eq!(f.drawer().shown_width(), 150);
}

#[test]
fn with_reduced_motion_it_opens_at_once_and_still_reports_finishing() {
    let mut f = Fixture::new(DrawerSide::Left);

    f.engine.set_reduced_motion(true);
    f.toggle_without_settling(Instant::now());

    assert!(f.drawer().is_collapsed());
    assert_eq!(f.drawer().shown_width(), STRIP);
    assert!(!f.engine.widgets().is_animating());

    f.toggle_without_settling(Instant::now());

    assert_eq!(f.drawer().shown_width(), 150);
    assert_eq!(
        f.log.animations,
        vec![
            "started shown_width",
            "finished shown_width false",
            "started shown_width",
            "finished shown_width false"
        ]
    );
}

#[test]
fn removing_the_drawer_stops_its_animation() {
    let mut f = Fixture::new(DrawerSide::Left);
    let start = Instant::now();

    f.toggle_without_settling(start);
    f.engine.widgets().remove(f.drawer).unwrap();
    f.step(start + Duration::from_millis(20));

    assert!(!f.engine.widgets().is_animating());
    assert_eq!(
        f.log.animations.last().unwrap(),
        "finished shown_width true"
    );
}

#[test]
fn the_shown_width_is_a_property() {
    let mut f = Fixture::new(DrawerSide::Left);
    let id = f.drawer;
    let shown = f
        .engine
        .widgets()
        .get(id)
        .unwrap()
        .properties()
        .into_iter()
        .find(|p| p.name == SHOWN_WIDTH)
        .unwrap();

    assert_eq!(shown.value, pushrod::registry::PropertyValue::Int(150));
}
