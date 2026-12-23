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

//! The project drawer: a section per resource kind with its count, expanding and collapsing,
//! double-click to open, and the selection following the open form.

use std::time::Instant;

use chassis::app::{self, ChassisState, OpenForm, WINDOW_H, WINDOW_W};
use chassis::project::{new_project, open_project, save_project};
use chassis::project_drawer::{self, MAX_ROWS, ResourceKind, Section};
use pushrod::animation::DEFAULT_DURATION;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::form::format::ObjectRecord;
use pushrod::form::resources::{FileResource, IconResource, MenuKind, MenuResource};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::WidgetId;
use pushrod_widgets::expander::{Expander, HEADER_HEIGHT};
use pushrod_widgets::list_view::{DEFAULT_ROW_HEIGHT, ListRow, ListView, VecModel};
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

/// The widget registry Chassis saves with.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Builds the window and draws it.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    (engine, state)
}

/// Draws a few frames and runs what they queued.  Each frame is one animation length after the
/// last, so a section that slides open or closed has arrived.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));
    let start = Instant::now();

    for frame in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(start + DEFAULT_DURATION * frame, state);
    }
}

/// Presses and releases the left button at a point, `clicks` times in a row.
fn click_at(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    x: i32,
    y: i32,
    clicks: u8,
) {
    let position = point(x, y);

    engine.dispatch(InputEvent::MouseMove { position }, state);

    for count in 1..=clicks {
        for down in [true, false] {
            let event = if down {
                InputEvent::MouseDown {
                    position,
                    button: MouseButton::Left,
                    clicks: count,
                }
            } else {
                InputEvent::MouseUp {
                    position,
                    button: MouseButton::Left,
                    clicks: count,
                }
            };

            engine.dispatch(event, state);
        }
    }

    settle(engine, state);
}

/// Clicks a section's header.
fn click_header(engine: &mut Engine<ChassisState>, state: &mut ChassisState, kind: ResourceKind) {
    settle(engine, state);

    let expander = section(state, kind).expander;
    let origin = engine.widgets().absolute_origin(expander);

    click_at(engine, state, origin.x + 60, origin.y + 11, 1);
}

/// Clicks a row of a section's list `clicks` times.
fn click_row(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    kind: ResourceKind,
    row: u32,
    clicks: u8,
) {
    settle(engine, state);

    let list = section(state, kind).list;
    let origin = engine.widgets().absolute_origin(list);
    let y = origin.y + (row * DEFAULT_ROW_HEIGHT + DEFAULT_ROW_HEIGHT / 2) as i32;

    click_at(engine, state, origin.x + 80, y, clicks);
}

/// The section of one kind.
fn section(state: &ChassisState, kind: ResourceKind) -> Section {
    state.ids.project_drawer.section(kind)
}

/// A section's header title.
fn title(engine: &mut Engine<ChassisState>, state: &ChassisState, kind: ResourceKind) -> String {
    engine
        .widgets()
        .get_as::<Expander>(section(state, kind).expander)
        .unwrap()
        .get_title()
}

/// Whether a section is expanded.
fn expanded(engine: &mut Engine<ChassisState>, state: &ChassisState, kind: ResourceKind) -> bool {
    engine
        .widgets()
        .get_as::<Expander>(section(state, kind).expander)
        .unwrap()
        .is_expanded()
}

/// A section's entries.
fn names(
    engine: &mut Engine<ChassisState>,
    state: &ChassisState,
    kind: ResourceKind,
) -> Vec<String> {
    use pushrod_widgets::list_view::ListModel;

    let list = engine
        .widgets()
        .get_as::<ListView>(section(state, kind).list)
        .unwrap();
    let model = list.model::<VecModel>().unwrap();

    (0..model.len()).map(|i| model.item(i)).collect()
}

/// The rows selected in a section.
fn selected(
    engine: &mut Engine<ChassisState>,
    state: &ChassisState,
    kind: ResourceKind,
) -> Vec<usize> {
    engine
        .widgets()
        .get_as::<ListView>(section(state, kind).list)
        .unwrap()
        .selected_rows()
}

/// The status bar's field `index`.
fn status_field(engine: &mut Engine<ChassisState>, state: &ChassisState, index: usize) -> String {
    let parts = engine
        .widgets()
        .get_as::<StatusBar>(state.ids.status_bar)
        .unwrap()
        .fields();

    engine
        .widgets()
        .get_as::<Text>(parts[index])
        .unwrap()
        .get_text()
}

/// The top of a widget, in window coordinates.
fn top(engine: &mut Engine<ChassisState>, id: WidgetId) -> i32 {
    engine.widgets().absolute_origin(id).y
}

