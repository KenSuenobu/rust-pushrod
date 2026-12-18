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

//! # The name prompt
//!
//! A small modal dialog that asks for a name: **Add** and **Rename** in the project drawer use
//! it.  It is built once, hidden, with the window, and opened as a modal dialog when needed.
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title     Text        "Rename string SAVE_FAILED"
//!    ├── field     TextField   the name
//!    ├── message   Text        why the name cannot be used; empty when it can
//!    ├── ok        Button      OK      (Return; disabled while the name cannot be used)
//!    └── cancel    Button      Cancel  (Escape)
//! ```
//!
//! The application checks the name as it is typed and calls [`set_message`]: a message shows
//! why the name is refused and disables **OK**, so the dialog only closes with a usable name or
//! with **Cancel**.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, Size};
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The dialog's width, in pixels.
pub const PROMPT_W: u32 = 380;

/// The dialog's height, in pixels.
pub const PROMPT_H: u32 = 150;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The width of the title, the field, and the message, in pixels.
const LINE_W: u32 = PROMPT_W - 2 * INSET as u32;

/// The size of the OK and Cancel buttons, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// The color of the message that says why a name is refused.
pub const MESSAGE_COLOR: Color = Color::RGB(160, 0, 0);

/// The IDs of the prompt's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamePromptIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The title.
    pub title: WidgetId,
    /// The name field.
    pub field: WidgetId,
    /// The message under the field.
    pub message: WidgetId,
    /// The OK button.
    pub ok: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
}

/// Sets or clears behavior flags on a widget.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The widget.
/// * `flags` - The flags to add.
pub(crate) fn add_behavior(cache: &mut WidgetCache, id: WidgetId, flags: Behavior) {
    if let Some(widget) = cache.get_mut(id) {
        let behavior = widget.behavior() | flags;

        widget.set_behavior(behavior);
    }
}

/// Builds the prompt, hidden, as a child of the window's root.  The caller marks it floating
/// so the window's layout leaves it where [`show`] puts it.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The prompt's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> NamePromptIds {
    let mut panel = Panel::new().size(PROMPT_W, PROMPT_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let mut title = Text::new("").at(INSET, 12).size(LINE_W, 20);

    title.set_color(Color::WHITE);

    let title = engine.add_child_widget(root, title);
    let field = engine.add_child_widget(root, TextField::new().at(INSET, 40).size(LINE_W, 26));
    let mut message = Text::new("")
        .at(INSET, 72)
        .size(LINE_W, 20)
        .font_color(MESSAGE_COLOR);

    message.set_color(Color::WHITE);

    let message = engine.add_child_widget(root, message);
    let ok_x = PROMPT_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8;
    let buttons_y = PROMPT_H as i32 - INSET - BUTTON.1 as i32;
    // OK is the default button: its face matches Cancel, and its ring reaches outside it.
    let ok_bounds = default_button_bounds(Rect::new(ok_x, buttons_y, BUTTON.0, BUTTON.1));
    let ok = engine.add_child_widget(
        root,
        Button::new("OK")
            .at(ok_bounds.x, ok_bounds.y)
            .size(ok_bounds.w, ok_bounds.h),
    );
    let cancel = engine.add_child_widget(
        root,
        Button::new("Cancel")
            .at(ok_x + BUTTON.0 as i32 + 8, buttons_y)
            .size(BUTTON.0, BUTTON.1),
    );

    add_behavior(
        engine.widgets(),
        ok,
        Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    NamePromptIds {
        root,
        title,
        field,
        message,
        ok,
        cancel,
    }
}

/// Fills the prompt and centers it in the window, ready to be opened as a modal dialog.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The prompt's widgets.
/// * `window` - The window's size.
/// * `title` - The title, such as `Add string`.
/// * `text` - The name the field starts with.
pub fn show(cache: &mut WidgetCache, ids: &NamePromptIds, window: Size, title: &str, text: &str) {
    if let Some(root) = cache.get_mut(ids.root) {
        root.set_origin(pushrod::geometry::point(
            (window.w.saturating_sub(PROMPT_W) / 2) as i32,
            (window.h.saturating_sub(PROMPT_H) / 3) as i32,
        ));
    }

    if let Some(label) = cache.get_as_mut::<Text>(ids.title) {
        label.set_text(title.to_string());
    }

    if let Some(field) = cache.get_as_mut::<TextField>(ids.field) {
        field.set_text(text);
    }

    set_message(cache, ids, None);
}

/// Shows why the name cannot be used, or clears the message; **OK** is enabled only without a
/// message.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The prompt's widgets.
/// * `message` - Why the name is refused; `None` when it can be used.
pub fn set_message(cache: &mut WidgetCache, ids: &NamePromptIds, message: Option<&str>) {
    if let Some(label) = cache.get_as_mut::<Text>(ids.message) {
        label.set_text(message.unwrap_or_default().to_string());
    }

    if let Some(ok) = cache.get_mut(ids.ok) {
        ok.set_enabled(message.is_none());
    }
}

/// Returns the name typed.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The prompt's widgets.
///
/// # Returns
///
/// The field's text, without surrounding spaces.
pub fn text(cache: &WidgetCache, ids: &NamePromptIds) -> String {
    cache
        .get_as::<TextField>(ids.field)
        .map(|field| field.text().trim().to_string())
        .unwrap_or_default()
}
