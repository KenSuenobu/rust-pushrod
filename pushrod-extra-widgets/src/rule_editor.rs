// Rule Editor Widget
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

//! # Rule editor
//!
//! Builds conditions, such as those of a smart folder, a mail filter, or an advanced search,
//! without a query language: a line "Match All / Any of the following:", then one row per rule.
//!
//! ```text
//!   Match ┌─────┬─┐ of the following:
//!         │ All │▼│
//!         └─────┴─┘
//!   ┌──────────┬─┐ ┌───────────┬─┐ ┌────────────┐ ┌─┬─┐
//!   │ Subject  │▼│ │ contains  │▼│ │ invoice    │ │-│+│
//!   └──────────┴─┘ └───────────┴─┘ └────────────┘ └─┴─┘
//!   ┌──────────┬─┐ ┌───────────┬─┐ ┌──────────┬─┐ ┌─┬─┐
//!   │ Received │▼│ │ is before │▼│ │11/01/2026│▼│ │-│+│
//!   └──────────┴─┘ └───────────┴─┘ └──────────┴─┘ └─┴─┘
//! ```
//!
//! A [`RuleEditor`] is made from the [`Field`]s a rule can test.  Each row has a field choice,
//! an operator choice that follows the field's [`FieldKind`] ([`FieldKind::operators`]), a value
//! editor for that kind, and `-` and `+` glyph buttons:
//!
//! | Field kind | Operators | Value editor |
//! |---|---|---|
//! | [`FieldKind::Text`] | contains, does not contain, is, is not, begins with, ends with | a text field |
//! | [`FieldKind::Number`] | is, is not, is greater than, is less than | a number field |
//! | [`FieldKind::Date`] | is, is before, is after | a [`DatePicker`] |
//! | [`FieldKind::Choice`] | is, is not | a choice of the field's options |
//!
//! | Action | What it does |
//! |---|---|
//! | **+** on a rule | adds a rule, for the first field, after it |
//! | **-** on a rule | removes it; on the only rule left, starts it over for the first field |
//! | choose another field | starts the rule over with that field's first operator and an empty value |
//! | **Alt-click +**, with [`RuleEditor::groups`] on | adds a nested group, "Any of the following", with one rule |
//! | **+** on a nested group's line | adds a rule at the top of the group (Alt-click: a group) |
//! | **-** on a nested group's line | removes the group and its rules |
//!
//! A nested group left without rules is removed.
//!
//! [`RuleEditor::rules`] returns the conditions as plain data, a [`RuleGroup`] of [`RuleItem`]s,
//! which the application evaluates, and which serializes with `serde`.
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`RulesChanged`] `{ id }` | the user adds, removes, or edits a rule, or changes All or Any | [`RuleEditorCallbacks::on_rules_change`] |
//!
//! Changes made from code ([`RuleEditor::set_rules`], [`RuleEditor::set_fields`]) emit nothing.
//!
//! # Parts
//!
//! The rule editor's one part, `rows`, holds the rows' widgets.  They are made again whenever
//! the rules gain or lose a row, or a rule's field changes, and are named `"<line>.<role>"`,
//! counting lines from 0 at the top: `0.label`, `0.match` (`ChoiceButton`), and `0.following`
//! on the first line; `<line>.field` and `<line>.operator` (`ChoiceButton`), `<line>.value` (a
//! `TextField`, [`DatePicker`], or `ChoiceButton`), and `<line>.remove` and `<line>.add`
//! (`GlyphButton`) on a rule's line; and a nested group's line has the first line's parts with
//! `remove` and `add`.  Find one with `WidgetCache::part`.
//!
//! ```mermaid
//! flowchart LR
//!   F[field choice] -- "another field" --> O[operator choice and value editor for its kind]
//!   P["+"] -- "a rule (Alt: a group)" --> R[rows]
//!   M["-"] -- "removes the rule or group" --> R
//!   R -- RulesChanged --> A[application callbacks]
//!   R -- "rules()" --> D[RuleGroup: plain, serializable data]
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::rule_editor::{
//!     Field, Match, Operator, RuleEditor, RuleEditorCallbacks, RuleItem, Value,
//! };
//!
//! let mut engine: Engine<usize> = Engine::new(size(480, 160), 30);
//! let filter = RuleEditor::new([
//!     Field::text("Subject"),
//!     Field::date("Received"),
//!     Field::choice("Priority", ["High", "Normal", "Low"]),
//! ])
//! .at(10, 10);
//! let rules = filter.rules();
//!
//! assert_eq!(rules.matching, Match::All);
//!
//! let RuleItem::Rule(rule) = &rules.items[0] else {
//!     unreachable!("a new rule editor starts with one rule");
//! };
//!
//! assert_eq!(rule.field, "Subject");
//! assert_eq!(rule.operator, Operator::Contains);
//! assert_eq!(rule.value, Value::Text(String::new()));
//!
//! let id = engine.add_widget(filter);
//!
//! engine.on_rules_change(id, |changes, _ui, _id| *changes += 1);
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::Modifiers;
use pushrod::paint::{self, Painter};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::{NumberField, TextField};
use serde::{Deserialize, Serialize};

use crate::calendar::Date;
use crate::date_picker::DatePicker;

/// The space at the left of the rows, and above the first line.
const MARGIN: i32 = 12;

/// How far down the first rule's line starts.
const FIRST_ROW: i32 = 46;

/// The distance from one line to the next.
const PITCH: i32 = 32;

/// How far a nested group's rules are moved to the right.
const INDENT: i32 = 20;

/// The height of the choices and the glyph buttons.
const ROW_HEIGHT: u32 = 24;

/// The height of a value editor, one pixel lower than the choices at the top and bottom.
const VALUE_HEIGHT: u32 = 22;

/// The widths of the field and operator choices.
const FIELD_WIDTH: u32 = 110;
const OPERATOR_WIDTH: u32 = 120;

/// The width of the All / Any choice.
const MATCH_WIDTH: u32 = 70;

/// The gap after a choice.
const GAP: i32 = 6;

/// The width of each of the `-` and `+` buttons, which share their middle border.
const GLYPH_WIDTH: u32 = 26;

/// How far the `-` button's left edge is from the right edge of the rule editor.
const REMOVE_FROM_RIGHT: i32 = 68;

/// The space between a value editor and the `-` button.
const VALUE_GAP: i32 = 8;

/// The narrowest a value editor gets, however deep its group.
const MIN_VALUE_WIDTH: i32 = 40;

/// The width of the word "Match" before the All / Any choice.
const LABEL_WIDTH: u32 = 46;

/// The space after the All / Any choice, before "of the following:".
const FOLLOWING_GAP: i32 = 8;

/// The width of "of the following:".
const FOLLOWING_WIDTH: u32 = 160;

/// The height of the line's words, centered on the choices.
const LABEL_HEIGHT: u32 = 20;

/// The biggest and smallest number a number field takes, and its decimals.
const NUMBER_LIMIT: f64 = 1.0e12;
const NUMBER_DECIMALS: usize = 2;

/// The name of the part that holds the rows' widgets.
pub(crate) const ROWS_PART: &str = "rows";

/// The events a rule editor posts, for the widget registry.
pub(crate) const RULE_EDITOR_EVENTS: &[EventInfo] = &[EventInfo::new(
    "RulesChanged",
    "The user added, removed, or edited a rule, or changed All or Any.",
    EventKind::Custom,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_rules_change")];

/// Payload of the custom event posted when the user adds, removes, or edits a rule of a
/// [`RuleEditor`], or changes a group between All and Any.  Receive it with
/// [`RuleEditorCallbacks::on_rules_change`], or with `Engine::on_custom::<RulesChanged, _>`, and
/// read the new conditions with [`RuleEditor::rules`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RulesChanged {
    /// The rule editor.
    pub id: WidgetId,
}

/// What kind of value a [`Field`] holds, which decides the operators a rule on it offers and
/// the editor for its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind {
    /// Text, such as a subject or a name, edited in a text field.
    Text,
    /// A number, such as a size, edited in a number field.
    Number,
    /// A calendar date, edited in a [`DatePicker`].
    Date,
    /// One of a fixed set of options, such as a priority, chosen from a list.
    Choice(Vec<String>),
}

impl FieldKind {
    /// Returns the operators a rule on a field of this kind offers, in the order its operator
    /// choice lists them; the first is the one a new rule starts with.
    ///
    /// # Returns
    ///
    /// The operators.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod_extra_widgets::rule_editor::{FieldKind, Operator};
    ///
    /// assert_eq!(
    ///     FieldKind::Date.operators(),
    ///     [Operator::Is, Operator::Before, Operator::After]
    /// );
    /// ```
    pub fn operators(&self) -> &'static [Operator] {
        match self {
            Self::Text => &[
                Operator::Contains,
                Operator::DoesNotContain,
                Operator::Is,
                Operator::IsNot,
                Operator::BeginsWith,
                Operator::EndsWith,
            ],
            Self::Number => &[
                Operator::Is,
                Operator::IsNot,
                Operator::GreaterThan,
                Operator::LessThan,
            ],
            Self::Date => &[Operator::Is, Operator::Before, Operator::After],
            Self::Choice(_) => &[Operator::Is, Operator::IsNot],
        }
    }

    /// Returns the value a new rule on a field of this kind starts with: empty text, no number,
    /// no date, or the first option.
    fn empty_value(&self) -> Value {
        match self {
            Self::Text => Value::Text(String::new()),
            Self::Number => Value::Number(None),
            Self::Date => Value::Date(None),
            Self::Choice(options) => Value::Choice(options.first().cloned().unwrap_or_default()),
        }
    }

    /// Returns whether a value is one a field of this kind holds: the same kind of value and,
    /// for a choice, one of the options.
    fn holds(&self, value: &Value) -> bool {
        match (self, value) {
            (Self::Text, Value::Text(_))
            | (Self::Number, Value::Number(_))
            | (Self::Date, Value::Date(_)) => true,
            (Self::Choice(options), Value::Choice(chosen)) => options.contains(chosen),
            _ => false,
        }
    }
}

