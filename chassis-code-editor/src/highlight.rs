//! Syntax highlighting with tree-sitter: incremental parsing, a small set of highlight kinds, and
//! a flat color scheme.
//!
//! * **Languages** are registered by name with [`register_language`]: a tree-sitter grammar and
//!   a highlights query whose captures name the [`HighlightKind`]s (`@keyword`, `@string`,
//!   `@number`, `@comment`, `@function`, `@type`). Rust, the language Chassis generates, is
//!   built in as [`RUST`]. Text with no language set is plain.
//! * **Parsing is incremental.** A [`Highlighter`] keeps the parse tree of its own copy of the
//!   text. Each [`Transaction`] is applied to that copy and to the tree with
//!   [`Highlighter::edit`], and the next request re-parses only what the edit touched,
//!   reusing the rest of the old tree. Nothing is parsed until highlights are asked for, so a
//!   run of edits costs one parse.
//! * **Only visible lines are styled.** [`Highlighter::highlight_lines`] runs the query over the
//!   byte range of the lines asked for, not the whole file.
//! * **Colors** come from a [`HighlightTheme`] (with the `view` feature): one flat text color per
//!   kind, following the mockup (`docs/mockups/11.5-1.png`).
//!
//! ```mermaid
//! flowchart LR
//!   T[Transaction] -- edit --> H[Highlighter: text copy + tree edit]
//!   H -- visible lines --> P[incremental parse]
//!   P -- query captures --> S[HighlightSpans per line]
//!   S -- HighlightTheme --> C[colored line textures]
//! ```
//!
//! ```
//! use chassis_code_editor::{Document, HighlightKind, Highlighter, RUST, Transaction};
//!
//! let mut highlighter = Highlighter::new(&Document::from_text("let x = 1;"));
//! highlighter.set_language(Some(RUST)).unwrap();
//!
//! let lines = highlighter.highlight_lines(0..1);
//! assert_eq!(lines[0][0].range, 0..3);
//! assert_eq!(lines[0][0].kind, HighlightKind::Keyword);
//!
//! // Typing a comment re-parses only around the edit.
//! highlighter.edit(&Transaction::new().insert(10, " // one")).unwrap();
//! let lines = highlighter.highlight_lines(0..1);
//! assert_eq!(lines[0].last().unwrap().kind, HighlightKind::Comment);
//! assert_eq!(highlighter.stats().incremental, 1);
//! ```

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
#[cfg(not(target_family = "wasm"))]
use std::sync::OnceLock;
use std::sync::{Arc, PoisonError, RwLock};

pub use tree_sitter::Language;
use tree_sitter::{InputEdit, Node, Parser, Point, Query, QueryCursor, StreamingIterator, Tree};

use crate::buffer::{Document, EditError, Position};
use crate::transaction::Transaction;

#[cfg(feature = "view")]
use pushrod::color::Color;

/// The name the built-in Rust language is registered under.
pub const RUST: &str = "rust";

/// The highlights query of the built-in Rust language: keywords, strings and characters,
/// numbers, comments, the names of functions where they are defined, and types.
///
/// Method calls, variables, and punctuation are left plain, as in the mockup.
pub const RUST_HIGHLIGHTS: &str = include_str!("../queries/rust/highlights.scm");

/// What a piece of highlighted text is; each kind has one color in a [`HighlightTheme`].
///
/// A highlights query names a kind by its capture: `@keyword`, `@string`, `@number`,
/// `@comment`, `@function`, or `@type`. A dotted capture counts as its first part
/// (`@function.method` is a function); any other capture is ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HighlightKind {
    /// A keyword: `fn`, `let`, `if`, `mut`, `return`, `true`.
    Keyword,
    /// A string or character literal, quotes included.
    String,
    /// A number literal.
    Number,
    /// A comment.
    Comment,
    /// The name of a function where it is defined.
    Function,
    /// The name of a type.
    Type,
}

impl HighlightKind {
    /// Every kind, in the order the capture names are documented.
    pub const ALL: [Self; 6] = [
        Self::Keyword,
        Self::String,
        Self::Number,
        Self::Comment,
        Self::Function,
        Self::Type,
    ];

