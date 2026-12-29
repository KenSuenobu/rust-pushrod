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

//! # Forms from structs
//!
//! The run time of `#[derive(Form)]` (the `pushrod-derive` crate): an edit form made from a
//! struct, one labelled field per member, laid out in a
//! [`FormLayout`], checked with
//! [form validation](pushrod::form::validation), and bound both ways to a `&mut` value.
//!
//! The derive implements [`Form`] for the struct and adds `form(&mut value)`, which returns a
//! [`StructForm`].  Each member's type picks its field through [`FormField`]:
//!
//! | Member type | Field |
//! |---|---|
//! | `String` | [`TextField`] (a [`TextArea`] with `multiline`, masked with `password`) |
//! | `i8` to `i128`, `u8` to `u128`, `isize`, `usize` | [`IntegerField`] |
//! | `f32`, `f64` | [`NumberField`] |
//! | `bool` | [`CheckBox`], labelled with the member's label |
//! | An enum with `#[derive(FormChoice)]` | [`ChoiceButton`], one option per variant |
//! | `Option<T>` | The field for `T`, with an empty state: empty text, an empty first option, or a check box in its mixed state |
//!
//! ```mermaid
//! flowchart LR
//!     V["&mut value"] -- "build / refresh" --> W["Fields in a Form layout"]
//!     W -- "handle_event / update" --> V
//!     W --> F["Form validation: errors, OK disabled"]
//! ```
//!
//! [`StructForm::build`] adds the form's widgets under a parent: a panel with a row per field,
//! then **Cancel** and **OK** buttons.  OK is the default button, so it stays disabled while a
//! field shows an error.  Feed every event to [`StructForm::handle_event`] and each edit that is
//! valid is written to the value at once; or call [`StructForm::update`] when OK is pressed to
//! write them all.  [`StructForm::refresh`] shows the value's current members again.
//!
//! A field that holds text which is not a valid value (a letter in a number field, a number out
//! of range, an empty required number) is never written to the value: the value keeps its last
//! valid member.

use crate::button::Button;
use crate::check_box::CheckBox;
use crate::choice_button::ChoiceButton;
use crate::panel::Panel;
use crate::text::Text;
use crate::text_area::TextArea;
use crate::text_field::validate::{Validator as TextValidator, Validity};
use crate::text_field::{IntegerField, NumberField, TextField};
use crate::theme::theme;
use pushrod::cache::WidgetCache;
use pushrod::event::Event;
use pushrod::form::validation::{FormValidation, Validator};
use pushrod::layout::{FormLayout, Margin, Row, Spacer};
use pushrod::locale;
use pushrod::widget::{Widget, WidgetId};

/// The width of a form when none is given with [`StructForm::width`].
pub const DEFAULT_WIDTH: u32 = 360;

/// Pixels between the form's edges and its rows.
const MARGIN: u32 = 12;

/// Pixels between rows.
const SPACING: u32 = 8;

/// Pixels between the label column and the fields.
const COLUMN_SPACING: u32 = 8;

/// The width each field starts with; the Form layout then stretches it to the form's width.
const FIELD_WIDTH: u32 = 160;

/// The height of a text, number or choice field.
const FIELD_HEIGHT: u32 = 26;

/// The height of a multi-line text field.
const MULTILINE_HEIGHT: u32 = 78;

/// The height of a check box row.
const CHECK_BOX_HEIGHT: u32 = 20;

/// The height and width of the OK and Cancel buttons.
const BUTTON_SIZE: (u32, u32) = (90, 26);

/// The room kept for the error message a field shows below its edit box.
const MESSAGE_HEIGHT: u32 = 16;

/// The decimals a number field allows when its member sets none with `#[form(decimals)]`.
pub const DEFAULT_DECIMALS: usize = 2;

/// Which widget edits a member, and what it accepts.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum FieldKind {
    /// A line of text, or several with `multiline`.
    Text,
    /// A whole number from `min` to `max`.  The bounds are `i128`, so every `i64`, `u64` and
    /// `i128` fits; a `u128` field stops at `i128::MAX`.
    Integer {
        /// The smallest value.
        min: i128,
        /// The largest value.
        max: i128,
    },
    /// A decimal number from `min` to `max`.
    Number {
        /// The smallest value.
        min: f64,
        /// The largest value.
        max: f64,
        /// The most digits after the decimal point.
        decimals: usize,
    },
    /// A check box.
    Bool,
    /// One of several options, in order.
    Choice(Vec<String>),
}

/// The value a field shows, as the widget holds it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum FieldValue {
    /// The text of a text or number field.
    Text(String),
    /// A check box: checked, unchecked, or `None` for its mixed (empty) state.
    Bool(Option<bool>),
    /// The index of the chosen option, or `None` for the empty option.
    Choice(Option<usize>),
}

/// What the `#[form(...)]` attribute says about a member.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldOptions {
    /// The label shown beside the field.
    pub label: String,
    /// The help text, shown as the field's tooltip; `None` for none.
    pub help: Option<String>,
    /// Whether the field only shows the member and is never written back.
    pub read_only: bool,
    /// Whether a text member is edited in a multi-line text area.
    pub multiline: bool,
    /// Whether a text member is masked like a password.
    pub password: bool,
    /// The smallest number the field accepts; `None` for the type's own limit.
    pub min: Option<f64>,
    /// The largest number the field accepts; `None` for the type's own limit.
    pub max: Option<f64>,
    /// The most decimals a number field accepts; `None` for [`DEFAULT_DECIMALS`].
    pub decimals: Option<usize>,
}

impl FieldOptions {
    /// Creates the options of a member with only a label.
    ///
    /// # Arguments
    ///
    /// * `label` - The label shown beside the field.
    ///
    /// # Returns
    ///
    /// The options.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }
}

/// One member of a struct as a form field: its name, options, field and empty state.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldSpec {
    /// The member's name in the struct.
    pub name: &'static str,
    /// What the `#[form(...)]` attribute says.
    pub options: FieldOptions,
    /// The field that edits it.
    pub kind: FieldKind,
    /// Whether the member is an `Option`, so the field has an empty state.
    pub optional: bool,
}

