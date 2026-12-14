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

//! Property tests for text editing (#461): random sequences of typing, pasting, deleting, moving,
//! clicking, and selecting on random Unicode text, with and without a mask, a maximum length, and
//! the password setting.  After every step:
//!
//! * the caret and both ends of the selection are in range and on a cluster boundary;
//! * the text satisfies the mask (or validator) and the maximum length, and holds no control
//!   characters;
//! * nothing panics.
//!
//! Input goes through the `WidgetCache` and painting to a `RecordingPainter`, so no window is
//! opened.  The case count is fixed, so the tests take the same time on every run.

use proptest::prelude::*;
use proptest::test_runner::Config;
use pushrod::backend::headless::RecordingPainter;
use pushrod::cache::WidgetCache;
use pushrod::geometry::point;
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::text::KeyBindings;
use pushrod::text::boundaries::{cluster_count, is_boundary};
use pushrod::widget::Widget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::text_field::validate::{IntegerValidator, Mask, Validator, Validity};

/// The number of random cases each property runs.
const CASES: u32 = 256;

/// Pieces random text is built from: plain letters, digits and punctuation, and the clusters of
/// the grapheme tests (a combining accent, a ZWJ family, a flag, Hangul jamo), plus lone combining
/// marks, joiners, regional indicators, and control characters.
const PIECES: [&str; 22] = [
    "a",
    "Z",
    "7",
    "0",
    "/",
    "-",
    " ",
    ".",
    "e\u{301}",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "\u{1F1EF}\u{1F1F5}",
    "\u{1100}\u{1161}\u{11A8}",
    "\u{301}",
    "\u{200D}",
    "\u{1F1EF}",
    "\u{E9}",
    "\u{6F22}",
    "\n",
    "\t",
    "\r\n",
    "\u{7}",
    "\u{FE0F}",
];

/// Mask templates the field may use: a date, a code, any characters, and a phone number.
const MASKS: [&str; 4] = ["99/99/9999", "AAA-999", "XXXX", "(999) 999-9999"];

/// One editing step.
#[derive(Debug, Clone)]
enum Step {
    /// Typed text, as a keyboard or an input method commit sends it.
    Type(String),
    /// A clipboard paste (Ctrl+V answered with this text).
    Paste(String),
    /// An editing key with modifiers (arrows, Home, End, Backspace, Delete).
    Press(Key, Modifiers),
    /// Ctrl+A.
    SelectAll,
    /// Ctrl+X.
    Cut,
    /// A click at an x position inside the field, with a click count of 1 to 3.
    Click(i32, u8),
    /// A drag from one x position to another.
    Drag(i32, i32),
}

/// How the field is set up.
#[derive(Debug, Clone)]
struct Setup {
    /// The mask template, if any.
    mask: Option<&'static str>,
    /// Whether the field (without a mask) has an integer validator from -500 to 500.
    validator: bool,
    /// The maximum length in clusters, if any.  A mask's length is its own, so a masked field
    /// ignores it.
    max_length: Option<usize>,
    /// Whether the field is a password field.
    password: bool,
    /// The starting text (only used without a mask, since `with_text` skips the mask).
    initial: String,
}

/// Random text built from [`PIECES`] and any `char`.
fn text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        4 => proptest::sample::select(&PIECES[..]).prop_map(str::to_string),
        1 => any::<char>().prop_map(|c| c.to_string()),
    ];

    proptest::collection::vec(piece, 0..6).prop_map(|parts| parts.concat())
}

/// A random editing step.
fn step() -> impl Strategy<Value = Step> {
    let keys = proptest::sample::select(vec![
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::Backspace,
        Key::Delete,
    ]);
    let modifiers = proptest::sample::select(vec![
        Modifiers::empty(),
        Modifiers::SHIFT,
        Modifiers::CTRL,
        Modifiers::CTRL | Modifiers::SHIFT,
    ]);

    prop_oneof![
        4 => text().prop_map(Step::Type),
        2 => text().prop_map(Step::Paste),
        6 => (keys, modifiers).prop_map(|(k, m)| Step::Press(k, m)),
        1 => Just(Step::SelectAll),
        1 => Just(Step::Cut),
        2 => (0..330i32, 1..=3u8).prop_map(|(x, n)| Step::Click(x, n)),
        1 => (0..330i32, 0..330i32).prop_map(|(a, b)| Step::Drag(a, b)),
    ]
}

/// A random field setup.
fn setup() -> impl Strategy<Value = Setup> {
    (
        proptest::option::of(proptest::sample::select(&MASKS[..])),
        any::<bool>(),
        proptest::option::of(0..8usize),
        any::<bool>(),
        text(),
    )
        .prop_map(|(mask, validator, max_length, password, initial)| Setup {
            mask,
            validator: validator && mask.is_none(),
            max_length,
            password,
            initial,
        })
}

/// Builds the field a setup describes.
fn build(setup: &Setup) -> TextField {
    let mut field = TextField::new().size(300, 26);

    if let Some(limit) = setup.max_length {
        field = field.max_length(limit);
    }
    if setup.password {
        field = field.password();
    }
    if setup.validator {
        // `with_text` skips the validator, so a validated field starts empty.
        return field.with_validator(validator());
    }
    match setup.mask {
        Some(template) => field.with_mask(template),
        None => field.with_text(&setup.initial),
    }
}

/// The validator a validated field uses.
fn validator() -> IntegerValidator {
    IntegerValidator::new(-500, 500)
}

/// A field in a cache, at window position (10, 10) under a root panel, painted once and focused
/// by a click.
fn focused(field: TextField) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let id = cache.add_child(0, Box::new(field.at(10, 10)));

    repaint(&cache, id);
    cache.handle_event(mouse(true, 12, 1));
    cache.handle_event(mouse(false, 12, 1));
    (cache, id)
}

