//! Hello, Chassis: the smallest Chassis application.  One form, `Main`, with a greeting label, a
//! label that shows the click count, and a **Click Me** button.
//!
//! The form is in `hello.prsc`, designed in Chassis.  The handler is in `src/forms/main.rs`, and
//! Chassis generates `src/generated/` from both.
//!
//! * [`app`] loads the form and wires its handler; [`AppState`] counts the clicks.
//! * [`click_message`] is the text the count label shows.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod app;

pub use app::{AppState, WINDOW_H, WINDOW_W};

/// Returns the text of the count label.
///
/// # Arguments
///
/// * `clicks` - How many times the button was clicked.
///
/// # Returns
///
/// `Clicked 1 time` for one click, otherwise `Clicked <n> times`.
pub fn click_message(clicks: u32) -> String {
    match clicks {
        1 => "Clicked 1 time".to_string(),
        n => format!("Clicked {n} times"),
    }
}
