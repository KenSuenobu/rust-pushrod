// title: Clear the fields
// summary: Empties text fields, as a Clear or New button does.
// use: pushrod_widgets::text_field::TextField
// widget: first pushrod.text_field NameField
// widget: second pushrod.text_field EmailField
// helper: widget_named
for name in ["{{first}}", "{{second}}"] {
    if let Some(field) = widget_named(ui.widgets(), name).and_then(|id| ui.get_mut::<TextField>(id)) {
        field.set_text("");
    }
}
