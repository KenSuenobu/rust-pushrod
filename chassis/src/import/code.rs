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

//! # The handlers of an imported form
//!
//! Each event with a match becomes an empty handler, with the original code in a comment above
//! it.  The code of an event with no match is kept as a comment of its own.  Nothing from the
//! original is ever code in the handler file: every line of it is a comment.

use std::collections::HashSet;

use crate::code::handlers::{Param, stub};
use crate::code::imports::insertion;
use crate::project::handlers::scan_functions;

/// A handler to write.
#[derive(Debug, Clone)]
pub struct Handler {
    /// The function's name, such as `on_save_button_clicked`.
    pub name: String,
    /// The widget it belongs to, by ID.
    pub widget: String,
    /// The engine registration method, such as `on_click`.
    pub callback: &'static str,
    /// Its parameters after `state` and `ui`.
    pub params: &'static [Param],
    /// The original handlers it stands for: each one's name and code.
    pub sources: Vec<(String, String)>,
}

/// Lists the functions of a handler file.
///
/// # Arguments
///
/// * `source` - The handler file.
///
/// # Returns
///
/// Their names; `None` when the file does not parse.
pub(crate) fn functions(source: &str) -> Option<HashSet<String>> {
    let (functions, clean) = scan_functions(source)?;

    clean.then(|| functions.into_iter().map(|f| f.name).collect())
}

/// Writes text as line comments.
///
/// # Arguments
///
/// * `title` - What the code is, in the first line.
/// * `code` - The original code; may be empty.
///
/// # Returns
///
/// The comment, each line ending in a newline.
fn comment(title: &str, code: &str) -> String {
    let code = code.replace("\r\n", "\n");
    let mut out = String::new();
    let title = title.replace(['\n', '\r'], " ");
    let lines = std::iter::once(format!("Imported from {title}"))
        .chain(code.trim_end().split(['\n', '\r']).map(String::from))
        .enumerate()
        .filter(|(i, line)| *i == 0 || !code.trim().is_empty() || !line.is_empty());

    for (i, line) in lines {
        let indent = if i == 0 { "" } else { "    " };
        // Characters that reorder text would hide what the comment says, and the compiler
        // refuses them; other control characters have no place in source.
        let line: String = line
            .chars()
            .map(|c| match c {
                '\t' => "    ".to_string(),
                '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => c.escape_unicode().to_string(),
                c if c.is_control() => c.escape_unicode().to_string(),
                c => c.to_string(),
            })
            .collect();

        out.push_str(format!("// {indent}{line}").trim_end());
        out.push('\n');
    }

    out
}

/// Adds handlers to a form's handler file.
///
/// # Arguments
///
/// * `source` - The handler file, which parses.
/// * `handlers` - The handlers; none is in the file.
/// * `kept` - The code of events with no handler: what it belongs to, and the code.
///
/// # Returns
///
/// The new text.
pub(crate) fn handler_text(
    source: &str,
    handlers: &[Handler],
    kept: &[(String, String)],
) -> String {
    let mut needed: Vec<&'static str> = Vec::new();
    let mut added = String::new();

    for handler in handlers {
        let (text, paths) = stub(source, &handler.name, handler.params);

        for path in paths {
            if !needed.contains(&path) {
                needed.push(path);
            }
        }

        added.push('\n');

        for (title, code) in &handler.sources {
            added.push_str(&comment(title, code));
        }

        added.push_str(&text);
        added.push('\n');
    }

    for (title, code) in kept {
        added.push('\n');
        added.push_str(&comment(&format!("{title}, which has no handler"), code));
    }

    let mut out = source.to_string();

    if let Some((at, lines)) = insertion(source, &needed) {
        out.insert_str(at, &lines);
    }

    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }

    out.push_str(&added);
    out
}