/// A project named `contacts` with two forms (`MainWindow`, and `ContactDialog` with two
/// buttons), a menu, three strings, an image, two icons, and a file; saved, reopened, and opened
/// in the window.
fn open_contacts(engine: &mut Engine<ChassisState>, state: &mut ChassisState, dir: &TempDir) {
    open_contacts_with(engine, state, dir, 3);
}

/// Like [`open_contacts`], with `strings` strings.
fn open_contacts_with(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    dir: &TempDir,
    strings: usize,
) {
    let root = dir.path().join("contacts");
    let registry = registry();
    let mut project = new_project(&root, &registry).unwrap();
    let mut file = project.resource_file().unwrap().clone();

    let dialog = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_object(Some(dialog), ObjectRecord::new("pushrod.button"));
    file.add_object(Some(dialog), ObjectRecord::new("pushrod.button"));
    file.add_form("ContactDialog", dialog);

    let res = &mut file.resources;

    for n in 0..strings {
        res.strings
            .add(&format!("STRING_{n}"), format!("Sample {n}"))
            .unwrap();
    }

    let logo = res.images.add("logo.png", vec![1, 2, 3, 4]).unwrap();

    for name in ["APP_ICON", "DOC_ICON"] {
        res.icons
            .add(name, IconResource::new(logo, None, None, "Sample".into()))
            .unwrap();
    }

    res.files
        .add(
            "README",
            FileResource::new("text/plain".into(), b"Sample text".to_vec()),
        )
        .unwrap();
    res.menus
        .add("MAIN_MENU", MenuResource::new(MenuKind::Bar, Vec::new()))
        .unwrap();

    save_project(&mut project, file, &registry).unwrap();
    app::set_project(state, engine, open_project(&root).unwrap());
    settle(engine, state);
}

#[test]
fn every_kind_has_a_section_in_the_mockups_order() {
    let (mut engine, state) = start();
    let titles: Vec<String> = ResourceKind::ALL
        .iter()
        .map(|&kind| title(&mut engine, &state, kind))
        .collect();

    assert_eq!(
        titles,
        [
            "Forms (0)",
            "Menus (0)",
            "Strings (0)",
            "Images (0)",
            "Icons (0)",
            "Files (0)"
        ]
    );

    // Stacked top to bottom under the caption, in that order.
    let tops: Vec<i32> = state
        .ids
        .project_drawer
        .sections
        .iter()
        .map(|s| top(&mut engine, s.expander))
        .collect();

    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    assert!(tops[0] > top(&mut engine, state.ids.workspace.project));
}

#[test]
fn forms_starts_expanded_and_the_others_collapsed() {
    let (mut engine, state) = start();

    for kind in ResourceKind::ALL {
        assert_eq!(
            expanded(&mut engine, &state, kind),
            kind == ResourceKind::Forms,
            "{kind:?}"
        );
    }
}

#[test]
fn opening_a_project_shows_its_file_name_counts_and_entries() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);

    let label = engine
        .widgets()
        .get_as::<Text>(state.ids.project_drawer.file_label)
        .unwrap()
        .get_text();

    assert_eq!(label, "contacts.prsc");

    let counts = [
        (ResourceKind::Forms, "Forms (2)"),
        (ResourceKind::Menus, "Menus (1)"),
        (ResourceKind::Strings, "Strings (3)"),
        (ResourceKind::Images, "Images (1)"),
        (ResourceKind::Icons, "Icons (2)"),
        (ResourceKind::Files, "Files (1)"),
    ];

    for (kind, expected) in counts {
        assert_eq!(title(&mut engine, &state, kind), expected);
    }

    assert_eq!(
        names(&mut engine, &state, ResourceKind::Forms),
        ["MainWindow", "ContactDialog"]
    );
    assert_eq!(
        names(&mut engine, &state, ResourceKind::Strings),
        ["STRING_0", "STRING_1", "STRING_2"]
    );
    assert_eq!(
        names(&mut engine, &state, ResourceKind::Images),
        ["logo.png"]
    );
    assert_eq!(
        names(&mut engine, &state, ResourceKind::Icons),
        ["APP_ICON", "DOC_ICON"]
    );
    assert_eq!(names(&mut engine, &state, ResourceKind::Files), ["README"]);
    assert_eq!(
        names(&mut engine, &state, ResourceKind::Menus),
        ["MAIN_MENU"]
    );
}

