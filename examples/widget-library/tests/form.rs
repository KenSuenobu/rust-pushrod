// Widget Library Form Tests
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

//! Tests that load a form through a third-party widget library: its new widget works with IDs,
//! events, callbacks and focus like a standard one, and its replacement gives the standard
//! `pushrod.button` its own look without changing the form.

use acme_widgets::shadow_button::{GRADIENT_TOP, SHADOW};
use acme_widgets::{Rating, ShadowButton};
use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, FormWriter, ObjectRecord, Property};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::{Properties, WidgetRegistry};
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_widgets::button::Button;

/// The application state the callbacks update.
#[derive(Debug, Default)]
struct Log {
    clicks: u32,
    ratings: Vec<u8>,
    focus: Vec<bool>,
}

/// Object numbers in the sample form.
const OK: u32 = 1;
const STARS: u32 = 2;

/// Builds the sample form: a panel holding a standard button (at 10, 10, 80 by 26) and an
/// `acme.rating` with 5 stars, 2 filled (at 10, 50).
fn sample_file() -> FormFile {
    let mut file = FormFile::new();
    let mut panel = ObjectRecord::new("pushrod.panel");

    panel.width = 300;
    panel.height = 100;
    let root = file.add_object(None, panel);

    let mut ok = ObjectRecord::new("pushrod.button");

    (ok.x, ok.y, ok.width, ok.height) = (10, 10, 80, 26);
    ok.properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    file.add_object(Some(root), ok);

    let mut stars = ObjectRecord::new("acme.rating");

    (stars.x, stars.y) = (10, 50);
    stars
        .properties
        .push(Property::named("max", FormValue::Int(5)));
    stars
        .properties
        .push(Property::named("value", FormValue::Int(2)));
    file.add_object(Some(root), stars);

    file.add_form("main", root);
    file
}

/// Makes an engine whose registry holds the standard widgets and the library's new widgets,
/// and, when `restyled`, the library's replacements.
fn engine(restyled: bool) -> Engine<Log> {
    let mut engine: Engine<Log> = Engine::new(size(320, 200), 30);
    let registry = engine.widget_registry();

    pushrod_widgets::register(registry);
    acme_widgets::register(registry);

    if restyled {
        acme_widgets::register_replacements(registry);
    }

    engine
}

/// Loads the sample form.
///
/// # Returns
///
/// The engine, and the IDs of the button and the rating.
fn loaded(restyled: bool) -> (Engine<Log>, WidgetId, WidgetId) {
    let mut engine = engine(restyled);
    let form = engine.load_form(&sample_file(), "main").unwrap();
    let (ok, stars) = (form.id(OK).unwrap(), form.id(STARS).unwrap());

    (engine, ok, stars)
}

/// Sends a left click at a window position.
fn click(engine: &mut Engine<Log>, log: &mut Log, x: i32, y: i32) {
    let position = point(x, y);

    engine.dispatch(InputEvent::MouseMove { position }, log);
    engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        log,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        log,
    );
}

/// Sends a key press.
fn key(engine: &mut Engine<Log>, log: &mut Log, key: Key) {
    engine.dispatch(
        InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        log,
    );
}

/// Returns what a widget paints.
fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    widget.paint(&mut p);
    p.calls
}

#[test]
fn the_replacement_gives_the_standard_button_name_its_look() {
    let (mut engine, ok, _) = loaded(true);
    let button = engine.widgets().get_as::<ShadowButton>(ok).unwrap();

    assert_eq!(button.text(), "OK");
    assert_eq!(button.get_size(), size(80, 26));

    let calls = painted(button);

    assert!(
        calls
            .iter()
            .any(|c| matches!(c, PaintCall::FillRect(_, color) if *color == SHADOW))
    );
    assert!(
        calls
            .iter()
            .any(|c| matches!(c, PaintCall::Line(_, _, color) if *color == GRADIENT_TOP))
    );
}

#[test]
fn without_the_replacement_the_same_form_loads_the_standard_button() {
    let (mut engine, ok, _) = loaded(false);

    assert!(engine.widgets().get_as::<Button>(ok).is_some());
    assert!(engine.widgets().get_as::<ShadowButton>(ok).is_none());
}

