// title: Use what was typed in a field
// summary: Reads the text of a field and shows a greeting with it in a label.
// use: pushrod_widgets::text::Text
// use: pushrod_widgets::text_field::TextField
// widget: field pushrod.text_field NameField
// widget: label pushrod.text GreetingLabel
// helper: widget_named
let name = widget_named(ui.widgets(), "{{field}}")
    .and_then(|id| ui.get::<TextField>(id))
    .map(TextField::text)
    .unwrap_or_default();

if let Some(label) = widget_named(ui.widgets(), "{{label}}").and_then(|id| ui.get_mut::<Text>(id)) {
    label.set_text(format!("Hello, {}!", name.trim()));
}
