// Activity List Tests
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

//! Tests that drive an activity list through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn, and the queued events reach the
//! callbacks.  The model is connected to the engine's sender, as an application's would be.

use std::time::{Duration, Instant};

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::activity_list::{
    ActivityList, ActivityListCallbacks, ActivityModel, BUTTON_WIDTH, HEADER_HEIGHT, Job, JobGroup,
    JobId, JobRequest, JobState, ROW_HEIGHT, RowsCleared,
};

/// The window's width and height.
const WINDOW: (u32, u32) = (480, 300);

/// Where the list is in the window.
const AT: Point = Point { x: 10, y: 10 };

/// The list's width.
const WIDTH: u32 = 440;

/// How many job rows the list shows below one header.
const ROWS: u32 = 4;

/// The right edge of a row's last button, in window coordinates: the list's frame and scroll bar
/// (1 and 16 pixels) and the row's padding (8 pixels) come off the list's right edge.
const BUTTONS_RIGHT: i32 = AT.x + WIDTH as i32 - 16 - 8;

/// The space between two buttons of a row.
const BUTTON_GAP: i32 = 6;

/// A window holding an activity list at (10, 10), with what its events reported.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    list: WidgetId,
    model: ActivityModel,
}

impl Fixture {
    /// Builds the window with a list over a model connected to the engine, and draws it.
    fn new() -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let model = ActivityModel::new();

        model.connect(engine.sender());

        let list = engine.add_widget(
            ActivityList::new(model.clone())
                .at(AT.x, AT.y)
                .size(WIDTH, HEADER_HEIGHT + ROWS * ROW_HEIGHT + 2),
        );

        engine.on_job_request(list, |log: &mut Vec<String>, _ui, _id, _job, request| {
            log.push(format!("{request:?}"));
        });
        engine.on_custom::<RowsCleared, _>(|log, _ui, _source, cleared| {
            log.push(format!(
                "cleared {:?} {}",
                cleared.group,
                cleared.jobs.len()
            ));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Vec::new(),
            list,
            model,
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Returns the list.
    fn list(&mut self) -> &mut ActivityList {
        self.engine
            .widgets()
            .get_as_mut::<ActivityList>(self.list)
            .unwrap()
    }

    /// Returns the texts the list draws.
    fn texts(&mut self) -> Vec<String> {
        let mut painter = RecordingPainter::default();

        self.list().paint(&mut painter);
        painter
            .calls
            .into_iter()
            .filter_map(|call| match call {
                PaintCall::Text(_, text, _) => Some(text),
                _ => None,
            })
            .collect()
    }

    /// Adds a job and draws.
    ///
    /// # Arguments
    ///
    /// * `job` - The job.
    ///
    /// # Returns
    ///
    /// Its ID.
    fn add(&mut self, job: Job) -> JobId {
        let id = self.model.add(job);

        self.frame();
        id
    }

    /// Returns the middle of a button of the first job row, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `from_right` - 0 for the last button, 1 for the one before it.
    fn button(&self, from_right: i32) -> Point {
        let x = BUTTONS_RIGHT
            - BUTTON_WIDTH as i32 / 2
            - from_right * (BUTTON_WIDTH as i32 + BUTTON_GAP);

        point(x, AT.y + 1 + (HEADER_HEIGHT + ROW_HEIGHT / 2) as i32)
    }

    /// Clicks at a window position.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    fn click(&mut self, position: Point) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.log);

        for event in [
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.log);
            self.frame();
        }
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    fn key(&mut self, key: Key) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }
}

#[test]
fn pause_and_cancel_reach_the_model_and_the_callback() {
    let mut fixture = Fixture::new();
    let job = fixture.add(Job::new("report.pdf").state(JobState::Running));

    fixture.click(fixture.button(1));
    assert_eq!(fixture.model.take_request(job), Some(JobRequest::Pause));
    assert_eq!(fixture.log, ["Pause"]);

    fixture.click(fixture.button(0));
    assert_eq!(fixture.model.take_request(job), Some(JobRequest::Cancel));
    assert_eq!(fixture.log, ["Pause", "Cancel"]);

    // The list only asks: the job runs until the application changes it.
    assert_eq!(fixture.model.get(job).unwrap().state, JobState::Running);
}

#[test]
fn resume_and_retry_reach_the_model_once_the_application_moves_the_job() {
    let mut fixture = Fixture::new();
    let job = fixture.add(Job::new("report.pdf").state(JobState::Running));

    fixture.model.set_state(job, JobState::Paused);
    fixture.frame();
    assert!(fixture.texts().contains(&"Resume".to_string()));

    fixture.click(fixture.button(1));
    assert_eq!(fixture.model.take_request(job), Some(JobRequest::Resume));

    fixture.model.set_state(job, JobState::Cancelled);
    fixture.frame();
    fixture.click(fixture.button(0));
    assert_eq!(fixture.model.take_request(job), Some(JobRequest::Retry));
    assert_eq!(fixture.log, ["Resume", "Retry"]);
}

