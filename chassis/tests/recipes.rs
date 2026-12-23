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

//! Tests for handler recipes (issue #627): the recipe files, search, placeholders filled from a
//! form, the edits that insert a recipe, and every recipe built against a test form.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

use chassis::code::handlers::body_caret;
use chassis::code::recipe_dialog::MAX_WIDGETS;
use chassis::code::recipes::{
    ANY_WIDGET, BUILT_IN, BUILT_IN_HELPERS, NOT_IN_A_HANDLER, Recipe, apply, candidates, fill,
    filled, library, load, parse_recipe, placeholders_in, plan, search,
};
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Every recipe, inserted into its own handler of the test form, as committed, so CI builds
/// them.  `CHASSIS_BLESS=1 cargo test -p pushrod-chassis --test recipes` rewrites it.  It is not
/// formatted: it is the code as Chassis inserts it.
#[rustfmt::skip]
#[allow(dead_code, unused_variables)]
#[path = "recipes/test_form.rs"]
mod test_form;

/// The application state the handlers name.
#[derive(Debug, Default)]
pub struct AppState {}

/// The test form's name.
const FORM: &str = "TestForm";

/// The committed handler file with every recipe.
const BUILT: &str = "tests/recipes/test_form.rs";

/// The test form's widgets, as objects 1, 2, and so on: type, name, and text property.
const WIDGETS: [(&str, &str, &str); 9] = [
    ("pushrod.text", "StatusLabel", "Status"),
    ("pushrod.text_field", "NameField", ""),
    ("pushrod.text_field", "EmailField", ""),
    ("pushrod.button", "OkButton", "OK"),
    ("pushrod.check_box", "AgreeBox", "I agree"),
    ("pushrod.list_view", "PeopleList", ""),
    ("pushrod.progress_bar", "TaskBar", ""),
    ("pushrod.tab_view", "PagesTabs", ""),
    ("pushrod.button", "", "Unnamed"),
];

/// The handler's signature, as Chassis writes a stub.
const SIGNATURE: &str = "(state: &mut AppState, ui: &mut Ui<'_, AppState>)";

/// Builds the test form: a panel with [`WIDGETS`] on it.
fn test_file() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    (
        file.objects[root as usize].width,
        file.objects[root as usize].height,
    ) = (400, 300);
    file.add_form(FORM, root);

    for (row, (type_name, name, text)) in (0i32..).zip(WIDGETS) {
        let mut widget = ObjectRecord::new(type_name);

        (widget.x, widget.y, widget.width, widget.height) = (10, 10 + row * 30, 120, 24);

        if type_name == "pushrod.tab_view" {
            widget.properties.push(Property::named(
                "pages",
                FormValue::Text("General\nAdvanced".to_string()),
            ));
        } else if !text.is_empty() {
            widget
                .properties
                .push(Property::named("text", FormValue::Text(text.to_string())));
        }

        let number = file.add_object(Some(root), widget);

        if !name.is_empty() {
            file.add_symbol(SymbolKind::Id, number, name);
        }
    }

    file
}

/// Chooses a widget of the test form for each placeholder of a recipe: the first that fits, the
/// second for a second placeholder of the same type, and so on.
fn choices(file: &FormFile, recipe: &Recipe) -> Vec<String> {
    let root = file.form(FORM).unwrap().root;

    recipe
        .widgets
        .iter()
        .enumerate()
        .map(|(at, widget)| {
            let found = candidates(file, root, &widget.type_name);
            let before = recipe.widgets[..at]
                .iter()
                .filter(|w| w.type_name == widget.type_name)
                .count();

            found
                .get(before.min(found.len().saturating_sub(1)))
                .cloned()
                .unwrap_or_default()
        })
        .collect()
}

/// Returns a recipe of the library by its file name.
fn recipe(id: &str) -> &'static Recipe {
    library()
        .recipes
        .iter()
        .find(|r| r.id == id)
        .unwrap_or_else(|| panic!("no recipe {id}"))
}

