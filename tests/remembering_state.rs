// Remembered window and layout state tests (issue #467): headless save, restore, safe window
// placement, opting out, and renamed widgets.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::geometry::{point, rect, size};
use pushrod::input::InputEvent;
use pushrod::paint::Painter;
use pushrod::state::{Persist, SavedState, WidgetState, WindowPlacement};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use std::path::{Path, PathBuf};

/// A widget with one remembered number, like a zoom level.
struct Zoom {
    core: WidgetCore,
    percent: i64,
}

impl Zoom {
    fn named(name: &str) -> Self {
        let mut zoom = Zoom {
            core: WidgetCore::new(point(0, 0), size(20, 20)),
            percent: 100,
        };

        zoom.set_name(Some(name));
        zoom
    }
}

impl Widget for Zoom {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn as_persist(&self) -> Option<&dyn Persist> {
        Some(self)
    }

    fn as_persist_mut(&mut self) -> Option<&mut dyn Persist> {
        Some(self)
    }
}

impl Persist for Zoom {
    fn save_state(&self, state: &mut WidgetState) {
        state.set_int("percent", self.percent);
    }

    fn restore_state(&mut self, state: &WidgetState) {
        if let Some(percent) = state.int("percent") {
            self.percent = percent;
        }
    }
}

/// A fresh state file path for one test, removed if it is left over from an earlier run.
fn state_path(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pushrod-remembering-state-{}-{test}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);

    dir.join("window-state.txt")
}

/// An engine that records its engine events, with a `Zoom` named `name`.
fn engine(path: &Path, name: &str) -> (Engine<Vec<EngineEvent>>, WidgetId) {
    let mut engine: Engine<Vec<EngineEvent>> = Engine::new(size(640, 480), 60);

    engine.set_state_file(Some(path.to_path_buf()));
    engine.on_engine_event(|events, _ui, event| events.push(event.clone()));

    let id = engine.add_widget(Zoom::named(name));

    (engine, id)
}

/// A headless window at a position, on one 1920 x 1080 display, with one frame of input.
fn backend(x: i32, y: i32, w: u32, h: u32) -> HeadlessBackend {
    let mut backend = HeadlessBackend::new(size(w, h));

    backend.window_position = point(x, y);
    backend.displays = vec![rect(0, 0, 1920, 1080)];
    backend.push_event(InputEvent::Exposed);
    backend
}

fn zoom(engine: &mut Engine<Vec<EngineEvent>>, id: WidgetId) -> i64 {
    engine.widgets().get_as::<Zoom>(id).unwrap().percent
}