#[test]
fn a_button_released_elsewhere_asks_nothing() {
    let mut fixture = Fixture::new();
    let job = fixture.add(Job::new("photos.zip"));
    let button = fixture.button(0);

    fixture
        .engine
        .dispatch(InputEvent::MouseMove { position: button }, &mut fixture.log);
    fixture.engine.dispatch(
        InputEvent::MouseDown {
            position: button,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut fixture.log,
    );
    fixture.engine.dispatch(
        InputEvent::MouseUp {
            position: point(AT.x + 60, button.y),
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut fixture.log,
    );
    fixture.frame();

    assert_eq!(fixture.model.take_request(job), None);
    assert!(fixture.log.is_empty());
}

#[test]
fn a_failed_job_shows_its_reason_and_offers_retry() {
    let mut fixture = Fixture::new();
    let job = fixture.add(Job::new("backup.tar").state(JobState::Running));

    fixture.model.fail(job, "Connection reset by peer");
    fixture.frame();

    let texts = fixture.texts();

    assert!(texts.contains(&"Failed (1)".to_string()));
    assert!(texts.contains(&"Failed: Connection reset by peer".to_string()));
    assert!(texts.contains(&"Retry".to_string()));
    assert!(!texts.contains(&"Cancel".to_string()));

    fixture.click(fixture.button(0));
    assert_eq!(fixture.model.take_request(job), Some(JobRequest::Retry));

    // A job that can't be retried offers nothing once failed.
    fixture.model.remove(job);
    fixture.add(Job::new("build").retryable(false).state(JobState::Failed));
    assert!(!fixture.texts().contains(&"Retry".to_string()));
}

#[test]
fn clear_removes_the_finished_rows_of_its_group() {
    let mut fixture = Fixture::new();

    fixture.add(Job::new("notes.txt").state(JobState::Done));
    fixture.add(Job::new("old.txt").state(JobState::Cancelled));

    let running = fixture.add(Job::new("report.pdf").state(JobState::Running));
    let done_header_y = AT.y + 1 + (HEADER_HEIGHT + ROW_HEIGHT + HEADER_HEIGHT / 2) as i32;

    assert!(fixture.texts().contains(&"Done (2)".to_string()));

    fixture.click(point(BUTTONS_RIGHT - 25, done_header_y));

    assert_eq!(fixture.log, ["cleared Done 2"]);
    assert_eq!(fixture.model.ids(), [running]);
    assert!(!fixture.texts().contains(&"Done (2)".to_string()));
}

#[test]
fn the_keyboard_selects_rows_and_asks_for_what_they_allow() {
    let mut fixture = Fixture::new();
    let first = fixture.add(Job::new("report.pdf").state(JobState::Running));
    let second = fixture.add(Job::new("photos.zip").state(JobState::Paused));

    assert!(fixture.engine.widgets().set_focus(fixture.list));
    fixture.frame();

    fixture.key(Key::Down);
    assert_eq!(fixture.list().selected(), Some(first));

    fixture.key(Key::Char(' '));
    assert_eq!(fixture.model.take_request(first), Some(JobRequest::Pause));

    fixture.key(Key::Down);
    fixture.key(Key::Char(' '));
    assert_eq!(fixture.model.take_request(second), Some(JobRequest::Resume));

    fixture.key(Key::Delete);
    assert_eq!(fixture.model.take_request(second), Some(JobRequest::Cancel));

    // Return retries, which a paused job doesn't offer.
    fixture.key(Key::Return);
    assert_eq!(fixture.model.take_request(second), None);

    fixture.key(Key::Home);
    assert_eq!(fixture.list().selected(), Some(first));
    assert_eq!(fixture.log, ["Pause", "Resume", "Cancel"]);
}

#[test]
fn changes_from_another_thread_reach_the_list_without_any_input() {
    let mut fixture = Fixture::new();
    let job = fixture.add(Job::new("report.pdf").detail("0 MB of 85 MB"));
    let worker = fixture.model.clone();

    std::thread::spawn(move || {
        worker.set_state(job, JobState::Running);
        worker.update(job, |job| job.detail = "34 MB of 85 MB".into());
        worker.set_progress(job, Some(0.4), "4.2 MB/s", Some(Duration::from_secs(120)));
    })
    .join()
    .unwrap();

    fixture.frame();

    let texts = fixture.texts();

    assert!(texts.contains(&"Running (1)".to_string()));
    assert!(texts.contains(&"34 MB of 85 MB".to_string()));
    assert!(texts.contains(&"4.2 MB/s · 2 min left".to_string()));
}

#[test]
fn a_thousand_rows_update_together_and_only_those_in_view_are_drawn() {
    let mut fixture = Fixture::new();
    let ids: Vec<JobId> = (0..1000)
        .map(|n| {
            fixture
                .model
                .add(Job::new(format!("job {n}")).state(JobState::Running))
        })
        .collect();
    let workers: Vec<_> = ids
        .chunks(250)
        .map(|chunk| {
            let model = fixture.model.clone();
            let chunk = chunk.to_vec();

            std::thread::spawn(move || {
                for step in 1..=10 {
                    for &id in &chunk {
                        model.set_progress(id, Some(f64::from(step) / 10.0), "1 MB/s", None);
                    }
                }
            })
        })
        .collect();

    for worker in workers {
        worker.join().unwrap();
    }

    let started = Instant::now();

    fixture.frame();

    let texts = fixture.texts();
    let titles = texts.iter().filter(|text| text.starts_with("job ")).count();

    assert!(texts.contains(&"Running (1000)".to_string()));
    assert!(titles <= ROWS as usize + 1, "drew {titles} rows");
    assert!(
        ids.iter()
            .all(|&id| fixture.model.get(id).unwrap().progress == Some(1.0))
    );
    // Generous for a debug build: three frames over 1,000 rows.
    assert!(started.elapsed() < Duration::from_secs(2));

    // Scrolled to the end, the last rows are drawn.
    fixture.list().select(Some(ids[999]));
    assert!(fixture.texts().contains(&"job 999".to_string()));
}

#[test]
fn without_a_sender_the_list_sees_changes_on_its_ticks_while_jobs_run() {
    let mut engine: Engine<()> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));
    let model = ActivityModel::new();
    let job = model.add(Job::new("report.pdf").state(JobState::Running));
    let list = engine.add_widget(ActivityList::new(model.clone()).size(WIDTH, 200));

    engine.widgets().request_animation(list);

    let mut now = Instant::now();
    let mut frame = |engine: &mut Engine<()>| {
        for _ in 0..3 {
            now += Duration::from_millis(16);
            engine.widgets().draw_loop(&mut backend);
            engine.advance(now, &mut ());
        }
    };

    frame(&mut engine);
    model.set_progress(job, Some(0.5), "9.9 MB/s", None);
    frame(&mut engine);

    let mut painter = RecordingPainter::default();

    engine
        .widgets()
        .get_as_mut::<ActivityList>(list)
        .unwrap()
        .paint(&mut painter);

    assert!(
        painter
            .calls
            .iter()
            .any(|call| matches!(call, PaintCall::Text(_, text, _) if text == "9.9 MB/s"))
    );
}

