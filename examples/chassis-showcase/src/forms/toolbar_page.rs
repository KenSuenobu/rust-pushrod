//! The `ToolbarPage` form: a row of tool buttons made from actions.
//!
//! The form holds the labels and a host panel where each toolbar goes.  A form file cannot hold
//! a toolbar yet, so [`setup`] puts one in each panel.

use crate::app::{AppState, put};
use crate::generated::ids::toolbar_page as w;
use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod_widgets::toolbar::{ToolButtonStyle, Toolbar};

/// The picture the icon buttons show.
const ICON: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/image-button-icon.png"
);

/// Puts the three toolbars in their host panels.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let text = Toolbar::new()
        .button_style(ToolButtonStyle::TextOnly)
        .action(&Action::new("New"))
        .action(&Action::new("Open"))
        .action(&Action::new("Save"))
        .separator()
        .action(&Action::new("B").checkable(true))
        .action(&Action::new("I").checkable(false))
        .separator()
        .action(&Action::new("Paste").enabled(false));

    put(cache, form, w::TEXT_HOST, text);

    let mut icons = Toolbar::new().button_style(ToolButtonStyle::IconOnly);

    for name in ["New", "Open", "Save"] {
        icons = icons.action(&Action::new(name).icon(ICON).tooltip(name));
    }

    put(cache, form, w::ICONS_HOST, icons);

    let mut narrow = Toolbar::new().button_style(ToolButtonStyle::TextOnly);

    for name in ["New", "Open", "Save", "Print", "Find"] {
        narrow = narrow.action(&Action::new(name));
    }

    put(cache, form, w::NARROW_HOST, narrow);
}
