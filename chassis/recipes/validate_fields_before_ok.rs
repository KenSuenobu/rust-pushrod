// title: Check the fields before OK
// summary: Validates that the fields are filled in, and says which are empty before going on.
// use: pushrod_widgets::alert::AlertExt
// use: pushrod_widgets::alert::AlertKind
// use: pushrod_widgets::text_field::TextField
// widget: first pushrod.text_field NameField
// widget: second pushrod.text_field EmailField
// helper: widget_named
let mut empty = Vec::new();

for name in ["{{first}}", "{{second}}"] {
    let filled = widget_named(ui.widgets(), name)
        .and_then(|id| ui.get::<TextField>(id))
        .is_some_and(|field| !field.text().trim().is_empty());

    if !filled {
        empty.push(name);
    }
}

if empty.is_empty() {
    // Every field is filled in: what OK does goes here.
} else {
    let message = format!("Fill in {} first.", empty.join(" and "));

    ui.alert(AlertKind::Warning, "Some fields are empty", &message, &["OK"], 0, |_, _, _| {});
}