#[test]
fn the_groups_come_in_order_and_clear_is_only_offered_on_finished_ones() {
    let mut fixture = Fixture::new();

    fixture.add(Job::new("a").state(JobState::Failed));
    fixture.add(Job::new("b").state(JobState::Waiting));
    fixture.add(Job::new("c").state(JobState::Running));

    let headers: Vec<String> = fixture
        .texts()
        .into_iter()
        .filter(|text| text.ends_with("(1)") || text == "Clear")
        .collect();

    assert_eq!(
        headers,
        ["Running (1)", "Waiting (1)", "Failed (1)", "Clear"]
    );
    assert!(fixture.model.clear(JobGroup::Waiting).is_empty());
}

#[test]
fn the_sender_wakes_an_idle_list_when_another_thread_adds_a_job() {
    let mut fixture = Fixture::new();

    fixture.add(Job::new("notes.txt").state(JobState::Done));

    // Every job is finished, so the list asks for no ticks: only the sender can tell it.
    let worker = fixture.model.clone();

    std::thread::spawn(move || {
        worker.add(Job::new("photos.zip"));
    })
    .join()
    .unwrap();

    fixture.frame();
    assert!(fixture.texts().contains(&"Waiting (1)".to_string()));
}

#[test]
fn an_idle_list_without_a_sender_shows_a_new_job_at_its_next_event() {
    let mut engine: Engine<()> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));
    let model = ActivityModel::new();
    let list = engine.add_widget(ActivityList::new(model.clone()).size(WIDTH, 200));
    let mut frame = |engine: &mut Engine<()>| {
        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
            engine.advance(Instant::now(), &mut ());
        }
    };
    let titles = |engine: &mut Engine<()>| {
        let mut painter = RecordingPainter::default();

        engine
            .widgets()
            .get_as_mut::<ActivityList>(list)
            .unwrap()
            .paint(&mut painter);
        painter
            .calls
            .into_iter()
            .filter_map(|call| match call {
                PaintCall::Text(_, text, _) => Some(text),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    frame(&mut engine);
    model.add(Job::new("photos.zip"));
    frame(&mut engine);
    assert!(!titles(&mut engine).contains(&"photos.zip".to_string()));

    engine.widgets().request_animation(list);
    frame(&mut engine);
    assert!(titles(&mut engine).contains(&"photos.zip".to_string()));
}