/// Something a rule can test, such as a message's subject: a name, shown in the field choice
/// and saved in each [`Rule`], and the [`FieldKind`] of its value.  Give each field of a rule
/// editor its own name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    /// The name, such as `Subject`.
    pub name: String,
    /// The kind of value.
    pub kind: FieldKind,
}

impl Field {
    /// Creates a field that holds text.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, such as `Subject`.
    ///
    /// # Returns
    ///
    /// The field.
    pub fn text(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: FieldKind::Text,
        }
    }

    /// Creates a field that holds a number.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, such as `Size`.
    ///
    /// # Returns
    ///
    /// The field.
    pub fn number(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: FieldKind::Number,
        }
    }

    /// Creates a field that holds a date.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, such as `Received`.
    ///
    /// # Returns
    ///
    /// The field.
    pub fn date(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: FieldKind::Date,
        }
    }

    /// Creates a field that holds one of a fixed set of options.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, such as `Priority`.
    /// * `options` - The options, in the order the value choice lists them.
    ///
    /// # Returns
    ///
    /// The field.
    pub fn choice<I, S>(name: impl Into<String>, options: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            name: name.into(),
            kind: FieldKind::Choice(options.into_iter().map(Into::into).collect()),
        }
    }

    /// Reads a field from a line of the `fields` property: `Name: kind`, where the kind is
    /// `text` (also when it is left out or not known), `number`, `date`, or `choice` followed by
    /// the options, separated by commas.
    fn parse(line: &str) -> Option<Self> {
        let (name, kind) = line.split_once(':').unwrap_or((line, ""));
        let name = name.trim();

        if name.is_empty() {
            return None;
        }

        let kind = kind.trim();
        let (word, rest) = kind.split_once(' ').unwrap_or((kind, ""));

        Some(match word.to_ascii_lowercase().as_str() {
            "number" => Self::number(name),
            "date" => Self::date(name),
            "choice" => Self::choice(
                name,
                rest.split(',')
                    .map(str::trim)
                    .filter(|option| !option.is_empty()),
            ),
            _ => Self::text(name),
        })
    }

    /// Writes the field as a line of the `fields` property; see [`Field::parse`].
    fn line(&self) -> String {
        match &self.kind {
            FieldKind::Text => format!("{}: text", self.name),
            FieldKind::Number => format!("{}: number", self.name),
            FieldKind::Date => format!("{}: date", self.name),
            FieldKind::Choice(options) => format!("{}: choice {}", self.name, options.join(", ")),
        }
    }

    /// Returns a new rule on this field: its first operator, and an empty value.
    fn new_rule(&self) -> Rule {
        Rule {
            field: self.name.clone(),
            operator: self.kind.operators()[0],
            value: self.kind.empty_value(),
        }
    }
}

/// How a rule compares a field's value with the rule's value.  Which operators a rule offers
/// depends on its field's kind: see [`FieldKind::operators`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Operator {
    /// The text contains the rule's text.
    Contains,
    /// The text does not contain the rule's text.
    DoesNotContain,
    /// The value is the rule's value.
    Is,
    /// The value is not the rule's value.
    IsNot,
    /// The text begins with the rule's text.
    BeginsWith,
    /// The text ends with the rule's text.
    EndsWith,
    /// The number is greater than the rule's number.
    GreaterThan,
    /// The number is less than the rule's number.
    LessThan,
    /// The date is before the rule's date.
    Before,
    /// The date is after the rule's date.
    After,
}

impl Operator {
    /// Returns the words the operator choice shows for the operator, such as `is before`.
    ///
    /// # Returns
    ///
    /// The words.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod_extra_widgets::rule_editor::Operator;
    ///
    /// assert_eq!(Operator::Before.label(), "is before");
    /// ```
    pub fn label(self) -> &'static str {
        match self {
            Self::Contains => "contains",
            Self::DoesNotContain => "does not contain",
            Self::Is => "is",
            Self::IsNot => "is not",
            Self::BeginsWith => "begins with",
            Self::EndsWith => "ends with",
            Self::GreaterThan => "is greater than",
            Self::LessThan => "is less than",
            Self::Before => "is before",
            Self::After => "is after",
        }
    }
}

