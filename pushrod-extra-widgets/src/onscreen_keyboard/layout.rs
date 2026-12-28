// On-screen Keyboard Layouts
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

//! Keyboard layouts: named pages of rows of keys, read from text.  See [`KeyboardLayout`].

use pushrod::error::{Error, Result};

/// The US English keyboard: letters, shifted letters, and symbols.
const US_ENGLISH: &str = "\
[letters]
q w e r t y u i o p {backspace*1.5}
{gap*0.5} a s d f g h j k l {return*2}
{shift*1.25} z x c v b n m , . {shift*1.25}
{symbols*1.5} {tab*1.5} {space*7} {symbols*1.5}

[shift]
Q W E R T Y U I O P {backspace*1.5}
{gap*0.5} A S D F G H J K L {return*2}
{shift*1.25} Z X C V B N M ! ? {shift*1.25}
{symbols*1.5} {tab*1.5} {space*7} {symbols*1.5}

[symbols]
1 2 3 4 5 6 7 8 9 0 {backspace*1.5}
{gap*0.5} @ # $ % & - + ( ) {return*2}
{gap*0.75} ! \" ' : ; / ? * = _ {gap*0.75}
{symbols*1.5} {tab*1.5} {space*7} {symbols*1.5}
";

/// The numeric keypad: digits, a minus sign, and a decimal point.
const NUMERIC_KEYPAD: &str = "\
[digits]
7 8 9 {backspace}
4 5 6 -
1 2 3 {tab}
0*2 . {return}
";

/// The name of the page the Shift key shows.
pub(crate) const SHIFT_PAGE: &str = "shift";

/// The name of the page the symbols key shows.
pub(crate) const SYMBOLS_PAGE: &str = "symbols";

/// The narrowest and widest a key may be, in key widths.
const WIDTHS: std::ops::RangeInclusive<f64> = 0.25..=20.0;

/// What a key does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum KeyKind {
    /// Types its text.
    Text(String),
    /// Shows the `shift` page for one key, then locks it, then goes back.
    Shift,
    /// Shows the `symbols` page, or the first page from it.
    Symbols,
    /// Sends Backspace.
    Backspace,
    /// Sends Return.
    Return,
    /// Types a space.
    Space,
    /// Sends Tab.
    Tab,
    /// Leaves an empty space.
    Gap,
}

/// One key of a row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LayoutKey {
    /// What it does.
    pub(crate) kind: KeyKind,
    /// How wide it is, in key widths.
    pub(crate) width: f64,
}

/// One page of keys.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Page {
    /// Its name, from its `[name]` line.
    pub(crate) name: String,
    /// Its rows, top to bottom, each left to right.
    pub(crate) rows: Vec<Vec<LayoutKey>>,
}

impl Page {
    /// Returns the width of the page's widest row.
    ///
    /// # Returns
    ///
    /// The width, in key widths.
    pub(crate) fn units(&self) -> f64 {
        self.rows
            .iter()
            .map(|row| row_units(row))
            .fold(0.0, f64::max)
    }
}

/// Returns the width of a row.
///
/// # Arguments
///
/// * `row` - The row's keys.
///
/// # Returns
///
/// The sum of its keys' widths, in key widths.
pub(crate) fn row_units(row: &[LayoutKey]) -> f64 {
    row.iter().map(|key| key.width).sum()
}

