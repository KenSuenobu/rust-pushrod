// title: Save a text area to a file
// summary: Asks for a file name, then writes the text of a text area to that file.
// use: pushrod_widgets::alert::AlertExt
// use: pushrod_widgets::alert::AlertKind
// use: pushrod_widgets::file_chooser::FileChooserExt
// use: pushrod_widgets::file_chooser::FileChooserMode
// use: pushrod_widgets::text_area::TextArea
// widget: area pushrod.text_area NotesArea
// helper: widget_named
ui.file_chooser(FileChooserMode::Save, ".", "*.txt", |_state, ui, path| {
    let Some(path) = path else {
        return;
    };
    let text = widget_named(ui.widgets(), "{{area}}")
        .and_then(|id| ui.get::<TextArea>(id))
        .map(TextArea::text)
        .unwrap_or_default();

    if let Err(error) = std::fs::write(&path, text) {
        let message = format!("{}: {error}", path.display());

        ui.alert(AlertKind::Error, "Could not save the file", &message, &["OK"], 0, |_, _, _| {});
    }
});
