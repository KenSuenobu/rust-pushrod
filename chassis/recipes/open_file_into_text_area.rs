// title: Open a file into a text area
// summary: Asks for a text file, then loads its text into a text area to read or edit.
// use: pushrod_widgets::alert::AlertExt
// use: pushrod_widgets::alert::AlertKind
// use: pushrod_widgets::file_chooser::FileChooserExt
// use: pushrod_widgets::file_chooser::FileChooserMode
// use: pushrod_widgets::text_area::TextArea
// widget: area pushrod.text_area NotesArea
// helper: widget_named
ui.file_chooser(FileChooserMode::Open, ".", "*.txt", |_state, ui, path| {
    let Some(path) = path else {
        return;
    };

    match std::fs::read_to_string(&path) {
        Ok(text) => {
            if let Some(area) =
                widget_named(ui.widgets(), "{{area}}").and_then(|id| ui.get_mut::<TextArea>(id))
            {
                area.set_text(&text);
            }
        }
        Err(error) => {
            let message = format!("{}: {error}", path.display());

            ui.alert(AlertKind::Error, "Could not open the file", &message, &["OK"], 0, |_, _, _| {});
        }
    }
});
