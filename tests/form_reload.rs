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

//! `Engine::reload_form` (issue #822): a changed form file is swapped into a window that shows
//! the form, with the headless backend.  Widgets the new file still has are kept, with what was
//! typed into them, their focus, and their callbacks; new ones are added; those it no longer has
//! are removed; and a file that cannot be loaded changes nothing.  Sample data is fictional.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::error::{Error, Result};
use pushrod::event::{EngineEvent, Event, EventCtx, EventKind, EventMask, Propagation};
use pushrod::form::{FormFile, FormValue, LayoutSpec, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::paint::Painter;
use pushrod::properties::{self, core_properties, set_core_property};
use pushrod::registry::{EventInfo, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use std::time::{Duration, Instant};

/// A text field: `text` can be set at any time, `caption` only when the field is created.
struct Field {
    core: WidgetCore,
    text: String,
    caption: String,
}

impl Widget for Field {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let id = self.get_id();

        if let Event::PointerReleased {
            id: target,
            button,
            count,
            ..
        } = event
            && *target == id
        {
            ctx.emit(Event::Clicked {
                id,
                button: *button,
                count: *count,
            });
        }

        Propagation::Continue
    }

    fn properties(&self) -> Vec<properties::Property> {
        let mut listed = core_properties(self);

        listed.push(properties::Property::new(
            "text",
            PropertyValue::Text(self.text.clone()),
        ));
        listed
    }

    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        if name != "text" {
            return set_core_property(self, name, value);
        }

        let PropertyValue::Text(text) = value else {
            return Err(Error::property("text", "is text"));
        };
        let changed = self.text != *text;

        self.text = text.clone();
        Ok(changed)
    }
}

/// The event a field emits itself.
const FIELD_EVENTS: &[EventInfo] =
    &[
        EventInfo::new("Clicked", "The field was clicked.", EventKind::Clicked, &[])
            .with_callback("on_click"),
    ];

/// One widget of the sample form: its registered type, its ID symbol, and its `text`.
type Item<'a> = (&'a str, &'a str, &'a str);

/// The sample form: a label, a name field, and a notes area.
const CONTACT: &[Item] = &[
    ("test.field", "NAME_LABEL", "Name"),
    ("test.field", "NAME_FIELD", ""),
    ("test.area", "NOTES_AREA", ""),
];

/// Builds the form `Contact`: a panel named `PANEL` holding `items`, one below the other every
/// 30 pixels, or laid out in a column with `spacing` between them when it is given.
fn contact(items: &[Item], spacing: Option<i32>) -> FormFile {
    let mut file = FormFile::new();
    let mut panel = ObjectRecord::new("test.panel");

    panel.width = 200;
    panel.height = 200;

    if let Some(spacing) = spacing {
        panel
            .properties
            .push(Property::Layout(LayoutSpec::new(1, vec![spacing, 0])));
    }

    let root = file.add_object(None, panel);

    file.add_symbol(SymbolKind::Id, root, "PANEL");

    for (row, (type_name, symbol, text)) in items.iter().enumerate() {
        let mut record = ObjectRecord::new(type_name);

        record.y = 30 * row as i32;
        record.width = 100;
        record.height = 20;
        record.properties.push(Property::named(
            "text",
            FormValue::Text((*text).to_string()),
        ));

        let number = file.add_object(Some(root), record);

        file.add_symbol(SymbolKind::Id, number, symbol);
    }

    file.add_form("Contact", root);

    // As a saved file is read.
    FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap()
}

/// Sets a named property of the object with the given ID symbol.
fn set(file: &mut FormFile, symbol: &str, name: &str, value: &str) {
    let number = file
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == symbol)
        .unwrap()
        .id;
    let properties = &mut file.objects[number as usize].properties;

    properties
        .retain(|property| !matches!(property, Property::Named { name: set, .. } if set == name));
    properties.push(Property::named(name, FormValue::Text(value.to_string())));
}

/// What the application's callbacks heard.
#[derive(Default)]
struct Heard {
    /// The clicks the `on_click` callbacks heard, by the name each callback gives.
    clicks: Vec<String>,
    /// Every event of the engine's event stream.
    events: Vec<Event>,
}

