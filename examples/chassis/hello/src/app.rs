//! Loads the `Main` form and holds the application's state.

use crate::generated::{self, ids};
use pushrod::engine::Engine;
use pushrod::error::{Error, Result};
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../hello.prsc");

/// The window's width, the form's width.
pub const WINDOW_W: u32 = 360;
/// The window's height, the form's height.
pub const WINDOW_H: u32 = 200;

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {
    /// How many times Click Me was clicked.
    pub clicks: u32,
    /// The label that shows the count.
    pub count_label: WidgetId,
    /// The Click Me button.
    pub button: WidgetId,
}

/// Creates the engine, loads the `Main` form, and wires its handlers.
///
/// # Returns
///
/// The engine and the state, ready to run or to drive with `Engine::dispatch`.
///
/// # Errors
///
/// Returns the error of loading the resource file or the form.
pub fn build() -> Result<(Engine<AppState>, AppState)> {
    let file = FormFile::from_bytes(RESOURCES)
        .map_err(|e| Error::form_file("hello.prsc", e.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, "Main")?;
    let state = AppState {
        clicks: 0,
        count_label: form.widget(ids::main::COUNT_LABEL).unwrap_or_default(),
        button: form.widget(ids::main::CLICK_ME).unwrap_or_default(),
    };

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(form.root())
        && root.get_color().a == 0
    {
        root.set_color(pushrod::color::Color::RGB(235, 235, 235));
    }

    generated::main_wiring::wire(&mut engine, &form);
    Ok((engine, state))
}
