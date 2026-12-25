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

//! # The formatter of generated code
//!
//! Lays out the Rust source Chassis generates the way `rustfmt` lays it out.  A browser can't start
//! `rustfmt`, so Chassis has this formatter, and uses it on every platform: that is what makes the
//! generated code the same, byte for byte, on a desktop and in the [browser](crate::web).
//!
//! It isn't a formatter for any Rust.  The generators write source that is laid out already,
//! except where a name decides the layout, and [`tidy`] sees to those places, a line at a time:
//!
//! * the order of `use` lines, and of the names in their braces;
//! * calls, tuples, and arrays that are too long for one line;
//! * the assignments, struct fields, `if let` headers, `match` arms, and functions around them.
//!
//! A line that can't be made to fit, because one name alone is too long, is kept as it is, as
//! `rustfmt` keeps it.  `tests/generated_format.rs` compares the result with `rustfmt`'s.

use std::cmp::Ordering;

use unicode_width::UnicodeWidthStr;

/// The longest line, as in `rustfmt`.
const MAX_WIDTH: usize = 100;

/// The longest `use` line with braces: `rustfmt` keeps two columns free.
const USE_WIDTH: usize = MAX_WIDTH - 2;

/// The most the arguments of a call, or the items of a tuple or an array, take on one line, as in
/// `rustfmt`.
const ITEMS_WIDTH: usize = 60;

/// The spaces of one level of indentation.
const INDENT: usize = 4;

/// Where an expression is written.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// The indentation of the lines after the first.
    indent: usize,
    /// The column the first line starts in.
    column: usize,
    /// How many characters follow the expression on its last line.
    after: usize,
}

/// Lays out generated Rust source as `rustfmt` does.
///
/// # Arguments
///
/// * `source` - Source written by one of Chassis's generators.
///
/// # Returns
///
/// The source, ending in one line break.
pub(super) fn tidy(source: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut lines = source.trim().lines().peekable();

    while let Some(line) = lines.next() {
        // One empty line at most.
        if line.is_empty() && out.last().is_some_and(String::is_empty) {
            continue;
        }

        if !is_use(line) {
            match layout(line) {
                Some(laid_out) => out.extend(laid_out),
                None => out.push(line.to_string()),
            }
            continue;
        }

        let mut group = vec![sort_names(line)];

        while let Some(next) = lines.next_if(|next| is_use(next)) {
            group.push(sort_names(next));
        }

        group.sort_by(|a, b| compare_paths(a, b));

        for line in group {
            match wrap_use(&line) {
                Some(wrapped) => out.extend(wrapped),
                None => out.push(line),
            }
        }
    }

    let mut text = out.join("\n");

    text.push('\n');
    text
}

/// Returns whether a line is a whole `use` line.  `rustfmt` sorts those that follow each other.
///
/// # Arguments
///
/// * `line` - The line.
///
/// # Returns
///
/// `true` for a line such as `use a::b;`.
fn is_use(line: &str) -> bool {
    line.starts_with("use ") && line.ends_with(';')
}

/// Sorts the names in the braces of a `use` line, and drops the braces of a single name.
///
/// # Arguments
///
/// * `line` - The line.
///
/// # Returns
///
/// The line, not wrapped yet.
fn sort_names(line: &str) -> String {
    let Some((head, mut names)) = braces(line) else {
        return line.to_string();
    };

    names.sort_by(|a, b| compare_names(a, b));

    match names.as_slice() {
        [name] => format!("{head}{name};"),
        _ => format!("{head}{{{}}};", names.join(", ")),
    }
}

/// Splits a `use` line at its braces.
///
/// # Arguments
///
/// * `line` - The line, such as `use a::{b, c};`.
///
/// # Returns
///
/// The text before the braces and the names inside; `None` without braces.
fn braces(line: &str) -> Option<(&str, Vec<&str>)> {
    let (head, rest) = line.split_once('{')?;
    let names = rest.strip_suffix("};")?.split(',').map(str::trim);

    Some((head, names.filter(|name| !name.is_empty()).collect()))
}

