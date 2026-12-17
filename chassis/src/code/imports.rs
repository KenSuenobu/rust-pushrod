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

//! # Types in a handler file
//!
//! A handler's signature names types such as `AppState` and `Ui`.  The handler file is the
//! developer's, so it may import them already, under another name too, or use one of those names
//! for something else.  [`written_as`] reads the file's `use` lines and items and says how to
//! write a type so the signature compiles:
//!
//! | The handler file | The type is written |
//! |---|---|
//! | imports it | as imported, such as `State` for `use crate::AppState as State;` |
//! | does not use its name | `AppState`, with a new `use` line ([`insertion`]) |
//! | uses its name for something else | in full, `crate::AppState` |

use tree_sitter::{Node, Parser, Tree};

/// How a type is written in a handler file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The type as written, such as `AppState`.
    pub text: String,
    /// The file needs a `use` line for it.
    pub needs_use: bool,
}

/// Parses Rust source.
///
/// # Arguments
///
/// * `source` - The source text.
///
/// # Returns
///
/// The parse tree; `None` if the parser cannot be set up.
fn parse(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();

    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;
    parser.parse(source, None)
}

/// Returns the last name of a path.
///
/// # Arguments
///
/// * `path` - The path, such as `pushrod::engine::Ui`.
///
/// # Returns
///
/// The name, such as `Ui`.
fn last_name(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}

/// Lists the names one part of a `use` line imports.
///
/// # Arguments
///
/// * `node` - The part: a path, a list, or a renamed path.
/// * `prefix` - The path before it, empty or ending in `::`.
/// * `source` - The source text.
/// * `names` - Gets each `(name, full path)`.
fn collect(node: Node<'_>, prefix: &str, source: &str, names: &mut Vec<(String, String)>) {
    let path_of = |node: Node<'_>| {
        let text: String = source[node.byte_range()].split_whitespace().collect();

        // `use a::b::{self}` imports `b`.
        if text == "self" && !prefix.is_empty() {
            prefix.trim_end_matches("::").to_string()
        } else {
            format!("{prefix}{text}")
        }
    };

    match node.kind() {
        "use_list" => {
            let mut cursor = node.walk();

            for child in node.named_children(&mut cursor) {
                collect(child, prefix, source, names);
            }
        }
        "scoped_use_list" => {
            let path = node
                .child_by_field_name("path")
                .map_or(prefix.to_string(), |path| format!("{}::", path_of(path)));

            if let Some(list) = node.child_by_field_name("list") {
                collect(list, &path, source, names);
            }
        }
        "use_as_clause" => {
            if let (Some(path), Some(alias)) = (
                node.child_by_field_name("path"),
                node.child_by_field_name("alias"),
            ) {
                names.push((source[alias.byte_range()].to_string(), path_of(path)));
            }
        }
        "identifier" | "scoped_identifier" | "self" | "crate" | "super" => {
            let path = path_of(node);

            names.push((last_name(&path).to_string(), path));
        }
        _ => {}
    }
}

/// Lists the names a file's top level imports or defines.
///
/// # Arguments
///
/// * `source` - The source text.
///
/// # Returns
///
/// Each `(name, full path)`; a name the file defines has the path `self::<name>`.
fn names_in(source: &str) -> Vec<(String, String)> {
    let Some(tree) = parse(source) else {
        return Vec::new();
    };
    let root = tree.root_node();
    let mut cursor = root.walk();
    let mut names = Vec::new();

    for node in root.named_children(&mut cursor) {
        if node.kind() == "use_declaration" {
            if let Some(argument) = node.child_by_field_name("argument") {
                collect(argument, "", source, &mut names);
            }
        } else if node.kind() != "function_item"
            && let Some(name) = node.child_by_field_name("name")
        {
            let name = &source[name.byte_range()];

            names.push((name.to_string(), format!("self::{name}")));
        }
    }

    names
}

/// Works out how to write types in a handler file.
///
/// # Arguments
///
/// * `source` - The handler file.
/// * `paths` - The types' full paths, such as `crate::AppState`.
///
/// # Returns
///
/// How each is written, in the same order.
///
/// ```
/// use chassis::code::imports::written_as;
///
/// let ui = &written_as("use pushrod::engine::Ui;\n", &["pushrod::engine::Ui"])[0];
///
/// assert_eq!((ui.text.as_str(), ui.needs_use), ("Ui", false));
/// ```
pub fn written_as(source: &str, paths: &[&str]) -> Vec<Written> {
    let names = names_in(source);

    paths
        .iter()
        .map(|&path| {
            let short = last_name(path);
            let prelude = format!("pushrod::prelude::{short}");
            let imported = names.iter().find(|(name, full)| {
                name != "_" && (full == path || (path.starts_with("pushrod::") && *full == prelude))
            });
            let taken = names.iter().any(|(name, _)| name == short);

            Written {
                text: match imported {
                    Some((name, _)) => name.clone(),
                    None if taken => path.to_string(),
                    None => short.to_string(),
                },
                needs_use: imported.is_none() && !taken,
            }
        })
        .collect()
}

