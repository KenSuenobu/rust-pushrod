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

//! # Form validation
//!
//! Ties the fields of a form together: each field can carry [`Validator`]s, each with a message
//! that says what is wrong.  A [`FormValidation`] lists the fields of one form (the widgets under
//! one root, usually a dialog), and when to check them ([`When`]).  Give it to the engine with
//! `Engine::set_validation`; from then on:
//!
//! * **Checking:** a field is checked when the user leaves it ([`When::OnLeave`], the default: never
//!   while the user is still typing), on every change ([`When::OnChange`]), or only when the form
//!   is submitted ([`When::OnSubmit`]).  The form sets the default; a field can override it.  A
//!   field that shows an error is checked again on every change, so the error goes away as soon
//!   as it is fixed.
//! * **Marking:** an invalid field is told its message with
//!   [`Widget::set_validation_message`](crate::widget::Widget::set_validation_message): a text field
//!   draws a two-pixel outline in [`Color::ERROR`](crate::color::Color::ERROR) and the message
//!   below the edit box, and adds it to its accessible description.
//! * **Summary:** after a submit, every widget of the form is given the list of errors with
//!   [`Widget::set_validation_errors`](crate::widget::Widget::set_validation_errors); a
//!   `ValidationSummary` widget lists them, and clicking one focuses its field.
//! * **The default button:** while any field of the form shows an error, its
//!   [`Behavior::DEFAULT_ACTION`](crate::widget::Behavior::DEFAULT_ACTION) widget (OK) is disabled
//!   ([`FormValidation::disable_default_when_invalid`], on by default).  Pressing it checks every
//!   field ([`When::OnSubmit`]): if any is invalid, the dialog stays open, every error is marked,
//!   the summary shows, and the first invalid field takes the focus.
//! * **Events:** `EngineEvent::ValidationChanged { id, valid, message }` when a field becomes valid
//!   or invalid (or its message changes), and `EngineEvent::ValidationFailed { count }` when a
//!   submit finds errors.
//!
//! Every value is read as text from the widget's `text` property, else its `value` property, else
//! its `checked` property (`"true"` when checked, empty when not).  An empty value passes every
//! check except [`Rule::Required`], so a field that may be left blank needs no special case.
//!
//! Messages are [`Message::Text`] or a string resource ([`Message::Resource`]), so they can be
//! translated: `Engine::set_validation` and `Engine::set_resources` look the strings up.
//!
//! Validators are stored in form files with the widgets they belong to (`docs/FORM_FORMAT.md`,
//! property tags 4 and 5), so loading a form installs its validation, and `FormWriter` saves it.
//! A [`Rule::Custom`] check is stored by name only.  Give its function before loading, with
//! `Engine::register_check` (loading then fails, naming every check still missing), or bind it
//! after loading, with [`FormValidation::bind_custom`].  A check with no function never accepts a
//! value: its field shows `Check "name" is missing`, the default button stays disabled, and the
//! form's first check reports the missing names as an `EngineEvent::Error`.
//!
//! ```
//! use pushrod::form::validation::{FormValidation, Validator, When};
//!
//! let (name, email) = (2, 3);
//! let form = FormValidation::new(1)
//!     .field(name, vec![Validator::required("Name is required")])
//!     .field(
//!         email,
//!         vec![Validator::pattern(r"[^@\s]+@[^@\s]+\.[^@\s]+", "Enter a whole address, like jo@example.com")
//!             .unwrap()
//!             .with_summary("Email is not a whole address")],
//!     )
//!     .field_when(email, When::OnLeave);
//!
//! assert_eq!(form.check(name, "", None), Some(0));
//! assert_eq!(form.check(email, "jo@example.com", None), None);
//! ```

use super::format::{FormValue, NO_OBJECT, ValidationSettingsRecord, ValidatorRecord};
use crate::error::{Error, Result};
use crate::resource::{Resources, StringId};
use crate::widget::WidgetId;
use regex::Regex;
use std::fmt;
use std::rc::Rc;

/// The text shown for a [`Message::Resource`] whose string is not in the loaded resources.
pub const MISSING_MESSAGE: &str = "Invalid value";

/// When a field is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum When {
    /// When the user leaves the field (it emits `EditingFinished`), never while typing.
    #[default]
    OnLeave,
    /// After every change, and when the user leaves the field.
    OnChange,
    /// Only when the form is submitted (its default button is pressed, or
    /// `WidgetCache::validate_form` is called).
    OnSubmit,
}

impl When {
    /// Returns the code a form file stores for this timing.
    ///
    /// # Returns
    ///
    /// `0` on leave, `1` on change, `2` on submit.
    pub fn code(self) -> u8 {
        match self {
            When::OnLeave => 0,
            When::OnChange => 1,
            When::OnSubmit => 2,
        }
    }

    /// Returns the timing a form file code stands for.
    ///
    /// # Arguments
    ///
    /// * `code` - The stored code.
    ///
    /// # Returns
    ///
    /// The timing, or `None` for a code this version does not define.
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(When::OnLeave),
            1 => Some(When::OnChange),
            2 => Some(When::OnSubmit),
            _ => None,
        }
    }
}

/// The text a validator shows when its check fails.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Message {
    /// The text itself.
    Text(String),
    /// A string resource, looked up in the engine's resources so it can be translated.
    Resource(StringId),
}

impl Message {
    /// Returns the text of the message.
    ///
    /// # Arguments
    ///
    /// * `resources` - The loaded resources, for [`Message::Resource`].
    ///
    /// # Returns
    ///
    /// The text, or [`MISSING_MESSAGE`] for a resource that is not loaded.
    pub fn resolve(&self, resources: &Resources) -> String {
        match self {
            Message::Text(text) => text.clone(),
            Message::Resource(id) => resources
                .string(*id)
                .map_or_else(|| MISSING_MESSAGE.to_string(), str::to_string),
        }
    }

