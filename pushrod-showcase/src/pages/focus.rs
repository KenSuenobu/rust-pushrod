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

//! The Focus page: Tab order, Space and Return on a button, the default button, Escape, and the
//! keyboard-only focus ring.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::event::{EngineEvent, Event};
use pushrod::focus::FocusRing;
use pushrod::geometry::size;
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The index of the "Always show the focus ring" check box among the page's children.
const ALWAYS: usize = 10;

/// The index of the line that shows the last `FocusRingVisibilityChanged`.
const READOUT: usize = 11;

/// Focus: a small form to move through with the keyboard.
pub struct FocusPage;

impl Page for FocusPage {
    fn name(&self) -> &'static str {
        "Focus and Tab"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Keyboard focus: Tab and Shift-Tab move, Space and Return press, Escape presses Cancel."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 250));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Click a field, then press Tab or Shift-Tab",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 34)
                    .size(240, 26)
                    .with_label("First name"),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                TextField::new()
                    .at(10, 68)
                    .size(240, 26)
                    .with_label("Last name"),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(CheckBox::new("Send me updates").at(10, 104).size(240, 20)),
        );
        // Buttons take focus only when asked to, so Tab can reach them here.
        let mut bold = Button::new("Bold").at(190, 140).size(80, 24).toggle();

        bold.set_checked(true);

        for mut button in [
            Button::new("OK").at(7, 137).size(86, 30).default_action(),
            Button::new("Cancel")
                .at(100, 140)
                .size(80, 24)
                .cancel_action(),
            bold,
        ] {
            button.set_behavior(button.behavior() | Behavior::FOCUSABLE);
            ui.widgets().add_child(root, Box::new(button));
        }

        label(ui, root, 10, 184, 480, "Tab: next    Shift-Tab: previous");
        label(
            ui,
            root,
            10,
            206,
            480,
            "Space or Return: press the focused button",
        );
        label(
            ui,
            root,
            10,
            228,
            480,
            "Return elsewhere: OK    Escape: Cancel",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                CheckBox::new("Always show the focus ring")
                    .at(270, 34)
                    .size(240, 20),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                Text::new("Click a button: no outline. Press Tab: outline.")
                    .at(270, 64)
                    .size(240, 40),
            ),
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let child = |index: usize| children.get(index).copied();

        match event {
            Event::Toggled { id, checked } if Some(*id) == child(ALWAYS) => {
                ui.widgets().set_focus_ring(if *checked {
                    FocusRing::Always
                } else {
                    FocusRing::Keyboard
                });
            }
            Event::Engine(EngineEvent::FocusRingVisibilityChanged { visible }) => {
                if let Some(readout) = child(READOUT)
                    && let Some(line) = ui.get_mut::<Text>(readout)
                {
                    line.set_text(format!("FocusRingVisibilityChanged({visible})"));
                }
            }
            _ => {}
        }
    }

    fn leave(&self, ui: &mut ShowcaseUi<'_>, _root: WidgetId) {
        ui.widgets().set_focus_ring(FocusRing::Keyboard);
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("focus.rs")
    }
}
