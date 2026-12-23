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

//! # Property bindings, written as Rust
//!
//! "This label shows that slider's value" is chosen in the inspector, and lives in the form's
//! code, never in the form file ([decision 1]).  Each binding is one line of Rust in the form's
//! handler file, inside a function Chassis adds the first time, [`FUNCTION`]:
//!
//! ```text
//! /// The form's property bindings, one per line.  ...
//! pub fn bind_properties(
//!     engine: &mut pushrod::engine::Engine<crate::AppState>,
//!     form: &pushrod::form::FormHandle,
//! ) -> Option<()> {
//!     #[allow(unused_imports)]
//!     use crate::generated::{convert, ids::main_window::*};
//!
//!     engine.bind(form.widget(VOLUME_SLIDER)?, "value", form.widget(VOLUME_LABEL)?, "text").transform(convert::number_to_text).build();
//!
//!     Some(())
//! }
//! ```
//!
//! * **Pushrod's property bindings do the work** (`Engine::bind`); the generated wiring calls
//!   the function, and the generated `convert` module ([`convert_source`]) holds the
//!   [`Converter`]s.
//! * **Read back from the code** ([`read`]): the inspector marks each bound property with a link,
//!   also after the project is opened again.  A line is Chassis's while it reads as Chassis
//!   writes it, whatever its spacing; a line changed in any other way is **edited**: it is still
//!   marked, but Chassis never changes or removes it ([`set`], [`remove`]).
//! * **Renaming a widget renames its bindings** ([`rename`]), as it renames handlers.  An edited
//!   line keeps the old constant, which no longer exists, so the build stops instead of the
//!   binding quietly doing nothing.
//!
//! ```mermaid
//! flowchart LR
//!     button[Bind button] --> dialog[Source, property, converter]
//!     dialog --> set[set: one line of Rust]
//!     set --> code[The form's handler file]
//!     code --> read[read]
//!     read --> mark[Link marks in the inspector]
//!     rename[Widget renamed] --> renamed[rename: Chassis's lines follow]
//!     renamed --> code
//!     code --> wiring[Generated wiring calls bind_properties]
//! ```
//!
//! [decision 1]: https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/decisions/0001-the-form-describes-rust-decides.md

use std::ops::Range;
use std::path::PathBuf;

use pushrod::properties::PropertyKind;

use crate::project::handlers::scan_functions;
use crate::project::resources::ResourceError;

/// The function in a form's handler file that holds its bindings.
pub const FUNCTION: &str = "bind_properties";

/// The generated module of converters, relative to the project.
pub const CONVERT_FILE: &str = "src/generated/convert.rs";

/// The generated module's name, as `src/generated/mod.rs` lists it.
pub const CONVERT_MODULE: &str = "convert";

/// How a value is converted on its way from the source to the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Converter {
    /// The value is copied as it is.
    AsIs,
    /// True becomes false and false becomes true.
    Not,
    /// A number becomes text, such as `4` or `2.5`.
    NumberToText,
}

impl Converter {
    /// Every converter, in the order the bind dialog lists them.
    pub const ALL: [Converter; 3] = [Converter::AsIs, Converter::Not, Converter::NumberToText];