    /// Returns the text of the message without resources.
    ///
    /// # Returns
    ///
    /// The text of a [`Message::Text`], or [`MISSING_MESSAGE`] for a resource.
    fn plain(&self) -> String {
        match self {
            Message::Text(text) => text.clone(),
            Message::Resource(_) => MISSING_MESSAGE.to_string(),
        }
    }

    /// Converts the message to a form file value.
    ///
    /// # Returns
    ///
    /// A text or string resource value.
    fn to_form(&self) -> FormValue {
        match self {
            Message::Text(text) => FormValue::Text(text.clone()),
            Message::Resource(id) => FormValue::String(id.get()),
        }
    }

    /// Converts a form file value to a message.
    ///
    /// # Arguments
    ///
    /// * `value` - A text or string resource value.
    ///
    /// # Returns
    ///
    /// The message, or `None` for any other kind of value.
    fn from_form(value: &FormValue) -> Option<Self> {
        match value {
            FormValue::Text(text) => Some(Message::Text(text.clone())),
            FormValue::String(id) => Some(Message::Resource(StringId(*id))),
            _ => None,
        }
    }
}

impl From<&str> for Message {
    /// Makes a text message.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// [`Message::Text`].
    fn from(text: &str) -> Self {
        Message::Text(text.to_string())
    }
}

impl From<String> for Message {
    /// Makes a text message.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// [`Message::Text`].
    fn from(text: String) -> Self {
        Message::Text(text)
    }
}

impl From<StringId> for Message {
    /// Makes a string resource message.
    ///
    /// # Arguments
    ///
    /// * `id` - The string's ID.
    ///
    /// # Returns
    ///
    /// [`Message::Resource`].
    fn from(id: StringId) -> Self {
        Message::Resource(id)
    }
}

/// The function of a [`Rule::Custom`] check: `true` when the value is acceptable.
pub type CustomCheck = Rc<dyn Fn(&str) -> bool>;

/// Returns the text a field shows when one of its [`Rule::Custom`] checks has no function.
///
/// # Arguments
///
/// * `name` - The check's name.
///
/// # Returns
///
/// Such as `Check "odd" is missing`.
pub(crate) fn check_missing_text(name: &str) -> String {
    format!("Check {name:?} is missing")
}

/// Returns the text a field shows when one of its [`Rule::Custom`] checks has no function.
///
/// # Arguments
///
/// * `name` - The check's name.
///
/// # Returns
///
/// Such as `Check "odd" is missing`.
#[deprecated(
    since = "1.1.0",
    note = "It is a detail of Pushrod's own forms and has no replacement. It will be removed after 2027-07-15."
)]
pub fn missing_check_message(name: &str) -> String {
    check_missing_text(name)
}

/// Builds the error that reports a form's [`Rule::Custom`] checks with no function.
///
/// # Arguments
///
/// * `form` - The form's name.
/// * `missing` - `(field, check name)` for each check with no function; the field as the form
///   names it, such as its ID symbol.
///
/// # Returns
///
/// An [`Error::FormFile`] naming the form, and each field and check, such as
/// `form file "Login": field PASSWORD: custom check "strong" has no function`.
pub(crate) fn missing_checks_error(form: &str, missing: &[(String, String)]) -> Error {
    let list: Vec<String> = missing
        .iter()
        .map(|(field, check)| format!("field {field}: custom check {check:?} has no function"))
        .collect();

    Error::form_file(form, list.join("; "))
}

/// The functions of [`Rule::Custom`] checks, by name, given before a form is loaded.  See
/// `Engine::register_check`.
#[derive(Clone, Default)]
pub struct CustomChecks {
    checks: Vec<(String, CustomCheck)>,
}

impl fmt::Debug for CustomChecks {
    /// Writes the names of the checks.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

impl CustomChecks {
    /// Creates an empty set of checks.
    ///
    /// # Returns
    ///
    /// The new `CustomChecks`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a check, replacing any of the same name.
    ///
    /// # Arguments
    ///
    /// * `name` - The name the form file stores the check by.
    /// * `check` - Returns `true` when the value is acceptable.
    pub fn add(&mut self, name: &str, check: impl Fn(&str) -> bool + 'static) {
        let check: CustomCheck = Rc::new(check);

        match self.checks.iter_mut().find(|(n, _)| n == name) {
            Some((_, existing)) => *existing = check,
            None => self.checks.push((name.to_string(), check)),
        }
    }

    /// Returns the function of a check.
    ///
    /// # Arguments
    ///
    /// * `name` - The check's name.
    ///
    /// # Returns
    ///
    /// The function, or `None` if no check has that name.
    pub fn get(&self, name: &str) -> Option<&CustomCheck> {
        self.checks.iter().find(|(n, _)| n == name).map(|(_, c)| c)
    }

    /// Returns the names of the checks.
    ///
    /// # Returns
    ///
    /// The names, in the order they were first added.
    pub fn names(&self) -> Vec<&str> {
        self.checks.iter().map(|(n, _)| n.as_str()).collect()
    }

    /// Returns whether there are no checks.
    ///
    /// # Returns
    ///
    /// `true` if none was added.
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty()
    }
}

