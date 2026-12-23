// Form validation (6.14): field marks, the summary, the default button, events, and form files.

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event};
use pushrod::form::validation::{FormValidation, Validator, When};
use pushrod::form::{FormFile, FormWriter, Property};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::validation_summary::ValidationSummary;

/// The email pattern of the mockup.
const EMAIL: &str = r"[^@\s]+@[^@\s]+\.[^@\s]+";

/// The ids of the mockup's dialog.
struct Dialog {
    root: WidgetId,
    summary: WidgetId,
    name: WidgetId,
    email: WidgetId,
    ok: WidgetId,
}

/// Builds the mockup's dialog (a summary, Name, Email, and a default OK) inside a window panel,
/// without opening it.
fn build(cache: &mut WidgetCache) -> Dialog {
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 300)));

    let root = cache.add_child(0, Box::new(Panel::new().at(0, 0).size(320, 260)));
    let summary = cache.add_child(
        root,
        Box::new(ValidationSummary::new().at(10, 10).width(300)),
    );
    let name = cache.add_child(root, Box::new(TextField::new().at(70, 100).size(230, 26)));
    let email = cache.add_child(root, Box::new(TextField::new().at(70, 140).size(230, 26)));
    let ok = cache.add_child(
        root,
        Box::new(
            Button::new("OK")
                .at(210, 220)
                .size(90, 26)
                .default_action()
                .dismisses_dialog(),
        ),
    );

    Dialog {
        root,
        summary,
        name,
        email,
        ok,
    }
}

/// The mockup's validation: a required name and a whole email address.
fn validation(d: &Dialog) -> FormValidation {
    FormValidation::new(d.root)
        .field(d.name, vec![Validator::required("Name is required")])
        .field(
            d.email,
            vec![
                Validator::pattern(EMAIL, "Enter a whole address, like jo@example.com")
                    .unwrap()
                    .with_summary("Email is not a whole address"),
            ],
        )
}

/// A cache with the dialog open and validated.
fn open(form: impl Fn(&Dialog) -> FormValidation) -> (WidgetCache, Dialog) {
    let mut cache = WidgetCache::new();
    let d = build(&mut cache);

    cache.set_validation(form(&d));
    cache.open_modal(d.root).unwrap();
    cache.take_pending_events();
    (cache, d)
}

fn field(cache: &WidgetCache, id: WidgetId) -> &TextField {
    cache.get_as::<TextField>(id).unwrap()
}

fn key(key: Key) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat: false,
    }
}

/// Focuses a field and types into it, returning every event.
fn type_into(cache: &mut WidgetCache, id: WidgetId, text: &str) -> Vec<Event> {
    cache.set_focus(id);

    let mut events = cache.handle_event(InputEvent::Text(text.to_string()));

    events.extend(cache.take_pending_events());
    events
}

/// Moves the focus to `id` (leaving the focused field), returning every event.
fn leave_to(cache: &mut WidgetCache, id: WidgetId) -> Vec<Event> {
    cache.set_focus(id);
    cache.take_pending_events()
}

/// Clicks a point, returning every event.
fn click(cache: &mut WidgetCache, x: i32, y: i32) -> Vec<Event> {
    let position = point(x, y);
    let mut events = cache.handle_event(InputEvent::MouseMove { position });

    events.extend(cache.handle_event(InputEvent::MouseDown {
        position,
        button: MouseButton::Left,
        clicks: 1,
    }));
    events.extend(cache.handle_event(InputEvent::MouseUp {
        position,
        button: MouseButton::Left,
        clicks: 1,
    }));
    events.extend(cache.take_pending_events());
    events
}

fn changes(events: &[Event]) -> Vec<(WidgetId, bool, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Engine(EngineEvent::ValidationChanged { id, valid, message }) => {
                Some((*id, *valid, message.clone()))
            }
            _ => None,
        })
        .collect()
}

fn failures(events: &[Event]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Engine(EngineEvent::ValidationFailed { count }) => Some(*count),
            _ => None,
        })
        .collect()
}

#[test]
fn typing_does_not_mark_and_leaving_does() {
    let (mut cache, d) = open(validation);

    // Frame 1: typing an incomplete address shows nothing yet.
    let events = type_into(&mut cache, d.email, "jo@");

    assert!(changes(&events).is_empty());
    assert_eq!(field(&cache, d.email).validation_message(), None);
    assert!(cache.get(d.ok).unwrap().is_enabled());

    // Frame 2: leaving it marks it, says why, and turns OK off.
    let events = leave_to(&mut cache, d.name);

    assert_eq!(
        changes(&events),
        vec![(
            d.email,
            false,
            "Enter a whole address, like jo@example.com".to_string()
        )]
    );
    assert_eq!(
        field(&cache, d.email).validation_message(),
        Some("Enter a whole address, like jo@example.com")
    );
    assert_eq!(field(&cache, d.email).get_size(), size(230, 42));
    assert!(!cache.get(d.ok).unwrap().is_enabled());
    assert!(cache.disabled_by_validation(d.ok));
    // The summary waits for a submit.
    assert!(cache.get(d.summary).unwrap().is_hidden());
}

