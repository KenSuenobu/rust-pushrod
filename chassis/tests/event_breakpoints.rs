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

//! Tests for event breakpoints, driven headless: the design surface's menu, the Events tab, the
//! marks, and what the IDEs are given.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::debug::ide_config::LAUNCH_JSON;
use chassis::debug::{Ide, event_breakpoints};
use chassis::designer::context_menu::{BREAK_TITLE, NO_HANDLER};
use chassis::designer::overlay::BreakpointMarker;
use chassis::inspector::InspectorTab;
use chassis::inspector::events::{GUTTER_W, Mark};
use chassis::project::{new_project, open_project, save_project};
use chassis::settings::Settings;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_widgets::list_view::DEFAULT_ROW_HEIGHT;
use pushrod_widgets::menu::{Menu, MenuItem};
use pushrod_widgets::tab_view::TabView;
use tempfile::TempDir;

/// The form's handler file.
const FILE: &str = "src/forms/main_window.rs";

/// The second form's handler file.
const OTHER_FILE: &str = "src/forms/other_window.rs";

/// The handler file: the OK button's click handler.
const SOURCE: &str = "//! The handlers of the form.
//! Write code inside the function bodies.

pub fn on_ok_button_clicked(state: &mut crate::AppState) {
    let total = 3;
}
";

/// The handler's name.
const HANDLER: &str = "on_ok_button_clicked";

/// The OK button's object.
const OK: u32 = 1;

/// A Chassis window with a project whose main window has an OK button with a click handler.
struct Window {
    engine: Engine<ChassisState>,
    state: ChassisState,
    root: PathBuf,
    dir: TempDir,
}

impl Window {
    /// Opens the window with a preferred IDE.
    fn open(ide: Ide) -> Self {
        Self::open_with(ide, false)
    }

    /// Opens the window with a preferred IDE, and perhaps a second form with the same OK button
    /// and click handler.
    fn open_with(ide: Ide, second_form: bool) -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("demo");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();
        let mut widget = ObjectRecord::new("pushrod.button");

        (widget.x, widget.y, widget.width, widget.height) = (20, 44, 120, 36);
        widget
            .properties
            .push(Property::named("text", FormValue::Text("OK".to_string())));
        assert_eq!(file.add_object(Some(0), widget.clone()), OK);
        file.add_symbol(SymbolKind::Id, OK, "OkButton");

        if second_form {
            let mut panel = ObjectRecord::new("pushrod.panel");

            (panel.width, panel.height) = (200, 200);

            let panel = file.add_object(None, panel);
            let other = file.add_object(Some(panel), widget);

            file.add_symbol(SymbolKind::Id, other, "OkButton");
            file.add_form("OtherWindow", panel);
        }

        save_project(&mut project, file, &app::registry()).unwrap();
        fs::write(root.join(FILE), SOURCE).unwrap();

        if second_form {
            fs::write(root.join(OTHER_FILE), SOURCE).unwrap();
        }

        let project = open_project(&root).unwrap();
        let root = project.root().to_path_buf();
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        state.settings.debugging.preferred = ide;
        state.settings.path = Some(dir.path().join("settings.json"));
        app::set_project(&mut state, &mut engine, project);

        let mut window = Self {
            engine,
            state,
            root,
            dir,
        };