    /// Returns the converter's name, as the bind dialog shows it.
    ///
    /// # Returns
    ///
    /// `as is`, `not`, or `number to text`.
    pub fn label(self) -> &'static str {
        match self {
            Converter::AsIs => "as is",
            Converter::Not => "not",
            Converter::NumberToText => "number to text",
        }
    }

    /// Returns the function of the generated `convert` module that does the conversion.
    ///
    /// # Returns
    ///
    /// `None` for [`Converter::AsIs`], which needs none; otherwise `not` or `number_to_text`.
    pub fn function(self) -> Option<&'static str> {
        match self {
            Converter::AsIs => None,
            Converter::Not => Some("not"),
            Converter::NumberToText => Some("number_to_text"),
        }
    }

    /// Finds the converter a function of the generated `convert` module stands for.
    ///
    /// # Arguments
    ///
    /// * `name` - The function's name, such as `not`.
    ///
    /// # Returns
    ///
    /// The converter; `None` for a name that is none of them.
    fn from_function(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.function() == Some(name))
    }

    /// Says whether the converter can carry a value from one kind of property to another.
    ///
    /// # Arguments
    ///
    /// * `source` - The kind of the property that is followed.
    /// * `target` - The kind of the property that follows.
    ///
    /// # Returns
    ///
    /// `true` when it fits: the same kind as is (a whole number also fits a fractional one), true
    /// or false to true or false with not, and a number to text.
    pub fn fits(self, source: PropertyKind, target: PropertyKind) -> bool {
        use PropertyKind::{Bool, Float, Int, Text};

        match self {
            Converter::AsIs => source == target || (source == Int && target == Float),
            Converter::Not => source == Bool && target == Bool,
            Converter::NumberToText => matches!(source, Int | Float) && target == Text,
        }
    }
}

/// One property binding: the target property follows the source property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// The source widget's constant, such as `VOLUME_SLIDER`.
    pub source: String,
    /// The source's property, such as `value`.
    pub source_property: String,
    /// The target widget's constant, such as `VOLUME_LABEL`.
    pub target: String,
    /// The target's property, such as `text`.
    pub target_property: String,
    /// How the value is converted.
    pub converter: Converter,
}

impl Binding {
    /// Returns the line of Rust Chassis writes for the binding, without its indentation.
    ///
    /// # Returns
    ///
    /// The statement, such as
    /// `engine.bind(form.widget(A)?, "value", form.widget(B)?, "text").build();`.
    pub fn line(&self) -> String {
        let transform = self
            .converter
            .function()
            .map(|f| format!(".transform({CONVERT_MODULE}::{f})"))
            .unwrap_or_default();

        format!(
            "engine.bind(form.widget({})?, {:?}, form.widget({})?, {:?}){transform}.build();",
            self.source, self.source_property, self.target, self.target_property
        )
    }

    /// Returns whether the binding sets a property.
    ///
    /// # Arguments
    ///
    /// * `target` - The widget's constant.
    /// * `property` - The property's name.
    ///
    /// # Returns
    ///
    /// `true` if it is the binding's target.
    pub fn targets(&self, target: &str, property: &str) -> bool {
        self.target == target && self.target_property == property
    }
}

/// A binding found in a form's code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundBinding {
    /// The binding.  For an edited line, the converter is read where it can be, and is
    /// [`Converter::AsIs`] otherwise.
    pub binding: Binding,
    /// The line was changed from what Chassis writes, so Chassis leaves it alone.
    pub edited: bool,
    /// The bytes of the statement in the file, from its first character to its `;`.
    pub range: Range<usize>,
    /// The line it starts on, counting from 1.
    pub line: usize,
}

/// Splits a function body into its statements.
///
/// # Arguments
///
/// * `source` - The file's text.
/// * `body` - The bytes of the body, braces included.
///
/// # Returns
///
/// The bytes of each statement that ends in `;` at the body's own level, from its first
/// character that is not space or a comment to the `;`.
fn statements(source: &str, body: Range<usize>) -> Vec<Range<usize>> {
    let bytes = source.as_bytes();
    let (start, end) = (body.start + 1, body.end.saturating_sub(1));
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut first: Option<usize> = None;
    let mut i = start;

    while i < end {
        let c = bytes[i];

        match c {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < end && bytes[i] != b'\n' {
                    i += 1;
                }

                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;

                while i + 1 < end && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }

                i += 2;
                continue;
            }
            b'"' => {
                first.get_or_insert(i);
                i += 1;

                while i < end && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'(' | b'[' | b'{' => {
                first.get_or_insert(i);
                depth += 1;
            }
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b';' if depth == 0 => {
                if let Some(from) = first.take() {
                    out.push(from..i + 1);
                }
            }
            c if c.is_ascii_whitespace() => {}
            _ => {
                first.get_or_insert(i);
            }
        }

        i += 1;
    }

    out
}

