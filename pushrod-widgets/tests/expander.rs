// Pushrod Widgets
// Expander tests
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

//! Tests for the `Expander`: a titled section that shows or hides its contents.

use pushrod::animation::DEFAULT_DURATION;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::{Column, Margin};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::expander::{Expander, HEADER_HEIGHT};
use pushrod_widgets::panel::Panel;
use std::time::{Duration, Instant};

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// A window with a 200 by 100 expander ("_Advanced") at (10, 10), collapsed, holding one check
/// box.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
    inner: WidgetId,
}

impl Fixture {
    /// Builds the window and draws the first frame.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
        let id = engine.add_widget(Expander::new("_Advanced").at(10, 10).size(200, 100));

        engine.on_toggle(id, |log, _, expanded| {
            log.push(format!("toggled {expanded}"))
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::new(),
            id,
            inner: 0,
        };

        fixture.frame();

        let content = fixture.expander().content().unwrap();

        fixture.inner = fixture
            .engine
            .add_child_widget(content, CheckBox::new("Verbose").at(5, 5).size(120, 20));
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers the events it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.run_idle(&mut self.log);
    }

    /// Runs the animation clock: one frame to start the running animations, one `after` later,
    /// then draws a frame.
    fn run_clock(&mut self, after: Duration) {
        let start = Instant::now();

        self.engine.advance(start, &mut self.log);
        self.engine.advance(start + after, &mut self.log);
        self.frame();
    }

    /// Lets every running animation arrive.
    fn settle(&mut self) {
        self.run_clock(DEFAULT_DURATION);
    }