        window.settle();
        window
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Moves to a point, then presses and releases a button there.
    fn click(&mut self, position: Point, button: MouseButton) {
        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// The middle of a widget, in window coordinates.
    fn middle(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// Right-clicks the OK button on the design surface.
    fn open_menu(&mut self) {
        let id = self.state.designer.form().unwrap().id(OK).unwrap();
        let at = self.middle(id);

        self.click(at, MouseButton::Right);
    }

    /// Selects the OK button and shows the Events tab.
    fn show_events(&mut self) {
        let id = self.state.designer.form().unwrap().id(OK).unwrap();
        let at = self.middle(id);

        self.click(at, MouseButton::Left);

        let tabs = self
            .engine
            .widgets()
            .get_as::<TabView>(self.state.ids.inspector.tabs)
            .unwrap()
            .tabs();
        let at = self.middle(tabs[InspectorTab::Events.index()]);

        self.click(at, MouseButton::Left);
    }

    /// Clicks the mark at the left of a row of the Events tab.
    fn click_mark(&mut self, row: u32) {
        let list = self.state.ids.inspector.event_list;
        let origin = self.engine.widgets().absolute_origin(list);
        let y = row * DEFAULT_ROW_HEIGHT + DEFAULT_ROW_HEIGHT / 2;

        self.click(
            point(origin.x + GUTTER_W / 2, origin.y + y as i32),
            MouseButton::Left,
        );
    }

    /// The items of a menu: each with its ID, text, and whether it is enabled and checked.
    fn items(&mut self, menu: WidgetId) -> Vec<(WidgetId, String, bool, bool)> {
        let items = self.engine.widgets().get_as::<Menu>(menu).unwrap().items();

        items
            .into_iter()
            .filter_map(|id| {
                let item = self.engine.widgets().get_as::<MenuItem>(id)?;

                Some((id, item.get_text(), item.is_enabled(), item.is_checked()))
            })
            .collect()
    }

    /// Opens the widget menu's breakpoint submenu and returns its items.
    fn break_items(&mut self) -> Vec<(WidgetId, String, bool, bool)> {
        self.open_menu();

        let popup = self.engine.widgets().open_popups()[0];
        let entry = self
            .items(popup)
            .into_iter()
            .find(|(_, text, ..)| text == BREAK_TITLE)
            .expect("the menu offers breakpoints");
        let submenu = self
            .engine
            .widgets()
            .get_as::<MenuItem>(entry.0)
            .and_then(MenuItem::submenu_id)
            .unwrap();
        let at = self.middle(entry.0);

        self.click(at, MouseButton::Left);
        self.items(submenu)
    }

    /// Renames the selected widget in the inspector.
    fn rename(&mut self, name: &str) {
        let grid = self.state.ids.inspector.grid;

        self.engine
            .widgets()
            .get_as_mut::<PropertyGrid>(grid)
            .unwrap()
            .set_value("name", PropertyValue::Text(name.to_string()));
        self.settle();
    }

    /// The launch.json Chassis writes.
    fn launch_json(&self) -> String {
        fs::read_to_string(self.root.join(LAUNCH_JSON)).unwrap()
    }

    /// The project's breakpoints in the settings.
    fn breakpoints(&self) -> Vec<String> {
        event_breakpoints::handlers(&self.state)
    }

    /// How many breakpoint dots the design surface shows.
    fn dots(&mut self) -> usize {
        let content = self.state.ids.surface.content;
        let cache = self.engine.widgets();

        cache
            .children_of(content)
            .iter()
            .filter(|&&id| cache.get_as::<BreakpointMarker>(id).is_some())
            .count()
    }

    /// The marks of the Events tab's rows.
    fn marks(&self) -> Vec<Mark> {
        self.state.event_marks.borrow().clone()
    }
}

#[test]
fn a_click_at_a_rows_left_turns_its_breakpoint_on_and_off() {
    let mut w = Window::open(Ide::VsCode);

    w.show_events();
    assert_eq!(w.marks()[0], Mark::Off);
    assert_eq!(w.marks()[1], Mark::Blank);
    assert_eq!(w.dots(), 0);
    assert!(!w.launch_json().contains("preRunCommands"));

    w.click_mark(0);
    assert_eq!(w.breakpoints(), [HANDLER]);
    assert_eq!(w.marks()[0], Mark::On);
    assert_eq!(w.dots(), 1);
    assert!(w.launch_json().contains("\"preRunCommands\""));
    assert!(
        w.launch_json()
            .contains("breakpoint set -n on_ok_button_clicked")
    );
    assert!(w.state.message.contains(HANDLER), "{}", w.state.message);

    w.click_mark(0);
    assert!(w.breakpoints().is_empty());
    assert_eq!(w.marks()[0], Mark::Off);
    assert_eq!(w.dots(), 0);
    assert!(!w.launch_json().contains("preRunCommands"));
}

#[test]
fn an_event_without_a_handler_says_why_it_has_none() {
    let mut w = Window::open(Ide::VsCode);

    w.show_events();
    w.click_mark(1);

    assert!(w.breakpoints().is_empty());
    assert!(
        w.state.message.contains("has no handler"),
        "{}",
        w.state.message
    );
}

#[test]
fn the_widget_menu_checks_events_with_breakpoints() {
    let mut w = Window::open(Ide::VsCode);
    let items = w.break_items();

    assert_eq!(items[0].1, "Clicked");
    assert!(items[0].2 && !items[0].3, "enabled, not checked");
    assert_eq!(items.len(), 2, "only the handled event, and why");
    assert_eq!(items[1].1, NO_HANDLER);
    assert!(!items[1].2, "disabled");

    let at = w.middle(items[0].0);

    w.click(at, MouseButton::Left);
    assert_eq!(w.breakpoints(), [HANDLER]);
    assert_eq!(w.dots(), 1);
    assert!(
        w.launch_json()
            .contains("breakpoint set -n on_ok_button_clicked")
    );

    assert!(w.break_items()[0].3, "checked");
}

#[test]
fn rustrover_copies_the_name_and_shows_the_steps() {
    let mut w = Window::open(Ide::RustRover);

    w.show_events();

    let list = w.state.ids.inspector.event_list;
    let origin = w.engine.widgets().absolute_origin(list);
    let position = point(
        origin.x + GUTTER_W / 2,
        origin.y + DEFAULT_ROW_HEIGHT as i32 / 2,
    );

    w.engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut w.state,
    );

    assert_eq!(
        w.engine.widgets().take_clipboard_write().as_deref(),
        Some(HANDLER)
    );
    assert!(w.engine.widgets().top_modal().is_some(), "the steps");
    assert!(w.state.message.contains(HANDLER), "{}", w.state.message);
}

#[test]
fn breakpoints_stay_in_the_workspace_settings_and_follow_a_rename() {
    let mut w = Window::open(Ide::VsCode);

    w.show_events();
    w.click_mark(0);

    let saved = Settings::load_from(w.dir.path().join("settings.json"));

    assert!(saved.breakpoints(&w.root).unwrap().contains(HANDLER));
    assert!(
        !fs::read_to_string(w.root.join("Cargo.toml"))
            .unwrap()
            .contains(HANDLER)
    );

    w.rename("SaveButton");

    assert_eq!(w.breakpoints(), ["on_save_button_clicked"]);
    assert!(
        w.launch_json()
            .contains("breakpoint set -n on_save_button_clicked")
    );
}

#[test]
fn a_rename_keeps_the_breakpoint_of_a_same_named_widget_on_another_form() {
    let mut w = Window::open_with(Ide::VsCode, true);

    w.show_events();
    w.click_mark(0);
    w.rename("SaveButton");

    assert_eq!(w.breakpoints(), [HANDLER, "on_save_button_clicked"]);
    assert!(
        w.launch_json()
            .contains("breakpoint set -n on_ok_button_clicked")
    );
}

#[test]
fn rustrover_still_says_when_the_settings_were_not_saved() {
    let mut w = Window::open(Ide::RustRover);

    // A folder can't be written as a file.
    w.state.settings.path = Some(w.dir.path().to_path_buf());
    w.show_events();
    w.click_mark(0);

    assert!(w.state.message.contains("Copied"), "{}", w.state.message);
    assert!(
        w.state.message.contains("were not saved"),
        "{}",
        w.state.message
    );
}

#[test]
fn only_identifiers_become_lldb_commands() {
    let names = [
        "on_ok_clicked".to_string(),
        "x\nplatform shell true".to_string(),
        String::new(),
    ];

    assert_eq!(
        event_breakpoints::pre_run_commands(&names),
        ["breakpoint set -n on_ok_clicked"]
    );
}
