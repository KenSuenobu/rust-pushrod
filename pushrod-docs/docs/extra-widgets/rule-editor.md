---
sidebar_position: 9.595
title: Rule editor
description: "Rows of field, operator, and value with add and remove buttons, joined by All or Any."
---

# Rule editor

`RuleEditor` (module `pushrod_extra_widgets::rule_editor`, registered as `extra.rule_editor`) **builds conditions without a query language**: a line "Match All / Any of the following:", then one row per rule. Use it for smart folders, mail filters, and advanced search. `rules()` returns the conditions as plain data that your application evaluates, and that serializes with `serde`.

![Two steps: one rule, Subject contains invoice; then + adds a row, and a date field, Received, gets date operators such as is before (RulesChanged)](/img/screenshots/rule-editor.png)

- **Fields:** the rule editor is made from the `Field`s a rule can test, each with a name and a kind: `Field::text`, `Field::number`, `Field::date`, or `Field::choice` with its options.
- **Each row** has a field choice, an operator choice, a value editor, and `-` and `+` buttons.
- **Operators follow the field's kind**, and so does the value editor:

| Field kind | Operators | Value editor |
|---|---|---|
| Text | contains, does not contain, is, is not, begins with, ends with | a [text field](../widgets/text-field.md) |
| Number | is, is not, is greater than, is less than | a number field |
| Date | is, is before, is after | a [date picker](date-picker.md) |
| Choice | is, is not | a [choice button](../widgets/choice-button.md) of the field's options |

- **Choosing another field** starts the rule over, with that field's first operator and an empty value.
- **`+`** adds a rule, on the first field, after its row. **`-`** removes the row's rule; on the only rule left, it starts the rule over instead, so there is always a `+`.
- **Match All or Any:** the choice on the first line says whether every rule must be met, or any one.
- **Nested groups** (optional): with `groups(true)`, **Alt-click** `+` to add a group, "Any of the following", with one rule. A group's line has its own All / Any choice and `-` and `+`: `+` adds a rule at the top of the group (Alt-click: a group), and `-` removes the group and its rules. A group's rules are moved 20 pixels to the right, and a group left without rules is removed.
- **Keyboard:** every choice, field, and button takes the focus with **Tab**. After `+`, the focus goes to the new row's field choice; after `-`, to the row that took its place.

```mermaid
flowchart LR
    F[field choice] -- "another field" --> O[operator choice and value editor for its kind]
    P["+"] -- "a rule (Alt: a group)" --> R[rows]
    M["-"] -- "removes the rule or group" --> R
    R -- RulesChanged --> A[application callbacks]
    R -- "rules()" --> D[RuleGroup: plain, serializable data]
```

## Creating it

```rust checked title="src/filter.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::rule_editor::{
    Field, Match, Operator, Rule, RuleEditor, RuleEditorCallbacks, RuleGroup, RuleItem, Value,
};

/// The mail filter the user built.
#[derive(Debug, Default)]
pub struct Session {
    /// The filter's conditions, after the last change.
    pub filter: RuleGroup,
}

/// Adds a rule editor for a mail filter, starting with "Subject contains invoice".
///
/// # Arguments
///
/// * `engine` - The engine to add it to.
///
/// # Returns
///
/// The rule editor's ID.
pub fn build(engine: &mut Engine<Session>) -> WidgetId {
    let mut filter = RuleEditor::new([
        Field::text("Subject"),
        Field::date("Received"),
        Field::number("Size"),
        Field::choice("Priority", ["High", "Normal", "Low"]),
    ])
    .at(12, 12)
    .size(450, 120)
    .groups(true);

    filter.set_rules(RuleGroup {
        matching: Match::All,
        items: vec![RuleItem::Rule(Rule {
            field: "Subject".to_string(),
            operator: Operator::Contains,
            value: Value::Text("invoice".to_string()),
        })],
    });

    let id = engine.add_widget(filter);

    engine.on_rules_change(id, |session, ui, id| {
        session.filter = ui.widgets().get_as::<RuleEditor>(id).unwrap().rules();
    });
    id
}
```

## The rules

`rules()` returns a `RuleGroup`: `matching` (`Match::All` or `Match::Any`) and `items`, top to bottom, each a `RuleItem::Rule` or a nested `RuleItem::Group`. A `Rule` has the name of its `field`, an `operator` (`Operator::Contains`, `Operator::Before`, and so on; `label()` gives the words shown), and a `value`:

| Value | For a field of kind | Holds |
|---|---|---|
| `Value::Text(String)` | text | the text typed; empty at first |
| `Value::Number(Option<f64>)` | number | the number, or `None` while the field holds none |
| `Value::Date(Option<Date>)` | date | the date, or `None`; serialized as `"YYYY-MM-DD"` |
| `Value::Choice(String)` | choice | the option chosen; the first at first |

Every type derives `Serialize` and `Deserialize`, so an application can save the rules (with `serde_json`, for example) and give them back with `set_rules`.

## Reading and setting

| Method | What it does |
|---|---|
| `RuleEditor::new(fields)` | a rule editor of the fields, with one rule on the first field and "Match All"; 450 by 120 pixels |
| `groups(true)` | lets the user add nested groups with Alt-click on `+` |
| `rules()` | the conditions, as plain data |
| `set_rules(rules)` | replaces the conditions; no event |
| `fields()` and `set_fields(fields)` | the fields; setting them keeps the rules that still fit; no event |
| `FieldKind::operators()` | the operators a field of the kind offers, in order |

`set_rules` and `set_fields` bring the rules in line with the fields: a rule on a field the editor does not have is dropped, an operator the field's kind does not offer becomes its first, a value of the wrong kind becomes empty, and a nested group left without rules is dropped. When nothing is left, there is one rule on the first field.

Each line is 32 pixels below the one before, from 46 pixels down. Give the rule editor the height of the rules it should show, as rows below its bottom edge are cut off. The `-` and `+` buttons stay at the right edge, and each value editor takes the width up to them.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `RulesChanged { id }` | Any rule added, removed, or edited | `on_rules_change(id, ..)` |

`RulesChanged` is a [custom event](../events/custom-events.md), posted when the user adds, removes, or edits a rule, or changes All or Any. Its callback comes from the `RuleEditorCallbacks` trait, implemented for `Engine`; read the new conditions with `rules()`. Changes made from code emit nothing.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## In a form

As `extra.rule_editor`, it takes `fields`, one field per line, `Name: kind`, where the kind is `text`, `number`, `date`, or `choice` followed by its options separated by commas, such as `Priority: choice High, Normal, Low`; and `groups` (`false` by default).

## Parts

The one part, `rows`, holds the rows' widgets, named `"<line>.<role>"` with lines counted from 0 at the top: `0.label`, `0.match`, and `0.following` on the first line; `field`, `operator`, `value`, `remove`, and `add` on a rule's line; and `label`, `match`, `following`, `remove`, and `add` on a nested group's line. They are made again whenever the rules gain or lose a row, or a rule's field changes.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Rule Editor**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSPredicateEditor and NSRuleEditor (smart folders), mail-filter editors in KDE and GTK applications, Windows advanced search. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- A scroll bar when the rows are taller than the rule editor.
- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
