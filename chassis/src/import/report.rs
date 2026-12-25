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

//! # The import report
//!
//! Says what happened to everything in the original: brought across, changed, or not supported.
//! The dialog shows it beside the preview, and `chassis import` prints it.

/// What happened to one thing in the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It is in the form as it was.
    Brought,
    /// It is in the form, but not as it was.
    Changed,
    /// It is not in the form.
    NotSupported,
}

impl Outcome {
    /// Every outcome, in the report's order.
    pub const ALL: [Outcome; 3] = [Outcome::Brought, Outcome::Changed, Outcome::NotSupported];

    /// Returns the heading of the outcome's part of the report.
    ///
    /// # Returns
    ///
    /// `Brought across`, `Changed`, or `Not supported`.
    pub fn title(self) -> &'static str {
        match self {
            Outcome::Brought => "Brought across",
            Outcome::Changed => "Changed",
            Outcome::NotSupported => "Not supported",
        }
    }
}

/// One line of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What happened.
    pub outcome: Outcome,
    /// The form it is about, as an index into [`Imported::forms`](super::matching::Imported).
    pub form: usize,
    /// What it is about and what happened to it, such as `SaveButton: Cursor = "hand"`.
    pub text: String,
}

/// What came across from the original, and what did not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The lines, in the original's order.
    pub entries: Vec<Entry>,
}

impl Report {
    /// Adds a line.  Control characters become spaces and a very long line is cut short, since
    /// names come from the file as they are.
    ///
    /// # Arguments
    ///
    /// * `outcome` - What happened.
    /// * `form` - The form's index.
    /// * `text` - The line.
    pub fn add(&mut self, outcome: Outcome, form: usize, text: impl Into<String>) {
        /// The longest line, in characters.
        const LONGEST: usize = 400;

        let text: String = text.into();
        let mut line: String = text
            .chars()
            .take(LONGEST)
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();

        if line.len() < text.len() {
            line.push('…');
        }

        self.entries.push(Entry {
            outcome,
            form,
            text: line,
        });
    }

    /// Returns the lines with one outcome.
    ///
    /// # Arguments
    ///
    /// * `outcome` - The outcome.
    ///
    /// # Returns
    ///
    /// The lines, in the original's order.
    pub fn of(&self, outcome: Outcome) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| e.outcome == outcome)
    }

    /// Returns the report in one line.
    ///
    /// # Returns
    ///
    /// Such as `5 brought across, 2 changed, 1 not supported`.
    pub fn summary(&self) -> String {
        Outcome::ALL
            .map(|o| format!("{} {}", self.of(o).count(), o.title().to_lowercase()))
            .join(", ")
    }

    /// Returns the report as rows: each outcome's heading with its count, then its lines.
    ///
    /// # Returns
    ///
    /// Each row's text, and the line it shows; `None` for a heading.
    pub fn rows(&self) -> Vec<(String, Option<&Entry>)> {
        let mut rows = Vec::new();

        for outcome in Outcome::ALL {
            let count = self.of(outcome).count();

            rows.push((format!("{} ({count})", outcome.title()), None));
            rows.extend(
                self.of(outcome)
                    .map(|entry| (format!("    {}", entry.text), Some(entry))),
            );
        }

        rows
    }
}