#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a type `#[derive(Form)]` can edit",
    label = "this member's type has no form field",
    note = "a form field is made for String, the integer and float types, bool, Option<T> of \
            these, and enums with #[derive(FormChoice)]; mark the member #[form(skip)] to leave \
            it out"
)]
/// A type that a member of a `#[derive(Form)]` struct can have.
///
/// It is implemented for `String`, the integer and float types, `bool`, `Option<T>` of any of
/// them, and every enum with `#[derive(FormChoice)]`.
pub trait FormField: Sized {
    /// Whether the type has an empty state (`Option`).
    const OPTIONAL: bool = false;

    /// Returns the field that edits a member of this type.
    ///
    /// # Arguments
    ///
    /// * `options` - What the member's `#[form(...)]` attribute says.
    ///
    /// # Returns
    ///
    /// The field.
    fn kind(options: &FieldOptions) -> FieldKind;

    /// Returns the value the field shows for a member.
    ///
    /// # Returns
    ///
    /// The field's value.
    fn to_field(&self) -> FieldValue;

    /// Reads a member from what its field shows.
    ///
    /// # Arguments
    ///
    /// * `value` - What the field shows.
    /// * `kind` - The field, with the range it accepts.
    ///
    /// # Returns
    ///
    /// The member, or `None` when the field does not hold a valid one.
    fn from_field(value: &FieldValue, kind: &FieldKind) -> Option<Self>;

    /// Returns what the field shows for an empty `Option`.
    ///
    /// # Returns
    ///
    /// Empty text, unless the type's field is no text field.
    fn empty() -> FieldValue {
        FieldValue::Text(String::new())
    }
}

/// An enum that a form edits with a [`ChoiceButton`], one option per variant.
///
/// `#[derive(FormChoice)]` implements it (and [`FormField`]) for an enum whose variants have no
/// fields.
pub trait FormChoice: Sized {
    /// Returns the label of every variant, in declaration order.
    ///
    /// # Returns
    ///
    /// The labels.
    fn choices() -> Vec<String>;

    /// Returns the position of this variant among the variants.
    ///
    /// # Returns
    ///
    /// The index, from `0`.
    fn choice_index(&self) -> usize;

    /// Returns the variant at a position.
    ///
    /// # Arguments
    ///
    /// * `index` - The index, from `0`.
    ///
    /// # Returns
    ///
    /// The variant, or `None` when there is none at `index`.
    fn from_choice_index(index: usize) -> Option<Self>;
}

/// A struct edited by a form: `#[derive(Form)]` implements it.
pub trait Form: Sized {
    /// Returns the fields of the form, one per member not marked `skip`, in declaration order.
    ///
    /// # Returns
    ///
    /// The fields.
    fn form_fields() -> Vec<FieldSpec>;

    /// Returns what the field of a member shows.
    ///
    /// # Arguments
    ///
    /// * `index` - The field's position in [`Form::form_fields`].
    ///
    /// # Returns
    ///
    /// The value, or `None` when there is no field at `index`.
    fn form_value(&self, index: usize) -> Option<FieldValue>;

    /// Writes what a field shows to its member.
    ///
    /// # Arguments
    ///
    /// * `index` - The field's position in [`Form::form_fields`].
    /// * `value` - What the field shows.
    /// * `kind` - The field, with the range it accepts.
    ///
    /// # Returns
    ///
    /// `true` when the member was written; `false` when the value is not valid for it (the
    /// member keeps its value) or there is no field at `index`.
    fn set_form_value(&mut self, index: usize, value: &FieldValue, kind: &FieldKind) -> bool;
}

/// Reads a whole number typed in the current locale.
///
/// # Arguments
///
/// * `text` - The text, such as `1,234`.
///
/// # Returns
///
/// The number, or `None` when the text is no whole number.
pub fn parse_integer(text: &str) -> Option<i128> {
    locale::current()
        .normalize_number(text)?
        .parse::<i128>()
        .ok()
}

/// Reads a decimal number typed in the current locale.
///
/// # Arguments
///
/// * `text` - The text, such as `1,234.5`.
///
/// # Returns
///
/// The number, or `None` when the text is no finite number.
pub fn parse_number(text: &str) -> Option<f64> {
    locale::current()
        .normalize_number(text)?
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

/// Reads a member's whole number from its field, checking the field's range.
///
/// # Arguments
///
/// * `value` - What the field shows.
/// * `kind` - The field.
///
/// # Returns
///
/// The number, or `None` when it is missing, not a whole number, or out of range.
pub fn integer_in_range(value: &FieldValue, kind: &FieldKind) -> Option<i128> {
    let (FieldValue::Text(text), FieldKind::Integer { min, max }) = (value, kind) else {
        return None;
    };

    parse_integer(text).filter(|n| n >= min && n <= max)
}

/// Reads a member's decimal number from its field, checking the field's range.
///
/// # Arguments
///
/// * `value` - What the field shows.
/// * `kind` - The field.
///
/// # Returns
///
/// The number, or `None` when it is missing, not a number, or out of range.
pub fn number_in_range(value: &FieldValue, kind: &FieldKind) -> Option<f64> {
    let (FieldValue::Text(text), FieldKind::Number { min, max, .. }) = (value, kind) else {
        return None;
    };

    parse_number(text).filter(|n| n >= min && n <= max)
}

/// Writes a number's text, made with `.` as its decimal point, with the current locale's
/// decimal separator.
///
/// # Arguments
///
/// * `text` - The number, such as `1.5`.
///
/// # Returns
///
/// The text, such as `1,5` in `de-DE`.
fn with_decimal_separator(text: &str) -> String {
    let separator = locale::current().decimal_separator();

    if separator == '.' {
        text.to_string()
    } else {
        text.replace('.', &separator.to_string())
    }
}

/// Writes a decimal number rounded to a field's decimals, without trailing zeros, with the
/// current locale's decimal separator: `1.723456` with two decimals is `1.72`.
///
/// # Arguments
///
/// * `number` - The number.
/// * `decimals` - The most digits after the decimal point.
///
/// # Returns
///
/// The text.
fn rounded_number(number: f64, decimals: usize) -> String {
    let mut text = format!("{number:.decimals$}");

    if text.contains('.') {
        let kept = text.trim_end_matches('0').trim_end_matches('.').len();

        text.truncate(kept);
    }

    if text == "-0" {
        text.remove(0);
    }

    with_decimal_separator(&text)
}

/// Accepts whole numbers from `min` to `max` where a bound is outside the `i64` range, which
/// [`IntegerField`] can't hold: a `u64` above `i64::MAX`, or an `i128`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WideIntegerValidator {
    /// The smallest value.
    min: i128,
    /// The largest value.
    max: i128,
}

