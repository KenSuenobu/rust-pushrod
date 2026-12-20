//! Loads the `Main` form, starts the timer, and holds the application's state.

use crate::generated::{self, ids};
use crate::stopwatch::{SECONDS_PER_MINUTE, SHOWN_LAPS, Stopwatch, format_time, lap_texts};
use crate::timer;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::error::{Error, Result};
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::text::Text;
use std::time::Duration;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../stopwatch.prsc");

/// The window's width, the form's width.
pub const WINDOW_W: u32 = 340;
/// The window's height, the form's height.
pub const WINDOW_H: u32 = 260;

/// How often the timer ticks and the display is refreshed.
pub const TICK: Duration = Duration::from_millis(10);

/// The caption of **Start/Stop** while the stopwatch is stopped: the `START` string.
pub const START_CAPTION: &str = "Start";
/// The caption of **Start/Stop** while the stopwatch is running: the `STOP` string.
pub const STOP_CAPTION: &str = "Stop";

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {
    /// The clock.
    pub watch: Stopwatch,
    /// How many times the timer has ticked.
    pub ticks: u64,
    /// The large time label.
    pub time_label: WidgetId,
    /// The progress bar for the current minute.
    pub progress: WidgetId,
    /// The Start/Stop button.
    pub start_stop: WidgetId,
    /// The Lap button.
    pub lap: WidgetId,
    /// The Reset button.
    pub reset: WidgetId,
    /// The lap labels, newest lap first.
    pub lap_labels: Vec<WidgetId>,
}

/// Creates the engine, loads the `Main` form, wires its handlers, and starts the timer.
///
/// # Returns
///
/// The engine and the state, ready to run or to drive with `Engine::dispatch`.
///
/// # Errors
///
/// Returns the error of loading the resource file or the form.
pub fn build() -> Result<(Engine<AppState>, AppState)> {
    let file = FormFile::from_bytes(RESOURCES)
        .map_err(|e| Error::form_file("stopwatch.prsc", e.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 60);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, "Main")?;
    let lap_ids = [
        ids::main::LAP_1,
        ids::main::LAP_2,
        ids::main::LAP_3,
        ids::main::LAP_4,
        ids::main::LAP_5,
    ];
    let state = AppState {
        watch: Stopwatch::new(),
        ticks: 0,
        time_label: form.widget(ids::main::TIME_LABEL).unwrap_or_default(),
        progress: form.widget(ids::main::MINUTE_PROGRESS).unwrap_or_default(),
        start_stop: form.widget(ids::main::START_STOP).unwrap_or_default(),
        lap: form.widget(ids::main::LAP).unwrap_or_default(),
        reset: form.widget(ids::main::RESET).unwrap_or_default(),
        lap_labels: lap_ids
            .iter()
            .map(|id| form.widget(*id).unwrap_or_default())
            .collect(),
    };

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(form.root())
        && root.get_color().a == 0
    {
        root.set_color(pushrod::color::Color::RGB(235, 235, 235));
    }

    generated::main_wiring::wire(&mut engine, &form);
    engine.on_timer(TICK, true, timer::on_tick);
    refresh(&state, engine.widgets());
    Ok((engine, state))
}

/// Shows the clock in the widgets: the time, the progress bar, the Start/Stop caption, which
/// buttons are enabled, and the last five laps.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `widgets` - The form's widgets.
pub fn refresh(state: &AppState, widgets: &mut WidgetCache) {
    let watch = &state.watch;

    if let Some(label) = widgets.get_as_mut::<Text>(state.time_label) {
        label.set_text(format_time(watch.elapsed()));
    }

    if let Some(bar) = widgets.get_as_mut::<ProgressBar>(state.progress) {
        bar.set_max(SECONDS_PER_MINUTE);
        bar.set_value(Some(watch.seconds_into_minute()));
    }

    if let Some(button) = widgets.get_as_mut::<Button>(state.start_stop) {
        let caption = if watch.is_running() {
            STOP_CAPTION
        } else {
            START_CAPTION
        };

        if button.get_text() != caption {
            button.set_text(caption.to_string());
        }
    }

    // Lap needs a running stopwatch; Reset needs a stopped one with something to forget.
    if let Some(button) = widgets.get_mut(state.lap) {
        button.set_enabled(watch.is_running());
    }

    if let Some(button) = widgets.get_mut(state.reset) {
        button.set_enabled(watch.can_reset());
    }

    let texts = lap_texts(watch.laps());

    for (id, text) in state.lap_labels.iter().zip(texts).take(SHOWN_LAPS) {
        if let Some(label) = widgets.get_as_mut::<Text>(*id)
            && label.get_text() != text
        {
            label.set_text(text);
        }
    }
}
