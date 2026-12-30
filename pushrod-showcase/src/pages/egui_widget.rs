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

//! The egui page: an egui panel, with a window of its own, beside Pushrod widgets.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::event::Event;
use pushrod::geometry::{point, size};
use pushrod::widget::WidgetId;
use pushrod_egui::{EguiWidget, egui};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The index of the Pushrod text field among the page's children.
const FIELD: usize = 1;

/// The index of the Send to egui button.
const SEND: usize = 2;

/// The index of the line that shows the panel's values.
const STATUS: usize = 3;

/// The index of the egui panel.
const PANEL: usize = 4;

/// The values the egui panel edits.
#[derive(Debug, Clone)]
struct Settings {
    name: String,
    wide: bool,
    level: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "Ada".into(),
            wide: true,
            level: 6.0,
        }
    }
}

/// Builds the panel: plain egui code.
///
/// # Arguments
///
/// * `ui` - The whole panel.
/// * `settings` - The values.
fn panel(ui: &mut egui::Ui, settings: &mut Settings) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("egui panel");
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut settings.name).desired_width(120.0));
        });
        ui.checkbox(&mut settings.wide, "Wide");
        ui.add(egui::Slider::new(&mut settings.level, 0.0..=10.0));
        ui.separator();

        if ui.button("Reset").clicked() {
            *settings = Settings::default();
        }
    });

    egui::Window::new("Window")
        .default_pos((110.0, 130.0))
        .default_size((170.0, 50.0))
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.label("Drag me by the title.");
        });
}

/// egui: an immediate-mode panel inside a Pushrod widget.
pub struct EguiPage;

impl Page for EguiPage {
    fn name(&self) -> &'static str {
        "egui"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "An egui panel inside a Pushrod widget, with text input, the clipboard, and an egui window."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 290));

        label(ui, root, 10, 10, 180, "Pushrod text field:");

        ui.widgets().add_child(
            root,
            Box::new(TextField::new().with_text("Ada").at(10, 34).size(180, 24)),
        );
        ui.widgets().add_child(
            root,
            Box::new(Button::new("Send to egui").at(10, 70).size(120, 26)),
        );
        label(ui, root, 10, 112, 185, "egui says: Ada, 6.0");
        ui.widgets().add_child(
            root,
            Box::new(EguiWidget::with_data(
                point(206, 10),
                size(300, 240),
                Settings::default(),
                panel,
            )),
        );

        label(
            ui,
            root,
            10,
            262,
            500,
            "Tab goes through both; the two fields share the system clipboard.",
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let (Some(&field), Some(&send), Some(&status), Some(&panel)) = (
            children.get(FIELD),
            children.get(SEND),
            children.get(STATUS),
            children.get(PANEL),
        ) else {
            return;
        };

        match event {
            Event::Clicked { id, .. } if *id == send => {
                let name = ui.get::<TextField>(field).map(TextField::text);

                if let (Some(name), Some(panel)) = (name, ui.get_mut::<EguiWidget<Settings>>(panel))
                {
                    panel.data_mut().name = name;
                }
            }
            Event::ValueChanged { id } if *id == panel => {}
            _ => return,
        }

        let line = ui.get::<EguiWidget<Settings>>(panel).map(|panel| {
            let settings = panel.data();

            format!("egui says: {}, {:.1}", settings.name, settings.level)
        });

        if let (Some(line), Some(text)) = (line, ui.get_mut::<Text>(status)) {
            text.set_text(line);
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("egui_widget.rs")
    }
}
