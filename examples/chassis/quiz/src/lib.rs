//! Quiz: a short multiple-choice quiz whose questions are a file resource.  One form, `Main`,
//! with the question number and a progress bar, the question, four answer radio buttons, and a
//! **Next** button.  The last question shows the score in an alert.
//!
//! The form and the `QUESTIONS` file are in `quiz.prsc`, designed in Chassis.  The handler is in
//! `src/forms/main.rs`, and Chassis generates `src/generated/` from both.
//!
//! * [`app`] loads the form and the questions and wires the handler; [`AppState`] is the quiz.
//! * [`Question`] and [`parse_questions`] read the `QUESTIONS` file.
//! * [`fill_template`] fills `{n}`-style placeholders in the string resources.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod app;

pub use app::{AppState, WINDOW_H, WINDOW_W};

/// The number of answers every question has.
pub const ANSWERS: usize = 4;

/// One multiple-choice question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The question text.
    pub text: String,
    /// The answers, in the order they are shown.
    pub answers: [String; ANSWERS],
    /// The zero-based index of the correct answer.
    pub correct: usize,
}

/// Reads the `QUESTIONS` file.
///
/// Each line is `question|correct|answer 1|answer 2|answer 3|answer 4`, where `correct` is the
/// number, from 1 to 4, of the right answer.  Blank lines and lines that start with `#` are
/// skipped.
///
/// # Arguments
///
/// * `text` - The contents of the file.
///
/// # Returns
///
/// The questions in file order.
///
/// # Errors
///
/// Returns a message naming the line when a line does not have six fields or `correct` is not
/// from 1 to 4.
pub fn parse_questions(text: &str) -> Result<Vec<Question>, String> {
    let mut questions = Vec::new();

    for (number, line) in text.lines().enumerate() {
        let line = line.trim();

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let fields: Vec<&str> = line.split('|').map(str::trim).collect();

        if fields.len() != 2 + ANSWERS {
            return Err(format!(
                "line {}: expected {} fields, found {}",
                number + 1,
                2 + ANSWERS,
                fields.len()
            ));
        }

        let correct = match fields[1].parse::<usize>() {
            Ok(n) if (1..=ANSWERS).contains(&n) => n - 1,
            _ => {
                return Err(format!(
                    "line {}: the correct answer must be from 1 to {ANSWERS}",
                    number + 1
                ));
            }
        };

        questions.push(Question {
            text: fields[0].to_string(),
            answers: [
                fields[2].to_string(),
                fields[3].to_string(),
                fields[4].to_string(),
                fields[5].to_string(),
            ],
            correct,
        });
    }

    Ok(questions)
}

/// Fills the placeholders of a string resource.
///
/// # Arguments
///
/// * `template` - The string, such as `Question {n} of {total}`.
/// * `values` - Each placeholder name and the text that replaces `{name}`.
///
/// # Returns
///
/// The string with every placeholder replaced.
pub fn fill_template(template: &str, values: &[(&str, String)]) -> String {
    values
        .iter()
        .fold(template.to_string(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
}
