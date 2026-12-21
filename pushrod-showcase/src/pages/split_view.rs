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

//! The Split View page: a list and a detail pane side by side, three stacked panes in outline
//! mode, and a check box that switches the engine's drawing mode at run time.

use super::{label, page_root, remember};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::drawing_mode::DrawingMode;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::text::Text;

/// Split View: panes with draggable dividers.
pub struct SplitViewPage;

impl Page for SplitViewPage {
    fn name(&self) -> &'static str {
        "Split View"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Panes with draggable dividers: drag to resize within each pane's limits, double-click to collapse the smaller pane."
    }

    fn browser_note(&self) -> Option<&'static str> {
        Some(crate::web::REMEMBERED)
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 280));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Side by side, live (double-click the divider to collapse the list)",
        );

        let mail = SplitView::new(SplitDirection::Horizontal)
            .at(10, 34)
            .size(480, 90)
            .pane(Pane::new(140).min(80).collapsible())
            .pane(Pane::new(300).min(120));
        let mail = ui.widgets().add_child(root, Box::new(mail));

        remember(ui, mail, "split_view.mail");

        if let [list, detail] = panes(ui, mail)[..] {
            for (pane, lines) in [
                (list, &["Inbox", "Drafts", "Sent"][..]),
                (
                    detail,
                    &["Subject: Weekly report", "From: reports@example.com"][..],
                ),
            ] {
                for (row, line) in lines.iter().enumerate() {
                    ui.widgets().add_child(
                        pane,
                        Box::new(Text::new(*line).at(8, 4 + row as i32 * 22).size(260, 20)),
                    );
                }
            }
        }

        label(
            ui,
            root,
            10,
            136,
            500,
            "Stacked, outline mode, middle pane stretches",
        );

        let stacked = SplitView::new(SplitDirection::Vertical)
            .at(10, 160)
            .size(480, 80)
            .outline_mode()
            .pane(Pane::new(20).min(10))
            .pane(Pane::new(20).min(10).stretch(1))
            .pane(Pane::new(20).min(10));

        let stacked = ui.widgets().add_child(root, Box::new(stacked));

        remember(ui, stacked, "split_view.stacked");

        // The engine-wide drawing mode, switched at run time: every split view, table column,
        // slider, and scroll bar then drags in outline mode.
        ui.widgets().add_child(
            root,
            Box::new(
                CheckBox::new("Outline dragging everywhere (engine drawing mode)")
                    .at(10, 252)
                    .size(420, 20),
            ),
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        if let Event::Toggled { id, checked } = event
            && ui.widgets().children_of(root).contains(id)
        {
            ui.set_drawing_mode(if *checked {
                DrawingMode::Outline
            } else {
                DrawingMode::Live
            });
        }
    }

    fn leave(&self, ui: &mut ShowcaseUi<'_>, _root: WidgetId) {
        // The other pages drag as the application chose.
        ui.set_drawing_mode(DrawingMode::Live);
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("split_view.rs")
    }
}

/// Returns a split view's panes.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `split` - The split view's ID.
///
/// # Returns
///
/// The panes' IDs, empty if `split` is not a split view.
fn panes(ui: &mut ShowcaseUi<'_>, split: WidgetId) -> Vec<WidgetId> {
    ui.widgets()
        .get_as::<SplitView>(split)
        .map(SplitView::panes)
        .unwrap_or_default()
}
