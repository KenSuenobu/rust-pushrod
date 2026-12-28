// Rule Editor Tests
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

//! Tests that drive a rule editor through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::date_picker::DatePicker;
use pushrod_extra_widgets::rule_editor::{
    Field, FieldKind, Match, Operator, Rule, RuleEditor, RuleEditorCallbacks, RuleGroup, RuleItem,
    Value,
};
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw: the rules at each change.
#[derive(Debug, Default)]
struct Log {
    changes: Vec<RuleGroup>,
}

/// A window with a rule editor at (10, 10), 450 by 200 pixels.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    editor: WidgetId,
}

/// The mockup's fields, and one of each other kind.
fn fields() -> Vec<Field> {
    vec![
        Field::text("Subject"),
        Field::date("Received"),
        Field::number("Size"),
        Field::choice("Priority", ["High", "Normal", "Low"]),
    ]
}

/// A rule on a text field.
fn contains(field: &str, text: &str) -> RuleItem {
    RuleItem::Rule(Rule {
        field: field.to_string(),
        operator: Operator::Contains,
        value: Value::Text(text.to_string()),
    })
}

/// The center of a line's `-` button, in the window: lines are 32 pixels apart from 46 pixels
/// down the rule editor, and the button is 68 pixels from its right edge.
fn remove_button(line: i32) -> (i32, i32) {
    (10 + 450 - 68 + 13, 10 + 46 + (line - 1) * 32 + 12)
}

/// The center of a line's `+` button, in the window.
fn add_button(line: i32) -> (i32, i32) {
    let (x, y) = remove_button(line);

    (x + 25, y)
}

