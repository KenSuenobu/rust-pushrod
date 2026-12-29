// Extra Showcase Tests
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

//! Tests for the extra showcase, headless: every extra widget has a page, the shell opens on
//! one, the Popover page opens, closes, and logs its popovers, and the Drawer page's drawers
//! collapse, expand, and resize by click, drag, and the Ctrl+D action, the command palette
//! opens with Ctrl+Shift+P, runs a command, and logs it, the Tool Palette page selects,
//! reflows, and drags its items, the Breadcrumb Bar page follows a clicked segment, and the
//! Canvas View page selects, moves, zooms, and follows its check boxes, and the Property Grid
//! page toggles a check box and logs the change, the Log View page appends, clears, and
//! reports lines, and the Rich Text View page reports clicked links and opens them on request.

use std::time::{Duration, Instant};

use pushrod::action::Shortcut;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_extra_widgets::accordion::Accordion;
use pushrod_extra_widgets::activity_list::{
    ActivityList, BUTTON_WIDTH, HEADER_HEIGHT, JobState, ROW_HEIGHT,
};
use pushrod_extra_widgets::breadcrumb_bar::{BreadcrumbBar, Crumb};
use pushrod_extra_widgets::calendar::Calendar;
use pushrod_extra_widgets::canvas_view::{CanvasGrid, CanvasView};
use pushrod_extra_widgets::character_picker::CharacterPicker;
use pushrod_extra_widgets::charts::{Chart, DonutChart};
use pushrod_extra_widgets::check_list::CheckList;
use pushrod_extra_widgets::color_picker::{ColorPicker, ColorWell};
use pushrod_extra_widgets::column_browser::ColumnBrowser;
use pushrod_extra_widgets::command_palette::CommandPalette;
use pushrod_extra_widgets::data_grid::DataGrid;
use pushrod_extra_widgets::date_picker::DatePicker;
use pushrod_extra_widgets::dial::{Dial, Gauge};
use pushrod_extra_widgets::diff_view::{DiffMode, DiffView};
use pushrod_extra_widgets::dock_layout::{DockArea, DockLayout, PanePlace};
use pushrod_extra_widgets::document_tabs::DocumentTabs;
use pushrod_extra_widgets::drag_value::DragValue;
use pushrod_extra_widgets::drawer::{Drawer, DrawerSide};
use pushrod_extra_widgets::dual_list::DualList;
use pushrod_extra_widgets::editable_list::EditableList;
use pushrod_extra_widgets::filter_field::FilterField;
use pushrod_extra_widgets::find_bar::FindBar;
use pushrod_extra_widgets::font_chooser::FontButton;
use pushrod_extra_widgets::help_view::HelpView;
use pushrod_extra_widgets::hex_view::{EditMode, HexView};
use pushrod_extra_widgets::icon_grid::IconGrid;
use pushrod_extra_widgets::image_viewer::{ImageViewer, ZoomMode};
use pushrod_extra_widgets::level_indicator::LevelIndicator;
use pushrod_extra_widgets::log_view::{LogLevel, LogView};
use pushrod_extra_widgets::menu_button::SplitButton;
use pushrod_extra_widgets::new_password::NewPassword;
use pushrod_extra_widgets::node_graph::{NodeGraph, PortSide, Wire};
use pushrod_extra_widgets::onscreen_keyboard::OnscreenKeyboard;
use pushrod_extra_widgets::pagination::Pagination;
use pushrod_extra_widgets::path_field::PathField;
use pushrod_extra_widgets::popover::Popover;
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_extra_widgets::range_slider::RangeSlider;
use pushrod_extra_widgets::rating::Rating;
use pushrod_extra_widgets::recent_files_menu::RecentFiles;
use pushrod_extra_widgets::record_navigator::RecordNavigator;
use pushrod_extra_widgets::rich_text_editor::RichTextEditor;
use pushrod_extra_widgets::rich_text_view::RichTextView;
use pushrod_extra_widgets::rule_editor::RuleEditor;
use pushrod_extra_widgets::scheduler::{ScheduleView, Scheduler};
use pushrod_extra_widgets::segmented_control::SegmentedControl;
use pushrod_extra_widgets::settings_dialog::SettingsDialog;
use pushrod_extra_widgets::shortcut_field::ShortcutField;
use pushrod_extra_widgets::shortcuts_editor::ShortcutsEditor;
use pushrod_extra_widgets::sidebar::Sidebar;
use pushrod_extra_widgets::sparkline::Sparkline;
use pushrod_extra_widgets::stepper::Stepper;
use pushrod_extra_widgets::terminal_view::{CursorStyle, TerminalView};
use pushrod_extra_widgets::time_field::TimeField;
use pushrod_extra_widgets::timeline::Timeline;
use pushrod_extra_widgets::toasts::ToastHost;
use pushrod_extra_widgets::token_field::TokenField;
use pushrod_extra_widgets::tool_palette::{ToolLayout, ToolMode, ToolPalette};
use pushrod_extra_widgets::tree_view::TreeView;
use pushrod_extra_widgets::waveform::Waveform;
use pushrod_extra_widgets::wizard::Wizard;
use pushrod_showcase::page::Group;
use pushrod_showcase::registry::Registry;
use pushrod_showcase::shell::{ShowcaseState, rebuild_list};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::container::ScrollBars;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::table_view::{TableModel, TableView, VecTable};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::TextArea;
use pushrod_widgets::text_field::TextField;

/// The test window's size: tall enough that both popovers open below their buttons.
const WINDOW: (u32, u32) = (1180, 1440);

/// Builds the extra showcase and lets it open its first page.
fn start() -> (Engine<ShowcaseState>, ShowcaseState) {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
    let mut state = pushrod_extra_showcase::build(&mut engine, None);

    engine.run_idle(&mut state);
    settle(&mut engine, &mut state);
    (engine, state)
}

/// Builds the extra showcase and opens a page by clicking its button in the page list.
fn start_on(name: &str) -> (Engine<ShowcaseState>, ShowcaseState) {
    let (mut engine, mut state) = start();
    let index = state.registry.find(name).unwrap();
    let button = |state: &ShowcaseState| {
        state
            .buttons
            .iter()
            .copied()
            .find(|(_, i)| *i == index)
            .map(|(button, _)| button)
            .unwrap()
    };

    // A page far down the list is below the window: search for it, as the user would.
    if center(&mut engine, button(&state)).y >= WINDOW.1 as i32 {
        rebuild_list(engine.widgets(), &mut state, name);
        settle(&mut engine, &mut state);
    }

    let button = button(&state);

    click(&mut engine, &mut state, button);
    (engine, state)
}

/// Draws a few frames and delivers what they queued, as `Engine::run` does.
fn settle(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState) {
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Runs every animation to its end, whatever time the frames so far took, so a later click
/// finds each widget where it settles instead of mid-slide on a slow machine.
fn finish_animations(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState) {
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));
    let later = Instant::now() + Duration::from_secs(5);

    engine.advance(later, state);
    engine.widgets().draw_loop(&mut backend);
    engine.advance(later, state);
    engine.widgets().draw_loop(&mut backend);
}

/// Returns the center of a widget, in window coordinates.
fn center(engine: &mut Engine<ShowcaseState>, id: WidgetId) -> Point {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// Clicks the left button at a window position, then settles.
fn click_at(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, position: Point) {
    engine.dispatch(InputEvent::MouseMove { position }, state);

    for event in [
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, state);
    }

    settle(engine, state);
}

/// Clicks the middle of a widget.
fn click(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, id: WidgetId) {
    let position = center(engine, id);

    click_at(engine, state, position);
}

/// The Popover page's widgets.
struct PopoverPage {
    /// The ▼ buttons, top first.
    anchors: Vec<WidgetId>,
    /// The popovers, top first.
    popovers: Vec<WidgetId>,
    /// The modal check box.
    modal: WidgetId,
    /// The status line.
    status: WidgetId,
}

/// Finds the Popover page's widgets.
fn popover_page(engine: &mut Engine<ShowcaseState>, state: &ShowcaseState) -> PopoverPage {
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let cache = engine.widgets();
    let anchors = children
        .iter()
        .copied()
        .filter(|&id| cache.get_as::<GlyphButton>(id).is_some())
        .collect();
    let popovers = children
        .iter()
        .copied()
        .filter(|&id| cache.get_as::<Popover>(id).is_some())
        .collect();
    let modal = children
        .iter()
        .copied()
        .find(|&id| cache.get_as::<CheckBox>(id).is_some())
        .unwrap();
    let status = children
        .iter()
        .copied()
        .rev()
        .find(|&id| cache.get_as::<Text>(id).is_some())
        .unwrap();

    PopoverPage {
        anchors,
        popovers,
        modal,
        status,
    }
}

/// Returns whether a popover is open.
fn is_open(engine: &mut Engine<ShowcaseState>, popover: WidgetId) -> bool {
    engine
        .widgets()
        .get_as::<Popover>(popover)
        .unwrap()
        .is_open()
}

/// Returns the text of a `Text` widget.
fn text(engine: &mut Engine<ShowcaseState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

/// Returns the event log's lines.
fn log(state: &ShowcaseState) -> Vec<String> {
    state.log.entries.iter().map(|entry| entry.text()).collect()
}

/// Returns the Done button inside a popover.
fn done_in(engine: &mut Engine<ShowcaseState>, popover: WidgetId) -> WidgetId {
    let content = engine
        .widgets()
        .get_as::<Popover>(popover)
        .and_then(Popover::content)
        .unwrap();
    let children = engine.widgets().children_of(content).to_vec();

    children
        .into_iter()
        .find(|&id| engine.widgets().get_as::<Button>(id).is_some())
        .unwrap()
}

#[test]
fn every_extra_widget_has_a_page() {
    let mut widgets = WidgetRegistry::new();
    let mut pages = Registry::new();

    pushrod_extra_widgets::register(&mut widgets);
    pushrod_extra_showcase::pages::register_all(&mut pages);

    assert!(pages.missing_pages(&widgets.names()).is_empty());
}

#[test]
fn showcase_pages_registers_the_same_pages_as_register_all() {
    let mut all = Registry::new();
    let mut listed = Registry::new();

    pushrod_extra_showcase::pages::register_all(&mut all);
    pushrod_extra_showcase::showcase_pages(&mut listed);

    assert_eq!(listed.len(), all.len());
    assert!(!listed.is_empty());
    assert_eq!(listed.matching(Group::Extra, "").len(), listed.len());
}

#[test]
fn every_page_is_in_the_extra_group_and_carries_source() {
    let mut pages = Registry::new();

    pushrod_extra_showcase::pages::register_all(&mut pages);

    assert!(!pages.is_empty());

    for index in 0..pages.len() {
        let page = pages.get(index).unwrap();

        assert_eq!(page.group(), Group::Extra, "{}", page.name());
        assert!(
            page.source().contains("fn build"),
            "{} has no source",
            page.name()
        );
    }
}

#[test]
fn the_shell_opens_on_the_first_page_and_the_list_opens_the_popover_page() {
    let (mut engine, state) = start();

    assert!(state.page_root.is_some());
    assert_eq!(text(&mut engine, state.shell.title), "Canvas View");

    let (mut engine, state) = start_on("Popover");

    assert_eq!(text(&mut engine, state.shell.title), "Popover");

    let page = popover_page(&mut engine, &state);

    assert_eq!(page.anchors.len(), 2);
    assert_eq!(page.popovers.len(), 2);
}

#[test]
fn the_arrow_button_opens_the_popover_and_done_closes_it() {
    let (mut engine, mut state) = start_on("Popover");
    let page = popover_page(&mut engine, &state);

    click(&mut engine, &mut state, page.anchors[0]);

    assert!(is_open(&mut engine, page.popovers[0]));
    assert!(text(&mut engine, page.status).contains("opened Below"));
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("PopoverOpened"))
    );

    let done = done_in(&mut engine, page.popovers[0]);

    click(&mut engine, &mut state, done);

    assert!(!is_open(&mut engine, page.popovers[0]));
    assert!(text(&mut engine, page.status).contains("Programmatic"));
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("PopoverClosed") && line.contains("Programmatic"))
    );
    assert_eq!(engine.widgets().focused(), Some(page.anchors[0]));
}

#[test]
fn the_arrow_button_toggles_and_a_click_outside_closes() {
    let (mut engine, mut state) = start_on("Popover");
    let page = popover_page(&mut engine, &state);

    click(&mut engine, &mut state, page.anchors[0]);
    click(&mut engine, &mut state, page.anchors[0]);

    assert!(!is_open(&mut engine, page.popovers[0]));

    click(&mut engine, &mut state, page.anchors[0]);
    // The status line, far from the popover.
    click(&mut engine, &mut state, page.status);

    assert!(!is_open(&mut engine, page.popovers[0]));
    assert!(text(&mut engine, page.status).contains("Outside"));
}

#[test]
fn escape_closes_the_popover() {
    let (mut engine, mut state) = start_on("Popover");
    let page = popover_page(&mut engine, &state);

    click(&mut engine, &mut state, page.anchors[1]);
    assert!(is_open(&mut engine, page.popovers[1]));

    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Escape,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert!(!is_open(&mut engine, page.popovers[1]));
    assert!(text(&mut engine, page.status).contains("Escape"));
}

#[test]
fn the_modal_check_box_makes_outside_clicks_do_nothing() {
    let (mut engine, mut state) = start_on("Popover");
    let page = popover_page(&mut engine, &state);

    click(&mut engine, &mut state, page.modal);

    assert!(
        page.popovers
            .iter()
            .all(|&p| engine.widgets().get_as::<Popover>(p).unwrap().is_modal())
    );

    click(&mut engine, &mut state, page.anchors[0]);
    click(&mut engine, &mut state, page.status);

    assert!(is_open(&mut engine, page.popovers[0]));
    assert!(engine.widgets().is_inert(page.modal));

    let done = done_in(&mut engine, page.popovers[0]);

    click(&mut engine, &mut state, done);

    assert!(!is_open(&mut engine, page.popovers[0]));
    assert!(!engine.widgets().is_inert(page.modal));
}

/// Returns the drawers on the Drawer page: left, right, then bottom.
fn drawers(engine: &mut Engine<ShowcaseState>, state: &ShowcaseState) -> Vec<WidgetId> {
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();

    children
        .into_iter()
        .filter(|&id| engine.widgets().get_as::<Drawer>(id).is_some())
        .collect()
}

/// Returns whether a drawer is collapsed.
fn is_collapsed(engine: &mut Engine<ShowcaseState>, drawer: WidgetId) -> bool {
    engine
        .widgets()
        .get_as::<Drawer>(drawer)
        .unwrap()
        .is_collapsed()
}

#[test]
fn the_drawer_page_shows_a_drawer_on_each_side() {
    let (mut engine, state) = start_on("Drawer");
    let found = drawers(&mut engine, &state);
    let sides: Vec<DrawerSide> = found
        .iter()
        .map(|&id| engine.widgets().get_as::<Drawer>(id).unwrap().side())
        .collect();

    assert_eq!(
        sides,
        vec![DrawerSide::Left, DrawerSide::Right, DrawerSide::Bottom]
    );
}

#[test]
fn the_drawer_arrow_collapses_and_expands_and_logs_it() {
    let (mut engine, mut state) = start_on("Drawer");
    let project = drawers(&mut engine, &state)[0];
    let toggle = engine
        .widgets()
        .get_as::<Drawer>(project)
        .and_then(Drawer::toggle_button)
        .unwrap();

    click(&mut engine, &mut state, toggle);
    finish_animations(&mut engine, &mut state);
    assert!(is_collapsed(&mut engine, project));
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("DrawerCollapsed"))
    );

    click(&mut engine, &mut state, toggle);
    finish_animations(&mut engine, &mut state);
    assert!(!is_collapsed(&mut engine, project));
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("DrawerExpanded"))
    );
}

