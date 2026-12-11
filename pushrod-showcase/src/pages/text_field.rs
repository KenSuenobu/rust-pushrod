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
//! it off, the default.  The last two fields show the key bindings: one uses the macOS keys on any
//! platform (Option+arrows by word, Cmd+arrows to the line ends, Ctrl+A to the start), and one
//! has Select All on F2 instead of Ctrl+A.  The `key_bindings` property switches a field between
//! the engine's bindings, `pc` and `mac`.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::input::{Key, Modifiers};
use pushrod::text::{EditCommand, KeyBindings};
use pushrod::widget::WidgetId;
use pushrod_widgets::text_field::{Accessory, MaskedInputMethod, TextField};

/// Text Field: fictional contact fields, a password with the input method off, and a PIN with it
/// kept on.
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
        "A single-line field for typing text."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 304));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Click a field and type; try Caps Lock in the password",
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

        label(
            ui,
            root,
            10,
            142,
            500,
            "Hidden password: Ctrl+arrows and double-click act on all of it",
        );

        let cache = ui.widgets();

        // The macOS bindings, whatever the platform.
        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 204)
                    .size(300, 26)
                    .with_label("Mac keys")
                    .key_bindings(KeyBindings::mac())
                    .with_text("one two three"),
            ),
        );
        // Select All moved from Ctrl+A to F2, for this field only.
        cache.add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 238)
                    .size(300, 26)
                    .with_label("F2 selects")
                    .rebind_key(EditCommand::SelectAll, Key::F(2), Modifiers::empty())
                    .with_text("one two three"),
            ),
        );

        label(
            ui,
            root,
            10,
            272,
            500,
            "Mac keys: Option+arrows by word, Cmd+arrows to the ends; F2 selects all in the last",
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("text_field.rs")
    }
}