    /// Returns the capture name of the kind, as written in a highlights query without the `@`.
    ///
    /// # Returns
    ///
    /// `"keyword"`, `"string"`, `"number"`, `"comment"`, `"function"`, or `"type"`.
    pub const fn capture_name(self) -> &'static str {
        match self {
            Self::Keyword => "keyword",
            Self::String => "string",
            Self::Number => "number",
            Self::Comment => "comment",
            Self::Function => "function",
            Self::Type => "type",
        }
    }

    /// Returns the kind a query capture names.
    ///
    /// # Arguments
    ///
    /// * `name` - The capture's name, without the `@`; only its part before the first `.`
    ///   counts.
    ///
    /// # Returns
    ///
    /// The kind, or `None` when the capture names none of them.
    ///
    /// ```
    /// use chassis_code_editor::HighlightKind;
    ///
    /// assert_eq!(HighlightKind::from_capture("function.method"), Some(HighlightKind::Function));
    /// assert_eq!(HighlightKind::from_capture("punctuation"), None);
    /// ```
    pub fn from_capture(name: &str) -> Option<Self> {
        let head = name.split('.').next().unwrap_or(name);

        Self::ALL
            .into_iter()
            .find(|kind| kind.capture_name() == head)
    }
}

/// The kinds of syntax node [`Highlighter::find_function`] counts as a function: Rust's
/// `function_item`, and the names C, Python, JavaScript, and Go grammars use.
pub const FUNCTION_KINDS: &[&str] = &[
    "function_item",
    "function_definition",
    "function_declaration",
    "method_definition",
    "method_declaration",
];

/// A run of highlighted text on one line.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HighlightSpan {
    /// The byte columns of the run in its line (without the line ending).
    pub range: Range<usize>,
    /// What the text is.
    pub kind: HighlightKind,
}

/// Why a language could not be registered or used.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HighlightError {
    /// The grammar was built for a version of tree-sitter this crate cannot load.
    Grammar(String),
    /// The highlights query does not compile against the grammar.
    Query(String),
    /// No language is registered under the name.
    UnknownLanguage(String),
}

impl fmt::Display for HighlightError {
    /// Describes the error in one sentence.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter to write to.
    ///
    /// # Returns
    ///
    /// The result of writing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Grammar(reason) => write!(f, "the grammar cannot be loaded: {reason}"),
            Self::Query(reason) => write!(f, "the highlights query is not valid: {reason}"),
            Self::UnknownLanguage(name) => write!(f, "no language is registered as \"{name}\""),
        }
    }
}

impl std::error::Error for HighlightError {}

/// A registered language: its grammar, its compiled query, and the kind of each capture.
#[derive(Debug)]
struct LanguageConfig {
    /// The tree-sitter grammar.
    grammar: Language,
    /// The highlights query, compiled against `grammar`.
    query: Query,
    /// The kind each of the query's captures names, by capture index.
    kinds: Vec<Option<HighlightKind>>,
}

impl LanguageConfig {
    /// Checks a grammar and compiles its highlights query.
    ///
    /// # Arguments
    ///
    /// * `grammar` - The tree-sitter grammar.
    /// * `highlights_query` - The query's source.
    ///
    /// # Returns
    ///
    /// The configuration, or why the grammar or the query cannot be used.
    fn new(grammar: Language, highlights_query: &str) -> Result<Self, HighlightError> {
        Parser::new()
            .set_language(&grammar)
            .map_err(|error| HighlightError::Grammar(error.to_string()))?;

        let query = Query::new(&grammar, highlights_query)
            .map_err(|error| HighlightError::Query(error.to_string()))?;
        let kinds = query
            .capture_names()
            .iter()
            .map(|name| HighlightKind::from_capture(name))
            .collect();

        Ok(Self {
            grammar,
            query,
            kinds,
        })
    }
}

/// The languages registered so far, by name; Rust is put in when it is first used.
type Registry = RwLock<HashMap<String, Arc<LanguageConfig>>>;