/// Wraps a `use` line that is too long: as many names on each line as fit.
///
/// # Arguments
///
/// * `line` - The line.
///
/// # Returns
///
/// The lines; `None` when it fits, or has no braces to break at.
fn wrap_use(line: &str) -> Option<Vec<String>> {
    if width(line) <= USE_WIDTH {
        return None;
    }

    let (head, names) = braces(line)?;
    let mut out = vec![format!("{head}{{")];
    let mut row = " ".repeat(INDENT);

    for name in names {
        // A space before the name, and the comma after it.
        if row.len() > INDENT && width(&row) + 1 + width(name) + 1 >= MAX_WIDTH {
            out.push(std::mem::replace(&mut row, " ".repeat(INDENT)));
        }

        if row.len() > INDENT {
            row.push(' ');
        }

        row.push_str(name);
        row.push(',');
    }

    out.push(row);
    out.push("};".to_string());

    Some(out)
}

/// Compares two `use` lines, a path segment at a time.
///
/// # Arguments
///
/// * `a` - One line.
/// * `b` - The other.
///
/// # Returns
///
/// Their order: `self`, `super`, and `crate` first, then by name.
fn compare_paths(a: &str, b: &str) -> Ordering {
    let rank = |segment: &str| match segment {
        "self" => 0,
        "super" => 1,
        "crate" => 2,
        _ => 3,
    };
    let path = |line: &str| -> Vec<String> {
        line.trim_start_matches("use ")
            .trim_end_matches(';')
            .split("::")
            .map(str::to_string)
            .collect()
    };
    let (a, b) = (path(a), path(b));

    a.iter()
        .zip(&b)
        .map(|(a, b)| rank(a).cmp(&rank(b)).then_with(|| compare_names(a, b)))
        .find(|order| order.is_ne())
        .unwrap_or_else(|| a.len().cmp(&b.len()))
}

/// Compares two names as the 2024 style sorts them: numbers in them by value, and `_` before
/// anything else.
///
/// # Arguments
///
/// * `a` - One name.
/// * `b` - The other.
///
/// # Returns
///
/// Their order.
fn compare_names(a: &str, b: &str) -> Ordering {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (mut i, mut j) = (0, 0);
    // Which has more leading zeros, when that is the only difference.
    let mut zeros = Ordering::Equal;

    while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let digits = |text: &[char], from: usize| {
                from + text[from..]
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .count()
            };
            let (end_a, end_b) = (digits(&a, i), digits(&b, j));
            let value = |run: &[char]| -> Vec<char> {
                run.iter().copied().skip_while(|c| *c == '0').collect()
            };
            let (x, y) = (value(&a[i..end_a]), value(&b[j..end_b]));
            let order = x.len().cmp(&y.len()).then_with(|| x.cmp(&y));

            if order.is_ne() {
                return order;
            }

            zeros = zeros.then((end_b - j).cmp(&(end_a - i)));
            (i, j) = (end_a, end_b);
            continue;
        }

        let rank = |c: char| if c == '_' { '\0' } else { c };
        let order = rank(*x).cmp(&rank(*y));

        if order.is_ne() {
            return order;
        }

        i += 1;
        j += 1;
    }

    (a.len() - i).cmp(&(b.len() - j)).then(zeros)
}

/// Lays out one line that holds a statement, an item, a `match` arm, or the start of one.
///
/// # Arguments
///
/// * `line` - The line.
///
/// # Returns
///
/// The lines it becomes; `None` when it stays as it is.
fn layout(line: &str) -> Option<Vec<String>> {
    let text = line.trim_start();
    let indent = line.len() - text.len();

    if text.is_empty() || text.starts_with("//") || text.starts_with('#') {
        return None;
    }

    let text = drop_last_comma(text);
    let line = format!("{}{text}", " ".repeat(indent));

    if width(&line) <= MAX_WIDTH && (is_signature(&text) || compact(&text)) {
        return Some(vec![line]);
    }

    // One parameter on each line, however long one is.
    if let Some(lines) = signature(&text, indent) {
        return Some(lines);
    }

    let laid_out = assignment(&text, indent)
        .or_else(|| arm(&text, indent))
        .or_else(|| field(&text, indent))
        .or_else(|| statement(&text, indent));

    Some(
        laid_out
            .filter(|lines| lines.iter().all(|line| width(line) <= MAX_WIDTH))
            .unwrap_or_else(|| vec![line]),
    )
}

/// Drops the comma after the last item of a one-line array: `[a, b, ]` becomes `[a, b]`.
///
/// # Arguments
///
/// * `text` - The line.
///
/// # Returns
///
/// The line without it.
fn drop_last_comma(text: &str) -> String {
    match text.strip_suffix(", ];") {
        Some(rest) => format!("{rest}];"),
        None => text.to_string(),
    }
}