#[test]
fn dragging_the_project_divider_resizes_the_drawer_and_logs_it() {
    let (mut engine, mut state) = start_on("Drawer");
    let project = drawers(&mut engine, &state)[0];
    let divider = engine
        .widgets()
        .get_as::<Drawer>(project)
        .and_then(Drawer::divider)
        .unwrap();
    let from = center(&mut engine, divider);
    let to = point(from.x + 30, from.y);

    engine.dispatch(InputEvent::MouseMove { position: from }, &mut state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    engine.dispatch(InputEvent::MouseMove { position: to }, &mut state);
    engine.dispatch(
        InputEvent::MouseUp {
            position: to,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    let width = engine
        .widgets()
        .get_as::<Drawer>(project)
        .unwrap()
        .get_width();

    assert_eq!(width, 180);
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("DrawerResized") && line.contains("width: 180"))
    );
}

#[test]
fn ctrl_d_toggles_every_drawer_on_the_page() {
    let (mut engine, mut state) = start_on("Drawer");
    let found = drawers(&mut engine, &state);

    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Char('d'),
            modifiers: Modifiers::CTRL,
            repeat: false,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    for &drawer in &found {
        assert!(is_collapsed(&mut engine, drawer));
    }
}

/// Returns the window's command palette.
fn palette(engine: &mut Engine<ShowcaseState>) -> WidgetId {
    let children = engine.widgets().children_of(ROOT_WIDGET_ID).to_vec();

    children
        .into_iter()
        .find(|&id| engine.widgets().get_as::<CommandPalette>(id).is_some())
        .unwrap()
}

/// Presses a key with modifiers and lets the frame settle.
fn key(
    engine: &mut Engine<ShowcaseState>,
    state: &mut ShowcaseState,
    key: Key,
    modifiers: Modifiers,
) {
    engine.dispatch(
        InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        },
        state,
    );
    settle(engine, state);
}

/// Returns the modifier the platform's shortcuts use: Cmd on macOS, Ctrl elsewhere.
///
/// # Returns
///
/// The modifier to hold with a key.
fn command() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::GUI
    } else {
        Modifiers::CTRL
    }
}

#[test]
fn ctrl_shift_p_opens_the_palette_and_return_runs_a_command() {
    let (mut engine, mut state) = start_on("Command Palette");
    let id = palette(&mut engine);
    let shift = Modifiers::CTRL | Modifiers::SHIFT;

    key(&mut engine, &mut state, Key::Char('p'), shift);
    // The six sample commands, the showcase's "Toggle drawers", the Undo and Redo actions the
    // Showcase shell adds, the toasts' own Undo, "Go to Notification", and "Notify in 5 s", and
    // the find bars' Find and Replace.
    assert!(engine.widgets().is_popup_open(id));
    assert_eq!(
        engine
            .widgets()
            .get_as::<CommandPalette>(id)
            .unwrap()
            .rows()
            .len(),
        14
    );

    engine.dispatch(InputEvent::Text("sa".into()), &mut state);
    settle(&mut engine, &mut state);
    key(&mut engine, &mut state, Key::Down, Modifiers::empty());
    key(&mut engine, &mut state, Key::Return, Modifiers::empty());

    assert!(!engine.widgets().is_popup_open(id));
    assert!(log(&state).iter().any(|line| line.contains("CommandRun")));
    assert!(log(&state).iter().any(|line| line.contains("Save As")));

    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let status = children
        .into_iter()
        .rev()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();

    assert_eq!(text(&mut engine, status), "Ran \"Save As…\".");
}

#[test]
fn escape_closes_the_palette_and_logs_it() {
    let (mut engine, mut state) = start_on("Drawer");
    let id = palette(&mut engine);

    key(
        &mut engine,
        &mut state,
        Key::Char('p'),
        Modifiers::CTRL | Modifiers::SHIFT,
    );
    key(&mut engine, &mut state, Key::Escape, Modifiers::empty());

    assert!(!engine.widgets().is_popup_open(id));
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("PaletteClosed"))
    );
}

#[test]
fn clicking_a_segment_on_the_breadcrumb_page_cuts_the_path_and_logs_it() {
    let (mut engine, mut state) = start_on("Breadcrumb Bar");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let bar = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<BreadcrumbBar>(id).is_some())
        .unwrap();
    let segment = engine
        .widgets()
        .get_as::<BreadcrumbBar>(bar)
        .unwrap()
        .layout()
        .rect_of(Crumb::Segment(1))
        .unwrap();
    let origin = engine.widgets().absolute_origin(bar);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + segment.x + 8, origin.y + segment.y + 8),
    );

    let path = engine.widgets().get_as::<BreadcrumbBar>(bar).unwrap();

    assert_eq!(path.get_segments(), ["ContactDialog", "Column"]);
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("SegmentActivated") && line.contains("index: 1"))
    );
}

/// Returns the palettes on the Tool Palette page: the tool box, the "Shapes" grid, and the
/// widget palette.
fn tool_palettes(engine: &mut Engine<ShowcaseState>, state: &ShowcaseState) -> Vec<WidgetId> {
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();

    children
        .into_iter()
        .filter(|&id| engine.widgets().get_as::<ToolPalette>(id).is_some())
        .collect()
}

/// Returns the window position of the center of a palette's item.
fn item_center(engine: &mut Engine<ShowcaseState>, palette: WidgetId, index: usize) -> Point {
    let origin = engine.widgets().absolute_origin(palette);
    let rect = engine
        .widgets()
        .get_as::<ToolPalette>(palette)
        .and_then(|p| p.item_rect(index))
        .unwrap();

    point(
        origin.x + rect.x + rect.w as i32 / 2,
        origin.y + rect.y + rect.h as i32 / 2,
    )
}

/// Returns the Tool Palette page's status line: its last text.
fn tool_status(engine: &mut Engine<ShowcaseState>, state: &ShowcaseState) -> String {
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let status = children
        .into_iter()
        .rev()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();

    text(engine, status)
}

#[test]
fn the_tool_palette_page_shows_the_three_modes() {
    let (mut engine, state) = start_on("Tool Palette");
    let modes: Vec<(ToolMode, ToolLayout)> = tool_palettes(&mut engine, &state)
        .into_iter()
        .map(|id| {
            let palette = engine.widgets().get_as::<ToolPalette>(id).unwrap();

            (palette.get_mode(), palette.get_layout())
        })
        .collect();

    assert_eq!(
        modes,
        vec![
            (ToolMode::Select, ToolLayout::Grid { columns: 2 }),
            (ToolMode::Click, ToolLayout::Grid { columns: 2 }),
            (ToolMode::Drag, ToolLayout::List),
        ]
    );
}

#[test]
fn clicking_a_tool_selects_it_and_logs_it() {
    let (mut engine, mut state) = start_on("Tool Palette");
    let tools = tool_palettes(&mut engine, &state)[0];
    let rectangle = item_center(&mut engine, tools, 3);

    click_at(&mut engine, &mut state, rectangle);

    let selected = engine
        .widgets()
        .get_as::<ToolPalette>(tools)
        .unwrap()
        .selected();

    assert_eq!(selected, Some(3));
    assert_eq!(tool_status(&mut engine, &state), "Selected Rectangle.");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ToolSelectionChanged") && line.contains("index: 3"))
    );
}

#[test]
fn the_wider_check_box_reflows_the_shapes_grid() {
    let (mut engine, mut state) = start_on("Tool Palette");
    let shapes = tool_palettes(&mut engine, &state)[1];
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let wider = children
        .into_iter()
        .find(|&id| engine.widgets().get_as::<CheckBox>(id).is_some())
        .unwrap();

    let columns = |engine: &mut Engine<ShowcaseState>| {
        engine
            .widgets()
            .get_as::<ToolPalette>(shapes)
            .unwrap()
            .columns()
    };

    assert_eq!(columns(&mut engine), 2);
    click(&mut engine, &mut state, wider);
    assert_eq!(columns(&mut engine), 4);
}

#[test]
fn text_fields_and_check_boxes_off_the_page_leave_the_shapes_grid_alone() {
    let (mut engine, mut state) = start_on("Tool Palette");
    let shapes = tool_palettes(&mut engine, &state)[1];
    let field = engine.add_widget(TextField::new().at(0, 0).size(100, 24));
    let check = engine.add_widget(CheckBox::new("Other").at(0, 30).size(100, 20));

    engine.widgets().set_focus(field);
    engine.dispatch(InputEvent::Text("zzz".into()), &mut state);
    settle(&mut engine, &mut state);
    click(&mut engine, &mut state, check);

    assert_eq!(
        engine.widgets().get_as::<TextField>(field).unwrap().text(),
        "zzz"
    );
    assert!(
        engine
            .widgets()
            .get_as::<CheckBox>(check)
            .unwrap()
            .is_checked()
    );

    let palette = engine.widgets().get_as::<ToolPalette>(shapes).unwrap();

    assert_eq!(palette.filter(), "");
    assert_eq!(palette.columns(), 2);
}

#[test]
fn dragging_a_widget_onto_the_form_drops_it() {
    let (mut engine, mut state) = start_on("Tool Palette");
    let widgets = tool_palettes(&mut engine, &state)[2];
    let from = item_center(&mut engine, widgets, 1);
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let form = children
        .into_iter()
        .find(|&id| engine.widgets().get_as::<Panel>(id).is_some())
        .unwrap();
    let to = center(&mut engine, form);

    engine.dispatch(InputEvent::MouseMove { position: from }, &mut state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    for position in [point(from.x + 20, from.y), to] {
        engine.dispatch(InputEvent::MouseMove { position }, &mut state);
        settle(&mut engine, &mut state);
    }

    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ToolDragStarted") && line.contains("index: 1"))
    );

    engine.dispatch(
        InputEvent::MouseUp {
            position: to,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);
    assert_eq!(
        tool_status(&mut engine, &state),
        "Dropped a Button on the form."
    );
}

/// The Canvas View page's widgets.
struct CanvasPage {
    /// The canvas.
    canvas: WidgetId,
    /// The check boxes: Snap to grid, Line grid, Scroll bars, and Outline drag.
    options: Vec<WidgetId>,
    /// The Reset view button.
    reset: WidgetId,
}

/// Finds the Canvas View page's widgets.
fn canvas_page(engine: &mut Engine<ShowcaseState>, state: &ShowcaseState) -> CanvasPage {
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let cache = engine.widgets();

    CanvasPage {
        canvas: children
            .iter()
            .copied()
            .find(|&id| cache.get_as::<CanvasView>(id).is_some())
            .unwrap(),
        options: children
            .iter()
            .copied()
            .filter(|&id| cache.get_as::<CheckBox>(id).is_some())
            .collect(),
        reset: children
            .iter()
            .copied()
            .find(|&id| cache.get_as::<Button>(id).is_some())
            .unwrap(),
    }
}

/// Returns the canvas.
fn canvas_view(engine: &mut Engine<ShowcaseState>, canvas: WidgetId) -> &CanvasView {
    engine.widgets().get_as::<CanvasView>(canvas).unwrap()
}

/// Returns the window position of a content point of the canvas.
fn canvas_point(engine: &mut Engine<ShowcaseState>, canvas: WidgetId, x: i32, y: i32) -> Point {
    let origin = engine.widgets().absolute_origin(canvas);
    let at = canvas_view(engine, canvas).to_view(point(x, y));

    // The viewport starts inside the one-pixel border.
    point(origin.x + 1 + at.x, origin.y + 1 + at.y)
}

/// Presses the left button at one window position, moves to another, and releases it.
fn drag(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, from: Point, to: Point) {
    engine.dispatch(InputEvent::MouseMove { position: from }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    engine.dispatch(InputEvent::MouseMove { position: to }, state);
    engine.dispatch(
        InputEvent::MouseUp {
            position: to,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

#[test]
fn the_canvas_view_page_shows_the_mockup_s_graph() {
    let (mut engine, state) = start_on("Canvas View");
    let page = canvas_page(&mut engine, &state);
    let view = canvas_view(&mut engine, page.canvas);

    assert_eq!(
        view.len(),
        pushrod_extra_showcase::pages::canvas_view::ITEMS.len()
    );
    assert_eq!(view.connectors().len(), 4);
    assert_eq!(view.get_grid(), CanvasGrid::Dots { spacing: 20 });
    assert!(view.snaps());
    assert_eq!(view.get_scroll_bars(), ScrollBars::Never);
    assert_eq!(page.options.len(), 4);
    assert_eq!(tool_status(&mut engine, &state), "Nothing selected.");
}

#[test]
fn clicking_and_banding_items_on_the_canvas_reports_the_selection() {
    let (mut engine, mut state) = start_on("Canvas View");
    let page = canvas_page(&mut engine, &state);
    let filter = canvas_point(&mut engine, page.canvas, 160, 30);

    click_at(&mut engine, &mut state, filter);

    assert_eq!(canvas_view(&mut engine, page.canvas).selection(), &[1]);
    assert_eq!(tool_status(&mut engine, &state), "Selected Filter.");

    // A rubber band around Filter and Sort, as in the mockup.
    let from = canvas_point(&mut engine, page.canvas, 140, 10);
    let to = canvas_point(&mut engine, page.canvas, 240, 130);

    drag(&mut engine, &mut state, from, to);

    assert_eq!(tool_status(&mut engine, &state), "Selected Filter, Sort.");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("SelectionChanged"))
    );
}

#[test]
fn dragging_an_item_on_the_canvas_snaps_it_and_logs_the_move() {
    let (mut engine, mut state) = start_on("Canvas View");
    let page = canvas_page(&mut engine, &state);
    let from = canvas_point(&mut engine, page.canvas, 160, 30);
    let to = point(from.x + 33, from.y + 3);

    drag(&mut engine, &mut state, from, to);

    let filter = canvas_view(&mut engine, page.canvas)
        .item_bounds(1)
        .unwrap();

    assert_eq!((filter.x, filter.y), (180, 20));
    assert_eq!(
        tool_status(&mut engine, &state),
        "Moved 1 item(s) by 30, 0."
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ItemsMoved") && line.contains("delta: 30, 0"))
    );
}

#[test]
fn the_run_button_on_the_canvas_is_selected_not_clicked() {
    let (mut engine, mut state) = start_on("Canvas View");
    let page = canvas_page(&mut engine, &state);
    let run = canvas_point(&mut engine, page.canvas, 300, 140);

    click_at(&mut engine, &mut state, run);

    assert_eq!(tool_status(&mut engine, &state), "Selected Run.");
    assert!(!log(&state).iter().any(|line| line.contains("Clicked")));
}

#[test]
fn the_canvas_check_boxes_change_the_canvas() {
    let (mut engine, mut state) = start_on("Canvas View");
    let page = canvas_page(&mut engine, &state);

    for &option in &page.options {
        click(&mut engine, &mut state, option);
    }

    let view = canvas_view(&mut engine, page.canvas);

    assert!(!view.snaps());
    assert_eq!(view.get_grid(), CanvasGrid::Lines { spacing: 20 });
    assert_eq!(view.get_scroll_bars(), ScrollBars::Auto);
    assert_eq!(
        view.drawing_mode(),
        Some(pushrod::drawing_mode::DrawingMode::Outline)
    );
}

#[test]
fn ctrl_wheel_zooms_the_canvas_and_reset_view_puts_it_back() {
    let (mut engine, mut state) = start_on("Canvas View");
    let page = canvas_page(&mut engine, &state);
    let over = canvas_point(&mut engine, page.canvas, 100, 50);

    engine.dispatch(InputEvent::MouseMove { position: over }, &mut state);
    engine.dispatch(InputEvent::ModifiersChanged(Modifiers::CTRL), &mut state);
    engine.dispatch(InputEvent::wheel(point(0, 1)), &mut state);
    engine.dispatch(InputEvent::ModifiersChanged(Modifiers::empty()), &mut state);
    settle(&mut engine, &mut state);

    assert_eq!(canvas_view(&mut engine, page.canvas).get_zoom(), 1.25);
    assert_eq!(
        tool_status(&mut engine, &state),
        "Zoom 1.25, offset 25, 13."
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ViewChanged") && line.contains("zoom: 1.25"))
    );

    click(&mut engine, &mut state, page.reset);

    let view = canvas_view(&mut engine, page.canvas);

    assert_eq!(view.get_zoom(), 1.0);
    assert_eq!(view.offset(), point(0, 0));
}

#[test]
fn toggling_a_check_box_on_the_property_grid_page_logs_the_change() {
    let (mut engine, mut state) = start_on("Property Grid");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let grid = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<PropertyGrid>(id).is_some())
        .unwrap();
    let cell = engine
        .widgets()
        .get_as::<PropertyGrid>(grid)
        .unwrap()
        .value_rect("Disabled")
        .unwrap();
    let origin = engine.widgets().absolute_origin(grid);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + cell.x + 10, origin.y + cell.y + 10),
    );

    let value = engine
        .widgets()
        .get_as::<PropertyGrid>(grid)
        .unwrap()
        .value("Disabled")
        .cloned();

    assert_eq!(value, Some(pushrod::registry::PropertyValue::Bool(true)));
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("PropertyChanged") && line.contains("name: Disabled"))
    );
}