/// Writes a statement without its spaces and line breaks, outside string literals, so two ways
/// to lay out the same statement compare equal.
///
/// # Arguments
///
/// * `text` - The statement.
///
/// # Returns
///
/// The statement, compacted.
fn compact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut quoted = false;
    let mut escaped = false;

    for c in text.chars() {
        if quoted {
            out.push(c);

            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => quoted = false,
                _ => {}
            }
        } else if c == '"' {
            quoted = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }

    out
}

/// Reads an identifier from the start of a text.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The identifier and the rest; `None` if the text does not start with one.
fn identifier(text: &str) -> Option<(&str, &str)> {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(text.len());

    (end > 0).then(|| text.split_at(end))
}

/// Reads a string literal of a property name from the start of a text.
///
/// # Arguments
///
/// * `text` - The text, starting with `"`.
///
/// # Returns
///
/// The name and the rest; `None` if the text does not start with a plain string literal.
fn property_name(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('"')?;
    let end = rest.find('"')?;
    let name = &rest[..end];

    (!name.contains('\\')).then(|| (name, &rest[end + 1..]))
}

/// Reads `form.widget(NAME)?` from the start of a text.
///
/// # Arguments
///
/// * `text` - The compacted text.
///
/// # Returns
///
/// The widget's constant and the rest.
fn widget(text: &str) -> Option<(&str, &str)> {
    let (name, rest) = identifier(text.strip_prefix("form.widget(")?)?;

    Some((name, rest.strip_prefix(")?")?))
}

/// Reads the end of an argument list, with or without a trailing comma.
///
/// # Arguments
///
/// * `text` - The compacted text, at the end of the last argument.
///
/// # Returns
///
/// The rest after `)`; `None` if the list does not end there.
fn close(text: &str) -> Option<&str> {
    text.strip_prefix(',').unwrap_or(text).strip_prefix(')')
}

/// Reads a compacted statement as a binding.
///
/// # Arguments
///
/// * `text` - The statement, compacted.
///
/// # Returns
///
/// The binding and whether the statement is edited (its ends read as a binding, but the rest is
/// not what Chassis writes); `None` when the statement is no binding Chassis can read.
fn parse(text: &str) -> Option<(Binding, bool)> {
    let rest = text.strip_prefix("engine.bind(")?;
    let (source, rest) = widget(rest)?;
    let (source_property, rest) = property_name(rest.strip_prefix(',')?)?;
    let (target, rest) = widget(rest.strip_prefix(',')?)?;
    let (target_property, rest) = property_name(rest.strip_prefix(',')?)?;
    // `cargo fmt` ends an argument list spread over lines with a comma.
    let rest = close(rest)?;
    let mut binding = Binding {
        source: source.to_string(),
        source_property: source_property.to_string(),
        target: target.to_string(),
        target_property: target_property.to_string(),
        converter: Converter::AsIs,
    };
    let converter = match rest.strip_prefix(".transform(") {
        Some(transform) => transform
            .strip_prefix(&format!("{CONVERT_MODULE}::"))
            .and_then(identifier)
            .and_then(|(name, tail)| Some((Converter::from_function(name)?, tail)))
            .and_then(|(converter, tail)| Some((converter, close(tail)?))),
        None => Some((Converter::AsIs, rest)),
    };

    if let Some((converter, _)) = converter {
        binding.converter = converter;
    }

    let edited = converter.is_none_or(|(_, tail)| tail != ".build();");

    Some((binding, edited))
}

/// Returns the line a byte offset is on.
///
/// # Arguments
///
/// * `source` - The text.
/// * `offset` - The byte offset.
///
/// # Returns
///
/// The line, counting from 1.
fn line_of(source: &str, offset: usize) -> usize {
    source[..offset.min(source.len())].matches('\n').count() + 1
}