/// The keys of an [`OnscreenKeyboard`](super::OnscreenKeyboard): named pages of rows of keys,
/// read from text, so a layout for another language is data rather than code.
///
/// Start from [`KeyboardLayout::us_english`] or [`KeyboardLayout::numeric_keypad`], or write one
/// and read it with [`KeyboardLayout::parse`].  The text has a `[name]` line before each page,
/// then one line for each row of keys, separated by spaces:
///
/// ```text
/// [letters]
/// q w e r t y u i o p {backspace*1.5}
/// {gap*0.5} a s d f g h j k l {return*2}
/// {shift*1.25} z x c v b n m , . {shift*1.25}
/// {symbols*1.5} {tab*1.5} {space*7} {symbols*1.5}
///
/// [shift]
/// Q W E R T Y U I O P {backspace*1.5}
/// ...
/// ```
///
/// - Any other word is a key that types it: `q`, `Q`, `,`, `.com`.
/// - `{backspace}`, `{return}`, `{tab}`, and `{space}` send those keys.
/// - `{shift}` shows the page named `shift` for the next key, a second tap locks it there, and a
///   third goes back to the first page.  `{symbols}` shows the page named `symbols`, or the first
///   page from it.  A layout using them must have those pages.
/// - `{gap}` is empty space, to stagger a row.
/// - `*` and a number makes a key wider or narrower: `{space*7}` is seven keys wide, and `0*2`
///   two.  Keys are one wide otherwise, and may be from a quarter to 20 wide.
///
/// The first page is the one shown at first.  Rows narrower than the widest row are centered.
/// Blank lines are skipped.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::onscreen_keyboard::KeyboardLayout;
///
/// let phone = KeyboardLayout::parse("[digits]\n1 2 3\n4 5 6\n7 8 9\n* 0 #\n").unwrap();
///
/// assert_eq!(phone.page_names(), ["digits"]);
/// assert!(KeyboardLayout::parse("[letters]\na b {shift}\n").is_err());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct KeyboardLayout {
    /// The pages, the first shown at first.
    pages: Vec<Page>,
    /// The text the layout was read from.
    source: String,
}

impl KeyboardLayout {
    /// Returns the US English keyboard: a `letters` page, its `shift` page of capitals, and a
    /// `symbols` page of digits and punctuation, each with Backspace, Return, Tab, and a space
    /// bar.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn us_english() -> Self {
        Self::parse(US_ENGLISH).unwrap_or_else(|_| Self::fallback())
    }

    /// Returns the numeric keypad: one `digits` page of 0 to 9, a minus sign, a decimal point,
    /// Backspace, Tab, and Return, for entering numbers.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn numeric_keypad() -> Self {
        Self::parse(NUMERIC_KEYPAD).unwrap_or_else(|_| Self::fallback())
    }

    /// Returns a layout of one space bar, for a built-in layout that could not be read; the
    /// tests check that each can be, so it is never used.
    ///
    /// # Returns
    ///
    /// The layout.
    fn fallback() -> Self {
        Self {
            pages: vec![Page {
                name: "keys".into(),
                rows: vec![vec![LayoutKey {
                    kind: KeyKind::Space,
                    width: 1.0,
                }]],
            }],
            source: String::new(),
        }
    }

    /// Reads a layout from text, in the format described for [`KeyboardLayout`].
    ///
    /// # Arguments
    ///
    /// * `text` - The layout.
    ///
    /// # Returns
    ///
    /// The layout.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] for the `layout` property, naming the line, when a row comes
    /// before any `[name]` line, a page has no keys or the name of another, a `{word}` is not a
    /// key, a width is not a number from 0.25 to 20, or `{shift}` or `{symbols}` is used without
    /// the page it shows.
    pub fn parse(text: &str) -> Result<Self> {
        let mut pages: Vec<Page> = Vec::new();

        for (index, line) in text.lines().enumerate() {
            let number = index + 1;
            let line = line.trim();

            if line.is_empty() {
                continue;
            }

            if let Some(name) = page_name(line) {
                if pages.iter().any(|page| page.name == name) {
                    return Err(invalid(
                        number,
                        format!("the page \"{name}\" is named twice"),
                    ));
                }

                pages.push(Page {
                    name: name.to_string(),
                    rows: Vec::new(),
                });
                continue;
            }

            let Some(page) = pages.last_mut() else {
                return Err(invalid(number, "a row comes before any [page] line"));
            };
            let row = line
                .split_whitespace()
                .map(|word| parse_key(word).map_err(|message| invalid(number, message)))
                .collect::<Result<Vec<LayoutKey>>>()?;

            page.rows.push(row);
        }

        if pages.is_empty() {
            return Err(invalid(1, "the layout has no pages"));
        }

        for page in &pages {
            let keys = page.rows.iter().flatten();

            if !keys.clone().any(|key| key.kind != KeyKind::Gap) {
                return Err(Error::property(
                    "layout",
                    format!("the page \"{}\" has no keys", page.name),
                ));
            }

            for (kind, needed) in [
                (KeyKind::Shift, SHIFT_PAGE),
                (KeyKind::Symbols, SYMBOLS_PAGE),
            ] {
                if keys.clone().any(|key| key.kind == kind)
                    && !pages.iter().any(|other| other.name == needed)
                {
                    return Err(Error::property(
                        "layout",
                        format!(
                            "the page \"{}\" uses a key that shows the page \"{needed}\", which there is not",
                            page.name
                        ),
                    ));
                }
            }
        }

        Ok(Self {
            pages,
            source: text.to_string(),
        })
    }

    /// Returns the names of the pages, in order; the first is shown at first.
    ///
    /// # Returns
    ///
    /// The names.
    pub fn page_names(&self) -> Vec<&str> {
        self.pages.iter().map(|page| page.name.as_str()).collect()
    }

    /// Returns a page.
    ///
    /// # Arguments
    ///
    /// * `index` - Its position.
    ///
    /// # Returns
    ///
    /// The page, or the first one when there is no such page.
    pub(crate) fn page(&self, index: usize) -> &Page {
        self.pages.get(index).unwrap_or(&self.pages[0])
    }

    /// Returns the position of a page.
    ///
    /// # Arguments
    ///
    /// * `name` - Its name.
    ///
    /// # Returns
    ///
    /// The position, or `None` when there is no such page.
    pub(crate) fn page_index(&self, name: &str) -> Option<usize> {
        self.pages.iter().position(|page| page.name == name)
    }

    /// Returns the widest and tallest pages' sizes, for a keyboard's default size.
    ///
    /// # Returns
    ///
    /// The widest row of any page, in key widths, and the most rows of any page.
    pub(crate) fn extent(&self) -> (f64, usize) {
        let units = self.pages.iter().map(Page::units).fold(0.0, f64::max);
        let rows = self.pages.iter().map(|page| page.rows.len()).max();

        (units, rows.unwrap_or(1))
    }

    /// Returns the layout as the `layout` property gives it: `us_english` or `numeric_keypad`
    /// for those, otherwise the text it was read from.
    ///
    /// # Returns
    ///
    /// The text.
    pub(crate) fn property_text(&self) -> &str {
        match self.source.as_str() {
            US_ENGLISH => "us_english",
            NUMERIC_KEYPAD => "numeric_keypad",
            text => text,
        }
    }

    /// Reads the `layout` property: `us_english`, `numeric_keypad`, or a layout's text.
    ///
    /// # Arguments
    ///
    /// * `text` - The property's value.
    ///
    /// # Returns
    ///
    /// The layout.
    ///
    /// # Errors
    ///
    /// As [`KeyboardLayout::parse`].
    pub(crate) fn from_property(text: &str) -> Result<Self> {
        match text.trim() {
            "us_english" => Ok(Self::us_english()),
            "numeric_keypad" => Ok(Self::numeric_keypad()),
            _ => Self::parse(text),
        }
    }
}

