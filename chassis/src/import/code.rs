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
//!
//! A handler several widgets shared becomes one [`Function`], which gets the widget's number when
//! the original did, and each widget's handler calls it.  A handler nothing in Pushrod calls may become a `Function`
//! too.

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
    /// What it does: the calls of the functions it shares with other widgets.
    pub calls: Vec<Call>,
    /// Whether the original handler must have a function even when this one cannot be added.
    pub always: bool,
}

/// A handler's call of a [`Function`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call {
    /// The function, as an index into the functions written.
    pub function: usize,
    /// The widget's number, for a function that gets one.
    pub index: Option<usize>,
    /// The value `focused` must have, for an event that is only half of a registration method's.
    pub focused: Option<bool>,
}

/// A function that is no widget's handler.
#[derive(Debug, Clone)]
pub struct Function {
    /// The function's name, such as `digit_click`.
    pub name: String,
    /// Whether it gets the number of the widget the event is from.
    pub indexed: bool,
    /// Whether a handler calls it.
    pub called: bool,
    /// The original handler's name and code.
    pub source: (String, String),
}

/// The parameter of a function several widgets share.
const INDEX: &[Param] = &[Param {
    name: "index",
    type_path: "usize",
}];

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
/// * `functions` - The functions that are no widget's handler; none is in the file.
/// * `kept` - The code of events with no handler: what it belongs to, and the code.
///
/// # Returns
///
/// The new text.
pub(crate) fn handler_text(
    source: &str,
    handlers: &[Handler],
    functions: &[Function],
    kept: &[(String, String)],
) -> String {
    let mut needed: Vec<&'static str> = Vec::new();
    let mut added = String::new();
    let mut stub_of = |name: &str, params: &'static [Param]| {
        let (text, paths) = stub(source, name, params);

        for path in paths {
            if !needed.contains(&path) {
                needed.push(path);
            }
        }

        text
    };

    for handler in handlers {
        let text = stub_of(&handler.name, handler.params);

        added.push('\n');

        for (title, code) in &handler.sources {
            added.push_str(&comment(title, code));
        }

        let calls: String = handler
            .calls
            .iter()
            .filter_map(|call| {
                let name = &functions.get(call.function)?.name;
                let index = call.index.map(|i| format!(", {i}")).unwrap_or_default();
                let run = format!("{name}(state, ui{index});");

                Some(match call.focused {
                    None => format!("    {run}\n"),
                    Some(true) => format!("    if focused {{\n        {run}\n    }}\n"),
                    Some(false) => format!("    if !focused {{\n        {run}\n    }}\n"),
                })
            })
            .collect();

        match text.strip_suffix("    \n}") {
            Some(signature) if !calls.is_empty() => {
                added.push_str(signature);
                added.push_str(&calls);
                added.push('}');
            }
            _ => added.push_str(&text),
        }

        added.push('\n');
    }

    for function in functions {
        let (title, code) = &function.source;
        let params = if function.indexed { INDEX } else { &[] };

        added.push('\n');

        if function.called {
            added.push_str(&comment(title, code));
        } else {
            added.push_str(&comment(&format!("{title}, which nothing calls yet"), code));
            added.push_str("#[allow(dead_code)]\n");
        }

        added.push_str(&stub_of(&function.name, params));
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