/// The value a rule compares its field with.  Its kind follows the field's [`FieldKind`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    /// Text, for a [`FieldKind::Text`] field; empty until the user types.
    Text(String),
    /// A number, for a [`FieldKind::Number`] field; `None` while the field holds no number.
    Number(Option<f64>),
    /// A date, for a [`FieldKind::Date`] field; `None` while the picker holds no date.  It is
    /// written as `"YYYY-MM-DD"` when serialized.
    Date(#[serde(with = "iso_date")] Option<Date>),
    /// One of the options, for a [`FieldKind::Choice`] field.
    Choice(String),
}

/// One condition: a field, an operator, and a value, such as "Subject contains invoice".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// The name of the [`Field`] the rule tests.
    pub field: String,
    /// How the field's value is compared.
    pub operator: Operator,
    /// What it is compared with.
    pub value: Value,
}

/// Whether a group's conditions must all be met, or only one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Match {
    /// Every condition must be met.
    #[default]
    All,
    /// At least one condition must be met.
    Any,
}

/// One entry of a [`RuleGroup`]: a rule, or a nested group of rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RuleItem {
    /// A rule.
    Rule(Rule),
    /// A nested group, met as a whole by its own All or Any.
    Group(RuleGroup),
}

/// Conditions joined by All or Any: what [`RuleEditor::rules`] returns, for the application to
/// evaluate, save, or load.  It serializes with `serde`.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::rule_editor::{Match, Operator, Rule, RuleGroup, RuleItem, Value};
///
/// let rules = RuleGroup {
///     matching: Match::Any,
///     items: vec![RuleItem::Rule(Rule {
///         field: "Subject".to_string(),
///         operator: Operator::Contains,
///         value: Value::Text("invoice".to_string()),
///     })],
/// };
///
/// assert_eq!(rules.items.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RuleGroup {
    /// Whether all the items must be met, or any one of them.
    pub matching: Match,
    /// The rules and nested groups, top to bottom.
    pub items: Vec<RuleItem>,
}

/// Writes an optional [`Date`] as `"YYYY-MM-DD"`, or nothing, and reads it back.
mod iso_date {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::calendar::Date;

    /// Writes the date, if there is one, as `"YYYY-MM-DD"`.
    ///
    /// # Arguments
    ///
    /// * `date` - The date.
    /// * `serializer` - Where to write it.
    ///
    /// # Returns
    ///
    /// The serializer's result.
    ///
    /// # Errors
    ///
    /// Whatever the serializer reports.
    pub(super) fn serialize<S: Serializer>(
        date: &Option<Date>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match date {
            Some(date) => serializer.serialize_some(&format!(
                "{:04}-{:02}-{:02}",
                date.year(),
                date.month(),
                date.day()
            )),
            None => serializer.serialize_none(),
        }
    }

    /// Reads a date written as `"YYYY-MM-DD"`, or nothing.
    ///
    /// # Arguments
    ///
    /// * `deserializer` - Where to read it from.
    ///
    /// # Returns
    ///
    /// The date, or `None`.
    ///
    /// # Errors
    ///
    /// When the text is not a date of the calendar, or whatever the deserializer reports.
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Date>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|text| parse(&text).ok_or_else(|| D::Error::custom(format!("not a date: {text}"))))
            .transpose()
    }

    /// Reads `"YYYY-MM-DD"`; the year may have a leading `-`.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The date, or `None` if the text is not one.
    pub(super) fn parse(text: &str) -> Option<Date> {
        let mut pieces = text.rsplitn(3, '-');
        let day = pieces.next()?.parse().ok()?;
        let month = pieces.next()?.parse().ok()?;
        let year = pieces.next()?.parse().ok()?;

        Date::new(year, month, day)
    }
}

/// What a line of the rows shows: the first line, a nested group's line, or a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineKind {
    /// The line "Match All / Any of the following:" of the whole rule editor.
    Top,
    /// The line of a nested group, with `-` and `+`.
    Group,
    /// A rule.
    Rule,
}

/// What a part on a line is for; it names the part, after the line's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Piece {
    /// The word "Match".
    Label,
    /// The All / Any choice.
    Match,
    /// The words "of the following:".
    Following,
    /// The field choice.
    Field,
    /// The operator choice.
    Operator,
    /// The value editor.
    Value,
    /// The `-` button.
    Remove,
    /// The `+` button.
    Add,
}

impl Piece {
    /// Every piece, in the order a line's parts are made.
    const ALL: [Piece; 8] = [
        Piece::Label,
        Piece::Match,
        Piece::Following,
        Piece::Field,
        Piece::Operator,
        Piece::Value,
        Piece::Remove,
        Piece::Add,
    ];

    /// Returns the piece's name, after the line's number in the part's name.
    fn name(self) -> &'static str {
        match self {
            Self::Label => "label",
            Self::Match => "match",
            Self::Following => "following",
            Self::Field => "field",
            Self::Operator => "operator",
            Self::Value => "value",
            Self::Remove => "remove",
            Self::Add => "add",
        }
    }

    /// Reads a part's name, `"<line>.<piece>"`.
    ///
    /// # Returns
    ///
    /// The line and the piece, or `None` for another name.
    fn of_part(name: &str) -> Option<(usize, Self)> {
        let (line, piece) = name.split_once('.')?;
        let piece = Self::ALL.into_iter().find(|p| p.name() == piece)?;

        Some((line.parse().ok()?, piece))
    }

    /// Returns the pieces a line of a kind has.
    fn of_line(kind: LineKind) -> &'static [Piece] {
        match kind {
            LineKind::Top => &[Piece::Label, Piece::Match, Piece::Following],
            LineKind::Group => &[
                Piece::Label,
                Piece::Match,
                Piece::Following,
                Piece::Remove,
                Piece::Add,
            ],
            LineKind::Rule => &[
                Piece::Field,
                Piece::Operator,
                Piece::Value,
                Piece::Remove,
                Piece::Add,
            ],
        }
    }
}

/// A press of a `-` or `+` button, for the rule editor to carry out when it next syncs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Press {
    /// The line of the button.
    line: usize,
    /// `true` for `+`, `false` for `-`.
    add: bool,
    /// Alt was held down: `+` adds a nested group.
    alt: bool,
}

/// A line of the rows, and the IDs of its parts.
#[derive(Debug, Clone)]
struct Line {
    /// Where the line's item is: the index in each group from the top, empty for the first
    /// line.
    path: Vec<usize>,
    /// What the line shows.
    kind: LineKind,
    /// Its parts.
    parts: Vec<(Piece, WidgetId)>,
}

impl Line {
    /// Returns the ID of one of the line's parts.
    fn part(&self, piece: Piece) -> Option<WidgetId> {
        self.parts
            .iter()
            .find(|(p, _)| *p == piece)
            .map(|(_, id)| *id)
    }