#[test]
fn a_value_the_property_grid_page_refuses_is_logged() {
    let (mut engine, mut state) = start_on("Property Grid");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let grid = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<PropertyGrid>(id).is_some())
        .unwrap();
    let shown = engine.widgets().get_as::<PropertyGrid>(grid).unwrap();
    let cell = shown.value_rect("Tab order").unwrap();
    let editor = shown.editor().unwrap();
    let origin = engine.widgets().absolute_origin(grid);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + cell.x + 10, origin.y + cell.y + 10),
    );
    engine
        .widgets()
        .get_as_mut::<TextField>(editor)
        .unwrap()
        .set_text("many");
    key(&mut engine, &mut state, Key::Return, Modifiers::empty());
    settle(&mut engine, &mut state);

    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("PropertyRefused") && line.contains("text: many"))
    );
}

#[test]
fn dragging_a_number_on_the_drag_value_page_changes_it_and_logs_it() {
    let (mut engine, mut state) = start_on("Drag Value");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let x = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<DragValue>(id).is_some())
        .unwrap();
    let origin = engine.widgets().absolute_origin(x);
    let start = point(origin.x + 40, origin.y + 12);

    engine.dispatch(InputEvent::MouseMove { position: start }, &mut state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: start,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );

    let end = point(start.x + 17, start.y);

    engine.dispatch(InputEvent::MouseMove { position: end }, &mut state);
    engine.dispatch(
        InputEvent::MouseUp {
            position: end,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert_eq!(
        engine.widgets().get_as::<DragValue>(x).unwrap().get_value(),
        137.0
    );

    let status = children
        .into_iter()
        .rev()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();

    assert_eq!(text(&mut engine, status), "Finished at 137");
    assert!(log(&state).iter().any(|line| line.contains("ValueChanged")));
}

#[test]
fn the_log_view_page_appends_lines_and_clears_them() {
    let (mut engine, mut state) = start_on("Log View");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let view = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<LogView>(id).is_some())
        .unwrap();
    let button = |engine: &mut Engine<ShowcaseState>, name: &str| {
        children
            .iter()
            .copied()
            .find(|&id| {
                engine
                    .widgets()
                    .get_as::<Button>(id)
                    .is_some_and(|b| b.get_text() == name)
            })
            .unwrap()
    };
    let lines = |engine: &mut Engine<ShowcaseState>| {
        engine.widgets().get_as::<LogView>(view).unwrap().len()
    };

    assert_eq!(lines(&mut engine), 5);

    let error = button(&mut engine, "Error");

    click(&mut engine, &mut state, error);
    assert_eq!(lines(&mut engine), 6);
    assert_eq!(
        engine
            .widgets()
            .get_as::<LogView>(view)
            .unwrap()
            .get_line(5)
            .map(|(_, level)| level),
        Some(LogLevel::Error)
    );

    let burst = button(&mut engine, "100,000 lines");

    click(&mut engine, &mut state, burst);
    assert_eq!(lines(&mut engine), 5_000);

    let clear = button(&mut engine, "Clear");

    click(&mut engine, &mut state, clear);
    assert_eq!(lines(&mut engine), 0);
}

#[test]
fn double_clicking_a_log_line_reports_it_in_the_event_log() {
    let (mut engine, mut state) = start_on("Log View");
    let root = state.page_root.unwrap();
    let view = engine
        .widgets()
        .children_of(root)
        .to_vec()
        .into_iter()
        .find(|&id| engine.widgets().get_as::<LogView>(id).is_some())
        .unwrap();
    let origin = engine.widgets().absolute_origin(view);
    let position = point(origin.x + 100, origin.y + 1 + 30);

    engine.dispatch(InputEvent::MouseMove { position }, &mut state);

    for event in [
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 2,
        },
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 2,
        },
    ] {
        engine.dispatch(event, &mut state);
    }

    settle(&mut engine, &mut state);

    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("LineActivated") && line.contains("line: 1"))
    );
}

#[test]
fn clicking_a_rich_text_link_reports_it_and_opens_it_only_when_asked() {
    let (mut engine, mut state) = start_on("Rich Text View");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let view = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<RichTextView>(id).is_some())
        .unwrap();
    let open = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<CheckBox>(id).is_some())
        .unwrap();
    let origin = engine.widgets().absolute_origin(view);
    let link = {
        let shown = engine.widgets().get_as::<RichTextView>(view).unwrap();
        let extent = shown.get_size();

        (0..extent.h as i32)
            .flat_map(|y| (0..extent.w as i32).map(move |x| point(x, y)))
            .find(|&at| shown.link_at(at).is_some())
            .unwrap()
    };
    let position = point(origin.x + link.x + 2, origin.y + link.y + 2);

    click_at(&mut engine, &mut state, position);

    assert!(log(&state).iter().any(|line| {
        line.contains("LinkActivated") && line.contains("url: https://example.com/upgrade")
    }));
    assert_eq!(engine.widgets().take_open_url(), None);

    click(&mut engine, &mut state, open);
    click_at(&mut engine, &mut state, position);

    assert_eq!(
        engine.widgets().take_open_url().as_deref(),
        Some("https://example.com/upgrade")
    );
}

#[test]
fn a_bind_button_on_the_property_grid_page_is_logged() {
    let (mut engine, mut state) = start_on("Property Grid");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let grid = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<PropertyGrid>(id).is_some())
        .unwrap();
    let shown = engine.widgets().get_as::<PropertyGrid>(grid).unwrap();

    assert!(shown.is_linked("Text"));

    let button = shown.bind_rect("Disabled").unwrap();
    let origin = engine.widgets().absolute_origin(grid);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + button.x + 8, origin.y + button.y + 10),
    );

    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("PropertyBindRequested") && line.contains("name: Disabled"))
    );
}

#[test]
fn the_menu_button_page_reports_the_menu_and_the_item_chosen() {
    let (mut engine, mut state) = start_on("Menu Button");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let split = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<SplitButton>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let origin = engine.widgets().absolute_origin(split);

    // The label part.
    click_at(&mut engine, &mut state, point(origin.x + 20, origin.y + 13));
    assert_eq!(
        text(&mut engine, status),
        "Clicked: the default action, Save."
    );

    // The arrow part, then the second item.
    click_at(&mut engine, &mut state, point(origin.x + 62, origin.y + 13));

    let menu = engine
        .widgets()
        .get_as::<SplitButton>(split)
        .and_then(SplitButton::menu)
        .unwrap();

    assert!(engine.widgets().is_popup_open(menu));
    assert!(log(&state).iter().any(|line| line.contains("MenuOpened")));

    let item = engine.widgets().get_as::<Menu>(menu).unwrap().items()[1];

    click(&mut engine, &mut state, item);
    assert_eq!(text(&mut engine, status), "Chosen: Save As…");
}

#[test]
fn the_segmented_control_page_reports_what_is_on() {
    let (mut engine, mut state) = start_on("Segmented Control");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let controls: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<SegmentedControl>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    // "Month" on the view switch.
    let days = engine.widgets().absolute_origin(controls[0]);

    click_at(&mut engine, &mut state, point(days.x + 170, days.y + 13));
    assert_eq!(text(&mut engine, status), "On: Month");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("SegmentSelected") && line.contains("index: 2"))
    );

    // "I" on the style toggles.
    let styles = engine.widgets().absolute_origin(controls[1]);

    click_at(&mut engine, &mut state, point(styles.x + 59, styles.y + 13));
    assert_eq!(text(&mut engine, status), "On: B, I, U");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("SegmentToggled") && line.contains("on: true"))
    );
}

#[test]
fn the_stepper_page_steps_its_buddy_field() {
    let (mut engine, mut state) = start_on("Stepper");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let stepper = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<Stepper>(id).is_some())
        .unwrap();
    let field = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<TextField>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let up = engine.widgets().part(stepper, "up").unwrap();
    let at = center(&mut engine, up);

    click_at(&mut engine, &mut state, at);

    assert_eq!(
        engine.widgets().get_as::<TextField>(field).unwrap().text(),
        "5"
    );
    assert_eq!(text(&mut engine, status), "Stepped to 5");
    assert!(log(&state).iter().any(|line| line.contains("ValueChanged")));
}

#[test]
fn the_dial_page_turns_a_dial_and_reports_it() {
    let (mut engine, mut state) = start_on("Dial");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let dials: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Dial>(id).is_some())
        .collect();
    let status = *children.last().unwrap();
    let at = center(&mut engine, dials[0]);

    // A click gives the dial the keyboard; an arrow key then turns it.
    click_at(&mut engine, &mut state, at);
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Up,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    engine.advance(Instant::now(), &mut state);

    assert_eq!(dials.len(), 3);
    assert_eq!(
        engine
            .widgets()
            .get_as::<Dial>(dials[0])
            .unwrap()
            .get_value(),
        31.0
    );
    assert_eq!(text(&mut engine, status), "Turned to 31");
    assert!(log(&state).iter().any(|line| line.contains("ValueChanged")));
}

#[test]
fn the_gauge_page_shows_the_dials_value_on_its_gauge() {
    let (mut engine, mut state) = start_on("Gauge");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let gauges: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Gauge>(id).is_some())
        .collect();
    let dial = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<Dial>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let at = center(&mut engine, dial);

    // A click gives the dial the keyboard; an arrow key then turns it.
    click_at(&mut engine, &mut state, at);
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Up,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    engine.advance(Instant::now(), &mut state);

    assert_eq!(gauges.len(), 3);
    assert_eq!(
        engine
            .widgets()
            .get_as::<Gauge>(gauges[0])
            .unwrap()
            .get_value(),
        46.0
    );
    assert_eq!(text(&mut engine, status), "Speed: 46 km/h.");
}

#[test]
fn the_level_indicator_page_sets_the_editable_one_and_reports_it() {
    let (mut engine, mut state) = start_on("Level Indicator");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let editable: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| {
            engine
                .widgets()
                .get_as::<LevelIndicator>(id)
                .is_some_and(LevelIndicator::is_editable)
        })
        .collect();
    let status = *children.last().unwrap();
    let at = center(&mut engine, editable[0]);

    // A click on the bar, which is above the widget's center, fills up to the segment there.
    click_at(&mut engine, &mut state, point(at.x, at.y - 10));

    assert_eq!(editable.len(), 1);
    assert_eq!(
        engine
            .widgets()
            .get_as::<LevelIndicator>(editable[0])
            .unwrap()
            .get_value(),
        3.0
    );
    // It was 3 of 5 already, so an arrow key is what changes it.
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Right,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    engine.advance(Instant::now(), &mut state);

    assert_eq!(text(&mut engine, status), "Set to 4");
    assert!(log(&state).iter().any(|line| line.contains("ValueChanged")));
}

#[test]
fn the_range_slider_page_moves_a_thumb_and_reports_it() {
    let (mut engine, mut state) = start_on("Range Slider");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let sliders: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<RangeSlider>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(sliders.len(), 4);
    assert!(engine.widgets().set_focus(sliders[0]));
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Right,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );
    engine.advance(Instant::now(), &mut state);

    assert_eq!(text(&mut engine, status), "Set to 21 to 70");
    assert!(log(&state).iter().any(|line| line.contains("RangeChanged")));
}

#[test]
fn the_calendar_page_chooses_a_day_changes_the_month_and_reports_it() {
    let (mut engine, mut state) = start_on("Calendar");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let calendars: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Calendar>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(calendars.len(), 4);
    assert!(engine.widgets().set_focus(calendars[0]));

    for (key, shown) in [
        (Key::Right, "Chose 2026-11-25"),
        (Key::PageDown, "Chose 2026-12-25"),
    ] {
        engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut state,
        );
        engine.advance(Instant::now(), &mut state);

        assert_eq!(text(&mut engine, status), shown);
    }

    assert!(log(&state).iter().any(|line| line.contains("DateSelected")));
    assert!(log(&state).iter().any(|line| line.contains("MonthChanged")));
}

#[test]
fn the_date_picker_page_steps_a_date_and_reports_it() {
    let (mut engine, mut state) = start_on("Date Picker");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let pickers: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<DatePicker>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(pickers.len(), 3);

    // The first picker's field: the caret is at its end, on the year.
    engine.advance(Instant::now(), &mut state);

    let field = engine.widgets().part(pickers[0], "field").unwrap();

    assert!(engine.widgets().set_focus(field));
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Up,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );

    for _ in 0..3 {
        engine
            .widgets()
            .draw_loop(&mut HeadlessBackend::new(size(1024, 700)));
        engine.advance(Instant::now(), &mut state);
    }

    assert_eq!(text(&mut engine, status), "Date set to 2027-11-24");
    assert!(log(&state).iter().any(|line| line.contains("DateChanged")));
}

#[test]
fn the_time_field_page_steps_a_time_and_reports_it() {
    let (mut engine, mut state) = start_on("Time Field");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let start = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<TimeField>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();

    engine.advance(Instant::now(), &mut state);
    assert!(engine.widgets().set_focus(start));
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Up,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut state,
    );

    for _ in 0..3 {
        engine
            .widgets()
            .draw_loop(&mut HeadlessBackend::new(size(1024, 700)));
        engine.advance(Instant::now(), &mut state);
    }

    assert_eq!(text(&mut engine, status), "Set to 10:30");
    assert!(log(&state).iter().any(|line| line.contains("ValueChanged")));
}

#[test]
fn the_color_picker_page_changes_a_well_from_its_popover_and_reports_it() {
    let (mut engine, mut state) = start_on("Color Picker");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let fill = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<ColorWell>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let picker = engine
        .widgets()
        .get_as::<ColorWell>(fill)
        .and_then(ColorWell::picker)
        .unwrap();
    let swatches = engine.widgets().part(picker, "swatches").unwrap();

    // The well, then blue: the fourth swatch of the second row.
    for (target, at) in [(fill, point(20, 14)), (swatches, point(105, 45))] {
        let origin = engine.widgets().absolute_origin(target);
        let position = point(origin.x + at.x, origin.y + at.y);

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            engine.dispatch(event, &mut state);
        }

        for _ in 0..4 {
            engine
                .widgets()
                .draw_loop(&mut HeadlessBackend::new(size(1024, 700)));
            engine.advance(Instant::now(), &mut state);
        }
    }

    assert_eq!(text(&mut engine, status), "Color set to #3250A0");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ColorChanged") && line.contains("#3250A0"))
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<ColorPicker>(picker)
            .unwrap()
            .get_recent()
            .len(),
        2
    );
}