#[test]
fn every_entry_has_its_kinds_icon() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);

    let list = section(&state, ResourceKind::Forms).list;
    let rows = engine
        .widgets()
        .get_as::<ListView>(list)
        .unwrap()
        .typed_parts()
        .rows;
    let icons: Vec<String> = rows
        .into_iter()
        .filter_map(|id| {
            let row = engine.widgets().get_as::<ListRow>(id)?;

            row.index()?;
            row.icon().map(str::to_string)
        })
        .collect();

    assert_eq!(icons.len(), 2);
    assert!(icons.iter().all(|icon| icon == ResourceKind::Forms.icon()));
}

#[test]
fn clicking_a_header_expands_and_collapses_and_moves_the_sections_below() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);

    let images = section(&state, ResourceKind::Images).expander;
    let before = top(&mut engine, images);

    click_header(&mut engine, &mut state, ResourceKind::Strings);
    assert!(expanded(&mut engine, &state, ResourceKind::Strings));

    // Three strings push Images down by three rows (and the content panel's one pixel).
    let after = top(&mut engine, images);

    assert_eq!(after - before, 3 * DEFAULT_ROW_HEIGHT as i32 + 1);

    click_header(&mut engine, &mut state, ResourceKind::Strings);
    assert!(!expanded(&mut engine, &state, ResourceKind::Strings));
    assert_eq!(top(&mut engine, images), before);
}

#[test]
fn collapsing_forms_hides_its_entries() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);

    let forms = section(&state, ResourceKind::Forms).expander;

    assert_eq!(
        engine.widgets().get(forms).unwrap().get_size().h,
        HEADER_HEIGHT + 2 * DEFAULT_ROW_HEIGHT + 1
    );

    click_header(&mut engine, &mut state, ResourceKind::Forms);

    assert_eq!(
        engine.widgets().get(forms).unwrap().get_size().h,
        HEADER_HEIGHT
    );
}

#[test]
fn a_long_section_shows_at_most_max_rows() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts_with(&mut engine, &mut state, &dir, 12);

    assert_eq!(
        title(&mut engine, &state, ResourceKind::Strings),
        "Strings (12)"
    );
    assert_eq!(names(&mut engine, &state, ResourceKind::Strings).len(), 12);

    let strings = section(&state, ResourceKind::Strings).expander;

    assert_eq!(
        engine
            .widgets()
            .get_as::<Expander>(strings)
            .unwrap()
            .content_height(),
        MAX_ROWS as u32 * DEFAULT_ROW_HEIGHT + 1
    );
}

#[test]
fn opening_a_project_selects_its_first_form() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);

    assert_eq!(state.editor.form(), Some("MainWindow"));
    assert_eq!(selected(&mut engine, &state, ResourceKind::Forms), [0]);
}

#[test]
fn double_clicking_a_form_opens_it_in_the_designer() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);
    click_row(&mut engine, &mut state, ResourceKind::Forms, 1, 2);

    assert_eq!(state.editor.form(), Some("ContactDialog"));
    assert_eq!(
        state.editor.active(),
        chassis::editor_tabs::EditorTab::Designer
    );
    assert_eq!(
        state.status.form,
        Some(OpenForm {
            name: "ContactDialog".into(),
            widgets: 2
        })
    );
    assert_eq!(
        status_field(&mut engine, &state, 1),
        "ContactDialog · 2 widgets"
    );
    assert_eq!(selected(&mut engine, &state, ResourceKind::Forms), [1]);
}

#[test]
fn a_single_click_selects_without_opening() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);
    click_row(&mut engine, &mut state, ResourceKind::Forms, 1, 1);

    assert_eq!(selected(&mut engine, &state, ResourceKind::Forms), [1]);
    assert_eq!(state.editor.form(), Some("MainWindow"));
}

#[test]
fn return_opens_the_selected_form() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);
    click_row(&mut engine, &mut state, ResourceKind::Forms, 1, 1);
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Return,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert_eq!(state.editor.form(), Some("ContactDialog"));
}

#[test]
fn double_clicking_a_menu_opens_the_menu_editor_and_keeps_the_form() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);
    click_header(&mut engine, &mut state, ResourceKind::Menus);
    click_row(&mut engine, &mut state, ResourceKind::Menus, 0, 2);

    assert!(state.menus.open);
    assert_eq!(state.menus.menu.as_deref(), Some("MAIN_MENU"));
    assert!(state.message.is_empty());
    assert_eq!(state.editor.form(), Some("MainWindow"));

    // One entry is selected across the drawer.
    assert_eq!(selected(&mut engine, &state, ResourceKind::Menus), [0]);
    assert!(selected(&mut engine, &state, ResourceKind::Forms).is_empty());
}

