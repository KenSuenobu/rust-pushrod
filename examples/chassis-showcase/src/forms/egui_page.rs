//! The `EguiPage` form: an egui panel, with a window of its own, beside Pushrod widgets.
//!
//! The panel is egui code, which a form file cannot hold, so [`setup`] puts it in its host panel.

use crate::app::{AppState, put};
use crate::generated::ids::egui_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::event::Event;
use pushrod::form::FormHandle;
use pushrod::geometry::{point, size};
use pushrod_egui::{EguiWidget, egui};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The name the egui panel is recorded under in [`AppState::built`].
const PANEL: &str = "egui.panel";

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

/// Puts the egui panel in its host panel.
pub fn setup(engine: &mut Engine<AppState>, state: &mut AppState, form: &FormHandle) {
    let widget = EguiWidget::with_data(point(0, 0), size(300, 240), Settings::default(), panel);

    if let Some(id) = put(engine.widgets(), form, w::PANEL_HOST, widget) {
        state.built.insert(PANEL, id);
    }
}

/// Send to egui was clicked: the egui panel takes the text field's name.
pub fn on_send_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    let name = state
        .widget(w::NAME)
        .and_then(|id| ui.get::<TextField>(id))
        .map(TextField::text);

    if let (Some(name), Some(panel)) = (
        name,
        state
            .built(PANEL)
            .and_then(|id| ui.get_mut::<EguiWidget<Settings>>(id)),
    ) {
        panel.data_mut().name = name;
    }

    show_values(state, ui);
}

/// The egui panel changed its values: the line beside it shows them.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    if let Event::ValueChanged { id } = event
        && state.built(PANEL) == Some(*id)
    {
        show_values(state, ui);
    }
}

/// Shows the egui panel's values in the Pushrod text beside it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
fn show_values(state: &AppState, ui: &mut Ui<AppState>) {
    let line = state
        .built(PANEL)
        .and_then(|id| ui.get::<EguiWidget<Settings>>(id))
        .map(|panel| {
            let settings = panel.data();

            format!("egui says: {}, {:.1}", settings.name, settings.level)
        });

    if let (Some(line), Some(text)) = (
        line,
        state
            .widget(w::STATUS)
            .and_then(|id| ui.get_mut::<Text>(id)),
    ) {
        text.set_text(line);
    }
}
