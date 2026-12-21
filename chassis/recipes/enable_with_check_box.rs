// title: Enable a widget with a check box
// summary: Enables a widget while a check box is checked; put it in the check box's Toggled handler.
// use: pushrod_widgets::check_box::CheckBox
// widget: check pushrod.check_box AgreeCheckBox
// widget: target * OkButton
// helper: widget_named
let checked = widget_named(ui.widgets(), "{{check}}")
    .and_then(|id| ui.get::<CheckBox>(id))
    .is_some_and(CheckBox::is_checked);

if let Some(widget) = widget_named(ui.widgets(), "{{target}}").and_then(|id| ui.widgets().get_mut(id)) {
    widget.set_enabled(checked);
}
