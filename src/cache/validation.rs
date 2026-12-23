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

//! # Form validation at run time
//!
//! The `WidgetCache` side of [`crate::form::validation`]: it checks a form's fields when the
//! events of each batch say they changed or were left, marks them, keeps the default button
//! disabled while the form shows an error, and refuses to close a dialog whose form is invalid.

use super::WidgetCache;
use crate::error::{Error, Result};
use crate::event::{EngineEvent, Event};
use crate::form::validation::{
    FormValidation, ValidationError, When, missing_check_message, missing_checks_error,
};
use crate::registry::PropertyValue;
use crate::resource::Resources;
use crate::widget::{Behavior, WidgetId};

/// One validated form and what it currently shows.
#[derive(Debug, Clone)]
pub(super) struct FormState {
    /// The form's fields and checks.
    form: FormValidation,
    /// The errors the fields show, in field order.
    errors: Vec<ValidationError>,
    /// Whether the form has been submitted, so its summary lists the errors.
    submitted: bool,
    /// The fields the user has changed: leaving a field checks it only once it was edited.
    edited: Vec<WidgetId>,
    /// The default button this validation disabled, to enable again when the form is valid.
    disabled_default: Option<WidgetId>,
    /// Whether the form's first check has run, which reports its custom checks with no function.
    checked_once: bool,
}

/// How a field came to be checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trigger {
    /// Its value changed.
    Change,
    /// The user left it.
    Leave,
}

impl WidgetCache {
    /// Validates a form: from now on its fields are checked as the user edits them (see
    /// [`crate::form::validation`]).  Replaces any validation the same root had, clearing what
    /// it showed.  Messages that are string resources show [`MISSING_MESSAGE`] until resolved;
    /// `Engine::set_validation` resolves them.
    ///
    /// [`MISSING_MESSAGE`]: crate::form::validation::MISSING_MESSAGE
    ///
    /// # Arguments
    ///
    /// * `form` - The form's validation.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::cache::WidgetCache;
    /// use pushrod::form::validation::{FormValidation, Validator};
    /// use pushrod::geometry::size;
    /// use pushrod::root_widget::RootWidget;
    ///
    /// let mut cache = WidgetCache::new();
    /// cache.add(Box::new(RootWidget::new(size(320, 200))));
    /// let dialog = cache.add(Box::new(RootWidget::new(size(100, 100))));
    ///
    /// cache.set_validation(FormValidation::new(dialog).field(dialog, vec![Validator::required("Required")]));
    ///
    /// assert!(cache.validation(dialog).is_some());
    /// ```
    pub fn set_validation(&mut self, form: FormValidation) {
        let root = form.root();

        self.remove_validation(root);
        self.validations.push(FormState {
            form,
            errors: Vec::new(),
            submitted: false,
            edited: Vec::new(),
            disabled_default: None,
            checked_once: false,
        });
    }

    /// Stops validating a form: its fields' errors are cleared, its summary emptied, and its
    /// default button enabled again if validation had disabled it.
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root.
    ///
    /// # Returns
    ///
    /// The form's validation, or `None` if it had none.
    pub fn remove_validation(&mut self, root: WidgetId) -> Option<FormValidation> {
        let index = self
            .validations
            .iter()
            .position(|s| s.form.root() == root)?;
        let state = self.validations.remove(index);

        for error in &state.errors {
            if let Some(widget) = self.get_mut(error.id) {
                widget.set_validation_message(None);
                widget.set_invalidated(true);
            }
        }

        if state.submitted {
            self.show_summary(root, &[]);
        }

        if let Some(button) = state.disabled_default
            && let Some(widget) = self.get_mut(button)
        {
            widget.set_enabled(true);
        }

        Some(state.form)
    }

    /// Returns a form's validation.
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root.
    ///
    /// # Returns
    ///
    /// The validation, or `None` if the form has none.
    pub fn validation(&self, root: WidgetId) -> Option<&FormValidation> {
        self.validations
            .iter()
            .find(|s| s.form.root() == root)
            .map(|s| &s.form)
    }

    /// Returns a form's validation for changing, such as binding a custom check with
    /// [`FormValidation::bind_custom`] after loading a form.
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root.
    ///
    /// # Returns
    ///
    /// The validation, or `None` if the form has none.
    pub fn validation_mut(&mut self, root: WidgetId) -> Option<&mut FormValidation> {
        self.validations
            .iter_mut()
            .find(|s| s.form.root() == root)
            .map(|s| &mut s.form)
    }

