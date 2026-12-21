// `#[derive(Form)]` (22.5): the fields chosen from the types, the attributes, two-way binding,
// and validation that keeps OK disabled.

use pushrod::cache::WidgetCache;
use pushrod::event::{EngineEvent, Event};
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::widget::WidgetId;
use pushrod_derive::{Form, FormChoice};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::struct_form::{FieldKind, FormWidgets, StructForm};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::TextArea;
use pushrod_widgets::text_field::TextField;

#[derive(FormChoice, Debug, Clone, Copy, PartialEq)]
enum Role {
    Viewer,
    #[form(label = "Editor (can publish)")]
    Editor,
    SiteAdmin,
}

#[derive(Form, Debug, Clone, PartialEq)]
struct Person {
    #[form(help = "As it appears on badges")]
    name: String,
    #[form(min = 18, max = 120)]
    age: u32,
    #[form(min = 0, max = 3, decimals = 1)]
    height: f64,
    subscribed: bool,
    role: Role,
    nickname: Option<String>,
    team_size: Option<u16>,
    backup_role: Option<Role>,
    verified: Option<bool>,
    #[form(multiline)]
    notes: String,
    #[form(password)]
    pin: String,
    #[form(read_only, label = "Member ID")]
    member_id: u64,
    #[form(skip)]
    internal: Vec<String>,
}

fn sample() -> Person {
    Person {
        name: "Sample Person".into(),
        age: 30,
        height: 1.75,
        subscribed: true,
        role: Role::Editor,
        nickname: None,
        team_size: Some(4),
        backup_role: None,
        verified: None,
        notes: "First line".into(),
        pin: "0000".into(),
        member_id: 1001,
        internal: vec!["kept".into()],
    }
}

/// A cache with a window panel to hold the form.
fn window() -> (WidgetCache, WidgetId) {
    let mut cache = WidgetCache::new();
    let root = cache.add(Box::new(Panel::new().size(500, 700)));

    (cache, root)
}

/// Types into a field, as the user would, and returns every event.
fn type_into(cache: &mut WidgetCache, id: WidgetId, text: &str) -> Vec<Event> {
    cache.set_focus(id);
    cache.take_pending_events();

    let mut events = cache.handle_event(InputEvent::Text(text.to_string()));

    events.extend(cache.take_pending_events());
    events
}

/// Replaces a text field's text and reports it, as typing over it would.
fn replace(cache: &mut WidgetCache, id: WidgetId, text: &str) -> Vec<Event> {
    cache.get_as_mut::<TextField>(id).unwrap().set_text("");
    type_into(cache, id, text)
}

