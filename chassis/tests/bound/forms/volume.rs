//! The handlers of the `Volume` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

/// The form's property bindings, one per line.  Chassis writes them from the inspector's
/// bind buttons, and never changes a line you have changed.
pub fn bind_properties(
    engine: &mut pushrod::engine::Engine<crate::AppState>,
    form: &pushrod::form::FormHandle,
) -> Option<()> {
    #[allow(unused_imports)]
    use crate::generated::{convert, ids::volume::*};

    engine
        .bind(
            form.widget(VOLUME_SLIDER)?,
            "value",
            form.widget(VOLUME_LABEL)?,
            "text",
        )
        .transform(convert::number_to_text)
        .build();
    engine
        .bind(
            form.widget(AGREE_CHECK)?,
            "checked",
            form.widget(OK_BUTTON)?,
            "enabled",
        )
        .build();
    engine
        .bind(
            form.widget(AGREE_CHECK)?,
            "checked",
            form.widget(VOLUME_LABEL)?,
            "hidden",
        )
        .transform(convert::not)
        .build();

    Some(())
}
