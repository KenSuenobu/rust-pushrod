//! Stopwatch: a Chassis example with a timer, a progress bar, and buttons that are enabled by
//! state.  One form, `Main`, with a large time label, a progress bar for the current minute,
//! **Start/Stop**, **Lap**, and **Reset** buttons, and labels for the last five laps.
//!
//! The form is in `stopwatch.prsc`, designed in Chassis.  The handlers are in
//! `src/forms/main.rs`, and Chassis generates `src/generated/` from both.
//!
//! * [`app`] loads the form, wires its handlers, and starts the timer.
//! * [`stopwatch`] is the clock: running, stopped, laps, and the text it shows.
//! * [`timer`] is the tick handler, which the timer calls every ten milliseconds.
//! * [`refresh`] shows the clock in the widgets.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod app;
pub mod stopwatch;
pub mod timer;

pub use app::{AppState, WINDOW_H, WINDOW_W, refresh};
pub use stopwatch::Stopwatch;