impl Fixture {
    /// Builds the window around a rule editor.
    fn new(widget: RuleEditor) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(480, 240), 30);
        let editor = engine.add_widget(widget.at(10, 10).size(450, 200));

        engine.on_rules_change(editor, |log: &mut Log, ui, id| {
            let rules = ui.widgets().get_as::<RuleEditor>(id).unwrap().rules();

            log.changes.push(rules);
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(480, 240)),
            log: Log::default(),
            editor,
        };

        fixture.frame();
        fixture.frame();
        fixture
    }

    /// A rule editor of [`fields`].
    fn mockup() -> Self {
        Self::new(RuleEditor::new(fields()))
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Clicks at a window position.
    fn click(&mut self, (x, y): (i32, i32)) {
        let position = point(x, y);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.frame();
    }

    /// Clicks at a window position with Alt held down.
    fn alt_click(&mut self, at: (i32, i32)) {
        self.send(InputEvent::ModifiersChanged(Modifiers::ALT));
        self.click(at);
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Returns the rule editor.
    fn widget(&mut self) -> &RuleEditor {
        self.engine
            .widgets()
            .get_as::<RuleEditor>(self.editor)
            .unwrap()
    }

    /// Returns the rules.
    fn rules(&mut self) -> RuleGroup {
        self.widget().rules()
    }

    /// Returns one of the rows' widgets, by its name, such as `1.field`.
    fn part(&mut self, name: &str) -> Option<WidgetId> {
        let rows = self.engine.widgets().part(self.editor, "rows")?;

        self.engine.widgets().part(rows, name)
    }

    /// Returns the options of one of the rows' choices.
    fn options(&mut self, name: &str) -> Vec<String> {
        let id = self.part(name).unwrap();

        self.engine
            .widgets()
            .get_as::<ChoiceButton>(id)
            .unwrap()
            .texts()
            .to_vec()
    }

    /// Selects an option of one of the rows' choices, as the user would.
    fn choose(&mut self, name: &str, index: usize) {
        let id = self.part(name).unwrap();

        self.engine
            .widgets()
            .get_as_mut::<ChoiceButton>(id)
            .unwrap()
            .set_selected(Some(index));
        self.frame();
        self.frame();
    }
}

#[test]
fn a_new_rule_editor_has_one_rule_on_the_first_field() {
    let mut f = Fixture::mockup();

    assert_eq!(
        f.rules(),
        RuleGroup {
            matching: Match::All,
            items: vec![contains("Subject", "")],
        }
    );
    assert_eq!(f.options("0.match"), ["All", "Any"]);
    assert_eq!(
        f.options("1.field"),
        ["Subject", "Received", "Size", "Priority"]
    );

    let value = f.part("1.value").unwrap();

    assert!(f.engine.widgets().get_as::<TextField>(value).is_some());
    assert!(f.part("1.remove").is_some());
    assert!(f.part("1.add").is_some());
    assert!(f.part("2.field").is_none());
    assert!(f.log.changes.is_empty());
}

#[test]
fn operators_follow_the_field_type() {
    let mut f = Fixture::mockup();

    assert_eq!(
        f.options("1.operator"),
        [
            "contains",
            "does not contain",
            "is",
            "is not",
            "begins with",
            "ends with"
        ]
    );

    // A date field gets date operators and a date picker.
    f.choose("1.field", 1);

    assert_eq!(f.options("1.operator"), ["is", "is before", "is after"]);

    let value = f.part("1.value").unwrap();

    assert!(f.engine.widgets().get_as::<DatePicker>(value).is_some());
    assert_eq!(
        f.rules().items,
        [RuleItem::Rule(Rule {
            field: "Received".to_string(),
            operator: Operator::Is,
            value: Value::Date(None),
        })]
    );
    assert_eq!(f.log.changes.len(), 1);

    // A number field gets number operators.
    f.choose("1.field", 2);

    assert_eq!(
        f.options("1.operator"),
        ["is", "is not", "is greater than", "is less than"]
    );

    // A choice field gets a choice of its options.
    f.choose("1.field", 3);

    assert_eq!(f.options("1.operator"), ["is", "is not"]);
    assert_eq!(f.options("1.value"), ["High", "Normal", "Low"]);
    assert_eq!(
        f.rules().items,
        [RuleItem::Rule(Rule {
            field: "Priority".to_string(),
            operator: Operator::Is,
            value: Value::Choice("High".to_string()),
        })]
    );
}

#[test]
fn every_kind_offers_its_own_operators() {
    for kind in [
        FieldKind::Text,
        FieldKind::Number,
        FieldKind::Date,
        FieldKind::Choice(vec!["High".to_string()]),
    ] {
        assert!(!kind.operators().is_empty());
    }

    assert!(!FieldKind::Number.operators().contains(&Operator::Contains));
    assert!(!FieldKind::Text.operators().contains(&Operator::Before));
    assert!(!FieldKind::Date.operators().contains(&Operator::GreaterThan));
}

#[test]
fn choosing_an_operator_and_a_value_edits_the_rule() {
    let mut f = Fixture::mockup();

    f.choose("1.field", 3);
    f.choose("1.operator", 1);
    f.choose("1.value", 2);

    assert_eq!(
        f.rules().items,
        [RuleItem::Rule(Rule {
            field: "Priority".to_string(),
            operator: Operator::IsNot,
            value: Value::Choice("Low".to_string()),
        })]
    );
    assert_eq!(f.log.changes.len(), 3);
    let rules = f.rules();

    assert_eq!(f.log.changes.last(), Some(&rules));
}

#[test]
fn typing_in_the_value_field_edits_the_rule() {
    let mut f = Fixture::mockup();

    // The value field of the first rule.
    f.click((10 + 254 + 40, 10 + 46 + 12));
    f.send(InputEvent::Text("invoice".to_string()));

    assert_eq!(f.rules().items, [contains("Subject", "invoice")]);
    assert!(!f.log.changes.is_empty());
    let rules = f.rules();

    assert_eq!(f.log.changes.last(), Some(&rules));
}

#[test]
fn plus_adds_a_rule_after_its_row() {
    let mut f = Fixture::mockup();

    f.click(add_button(1));

    assert_eq!(
        f.rules().items,
        [contains("Subject", ""), contains("Subject", "")]
    );
    assert!(f.part("2.field").is_some());
    assert_eq!(f.log.changes.len(), 1);

    // The new row is an ordinary row: its field can change on its own.
    f.choose("2.field", 1);

    assert_eq!(f.options("1.operator")[0], "contains");
    assert_eq!(f.options("2.operator"), ["is", "is before", "is after"]);
}

#[test]
fn minus_removes_a_rule_and_the_only_rule_starts_over() {
    let mut editor = RuleEditor::new(fields());

    editor.set_rules(RuleGroup {
        matching: Match::All,
        items: vec![
            contains("Subject", "invoice"),
            contains("Subject", "receipt"),
        ],
    });

    let mut f = Fixture::new(editor);

    f.click(remove_button(1));

    assert_eq!(f.rules().items, [contains("Subject", "receipt")]);
    assert!(f.part("2.field").is_none());
    assert_eq!(f.log.changes.len(), 1);

    // The only rule left is started over rather than removed, so a `+` stays.
    f.click(remove_button(1));

    assert_eq!(f.rules().items, [contains("Subject", "")]);
    assert!(f.part("1.add").is_some());
    assert_eq!(f.log.changes.len(), 2);
}

#[test]
fn the_match_choice_switches_between_all_and_any() {
    let mut f = Fixture::mockup();

    f.choose("0.match", 1);

    assert_eq!(f.rules().matching, Match::Any);
    assert_eq!(f.log.changes.len(), 1);
}

#[test]
fn alt_click_on_plus_adds_a_nested_group_when_groups_are_on() {
    let mut f = Fixture::new(RuleEditor::new(fields()).groups(true));

    f.alt_click(add_button(1));

    assert_eq!(
        f.rules().items,
        [
            contains("Subject", ""),
            RuleItem::Group(RuleGroup {
                matching: Match::Any,
                items: vec![contains("Subject", "")],
            }),
        ]
    );
    // The group's line has its own All / Any choice, and its rule is moved to the right.
    assert_eq!(f.options("2.match"), ["All", "Any"]);

    let outer = f.part("1.field").unwrap();
    let inner = f.part("3.field").unwrap();

    assert_eq!(
        f.engine.widgets().get(inner).unwrap().get_origin().x
            - f.engine.widgets().get(outer).unwrap().get_origin().x,
        20
    );

    // `+` on the group's line adds a rule at its top; Any can become All.
    f.click(add_button(2));
    f.choose("2.match", 0);

    let RuleItem::Group(group) = &f.rules().items[1] else {
        panic!("the second item is the group");
    };

    assert_eq!(group.matching, Match::All);
    assert_eq!(group.items.len(), 2);

    // `-` on the group's line removes it and its rules.
    f.click(remove_button(2));

    assert_eq!(f.rules().items, [contains("Subject", "")]);
}

#[test]
fn alt_click_adds_a_rule_when_groups_are_off() {
    let mut f = Fixture::mockup();

    f.alt_click(add_button(1));

    assert_eq!(
        f.rules().items,
        [contains("Subject", ""), contains("Subject", "")]
    );
}

#[test]
fn removing_the_last_rule_of_a_nested_group_removes_the_group() {
    let mut editor = RuleEditor::new(fields());

    editor.set_rules(RuleGroup {
        matching: Match::All,
        items: vec![
            contains("Subject", "invoice"),
            RuleItem::Group(RuleGroup {
                matching: Match::Any,
                items: vec![contains("Subject", "urgent")],
            }),
        ],
    });

    let mut f = Fixture::new(editor);

    // Line 3 is the group's only rule.
    f.click(remove_button(3));

    assert_eq!(f.rules().items, [contains("Subject", "invoice")]);
    assert!(f.part("2.match").is_none());
}

#[test]
fn set_rules_shows_the_rules_and_posts_nothing() {
    let mut f = Fixture::mockup();
    let received = Date::new(2026, 11, 1).unwrap();
    let rules = RuleGroup {
        matching: Match::Any,
        items: vec![
            contains("Subject", "invoice"),
            RuleItem::Rule(Rule {
                field: "Received".to_string(),
                operator: Operator::Before,
                value: Value::Date(Some(received)),
            }),
            RuleItem::Rule(Rule {
                field: "Size".to_string(),
                operator: Operator::GreaterThan,
                value: Value::Number(Some(500.0)),
            }),
        ],
    };
    let editor = f.editor;

    f.engine
        .widgets()
        .get_as_mut::<RuleEditor>(editor)
        .unwrap()
        .set_rules(rules.clone());
    f.frame();

    assert_eq!(f.rules(), rules);
    assert!(f.log.changes.is_empty());

    let subject = f.part("1.value").unwrap();
    let date = f.part("2.value").unwrap();
    let size = f.part("3.value").unwrap();

    assert_eq!(
        f.engine
            .widgets()
            .get_as::<TextField>(subject)
            .unwrap()
            .text(),
        "invoice"
    );
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<DatePicker>(date)
            .unwrap()
            .get_value(),
        Some(received)
    );
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<TextField>(size)
            .unwrap()
            .value_f64(),
        Some(500.0)
    );
    assert_eq!(f.options("2.operator")[1], "is before");
    assert_eq!(f.options("0.match"), ["All", "Any"]);
}