#[test]
fn the_font_chooser_page_changes_a_font_from_its_popover_and_reports_it() {
    let (mut engine, mut state) = start_on("Font Chooser");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let button = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<FontButton>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let chooser = engine
        .widgets()
        .get_as::<FontButton>(button)
        .and_then(FontButton::chooser)
        .unwrap();
    let styles = engine.widgets().part(chooser, "styles").unwrap();

    // The font button, then Bold: the third style.
    for (target, at) in [(button, point(20, 14)), (styles, point(30, 51))] {
        let origin = engine.widgets().absolute_origin(target);
        let position = point(origin.x + at.x, origin.y + at.y);

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            engine.dispatch(event, &mut state);
        }

        for _ in 0..4 {
            engine
                .widgets()
                .draw_loop(&mut HeadlessBackend::new(size(1024, 700)));
            engine.advance(Instant::now(), &mut state);
        }
    }

    assert_eq!(text(&mut engine, status), "Font set to Sans Bold 11");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("FontChanged") && line.contains("Sans Bold 11"))
    );
}

#[test]
fn the_path_field_page_takes_a_dropped_folder_and_reports_it() {
    let (mut engine, mut state) = start_on("Path Field");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let fields: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<PathField>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(fields.len(), 3);

    let folder = std::env::temp_dir();
    let origin = engine.widgets().absolute_origin(fields[0]);

    engine.dispatch(
        InputEvent::FilesDropped {
            position: point(origin.x + 20, origin.y + 12),
            paths: vec![folder.clone()],
        },
        &mut state,
    );

    for _ in 0..3 {
        engine
            .widgets()
            .draw_loop(&mut HeadlessBackend::new(size(1024, 700)));
        engine.advance(Instant::now(), &mut state);
    }

    assert_eq!(
        text(&mut engine, status),
        format!("Path set to {}", folder.display())
    );
    assert!(log(&state).iter().any(|line| line.contains("PathChanged")));
}

#[test]
fn the_token_field_page_adds_a_token_and_reports_it() {
    let (mut engine, mut state) = start_on("Token Field");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let fields: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<TokenField>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(fields.len(), 2);

    let text_part = engine.widgets().part(fields[0], "field").unwrap();

    click(&mut engine, &mut state, text_part);
    engine.dispatch(InputEvent::Text("sdl2".into()), &mut state);
    settle(&mut engine, &mut state);
    engine.dispatch(InputEvent::Text(",".into()), &mut state);
    settle(&mut engine, &mut state);

    assert_eq!(
        text(&mut engine, status),
        "Tokens: rust, gui, widgets, sdl2"
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("TokensChanged"))
    );
}

#[test]
fn the_tree_view_page_expands_a_folder_and_reports_it() {
    let (mut engine, mut state) = start_on("Tree View");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let trees: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<TreeView>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(trees.len(), 3);

    let origin = engine.widgets().absolute_origin(trees[0]);

    click_at(&mut engine, &mut state, point(origin.x + 10, origin.y + 11));

    let folders = engine.widgets().get_as::<TreeView>(trees[0]).unwrap();

    assert_eq!(folders.shown_items(), [0, 1, 3, 6]);
    assert_eq!(text(&mut engine, status), "Expanded: Documents");
    assert!(log(&state).iter().any(|line| line.contains("ItemExpanded")));

    // The numbers are computed as they are opened.
    let origin = engine.widgets().absolute_origin(trees[2]);

    click_at(&mut engine, &mut state, point(origin.x + 10, origin.y + 31));
    assert_eq!(text(&mut engine, status), "Expanded: 2");
}

#[test]
fn the_accordion_page_opens_a_section_and_reports_it() {
    let (mut engine, mut state) = start_on("Accordion");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let accordions: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Accordion>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(accordions.len(), 2);

    // The third header, below the open "Shapes" section.
    let origin = engine.widgets().absolute_origin(accordions[0]);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 40, origin.y + 140),
    );

    let accordion = engine.widgets().get_as::<Accordion>(accordions[0]).unwrap();

    assert!(accordion.is_open(2));
    assert!(!accordion.is_open(0));

    let content = accordion.content(2).unwrap();

    assert_eq!(engine.widgets().children_of(content).len(), 1);
    assert_eq!(text(&mut engine, status), "Opened section 3.");
}

#[test]
fn the_check_list_page_checks_all_and_reports_it() {
    let (mut engine, mut state) = start_on("Check List");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let lists: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<CheckList>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(lists.len(), 2);

    // The header's check box, mixed to start with.
    let origin = engine.widgets().absolute_origin(lists[0]);

    click_at(&mut engine, &mut state, point(origin.x + 12, origin.y + 10));

    let folders = engine.widgets().get_as::<CheckList>(lists[0]).unwrap();

    assert_eq!(folders.checked_rows(), [0, 1, 2, 3, 4]);
    assert_eq!(text(&mut engine, status), "Row 5 checked; 5 checked.");
}

#[test]
fn the_column_browser_page_opens_columns_and_reports_the_path() {
    let (mut engine, mut state) = start_on("Column Browser");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let browsers: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<ColumnBrowser>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(browsers.len(), 2);

    // Users, the fourth row of the first column, then user, the first row of the second.
    let origin = engine.widgets().absolute_origin(browsers[0]);

    click_at(&mut engine, &mut state, point(origin.x + 60, origin.y + 71));
    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 200, origin.y + 11),
    );

    let folders = engine
        .widgets()
        .get_as::<ColumnBrowser>(browsers[0])
        .unwrap();

    assert_eq!(folders.selected_texts(), ["Users", "user"]);
    assert_eq!(folders.column_count(), 3);
    assert_eq!(text(&mut engine, status), "Selected: Users / user");
    assert!(log(&state).iter().any(|line| line.contains("PathSelected")));

    // Cargo.toml, the third row of the second browser, has nothing inside: no column opens.
    let origin = engine.widgets().absolute_origin(browsers[1]);

    click_at(&mut engine, &mut state, point(origin.x + 60, origin.y + 51));

    let files = engine
        .widgets()
        .get_as::<ColumnBrowser>(browsers[1])
        .unwrap();

    assert_eq!(files.selected_texts(), ["Cargo.toml"]);
    assert_eq!(files.column_count(), 1);
    assert_eq!(text(&mut engine, status), "Selected: Cargo.toml");
}

#[test]
fn the_icon_grid_page_selects_opens_and_makes_only_the_cells_in_view() {
    let (mut engine, mut state) = start_on("Icon Grid");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let grids: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<IconGrid>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(grids.len(), 2);

    // Notes, the second icon of the first row: each cell is 82 pixels wide and 64 high.
    let origin = engine.widgets().absolute_origin(grids[0]);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 124, origin.y + 33),
    );

    let documents = engine.widgets().get_as::<IconGrid>(grids[0]).unwrap();

    assert_eq!(documents.selection(), [1]);
    assert_eq!(text(&mut engine, status), "Selected: Notes");

    key(&mut engine, &mut state, Key::Return, Modifiers::empty());

    assert_eq!(text(&mut engine, status), "Opened: Notes");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("IconActivated"))
    );

    // Four hundred files, but only the cells in view are made.
    let container = engine.widgets().part(grids[1], "container").unwrap();
    let content = engine
        .widgets()
        .get_as::<pushrod_widgets::container::Container>(container)
        .unwrap()
        .content();

    assert!(engine.widgets().children_of(content).len() < 40);
}

#[test]
fn the_data_grid_page_edits_a_cell_refuses_a_quantity_and_adds_a_row() {
    let (mut engine, mut state) = start_on("Data Grid");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let grids: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<DataGrid>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(grids.len(), 2);

    // Qty of Pens: the second row, under the 24-pixel header, in the column after Item's 140.
    let origin = engine.widgets().absolute_origin(grids[0]);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 171, origin.y + 55),
    );
    key(&mut engine, &mut state, Key::F(2), Modifiers::empty());

    let order = engine.widgets().get_as::<DataGrid>(grids[0]).unwrap();

    assert_eq!(order.cursor(), Some((1, 1)));
    assert_eq!(order.editing(), Some((1, 1)));

    engine.dispatch(InputEvent::Text("-3".to_string()), &mut state);
    key(&mut engine, &mut state, Key::Return, Modifiers::empty());

    assert_eq!(text(&mut engine, status), "Qty must be positive");
    assert!(log(&state).iter().any(|line| line.contains("CellRefused")));

    key(&mut engine, &mut state, Key::Char('a'), command());
    engine.dispatch(InputEvent::Text("12".to_string()), &mut state);
    key(&mut engine, &mut state, Key::Return, Modifiers::empty());

    let order = engine.widgets().get_as::<DataGrid>(grids[0]).unwrap();

    assert_eq!(order.cell(1, 1), "12");
    assert_eq!(order.editing(), None);
    assert_eq!(text(&mut engine, status), "Qty of row 2: 12");
    assert!(log(&state).iter().any(|line| line.contains("CellEdited")));

    // Return moved down to Stapler; once more is the new-row line, which F2 makes a row of.
    key(&mut engine, &mut state, Key::Down, Modifiers::empty());
    key(&mut engine, &mut state, Key::F(2), Modifiers::empty());

    let order = engine.widgets().get_as::<DataGrid>(grids[0]).unwrap();

    assert_eq!(order.row_count(), 4);
    assert_eq!(text(&mut engine, status), "Added row 4");
    assert!(log(&state).iter().any(|line| line.contains("RowAdded")));

    key(&mut engine, &mut state, Key::Escape, Modifiers::empty());
    key(&mut engine, &mut state, Key::Delete, Modifiers::empty());

    assert_eq!(text(&mut engine, status), "Deleted: 3 rows left");
    assert!(log(&state).iter().any(|line| line.contains("RowsDeleted")));
}

#[test]
fn the_filter_field_page_filters_the_tree_and_reports_the_matches() {
    let (mut engine, mut state) = start_on("Filter Field");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let fields: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<FilterField>(id).is_some())
        .collect();
    let trees: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<TreeView>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(fields.len(), 2);
    assert_eq!(trees.len(), 1);

    let part = engine
        .widgets()
        .get_as::<FilterField>(fields[0])
        .unwrap()
        .field()
        .unwrap();

    engine.widgets().set_focus(part);
    engine.dispatch(InputEvent::Text("q4".into()), &mut state);
    settle(&mut engine, &mut state);

    let tree = engine.widgets().get_as::<TreeView>(trees[0]).unwrap();

    // Documents, Reports, and q4.txt.
    assert_eq!(tree.shown_items(), [0, 3, 5]);
    assert_eq!(text(&mut engine, status), "\"q4\": 1 match");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("FilterChanged"))
    );
}

#[test]
fn the_dual_list_page_moves_an_item_across_and_reports_the_chosen_items() {
    let (mut engine, mut state) = start_on("Dual List");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let lists: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<DualList>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(lists.len(), 2);

    // The mockup's second row, Type, then the `>` button.
    let origin = engine.widgets().absolute_origin(lists[0]);

    click_at(&mut engine, &mut state, point(origin.x + 90, origin.y + 47));
    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 196, origin.y + 41),
    );

    let columns = engine.widgets().get_as::<DualList>(lists[0]).unwrap();

    assert_eq!(columns.chosen(), ["Name", "Modified", "Type"]);
    assert_eq!(text(&mut engine, status), "Chosen: Name, Modified, Type");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ChosenChanged"))
    );
}

#[test]
fn the_image_viewer_page_fits_the_picture_and_reports_a_double_click_zoom() {
    let (mut engine, mut state) = start_on("Image Viewer");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let viewer = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<ImageViewer>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();

    assert_eq!(
        engine
            .widgets()
            .get_as::<ImageViewer>(viewer)
            .unwrap()
            .get_zoom_mode(),
        ZoomMode::Fit
    );
    assert!(
        engine
            .widgets()
            .get_as::<ImageViewer>(viewer)
            .unwrap()
            .has_zoom_bar()
    );

    let origin = engine.widgets().absolute_origin(viewer);

    engine.dispatch(
        InputEvent::MouseDown {
            position: point(origin.x + 100, origin.y + 100),
            button: MouseButton::Left,
            clicks: 2,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);
    engine.dispatch(
        InputEvent::MouseUp {
            position: point(origin.x + 100, origin.y + 100),
            button: MouseButton::Left,
            clicks: 2,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    assert_eq!(
        engine
            .widgets()
            .get_as::<ImageViewer>(viewer)
            .unwrap()
            .get_zoom_mode(),
        ZoomMode::Actual
    );
    assert_eq!(text(&mut engine, status), "Zoom: 100%");
    assert!(log(&state).iter().any(|line| line.contains("ZoomChanged")));
}

#[test]
fn the_document_tabs_page_keeps_a_modified_tab_and_closes_a_saved_one() {
    let (mut engine, mut state) = start_on("Document Tabs");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let bars: Vec<WidgetId> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<DocumentTabs>(id).is_some())
        .collect();
    let (wide, narrow) = (bars[0], bars[1]);
    let status = *children.last().unwrap();
    let tab_at = |engine: &mut Engine<ShowcaseState>, index: usize, glyph: bool| {
        let origin = engine.widgets().absolute_origin(wide);
        let rect = engine
            .widgets()
            .get_as::<DocumentTabs>(wide)
            .unwrap()
            .tab_rect(index)
            .unwrap();
        let x = if glyph {
            rect.x + rect.w as i32 - 14
        } else {
            rect.x + 14
        };

        point(origin.x + x, origin.y + 13)
    };

    assert!(
        engine
            .widgets()
            .get_as::<DocumentTabs>(narrow)
            .unwrap()
            .overflows()
    );

    // lib.rs is modified: the page's `can_close` keeps it.
    let glyph = tab_at(&mut engine, 1, true);

    click_at(&mut engine, &mut state, glyph);

    assert_eq!(
        text(&mut engine, status),
        "lib.rs has unsaved changes: press Save first."
    );
    assert_eq!(
        engine
            .widgets()
            .get_as::<DocumentTabs>(wide)
            .unwrap()
            .tab_count(),
        3
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("CloseRequested"))
    );

    // Activate lib.rs, save it, and close it.
    let tab = tab_at(&mut engine, 1, false);

    click_at(&mut engine, &mut state, tab);
    assert_eq!(text(&mut engine, status), "Activated lib.rs.");
    assert!(log(&state).iter().any(|line| line.contains("TabActivated")));

    let save = children
        .iter()
        .copied()
        .find(|&id| {
            engine
                .widgets()
                .get_as::<Button>(id)
                .is_some_and(|b| b.get_text() == "Save")
        })
        .unwrap();

    click(&mut engine, &mut state, save);
    assert_eq!(text(&mut engine, status), "Saved lib.rs.");

    let glyph = tab_at(&mut engine, 1, true);

    click_at(&mut engine, &mut state, glyph);

    let bar = engine.widgets().get_as::<DocumentTabs>(wide).unwrap();

    assert_eq!(bar.tab_count(), 2);
    assert_eq!(bar.title(1), Some("notes.md"));
}

#[test]
fn the_rule_editor_page_adds_a_rule_and_reads_the_rules_back() {
    let (mut engine, mut state) = start_on("Rule Editor");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let editors: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<RuleEditor>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(editors.len(), 2);

    // The first rule's `+` button, 43 pixels from the right edge of the mockup's rule editor.
    let origin = engine.widgets().absolute_origin(editors[0]);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 450 - 43 + 13, origin.y + 46 + 12),
    );

    let filter = engine.widgets().get_as::<RuleEditor>(editors[0]).unwrap();

    assert_eq!(filter.rules().items.len(), 2);
    assert_eq!(
        text(&mut engine, status),
        "Rules: Subject contains \"invoice\" and Subject contains \"\""
    );
    assert!(log(&state).iter().any(|line| line.contains("RulesChanged")));
}