/// What a validator checks.
#[derive(Clone)]
#[non_exhaustive]
pub enum Rule {
    /// The value is not empty (spaces alone count as empty).
    Required,
    /// The value has from `min` to `max` characters.
    Length {
        /// The fewest characters.
        min: usize,
        /// The most characters.
        max: usize,
    },
    /// The whole value matches a regular expression.
    Pattern(Regex),
    /// The value is a number from `min` to `max`.
    Range {
        /// The smallest value.
        min: f64,
        /// The largest value.
        max: f64,
    },
    /// The value is the same as another field's value (a repeated password).
    Matches(WidgetId),
    /// The application's own check, stored in form files by `name`.
    Custom {
        /// The name the check is stored and bound under.
        name: String,
        /// The check; `None` until bound (such as after loading a form).  A check with no
        /// function accepts no value, not even an empty one.
        check: Option<CustomCheck>,
    },
}

impl fmt::Debug for Rule {
    /// Writes the rule and its parameters; a custom rule shows its name and whether it is bound.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rule::Required => write!(f, "Required"),
            Rule::Length { min, max } => write!(f, "Length({min}, {max})"),
            Rule::Pattern(regex) => write!(f, "Pattern({:?})", regex.as_str()),
            Rule::Range { min, max } => write!(f, "Range({min}, {max})"),
            Rule::Matches(other) => write!(f, "Matches({other})"),
            Rule::Custom { name, check } => {
                write!(f, "Custom({name:?}, bound: {})", check.is_some())
            }
        }
    }
}

impl PartialEq for Rule {
    /// Compares rules by kind and parameters; patterns by their source, custom checks by name.
    ///
    /// # Arguments
    ///
    /// * `other` - The other rule.
    ///
    /// # Returns
    ///
    /// `true` if they check the same thing.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Rule::Required, Rule::Required) => true,
            (Rule::Length { min: a, max: b }, Rule::Length { min: c, max: d }) => a == c && b == d,
            (Rule::Pattern(a), Rule::Pattern(b)) => a.as_str() == b.as_str(),
            (Rule::Range { min: a, max: b }, Rule::Range { min: c, max: d }) => a == c && b == d,
            (Rule::Matches(a), Rule::Matches(b)) => a == b,
            (Rule::Custom { name: a, .. }, Rule::Custom { name: b, .. }) => a == b,
            _ => false,
        }
    }
}

impl Rule {
    /// Returns the code a form file stores for this kind of rule.
    ///
    /// # Returns
    ///
    /// `0` required, `1` length, `2` pattern, `3` range, `4` matches, `5` custom.
    pub fn code(&self) -> u8 {
        match self {
            Rule::Required => 0,
            Rule::Length { .. } => 1,
            Rule::Pattern(_) => 2,
            Rule::Range { .. } => 3,
            Rule::Matches(_) => 4,
            Rule::Custom { .. } => 5,
        }
    }

    /// Checks a value.  An empty value passes every rule except [`Rule::Required`] and a
    /// [`Rule::Custom`] check with no function, which accepts nothing.
    ///
    /// # Arguments
    ///
    /// * `value` - The field's value, as text.
    /// * `other` - The value of the field a [`Rule::Matches`] compares with; `None` when there is
    ///   no such field, which fails the check.
    ///
    /// # Returns
    ///
    /// `true` if the value is acceptable.
    pub fn accepts(&self, value: &str, other: Option<&str>) -> bool {
        match self {
            Rule::Required => return !value.trim().is_empty(),
            Rule::Custom { check: None, .. } => return false,
            _ => {}
        }

        if value.is_empty() {
            return true;
        }

        match self {
            Rule::Required => true,
            Rule::Length { min, max } => {
                let count = value.chars().count();

                count >= *min && count <= *max
            }
            Rule::Pattern(regex) => regex
                .find(value)
                .is_some_and(|m| m.start() == 0 && m.end() == value.len()),
            Rule::Range { min, max } => value
                .trim()
                .parse::<f64>()
                .is_ok_and(|n| n >= *min && n <= *max),
            Rule::Matches(_) => other == Some(value),
            Rule::Custom { check, .. } => check.as_ref().is_some_and(|check| check(value)),
        }
    }

    /// Returns the name of a [`Rule::Custom`] check that has no function.
    ///
    /// # Returns
    ///
    /// The check's name, or `None` for any other rule and for a bound check.
    pub fn unbound_name(&self) -> Option<&str> {
        match self {
            Rule::Custom { name, check: None } => Some(name),
            _ => None,
        }
    }
}

/// One check on a field, with the messages shown when it fails.
#[derive(Debug, Clone, PartialEq)]
pub struct Validator {
    rule: Rule,
    message: Message,
    summary: Option<Message>,
    /// The resolved texts of `message` and `summary`.
    text: String,
    summary_text: Option<String>,
}

impl Validator {
    /// Creates a validator from a rule and its message.
    ///
    /// # Arguments
    ///
    /// * `rule` - What to check.
    /// * `message` - What to say when the check fails: text, or a [`StringId`].
    ///
    /// # Returns
    ///
    /// The new `Validator`.
    pub fn new(rule: Rule, message: impl Into<Message>) -> Self {
        let message = message.into();

        Self {
            rule,
            text: message.plain(),
            message,
            summary: None,
            summary_text: None,
        }
    }

    /// Creates a [`Rule::Required`] validator: the value may not be empty.
    ///
    /// # Arguments
    ///
    /// * `message` - What to say when the field is empty.
    ///
    /// # Returns
    ///
    /// The new `Validator`.
    pub fn required(message: impl Into<Message>) -> Self {
        Self::new(Rule::Required, message)
    }

