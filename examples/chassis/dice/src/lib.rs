//! Dice roller: roll one to four dice and see their total.  One form, `Main`, with a **Roll**
//! button, a slider for the number of dice, a Row of die faces, and the total.
//!
//! The form and the six die icons (`DIE_1` to `DIE_6`) are in `dice.prsc`, designed in Chassis.
//! The handlers are in `src/forms/main.rs`, and Chassis generates `src/generated/` from both.
//!
//! * [`app`] loads the form and its resources and wires the handlers; [`AppState`] holds the
//!   dice.
//! * [`Dice`] is the rolling and the counting, with no window in it, so it can be tested alone.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod app;
pub mod dice;

pub use app::{AppState, WINDOW_H, WINDOW_W};
pub use dice::{Dice, MAX_DICE};