#[test]
fn the_editable_list_page_removes_an_item_and_reports_it() {
    let (mut engine, mut state) = start_on("Editable List");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let lists: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<EditableList>(id).is_some())
        .collect();
    let status = *children.last().unwrap();

    assert_eq!(lists.len(), 2);

    // The first row, then the `-` button.
    let origin = engine.widgets().absolute_origin(lists[0]);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 100, origin.y + 11),
    );
    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 38, origin.y + 113),
    );

    let folders = engine.widgets().get_as::<EditableList>(lists[0]).unwrap();

    assert_eq!(folders.items(), ["/home/user/fonts"]);
    assert_eq!(text(&mut engine, status), "Items: /home/user/fonts");
}

#[test]
fn the_sidebar_page_switches_pages_and_reports_it() {
    let (mut engine, mut state) = start_on("Sidebar");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let sidebars: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Sidebar>(id).is_some())
        .collect();
    let status = *children.last().unwrap();
    // The stack is the panel before the first sidebar.
    let stack = children[children.iter().position(|&id| id == sidebars[0]).unwrap() - 1];

    assert_eq!(sidebars.len(), 2);
    assert_eq!(engine.widgets().current(stack), Some(0));

    // "Storage", the third item.
    let origin = engine.widgets().absolute_origin(sidebars[0]);

    click_at(&mut engine, &mut state, point(origin.x + 40, origin.y + 97));

    assert_eq!(engine.widgets().current(stack), Some(2));
    assert_eq!(text(&mut engine, status), "Chose item 3.");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("SelectionChanged"))
    );
}

#[test]
fn the_input_dialog_page_asks_and_reports_the_answer() {
    let (mut engine, mut state) = start_on("Input Dialog");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let status = *children.last().unwrap();

    for (button, answer) in [
        (1, None),
        (2, Some("Chose 2 copies.")),
        (3, Some("Chose A4.")),
    ] {
        let origin = engine.widgets().absolute_origin(children[button]);

        click_at(&mut engine, &mut state, point(origin.x + 20, origin.y + 12));

        let dialog = engine.widgets().top_modal().expect("a dialog opened");

        // The empty folder name is rejected; the other two dialogs start with an answer.
        let name = if answer.is_some() { "ok" } else { "cancel" };
        let part = engine.widgets().part(dialog, name).unwrap();
        let origin = engine.widgets().absolute_origin(part);

        click_at(&mut engine, &mut state, point(origin.x + 20, origin.y + 12));

        assert_eq!(engine.widgets().top_modal(), None);
        assert_eq!(text(&mut engine, status), answer.unwrap_or("Canceled."));
    }
}

#[test]
fn the_progress_dialog_page_shows_long_tasks_and_reports_their_end() {
    let (mut engine, mut state) = start_on("Progress Dialog");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    // The last child is the worker that does the tasks; the line before it reports them.
    let status = children[children.len() - 2];
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));
    let mut now = Instant::now();
    let mut pass = |engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, ms| {
        for _ in 0..2 {
            now += Duration::from_millis(ms);
            engine.widgets().draw_loop(&mut backend);
            engine.advance(now, state);
        }

        engine.widgets().draw_loop(&mut backend);
    };

    // The quick task ends before its dialog would appear.
    click(&mut engine, &mut state, children[3]);
    pass(&mut engine, &mut state, 300);

    assert_eq!(engine.widgets().top_modal(), None);
    assert_eq!(text(&mut engine, status), "Done.");

    // The export runs long enough to show it, and is canceled.
    click(&mut engine, &mut state, children[1]);
    pass(&mut engine, &mut state, 600);

    let dialog = engine.widgets().top_modal().expect("the dialog appeared");
    let cancel = engine.widgets().part(dialog, "cancel").unwrap();

    click(&mut engine, &mut state, cancel);
    pass(&mut engine, &mut state, 20);

    assert_eq!(engine.widgets().top_modal(), None);
    assert_eq!(text(&mut engine, status), "Canceled.");
}

#[test]
fn the_task_dialog_page_reports_the_choice() {
    let (mut engine, mut state) = start_on("Task Dialog");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let status = *children.last().unwrap();

    for (button, part, answer) in [
        (1, "command:1", "Chose Don't save."),
        (2, "button:0", "Chose OK."),
    ] {
        click(&mut engine, &mut state, children[button]);
        settle(&mut engine, &mut state);

        let dialog = engine.widgets().top_modal().expect("a dialog opened");
        let part = engine.widgets().part(dialog, part).unwrap();

        click(&mut engine, &mut state, part);

        assert_eq!(engine.widgets().top_modal(), None);
        assert_eq!(text(&mut engine, status), answer);
    }
}

#[test]
fn the_wizard_page_imports_after_a_file_is_chosen() {
    let (mut engine, mut state) = start_on("Wizard");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let status = children[2];
    let part = |engine: &mut Engine<ShowcaseState>, name: &str| {
        let wizard = engine.widgets().top_modal().expect("the wizard is open");

        engine.widgets().part(wizard, name).unwrap()
    };
    let current = |engine: &mut Engine<ShowcaseState>| {
        let wizard = engine.widgets().top_modal().unwrap();

        engine
            .widgets()
            .get_as::<Wizard>(wizard)
            .unwrap()
            .current_page()
    };

    click(&mut engine, &mut state, children[1]);
    settle(&mut engine, &mut state);

    let next = part(&mut engine, "next");

    assert!(!engine.widgets().get(next).unwrap().is_enabled());

    // The browse button on the first page chooses the sample file.
    let wizard = engine.widgets().top_modal().unwrap();
    let first = engine
        .widgets()
        .get_as::<Wizard>(wizard)
        .unwrap()
        .page(0)
        .unwrap();
    let widgets = engine.widgets();
    let browse = widgets
        .children_of(first)
        .iter()
        .copied()
        .find(|&id| widgets.get_as::<Button>(id).is_some())
        .unwrap();

    click(&mut engine, &mut state, browse);
    settle(&mut engine, &mut state);
    assert!(engine.widgets().get(next).unwrap().is_enabled());

    for page in 1..=3 {
        click(&mut engine, &mut state, next);
        settle(&mut engine, &mut state);
        assert_eq!(current(&mut engine), page);
    }

    let summary = engine
        .widgets()
        .get_as::<Wizard>(wizard)
        .unwrap()
        .page(3)
        .unwrap();
    let summary = engine.widgets().children_of(summary)[0];

    assert_eq!(text(&mut engine, summary), "12 contacts from contacts.csv");

    let finish = part(&mut engine, "finish");

    click(&mut engine, &mut state, finish);
    assert_eq!(engine.widgets().top_modal(), None);
    assert_eq!(text(&mut engine, status), "Imported the contacts.");
    assert!(log(&state).iter().any(|line| line.contains("PageChanged")));
}

#[test]
fn the_wizard_page_skips_map_fields_for_a_vcard() {
    let (mut engine, mut state) = start_on("Wizard");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();

    click(&mut engine, &mut state, children[1]);
    settle(&mut engine, &mut state);

    let wizard = engine.widgets().top_modal().unwrap();
    let first = engine
        .widgets()
        .get_as::<Wizard>(wizard)
        .unwrap()
        .page(0)
        .unwrap();
    let widgets = engine.widgets();
    let field = widgets
        .children_of(first)
        .iter()
        .copied()
        .find(|&id| widgets.get_as::<TextField>(id).is_some())
        .unwrap();

    engine
        .widgets()
        .get_as_mut::<TextField>(field)
        .unwrap()
        .set_text("friends.vcf");
    settle(&mut engine, &mut state);

    let next = engine.widgets().part(wizard, "next").unwrap();

    click(&mut engine, &mut state, next);
    settle(&mut engine, &mut state);
    assert_eq!(
        engine
            .widgets()
            .get_as::<Wizard>(wizard)
            .unwrap()
            .current_page(),
        2
    );

    let cancel = engine.widgets().part(wizard, "cancel").unwrap();

    click(&mut engine, &mut state, cancel);
    assert_eq!(engine.widgets().top_modal(), None);
    assert_eq!(text(&mut engine, children[2]), "Cancelled the import.");
}

#[test]
fn the_about_dialog_page_opens_the_about_box_and_reports_it_closed() {
    let (mut engine, mut state) = start_on("About Dialog");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let status = children[2];

    assert_eq!(text(&mut engine, status), "Not opened yet.");

    click(&mut engine, &mut state, children[1]);
    settle(&mut engine, &mut state);

    let dialog = engine.widgets().top_modal().expect("the box is open");
    let credits = engine.widgets().part(dialog, "credits").unwrap();

    click(&mut engine, &mut state, credits);
    settle(&mut engine, &mut state);

    let heading = engine.widgets().part(dialog, "heading").unwrap();

    assert_eq!(text(&mut engine, heading), "Credits");

    let ok = engine.widgets().part(dialog, "ok").unwrap();

    click(&mut engine, &mut state, ok);
    settle(&mut engine, &mut state);

    assert!(engine.widgets().top_modal().is_none());
    assert_eq!(text(&mut engine, status), "Closed the About box.");
}

#[test]
fn the_find_bar_page_finds_steps_and_replaces_and_ctrl_f_reopens_it() {
    let (mut engine, mut state) = start_on("Find Bar");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let area = children[1];
    let bar = children[2];
    let status = children[3];

    assert!(engine.widgets().get_as::<TextArea>(area).is_some());
    assert!(engine.widgets().get_as::<FindBar>(bar).is_some());

    let find = engine.widgets().part(bar, "find").unwrap();
    let count = engine.widgets().part(bar, "count").unwrap();

    engine.widgets().set_focus(find);
    engine.dispatch(InputEvent::Text("item".into()), &mut state);
    settle(&mut engine, &mut state);

    assert_eq!(text(&mut engine, count), "1 of 4");
    assert_eq!(text(&mut engine, status), "SearchChanged: 4 matches");

    key(&mut engine, &mut state, Key::Return, Modifiers::empty());
    assert_eq!(text(&mut engine, count), "2 of 4");

    let replacement = engine.widgets().part(bar, "replacement").unwrap();

    engine.widgets().set_focus(replacement);
    engine.dispatch(InputEvent::Text("entry".into()), &mut state);
    settle(&mut engine, &mut state);

    let replace_all = engine.widgets().part(bar, "replace_all").unwrap();

    click(&mut engine, &mut state, replace_all);
    settle(&mut engine, &mut state);

    assert_eq!(
        engine.widgets().get_as::<TextArea>(area).unwrap().text(),
        "let total = entrys.len();\nfor entry in entrys {\n    total += entry.price;\n}"
    );
    assert_eq!(text(&mut engine, status), "Replaced: 4 matches");
    assert!(log(&state).iter().any(|line| line.contains("Replaced")));

    // The click leaves the focus in the Showcase's shell; Escape needs it in the bar.
    engine.widgets().set_focus(find);
    key(&mut engine, &mut state, Key::Escape, Modifiers::empty());
    assert!(engine.widgets().get(bar).unwrap().is_hidden());

    key(&mut engine, &mut state, Key::Char('f'), command());
    assert!(!engine.widgets().get(bar).unwrap().is_hidden());
    assert_eq!(engine.widgets().focused(), Some(find));
}

#[test]
fn the_shortcuts_editor_page_reassigns_a_used_shortcut_to_the_showcase_s_action() {
    let (mut engine, mut state) = start_on("Shortcuts Editor");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let editor = children[1];
    let status = children[2];

    assert!(engine.widgets().get_as::<ShortcutsEditor>(editor).is_some());

    let save_as = engine
        .actions()
        .iter()
        .find(|a| a.label == "Save As…")
        .unwrap()
        .id;
    let save_all = engine
        .actions()
        .iter()
        .find(|a| a.label == "Save All")
        .unwrap()
        .id;
    let combo = Shortcut::new(Key::Char('s'), Modifiers::CTRL | Modifiers::SHIFT);
    let filter = engine.widgets().part(editor, "filter").unwrap();
    let field = engine.widgets().part(filter, "field").unwrap();

    engine.widgets().set_focus(field);
    engine.dispatch(InputEvent::Text("save".into()), &mut state);
    settle(&mut engine, &mut state);

    // Save All, then Save As…: the Showcase's actions in the order they were added.
    let table = engine.widgets().part(editor, "table").unwrap();
    let origin = engine.widgets().absolute_origin(table);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 40, origin.y + 1 + 22 + 11 + 22),
    );

    let label = engine.widgets().part(editor, "shortcut_label").unwrap();

    assert_eq!(text(&mut engine, label), "Shortcut for Save As…:");

    let shortcut = engine.widgets().part(editor, "shortcut").unwrap();

    click(&mut engine, &mut state, shortcut);
    key(&mut engine, &mut state, Key::Char('s'), combo.modifiers);
    engine.dispatch(
        InputEvent::KeyUp {
            key: Key::Char('s'),
            modifiers: combo.modifiers,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    let reassign = engine.widgets().part(editor, "reassign").unwrap();

    assert!(engine.widgets().get(reassign).unwrap().is_enabled());

    click(&mut engine, &mut state, reassign);

    assert_eq!(engine.action(save_as).unwrap().shortcut, Some(combo));
    assert_eq!(engine.action(save_all).unwrap().shortcut, None);
    assert_eq!(
        text(&mut engine, status),
        "ShortcutsChanged: 2 actions have new shortcuts"
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ShortcutsChanged"))
    );
}

/// Returns a part of the settings dialog that is open.
fn settings_part(engine: &mut Engine<ShowcaseState>, name: &str) -> WidgetId {
    let dialog = engine.widgets().top_modal().expect("the dialog is open");

    engine.widgets().part(dialog, name).unwrap()
}

/// Returns a page of the settings dialog that is open.
fn settings_page(engine: &mut Engine<ShowcaseState>, index: usize) -> WidgetId {
    let dialog = engine.widgets().top_modal().expect("the dialog is open");

    engine
        .widgets()
        .get_as::<SettingsDialog>(dialog)
        .unwrap()
        .page(index)
        .unwrap()
}

/// Types into the search field of the settings dialog that is open.
fn search_settings(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, query: &str) {
    let search = settings_part(engine, "search");

    engine
        .widgets()
        .get_as_mut::<TextField>(search)
        .unwrap()
        .set_text(query);
    settle(engine, state);
}

#[test]
fn the_settings_dialog_page_applies_and_keeps_the_settings() {
    let (mut engine, mut state) = start_on("Settings Dialog");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let status = children[3];

    assert_eq!(
        text(&mut engine, status),
        "Tab width 4, line numbers on, wrap off, font Sans 13."
    );

    click(&mut engine, &mut state, children[1]);
    settle(&mut engine, &mut state);

    let apply = settings_part(&mut engine, "apply");

    assert!(!engine.widgets().get(apply).unwrap().is_enabled());

    // The search finds the Editor page by a check box on it.
    search_settings(&mut engine, &mut state, "wrap");

    let dialog = engine.widgets().top_modal().unwrap();

    assert_eq!(
        engine
            .widgets()
            .get_as::<SettingsDialog>(dialog)
            .unwrap()
            .current_page(),
        1
    );

    let editor = settings_page(&mut engine, 1);
    let wrap = engine.widgets().children_of(editor)[3];

    click(&mut engine, &mut state, wrap);
    settle(&mut engine, &mut state);
    assert!(
        engine
            .widgets()
            .get_as::<CheckBox>(wrap)
            .unwrap()
            .is_checked()
    );
    assert!(engine.widgets().get(apply).unwrap().is_enabled());

    click(&mut engine, &mut state, apply);
    settle(&mut engine, &mut state);
    assert!(!engine.widgets().get(apply).unwrap().is_enabled());
    assert!(log(&state).iter().any(|line| line.contains("Applied")));

    let ok = settings_part(&mut engine, "ok");

    click(&mut engine, &mut state, ok);
    assert_eq!(engine.widgets().top_modal(), None);
    assert_eq!(
        text(&mut engine, status),
        "OK: Tab width 4, line numbers on, wrap on, font Sans 13."
    );
}

#[test]
fn the_settings_dialog_page_restores_defaults_in_tabs() {
    let (mut engine, mut state) = start_on("Settings Dialog");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();

    click(&mut engine, &mut state, children[2]);
    settle(&mut engine, &mut state);
    assert!(engine.widgets().top_modal().is_some());
    assert!(settings_part(&mut engine, "tabs") > 0);

    search_settings(&mut engine, &mut state, "tab width");

    let editor = settings_page(&mut engine, 1);
    let tab_width = engine.widgets().children_of(editor)[1];

    engine
        .widgets()
        .get_as_mut::<TextField>(tab_width)
        .unwrap()
        .set_text("8");
    settle(&mut engine, &mut state);

    let restore = settings_part(&mut engine, "restore");

    click(&mut engine, &mut state, restore);
    settle(&mut engine, &mut state);
    assert_eq!(
        engine
            .widgets()
            .get_as::<TextField>(tab_width)
            .unwrap()
            .text(),
        "4"
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("DefaultsRestored"))
    );

    let cancel = settings_part(&mut engine, "cancel");

    click(&mut engine, &mut state, cancel);
    assert_eq!(engine.widgets().top_modal(), None);
    assert_eq!(
        text(&mut engine, children[3]),
        "Cancelled: Tab width 4, line numbers on, wrap off, font Sans 13."
    );
}