/// Returns whether a line starts a function.  Its parameters may take the whole line.
///
/// # Arguments
///
/// * `text` - The line, without its indentation.
///
/// # Returns
///
/// `true` for a function's first line.
fn is_signature(text: &str) -> bool {
    text.starts_with("pub fn ") || text.starts_with("fn ")
}

/// Lays out a function's signature with one parameter on each line.
///
/// # Arguments
///
/// * `text` - The line, such as `pub fn show(a: A, b: B) -> C {`.
/// * `indent` - Its indentation.
///
/// # Returns
///
/// The lines; `None` when the line is no signature.
fn signature(text: &str, indent: usize) -> Option<Vec<String>> {
    if !is_signature(text) {
        return None;
    }

    let open = text.find('(')?;
    let close = matching(text, open)?;

    Some(vertical(
        &text[..=open],
        &text[open + 1..close],
        &text[close..],
        indent,
    ))
}

/// Lays out `left = right;`, and `if let left = right {`.
///
/// # Arguments
///
/// * `text` - The line.
/// * `indent` - Its indentation.
///
/// # Returns
///
/// The lines; `None` when the line is neither, or can't be laid out.
fn assignment(text: &str, indent: usize) -> Option<Vec<String>> {
    let equals = top_level(text, |rest| {
        rest.starts_with(" = ") || rest.starts_with(" += ")
    })?;
    let split = equals + text[equals..].find("= ")? + 2;
    let (left, rest) = text.split_at(split);
    let header = rest.ends_with(" {");
    let end = if header { " {" } else { ";" };
    let right = rest.strip_suffix(end)?;
    let next = indent + INDENT;

    // Only the brace doesn't fit.
    if header && compact(right) && indent + width(left) + width(right) <= MAX_WIDTH {
        return Some(vec![
            format!("{}{left}{right}", " ".repeat(indent)),
            format!("{}{{", " ".repeat(indent)),
        ]);
    }

    // A constant's name that leaves no room for its type.
    if let Some((name, kind)) = left.split_once(": ")
        && left.starts_with("pub const ")
        && indent + width(left.trim_end()) > MAX_WIDTH
        && indent + width(name) + 1 < MAX_WIDTH
    {
        return Some(vec![
            format!("{}{name}:", " ".repeat(indent)),
            format!("{}{kind}{rest}", " ".repeat(next)),
        ]);
    }

    // The whole right side on the next line, when that is all it takes.
    if compact(right) && next + width(right) + usize::from(!header) <= MAX_WIDTH {
        let mut out = vec![
            format!("{}{}", " ".repeat(indent), left.trim_end()),
            format!(
                "{}{right}{}",
                " ".repeat(next),
                if header { "" } else { ";" }
            ),
        ];

        if header {
            out.push(format!("{}{{", " ".repeat(indent)));
        }

        return Some(out);
    }

    let place = Place {
        indent,
        column: indent + width(left),
        after: if header { 0 } else { end.len() },
    };
    let lines = method(right, place).or_else(|| expression(right, place))?;
    let mut out = join(&format!("{}{left}", " ".repeat(indent)), lines, "");
    let last = out.last_mut()?;

    // After an indented line, the brace has a line of its own.
    if header && last.starts_with(&" ".repeat(next)) {
        out.push(format!("{}{{", " ".repeat(indent)));
    } else {
        last.push_str(end);
    }

    Some(out)
}

/// Lays out a `match` arm, `pattern => value,`.
///
/// # Arguments
///
/// * `text` - The line.
/// * `indent` - Its indentation.
///
/// # Returns
///
/// The lines; `None` when the line is no arm, or can't be laid out.
fn arm(text: &str, indent: usize) -> Option<Vec<String>> {
    let split = top_level(text, |rest| rest.starts_with(" => "))? + 4;
    let (left, rest) = text.split_at(split);
    let value = rest.strip_suffix(',')?;
    let pad = " ".repeat(indent);

    // In a block of its own, when that is all it takes.
    if compact(value) && indent + INDENT + width(value) <= MAX_WIDTH {
        return Some(vec![
            format!("{pad}{left}{{"),
            format!("{pad}{}{value}", " ".repeat(INDENT)),
            format!("{pad}}}"),
        ]);
    }

    let place = Place {
        indent,
        column: indent + width(left),
        after: 1,
    };

    Some(join(
        &format!("{pad}{left}"),
        expression(value, place)?,
        ",",
    ))
}

