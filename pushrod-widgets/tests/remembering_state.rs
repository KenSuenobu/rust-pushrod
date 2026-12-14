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

//! Remembered layout state of the standard widgets (issue #467): split positions, column widths
//! and sort, the selected tab, and expanded sections, saved and restored headless.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::state::{SavedState, WidgetState};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::expander::Expander;
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// The widgets of one window, by ID.
struct Window {
    engine: Engine<Vec<EngineEvent>>,
    backend: HeadlessBackend,
    split: WidgetId,
    table: WidgetId,
    tabs: WidgetId,
    more: WidgetId,
}

/// Names a widget.
fn named<W: Widget>(mut widget: W, name: &str) -> W {
    widget.set_name(Some(name));
    widget
}

impl Window {
    /// A window with a split view, a table, a tab view, and an expander, all named.
    fn new() -> Self {
        let mut engine: Engine<Vec<EngineEvent>> = Engine::new(size(800, 600), 30);

        engine.on_engine_event(|events, _ui, event| events.push(event.clone()));

        let split = engine.add_widget(named(
            SplitView::new(SplitDirection::Horizontal)
                .at(0, 0)
                .size(442, 142)
                .pane(Pane::new(140).min(80).collapsible())
                .pane(Pane::new(100).min(120)),
            "main_split",
        ));
        let table = engine.add_widget(named(
            TableView::new(VecTable::new([["b", "2"], ["a", "1"], ["c", "3"]]))
                .at(0, 150)
                .size(300, 120)
                .column(TableColumn::new("Name", 150).min_width(40))
                .column(TableColumn::new("Size", 80)),
            "files",
        ));
        let tabs = engine.add_widget(named(
            TabView::new()
                .at(0, 280)
                .size(300, 120)
                .with_page("General")
                .with_page("Advanced")
                .with_page("About"),
            "settings_tabs",
        ));
        let more = engine.add_widget(named(
            Expander::new("More").at(320, 280).size(200, 100),
            "more",
        ));

        let mut window = Self {
            engine,
            backend: HeadlessBackend::new(size(800, 600)),
            split,
            table,
            tabs,
            more,
        };

        window.frame();
        window
    }

    /// Draws two frames, so parts are arranged.
    fn frame(&mut self) {
        for _ in 0..2 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut Vec::new());
        }
    }

    fn split(&mut self) -> &mut SplitView {
        let id = self.split;

        self.engine.widgets().get_as_mut::<SplitView>(id).unwrap()
    }

    fn table(&mut self) -> &mut TableView {
        let id = self.table;

        self.engine.widgets().get_as_mut::<TableView>(id).unwrap()
    }

    fn tabs(&mut self) -> &mut TabView {
        let id = self.tabs;

        self.engine.widgets().get_as_mut::<TabView>(id).unwrap()
    }

    fn more(&mut self) -> &mut Expander {
        let id = self.more;

        self.engine.widgets().get_as_mut::<Expander>(id).unwrap()
    }
}

#[test]
fn split_columns_sort_tab_and_expander_are_restored() {
    let mut first = Window::new();

    assert!(first.split().set_position(0, 200));
    first.table().set_column_width(0, 210);
    first.table().sort_by(1, false);
    first.tabs().select_page(2);
    first.more().set_expanded(true);
    first.frame();

    let saved = first.engine.capture_state();

    assert_eq!(saved.widget_count(), 4);

    let mut second = Window::new();

    assert_eq!(second.engine.apply_state(&saved), 4);
    second.frame();

    assert_eq!(second.split().positions(), first.split().positions());
    assert_eq!(second.split().sizes(), first.split().sizes());
    assert_eq!(second.table().columns()[0].width, 210);
    assert_eq!(second.table().sorted_by(), Some((1, false)));
    assert_eq!(second.tabs().selected_page(), Some(2));
    assert!(second.more().is_expanded());
}

#[test]
fn collapsed_panes_stay_collapsed() {
    let mut first = Window::new();

    assert!(first.split().toggle_collapse(0));
    first.frame();

    let saved = first.engine.capture_state();
    let mut second = Window::new();

    second.engine.apply_state(&saved);
    second.frame();

    assert!(second.split().is_collapsed(0));
    assert_eq!(second.split().sizes(), first.split().sizes());
}

