// title: Show a message
// summary: Opens a message box with an OK button, to tell the user something.
// use: pushrod_widgets::alert::AlertExt
// use: pushrod_widgets::alert::AlertKind
ui.alert(
    AlertKind::Info,
    "Saved",
    "Your changes were saved.",
    &["OK"],
    0,
    |_state, _ui, _button| {},
);
