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

//! # The procedures of a form's Pascal unit
//!
//! The code of an event is a method of the form's class, in the `.pas` file beside the form.
//! [`methods`] finds the methods without understanding the rest of the unit:
//!
//! ```text
//! procedure TForm1.SaveClick(Sender: TObject);
//! var
//!   Name: string;
//! begin
//!   Save;
//! end;
//! ```
//!
//! A method reaches from its heading to the `end` of its body, over the procedures inside it.
//! One that never ends, as when `{$IFDEF}` gives it two beginnings, ends where the next method
//! starts.

use std::collections::HashMap;

/// The deepest procedures are followed inside each other.
const MAX_NESTED: usize = 32;

/// The words that start a method.
const HEADINGS: [&str; 5] = [
    "procedure",
    "function",
    "constructor",
    "destructor",
    "operator",
];

/// One word or sign of the unit, without comments and texts.
#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    /// Where it starts, in bytes.
    at: usize,
    /// The word, or the one character.
    text: &'a str,
}

impl Token<'_> {
    /// Returns whether it is a word.
    ///
    /// # Arguments
    ///
    /// * `words` - The words, in lowercase.
    ///
    /// # Returns
    ///
    /// `true` if it is one of them.
    fn is(&self, words: &[&str]) -> bool {
        words.iter().any(|w| w.eq_ignore_ascii_case(self.text))
    }
}

/// Splits a unit into words and signs.
///
/// # Arguments
///
/// * `source` - The unit.
///
/// # Returns
///
/// The words and signs, without comments, texts, and numbers.
fn tokens(source: &str) -> Vec<Token<'_>> {
    let bytes = source.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80;
    let past = |from: usize, end: &str| {
        source[from..]
            .find(end)
            .map_or(source.len(), |found| from + found + end.len())
    };
    let mut out: Vec<Token<'_>> = Vec::new();
    let mut at = 0;

    while at < bytes.len() {
        match bytes[at] {
            b'{' => at = past(at + 1, "}"),
            b'(' if bytes.get(at + 1) == Some(&b'*') => at = past(at + 2, "*)"),
            b'/' if bytes.get(at + 1) == Some(&b'/') => at = past(at + 2, "\n"),
            // A text ends on its line.
            b'\'' => {
                at = source[at + 1..]
                    .find(['\'', '\n'])
                    .map_or(source.len(), |found| at + found + 2);
            }
            b if word(b) => {
                let start = at;

                while at < bytes.len() && word(bytes[at]) {
                    at += 1;
                }

                // `&end` and `@end` are names, and so is what follows a dot.
                let name = start > 0 && matches!(bytes[start - 1], b'&' | b'@');

                if name {
                    out.pop();
                }

                out.push(Token {
                    at: start,
                    text: if name { "" } else { &source[start..at] },
                });
            }
            b if b.is_ascii_whitespace() => at += 1,
            _ => {
                out.push(Token {
                    at,
                    text: &source[at..=at],
                });
                at += 1;
            }
        }
    }

    out
}