impl TextValidator for WideIntegerValidator {
    /// Judges an integer: digits, after a `-` when the range has negatives, may be grouped with
    /// the current locale's grouping separator.
    ///
    /// # Arguments
    ///
    /// * `text` - The text as it would be after the edit.
    ///
    /// # Returns
    ///
    /// The validity; empty text and a lone `-` are `Intermediate`, and so is a number that more
    /// digits could still bring into the range.
    fn validate(&self, text: &str) -> Validity {
        let Some(plain) = locale::current().normalize_number(text) else {
            return Validity::Invalid;
        };
        let digits = plain.strip_prefix('-').unwrap_or(&plain);
        let negative = digits.len() != plain.len();

        if (negative && self.min >= 0) || !digits.chars().all(|c| c.is_ascii_digit()) {
            return Validity::Invalid;
        }

        if digits.is_empty() {
            return Validity::Intermediate;
        }

        match plain.parse::<i128>() {
            Ok(value) if value >= self.min && value <= self.max => Validity::Valid,
            Ok(value) if (value > self.max && value > 0) || (value < self.min && value < 0) => {
                Validity::Invalid
            }
            Ok(_) => Validity::Intermediate,
            Err(_) => Validity::Invalid,
        }
    }
}

/// Implements [`FormField`] for integer types.
macro_rules! integer_fields {
    ($($t:ty),*) => {$(
        impl FormField for $t {
            /// Returns a whole number field limited to the type's range, or to the member's
            /// `min` and `max` when they are narrower.  A `u128` field stops at `i128::MAX`.
            ///
            /// # Arguments
            ///
            /// * `options` - The member's options.
            ///
            /// # Returns
            ///
            /// [`FieldKind::Integer`].
            fn kind(options: &FieldOptions) -> FieldKind {
                let low = i128::try_from(<$t>::MIN).unwrap_or(i128::MIN);
                let high = i128::try_from(<$t>::MAX).unwrap_or(i128::MAX);
                let min = options.min.map_or(low, |m| (m.ceil() as i128).clamp(low, high));
                let max = options.max.map_or(high, |m| (m.floor() as i128).clamp(low, high));

                FieldKind::Integer { min, max }
            }

            /// Writes the number as plain digits.
            ///
            /// # Returns
            ///
            /// [`FieldValue::Text`].
            fn to_field(&self) -> FieldValue {
                FieldValue::Text(self.to_string())
            }

            /// Reads the number, if it is whole and in range.
            ///
            /// # Arguments
            ///
            /// * `value` - What the field shows.
            /// * `kind` - The field.
            ///
            /// # Returns
            ///
            /// The number, or `None`.
            fn from_field(value: &FieldValue, kind: &FieldKind) -> Option<Self> {
                integer_in_range(value, kind).and_then(|n| <$t>::try_from(n).ok())
            }
        }
    )*};
}

integer_fields!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);

/// Implements [`FormField`] for float types.
macro_rules! number_fields {
    ($($t:ty),*) => {$(
        impl FormField for $t {
            /// Returns a decimal number field limited to the type's range, or to the member's
            /// `min` and `max`, with the member's `decimals` (two by default).
            ///
            /// # Arguments
            ///
            /// * `options` - The member's options.
            ///
            /// # Returns
            ///
            /// [`FieldKind::Number`].
            fn kind(options: &FieldOptions) -> FieldKind {
                FieldKind::Number {
                    min: options.min.unwrap_or(f64::from(<$t>::MIN)),
                    max: options.max.unwrap_or(f64::from(<$t>::MAX)),
                    decimals: options.decimals.unwrap_or(DEFAULT_DECIMALS),
                }
            }

            /// Writes the number in its shortest exact form, with the current locale's decimal
            /// separator (`1.5` in `en-US`, `1,5` in `de-DE`), so the field reads it back as
            /// the same number.
            ///
            /// # Returns
            ///
            /// [`FieldValue::Text`].
            fn to_field(&self) -> FieldValue {
                FieldValue::Text(with_decimal_separator(&self.to_string()))
            }

            /// Reads the number, if it is one and in range.
            ///
            /// # Arguments
            ///
            /// * `value` - What the field shows.
            /// * `kind` - The field.
            ///
            /// # Returns
            ///
            /// The number, or `None`.
            fn from_field(value: &FieldValue, kind: &FieldKind) -> Option<Self> {
                number_in_range(value, kind).map(|n| n as $t)
            }
        }
    )*};
}

number_fields!(f32, f64);

impl FormField for String {
    /// Returns a text field.
    ///
    /// # Arguments
    ///
    /// * `options` - The member's options (unused: `multiline` and `password` change the
    ///   widget, not the kind).
    ///
    /// # Returns
    ///
    /// [`FieldKind::Text`].
    fn kind(options: &FieldOptions) -> FieldKind {
        let _ = options;

        FieldKind::Text
    }

    /// Shows the text as it is.
    ///
    /// # Returns
    ///
    /// [`FieldValue::Text`].
    fn to_field(&self) -> FieldValue {
        FieldValue::Text(self.clone())
    }