#[test]
fn the_recent_files_page_reports_the_file_chosen_and_moves_it_up() {
    let (mut engine, mut state) = start_on("Recent Files");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let find = |engine: &mut Engine<ShowcaseState>, bar: bool| {
        children
            .iter()
            .copied()
            .find(|&id| {
                if bar {
                    engine.widgets().get_as::<MenuBar>(id).is_some()
                } else {
                    engine.widgets().get_as::<RecentFiles>(id).is_some()
                }
            })
            .unwrap()
    };
    let bar = find(&mut engine, true);
    let recent = find(&mut engine, false);
    let status = *children.last().unwrap();
    let cache = engine.widgets();
    let title = cache.get_as::<MenuBar>(bar).unwrap().typed_parts().titles[0];
    let file = cache.get_as::<MenuBar>(bar).unwrap().menus()[0];
    let open_recent = cache.get_as::<Menu>(file).unwrap().items()[2];
    let submenu = cache
        .get_as::<MenuItem>(open_recent)
        .unwrap()
        .submenu_id()
        .unwrap();

    click(&mut engine, &mut state, title);
    click(&mut engine, &mut state, open_recent);

    let item = engine.widgets().get_as::<Menu>(submenu).unwrap().items()[1];

    click(&mut engine, &mut state, item);

    let chosen = text(&mut engine, status);

    assert!(chosen.starts_with("Chosen: projects"), "{chosen}");

    let top = &engine
        .widgets()
        .get_as::<RecentFiles>(recent)
        .unwrap()
        .files()[0];

    assert!(top.ends_with("projects/demo/settings.prsc"));
}

#[test]
fn the_charts_page_reports_points_and_slices_and_shows_tables() {
    let (mut engine, mut state) = start_on("Charts");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let charts: Vec<WidgetId> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Chart>(id).is_some())
        .collect();
    let donut = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<DonutChart>(id).is_some())
        .unwrap();
    let tables = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<CheckBox>(id).is_some())
        .unwrap();
    let status = children
        .iter()
        .copied()
        .rev()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();

    assert_eq!(charts.len(), 3);

    // The line chart is 290 by 200, so its plot is 230 by 140 at (40, 20): October's 30
    // orders are at the top of the fifth of six slots.
    let origin = engine.widgets().absolute_origin(charts[0]);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 212, origin.y + 20),
    );
    assert_eq!(text(&mut engine, status), "PointClicked: Oct: 30 orders");
    assert_eq!(
        engine.widgets().get(charts[0]).unwrap().tooltip(),
        "Oct: 30 orders"
    );
    assert!(log(&state).iter().any(|line| line.contains("PointHovered")));
    assert!(log(&state).iter().any(|line| line.contains("PointClicked")));

    // The donut's ring is 130 across at (20, 35): right of its top is the first slice.
    let origin = engine.widgets().absolute_origin(donut);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 115, origin.y + 60),
    );
    assert_eq!(text(&mut engine, status), "SliceClicked: Hardware");

    click(&mut engine, &mut state, tables);

    let cache = engine.widgets();

    assert!(
        charts
            .iter()
            .all(|&id| cache.get_as::<Chart>(id).unwrap().is_table())
    );
    assert!(cache.get_as::<DonutChart>(donut).unwrap().is_table());
}

/// Drags the left button from one window position to another, settling on the way so the dock
/// layout's guides are placed, and stops on the way at `over` if it is given.
fn drag_pane(
    engine: &mut Engine<ShowcaseState>,
    state: &mut ShowcaseState,
    from: Point,
    to: impl Fn(&mut Engine<ShowcaseState>) -> Point,
) {
    engine.dispatch(InputEvent::MouseMove { position: from }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
    engine.dispatch(
        InputEvent::MouseMove {
            position: point(from.x + 6, from.y + 6),
        },
        state,
    );
    settle(engine, state);

    let position = to(engine);

    engine.dispatch(InputEvent::MouseMove { position }, state);
    settle(engine, state);
    engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine, state);
}

#[test]
fn the_dock_layout_page_docks_floats_saves_and_restores_panes() {
    let (mut engine, mut state) = start_on("Dock Layout");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let dock = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<DockLayout>(id).is_some())
        .unwrap();
    let buttons: Vec<WidgetId> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Button>(id).is_some())
        .collect();
    let (save, restore, reset) = (buttons[0], buttons[1], buttons[2]);
    let status = *children.last().unwrap();
    let output = 3;
    let place = |engine: &mut Engine<ShowcaseState>| {
        engine
            .widgets()
            .get_as::<DockLayout>(dock)
            .unwrap()
            .place(output)
    };
    let tab = |engine: &mut Engine<ShowcaseState>| {
        let origin = engine.widgets().absolute_origin(dock);
        let rect = engine
            .widgets()
            .get_as::<DockLayout>(dock)
            .unwrap()
            .tab_rect(output)
            .unwrap();

        point(origin.x + rect.x + 8, origin.y + rect.y + 10)
    };

    assert_eq!(
        place(&mut engine),
        Some(PanePlace::Docked(DockArea::Bottom))
    );

    // Output's tab is dropped on the right guide.
    let from = tab(&mut engine);

    drag_pane(&mut engine, &mut state, from, |engine| {
        let dock = engine.widgets().get_as::<DockLayout>(dock).unwrap();
        let guide = pushrod::composite::Composite::part(dock, "guide:1").unwrap();

        center(engine, guide)
    });

    assert_eq!(place(&mut engine), Some(PanePlace::Docked(DockArea::Right)));
    assert_eq!(text(&mut engine, status), "PaneMoved: Output to Right");
    assert!(log(&state).iter().any(|line| line.contains("DockPreview")));
    assert!(log(&state).iter().any(|line| line.contains("PaneMoved")));

    click(&mut engine, &mut state, save);
    assert_eq!(text(&mut engine, status), "Saved the layout.");

    // Dropped outside the layout, it floats.
    let from = tab(&mut engine);
    let outside = engine.widgets().absolute_origin(dock);

    drag_pane(&mut engine, &mut state, from, |_| {
        point(outside.x + 500, outside.y + 120)
    });

    assert_eq!(place(&mut engine), Some(PanePlace::Floating));
    assert_eq!(text(&mut engine, status), "PaneFloated: Output");

    click(&mut engine, &mut state, reset);
    assert_eq!(
        place(&mut engine),
        Some(PanePlace::Docked(DockArea::Bottom))
    );

    click(&mut engine, &mut state, restore);
    assert_eq!(place(&mut engine), Some(PanePlace::Docked(DockArea::Right)));
    assert_eq!(text(&mut engine, status), "Restored the saved layout.");
}

#[test]
fn the_sparkline_page_draws_trends_alone_and_in_a_table() {
    let (mut engine, state) = start_on("Sparkline");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let lines = children
        .iter()
        .filter(|&&id| engine.widgets().get_as::<Sparkline>(id).is_some())
        .count();
    let tables = children
        .iter()
        .filter(|&&id| engine.widgets().get_as::<TableView>(id).is_some())
        .count();

    assert_eq!((lines, tables), (5, 1));
}

#[test]
fn the_pagination_page_pages_through_its_table() {
    let (mut engine, mut state) = start_on("Pagination");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let pager = children
        .iter()
        .rev()
        .copied()
        .find(|&id| engine.widgets().get_as::<Pagination>(id).is_some())
        .unwrap();
    let table = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<TableView>(id).is_some())
        .unwrap();
    let origin = engine.widgets().absolute_origin(pager);

    // Page 5 shows ‹ 1 … 4 5 6 … 20 ›: the last button is Next.
    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 270, origin.y + 13),
    );

    let cache = engine.widgets();

    assert_eq!(cache.get_as::<Pagination>(pager).unwrap().get_page(), 6);

    let model = cache
        .get_as::<TableView>(table)
        .unwrap()
        .model::<VecTable>()
        .unwrap();

    assert_eq!(model.cell(0, 0), "126");
}

#[test]
fn the_rating_page_sets_a_clicked_star_and_reports_it() {
    let (mut engine, mut state) = start_on("Rating");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let rating = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<Rating>(id).is_some())
        .unwrap();
    let origin = engine.widgets().absolute_origin(rating);

    // The fourth star.
    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 108, origin.y + 18),
    );

    let cache = engine.widgets();

    assert_eq!(cache.get_as::<Rating>(rating).unwrap().get_value(), 4.0);
    assert!(children.iter().any(|&id| {
        cache
            .get_as::<Text>(id)
            .is_some_and(|text| text.get_text() == "Set to 4 of 5")
    }));
}

#[test]
fn the_toasts_page_shows_a_toast_and_undoes_and_reports_it() {
    let (mut engine, mut state) = start_on("Toasts");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let buttons: Vec<_> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Button>(id).is_some())
        .collect();
    let status = *children.last().unwrap();
    let cache = engine.widgets();
    let host = (0..cache.len() as WidgetId)
        .find(|&id| cache.get_as::<ToastHost>(id).is_some())
        .unwrap();

    // Five toast buttons, then Notify.
    assert_eq!(buttons.len(), 6);
    click(&mut engine, &mut state, buttons[1]);
    finish_animations(&mut engine, &mut state);

    let card = engine.widgets().part(host, "toast:0").unwrap();
    let at = engine.widgets().absolute_origin(card);

    assert_eq!(
        at,
        point(WINDOW.0 as i32 - 300, WINDOW.1 as i32 - 60),
        "the shell's row leaves the toast in its corner"
    );
    assert!(log(&state).iter().any(|line| line.contains("ToastShown")));

    let undo = engine.widgets().part(card, "action").unwrap();

    click(&mut engine, &mut state, undo);
    settle(&mut engine, &mut state);
    assert_eq!(text(&mut engine, status), "Closed: Action");

    for expected in ["ToastAction", "label: Undo", "reason: Action"] {
        assert!(
            log(&state).iter().any(|line| line.contains(expected)),
            "{expected}"
        );
    }
}

#[test]
fn the_shortcut_field_page_rejects_opens_combination_and_reports_a_free_one() {
    let (mut engine, mut state) = start_on("Shortcut Field");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let save = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<ShortcutField>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let origin = engine.widgets().absolute_origin(save);

    click_at(&mut engine, &mut state, point(origin.x + 40, origin.y + 12));

    for letter in ['o', 'k'] {
        engine.dispatch(
            InputEvent::KeyDown {
                key: Key::Char(letter),
                modifiers: Modifiers::CTRL,
                repeat: false,
            },
            &mut state,
        );

        for _ in 0..3 {
            engine
                .widgets()
                .draw_loop(&mut HeadlessBackend::new(size(1024, 700)));
            engine.advance(Instant::now(), &mut state);
        }
    }

    assert_eq!(text(&mut engine, status), "Recorded Ctrl+K");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ShortcutChanged"))
    );
}

#[test]
fn the_new_password_page_enables_ok_when_both_fields_match() {
    let (mut engine, mut state) = start_on("New Password");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let fields = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<NewPassword>(id).is_some())
        .unwrap();
    let ok = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<Button>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();

    assert!(!engine.widgets().get(ok).unwrap().is_enabled());

    for name in ["password", "confirm"] {
        let part = engine
            .widgets()
            .get_as::<NewPassword>(fields)
            .and_then(|fields| fields.part(name))
            .unwrap();
        let origin = engine.widgets().absolute_origin(part);

        click_at(&mut engine, &mut state, point(origin.x + 8, origin.y + 12));
        engine.dispatch(InputEvent::Text("correct horse".to_string()), &mut state);

        for _ in 0..3 {
            engine
                .widgets()
                .draw_loop(&mut HeadlessBackend::new(size(1024, 700)));
            engine.advance(Instant::now(), &mut state);
        }
    }

    assert!(engine.widgets().get(ok).unwrap().is_enabled());
    assert_eq!(text(&mut engine, status), "The password can be used.");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("PasswordChanged"))
    );
}

#[test]
fn the_character_picker_page_inserts_the_mockups_arrow() {
    let (mut engine, mut state) = start_on("Character Picker");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let picker = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<CharacterPicker>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let insert = engine.widgets().part(picker, "insert").unwrap();

    click(&mut engine, &mut state, insert);
    settle(&mut engine, &mut state);

    assert_eq!(text(&mut engine, status), "Inserted U+2192");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("CharacterChosen") && line.contains("U+2192"))
    );
}