    /// Creates a [`Rule::Length`] validator.  If `min` is greater than `max` the two are swapped.
    ///
    /// # Arguments
    ///
    /// * `min` - The fewest characters.
    /// * `max` - The most characters (`usize::MAX` for no limit).
    /// * `message` - What to say when the length is wrong.
    ///
    /// # Returns
    ///
    /// The new `Validator`.
    pub fn length(min: usize, max: usize, message: impl Into<Message>) -> Self {
        Self::new(
            Rule::Length {
                min: min.min(max),
                max: min.max(max),
            },
            message,
        )
    }

    /// Creates a [`Rule::Pattern`] validator: the whole value must match `pattern`.
    ///
    /// # Arguments
    ///
    /// * `pattern` - A regular expression (`regex` crate syntax).
    /// * `message` - What to say when the value does not match.
    ///
    /// # Returns
    ///
    /// The new `Validator`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] (for the `pattern` property) if the expression is not valid.
    pub fn pattern(pattern: &str, message: impl Into<Message>) -> Result<Self> {
        let regex = Regex::new(pattern).map_err(|e| Error::property("pattern", e.to_string()))?;

        Ok(Self::new(Rule::Pattern(regex), message))
    }

    /// Creates a [`Rule::Range`] validator.  If `min` is greater than `max` the two are swapped.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    /// * `message` - What to say when the value is not a number in the range.
    ///
    /// # Returns
    ///
    /// The new `Validator`.
    pub fn range(min: f64, max: f64, message: impl Into<Message>) -> Self {
        Self::new(
            Rule::Range {
                min: min.min(max),
                max: min.max(max),
            },
            message,
        )
    }

    /// Creates a [`Rule::Matches`] validator: the value must equal another field's.
    ///
    /// # Arguments
    ///
    /// * `other` - The field to compare with.
    /// * `message` - What to say when the values differ.
    ///
    /// # Returns
    ///
    /// The new `Validator`.
    pub fn matches(other: WidgetId, message: impl Into<Message>) -> Self {
        Self::new(Rule::Matches(other), message)
    }

    /// Creates a [`Rule::Custom`] validator.
    ///
    /// # Arguments
    ///
    /// * `name` - The name the check is stored under in form files.
    /// * `check` - Returns `true` when the value is acceptable.
    /// * `message` - What to say when it is not.
    ///
    /// # Returns
    ///
    /// The new `Validator`.
    pub fn custom(
        name: &str,
        check: impl Fn(&str) -> bool + 'static,
        message: impl Into<Message>,
    ) -> Self {
        Self::new(
            Rule::Custom {
                name: name.to_string(),
                check: Some(Rc::new(check)),
            },
            message,
        )
    }

    /// Gives the validator a shorter text for the summary; the field shows the message.
    ///
    /// # Arguments
    ///
    /// * `summary` - The summary's text, or a [`StringId`].
    ///
    /// # Returns
    ///
    /// The validator.
    pub fn with_summary(mut self, summary: impl Into<Message>) -> Self {
        let summary = summary.into();

        self.summary_text = Some(summary.plain());
        self.summary = Some(summary);
        self
    }

    /// Returns what the validator checks.
    ///
    /// # Returns
    ///
    /// The rule.
    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    /// Returns the message shown under the field.
    ///
    /// # Returns
    ///
    /// The message.
    pub fn message(&self) -> &Message {
        &self.message
    }

    /// Returns the message shown in the summary, if it differs from the field's.
    ///
    /// # Returns
    ///
    /// The summary message, or `None` to use [`Validator::message`].
    pub fn summary(&self) -> Option<&Message> {
        self.summary.as_ref()
    }

    /// Returns the text shown under the field, as last resolved.
    ///
    /// # Returns
    ///
    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the text shown in the summary, as last resolved.
    ///
    /// # Returns
    ///
    /// The summary's text, or the field's text when the validator has none of its own.
    pub fn summary_text(&self) -> &str {
        self.summary_text.as_deref().unwrap_or(&self.text)
    }

    /// Looks the messages up in the resources, so a [`Message::Resource`] shows its text.
    ///
    /// # Arguments
    ///
    /// * `resources` - The loaded resources.
    pub fn resolve(&mut self, resources: &Resources) {
        self.text = self.message.resolve(resources);
        self.summary_text = self.summary.as_ref().map(|s| s.resolve(resources));
    }

    /// Converts the validator to its form file record.
    ///
    /// # Arguments
    ///
    /// * `when` - The field's own timing, or `None` to follow the form.
    /// * `number` - Turns a [`Rule::Matches`] widget into its object number; `None` stores
    ///   [`NO_OBJECT`].
    ///
    /// # Returns
    ///
    /// The record.
    pub fn to_record(
        &self,
        when: Option<When>,
        number: impl Fn(WidgetId) -> Option<u32>,
    ) -> ValidatorRecord {
        let mut record = ValidatorRecord {
            kind: self.rule.code(),
            when: when.map_or(ValidatorRecord::FORM_WHEN, When::code),
            message: self.message.to_form(),
            summary: self.summary.as_ref().map(Message::to_form),
            min: 0.0,
            max: 0.0,
            text: String::new(),
            object: NO_OBJECT,
        };

        match &self.rule {
            Rule::Required => {}
            Rule::Length { min, max } => {
                record.min = *min as f64;
                record.max = *max as f64;
            }
            Rule::Pattern(regex) => record.text = regex.as_str().to_string(),
            Rule::Range { min, max } => {
                record.min = *min;
                record.max = *max;
            }
            Rule::Matches(other) => record.object = number(*other).unwrap_or(NO_OBJECT),
            Rule::Custom { name, .. } => record.text = name.clone(),
        }

        record
    }