    /// Returns how many nested groups the line is in, which moves it to the right.
    fn depth(&self) -> usize {
        self.path.len().saturating_sub(1)
    }
}

/// Returns the lines that show a group: its own line, then a line per rule and, for a nested
/// group, its lines.
///
/// # Arguments
///
/// * `group` - The group.
/// * `path` - Where the group is.
/// * `out` - Gets each line's path and kind, top to bottom.
fn flatten(group: &RuleGroup, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, LineKind)>) {
    let kind = if path.is_empty() {
        LineKind::Top
    } else {
        LineKind::Group
    };

    out.push((path.clone(), kind));

    for (index, item) in group.items.iter().enumerate() {
        path.push(index);

        match item {
            RuleItem::Rule(_) => out.push((path.clone(), LineKind::Rule)),
            RuleItem::Group(inner) => flatten(inner, path, out),
        }

        path.pop();
    }
}

/// Returns the group at a path.
///
/// # Arguments
///
/// * `root` - The whole rule editor's group.
/// * `path` - The path of a group; empty for `root`.
///
/// # Returns
///
/// The group, or `None` if the path leads to a rule or nowhere.
fn group_at<'a>(root: &'a mut RuleGroup, path: &[usize]) -> Option<&'a mut RuleGroup> {
    let mut group = root;

    for &index in path {
        group = match group.items.get_mut(index)? {
            RuleItem::Group(inner) => inner,
            RuleItem::Rule(_) => return None,
        };
    }

    Some(group)
}

/// Returns the rule at a path.
///
/// # Arguments
///
/// * `root` - The whole rule editor's group.
/// * `path` - The path of a rule.
///
/// # Returns
///
/// The rule, or `None` if the path leads to a group or nowhere.
fn rule_at<'a>(root: &'a mut RuleGroup, path: &[usize]) -> Option<&'a mut Rule> {
    let (&last, parent) = path.split_last()?;

    match group_at(root, parent)?.items.get_mut(last)? {
        RuleItem::Rule(rule) => Some(rule),
        RuleItem::Group(_) => None,
    }
}

/// Removes the item at a path, then each nested group it leaves without items.
///
/// # Arguments
///
/// * `root` - The whole rule editor's group.
/// * `path` - The path of a rule or a nested group; never empty.
///
/// # Returns
///
/// The path of the group that kept items after the removal.
fn remove_at(root: &mut RuleGroup, path: &[usize]) -> Vec<usize> {
    let mut path = path.to_vec();

    while let Some(last) = path.pop() {
        let Some(parent) = group_at(root, &path) else {
            break;
        };

        if last < parent.items.len() {
            parent.items.remove(last);
        }

        if !parent.items.is_empty() || path.is_empty() {
            break;
        }
    }

    path
}

/// Brings rules in line with the fields: a rule on a field there is not is dropped, an operator
/// the field's kind does not offer becomes its first, a value of the wrong kind becomes empty,
/// and a nested group left without items is dropped.
///
/// # Arguments
///
/// * `group` - The group to bring in line.
/// * `fields` - The fields.
fn fit(group: &mut RuleGroup, fields: &[Field]) {
    group.items.retain_mut(|item| match item {
        RuleItem::Rule(rule) => {
            let Some(field) = fields.iter().find(|f| f.name == rule.field) else {
                return false;
            };

            if !field.kind.operators().contains(&rule.operator) {
                rule.operator = field.kind.operators()[0];
            }

            if !field.kind.holds(&rule.value) {
                rule.value = field.kind.empty_value();
            }

            true
        }
        RuleItem::Group(inner) => {
            fit(inner, fields);
            !inner.items.is_empty()
        }
    });
}

/// The part of a rule editor that holds the rows' widgets.  The rule editor makes them again
/// when the rows change; this part only places them, and tells the rule editor what the user
/// did with them.
#[derive(Debug)]
struct Body {
    core: WidgetCore,
    parts: PartList,
    /// Where each part goes.
    places: Vec<(WidgetId, Rect)>,
    /// The `-` and `+` presses, shared with the rule editor.
    presses: Rc<RefCell<Vec<Press>>>,
    /// Alt was held down at the last press of a mouse button or a key in the rows.
    alt: bool,
}

impl Body {
    /// Creates the part, sharing the presses with the rule editor.
    ///
    /// # Arguments
    ///
    /// * `presses` - Where to note the presses of `-` and `+`.
    ///
    /// # Returns
    ///
    /// The part.
    fn new(presses: Rc<RefCell<Vec<Press>>>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(1, 1));

        // The presses that lead to a click, to see whether Alt was down.
        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::KEYBOARD);

        Self {
            core,
            parts: PartList::new(),
            places: Vec::new(),
            presses,
            alt: false,
        }
    }
}

impl Widget for Body {
    /// Returns the part's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the part's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws nothing, so the rule editor shows through between the rows.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the part.
    fn paint(&self, p: &mut dyn Painter) {
        p.erase_rect(Rect::new(0, 0, self.get_size().w, self.get_size().h));
    }

    /// Describes the part for assistive technology: a group of the rows.
    ///
    /// # Returns
    ///
    /// The role.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Lets the part see the presses in the rows before the row widgets do.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Notes whether Alt is down at each press of a mouse button or a key in the rows, for the
    /// click on `+` that follows.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Tells the phase and the modifier keys held.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if ctx.phase() == EventPhase::Capture
            && matches!(
                event,
                Event::PointerPressed { .. }
                    | Event::PointerReleased { .. }
                    | Event::KeyPressed { .. }
            )
        {
            self.alt = ctx.modifiers().contains(Modifiers::ALT);
        }

        Propagation::Continue
    }

    /// Returns the part as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the part as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Body {
    /// Makes nothing: the rule editor adds the rows' widgets.
    ///
    /// # Arguments
    ///
    /// * `_parts` - Unused.
    fn build(&mut self, _parts: &mut PartsBuilder) {}

    /// Returns the part's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the part's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Mirrors the rows in a right-to-left layout.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the parts where the rule editor said.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        self.places.clone()
    }

    /// Notes the presses of `-` and `+`, and tells the rule editor about them and about every
    /// change of a choice, a text field, or a date, with a `ValueChanged` of its own.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Emits `ValueChanged`.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        match event {
            Event::Clicked { .. } => {
                let Some((line, piece)) = self.parts.name_of(part).and_then(Piece::of_part) else {
                    return;
                };

                if !matches!(piece, Piece::Remove | Piece::Add) {
                    return;
                }

                self.presses.borrow_mut().push(Press {
                    line,
                    add: piece == Piece::Add,
                    alt: self.alt,
                });
            }
            Event::SelectionChanged { .. }
            | Event::TextChanged { .. }
            | Event::ValueChanged { .. } => {}
            _ => return,
        }

        ctx.emit(Event::ValueChanged { id: self.get_id() });
    }
}