#[test]
fn the_terminal_view_page_feeds_the_terminal_and_reports_copied_text() {
    let (mut engine, mut state) = start_on("Terminal View");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let view = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<TerminalView>(id).is_some())
        .unwrap();
    let button = |engine: &mut Engine<ShowcaseState>, name: &str| {
        children
            .iter()
            .copied()
            .find(|&id| {
                engine
                    .widgets()
                    .get_as::<Button>(id)
                    .is_some_and(|b| b.get_text() == name)
            })
            .unwrap()
    };
    let blink = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<CheckBox>(id).is_some())
        .unwrap();
    let status = children
        .iter()
        .copied()
        .rev()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();
    let terminal = |engine: &mut Engine<ShowcaseState>| -> (String, String, usize, (usize, usize)) {
        let view = engine.widgets().get_as::<TerminalView>(view).unwrap();

        (
            view.row_text(0),
            view.row_text(view.rows() - 1),
            view.scrollback_len(),
            view.get_cursor(),
        )
    };

    // The page starts with the mockup's build output and the cursor after the prompt.
    assert_eq!(
        terminal(&mut engine),
        ("$ cargo build".to_string(), String::new(), 0, (6, 2))
    );

    // The cursor's controls.
    let bar = button(&mut engine, "Bar");

    click(&mut engine, &mut state, bar);
    click(&mut engine, &mut state, blink);

    {
        let view = engine.widgets().get_as::<TerminalView>(view).unwrap();

        assert_eq!(view.get_cursor_style(), CursorStyle::Bar);
        assert!(view.is_cursor_blinking());
    }

    // The build arrives a line at a time, and pushes the top of the screen into the scrollback.
    let run = button(&mut engine, "Run Build");
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));
    let mut now = Instant::now();
    let mut pass = |engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, ms| {
        for _ in 0..2 {
            now += Duration::from_millis(ms);
            engine.widgets().draw_loop(&mut backend);
            engine.advance(now, state);
        }

        engine.widgets().draw_loop(&mut backend);
    };

    click(&mut engine, &mut state, run);
    pass(&mut engine, &mut state, 150);

    let (_, _, _, (row, _)) = terminal(&mut engine);

    assert!(
        (7..11).contains(&row),
        "the build is under way, at row {row}"
    );

    pass(&mut engine, &mut state, 2_000);

    let (_, last, scrollback, cursor) = terminal(&mut engine);

    assert_eq!((last.as_str(), scrollback, cursor), ("$", 5, (11, 2)));

    {
        let view = engine.widgets().get_as::<TerminalView>(view).unwrap();

        // A wide character takes two cells, and a mark stays on its letter.
        assert!(view.row_text(8).starts_with("日本語"));
        assert!(view.get_cell(8, 0).unwrap().is_wide());
        assert_eq!(view.get_cell(10, 3).unwrap().text(), "e\u{301}");
    }

    // Heavy output fills the scrollback to its limit at once.
    let heavy = button(&mut engine, "Heavy Output");

    click(&mut engine, &mut state, heavy);

    let (first, last, scrollback, _) = terminal(&mut engine);

    assert!(first.ends_with("the quick brown fox jumps over the lazy dog"));
    assert_eq!((last.as_str(), scrollback), ("$", 1_000));

    // A double-click selects a word, and Ctrl+Shift+C copies it.
    let origin = engine.widgets().absolute_origin(view);
    let cell = engine
        .widgets()
        .get_as::<TerminalView>(view)
        .unwrap()
        .cell_rect(0, 12)
        .unwrap();
    let position = point(
        origin.x + cell.x + cell.w as i32 / 2,
        origin.y + cell.y + cell.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position }, &mut state);

    for event in [
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 2,
        },
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 2,
        },
        InputEvent::KeyDown {
            key: Key::Char('c'),
            modifiers: Modifiers::CTRL | Modifiers::SHIFT,
            repeat: false,
        },
        InputEvent::ModifiersChanged(Modifiers::empty()),
    ] {
        engine.dispatch(event, &mut state);
    }

    settle(&mut engine, &mut state);

    assert_eq!(text(&mut engine, status), "Copied: quick");
    assert_eq!(
        engine.widgets().take_clipboard_write().as_deref(),
        Some("quick")
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("TextCopied") && line.contains("quick"))
    );

    // Clear empties the screen and the scrollback.
    let clear = button(&mut engine, "Clear");

    click(&mut engine, &mut state, clear);

    assert_eq!(
        terminal(&mut engine),
        ("$".to_string(), String::new(), 0, (0, 2))
    );
}

#[test]
fn the_hex_view_page_finds_goes_to_edits_and_opens_a_gigabyte() {
    let (mut engine, mut state) = start_on("Hex View");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let view = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<HexView>(id).is_some())
        .unwrap();
    let button = |engine: &mut Engine<ShowcaseState>, name: &str| {
        children
            .iter()
            .copied()
            .find(|&id| {
                engine
                    .widgets()
                    .get_as::<Button>(id)
                    .is_some_and(|b| b.get_text() == name)
            })
            .unwrap()
    };
    let fields: Vec<WidgetId> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<TextField>(id).is_some())
        .collect();
    let status = children
        .iter()
        .copied()
        .rev()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();
    let press = |engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, name: &str| {
        let id = button(engine, name);

        click(engine, state, id);
    };

    // The page starts on the mockup's PNG file, editable.
    assert!(text(&mut engine, status).starts_with("Offset 00000000 · Overwrite"));

    // Find Text selects IHDR; Find Hex finds the same bytes typed as hex.
    press(&mut engine, &mut state, "Find Text");
    assert_eq!(
        engine
            .widgets()
            .get_as::<HexView>(view)
            .unwrap()
            .selection(),
        Some(12..16)
    );
    assert!(text(&mut engine, status).contains("4 bytes selected"));

    engine
        .widgets()
        .get_as_mut::<TextField>(fields[0])
        .unwrap()
        .set_text("74 45 58 74");
    press(&mut engine, &mut state, "Find Hex");
    assert_eq!(
        engine
            .widgets()
            .get_as::<HexView>(view)
            .unwrap()
            .selected_text()
            .as_deref(),
        Some("tEXt")
    );

    engine
        .widgets()
        .get_as_mut::<TextField>(fields[0])
        .unwrap()
        .set_text("zz");
    press(&mut engine, &mut state, "Find Hex");
    assert!(text(&mut engine, status).contains("is not hex"));

    // Edits, then Undo and Redo.
    {
        let hex = engine.widgets().get_as_mut::<HexView>(view).unwrap();

        hex.go_to(0);
    }

    engine.widgets().set_focus(view);
    engine.dispatch(InputEvent::Text("ff".into()), &mut state);
    settle(&mut engine, &mut state);

    let first = |engine: &mut Engine<ShowcaseState>| {
        let mut byte = [0];

        engine
            .widgets()
            .get_as::<HexView>(view)
            .unwrap()
            .read(0, &mut byte);
        byte[0]
    };

    assert_eq!(first(&mut engine), 0xFF);
    assert!(text(&mut engine, status).contains("modified"));
    assert!(log(&state).iter().any(|line| line.contains("ValueChanged")));

    press(&mut engine, &mut state, "Undo");
    assert_eq!(first(&mut engine), 0x89);
    press(&mut engine, &mut state, "Redo");
    assert_eq!(first(&mut engine), 0xFF);

    // Eight bytes a row, then back to sixteen.
    press(&mut engine, &mut state, "8 / Row");
    assert_eq!(
        engine
            .widgets()
            .get_as::<HexView>(view)
            .unwrap()
            .get_bytes_per_row(),
        8
    );
    press(&mut engine, &mut state, "16 / Row");

    // A gigabyte opens at once, and Go To reaches its end.
    press(&mut engine, &mut state, "Open 1 GB");
    press(&mut engine, &mut state, "Go To");

    {
        let hex = engine.widgets().get_as::<HexView>(view).unwrap();
        let mut row = [0; 16];

        assert_eq!(hex.len(), 1 << 30);
        assert_eq!(hex.cursor(), 0x3FFF_FFC0);
        hex.read(0x3FFF_FFC0, &mut row);
        assert_eq!(&row, b"@3FFFFFC0 bytes\n");
        assert_eq!(hex.get_edit_mode(), EditMode::Overwrite);
    }

    assert!(text(&mut engine, status).starts_with("Offset 3FFFFFC0"));

    // A selection copied with Ctrl+C reaches the status line and the event log.
    engine
        .widgets()
        .get_as_mut::<HexView>(view)
        .unwrap()
        .select(0x3FFF_FFC1..0x3FFF_FFC9);
    engine.widgets().set_focus(view);
    key(&mut engine, &mut state, Key::Char('c'), Modifiers::CTRL);

    assert_eq!(text(&mut engine, status), "Copied: 33 46 46 46 46 46 43 30");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("BytesCopied") && line.contains("33 46"))
    );

    // Sample puts the PNG file back.
    press(&mut engine, &mut state, "Sample");
    assert_eq!(first(&mut engine), 0x89);
}

#[test]
fn the_activity_list_page_runs_its_jobs_and_reaches_the_feed_through_the_buttons() {
    let (mut engine, mut state) = start_on("Activity List");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let list = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<ActivityList>(id).is_some())
        .unwrap();
    let status = children
        .iter()
        .copied()
        .rev()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();
    let model = engine
        .widgets()
        .get_as::<ActivityList>(list)
        .unwrap()
        .model()
        .clone();
    let find = |title: &str| {
        model
            .ids()
            .into_iter()
            .find(|&id| model.get(id).is_some_and(|job| job.title == title))
            .unwrap()
    };
    let (report, backup) = (find("report.pdf"), find("backup.tar"));
    let mut backend = HeadlessBackend::new(size(WINDOW.0, WINDOW.1));
    let mut now = Instant::now();
    let mut pass = |engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, ms| {
        for _ in 0..2 {
            now += Duration::from_millis(ms);
            engine.widgets().draw_loop(&mut backend);
            engine.advance(now, state);
        }

        engine.widgets().draw_loop(&mut backend);
    };

    // The feed starts two jobs; the others wait.
    pass(&mut engine, &mut state, 100);
    assert_eq!(model.get(report).unwrap().state, JobState::Running);
    assert_eq!(model.get(backup).unwrap().state, JobState::Waiting);

    // Pause is the first of the first row's two buttons; the feed pauses the job.
    let origin = engine.widgets().absolute_origin(list);
    let width = engine.widgets().get(list).unwrap().get_size().w as i32;
    let pause = point(
        origin.x + width - 16 - 8 - BUTTON_WIDTH as i32 * 3 / 2 - 6,
        origin.y + 1 + (HEADER_HEIGHT + ROW_HEIGHT / 2) as i32,
    );

    click_at(&mut engine, &mut state, pause);
    pass(&mut engine, &mut state, 16);

    assert_eq!(model.get(report).unwrap().state, JobState::Paused);
    assert_eq!(text(&mut engine, status), "Pause: report.pdf");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("JobRequested") && line.contains("Pause"))
    );

    // With report.pdf paused, the build finishes and backup.tar runs until it fails.
    for _ in 0..20 {
        pass(&mut engine, &mut state, 500);
    }

    let failed = model.get(backup).unwrap();

    assert_eq!(failed.state, JobState::Failed);
    assert_eq!(failed.reason, "Connection reset by peer");

    // "1,000 Jobs" adds a thousand running jobs at once.
    let bulk = children
        .iter()
        .copied()
        .find(|&id| {
            engine
                .widgets()
                .get_as::<Button>(id)
                .is_some_and(|b| b.get_text() == "1,000 Jobs")
        })
        .unwrap();

    click(&mut engine, &mut state, bulk);
    assert_eq!(model.len(), 1004);
}

#[test]
fn the_diff_view_page_steps_through_changes_and_compares_folders() {
    let (mut engine, mut state) = start_on("Diff View");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let view = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<DiffView>(id).is_some())
        .unwrap();
    let status = children
        .iter()
        .copied()
        .rev()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();
    let button = |engine: &mut Engine<ShowcaseState>, label: &str| {
        children
            .iter()
            .copied()
            .find(|&id| {
                engine
                    .widgets()
                    .get_as::<Button>(id)
                    .is_some_and(|b| b.get_text() == label)
            })
            .unwrap()
    };
    let diff = |engine: &mut Engine<ShowcaseState>| {
        let view = engine.widgets().get_as::<DiffView>(view).unwrap();

        (
            view.get_mode(),
            view.is_folders(),
            view.current_change(),
            view.change_count(),
        )
    };

    // The mockup's file: the import, the two lines in main, and the added line.
    assert_eq!(text(&mut engine, status), "3 changes.");
    assert_eq!(diff(&mut engine), (DiffMode::SideBySide, false, None, 3));

    let next = button(&mut engine, "Next");

    click(&mut engine, &mut state, next);
    click(&mut engine, &mut state, next);
    assert_eq!(text(&mut engine, status), "Change 2 of 3.");

    let inline = button(&mut engine, "Inline");

    click(&mut engine, &mut state, inline);
    assert_eq!(diff(&mut engine), (DiffMode::Inline, false, Some(1), 3));

    let previous = button(&mut engine, "Previous");

    click(&mut engine, &mut state, previous);
    assert_eq!(text(&mut engine, status), "Change 1 of 3.");

    // The two folders: README changed, docs missing, src/dialog.rs and tests new.
    let folders = button(&mut engine, "Folders");

    click(&mut engine, &mut state, folders);
    assert_eq!(diff(&mut engine), (DiffMode::Inline, true, None, 4));
    assert_eq!(text(&mut engine, status), "4 changes.");

    // Clicking the header focuses the view; F7 reaches the first change and Return opens it.
    let origin = engine.widgets().absolute_origin(view);

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 100, origin.y + 10),
    );
    key(&mut engine, &mut state, Key::F(7), Modifiers::empty());
    key(&mut engine, &mut state, Key::Return, Modifiers::empty());

    assert_eq!(text(&mut engine, status), "Open README.md (Changed).");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ChangeReached"))
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("EntryActivated"))
    );
}

#[test]
fn the_record_navigator_page_moves_through_its_records_and_saves_an_edit() {
    let (mut engine, mut state) = start_on("Record Navigator");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let bar = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<RecordNavigator>(id).is_some())
        .unwrap();
    // The record line and the status line are the page's last two texts.
    let texts: Vec<WidgetId> = children
        .iter()
        .rev()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .collect();
    let (status, record) = (texts[0], texts[1]);
    let edit = children
        .iter()
        .copied()
        .find(|&id| {
            engine
                .widgets()
                .get_as::<Button>(id)
                .is_some_and(|b| b.get_text() == "Edit Record")
        })
        .unwrap();
    let origin = engine.widgets().absolute_origin(bar);
    // Next is the third button; Save is the seventh, after the gap between the groups.
    let next = point(origin.x + 58 + 15, origin.y + 13);
    let save = point(origin.x + 187 + 15, origin.y + 13);

    assert_eq!(text(&mut engine, record), "Record 1 of 4: Jane Doe");

    click_at(&mut engine, &mut state, next);
    assert_eq!(text(&mut engine, record), "Record 2 of 4: John Roe");
    assert_eq!(text(&mut engine, status), "Next: Next record");

    click(&mut engine, &mut state, edit);
    assert_eq!(
        text(&mut engine, record),
        "Record 2 of 4: John Roe (editing)"
    );

    click_at(&mut engine, &mut state, save);
    assert_eq!(text(&mut engine, record), "Record 2 of 4: John Roe");
    assert_eq!(text(&mut engine, status), "Save: Save changes");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("RecordCommanded") && line.contains("Save"))
    );
}

#[test]
fn the_help_view_page_follows_a_link_and_goes_back() {
    let (mut engine, mut state) = start_on("Help View");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let help = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<HelpView>(id).is_some())
        .unwrap();
    let status = children
        .iter()
        .rev()
        .copied()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();
    let origin = engine.widgets().absolute_origin(help);
    // The first point on the link to the shortcuts.
    let link = (0..342)
        .step_by(3)
        .flat_map(|y| (151..564).step_by(3).map(move |x| point(x, y)))
        .find(|&at| {
            engine
                .widgets()
                .get_as::<HelpView>(help)
                .unwrap()
                .link_at(at)
                .as_deref()
                == Some("shortcuts")
        })
        .unwrap();

    assert_eq!(text(&mut engine, status), "No page opened yet.");

    click_at(
        &mut engine,
        &mut state,
        point(origin.x + link.x + 1, origin.y + link.y + 1),
    );
    assert_eq!(text(&mut engine, status), "Opened: shortcuts");

    let back = engine
        .widgets()
        .get_as::<HelpView>(help)
        .unwrap()
        .part_list()
        .get("back")
        .unwrap();

    click(&mut engine, &mut state, back);
    assert_eq!(text(&mut engine, status), "Opened: index");
    assert_eq!(
        engine.widgets().get_as::<HelpView>(help).unwrap().title(),
        "Getting started"
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("HelpPageOpened") && line.contains("shortcuts"))
    );
}

