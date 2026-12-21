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

//! # Handler recipes
//!
//! A recipe is a small task done in a handler, explained: show a message, open a file into a text
//! area, fill a list from a `Vec`.  The **Recipes** dialog lists them (see
//! [`recipe_dialog`](super::recipe_dialog)); this module reads them, searches them, and works out
//! the edit that inserts one into a handler file.
//!
//! Each recipe is a plain file in `chassis/recipes/`, so adding one is a pull request.  The file
//! starts with a header of `// key: value` lines, and the rest is the code that goes into the
//! handler:
//!
//! ```text
//! // title: Show text in a label
//! // summary: Changes what a label says.
//! // use: pushrod_widgets::text::Text
//! // widget: label pushrod.text StatusLabel
//! // helper: widget_named
//! if let Some(label) = widget_named(ui.widgets(), "{{label}}")
//!     .and_then(|id| ui.get_mut::<Text>(id))
//! {
//!     label.set_text("Ready".to_string());
//! }
//! ```
//!
//! | Key | Meaning |
//! |---|---|
//! | `title` | The name in the list. |
//! | `summary` | One line that says what it does. |
//! | `use` | A path the code needs imported, one per line; Chassis adds the `use` line if the file lacks it. |
//! | `widget` | A placeholder for one of the form's widgets: its name in the code, the widget type it takes (`*` for any), and the name used when the form has no such widget. |
//! | `helper` | A function from `chassis/recipes/helpers/` that the code calls; Chassis adds it once, at the end of the file. |
//!
//! In the code, `{{name}}` is replaced by the name of the widget chosen for the placeholder, and
//! `{{form}}` by the form's module, such as `contact_dialog`.  Widgets are found by name at run
//! time (by `widget_named`, in `chassis/recipes/helpers/`), so a recipe compiles whatever
//! the names are.
//!
//! ```mermaid
//! flowchart LR
//!     files[chassis/recipes/*.rs] --> parse[parse_recipe] --> library[library]
//!     library --> search[search] --> dialog[Recipes dialog]
//!     dialog -->|Insert| plan[plan] --> edits[Body at the caret, helpers at the end, use lines at the top]
//!     edits --> editor[Code editor, one undo step]
//! ```

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::sync::OnceLock;

use pushrod::form::{FormFile, SymbolKind};
use tree_sitter::Parser;

use super::handlers::body_caret;
use super::imports;
use crate::project::form_module;
use crate::project::handlers::scan_functions;

/// The recipes built into Chassis, by name: each file in `chassis/recipes/`.
pub const BUILT_IN: &[(&str, &str)] = &[
    ("ask_yes_no", include_str!("../../recipes/ask_yes_no.rs")),
    (
        "clear_fields",
        include_str!("../../recipes/clear_fields.rs"),
    ),
    (
        "close_window",
        include_str!("../../recipes/close_window.rs"),
    ),
    (
        "confirm_before_closing",
        include_str!("../../recipes/confirm_before_closing.rs"),
    ),
    (
        "copy_to_clipboard",
        include_str!("../../recipes/copy_to_clipboard.rs"),
    ),
    (
        "enable_button_when_filled",
        include_str!("../../recipes/enable_button_when_filled.rs"),
    ),
    (
        "enable_with_check_box",
        include_str!("../../recipes/enable_with_check_box.rs"),
    ),
    (
        "fill_list_from_vec",
        include_str!("../../recipes/fill_list_from_vec.rs"),
    ),
    (
        "fill_table_from_vec",
        include_str!("../../recipes/fill_table_from_vec.rs"),
    ),
    ("focus_field", include_str!("../../recipes/focus_field.rs")),
    (
        "greet_from_field",
        include_str!("../../recipes/greet_from_field.rs"),
    ),
    (
        "open_file_into_text_area",
        include_str!("../../recipes/open_file_into_text_area.rs"),
    ),
    ("open_url", include_str!("../../recipes/open_url.rs")),
    (
        "save_text_area_to_file",
        include_str!("../../recipes/save_text_area_to_file.rs"),
    ),
    (
        "selected_list_row",
        include_str!("../../recipes/selected_list_row.rs"),
    ),
    (
        "set_label_text",
        include_str!("../../recipes/set_label_text.rs"),
    ),
    (
        "set_progress",
        include_str!("../../recipes/set_progress.rs"),
    ),
    (
        "show_hide_widget",
        include_str!("../../recipes/show_hide_widget.rs"),
    ),
    (
        "show_message",
        include_str!("../../recipes/show_message.rs"),
    ),
    (
        "start_stop_timer",
        include_str!("../../recipes/start_stop_timer.rs"),
    ),
    (
        "switch_tab_page",
        include_str!("../../recipes/switch_tab_page.rs"),
    ),
    (
        "validate_fields_before_ok",
        include_str!("../../recipes/validate_fields_before_ok.rs"),
    ),
];