/// Rows of "field, operator, value" with `-` and `+` buttons, joined by All or Any, that build
/// conditions as plain data.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::rule_editor::{
///     Field, Match, Operator, Rule, RuleEditor, RuleGroup, RuleItem, Value,
/// };
///
/// let mut filter = RuleEditor::new([Field::text("Subject"), Field::number("Size")])
///     .at(10, 10)
///     .size(450, 120);
///
/// filter.set_rules(RuleGroup {
///     matching: Match::Any,
///     items: vec![RuleItem::Rule(Rule {
///         field: "Size".to_string(),
///         operator: Operator::GreaterThan,
///         value: Value::Number(Some(500.0)),
///     })],
/// });
///
/// assert_eq!(filter.rules().matching, Match::Any);
/// ```
#[derive(Debug)]
pub struct RuleEditor {
    core: WidgetCore,
    parts: PartList,
    fields: Vec<Field>,
    rules: RuleGroup,
    groups: bool,
    /// The `-` and `+` presses since the last sync, shared with the rows.
    presses: Rc<RefCell<Vec<Press>>>,
    /// What the rows show now.
    lines: Vec<Line>,
    /// The rows must be made again from the rules, without reading them first: the rules were
    /// replaced, or the rows were never made.
    stale: bool,
    /// The width the rows were placed for; the rows are placed again when it changes.
    built_width: u32,
}

impl RuleEditor {
    /// Creates a rule editor of the fields its rules can test, with one rule, on the first field,
    /// and "Match All".
    ///
    /// It is 450 by 120 pixels, at the upper left-hand corner of its parent, and adds no nested
    /// groups ([`RuleEditor::groups`]).
    ///
    /// # Arguments
    ///
    /// * `fields` - The fields, in the order the field choice lists them.  Without fields there
    ///   are no rules.
    ///
    /// # Returns
    ///
    /// The new rule editor.
    pub fn new<I>(fields: I) -> Self
    where
        I: IntoIterator<Item = Field>,
    {
        let fields: Vec<Field> = fields.into_iter().collect();
        let mut editor = Self {
            core: WidgetCore::new(point(0, 0), size(450, 120)),
            parts: PartList::new(),
            fields,
            rules: RuleGroup::default(),
            groups: false,
            presses: Rc::new(RefCell::new(Vec::new())),
            lines: Vec::new(),
            stale: true,
            built_width: 0,
        };

        editor.fill();
        editor
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The rule editor, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The `-` and `+` buttons stay at the right edge, and each
    /// value editor takes the width up to them.  Each line is 32 pixels below the one before,
    /// from 46 pixels down; give the rule editor the height of the rules it should show, as
    /// rows below its bottom edge are cut off.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels; 450 fits the rows of the mockup.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The rule editor, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        Widget::set_size(&mut self, size(width, height));
        self
    }

    /// Lets the user add nested groups: Alt-click on `+` adds a group, "Any of the following",
    /// with one rule.  Groups given to [`RuleEditor::set_rules`] are shown either way.
    ///
    /// # Arguments
    ///
    /// * `groups` - `true` to allow nested groups; `false` by default.
    ///
    /// # Returns
    ///
    /// The rule editor, for chaining.
    #[must_use]
    pub fn groups(mut self, groups: bool) -> Self {
        self.groups = groups;
        self
    }

    /// Returns the conditions the rows show, for the application to evaluate or save, such as
    /// after [`RulesChanged`].
    ///
    /// # Returns
    ///
    /// The whole rule editor's group: All or Any, and its rules and nested groups, top to
    /// bottom.
    pub fn rules(&self) -> RuleGroup {
        self.rules.clone()
    }

    /// Replaces the conditions, such as with ones the application saved.  They are brought in
    /// line with the fields: a rule on a field the rule editor does not have is dropped, an
    /// operator the field's kind does not offer becomes its first, a value of the wrong kind
    /// becomes empty, and a nested group left without rules is dropped.  When nothing is left,
    /// there is one rule on the first field.  No event is posted.
    ///
    /// # Arguments
    ///
    /// * `rules` - The conditions.
    pub fn set_rules(&mut self, rules: RuleGroup) {
        self.rules = rules;
        self.fill();
        self.stale = true;
        self.request_arrange_parts();
    }

    /// Returns the fields the rules can test.
    ///
    /// # Returns
    ///
    /// The fields, in the order the field choice lists them.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// Replaces the fields the rules can test, and brings the rules in line with them as
    /// [`RuleEditor::set_rules`] does.  No event is posted.
    ///
    /// # Arguments
    ///
    /// * `fields` - The fields, in the order the field choice lists them.
    pub fn set_fields<I>(&mut self, fields: I)
    where
        I: IntoIterator<Item = Field>,
    {
        self.fields = fields.into_iter().collect();

        let rules = std::mem::take(&mut self.rules);

        self.set_rules(rules);
    }

    /// Brings the rules in line with the fields, and gives an empty rule editor one rule on the
    /// first field.
    fn fill(&mut self) {
        fit(&mut self.rules, &self.fields);

        if self.rules.items.is_empty()
            && let Some(field) = self.fields.first()
        {
            self.rules.items.push(RuleItem::Rule(field.new_rule()));
        }
    }

    /// Returns the field a rule tests.
    fn field_of(&self, rule: &Rule) -> Option<(usize, &Field)> {
        self.fields
            .iter()
            .enumerate()
            .find(|(_, field)| field.name == rule.field)
    }

    /// Returns a new item for `+`: a rule on the first field or, with Alt and nested groups
    /// allowed, a group "Any of the following" with one.
    fn new_item(&self, alt: bool) -> Option<RuleItem> {
        let rule = self.fields.first()?.new_rule();

        Some(if alt && self.groups {
            RuleItem::Group(RuleGroup {
                matching: Match::Any,
                items: vec![RuleItem::Rule(rule)],
            })
        } else {
            RuleItem::Rule(rule)
        })
    }