/// Returns the registry of languages, creating it with the built-in Rust language.
///
/// # Returns
///
/// The registry.
#[cfg(not(target_family = "wasm"))]
fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();

    REGISTRY.get_or_init(built_in)
}

/// Returns the registry of languages, creating it with the built-in Rust language.  In a browser
/// a tree-sitter grammar can't be shared between threads, so the registry belongs to the thread,
/// which is the page's only one.
///
/// # Returns
///
/// The registry.
#[cfg(target_family = "wasm")]
fn registry() -> &'static Registry {
    thread_local! {
        static REGISTRY: &'static Registry = Box::leak(Box::new(built_in()));
    }

    REGISTRY.with(|registry| *registry)
}

/// Makes a registry that holds the built-in Rust language.
///
/// # Returns
///
/// The registry.
// A grammar isn't `Send` on WebAssembly, where the registry belongs to one thread.
#[cfg_attr(target_family = "wasm", allow(clippy::arc_with_non_send_sync))]
fn built_in() -> Registry {
    let mut languages = HashMap::new();

    match LanguageConfig::new(tree_sitter_rust::LANGUAGE.into(), RUST_HIGHLIGHTS) {
        Ok(rust) => {
            languages.insert(RUST.to_string(), Arc::new(rust));
        }
        // The query ships with the crate and is tested; this guards against a grammar
        // update that renames a node, leaving Rust as plain text.
        Err(error) => log_warning(&format!("The built-in Rust language failed: {error}")),
    }

    RwLock::new(languages)
}

/// Logs a warning when the view (and so the `log` crate) is built in.
///
/// # Arguments
///
/// * `message` - The warning.
#[cfg_attr(not(feature = "view"), allow(unused_variables))]
fn log_warning(message: &str) {
    #[cfg(feature = "view")]
    log::warn!("[highlight] {message}");
}

/// Registers a language for highlighting under `name`, replacing any registered before under
/// the same name.
///
/// Editors that already use a language keep the version they started with until their language
/// is set again. Rust is built in as [`RUST`].
///
/// # Arguments
///
/// * `name` - The name editors select it by, such as `"toml"`.
/// * `grammar` - The tree-sitter grammar, such as `tree_sitter_toml_ng::LANGUAGE.into()`.
/// * `highlights_query` - A tree-sitter query whose captures name the [`HighlightKind`]s:
///   `@keyword`, `@string`, `@number`, `@comment`, `@function`, and `@type`. Other captures
///   are ignored. Where captures overlap, the innermost node wins, and for the same node the
///   pattern written first.
///
/// # Returns
///
/// Nothing, or why the language cannot be used.
///
/// # Errors
///
/// [`HighlightError::Grammar`] when the grammar was built for an incompatible tree-sitter, and
/// [`HighlightError::Query`] when the query does not compile against it.
///
/// ```
/// use chassis_code_editor::{HighlightKind, Highlighter, Document, register_language};
///
/// // Any tree-sitter grammar works; here, Rust again under a second name, with only comments.
/// register_language("rust-comments", tree_sitter_rust::LANGUAGE.into(), "(line_comment) @comment")
///     .unwrap();
///
/// let mut highlighter = Highlighter::new(&Document::from_text("let x = 1; // one"));
/// highlighter.set_language(Some("rust-comments")).unwrap();
/// let spans = &highlighter.highlight_lines(0..1)[0];
/// assert_eq!(spans.len(), 1);
/// assert_eq!(spans[0].kind, HighlightKind::Comment);
/// ```
#[cfg_attr(target_family = "wasm", allow(clippy::arc_with_non_send_sync))]
pub fn register_language(
    name: &str,
    grammar: Language,
    highlights_query: &str,
) -> Result<(), HighlightError> {
    let config = LanguageConfig::new(grammar, highlights_query)?;

    registry()
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name.to_string(), Arc::new(config));
    Ok(())
}

/// Returns the names of the registered languages, [`RUST`] among them.
///
/// # Returns
///
/// The names, sorted.
pub fn registered_languages() -> Vec<String> {
    let mut names: Vec<String> = registry()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .keys()
        .cloned()
        .collect();

    names.sort();
    names
}

