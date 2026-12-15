// System Preferences Tests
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

//! Tests for following the operating system's display preferences (`Engine::follow_preferences`,
//! `Engine::set_system_preferences`, `Backend::watch_system_preferences`): high contrast, reduced
//! motion, text scale, and dark appearance.

use pushrod::animation::{DEFAULT_DURATION, Easing};
use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, size};
use pushrod::input::InputEvent;
use pushrod::layout::{Column, SizeHint};
use pushrod::paint::{self, Painter, TextJustify, TextStyle};
use pushrod::preferences::{HIGH_CONTRAST_BORDER, Preferences, SystemPreferences};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{VisualState, Widget, WidgetCore, WidgetId};

/// The text the probe shows.
const TEXT: &str = "Name";

/// A label-like widget: a light gray fill, a border from its style (dark gray by default), and
/// dark gray text, sized to its text.
#[derive(Debug)]
struct Probe {
    core: WidgetCore,
}

impl Probe {
    fn new() -> Self {
        Self {
            core: WidgetCore::new(Default::default(), size(80, 20)),
        }
    }

    fn font() -> TextStyle {
        TextStyle::new(Font::default(), Color::RGB(90, 90, 90), TextJustify::Left)
    }
}

impl Widget for Probe {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn size_hint(&self, p: &mut dyn Painter) -> SizeHint {
        let font = Self::font();

        SizeHint::fixed(size(p.text_width(&font, TEXT), p.line_height(&font)))
    }

    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let size = self.get_size();

        paint::fill(p, Color::RGB(236, 236, 236));
        paint::border(
            p,
            size,
            style.border_color.unwrap_or(Color::RGB(90, 90, 90)),
            style.border_width.unwrap_or(1),
        );
        p.text(
            Rect::new(0, 0, size.w, size.h),
            &Self::font(),
            Color::RGB(90, 90, 90),
            TEXT,
        );
    }
}

/// The engine events seen, for the callbacks.
type Log = Vec<EngineEvent>;

/// An engine with a column layout holding one probe, laid out and drawn once.
fn setup() -> (Engine<Log>, HeadlessBackend, WidgetId) {
    let mut engine: Engine<Log> = Engine::new(size(300, 200), 30);
    let mut backend = HeadlessBackend::new(size(300, 200));

    engine
        .widgets()
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Column::new()));

    let probe = engine.add_widget(Probe::new());

    engine.on_engine_event(|log, _ui, event| log.push(event.clone()));
    engine.widgets().draw_loop(&mut backend);
    backend.painted.clear();

    (engine, backend, probe)
}

/// The calls the probe made in its latest paint.
fn probe_calls(backend: &HeadlessBackend, probe: WidgetId) -> Vec<PaintCall> {
    backend
        .painted
        .iter()
        .rev()
        .find(|(id, _)| *id == probe)
        .map(|(_, calls)| calls.clone())
        .unwrap_or_default()
}

/// The preference-change events in the log: what changed, and the new reading.
fn changes(log: &Log) -> Vec<(Preferences, SystemPreferences)> {
    log.iter()
        .filter_map(|event| match event {
            EngineEvent::PreferencesChanged {
                changed,
                preferences,
            } => Some((*changed, *preferences)),
            _ => None,
        })
        .collect()
}

fn high_contrast() -> SystemPreferences {
    SystemPreferences::new().with_high_contrast(true)
}

#[test]
fn high_contrast_redraws_with_two_pixel_borders_in_pure_black_and_white() {
    let (mut engine, mut backend, probe) = setup();
    let mut log = Log::new();

    engine.dispatch(InputEvent::PreferencesChanged(high_contrast()), &mut log);
    engine.widgets().draw_loop(&mut backend);

    assert!(engine.high_contrast());
    assert!(engine.widgets().get(probe).unwrap().is_high_contrast());

    let calls = probe_calls(&backend, probe);
    let size = engine.widgets().get(probe).unwrap().get_size();

    assert!(!calls.is_empty(), "the probe is repainted");
    assert_eq!(calls[0], PaintCall::Fill(Color::WHITE));
    // Two rings of border, one pixel apart, in black.
    assert_eq!(
        calls[1],
        PaintCall::Rect(Rect::new(0, 0, size.w, size.h), Color::BLACK)
    );
    assert_eq!(
        calls[2],
        PaintCall::Rect(Rect::new(1, 1, size.w - 2, size.h - 2), Color::BLACK)
    );
    assert!(matches!(&calls[3], PaintCall::Text(_, text, Color::BLACK) if text == TEXT));
    assert_eq!(
        engine.widgets().get(probe).unwrap().style().border_width,
        Some(HIGH_CONTRAST_BORDER)
    );
    assert_eq!(
        changes(&log),
        vec![(Preferences::HIGH_CONTRAST, high_contrast())]
    );
}