/// The helpers the recipes call, by function name: each file in `chassis/recipes/helpers/`.
pub const BUILT_IN_HELPERS: &[(&str, &str)] = &[
    (
        "timer_tick",
        include_str!("../../recipes/helpers/timer_tick.rs"),
    ),
    (
        "widget_named",
        include_str!("../../recipes/helpers/widget_named.rs"),
    ),
];

/// The placeholder every recipe may use for the form's module, such as `contact_dialog`.
pub const FORM_PLACEHOLDER: &str = "form";

/// The widget type of a placeholder that takes any widget.
pub const ANY_WIDGET: &str = "*";

/// What the status bar says when the caret is outside every function.
pub const NOT_IN_A_HANDLER: &str = "Put the caret inside a handler, then insert the recipe";

/// Why a recipe cannot be read or inserted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeError(pub String);

impl fmt::Display for RecipeError {
    /// Writes the reason.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RecipeError {}

/// A placeholder in a recipe for one of the form's widgets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placeholder {
    /// Its name in the code, written `{{name}}` there, such as `label`.
    pub name: String,
    /// The widget type it takes, such as `pushrod.text`; [`ANY_WIDGET`] for any.
    pub type_name: String,
    /// The widget name used when the form has no widget of that type, such as `StatusLabel`.
    pub fallback: String,
}

/// A recipe, read from its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    /// Its file's name without `.rs`, such as `show_message`.
    pub id: String,
    /// The name in the list, such as `Show a message`.
    pub title: String,
    /// One line that says what it does.
    pub summary: String,
    /// The paths the code needs imported, such as `pushrod_widgets::text::Text`.
    pub uses: Vec<String>,
    /// The placeholders for the form's widgets, in the order the dialog shows them.
    pub widgets: Vec<Placeholder>,
    /// The helpers the code calls, by function name.
    pub helpers: Vec<String>,
    /// The code that goes into the handler, with its placeholders.
    pub code: String,
}

/// A helper function that recipes share, read from its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Helper {
    /// The function's name, which is its file's name, such as `widget_named`.
    pub name: String,
    /// The paths it needs imported.
    pub uses: Vec<String>,
    /// The items to add at the end of the handler file: the function, and anything it needs.
    pub code: String,
}

/// The recipes and helpers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Library {
    /// The recipes, by title.
    pub recipes: Vec<Recipe>,
    /// The helpers.
    pub helpers: Vec<Helper>,
}

/// One change to a handler file: replace a range with text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The bytes to replace; empty to insert.
    pub range: Range<usize>,
    /// The new text.
    pub text: String,
}

/// The edits that insert a recipe, and where the caret goes afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The edits, last in the file first, so each one's range is still right when it is made.
    pub edits: Vec<Edit>,
    /// Where the caret goes once the edits are made: at the first code inserted.
    pub caret: usize,
}

/// Splits a header line into its key and value.
///
/// # Arguments
///
/// * `line` - A line of a recipe file.
///
/// # Returns
///
/// The key and the value, trimmed; `None` for a line that is not a header line.
fn header_line(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.strip_prefix("// ")?.split_once(':')?;

    ["title", "summary", "use", "widget", "helper"]
        .contains(&key)
        .then(|| (key, value.trim()))
}

/// Returns whether a name can be a placeholder or a widget name: letters, digits, and
/// underscores, not starting with a digit.
///
/// # Arguments
///
/// * `name` - The name.
///
/// # Returns
///
/// `true` if it can.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Lists the placeholders written in some code, `{{name}}`, in the order they first appear.
///
/// # Arguments
///
/// * `code` - The code.
///
/// # Returns
///
/// The placeholders' names.
pub fn placeholders_in(code: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut rest = code;

    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            break;
        };
        let name = &after[..end];

        if is_name(name) && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }

        rest = &after[end + 2..];
    }

    names
}

