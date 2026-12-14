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

//! The Flow page: tags that wrap onto new rows, at two widths.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::{Flow, Margin};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::slider::Slider;

/// The wide panel's width when the page opens, in pixels.
const WIDE: f64 = 420.0;

/// The narrowest width the slider offers, in pixels.
const NARROW: f64 = 100.0;

/// Flow layout: tags wrap to the width of their panel; drag the slider to reflow the wide one.
pub struct FlowPage;

impl Page for FlowPage {
    fn name(&self) -> &'static str {
        "Flow Layout"
    }

    fn group(&self) -> Group {
        Group::Layouts
    }

    fn description(&self) -> &'static str {
        "Children wrap onto new rows; drag the width slider to see them reflow."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 390));

        // The two widths of the design mockup, one above the other so both fit the page.
        for (caption, y, width) in [("Wide", 10, WIDE as u32), ("Narrow (wraps)", 170, 220)] {
            label(ui, root, 10, y, 200, caption);

            let mut panel = Panel::new().at(10, y + 24).size(width, 120);

            panel.set_color(Color::RGBA(236, 236, 236, 255));
            panel.set_layout(Box::new(Flow::new().spacing(8).margins(Margin {
                left: 12,
                top: 14,
                right: 12,
                bottom: 14,
            })));

            let panel = ui.widgets().add_child(root, Box::new(panel));

            for (tag, tag_width) in [
                ("rust", 45),
                ("gui", 39),
                ("sdl2", 46),
                ("atari", 49),
                ("retro", 52),
                ("widgets", 70),
                ("layout", 60),
                ("gpu", 44),
            ] {
                ui.widgets()
                    .add_child(panel, Box::new(BoxedLabel::new(tag).size(tag_width, 24)));
            }
        }

        label(ui, root, 10, 330, 420, "Wide panel width (drag the slider)");
        ui.widgets().add_child(
            root,
            Box::new(
                Slider::new(NARROW, WIDE)
                    .value(WIDE)
                    .step(10.0)
                    .at(10, 354)
                    .size(300, 24),
            ),
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::ValueChanged { id } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();
        let Some(slider) = children.iter().copied().find(|c| c == id) else {
            return;
        };
        let Some(width) = ui.get::<Slider>(slider).map(Slider::get_value) else {
            return;
        };

        // The first panel on the page is the wide one.
        for child in children {
            if let Some(panel) = ui.get_mut::<Panel>(child) {
                let height = panel.get_size().h;

                panel.set_size(size(width as u32, height));
                break;
            }
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("flow.rs")
    }
}
