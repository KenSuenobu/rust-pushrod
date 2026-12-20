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

//! Tests for binding actions by name when a form loads.

use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event};
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property};
use pushrod::geometry::size;

/// Builds a form with one button per action name given, each with an `action` property.
fn file_with_actions(names: &[&str]) -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    for name in names {
        let mut button = ObjectRecord::new("pushrod.button");

        button.width = 60;
        button.height = 24;
        button
            .properties
            .push(Property::named("text", FormValue::Text("Go".into())));
        button
            .properties
            .push(Property::named("action", FormValue::Text((*name).into())));
        file.add_object(Some(root), button);
    }

    file.add_form("main", root);
    file
}

/// Creates an engine with the standard widgets registered.
fn engine() -> Engine {
    let mut engine: Engine = Engine::new(size(320, 200), 30);

    pushrod_widgets::register(engine.widget_registry());
    engine
}

/// Drains the engine events queued so far.
fn events(engine: &mut Engine) -> Vec<EngineEvent> {
    engine
        .widgets()
        .take_pending_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::Engine(event) => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn a_named_action_binds_at_load_time() {
    let mut engine = engine();
    let save = engine.add_action(Action::new("Save").named("save").enabled(false));
    let form = engine
        .load_form(&file_with_actions(&["save"]), "main")
        .unwrap();
    let (widget, name) = form.action_names()[0].clone();

    assert_eq!(name, "save");
    assert_eq!(engine.actions().bound_action(widget), Some(save));
    assert!(form.unbound_actions().is_empty());
    assert!(events(&mut engine).iter().any(|e| matches!(
        e,
        EngineEvent::FormActionBound { form, widget: w, action }
            if form == "main" && *w == widget && *action == save
    )));
}

#[test]
fn a_missing_action_is_reported_once() {
    let mut engine = engine();
    let form = engine
        .load_form(&file_with_actions(&["nope", "nope", "gone"]), "main")
        .unwrap();

    assert_eq!(form.unbound_actions(), ["nope", "gone"]);

    let reports: Vec<String> = events(&mut engine)
        .into_iter()
        .filter_map(|e| match e {
            EngineEvent::FormActionUnbound { name, .. } => Some(name),
            _ => None,
        })
        .collect();

    assert_eq!(reports, ["nope", "gone"]);
}

#[test]
fn a_form_without_actions_binds_nothing() {
    let mut engine = engine();
    let form = engine.load_form(&file_with_actions(&[]), "main").unwrap();

    assert!(form.action_names().is_empty());
    assert!(form.unbound_actions().is_empty());
}
