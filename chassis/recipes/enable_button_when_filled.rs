// title: Enable a button when a field is filled
// summary: Enables a button only while a field has text; put it in the field's TextChanged handler.
// use: pushrod_widgets::text_field::TextField
// widget: field pushrod.text_field NameField
// widget: button pushrod.button OkButton
// helper: widget_named
let filled = widget_named(ui.widgets(), "{{field}}")
    .and_then(|id| ui.get::<TextField>(id))
    .is_some_and(|field| !field.text().trim().is_empty());

if let Some(button) = widget_named(ui.widgets(), "{{button}}").and_then(|id| ui.widgets().get_mut(id)) {
    button.set_enabled(filled);
}