/// Reads a recipe file.
///
/// # Arguments
///
/// * `id` - The file's name without `.rs`.
/// * `text` - The file.
///
/// # Returns
///
/// The recipe.
///
/// # Errors
///
/// A [`RecipeError`] for a file with no title, summary, or code; a `widget` line that is not a
/// name, a type, and a fallback name; or a placeholder that is used but not declared, or declared
/// but not used.
///
/// ```
/// use chassis::code::recipes::parse_recipe;
///
/// let recipe = parse_recipe(
///     "close_window",
///     "// title: Close the window\n// summary: Ends the application.\nui.quit();\n",
/// )
/// .unwrap();
///
/// assert_eq!(recipe.title, "Close the window");
/// assert_eq!(recipe.code, "ui.quit();\n");
/// ```
pub fn parse_recipe(id: &str, text: &str) -> Result<Recipe, RecipeError> {
    let fail = |reason: String| RecipeError(format!("Recipe {id}: {reason}"));
    let mut recipe = Recipe {
        id: id.to_string(),
        title: String::new(),
        summary: String::new(),
        uses: Vec::new(),
        widgets: Vec::new(),
        helpers: Vec::new(),
        code: String::new(),
    };
    let mut lines = text.split_inclusive('\n').peekable();

    while let Some((key, value)) = lines.peek().and_then(|line| header_line(line.trim_end())) {
        match key {
            "title" => recipe.title = value.to_string(),
            "summary" => recipe.summary = value.to_string(),
            "use" => recipe.uses.push(value.to_string()),
            "helper" => recipe.helpers.push(value.to_string()),
            _ => {
                let parts: Vec<&str> = value.split_whitespace().collect();
                let [name, type_name, fallback] = parts[..] else {
                    return Err(fail(format!(
                        "`widget: {value}` is not a name, a type, and a fallback name"
                    )));
                };

                if !is_name(name) || name == FORM_PLACEHOLDER || !is_name(fallback) {
                    return Err(fail(format!(
                        "`widget: {value}` has a name that cannot be used"
                    )));
                }

                recipe.widgets.push(Placeholder {
                    name: name.to_string(),
                    type_name: type_name.to_string(),
                    fallback: fallback.to_string(),
                });
            }
        }

        lines.next();
    }

    recipe.code = lines.collect();

    if recipe.title.is_empty() || recipe.summary.is_empty() {
        return Err(fail("a recipe needs a title and a summary".to_string()));
    }

    if recipe.code.trim().is_empty() {
        return Err(fail("a recipe needs code".to_string()));
    }

    let used = placeholders_in(&recipe.code);

    for name in &used {
        if name != FORM_PLACEHOLDER && !recipe.widgets.iter().any(|w| &w.name == name) {
            return Err(fail(format!("{{{{{name}}}}} is used but not declared")));
        }
    }

    for widget in &recipe.widgets {
        if !used.contains(&widget.name) {
            return Err(fail(format!(
                "{{{{{}}}}} is declared but not used",
                widget.name
            )));
        }
    }

    Ok(recipe)
}

/// Reads a helper file: its `// use:` lines, then its items.
///
/// # Arguments
///
/// * `name` - The helper's function name, which is its file's name.
/// * `text` - The file.
///
/// # Returns
///
/// The helper.
pub fn parse_helper(name: &str, text: &str) -> Helper {
    let mut uses = Vec::new();
    let mut lines = text.split_inclusive('\n').peekable();

    while let Some(path) = lines
        .peek()
        .and_then(|line| line.trim_end().strip_prefix("// use:"))
    {
        uses.push(path.trim().to_string());
        lines.next();
    }

    Helper {
        name: name.to_string(),
        uses,
        code: lines.collect::<String>().trim_end().to_string(),
    }
}

/// Reads recipe and helper files into a library, the recipes sorted by title.  A recipe file
/// that cannot be read is left out.
///
/// # Arguments
///
/// * `recipes` - The recipe files, by name.
/// * `helpers` - The helper files, by function name.
///
/// # Returns
///
/// The library.
pub fn load(recipes: &[(&str, &str)], helpers: &[(&str, &str)]) -> Library {
    let mut library = Library {
        recipes: recipes
            .iter()
            .filter_map(|(id, text)| parse_recipe(id, text).ok())
            .collect(),
        helpers: helpers
            .iter()
            .map(|(name, text)| parse_helper(name, text))
            .collect(),
    };

    library.recipes.sort_by(|a, b| a.title.cmp(&b.title));
    library
}

/// Returns the recipes built into Chassis, read once.
///
/// # Returns
///
/// The library of [`BUILT_IN`] and [`BUILT_IN_HELPERS`].
pub fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();

    LIBRARY.get_or_init(|| load(BUILT_IN, BUILT_IN_HELPERS))
}