    /// Returns every validated form.
    ///
    /// # Returns
    ///
    /// The validations, in the order they were set.
    pub fn validations(&self) -> Vec<&FormValidation> {
        self.validations.iter().map(|s| &s.form).collect()
    }

    /// Returns the errors a form's fields show now.
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root.
    ///
    /// # Returns
    ///
    /// The errors, in field order; empty if the form shows none or has no validation.
    pub fn validation_errors(&self, root: WidgetId) -> Vec<ValidationError> {
        self.validations
            .iter()
            .find(|s| s.form.root() == root)
            .map(|s| s.errors.clone())
            .unwrap_or_default()
    }

    /// Returns whether a widget was disabled by validation (it is a form's default button and
    /// the form shows an error).
    ///
    /// # Arguments
    ///
    /// * `id` - The widget.
    ///
    /// # Returns
    ///
    /// `true` if validation disabled it.
    pub fn disabled_by_validation(&self, id: WidgetId) -> bool {
        self.validations
            .iter()
            .any(|s| s.disabled_default == Some(id))
    }

    /// Submits a form: checks every field whatever its timing, marks each invalid field, shows
    /// the summary, and focuses the first invalid field.  Queues
    /// [`EngineEvent::ValidationFailed`] when any field is invalid.  Pressing a dialog's default
    /// button does this before the dialog closes, and keeps it open on failure.
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root.
    ///
    /// # Returns
    ///
    /// How many fields are invalid; `0` means the form may be accepted.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`] if the form has no validation.
    pub fn validate_form(&mut self, root: WidgetId) -> Result<usize> {
        let index = self
            .validations
            .iter()
            .position(|s| s.form.root() == root)
            .ok_or(Error::UnknownWidget { id: root })?;
        let fields: Vec<WidgetId> = self.validations[index]
            .form
            .fields()
            .iter()
            .map(|f| f.id)
            .collect();

        self.validations[index].submitted = true;

        for id in fields {
            self.check_field(index, id);
        }

        self.refresh_form(index);

        let errors = self.validations[index].errors.clone();

        if !errors.is_empty() {
            self.queue_event(Event::Engine(EngineEvent::ValidationFailed {
                count: errors.len(),
            }));

            // The first invalid field in the form's tree order takes the focus.
            let order = self.subtree(root);

            if let Some(first) = order.iter().find(|id| errors.iter().any(|e| e.id == **id)) {
                self.set_focus(*first);
            }
        }

        Ok(errors.len())
    }

    /// Looks every validation message up in the resources and shows the new texts.
    ///
    /// # Arguments
    ///
    /// * `resources` - The loaded resources.
    pub fn resolve_validation(&mut self, resources: &Resources) {
        for index in 0..self.validations.len() {
            self.validations[index].form.resolve(resources);

            let shown: Vec<WidgetId> = self.validations[index]
                .errors
                .iter()
                .map(|e| e.id)
                .collect();

            for id in shown {
                self.check_field(index, id);
            }

            self.refresh_form(index);
        }
    }

    /// Checks the fields that a batch of events changed or left, by each field's timing.
    /// Leaving a field checks it only once the user has changed it, so tabbing through an empty
    /// form marks nothing (the submit check catches what was skipped).  A field that shows an
    /// error is checked on every change, and so is a field whose
    /// [`Rule::Matches`](crate::form::validation::Rule::Matches) compares with a changed field
    /// once it has been checked.
    ///
    /// # Arguments
    ///
    /// * `events` - The events the `Widget`s generated, in order.
    pub(super) fn validate_on(&mut self, events: &[Event]) {
        if self.validations.is_empty() {
            return;
        }

        for event in events {
            let (id, trigger) = match event {
                Event::TextChanged { id }
                | Event::ValueChanged { id }
                | Event::SelectionChanged { id }
                | Event::Toggled { id, .. } => (*id, Trigger::Change),
                Event::EditingFinished { id } => (*id, Trigger::Leave),
                _ => continue,
            };

            for index in 0..self.validations.len() {
                let state = &mut self.validations[index];
                let validated = state.form.get(id).is_some();
                let dependents: Vec<WidgetId> = state
                    .form
                    .dependents(id)
                    .into_iter()
                    .filter(|d| state.errors.iter().any(|e| e.id == *d))
                    .collect();

                if !validated && dependents.is_empty() {
                    continue;
                }

                if validated && trigger == Trigger::Change && !state.edited.contains(&id) {
                    state.edited.push(id);
                }

                let shows_error = state.errors.iter().any(|e| e.id == id);
                let edited = state.edited.contains(&id);
                let wanted = validated
                    && match (state.form.timing_of(id), trigger) {
                        (_, Trigger::Change) if shows_error => true,
                        (When::OnChange, Trigger::Change) => true,
                        (When::OnChange | When::OnLeave, Trigger::Leave) => edited,
                        _ => false,
                    };

                if wanted {
                    self.check_field(index, id);
                }

                for dependent in dependents {
                    self.check_field(index, dependent);
                }

                self.refresh_form(index);
            }
        }
    }