/// Works out where `use` lines go in a handler file, and what to insert there: after its last
/// `use` line or, when it has none, below the comment at its top, with a blank line around them.
///
/// # Arguments
///
/// * `source` - The handler file.
/// * `paths` - The full paths to import.
///
/// # Returns
///
/// The byte offset and the text to insert; `None` when there is nothing to import.
pub fn insertion(source: &str, paths: &[&str]) -> Option<(usize, String)> {
    if paths.is_empty() {
        return None;
    }

    let lines: Vec<String> = paths.iter().map(|path| format!("use {path};")).collect();
    let lines = lines.join("\n");
    let tree = parse(source)?;
    let root = tree.root_node();
    let mut cursor = root.walk();
    let nodes: Vec<Node<'_>> = root.named_children(&mut cursor).collect();

    if let Some(last) = nodes.iter().rfind(|n| n.kind() == "use_declaration") {
        return Some((last.end_byte(), format!("\n{lines}")));
    }

    // The comments and attributes of the file itself, which must stay first.
    let top = nodes
        .iter()
        .take_while(|node| {
            let text = &source[node.byte_range()];

            match node.kind() {
                "line_comment" => !text.starts_with("///"),
                "block_comment" => !text.starts_with("/**"),
                "inner_attribute_item" => true,
                _ => false,
            }
        })
        .last()
        .map_or(0, |node| source[..node.end_byte()].trim_end().len());
    let rest = &source[top..];
    // Below the comment's line, whose newline is guarded with it.
    let at = top + usize::from(top > 0 && rest.starts_with('\n'));
    let before = match at - top {
        _ if top == 0 => "",
        0 => "\n\n",
        _ => "\n",
    };
    let after = if source[at..].is_empty() || source[at..].starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };

    Some((at, format!("{before}{lines}{after}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How `AppState` and `Ui` are written in a file.
    fn types(source: &str) -> Vec<(String, bool)> {
        written_as(source, &["crate::AppState", "pushrod::engine::Ui"])
            .into_iter()
            .map(|w| (w.text, w.needs_use))
            .collect()
    }

    /// Adds two `use` lines to a file.
    fn with_uses(source: &str) -> String {
        let (at, text) = insertion(source, &["a::B", "c::D"]).unwrap();

        format!("{}{text}{}", &source[..at], &source[at..])
    }

    #[test]
    fn types_are_written_as_the_file_imports_them() {
        let short = |a: bool, b: bool| vec![("AppState".to_string(), a), ("Ui".to_string(), b)];

        assert_eq!(types(""), short(true, true));
        assert_eq!(types("use crate::AppState;\n"), short(false, true));
        assert_eq!(
            types("use crate::{self, AppState};\nuse pushrod::{engine::{self, Ui}, geometry};\n"),
            short(false, false)
        );
        assert_eq!(types("use pushrod::prelude::Ui;\n"), short(true, false));
        assert_eq!(types("use pushrod::prelude::*;\n"), short(true, true));
        // A name in a comment or inside a function does not count.
        assert_eq!(
            types("// use crate::AppState;\nfn f() { use crate::AppState; }\n"),
            short(true, true)
        );
    }

    #[test]
    fn renamed_and_taken_names_are_respected() {
        let written = types("use crate::AppState as State;\nstruct Ui;\n");

        assert_eq!(
            written,
            [
                ("State".to_string(), false),
                ("pushrod::engine::Ui".to_string(), false)
            ]
        );
        assert_eq!(
            types("use other::AppState;\n")[0],
            ("crate::AppState".to_string(), false)
        );
    }

    #[test]
    fn use_lines_go_after_the_others_or_below_the_header() {
        assert_eq!(
            with_uses("use x::Y;\n\nfn f() {}\n"),
            "use x::Y;\nuse a::B;\nuse c::D;\n\nfn f() {}\n"
        );
        assert_eq!(
            with_uses("//! Top.\n\nfn f() {}\n"),
            "//! Top.\n\nuse a::B;\nuse c::D;\n\nfn f() {}\n"
        );
        assert_eq!(
            with_uses("//! Top.\n#![allow(dead_code)]\nfn f() {}\n"),
            "//! Top.\n#![allow(dead_code)]\n\nuse a::B;\nuse c::D;\n\nfn f() {}\n"
        );
        assert_eq!(
            with_uses("/// Doc.\nfn f() {}\n"),
            "use a::B;\nuse c::D;\n\n/// Doc.\nfn f() {}\n"
        );
        assert_eq!(with_uses("//! Top."), "//! Top.\n\nuse a::B;\nuse c::D;\n");
        assert_eq!(with_uses(""), "use a::B;\nuse c::D;\n");
        assert!(insertion("", &[]).is_none());
    }
}
