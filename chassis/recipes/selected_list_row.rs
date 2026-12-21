// title: Use the selected row of a list
// summary: Reads the text of the selected row of a list and shows it in a label.
// use: pushrod_widgets::list_view::ListModel
// use: pushrod_widgets::list_view::ListView
// use: pushrod_widgets::list_view::VecModel
// use: pushrod_widgets::text::Text
// widget: list pushrod.list_view NamesList
// widget: label pushrod.text ChoiceLabel
// helper: widget_named
let chosen = widget_named(ui.widgets(), "{{list}}")
    .and_then(|id| ui.get::<ListView>(id))
    .and_then(|list| {
        let row = *list.selected_rows().first()?;

        Some(list.model::<VecModel>()?.item(row))
    });

if let Some(label) = widget_named(ui.widgets(), "{{label}}").and_then(|id| ui.get_mut::<Text>(id)) {
    label.set_text(chosen.unwrap_or_else(|| "Nothing is selected.".to_string()));
}