#[test]
fn state_that_no_longer_fits_is_ignored() {
    let mut saved = SavedState::new();
    let mut split = WidgetState::new();
    let mut table = WidgetState::new();
    let mut tabs = WidgetState::new();
    let mut more = WidgetState::new();

    // Three panes and three columns saved, but the form now has two of each.
    split.set_ints("sizes", vec![100, 100, 100]);
    table.set_ints("widths", vec![10, 20, 30]);
    // A column that does not exist, a page past the last, and a value of the wrong type.
    table.set_ints("sort", vec![7, 1]);
    tabs.set_int("selected", 9);
    more.set_int("expanded", 1);
    saved.set_widget("main_split", split);
    saved.set_widget("files", table);
    saved.set_widget("settings_tabs", tabs);
    saved.set_widget("more", more);

    let mut window = Window::new();
    let before = window.split().sizes();

    window.engine.apply_state(&saved);
    window.frame();

    assert_eq!(window.split().sizes(), before);
    assert_eq!(window.table().columns()[0].width, 150);
    assert_eq!(window.table().sorted_by(), None);
    assert_eq!(window.tabs().selected_page(), Some(0));
    assert!(!window.more().is_expanded());
}

#[test]
fn widths_are_kept_at_the_column_minimum() {
    let mut saved = SavedState::new();
    let mut table = WidgetState::new();

    table.set_ints("widths", vec![5, 90]);
    saved.set_widget("files", table);

    let mut window = Window::new();

    window.engine.apply_state(&saved);

    assert_eq!(window.table().columns()[0].width, 40);
    assert_eq!(window.table().columns()[1].width, 90);
}

#[test]
fn the_persist_builder_opts_a_widget_out() {
    let mut engine: Engine = Engine::new(size(400, 300), 30);

    engine.add_widget(named(TabView::new().with_page("A").persist(false), "tabs"));
    engine.add_widget(named(Expander::new("More").persist(true), "more"));

    let saved = engine.capture_state();

    assert_eq!(saved.widget("tabs"), None);
    assert!(saved.widget("more").is_some());
}

/// A form with a tab view named `SETTINGS_TABS` by its ID symbol.
fn settings_form() -> FormFile {
    let mut file = FormFile::new();
    let mut tabs = ObjectRecord::new("pushrod.tab_view");

    tabs.width = 300;
    tabs.height = 200;
    tabs.properties.push(Property::named(
        "pages",
        FormValue::Text("General\nAdvanced\nAbout".into()),
    ));

    let root = file.add_object(None, tabs);

    file.add_form("settings", root);
    file.add_symbol(SymbolKind::Id, root, "SETTINGS_TABS");
    file
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_loaded_form_names_its_widgets_and_restores_their_state() {
    let dir = std::env::temp_dir().join(format!("pushrod-widgets-state-{}", std::process::id()));
    let path = dir.join("window-state.txt");
    let mut saved = SavedState::new();
    let mut tabs = WidgetState::new();

    tabs.set_int("selected", 1);
    saved.set_widget("SETTINGS_TABS", tabs);
    saved.save(&path).unwrap();

    let mut engine: Engine<Vec<EngineEvent>> = Engine::new(size(400, 300), 30);

    pushrod_widgets::register(engine.widget_registry());
    engine.set_state_file(Some(path.clone()));
    engine.on_engine_event(|events, _ui, event| events.push(event.clone()));

    let handle = engine.load_form(&settings_form(), "settings").unwrap();
    let id = handle.named("SETTINGS_TABS").unwrap();

    assert_eq!(
        engine.widgets().get(id).unwrap().name(),
        Some("SETTINGS_TABS")
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<TabView>(id)
            .unwrap()
            .selected_page(),
        Some(1)
    );

    // The event reaches the callbacks; the file has no window entry.
    let mut events = Vec::new();

    engine.run_idle(&mut events);

    assert!(events.iter().any(|e| matches!(
        e,
        EngineEvent::StateRestored {
            widgets: 1,
            window: false,
            ..
        }
    )));

    let _ = std::fs::remove_dir_all(&dir);
}