#[test]
fn set_rules_brings_the_rules_in_line_with_the_fields() {
    let mut editor = RuleEditor::new(fields());

    editor.set_rules(RuleGroup {
        matching: Match::All,
        items: vec![
            contains("Nowhere", "x"),
            RuleItem::Rule(Rule {
                field: "Size".to_string(),
                operator: Operator::Before,
                value: Value::Text("big".to_string()),
            }),
        ],
    });

    assert_eq!(
        editor.rules().items,
        [RuleItem::Rule(Rule {
            field: "Size".to_string(),
            operator: Operator::Is,
            value: Value::Number(None),
        })]
    );

    // Nothing left: one rule on the first field.
    editor.set_rules(RuleGroup::default());

    assert_eq!(editor.rules().items, [contains("Subject", "")]);
}

#[test]
fn rules_are_plain_serializable_data() {
    let rules = RuleGroup {
        matching: Match::All,
        items: vec![
            contains("Subject", "invoice"),
            RuleItem::Group(RuleGroup {
                matching: Match::Any,
                items: vec![
                    RuleItem::Rule(Rule {
                        field: "Received".to_string(),
                        operator: Operator::Before,
                        value: Value::Date(Date::new(2026, 11, 1)),
                    }),
                    RuleItem::Rule(Rule {
                        field: "Size".to_string(),
                        operator: Operator::GreaterThan,
                        value: Value::Number(Some(500.0)),
                    }),
                ],
            }),
        ],
    };
    let json = serde_json::to_string(&rules).unwrap();

    assert!(json.contains("\"2026-11-01\""));
    assert_eq!(serde_json::from_str::<RuleGroup>(&json).unwrap(), rules);
    assert!(serde_json::from_str::<Value>("{\"Date\":\"2026-02-30\"}").is_err());
}

