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

//! # Finding handlers in the code on disk
//!
//! Handler files are the developer's.  Chassis reads them with tree-sitter and reports the
//! functions it finds, so the model always reflects the code as it is, never a cached copy.

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use tree_sitter::{Node, Parser};

use super::error::ProjectError;

/// One function found at the top level of a handler file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handler {
    /// The form whose handler file holds the function, or `None` if no form has that file.
    pub form: Option<String>,
    /// The function's name.
    pub name: String,
    /// The signature as written, from `pub` or `fn` to just before the body.
    pub signature: String,
    /// The handler file, relative to the project.
    pub file: PathBuf,
    /// The line the function starts on, counting from 1.
    pub line: usize,
}

/// One top-level function of Rust source, with where its parts are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSource {
    /// The function's name.
    pub name: String,
    /// The bytes of its name, so a rename can replace only those.
    pub name_range: Range<usize>,
    /// The signature as written, from `pub` or `fn` to just before the body.
    pub signature: String,
    /// The line the function starts on, counting from 1.
    pub line: usize,
    /// The bytes of the whole function, from `pub` or `fn` to the closing brace.
    pub range: Range<usize>,
    /// The bytes of its body, braces included; `None` for a function without one.
    pub body: Option<Range<usize>>,
    /// Where the function starts with the doc comments, attributes, and comments right above it,
    /// which go with it when it is removed.
    pub item_start: usize,
}

/// Finds where a function starts with what belongs to it above: its doc comments and attributes,
/// and any comments with no blank line between.  The comment at the top of the file is not the
/// function's.
///
/// # Arguments
///
/// * `source` - The Rust source text.
/// * `function` - The function.
///
/// # Returns
///
/// The byte offset.
fn item_start(source: &str, function: Node<'_>) -> usize {
    let header: usize = source
        .split_inclusive('\n')
        .take_while(|line| line.starts_with("//"))
        .map(str::len)
        .sum();
    let mut start = function.start_byte();
    let mut next = start;
    let mut touching = true;
    let mut above = function.prev_sibling();

    while let Some(node) = above {
        let from = node.start_byte();
        let text = &source[node.byte_range()];
        let comment = matches!(node.kind(), "line_comment" | "block_comment");
        let attached = node.kind() == "attribute_item"
            || (text.starts_with("///") && !text.starts_with("////"))
            || (text.starts_with("/**") && !text.starts_with("/***") && text != "/**/");
        let line_start = source[..from].rfind('\n').map_or(0, |at| at + 1);
        // A comment after other code on its line belongs to that code.
        let alone = source[line_start..from].trim().is_empty();

        if !attached && (!comment || !alone || text.starts_with("//!") || text.starts_with("/*!")) {
            break;
        }

        let end = from + text.trim_end().len();

        touching = touching && source[end..next].matches('\n').count() <= 1;

        if attached || (touching && from >= header) {
            start = from;
        }

        next = from;
        above = node.prev_sibling();
    }

    start
}

/// Finds the top-level functions of Rust source, also in source that does not parse cleanly, as
/// while it is being typed.
///
/// # Arguments
///
/// * `source` - The Rust source text.
///
/// # Returns
///
/// The functions found, in source order, and whether the source parses cleanly; `None` if the
/// parser cannot be set up.
pub fn scan_functions(source: &str) -> Option<(Vec<FunctionSource>, bool)> {
    let mut parser = Parser::new();

    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;

    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let mut cursor = root.walk();
    let functions = root
        .children(&mut cursor)
        .filter(|node| node.kind() == "function_item")
        .filter_map(|node| {
            let name = node.child_by_field_name("name")?;
            let body = node.child_by_field_name("body").map(|b| b.byte_range());
            let end = body.as_ref().map_or(node.end_byte(), |b| b.start);

            Some(FunctionSource {
                name: source.get(name.byte_range())?.to_string(),
                name_range: name.byte_range(),
                signature: source.get(node.start_byte()..end)?.trim().to_string(),
                line: node.start_position().row + 1,
                range: node.byte_range(),
                body,
                item_start: item_start(source, node),
            })
        })
        .collect();

    Some((functions, !root.has_error()))
}