/// An engine that builds the sample form's widget types, and notes every event.
fn engine() -> Engine<Heard> {
    let mut engine: Engine<Heard> = Engine::new(size(320, 240), 60);

    engine.on_event(|heard, _ui, event| heard.events.push(event.clone()));

    for (name, focusable) in [
        ("test.panel", false),
        ("test.field", true),
        ("test.area", true),
    ] {
        engine
            .widget_registry()
            .register_with_events(name, FIELD_EVENTS, move |properties| {
                let mut field = Field {
                    core: WidgetCore::new(point(0, 0), size(100, 20)),
                    text: properties.get_text("text").unwrap_or_default().to_string(),
                    caption: properties
                        .get_text("caption")
                        .unwrap_or_default()
                        .to_string(),
                };

                field.core.set_event_mask(EventMask::ALL);

                if focusable {
                    field.set_behavior(Behavior::FOCUSABLE);
                }

                Ok(Box::new(field))
            });
    }

    engine
}

/// Returns a field's text.
fn text(engine: &mut Engine<Heard>, id: WidgetId) -> String {
    engine
        .widgets()
        .get_as::<Field>(id)
        .expect("the field is in the window")
        .text
        .clone()
}

/// Types into a field, as the user would.
fn type_into(engine: &mut Engine<Heard>, id: WidgetId, typed: &str) {
    engine.widgets().get_as_mut::<Field>(id).unwrap().text = typed.to_string();
}

/// Clicks a widget and returns the clicks the callbacks heard.
fn press(engine: &mut Engine<Heard>, id: WidgetId) -> Vec<String> {
    let origin = engine.widgets().get(id).unwrap().get_origin();
    let mut heard = Heard::default();

    engine.dispatch(
        InputEvent::MouseDown {
            position: point(origin.x + 5, origin.y + 5),
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut heard,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position: point(origin.x + 5, origin.y + 5),
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut heard,
    );
    heard.clicks
}

/// Delivers the waiting events to the application's callbacks, lays the window out, and draws
/// it with the headless backend.  Returns the events the callbacks heard.
fn draw(engine: &mut Engine<Heard>) -> Vec<Event> {
    let mut heard = Heard::default();
    let mut backend = HeadlessBackend::new(size(320, 240));

    engine.advance(Instant::now(), &mut heard);
    engine.widgets().draw_loop(&mut backend);
    heard.events
}

/// Returns the names of the widgets in a part of a reload's report.
fn names(widgets: &[pushrod::form::ReloadedWidget]) -> Vec<&str> {
    widgets
        .iter()
        .map(|widget| widget.name.as_deref().unwrap_or("-"))
        .collect()
}

#[test]
fn a_changed_label_and_spacing_reach_the_window_and_typed_text_stays() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, Some(4)), "Contact")
        .unwrap();
    let label = handle.named("NAME_LABEL").unwrap();
    let field = handle.named("NAME_FIELD").unwrap();

    draw(&mut engine);

    let before = engine.widgets().get(field).unwrap().get_origin();

    type_into(&mut engine, field, "Jane Example");
    assert!(engine.widgets().set_focus(field));
    engine.on_click(field, |heard, _ui| heard.clicks.push("name".to_string()));

    let mut changed = contact(CONTACT, Some(10));

    set(&mut changed, "NAME_LABEL", "text", "Full name");

    let started = Instant::now();
    let reload = engine.reload_form("Contact", &changed).unwrap();
    let events = draw(&mut engine);

    assert!(
        started.elapsed() < Duration::from_millis(200),
        "the change is on screen in under 200 ms, not {:?}",
        started.elapsed()
    );
    assert_eq!(
        names(reload.kept()),
        ["PANEL", "NAME_LABEL", "NAME_FIELD", "NOTES_AREA"]
    );
    assert!(reload.added().is_empty());
    assert!(reload.removed().is_empty());
    assert!(reload.unbound_events().is_empty());
    assert_eq!(reload.handle().named("NAME_FIELD"), Some(field));
    assert_eq!(reload.handle().root(), handle.root());

    assert_eq!(text(&mut engine, label), "Full name");
    assert_eq!(
        text(&mut engine, field),
        "Jane Example",
        "typed text is kept"
    );
    assert_eq!(engine.widgets().focused(), Some(field), "focus is kept");
    assert_eq!(
        engine.widgets().get(field).unwrap().get_origin().y - before.y,
        6,
        "the column's spacing went from 4 to 10"
    );
    assert_eq!(press(&mut engine, field), ["name"], "the callback is kept");
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Engine(EngineEvent::PropertyChanged { id, name }) if *id == label && name == "text"
        )),
        "the application hears what changed"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Engine(EngineEvent::WidgetRemoved { .. }))),
        "nothing was rebuilt"
    );
}