/// Returns the body of the bindings function.
///
/// # Arguments
///
/// * `source` - A form's code.
///
/// # Returns
///
/// The bytes of [`FUNCTION`]'s body, braces included; `None` when the code has no such function.
fn body_of(source: &str) -> Option<Range<usize>> {
    scan_functions(source)?
        .0
        .into_iter()
        .find(|f| f.name == FUNCTION)?
        .body
}

/// Reads the bindings in a form's code.
///
/// # Arguments
///
/// * `source` - The form's code.
///
/// # Returns
///
/// Each binding in [`FUNCTION`], in the order written; empty when there is no such function.
pub fn read(source: &str) -> Vec<FoundBinding> {
    let Some(body) = body_of(source) else {
        return Vec::new();
    };

    statements(source, body)
        .into_iter()
        .filter_map(|range| {
            let (binding, edited) = parse(&compact(&source[range.clone()]))?;

            Some(FoundBinding {
                binding,
                edited,
                line: line_of(source, range.start),
                range,
            })
        })
        .collect()
}

/// Returns the properties of a widget that follow another, as the code says.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `widget` - The widget's constant, such as `VOLUME_LABEL`.
///
/// # Returns
///
/// Each bound property's name, with whether its line is edited.
pub fn bound_properties(source: &str, widget: &str) -> Vec<(String, bool)> {
    read(source)
        .into_iter()
        .filter(|found| found.binding.target == widget)
        .map(|found| (found.binding.target_property, found.edited))
        .collect()
}

/// Returns the binding that sets a property.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `target` - The widget's constant.
/// * `property` - The property's name.
///
/// # Returns
///
/// The binding, if the code has one; the last when it has several.
pub fn binding_of(source: &str, target: &str, property: &str) -> Option<FoundBinding> {
    read(source)
        .into_iter()
        .rfind(|found| found.binding.targets(target, property))
}

/// Returns the bindings function, as Chassis adds it to a form's code.
///
/// # Arguments
///
/// * `module` - The form's module, such as `main_window`.
/// * `line` - Its first binding's line.
///
/// # Returns
///
/// The function's source, with its doc comment.
pub fn function_text(module: &str, line: &str) -> String {
    format!(
        "/// The form's property bindings, one per line.  Chassis writes them from the inspector's\n\
         /// bind buttons, and never changes a line you have changed.\n\
         pub fn {FUNCTION}(\n    \
             engine: &mut pushrod::engine::Engine<crate::AppState>,\n    \
             form: &pushrod::form::FormHandle,\n\
         ) -> Option<()> {{\n    \
             #[allow(unused_imports)]\n    \
             use crate::generated::{{{CONVERT_MODULE}, ids::{module}::*}};\n\n    \
             {line}\n\n    \
             Some(())\n\
         }}\n"
    )
}

/// Refuses to change a form's code whose bindings cannot be read reliably.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `module` - The form's module, for the message.
///
/// # Returns
///
/// `Ok(())` when the code parses.
///
/// # Errors
///
/// A [`ResourceError`] asking to fix the syntax errors first.
fn require_clean(source: &str, module: &str) -> Result<(), ResourceError> {
    match scan_functions(source) {
        Some((_, true)) => Ok(()),
        _ => Err(ResourceError(format!(
            "Fix the syntax errors in {module}.rs, then bind the property"
        ))),
    }
}

/// Refuses to change a binding whose line was changed by hand.
///
/// # Arguments
///
/// * `found` - The binding.
/// * `module` - The form's module, for the message.
///
/// # Returns
///
/// `Ok(())` when the line is as Chassis writes it.
///
/// # Errors
///
/// A [`ResourceError`] saying where the edited line is.
fn require_unedited(found: &FoundBinding, module: &str) -> Result<(), ResourceError> {
    if found.edited {
        return Err(ResourceError(format!(
            "Line {} of {module}.rs was changed in code: change the binding there",
            found.line
        )));
    }

    Ok(())
}