    /// Builds a validator from its form file record.  A [`Rule::Matches`] holds the record's
    /// object number until [`FormValidation::remap`] turns it into a widget ID.
    ///
    /// # Arguments
    ///
    /// * `record` - The stored record.
    ///
    /// # Returns
    ///
    /// The validator.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] for an unknown kind, a message that is not text or a string
    /// resource, or a pattern that does not compile.
    pub fn from_record(record: &ValidatorRecord) -> Result<Self> {
        let message = Message::from_form(&record.message)
            .ok_or_else(|| Error::property("validator", "the message is not text"))?;
        let summary = match &record.summary {
            Some(value) => Some(
                Message::from_form(value)
                    .ok_or_else(|| Error::property("validator", "the summary is not text"))?,
            ),
            None => None,
        };
        // A float that does not fit saturates, so `usize::MAX` survives the round trip.
        let count = |n: f64| {
            if n.is_finite() && n > 0.0 {
                n as usize
            } else {
                0
            }
        };
        let count_max = |n: f64| if n.is_nan() { 0 } else { n.max(0.0) as usize };
        let mut validator = match record.kind {
            0 => Validator::required(message),
            1 => Validator::length(count(record.min), count_max(record.max), message),
            2 => Validator::pattern(&record.text, message)?,
            3 => Validator::range(record.min, record.max, message),
            4 => Validator::matches(record.object, message),
            5 => Validator::new(
                Rule::Custom {
                    name: record.text.clone(),
                    check: None,
                },
                message,
            ),
            kind => {
                return Err(Error::property(
                    "validator",
                    format!("unknown validator kind {kind}"),
                ));
            }
        };

        if let Some(summary) = summary {
            validator = validator.with_summary(summary);
        }

        Ok(validator)
    }
}

/// A field's error, as shown under the field and in the summary.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ValidationError {
    /// The field.
    pub id: WidgetId,
    /// The text shown under the field.
    pub message: String,
    /// The text shown in the summary.
    pub summary: String,
}

impl ValidationError {
    /// Builds a field's error.  Fields added in a later 1.x release take their defaults.
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    /// * `message` - The text shown under the field.
    /// * `summary` - The text shown in the summary.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn new(id: WidgetId, message: String, summary: String) -> Self {
        Self {
            id,
            message,
            summary,
        }
    }
}

/// One field of a form and its validators.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct FieldValidation {
    /// The field.
    pub id: WidgetId,
    /// Its checks, in order: the first that fails gives the message.
    pub validators: Vec<Validator>,
    /// Its own timing, or `None` to follow the form.
    pub when: Option<When>,
}

/// The validation of one form: its fields, their validators, and when they are checked.  See the
/// [module documentation](self).
#[derive(Debug, Clone, PartialEq)]
pub struct FormValidation {
    root: WidgetId,
    name: Option<String>,
    when: When,
    disable_default_when_invalid: bool,
    fields: Vec<FieldValidation>,
}

impl FormValidation {
    /// Creates the validation of the form under `root`, with no fields, checking on leave, and
    /// disabling the default button while the form shows errors.
    ///
    /// # Arguments
    ///
    /// * `root` - The form's root widget, such as a dialog's panel.  Its
    ///   [`DEFAULT_ACTION`](crate::widget::Behavior::DEFAULT_ACTION) widget is the form's OK.
    ///
    /// # Returns
    ///
    /// The new `FormValidation`.
    pub fn new(root: WidgetId) -> Self {
        Self {
            root,
            name: None,
            when: When::OnLeave,
            disable_default_when_invalid: true,
            fields: Vec::new(),
        }
    }

    /// Sets when the form's fields are checked, unless a field says otherwise.
    ///
    /// # Arguments
    ///
    /// * `when` - The timing.
    ///
    /// # Returns
    ///
    /// The validation.
    pub fn when(mut self, when: When) -> Self {
        self.when = when;
        self
    }

    /// Sets whether the default button is disabled while the form shows an error.  With it off,
    /// the button stays enabled and pressing it checks the form, shows the summary, and keeps the
    /// dialog open while anything is invalid.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` (the default) to disable the button.
    ///
    /// # Returns
    ///
    /// The validation.
    pub fn disable_default_when_invalid(mut self, on: bool) -> Self {
        self.disable_default_when_invalid = on;
        self
    }

    /// Adds validators to a field.  Adding to a field that already has some appends them.
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    /// * `validators` - Its checks, in order.
    ///
    /// # Returns
    ///
    /// The validation.
    pub fn field(mut self, id: WidgetId, validators: Vec<Validator>) -> Self {
        match self.fields.iter_mut().find(|f| f.id == id) {
            Some(field) => field.validators.extend(validators),
            None => self.fields.push(FieldValidation {
                id,
                validators,
                when: None,
            }),
        }

        self
    }

    /// Makes a field follow its own timing instead of the form's.  Does nothing for a field
    /// that has no validators.
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    /// * `when` - Its timing.
    ///
    /// # Returns
    ///
    /// The validation.
    pub fn field_when(mut self, id: WidgetId, when: When) -> Self {
        if let Some(field) = self.fields.iter_mut().find(|f| f.id == id) {
            field.when = Some(when);
        }

        self
    }

    /// Gives every [`Rule::Custom`] check named `name` its function, such as after loading a
    /// form from a file.
    ///
    /// # Arguments
    ///
    /// * `name` - The check's name.
    /// * `check` - Returns `true` when the value is acceptable.
    ///
    /// # Returns
    ///
    /// How many validators were bound.
    pub fn bind_custom(&mut self, name: &str, check: impl Fn(&str) -> bool + 'static) -> usize {
        let check: CustomCheck = Rc::new(check);
        let mut bound = 0;

        for validator in self.fields.iter_mut().flat_map(|f| f.validators.iter_mut()) {
            if let Rule::Custom { name: n, check: c } = &mut validator.rule
                && n == name
            {
                *c = Some(Rc::clone(&check));
                bound += 1;
            }
        }

        bound
    }