/// Writes a handler file with one empty handler per name, as Chassis writes stubs.
fn stubs(names: &[String]) -> String {
    let mut text = format!(
        "//! The handlers of the `{FORM}` form.  Chassis adds a function here for each event you\n\
         //! handle, and never changes what you write inside one.\n\n\
         use crate::AppState;\nuse pushrod::engine::Ui;\n"
    );

    for name in names {
        text.push_str(&format!("\npub fn {name}{SIGNATURE} {{\n    \n}}\n"));
    }

    text
}

/// Inserts a recipe in a handler, with the caret where a new stub puts it.
fn insert(source: &str, handler: &str, recipe: &Recipe, choices: &[String]) -> String {
    let caret = body_caret(source, handler).unwrap();
    let plan = plan(source, caret, recipe, FORM, choices, &library().helpers).unwrap();

    apply(source, &plan)
}

/// Lists the `.rs` files of a folder, by name without the extension.
fn files_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .filter_map(|entry| {
            let path = entry.unwrap().path();

            let stem = path.file_stem()?.to_string_lossy().into_owned();

            (path.extension()? == "rs").then_some(stem)
        })
        .collect();

    names.sort();
    names
}

#[test]
fn every_recipe_file_is_built_in_and_reads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("recipes");
    let built_in: Vec<String> = BUILT_IN.iter().map(|(id, _)| id.to_string()).collect();
    let helpers: Vec<String> = BUILT_IN_HELPERS
        .iter()
        .map(|(name, _)| name.to_string())
        .collect();

    assert_eq!(files_in(&root), built_in, "list each recipe in BUILT_IN");
    assert_eq!(files_in(&root.join("helpers")), helpers);

    for (id, text) in BUILT_IN {
        let recipe = parse_recipe(id, text).unwrap();

        assert!(recipe.widgets.len() <= MAX_WIDGETS, "{id}");
        assert!(
            recipe.summary.len() <= 100,
            "{id}: keep the summary to one line"
        );

        for helper in &recipe.helpers {
            assert!(helpers.contains(helper), "{id}: no helper {helper}");
        }
    }

    // About twenty, covering the tasks the issue names.
    assert_eq!(library().recipes.len(), BUILT_IN.len());
    assert!(BUILT_IN.len() >= 20);

    for id in [
        "show_message",
        "ask_yes_no",
        "open_file_into_text_area",
        "save_text_area_to_file",
        "fill_list_from_vec",
        "fill_table_from_vec",
        "start_stop_timer",
        "validate_fields_before_ok",
        "enable_button_when_filled",
        "confirm_before_closing",
        "copy_to_clipboard",
        "open_url",
        "switch_tab_page",
    ] {
        recipe(id);
    }

    let titles: Vec<&str> = library().recipes.iter().map(|r| r.title.as_str()).collect();
    let mut sorted = titles.clone();

    sorted.sort_unstable();
    assert_eq!(titles, sorted, "the list is by title");
}

#[test]
fn a_recipe_file_is_a_header_then_code() {
    let recipe = parse_recipe(
        "demo",
        "// title: Show text\n// summary: Changes a label.\n// use: a::B\n\
         // widget: label pushrod.text StatusLabel\n// helper: widget_named\n\
         // A comment in the code.\nset(\"{{label}}\", \"{{form}}\");\n",
    )
    .unwrap();

    assert_eq!(recipe.title, "Show text");
    assert_eq!(recipe.summary, "Changes a label.");
    assert_eq!(recipe.uses, ["a::B"]);
    assert_eq!(recipe.helpers, ["widget_named"]);
    assert_eq!(recipe.widgets.len(), 1);
    assert_eq!(
        (
            recipe.widgets[0].name.as_str(),
            recipe.widgets[0].type_name.as_str(),
            recipe.widgets[0].fallback.as_str()
        ),
        ("label", "pushrod.text", "StatusLabel")
    );
    assert_eq!(
        recipe.code,
        "// A comment in the code.\nset(\"{{label}}\", \"{{form}}\");\n"
    );
    assert_eq!(placeholders_in(&recipe.code), ["label", "form"]);
}