/// Binds a property in a form's code: replaces the line that sets it, or adds one, and adds the
/// bindings function the first time.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `module` - The form's module, such as `main_window`.
/// * `binding` - The binding.
///
/// # Returns
///
/// The new code.
///
/// # Errors
///
/// A [`ResourceError`] when the code has syntax errors, or the property's line was changed by
/// hand.
pub fn set(source: &str, module: &str, binding: &Binding) -> Result<String, ResourceError> {
    require_clean(source, module)?;

    let line = binding.line();
    let Some(body) = body_of(source) else {
        let mut text = source.to_string();

        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }

        if !text.is_empty() {
            text.push('\n');
        }

        text.push_str(&function_text(module, &line));
        return Ok(text);
    };

    if let Some(found) = binding_of(source, &binding.target, &binding.target_property) {
        require_unedited(&found, module)?;

        let mut text = source.to_string();

        text.replace_range(found.range, &line);
        return Ok(text);
    }

    // After the last statement (the `use` line at least), or after the opening brace.
    let at = statements(source, body.clone())
        .last()
        .map_or(body.start + 1, |last| last.end);
    let mut text = source.to_string();

    text.insert_str(at, &format!("\n    {line}"));
    Ok(text)
}

/// Takes a property's binding out of a form's code: the whole line goes.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `module` - The form's module, for messages.
/// * `target` - The widget's constant.
/// * `property` - The property's name.
///
/// # Returns
///
/// The new code; the same code when the property is not bound.
///
/// # Errors
///
/// A [`ResourceError`] when the property's line was changed by hand.
pub fn remove(
    source: &str,
    module: &str,
    target: &str,
    property: &str,
) -> Result<String, ResourceError> {
    let Some(found) = binding_of(source, target, property) else {
        return Ok(source.to_string());
    };

    require_unedited(&found, module)?;

    // The whole line, when nothing else shares it.
    let line_start = source[..found.range.start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = source[found.range.end..]
        .find('\n')
        .map_or(source.len(), |i| found.range.end + i + 1);
    let alone = source[line_start..found.range.start].trim().is_empty()
        && source[found.range.end..line_end].trim().is_empty();
    let range = if alone {
        line_start..line_end
    } else {
        found.range
    };
    let mut text = source.to_string();

    text.replace_range(range, "");
    Ok(text)
}

/// Renames a widget in its bindings: every line Chassis wrote that names its old constant names
/// the new one.  An edited line is left as it is, so the build stops on the old constant.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `old` - The widget's old constant, such as `OK_BUTTON`.
/// * `new` - Its new constant.
///
/// # Returns
///
/// The new code.
pub fn rename(source: &str, old: &str, new: &str) -> String {
    let mut text = source.to_string();

    for found in read(source).into_iter().rev() {
        let mut binding = found.binding;

        if found.edited || (binding.source != old && binding.target != old) {
            continue;
        }

        for constant in [&mut binding.source, &mut binding.target] {
            if constant == old {
                *constant = new.to_string();
            }
        }

        text.replace_range(found.range, &binding.line());
    }

    text
}

/// Points the bindings function at a renamed form's ID module: its `use` line names
/// `ids::<new>` instead of `ids::<old>`.  Nothing outside the function changes.
///
/// # Arguments
///
/// * `source` - The form's code.
/// * `old` - The form's old module, such as `main_window`.
/// * `new` - Its new module.
///
/// # Returns
///
/// The new code.
pub fn rename_module(source: &str, old: &str, new: &str) -> String {
    let Some(body) = body_of(source) else {
        return source.to_string();
    };
    let inside = &source[body.clone()];
    let changed = inside.replace(&format!("ids::{old}::"), &format!("ids::{new}::"));

    format!("{}{changed}{}", &source[..body.start], &source[body.end..])
}

/// Returns the generated module of converters, before formatting.
///
/// # Returns
///
/// The source of [`CONVERT_FILE`].
pub fn convert_source() -> String {
    "// Generated by Chassis.  Do not edit: this file is rewritten in full.\n\
     \n\
     //! The converters the forms' property bindings use, by name, such as\n\
     //! `.transform(convert::number_to_text)`.\n\
     \n\
     #![allow(dead_code)]\n\
     \n\
     use pushrod::registry::PropertyValue;\n\
     \n\
     /// Turns true into false and false into true.\n\
     ///\n\
     /// # Arguments\n\
     ///\n\
     /// * `value` - The source's value.\n\
     ///\n\
     /// # Returns\n\
     ///\n\
     /// The opposite; `None` for a value that is not true or false.\n\
     pub fn not(value: &PropertyValue) -> Option<PropertyValue> {\n\
         match value {\n\
             PropertyValue::Bool(on) => Some(PropertyValue::Bool(!on)),\n\
             _ => None,\n\
         }\n\
     }\n\
     \n\
     /// Writes a number as text, such as `4` or `2.5`.\n\
     ///\n\
     /// # Arguments\n\
     ///\n\
     /// * `value` - The source's value.\n\
     ///\n\
     /// # Returns\n\
     ///\n\
     /// The text; text is kept as it is, and `None` is returned for any other value.\n\
     pub fn number_to_text(value: &PropertyValue) -> Option<PropertyValue> {\n\
         match value {\n\
             PropertyValue::Int(n) => Some(PropertyValue::Text(n.to_string())),\n\
             PropertyValue::Float(n) => Some(PropertyValue::Text(n.to_string())),\n\
             PropertyValue::Text(text) => Some(PropertyValue::Text(text.clone())),\n\
             _ => None,\n\
         }\n\
     }\n"
    .to_string()
}

/// Returns the path of the generated converters.
///
/// # Returns
///
/// [`CONVERT_FILE`], as a path.
pub fn convert_path() -> PathBuf {
    PathBuf::from(CONVERT_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slider-to-label binding, writing the value as text.
    fn volume() -> Binding {
        Binding {
            source: "VOLUME_SLIDER".to_string(),
            source_property: "value".to_string(),
            target: "VOLUME_LABEL".to_string(),
            target_property: "text".to_string(),
            converter: Converter::NumberToText,
        }
    }

    #[test]
    fn a_line_reads_back_as_the_binding_it_was_written_from() {
        let code = set("", "main_window", &volume()).unwrap();
        let found = read(&code);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].binding, volume());
        assert!(!found[0].edited);
        assert!(code.contains(&volume().line()));
    }

    #[test]
    fn a_reformatted_line_is_still_chassis_s() {
        let code = set("", "main_window", &volume()).unwrap();
        let spread = code.replace(", form", ",\n        form");

        assert!(!read(&spread)[0].edited);
    }

    #[test]
    fn a_line_spread_over_lines_with_trailing_commas_is_still_chassis_s() {
        let code = set("", "main_window", &volume()).unwrap();
        let spread = code
            .replace("\"text\")", "\"text\",\n    )")
            .replace("number_to_text)", "number_to_text,)");
        let found = read(&spread);

        assert_eq!(found[0].binding, volume());
        assert!(!found[0].edited);
    }

    #[test]
    fn a_changed_line_is_edited_and_never_overwritten() {
        let code = set("", "main_window", &volume()).unwrap();
        let changed = code.replace(
            ".transform(convert::number_to_text)",
            ".transform(|v| v.clone())",
        );
        let found = read(&changed);

        assert!(found[0].edited);
        assert!(set(&changed, "main_window", &volume()).is_err());
        assert!(remove(&changed, "main_window", "VOLUME_LABEL", "text").is_err());
        assert_eq!(
            bound_properties(&changed, "VOLUME_LABEL"),
            [("text".to_string(), true)]
        );
    }

    #[test]
    fn binding_a_bound_property_replaces_its_line() {
        let code = set("", "main_window", &volume()).unwrap();
        let mut as_is = volume();

        as_is.converter = Converter::AsIs;

        let code = set(&code, "main_window", &as_is).unwrap();
        let found = read(&code);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].binding.converter, Converter::AsIs);
    }

    #[test]
    fn another_property_gets_its_own_line() {
        let code = set("", "main_window", &volume()).unwrap();
        let enabled = Binding {
            source: "AGREE_CHECK".to_string(),
            source_property: "checked".to_string(),
            target: "OK_BUTTON".to_string(),
            target_property: "enabled".to_string(),
            converter: Converter::AsIs,
        };
        let code = set(&code, "main_window", &enabled).unwrap();

        assert_eq!(read(&code).len(), 2);
        assert_eq!(read(&code)[1].binding, enabled);
        assert!(code.trim_end().ends_with("Some(())\n}"));
        assert!(scan_functions(&code).unwrap().1);
    }

    #[test]
    fn removing_a_binding_takes_its_whole_line() {
        let code = set("", "main_window", &volume()).unwrap();
        let removed = remove(&code, "main_window", "VOLUME_LABEL", "text").unwrap();

        assert!(read(&removed).is_empty());
        assert!(!removed.contains("engine.bind"));
        assert!(removed.contains("Some(())"));
        assert_eq!(
            remove(&removed, "main_window", "VOLUME_LABEL", "text").unwrap(),
            removed
        );
    }

    #[test]
    fn the_function_is_added_after_the_developer_s_code() {
        let code = "//! Handlers.\n\npub fn on_ok_button_clicked() {}\n";
        let bound = set(code, "main_window", &volume()).unwrap();

        assert!(bound.starts_with(code));
        assert!(bound.contains("use crate::generated::{convert, ids::main_window::*};"));
        assert!(bound.contains("pub fn bind_properties("));
    }

    #[test]
    fn code_with_syntax_errors_is_refused() {
        assert!(set("pub fn broken( {", "main_window", &volume()).is_err());
    }

    #[test]
    fn renaming_a_widget_renames_its_bindings_but_not_an_edited_line() {
        let code = set("", "main_window", &volume()).unwrap();
        let renamed = rename(&code, "VOLUME_SLIDER", "LEVEL_SLIDER");

        assert_eq!(read(&renamed)[0].binding.source, "LEVEL_SLIDER");
        assert!(!renamed.contains("VOLUME_SLIDER"));

        let edited = code.replace(".build();", ".two_way().build();");
        let kept = rename(&edited, "VOLUME_SLIDER", "LEVEL_SLIDER");

        assert_eq!(kept, edited);
    }

    #[test]
    fn a_renamed_form_s_bindings_name_its_new_ids() {
        let code = set(
            "pub fn helper() { ids::main_window::X; }\n",
            "main_window",
            &volume(),
        )
        .unwrap();
        let renamed = rename_module(&code, "main_window", "settings");

        assert!(renamed.contains("ids::settings::*"));
        assert!(renamed.starts_with("pub fn helper() { ids::main_window::X; }"));
    }

    #[test]
    fn statements_skip_comments_and_strings() {
        let code = "fn f() {\n    // a; b\n    let a = \"x;y\";\n    /* c; */ g(1);\n}\n";
        let body = scan_functions(code).unwrap().0[0].body.clone().unwrap();
        let found: Vec<&str> = statements(code, body)
            .into_iter()
            .map(|r| &code[r])
            .collect();

        assert_eq!(found, ["let a = \"x;y\";", "g(1);"]);
    }

    #[test]
    fn converters_fit_the_kinds_they_convert() {
        use PropertyKind::{Bool, Float, Int, Text};

        assert!(Converter::AsIs.fits(Text, Text));
        assert!(Converter::AsIs.fits(Int, Float));
        assert!(!Converter::AsIs.fits(Float, Text));
        assert!(Converter::Not.fits(Bool, Bool));
        assert!(!Converter::Not.fits(Int, Bool));
        assert!(Converter::NumberToText.fits(Float, Text));
        assert!(!Converter::NumberToText.fits(Text, Text));
    }

    #[test]
    fn the_converters_are_valid_rust() {
        let source = convert_source();

        assert!(source.contains("pub fn not("));
        assert!(source.contains("pub fn number_to_text("));
        assert!(scan_functions(&source).unwrap().1);
    }
}
