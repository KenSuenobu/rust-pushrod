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

//! # Expressions
//!
//! A small calculator for numeric fields: [`evaluate`] reads text such as `730/2`, `48+12` or
//! `(16+4)*3` and returns its value.  It has no dependency and no state.
//!
//! The text may hold decimal numbers written with a point (`1.5`, `.5`), the operators `+`, `-`,
//! `*` and `/` (with the usual precedence, left to right), a sign in front of a number or a
//! group, parentheses, and spaces.  The minus sign `−` (U+2212) counts as `-`.

/// How deep parentheses may nest before the text is refused.
const MAX_DEPTH: usize = 64;

/// Calculates the value of an arithmetic expression.
///
/// # Arguments
///
/// * `text` - The expression, such as `"(16+4)*3"`.
///
/// # Returns
///
/// The value, or `None` if the text is not a complete expression, divides by zero, nests
/// parentheses too deeply, or does not come to a finite number.
///
/// # Examples
///
/// ```rust
/// use pushrod::expr::evaluate;
///
/// assert_eq!(evaluate("730/2"), Some(365.0));
/// assert_eq!(evaluate("(16+4)*3"), Some(60.0));
/// assert_eq!(evaluate("48 + 12"), Some(60.0));
/// assert_eq!(evaluate("1/0"), None);
/// assert_eq!(evaluate("2+"), None);
/// ```
pub fn evaluate(text: &str) -> Option<f64> {
    let mut parser = Parser {
        chars: text.chars().collect(),
        at: 0,
    };
    let value = parser.sum(0)?;

    (parser.peek().is_none() && value.is_finite()).then_some(value)
}

/// Reads an expression from left to right.
struct Parser {
    chars: Vec<char>,
    at: usize,
}

impl Parser {
    /// Skips spaces, then looks at the next character without taking it.
    fn peek(&mut self) -> Option<char> {
        while self.chars.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }

        self.chars.get(self.at).copied()
    }

    /// Reads terms joined by `+` and `-`.
    fn sum(&mut self, depth: usize) -> Option<f64> {
        let mut value = self.product(depth)?;

        while let Some(op @ ('+' | '-' | '\u{2212}')) = self.peek() {
            self.at += 1;

            let right = self.product(depth)?;

            value = if op == '+' {
                value + right
            } else {
                value - right
            };
        }

        Some(value)
    }

    /// Reads factors joined by `*` and `/`.
    fn product(&mut self, depth: usize) -> Option<f64> {
        let mut value = self.factor(depth)?;

        while let Some(op @ ('*' | '/')) = self.peek() {
            self.at += 1;

            let right = self.factor(depth)?;

            if op == '/' && right == 0.0 {
                return None;
            }

            value = if op == '*' {
                value * right
            } else {
                value / right
            };
        }

        Some(value)
    }

    /// Reads a signed number or a parenthesized sum.
    fn factor(&mut self, depth: usize) -> Option<f64> {
        match self.peek()? {
            '-' | '\u{2212}' => {
                self.at += 1;
                self.factor(depth).map(|value| -value)
            }
            '+' => {
                self.at += 1;
                self.factor(depth)
            }
            '(' => {
                if depth >= MAX_DEPTH {
                    return None;
                }

                self.at += 1;

                let value = self.sum(depth + 1)?;

                if self.peek()? != ')' {
                    return None;
                }

                self.at += 1;
                Some(value)
            }
            _ => self.number(),
        }
    }

    /// Reads digits with at most one decimal point.
    fn number(&mut self) -> Option<f64> {
        self.peek();

        let start = self.at;
        let mut seen_point = false;

        while let Some(c) = self.chars.get(self.at).copied() {
            if c.is_ascii_digit() {
                self.at += 1;
            } else if c == '.' && !seen_point {
                seen_point = true;
                self.at += 1;
            } else {
                break;
            }
        }

        let text: String = self.chars[start..self.at].iter().collect();

        if !text.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }

        text.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_operators_follow_precedence() {
        assert_eq!(evaluate("730/2"), Some(365.0));
        assert_eq!(evaluate("48+12"), Some(60.0));
        assert_eq!(evaluate("(16+4)*3"), Some(60.0));
        assert_eq!(evaluate("2+3*4"), Some(14.0));
        assert_eq!(evaluate("10-4-3"), Some(3.0));
        assert_eq!(evaluate("100/10/5"), Some(2.0));
    }

    #[test]
    fn decimals_signs_and_spaces_work() {
        assert_eq!(evaluate("1.5*2"), Some(3.0));
        assert_eq!(evaluate(".5+.5"), Some(1.0));
        assert_eq!(evaluate("-3+5"), Some(2.0));
        assert_eq!(evaluate("2*-3"), Some(-6.0));
        assert_eq!(evaluate("-(2+3)"), Some(-5.0));
        assert_eq!(evaluate(" 7 \u{2212} 2 "), Some(5.0));
        assert_eq!(evaluate("5"), Some(5.0));
    }

    #[test]
    fn bad_text_is_refused() {
        for text in [
            "", " ", "2+", "*3", "(1+2", "1+2)", "1..2", "1.2.3", "abc", "1/0", "()", "2 3",
        ] {
            assert_eq!(evaluate(text), None, "{text:?}");
        }
    }

    #[test]
    fn huge_results_and_deep_nesting_are_refused() {
        assert_eq!(
            evaluate(&format!("{}*{}", "9".repeat(200), "9".repeat(200))),
            None
        );

        let deep = format!("{}1{}", "(".repeat(100), ")".repeat(100));

        assert_eq!(evaluate(&deep), None);
    }
}