/// Returns a registered language.
///
/// # Arguments
///
/// * `name` - Its name.
///
/// # Returns
///
/// The language, or `None` when nothing is registered under `name`.
fn find_language(name: &str) -> Option<Arc<LanguageConfig>> {
    registry()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(name)
        .cloned()
}

/// How many times a [`Highlighter`] has parsed its text, from scratch and incrementally.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParseStats {
    /// Parses with no earlier tree: when the language or the whole text is set.
    pub full: usize,
    /// Parses that reused the tree of the previous parse, edited to follow the text.
    pub incremental: usize,
}

/// Highlights one document: its own copy of the text, the language, and the parse tree, kept
/// up to date edit by edit.
///
/// The [`CodeEditor`](crate::CodeEditor) keeps one and feeds it every edit; it can also be used
/// on its own, with a [`Document`] and [`Transaction`]s. See the [module documentation](self).
pub struct Highlighter {
    /// The text, as of the last edit. A rope clone shares its storage with the editor's.
    document: Document,
    /// The language's name and configuration, or `None` for plain text.
    language: Option<(String, Arc<LanguageConfig>)>,
    parser: Parser,
    /// The tree of the last parse, edited since then to follow the text.
    tree: Option<Tree>,
    /// Whether the text changed since the last parse.
    stale: bool,
    stats: ParseStats,
}

