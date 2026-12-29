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

//! The Spinner page: running next to a label, stopped and hidden, and the outline-mode hourglass.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::spinner::Spinner;

/// Spinner: running, stopped, and outline mode.
pub struct SpinnerPage;

impl Page for SpinnerPage {
    fn name(&self) -> &'static str {
        "Spinner"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.spinner"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A compact busy indicator for waits of unknown length."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 160));

        label(
            ui,
            root,
            10,
            10,
            420,
            "Running, stopped and hidden, and outline mode",
        );

        // A running spinner next to its label.
        let busy = ui.widgets().add_child(
            root,
            Box::new(Spinner::new().at(10, 44).size(20).running(true)),
        );

        ui.widgets().request_animation(busy);
        label(ui, root, 40, 44, 200, "Connecting...");

        // A stopped spinner that hides itself, next to the label that replaces "Connecting...".
        ui.widgets().add_child(
            root,
            Box::new(Spinner::new().at(10, 80).size(20).hide_when_stopped(true)),
        );
        label(ui, root, 40, 80, 200, "Connected");

        // A stopped spinner that keeps drawing its still ring.
        ui.widgets()
            .add_child(root, Box::new(Spinner::new().at(10, 116).size(20)));
        label(ui, root, 40, 116, 200, "Idle (ring stays)");

        // Outline mode: a static hourglass that asks for no ticks.
        let mut outline = Spinner::new().at(240, 44).size(20).running(true);

        outline.set_outline_mode(true);
        ui.widgets().add_child(root, Box::new(outline));
        label(ui, root, 270, 44, 180, "Outline mode");

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("spinner.rs")
    }
}
