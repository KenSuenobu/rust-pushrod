//! The `TabViewPage` form: a strip of tabs over pages, only one of which shows.
//!
//! The form holds the tab view and its three tabs (the `pages` property).  A form file does not
//! hold what is on each tab's page yet, so [`setup`] adds it.

use crate::app::{AppState, remember};
use crate::generated::ids::tab_view_page as w;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Fills the three pages and disables the Reports tab.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let Some(view) = form.widget(w::TABS) else {
        return;
    };
    let Some(parts) = cache.get_as::<TabView>(view).map(|v| v.typed_parts()) else {
        return;
    };
    let [profile, reports, about] = parts.pages[..] else {
        return;
    };

    // The name is what the selected tab is remembered under.
    remember(cache, view, "tab_view.profile");

    // The first page holds a small form.
    for (row, (name, value)) in [("Name", "Jane Doe"), ("City", "Anytown")]
        .into_iter()
        .enumerate()
    {
        let y = 14 + row as i32 * 36;

        cache.add_child(
            profile,
            Box::new(Text::new(format!("{name}:")).at(12, y + 4).size(70, 18)),
        );
        cache.add_child(
            profile,
            Box::new(TextField::new().at(86, y).size(220, 26).with_text(value)),
        );
    }

    cache.add_child(
        profile,
        Box::new(CheckBox::new("Send me updates").at(86, 90).size(200, 20)),
    );
    cache.add_child(
        reports,
        Box::new(Text::new("Nothing to report yet").at(12, 14).size(300, 18)),
    );
    cache.add_child(
        about,
        Box::new(
            Text::new("Sample application, version 1.0")
                .at(12, 14)
                .size(300, 18),
        ),
    );

    if let Some(tab) = parts.tabs.get(1).and_then(|&tab| cache.get_mut(tab)) {
        tab.set_enabled(false);
    }
}