/// Empties a text field with Backspace, as the user would.
fn clear(cache: &mut WidgetCache, id: WidgetId) {
    let length = cache
        .get_as::<TextField>(id)
        .unwrap()
        .text()
        .chars()
        .count();

    cache.set_focus(id);

    for _ in 0..length {
        cache.handle_event(InputEvent::KeyDown {
            key: Key::Backspace,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    cache.take_pending_events();
}

fn field(widgets: &FormWidgets, index: usize) -> WidgetId {
    widgets.fields[index].1
}

#[test]
fn the_type_picks_the_field() {
    let mut person = sample();
    let (mut cache, root) = window();
    let mut form = Person::form(&mut person);
    let widgets = form.build(&mut cache, root);
    let names: Vec<&str> = form.fields().iter().map(|spec| spec.name).collect();

    assert_eq!(
        names,
        [
            "name",
            "age",
            "height",
            "subscribed",
            "role",
            "nickname",
            "team_size",
            "backup_role",
            "verified",
            "notes",
            "pin",
            "member_id"
        ]
    );
    assert_eq!(widgets.fields.len(), 12);

    // Text, numbers, and the text area show the value.
    assert_eq!(
        cache
            .get_as::<TextField>(field(&widgets, 0))
            .unwrap()
            .text(),
        "Sample Person"
    );
    assert_eq!(
        cache
            .get_as::<TextField>(field(&widgets, 1))
            .unwrap()
            .text(),
        "30"
    );
    assert_eq!(
        cache
            .get_as::<TextField>(field(&widgets, 2))
            .unwrap()
            .text(),
        // Shown rounded to the field's one decimal; the member keeps 1.75 until edited.
        "1.8"
    );
    assert_eq!(
        cache.get_as::<TextArea>(field(&widgets, 9)).unwrap().text(),
        "First line"
    );

    // A bool is a check box with no separate label.
    assert!(widgets.fields[3].0.is_none());
    assert!(
        cache
            .get_as::<CheckBox>(field(&widgets, 3))
            .unwrap()
            .is_checked()
    );

    // An enum is a choice button with a label per variant.
    let role = cache.get_as::<ChoiceButton>(field(&widgets, 4)).unwrap();

    assert_eq!(
        role.texts(),
        ["Viewer", "Editor (can publish)", "Site admin"]
    );
    assert_eq!(role.selected(), Some(1));

    // Options have an empty state.
    assert_eq!(
        cache
            .get_as::<TextField>(field(&widgets, 5))
            .unwrap()
            .text(),
        ""
    );
    assert_eq!(
        cache
            .get_as::<TextField>(field(&widgets, 6))
            .unwrap()
            .text(),
        "4"
    );

    let backup = cache.get_as::<ChoiceButton>(field(&widgets, 7)).unwrap();

    assert_eq!(
        backup.texts(),
        ["", "Viewer", "Editor (can publish)", "Site admin"]
    );
    assert_eq!(backup.selected(), Some(0));
    assert!(
        cache
            .get_as::<CheckBox>(field(&widgets, 8))
            .unwrap()
            .is_indeterminate()
    );

    // Labels come from the names or the attribute; help is the tooltip.
    let label = |index: usize| {
        let id = widgets.fields[index].0.unwrap();

        cache.get_as::<Text>(id).unwrap().get_text()
    };

    assert_eq!(label(0), "Name");
    assert_eq!(label(6), "Team size");
    assert_eq!(label(11), "Member ID");
    assert_eq!(
        cache.get(field(&widgets, 0)).unwrap().tooltip(),
        "As it appears on badges"
    );

    // Read-only fields are disabled; the bounds come from the attribute.
    assert!(!cache.get(field(&widgets, 11)).unwrap().is_enabled());
    assert_eq!(
        form.fields()[1].kind,
        FieldKind::Integer { min: 18, max: 120 }
    );
    assert_eq!(
        form.fields()[2].kind,
        FieldKind::Number {
            min: 0.0,
            max: 3.0,
            decimals: 1
        }
    );
}

#[test]
fn edits_update_the_value() {
    let mut person = sample();
    let (mut cache, root) = window();
    let widgets = Person::form(&mut person).build(&mut cache, root);

    // Live: each event from a field writes it back.
    let events = type_into(&mut cache, field(&widgets, 0), " Jr");

    for event in &events {
        Person::form(&mut person)
            .attach(&widgets)
            .handle_event(&cache, event);
    }

    assert_eq!(person.name, "Sample Person Jr");

    // On OK: every changed field at once.
    replace(&mut cache, field(&widgets, 1), "42");
    replace(&mut cache, field(&widgets, 5), "Sam");
    replace(&mut cache, field(&widgets, 6), "");
    cache
        .get_as_mut::<CheckBox>(field(&widgets, 3))
        .unwrap()
        .set_checked(false);
    cache
        .get_as_mut::<ChoiceButton>(field(&widgets, 4))
        .unwrap()
        .set_selected(Some(2));
    cache
        .get_as_mut::<ChoiceButton>(field(&widgets, 7))
        .unwrap()
        .set_selected(Some(1));

    let written = Person::form(&mut person).attach(&widgets).update(&cache);

    assert_eq!(written, 6);
    assert_eq!(person.age, 42);
    assert_eq!(person.nickname.as_deref(), Some("Sam"));
    assert_eq!(person.team_size, None);
    assert!(!person.subscribed);
    assert_eq!(person.role, Role::SiteAdmin);
    assert_eq!(person.backup_role, Some(Role::Viewer));
    // Untouched and skipped members keep their values.
    assert_eq!(person.height, 1.75);
    assert_eq!(person.member_id, 1001);
    assert_eq!(person.internal, ["kept"]);
}

#[test]
fn the_value_updates_the_fields() {
    let mut person = sample();
    let (mut cache, root) = window();
    let widgets = Person::form(&mut person).build(&mut cache, root);

    person.age = 64;
    person.verified = Some(true);
    person.role = Role::Viewer;
    Person::form(&mut person)
        .attach(&widgets)
        .refresh(&mut cache);

    assert_eq!(
        cache
            .get_as::<TextField>(field(&widgets, 1))
            .unwrap()
            .text(),
        "64"
    );

    let verified = cache.get_as::<CheckBox>(field(&widgets, 8)).unwrap();

    assert!(verified.is_checked() && !verified.is_indeterminate());
    assert_eq!(
        cache
            .get_as::<ChoiceButton>(field(&widgets, 4))
            .unwrap()
            .selected(),
        Some(0)
    );
}

#[test]
fn invalid_input_shows_errors_keeps_ok_disabled_and_is_not_written() {
    let mut person = sample();
    let (mut cache, root) = window();
    let widgets = Person::form(&mut person).build(&mut cache, root);

    cache.open_modal(widgets.root).unwrap();
    cache.take_pending_events();

    // Too young: leaving the field marks it and turns OK off.
    replace(&mut cache, field(&widgets, 1), "12");
    cache.set_focus(field(&widgets, 0));

    let events = cache.take_pending_events();
    let age = cache.get_as::<TextField>(field(&widgets, 1)).unwrap();

    assert_eq!(
        age.validation_message(),
        Some("Enter a whole number from 18 to 120")
    );
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Engine(EngineEvent::ValidationChanged { valid: false, .. })
    )));
    assert!(!cache.get(widgets.ok).unwrap().is_enabled());
    assert_eq!(Person::form(&mut person).attach(&widgets).update(&cache), 0);
    assert_eq!(person.age, 30);

    // A required number left empty.
    clear(&mut cache, field(&widgets, 2));
    cache.set_focus(field(&widgets, 0));
    cache.take_pending_events();

    assert_eq!(
        cache
            .get_as::<TextField>(field(&widgets, 2))
            .unwrap()
            .validation_message(),
        Some("Height is required")
    );

    // Fixing both turns OK back on.
    replace(&mut cache, field(&widgets, 1), "19");
    replace(&mut cache, field(&widgets, 2), "1.9");
    cache.set_focus(field(&widgets, 0));
    cache.take_pending_events();

    assert!(cache.get(widgets.ok).unwrap().is_enabled());
    assert_eq!(Person::form(&mut person).attach(&widgets).update(&cache), 2);
    assert_eq!((person.age, person.height), (19, 1.9));
}