impl fmt::Debug for Highlighter {
    /// Writes the language, the parse counts, and whether a parse is due.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter to write to.
    ///
    /// # Returns
    ///
    /// The result of writing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Highlighter")
            .field("language", &self.language())
            .field("stale", &self.stale)
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl Highlighter {
    /// Creates a highlighter for a document, with no language: its text is plain until
    /// [`Highlighter::set_language`] is called.
    ///
    /// # Arguments
    ///
    /// * `document` - The text; it is copied (cheaply: the rope shares its storage).
    ///
    /// # Returns
    ///
    /// The highlighter.
    pub fn new(document: &Document) -> Self {
        Self {
            document: document.clone(),
            language: None,
            parser: Parser::new(),
            tree: None,
            stale: true,
            stats: ParseStats::default(),
        }
    }

    /// Sets the language, or plain text, and parses from scratch at the next request.
    ///
    /// # Arguments
    ///
    /// * `name` - A registered language's name, or `None` for plain text.
    ///
    /// # Returns
    ///
    /// Nothing, or why the language cannot be used; the language is then unchanged.
    ///
    /// # Errors
    ///
    /// [`HighlightError::UnknownLanguage`] when nothing is registered under `name`, and
    /// [`HighlightError::Grammar`] when the parser cannot load its grammar.
    pub fn set_language(&mut self, name: Option<&str>) -> Result<(), HighlightError> {
        let language = match name {
            Some(name) => {
                let config = find_language(name)
                    .ok_or_else(|| HighlightError::UnknownLanguage(name.to_string()))?;

                self.parser
                    .set_language(&config.grammar)
                    .map_err(|error| HighlightError::Grammar(error.to_string()))?;
                Some((name.to_string(), config))
            }
            None => None,
        };

        self.language = language;
        self.tree = None;
        self.stale = true;
        Ok(())
    }

    /// Returns the language's name.
    ///
    /// # Returns
    ///
    /// The name, or `None` for plain text.
    pub fn language(&self) -> Option<&str> {
        self.language.as_ref().map(|(name, _)| name.as_str())
    }

    /// Returns the text as the highlighter knows it.
    ///
    /// # Returns
    ///
    /// The document, as of the last edit.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Finds a function by name in the parse tree, parsing first if the text changed.
    ///
    /// A function is a node of one of the [`FUNCTION_KINDS`] (Rust's `function_item`, and the
    /// usual names in other grammars) whose `name` field is `name`. The first one in the text
    /// wins, nested functions and methods in `impl` blocks included.
    ///
    /// # Arguments
    ///
    /// * `name` - The function's name, such as `on_save_clicked`.
    ///
    /// # Returns
    ///
    /// The function's byte range, from the start of its first line of code (its attributes and
    /// doc comments are separate nodes) to its closing brace; `None` when there is no such
    /// function, or no language is set.
    pub fn find_function(&mut self, name: &str) -> Option<Range<usize>> {
        self.parse();

        let tree = self.tree.as_ref()?;
        let mut cursor = tree.walk();

        // A depth-first walk of the whole tree, in text order.
        loop {
            let node = cursor.node();

            if FUNCTION_KINDS.contains(&node.kind())
                && let Some(field) = node.child_by_field_name("name")
                && self.document.slice(field.byte_range()).ok().as_deref() == Some(name)
            {
                return Some(node.byte_range());
            }

            if cursor.goto_first_child() || cursor.goto_next_sibling() {
                continue;
            }

            loop {
                if !cursor.goto_parent() {
                    return None;
                }

                if cursor.goto_next_sibling() {
                    break;
                }
            }
        }
    }

    /// Says whether a byte offset is code: not inside a string, a character literal, or a
    /// comment, as the parse tree has it. Bracket matching and auto-indent use it to ignore
    /// brackets in text.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset in the text.
    ///
    /// # Returns
    ///
    /// `false` when a node holding the byte at `offset` is a string, a character, or a comment
    /// (by its kind's name); `true` otherwise, and always when no language is set.
    pub fn is_code(&mut self, offset: usize) -> bool {
        self.parse();

        let Some(tree) = self.tree.as_ref() else {
            return true;
        };
        let mut node = tree
            .root_node()
            .descendant_for_byte_range(offset, offset.saturating_add(1));

        while let Some(current) = node {
            let kind = current.kind();

            if kind.contains("comment")
                || kind.contains("string")
                || kind.contains("char_literal")
                || kind.contains("character")
            {
                return false;
            }
            node = current.parent();
        }

        true
    }

    /// Returns how many times the text was parsed.
    ///
    /// # Returns
    ///
    /// The counts of full and incremental parses.
    pub fn stats(&self) -> ParseStats {
        self.stats
    }

    /// Replaces the whole text; the next request parses from scratch.
    ///
    /// # Arguments
    ///
    /// * `document` - The new text.
    pub fn reset(&mut self, document: &Document) {
        self.document = document.clone();
        self.tree = None;
        self.stale = true;
    }

    /// Applies an edit to the highlighter's text and to its parse tree, so the next request
    /// re-parses only what changed. Give it every transaction applied to the edited document,
    /// in order.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The edit, as offsets into the text before it.
    ///
    /// # Returns
    ///
    /// Nothing, or why the transaction does not apply; the text is then unchanged.
    ///
    /// # Errors
    ///
    /// The [`EditError`] of [`Document::apply`].
    pub fn edit(&mut self, transaction: &Transaction) -> Result<(), EditError> {
        let (Some(first), Some(last)) = (
            transaction.changes().first(),
            transaction.changes().iter().map(|c| c.range.end).max(),
        ) else {
            return Ok(());
        };
        // One edit spanning every change: the tree is re-parsed from the first to the last.
        let start = first.range.start;
        let start_position = self.point(start);
        let old_end_position = self.point(last);

        self.document.apply(transaction)?;

        let new_end = transaction.map_offset(last);
        let input = InputEdit {
            start_byte: start,
            old_end_byte: last,
            new_end_byte: new_end,
            start_position,
            old_end_position,
            new_end_position: self.point(new_end),
        };

        if let Some(tree) = self.tree.as_mut() {
            tree.edit(&input);
        }
        self.stale = true;
        Ok(())
    }

    /// Returns where a byte offset is, as tree-sitter counts it.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset into the highlighter's text.
    ///
    /// # Returns
    ///
    /// The row and the byte column.
    fn point(&self, offset: usize) -> Point {
        let Position { line, column } = self.document.position(offset);

        Point::new(line, column)
    }

    /// Parses the text if it changed since the last parse, reusing the edited tree.
    fn parse(&mut self) {
        if !self.stale || self.language.is_none() {
            return;
        }

        let document = &self.document;
        let old = self.tree.as_ref();
        let tree =
            self.parser
                .parse_with_options(&mut |byte, _| document.chunk_at(byte), old, None);

        if old.is_some() {
            self.stats.incremental += 1;
        } else {
            self.stats.full += 1;
        }
        self.tree = tree;
        self.stale = false;
    }

    /// Returns the highlighted runs of some lines, parsing first if the text changed. Only the
    /// lines asked for are queried, so the cost follows the visible lines, not the file.
    ///
    /// # Arguments
    ///
    /// * `lines` - The lines, from zero; lines past the end of the document are left out.
    ///
    /// # Returns
    ///
    /// For each line asked for that exists, its runs in order, by byte column. Plain text has
    /// no runs; so does every line when no language is set.
    pub fn highlight_lines(&mut self, lines: Range<usize>) -> Vec<Vec<HighlightSpan>> {
        let lines = lines.start..lines.end.min(self.document.line_count());
        let mut out = vec![Vec::new(); lines.len()];

        if lines.is_empty() {
            return out;
        }

        self.parse();

        let (Some((_, config)), Some(tree)) = (&self.language, &self.tree) else {
            return out;
        };
        let document = &self.document;
        let start = document.line_start(lines.start);
        let end = document.line_end(lines.end - 1);
        let mut captured = Vec::new();
        let mut cursor = QueryCursor::new();

        cursor.set_byte_range(start..end);

        let text = |node: Node| {
            std::iter::once(
                document
                    .slice(node.byte_range())
                    .unwrap_or_default()
                    .into_bytes(),
            )
        };
        let mut captures = cursor.captures(&config.query, tree.root_node(), text);

        while let Some((found, index)) = captures.next() {
            let capture = found.captures()[*index];

            if let Some(Some(kind)) = config.kinds.get(capture.index as usize) {
                captured.push((capture.node.byte_range(), found.pattern_index, *kind));
            }
        }

        let kinds = paint_kinds(start..end, captured);

        for (row, line) in lines.enumerate() {
            let from = document.line_start(line) - start;
            let to = document.line_end(line) - start;

            out[row] = runs(&kinds[from..to]);
        }

        out
    }
}

/// Gives each byte of a range the kind of the capture that covers it.
///
/// Outer nodes are painted before the nodes inside them, so the innermost wins; for the same
/// node, the pattern written first wins.
///
/// # Arguments
///
/// * `range` - The bytes to paint.
/// * `captured` - Each capture's byte range, pattern index, and kind.
///
/// # Returns
///
/// The kind of each byte of `range`, or `None` where it is plain.
fn paint_kinds(
    range: Range<usize>,
    mut captured: Vec<(Range<usize>, usize, HighlightKind)>,
) -> Vec<Option<HighlightKind>> {
    let mut kinds = vec![None; range.len()];

    captured.sort_by(|(a, pattern_a, _), (b, pattern_b, _)| {
        a.start
            .cmp(&b.start)
            .then(b.end.cmp(&a.end))
            .then(pattern_b.cmp(pattern_a))
    });

    for (bytes, _, kind) in captured {
        let from = bytes.start.clamp(range.start, range.end) - range.start;
        let to = bytes.end.clamp(range.start, range.end) - range.start;

        kinds[from..to].fill(Some(kind));
    }

    kinds
}

/// Turns the kind of each byte of a line into runs.
///
/// # Arguments
///
/// * `kinds` - The kind of each byte of the line.
///
/// # Returns
///
/// The highlighted runs, in order; plain bytes are left out.
fn runs(kinds: &[Option<HighlightKind>]) -> Vec<HighlightSpan> {
    let mut spans: Vec<HighlightSpan> = Vec::new();

    for (column, kind) in kinds.iter().enumerate() {
        let Some(kind) = *kind else { continue };

        match spans.last_mut() {
            Some(last) if last.kind == kind && last.range.end == column => last.range.end += 1,
            _ => spans.push(HighlightSpan {
                range: column..column + 1,
                kind,
            }),
        }
    }

    spans
}

/// The flat text color of each [`HighlightKind`].
///
/// The standard theme follows the mockup (`docs/mockups/11.5-1.png`): muted blue keywords, green
/// strings, brown numbers, gray comments, purple function names, and types in the text color.
///
/// ```
/// use chassis_code_editor::{HighlightKind, HighlightTheme};
/// use pushrod::color::Color;
///
/// let theme = HighlightTheme::default().with(HighlightKind::Type, Color::RGB(0, 100, 100));
/// assert_eq!(theme.color(HighlightKind::Type), Color::RGB(0, 100, 100));
/// ```
#[cfg(feature = "view")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightTheme {
    /// The color of keywords.
    pub keyword: Color,
    /// The color of string and character literals.
    pub string: Color,
    /// The color of number literals.
    pub number: Color,
    /// The color of comments.
    pub comment: Color,
    /// The color of function names where they are defined.
    pub function: Color,
    /// The color of type names.
    pub type_name: Color,
}

