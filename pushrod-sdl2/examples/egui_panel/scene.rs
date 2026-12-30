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

//! The window: Pushrod widgets on the left, an egui panel on the right, and one set of values
//! that both change.  It uses no SDL, so `egui_panel_sdl3` compiles the same file.

use pushrod::engine::Engine;
use pushrod::geometry::{Size, point, size};
use pushrod::widget::WidgetId;
use pushrod_egui::{EguiWidget, egui};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The window's title.
pub const TITLE: &str = "pushrod: egui panel";

/// The window's size.
pub const WINDOW: Size = Size { w: 560, h: 300 };

/// The values the panel edits.  The name is fictional.
#[derive(Debug, Clone)]
pub struct Settings {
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

impl Settings {
    /// Returns the line the Pushrod side shows.
    ///
    /// # Returns
    ///
    /// The values, as one line.
    fn line(&self) -> String {
        let width = if self.wide { "wide" } else { "narrow" };

        format!("egui says: {}, {width}, {:.1}", self.name, self.level)
    }
}

/// Builds the egui panel: the settings, and a window to drag around over them.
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
        .default_pos((130.0, 150.0))
        .default_size((170.0, 70.0))
        .resizable(false)
        .show(ui.ctx(), |ui| {
            ui.label("Drag me by the title.");
            ui.hyperlink_to("egui", "https://www.egui.rs");
        });
}

/// Builds the window.
///
/// # Arguments
///
/// * `engine` - The application.
///
/// # Returns
///
/// The egui panel's ID.
pub fn build(engine: &mut Engine) -> WidgetId {
    engine.add_widget(Text::new("Pushrod text field:").at(16, 20).size(180, 20));

    let field = engine.add_widget(TextField::new().with_text("Ada").at(16, 44).size(180, 24));
    let send = engine.add_widget(Button::new("Send to egui").at(16, 80).size(120, 26));
    let status = engine.add_widget(
        Text::new(Settings::default().line())
            .at(16, 122)
            .size(190, 20),
    );
    let egui = engine.add_widget(EguiWidget::with_data(
        point(212, 16),
        size(332, 268),
        Settings::default(),
        panel,
    ));

    // From egui to Pushrod: the panel reports every change.
    engine.on_value_change(egui, move |_state, ui| {
        let line = ui
            .get::<EguiWidget<Settings>>(egui)
            .map(|panel| panel.data().line());

        if let (Some(line), Some(text)) = (line, ui.get_mut::<Text>(status)) {
            text.set_text(line);
        }
    });

    // From Pushrod to egui: changing the data draws the panel again.
    engine.on_click(send, move |_state, ui| {
        let name = ui.get::<TextField>(field).map(TextField::text);

        if let (Some(name), Some(panel)) = (name, ui.get_mut::<EguiWidget<Settings>>(egui)) {
            panel.data_mut().name = name;
        }

        let line = ui
            .get::<EguiWidget<Settings>>(egui)
            .map(|panel| panel.data().line());

        if let (Some(line), Some(text)) = (line, ui.get_mut::<Text>(status)) {
            text.set_text(line);
        }
    });

    egui
}