#[test]
fn the_rich_text_editor_page_formats_undoes_and_pastes_with_formatting() {
    let (mut engine, mut state) = start_on("Rich Text Editor");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let editors: Vec<WidgetId> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<RichTextEditor>(id).is_some())
        .collect();
    let (notes, reminder) = (editors[0], editors[1]);
    let status = children
        .iter()
        .rev()
        .copied()
        .find(|&id| engine.widgets().get_as::<Text>(id).is_some())
        .unwrap();
    let button = |engine: &mut Engine<ShowcaseState>, name: &str| {
        children
            .iter()
            .copied()
            .find(|&id| {
                engine
                    .widgets()
                    .get_as::<Button>(id)
                    .is_some_and(|b| b.get_text() == name)
            })
            .unwrap()
    };
    let select = |engine: &mut Engine<ShowcaseState>, id: WidgetId, from: usize, to: usize| {
        engine
            .widgets()
            .get_as_mut::<RichTextEditor>(id)
            .unwrap()
            .select(from, to);
    };
    let markdown = |engine: &mut Engine<ShowcaseState>, id: WidgetId| {
        engine
            .widgets()
            .get_as::<RichTextEditor>(id)
            .unwrap()
            .to_markdown()
    };

    assert_eq!(text(&mut engine, status), "Heading 1");

    // Bold on "signed forms", as the mockup's second frame shows.
    select(&mut engine, notes, 24, 36);

    let bold = button(&mut engine, "Bold");

    click(&mut engine, &mut state, bold);
    assert!(markdown(&mut engine, notes).contains("Bring the **signed forms** and the [slides]"));
    assert_eq!(text(&mut engine, status), "Body text, bold");

    // Bullets on the last two paragraphs, then Undo takes the list back and Redo returns it.
    select(&mut engine, notes, 53, 66);

    let bullets = button(&mut engine, "Bullets");

    click(&mut engine, &mut state, bullets);
    assert!(markdown(&mut engine, notes).ends_with("- Agenda\n- Budget"));
    assert_eq!(text(&mut engine, status), "Bullet item");

    let undo = button(&mut engine, "Undo");

    click(&mut engine, &mut state, undo);
    assert!(markdown(&mut engine, notes).ends_with("Agenda\n\nBudget"));
    assert!(markdown(&mut engine, notes).contains("**signed forms**"));

    let redo = button(&mut engine, "Redo");

    click(&mut engine, &mut state, redo);
    assert!(markdown(&mut engine, notes).ends_with("- Agenda\n- Budget"));

    // A link on a selection, reported at the caret.
    select(&mut engine, notes, 53, 59);

    let link = button(&mut engine, "Link");

    click(&mut engine, &mut state, link);
    assert!(markdown(&mut engine, notes).contains("- [Agenda](https://example.com)"));
    assert_eq!(
        text(&mut engine, status),
        "Bullet item, link https://example.com"
    );

    // The button gave the editor the keyboard back: Ctrl+C copies the bold words, and Ctrl+V
    // in the second editor pastes them bold.
    select(&mut engine, notes, 24, 36);
    key(&mut engine, &mut state, Key::Char('c'), Modifiers::CTRL);

    let copied = engine.widgets().take_clipboard_write().unwrap();

    assert_eq!(copied, "signed forms");

    engine.widgets().set_focus(reminder);
    select(&mut engine, reminder, 18, 18);
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Char('v'),
            modifiers: Modifiers::CTRL,
            repeat: false,
        },
        &mut state,
    );
    assert_eq!(engine.widgets().take_paste_requests(), [reminder]);
    engine.widgets().deliver_paste(reminder, copied);
    settle(&mut engine, &mut state);

    assert_eq!(
        markdown(&mut engine, reminder),
        "Do not forget the **signed forms**"
    );

    // An edit from the keyboard is reported, and the status line follows the second editor.
    key(&mut engine, &mut state, Key::Backspace, Modifiers::empty());
    assert_eq!(
        markdown(&mut engine, reminder),
        "Do not forget the **signed form**"
    );
    assert_eq!(text(&mut engine, status), "Body text, bold");
    assert!(log(&state).iter().any(|line| line.contains("TextChanged")));
}

#[test]
fn the_scheduler_page_moves_an_event_by_dragging_and_opens_the_month() {
    let (mut engine, mut state) = start_on("Scheduler");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let scheduler = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<Scheduler>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let origin = engine.widgets().absolute_origin(scheduler);
    let bounds = |engine: &mut Engine<ShowcaseState>, event| {
        engine
            .widgets()
            .get_as::<Scheduler>(scheduler)
            .unwrap()
            .event_bounds(event)
            .unwrap()
    };
    // The demo, event 9, is on Friday the 27th from 11:00 to 12:00.
    let demo = bounds(&mut engine, 9);
    let from = point(origin.x + demo.x + 30, origin.y + demo.y + 20);

    assert_eq!(text(&mut engine, status), "Nothing changed yet.");

    // A day to the left, which is 68 pixels, and an hour up, which is 40.
    drag(
        &mut engine,
        &mut state,
        from,
        point(from.x - 68, from.y - 40),
    );

    assert_eq!(
        text(&mut engine, status),
        "Moved: Demo, 2026-11-26 10:00 for 60 minutes"
    );
    assert_eq!(bounds(&mut engine, 9).x, demo.x - 68);
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ScheduleChanged") && line.contains("Moved"))
    );

    let month = engine.widgets().part(scheduler, "month").unwrap();

    click(&mut engine, &mut state, month);

    assert_eq!(
        engine
            .widgets()
            .get_as::<Scheduler>(scheduler)
            .unwrap()
            .get_view(),
        ScheduleView::Month
    );
    assert_eq!(text(&mut engine, status), "Month: 2026-11-01 to 2026-12-12");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("ScheduleViewChanged"))
    );
}

/// Returns the window position of a port of the Node Graph page's graph.
fn graph_port(
    engine: &mut Engine<ShowcaseState>,
    graph: WidgetId,
    node: u64,
    side: PortSide,
    index: usize,
) -> Point {
    let origin = engine.widgets().absolute_origin(graph);
    let view = engine.widgets().get_as::<NodeGraph>(graph).unwrap();
    let at = view.to_view(
        view.node(node)
            .and_then(|node| node.port_position(side, index))
            .unwrap(),
    );

    // The viewport starts inside the one-pixel border.
    point(origin.x + 1 + at.x, origin.y + 1 + at.y)
}

#[test]
fn the_node_graph_page_wires_only_compatible_ports_undoes_and_loads_500_nodes() {
    let (mut engine, mut state) = start_on("Node Graph");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let graph = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<NodeGraph>(id).is_some())
        .unwrap();
    let buttons: Vec<WidgetId> = children
        .iter()
        .copied()
        .filter(|&id| engine.widgets().get_as::<Button>(id).is_some())
        .collect();
    let status = *children.last().unwrap();
    let wires = |engine: &mut Engine<ShowcaseState>| {
        engine
            .widgets()
            .get_as::<NodeGraph>(graph)
            .unwrap()
            .wires()
            .to_vec()
    };
    // As in the mockup: Number (1) and Text (2) go into Add (3) and Format (4), then Print (5).
    let number_out = graph_port(&mut engine, graph, 1, PortSide::Output, 0);
    let text_out = graph_port(&mut engine, graph, 2, PortSide::Output, 0);
    let add_b = graph_port(&mut engine, graph, 3, PortSide::Input, 1);

    assert_eq!(text(&mut engine, status), "Nothing changed yet.");
    assert_eq!(wires(&mut engine).len(), 4);

    // A text does not go into a number port: nothing changes.
    drag(&mut engine, &mut state, text_out, add_b);

    assert_eq!(wires(&mut engine).len(), 4);
    assert_eq!(text(&mut engine, status), "Nothing changed yet.");

    drag(&mut engine, &mut state, number_out, add_b);

    assert!(wires(&mut engine).contains(&Wire::new(1, 0, 3, 1)));
    assert_eq!(
        text(&mut engine, status),
        "Connected Number.Value to Add.B."
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("GraphEdited") && line.contains("Edit"))
    );

    click(&mut engine, &mut state, buttons[0]);

    assert_eq!(wires(&mut engine).len(), 4);
    assert_eq!(
        text(&mut engine, status),
        "Undo: Disconnected Number.Value from Add.B."
    );

    click(&mut engine, &mut state, buttons[1]);

    assert!(wires(&mut engine).contains(&Wire::new(1, 0, 3, 1)));
    assert_eq!(
        text(&mut engine, status),
        "Redo: Connected Number.Value to Add.B."
    );

    click(&mut engine, &mut state, buttons[2]);

    assert_eq!(
        engine
            .widgets()
            .get_as::<NodeGraph>(graph)
            .unwrap()
            .nodes()
            .len(),
        500
    );
    assert_eq!(text(&mut engine, status), "500 nodes and 499 wires.");

    click(&mut engine, &mut state, buttons[3]);

    assert_eq!(wires(&mut engine).len(), 4);
    assert_eq!(text(&mut engine, status), "Nothing changed yet.");
}

#[test]
fn the_timeline_page_moves_a_bar_by_dragging() {
    let (mut engine, mut state) = start_on("Timeline");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let timeline = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<Timeline>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let origin = engine.widgets().absolute_origin(timeline);
    let bounds = |engine: &mut Engine<ShowcaseState>, item| {
        engine
            .widgets()
            .get_as::<Timeline>(timeline)
            .unwrap()
            .item_bounds(item)
            .unwrap()
    };
    // Design, item 2, from November 9 to 18, at 10 pixels a day.
    let design = bounds(&mut engine, 2);
    let from = point(
        origin.x + design.x + design.w as i32 / 2,
        origin.y + design.y + 7,
    );

    assert_eq!(text(&mut engine, status), "Nothing changed yet.");

    // Two days to the right.
    drag(&mut engine, &mut state, from, point(from.x + 20, from.y));

    assert_eq!(
        text(&mut engine, status),
        "Moved: Design, 2026-11-11 00:00 to 2026-11-20 00:00"
    );
    assert_eq!(bounds(&mut engine, 2).x, design.x + 20);
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("TimelineChanged") && line.contains("Moved"))
    );
}

#[test]
fn the_waveform_page_selects_by_dragging_and_plays() {
    let (mut engine, mut state) = start_on("Waveform");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let waveform = children
        .iter()
        .copied()
        .find(|&id| engine.widgets().get_as::<Waveform>(id).is_some())
        .unwrap();
    let status = *children.last().unwrap();
    let origin = engine.widgets().absolute_origin(waveform);
    let selection = |engine: &mut Engine<ShowcaseState>| {
        engine
            .widgets()
            .get_as::<Waveform>(waveform)
            .unwrap()
            .get_selection()
    };

    // As in the mockup: twenty seconds, two markers, and 6 to 9 seconds selected.
    {
        let shown = engine.widgets().get_as::<Waveform>(waveform).unwrap();

        assert_eq!(shown.duration(), 20.0);
        assert_eq!(shown.channel_count(), 2);
        assert_eq!(shown.get_markers(), [4.0, 12.0]);
    }
    assert_eq!(selection(&mut engine), Some((6.0, 9.0)));
    assert_eq!(text(&mut engine, status), "Selected 6.000 s to 9.000 s.");

    // Drag across the first lane, from about 2 seconds to about 4.
    drag(
        &mut engine,
        &mut state,
        point(origin.x + 61, origin.y + 60),
        point(origin.x + 121, origin.y + 60),
    );

    let (start, end) = selection(&mut engine).unwrap();

    assert!((1.9..2.1).contains(&start) && (3.9..4.1).contains(&end));
    assert_eq!(
        text(&mut engine, status),
        format!("Selected {start:.3} s to {end:.3} s.")
    );

    // The Play button, at the left of the transport bar.
    click_at(
        &mut engine,
        &mut state,
        point(origin.x + 21, origin.y + 225),
    );

    assert!(
        engine
            .widgets()
            .get_as::<Waveform>(waveform)
            .unwrap()
            .is_playing()
    );
    assert_eq!(
        text(&mut engine, status),
        format!("Playing at {start:.3} s.")
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("TransportChanged") && line.contains("Play"))
    );
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("WaveformChanged") && line.contains("Selected"))
    );
}

#[test]
fn the_onscreen_keyboard_page_types_into_the_focused_field_and_follows_the_focus() {
    let (mut engine, mut state) = start_on("On-screen Keyboard");
    let root = state.page_root.unwrap();
    let children = engine.widgets().children_of(root).to_vec();
    let find = |engine: &mut Engine<ShowcaseState>,
                wanted: fn(&mut Engine<ShowcaseState>, WidgetId) -> bool| {
        children
            .iter()
            .copied()
            .filter(|&id| wanted(engine, id))
            .collect::<Vec<_>>()
    };
    let fields = find(&mut engine, |engine, id| {
        engine.widgets().get_as::<TextField>(id).is_some()
    });
    let keyboards = find(&mut engine, |engine, id| {
        engine.widgets().get_as::<OnscreenKeyboard>(id).is_some()
    });
    let check = find(&mut engine, |engine, id| {
        engine.widgets().get_as::<CheckBox>(id).is_some()
    })[0];
    let (name, amount) = (fields[0], fields[1]);
    let (keypad, keyboard) = (keyboards[0], keyboards[1]);
    // The status line is the last text the page built.
    let status = *children.last().unwrap();
    let hidden = |engine: &mut Engine<ShowcaseState>| {
        engine
            .widgets()
            .get_as::<OnscreenKeyboard>(keyboard)
            .unwrap()
            .is_hidden()
    };
    // The center of a key: `from` and `width` in key widths, 48 pixels each, rows 46 apart.
    let key =
        |engine: &mut Engine<ShowcaseState>, id: WidgetId, row: i32, from: f64, width: f64| {
            let origin = engine.widgets().absolute_origin(id);

            point(
                origin.x + (4.0 + (from + width / 2.0) * 48.0 - 2.0) as i32,
                origin.y + 4 + row * 46 + 21,
            )
        };

    // As in the mockup: the keyboard waits for a field to have the focus.
    assert!(hidden(&mut engine));

    click(&mut engine, &mut state, name);
    assert!(!hidden(&mut engine));

    // Shift, J, then a, as the mockup types "Ja".
    for (row, from, width) in [(2, 0.0, 1.25), (1, 6.5, 1.0), (1, 0.5, 1.0)] {
        let at = key(&mut engine, keyboard, row, from, width);

        click_at(&mut engine, &mut state, at);
    }

    assert_eq!(
        engine.widgets().get_as::<TextField>(name).unwrap().text(),
        "Ja"
    );
    assert_eq!(engine.widgets().focused(), Some(name));

    // The keypad types 7 into the Amount field.
    click(&mut engine, &mut state, amount);

    let seven = key(&mut engine, keypad, 0, 0.0, 1.0);

    click_at(&mut engine, &mut state, seven);
    assert_eq!(text(&mut engine, status), "Name: Ja. Amount: 7.");
    assert!(
        log(&state)
            .iter()
            .any(|line| line.contains("KeyTapped") && line.contains("Char('7')"))
    );

    // Unchecking the box stops following the focus: the keyboard stays shown.
    click(&mut engine, &mut state, check);
    assert!(!hidden(&mut engine));
    assert!(
        !engine
            .widgets()
            .get_as::<OnscreenKeyboard>(keyboard)
            .unwrap()
            .is_following_focus()
    );
}