/// Lays out a field of a struct's value, `name: value,`.
///
/// # Arguments
///
/// * `text` - The line.
/// * `indent` - Its indentation.
///
/// # Returns
///
/// The lines; `None` when the line is no field, or can't be laid out.
fn field(text: &str, indent: usize) -> Option<Vec<String>> {
    let (name, rest) = text.split_once(": ")?;
    let value = rest.strip_suffix(',')?;
    let pad = " ".repeat(indent);
    let next = indent + INDENT;

    if !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }

    // The whole value on the next line, when that is all it takes.
    if compact(value) && next + width(value) < MAX_WIDTH {
        return Some(vec![
            format!("{pad}{name}:"),
            format!("{}{value},", " ".repeat(next)),
        ]);
    }

    let place = Place {
        indent,
        column: indent + width(name) + 2,
        after: 1,
    };
    let lines = method(value, place).or_else(|| expression(value, place))?;

    Some(join(&format!("{pad}{name}: "), lines, ","))
}

/// Lays out a line that is one call, such as `a.b(c, d);` or the `.b(c)` of a chain.
///
/// # Arguments
///
/// * `text` - The line.
/// * `indent` - Its indentation.
///
/// # Returns
///
/// The lines; `None` when it can't be laid out.
fn statement(text: &str, indent: usize) -> Option<Vec<String>> {
    let call = text.trim_end_matches(';');
    let end = &text[call.len()..];
    let place = Place {
        indent,
        column: indent,
        after: end.len(),
    };

    Some(join(&" ".repeat(indent), expression(call, place)?, end))
}

/// Puts text before the first and after the last of some lines.
///
/// # Arguments
///
/// * `before` - What goes before the first line.
/// * `lines` - The lines.
/// * `after` - What goes after the last line.
///
/// # Returns
///
/// The lines with both.
fn join(before: &str, mut lines: Vec<String>, after: &str) -> Vec<String> {
    if let Some(first) = lines.first_mut() {
        first.insert_str(0, before);
    }

    if let Some(last) = lines.last_mut() {
        last.push_str(after);
    }

    lines
}

/// Lays out an expression: on one line when it fits, else broken where `rustfmt` breaks it.
///
/// # Arguments
///
/// * `text` - The expression, on one line.
/// * `place` - Where it is written.
///
/// # Returns
///
/// The lines, the first without indentation; `None` when it has no place to break at.
fn expression(text: &str, place: Place) -> Option<Vec<String>> {
    if compact(text) && place.column + width(text) + place.after <= MAX_WIDTH {
        return Some(vec![text.to_string()]);
    }

    broken(text, place)
}

/// Breaks an expression that doesn't go on one line.
///
/// # Arguments
///
/// * `text` - The expression, on one line.
/// * `place` - Where it is written.
///
/// # Returns
///
/// The lines, the first without indentation; `None` when it has no place to break at.
fn broken(text: &str, place: Place) -> Option<Vec<String>> {
    if let Some(value) = text.strip_suffix(" as Wire") {
        return Some(vec![
            value.to_string(),
            format!("{}as Wire", " ".repeat(place.indent + INDENT)),
        ]);
    }

    if let Some(lines) = chain(text, place).or_else(|| method(text, place)) {
        return Some(lines);
    }

    let open = last_group(text)?;
    let (head, inside) = (&text[..=open], &text[open + 1..text.len() - 1]);
    let close = &text[text.len() - 1..];
    let items = split_items(inside);

    // `f(g(a, b))`: the one argument is broken, not the call around it.
    if let [item] = items.as_slice()
        && !head.ends_with('[')
        && last_group(item).is_some()
        && !item.starts_with('|')
    {
        let inner = Place {
            indent: place.indent,
            column: place.column + width(head),
            after: place.after + 1,
        };

        let lines = if counts(item) && width(item) > ITEMS_WIDTH {
            broken(item, inner)
        } else {
            expression(item, inner)
        };

        if let Some(lines) = lines {
            return Some(join(head, lines, close));
        }
    }

    if let Some(lines) = closure_last(head, &items, place) {
        return Some(lines);
    }

    let mut out = vertical(head, inside, close, place.indent);

    // The first line goes where the expression starts.
    if let Some(first) = out.first_mut() {
        *first = first.trim_start().to_string();
    }

    Some(out)
}

