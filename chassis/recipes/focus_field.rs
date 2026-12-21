// title: Put the cursor in a field
// summary: Moves the keyboard focus to a field, so the user can type in it at once.
// widget: field pushrod.text_field NameField
// helper: widget_named
if let Some(id) = widget_named(ui.widgets(), "{{field}}") {
    ui.set_focus(id);
}