    /// Whether a dismissing `Widget` may close its dialog: a form's default button may only when
    /// submitting the form finds no errors.
    ///
    /// # Arguments
    ///
    /// * `id` - The dismissing `Widget`.
    ///
    /// # Returns
    ///
    /// `false` if `id` is the default button of a validated form that is invalid.
    pub(super) fn submit_allows(&mut self, id: WidgetId) -> bool {
        let is_default = self
            .get(id)
            .is_some_and(|w| w.behavior().contains(Behavior::DEFAULT_ACTION));

        if !is_default {
            return true;
        }

        let ancestors = self.ancestors(id);
        let roots: Vec<WidgetId> = self
            .validations
            .iter()
            .map(|s| s.form.root())
            .filter(|root| *root == id || ancestors.contains(root))
            .collect();

        roots
            .into_iter()
            .all(|root| self.validate_form(root).is_ok_and(|count| count == 0))
    }

    /// Forgets the validation of a form whose root was removed, and drops removed fields from
    /// what the others show.
    ///
    /// # Arguments
    ///
    /// * `id` - A removed `Widget`.
    pub(super) fn forget_validation(&mut self, id: WidgetId) {
        self.validations.retain(|s| s.form.root() != id);

        for state in &mut self.validations {
            state.errors.retain(|e| e.id != id);

            if state.disabled_default == Some(id) {
                state.disabled_default = None;
            }
        }
    }

    /// Checks one field of a form and shows the result: tells the field its message, and queues
    /// [`EngineEvent::ValidationChanged`] when its validity or message changed.
    ///
    /// # Arguments
    ///
    /// * `index` - The form's index in `validations`.
    /// * `id` - The field.
    fn check_field(&mut self, index: usize, id: WidgetId) {
        self.report_missing_checks(index);

        let value = self.field_value(id);
        let read = |other: WidgetId| Some(self.field_value(other));
        let form = &self.validations[index].form;
        let error = form.check(id, &value, Some(&read)).and_then(|n| {
            form.get(id).map(|field| {
                let validator = &field.validators[n];

                match validator.rule().unbound_name() {
                    Some(name) => ValidationError {
                        id,
                        message: missing_check_message(name),
                        summary: missing_check_message(name),
                    },
                    None => ValidationError {
                        id,
                        message: validator.text().to_string(),
                        summary: validator.summary_text().to_string(),
                    },
                }
            })
        });
        let state = &mut self.validations[index];
        let before = state.errors.iter().position(|e| e.id == id);
        let changed = match (before, &error) {
            (None, None) => false,
            (Some(n), Some(new)) => state.errors[n] != *new,
            _ => true,
        };

        if !changed {
            return;
        }

        match (before, &error) {
            (Some(n), Some(new)) => state.errors[n] = new.clone(),
            (Some(n), None) => {
                state.errors.remove(n);
            }
            (None, Some(new)) => {
                // Keep the errors in field order.
                let order: Vec<WidgetId> = state.form.fields().iter().map(|f| f.id).collect();
                let rank = |field: WidgetId| order.iter().position(|f| *f == field);
                let at = state
                    .errors
                    .iter()
                    .position(|e| rank(e.id) > rank(id))
                    .unwrap_or(state.errors.len());

                state.errors.insert(at, new.clone());
            }
            (None, None) => {}
        }

        let message = error.as_ref().map(|e| e.message.clone());

        if let Some(widget) = self.get_mut(id) {
            widget.set_validation_message(message.as_deref());
            widget.set_invalidated(true);
        }

        self.queue_event(Event::Engine(EngineEvent::ValidationChanged {
            id,
            valid: error.is_none(),
            message: message.unwrap_or_default(),
        }));
    }