#[test]
fn a_reload_of_a_large_form_takes_well_under_200_ms() {
    let items: Vec<(String, String)> = (0..300)
        .map(|row| (format!("FIELD_{row}"), format!("Row {row}")))
        .collect();
    let build = |suffix: &str| {
        let items: Vec<Item> = items
            .iter()
            .map(|(symbol, text)| ("test.field", symbol.as_str(), text.as_str()))
            .collect();
        let mut file = contact(&items, Some(2));

        if !suffix.is_empty() {
            set(&mut file, "FIELD_7", "text", suffix);
        }

        file
    };
    let mut engine = engine();
    let handle = engine.load_form(&build(""), "Contact").unwrap();
    let started = Instant::now();
    let reload = engine.reload_form("Contact", &build("Changed")).unwrap();

    draw(&mut engine);

    assert!(started.elapsed() < Duration::from_millis(200));
    assert_eq!(reload.kept().len(), 301);
    assert_eq!(
        text(&mut engine, handle.named("FIELD_7").unwrap()),
        "Changed"
    );
}

#[test]
fn a_property_is_kept_unless_the_form_changed_it() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();
    let field = handle.named("NAME_FIELD").unwrap();
    let notes = handle.named("NOTES_AREA").unwrap();

    type_into(&mut engine, field, "Jane Example");
    type_into(&mut engine, notes, "Call back on Monday");

    // The form now gives the name field a text of its own; the notes area is as it was.
    let mut changed = contact(CONTACT, None);

    set(&mut changed, "NAME_FIELD", "text", "Your name");
    changed.objects[2].x = 40;
    changed.objects[2].width = 150;

    engine.reload_form("Contact", &changed).unwrap();

    assert_eq!(text(&mut engine, field), "Your name", "the form changed it");
    assert_eq!(text(&mut engine, notes), "Call back on Monday");

    let widget = engine.widgets().get(field).unwrap();

    assert_eq!(widget.get_origin(), point(40, 30));
    assert_eq!(widget.get_size(), size(150, 20));

    // Reloading the same file again changes nothing, whatever was typed meanwhile.
    type_into(&mut engine, field, "Jane Example");
    engine.reload_form("Contact", &changed).unwrap();
    assert_eq!(text(&mut engine, field), "Jane Example");
}

#[test]
fn an_added_widget_shows_and_a_removed_one_hands_its_focus_on() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();
    let field = handle.named("NAME_FIELD").unwrap();
    let notes = handle.named("NOTES_AREA").unwrap();

    type_into(&mut engine, field, "Jane Example");
    assert!(engine.widgets().set_focus(notes));

    // The notes area goes, and an e-mail field takes its place.
    let changed = contact(
        &[CONTACT[0], CONTACT[1], ("test.field", "EMAIL_FIELD", "")],
        None,
    );
    let reload = engine.reload_form("Contact", &changed).unwrap();
    let events = draw(&mut engine);
    let email = reload.handle().named("EMAIL_FIELD").unwrap();

    assert_eq!(names(reload.kept()), ["PANEL", "NAME_LABEL", "NAME_FIELD"]);
    assert_eq!(names(reload.added()), ["EMAIL_FIELD"]);
    assert_eq!(names(reload.removed()), ["NOTES_AREA"]);
    assert_eq!(reload.added()[0].id, email);
    assert_eq!(reload.removed()[0].id, notes);

    assert!(engine.widgets().get(notes).is_none(), "the notes are gone");
    assert_eq!(reload.handle().named("NOTES_AREA"), None);
    assert_eq!(
        engine.widgets().get(email).unwrap().get_parent(),
        handle.root()
    );
    assert_eq!(
        engine.widgets().get(email).unwrap().name(),
        Some("EMAIL_FIELD")
    );
    assert_eq!(engine.widgets().focused(), Some(email), "focus moved on");
    assert_eq!(text(&mut engine, field), "Jane Example");

    // The new field was not there when the application registered its callbacks.
    assert!(
        reload
            .unbound_events()
            .iter()
            .any(|event| event.widget == email
                && event.name == "EMAIL_FIELD"
                && event.event == "Clicked")
    );
    assert!(press(&mut engine, email).is_empty());
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Engine(EngineEvent::WidgetAdded { id, .. }) if *id == email
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Engine(EngineEvent::WidgetRemoved { id, .. }) if *id == notes
    )));
}

