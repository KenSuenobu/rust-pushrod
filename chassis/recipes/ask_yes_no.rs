// title: Ask a yes or no question
// summary: Asks a question with Yes and No buttons, and shows the answer in a label.
// use: pushrod_widgets::alert::AlertExt
// use: pushrod_widgets::alert::AlertKind
// use: pushrod_widgets::text::Text
// widget: label pushrod.text AnswerLabel
// helper: widget_named
ui.alert(
    AlertKind::Question,
    "Delete the note?",
    "A deleted note cannot be brought back.",
    &["Yes", "No"],
    1,
    |_state, ui, button| {
        let answer = if button == 0 {
            "You chose Yes."
        } else {
            "You chose No."
        };

        if let Some(label) =
            widget_named(ui.widgets(), "{{label}}").and_then(|id| ui.get_mut::<Text>(id))
        {
            label.set_text(answer.to_string());
        }
    },
);