#[test]
fn the_replacement_runs_on_click_callbacks() {
    let (mut engine, ok, _) = loaded(true);
    let mut log = Log::default();

    engine.on_click(ok, |log: &mut Log, _| log.clicks += 1);
    click(&mut engine, &mut log, 20, 20);

    assert_eq!(log.clicks, 1);
    assert!(
        !engine
            .widgets()
            .get_as::<ShadowButton>(ok)
            .unwrap()
            .is_pressed()
    );
}

#[test]
fn the_new_widget_keeps_its_form_properties() {
    let (mut engine, _, stars) = loaded(true);
    let rating = engine.widgets().get_as::<Rating>(stars).unwrap();

    assert_eq!((rating.max(), rating.value()), (5, 2));
    assert_eq!(rating.get_origin(), point(10, 50));
    assert_eq!(rating.get_id(), stars);
}

#[test]
fn clicking_a_star_runs_on_value_change_callbacks() {
    let (mut engine, _, stars) = loaded(true);
    let mut log = Log::default();

    engine.on_value_change(stars, move |log: &mut Log, ui| {
        log.ratings
            .push(ui.get_mut::<Rating>(stars).unwrap().value());
    });

    // The fourth star spans x = 70..90 in the window (the rating starts at x = 10).
    click(&mut engine, &mut log, 75, 55);
    // Clicking the same star again changes nothing, so it emits nothing.
    click(&mut engine, &mut log, 75, 55);

    assert_eq!(log.ratings, vec![4]);
}

#[test]
fn tab_focuses_the_new_widget_and_keys_change_it() {
    let (mut engine, _, stars) = loaded(true);
    let mut log = Log::default();

    engine.on_focus_change(stars, |log: &mut Log, _, gained| log.focus.push(gained));
    engine.on_value_change(stars, move |log: &mut Log, ui| {
        log.ratings
            .push(ui.get_mut::<Rating>(stars).unwrap().value());
    });

    // The rating is the form's only focusable widget.
    key(&mut engine, &mut log, Key::Tab);
    assert_eq!(engine.widgets().focused(), Some(stars));
    assert!(
        engine
            .widgets()
            .get_as::<Rating>(stars)
            .unwrap()
            .state()
            .contains(VisualState::FOCUSED)
    );

    key(&mut engine, &mut log, Key::Right);
    key(&mut engine, &mut log, Key::Home);
    key(&mut engine, &mut log, Key::Left);
    key(&mut engine, &mut log, Key::End);

    assert_eq!(log.focus, vec![true]);
    assert_eq!(log.ratings, vec![3, 0, 5]);
}

#[test]
fn a_saved_form_loads_again_with_the_library() {
    let mut engine = engine(true);
    let panel = engine.load_form(&sample_file(), "main").unwrap().root();
    let mut writer = FormWriter::new();

    pushrod_widgets::register_form_types(&mut writer);
    acme_widgets::register_form_types(&mut writer);
    writer.add_form("saved", engine.widgets(), panel).unwrap();

    let mut reloaded = self::engine(true);
    let form = reloaded.load_form(writer.file(), "saved").unwrap();
    let rating = reloaded
        .widgets()
        .get_as::<Rating>(form.id(STARS).unwrap())
        .unwrap();

    assert_eq!((rating.max(), rating.value()), (5, 2));
    assert!(
        reloaded
            .widgets()
            .get_as::<ShadowButton>(form.id(OK).unwrap())
            .is_some()
    );
}

#[test]
fn bad_rating_properties_are_errors() {
    let mut registry = WidgetRegistry::new();

    acme_widgets::register(&mut registry);

    for max in [0, 21, -1] {
        let error = registry
            .create("acme.rating", &Properties::new().with_int("max", max))
            .err()
            .unwrap();

        assert_eq!(error.to_string(), "property \"max\": expected 1 to 20");
    }

    let default = registry.create("acme.rating", &Properties::new()).unwrap();

    assert_eq!(default.get_size().w, 100);
    assert!(registry.events("acme.rating").is_some());
}
