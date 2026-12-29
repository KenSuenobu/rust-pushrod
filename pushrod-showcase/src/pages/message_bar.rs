// Pushrod Showcase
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

//! The Message Bar page: a connection warning with an action button and a close box, and
//! buttons that slide it open and closed again.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::message_bar::MessageBar;

/// Message Bar: a non-modal notice at the top of a form.
pub struct MessageBarPage;

impl Page for MessageBarPage {
    fn name(&self) -> &'static str {
        "Message Bar"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A banner for a message that does not block the window: an icon, text, action buttons, and a close box; it slides open and closed."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 160));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Click Retry now or the close box; Show bar slides it open again",
        );

        let cache = ui.widgets();

        cache.add_child(
            root,
            Box::new(
                MessageBar::new("Connection lost. Retrying in 5 s.")
                    .button("Retry now")
                    .at(10, 34)
                    .size(500, 36),
            ),
        );
        cache.add_child(
            root,
            Box::new(Button::new("Show bar").at(10, 90).size(100, 24)),
        );
        cache.add_child(
            root,
            Box::new(Button::new("Hide bar").at(120, 90).size(100, 24)),
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Clicked { id, .. } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();
        let Some(bar) = children
            .iter()
            .copied()
            .find(|c| ui.get::<MessageBar>(*c).is_some())
        else {
            return;
        };
        let Some(label) = ui.get::<Button>(*id).map(Button::get_text) else {
            return;
        };

        // Only the page's own two buttons are direct children of the root.
        if !children.contains(id) {
            return;
        }

        let _ = match label.as_str() {
            "Show bar" => MessageBar::show(ui.widgets(), bar),
            "Hide bar" => MessageBar::hide(ui.widgets(), bar),
            _ => Ok(()),
        };
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("message_bar.rs")
    }
}
