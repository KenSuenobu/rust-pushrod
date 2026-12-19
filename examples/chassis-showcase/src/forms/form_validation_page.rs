//! The `FormValidationPage` form: field errors when a field is left, a summary when OK is
//! pressed, and OK off while invalid.
//!
//! The form holds the fields, the summary, the OK button, and the validation rules themselves:
//! a form file stores each field's validators.  The handlers save the form and switch whether
//! OK is disabled while the form shows an error.

use crate::app::AppState;
use crate::generated::ids::form_validation_page as w;
use pushrod::engine::Ui;
use pushrod::form::validation::{FormValidation, Validator};
use pushrod::widget::WidgetId;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// What an email address must look like: something, `@`, something, a dot, something.
const EMAIL: &str = r"[^@\s]+@[^@\s]+\.[^@\s]+";

/// The page's name in the page list.
const PAGE: &str = "Form Validation";

/// Builds the form's rules, as the form file holds them.
///
/// # Arguments
///
/// * `form` - The root of the loaded form: a form file's rules belong to the form's root.
/// * `name` - The Name field.
/// * `email` - The Email field.
/// * `disable_ok` - Whether OK is disabled while the form shows an error.
///
/// # Returns
///
/// The validation to hand to the widget tree.
fn validation(form: WidgetId, name: WidgetId, email: WidgetId, disable_ok: bool) -> FormValidation {
    let email_check = Validator::pattern(EMAIL, "Enter a whole address, like jo@example.com")
        .map(|v| vec![v.with_summary("Email is not a whole address")])
        .unwrap_or_default();

    FormValidation::new(form)
        .disable_default_when_invalid(disable_ok)
        .field(name, vec![Validator::required("Name is required")])
        .field(email, email_check)
}

/// "Disable OK while the form shows an error" was checked or cleared: the rules are set again
/// with the new choice.
pub fn on_disable_ok_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    let (Some(form), Some(name), Some(email)) = (
        state.page_form_root(PAGE),
        state.widget(w::NAME),
        state.widget(w::EMAIL),
    ) else {
        return;
    };

    ui.widgets().remove_validation(form);
    ui.widgets()
        .set_validation(validation(form, name, email, checked));
}

/// OK was clicked: the form is checked, and the status line says what was saved or why not.
pub fn on_ok_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    let Some(form) = state.page_form_root(PAGE) else {
        return;
    };
    let text = match ui.widgets().validate_form(form) {
        Ok(0) => {
            let read = |index| {
                state
                    .widget(index)
                    .and_then(|id| ui.get::<TextField>(id))
                    .map(TextField::text)
                    .unwrap_or_default()
            };

            format!("Saved {} <{}>", read(w::NAME), read(w::EMAIL))
        }
        Ok(count) => format!("Not saved: {count} fields need fixing"),
        Err(_) => return,
    };

    if let Some(status) = state
        .widget(w::STATUS)
        .and_then(|id| ui.get_mut::<Text>(id))
    {
        status.set_text(text);
    }
}