    /// Reads the text as it is; any text is valid, the empty text too.
    ///
    /// # Arguments
    ///
    /// * `value` - What the field shows.
    /// * `kind` - The field (unused).
    ///
    /// # Returns
    ///
    /// The text, or `None` when the field holds no text.
    fn from_field(value: &FieldValue, kind: &FieldKind) -> Option<Self> {
        let _ = kind;

        match value {
            FieldValue::Text(text) => Some(text.clone()),
            _ => None,
        }
    }
}

impl FormField for bool {
    /// Returns a check box.
    ///
    /// # Arguments
    ///
    /// * `options` - The member's options (unused).
    ///
    /// # Returns
    ///
    /// [`FieldKind::Bool`].
    fn kind(options: &FieldOptions) -> FieldKind {
        let _ = options;

        FieldKind::Bool
    }

    /// Checks the box when the member is `true`.
    ///
    /// # Returns
    ///
    /// [`FieldValue::Bool`].
    fn to_field(&self) -> FieldValue {
        FieldValue::Bool(Some(*self))
    }

    /// Reads whether the box is checked.
    ///
    /// # Arguments
    ///
    /// * `value` - What the field shows.
    /// * `kind` - The field (unused).
    ///
    /// # Returns
    ///
    /// The state, or `None` for the mixed state.
    fn from_field(value: &FieldValue, kind: &FieldKind) -> Option<Self> {
        let _ = kind;

        match value {
            FieldValue::Bool(checked) => *checked,
            _ => None,
        }
    }

    /// Shows the mixed state for an empty `Option<bool>`.
    ///
    /// # Returns
    ///
    /// `FieldValue::Bool(None)`.
    fn empty() -> FieldValue {
        FieldValue::Bool(None)
    }
}

impl<T: FormField> FormField for Option<T> {
    const OPTIONAL: bool = true;

    /// Returns the field of `T`.
    ///
    /// # Arguments
    ///
    /// * `options` - The member's options.
    ///
    /// # Returns
    ///
    /// The kind of `T`'s field.
    fn kind(options: &FieldOptions) -> FieldKind {
        T::kind(options)
    }

    /// Shows `T`'s value, or the empty state for `None`.
    ///
    /// # Returns
    ///
    /// The field's value.
    fn to_field(&self) -> FieldValue {
        match self {
            Some(value) => value.to_field(),
            None => T::empty(),
        }
    }

    /// Reads `None` from the empty state, else `T`'s value.
    ///
    /// # Arguments
    ///
    /// * `value` - What the field shows.
    /// * `kind` - The field.
    ///
    /// # Returns
    ///
    /// `Some(None)` when empty, `Some(Some(value))` when valid, `None` when not valid.
    fn from_field(value: &FieldValue, kind: &FieldKind) -> Option<Self> {
        let empty = match value {
            FieldValue::Text(text) => text.trim().is_empty(),
            FieldValue::Bool(checked) => checked.is_none(),
            FieldValue::Choice(index) => index.is_none(),
        };

        if empty {
            Some(None)
        } else {
            T::from_field(value, kind).map(Some)
        }
    }

    /// Returns `T`'s empty state.
    ///
    /// # Returns
    ///
    /// The empty state of `T`'s field.
    fn empty() -> FieldValue {
        T::empty()
    }
}

/// The widgets [`StructForm::build`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormWidgets {
    /// The panel holding every row: the root of the form's validation.
    pub root: WidgetId,
    /// Each field's label (`None` for a check box, which is its own label) and field, in the
    /// order of [`Form::form_fields`].
    pub fields: Vec<(Option<WidgetId>, WidgetId)>,
    /// The OK button: the default button, disabled while a field shows an error.
    pub ok: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
}

/// An edit form bound to a `&mut` value: `#[derive(Form)]` makes one with `Type::form(&mut value)`.
#[derive(Debug)]
pub struct StructForm<'a, T: Form> {
    /// The value the form edits.
    value: &'a mut T,
    /// The fields.
    specs: Vec<FieldSpec>,
    /// The form's width.
    width: u32,
    /// The widgets, once built or attached.
    widgets: Option<FormWidgets>,
}

impl<'a, T: Form> StructForm<'a, T> {
    /// Creates a form for a value.  No widget exists until [`StructForm::build`].
    ///
    /// # Arguments
    ///
    /// * `value` - The value the form shows and edits.
    ///
    /// # Returns
    ///
    /// The form.
    pub fn new(value: &'a mut T) -> Self {
        Self {
            value,
            specs: T::form_fields(),
            width: DEFAULT_WIDTH,
            widgets: None,
        }
    }

    /// Binds the form to widgets an earlier [`StructForm::build`] made, such as inside an
    /// engine callback, where the value is borrowed from the application state:
    /// `Person::form(&mut state.person).attach(&widgets).handle_event(ui.widgets(), event)`.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The widgets `build` returned for a value of the same type.
    ///
    /// # Returns
    ///
    /// The form, for chaining.
    #[must_use]
    pub fn attach(mut self, widgets: &FormWidgets) -> Self {
        self.widgets = Some(widgets.clone());
        self
    }

    /// Sets the form's width (360 pixels by default).
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    ///
    /// # Returns
    ///
    /// The form, for chaining.
    #[must_use]
    pub fn width(mut self, width: u32) -> Self {
        self.width = width;
        self
    }

    /// Returns the value the form edits.
    ///
    /// # Returns
    ///
    /// The value.
    pub fn value(&self) -> &T {
        self.value
    }

    /// Returns the form's fields.
    ///
    /// # Returns
    ///
    /// One field per member, in declaration order.
    pub fn fields(&self) -> &[FieldSpec] {
        &self.specs
    }

    /// Returns the widgets, once built or attached.
    ///
    /// # Returns
    ///
    /// The widgets, or `None` before [`StructForm::build`] or [`StructForm::attach`].
    pub fn widgets(&self) -> Option<&FormWidgets> {
        self.widgets.as_ref()
    }

