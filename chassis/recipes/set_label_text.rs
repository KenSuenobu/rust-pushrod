// title: Show text in a label
// summary: Changes what a label says.
// use: pushrod_widgets::text::Text
// widget: label pushrod.text StatusLabel
// helper: widget_named
if let Some(label) = widget_named(ui.widgets(), "{{label}}")
    .and_then(|id| ui.get_mut::<Text>(id))
{
    label.set_text("Ready".to_string());
}