/// Finds the first use of any of some identifiers in Rust source.  Comments and strings do not
/// count.
///
/// # Arguments
///
/// * `source` - The Rust source text.
/// * `names` - The identifiers.
///
/// # Returns
///
/// The identifier found and its line, counting from 1; `None` if none is used.
pub fn first_use(source: &str, names: &[String]) -> Option<(String, usize)> {
    let mut parser = Parser::new();

    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;

    let tree = parser.parse(source, None)?;
    let mut stack = vec![tree.root_node()];

    while let Some(node) = stack.pop() {
        if node.kind() == "identifier"
            && let Some(text) = source.get(node.byte_range())
            && names.iter().any(|name| name == text)
        {
            return Some((text.to_string(), node.start_position().row + 1));
        }

        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();

        stack.extend(children.into_iter().rev());
    }

    None
}

/// Collects every name Rust source uses: variables, functions, methods, fields, and types.
/// Comments and strings do not count.
///
/// # Arguments
///
/// * `source` - The Rust source text.
///
/// # Returns
///
/// The names; empty if the parser cannot be set up.
pub(crate) fn names_used(source: &str) -> HashSet<String> {
    let mut parser = Parser::new();
    let mut names = HashSet::new();

    if parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .is_err()
    {
        return names;
    }

    let Some(tree) = parser.parse(source, None) else {
        return names;
    };
    let mut stack = vec![tree.root_node()];

    while let Some(node) = stack.pop() {
        if matches!(
            node.kind(),
            "identifier" | "field_identifier" | "type_identifier"
        ) && let Some(text) = source.get(node.byte_range())
        {
            names.insert(text.to_string());
        }

        let mut cursor = node.walk();

        stack.extend(node.children(&mut cursor));
    }

    names
}

/// Lists the top-level functions of Rust source.
///
/// # Arguments
///
/// * `source` - The Rust source text.
/// * `file` - The file it came from, relative to the project, for errors and results.
///
/// # Returns
///
/// `(name, signature, line)` for each top-level function, in source order.
///
/// # Errors
///
/// [`ProjectError::Handlers`] if the parser cannot be set up or the source does not parse
/// cleanly.
pub fn parse_functions(
    source: &str,
    file: &Path,
) -> Result<Vec<(String, String, usize)>, ProjectError> {
    let fail = |message: &str| ProjectError::Handlers {
        path: file.to_path_buf(),
        message: message.to_string(),
    };
    let (functions, clean) =
        scan_functions(source).ok_or_else(|| fail("the parser gave no result"))?;

    if !clean {
        return Err(fail("the file has syntax errors"));
    }

    Ok(functions
        .into_iter()
        .map(|f| (f.name, f.signature, f.line))
        .collect())
}

/// Finds the name of one top-level function, so a rename can replace only those bytes.
///
/// # Arguments
///
/// * `source` - The Rust source text.
/// * `file` - The file it came from, relative to the project, for errors.
/// * `name` - The function to find.
///
/// # Returns
///
/// The byte range of the function's name in `source`, or `None` if there is no top-level function
/// of that name.
///
/// # Errors
///
/// [`ProjectError::Handlers`] if the parser cannot be set up or the source does not parse
/// cleanly.
pub fn function_name_range(
    source: &str,
    file: &Path,
    name: &str,
) -> Result<Option<Range<usize>>, ProjectError> {
    let fail = |message: String| ProjectError::Handlers {
        path: file.to_path_buf(),
        message,
    };
    let mut parser = Parser::new();

    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .map_err(|e| fail(e.to_string()))?;

    let tree = parser
        .parse(source, None)
        .ok_or_else(|| fail("the parser gave no result".to_string()))?;
    let root = tree.root_node();

    if root.has_error() {
        return Err(fail("the file has syntax errors".to_string()));
    }

    let mut cursor = root.walk();

    for node in root.children(&mut cursor) {
        if node.kind() != "function_item" {
            continue;
        }

        if let Some(n) = node.child_by_field_name("name")
            && &source[n.byte_range()] == name
        {
            return Ok(Some(n.byte_range()));
        }
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::first_use;

    #[test]
    fn uses_in_comments_and_strings_do_not_count() {
        let names = ["old".to_string()];

        assert_eq!(first_use("// old\nfn f() { \"old\"; }", &names), None);
        assert_eq!(
            first_use("fn f() {\n    old();\n}", &names),
            Some(("old".to_string(), 2))
        );
        assert_eq!(
            first_use("fn f() {\n    log!(old);\n}", &names),
            Some(("old".to_string(), 2))
        );
    }
}
