//! The `ExpanderPage` form: advanced options behind a disclosure triangle.
//!
//! The form holds the label, the "Reduce motion" check box, and the white panel with its Save
//! button and a host panel where the expander goes.  A form file cannot hold an expander yet,
//! so [`setup`] puts one in the panel and fills it.

use crate::app::{AppState, put, remember};
use crate::generated::ids::expander_page as w;
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormHandle;
use pushrod::widget::Widget;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::expander::{BACKGROUND, Expander};

/// Puts the expander in its host panel, with its two check boxes.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    // Reduced motion makes every animation finish at once.
    let reduced = engine.reduced_motion();
    let cache = engine.widgets();

    if let Some(check) = form
        .widget(w::REDUCE)
        .and_then(|id| cache.get_as_mut::<CheckBox>(id))
    {
        check.set_checked(reduced);
    }

    let Some(advanced) = put(
        cache,
        form,
        w::ADVANCED_HOST,
        Expander::new("_Advanced options").expanded(true),
    ) else {
        return;
    };

    // The name is what "expanded or not" is remembered under.
    remember(cache, advanced, "expander.advanced");

    // The content panel exists once the expander is in the window.
    let content = cache
        .get_as::<Expander>(advanced)
        .and_then(Expander::content);

    if let Some(content) = content {
        // A check box is white until given the color it sits on.
        for (text, y) in [("Verbose log", 8), ("Keep backups", 36)] {
            let mut check = CheckBox::new(text).at(8, y).size(200, 20);

            check.set_color(BACKGROUND);
            cache.add_child(content, Box::new(check));
        }
    }
}

/// "Reduce motion" was checked or cleared: animations finish at once, or run.
pub fn on_reduce_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ui.set_reduced_motion(checked);
}