    /// Reads what the user chose and typed in the rows into the rules.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the rows.
    ///
    /// # Returns
    ///
    /// Whether the rules changed, and the path of a rule whose field changed, whose rows must be
    /// made again.
    fn read(&mut self, cache: &WidgetCache) -> (bool, Option<Vec<usize>>) {
        let mut changed = false;
        let mut new_field = None;
        let lines = self.lines.clone();

        for line in &lines {
            match line.kind {
                LineKind::Top | LineKind::Group => {
                    let matching = match line
                        .part(Piece::Match)
                        .and_then(|id| cache.get_as::<ChoiceButton>(id))
                        .and_then(ChoiceButton::selected)
                    {
                        Some(1) => Match::Any,
                        Some(_) => Match::All,
                        None => continue,
                    };

                    if let Some(group) = group_at(&mut self.rules, &line.path)
                        && group.matching != matching
                    {
                        group.matching = matching;
                        changed = true;
                    }
                }
                LineKind::Rule => {
                    let chosen = line
                        .part(Piece::Field)
                        .and_then(|id| cache.get_as::<ChoiceButton>(id))
                        .and_then(ChoiceButton::selected);
                    let Some(rule) = rule_at(&mut self.rules, &line.path).cloned() else {
                        continue;
                    };
                    let Some((index, field)) = self.field_of(&rule) else {
                        continue;
                    };

                    if let Some(chosen) = chosen.filter(|&chosen| chosen != index)
                        && let Some(field) = self.fields.get(chosen)
                    {
                        let fresh = field.new_rule();

                        if let Some(rule) = rule_at(&mut self.rules, &line.path) {
                            *rule = fresh;
                        }

                        changed = true;
                        new_field = Some(line.path.clone());
                        continue;
                    }

                    let operators = field.kind.operators();
                    let operator = line
                        .part(Piece::Operator)
                        .and_then(|id| cache.get_as::<ChoiceButton>(id))
                        .and_then(ChoiceButton::selected)
                        .and_then(|chosen| operators.get(chosen).copied())
                        .unwrap_or(rule.operator);
                    let value = line
                        .part(Piece::Value)
                        .and_then(|id| read_value(cache, id, &field.kind))
                        .unwrap_or_else(|| rule.value.clone());

                    if operator != rule.operator || value != rule.value {
                        if let Some(rule) = rule_at(&mut self.rules, &line.path) {
                            rule.operator = operator;
                            rule.value = value;
                        }

                        changed = true;
                    }
                }
            }
        }

        (changed, new_field)
    }

    /// Carries out the presses of `-` and `+`.
    ///
    /// # Returns
    ///
    /// Whether the rules changed, and where the focus should go when the rows are made again:
    /// an item's path, and the piece of its line.
    fn press(&mut self) -> (bool, Option<(Vec<usize>, Piece)>) {
        let presses = std::mem::take(&mut *self.presses.borrow_mut());
        let mut changed = false;
        let mut focus = None;

        // The presses name lines of the rows as they are; the first one changes them.
        let Some(press) = presses.first().copied() else {
            return (false, None);
        };
        let Some(line) = self.lines.get(press.line).cloned() else {
            return (false, None);
        };

        if press.add {
            let Some(item) = self.new_item(press.alt) else {
                return (false, None);
            };
            let piece = match item {
                RuleItem::Rule(_) => Piece::Field,
                RuleItem::Group(_) => Piece::Match,
            };
            // A rule's `+` adds after it; a group's adds at its top.
            let (group_path, index) = match line.kind {
                LineKind::Rule => {
                    let (&last, parent) = line.path.split_last().unwrap_or((&0, &[]));

                    (parent.to_vec(), last + 1)
                }
                LineKind::Top | LineKind::Group => (line.path.clone(), 0),
            };

            if let Some(group) = group_at(&mut self.rules, &group_path) {
                let index = index.min(group.items.len());

                group.items.insert(index, item);

                let mut path = group_path;

                path.push(index);
                focus = Some((path, piece));
                changed = true;
            }
        } else {
            match line.kind {
                LineKind::Top => {}
                LineKind::Rule if self.rules.items.len() == 1 && line.path.len() == 1 => {
                    // The only rule starts over, so there is always a row with a `+`.
                    if let Some(fresh) = self.fields.first().map(Field::new_rule)
                        && let Some(rule) = rule_at(&mut self.rules, &line.path)
                        && *rule != fresh
                    {
                        *rule = fresh;
                        changed = true;
                    }

                    focus = Some((line.path.clone(), Piece::Remove));
                }
                LineKind::Rule | LineKind::Group => {
                    let kept = remove_at(&mut self.rules, &line.path);

                    self.fill();
                    focus = self.next_focus(&line.path, &kept);
                    changed = true;
                }
            }
        }

        (changed, focus)
    }

    /// Returns where the focus goes after an item is removed: the item that took its place, or
    /// the one before it, or the line of the group that kept it.
    ///
    /// # Arguments
    ///
    /// * `removed` - The removed item's path.
    /// * `kept` - The path of the group the removal stopped at.
    fn next_focus(&mut self, removed: &[usize], kept: &[usize]) -> Option<(Vec<usize>, Piece)> {
        let index = *removed.get(kept.len())?;
        let count = group_at(&mut self.rules, kept)?.items.len();
        let mut path = kept.to_vec();

        if count == 0 {
            return Some((path, Piece::Match));
        }

        path.push(index.min(count - 1));
        Some((path, Piece::Remove))
    }

    /// Makes the rows' widgets again from the rules, and places them.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the rows.
    /// * `body` - The `rows` part.
    /// * `focus` - Where the focus goes if it was in the rows: an item's path, and a piece of
    ///   its line.
    fn rebuild(
        &mut self,
        cache: &mut WidgetCache,
        body: WidgetId,
        focus: Option<(Vec<usize>, Piece)>,
    ) {
        let had_focus = cache
            .focused()
            .is_some_and(|focused| is_inside(cache, focused, body));
        let old: Vec<String> = cache
            .get_as::<Body>(body)
            .map(|b| {
                b.parts
                    .as_slice()
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect()
            })
            .unwrap_or_default();

        for name in old {
            let _ = cache.remove_part(body, &name);
        }

        let mut shape = Vec::new();

        flatten(&self.rules, &mut Vec::new(), &mut shape);

        let width = self.get_size().w as i32;
        // One copy for every part, which reaches the items through mutable paths.
        let mut rules = self.rules.clone();
        let mut lines = Vec::with_capacity(shape.len());
        let mut places = Vec::new();

        for (number, (path, kind)) in shape.into_iter().enumerate() {
            let mut line = Line {
                path,
                kind,
                parts: Vec::new(),
            };
            let y = if number == 0 {
                MARGIN
            } else {
                FIRST_ROW + (number as i32 - 1) * PITCH
            };
            let x = MARGIN + line.depth() as i32 * INDENT;

            for &piece in Piece::of_line(kind) {
                let Some(widget) = self.make(&mut rules, &line, piece) else {
                    continue;
                };
                let Ok(id) = cache.add_part(body, format!("{number}.{}", piece.name()), widget)
                else {
                    continue;
                };

                line.parts.push((piece, id));
                places.push((id, place(piece, x, y, width)));
            }

            lines.push(line);
        }

        if let Some(rows) = cache.get_as_mut::<Body>(body) {
            rows.places = places;
        }

        let _ = cache.arrange_parts(body);
        self.lines = lines;
        self.built_width = self.get_size().w;

        if had_focus && let Some((path, piece)) = focus {
            let target = self
                .lines
                .iter()
                .find(|line| line.path == path)
                .and_then(|line| {
                    [piece, Piece::Remove, Piece::Match, Piece::Field]
                        .into_iter()
                        .find_map(|p| line.part(p))
                });

            if let Some(target) = target {
                cache.set_focus(target);
            }
        }
    }

