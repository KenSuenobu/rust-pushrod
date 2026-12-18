//! The `StringsAndImagesByIdPage` form: strings and an image from the project's resource file,
//! looked up by the IDs Chassis generates in `generated::ids`.
//!
//! The form holds the labels.  [`setup`] writes into them what each lookup returns.

use crate::app::AppState;
use crate::generated::ids::strings_and_images_by_id_page as w;
use crate::generated::ids::{images, strings};
use pushrod::engine::Engine;
use pushrod::form::{FormHandle, FormIndex};
use pushrod::resource::StringId;
use pushrod_widgets::text::Text;

/// Looks up each string and the image, and shows what came back.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let resources = engine.resources();
    let string = |id: StringId| resources.string(id).unwrap_or("(missing)").to_string();
    let mut lines: Vec<(FormIndex, String)> = [
        (w::FORM_TITLE, "FORM_TITLE", strings::FORM_TITLE),
        (w::GREETING, "GREETING", strings::GREETING),
        (w::GOODBYE, "GOODBYE", strings::GOODBYE),
    ]
    .into_iter()
    .map(|(index, name, id)| {
        (
            index,
            format!("StringId({}) {name}: {}", id.get(), string(id)),
        )
    })
    .collect();

    let by_name = resources
        .find::<StringId>("GREETING")
        .map(string)
        .unwrap_or_else(|| "(missing)".to_string());

    lines.push((w::BY_NAME, format!("find(\"GREETING\"): {by_name}")));
    lines.push((
        w::LOGO,
        match resources.image(images::LOGO) {
            Some(handle) => format!(
                "ImageId({}) LOGO: {} bytes, key {}",
                images::LOGO.get(),
                handle.data().len(),
                handle.key()
            ),
            None => "(missing image)".to_string(),
        },
    ));

    let cache = engine.widgets();

    for (index, line) in lines {
        if let Some(text) = form
            .widget(index)
            .and_then(|id| cache.get_as_mut::<Text>(id))
        {
            text.set_text(line);
        }
    }
}