/// Finds the recipes whose title or summary has every word of a search.
///
/// # Arguments
///
/// * `recipes` - The recipes.
/// * `query` - The search, such as `open file`; case does not matter.  Empty finds every recipe.
///
/// # Returns
///
/// The indexes of the recipes found, in order.
///
/// ```
/// use chassis::code::recipes::{library, search};
///
/// let recipes = &library().recipes;
/// let found = search(recipes, "FILE text");
///
/// assert!(found.iter().any(|&i| recipes[i].id == "open_file_into_text_area"));
/// assert!(search(recipes, "no such recipe").is_empty());
/// ```
pub fn search(recipes: &[Recipe], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();

    recipes
        .iter()
        .enumerate()
        .filter(|(_, recipe)| {
            let text = format!("{} {}", recipe.title, recipe.summary).to_lowercase();

            words.iter().all(|word| text.contains(word.as_str()))
        })
        .map(|(at, _)| at)
        .collect()
}

/// Lists the named widgets of a form that a placeholder can take, in the form's order.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
/// * `type_name` - The widget type, such as `pushrod.text`; [`ANY_WIDGET`] for any.
///
/// # Returns
///
/// The widgets' names, such as `OkButton`.  A widget with no name is left out: the code finds
/// widgets by name.
pub fn candidates(file: &FormFile, root: u32, type_name: &str) -> Vec<String> {
    let mut objects = file.children(root);
    let mut at = 0;

    while let Some(&object) = objects.get(at) {
        objects.extend(file.children(object));
        at += 1;
    }

    objects.sort_unstable();
    objects
        .into_iter()
        .filter(|&object| {
            type_name == ANY_WIDGET
                || file
                    .objects
                    .get(object as usize)
                    .is_some_and(|record| record.type_name == type_name)
        })
        .filter_map(|object| {
            file.symbols
                .iter()
                .find(|s| s.kind == SymbolKind::Id && s.id == object)
                .map(|s| s.name.clone())
        })
        .collect()
}

/// Replaces the placeholders in some code.
///
/// # Arguments
///
/// * `code` - The code, with `{{name}}` placeholders.
/// * `values` - Each placeholder's name and what replaces it.
///
/// # Returns
///
/// The code; a placeholder with no value is left as it is.
///
/// ```
/// use std::collections::HashMap;
/// use chassis::code::recipes::fill;
///
/// let values = HashMap::from([("label", "StatusLabel")]);
///
/// assert_eq!(fill("find(\"{{label}}\")", &values), "find(\"StatusLabel\")");
/// ```
pub fn fill(code: &str, values: &HashMap<&str, &str>) -> String {
    let mut out = code.to_string();

    for (name, value) in values {
        out = out.replace(&format!("{{{{{name}}}}}"), value);
    }

    out
}

/// Returns what each placeholder of a recipe is replaced by: the widget chosen for it, or its
/// fallback when none is, and the form's module for `{{form}}`.
///
/// # Arguments
///
/// * `recipe` - The recipe.
/// * `form` - The form's name, such as `ContactDialog`.
/// * `choices` - The widget chosen for each placeholder, in order; a missing or empty one takes
///   the fallback.
///
/// # Returns
///
/// The values, by placeholder name.
pub fn values(recipe: &Recipe, form: &str, choices: &[String]) -> HashMap<String, String> {
    let mut values: HashMap<String, String> = recipe
        .widgets
        .iter()
        .enumerate()
        .map(|(at, widget)| {
            let chosen = choices
                .get(at)
                .filter(|choice| !choice.is_empty())
                .unwrap_or(&widget.fallback);

            (widget.name.clone(), chosen.clone())
        })
        .collect();

    values.insert(FORM_PLACEHOLDER.to_string(), form_module(form));
    values
}

/// Returns a recipe's code with its placeholders replaced, as it is inserted.
///
/// # Arguments
///
/// * `recipe` - The recipe.
/// * `form` - The form's name.
/// * `choices` - The widget chosen for each placeholder; see [`values`].
///
/// # Returns
///
/// The code.
pub fn filled(recipe: &Recipe, form: &str, choices: &[String]) -> String {
    let values = values(recipe, form, choices);
    let values: HashMap<&str, &str> = values
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();

    fill(&recipe.code, &values)
}

