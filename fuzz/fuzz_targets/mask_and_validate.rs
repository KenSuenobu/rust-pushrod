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

//! `mask_and_validate`: a random mask template and random input through the mask and validator
//! code, then typed and pasted into text fields that use them.
//!
//! * `Mask`: every character typed with `append` keeps the text a valid start of the template,
//!   and `trim` keeps it one.
//! * `IntegerValidator` and `NumberValidator`: any text and any bounds are judged without a
//!   panic.
//! * `TextField`: after each edit the text is never `Invalid`, and the caret is in range and on
//!   a cluster boundary.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pushrod::cache::WidgetCache;
use pushrod::geometry::point;
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::text::KeyBindings;
use pushrod::text::boundaries::is_boundary;
use pushrod::widget::Widget;
use pushrod_fuzz::MaskCase;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::text_field::validate::{
    IntegerValidator, Mask, NumberValidator, Validator, Validity,
};

/// The most characters typed one at a time per field, so one input cannot run for long.
const MAX_TYPED: usize = 64;

/// The most characters of template and of input used, so one input cannot run for long.
const MAX_CHARS: usize = 1024;

/// Checks a field's invariants: never `Invalid`, caret in range and on a cluster boundary.
fn check(cache: &WidgetCache, id: u32) {
    let field = cache.get_as::<TextField>(id).expect("the field");
    let chars: Vec<char> = field.text().chars().collect();

    assert_ne!(
        field.validity(),
        Validity::Invalid,
        "an edit made the text invalid"
    );
    assert!(field.caret() <= chars.len(), "the caret is past the end");
    assert!(
        is_boundary(&chars, field.caret()),
        "the caret is inside a cluster"
    );
}

/// Sends one input event, paints (so clicks map to characters), and checks the field.
fn send(cache: &mut WidgetCache, id: u32, event: InputEvent) {
    cache.handle_event(event);
    paint(cache, id);
    check(cache, id);
}

/// Paints the field to a headless painter.
fn paint(cache: &WidgetCache, id: u32) {
    let mut painter = pushrod::backend::headless::RecordingPainter::default();

    cache
        .get_as::<TextField>(id)
        .expect("the field")
        .paint(&mut painter);
}

/// Types `input` into `field`, one character at a time, then pastes it whole, deletes some of
/// it, and selects all and pastes again.
fn drive(field: TextField, input: &str) {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let id = cache.add_child(0, Box::new(field.at(10, 10).size(300, 26)));
    let click = |down: bool| {
        let position = point(12, 20);
        let button = MouseButton::Left;

        if down {
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            }
        }
    };
    let key = |key: Key, modifiers: Modifiers| InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    };

    paint(&cache, id);
    send(&mut cache, id, click(true));
    send(&mut cache, id, click(false));

    for c in input.chars().take(MAX_TYPED) {
        send(&mut cache, id, InputEvent::Text(c.to_string()));
    }

    send(&mut cache, id, key(Key::Left, Modifiers::SHIFT));
    cache.handle_event(key(Key::Char('v'), Modifiers::CTRL));
    cache.deliver_paste(id, input.to_string());
    check(&cache, id);

    for k in [Key::Backspace, Key::Home, Key::Delete, Key::End] {
        send(&mut cache, id, key(k, Modifiers::empty()));
    }

    send(&mut cache, id, key(Key::Char('a'), Modifiers::CTRL));
    cache.handle_event(key(Key::Char('v'), Modifiers::CTRL));
    cache.deliver_paste(id, input.to_string());
    check(&cache, id);
}

fuzz_target!(|data: &[u8]| {
    let mut case = MaskCase::decode(data);

    case.template = case.template.chars().take(MAX_CHARS).collect();
    case.input = case.input.chars().take(MAX_CHARS).collect();
    let mask = Mask::new(&case.template);
    let input: Vec<char> = case.input.chars().collect();

    // The mask alone.
    let _ = mask.validate(&case.input);
    let mut typed: Vec<char> = Vec::new();

    for &c in &input {
        if let Some(next) = mask.append(&typed, c) {
            let text: String = next.iter().collect();

            assert_ne!(
                mask.validate(&text),
                Validity::Invalid,
                "append made {text:?}"
            );
            typed = next;
        }
        let _ = mask.accepts(typed.len(), c);
        let _ = mask.literal_at(typed.len());
    }

    let trimmed: String = mask.trim(&typed).iter().collect();

    assert_ne!(
        mask.validate(&trimmed),
        Validity::Invalid,
        "trim made {trimmed:?}"
    );

    // The validators alone.
    let integer = IntegerValidator::new(case.integer.0, case.integer.1);
    let number = NumberValidator::new(case.number.0, case.number.1, case.decimals);
    let _ = integer.validate(&case.input);
    let _ = number.validate(&case.input);

    // The same rules inside text fields.
    drive(TextField::new().with_mask(&case.template), &case.input);
    drive(TextField::new().with_validator(integer), &case.input);
    drive(TextField::new().with_validator(number), &case.input);
});