#[test]
fn the_fields_property_reads_one_field_per_line() {
    let mut editor = RuleEditor::new([]);

    assert!(editor.rules().items.is_empty());
    assert!(
        editor
            .set_property(
                "fields",
                &PropertyValue::Text(
                    "Subject: text\nReceived: date\nSize: number\nPriority: choice High, Normal, Low"
                        .to_string()
                ),
            )
            .unwrap()
    );
    assert_eq!(editor.fields(), fields());
    assert_eq!(editor.rules().items, [contains("Subject", "")]);
    assert!(
        editor
            .set_property("groups", &PropertyValue::Bool(true))
            .unwrap()
    );

    let listed = editor
        .properties()
        .into_iter()
        .find(|p| p.name == "fields")
        .unwrap();

    assert_eq!(
        listed.value,
        PropertyValue::Text(
            "Subject: text\nReceived: date\nSize: number\nPriority: choice High, Normal, Low"
                .to_string()
        )
    );
}

#[test]
fn a_disabled_rule_editor_disables_its_rows() {
    let mut f = Fixture::mockup();
    let editor = f.editor;

    f.engine
        .widgets()
        .get_as_mut::<RuleEditor>(editor)
        .unwrap()
        .set_enabled(false);
    f.frame();

    let add = f.part("1.add").unwrap();

    assert!(
        !f.engine
            .widgets()
            .get_as::<GlyphButton>(add)
            .unwrap()
            .is_enabled()
    );

    f.click(add_button(1));

    assert_eq!(f.rules().items.len(), 1);
    assert!(f.log.changes.is_empty());
}

#[test]
fn space_on_plus_adds_a_rule_and_moves_the_focus_to_it() {
    let mut f = Fixture::mockup();
    let add = f.part("1.add").unwrap();

    assert!(f.engine.widgets().set_focus(add));

    f.send(InputEvent::KeyDown {
        key: Key::Char(' '),
        modifiers: Modifiers::empty(),
        repeat: false,
    });
    f.send(InputEvent::KeyUp {
        key: Key::Char(' '),
        modifiers: Modifiers::empty(),
    });

    assert_eq!(f.rules().items.len(), 2);

    let field = f.part("2.field");

    assert_eq!(f.engine.widgets().focused(), field);
}

#[test]
fn a_wider_rule_editor_keeps_the_buttons_at_its_right_edge() {
    let mut f = Fixture::mockup();
    let editor = f.editor;

    f.engine
        .widgets()
        .get_as_mut::<RuleEditor>(editor)
        .unwrap()
        .set_size(size(550, 200));
    f.frame();

    let remove = f.part("1.remove").unwrap();
    let value = f.part("1.value").unwrap();

    assert_eq!(
        f.engine.widgets().get(remove).unwrap().get_origin().x,
        550 - 68
    );
    assert_eq!(f.engine.widgets().get(value).unwrap().get_size().w, 220);
}