/// Lays out `a(b).c(d)` with `.c(d)` on a line of its own.
///
/// # Arguments
///
/// * `text` - The expression.
/// * `place` - Where it is written.
///
/// # Returns
///
/// The lines; `None` when the expression is no call on a call's result.
fn chain(text: &str, place: Place) -> Option<Vec<String>> {
    let dot = top_level(text, |rest| rest.starts_with(")."))? + 1;
    let next = place.indent + INDENT;
    let rest = Place {
        indent: next,
        column: next,
        after: place.after,
    };
    let mut out = vec![text[..dot].to_string()];

    out.extend(join(&" ".repeat(next), expression(&text[dot..], rest)?, ""));

    Some(out)
}

/// Lays out `a.b(c)` with `.b(c)` on a line of its own, when it fits there whole.
///
/// # Arguments
///
/// * `text` - The expression.
/// * `place` - Where it is written.
///
/// # Returns
///
/// The lines; `None` when the expression is something else, or doesn't fit.
fn method(text: &str, place: Place) -> Option<Vec<String>> {
    let (receiver, call) = text.split_at(text.find('.')?);
    let next = place.indent + INDENT;
    let name = |c: char| c.is_alphanumeric() || c == '_';

    (receiver.chars().all(name)
        && last_group(call).is_some()
        && compact(text)
        && next + width(call) + place.after <= MAX_WIDTH)
        .then(|| vec![receiver.to_string(), format!("{}{call}", " ".repeat(next))])
}

/// Lays out a call whose last argument is a closure, with the closure's body in braces.
///
/// # Arguments
///
/// * `head` - The call up to its parenthesis.
/// * `items` - Its arguments.
/// * `place` - Where the call is written.
///
/// # Returns
///
/// The lines; `None` when there is no such closure, or its start doesn't fit on the first line.
fn closure_last(head: &str, items: &[&str], place: Place) -> Option<Vec<String>> {
    let (last, before) = items.split_last()?;
    let (parameters, body) = closure(last)?;
    let first = format!(
        "{head}{}{parameters} {{",
        before
            .iter()
            .map(|item| format!("{item}, "))
            .collect::<String>()
    );

    if width(&first) - width(head) > ITEMS_WIDTH || place.column + width(&first) > MAX_WIDTH {
        return None;
    }

    let mut out = vec![first];

    out.extend(closure_body(body, place.indent)?);
    out.push(format!("{}}})", " ".repeat(place.indent)));

    Some(out)
}

/// Lays out a closure's body, for the lines between its braces.
///
/// # Arguments
///
/// * `body` - The body, an expression.
/// * `indent` - The indentation of the braces.
///
/// # Returns
///
/// The lines, indented; `None` when the body can't be laid out.
fn closure_body(body: &str, indent: usize) -> Option<Vec<String>> {
    let indent = indent + INDENT;
    let place = Place {
        indent,
        column: indent,
        after: 0,
    };

    Some(join(&" ".repeat(indent), expression(body, place)?, ""))
}

/// Splits a closure with one parameter list.
///
/// # Arguments
///
/// * `text` - An argument.
///
/// # Returns
///
/// The parameters with their bars, and the body; `None` when the argument is no closure.
fn closure(text: &str) -> Option<(&str, &str)> {
    let end = text.strip_prefix('|')?.find("| ")? + 2;

    Some((&text[..end], &text[end + 1..]))
}

/// Lays out items one on each line, each with a comma.
///
/// # Arguments
///
/// * `head` - What goes before them, ending in an open bracket.
/// * `inside` - The items, separated by commas.
/// * `tail` - What goes after them, starting with the closing bracket.
/// * `indent` - The indentation of the brackets.
///
/// # Returns
///
/// The lines, indented.
fn vertical(head: &str, inside: &str, tail: &str, indent: usize) -> Vec<String> {
    let pad = " ".repeat(indent);
    let next = indent + INDENT;
    let mut out = vec![format!("{pad}{head}")];

    for item in split_items(inside) {
        let place = Place {
            indent: next,
            column: next,
            after: 1,
        };
        let lines = match closure(item) {
            Some((parameters, body)) if !compact(item) || next + width(item) + 1 > MAX_WIDTH => {
                closure_body(body, next).map(|body| {
                    let mut lines = vec![format!("{parameters} {{")];

                    lines.extend(body);
                    lines.push(format!("{}}}", " ".repeat(next)));
                    lines
                })
            }
            _ => expression(item, place),
        };

        // A macro's arguments are the macro's own, so no comma is added.
        let comma = if head.ends_with("!(") { "" } else { "," };

        out.extend(join(
            &" ".repeat(next),
            lines.unwrap_or_else(|| vec![item.to_string()]),
            comma,
        ));
    }

    out.push(format!("{pad}{tail}"));
    out
}

