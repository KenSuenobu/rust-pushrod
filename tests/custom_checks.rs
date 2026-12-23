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

//! A form's custom check with no function never passes: loading with registered checks names
//! every missing one, and a form file saved by 1.0 still loads.

use pushrod::engine::Engine;
use pushrod::form::validation::{FormValidation, Validator};
use pushrod::form::{FormFile, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::root_widget::RootWidget;

/// An engine that builds `test.box` objects.
fn engine() -> Engine {
    let mut engine: Engine = Engine::new(size(320, 200), 30);

    engine
        .widget_registry()
        .register("test.box", |_| Ok(Box::new(RootWidget::new(size(40, 20)))));
    engine
}

/// A `login` form with a `PASSWORD` field whose custom check is named `strong`, read back from
/// its bytes as a saved file would be.
fn login_file() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("test.box"));
    let mut password = ObjectRecord::new("test.box");

    password.properties.push(Property::Validator(
        Validator::custom("strong", |_| true, "Too weak").to_record(None, |_| None),
    ));

    let password = file.add_object(Some(root), password);

    file.add_form("login", root);
    file.add_symbol(SymbolKind::Id, password, "PASSWORD");

    FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap()
}

#[test]
fn loading_without_registered_checks_works_as_in_1_0() {
    let mut engine = engine();
    let handle = engine.load_form(&login_file(), "login").unwrap();
    let field = handle.named("PASSWORD").unwrap();
    let validation = engine.widgets().validation(handle.root()).unwrap();

    assert_eq!(validation.name(), Some("login"));
    assert_eq!(
        validation.unbound_checks(),
        vec![(field, "strong".to_string())]
    );

    // Until bound, the check accepts nothing.
    assert_eq!(validation.check(field, "anything", None), Some(0));

    let validation = engine.widgets().validation_mut(handle.root()).unwrap();

    validation.bind_custom("strong", |s| s.len() >= 4);
    assert_eq!(validation.check(field, "abcd", None), None);
}

#[test]
fn loading_names_every_check_still_missing() {
    let mut engine = engine();

    engine.register_check("other", |_| true);

    let before = engine.widgets().len();
    let error = engine.load_form(&login_file(), "login").unwrap_err();

    assert_eq!(
        error.to_string(),
        "form file \"login\": field PASSWORD: custom check \"strong\" has no function"
    );
    assert_eq!(engine.widgets().len(), before);
}

#[test]
fn chassis_checks_do_not_fail_loading() {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("test.box"));
    let mut age = ObjectRecord::new("test.box");

    age.properties.push(Property::Validator(
        Validator::custom("chassis.member.age", |_| true, "Bad age").to_record(None, |_| None),
    ));

    let age = file.add_object(Some(root), age);

    file.add_form("person", root);
    file.add_symbol(SymbolKind::Id, age, "AGE");

    let file = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();
    let mut engine = engine();

    engine.register_check("other", |_| true);

    let handle = engine.load_form(&file, "person").unwrap();
    let field = handle.named("AGE").unwrap();
    let validation = engine.widgets().validation_mut(handle.root()).unwrap();

    // Chassis's generated binding binds it after loading.
    validation.bind_custom("chassis.member.age", |s| s.parse::<u8>().is_ok());
    assert_eq!(validation.check(field, "42", None), None);
}

#[test]
fn registered_checks_are_bound_when_loading() {
    let mut engine = engine();

    engine.register_check("strong", |s| s.len() >= 4);

    let handle = engine.load_form(&login_file(), "login").unwrap();
    let field = handle.named("PASSWORD").unwrap();
    let validation = engine.widgets().validation(handle.root()).unwrap();

    assert!(validation.unbound_checks().is_empty());
    assert_eq!(validation.check(field, "abc", None), Some(0));
    assert_eq!(validation.check(field, "abcd", None), None);
}

#[test]
fn set_validation_binds_registered_checks() {
    let mut engine = engine();
    let dialog = engine.add_widget(RootWidget::new(size(100, 100)));

    engine.register_check("strong", |s| s.len() >= 4);
    engine.set_validation(FormValidation::new(dialog).field(
        dialog,
        vec![Validator::new(
            pushrod::form::validation::Rule::Custom {
                name: "strong".into(),
                check: None,
            },
            "Too weak",
        )],
    ));

    let validation = engine.widgets().validation(dialog).unwrap();

    assert!(validation.unbound_checks().is_empty());
    assert_eq!(validation.check(dialog, "abcd", None), None);
}

#[test]
fn a_1_0_form_file_still_loads_with_registered_checks() {
    let mut engine = engine();

    engine.widget_registry().register("pushrod.panel", |_| {
        Ok(Box::new(RootWidget::new(size(40, 20))))
    });
    engine.register_check("strong", |_| true);

    let file = FormFile::from_bytes(include_bytes!("forms/v1/minimal.prsc")).unwrap();

    assert!(engine.load_form(&file, "main").is_ok());
}