#[test]
fn double_clicking_a_string_opens_the_string_table() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);
    click_header(&mut engine, &mut state, ResourceKind::Strings);
    click_row(&mut engine, &mut state, ResourceKind::Strings, 1, 2);

    assert!(state.strings.open);
    assert!(state.message.is_empty());
    assert!(
        !engine
            .widgets()
            .get(state.ids.strings.root)
            .unwrap()
            .is_hidden()
    );
    assert_eq!(selected(&mut engine, &state, ResourceKind::Strings), [1]);
}

#[test]
fn selection_follows_a_form_opened_from_code() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);
    click_header(&mut engine, &mut state, ResourceKind::Images);
    click_row(&mut engine, &mut state, ResourceKind::Images, 0, 1);
    assert_eq!(selected(&mut engine, &state, ResourceKind::Images), [0]);

    assert!(app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Forms,
        "ContactDialog"
    ));
    settle(&mut engine, &mut state);

    assert_eq!(selected(&mut engine, &state, ResourceKind::Forms), [1]);
    assert!(selected(&mut engine, &state, ResourceKind::Images).is_empty());

    app::set_open_form(&mut state, &mut engine, None);
    settle(&mut engine, &mut state);

    assert!(selected(&mut engine, &state, ResourceKind::Forms).is_empty());
}

#[test]
fn opening_a_form_the_file_does_not_hold_changes_nothing() {
    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts(&mut engine, &mut state, &dir);

    assert!(!app::open_resource(
        &mut state,
        &mut engine,
        ResourceKind::Forms,
        "Missing"
    ));
    assert_eq!(state.message, "Missing: no such form");
    assert_eq!(state.editor.form(), Some("MainWindow"));
}

#[test]
fn headings_editors_and_entries() {
    assert_eq!(ResourceKind::Strings.heading(12), "Strings (12)");
    assert_eq!(ResourceKind::Forms.editor(), "Designer");
    assert_eq!(ResourceKind::Menus.editor(), "Menus editor");
    assert!(project_drawer::entries(None, ResourceKind::Forms).is_empty());
    assert_eq!(project_drawer::list_height(0), 0);
    assert_eq!(project_drawer::list_height(2), 2 * DEFAULT_ROW_HEIGHT);
    assert_eq!(
        project_drawer::list_height(MAX_ROWS + 5),
        MAX_ROWS as u32 * DEFAULT_ROW_HEIGHT
    );

    for kind in ResourceKind::ALL {
        assert!(
            pushrod::image_data::get(kind.icon()).is_some(),
            "{kind:?} has an icon"
        );
    }
}

/// Whether the drawer's scroller shows its vertical scroll bar.
fn scroll_bar_shown(engine: &mut Engine<ChassisState>, state: &ChassisState) -> bool {
    use pushrod_widgets::container::Container;

    let scroller = state.ids.project_drawer.scroller;
    let bar = engine
        .widgets()
        .get_as::<Container>(scroller)
        .unwrap()
        .typed_parts()
        .vertical;

    !engine.widgets().get(bar).unwrap().is_hidden()
}

#[test]
fn the_sections_scroll_when_they_are_taller_than_the_pane() {
    use pushrod_widgets::container::Container;

    let (mut engine, mut state) = start();
    let dir = TempDir::new().unwrap();

    open_contacts_with(&mut engine, &mut state, &dir, 12);

    // Forms alone fits: no scroll bar.
    assert!(!scroll_bar_shown(&mut engine, &state));

    // Every section open is taller than the pane: the scroll bar shows by itself.
    for kind in ResourceKind::ALL {
        if !expanded(&mut engine, &state, kind) {
            click_header(&mut engine, &mut state, kind);
        }
    }

    settle(&mut engine, &mut state);
    assert!(scroll_bar_shown(&mut engine, &state));

    // The wheel over the sections scrolls them.
    let scroller = state.ids.project_drawer.scroller;
    let origin = engine.widgets().absolute_origin(scroller);
    let position = point(origin.x + 4, origin.y + 4);

    engine.dispatch(InputEvent::MouseMove { position }, &mut state);
    engine.dispatch(InputEvent::wheel(point(0, -3)), &mut state);
    settle(&mut engine, &mut state);

    let offset = engine
        .widgets()
        .get_as::<Container>(scroller)
        .unwrap()
        .scroll_offset();

    assert!(offset.y > 0, "the sections scrolled down: {offset:?}");

    // Closing them again fits the pane, and the scroll bar hides.
    for kind in ResourceKind::ALL {
        if expanded(&mut engine, &state, kind) {
            engine
                .widgets()
                .get_as_mut::<Expander>(section(&state, kind).expander)
                .unwrap()
                .set_expanded(false);
        }
    }

    settle(&mut engine, &mut state);
    assert!(!scroll_bar_shown(&mut engine, &state));
}