#[test]
fn a_recipe_file_with_mistakes_is_refused() {
    let header = "// title: T\n// summary: S.\n";
    let refused = |text: &str| parse_recipe("bad", text).unwrap_err().to_string();

    assert!(refused("// summary: S.\nx();\n").contains("title"));
    assert!(refused("// title: T\n// summary: S.\n").contains("code"));
    assert!(refused(&format!("{header}f(\"{{{{x}}}}\");\n")).contains("not declared"));
    assert!(refused(&format!("{header}// widget: x pushrod.text X\nf();\n")).contains("not used"));
    assert!(
        refused(&format!(
            "{header}// widget: x pushrod.text\nf(\"{{{{x}}}}\");\n"
        ))
        .contains("fallback")
    );
    assert!(
        refused(&format!(
            "{header}// widget: form * X\nf(\"{{{{form}}}}\");\n"
        ))
        .contains("cannot be used")
    );

    // A library leaves out what it cannot read.
    let library = load(
        &[
            ("bad", "x();\n"),
            ("good", "// title: T\n// summary: S.\nx();\n"),
        ],
        &[],
    );

    assert_eq!(library.recipes.len(), 1);
    assert_eq!(library.recipes[0].id, "good");
}

#[test]
fn search_finds_words_in_the_title_and_summary() {
    let recipes = &library().recipes;
    let ids = |query: &str| -> Vec<&str> {
        search(recipes, query)
            .into_iter()
            .map(|at| recipes[at].id.as_str())
            .collect()
    };

    assert_eq!(ids("").len(), recipes.len());
    assert_eq!(ids("   ").len(), recipes.len());
    // A word of the title, in any case.
    assert!(ids("TIMER").contains(&"start_stop_timer"));
    // Words of the summary only: "browser" is not in the title.
    assert_eq!(ids("browser"), ["open_url"]);
    // Every word must be found, in the title or the summary.
    assert_eq!(ids("file save"), ["save_text_area_to_file"]);
    assert!(ids("clipboard").contains(&"copy_to_clipboard"));
    assert!(ids("timer clipboard").is_empty());
    assert!(ids("zebra").is_empty());
}

#[test]
fn placeholders_offer_the_forms_named_widgets_of_their_type() {
    let file = test_file();
    let root = file.form(FORM).unwrap().root;

    assert_eq!(
        candidates(&file, root, "pushrod.text_field"),
        ["NameField", "EmailField"]
    );
    // The unnamed button cannot be found by name, so it is not offered.
    assert_eq!(candidates(&file, root, "pushrod.button"), ["OkButton"]);
    assert!(candidates(&file, root, "pushrod.text_area").is_empty());
    assert_eq!(candidates(&file, root, ANY_WIDGET).len(), 8);

    let recipe = recipe("greet_from_field");
    let code = filled(
        recipe,
        FORM,
        &["EmailField".to_string(), "StatusLabel".to_string()],
    );

    assert!(code.contains("\"EmailField\""));
    assert!(code.contains("\"StatusLabel\""));
    assert!(!code.contains("{{"));

    // Nothing chosen: the recipe's fallback names.
    let code = filled(recipe, FORM, &[]);

    assert!(code.contains("\"NameField\"") && code.contains("\"GreetingLabel\""));
    assert_eq!(
        fill("{{form}}::{{x}}", &HashMap::from([("form", "test_form")])),
        "test_form::{{x}}"
    );
}