    /// Returns the field widget of a member.
    ///
    /// # Arguments
    ///
    /// * `name` - The member's name in the struct.
    ///
    /// # Returns
    ///
    /// The field's ID, or `None` before [`StructForm::build`] or for a member with no field.
    pub fn field(&self, name: &str) -> Option<WidgetId> {
        let index = self.specs.iter().position(|spec| spec.name == name)?;

        self.widgets
            .as_ref()
            .and_then(|widgets| widgets.fields.get(index))
            .map(|(_, field)| *field)
    }

    /// Adds the form's widgets under a parent, shows the value's members in them, and validates
    /// them: a panel at the parent's upper left-hand corner with a "Label: field" row per member
    /// (a check box row for a `bool`), then Cancel and OK.  Building again adds a second set of
    /// widgets, and the form then follows the new one.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache to add the widgets to.
    /// * `parent` - The parent widget, such as a dialog's root.  Open it with `open_modal` so
    ///   OK and Cancel close it.
    ///
    /// # Returns
    ///
    /// The widgets; keep them to [`StructForm::attach`] a form to them later.
    pub fn build(&mut self, cache: &mut WidgetCache, parent: WidgetId) -> FormWidgets {
        let root = cache.add_child(parent, Box::new(Panel::new().at(0, 0)));
        let mut layout = FormLayout::new()
            .spacing(SPACING)
            .column_spacing(COLUMN_SPACING)
            .margins(Margin::all(MARGIN));
        let mut validation = FormValidation::new(root);
        let mut fields = Vec::with_capacity(self.specs.len());
        let mut height = MARGIN * 2;

        for spec in &self.specs {
            let (widget, row_height) = field_widget(spec, FIELD_WIDTH);
            let field_validators = validators(spec);

            height += row_height + SPACING;

            if spec.kind == FieldKind::Bool {
                let field = cache.add_child(root, widget);

                layout.add_field_row(field);
                fields.push((None, field));
            } else {
                let mut label = Text::new(spec.options.label.clone());

                if let Some(help) = &spec.options.help {
                    label.set_tooltip(help);
                }

                let label = cache.add_child(root, Box::new(label));
                let field = cache.add_child(root, widget);

                layout.add_row(label, field);
                fields.push((Some(label), field));
            }

            if !field_validators.is_empty() {
                let field = fields[fields.len() - 1].1;

                height += MESSAGE_HEIGHT;
                validation = validation.field(field, field_validators);
            }
        }

        let (button_height, button_width) = (BUTTON_SIZE.1, BUTTON_SIZE.0);
        let bar = cache.add_child(
            root,
            Box::new(Panel::new().size(self.width.saturating_sub(MARGIN * 2), button_height)),
        );

        cache.add_child(bar, Box::new(Spacer::stretch()));

        let cancel = cache.add_child(
            bar,
            Box::new(
                Button::new("Cancel")
                    .size(button_width, button_height)
                    .cancel_action()
                    .dismisses_dialog(),
            ),
        );
        let ok = cache.add_child(
            bar,
            Box::new(
                Button::new("OK")
                    .size(button_width, button_height)
                    .default_action()
                    .dismisses_dialog(),
            ),
        );

        if let Some(widget) = cache.get_mut(bar) {
            widget.set_layout(Box::new(Row::new().spacing(SPACING)));
        }

        layout.add_full_row(bar);
        height += button_height;

        if let Some(widget) = cache.get_mut(root) {
            widget.set_size(pushrod::geometry::size(self.width, height));
            widget.set_color(theme().background);
            widget.set_layout(Box::new(layout));
        }

        cache.set_validation(validation);

        let widgets = FormWidgets {
            root,
            fields,
            ok,
            cancel,
        };

        self.widgets = Some(widgets.clone());
        self.refresh(cache);
        widgets
    }

    /// Shows the value's members in the fields again, such as after the program changed the
    /// value or before a dialog opens again.  Errors the fields showed are cleared, and OK is
    /// enabled again, since the fields now hold the value's members.  A decimal number is shown
    /// rounded to its field's decimals.  Does nothing before [`StructForm::build`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the form's widgets.
    pub fn refresh(&self, cache: &mut WidgetCache) {
        let Some(widgets) = &self.widgets else {
            return;
        };

        if let Some(validation) = cache.remove_validation(widgets.root) {
            cache.set_validation(validation);
        }

        for (index, spec) in self.specs.iter().enumerate() {
            if let (Some(value), Some((_, field))) =
                (self.value.form_value(index), widgets.fields.get(index))
            {
                write_field(cache, *field, spec, &shown(spec, value));
            }
        }
    }

    /// Writes the field an event came from to its member, if the event came from one of the
    /// form's fields and the field holds a valid value.  Feed it every event to keep the value
    /// in step with each edit.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the form's widgets.
    /// * `event` - An event the engine reported.
    ///
    /// # Returns
    ///
    /// `true` when a member was written.
    pub fn handle_event(&mut self, cache: &WidgetCache, event: &Event) -> bool {
        let (Some(widgets), Some(id)) = (&self.widgets, event.widget_id()) else {
            return false;
        };
        let Some(index) = widgets.fields.iter().position(|(_, field)| *field == id) else {
            return false;
        };

        self.update_field(cache, index)
    }

    /// Writes every field the user changed, that holds a valid value, to its member: call it
    /// when OK is pressed.  A field that shows what its member already holds is left alone, so
    /// an untouched float keeps every digit, and untouched text keeps characters its field
    /// can't show (a tab or a line break in a one-line field).
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the form's widgets.
    ///
    /// # Returns
    ///
    /// The number of members written.
    pub fn update(&mut self, cache: &WidgetCache) -> usize {
        (0..self.specs.len())
            .filter(|index| self.update_field(cache, *index))
            .count()
    }

