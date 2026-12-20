//! The stopwatch's clock: running, stopped, laps, and the text it shows.  It holds no widgets
//! and reads no clock of its own, so a test can give it any times it likes.

use std::time::{Duration, Instant};

/// How many laps the form shows.
pub const SHOWN_LAPS: usize = 5;

/// The time a minute lasts, in seconds, the maximum of the progress bar.
pub const SECONDS_PER_MINUTE: f64 = 60.0;

/// A stopwatch: the time counted so far, whether it is running, and its laps.
#[derive(Debug, Default, Clone)]
pub struct Stopwatch {
    /// The time counted up to the last tick.
    elapsed: Duration,
    /// When the stopwatch last ticked, while it is running.
    since: Option<Instant>,
    /// The length of each lap, oldest first.
    laps: Vec<Duration>,
    /// The elapsed time at the end of the last lap.
    last_lap_at: Duration,
}

impl Stopwatch {
    /// Creates a stopwatch at zero, stopped.
    ///
    /// # Returns
    ///
    /// The new stopwatch.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts, or continues, counting.  Does nothing if it is running.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    pub fn start(&mut self, now: Instant) {
        if self.since.is_none() {
            self.since = Some(now);
        }
    }

    /// Stops counting, keeping the time counted.  Does nothing if it is stopped.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    pub fn stop(&mut self, now: Instant) {
        self.tick(now);
        self.since = None;
    }

    /// Adds the time since the last tick, if the stopwatch is running.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    pub fn tick(&mut self, now: Instant) {
        if let Some(since) = self.since {
            self.elapsed += now.saturating_duration_since(since);
            self.since = Some(now);
        }
    }

    /// Records a lap: the time since the last lap, or since the start for the first.  Does
    /// nothing if the stopwatch is stopped.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    ///
    /// # Returns
    ///
    /// The length of the new lap, or `None` if the stopwatch is stopped.
    pub fn lap(&mut self, now: Instant) -> Option<Duration> {
        self.since?;
        self.tick(now);

        let length = self.elapsed - self.last_lap_at;

        self.laps.push(length);
        self.last_lap_at = self.elapsed;
        Some(length)
    }

    /// Stops the stopwatch and sets it back to zero, forgetting its laps.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns whether the stopwatch is counting.
    ///
    /// # Returns
    ///
    /// `true` if it is running.
    pub fn is_running(&self) -> bool {
        self.since.is_some()
    }

    /// Returns the time counted up to the last tick.
    ///
    /// # Returns
    ///
    /// The elapsed time.
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// Returns every lap, oldest first.
    ///
    /// # Returns
    ///
    /// The lengths of the laps.
    pub fn laps(&self) -> &[Duration] {
        &self.laps
    }

    /// Returns whether **Reset** has anything to do: the stopwatch is stopped and has counted
    /// time or has laps.
    ///
    /// # Returns
    ///
    /// `true` if resetting would change something.
    pub fn can_reset(&self) -> bool {
        !self.is_running() && (!self.elapsed.is_zero() || !self.laps.is_empty())
    }

    /// Returns how far into the current minute the stopwatch is.
    ///
    /// # Returns
    ///
    /// Seconds from `0.0` up to, but not including, `60.0`.
    pub fn seconds_into_minute(&self) -> f64 {
        (centiseconds(self.elapsed) % 6000) as f64 / 100.0
    }
}

/// Returns a time in whole hundredths of a second.
///
/// # Arguments
///
/// * `time` - The time to measure.
///
/// # Returns
///
/// The hundredths of a second, rounded down.
pub fn centiseconds(time: Duration) -> u64 {
    (time.as_millis() / 10) as u64
}

/// Formats a time as `MM:SS.cc`.
///
/// # Arguments
///
/// * `time` - The time to show.
///
/// # Returns
///
/// For example `02:41.37`.
pub fn format_time(time: Duration) -> String {
    let cs = centiseconds(time);

    format!("{:02}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

/// Returns the text of the lap labels: the last [`SHOWN_LAPS`] laps, newest first, and an empty
/// text for each label with no lap.
///
/// # Arguments
///
/// * `laps` - Every lap, oldest first.
///
/// # Returns
///
/// [`SHOWN_LAPS`] texts, such as `Lap 3   00:52.10`.
pub fn lap_texts(laps: &[Duration]) -> Vec<String> {
    (0..SHOWN_LAPS)
        .map(|row| {
            laps.len()
                .checked_sub(row + 1)
                .map(|index| format!("Lap {}   {}", index + 1, format_time(laps[index])))
                .unwrap_or_default()
        })
        .collect()
}