#[test]
fn focus_goes_to_the_widget_before_when_nothing_follows() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();
    let notes = handle.named("NOTES_AREA").unwrap();

    assert!(engine.widgets().set_focus(notes));
    engine
        .reload_form("Contact", &contact(&CONTACT[..2], None))
        .unwrap();

    assert_eq!(
        engine.widgets().focused(),
        handle.named("NAME_FIELD"),
        "the label cannot take focus, and nothing follows the name field"
    );

    // Focus outside what was removed stays where it is.
    engine
        .reload_form("Contact", &contact(&CONTACT[1..2], None))
        .unwrap();
    assert_eq!(engine.widgets().focused(), handle.named("NAME_FIELD"));
}

#[test]
fn a_renamed_widget_is_matched_by_its_number_and_keeps_everything() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();
    let field = handle.named("NAME_FIELD").unwrap();

    type_into(&mut engine, field, "Jane Example");
    engine.on_click(field, |heard, _ui| heard.clicks.push("name".to_string()));

    let renamed = contact(
        &[CONTACT[0], ("test.field", "FULL_NAME", ""), CONTACT[2]],
        None,
    );
    let reload = engine.reload_form("Contact", &renamed).unwrap();

    assert_eq!(
        names(reload.kept()),
        ["PANEL", "NAME_LABEL", "FULL_NAME", "NOTES_AREA"]
    );
    assert!(reload.added().is_empty());
    assert!(reload.removed().is_empty());
    assert_eq!(reload.handle().named("FULL_NAME"), Some(field));
    assert_eq!(reload.handle().named("NAME_FIELD"), None);
    assert_eq!(
        engine.widgets().get(field).unwrap().name(),
        Some("FULL_NAME")
    );
    assert_eq!(text(&mut engine, field), "Jane Example");
    assert_eq!(press(&mut engine, field), ["name"]);
}

#[test]
fn a_moved_widget_is_matched_by_its_name_and_follows_the_new_order() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();
    let label = handle.named("NAME_LABEL").unwrap();
    let field = handle.named("NAME_FIELD").unwrap();
    let notes = handle.named("NOTES_AREA").unwrap();

    type_into(&mut engine, field, "Jane Example");
    type_into(&mut engine, notes, "Call back on Monday");

    // A title goes in front, so every object number moves up, and the notes come first.
    let moved = contact(
        &[
            ("test.field", "TITLE", "Contact"),
            CONTACT[2],
            CONTACT[0],
            CONTACT[1],
        ],
        None,
    );
    let reload = engine.reload_form("Contact", &moved).unwrap();
    let title = reload.handle().named("TITLE").unwrap();

    assert_eq!(names(reload.added()), ["TITLE"]);
    assert!(reload.removed().is_empty());
    assert_eq!(reload.handle().named("NAME_FIELD"), Some(field));
    assert_eq!(reload.handle().named("NOTES_AREA"), Some(notes));
    assert_eq!(text(&mut engine, field), "Jane Example");
    assert_eq!(text(&mut engine, notes), "Call back on Monday");
    assert_eq!(
        engine.widgets().children_of(handle.root()),
        &[title, notes, label, field]
    );
    assert_eq!(
        engine.widgets().get(notes).unwrap().get_origin(),
        point(0, 30)
    );
}

#[test]
fn a_widget_that_comes_back_under_its_name_gets_its_callbacks_back() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();
    let notes = handle.named("NOTES_AREA").unwrap();
    let callback = engine.on_click(notes, |heard, _ui| heard.clicks.push("notes".to_string()));

    engine
        .reload_form("Contact", &contact(&CONTACT[..2], None))
        .unwrap();
    draw(&mut engine);

    let reload = engine
        .reload_form("Contact", &contact(CONTACT, None))
        .unwrap();
    let back = reload.handle().named("NOTES_AREA").unwrap();

    assert_ne!(back, notes, "a removed widget's ID is never used again");
    assert_eq!(names(reload.added()), ["NOTES_AREA"]);
    assert!(
        !reload
            .unbound_events()
            .iter()
            .any(|event| event.event == "Clicked"),
        "the press has its callback again"
    );
    assert_eq!(press(&mut engine, back), ["notes"]);

    // The callback is still the application's to disconnect, also while its widget is away.
    engine
        .reload_form("Contact", &contact(&CONTACT[..2], None))
        .unwrap();
    assert!(engine.disconnect(callback));

    let reload = engine
        .reload_form("Contact", &contact(CONTACT, None))
        .unwrap();
    let back = reload.handle().named("NOTES_AREA").unwrap();

    assert!(press(&mut engine, back).is_empty());
}