#[test]
fn screen_readers_hear_the_message() {
    let (mut cache, d) = open(validation);

    type_into(&mut cache, d.email, "jo@");
    leave_to(&mut cache, d.name);

    let description = cache.get(d.email).unwrap().accessibility().description;

    assert!(description.contains("Enter a whole address, like jo@example.com"));
}

#[test]
fn fixing_a_field_clears_it_while_typing_and_turns_ok_back_on() {
    let (mut cache, d) = open(validation);

    type_into(&mut cache, d.email, "jo@");
    leave_to(&mut cache, d.name);

    // Frame 4: a marked field is checked on every change, so the fix shows at once.
    let events = type_into(&mut cache, d.email, "example.com");

    assert_eq!(changes(&events), vec![(d.email, true, String::new())]);
    assert_eq!(field(&cache, d.email).validation_message(), None);
    assert_eq!(field(&cache, d.email).get_size(), size(230, 26));
    assert!(cache.get(d.ok).unwrap().is_enabled());
    assert!(!cache.disabled_by_validation(d.ok));
}

#[test]
fn pressing_ok_with_errors_shows_the_summary_and_keeps_the_dialog_open() {
    let (mut cache, d) = open(validation);

    type_into(&mut cache, d.email, "jo@");

    // OK is still on (the address was not left yet), so it can be pressed: frame 3.
    let events = click(&mut cache, 250, 230);

    assert_eq!(failures(&events), vec![2]);
    assert_eq!(cache.top_modal(), Some(d.root));
    assert_eq!(cache.focused(), Some(d.name));
    assert_eq!(
        field(&cache, d.name).validation_message(),
        Some("Name is required")
    );

    let summary = cache.get_as::<ValidationSummary>(d.summary).unwrap();
    let listed: Vec<&str> = summary
        .errors()
        .iter()
        .map(|e| e.summary.as_str())
        .collect();

    assert!(!summary.is_hidden());
    assert_eq!(
        listed,
        vec!["Name is required", "Email is not a whole address"]
    );
    assert!(!cache.get(d.ok).unwrap().is_enabled());
}

#[test]
fn with_the_setting_off_ok_stays_enabled_and_checks_on_press() {
    let (mut cache, d) = open(|d| validation(d).disable_default_when_invalid(false));

    type_into(&mut cache, d.email, "jo@");
    leave_to(&mut cache, d.name);
    assert!(cache.get(d.ok).unwrap().is_enabled());

    let events = click(&mut cache, 250, 230);

    assert_eq!(failures(&events), vec![2]);
    assert_eq!(cache.top_modal(), Some(d.root));
    assert_eq!(cache.focused(), Some(d.name));

    // Fixed, the same press closes the dialog.
    type_into(&mut cache, d.name, "Jo Example");
    type_into(&mut cache, d.email, "example.com");
    assert!(cache.validation_errors(d.root).is_empty());
    assert!(cache.get(d.summary).unwrap().is_hidden());

    let events = click(&mut cache, 250, 230);

    assert!(failures(&events).is_empty());
    assert_eq!(cache.top_modal(), None);
}

#[test]
fn clicking_a_summary_line_focuses_its_field() {
    let (mut cache, d) = open(validation);

    type_into(&mut cache, d.email, "jo@");
    cache.validate_form(d.root).unwrap();
    cache.set_focus(d.ok);

    // The summary is at (10, 10): its title is 20 pixels high, then 18 per line.
    click(&mut cache, 40, 10 + 20 + 18 + 5);
    assert_eq!(cache.focused(), Some(d.email));

    click(&mut cache, 40, 10 + 20 + 5);
    assert_eq!(cache.focused(), Some(d.name));
}

#[test]
fn on_change_checks_while_typing_and_on_submit_waits() {
    let (mut cache, d) = open(|d| {
        validation(d)
            .when(When::OnChange)
            .field_when(d.name, When::OnSubmit)
    });

    let events = type_into(&mut cache, d.email, "jo");

    assert_eq!(changes(&events).len(), 1);

    type_into(&mut cache, d.name, "x");
    cache.handle_event(key(Key::Backspace));
    leave_to(&mut cache, d.email);
    assert_eq!(field(&cache, d.name).validation_message(), None);

    assert_eq!(cache.validate_form(d.root).unwrap(), 2);
    assert_eq!(
        field(&cache, d.name).validation_message(),
        Some("Name is required")
    );
}

