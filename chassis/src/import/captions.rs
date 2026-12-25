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

//! # The captions of imported widgets
//!
//! What the readers of older tools share about text: how its bytes are decoded, how an access key
//! is marked, and the room it needs.  Pushrod's text is larger than theirs, so a widget that was
//! just large enough for its text is made larger: [`fit_height`] and [`widen`].

use super::model::{ImportedValue, ImportedWidget};

/// Decodes text: UTF-8 when it is that, else Windows-1252, which the older tools
/// wrote on Western systems.
///
/// # Arguments
///
/// * `bytes` - The text's bytes.
///
/// # Returns
///
/// The text.
pub(super) fn decode(bytes: &[u8]) -> String {
    /// The characters of bytes `80` to `9F`; the five unused ones stay control characters.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];

    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes
            .iter()
            .map(|b| match b {
                0x80..=0x9F => HIGH[usize::from(*b) - 0x80],
                b => char::from(*b),
            })
            .collect(),
    }
}

/// Turns the access key of a caption, the letter after a `&`, into Pushrod's `_`.
///
/// # Arguments
///
/// * `caption` - The caption.
///
/// # Returns
///
/// The caption for a widget that shows access keys, and whether it has one.
pub(super) fn access_key(caption: &str) -> (String, bool) {
    let mut out = String::new();
    let mut found = false;
    let mut chars = caption.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '_' => out.push_str("__"),
            '&' if chars.peek() == Some(&'&') => {
                chars.next();
                out.push('&');
            }
            '&' if !found && chars.peek().is_some_and(|c| c.is_alphanumeric()) => {
                found = true;
                out.push('_');
            }
            '&' => {}
            c => out.push(c),
        }
    }

    (out, found)
}

/// Estimates the width of a text in Pushrod's default font.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The width in pixels, a little more than it takes.
pub(super) fn text_width(text: &str) -> i64 {
    let tenths: i64 = text
        .chars()
        .map(|c| match c {
            ' ' | 'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => 40,
            'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' | '"' => 55,
            'm' | 'M' | 'W' | '@' | '%' => 130,
            'w' => 110,
            c if c.is_ascii_uppercase() => 95,
            c if c.is_ascii() => 80,
            _ => 100,
        })
        .sum();

    (tenths + 9) / 10
}

/// Makes a widget high enough for its line of text.  The middle of the text stays where it was.
///
/// # Arguments
///
/// * `name` - The widget's name.
/// * `top` - Its top edge, in pixels.
/// * `height` - Its height, in pixels; `0` when it has none, which stays.
/// * `least` - The height its text needs.
///
/// # Returns
///
/// What changed; `None` when it was high enough.
pub(super) fn fit_height(
    name: &str,
    top: &mut f64,
    height: &mut f64,
    least: f64,
) -> Option<String> {
    if *height <= 0.0 || *height >= least {
        return None;
    }

    let change = format!(
        "{name}: its height of {} is now {least}, which its text needs",
        height.round()
    );

    *top -= ((least - *height) / 2.0).floor();
    *height = least;
    Some(change)
}

/// Gives texts that are longer than their widget the free space to its right.
///
/// # Arguments
///
/// * `widgets` - The widgets of one form or container.
/// * `width` - The width of what holds them, in pixels.
/// * `beside` - Returns the pixels a widget needs beside its text; `None` for one that is not
///   widened.
///
/// # Returns
///
/// What changed, one sentence each.
pub(super) fn widen(
    widgets: &mut [ImportedWidget],
    width: i64,
    beside: &dyn Fn(&ImportedWidget) -> Option<i64>,
) -> Vec<String> {
    let mut changes = Vec::new();

    for at in 0..widgets.len() {
        let widget = &widgets[at];
        let Some(beside) = beside(widget) else {
            continue;
        };
        let Some(text) = widget.properties.iter().find_map(|p| match &p.value {
            ImportedValue::Text(text) if p.name.eq_ignore_ascii_case("Caption") => Some(text),
            _ => None,
        }) else {
            continue;
        };
        let needed = text_width(text) + beside;
        let (old, right) = (widget.width, widget.x + widget.width);

        // A check box with room for only its box has a caption nobody was to see.
        if old <= 0 || needed <= old || old < beside {
            continue;
        }

        let limit = widgets
            .iter()
            .filter(|w| {
                w.x > widget.x && w.y < widget.y + widget.height && w.y + w.height > widget.y
            })
            .map(|w| w.x)
            .fold(width, i64::min)
            .max(right);
        let new = needed.min(limit - widget.x);
        let name = widget.name.clone();

        if new > old {
            changes.push(format!(
                "{name}: its width of {old} is now {new}, which its text needs"
            ));
            widgets[at].width = new;
        }

        if new < needed {
            changes.push(format!(
                "{name}: its text may be cut off, since it is one line here and there is no \
                 room beside it"
            ));
        }
    }

    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_keys_become_pushrods() {
        assert_eq!(access_key("E&xit"), ("E_xit".to_string(), true));
        assert_eq!(access_key("A && B_c"), ("A & B__c".to_string(), false));
        assert_eq!(access_key("&& &x&y&"), ("& _xy".to_string(), true));
    }

    #[test]
    fn text_that_is_not_utf_8_is_windows_1252() {
        assert_eq!(decode(b"Caf\xE9 \x80 \x93x\x94"), "Café € “x”");
        assert_eq!(decode("Café".as_bytes()), "Café");
    }

    #[test]
    fn text_widths_are_whole_pixels() {
        assert_eq!(text_width(""), 0);
        assert_eq!(text_width("il"), 8);
        assert_eq!(text_width("Wait"), 31);
    }
}