#[cfg(feature = "view")]
impl HighlightTheme {
    /// The standard theme, from the mockup.
    pub const STANDARD: Self = Self {
        keyword: Color::RGB(30, 60, 140),
        string: Color::RGB(40, 110, 50),
        number: Color::RGB(150, 60, 40),
        comment: Color::RGB(120, 120, 120),
        function: Color::RGB(90, 50, 120),
        type_name: Color::BLACK,
    };

    /// Returns the color of a kind.
    ///
    /// # Arguments
    ///
    /// * `kind` - The kind.
    ///
    /// # Returns
    ///
    /// Its text color.
    pub const fn color(&self, kind: HighlightKind) -> Color {
        match kind {
            HighlightKind::Keyword => self.keyword,
            HighlightKind::String => self.string,
            HighlightKind::Number => self.number,
            HighlightKind::Comment => self.comment,
            HighlightKind::Function => self.function,
            HighlightKind::Type => self.type_name,
        }
    }

    /// Returns the theme with the color of one kind changed.
    ///
    /// # Arguments
    ///
    /// * `kind` - The kind.
    /// * `color` - Its new text color.
    ///
    /// # Returns
    ///
    /// The changed theme.
    #[must_use]
    pub const fn with(mut self, kind: HighlightKind, color: Color) -> Self {
        match kind {
            HighlightKind::Keyword => self.keyword = color,
            HighlightKind::String => self.string = color,
            HighlightKind::Number => self.number = color,
            HighlightKind::Comment => self.comment = color,
            HighlightKind::Function => self.function = color,
            HighlightKind::Type => self.type_name = color,
        }
        self
    }
}