/// Finds the end of a procedure.
///
/// # Arguments
///
/// * `tokens` - The unit.
/// * `from` - The first token after the word that starts the procedure.
///
/// # Returns
///
/// The token after its last one, and whether it has a body.
fn end_of(tokens: &[Token<'_>], from: usize) -> (usize, bool) {
    let mut at = from;
    let mut brackets = 0usize;
    // The procedures around this place whose body has not started.
    let mut waiting = 1;
    // The blocks open in the body.
    let mut blocks = 0usize;
    let mut records = 0usize;
    let mut heading = true;

    while let Some(token) = tokens.get(at) {
        let after = |n: usize| tokens.get(at + n).map_or("", |t| t.text);
        let before = at.checked_sub(1).map_or("", |b| tokens[b].text);

        if before == "." {
            at += 1;
            continue;
        }

        // Another method: this one was not understood.
        if token.is(&HEADINGS) && after(2) == "." {
            return (at, false);
        }

        match token.text {
            "(" => brackets += 1,
            ")" => brackets = brackets.saturating_sub(1),
            ";" if brackets == 0 => heading = false,
            _ if heading || brackets > 0 => {}
            _ if blocks > 0 => {
                if token.is(&["begin", "case", "try", "asm"]) {
                    blocks += 1;
                } else if token.is(&["end"]) {
                    blocks -= 1;

                    if blocks == 0 {
                        waiting -= 1;

                        if waiting == 0 {
                            let end = at + 1 + usize::from(after(1) == ";");

                            return (end, true);
                        }
                    }
                }
            }
            _ if token.is(&["record", "object", "class", "interface"]) => {
                // `class of TThing` and `class procedure` have no end.
                let whole = !tokens
                    .get(at + 1)
                    .is_some_and(|t| t.is(&["of"]) || t.is(&HEADINGS));

                // `procedure of object` is no record.
                records += usize::from(whole && !before.eq_ignore_ascii_case("of"));
            }
            _ if records > 0 => records -= usize::from(token.is(&["end"])),
            _ if token.is(&["begin", "asm"]) => blocks = 1,
            _ if token.is(&["forward", "external"]) => {
                waiting -= 1;

                if waiting == 0 {
                    return (at + 1, false);
                }
            }
            // One inside this one; after `:`, `=`, or `to` it is only a type.
            _ if token.is(&HEADINGS)
                && !matches!(before, ":" | "=")
                && !before.eq_ignore_ascii_case("to") =>
            {
                if waiting == MAX_NESTED {
                    return (at, false);
                }

                waiting += 1;
                heading = true;
            }
            _ => {}
        }

        at += 1;
    }

    (tokens.len(), false)
}

/// Finds the methods of a class.
///
/// # Arguments
///
/// * `source` - The unit.
/// * `class` - The class, compared without regard to case.
///
/// # Returns
///
/// The code of each method, by its name in lowercase.
pub(super) fn methods<'a>(source: &'a str, class: &str) -> HashMap<String, &'a str> {
    let tokens = tokens(source);
    // What comes before only declares them.
    let mut at = tokens
        .iter()
        .position(|t| t.is(&["implementation"]))
        .unwrap_or(0);
    let mut out = HashMap::new();

    while let Some(token) = tokens.get(at) {
        at += 1;

        if !token.is(&HEADINGS) {
            continue;
        }

        let (end, _) = end_of(&tokens, at);
        let of_class = tokens.get(at).is_some_and(|t| t.is(&[class]))
            && tokens.get(at + 1).is_some_and(|t| t.text == ".");

        if let Some(name) = tokens.get(at + 2).filter(|_| of_class) {
            let stop = match tokens.get(end.saturating_sub(1)) {
                Some(last) => last.at + last.text.len(),
                None => source.len(),
            };

            out.entry(name.text.to_lowercase())
                .or_insert_with(|| source[token.at..stop].trim_end());
        }

        at = end.max(at);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The unit the tests read.
    const UNIT: &str = "unit Unit1;\r\ninterface\r\ntype\r\n  TForm1 = class(TForm)\r\n    \
        procedure SaveClick(Sender: TObject);\r\n  end;\r\nimplementation\r\n\
        { procedure TForm1.Gone; begin end; }\r\n\
        procedure Helper; forward;\r\n\
        procedure TForm1.SaveClick(Sender: TObject; var A: Integer);\r\n\
        type\r\n  TPair = record A: Integer; case Boolean of True: (B: Byte); end;\r\n  \
        TCall = procedure(A: Integer) of object;\r\n\
        var\r\n  Done: reference to procedure;\r\n\
        \r\n  procedure Inner;\r\n  begin\r\n    Beep;\r\n  end;\r\n\r\n\
        begin\r\n  // end;\r\n  case A of\r\n    1: Say('end;');\r\n  end;\r\n  \
        try Item.End; finally begin end; end;\r\nend;\r\n\r\n\
        function tform1.Count: Integer;\r\nasm\r\n  mov eax, 1\r\n@end:\r\nend;\r\n\
        procedure TOther.SaveClick;\r\nbegin\r\nend;\r\n\
        procedure Helper;\r\nbegin\r\nend;\r\n\
        procedure TForm1.Two;\r\n{$IFDEF A}\r\nbegin\r\n{$ELSE}\r\nbegin\r\n{$ENDIF}\r\nend;\r\n\
        procedure TForm1.Last;\r\nbegin\r\nend;\r\nend.\r\n";

    #[test]
    fn methods_end_with_their_bodies() {
        let found = methods(UNIT, "TFORM1");
        let save = found["saveclick"];

        assert!(save.starts_with("procedure TForm1.SaveClick(Sender"));
        assert!(save.contains("Beep;"));
        assert!(save.ends_with("finally begin end; end;\r\nend;"), "{save}");
        assert!(found["count"].ends_with("@end:\r\nend;"));
        assert_eq!(found["last"], "procedure TForm1.Last;\r\nbegin\r\nend;");
        assert!(!found.contains_key("gone"));
        assert_eq!(found.len(), 4);
    }

    #[test]
    fn a_method_that_never_ends_stops_at_the_next() {
        assert!(methods(UNIT, "TForm1")["two"].ends_with("{$ENDIF}\r\nend;"));
    }

    #[test]
    fn a_unit_cut_off_anywhere_is_read() {
        for at in 0..UNIT.len() {
            methods(&UNIT[..at], "TForm1");
        }

        methods(&"procedure A; ".repeat(1000), "TForm1");
        methods("procedure TForm1.", "TForm1");
    }
}