    /// Runs once, at a form's first check: when any of its custom checks has no function, queues
    /// an [`EngineEvent::Error`] naming the form, each field and check, and checks those fields,
    /// so each shows that its check is missing and the default button is disabled.
    ///
    /// # Arguments
    ///
    /// * `index` - The form's index in `validations`.
    fn report_missing_checks(&mut self, index: usize) {
        if self.validations[index].checked_once {
            return;
        }

        self.validations[index].checked_once = true;

        let form = &self.validations[index].form;
        let missing = form.unbound_checks();

        if missing.is_empty() {
            return;
        }

        let root = form.root();
        let form_name = form.name().map(str::to_string).unwrap_or_else(|| {
            self.get(root)
                .and_then(|w| w.name().map(str::to_string))
                .unwrap_or_else(|| format!("form {root}"))
        });
        let named: Vec<(String, String)> = missing
            .iter()
            .map(|(field, check)| {
                let label = self
                    .get(*field)
                    .and_then(|w| w.name().map(str::to_string))
                    .unwrap_or_else(|| format!("widget {field}"));

                (label, check.clone())
            })
            .collect();

        self.queue_event(Event::Engine(EngineEvent::Error {
            error: missing_checks_error(&form_name, &named),
        }));

        let mut fields: Vec<WidgetId> = missing.into_iter().map(|(field, _)| field).collect();

        fields.dedup();

        for field in fields {
            self.check_field(index, field);
        }

        self.refresh_form(index);
    }

    /// Brings a form's default button and summary up to date with its errors.
    ///
    /// # Arguments
    ///
    /// * `index` - The form's index in `validations`.
    fn refresh_form(&mut self, index: usize) {
        let root = self.validations[index].form.root();
        let invalid = !self.validations[index].errors.is_empty();

        if self.validations[index].form.disables_default_when_invalid() {
            match self.validations[index].disabled_default {
                Some(button) if !invalid => {
                    if let Some(widget) = self.get_mut(button) {
                        widget.set_enabled(true);
                    }

                    self.validations[index].disabled_default = None;
                }
                None if invalid => {
                    let button = self.subtree(root).into_iter().find(|id| {
                        self.get(*id).is_some_and(|w| {
                            w.behavior().contains(Behavior::DEFAULT_ACTION) && w.is_enabled()
                        })
                    });

                    if let Some(button) = button
                        && let Some(widget) = self.get_mut(button)
                    {
                        widget.set_enabled(false);
                        self.validations[index].disabled_default = Some(button);
                    }
                }
                _ => {}
            }
        }

        if self.validations[index].submitted {
            let errors = self.validations[index].errors.clone();

            self.show_summary(root, &errors);
        }
    }

    /// Gives every `Widget` of a form the errors to list (an error summary shows them).
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root.
    /// * `errors` - The errors.
    fn show_summary(&mut self, root: WidgetId, errors: &[ValidationError]) {
        for id in self.subtree(root) {
            if let Some(widget) = self.get_mut(id) {
                widget.set_validation_errors(errors);
            }
        }
    }

    /// Reads a field's value as text: its `text` property, else `value`, else `checked`.
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    ///
    /// # Returns
    ///
    /// The value; empty for an unchecked check box or a widget with none of these properties.
    fn field_value(&self, id: WidgetId) -> String {
        let Some(widget) = self.get(id) else {
            return String::new();
        };
        let properties = widget.properties();
        let find = |name: &str| {
            properties
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.value.clone())
        };

