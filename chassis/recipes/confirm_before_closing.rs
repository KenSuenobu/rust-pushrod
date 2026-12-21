// title: Confirm before closing
// summary: Asks whether to close the window, from a Close or Quit button, and closes it on Yes.
// use: pushrod_widgets::alert::AlertExt
// use: pushrod_widgets::alert::AlertKind
ui.alert(
    AlertKind::Question,
    "Close the window?",
    "Changes that are not saved will be lost.",
    &["Close", "Cancel"],
    1,
    |_state, ui, button| {
        if button == 0 {
            ui.quit();
        }
    },
);