#[test]
fn turning_high_contrast_off_restores_the_normal_look() {
    let (mut engine, mut backend, probe) = setup();
    let mut log = Log::new();

    engine.set_system_preferences(high_contrast());
    engine.widgets().draw_loop(&mut backend);
    engine.set_system_preferences(SystemPreferences::new());
    engine.widgets().draw_loop(&mut backend);

    let calls = probe_calls(&backend, probe);

    assert!(!engine.high_contrast());
    assert_eq!(calls[0], PaintCall::Fill(Color::RGB(236, 236, 236)));
    assert!(matches!(calls[1], PaintCall::Rect(_, c) if c == Color::RGB(90, 90, 90)));
    assert!(matches!(calls[2], PaintCall::Text(..)));

    engine.dispatch(InputEvent::Wake, &mut log);
    assert_eq!(changes(&log).len(), 2);
}

#[test]
fn an_appearance_border_width_still_wins_in_high_contrast() {
    let (mut engine, _backend, probe) = setup();

    engine.widgets().get_mut(probe).unwrap().set_style(
        VisualState::empty(),
        pushrod::appearance::StateStyle::default().with_border_width(0),
    );
    engine.set_system_preferences(high_contrast());

    let style = engine.widgets().get(probe).unwrap().style();

    assert_eq!(style.border_width, Some(0));
    assert_eq!(style.border_color, Some(Color::BLACK));
}

#[test]
fn widgets_added_while_high_contrast_is_on_follow_it() {
    let (mut engine, _backend, _probe) = setup();

    engine.set_system_preferences(high_contrast());

    let late = engine.add_widget(RootWidget::new(size(10, 10)));

    assert!(engine.widgets().get(late).unwrap().is_high_contrast());
}

#[test]
fn the_focus_outline_is_solid_in_high_contrast() {
    let (mut engine, mut backend, probe) = setup();

    engine.set_system_preferences(high_contrast());
    engine
        .widgets()
        .get_mut(probe)
        .unwrap()
        .set_state(VisualState::FOCUSED);
    engine.widgets().draw_loop(&mut backend);

    let calls = probe_calls(&backend, probe);
    let outline = calls.last().unwrap();

    // The default focus rectangle, two pixels in, drawn as one solid rectangle.
    assert!(matches!(outline, PaintCall::Rect(r, Color::BLACK) if r.x == 2 && r.y == 2));
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, PaintCall::DitherOverlay(..)))
    );
}

#[test]
fn an_application_can_opt_out_of_high_contrast_and_still_hears_of_it() {
    let (mut engine, mut backend, probe) = setup();
    let mut log = Log::new();

    engine.follow_preferences(Preferences::all() - Preferences::HIGH_CONTRAST);
    engine.dispatch(InputEvent::PreferencesChanged(high_contrast()), &mut log);
    engine.widgets().draw_loop(&mut backend);

    assert!(!engine.high_contrast());
    assert!(engine.system_preferences().high_contrast);
    assert!(probe_calls(&backend, probe).is_empty(), "nothing repainted");
    assert_eq!(changes(&log).len(), 1);

    // Following it again applies the reading at once.
    assert!(engine.follow_preferences(Preferences::all()));
    assert!(engine.high_contrast());
}

#[test]
fn reduced_motion_from_the_system_stops_animations() {
    let (mut engine, _backend, probe) = setup();
    let mut log = Log::new();

    engine
        .animate(probe, "x", 120.0, DEFAULT_DURATION, Easing::EaseOut)
        .unwrap();
    assert!(engine.widgets().is_animating());

    engine.dispatch(
        InputEvent::PreferencesChanged(SystemPreferences::new().with_reduced_motion(true)),
        &mut log,
    );

    assert!(engine.reduced_motion());
    assert!(!engine.widgets().is_animating());
    assert_eq!(engine.widgets().get(probe).unwrap().get_origin().x, 120);
    assert!(
        log.iter()
            .any(|e| matches!(e, EngineEvent::ReducedMotionChanged { reduced: true }))
    );
}