#[test]
fn a_recipe_goes_into_the_handler_at_the_caret() {
    let source = stubs(&["on_quit_clicked".to_string()]);
    let quit = recipe("close_window");
    let inserted = insert(&source, "on_quit_clicked", quit, &[]);

    assert!(inserted.ends_with(&format!(
        "pub fn on_quit_clicked{SIGNATURE} {{\n    ui.quit();\n}}\n"
    )));

    // On a line with code: on new lines after it, at its indentation.
    let source = "fn f() {\n    if x {\n        a();\n    }\n}\n".to_string();
    let caret = source.find("a();").unwrap();
    let made = plan(&source, caret, quit, FORM, &[], &[]).unwrap();
    let out = apply(&source, &made);

    assert_eq!(
        out,
        "fn f() {\n    if x {\n        a();\n        ui.quit();\n    }\n}\n"
    );
    assert_eq!(&out[made.caret..made.caret + 4], "ui.q");

    // On the signature: at the start of the body.
    let made = plan(&source, 1, quit, FORM, &[], &[]).unwrap();

    assert!(apply(&source, &made).starts_with("fn f() {\n    ui.quit();\n    if x {"));

    // A function on one line is opened up.
    let source = "fn f() {}\n";
    let made = plan(source, 8, quit, FORM, &[], &[]).unwrap();

    assert_eq!(apply(source, &made), "fn f() {\n    ui.quit();\n}\n");

    // Outside every function, or with syntax errors, nothing is inserted.
    let error = plan("//! Top.\n\nfn f() {}\n", 3, quit, FORM, &[], &[]).unwrap_err();

    assert_eq!(error.to_string(), NOT_IN_A_HANDLER);
    assert!(
        plan("fn f() {\n    (\n}\n", 10, quit, FORM, &[], &[])
            .unwrap_err()
            .to_string()
            .contains("syntax errors in test_form.rs")
    );
}

#[test]
fn recipes_inserted_in_a_row_do_not_split_a_statement() {
    let names = vec!["on_a_clicked".to_string()];
    let message = recipe("show_message");
    let label = recipe("set_label_text");
    let choice = ["StatusLabel".to_string()];
    let helpers = &library().helpers;
    let mut source = stubs(&names);
    let mut caret = body_caret(&source, "on_a_clicked").unwrap();

    // Each insert leaves the caret on the first line of a statement over several lines.
    for (recipe, choices) in [(message, &[][..]), (label, &choice[..]), (message, &[][..])] {
        let made = plan(&source, caret, recipe, FORM, choices, helpers).unwrap();

        source = apply(&source, &made);
        caret = made.caret;
    }

    let mut parser = tree_sitter::Parser::new();

    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    assert!(
        !parser.parse(&source, None).unwrap().root_node().has_error(),
        "{source}"
    );
    assert_eq!(source.matches("ui.alert(").count(), 2);
    assert_eq!(source.matches("label.set_text(\"Ready\"").count(), 1);

    // On a later line of a statement, after the whole statement, at its indentation.
    let quit = recipe("close_window");
    let source = "fn f() {\n    let a = g(\n        1,\n    );\n    b();\n}\n";
    let made = plan(source, source.find("1,").unwrap(), quit, FORM, &[], &[]).unwrap();

    assert_eq!(
        apply(source, &made),
        "fn f() {\n    let a = g(\n        1,\n    );\n    ui.quit();\n    b();\n}\n"
    );
}

#[test]
fn a_recipe_whose_type_name_the_file_uses_otherwise_is_refused() {
    let names = vec!["on_a_clicked".to_string()];
    let source = stubs(&names).replace(
        "use pushrod::engine::Ui;\n",
        "use pushrod::engine::Ui;\nuse std::cmp::Ordering;\n",
    );
    let caret = body_caret(&source, "on_a_clicked").unwrap();
    let timer = recipe("start_stop_timer");
    let error = plan(&source, caret, timer, FORM, &[], &library().helpers).unwrap_err();

    assert_eq!(
        error.to_string(),
        "test_form.rs already uses the name of std::sync::atomic::Ordering for something else"
    );

    // Imported already under its own name, it is fine.
    let source = source.replace("std::cmp::Ordering", "std::sync::atomic::Ordering");
    let caret = body_caret(&source, "on_a_clicked").unwrap();

    assert!(plan(&source, caret, timer, FORM, &[], &library().helpers).is_ok());
}

