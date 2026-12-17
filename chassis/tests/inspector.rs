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

//! Tests for the inspector drawer: what it shows, how it follows the selection and the caret,
//! and how it collapses and restores, driven headless.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::editor_tabs::EditorTab;
use chassis::inspector::{self, InspectorTab, InspectorTarget, handler_at};
use chassis::project::{Handler, Project};
use chassis::workspace;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, ObjectRecord};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// Builds the window and lays it out.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    (engine, state)
}

/// Draws and runs a few frames, so layout and parts are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Builds a handler at a line.
fn handler(name: &str, line: usize) -> Handler {
    Handler {
        form: Some("ContactDialog".into()),
        name: name.into(),
        signature: format!("pub fn {name}()"),
        file: PathBuf::from("src/forms/contact_dialog.rs"),
        line,
    }
}

#[test]
fn the_caret_selects_the_handler_it_is_in() {
    let handlers = [handler("on_ok", 3), handler("on_cancel", 12)];

    assert!(handler_at(&handlers, 2).is_none());
    assert_eq!(handler_at(&handlers, 3).unwrap().name, "on_ok");
    assert_eq!(handler_at(&handlers, 11).unwrap().name, "on_ok");
    assert_eq!(handler_at(&handlers, 40).unwrap().name, "on_cancel");
    assert!(handler_at(&[], 5).is_none());
}

#[test]
fn each_target_has_its_own_lines() {
    let form = InspectorTarget::Form("ContactDialog".into());
    let code = InspectorTarget::Handler {
        name: "on_ok".into(),
        line: 3,
    };

    assert_eq!(form.lines()[0], "ContactDialog");
    assert_eq!(form.lines()[1], "Form properties");
    assert_eq!(code.lines()[0], "on_ok");
    assert_eq!(code.lines()[1], "Handler · line 3");
    assert_eq!(code.events_text(), "Handler: on_ok");
    assert_eq!(InspectorTarget::Nothing.lines()[1], "Nothing selected");
}

#[test]
fn with_nothing_selected_it_shows_the_forms_own_properties() {
    let (mut engine, mut state) = start();

    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: "ContactDialog".into(),
            widgets: 0,
        }),
    );
    inspector::refresh(engine.widgets(), &state, None);

    let ids = state.ids.inspector;
    let text = |engine: &mut Engine<ChassisState>, id| {
        engine.widgets().get_as::<Text>(id).unwrap().get_text()
    };

    assert_eq!(text(&mut engine, ids.name), "ContactDialog");
    assert_eq!(text(&mut engine, ids.details), "Form properties");
}

#[test]
fn it_has_properties_and_events_tabs() {
    let (mut engine, state) = start();
    let view = engine
        .widgets()
        .get_as::<TabView>(state.ids.inspector.tabs)
        .unwrap();

    assert_eq!(view.page_count(), 2);
    assert_eq!(view.selected_page(), Some(InspectorTab::Properties.index()));
}

#[test]
fn the_tab_view_fills_the_pane_under_the_header() {
    let (mut engine, state) = start();
    let pane = state.ids.workspace.inspector;
    let origin = engine.widgets().absolute_origin(pane);
    let pane_size = engine.widgets().get(pane).unwrap().get_size();
    let tabs = state.ids.inspector.tabs;
    let tabs_origin = engine.widgets().absolute_origin(tabs);
    let tabs_size = engine.widgets().get(tabs).unwrap().get_size();

    assert_eq!(tabs_origin.y - origin.y, inspector::TABS_TOP);
    assert_eq!(tabs_size.w, pane_size.w);
    assert_eq!(tabs_size.h, pane_size.h - inspector::TABS_TOP as u32);
}

#[test]
fn the_close_button_collapses_it_and_f4_restores_it() {
    let (mut engine, mut state) = start();
    let close = state.ids.inspector.close;
    let origin = engine.widgets().absolute_origin(close);
    let extent = engine.widgets().get(close).unwrap().get_size();
    let center = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    assert!(workspace::inspector_visible(
        engine.widgets(),
        &state.ids.workspace
    ));

    engine.dispatch(InputEvent::MouseMove { position: center }, &mut state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: center,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position: center,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert!(!workspace::inspector_visible(
        engine.widgets(),
        &state.ids.workspace
    ));

    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::F(4),
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert!(workspace::inspector_visible(
        engine.widgets(),
        &state.ids.workspace
    ));
}

#[test]
fn the_code_tab_follows_the_caret_and_the_designer_follows_the_selection() {
    let dir = TempDir::new().unwrap();
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("Frame"));

    file.add_form("ContactDialog", root);
    fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.0.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    fs::write(dir.path().join("app.prsc"), file.to_bytes().unwrap()).unwrap();
    fs::create_dir_all(dir.path().join("src/forms")).unwrap();
    fs::write(
        dir.path().join("src/forms/contact_dialog.rs"),
        "pub fn on_ok() {}\n\npub fn on_cancel() {}\n",
    )
    .unwrap();

    let (mut engine, mut state) = start();

    state.project = Some(Project::load(dir.path()).unwrap());
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: "ContactDialog".into(),
            widgets: 0,
        }),
    );

    // The Designer tab: nothing selected shows the form.
    assert_eq!(
        inspector::target(&state, None),
        InspectorTarget::Form("ContactDialog".into())
    );

    state.editor.select(EditorTab::Code);
    state.editor.views_mut().unwrap().code.caret.line = 1;
    assert_eq!(
        inspector::target(&state, None),
        InspectorTarget::Handler {
            name: "on_ok".into(),
            line: 1,
        }
    );

    state.editor.views_mut().unwrap().code.caret.line = 3;
    assert_eq!(
        inspector::target(&state, None),
        InspectorTarget::Handler {
            name: "on_cancel".into(),
            line: 3,
        }
    );

    // Back in the Designer, the caret no longer matters.
    state.editor.select(EditorTab::Designer);
    assert_eq!(
        inspector::target(&state, None),
        InspectorTarget::Form("ContactDialog".into())
    );
}