#[test]
#[cfg_attr(miri, ignore)]
fn closing_saves_and_the_next_launch_restores_window_and_widgets() {
    let path = state_path("round-trip");

    // First launch: the user resized and moved the window and zoomed.
    let (mut first, id) = engine(&path, "zoom");

    first.widgets().get_as_mut::<Zoom>(id).unwrap().percent = 150;

    let events = first.run(&mut backend(100, 80, 800, 600), Vec::new());

    assert!(events.iter().any(|e| matches!(
        e,
        EngineEvent::StateSaved { widgets: 1, path: p } if *p == path
    )));

    let saved = SavedState::load(&path).unwrap().unwrap();

    assert_eq!(
        saved.window(),
        Some(WindowPlacement::new(point(100, 80), size(800, 600)))
    );
    assert_eq!(
        saved.widget("zoom").and_then(|s| s.int("percent")),
        Some(150)
    );

    // Next launch: the window opens at the default place and size, then is put back.
    let (mut second, id) = engine(&path, "zoom");
    let mut window = backend(0, 0, 640, 480);
    let events = second.run(&mut window, Vec::new());

    assert_eq!(zoom(&mut second, id), 150);
    assert_eq!(
        window.placements,
        vec![WindowPlacement::new(point(100, 80), size(800, 600))]
    );
    assert_eq!(second.get_size(), size(800, 600));
    assert!(events.iter().any(|e| matches!(
        e,
        EngineEvent::StateRestored {
            widgets: 1,
            window: true,
            ..
        }
    )));

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_window_from_an_unplugged_display_opens_on_the_main_display() {
    let path = state_path("unplugged");
    let mut saved = SavedState::new();
    let mut placement = WindowPlacement::new(point(2400, 100), size(800, 600));

    placement.display = 1;
    saved.set_window(Some(placement));
    saved.save(&path).unwrap();

    let (mut engine, _) = engine(&path, "zoom");
    let mut window = backend(0, 0, 640, 480);

    engine.run(&mut window, Vec::new());

    let placed = window.placements[0];

    assert_eq!(placed.display, 0);
    assert_eq!(placed.position, point(1120, 100));
    assert_eq!(placed.size, size(800, 600));

    // What is saved on close is where the window really is.
    let resaved = SavedState::load(&path).unwrap().unwrap();

    assert_eq!(resaved.window().map(|w| w.position), Some(point(1120, 100)));

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
#[cfg_attr(miri, ignore)]
fn an_off_screen_window_is_pulled_on_screen_and_clamped_to_the_display() {
    let path = state_path("off-screen");
    let mut saved = SavedState::new();

    saved.set_window(Some(WindowPlacement::new(
        point(-5000, -5000),
        size(3000, 2000),
    )));
    saved.save(&path).unwrap();

    let (mut engine, _) = engine(&path, "zoom");
    let mut window = backend(0, 0, 640, 480);

    engine.run(&mut window, Vec::new());

    assert_eq!(
        window.placements[0],
        WindowPlacement::new(point(0, 0), size(1920, 1080))
    );

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
#[cfg_attr(miri, ignore)]
fn widgets_that_opt_out_are_not_saved_and_their_old_state_is_dropped() {
    let path = state_path("opt-out");
    let mut old = SavedState::new();
    let mut state = WidgetState::new();

    state.set_int("percent", 300);
    old.set_widget("zoom", state);
    old.save(&path).unwrap();

    let (mut engine, id) = engine(&path, "zoom");

    engine.widgets().get_mut(id).unwrap().set_persist(false);
    engine.run(&mut backend(0, 0, 640, 480), Vec::new());

    // Not restored, and gone from the file.
    assert_eq!(zoom(&mut engine, id), 100);
    assert_eq!(
        SavedState::load(&path).unwrap().unwrap().widget("zoom"),
        None
    );

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
#[cfg_attr(miri, ignore)]
fn renamed_widgets_keep_their_defaults_and_other_entries_are_kept() {
    let path = state_path("renamed");
    let mut old = SavedState::new();
    let mut state = WidgetState::new();

    state.set_int("percent", 300);
    old.set_widget("old_zoom", state);
    old.save(&path).unwrap();

    let (mut engine, id) = engine(&path, "new_zoom");
    let events = engine.run(&mut backend(0, 0, 640, 480), Vec::new());

    assert_eq!(zoom(&mut engine, id), 100);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, EngineEvent::StateRestored { widgets: 0, .. }))
    );

    let saved = SavedState::load(&path).unwrap().unwrap();

    assert_eq!(
        saved.widget("new_zoom").and_then(|s| s.int("percent")),
        Some(100)
    );
    assert_eq!(
        saved.widget("old_zoom").and_then(|s| s.int("percent")),
        Some(300)
    );

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
#[cfg_attr(miri, ignore)]
fn turning_auto_state_off_saves_only_when_asked() {
    let path = state_path("manual");
    let (mut quiet, id) = engine(&path, "zoom");

    quiet.set_auto_state(false);
    quiet.widgets().get_as_mut::<Zoom>(id).unwrap().percent = 120;
    quiet.run(&mut backend(0, 0, 640, 480), Vec::new());

    assert!(!path.exists());

    // A callback asks through `Ui::save_state`.
    let (mut asked, _) = engine(&path, "zoom");

    asked.set_auto_state(false);
    asked.on_start(|_, ui| assert_eq!(ui.save_state(), Ok(true)));
    asked.run(&mut backend(0, 0, 640, 480), Vec::new());

    assert_eq!(
        SavedState::load(&path)
            .unwrap()
            .unwrap()
            .widget("zoom")
            .and_then(|s| s.int("percent")),
        Some(100)
    );

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn without_a_state_file_nothing_is_saved_or_restored() {
    let mut engine: Engine = Engine::new(size(320, 200), 30);

    assert_eq!(engine.state_file(), None);
    assert!(engine.auto_state());
    assert_eq!(engine.save_state(), Ok(false));
    assert_eq!(engine.restore_state(), Ok(false));
}

#[test]
fn capture_and_apply_work_without_a_file() {
    let mut engine: Engine = Engine::new(size(320, 200), 30);
    let id = engine.add_widget(Zoom::named("zoom"));

    // An unnamed widget is never saved.
    engine.add_widget(Zoom {
        core: WidgetCore::new(point(0, 0), size(1, 1)),
        percent: 7,
    });
    engine.widgets().get_as_mut::<Zoom>(id).unwrap().percent = 175;

    let captured = engine.capture_state();

    assert_eq!(captured.widget_count(), 1);

    engine.widgets().get_as_mut::<Zoom>(id).unwrap().percent = 100;

    assert_eq!(engine.apply_state(&captured), 1);
    assert_eq!(engine.widgets().get_as::<Zoom>(id).unwrap().percent, 175);
}

#[test]
fn widgets_sharing_a_name_share_one_entry_and_the_last_one_wins() {
    let mut engine: Engine = Engine::new(size(320, 200), 30);
    let first = engine.add_widget(Zoom::named("zoom"));
    let second = engine.add_widget(Zoom::named("zoom"));

    engine.widgets().get_as_mut::<Zoom>(first).unwrap().percent = 150;
    engine.widgets().get_as_mut::<Zoom>(second).unwrap().percent = 250;

    // Both are captured, into one entry: the one later in the tree overwrites the earlier one.
    let captured = engine.capture_state();

    assert_eq!(captured.widget_count(), 1);
    assert_eq!(
        captured
            .widget("zoom")
            .and_then(|state| state.int("percent")),
        Some(250)
    );

    // Restoring gives that one entry to both.
    engine.widgets().get_as_mut::<Zoom>(first).unwrap().percent = 100;
    engine.widgets().get_as_mut::<Zoom>(second).unwrap().percent = 100;

    assert_eq!(engine.apply_state(&captured), 2);
    assert_eq!(engine.widgets().get_as::<Zoom>(first).unwrap().percent, 250);
    assert_eq!(
        engine.widgets().get_as::<Zoom>(second).unwrap().percent,
        250
    );
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_damaged_file_restores_what_it_can() {
    let path = state_path("damaged");

    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        "pushrod-state 1\n[window]\nx = i oops\n[widget zoom]\npercent = i 140\ngarbage\n",
    )
    .unwrap();

    let (mut engine, id) = engine(&path, "zoom");
    let mut window = backend(0, 0, 640, 480);

    engine.run(&mut window, Vec::new());

    assert_eq!(zoom(&mut engine, id), 140);
    assert!(window.placements.is_empty());

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