/// Returns a page's name from a `[name]` line.
///
/// # Arguments
///
/// * `line` - The trimmed line.
///
/// # Returns
///
/// The name, or `None` when the line is a row.
fn page_name(line: &str) -> Option<&str> {
    let name = line.strip_prefix('[')?.strip_suffix(']')?;
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');

    valid.then_some(name)
}

/// Reads one key: a `{word}`, or text, either with `*width`.
///
/// # Arguments
///
/// * `word` - The key as written.
///
/// # Returns
///
/// The key.
///
/// # Errors
///
/// A message when the `{word}` is not a key or the width is out of range.
fn parse_key(word: &str) -> std::result::Result<LayoutKey, String> {
    if word.len() > 2
        && let Some(inner) = word.strip_prefix('{').and_then(|w| w.strip_suffix('}'))
    {
        let (name, width) = match inner.split_once('*') {
            Some((name, width)) => (name, parse_width(width)?),
            None => (inner, 1.0),
        };
        let kind = match name {
            "shift" => KeyKind::Shift,
            "symbols" => KeyKind::Symbols,
            "backspace" => KeyKind::Backspace,
            "return" => KeyKind::Return,
            "space" => KeyKind::Space,
            "tab" => KeyKind::Tab,
            "gap" => KeyKind::Gap,
            _ => return Err(format!("\"{{{name}}}\" is not a key")),
        };

        return Ok(LayoutKey { kind, width });
    }

    // `0*2` is a wide 0; a `*` with nothing before it, or no number after it, is typed.
    if let Some((text, width)) = word.rsplit_once('*')
        && !text.is_empty()
        && width.parse::<f64>().is_ok()
    {
        return Ok(LayoutKey {
            kind: KeyKind::Text(text.to_string()),
            width: parse_width(width)?,
        });
    }

    Ok(LayoutKey {
        kind: KeyKind::Text(word.to_string()),
        width: 1.0,
    })
}

