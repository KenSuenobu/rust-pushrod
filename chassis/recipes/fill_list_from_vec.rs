// title: Fill a list from a Vec
// summary: Replaces the rows of a list with the items of a Vec, one row per item.
// use: pushrod_widgets::list_view::ListView
// use: pushrod_widgets::list_view::VecModel
// widget: list pushrod.list_view NamesList
// helper: widget_named
let names = vec!["Jane Doe", "John Doe", "Alex Example"];

if let Some(model) = widget_named(ui.widgets(), "{{list}}")
    .and_then(|id| ui.get_mut::<ListView>(id))
    .and_then(|list| list.model_mut::<VecModel>())
{
    model.reset(names);
}