    /// Writes one field to its member when the user changed it and it holds a valid value.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the form's widgets.
    /// * `index` - The field's position.
    ///
    /// # Returns
    ///
    /// `true` when the member was written.
    fn update_field(&mut self, cache: &WidgetCache, index: usize) -> bool {
        let (Some(widgets), Some(spec)) = (&self.widgets, self.specs.get(index)) else {
            return false;
        };
        let Some((_, field)) = widgets.fields.get(index) else {
            return false;
        };

        if spec.options.read_only {
            return false;
        }

        let Some(value) = read_field(cache, *field, spec) else {
            return false;
        };

        if self
            .value
            .form_value(index)
            .is_some_and(|member| shown(spec, member) == value)
        {
            return false;
        }

        self.value.set_form_value(index, &value, &spec.kind)
    }
}

/// Creates the widget that edits a member, without adding it.
///
/// # Arguments
///
/// * `spec` - The member's field.
/// * `width` - The width the field starts with, before the layout stretches it.
///
/// # Returns
///
/// The widget and the height of its row.
fn field_widget(spec: &FieldSpec, width: u32) -> (Box<dyn Widget>, u32) {
    let options = &spec.options;
    let (mut widget, height): (Box<dyn Widget>, u32) = match &spec.kind {
        FieldKind::Text if is_multiline(spec) => (
            Box::new(
                TextArea::new()
                    .size(width, MULTILINE_HEIGHT)
                    .read_only(options.read_only),
            ),
            MULTILINE_HEIGHT,
        ),
        FieldKind::Text if options.password => (
            Box::new(TextField::new().size(width, FIELD_HEIGHT).password()),
            FIELD_HEIGHT,
        ),
        FieldKind::Text => (
            Box::new(TextField::new().size(width, FIELD_HEIGHT)),
            FIELD_HEIGHT,
        ),
        FieldKind::Integer { min, max } => {
            let field = match (i64::try_from(*min), i64::try_from(*max)) {
                (Ok(min), Ok(max)) => IntegerField::range(min, max),
                _ => TextField::new().with_validator(WideIntegerValidator {
                    min: *min,
                    max: *max,
                }),
            };

            (Box::new(field.size(width, FIELD_HEIGHT)), FIELD_HEIGHT)
        }
        FieldKind::Number { min, max, decimals } => (
            Box::new(NumberField::range(*min, *max, *decimals).size(width, FIELD_HEIGHT)),
            FIELD_HEIGHT,
        ),
        FieldKind::Bool => (
            Box::new(CheckBox::new(options.label.clone()).size(width, CHECK_BOX_HEIGHT)),
            CHECK_BOX_HEIGHT,
        ),
        FieldKind::Choice(choices) => {
            let empty = spec.optional.then(String::new);
            let items: Vec<String> = empty.into_iter().chain(choices.iter().cloned()).collect();

            (
                Box::new(ChoiceButton::new(items).size(width, FIELD_HEIGHT)),
                FIELD_HEIGHT,
            )
        }
    };

    if let Some(help) = &options.help {
        widget.set_tooltip(help);
    }

    if options.read_only && !is_multiline(spec) {
        widget.set_enabled(false);
    }

    (widget, height)
}

/// Returns the checks of a member's field: a number must be one, in range, and present unless
/// the member is an `Option`.  A read-only field has none.  The message names the range when
/// the member sets `min` or `max`, or when the type's range is small (`u8`, `i16`).
///
/// # Arguments
///
/// * `spec` - The member's field.
///
/// # Returns
///
/// The validators, empty when the field needs none.
fn validators(spec: &FieldSpec) -> Vec<Validator> {
    let options = &spec.options;
    let mut list = Vec::new();

    if options.read_only {
        return list;
    }

    let bounded = options.min.is_some() || options.max.is_some();

    match spec.kind {
        FieldKind::Integer { min, max } => {
            let message = if bounded || max.abs_diff(min) <= 65_535 {
                format!("Enter a whole number from {min} to {max}")
            } else {
                "Enter a whole number".to_string()
            };

            list.push(Validator::custom(
                "pushrod.form.integer",
                move |text| parse_integer(text).is_some_and(|n| n >= min && n <= max),
                message,
            ));
        }
        FieldKind::Number { min, max, .. } => {
            let message = if bounded {
                format!("Enter a number from {min} to {max}")
            } else {
                "Enter a number".to_string()
            };

            list.push(Validator::custom(
                "pushrod.form.number",
                move |text| parse_number(text).is_some_and(|n| n >= min && n <= max),
                message,
            ));
        }
        _ => return list,
    }

    if !spec.optional {
        list.insert(
            0,
            Validator::required(format!("{} is required", options.label)),
        );
    }

    list
}

/// Reads what a field shows.
///
/// # Arguments
///
/// * `cache` - The cache holding the field.
/// * `id` - The field's ID.
/// * `spec` - The member's field.
///
/// # Returns
///
/// The value, or `None` when the widget is missing or is not the kind the field makes.
fn read_field(cache: &WidgetCache, id: WidgetId, spec: &FieldSpec) -> Option<FieldValue> {
    match &spec.kind {
        FieldKind::Text if is_multiline(spec) => cache
            .get_as::<TextArea>(id)
            .map(|area| FieldValue::Text(area.text())),
        FieldKind::Text | FieldKind::Integer { .. } | FieldKind::Number { .. } => cache
            .get_as::<TextField>(id)
            .map(|field| FieldValue::Text(field.text())),
        FieldKind::Bool => cache
            .get_as::<CheckBox>(id)
            .map(|check| FieldValue::Bool((!check.is_indeterminate()).then(|| check.is_checked()))),
        FieldKind::Choice(_) => cache.get_as::<ChoiceButton>(id).map(|choice| {
            let selected = choice.selected();

            FieldValue::Choice(if spec.optional {
                selected.and_then(|index| index.checked_sub(1))
            } else {
                selected
            })
        }),
    }
}

