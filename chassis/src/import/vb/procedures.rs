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

//! # The procedures of a Visual Basic form
//!
//! The code of a `.frm` file follows its controls.  [`split`] cuts it into procedures, each with
//! the comments right above it, and the rest: declarations, constants, and what is between.

/// One procedure of a form's code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Procedure {
    /// Its name, such as `Command1_Click`.
    pub name: String,
    /// Whether it is a `Sub`, as every event procedure is.
    pub sub: bool,
    /// Its lines, with the comments right above it.
    pub code: String,
}

/// Takes a word from the start of a line, without regard to case.
///
/// # Arguments
///
/// * `line` - The line.
/// * `word` - The word.
///
/// # Returns
///
/// What follows the word and its spaces; `None` when the line does not start with it.
fn after<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let rest = line.get(word.len()..)?;

    (line.get(..word.len())?.eq_ignore_ascii_case(word) && rest.starts_with([' ', '\t']))
        .then(|| rest.trim_start())
}

/// Reads the first line of a procedure.
///
/// # Arguments
///
/// * `line` - The line, with no spaces before it.
///
/// # Returns
///
/// The word that ends the procedure after `End`, and its name; `None` for any other line.
fn header(line: &str) -> Option<(&'static str, &str)> {
    let mut rest = line;

    while let Some(next) = ["Private", "Public", "Friend", "Static"]
        .iter()
        .find_map(|word| after(rest, word))
    {
        rest = next;
    }

    let (kind, rest) = ["Sub", "Function", "Property"]
        .into_iter()
        .find_map(|kind| Some((kind, after(rest, kind)?)))?;
    let rest = if kind == "Property" {
        ["Get", "Let", "Set"]
            .iter()
            .find_map(|word| after(rest, word))?
    } else {
        rest
    };
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());

    (end > 0).then(|| (kind, &rest[..end]))
}

/// Returns whether a statement ends a procedure.
///
/// # Arguments
///
/// * `statement` - The statement.
/// * `kind` - `Sub`, `Function`, or `Property`.
///
/// # Returns
///
/// `true` for `End` and the kind, with nothing after them but a comment.
fn ends(statement: &str, kind: &str) -> bool {
    let statement = statement.split('\'').next().unwrap_or_default();
    let mut words = statement.split_whitespace();

    words.next().is_some_and(|w| w.eq_ignore_ascii_case("End"))
        && words.next().is_some_and(|w| w.eq_ignore_ascii_case(kind))
        && words.next().is_none()
}

/// Adds lines to a text, with at most one blank line between two others.
///
/// # Arguments
///
/// * `out` - The text.
/// * `lines` - The lines.
fn push(out: &mut String, lines: &[&str]) {
    for line in lines {
        if line.trim().is_empty() && (out.is_empty() || out.ends_with("\n\n")) {
            continue;
        }

        out.push_str(line.trim_end());
        out.push('\n');
    }
}

/// Cuts a form's code into procedures and the rest.
///
/// # Arguments
///
/// * `code` - The code.
///
/// # Returns
///
/// The procedures, in order, and the rest, empty when it is only blank lines.  A procedure with no
/// end goes on to the end of the code.
pub(super) fn split(code: &str) -> (Vec<Procedure>, String) {
    let lines: Vec<&str> = code.lines().collect();
    let mut procedures = Vec::new();
    let mut rest = String::new();
    // Where the comments that touch the next line start.
    let mut comments = 0;
    let mut at = 0;

    while let Some(line) = lines.get(at) {
        let trimmed = line.trim();
        let Some((kind, name)) = header(trimmed) else {
            at += 1;

            if !trimmed.starts_with('\'') {
                push(&mut rest, &lines[comments..at]);
                comments = at;
            }

            continue;
        };
        // All of it may be on one line, as in `Sub Form_Click(): Beep: End Sub`.
        let whole = trimmed.rsplit(':').next().is_some_and(|s| ends(s, kind));
        let end = if whole {
            at + 1
        } else {
            lines[at..]
                .iter()
                .position(|line| ends(line, kind))
                .map_or(lines.len(), |n| at + n + 1)
        };
        let mut text = String::new();

        push(&mut text, &lines[comments..end]);
        procedures.push(Procedure {
            name: name.to_string(),
            sub: kind == "Sub",
            code: text,
        });
        at = end;
        comments = end;
    }

    push(&mut rest, &lines[comments..]);

    if rest.trim().is_empty() {
        rest.clear();
    }

    (procedures, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedures_keep_their_comments_and_the_rest_is_left() {
        let code = "Option Explicit\n\n'Far\n\n'Near\nPrivate Sub A_Click()\n  End If\nEnd Sub 'A\n\
                    Dim x\nPublic Static Function F%(n)\nEnd Function\n\
                    Property Get P()\nEnd Property\nSub B_Click(): Beep: End Sub\nDeclare Sub Q Lib \"x\" ()\n";
        let (procedures, rest) = split(code);
        let names: Vec<(&str, bool)> = procedures
            .iter()
            .map(|p| (p.name.as_str(), p.sub))
            .collect();

        assert_eq!(
            names,
            [
                ("A_Click", true),
                ("F", false),
                ("P", false),
                ("B_Click", true)
            ]
        );
        assert_eq!(
            procedures[0].code,
            "'Near\nPrivate Sub A_Click()\n  End If\nEnd Sub 'A\n"
        );
        assert_eq!(
            rest,
            "Option Explicit\n\n'Far\n\nDim x\nDeclare Sub Q Lib \"x\" ()\n"
        );
    }

    #[test]
    fn a_procedure_with_no_end_is_kept() {
        let (procedures, rest) = split("Sub Form_Load()\nx = 1");

        assert_eq!(procedures[0].code, "Sub Form_Load()\nx = 1\n");
        assert_eq!(rest, "");
        assert_eq!(split("Sub\nSub ()\nEnd").0, []);
    }
}
