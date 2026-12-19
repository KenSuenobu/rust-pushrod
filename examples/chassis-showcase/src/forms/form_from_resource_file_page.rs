//! The `FormFromResourceFilePage` form: another form of the project, loaded by its typed ID and
//! shown inside this one, with its title found by `StringId`.
//!
//! The form holds the two labels and a host panel.  [`setup`] loads the `ContactForm` form into
//! the panel and writes the first label from the string resource `FORM_TITLE`.

use crate::app::AppState;
use crate::generated::ids::form_from_resource_file_page as w;
use crate::generated::ids::{forms, strings};
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::geometry::point;
use pushrod_widgets::text::Text;

/// Loads the contact form into its host panel and titles the page.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let title = engine
        .resources()
        .string(strings::FORM_TITLE)
        .unwrap_or("(missing string)")
        .to_string();

    if let Some(text) = form
        .widget(w::TITLE)
        .and_then(|id| engine.widgets().get_as_mut::<Text>(id))
    {
        text.set_text(format!(
            "{title}: FormId({}), loaded from showcase.prsc",
            forms::CONTACT_FORM.get()
        ));
    }

    let Some(host) = form.widget(w::CONTACT_HOST) else {
        return;
    };

    match engine.load_resource_form(forms::CONTACT_FORM) {
        Ok(contact) => {
            // The contact form's own handlers, should it ever get any.
            crate::generated::contact_form_wiring::wire(engine, &contact);

            let cache = engine.widgets();

            if cache.reparent(contact.root(), host).is_ok()
                && let Some(root) = cache.get_mut(contact.root())
            {
                root.set_origin(point(0, 0));
            }
        }
        Err(error) => {
            log::warn!("[form_from_resource_file_page::setup] {error}");
            engine.widgets().add_child(
                host,
                Box::new(
                    Text::new("The resource form is not loaded.")
                        .at(0, 0)
                        .size(480, 18),
                ),
            );
        }
    }
}