#[cfg(feature = "view")]
impl Default for HighlightTheme {
    /// Returns the [standard](HighlightTheme::STANDARD) theme.
    ///
    /// # Returns
    ///
    /// The theme.
    fn default() -> Self {
        Self::STANDARD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inner captures win over outer ones; for the same node, the earlier pattern wins.
    #[test]
    fn innermost_and_earliest_capture_wins() {
        let kinds = paint_kinds(
            0..6,
            vec![
                (0..6, 0, HighlightKind::String),
                (2..4, 1, HighlightKind::Number),
                (2..4, 0, HighlightKind::Keyword),
            ],
        );

        assert_eq!(
            runs(&kinds),
            vec![
                HighlightSpan {
                    range: 0..2,
                    kind: HighlightKind::String
                },
                HighlightSpan {
                    range: 2..4,
                    kind: HighlightKind::Keyword
                },
                HighlightSpan {
                    range: 4..6,
                    kind: HighlightKind::String
                },
            ]
        );
    }

    /// Captures reaching outside the painted range are clipped to it.
    #[test]
    fn captures_are_clipped() {
        let kinds = paint_kinds(10..14, vec![(0..12, 0, HighlightKind::Comment)]);

        assert_eq!(
            kinds,
            vec![
                Some(HighlightKind::Comment),
                Some(HighlightKind::Comment),
                None,
                None
            ]
        );
    }
}