        match find("text")
            .or_else(|| find("value"))
            .or_else(|| find("checked"))
        {
            Some(PropertyValue::Text(text)) => text,
            Some(PropertyValue::Int(n)) => n.to_string(),
            Some(PropertyValue::Float(n)) => n.to_string(),
            Some(PropertyValue::Bool(true)) => "true".to_string(),
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::validation::Validator;
    use crate::geometry::size;
    use crate::root_widget::RootWidget;

    fn cache_with_root() -> (WidgetCache, WidgetId) {
        let mut cache = WidgetCache::new();

        cache.add(Box::new(RootWidget::new(size(320, 200))));

        let form = cache.add(Box::new(RootWidget::new(size(100, 100))));

        (cache, form)
    }

    #[test]
    fn set_replace_and_remove() {
        let (mut cache, form) = cache_with_root();

        assert!(cache.validation(form).is_none());

        cache.set_validation(FormValidation::new(form));
        cache.set_validation(FormValidation::new(form).when(When::OnChange));

        assert_eq!(cache.validations().len(), 1);
        assert_eq!(cache.validation(form).unwrap().timing(), When::OnChange);

        cache
            .validation_mut(form)
            .unwrap()
            .bind_custom("x", |_| true);
        assert!(cache.remove_validation(form).is_some());
        assert!(cache.remove_validation(form).is_none());
    }

    /// A custom check with no function.
    fn unbound(name: &str) -> Validator {
        Validator::new(
            crate::form::validation::Rule::Custom {
                name: name.into(),
                check: None,
            },
            "Too weak",
        )
    }

    /// A form with a named field and an OK button.
    fn login_form() -> (WidgetCache, WidgetId, WidgetId, WidgetId) {
        let (mut cache, form) = cache_with_root();
        let field = cache.add_child(form, Box::new(RootWidget::new(size(50, 20))));
        let ok = cache.add_child(form, Box::new(RootWidget::new(size(50, 20))));

        cache.get_mut(field).unwrap().set_name(Some("PASSWORD"));
        cache
            .get_mut(ok)
            .unwrap()
            .set_behavior(Behavior::DEFAULT_ACTION);

        (cache, form, field, ok)
    }

    /// Returns the messages of the queued `EngineEvent::Error`s.
    fn errors(events: &[Event]) -> Vec<String> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Engine(EngineEvent::Error { error }) => Some(error.to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_missing_check_is_reported_at_the_first_check_and_keeps_ok_off() {
        let (mut cache, form, field, ok) = login_form();

        cache.set_validation(
            FormValidation::new(form)
                .named("Login")
                .when(When::OnChange)
                .field(field, vec![unbound("strong")]),
        );
        cache.take_pending_events();
        cache.validate_on(&[Event::TextChanged { id: field }]);

        let events = cache.take_pending_events();

        assert_eq!(
            errors(&events),
            vec![
                "form file \"Login\": field PASSWORD: custom check \"strong\" has no function"
                    .to_string()
            ]
        );
        assert_eq!(
            cache.validation_errors(form)[0].message,
            "Check \"strong\" is missing"
        );
        assert!(!cache.get(ok).unwrap().is_enabled());
        assert!(cache.disabled_by_validation(ok));

        // Binding the check afterwards lets the next check pass; the error is not repeated.
        cache
            .validation_mut(form)
            .unwrap()
            .bind_custom("strong", |_| true);
        cache.validate_on(&[Event::TextChanged { id: field }]);

        assert!(errors(&cache.take_pending_events()).is_empty());
        assert!(cache.validation_errors(form).is_empty());
        assert!(cache.get(ok).unwrap().is_enabled());
    }

    #[test]
    fn submitting_names_an_unnamed_form_by_its_root() {
        let (mut cache, form, field, ok) = login_form();

        cache.set_validation(FormValidation::new(form).field(field, vec![unbound("strong")]));
        cache.take_pending_events();

        assert_eq!(cache.validate_form(form).unwrap(), 1);
        assert!(!cache.submit_allows(ok));

        let reported = errors(&cache.take_pending_events());

        assert_eq!(reported.len(), 1);
        assert!(reported[0].contains(&format!("\"form {form}\"")));
        assert!(reported[0].contains("PASSWORD"));
        assert!(reported[0].contains("strong"));
    }

    #[test]
    fn a_bound_form_reports_nothing() {
        let (mut cache, form, field, _) = login_form();

        cache.set_validation(
            FormValidation::new(form)
                .when(When::OnChange)
                .field(field, vec![Validator::custom("strong", |_| true, "x")]),
        );
        cache.take_pending_events();
        cache.validate_on(&[Event::TextChanged { id: field }]);

        assert!(errors(&cache.take_pending_events()).is_empty());
        assert!(cache.validation_errors(form).is_empty());
    }

    #[test]
    fn validate_form_needs_a_validation() {
        let (mut cache, form) = cache_with_root();

        assert!(cache.validate_form(form).is_err());
    }

    #[test]
    fn submitting_reports_failures() {
        let (mut cache, form) = cache_with_root();

        // A root widget has no text, so a required check on it fails.
        cache.set_validation(
            FormValidation::new(form).field(form, vec![Validator::required("Required")]),
        );

        assert_eq!(cache.validate_form(form).unwrap(), 1);
        assert_eq!(cache.validation_errors(form)[0].message, "Required");

        let events = cache.take_pending_events();

        assert!(events.iter().any(|e| matches!(
            e,
            Event::Engine(EngineEvent::ValidationChanged { valid: false, .. })
        )));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Engine(EngineEvent::ValidationFailed { count: 1 })))
        );

        cache.forget_validation(form);
        assert!(cache.validation(form).is_none());
    }
}
