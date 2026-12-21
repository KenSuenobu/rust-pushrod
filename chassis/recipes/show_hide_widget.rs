// title: Show or hide a widget
// summary: Hides a widget that is showing, and shows it again on the next click.
// widget: target * DetailsPanel
// helper: widget_named
if let Some(widget) = widget_named(ui.widgets(), "{{target}}").and_then(|id| ui.widgets().get_mut(id)) {
    let hidden = widget.is_hidden();

    widget.set_hidden(!hidden);
}