/// Returns whether every call, tuple, and array in a text is short enough for one line.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// `false` when one is wider than [`ITEMS_WIDTH`], unless all it holds is something
/// [`counts`] leaves out.
fn compact(text: &str) -> bool {
    let mut from = 0;

    while let Some(open) = brackets(text).find(|(at, c)| *at >= from && matches!(c, '(' | '[')) {
        let open = open.0;

        if let Some(close) = matching(text, open) {
            let inside = &text[open + 1..close];

            let limited = match split_items(inside).as_slice() {
                [item] => counts(item),
                _ => true,
            };

            if limited && width(inside) > ITEMS_WIDTH {
                return false;
            }
        }

        from = open + 1;
    }

    true
}

/// Returns whether [`ITEMS_WIDTH`] limits the only argument of a call.
///
/// # Arguments
///
/// * `item` - The argument.
///
/// # Returns
///
/// `true` for a call; `false` for a name, a text, a tuple, or a closure.
fn counts(item: &str) -> bool {
    last_group(item).is_some() && !item.starts_with(['|', '('])
}

/// Iterates over a text's brackets and commas, leaving out those in strings and characters.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The byte position and the character of each.
fn brackets(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut chars = text.char_indices();
    let mut string = false;

    std::iter::from_fn(move || {
        while let Some((at, c)) = chars.next() {
            match c {
                '\\' if string => {
                    chars.next();
                }
                '"' => string = !string,
                '(' | ')' | '[' | ']' | '{' | '}' | ',' if !string => return Some((at, c)),
                _ => {}
            }
        }

        None
    })
}

/// Finds the bracket that closes an open one.
///
/// # Arguments
///
/// * `text` - The text.
/// * `open` - The byte position of the open bracket.
///
/// # Returns
///
/// The byte position of the closing bracket; `None` when the text ends first.
fn matching(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;

    for (at, c) in brackets(text).filter(|(at, _)| *at >= open) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ',' => {}
            _ => {
                depth -= 1;

                if depth == 0 {
                    return Some(at);
                }
            }
        }
    }

    None
}

/// Finds the bracket whose match ends an expression: the arguments of the call it is, or the
/// items of the tuple or the array.
///
/// # Arguments
///
/// * `text` - The expression.
///
/// # Returns
///
/// The byte position of the open bracket; `None` when the expression ends in none.
fn last_group(text: &str) -> Option<usize> {
    if !text.ends_with([')', ']']) {
        return None;
    }

    brackets(text)
        .filter(|(_, c)| matches!(c, '(' | '['))
        .map(|(at, _)| at)
        .find(|at| matching(text, *at) == Some(text.len() - 1))
}

/// Splits items at the commas between them.
///
/// # Arguments
///
/// * `inside` - The items.
///
/// # Returns
///
/// Each item, trimmed; nothing for an empty last one.
fn split_items(inside: &str) -> Vec<&str> {
    let mut depth = 0;
    let mut from = 0;
    let mut items = Vec::new();

    for (at, c) in brackets(inside) {
        // The comma of `Ui<'_, AppState>` isn't between items.
        let generic = inside[from..at].contains("<'") && !inside[from..at].contains('>');

        match c {
            ',' if generic => {}
            ',' if depth == 0 => {
                items.push(inside[from..at].trim());
                from = at + 1;
            }
            ',' => {}
            '(' | '[' | '{' => depth += 1,
            _ => depth -= 1,
        }
    }

    items.push(inside[from..].trim());
    items.retain(|item| !item.is_empty());
    items
}

/// Finds a place outside every bracket and string.
///
/// # Arguments
///
/// * `text` - The text.
/// * `found` - Whether the text from a place on starts with what is looked for.  A closing
///   bracket counts as outside.
///
/// # Returns
///
/// The byte position of the first such place.
fn top_level(text: &str, found: impl Fn(&str) -> bool) -> Option<usize> {
    let mut depth = 0;
    let mut string = false;
    let mut escaped = false;

    for (at, c) in text.char_indices() {
        if string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => string = false,
                _ => {}
            }
            continue;
        }

        match c {
            '"' => string = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }

        if depth == 0 && found(&text[at..]) {
            return Some(at);
        }
    }

    None
}

/// Returns the width of a text in columns, as `rustfmt` counts them: a wide character, such as a
/// Chinese or Japanese one, takes two.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The number of columns.
fn width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}
