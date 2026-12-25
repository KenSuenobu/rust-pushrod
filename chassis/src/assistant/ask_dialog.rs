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

//! # The question before a protection is lowered
//!
//! Choosing less protection asks first: a small modal dialog says in plain words what becomes
//! possible.  **Cancel** is the default, so Return and Escape both keep things as they are.  It
//! is built once, hidden, with the window, and each [`Question`] fills it:
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── icon      BoxedLabel  !
//!    ├── title     Text        "Turn off review?"
//!    ├── message   Text        what becomes possible, on up to four lines
//!    ├── cancel    Button      Cancel    (Return or Escape)
//!    └── go_on     Button      the question's own word, such as "Turn Off"
//! ```
//!
//! It is not an [`Alert`](pushrod_widgets::alert::Alert) because an alert has room for two short
//! lines, and what becomes possible must never be cut off.

use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point};
use pushrod::paint::{TextJustify, Wrap};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::alert::{ALERT_COLOR, MESSAGE_COLOR};
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::separator::Separator;
use pushrod_widgets::text::Text;

use super::settings::Question;
use crate::app::{self, ChassisState};
use crate::name_prompt::add_behavior;

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 470;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 190;

/// The height of the title strip, in pixels.
const TITLE_H: u32 = 25;

/// Where the title and the message begin, in pixels.
const TEXT_X: i32 = 64;

/// The size of each button, in pixels.
const BUTTON: (u32, u32) = (90, 26);

/// The top of the buttons, in pixels.
const BUTTONS_Y: i32 = 146;

/// The warning icon's fill.
const ICON_COLOR: Color = Color::RGB(255, 204, 0);

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AskDialogIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The question.
    pub title: WidgetId,
    /// What becomes possible.
    pub message: WidgetId,
    /// The **Cancel** button, the default.
    pub cancel: WidgetId,
    /// The button that goes on.
    pub go_on: WidgetId,
}

/// Builds the dialog, hidden, as a child of the window's root.  The caller marks it floating so
/// the window's layout leaves it where `open` puts it, and builds it after the dialogs it can
/// ask over.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The dialog's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> AskDialogIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(ALERT_COLOR);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let mut strip = Text::new(app::TITLE)
        .justify(TextJustify::Center)
        .at(1, 1)
        .size(DIALOG_W - 2, TITLE_H - 1);

    strip.set_color(Color::WHITE);
    engine.add_child_widget(root, strip);
    engine.add_child_widget(
        root,
        Separator::horizontal(DIALOG_W)
            .at(0, TITLE_H as i32)
            .line_color(Color::BLACK),
    );

    let mut icon = BoxedLabel::new("!")
        .triangle()
        .font(Font::default().with_size(17))
        .border_color(Color::BLACK)
        .at(17, 42)
        .size(32, 32);

    icon.set_color(ICON_COLOR);
    engine.add_child_widget(root, icon);

    let text_w = DIALOG_W - TEXT_X as u32 - 16;
    let mut title = Text::new("")
        .font(Font::default().with_size(16))
        .at(TEXT_X, 40)
        .size(text_w, 22);
    let mut message = Text::new("")
        .font_color(MESSAGE_COLOR)
        .at(TEXT_X, 66)
        .size(text_w, 78);

    title.set_color(ALERT_COLOR);
    message.set_color(ALERT_COLOR);
    message.set_wrap(Wrap::Word);

    let title = engine.add_child_widget(root, title);
    let message = engine.add_child_widget(root, message);
    let right = DIALOG_W as i32 - 12 - BUTTON.0 as i32;
    // Cancel is the default button: its ring reaches outside its face.
    let ring = default_button_bounds(Rect::new(
        right - 10 - BUTTON.0 as i32,
        BUTTONS_Y,
        BUTTON.0,
        BUTTON.1,
    ));
    let cancel = engine.add_child_widget(
        root,
        Button::new("Cancel")
            .at(ring.x, ring.y)
            .size(ring.w, ring.h),
    );
    let go_on = engine.add_child_widget(
        root,
        Button::new("")
            .at(right, BUTTONS_Y)
            .size(BUTTON.0, BUTTON.1),
    );

    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::DEFAULT_ACTION | Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(engine.widgets(), go_on, Behavior::DISMISSES_DIALOG);

    AskDialogIds {
        root,
        title,
        message,
        cancel,
        go_on,
    }
}

/// Asks the person before something that lowers their protection.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `question` - What the dialog says.
/// * `then` - Runs once with `true` when the person chose to go on, or `false` for **Cancel**.
pub(crate) fn open<F>(state: &ChassisState, ui: &mut Ui<ChassisState>, question: Question, then: F)
where
    F: FnOnce(&mut ChassisState, &mut Ui<ChassisState>, bool) + 'static,
{
    let ids = state.ids.assistant_ask;
    let cache = ui.widgets();
    let window = cache
        .get(ROOT_WIDGET_ID)
        .map_or_else(app::window_size, |root| root.get_size());

    if let Some(root) = cache.get_mut(ids.root) {
        root.set_origin(point(
            (window.w.saturating_sub(DIALOG_W) / 2) as i32,
            (window.h.saturating_sub(DIALOG_H) / 2) as i32,
        ));
    }

    for (id, text) in [(ids.title, question.title), (ids.message, question.message)] {
        if let Some(label) = cache.get_as_mut::<Text>(id) {
            label.set_text(text.to_string());
        }
    }

    if let Some(button) = cache.get_as_mut::<Button>(ids.go_on) {
        button.set_text(question.button.to_string());
    }

    let _ = ui.open_modal(ids.root, move |state: &mut ChassisState, ui, by| {
        then(state, ui, by == ids.go_on);
    });
}
