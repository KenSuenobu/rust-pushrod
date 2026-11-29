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

//! Tests for the editor's Designer and Code tabs: the model, and the tab strip in the window.

use std::time::Instant;

use chassis::app::{self, ChassisState, Command, OpenForm, Selection, WINDOW_H, WINDOW_W};
use chassis::editor_tabs::{self, Caret, EditorTab, EditorTabs, STRIP_H, SWITCH_HINT};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;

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

/// Clicks the middle of a widget.
fn click(engine: &mut Engine<ChassisState>, state: &mut ChassisState, id: WidgetId) {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();
    let position = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position }, state);

    for down in [true, false] {
        let event = if down {
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        };

        engine.dispatch(event, state);
    }

    settle(engine, state);
}

/// Presses F12, then settles.
fn press_f12(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let (key, modifiers) = (Key::F(12), Modifiers::empty());

    engine.dispatch(
        InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        },
        state,
    );
    engine.dispatch(InputEvent::KeyUp { key, modifiers }, state);
    settle(engine, state);
}

/// Opens a fictional form.
fn open(engine: &mut Engine<ChassisState>, state: &mut ChassisState, name: &str) {
    app::set_open_form(
        state,
        engine,
        Some(OpenForm {
            name: name.to_string(),
            widgets: 3,
        }),
    );
    settle(engine, state);
}

/// The tab the tab view shows.
fn shown(engine: &mut Engine<ChassisState>, state: &ChassisState) -> EditorTab {
    editor_tabs::shown_tab(engine.widgets(), &state.ids.editor_tabs).unwrap()
}

/// The label on the right of the strip.
fn label(engine: &mut Engine<ChassisState>, state: &ChassisState) -> String {
    engine
        .widgets()
        .get_as::<Text>(state.ids.editor_tabs.label)
        .unwrap()
        .get_text()
}

/// The tab buttons, Designer then Code.
fn tab_buttons(engine: &mut Engine<ChassisState>, state: &ChassisState) -> Vec<WidgetId> {
    engine
        .widgets()
        .get_as::<TabView>(state.ids.editor_tabs.tabs)
        .unwrap()
        .tabs()
}

#[test]
fn the_tabs_are_designer_then_code() {
    assert_eq!(EditorTab::ALL, [EditorTab::Designer, EditorTab::Code]);
    assert_eq!(EditorTab::Designer.title(), "Designer");
    assert_eq!(EditorTab::Code.title(), "Code");

    for tab in EditorTab::ALL {
        assert_eq!(EditorTab::from_index(tab.index()), Some(tab));
        assert_eq!(tab.other().other(), tab);
    }

    assert_eq!(EditorTab::from_index(2), None);
}

#[test]
fn the_model_starts_in_the_designer_with_no_form() {
    let tabs = EditorTabs::new();

    assert_eq!(tabs.active(), EditorTab::Designer);
    assert_eq!(tabs.form(), None);
    assert_eq!(tabs.views(), None);
    assert_eq!(tabs.label(), "");
}

#[test]
fn switching_keeps_each_tabs_place() {
    let mut tabs = EditorTabs::new();

    tabs.open_form(Some("ContactDialog"));

    let views = tabs.views_mut().unwrap();

    views.designer.selected = Some("OkButton".to_string());
    views.designer.scroll = point(0, 120);
    views.code.caret = Caret { line: 9, column: 5 };
    views.code.scroll = point(0, 40);

    let before = tabs.views().cloned();

    assert_eq!(tabs.switch(), EditorTab::Code);
    assert_eq!(tabs.views().cloned(), before);
    assert_eq!(tabs.switch(), EditorTab::Designer);
    assert_eq!(tabs.views().cloned(), before);
    assert!(!tabs.select(EditorTab::Designer));
    assert!(tabs.select(EditorTab::Code));
    assert_eq!(tabs.views().cloned(), before);
}

#[test]
fn opening_another_form_keeps_the_active_tab_and_each_forms_place() {
    let mut tabs = EditorTabs::new();

    tabs.open_form(Some("ContactDialog"));
    tabs.views_mut().unwrap().code.caret = Caret { line: 9, column: 5 };
    tabs.switch();

    tabs.open_form(Some("MainForm"));
    assert_eq!(tabs.active(), EditorTab::Code);
    assert_eq!(tabs.views().unwrap().code.caret, Caret::default());

    tabs.open_form(Some("ContactDialog"));
    assert_eq!(tabs.active(), EditorTab::Code);
    assert_eq!(
        tabs.views().unwrap().code.caret,
        Caret { line: 9, column: 5 }
    );

    tabs.open_form(None);
    assert_eq!(tabs.active(), EditorTab::Code);
    assert_eq!(tabs.views(), None);
    assert!(tabs.views_mut().is_none());
}

#[test]
fn the_label_names_the_form_and_the_shortcut() {
    let mut tabs = EditorTabs::new();

    tabs.open_form(Some("ContactDialog"));
    assert!(tabs.label().starts_with("ContactDialog"));
    assert!(tabs.label().ends_with(SWITCH_HINT));
    assert_eq!(SWITCH_HINT, "F12 switches");
}