    /// Makes one part of a line.
    ///
    /// # Arguments
    ///
    /// * `rules` - A copy of the rules, to find the line's item in.
    /// * `line` - The line.
    /// * `piece` - The part to make.
    ///
    /// # Returns
    ///
    /// The part, or `None` if the line's item is gone.
    fn make(&self, rules: &mut RuleGroup, line: &Line, piece: Piece) -> Option<Box<dyn Widget>> {
        let widget: Box<dyn Widget> = match piece {
            Piece::Label => Box::new(Text::new("Match")),
            Piece::Following => Box::new(Text::new("of the following:")),
            Piece::Match => {
                let group = group_at(rules, &line.path)?;
                let index = match group.matching {
                    Match::All => 0,
                    Match::Any => 1,
                };

                Box::new(ChoiceButton::new(["All", "Any"]).select(index))
            }
            Piece::Field => {
                let rule = rule_at(rules, &line.path)?;
                let (index, _) = self.field_of(rule)?;

                Box::new(
                    ChoiceButton::new(self.fields.iter().map(|f| f.name.clone())).select(index),
                )
            }
            Piece::Operator => {
                let rule = rule_at(rules, &line.path)?;
                let (_, field) = self.field_of(rule)?;
                let operators = field.kind.operators();
                let index = operators
                    .iter()
                    .position(|&op| op == rule.operator)
                    .unwrap_or(0);

                Box::new(ChoiceButton::new(operators.iter().map(|op| op.label())).select(index))
            }
            Piece::Value => {
                let rule = rule_at(rules, &line.path)?;
                let (_, field) = self.field_of(rule)?;

                value_editor(&field.kind, &rule.value)
            }
            Piece::Remove | Piece::Add => {
                let glyph = if piece == Piece::Add { '+' } else { '-' };
                let mut button = GlyphButton::new(glyph);

                // So the keyboard alone can add and remove rules.
                button.set_behavior(button.behavior() | Behavior::FOCUSABLE);
                Box::new(button)
            }
        };

        Some(widget)
    }

    /// Enables or disables every row widget to match the rule editor.
    fn sync_enabled(&self, cache: &mut WidgetCache) {
        let enabled = self.is_enabled();

        for (_, id) in self.lines.iter().flat_map(|line| line.parts.iter()) {
            if let Some(part) = cache.get_mut(*id)
                && part.is_enabled() != enabled
            {
                part.set_enabled(enabled);
            }
        }
    }
}

/// Returns where a part goes on a line.
///
/// # Arguments
///
/// * `piece` - The part.
/// * `x` - The line's left edge, moved right for each nested group.
/// * `y` - The line's top edge.
/// * `width` - The rule editor's width.
///
/// # Returns
///
/// The part's rectangle in the rows.
fn place(piece: Piece, x: i32, y: i32, width: i32) -> Rect {
    let remove = width - REMOVE_FROM_RIGHT;
    let label_y = y + (ROW_HEIGHT - LABEL_HEIGHT) as i32 / 2;
    let match_x = x + LABEL_WIDTH as i32 + 4;
    let operator_x = x + FIELD_WIDTH as i32 + GAP;
    let value_x = operator_x + OPERATOR_WIDTH as i32 + GAP;

    match piece {
        Piece::Label => Rect::new(x, label_y, LABEL_WIDTH, LABEL_HEIGHT),
        Piece::Match => Rect::new(match_x, y, MATCH_WIDTH, ROW_HEIGHT),
        Piece::Following => Rect::new(
            match_x + MATCH_WIDTH as i32 + FOLLOWING_GAP,
            label_y,
            FOLLOWING_WIDTH,
            LABEL_HEIGHT,
        ),
        Piece::Field => Rect::new(x, y, FIELD_WIDTH, ROW_HEIGHT),
        Piece::Operator => Rect::new(operator_x, y, OPERATOR_WIDTH, ROW_HEIGHT),
        Piece::Value => Rect::new(
            value_x,
            y + 1,
            (remove - VALUE_GAP - value_x).max(MIN_VALUE_WIDTH) as u32,
            VALUE_HEIGHT,
        ),
        Piece::Remove => Rect::new(remove, y, GLYPH_WIDTH, ROW_HEIGHT),
        // The buttons share their middle border.
        Piece::Add => Rect::new(remove + GLYPH_WIDTH as i32 - 1, y, GLYPH_WIDTH, ROW_HEIGHT),
    }
}

/// Makes the value editor for a value: a text field, a number field, a date picker, or a choice
/// of the field's options.
///
/// # Arguments
///
/// * `kind` - The kind of the rule's field.
/// * `value` - The value it starts with, which the rules keep of the field's kind.
///
/// # Returns
///
/// The editor.
fn value_editor(kind: &FieldKind, value: &Value) -> Box<dyn Widget> {
    match (kind, value) {
        (FieldKind::Number, Value::Number(number)) => {
            let mut field = NumberField::range(-NUMBER_LIMIT, NUMBER_LIMIT, NUMBER_DECIMALS);

            if let Some(number) = number {
                field.set_number(*number);
            }

            Box::new(field)
        }
        (FieldKind::Date, Value::Date(date)) => {
            let picker = DatePicker::new();

            Box::new(match date {
                Some(date) => picker.value(*date),
                None => picker,
            })
        }
        (FieldKind::Choice(options), Value::Choice(chosen)) => {
            let index = options.iter().position(|o| o == chosen).unwrap_or(0);

            Box::new(ChoiceButton::new(options.iter().cloned()).select(index))
        }
        (_, Value::Text(text)) => Box::new(TextField::new().with_text(text)),
        _ => Box::new(TextField::new()),
    }
}

/// Reads a value editor's value.
///
/// # Arguments
///
/// * `cache` - The cache holding the editor.
/// * `id` - The editor.
/// * `kind` - Its field's kind.
///
/// # Returns
///
/// The value, or `None` if the editor is not the one for the kind.
fn read_value(cache: &WidgetCache, id: WidgetId, kind: &FieldKind) -> Option<Value> {
    Some(match kind {
        FieldKind::Text => Value::Text(cache.get_as::<TextField>(id)?.text()),
        FieldKind::Number => Value::Number(cache.get_as::<TextField>(id)?.value_f64()),
        FieldKind::Date => Value::Date(cache.get_as::<DatePicker>(id)?.get_value()),
        FieldKind::Choice(_) => Value::Choice(cache.get_as::<ChoiceButton>(id)?.selected_text()?),
    })
}

/// Returns whether a `Widget` is inside another.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `id` - The `Widget`.
/// * `outer` - The other `Widget`.
///
/// # Returns
///
/// `true` if `outer` is `id` or one of its ancestors.
fn is_inside(cache: &WidgetCache, mut id: WidgetId, outer: WidgetId) -> bool {
    loop {
        if id == outer {
            return true;
        }

        match cache.get(id).map(|w| w.get_parent()) {
            Some(parent) if parent != id => id = parent,
            _ => return false,
        }
    }
}

impl Widget for RuleEditor {
    /// Returns the rule editor's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the rule editor's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the rule editor and, before the next frame, its rows.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Lists the widget's properties: the core properties, then `fields` and `groups`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let fields: Vec<String> = self.fields.iter().map(Field::line).collect();