    /// Sends an input event, then draws a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Clicks at a point inside the expander, relative to its upper left-hand corner.
    fn click_at(&mut self, x: i32, y: i32) {
        let origin = self.engine.widgets().absolute_origin(self.id);
        let at = point(origin.x + x, origin.y + y);

        self.send(InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position: at,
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

    /// The expander.
    fn expander(&mut self) -> &mut Expander {
        self.engine
            .widgets()
            .get_as_mut::<Expander>(self.id)
            .unwrap()
    }

    /// The expander's height.
    fn height(&mut self) -> u32 {
        self.expander().get_size().h
    }

    /// Whether the content panel is hidden.
    fn content_hidden(&mut self) -> bool {
        let content = self.expander().content().unwrap();

        self.engine.widgets().get(content).unwrap().is_hidden()
    }
}

#[test]
fn it_starts_collapsed_with_its_content_hidden() {
    let mut f = Fixture::new();

    assert!(!f.expander().is_expanded());
    assert_eq!(f.height(), HEADER_HEIGHT);
    assert!(f.content_hidden());
    assert!(f.log.is_empty());
}

#[test]
fn clicking_the_header_expands_it_and_emits_toggled() {
    let mut f = Fixture::new();

    f.click_at(40, 10);
    f.settle();

    assert!(f.expander().is_expanded());
    assert_eq!(f.height(), 100);
    assert!(!f.content_hidden());
    assert_eq!(f.log, vec!["toggled true"]);
}

#[test]
fn clicking_animates_the_height_with_ease_out() {
    let mut f = Fixture::new();

    f.click_at(40, 10);

    // Toggled at once, but still as tall as the header until the clock runs.
    assert!(f.expander().is_expanded());
    assert_eq!(f.height(), HEADER_HEIGHT);
    assert!(!f.content_hidden());
    assert!(f.engine.widgets().is_animating());

    // Halfway through, ease-out is well past halfway: 22 + 78 * 0.875 = 90.
    f.run_clock(DEFAULT_DURATION / 2);

    assert_eq!(f.height(), 90);

    f.settle();

    assert_eq!(f.height(), 100);
    assert!(!f.engine.widgets().is_animating());
}

#[test]
fn collapsing_keeps_the_content_shown_until_it_is_down_to_the_header() {
    let mut f = Fixture::new();

    f.click_at(40, 10);
    f.settle();
    f.click_at(40, 10);
    f.run_clock(DEFAULT_DURATION / 2);

    assert!(!f.expander().is_expanded());
    assert!(f.height() > HEADER_HEIGHT);
    assert!(!f.content_hidden());

    f.settle();

    assert_eq!(f.height(), HEADER_HEIGHT);
    assert!(f.content_hidden());
}

#[test]
fn toggling_back_before_the_clock_runs_stays_collapsed() {
    let mut f = Fixture::new();

    f.click_at(40, 10);
    f.click_at(40, 10);
    f.settle();

    assert!(!f.expander().is_expanded());
    assert_eq!(f.height(), HEADER_HEIGHT);
    assert!(f.content_hidden());
}

#[test]
fn with_reduced_motion_it_resizes_at_once() {
    let mut f = Fixture::new();

    f.engine.set_reduced_motion(true);
    f.click_at(40, 10);

    assert_eq!(f.height(), 100);
    assert!(!f.engine.widgets().is_animating());
}

#[test]
fn clicking_again_collapses_it() {
    let mut f = Fixture::new();

    f.click_at(40, 10);
    f.click_at(40, 10);

    assert!(!f.expander().is_expanded());
    assert_eq!(f.height(), HEADER_HEIGHT);
    assert!(f.content_hidden());
    assert_eq!(f.log, vec!["toggled true", "toggled false"]);
}

#[test]
fn space_toggles_it_while_it_has_focus() {
    let mut f = Fixture::new();

    assert!(f.engine.widgets().set_focus(f.id));
    f.key(Key::Char(' '), Modifiers::empty());

    assert!(f.expander().is_expanded());
    assert_eq!(f.log, vec!["toggled true"]);
}

#[test]
fn its_mnemonic_toggles_it() {
    let mut f = Fixture::new();

    f.key(Key::Char('a'), Modifiers::ALT);

    assert!(f.expander().is_expanded());
    assert_eq!(f.log, vec!["toggled true"]);
}

#[test]
fn collapsing_keeps_the_content_children_and_their_state() {
    let mut f = Fixture::new();

    f.click_at(40, 10);
    f.engine
        .widgets()
        .get_as_mut::<CheckBox>(f.inner)
        .unwrap()
        .set_checked(true);
    f.click_at(40, 10);
    f.click_at(40, 10);

    let verbose = f.engine.widgets().get_as::<CheckBox>(f.inner).unwrap();

    assert!(verbose.is_checked());
}

#[test]
fn collapsing_clears_focus_that_was_inside_the_content() {
    let mut f = Fixture::new();

    f.click_at(40, 10);
    assert!(f.engine.widgets().set_focus(f.inner));

    f.expander().set_expanded(false);
    f.frame();

    assert_eq!(f.engine.widgets().focused(), None);
}

#[test]
fn content_height_changes_the_expanded_height_only() {
    let mut f = Fixture::new();

    f.expander().set_content_height(40);
    assert_eq!(f.height(), HEADER_HEIGHT, "collapsed: unchanged");

    f.expander().set_expanded(true);
    assert_eq!(f.height(), HEADER_HEIGHT + 40);
    assert_eq!(f.expander().content_height(), 40);
}

#[test]
fn programmatic_changes_emit_no_event() {
    let mut f = Fixture::new();

    f.expander().set_expanded(true);
    f.frame();

    assert!(f.log.is_empty());
}

#[test]
fn it_is_laid_out_with_its_siblings_in_a_column() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let mut backend = HeadlessBackend::new(size(400, 300));
    let mut log = Log::new();
    let mut column = Panel::new().at(0, 0).size(300, 200);

    column.set_layout(Box::new(Column::new().spacing(4).margins(Margin::all(4))));

    let column = engine.add_widget(column);
    let expander = engine.add_child_widget(column, Expander::new("More").size(200, 100));
    let save = engine.add_child_widget(column, Button::new("Save").size(80, 24));

    engine.widgets().draw_loop(&mut backend);
    engine.run_idle(&mut log);

    let collapsed = engine.widgets().get(save).unwrap().get_origin().y;

    engine
        .widgets()
        .get_as_mut::<Expander>(expander)
        .unwrap()
        .set_expanded(true);
    engine.widgets().draw_loop(&mut backend);

    let expanded = engine.widgets().get(save).unwrap().get_origin().y;

    assert_eq!(expanded - collapsed, 100 - HEADER_HEIGHT as i32);
}

#[test]
fn properties_read_and_write_title_and_expanded() {
    let mut f = Fixture::new();

    assert_eq!(
        f.expander()
            .set_property("expanded", &PropertyValue::Bool(true)),
        Ok(true)
    );
    assert_eq!(
        f.expander()
            .set_property("title", &PropertyValue::Text("Details".into())),
        Ok(true)
    );
    assert!(f.expander().is_expanded());
    assert_eq!(f.expander().get_title(), "Details");
    assert!(
        f.expander()
            .set_property("nope", &PropertyValue::Bool(true))
            .is_err()
    );

    let names: Vec<String> = f
        .expander()
        .properties()
        .into_iter()
        .map(|p| p.name)
        .collect();

    assert!(names.iter().any(|n| n == "title"));
    assert!(names.iter().any(|n| n == "expanded"));
}

#[test]
fn the_triangle_points_down_only_when_expanded() {
    let mut f = Fixture::new();

    let shape = |e: &Expander| {
        let mut p = RecordingPainter::default();

        e.paint(&mut p);
        p.calls
            .iter()
            .filter_map(|c| match c {
                PaintCall::FillRect(r, _) if r.x < 12 && r.h <= 9 => Some((r.w, r.h)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let collapsed = shape(f.expander());

    f.expander().set_expanded(true);

    let expanded = shape(f.expander());

    // Right-pointing: tall one-pixel columns; down-pointing: wide one-pixel rows.
    assert!(collapsed.iter().all(|&(w, _)| w == 1));
    assert!(expanded.iter().all(|&(_, h)| h == 1));
    assert_ne!(collapsed, expanded);
}

#[test]
fn a_style_recolors_or_removes_the_border() {
    use pushrod::appearance::StateStyle;
    use pushrod::color::Color;
    use pushrod::widget::VisualState;

    let borders = |e: &Expander| {
        let mut p = RecordingPainter::default();

        e.paint(&mut p);
        p.calls
            .iter()
            .filter(|c| matches!(c, PaintCall::Rect(r, _) if r.x == 0 && r.y == 0))
            .cloned()
            .collect::<Vec<_>>()
    };
    let mut expander = Expander::new("Forms").size(200, 100);

    assert!(matches!(
        borders(&expander).as_slice(),
        [PaintCall::Rect(_, c)] if *c == Color::RGBA(200, 200, 200, 255)
    ));

    expander.set_style(
        VisualState::empty(),
        StateStyle {
            border_color: Some(Color::BLACK),
            ..StateStyle::default()
        },
    );
    assert!(matches!(
        borders(&expander).as_slice(),
        [PaintCall::Rect(_, Color::BLACK)]
    ));

    expander.set_style(
        VisualState::empty(),
        StateStyle {
            border_width: Some(0),
            ..StateStyle::default()
        },
    );
    assert!(borders(&expander).is_empty());
}