#[test]
fn the_strip_sits_at_the_top_of_the_editor() {
    let (mut engine, mut state) = start();
    let ids = state.ids.editor_tabs;
    let editor = state.ids.workspace.editor;

    open(&mut engine, &mut state, "ContactDialog");

    let pane = engine.widgets().absolute_origin(editor);
    let pane_size = engine.widgets().get(editor).unwrap().get_size();
    let tabs = engine.widgets().absolute_origin(ids.tabs);
    let tabs_size = engine.widgets().get(ids.tabs).unwrap().get_size();

    // The tab view fills the editor pane.
    assert_eq!(tabs, pane);
    assert_eq!(tabs_size, pane_size);

    // The label sits on the right of the strip, inside it.
    let label_at = engine.widgets().absolute_origin(ids.label);
    let label_size = engine.widgets().get(ids.label).unwrap().get_size();

    assert_eq!(label_at.y, pane.y);
    assert!(label_size.h < STRIP_H);
    assert!(label_at.x + label_size.w as i32 <= pane.x + pane_size.w as i32);
    assert!(label_at.x > pane.x + pane_size.w as i32 / 2);
    assert_eq!(label(&mut engine, &state), "ContactDialog   F12 switches");
}

#[test]
fn the_designer_shows_first_and_the_label_is_empty_without_a_form() {
    let (mut engine, state) = start();

    assert_eq!(shown(&mut engine, &state), EditorTab::Designer);
    assert_eq!(label(&mut engine, &state), "");
    assert!(
        !engine
            .widgets()
            .get(state.ids.editor_tabs.designer)
            .unwrap()
            .is_hidden()
    );
    assert!(
        engine
            .widgets()
            .get(state.ids.editor_tabs.code)
            .unwrap()
            .is_hidden()
    );
}

#[test]
fn f12_switches_tabs() {
    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "ContactDialog");

    press_f12(&mut engine, &mut state);
    assert_eq!(state.editor.active(), EditorTab::Code);
    assert_eq!(shown(&mut engine, &state), EditorTab::Code);
    assert_eq!(state.last_command, Some(Command::SwitchTab));
    assert!(
        engine
            .widgets()
            .get(state.ids.editor_tabs.designer)
            .unwrap()
            .is_hidden()
    );

    press_f12(&mut engine, &mut state);
    assert_eq!(state.editor.active(), EditorTab::Designer);
    assert_eq!(shown(&mut engine, &state), EditorTab::Designer);
}

#[test]
fn f12_does_nothing_without_a_form() {
    let (mut engine, mut state) = start();

    press_f12(&mut engine, &mut state);
    assert_eq!(state.editor.active(), EditorTab::Designer);
    assert_eq!(shown(&mut engine, &state), EditorTab::Designer);
}

#[test]
fn clicking_a_tab_switches_to_it() {
    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "ContactDialog");

    let buttons = tab_buttons(&mut engine, &state);

    click(&mut engine, &mut state, buttons[EditorTab::Code.index()]);
    assert_eq!(state.editor.active(), EditorTab::Code);
    assert!(
        engine
            .widgets()
            .get_as::<Button>(buttons[EditorTab::Code.index()])
            .unwrap()
            .is_checked()
    );

    // F12 goes back from where the click left it.
    press_f12(&mut engine, &mut state);
    assert_eq!(state.editor.active(), EditorTab::Designer);

    click(&mut engine, &mut state, buttons[EditorTab::Code.index()]);
    click(
        &mut engine,
        &mut state,
        buttons[EditorTab::Designer.index()],
    );
    assert_eq!(state.editor.active(), EditorTab::Designer);
    assert_eq!(shown(&mut engine, &state), EditorTab::Designer);
}

#[test]
fn opening_another_form_in_the_window_keeps_the_active_tab() {
    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "ContactDialog");
    press_f12(&mut engine, &mut state);

    open(&mut engine, &mut state, "MainForm");
    assert_eq!(state.editor.active(), EditorTab::Code);
    assert_eq!(shown(&mut engine, &state), EditorTab::Code);
    assert_eq!(label(&mut engine, &state), "MainForm   F12 switches");
}

#[test]
fn the_designer_selection_is_kept_per_form_across_switches() {
    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "ContactDialog");
    app::set_selection(
        &mut state,
        &mut engine,
        Some(Selection {
            name: "OkButton".to_string(),
            type_name: "Button".to_string(),
            x: 320,
            y: 230,
            width: 90,
            height: 28,
        }),
    );

    press_f12(&mut engine, &mut state);
    press_f12(&mut engine, &mut state);

    let selected = |state: &ChassisState| {
        state
            .editor
            .views()
            .and_then(|views| views.designer.selected.clone())
    };

    assert_eq!(selected(&state).as_deref(), Some("OkButton"));

    open(&mut engine, &mut state, "MainForm");
    assert_eq!(selected(&state), None);

    open(&mut engine, &mut state, "ContactDialog");
    assert_eq!(selected(&state).as_deref(), Some("OkButton"));
}