#[test]
fn reduced_motion_leaves_the_applications_choice_until_the_system_changes() {
    let (mut engine, _backend, _probe) = setup();

    engine.set_reduced_motion(true);
    // Another preference changed; the system's reduced motion did not.
    engine.set_system_preferences(SystemPreferences::new().with_dark(true));
    assert!(engine.reduced_motion());

    // Not followed: the system's change is ignored.
    engine.follow_preferences(Preferences::all() - Preferences::REDUCED_MOTION);
    engine.set_system_preferences(SystemPreferences::new().with_reduced_motion(true));
    engine.set_reduced_motion(false);
    engine.set_system_preferences(SystemPreferences::new());
    assert!(!engine.reduced_motion());
}

#[test]
fn a_larger_system_text_size_enlarges_text_and_lays_forms_out_again() {
    let (mut engine, mut backend, probe) = setup();
    let before: Size = engine.widgets().get(probe).unwrap().get_size();

    engine.set_system_preferences(SystemPreferences::new().with_text_scale_percent(200));
    engine.widgets().draw_loop(&mut backend);

    let after = engine.widgets().get(probe).unwrap().get_size();

    assert_eq!(engine.text_scale_percent(), 200);
    assert_eq!(after.h, before.h * 2);
    assert_eq!(after.w, before.w * 2);

    // Opting out puts the text back to its own size.
    engine.follow_preferences(Preferences::all() - Preferences::TEXT_SCALE);
    engine.widgets().draw_loop(&mut backend);

    assert_eq!(engine.text_scale_percent(), 100);
    assert_eq!(engine.widgets().get(probe).unwrap().get_size(), before);
}

#[test]
fn dark_is_reported_only() {
    let (mut engine, mut backend, probe) = setup();
    let mut log = Log::new();
    let dark = SystemPreferences::new().with_dark(true);

    engine.dispatch(InputEvent::PreferencesChanged(dark), &mut log);
    engine.widgets().draw_loop(&mut backend);

    assert!(engine.system_preferences().dark);
    assert!(probe_calls(&backend, probe).is_empty());
    assert_eq!(changes(&log), vec![(Preferences::DARK, dark)]);
}

#[test]
fn the_same_reading_twice_changes_nothing() {
    let (mut engine, _backend, _probe) = setup();

    assert!(engine.set_system_preferences(high_contrast()));
    assert!(!engine.set_system_preferences(high_contrast()));
}

#[test]
fn the_run_loop_reads_the_preferences_and_applies_changes_without_restarting() {
    let mut engine: Engine<Log> = Engine::new(size(100, 100), 30);
    let mut backend = HeadlessBackend::new(size(100, 100));
    let later = high_contrast().with_text_scale_percent(150);

    engine.on_engine_event(|log, _ui, event| {
        if matches!(event, EngineEvent::PreferencesChanged { .. }) {
            log.push(event.clone());
        }
    });
    backend.system_preferences = Some(SystemPreferences::new().with_reduced_motion(true));
    // The user changes the preferences while the application runs.
    backend.end_batch();
    backend.push_event(InputEvent::PreferencesChanged(later));

    let log = engine.run(&mut backend, Log::new());

    assert_eq!(backend.preference_watches, 1);
    assert_eq!(engine.system_preferences(), later);
    assert!(engine.high_contrast());
    assert_eq!(engine.text_scale_percent(), 150);
    assert_eq!(changes(&log).len(), 2);
}

#[test]
fn following_nothing_never_reads_the_system() {
    let mut engine: Engine = Engine::new(size(100, 100), 30);
    let mut backend = HeadlessBackend::new(size(100, 100));

    backend.system_preferences = Some(high_contrast());
    engine.follow_preferences(Preferences::empty());
    engine.run(&mut backend, ());

    assert_eq!(backend.preference_watches, 0);
    assert!(!engine.high_contrast());
}
