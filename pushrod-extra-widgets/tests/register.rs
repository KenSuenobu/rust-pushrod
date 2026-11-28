// Extra Widgets Registration Tests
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

//! Tests that `pushrod_extra_widgets::register` works beside the standard widgets: it adds only
//! `extra.` type names, replaces no standard widget, and leaves forms of standard widgets loading
//! as before.  A test that loads a form using an extra widget comes with the first one (#254).

use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property};
use pushrod::geometry::size;
use pushrod::registry::{Properties, WidgetRegistry};

/// The prefix every extra widget's type name starts with.
const PREFIX: &str = "extra.";

/// Returns the type names in a registry, as owned strings.
fn names(registry: &WidgetRegistry) -> Vec<String> {
    registry.names().into_iter().map(String::from).collect()
}

#[test]
fn every_added_name_has_the_extra_prefix() {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    let standard = names(&registry);

    pushrod_extra_widgets::register(&mut registry);

    for name in names(&registry) {
        assert!(
            standard.contains(&name) || name.starts_with(PREFIX),
            "{name} was added without the {PREFIX} prefix"
        );
    }
}

#[test]
fn standard_widgets_are_not_replaced() {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    let standard = names(&registry);

    pushrod_extra_widgets::register(&mut registry);

    for name in &standard {
        assert!(registry.contains(name), "{name} is no longer registered");
    }

    let button = registry
        .create("pushrod.button", &Properties::new().with_text("text", "OK"))
        .unwrap();

    assert!(button.get_size().w > 0);
}

#[test]
fn registering_twice_is_harmless() {
    let mut once = WidgetRegistry::new();
    let mut twice = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut once);
    pushrod_extra_widgets::register(&mut twice);
    pushrod_extra_widgets::register(&mut twice);

    assert_eq!(names(&once), names(&twice));
}

#[test]
fn a_form_of_standard_widgets_loads_beside_the_extra_widgets() {
    let mut file = FormFile::new();
    let mut panel = ObjectRecord::new("pushrod.panel");

    (panel.width, panel.height) = (200, 60);
    let root = file.add_object(None, panel);
    let mut ok = ObjectRecord::new("pushrod.button");

    (ok.x, ok.y, ok.width, ok.height) = (10, 10, 80, 26);
    ok.properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    let ok_number = file.add_object(Some(root), ok);
    file.add_form("main", root);

    let mut engine: Engine<()> = Engine::new(size(320, 200), 30);
    let registry = engine.widget_registry();

    pushrod_widgets::register(registry);
    pushrod_extra_widgets::register(registry);

    let form = engine.load_form(&file, "main").unwrap();

    assert!(form.id(ok_number).is_some());
}
