// Rule Editor Page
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

//! The Rule Editor page, as in the roadmap mockup: a mail filter's rule, "Subject contains
//! invoice", with + to add a row and a date field that gets date operators; and a rule editor
//! that allows nested groups, with one already in it.  A line at the bottom reads the rules
//! back after each change.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::rule_editor::{
    Field, Match, Operator, Rule, RuleEditor, RuleGroup, RuleItem, RulesChanged, Value,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("rule_editor.rs")));

/// The fields of a mail filter.
fn mail_fields() -> Vec<Field> {
    vec![
        Field::text("Subject"),
        Field::text("From"),
        Field::date("Received"),
        Field::number("Size"),
        Field::choice("Priority", ["High", "Normal", "Low"]),
    ]
}

/// A rule.
///
/// # Arguments
///
/// * `field` - The field's name.
/// * `operator` - The operator.
/// * `value` - The value.
///
/// # Returns
///
/// The rule, as an item of a group.
fn rule(field: &str, operator: Operator, value: Value) -> RuleItem {
    RuleItem::Rule(Rule {
        field: field.to_string(),
        operator,
        value,
    })
}

/// Writes rules as a sentence, such as `Subject contains "invoice" and Size is greater than 500`.
///
/// # Arguments
///
/// * `group` - The rules.
///
/// # Returns
///
/// The sentence.
fn describe(group: &RuleGroup) -> String {
    let join = match group.matching {
        Match::All => " and ",
        Match::Any => " or ",
    };
    let parts: Vec<String> = group
        .items
        .iter()
        .map(|item| match item {
            RuleItem::Rule(rule) => {
                let value = match &rule.value {
                    Value::Text(text) => format!("\"{text}\""),
                    Value::Number(Some(number)) => number.to_string(),
                    Value::Date(Some(date)) => {
                        format!("{}/{:02}/{:02}", date.year(), date.month(), date.day())
                    }
                    Value::Number(None) | Value::Date(None) => "?".to_string(),
                    Value::Choice(option) => option.clone(),
                };

                format!("{} {} {value}", rule.field, rule.operator.label())
            }
            RuleItem::Group(inner) => format!("({})", describe(inner)),
        })
        .collect();

    parts.join(join)
}

/// The Rule Editor page.
#[derive(Debug)]
pub struct RuleEditorPage;

impl Page for RuleEditorPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Rule Editor"`.
    fn name(&self) -> &'static str {
        "Rule Editor"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.rule_editor"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.rule_editor"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "Rows of field, operator, and value, joined by All or Any: conditions without a query language."
    }

    /// Builds the page: the mockup's rule editor, one with a nested group, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(480, 450));

        label(
            ui,
            root,
            10,
            10,
            460,
            "Press + to add a row; choose Received to get date operators",
        );

        let mut filter = RuleEditor::new(mail_fields()).at(10, 34).size(450, 120);

        filter.set_rules(RuleGroup {
            matching: Match::All,
            items: vec![rule(
                "Subject",
                Operator::Contains,
                Value::Text("invoice".to_string()),
            )],
        });
        ui.widgets().add_child(root, Box::new(filter));

        label(
            ui,
            root,
            10,
            168,
            460,
            "Alt-click + to add a nested group of rules",
        );

        let mut search = RuleEditor::new(mail_fields())
            .at(10, 192)
            .size(450, 216)
            .groups(true);

        search.set_rules(RuleGroup {
            matching: Match::All,
            items: vec![
                rule(
                    "From",
                    Operator::EndsWith,
                    Value::Text("example.com".to_string()),
                ),
                RuleItem::Group(RuleGroup {
                    matching: Match::Any,
                    items: vec![
                        rule("Priority", Operator::Is, Value::Choice("High".to_string())),
                        rule(
                            "Received",
                            Operator::Before,
                            Value::Date(Date::new(2026, 11, 1)),
                        ),
                    ],
                }),
            ],
        });
        ui.widgets().add_child(root, Box::new(search));

        let mut status = Text::new("Change a rule to read the rules back.")
            .at(10, 422)
            .size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reads the changed rules back on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Custom(custom) = event else {
            return;
        };
        let Some(changed) = custom.payload::<RulesChanged>() else {
            return;
        };
        let Some(rules) = ui.get::<RuleEditor>(changed.id).map(RuleEditor::rules) else {
            return;
        };
        let message = format!("Rules: {}", describe(&rules));
        // The status line is the page's last text.
        let status = ui
            .widgets()
            .children_of(root)
            .to_vec()
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message);
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}
