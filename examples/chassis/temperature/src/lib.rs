//! The Temperature converter: a Chassis example.
//!
//! The window is one form, `MAIN`, in `temperature.prsc`: a Celsius field, a Fahrenheit field,
//! a slider from -40 to 100 degrees, and a note label.  Typing in either field or dragging the
//! slider updates the other two.  The handlers are in `src/forms/main.rs`; Chassis generates
//! `src/generated/` from the form and the handlers.
//!
//! * [`convert`] holds the arithmetic and the text it reads and writes.
//! * [`screenshot`] renders the window to an image without opening it.
//! * [`AppState`] holds the loaded form.
//! * [`build`] loads the form and wires its handlers.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod convert;
pub mod screenshot;

use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::form::{FormFile, FormHandle, FormIndex};
use pushrod::geometry::{Size, size};
use pushrod::resource::Resources;
use pushrod::widget::WidgetId;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../temperature.prsc");

/// The window's width, in pixels.
pub const WINDOW_W: u32 = 380;
/// The window's height, in pixels.
pub const WINDOW_H: u32 = 196;

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {
    /// The loaded `MAIN` form, once [`build`] has loaded it.
    pub form: Option<FormHandle>,
}

impl AppState {
    /// Finds a widget of the form.
    ///
    /// # Arguments
    ///
    /// * `index` - The widget's constant in `generated::ids::main`.
    ///
    /// # Returns
    ///
    /// The widget's ID, or `None` before the form is loaded.
    pub fn widget(&self, index: FormIndex) -> Option<WidgetId> {
        self.form.as_ref().and_then(|form| form.widget(index))
    }
}

/// The window's size.
///
/// # Returns
///
/// [`WINDOW_W`] by [`WINDOW_H`].
pub fn window_size() -> Size {
    size(WINDOW_W, WINDOW_H)
}

/// Loads the resource file and the `MAIN` form, and wires the form's handlers.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
///
/// # Returns
///
/// The state to run the engine with.
///
/// # Errors
///
/// [`Error::FormFile`] if the resource file is damaged or has no `MAIN` form.
pub fn build(engine: &mut Engine<AppState>) -> Result<AppState, Error> {
    let file = FormFile::from_bytes(RESOURCES)
        .map_err(|e| Error::form_file("temperature.prsc", e.to_string()))?;

    // A form names its widgets by type, so the engine must know the standard ones.
    pushrod_widgets::register(engine.widget_registry());
    engine.set_resources(Resources::from_bytes(RESOURCES)?);

    let form = engine.load_form(&file, "MAIN")?;

    generated::main_wiring::wire(engine, &form);

    Ok(AppState { form: Some(form) })
}
