// New Password Tests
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

//! Drives new password fields in an engine with the pointer and keys, and checks the meter, the
//! message, "Show", the events, and the OK button bound to them.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::level_indicator::LevelIndicator;
use pushrod_extra_widgets::new_password::{NewPassword, NewPasswordCallbacks};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// A window with new password fields and an OK button bound to them.
struct Fixture {
    engine: Engine<Vec<bool>>,
    backend: HeadlessBackend,
    changes: Vec<bool>,
    fields: WidgetId,
    ok: WidgetId,
}

impl Fixture {
    /// Builds the window around the given widget.
    fn new(widget: NewPassword) -> Self {
        let mut engine: Engine<Vec<bool>> = Engine::new(size(360, 160), 30);
        let fields = engine.add_widget(widget.at(12, 10));
        let ok = engine.add_widget(Button::new("OK").at(230, 120).size(80, 24));

        engine.bind(fields, "acceptable", ok, "enabled").build();
        engine.on_password_change(fields, |changes: &mut Vec<bool>, _ui, _id, acceptable| {
            changes.push(acceptable);
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(360, 160)),
            changes: Vec::new(),
            fields,
            ok,
        };

        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.changes);
        }
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.changes);
        self.frame();
    }

    /// Returns a part's ID.
    fn part(&mut self, name: &str) -> WidgetId {
        self.engine
            .widgets()
            .get_as::<NewPassword>(self.fields)
            .and_then(|fields| fields.part(name))
            .unwrap()
    }

    /// Clicks near the left of a part.
    fn click(&mut self, name: &str) {
        let part = self.part(name);
        let origin = self.engine.widgets().absolute_origin(part);
        let position = point(origin.x + 8, origin.y + 11);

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
    }

    /// Clicks a field and types into it.
    fn type_in(&mut self, name: &str, text: &str) {
        self.click(name);
        self.send(InputEvent::Text(text.to_string()));
    }

    /// Returns the message line.
    fn message(&mut self) -> String {
        let part = self.part("message");

        self.engine
            .widgets()
            .get_as::<Text>(part)
            .unwrap()
            .get_text()
    }

    /// Returns the meter's level.
    fn meter(&mut self) -> f64 {
        let part = self.part("strength");

        self.engine
            .widgets()
            .get_as::<LevelIndicator>(part)
            .unwrap()
            .get_value()
    }

    /// Returns whether each field shows its characters.
    fn revealed(&mut self) -> [bool; 2] {
        ["password", "confirm"].map(|name| {
            let part = self.part(name);

            self.engine
                .widgets()
                .get_as::<TextField>(part)
                .unwrap()
                .is_revealed()
        })
    }

    /// Returns whether the OK button is enabled.
    fn ok_enabled(&mut self) -> bool {
        self.engine.widgets().get(self.ok).unwrap().is_enabled()
    }

    /// Returns the widget.
    fn fields(&mut self) -> &NewPassword {
        self.engine
            .widgets()
            .get_as::<NewPassword>(self.fields)
            .unwrap()
    }
}

#[test]
fn typing_follows_the_mockups_three_steps() {
    let mut fixture = Fixture::new(NewPassword::new());

    assert_eq!(fixture.message(), "");
    assert_eq!(fixture.meter(), 0.0);
    assert!(!fixture.ok_enabled());

    fixture.type_in("password", "abcd");
    assert_eq!(fixture.message(), "At least 10 characters");
    assert!(!fixture.ok_enabled());

    let weak = fixture.meter();

    fixture.type_in("password", "efGH1234");
    fixture.type_in("confirm", "abcd");
    assert!(fixture.meter() > weak);
    assert_eq!(fixture.message(), "Passwords don't match");
    assert!(!fixture.ok_enabled());

    fixture.type_in("confirm", "efGH1234");
    assert_eq!(fixture.message(), "");
    assert!(fixture.ok_enabled());
}

#[test]
fn matching_fields_enable_ok_and_report_it() {
    let mut fixture = Fixture::new(NewPassword::new());

    fixture.type_in("password", "correct horse");
    fixture.type_in("confirm", "correct horse");

    assert_eq!(fixture.message(), "");
    assert!(fixture.fields().is_acceptable());
    assert_eq!(fixture.fields().get_password(), "correct horse");
    assert!(fixture.ok_enabled());
    assert_eq!(fixture.changes, [false, true]);

    // Editing again takes OK away.
    fixture.send(InputEvent::Text("!".to_string()));
    assert!(!fixture.ok_enabled());
    assert_eq!(fixture.changes, [false, true, false]);
}

#[test]
fn the_first_unmet_rule_shows_and_holds_ok_back() {
    let widget = NewPassword::new()
        .min_length(1)
        .rule("Add a digit", |text| {
            text.chars().any(|c| c.is_ascii_digit())
        })
        .rule("No spaces", |text| !text.contains(' '));
    let mut fixture = Fixture::new(widget);

    fixture.type_in("password", "a b");
    assert_eq!(fixture.message(), "Add a digit");
    fixture.type_in("confirm", "a b");
    assert!(!fixture.ok_enabled());
}

#[test]
fn show_reveals_both_fields_and_hides_them_again() {
    let mut fixture = Fixture::new(NewPassword::new());

    assert_eq!(fixture.revealed(), [false, false]);
    fixture.click("show");
    assert_eq!(fixture.revealed(), [true, true]);
    fixture.click("show");
    assert_eq!(fixture.revealed(), [false, false]);
    assert!(fixture.changes.is_empty());
}

#[test]
fn a_score_closure_replaces_the_built_in_one() {
    let mut fixture = Fixture::new(NewPassword::new().score(|_| 0.5));

    fixture.type_in("password", "x");

    assert_eq!(fixture.meter(), 0.5);
}

#[test]
fn a_minimum_length_set_by_name_applies_at_once() {
    let mut fixture = Fixture::new(NewPassword::new());

    fixture.type_in("password", "abc");
    fixture.type_in("confirm", "abc");

    let id = fixture.fields;

    fixture
        .engine
        .set_widget_property(id, "min_length", &PropertyValue::Int(3))
        .unwrap();
    fixture.frame();

    assert!(fixture.ok_enabled());
    assert_eq!(fixture.message(), "");
    assert!(
        fixture
            .engine
            .set_widget_property(id, "acceptable", &PropertyValue::Bool(true))
            .is_err()
    );
}

#[test]
fn an_empty_password_is_never_acceptable() {
    assert!(!NewPassword::new().min_length(0).is_acceptable());
}

#[test]
fn disabling_the_widget_disables_its_parts() {
    let mut fixture = Fixture::new(NewPassword::new());
    let id = fixture.fields;

    fixture
        .engine
        .widgets()
        .get_mut(id)
        .unwrap()
        .set_enabled(false);
    fixture.frame();

    for name in ["password", "confirm", "show"] {
        let part = fixture.part(name);

        assert!(!fixture.engine.widgets().get(part).unwrap().is_enabled());
    }
}

#[test]
fn debug_output_leaves_the_password_out() {
    let mut fixture = Fixture::new(NewPassword::new());

    fixture.type_in("password", "sesame-seed");

    assert!(!format!("{:?}", fixture.fields()).contains("sesame"));
}