/// Shows a value in a field.  A value of the wrong kind for the field changes nothing.
///
/// # Arguments
///
/// * `cache` - The cache holding the field.
/// * `id` - The field's ID.
/// * `spec` - The member's field.
/// * `value` - What to show.
fn write_field(cache: &mut WidgetCache, id: WidgetId, spec: &FieldSpec, value: &FieldValue) {
    match value {
        FieldValue::Text(text) if is_multiline(spec) => {
            if let Some(area) = cache.get_as_mut::<TextArea>(id) {
                area.set_text(text);
            }
        }
        FieldValue::Text(text) => {
            if let Some(field) = cache.get_as_mut::<TextField>(id) {
                field.set_text(text);
            }
        }
        FieldValue::Bool(checked) => {
            if let Some(check) = cache.get_as_mut::<CheckBox>(id) {
                match checked {
                    Some(on) => {
                        check.set_indeterminate(false);
                        check.set_checked(*on);
                    }
                    None => check.set_indeterminate(true),
                }
            }
        }
        FieldValue::Choice(index) => {
            if let Some(choice) = cache.get_as_mut::<ChoiceButton>(id) {
                let selected = if spec.optional {
                    Some(index.map_or(0, |index| index + 1))
                } else {
                    *index
                };

                choice.set_selected(selected);
            }
        }
    }
}

/// Returns whether a member is edited in a multi-line text area: a text member marked
/// `multiline`.  `multiline` on any other member changes nothing.
///
/// # Arguments
///
/// * `spec` - The member's field.
///
/// # Returns
///
/// `true` for a multi-line text member.
fn is_multiline(spec: &FieldSpec) -> bool {
    spec.kind == FieldKind::Text && spec.options.multiline
}

/// Returns what a member's field shows for a value: a decimal number rounded to the field's
/// decimals, and text as its widget keeps it (a one-line field drops control characters such as
/// tabs and line breaks).  [`StructForm::refresh`] shows it, and [`StructForm::update`] leaves a
/// member alone while its field still shows it.
///
/// # Arguments
///
/// * `spec` - The member's field.
/// * `value` - The member's value, from [`FormField::to_field`].
///
/// # Returns
///
/// The value the field shows.
fn shown(spec: &FieldSpec, value: FieldValue) -> FieldValue {
    let FieldValue::Text(text) = value else {
        return value;
    };

    match spec.kind {
        FieldKind::Number { decimals, .. } => FieldValue::Text(
            parse_number(&text).map_or(text, |number| rounded_number(number, decimals)),
        ),
        FieldKind::Text if is_multiline(spec) => {
            let mut area = TextArea::new();

            area.set_text(&text);
            FieldValue::Text(area.text())
        }
        _ => {
            let mut field = TextField::new();

            field.set_text(&text);
            FieldValue::Text(field.text())
        }
    }
}

