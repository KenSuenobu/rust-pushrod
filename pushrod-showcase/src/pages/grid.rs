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

//! The Grid page: a calculator keypad with spanning cells, at two widths.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::{Align, Alignment, Grid, Margin};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::slider::Slider;

/// The narrow keypad's width, from the design mockup, in pixels.
const NARROW: f64 = 220.0;

/// The wide keypad's width, from the design mockup, in pixels.
const WIDE: f64 = 320.0;

/// Each keypad's height, in pixels.
const KEYPAD_H: u32 = 230;

/// The keys below the display, row by row, as `(label, column span)`.
const KEYS: [&[(&str, usize)]; 4] = [
    &[("7", 1), ("8", 1), ("9", 1), ("/", 1)],
    &[("4", 1), ("5", 1), ("6", 1), ("*", 1)],
    &[("1", 1), ("2", 1), ("3", 1), ("-", 1)],
    &[("0", 2), (".", 1), ("+", 1)],
];

/// Grid layout: a calculator keypad at two widths; drag the slider to stretch the wide one.
pub struct GridPage;

impl Page for GridPage {
    fn name(&self) -> &'static str {
        "Grid Layout"
    }

    fn group(&self) -> Group {
        Group::Layouts
    }

    fn description(&self) -> &'static str {
        "A keypad in rows and columns; drag the slider to stretch the columns."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 610));

        // The two widths of the design mockup, one above the other so both fit the page.
        for (caption, y, width) in [
            ("Grid, 220 px", 10, NARROW as u32),
            ("Grid, 320 px (cells stretch)", 280, WIDE as u32),
        ] {
            label(ui, root, 10, y, 300, caption);

            let mut panel = Panel::new().at(10, y + 24).size(width, KEYPAD_H);

            panel.set_color(Color::RGBA(236, 236, 236, 255));

            let panel = ui.widgets().add_child(root, Box::new(panel));
            let display = ui
                .widgets()
                .add_child(panel, Box::new(BoxedLabel::new("42").size(100, 28)));
            let mut grid = Grid::new()
                .spacing(6)
                .margins(Margin::all(12))
                .align(Alignment::new(Align::Fill, Align::Fill));

            for column in 0..4 {
                grid = grid.column_stretch(column, 1);
            }

            grid.place(display, 0, 0, 1, 4);

            for (row, line) in KEYS.iter().enumerate() {
                let mut column = 0;

                for &(key, span) in line.iter() {
                    let key = ui
                        .widgets()
                        .add_child(panel, Box::new(Button::new(key).size(40, 35)));

                    grid.place(key, row + 1, column, 1, span);
                    column += span;
                }
            }

            if let Some(widget) = ui.widgets().get_mut(panel) {
                widget.set_layout(Box::new(grid));
            }
        }

        label(
            ui,
            root,
            10,
            550,
            420,
            "Wide keypad width (drag the slider)",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                Slider::new(NARROW, WIDE)
                    .value(WIDE)
                    .step(10.0)
                    .at(10, 574)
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

        // The second panel on the page is the wide one.
        if let Some(panel) = children
            .into_iter()
            .filter(|child| ui.get::<Panel>(*child).is_some())
            .nth(1)
            && let Some(panel) = ui.get_mut::<Panel>(panel)
        {
            panel.set_size(size(width as u32, KEYPAD_H));
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("grid.rs")
    }
}
