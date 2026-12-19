//! Tip calculator: enter a bill, pick a tip percentage, and split it between people.
//!
//! The form is in `tip-calculator.prsc`, designed in Chassis.  The handlers are in
//! `src/forms/main.rs`, and Chassis generates `src/generated/` from both.
//!
//! * [`app`] loads the form, wires its handlers, and shows the results; [`AppState`] holds the
//!   choices.
//! * [`parse_bill`], [`calculate`] and [`format_amount`] are the arithmetic and the number
//!   formatting, with no widgets in them.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod app;

pub use app::{AppState, WINDOW_H, WINDOW_W};

/// The three amounts the calculator shows.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Amounts {
    /// The tip, rounded to cents.
    pub tip: f64,
    /// The bill plus the tip.
    pub total: f64,
    /// The total divided by the number of people, rounded to cents.
    pub each: f64,
}

/// Reads the text of the bill field.
///
/// # Arguments
///
/// * `text` - What was typed: digits with at most one `.`, such as `48.60`.
///
/// # Returns
///
/// The amount, or `None` for empty text, anything that is not a plain non-negative number, or a
/// number too large to calculate with.
pub fn parse_bill(text: &str) -> Option<f64> {
    let text = text.trim();
    let mut dots = 0;

    if text.is_empty()
        || !text.chars().all(|c| {
            dots += usize::from(c == '.');
            c.is_ascii_digit() || c == '.'
        })
        || dots > 1
        || !text.chars().any(|c| c.is_ascii_digit())
    {
        return None;
    }

    text.parse::<f64>().ok().filter(|bill| *bill < 1e9)
}

/// Works out the tip, the total, and each person's share.
///
/// # Arguments
///
/// * `bill` - The bill.
/// * `percent` - The tip, as a percentage of the bill.
/// * `people` - How many people share the total; fewer than one counts as one.
///
/// # Returns
///
/// The [`Amounts`], each rounded to cents.
pub fn calculate(bill: f64, percent: f64, people: u32) -> Amounts {
    let tip = (bill * percent).round() / 100.0;
    let total = bill + tip;
    let each = (total / f64::from(people.max(1)) * 100.0).round() / 100.0;

    Amounts { tip, total, each }
}

/// Formats an amount with two decimals inside a format string from the resource file.
///
/// # Arguments
///
/// * `format` - The format, where `{}` stands for the number, such as `People: {}`.
/// * `amount` - The number to show.
///
/// # Returns
///
/// The text, such as `19.44` for the format `{}`.
pub fn format_amount(format: &str, amount: f64) -> String {
    format.replace("{}", &format!("{amount:.2}"))
}

/// Formats a whole number inside a format string from the resource file.
///
/// # Arguments
///
/// * `format` - The format, where `{}` stands for the number.
/// * `value` - The number to show.
///
/// # Returns
///
/// The text, such as `People: 3`.
pub fn format_count(format: &str, value: u32) -> String {
    format.replace("{}", &value.to_string())
}
