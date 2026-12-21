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

//! The Text Field page: labeled, editable fields.  The password field shows that word movement,
//! word deletion and double click treat hidden text as one word; reveal it with the eye to get
//! the word stops back.  The property panel has its `masked_word_stops` and `masked_copy`
//! settings.  A PIN field keeps the input method on (`masked_input_method`); the password turns
//! it off, the default.  The editing keys come from the key bindings: every field has a
//! `key_bindings` property (`application`, `pc` or `mac`) in the property panel, and the Shortcuts
//! field binds F2 to Select All for itself only.  The last fields are for pasting: a paste is one
//! edit (one `TextChanged`, one undo step), checked as a whole by a mask or a length limit.  On
//! X11 and Wayland, select `Anytown` in the City field and middle-click in the Name field: the
//! primary selection pastes there, and the password field never offers its text.  The Clusters
//! field holds characters made of several code points (an accent written as a combining mark, a
//! family emoji, a flag, a Hangul syllable written as jamo): the caret steps over each whole,
//! Backspace and Delete remove each whole, and `max_length(12)` counts them as one each.  Right-click
//! a field (or press the Menu key, or Shift+F10) for its context menu: Cut, Copy, Paste, Delete and
//! Select All, with the shortcuts of the key bindings.  In the password, Cut and Copy are off while
//! it is hidden; the `context_menu` setting in the property panel turns the menu off.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::input::{Key, Modifiers};
use pushrod::text::EditCommand;
use pushrod::widget::WidgetId;
use pushrod_widgets::text_field::{Accessory, MaskedInputMethod, TextField};

/// Text Field: fictional contact fields, a password with the input method off, a PIN with it
/// kept on, and a field with a key binding of its own.
pub struct TextFieldPage;

impl Page for TextFieldPage {
    fn name(&self) -> &'static str {
        "Text Field"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.text_field"]
    }

    fn group(&self) -> Group {
        Group::Forms
    }

    fn description(&self) -> &'static str {
        "A single-line field for typing text. Right-click for Cut, Copy, Paste, Delete and Select All. A paste is one edit: one TextChanged, one undo step. On X11 and Wayland, select to copy and middle-click to paste."
    }

    fn browser_note(&self) -> Option<&'static str> {
        Some(crate::web::CLIPBOARD)
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 440));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Type, or right-click a field for its menu; try Caps Lock in the password",
        );

        let cache = ui.widgets();

        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 40)
                    .size(300, 26)
                    .with_label("Name")
                    .with_text("Jane Doe"),
            ),
        );
        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 74)
                    .size(300, 26)
                    .with_label("City")
                    .with_text("Anytown"),
            ),
        );
        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 108)
                    .size(300, 26)
                    .with_label("Password")
                    .password()
                    .with_trailing(Accessory::RevealPassword)
                    .with_text("my sample-pass"),
            ),
        );
        // A password that keeps the input method, for passwords that need one.
        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 168)
                    .size(300, 26)
                    .with_label("PIN")
                    .password()
                    .masked_input_method(MaskedInputMethod::On)
                    .with_text("0000"),
            ),
        );

        // A field with a binding of its own: F2 selects all here, and nowhere else.
        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 232)
                    .size(300, 26)
                    .with_label("Shortcuts")
                    .bind_key(Key::F(2), Modifiers::empty(), EditCommand::SelectAll)
                    .with_text("Press F2 to select all"),
            ),
        );

        label(
            ui,
            root,
            10,
            142,
            500,
            "Hidden password: Ctrl+arrows and double-click act on all of it",
        );
        label(
            ui,
            root,
            10,
            204,
            500,
            "Keys follow key_bindings in the property panel (pc or mac)",
        );

        label(
            ui,
            root,
            10,
            264,
            500,
            "Paste here (Ctrl+V), then undo (Ctrl+Z): a paste is one edit",
        );

        let cache = ui.widgets();

        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 288)
                    .size(300, 26)
                    .with_label("Ship to:"),
            ),
        );
        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 318)
                    .size(200, 26)
                    .with_label("Date:")
                    .with_mask("99/99/9999"),
            ),
        );
        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 348)
                    .size(200, 26)
                    .with_label("ZIP:")
                    .max_length(5),
            ),
        );

        label(
            ui,
            root,
            10,
            380,
            500,
            "Left, Right and Backspace step over each character whole",
        );

        // Characters of several code points each: e + combining acute, a family emoji (man, ZWJ,
        // woman, ZWJ, girl), a flag (two regional indicators), and a Hangul syllable as jamo.
        let cache = ui.widgets();

        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 404)
                    .size(300, 26)
                    .with_label("Clusters")
                    .max_length(12)
                    .with_text(
                        "Caf\u{65}\u{301} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{1F1EF}\u{1F1F5} \u{1100}\u{1161}",
                    ),
            ),
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("text_field.rs")
    }
}
