// Tooltip showcase page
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

//! The Tooltip page: buttons and a field that explain themselves when the pointer rests on
//! them.  The shell turns tooltips on for every page.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::text_field::TextField;

/// Tooltip: short help shown after the pointer rests.
pub struct TooltipPage;

impl Page for TooltipPage {
    fn name(&self) -> &'static str {
        "Tooltip"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Short help shown after the pointer rests on a widget: rest on a button, then move to hide it."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 200));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Rest the pointer on a control for a moment",
        );

        let mut save = Button::new("Save").at(20, 44).size(70, 26);

        save.set_tooltip("Save the current file");

        let mut help = GlyphButton::new('?').at(110, 44).size(26, 26);

        help.set_tooltip("Show help");

        // A disabled control can still say what it is for.
        let mut paste = Button::new("Paste").at(156, 44).size(70, 26);

        paste.set_tooltip("Nothing to paste yet");
        paste.set_enabled(false);

        let mut name = TextField::new().at(20, 90).size(206, 26);

        name.set_tooltip("Your name, as it appears on reports");

        let cache = ui.widgets();

        cache.add_child(root, Box::new(save));
        cache.add_child(root, Box::new(help));
        cache.add_child(root, Box::new(paste));
        cache.add_child(root, Box::new(name));

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("tooltip.rs")
    }
}