#[test]
fn matches_rechecks_when_the_other_field_changes() {
    let (mut cache, d) = open(|d| {
        FormValidation::new(d.root).field(d.email, vec![Validator::matches(d.name, "Differs")])
    });

    type_into(&mut cache, d.name, "secret");
    type_into(&mut cache, d.email, "secrex");
    leave_to(&mut cache, d.name);
    assert_eq!(field(&cache, d.email).validation_message(), Some("Differs"));

    cache.set_focus(d.name);
    cache.handle_event(key(Key::Backspace));
    cache.take_pending_events();
    let events = type_into(&mut cache, d.name, "x");

    assert_eq!(changes(&events), vec![(d.email, true, String::new())]);
}

#[test]
fn removing_the_validation_clears_everything() {
    let (mut cache, d) = open(validation);

    type_into(&mut cache, d.email, "jo@");
    cache.validate_form(d.root).unwrap();
    cache.remove_validation(d.root);

    assert_eq!(field(&cache, d.email).validation_message(), None);
    assert!(cache.get(d.summary).unwrap().is_hidden());
    assert!(cache.get(d.ok).unwrap().is_enabled());
}

#[test]
fn validators_round_trip_through_form_files() {
    let mut cache = WidgetCache::new();
    let d = build(&mut cache);

    cache.set_validation(
        validation(&d)
            .when(When::OnChange)
            .disable_default_when_invalid(false)
            .field(d.email, vec![Validator::matches(d.name, "Differs")])
            .field_when(d.email, When::OnLeave),
    );

    let mut writer = FormWriter::new();

    pushrod_widgets::register_form_types(&mut writer);
    writer.add_form("Contact", &cache, d.root).unwrap();

    let bytes = writer.to_bytes().unwrap();
    let file = FormFile::from_bytes(&bytes).unwrap();
    let stored = file
        .objects
        .iter()
        .flat_map(|o| o.properties.iter())
        .filter(|p| matches!(p, Property::Validator(_)))
        .count();

    assert_eq!(stored, 3);

    let mut engine: Engine = Engine::new(size(400, 300), 30);

    pushrod_widgets::register(engine.widget_registry());

    let handle = engine.load_form(&file, "Contact").unwrap();
    let loaded = engine.widgets().validation(handle.root()).unwrap().clone();
    let name = handle.id(2).unwrap();
    let email = handle.id(3).unwrap();
    // Loading names the validation after its form, so errors can name the form.
    let mut expected = validation(&d)
        .named("Contact")
        .when(When::OnChange)
        .disable_default_when_invalid(false)
        .field(d.email, vec![Validator::matches(d.name, "Differs")])
        .field_when(d.email, When::OnLeave);

    expected.remap(|id| match id {
        id if id == d.root => Some(handle.root()),
        id if id == d.name => Some(name),
        id if id == d.email => Some(email),
        _ => None,
    });

    assert_eq!(loaded, expected);
}

#[test]
fn an_invalid_field_draws_a_two_pixel_outline_and_its_message_in_the_error_color() {
    use pushrod::backend::headless::{PaintCall, RecordingPainter};
    use pushrod::color::Color;
    use pushrod::geometry::Rect;

    let mut field = TextField::new().size(230, 26);

    field.set_validation_message(Some("Name is required"));

    let mut p = RecordingPainter::default();

    field.paint(&mut p);

    let outlines: Vec<Rect> = p
        .calls
        .iter()
        .filter_map(|c| match c {
            PaintCall::Rect(r, color) if *color == Color::ERROR => Some(*r),
            _ => None,
        })
        .collect();

    assert_eq!(
        outlines,
        vec![Rect::new(2, 2, 226, 22), Rect::new(3, 3, 224, 20)]
    );
    assert!(p.calls.iter().any(|c| matches!(
        c,
        PaintCall::Text(r, text, color)
            if text == "Name is required" && *color == Color::ERROR && r.y >= 26
    )));

    // A theme replaces the color.
    let mut themed = TextField::new().size(230, 26).error_color(Color::BLUE);

    themed.set_validation_message(Some("x"));

    let mut p = RecordingPainter::default();

    themed.paint(&mut p);
    assert!(
        p.calls
            .iter()
            .any(|c| matches!(c, PaintCall::Rect(_, color) if *color == Color::BLUE))
    );
}