/// Reads a key's width.
///
/// # Arguments
///
/// * `text` - The number after `*`.
///
/// # Returns
///
/// The width, in key widths.
///
/// # Errors
///
/// A message when it is not a number from 0.25 to 20.
fn parse_width(text: &str) -> std::result::Result<f64, String> {
    match text.parse::<f64>() {
        Ok(width) if WIDTHS.contains(&width) => Ok(width),
        _ => Err(format!("\"{text}\" is not a width from 0.25 to 20")),
    }
}

/// Builds the error for a line of a layout.
///
/// # Arguments
///
/// * `line` - The line, counted from 1.
/// * `message` - What is wrong.
///
/// # Returns
///
/// The error.
fn invalid(line: usize, message: impl std::fmt::Display) -> Error {
    Error::property("layout", format!("line {line}: {message}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_layouts_have_rows_of_the_same_width() {
        for layout in [
            KeyboardLayout::us_english(),
            KeyboardLayout::numeric_keypad(),
        ] {
            for page in &layout.pages {
                for row in &page.rows {
                    assert_eq!(row_units(row), page.units(), "{}", page.name);
                }
            }
        }

        assert_eq!(
            KeyboardLayout::us_english().page_names(),
            ["letters", "shift", "symbols"]
        );
        assert_eq!(KeyboardLayout::us_english().extent(), (11.5, 4));
        assert_eq!(KeyboardLayout::numeric_keypad().extent(), (4.0, 4));
    }

    #[test]
    fn keys_are_text_special_keys_or_gaps_with_widths() {
        let key = |word| parse_key(word).unwrap();

        assert_eq!(key("q").kind, KeyKind::Text("q".into()));
        assert_eq!(key(".com").kind, KeyKind::Text(".com".into()));
        assert_eq!(
            (key("0*2").kind, key("0*2").width),
            (KeyKind::Text("0".into()), 2.0)
        );
        assert_eq!(key("*").kind, KeyKind::Text("*".into()));
        assert_eq!(key("**").kind, KeyKind::Text("**".into()));
        assert_eq!(key("{").kind, KeyKind::Text("{".into()));
        assert_eq!(key("{}").kind, KeyKind::Text("{}".into()));
        assert_eq!(
            (key("{space*7}").kind, key("{space*7}").width),
            (KeyKind::Space, 7.0)
        );
        assert_eq!(key("{gap}").width, 1.0);
        assert!(parse_key("{caps}").is_err());
        assert!(parse_key("{gap*0}").is_err());
        assert!(parse_key("{gap*wide}").is_err());
        assert!(parse_key("a*21").is_err());
    }

    #[test]
    fn a_layout_must_have_pages_with_keys_and_the_pages_its_keys_show() {
        let error = |text| KeyboardLayout::parse(text).unwrap_err().to_string();

        assert!(error("").contains("no pages"));
        assert!(error("a b\n").contains("line 1"));
        assert!(error("[a]\n[a]\n").contains("named twice"));
        assert!(error("[a]\n{gap}\n").contains("no keys"));
        assert!(error("[a]\nx {symbols}\n").contains("\"symbols\""));
        assert!(error("[a]\n\nx {caps}\n").contains("line 3"));
        assert!(KeyboardLayout::parse("[a]\nx {shift}\n[shift]\nX {shift}\n").is_ok());
    }

    #[test]
    fn the_property_names_the_built_in_layouts_and_gives_others_as_text() {
        let custom = "[digits]\n1 2\n";

        assert_eq!(KeyboardLayout::us_english().property_text(), "us_english");
        assert_eq!(
            KeyboardLayout::from_property("numeric_keypad").unwrap(),
            KeyboardLayout::numeric_keypad()
        );
        assert_eq!(
            KeyboardLayout::from_property(custom)
                .unwrap()
                .property_text(),
            custom
        );
    }
}