#[test]
fn a_widget_that_cannot_take_a_change_is_replaced() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();
    let field = handle.named("NAME_FIELD").unwrap();

    engine.on_click(field, |heard, _ui| heard.clicks.push("name".to_string()));

    // `caption` is read only when the field is created.
    let mut changed = contact(CONTACT, None);

    set(
        &mut changed,
        "NAME_FIELD",
        "caption",
        "Given and family name",
    );

    let reload = engine.reload_form("Contact", &changed).unwrap();
    let replaced = reload.handle().named("NAME_FIELD").unwrap();

    assert_ne!(replaced, field);
    assert_eq!(names(reload.added()), ["NAME_FIELD"]);
    assert_eq!(names(reload.removed()), ["NAME_FIELD"]);
    assert!(engine.widgets().get(field).is_none());
    assert_eq!(
        engine.widgets().get_as::<Field>(replaced).unwrap().caption,
        "Given and family name"
    );
    assert_eq!(
        press(&mut engine, replaced),
        ["name"],
        "its callback moved over"
    );
}

#[test]
fn a_widget_of_another_type_is_not_the_same_widget() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();
    let notes = handle.named("NOTES_AREA").unwrap();
    let retyped = contact(
        &[CONTACT[0], CONTACT[1], ("test.field", "NOTES_AREA", "")],
        None,
    );
    let reload = engine.reload_form("Contact", &retyped).unwrap();

    assert_eq!(names(reload.removed()), ["NOTES_AREA"]);
    assert_eq!(names(reload.added()), ["NOTES_AREA"]);
    assert_ne!(reload.handle().named("NOTES_AREA"), Some(notes));
}

#[test]
fn a_broken_form_file_changes_nothing_and_reports_the_error() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, Some(4)), "Contact")
        .unwrap();
    let field = handle.named("NAME_FIELD").unwrap();
    let notes = handle.named("NOTES_AREA").unwrap();

    type_into(&mut engine, field, "Jane Example");
    assert!(engine.widgets().set_focus(notes));
    draw(&mut engine);

    let widgets = engine.widgets().len();

    // A widget type nobody registered, after objects that would have loaded.
    let unknown = contact(
        &[
            ("test.field", "NAME_LABEL", "Changed"),
            ("test.field", "EMAIL_FIELD", ""),
            ("test.missing", "NOTES_AREA", ""),
        ],
        Some(12),
    );
    let error = engine.reload_form("Contact", &unknown).unwrap_err();

    assert!(
        error.to_string().contains("test.missing"),
        "the error names the type: {error}"
    );

    // A layout that is not valid, a file without the form, and a file that is not consistent.
    let mut bad_layout = contact(CONTACT, Some(4));

    bad_layout.objects[0].properties = vec![Property::Layout(LayoutSpec::new(99, Vec::new()))];

    let mut other_form = FormFile::new();
    let root = other_form.add_object(None, ObjectRecord::new("test.panel"));

    other_form.add_form("Other", root);

    let mut inconsistent = contact(CONTACT, Some(4));

    inconsistent.objects[1].parent = 77;

    for broken in [&bad_layout, &other_form, &inconsistent] {
        assert!(engine.reload_form("Contact", broken).is_err());
    }

    assert!(matches!(
        engine.reload_form("Other", &other_form),
        Err(Error::FormFile { .. })
    ));

    assert_eq!(engine.widgets().len(), widgets, "nothing was added");
    assert_eq!(
        text(&mut engine, handle.named("NAME_LABEL").unwrap()),
        "Name"
    );
    assert_eq!(text(&mut engine, field), "Jane Example");
    assert_eq!(engine.widgets().focused(), Some(notes));
    assert!(engine.widgets().get(notes).is_some());
    assert!(
        !draw(&mut engine).iter().any(|event| matches!(
            event,
            Event::Engine(
                EngineEvent::WidgetAdded { .. }
                    | EngineEvent::WidgetRemoved { .. }
                    | EngineEvent::PropertyChanged { .. }
                    | EngineEvent::FocusChanged { .. }
            )
        )),
        "no change was announced"
    );

    // The form is still the one that was loaded: a good file reloads it.
    let reload = engine
        .reload_form("Contact", &contact(CONTACT, Some(4)))
        .unwrap();

    assert_eq!(reload.kept().len(), 4);
}

#[test]
fn a_form_that_was_removed_is_no_longer_reloaded() {
    let mut engine = engine();
    let handle = engine
        .load_form(&contact(CONTACT, None), "Contact")
        .unwrap();

    engine.widgets().remove(handle.root()).unwrap();

    assert!(
        engine
            .reload_form("Contact", &contact(CONTACT, None))
            .is_err()
    );
}