#[test]
fn refresh_clears_the_errors_of_a_cancelled_edit() {
    let mut person = sample();
    let (mut cache, root) = window();
    let widgets = Person::form(&mut person).build(&mut cache, root);

    cache.open_modal(widgets.root).unwrap();
    replace(&mut cache, field(&widgets, 1), "12");
    cache.set_focus(field(&widgets, 0));
    cache.take_pending_events();

    assert!(!cache.get(widgets.ok).unwrap().is_enabled());

    // Cancel, then show the value again as the dialog reopens.
    Person::form(&mut person)
        .attach(&widgets)
        .refresh(&mut cache);

    let age = cache.get_as::<TextField>(field(&widgets, 1)).unwrap();

    assert_eq!(age.text(), "30");
    assert_eq!(age.validation_message(), None);
    assert!(cache.get(widgets.ok).unwrap().is_enabled());
    assert!(cache.validation(widgets.root).is_some());
}

#[test]
fn untouched_members_are_not_written() {
    let mut person = sample();

    person.name = "Tab\there".into();
    person.height = 1.723456;
    person.member_id = 7;

    let (mut cache, root) = window();
    let widgets = Person::form(&mut person).build(&mut cache, root);

    assert_eq!(
        cache
            .get_as::<TextField>(field(&widgets, 0))
            .unwrap()
            .text(),
        "Tabhere"
    );
    assert_eq!(Person::form(&mut person).attach(&widgets).update(&cache), 0);
    assert_eq!(person.name, "Tab\there");
    assert_eq!(person.height, 1.723456);
}

#[test]
fn a_u64_above_i64_max_is_valid() {
    #[derive(Form)]
    struct Record {
        id: u64,
    }

    let mut record = Record { id: u64::MAX };
    let (mut cache, root) = window();
    let widgets = Record::form(&mut record).build(&mut cache, root);

    cache.open_modal(widgets.root).unwrap();
    cache.set_focus(field(&widgets, 0));
    cache.set_focus(widgets.ok);
    cache.take_pending_events();

    let id = cache.get_as::<TextField>(field(&widgets, 0)).unwrap();

    assert_eq!(id.text(), u64::MAX.to_string());
    assert_eq!(id.validation_message(), None);
    assert!(cache.get(widgets.ok).unwrap().is_enabled());

    replace(&mut cache, field(&widgets, 0), "18446744073709551614");

    assert_eq!(Record::form(&mut record).attach(&widgets).update(&cache), 1);
    assert_eq!(record.id, u64::MAX - 1);
}

#[test]
fn a_form_can_be_built_inside_a_generic_struct() {
    #[derive(Form)]
    struct Wrapper<T: Clone> {
        title: String,
        #[form(skip)]
        payload: T,
    }

    let mut wrapper = Wrapper {
        title: "Box".to_string(),
        payload: 3_u8,
    };
    let form = Wrapper::form(&mut wrapper);

    assert_eq!(form.fields().len(), 1);
    assert_eq!(form.value().payload, 3);
}

#[test]
fn a_struct_form_starts_unbuilt() {
    let mut person = sample();
    let form: StructForm<'_, Person> = Person::form(&mut person).width(420);

    assert!(form.widgets().is_none());
    assert_eq!(form.field("name"), None);
}