/// Returns the spaces and tabs a line starts with.
///
/// # Arguments
///
/// * `line` - The line.
///
/// # Returns
///
/// Its indentation.
fn indentation(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// Finds the innermost statement of a block that covers a line, so code inserted after it does
/// not split a statement written over several lines.
///
/// # Arguments
///
/// * `source` - The source text.
/// * `line_start` - The byte offset of the line's start.
///
/// # Returns
///
/// The byte offsets of the start of the statement's first line and of the end of its last line
/// (before its newline); `None` when the line's first code is in no statement of a block.
fn statement_lines(source: &str, line_start: usize) -> Option<(usize, usize)> {
    let line_end = source[line_start..]
        .find('\n')
        .map_or(source.len(), |n| line_start + n);
    let first = line_start + indentation(&source[line_start..line_end]).len();

    if first >= line_end {
        return None;
    }

    let mut parser = Parser::new();

    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;

    let tree = parser.parse(source, None)?;
    let mut node = tree.root_node().descendant_for_byte_range(first, first)?;

    loop {
        let parent = node.parent()?;

        if parent.kind() == "block" && node.is_named() {
            break;
        }

        node = parent;
    }

    let start = source[..node.start_byte()].rfind('\n').map_or(0, |n| n + 1);
    let end = source[node.end_byte()..]
        .find('\n')
        .map_or(source.len(), |n| node.end_byte() + n);

    Some((start, end))
}

/// Indents every line of some code that is not empty.
///
/// # Arguments
///
/// * `code` - The code; a newline at its end is dropped.
/// * `indent` - What each line starts with.
///
/// # Returns
///
/// The lines, joined by newlines, with no newline at the end.
fn indented(code: &str, indent: &str) -> String {
    code.trim_end_matches('\n')
        .lines()
        .map(|line| {
            if line.trim().is_empty() {
                String::new()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Works out the edits that insert a recipe into a handler file: its code in the function the
/// caret is in, the helpers it calls that the file lacks at the end of the file, and the `use`
/// lines the file lacks at the top.
///
/// The code goes on new lines after the statement the caret's line is in, at that statement's
/// indentation, so a statement written over several lines is not split; on an empty line, in
/// place of it.  With the caret on a function's signature or closing brace, it
/// goes at the start of the body.
///
/// # Arguments
///
/// * `source` - The handler file.
/// * `caret` - The caret, as a byte offset.
/// * `recipe` - The recipe.
/// * `form` - The form's name, for `{{form}}`.
/// * `choices` - The widget chosen for each placeholder; see [`values`].
/// * `helpers` - The helpers the recipe may call.
///
/// # Returns
///
/// The plan.
///
/// # Errors
///
/// A [`RecipeError`] when the file has syntax errors, the caret is not in a function, or the file
/// uses the name of a type the recipe needs for something else.
pub fn plan(
    source: &str,
    caret: usize,
    recipe: &Recipe,
    form: &str,
    choices: &[String],
    helpers: &[Helper],
) -> Result<Plan, RecipeError> {
    let module = form_module(form);
    let Some((functions, true)) = scan_functions(source) else {
        return Err(RecipeError(format!(
            "Fix the syntax errors in {module}.rs first"
        )));
    };
    let caret = caret.min(source.len());
    let function = functions
        .iter()
        .find(|f| f.range.start <= caret && caret <= f.range.end)
        .ok_or_else(|| RecipeError(NOT_IN_A_HANDLER.to_string()))?;
    let body = function
        .body
        .clone()
        .ok_or_else(|| RecipeError(NOT_IN_A_HANDLER.to_string()))?;
    let inside = body.start < caret && caret < body.end;
    let at = if inside {
        caret
    } else {
        body_caret(source, &function.name).unwrap_or(body.start + 1)
    }
    .clamp(body.start + 1, body.end - 1);
    let line_start = source[..at].rfind('\n').map_or(0, |n| n + 1);
    let line_end = source[at..].find('\n').map_or(source.len(), |n| at + n);
    let line = &source[line_start..line_end];
    let function_indent = {
        let start = source[..function.range.start]
            .rfind('\n')
            .map_or(0, |n| n + 1);

        indentation(&source[start..function.range.start]).to_string()
    };
    let code = filled(recipe, form, choices);
    let (body_edit, body_caret_offset) = if line_start > body.start && line_end < body.end - 1 {
        let indent = match indentation(line) {
            "" => format!("{function_indent}    "),
            indent => indent.to_string(),
        };
        let lines = indented(&code, &indent);

        if line.trim().is_empty() {
            let caret = line_start + indent.len();

            (
                Edit {
                    range: line_start..line_end,
                    text: lines,
                },
                caret,
            )
        } else if !inside {
            // From the signature: before the body's first line of code.
            let caret = line_start + indent.len();

            (
                Edit {
                    range: line_start..line_start,
                    text: format!("{lines}\n"),
                },
                caret,
            )
        } else {
            // After the whole statement the caret's line is in, at its first line's indentation.
            let (indent, end) = match statement_lines(source, line_start) {
                Some((start, end)) => match indentation(&source[start..end]) {
                    "" => (format!("{function_indent}    "), end),
                    indent => (indent.to_string(), end),
                },
                None => (indent, line_end),
            };
            let lines = indented(&code, &indent);
            let caret = end + 1 + indent.len();

            (
                Edit {
                    range: end..end,
                    text: format!("\n{lines}"),
                },
                caret,
            )
        }
    } else {
        let indent = format!("{function_indent}    ");
        let lines = indented(&code, &indent);
        let caret = at + 1 + indent.len();

        (
            Edit {
                range: at..at,
                text: format!("\n{lines}\n{function_indent}"),
            },
            caret,
        )
    };

    let defined: Vec<&str> = functions.iter().map(|f| f.name.as_str()).collect();
    let mut added: Vec<&Helper> = Vec::new();

    for name in &recipe.helpers {
        let helper = helpers
            .iter()
            .find(|h| &h.name == name)
            .ok_or_else(|| RecipeError(format!("Recipe {}: no helper {name}", recipe.id)))?;

        if !defined.contains(&name.as_str()) && !added.contains(&helper) {
            added.push(helper);
        }
    }

    let mut edits = Vec::new();

    if !added.is_empty() {
        let form_value = HashMap::from([(FORM_PLACEHOLDER, module.as_str())]);
        let items: Vec<String> = added.iter().map(|h| fill(&h.code, &form_value)).collect();
        let before = if source.ends_with("\n\n") || source.is_empty() {
            ""
        } else if source.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };

        edits.push(Edit {
            range: source.len()..source.len(),
            text: format!("{before}{}\n", items.join("\n\n")),
        });
    }

    edits.push(body_edit);

    let mut paths: Vec<&str> = Vec::new();

    for path in recipe
        .uses
        .iter()
        .chain(added.iter().flat_map(|h| h.uses.iter()))
    {
        if !paths.contains(&path.as_str()) {
            paths.push(path.as_str());
        }
    }

    let written = imports::written_as(source, &paths);

    // The recipe's code names each type by its short name, so the file must not use that name
    // for something else, or import the type under another name.
    if let Some((path, _)) = paths
        .iter()
        .zip(&written)
        .find(|(path, w)| path.rsplit("::").next() != Some(w.text.as_str()))
    {
        return Err(RecipeError(format!(
            "{module}.rs already uses the name of {path} for something else"
        )));
    }

    let needed: Vec<&str> = paths
        .iter()
        .zip(&written)
        .filter(|(_, w)| w.needs_use)
        .map(|(path, _)| *path)
        .collect();
    let mut caret = body_caret_offset;

    if let Some((offset, text)) = imports::insertion(source, &needed) {
        if offset <= at {
            caret += text.len();
        }

        edits.push(Edit {
            range: offset..offset,
            text,
        });
    }

    // Last in the file first, so the ranges of the others still hold as each is made.
    edits.sort_by_key(|edit| std::cmp::Reverse(edit.range.start));

    Ok(Plan { edits, caret })
}

/// Makes a plan's edits to a handler file, as the Code tab does.
///
/// # Arguments
///
/// * `source` - The handler file the plan was made for.
/// * `plan` - The plan.
///
/// # Returns
///
/// The file with the recipe inserted.
///
/// ```
/// use chassis::code::recipes::{apply, library, plan};
///
/// let source = "pub fn on_quit_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {\n    \n}\n";
/// let library = library();
/// let recipe = library.recipes.iter().find(|r| r.id == "close_window").unwrap();
/// let plan = plan(source, 76, recipe, "Main", &[], &library.helpers).unwrap();
///
/// assert_eq!(
///     apply(source, &plan),
///     "pub fn on_quit_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {\n    ui.quit();\n}\n"
/// );
/// ```
pub fn apply(source: &str, plan: &Plan) -> String {
    let mut out = source.to_string();

    for edit in &plan.edits {
        out.replace_range(edit.range.clone(), &edit.text);
    }

    out
}