/// Turns a member or variant name into a label: `first_name` and `FirstName` both become
/// `First name`.
///
/// # Arguments
///
/// * `name` - The name, in `snake_case` or `CamelCase`.
///
/// # Returns
///
/// The label: words separated by spaces, the first capitalized.
pub fn label_from_name(name: &str) -> String {
    let name = name.strip_prefix("r#").unwrap_or(name);
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut previous_lower = false;

    for c in name.chars() {
        if c == '_' {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            previous_lower = false;
            continue;
        }

        if c.is_uppercase() && previous_lower && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }

        previous_lower = c.is_lowercase() || c.is_ascii_digit();
        word.extend(c.to_lowercase());
    }

    if !word.is_empty() {
        words.push(word);
    }

    let mut label = words.join(" ");

    if let Some(first) = label.chars().next() {
        let upper: String = first.to_uppercase().collect();

        label.replace_range(..first.len_utf8(), &upper);
    }

    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_come_from_names() {
        assert_eq!(label_from_name("first_name"), "First name");
        assert_eq!(label_from_name("FirstName"), "First name");
        assert_eq!(label_from_name("age"), "Age");
        assert_eq!(label_from_name("r#type"), "Type");
        assert_eq!(label_from_name("address_line2"), "Address line2");
    }

    #[test]
    fn integers_respect_the_type_and_the_attribute() {
        let kind = u8::kind(&FieldOptions::new("Age"));

        assert_eq!(kind, FieldKind::Integer { min: 0, max: 255 });

        let mut options = FieldOptions::new("Age");

        options.min = Some(18.0);
        options.max = Some(1000.0);

        let kind = u8::kind(&options);

        assert_eq!(kind, FieldKind::Integer { min: 18, max: 255 });
        assert_eq!(
            u8::from_field(&FieldValue::Text("42".into()), &kind),
            Some(42)
        );
        assert_eq!(u8::from_field(&FieldValue::Text("17".into()), &kind), None);
        assert_eq!(u8::from_field(&FieldValue::Text("4x".into()), &kind), None);
        assert_eq!(
            u64::kind(&FieldOptions::new("Big")),
            FieldKind::Integer {
                min: 0,
                max: i128::from(u64::MAX)
            }
        );
    }

    #[test]
    fn integers_beyond_i64_round_trip_and_validate() {
        let kind = u64::kind(&FieldOptions::new("ID"));

        assert_eq!(u64::from_field(&u64::MAX.to_field(), &kind), Some(u64::MAX));

        let kind = i128::kind(&FieldOptions::new("Wide"));

        assert_eq!(
            i128::from_field(&i128::MIN.to_field(), &kind),
            Some(i128::MIN)
        );
        assert_eq!(
            u128::kind(&FieldOptions::new("Huge")),
            FieldKind::Integer {
                min: 0,
                max: i128::MAX
            }
        );

        let spec = FieldSpec {
            name: "id",
            options: FieldOptions::new("ID"),
            kind: u64::kind(&FieldOptions::new("ID")),
            optional: false,
        };
        let list = validators(&spec);

        assert!(list[1].rule().accepts(&u64::MAX.to_string(), None));
        assert!(!list[1].rule().accepts("18446744073709551616", None));

        // The field's own rules take the whole range too.
        let wide = WideIntegerValidator {
            min: 0,
            max: i128::from(u64::MAX),
        };

        assert_eq!(wide.validate("18446744073709551615"), Validity::Valid);
        assert_eq!(wide.validate("18446744073709551616"), Validity::Invalid);
        assert_eq!(wide.validate("-1"), Validity::Invalid);
        assert_eq!(wide.validate(""), Validity::Intermediate);
    }

    #[test]
    fn numbers_use_the_locale_decimal_separator() {
        let mut engine: pushrod::engine::Engine =
            pushrod::engine::Engine::new(pushrod::geometry::size(10, 10), 30);

        engine.set_locale("de-DE").unwrap();

        let separator = locale::current().decimal_separator();
        let mut options = FieldOptions::new("Height");

        options.min = Some(0.0);
        options.max = Some(3.0);

        let kind = f64::kind(&options);
        let shown_value = 1.72f64.to_field();

        assert_eq!(shown_value, FieldValue::Text(format!("1{separator}72")));
        assert_eq!(f64::from_field(&shown_value, &kind), Some(1.72));
        assert_eq!(
            f64::from_field(&FieldValue::Text(format!("1{separator}73")), &kind),
            Some(1.73)
        );

        engine.set_locale("en-US").unwrap();
    }

    #[test]
    fn numbers_are_shown_rounded_to_their_decimals() {
        let spec = FieldSpec {
            name: "height",
            options: FieldOptions::new("Height"),
            kind: FieldKind::Number {
                min: 0.0,
                max: 10.0,
                decimals: 2,
            },
            optional: false,
        };

        assert_eq!(
            shown(&spec, 1.723456f64.to_field()),
            FieldValue::Text("1.72".into())
        );
        assert_eq!(
            shown(&spec, (0.1f64 + 0.2).to_field()),
            FieldValue::Text("0.3".into())
        );
        assert_eq!(
            shown(&spec, 2.0f64.to_field()),
            FieldValue::Text("2".into())
        );
        assert_eq!(
            shown(&spec, (-0.001f64).to_field()),
            FieldValue::Text("0".into())
        );
        assert_eq!(
            shown(&spec, FieldValue::Text(String::new())),
            FieldValue::Text(String::new())
        );
    }

    #[test]
    fn text_is_compared_as_its_field_shows_it() {
        let line = FieldSpec {
            name: "name",
            options: FieldOptions::new("Name"),
            kind: FieldKind::Text,
            optional: false,
        };

        assert_eq!(
            shown(&line, FieldValue::Text("a\nb\tc".into())),
            FieldValue::Text("abc".into())
        );

        let mut options = FieldOptions::new("Notes");

        options.multiline = true;

        let area = FieldSpec {
            options,
            ..line.clone()
        };

        assert_eq!(
            shown(&area, FieldValue::Text("a\nb".into())),
            FieldValue::Text("a\nb".into())
        );
    }

    #[test]
    fn multiline_only_changes_text_members() {
        let mut options = FieldOptions::new("Age");

        options.multiline = true;
        options.read_only = true;

        let age = FieldSpec {
            name: "age",
            options,
            kind: FieldKind::Integer { min: 0, max: 120 },
            optional: false,
        };

        assert!(!is_multiline(&age));

        let (widget, height) = field_widget(&age, FIELD_WIDTH);

        assert_eq!(height, FIELD_HEIGHT);
        assert!(!widget.is_enabled());

        let mut cache = WidgetCache::new();
        let root = cache.add(Box::new(Panel::new().size(100, 100)));
        let id = cache.add_child(root, widget);

        write_field(&mut cache, id, &age, &FieldValue::Text("42".into()));

        assert_eq!(
            read_field(&cache, id, &age),
            Some(FieldValue::Text("42".into()))
        );
    }

    #[test]
    fn numbers_parse_with_grouping_and_check_the_range() {
        let mut options = FieldOptions::new("Height");

        options.min = Some(0.0);
        options.max = Some(3000.0);

        let kind = f64::kind(&options);

        assert_eq!(
            f64::from_field(&FieldValue::Text("1,234.5".into()), &kind),
            Some(1234.5)
        );
        assert_eq!(f64::from_field(&FieldValue::Text("-1".into()), &kind), None);
        assert_eq!(1.5f32.to_field(), FieldValue::Text("1.5".into()));
    }

    #[test]
    fn options_have_an_empty_state() {
        let kind = FieldKind::Integer { min: 0, max: 10 };

        assert_eq!(
            Option::<u8>::from_field(&FieldValue::Text(" ".into()), &kind),
            Some(None)
        );
        assert_eq!(
            Option::<u8>::from_field(&FieldValue::Text("3".into()), &kind),
            Some(Some(3))
        );
        assert_eq!(
            Option::<u8>::from_field(&FieldValue::Text("11".into()), &kind),
            None
        );
        assert_eq!(None::<bool>.to_field(), FieldValue::Bool(None));
        assert_eq!(None::<String>.to_field(), FieldValue::Text(String::new()));
        const { assert!(<Option<String> as FormField>::OPTIONAL) };
        const { assert!(!<String as FormField>::OPTIONAL) };
    }

    #[test]
    fn strings_and_bools_round_trip() {
        assert_eq!(
            String::from_field(&FieldValue::Text(String::new()), &FieldKind::Text),
            Some(String::new())
        );
        assert_eq!(
            bool::from_field(&FieldValue::Bool(Some(true)), &FieldKind::Bool),
            Some(true)
        );
        assert_eq!(
            bool::from_field(&FieldValue::Bool(None), &FieldKind::Bool),
            None
        );
    }

    #[test]
    fn required_numbers_are_checked_and_text_is_not() {
        let spec = FieldSpec {
            name: "age",
            options: FieldOptions::new("Age"),
            kind: FieldKind::Integer { min: 0, max: 120 },
            optional: false,
        };
        let list = validators(&spec);

        assert_eq!(list.len(), 2);
        assert_eq!(list[0].text(), "Age is required");
        assert_eq!(list[1].text(), "Enter a whole number from 0 to 120");
        assert!(!list[1].rule().accepts("121", None));
        assert!(list[1].rule().accepts("120", None));

        let text = FieldSpec {
            name: "name",
            options: FieldOptions::new("Name"),
            kind: FieldKind::Text,
            optional: false,
        };

        assert!(validators(&text).is_empty());
    }
}