/// Paints the field, so a click maps to a character.
fn repaint(cache: &WidgetCache, id: u32) {
    let mut painter = RecordingPainter::default();

    get(cache, id).paint(&mut painter);
}

/// Returns the field.
fn get(cache: &WidgetCache, id: u32) -> &TextField {
    cache.get_as::<TextField>(id).expect("the field")
}

/// A left button press or release at window position (x, 20).
fn mouse(down: bool, x: i32, clicks: u8) -> InputEvent {
    let position = point(x, 20);
    let button = MouseButton::Left;

    if down {
        InputEvent::MouseDown {
            position,
            button,
            clicks,
        }
    } else {
        InputEvent::MouseUp {
            position,
            button,
            clicks,
        }
    }
}

/// A key press.
fn press(key: Key, modifiers: Modifiers) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    }
}

/// Runs one step through the cache, then paints.
fn apply(cache: &mut WidgetCache, id: u32, step: &Step) {
    match step {
        Step::Type(text) => {
            cache.handle_event(InputEvent::Text(text.clone()));
        }
        Step::Paste(text) => {
            cache.handle_event(press(Key::Char('v'), Modifiers::CTRL));
            cache.deliver_paste(id, text.clone());
        }
        Step::Press(key, modifiers) => {
            cache.handle_event(press(*key, *modifiers));
        }
        Step::SelectAll => {
            cache.handle_event(press(Key::Char('a'), Modifiers::CTRL));
        }
        Step::Cut => {
            cache.handle_event(press(Key::Char('x'), Modifiers::CTRL));
        }
        Step::Click(x, clicks) => {
            cache.handle_event(mouse(true, *x, *clicks));
            cache.handle_event(mouse(false, *x, *clicks));
        }
        Step::Drag(from, to) => {
            cache.handle_event(mouse(true, *from, 1));
            cache.handle_event(InputEvent::MouseMove {
                position: point(*to, 20),
            });
            cache.handle_event(mouse(false, *to, 1));
        }
    }
    repaint(cache, id);
}

/// Checks every invariant of the field after a step.
///
/// # Returns
///
/// A test-case error naming the broken invariant.
fn check(field: &TextField, setup: &Setup) -> Result<(), TestCaseError> {
    let chars: Vec<char> = field.text().chars().collect();
    let caret = field.caret();
    let selected: Vec<char> = field.selected_text().chars().collect();

    prop_assert!(caret <= chars.len(), "caret {caret} past {}", chars.len());
    prop_assert!(is_boundary(&chars, caret), "caret {caret} inside a cluster");

    // The anchor is on the side of the caret the accessibility selection says, the selected
    // text's length away.  A password field reports cluster positions, so compare in clusters.
    let selection = field
        .accessibility()
        .selection
        .expect("a text field reports its selection");
    let shown = |at: usize| {
        if setup.password {
            cluster_count(&chars[..at])
        } else {
            at
        }
    };

    prop_assert_eq!(selection.caret, shown(caret));

    let anchor = if selection.anchor < selection.caret {
        caret.checked_sub(selected.len())
    } else {
        Some(caret + selected.len())
    };
    let anchor = anchor.filter(|&a| a <= chars.len());

    prop_assert!(anchor.is_some(), "the selection runs past the text");

    let anchor = anchor.unwrap_or(caret);
    let (from, to) = (anchor.min(caret), anchor.max(caret));

    prop_assert_eq!(selection.anchor, shown(anchor));
    prop_assert_eq!(&chars[from..to], &selected[..]);
    prop_assert!(
        is_boundary(&chars, anchor),
        "anchor {anchor} inside a cluster"
    );

    prop_assert!(
        !chars.iter().any(|c| c.is_control()),
        "control character in {chars:?}"
    );
    if let Some(limit) = setup.max_length.filter(|_| setup.mask.is_none()) {
        prop_assert!(
            cluster_count(&chars) <= limit,
            "{} clusters, limit {limit}",
            cluster_count(&chars)
        );
    }
    if let Some(template) = setup.mask {
        let text = field.text();

        prop_assert_ne!(
            Mask::new(template).validate(&text),
            Validity::Invalid,
            "{:?} does not fit {:?}",
            text,
            template
        );
    }
    if setup.validator {
        prop_assert_ne!(validator().validate(&field.text()), Validity::Invalid);
    }
    Ok(())
}

proptest! {
    #![proptest_config(Config {
        cases: CASES,
        failure_persistence: None,
        ..Config::default()
    })]

    /// Random edits keep the caret, the selection, the mask, and the length valid.
    #[test]
    fn random_edits_keep_the_field_valid(
        setup in setup(),
        steps in proptest::collection::vec(step(), 1..40),
    ) {
        let (mut cache, id) = focused(build(&setup));

        check(get(&cache, id), &setup)?;
        for step in &steps {
            apply(&mut cache, id, step);
            check(get(&cache, id), &setup)?;
        }
    }

    /// `set_text` with any text leaves the caret at the end, on a boundary, within the limit.
    #[test]
    fn set_text_keeps_the_caret_on_a_boundary(
        text in text(),
        limit in proptest::option::of(0..8usize),
    ) {
        let mut field = TextField::new();

        if let Some(limit) = limit {
            field = field.max_length(limit);
        }
        field.set_text(&text);

        let chars: Vec<char> = field.text().chars().collect();

        prop_assert_eq!(field.caret(), chars.len());
        prop_assert!(is_boundary(&chars, field.caret()));
        if let Some(limit) = limit {
            prop_assert!(cluster_count(&chars) <= limit);
        }
    }
}
