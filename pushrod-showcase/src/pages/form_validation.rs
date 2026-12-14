// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! The Form Validation page: a required name and an email address, checked when the field is
//! left, with an error summary and an OK that stays off while the form shows an error.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::form::validation::{FormValidation, Validator};
use pushrod::geometry::size;
use pushrod::layout::{Align, FormLayout, Margin};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::validation_summary::ValidationSummary;

/// A whole email address: something, `@`, a name, a dot, and more.
const EMAIL: &str = r"[^@\s]+@[^@\s]+\.[^@\s]+";

/// The gray of the form, as in the mockup.
const FORM_GRAY: Color = Color::RGB(236, 236, 236);

/// Form validation: leave a field to check it, press OK to check them all.
pub struct FormValidationPage;

impl Page for FormValidationPage {
    fn name(&self) -> &'static str {
        "Form Validation"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.validation_summary"]
    }

    fn group(&self) -> Group {
        Group::Forms
    }

    fn description(&self) -> &'static str {
        "Field errors when a field is left, a summary when OK is pressed, and OK off while invalid."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 330));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Type an incomplete address, then leave the field",
        );

        let mut form = Panel::new().at(10, 34).size(360, 230);

        form.set_color(FORM_GRAY);

        let form = ui.widgets().add_child(root, Box::new(form));
        let summary = ui
            .widgets()
            .add_child(form, Box::new(ValidationSummary::new().width(340)));
        let name_label = ui
            .widgets()
            .add_child(form, Box::new(Text::new("Name:").size(50, 26)));
        let name = ui
            .widgets()
            .add_child(form, Box::new(TextField::new().size(240, 26)));
        let email_label = ui
            .widgets()
            .add_child(form, Box::new(Text::new("Email:").size(50, 26)));
        let email = ui
            .widgets()
            .add_child(form, Box::new(TextField::new().size(240, 26)));

        // A form layout's full rows fill the width, so OK sits at the right of a button bar.
        let mut bar = Panel::new().size(340, 32);

        bar.set_color(FORM_GRAY);

        let bar = ui.widgets().add_child(form, Box::new(bar));

        ui.widgets().add_child(
            bar,
            Box::new(Button::new("OK").default_action().at(244, 0).size(96, 32)),
        );

        let mut layout = FormLayout::new()
            .spacing(6)
            .column_spacing(6)
            .label_align(Align::Start)
            .margins(Margin::all(10));

        layout
            .add_full_row(summary)
            .add_row(name_label, name)
            .add_row(email_label, email)
            .add_full_row(bar);

        if let Some(panel) = ui.widgets().get_mut(form) {
            panel.set_layout(Box::new(layout));
        }

        ui.widgets()
            .set_validation(validation(form, name, email, true));

        let mut disable_ok = CheckBox::new("Disable OK while the form shows an error")
            .at(10, 274)
            .size(360, 20);

        disable_ok.set_checked(true);
        ui.widgets().add_child(root, Box::new(disable_ok));
        ui.widgets().add_child(
            root,
            Box::new(Text::new("Press OK to save").at(10, 300).size(480, 18)),
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(form) = first_of::<Panel>(ui, root) else {
            return;
        };
        let fields: Vec<WidgetId> = ui
            .widgets()
            .children_of(form)
            .to_vec()
            .into_iter()
            .filter(|c| ui.get::<TextField>(*c).is_some())
            .collect();
        let [name, email] = fields[..] else {
            return;
        };

        match event {
            Event::Toggled { id, checked } if last_of::<CheckBox>(ui, root) == Some(*id) => {
                ui.widgets().remove_validation(form);
                ui.widgets()
                    .set_validation(validation(form, name, email, *checked));
            }
            Event::Clicked { id, .. } if ui.get::<Button>(*id).is_some() => {
                let text = match ui.widgets().validate_form(form) {
                    Ok(0) => {
                        let read = |id| {
                            ui.get::<TextField>(id)
                                .map(TextField::text)
                                .unwrap_or_default()
                        };

                        format!("Saved {} <{}>", read(name), read(email))
                    }
                    Ok(count) => format!("Not saved: {count} fields need fixing"),
                    Err(_) => return,
                };

                if let Some(status) = last_of::<Text>(ui, root).and_then(|t| ui.get_mut::<Text>(t))
                {
                    status.set_text(text);
                }
            }
            _ => {}
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("form_validation.rs")
    }
}

/// The page's validation: a required name and a whole email address.
///
/// # Arguments
///
/// * `form` - The form's panel.
/// * `name` - The name field.
/// * `email` - The email field.
/// * `disable_ok` - Whether OK is off while the form shows an error.
///
/// # Returns
///
/// The validation.
fn validation(form: WidgetId, name: WidgetId, email: WidgetId, disable_ok: bool) -> FormValidation {
    let email_check = Validator::pattern(EMAIL, "Enter a whole address, like jo@example.com")
        .map(|v| vec![v.with_summary("Email is not a whole address")])
        .unwrap_or_default();

    FormValidation::new(form)
        .disable_default_when_invalid(disable_ok)
        .field(name, vec![Validator::required("Name is required")])
        .field(email, email_check)
}

/// Returns the first child of `root` of a type.
fn first_of<T: Widget>(ui: &mut ShowcaseUi<'_>, root: WidgetId) -> Option<WidgetId> {
    let children = ui.widgets().children_of(root).to_vec();

    children.into_iter().find(|c| ui.get::<T>(*c).is_some())
}

/// Returns the last child of `root` of a type.
fn last_of<T: Widget>(ui: &mut ShowcaseUi<'_>, root: WidgetId) -> Option<WidgetId> {
    let children = ui.widgets().children_of(root).to_vec();

    children
        .into_iter()
        .rev()
        .find(|c| ui.get::<T>(*c).is_some())
}
