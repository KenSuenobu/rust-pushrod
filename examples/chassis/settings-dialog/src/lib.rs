//! The Settings dialog: a main window with a **Settings** button that opens a modal preferences
//! dialog with **OK**, **Cancel**, and **Apply**.
//!
//! The forms, `Main` and `Settings`, are in `settings.prsc`, designed in Chassis.  The handlers
//! are in `src/forms/`, and Chassis generates `src/generated/` from both.
//!
//! * [`app`] loads the forms, wires their handlers, and holds [`AppState`].
//! * [`prefs`] holds the [`Settings`] values and copies them between the application state and
//!   the dialog's widgets.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod app;
pub mod prefs;

pub use app::{AppState, WINDOW_H, WINDOW_W};
pub use prefs::{CheckState, Settings, TextSize};