#[test]
fn use_lines_and_helpers_are_added_once() {
    let names = vec!["on_a_clicked".to_string(), "on_b_clicked".to_string()];
    let label = recipe("set_label_text");
    let choice = vec!["StatusLabel".to_string()];
    let once = insert(&stubs(&names), "on_a_clicked", label, &choice);
    let twice = insert(&once, "on_b_clicked", label, &choice);

    for text in [&once, &twice] {
        assert_eq!(text.matches("use pushrod_widgets::text::Text;").count(), 1);
        assert_eq!(text.matches("fn widget_named(").count(), 1);
        assert_eq!(text.matches("use pushrod::engine::Ui;").count(), 1);
    }

    assert_eq!(twice.matches("label.set_text(\"Ready\"").count(), 2);
    assert!(
        twice.trim_end().ends_with("None\n}"),
        "the helper goes last"
    );

    // The `use` line goes after the others, and moves the caret with it.
    let source = stubs(&names);
    let caret = body_caret(&source, "on_a_clicked").unwrap();
    let made = plan(&source, caret, label, FORM, &choice, &library().helpers).unwrap();
    let out = apply(&source, &made);

    assert!(out.contains("use pushrod::engine::Ui;\nuse pushrod_widgets::text::Text;\n"));
    assert!(out[made.caret..].starts_with("if let Some(label)"));

    // {{form}} in a helper is the form's module.
    let timer = insert(&source, "on_a_clicked", recipe("start_stop_timer"), &[]);

    assert!(timer.contains("forms::test_form::timer_tick"));
    assert!(timer.contains("\"StartButton\""), "the fallback name");
}

#[test]
fn every_recipe_builds_against_the_test_form() {
    let file = test_file();
    let recipes = &library().recipes;
    let names: Vec<String> = recipes
        .iter()
        .map(|r| format!("on_{}_clicked", r.id))
        .collect();
    let mut text = stubs(&names);

    for (recipe, name) in recipes.iter().zip(&names) {
        text = insert(&text, name, recipe, &choices(&file, recipe));
    }

    assert!(!text.contains("{{"), "every placeholder is filled");

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(BUILT);

    if std::env::var_os("CHASSIS_BLESS").is_some() {
        fs::write(&path, &text).unwrap();
    }

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        text,
        "CHASSIS_BLESS=1 cargo test -p pushrod-chassis --test recipes rewrites {BUILT}"
    );
}

#[test]
fn inserted_recipes_find_the_forms_widgets_by_name() {
    let file = test_file();
    let mut engine: Engine<AppState> = Engine::new(size(400, 300), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, FORM).unwrap();
    let id = |name: &str| form.named(name).unwrap();
    let (status, name, email, ok) = (
        id("StatusLabel"),
        id("NameField"),
        id("EmailField"),
        id("OkButton"),
    );

    // The timer's tick is registered as its comment says.
    engine.on_timer(Duration::from_secs(1), true, test_form::timer_tick);
    engine
        .widgets()
        .get_as_mut::<TextField>(name)
        .unwrap()
        .set_text("  Jane Doe ");

    let clicked = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = clicked.clone();

    engine.on_idle(move |state: &mut AppState, ui| {
        if seen.get() {
            return;
        }

        seen.set(true);
        test_form::on_greet_from_field_clicked(state, ui);
        test_form::on_enable_button_when_filled_clicked(state, ui);
        test_form::on_copy_to_clipboard_clicked(state, ui);
        test_form::on_clear_fields_clicked(state, ui);
        test_form::on_start_stop_timer_clicked(state, ui);
    });

    let mut state = AppState::default();

    engine.run_idle(&mut state);
    assert!(clicked.get());

    let widgets = engine.widgets();

    assert_eq!(
        widgets.get_as::<Text>(status).unwrap().get_text(),
        "Hello, Jane Doe!"
    );
    assert!(widgets.get(ok).unwrap().is_enabled());
    assert_eq!(
        widgets.take_clipboard_write().as_deref(),
        Some("  Jane Doe ")
    );
    assert_eq!(widgets.get_as::<TextField>(name).unwrap().text(), "");
    assert_eq!(widgets.get_as::<TextField>(email).unwrap().text(), "");
    // The timer's button is the form's only button, and now says it stops the timer.
    assert_eq!(widgets.get_as::<Button>(ok).unwrap().get_text(), "Stop");
}
