//! Loads the `Main` and `Settings` forms and holds the application's state.

use crate::generated::{self, ids};
use crate::prefs::Settings;
use pushrod::engine::Engine;
use pushrod::error::{Error, Result};
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../settings.prsc");

/// The window's width, the `Main` form's width.
pub const WINDOW_W: u32 = 460;
/// The window's height, the `Main` form's height.
pub const WINDOW_H: u32 = 340;

/// The widgets of the `Settings` dialog.
#[derive(Debug, Default, Clone, Copy)]
pub struct DialogWidgets {
    /// The dialog's root, which `Ui::open_modal` shows.
    pub root: WidgetId,
    /// The Open the last file at startup check box.
    pub open_last_file: WidgetId,
    /// The Check for sample updates check box, which can be mixed.
    pub check_updates: WidgetId,
    /// The Small radio button.
    pub small: WidgetId,
    /// The Medium radio button.
    pub medium: WidgetId,
    /// The Large radio button.
    pub large: WidgetId,
    /// The Line spacing slider.
    pub line_spacing: WidgetId,
}

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {
    /// The settings the application is using: what OK and Apply last copied from the dialog.
    pub settings: Settings,
    /// The four labels of the main window that describe the settings.
    pub summary: [WidgetId; 4],
    /// The Settings button.
    pub settings_button: WidgetId,
    /// The dialog's widgets.
    pub dialog: DialogWidgets,
}

/// Creates the engine, loads both forms, and wires their handlers.
///
/// The `Settings` form is hidden until the Settings button opens it as a modal dialog.
///
/// # Returns
///
/// The engine and the state, ready to run or to drive with `Engine::dispatch`.
///
/// # Errors
///
/// Returns the error of loading the resource file or a form.
pub fn build() -> Result<(Engine<AppState>, AppState)> {
    let file = FormFile::from_bytes(RESOURCES)
        .map_err(|e| Error::form_file("settings.prsc", e.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    pushrod_widgets::register(engine.widget_registry());

    let main = engine.load_form(&file, "Main")?;
    let settings = engine.load_form(&file, "Settings")?;
    let widget = |form: &pushrod::form::FormHandle, index| form.widget(index).unwrap_or_default();
    let state = AppState {
        settings: Settings::default(),
        summary: [
            widget(&main, ids::main::SUMMARY_STARTUP),
            widget(&main, ids::main::SUMMARY_UPDATES),
            widget(&main, ids::main::SUMMARY_SIZE),
            widget(&main, ids::main::SUMMARY_SPACING),
        ],
        settings_button: widget(&main, ids::main::SETTINGS),
        dialog: DialogWidgets {
            root: settings.root(),
            open_last_file: widget(&settings, ids::settings::OPEN_LAST_FILE),
            check_updates: widget(&settings, ids::settings::CHECK_UPDATES),
            small: widget(&settings, ids::settings::SIZE_SMALL),
            medium: widget(&settings, ids::settings::SIZE_MEDIUM),
            large: widget(&settings, ids::settings::SIZE_LARGE),
            line_spacing: widget(&settings, ids::settings::LINE_SPACING),
        },
    };

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    for root in [main.root(), settings.root()] {
        if let Some(widget) = engine.widgets().get_mut(root)
            && widget.get_color().a == 0
        {
            widget.set_color(pushrod::color::Color::RGB(235, 235, 235));
        }
    }

    // The dialog starts closed.
    if let Some(dialog) = engine.widgets().get_mut(settings.root()) {
        dialog.set_hidden(true);
    }

    generated::main_wiring::wire(&mut engine, &main);
    generated::settings_wiring::wire(&mut engine, &settings);
    crate::prefs::show_summary(&state, engine.widgets());

    Ok((engine, state))
}
