// title: Show progress in a progress bar
// summary: Moves a progress bar to show how much of a task is done.
// use: pushrod_widgets::progress_bar::ProgressBar
// widget: bar pushrod.progress_bar TaskProgress
// helper: widget_named
let done = 40.0;

if let Some(bar) = widget_named(ui.widgets(), "{{bar}}").and_then(|id| ui.get_mut::<ProgressBar>(id)) {
    bar.set_value(Some(done));
}
