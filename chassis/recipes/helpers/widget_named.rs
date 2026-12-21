// use: pushrod::cache::WidgetCache
// use: pushrod::widget::ROOT_WIDGET_ID
// use: pushrod::widget::WidgetId
/// Finds a widget of the window by its name: the name the form gives it, such as `OkButton`.
/// Chassis added this function for a recipe; the recipes share it.
///
/// # Arguments
///
/// * `widgets` - The window's widgets, `ui.widgets()`.
/// * `name` - The widget's name.
///
/// # Returns
///
/// The widget's ID, or `None` when no widget has that name.
fn widget_named(widgets: &WidgetCache, name: &str) -> Option<WidgetId> {
    let mut waiting = vec![ROOT_WIDGET_ID];

    while let Some(id) = waiting.pop() {
        if widgets.get(id).and_then(|widget| widget.name()) == Some(name) {
            return Some(id);
        }

        waiting.extend_from_slice(widgets.children_of(id));
    }

    None
}