    /// Binds every [`Rule::Custom`] check that has no function to the function of the same name
    /// in `checks`.  A check that already has a function keeps it.
    ///
    /// # Arguments
    ///
    /// * `checks` - The functions, by name.
    ///
    /// # Returns
    ///
    /// How many validators were bound.
    pub fn bind_checks(&mut self, checks: &CustomChecks) -> usize {
        let mut bound = 0;

        for validator in self.fields.iter_mut().flat_map(|f| f.validators.iter_mut()) {
            if let Rule::Custom { name, check } = &mut validator.rule
                && check.is_none()
                && let Some(found) = checks.get(name)
            {
                *check = Some(Rc::clone(found));
                bound += 1;
            }
        }

        bound
    }

    /// Returns every [`Rule::Custom`] check that has no function.
    ///
    /// # Returns
    ///
    /// `(field, check name)` for each, in field order; empty when every check has its function.
    pub fn unbound_checks(&self) -> Vec<(WidgetId, String)> {
        self.fields
            .iter()
            .flat_map(|f| {
                f.validators
                    .iter()
                    .filter_map(|v| v.rule.unbound_name())
                    .map(|name| (f.id, name.to_string()))
            })
            .collect()
    }

    /// Names the form, for the errors that report its missing checks.  Loading a form names it
    /// after the form's name in the file.
    ///
    /// # Arguments
    ///
    /// * `name` - The form's name.
    ///
    /// # Returns
    ///
    /// The validation.
    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(name.to_string());
        self
    }

    /// Returns the form's name.
    ///
    /// # Returns
    ///
    /// The name given with [`named`](FormValidation::named), or `None`.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the form's root widget.
    ///
    /// # Returns
    ///
    /// The root.
    pub fn root(&self) -> WidgetId {
        self.root
    }

    /// Returns when the form's fields are checked by default.
    ///
    /// # Returns
    ///
    /// The timing.
    pub fn timing(&self) -> When {
        self.when
    }

    /// Returns whether the default button is disabled while the form shows an error.
    ///
    /// # Returns
    ///
    /// The setting.
    pub fn disables_default_when_invalid(&self) -> bool {
        self.disable_default_when_invalid
    }

    /// Returns the fields, in the order they were added.
    ///
    /// # Returns
    ///
    /// The fields.
    pub fn fields(&self) -> &[FieldValidation] {
        &self.fields
    }

    /// Returns one field's validation.
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    ///
    /// # Returns
    ///
    /// The field, or `None` if it has no validators in this form.
    pub fn get(&self, id: WidgetId) -> Option<&FieldValidation> {
        self.fields.iter().find(|f| f.id == id)
    }

    /// Returns when a field is checked: its own timing, or the form's.
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    ///
    /// # Returns
    ///
    /// The timing.
    pub fn timing_of(&self, id: WidgetId) -> When {
        self.get(id).and_then(|f| f.when).unwrap_or(self.when)
    }

    /// Checks a value against a field's validators, in order.
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    /// * `value` - Its value, as text.
    /// * `other` - Reads another field's value, for [`Rule::Matches`]; `None` fails those checks.
    ///
    /// # Returns
    ///
    /// The index of the first validator that fails, or `None` if the value passes them all (or
    /// the field has none).
    pub fn check(
        &self,
        id: WidgetId,
        value: &str,
        other: Option<&dyn Fn(WidgetId) -> Option<String>>,
    ) -> Option<usize> {
        let field = self.get(id)?;

        field.validators.iter().position(|v| {
            let other_value = match (&v.rule, other) {
                (Rule::Matches(other_id), Some(read)) => read(*other_id),
                _ => None,
            };

            !v.rule.accepts(value, other_value.as_deref())
        })
    }

    /// Returns the fields whose [`Rule::Matches`] compares with `id`.
    ///
    /// # Arguments
    ///
    /// * `id` - The field that changed.
    ///
    /// # Returns
    ///
    /// The fields that depend on it.
    pub fn dependents(&self, id: WidgetId) -> Vec<WidgetId> {
        self.fields
            .iter()
            .filter(|f| {
                f.validators
                    .iter()
                    .any(|v| matches!(v.rule, Rule::Matches(other) if other == id))
            })
            .map(|f| f.id)
            .collect()
    }

    /// Looks every message up in the resources.
    ///
    /// # Arguments
    ///
    /// * `resources` - The loaded resources.
    pub fn resolve(&mut self, resources: &Resources) {
        for validator in self.fields.iter_mut().flat_map(|f| f.validators.iter_mut()) {
            validator.resolve(resources);
        }
    }

    /// Returns the form-level settings as stored in a form file.
    ///
    /// # Returns
    ///
    /// The settings record.
    pub fn settings_record(&self) -> ValidationSettingsRecord {
        ValidationSettingsRecord {
            when: self.when.code(),
            disable_default_when_invalid: self.disable_default_when_invalid,
        }
    }

    /// Applies form-level settings read from a form file.  An unknown timing code keeps the
    /// current timing.
    ///
    /// # Arguments
    ///
    /// * `record` - The stored settings.
    pub fn apply_settings(&mut self, record: &ValidationSettingsRecord) {
        if let Some(when) = When::from_code(record.when) {
            self.when = when;
        }

        self.disable_default_when_invalid = record.disable_default_when_invalid;
    }

    /// Replaces the widget IDs the validation refers to (the root, the fields, and
    /// [`Rule::Matches`] targets), such as object numbers read from a form file.
    ///
    /// # Arguments
    ///
    /// * `map` - Gives the new ID for an old one; `None` leaves the ID as it is.
    pub fn remap(&mut self, map: impl Fn(WidgetId) -> Option<WidgetId>) {
        self.root = map(self.root).unwrap_or(self.root);

        for field in &mut self.fields {
            field.id = map(field.id).unwrap_or(field.id);

            for validator in &mut field.validators {
                if let Rule::Matches(other) = &mut validator.rule {
                    *other = map(*other).unwrap_or(*other);
                }
            }
        }
    }

    /// Adds a field read from a form file, with its own timing code.
    ///
    /// # Arguments
    ///
    /// * `id` - The field.
    /// * `validator` - One of its validators.
    /// * `when` - The stored timing code ([`ValidatorRecord::FORM_WHEN`] to follow the form).
    pub(crate) fn add_stored(&mut self, id: WidgetId, validator: Validator, when: u8) {
        let when = When::from_code(when);

        match self.fields.iter_mut().find(|f| f.id == id) {
            Some(field) => {
                field.validators.push(validator);
                field.when = field.when.or(when);
            }
            None => self.fields.push(FieldValidation {
                id,
                validators: vec![validator],
                when,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn required_rejects_empty_and_blank() {
        assert!(!Rule::Required.accepts("", None));
        assert!(!Rule::Required.accepts("   ", None));
        assert!(Rule::Required.accepts("Jo", None));
    }

    #[test]
    fn empty_values_pass_everything_but_required() {
        let rules = [
            Rule::Length { min: 3, max: 5 },
            Rule::Pattern(Regex::new("a+").unwrap()),
            Rule::Range { min: 1.0, max: 2.0 },
            Rule::Matches(4),
        ];

        for rule in rules {
            assert!(rule.accepts("", None), "{rule:?}");
        }
    }

    #[test]
    fn length_counts_characters() {
        let rule = Validator::length(5, 2, "x").rule().clone();

        assert_eq!(rule, Rule::Length { min: 2, max: 5 });
        assert!(rule.accepts("ab", None));
        assert!(rule.accepts("héllo", None));
        assert!(!rule.accepts("a", None));
        assert!(!rule.accepts("abcdef", None));
    }

    #[test]
    fn pattern_must_match_the_whole_value() {
        let v = Validator::pattern(r"[^@\s]+@[^@\s]+\.[^@\s]+", "x").unwrap();

        assert!(v.rule().accepts("jo@example.com", None));
        assert!(!v.rule().accepts("jo@", None));
        assert!(!v.rule().accepts("say jo@example.com", None));
        assert!(Validator::pattern("(", "x").is_err());
    }

    #[test]
    fn range_parses_numbers() {
        let rule = Validator::range(10.0, 1.0, "x").rule().clone();

        assert!(rule.accepts("5", None));
        assert!(rule.accepts(" 1.5 ", None));
        assert!(!rule.accepts("11", None));
        assert!(!rule.accepts("five", None));
    }

    #[test]
    fn matches_compares_with_the_other_value() {
        let rule = Rule::Matches(7);

        assert!(rule.accepts("secret", Some("secret")));
        assert!(!rule.accepts("secret", Some("other")));
        assert!(!rule.accepts("secret", None));
    }

    #[test]
    fn custom_runs_the_function_and_unbound_rejects() {
        let v = Validator::custom("even", |s| s.len() % 2 == 0, "x");

        assert!(v.rule().accepts("ab", None));
        assert!(!v.rule().accepts("abc", None));
        assert_eq!(v.rule().unbound_name(), None);

        let unbound = Rule::Custom {
            name: "even".into(),
            check: None,
        };

        // With no function, no value passes, not even an empty one.
        assert!(!unbound.accepts("abc", None));
        assert!(!unbound.accepts("ab", None));
        assert!(!unbound.accepts("", None));
        assert_eq!(unbound.unbound_name(), Some("even"));
        assert_eq!(check_missing_text("even"), "Check \"even\" is missing");
        #[allow(deprecated)]
        let old = missing_check_message("even");
        assert_eq!(old, check_missing_text("even"));
    }

    #[test]
    fn unbound_checks_are_listed_and_bound_from_a_set() {
        let unbound = |name: &str| {
            Validator::new(
                Rule::Custom {
                    name: name.into(),
                    check: None,
                },
                "x",
            )
        };
        let mut form = FormValidation::new(1)
            .named("Login")
            .field(2, vec![Validator::required("r"), unbound("odd")])
            .field(3, vec![unbound("even"), unbound("odd")]);

        assert_eq!(form.name(), Some("Login"));
        assert_eq!(
            form.unbound_checks(),
            vec![
                (2, "odd".to_string()),
                (3, "even".to_string()),
                (3, "odd".to_string())
            ]
        );

        let mut checks = CustomChecks::new();

        assert!(checks.is_empty());
        checks.add("odd", |_| false);
        checks.add("odd", |s| s.len() % 2 == 1);
        checks.add("other", |_| true);
        assert_eq!(checks.names(), vec!["odd", "other"]);
        assert!(checks.get("even").is_none());
        assert_eq!(format!("{checks:?}"), "[\"odd\", \"other\"]");

        assert_eq!(form.bind_checks(&checks), 2);
        assert_eq!(form.unbound_checks(), vec![(3, "even".to_string())]);
        assert_eq!(form.check(2, "a", None), None);
        assert_eq!(form.check(2, "ab", None), Some(1));
        assert_eq!(form.check(3, "a", None), Some(0));

        // A bound check keeps its function.
        form.bind_custom("even", |_| true);
        checks.add("even", |_| false);
        assert_eq!(form.bind_checks(&checks), 0);
        assert_eq!(form.check(3, "a", None), None);
        assert!(form.unbound_checks().is_empty());
    }

    #[test]
    fn check_returns_the_first_failing_validator() {
        let form = FormValidation::new(1).field(
            2,
            vec![
                Validator::required("Name is required"),
                Validator::length(0, 3, "Too long"),
            ],
        );

        assert_eq!(form.check(2, "", None), Some(0));
        assert_eq!(form.check(2, "abcd", None), Some(1));
        assert_eq!(form.check(2, "abc", None), None);
        assert_eq!(form.check(9, "", None), None);
    }

    #[test]
    fn check_reads_the_other_field_for_matches() {
        let form = FormValidation::new(1).field(3, vec![Validator::matches(2, "Differs")]);
        let read = |id: WidgetId| (id == 2).then(|| "pw".to_string());

        assert_eq!(form.check(3, "pw", Some(&read)), None);
        assert_eq!(form.check(3, "px", Some(&read)), Some(0));
        assert_eq!(form.dependents(2), vec![3]);
    }

    #[test]
    fn timing_follows_the_form_unless_the_field_overrides() {
        let form = FormValidation::new(1)
            .when(When::OnChange)
            .field(2, vec![Validator::required("x")])
            .field(3, vec![Validator::required("y")])
            .field_when(3, When::OnSubmit);

        assert_eq!(form.timing_of(2), When::OnChange);
        assert_eq!(form.timing_of(3), When::OnSubmit);
        assert_eq!(form.timing(), When::OnChange);
    }

    #[test]
    fn adding_to_a_field_appends() {
        let form = FormValidation::new(1)
            .field(2, vec![Validator::required("x")])
            .field(2, vec![Validator::length(1, 2, "y")]);

        assert_eq!(form.fields().len(), 1);
        assert_eq!(form.get(2).unwrap().validators.len(), 2);
    }

    #[test]
    fn bind_custom_attaches_the_function() {
        let mut form = FormValidation::new(1).field(
            2,
            vec![Validator::new(
                Rule::Custom {
                    name: "odd".into(),
                    check: None,
                },
                "x",
            )],
        );
        let calls = Rc::new(Cell::new(0));
        let seen = Rc::clone(&calls);

        assert_eq!(
            form.bind_custom("odd", move |s| {
                seen.set(seen.get() + 1);
                s.len() % 2 == 1
            }),
            1
        );
        assert_eq!(form.check(2, "ab", None), Some(0));
        assert_eq!(calls.get(), 1);
        assert_eq!(form.bind_custom("missing", |_| true), 0);
    }

    #[test]
    fn messages_resolve_through_resources() {
        let mut v = Validator::required(StringId(42)).with_summary("Short");

        assert_eq!(v.text(), MISSING_MESSAGE);
        assert_eq!(v.summary_text(), "Short");

        v.resolve(&Resources::new());
        assert_eq!(v.text(), MISSING_MESSAGE);

        let plain = Validator::required("Name is required");

        assert_eq!(plain.summary_text(), "Name is required");
    }

    #[test]
    fn records_round_trip_every_kind() {
        let validators = [
            Validator::required("a").with_summary(StringId(3)),
            Validator::length(2, usize::MAX, "b"),
            Validator::pattern("x+", "c").unwrap(),
            Validator::range(-1.5, 9.25, "d"),
            Validator::matches(5, StringId(7)),
            Validator::custom("even", |_| true, "f"),
        ];

        for (n, v) in validators.iter().enumerate() {
            let when = (n % 2 == 0).then_some(When::OnChange);
            let record = v.to_record(when, |id| Some(id + 100));
            let back = Validator::from_record(&record).unwrap();

            let expected = match v.rule() {
                Rule::Matches(_) => Validator::matches(105, StringId(7)),
                _ => v.clone(),
            };

            assert_eq!(back, expected, "{v:?}");
            assert_eq!(When::from_code(record.when), when);
        }
    }

    #[test]
    fn bad_records_are_errors() {
        let mut record = Validator::required("a").to_record(None, |_| None);

        record.kind = 99;
        assert!(Validator::from_record(&record).is_err());

        record.kind = 0;
        record.message = FormValue::Int(1);
        assert!(Validator::from_record(&record).is_err());

        let mut bad = Validator::pattern("a", "x")
            .unwrap()
            .to_record(None, |_| None);

        bad.text = "(".into();
        assert!(Validator::from_record(&bad).is_err());
    }

    #[test]
    fn settings_round_trip_and_remap() {
        let mut form = FormValidation::new(1)
            .when(When::OnSubmit)
            .disable_default_when_invalid(false)
            .field(2, vec![Validator::matches(3, "x")]);
        let record = form.settings_record();
        let mut other = FormValidation::new(1);

        other.apply_settings(&record);
        assert_eq!(other.timing(), When::OnSubmit);
        assert!(!other.disables_default_when_invalid());

        form.remap(|id| Some(id * 10));
        assert_eq!(form.root(), 10);
        assert_eq!(form.fields()[0].id, 20);
        assert_eq!(form.fields()[0].validators[0].rule(), &Rule::Matches(30));
    }

    #[test]
    fn when_codes() {
        for when in [When::OnLeave, When::OnChange, When::OnSubmit] {
            assert_eq!(When::from_code(when.code()), Some(when));
        }

        assert_eq!(When::from_code(9), None);
    }
}
