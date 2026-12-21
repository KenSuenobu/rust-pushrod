// title: Copy to the clipboard
// summary: Copies the text of a field to the clipboard, ready to paste anywhere.
// use: pushrod_widgets::text_field::TextField
// widget: field pushrod.text_field NameField
// helper: widget_named
if let Some(text) = widget_named(ui.widgets(), "{{field}}")
    .and_then(|id| ui.get::<TextField>(id))
    .map(TextField::text)
{
    ui.widgets().set_clipboard_text(text);
}