        list.push(Property::text("fields", fields.join("\n")));
        list.push(Property::bool("groups", self.groups));
        list
    }

    /// Sets a property by name: `fields` (one field per line, `Name: kind`, where the kind is
    /// `text`, `number`, `date`, or `choice` and the options separated by commas, such as
    /// `Priority: choice High, Normal, Low`), `groups`, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// [`Error::Property`](pushrod::error::Error::Property) for an unknown or read-only
    /// property, or a value of the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> pushrod::error::Result<bool> {
        match name {
            "fields" => {
                let fields: Vec<Field> = expect_text(name, value)?
                    .lines()
                    .filter_map(Field::parse)
                    .collect();

                if fields == self.fields {
                    return Ok(false);
                }

                self.set_fields(fields);
                Ok(true)
            }
            "groups" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.groups = on)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Draws the widget's color behind the rows, if one is set.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the rule editor.
    fn paint(&self, p: &mut dyn Painter) {
        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, self.get_size().w, self.get_size().h));
        } else {
            paint::fill(p, self.get_color());
        }
    }

    /// Describes the rule editor for assistive technology: a group.
    ///
    /// # Returns
    ///
    /// The role.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Returns the rule editor as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the rule editor as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for RuleEditor {
    /// Creates the `rows` part; the rows' widgets are made when the parts are first synced.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(ROWS_PART, Body::new(Rc::clone(&self.presses)));
    }

    /// Returns the rule editor's parts.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the rule editor's parts for modification.
    ///
    /// # Returns
    ///
    /// The `PartList`.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the rows over the whole rule editor.
    ///
    /// # Returns
    ///
    /// The `rows` part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();

        self.parts
            .get(ROWS_PART)
            .map(|id| (id, Rect::new(0, 0, bounds.w, bounds.h)))
            .into_iter()
            .collect()
    }

    /// Reads what the user did in the rows into the rules, carries out the presses of `-` and
    /// `+`, makes the rows again when they changed, and posts [`RulesChanged`] when the user
    /// changed the rules.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the rows.
    /// * `ctx` - Posts [`RulesChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(body) = self.parts.get(ROWS_PART) else {
            return;
        };

        if self.stale {
            self.stale = false;
            self.presses.borrow_mut().clear();
            self.rebuild(cache, body, None);
            self.sync_enabled(cache);
            return;
        }

        if !self.is_enabled() {
            self.presses.borrow_mut().clear();
        }

        let (read, new_field) = self.read(cache);
        let (pressed, pressed_focus) = self.press();
        let focus = pressed_focus.or_else(|| new_field.clone().map(|path| (path, Piece::Field)));
        let width_changed = self.built_width != self.get_size().w;

        if pressed || new_field.is_some() || width_changed {
            self.rebuild(cache, body, focus);
        }

        self.sync_enabled(cache);

        if read || pressed {
            ctx.post(
                EventTarget::ApplicationOnly,
                RulesChanged { id: self.get_id() },
            );
        }
    }

    /// Follows the rows' changes, which they report with a `ValueChanged`, by syncing the parts
    /// before the next frame.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the change is announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. }) && self.parts.get(ROWS_PART) == Some(part) {
            self.request_arrange_parts();
        }
    }
}

/// Registers rule editor callbacks on the [`Engine`].
///
/// # Type Parameters
///
/// * `S` - The application state passed to callbacks.
pub trait RuleEditorCallbacks<S> {
    /// Registers a callback that runs each time the user adds, removes, or edits a rule, or
    /// changes a group between All and Any.
    ///
    /// # Arguments
    ///
    /// * `id` - The rule editor.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the rule editor's
    ///   ID; read the conditions with [`RuleEditor::rules`].
    fn on_rules_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;
}

impl<S: 'static> RuleEditorCallbacks<S> for Engine<S> {
    /// See [`RuleEditorCallbacks::on_rules_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The rule editor.
    /// * `callback` - Called each time the user changes the rules.
    fn on_rules_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<RulesChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rule on a text field.
    fn rule(field: &str, text: &str) -> RuleItem {
        RuleItem::Rule(Rule {
            field: field.to_string(),
            operator: Operator::Contains,
            value: Value::Text(text.to_string()),
        })
    }

    #[test]
    fn flatten_lists_a_line_per_group_and_rule() {
        let rules = RuleGroup {
            matching: Match::All,
            items: vec![
                rule("Subject", "a"),
                RuleItem::Group(RuleGroup {
                    matching: Match::Any,
                    items: vec![rule("Subject", "b"), rule("Subject", "c")],
                }),
            ],
        };
        let mut lines = Vec::new();

        flatten(&rules, &mut Vec::new(), &mut lines);

        assert_eq!(
            lines,
            [
                (vec![], LineKind::Top),
                (vec![0], LineKind::Rule),
                (vec![1], LineKind::Group),
                (vec![1, 0], LineKind::Rule),
                (vec![1, 1], LineKind::Rule),
            ]
        );
    }

    #[test]
    fn removing_the_last_rule_of_a_group_removes_the_group() {
        let mut rules = RuleGroup {
            matching: Match::All,
            items: vec![
                rule("Subject", "a"),
                RuleItem::Group(RuleGroup {
                    matching: Match::Any,
                    items: vec![rule("Subject", "b")],
                }),
            ],
        };

        assert_eq!(remove_at(&mut rules, &[1, 0]), Vec::<usize>::new());
        assert_eq!(rules.items, [rule("Subject", "a")]);
    }

    #[test]
    fn fit_drops_unknown_fields_and_repairs_operators_and_values() {
        let fields = [Field::text("Subject"), Field::date("Received")];
        let mut rules = RuleGroup {
            matching: Match::Any,
            items: vec![
                rule("Nowhere", "x"),
                RuleItem::Rule(Rule {
                    field: "Received".to_string(),
                    operator: Operator::Contains,
                    value: Value::Text("soon".to_string()),
                }),
                RuleItem::Group(RuleGroup {
                    matching: Match::All,
                    items: vec![rule("Nowhere", "y")],
                }),
            ],
        };

        fit(&mut rules, &fields);

        assert_eq!(
            rules.items,
            [RuleItem::Rule(Rule {
                field: "Received".to_string(),
                operator: Operator::Is,
                value: Value::Date(None),
            })]
        );
    }

    #[test]
    fn a_field_line_reads_back_as_the_same_field() {
        for field in [
            Field::text("Subject"),
            Field::number("Size"),
            Field::date("Received"),
            Field::choice("Priority", ["High", "Normal", "Low"]),
        ] {
            assert_eq!(Field::parse(&field.line()), Some(field));
        }

        assert_eq!(Field::parse("From"), Some(Field::text("From")));
        assert_eq!(Field::parse("  : date"), None);
    }

    #[test]
    fn dates_are_read_as_year_month_and_day() {
        assert_eq!(iso_date::parse("2026-11-01"), Date::new(2026, 11, 1));
        assert_eq!(iso_date::parse("2026-02-30"), None);
        assert_eq!(iso_date::parse("soon"), None);
    }
}
