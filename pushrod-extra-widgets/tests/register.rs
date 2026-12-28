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
//! as before, and that a form mixing standard and extra widgets loads.

use pushrod::action::Shortcut;
use pushrod::color::Color;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, FormWriter, ObjectRecord, Property};
use pushrod::geometry::size;
use pushrod::input::{Key, Modifiers};
use pushrod::properties::Property as LiveProperty;
use pushrod::registry::{Properties, PropertyValue, WidgetRegistry};
use pushrod::widget::Widget;
use pushrod_extra_widgets::accordion::Accordion;
use pushrod_extra_widgets::activity_list::ActivityList;
use pushrod_extra_widgets::calendar::{Calendar, CalendarMode, Date};
use pushrod_extra_widgets::canvas_view::{CanvasGrid, CanvasView};
use pushrod_extra_widgets::character_picker::CharacterPicker;
use pushrod_extra_widgets::charts::{Chart, DonutChart, Series};
use pushrod_extra_widgets::check_list::CheckList;
use pushrod_extra_widgets::column_browser::ColumnBrowser;
use pushrod_extra_widgets::data_grid::{CellEditor, DataGrid};
use pushrod_extra_widgets::date_picker::DatePicker;
use pushrod_extra_widgets::dial::{Dial, Gauge};
use pushrod_extra_widgets::diff_view::{Change, DiffMode, DiffView};
use pushrod_extra_widgets::dock_layout::{DockArea, DockLayout, PanePlace};
use pushrod_extra_widgets::drawer::{Drawer, DrawerSide};
use pushrod_extra_widgets::editable_list::EditableList;
use pushrod_extra_widgets::help_view::HelpView;
use pushrod_extra_widgets::hex_view::{EditMode, HexView};
use pushrod_extra_widgets::icon_grid::IconGrid;
use pushrod_extra_widgets::input_dialog::InputDialog;
use pushrod_extra_widgets::level_indicator::{LevelIndicator, LevelStyle, TextPlacement};
use pushrod_extra_widgets::log_view::LogView;
use pushrod_extra_widgets::new_password::NewPassword;
use pushrod_extra_widgets::node_graph::NodeGraph;
use pushrod_extra_widgets::onscreen_keyboard::{KeyboardLayout, OnscreenKeyboard};
use pushrod_extra_widgets::pagination::Pagination;
use pushrod_extra_widgets::path_field::PathField;
use pushrod_extra_widgets::popover::{Popover, Side};
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_extra_widgets::range_slider::RangeSlider;
use pushrod_extra_widgets::rating::Rating;
use pushrod_extra_widgets::record_navigator::{RecordCommand, RecordNavigator};
use pushrod_extra_widgets::rich_text_editor::RichTextEditor;
use pushrod_extra_widgets::rich_text_view::RichTextView;
use pushrod_extra_widgets::rule_editor::{Field, RuleEditor};
use pushrod_extra_widgets::ruler::{Ruler, RulerUnit};
use pushrod_extra_widgets::scheduler::{ScheduleView, Scheduler};
use pushrod_extra_widgets::segmented_control::{SegmentMode, SegmentedControl};
use pushrod_extra_widgets::shortcut_field::ShortcutField;
use pushrod_extra_widgets::sidebar::Sidebar;
use pushrod_extra_widgets::sparkline::Sparkline;
use pushrod_extra_widgets::stepper::Stepper;
use pushrod_extra_widgets::terminal_view::{CursorStyle, TerminalView};
use pushrod_extra_widgets::time_field::{DateTimeField, Time, TimeField};
use pushrod_extra_widgets::timeline::{Timeline, TimelineZoom};
use pushrod_extra_widgets::token_field::TokenField;
use pushrod_extra_widgets::tool_palette::{ToolLayout, ToolMode, ToolPalette};
use pushrod_extra_widgets::tree_view::TreeView;
use pushrod_extra_widgets::waveform::Waveform;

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

#[test]
fn register_adds_every_extra_widget() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    assert_eq!(
        names(&registry),
        vec![
            "extra.about_dialog",
            "extra.accordion",
            "extra.activity_list",
            "extra.breadcrumb_bar",
            "extra.calendar",
            "extra.canvas_view",
            "extra.character_picker",
            "extra.charts",
            "extra.check_list",
            "extra.color_picker",
            "extra.color_well",
            "extra.column_browser",
            "extra.command_palette",
            "extra.data_grid",
            "extra.date_picker",
            "extra.date_time_field",
            "extra.dial",
            "extra.diff_view",
            "extra.dock_layout",
            "extra.document_tabs",
            "extra.donut_chart",
            "extra.drag_value",
            "extra.drawer",
            "extra.dual_list",
            "extra.editable_list",
            "extra.filter_field",
            "extra.find_bar",
            "extra.font_button",
            "extra.font_chooser",
            "extra.gauge",
            "extra.help_view",
            "extra.hex_view",
            "extra.icon_grid",
            "extra.image_viewer",
            "extra.image_well",
            "extra.input_dialog",
            "extra.level_indicator",
            "extra.log_view",
            "extra.menu_button",
            "extra.new_password",
            "extra.node_graph",
            "extra.onscreen_keyboard",
            "extra.pagination",
            "extra.path_field",
            "extra.popover",
            "extra.progress_dialog",
            "extra.property_grid",
            "extra.range_slider",
            "extra.rating",
            "extra.recent_files_menu",
            "extra.record_navigator",
            "extra.rich_text_editor",
            "extra.rich_text_view",
            "extra.rule_editor",
            "extra.ruler",
            "extra.scheduler",
            "extra.segmented_control",
            "extra.settings_dialog",
            "extra.shortcut_field",
            "extra.shortcuts_editor",
            "extra.sidebar",
            "extra.sparkline",
            "extra.split_button",
            "extra.stepper",
            "extra.task_dialog",
            "extra.terminal_view",
            "extra.time_field",
            "extra.timeline",
            "extra.toasts",
            "extra.token_field",
            "extra.tool_palette",
            "extra.tree_view",
            "extra.waveform",
            "extra.wizard"
        ]
    );
    assert_eq!(
        registry
            .default_event("extra.property_grid")
            .map(|e| e.name),
        Some("PropertyChanged")
    );
    assert_eq!(
        registry
            .default_event("extra.breadcrumb_bar")
            .map(|e| e.name),
        Some("SegmentActivated")
    );
    assert_eq!(
        registry.default_event("extra.tool_palette").map(|e| e.name),
        Some("ToolSelectionChanged")
    );
    assert_eq!(
        registry
            .default_event("extra.segmented_control")
            .map(|e| e.name),
        Some("SelectionChanged")
    );
    assert_eq!(
        registry.default_event("extra.dial").map(|e| e.name),
        Some("ValueChanged")
    );
    assert_eq!(
        registry.default_event("extra.stepper").map(|e| e.name),
        Some("ValueChanged")
    );
    assert_eq!(
        registry.default_event("extra.canvas_view").map(|e| e.name),
        Some("SelectionChanged")
    );
    assert_eq!(
        registry
            .default_event("extra.command_palette")
            .map(|e| e.name),
        Some("CommandRun")
    );
    assert_eq!(
        registry.default_event("extra.popover").map(|e| e.name),
        Some("PopoverClosed")
    );
    assert_eq!(
        registry.default_event("extra.drawer").map(|e| e.name),
        Some("DrawerCollapsed")
    );
    assert_eq!(
        registry.default_event("extra.log_view").map(|e| e.name),
        Some("LineActivated")
    );
    assert_eq!(
        registry.default_event("extra.drag_value").map(|e| e.name),
        Some("ValueChanged")
    );
    assert_eq!(
        registry
            .default_event("extra.rich_text_view")
            .map(|e| e.name),
        Some("LinkActivated")
    );
}

#[test]
fn registered_color_widgets_take_their_value_and_model() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let blue = Color::RGB(50, 80, 160);

    for name in ["extra.color_picker", "extra.color_well"] {
        assert_eq!(
            registry.default_event(name).map(|e| e.name),
            Some("ColorChanged")
        );

        let properties = Properties::new()
            .with_text("model", "hsv")
            .with_color("value", blue);
        let made = registry.create(name, &properties).unwrap().properties();

        assert!(made.contains(&LiveProperty::color("value", blue)), "{name}");
        assert!(made.contains(&LiveProperty::text("model", "hsv")), "{name}");
        assert!(
            registry
                .create(name, &Properties::new().with_text("model", "cmyk"))
                .is_err()
        );
    }
}

#[test]
fn registered_font_widgets_take_their_font() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    for name in ["extra.font_button", "extra.font_chooser"] {
        assert_eq!(
            registry.default_event(name).map(|e| e.name),
            Some("FontChanged")
        );

        let properties = Properties::new()
            .with_text("font_family", "Serif")
            .with_int("font_size", 18)
            .with_text("font_style", "bold");
        let made = registry.create(name, &properties).unwrap().properties();

        for property in [
            LiveProperty::text("font_family", "Serif"),
            LiveProperty::int("font_size", 18),
            LiveProperty::text("font_style", "bold"),
        ] {
            assert!(made.contains(&property), "{name}: {property:?}");
        }

        for properties in [
            Properties::new().with_text("font_style", "oblique"),
            Properties::new().with_int("font_size", 0),
        ] {
            assert!(registry.create(name, &properties).is_err());
        }
    }
}

#[test]
fn a_form_using_a_drawer_loads_its_side_title_width_and_state() {
    let mut file = FormFile::new();
    let mut drawer = ObjectRecord::new("extra.drawer");

    (drawer.width, drawer.height) = (400, 200);
    for (name, value) in [
        ("side", FormValue::Text("right".into())),
        ("title", FormValue::Text("Inspector".into())),
        ("width", FormValue::Int(180)),
        ("collapsed", FormValue::Bool(true)),
    ] {
        drawer.properties.push(Property::named(name, value));
    }

    let drawer_number = file.add_object(None, drawer);
    file.add_form("main", drawer_number);

    let mut engine: Engine<()> = Engine::new(size(400, 200), 30);
    let registry = engine.widget_registry();

    pushrod_widgets::register(registry);
    pushrod_extra_widgets::register(registry);

    let form = engine.load_form(&file, "main").unwrap();
    let id = form.id(drawer_number).unwrap();
    let loaded = engine.widgets().get_as::<Drawer>(id).unwrap();

    assert_eq!(loaded.side(), DrawerSide::Right);
    assert_eq!(loaded.get_title(), "Inspector");
    assert_eq!(loaded.get_width(), 180);
    assert!(loaded.is_collapsed());
    assert!(loaded.work_area().is_some());
}

#[test]
fn a_drawer_with_an_unknown_side_is_refused() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry.create("extra.drawer", &Properties::new().with_text("side", "top"));

    assert!(made.is_err());
}

#[test]
fn a_form_using_an_extra_widget_loads_and_the_popover_opens() {
    let mut file = FormFile::new();
    let mut panel = ObjectRecord::new("pushrod.panel");

    (panel.width, panel.height) = (320, 200);
    let root = file.add_object(None, panel);
    let mut due = ObjectRecord::new("pushrod.button");

    (due.x, due.y, due.width, due.height) = (20, 20, 120, 24);
    due.properties
        .push(Property::named("text", FormValue::Text("Due".into())));
    let due_number = file.add_object(Some(root), due);
    let mut popover = ObjectRecord::new("extra.popover");

    (popover.width, popover.height) = (180, 100);
    popover
        .properties
        .push(Property::named("modal", FormValue::Bool(true)));
    let popover_number = file.add_object(Some(root), popover);
    file.add_form("main", root);

    let mut engine: Engine<()> = Engine::new(size(320, 200), 30);
    let registry = engine.widget_registry();

    pushrod_widgets::register(registry);
    pushrod_extra_widgets::register(registry);

    let form = engine.load_form(&file, "main").unwrap();
    let (due, popover) = (
        form.id(due_number).unwrap(),
        form.id(popover_number).unwrap(),
    );
    let loaded = engine.widgets().get_as_mut::<Popover>(popover).unwrap();

    assert!(loaded.is_modal());
    assert!(loaded.is_hidden());
    assert!(loaded.content().is_some());

    loaded.set_anchor(due);
    Popover::open(engine.widgets(), popover).unwrap();

    let opened = engine.widgets().get_as::<Popover>(popover).unwrap();

    assert!(opened.is_open());
    assert_eq!(opened.side(), Side::Below);
    assert_eq!(engine.widgets().top_modal_popup(), Some(popover));
}

#[test]
fn a_registered_command_palette_takes_its_top_and_starts_closed() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.command_palette",
            &Properties::new().with_int("top", 22),
        )
        .unwrap();

    assert!(made.is_hidden());
    assert_eq!(
        made.get_size().w,
        pushrod_extra_widgets::command_palette::WIDTH
    );
}

#[test]
fn a_registered_tool_palette_takes_its_layout_mode_and_cell_size() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.tool_palette",
            &Properties::new()
                .with_text("layout", "grid")
                .with_int("columns", 4)
                .with_int("cell_size", 24)
                .with_text("mode", "drag"),
        )
        .unwrap();
    let palette = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<ToolPalette>()
        .unwrap();

    assert_eq!(palette.get_layout(), ToolLayout::Grid { columns: 4 });
    assert_eq!(palette.get_mode(), ToolMode::Drag);
    assert_eq!(palette.get_cell_size(), 24);
    assert!(palette.is_empty());
}

#[test]
fn a_tool_palette_with_an_unknown_layout_or_mode_is_refused() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    for properties in [
        Properties::new().with_text("layout", "table"),
        Properties::new().with_text("mode", "hover"),
    ] {
        assert!(registry.create("extra.tool_palette", &properties).is_err());
    }
}

#[test]
fn a_registered_canvas_view_takes_its_content_size_zoom_grid_and_snap() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.canvas_view",
            &Properties::new()
                .with_int("content_width", 1200)
                .with_int("content_height", 900)
                .with_float("zoom", 2.0)
                .with_text("grid", "lines")
                .with_int("grid_spacing", 10)
                .with_bool("snap", true),
        )
        .unwrap();
    let canvas = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<CanvasView>()
        .unwrap();

    assert_eq!(canvas.content_size(), size(1200, 900));
    assert_eq!(canvas.get_zoom(), 2.0);
    assert_eq!(canvas.get_grid(), CanvasGrid::Lines { spacing: 10 });
    assert!(canvas.snaps());
    assert!(canvas.is_empty());

    let plain = registry
        .create("extra.canvas_view", &Properties::new())
        .unwrap();
    let plain = (plain.as_ref() as &dyn std::any::Any)
        .downcast_ref::<CanvasView>()
        .unwrap();

    assert_eq!(plain.content_size(), size(800, 600));
    assert_eq!(plain.get_grid(), CanvasGrid::None);
}

#[test]
fn a_canvas_view_with_an_unknown_grid_is_refused() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry.create(
        "extra.canvas_view",
        &Properties::new().with_text("grid", "squares"),
    );

    assert!(made.is_err());
}

#[test]
fn a_registered_property_grid_takes_its_divider_and_starts_empty() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.property_grid",
            &Properties::new().with_int("divider", 90),
        )
        .unwrap();
    let grid = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<PropertyGrid>()
        .unwrap();

    assert_eq!(grid.get_divider(), 90);
    assert!(grid.properties().is_empty());
}

#[test]
fn a_form_using_a_log_view_loads_its_limit_wrapping_and_stamps() {
    let mut file = FormFile::new();
    let mut log = ObjectRecord::new("extra.log_view");

    (log.width, log.height) = (400, 200);
    for (name, value) in [
        ("max_lines", FormValue::Int(5)),
        ("wrap", FormValue::Bool(true)),
        ("timestamps", FormValue::Bool(true)),
    ] {
        log.properties.push(Property::named(name, value));
    }

    let log_number = file.add_object(None, log);
    file.add_form("main", log_number);

    let mut engine: Engine<()> = Engine::new(size(400, 200), 30);
    let registry = engine.widget_registry();

    pushrod_widgets::register(registry);
    pushrod_extra_widgets::register(registry);

    let form = engine.load_form(&file, "main").unwrap();
    let id = form.id(log_number).unwrap();
    let loaded = engine.widgets().get_as::<LogView>(id).unwrap();

    assert_eq!(loaded.max_lines(), 5);
    assert!(loaded.get_wrap());
    assert!(loaded.get_timestamps());
}

#[test]
fn the_registry_makes_a_rich_text_view_from_markdown() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.rich_text_view",
            &Properties::new()
                .with_text("markdown", "# Help\n\nPress **Save**.")
                .with_bool("open_links", false),
        )
        .unwrap();
    let view = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<RichTextView>()
        .unwrap();

    assert_eq!(view.text(), "Help\nPress Save.");
    assert!(!view.get_open_links());

    let empty = registry
        .create("extra.rich_text_view", &Properties::new())
        .unwrap();
    let empty = (empty.as_ref() as &dyn std::any::Any)
        .downcast_ref::<RichTextView>()
        .unwrap();

    assert!(empty.get_blocks().is_empty());
    assert!(empty.get_open_links());
}

#[test]
fn a_registered_segmented_control_takes_its_segments_mode_and_sizing() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.segmented_control",
            &Properties::new()
                .with_text("segments", "Day\nWeek")
                .with_text("mode", "many")
                .with_bool("fit_labels", true),
        )
        .unwrap();
    let control = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<SegmentedControl>()
        .unwrap();

    assert_eq!(control.get_mode(), SegmentMode::Many);
    assert_eq!(control.get_segment(1).map(|s| s.get_text()), Some("Week"));
    assert!(control.get_segment(2).is_none());
    assert!(
        registry
            .create(
                "extra.segmented_control",
                &Properties::new().with_text("mode", "some")
            )
            .is_err()
    );
}

#[test]
fn a_registered_stepper_takes_its_range_step_value_and_wrapping() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.stepper",
            &Properties::new()
                .with_float("min", 1.0)
                .with_float("max", 12.0)
                .with_float("step", 2.0)
                .with_float("value", 3.0)
                .with_bool("wraps", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let stepper = widget.downcast_ref::<Stepper>().unwrap();

    assert_eq!(stepper.range(), (1.0, 12.0));
    assert_eq!(stepper.get_step(), 2.0);
    assert_eq!(stepper.get_value(), 3.0);
    assert!(stepper.get_wraps());
}

#[test]
fn a_registered_level_indicator_takes_its_range_thresholds_and_look() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.level_indicator",
            &Properties::new()
                .with_float("max", 5.0)
                .with_float("value", 4.0)
                .with_float("warning", 3.5)
                .with_float("critical", 4.5)
                .with_int("segments", 5)
                .with_text("text", "4 of 5")
                .with_text("text_placement", "beside")
                .with_bool("editable", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let indicator = widget.downcast_ref::<LevelIndicator>().unwrap();

    assert_eq!(indicator.range(), (0.0, 5.0));
    assert_eq!(indicator.get_value(), 4.0);
    assert_eq!(indicator.get_warning(), Some(3.5));
    assert_eq!(indicator.get_critical(), Some(4.5));
    assert_eq!(indicator.get_level_style(), LevelStyle::Discrete(5));
    assert_eq!(indicator.get_text(), "4 of 5");
    assert_eq!(indicator.get_text_placement(), TextPlacement::Beside);
    assert!(indicator.is_editable());
    assert!(
        registry
            .create(
                "extra.level_indicator",
                &Properties::new().with_text("text_placement", "above"),
            )
            .is_err()
    );
    assert_eq!(
        registry
            .default_event("extra.level_indicator")
            .map(|e| e.name),
        Some("ValueChanged")
    );
}

#[test]
fn a_registered_pagination_takes_its_pages_and_rows() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.pagination",
            &Properties::new()
                .with_int("page", 5)
                .with_int("pages", 20)
                .with_int("rows_per_page", 25),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let pager = widget.downcast_ref::<Pagination>().unwrap();

    assert_eq!((pager.get_page(), pager.get_pages()), (5, 20));
    assert_eq!(pager.get_rows_per_page(), Some(25));
    assert_eq!(
        registry.default_event("extra.pagination").map(|e| e.name),
        Some("PageChanged")
    );
}

#[test]
fn a_registered_rating_takes_its_stars_and_mode() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.rating",
            &Properties::new()
                .with_float("value", 7.5)
                .with_int("max", 10)
                .with_bool("half_steps", true)
                .with_bool("read_only", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let stars = widget.downcast_ref::<Rating>().unwrap();

    assert_eq!((stars.get_value(), stars.get_max()), (7.5, 10));
    assert!(stars.is_half_steps() && stars.is_read_only());
    assert_eq!(
        registry.default_event("extra.rating").map(|e| e.name),
        Some("RatingChanged")
    );
}

#[test]
fn a_registered_sparkline_takes_its_values_and_look() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.sparkline",
            &Properties::new()
                .with_text("values", "3, 5 4")
                .with_bool("bars", true)
                .with_bool("min_max", true)
                .with_float("reference", 4.0)
                .with_text("range", "12, 0"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let sparkline = widget.downcast_ref::<Sparkline>().unwrap();

    assert_eq!(sparkline.get_values(), [3.0, 5.0, 4.0]);
    assert!(sparkline.is_bars());
    assert!(sparkline.has_min_max());
    assert_eq!(sparkline.get_reference(), Some(4.0));
    assert_eq!(sparkline.get_range(), Some((0.0, 12.0)));

    for (name, text) in [("values", "3, x"), ("range", "1")] {
        assert!(
            registry
                .create("extra.sparkline", &Properties::new().with_text(name, text))
                .is_err(),
            "{name}"
        );
    }
}

#[test]
fn registered_charts_take_their_series_slices_and_look() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.charts",
            &Properties::new()
                .with_text("categories", "Jun\nJul")
                .with_text("lines", "orders: 12, 18")
                .with_text("bars", "returns: 8, 10")
                .with_bool("stacked", true)
                .with_bool("legend", true)
                .with_text("range", "0, 40"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let chart = widget.downcast_ref::<Chart>().unwrap();

    assert_eq!(chart.get_categories(), ["Jun", "Jul"]);
    assert!(matches!(chart.get_series()[0], Series::Line(_)));
    assert!(matches!(chart.get_series()[1], Series::Bar(_)));
    assert_eq!(chart.get_series()[1].values(), [8.0, 10.0]);
    assert!(chart.is_stacked() && chart.has_legend() && !chart.is_table());
    assert_eq!(chart.get_range(), Some((0.0, 40.0)));
    assert_eq!(
        registry.default_event("extra.charts").map(|e| e.name),
        Some("PointClicked")
    );

    let widget = registry
        .create(
            "extra.donut_chart",
            &Properties::new()
                .with_text("slices", "Hardware: 45\nSoftware: 30")
                .with_bool("legend", false)
                .with_bool("table", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let donut = widget.downcast_ref::<DonutChart>().unwrap();

    assert_eq!(donut.get_slices().len(), 2);
    assert!(!donut.has_legend() && donut.is_table());
    assert_eq!(
        registry.default_event("extra.donut_chart").map(|e| e.name),
        Some("SliceClicked")
    );

    for (kind, name, text) in [
        ("extra.charts", "lines", "orders: many"),
        ("extra.charts", "range", "1"),
        ("extra.donut_chart", "slices", "Hardware"),
    ] {
        assert!(
            registry
                .create(kind, &Properties::new().with_text(name, text))
                .is_err(),
            "{kind} {name}"
        );
    }
}

#[test]
fn a_registered_dock_layout_takes_its_panes() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.dock_layout",
            &Properties::new()
                .with_text(
                    "panes",
                    "left project: Project\ncenter editor: main.rs\nbottom output: Output",
                )
                .with_text("closable", "editor"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let dock = widget.downcast_ref::<DockLayout>().unwrap();

    assert_eq!(dock.pane_count(), 3);
    assert_eq!(dock.pane_index("output"), Some(2));
    assert_eq!(dock.pane_title(1), Some("main.rs"));
    assert_eq!(dock.place(0), Some(PanePlace::Docked(DockArea::Left)));
    assert_eq!(dock.active(DockArea::Bottom), Some(2));
    assert_eq!(
        registry.default_event("extra.dock_layout").map(|e| e.name),
        Some("PaneMoved")
    );

    // Without properties, it is an empty layout for the application to fill.
    let empty = registry
        .create("extra.dock_layout", &Properties::new())
        .unwrap();
    let empty: &dyn std::any::Any = empty.as_ref();

    assert_eq!(empty.downcast_ref::<DockLayout>().unwrap().pane_count(), 0);

    for (name, text) in [
        ("panes", "project: Project"),
        ("panes", "middle project: Project"),
        ("closable", "missing"),
    ] {
        assert!(
            registry
                .create(
                    "extra.dock_layout",
                    &Properties::new().with_text(name, text)
                )
                .is_err(),
            "{name}"
        );
    }
}

#[test]
fn a_registered_dial_takes_its_range_step_value_and_look() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.dial",
            &Properties::new()
                .with_float("min", 0.0)
                .with_float("max", 360.0)
                .with_float("step", 15.0)
                .with_float("value", 390.0)
                .with_bool("wrapping", true)
                .with_int("notches", 8)
                .with_bool("show_value", true)
                .with_text("prefix", "Angle"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let dial = widget.downcast_ref::<Dial>().unwrap();

    assert_eq!(dial.range(), (0.0, 360.0));
    assert_eq!(dial.get_step(), 15.0);
    assert_eq!(dial.get_value(), 30.0);
    assert!(dial.is_wrapping());
    assert_eq!(dial.get_notches(), 8);
    assert!(dial.shows_value());
    assert_eq!(dial.get_prefix(), "Angle");
}

#[test]
fn a_registered_range_slider_takes_its_range_values_gap_and_look() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.range_slider",
            &Properties::new()
                .with_float("min", 10.0)
                .with_float("max", 50.0)
                .with_float("low", 20.0)
                .with_float("high", 22.0)
                .with_float("step", 1.0)
                .with_float("min_gap", 5.0)
                .with_float("ticks", 10.0)
                .with_bool("show_value", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let slider = widget.downcast_ref::<RangeSlider>().unwrap();

    assert_eq!(slider.range(), (10.0, 50.0));
    assert_eq!(slider.get_values(), (20.0, 25.0));
    assert_eq!(slider.get_step(), 1.0);
    assert_eq!(slider.get_min_gap(), 5.0);
    assert_eq!(
        registry.default_event("extra.range_slider").map(|e| e.name),
        Some("RangeChanged")
    );
}

#[test]
fn a_registered_calendar_takes_its_mode_dates_and_marks() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let november = |day| Date::new(2026, 11, day).unwrap();
    let widget = registry
        .create(
            "extra.calendar",
            &Properties::new()
                .with_text("mode", "range")
                .with_text("min", "2026-10-05")
                .with_text("start", "2026-11-09")
                .with_text("end", "2026-11-13")
                .with_text("month", "2026-12-01")
                .with_text("marks", "2026-11-03\n2026-11-18"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let calendar = widget.downcast_ref::<Calendar>().unwrap();

    assert_eq!(calendar.get_mode(), CalendarMode::Range);
    assert_eq!(calendar.limits(), (Date::new(2026, 10, 5), None));
    assert_eq!(calendar.get_selection(), Some((november(9), november(13))));
    assert_eq!(calendar.get_month(), Date::new(2026, 12, 1).unwrap());
    assert_eq!(calendar.get_marks(), [november(3), november(18)]);
    assert_eq!(
        registry.default_event("extra.calendar").map(|e| e.name),
        Some("DateSelected")
    );
    assert!(
        registry
            .create(
                "extra.calendar",
                &Properties::new().with_text("start", "tomorrow")
            )
            .is_err()
    );
}

#[test]
fn a_registered_date_picker_takes_its_format_limits_and_value() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.date_picker",
            &Properties::new()
                .with_text("format", "dd.mm.yyyy")
                .with_text("max", "2026-11-20")
                .with_text("value", "2026-11-24"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let picker = widget.downcast_ref::<DatePicker>().unwrap();

    assert_eq!(picker.get_value(), Date::new(2026, 11, 20));
    assert_eq!(picker.limits(), (None, Date::new(2026, 11, 20)));
    assert_eq!(
        registry.default_event("extra.date_picker").map(|e| e.name),
        Some("ValueChanged")
    );
}

#[test]
fn registered_time_fields_take_their_format_and_value() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let properties = |value: &str| {
        Properties::new()
            .with_text("format", "24")
            .with_bool("seconds", true)
            .with_int("step", 15)
            .with_text("value", value)
    };
    let widget = registry
        .create("extra.time_field", &properties("21:05:30"))
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let field = widget.downcast_ref::<TimeField>().unwrap();

    assert_eq!(field.get_value(), Time::new(21, 5, 30).unwrap());

    let widget = registry
        .create("extra.date_time_field", &properties("2026-11-24 09:45"))
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let field = widget.downcast_ref::<DateTimeField>().unwrap();

    assert_eq!(
        field.get_value(),
        (
            Date::new(2026, 11, 24).unwrap(),
            Time::new(9, 45, 0).unwrap()
        )
    );
    assert_eq!(
        registry.default_event("extra.time_field").map(|e| e.name),
        Some("ValueChanged")
    );
    assert!(
        registry
            .create("extra.time_field", &properties("noon"))
            .is_err()
    );
}

#[test]
fn a_registered_toast_host_takes_its_corner_and_limit() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.toasts",
            &Properties::new()
                .with_text("corner", "top_left")
                .with_int("max", 2),
        )
        .unwrap();
    let listed = widget.properties();

    assert!(listed.contains(&LiveProperty::text("corner", "top_left")));
    assert!(listed.contains(&LiveProperty::int("max", 2)));
    assert_eq!(
        registry.default_event("extra.toasts").map(|e| e.name),
        Some("ToastClosed")
    );

    for wrong in [
        Properties::new().with_text("corner", "middle"),
        Properties::new().with_int("max", 0),
    ] {
        assert!(registry.create("extra.toasts", &wrong).is_err());
    }
}

#[test]
fn a_registered_token_field_takes_its_tokens_split_at_its_separators() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.token_field",
            &Properties::new()
                .with_text("tokens", "rust; gui, widgets;")
                .with_text("separators", ";")
                .with_bool("unique", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let field = widget.downcast_ref::<TokenField>().unwrap();

    assert_eq!(field.get_tokens(), ["rust", "gui, widgets"]);
    assert_eq!(
        registry.default_event("extra.token_field").map(|e| e.name),
        Some("TokensChanged")
    );
    assert!(
        registry
            .create(
                "extra.token_field",
                &Properties::new().with_text("unique", "sometimes")
            )
            .is_err()
    );
}

#[test]
fn a_registered_tree_view_takes_its_items_and_columns() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.tree_view",
            &Properties::new()
                .with_text("items", "Documents\n\tq3.txt\t12 KB\nPictures")
                .with_text("columns", "Name, Size")
                .with_text("selection_mode", "multiple")
                .with_int("row_height", 24)
                .with_bool("draggable", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let view = widget.downcast_ref::<TreeView>().unwrap();

    assert_eq!(view.shown_items(), [0, 2]);
    assert_eq!(view.columns().len(), 2);
    assert_eq!(
        registry.default_event("extra.tree_view").map(|e| e.name),
        Some("SelectionChanged")
    );
    assert!(
        registry
            .create(
                "extra.tree_view",
                &Properties::new().with_text("selection_mode", "some")
            )
            .is_err()
    );
}

#[test]
fn a_registered_path_field_takes_its_kind_and_path() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.path_field",
            &Properties::new()
                .with_text("kind", "folder")
                .with_text("path", "no-such-folder")
                .with_bool("must_exist", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let field = widget.downcast_ref::<PathField>().unwrap();

    assert_eq!(field.get_path(), std::path::Path::new("no-such-folder"));
    assert!(field.is_missing());
    assert!(
        registry
            .create(
                "extra.path_field",
                &Properties::new().with_text("kind", "socket")
            )
            .is_err()
    );
}

#[test]
fn a_registered_column_browser_takes_its_items_and_column_width() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.column_browser",
            &Properties::new()
                .with_text("items", "Documents\n\tq3.txt\nPictures")
                .with_int("column_width", 180),
        )
        .unwrap();
    let mut made: Box<dyn std::any::Any> = made;
    let browser = made.downcast_mut::<ColumnBrowser>().unwrap();

    assert_eq!(browser.get_column_width(), 180);
    assert!(browser.select_path(&[0, 1]));
    assert_eq!(browser.selected_texts(), ["Documents", "q3.txt"]);
    assert_eq!(
        registry
            .default_event("extra.column_browser")
            .map(|e| e.name),
        Some("SelectionChanged")
    );
    assert!(
        registry
            .create(
                "extra.column_browser",
                &Properties::new().with_int("column_width", 2)
            )
            .is_err()
    );
}

#[test]
fn a_registered_check_list_takes_its_items_and_header() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.check_list",
            &Properties::new()
                .with_text("items", "Documents\nPictures")
                .with_text("header", "Include all"),
        )
        .unwrap();
    let list = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<CheckList>()
        .unwrap();
    let header = list
        .properties()
        .into_iter()
        .find(|p| p.name == "header")
        .unwrap();

    assert!(matches!(header.value, PropertyValue::Text(ref t) if t == "Include all"));
    assert!(!list.is_checked(1));
    assert_eq!(
        registry.default_event("extra.check_list").map(|e| e.name),
        Some("CheckChanged")
    );
}

#[test]
fn a_registered_accordion_takes_its_sections_and_modes() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.accordion",
            &Properties::new()
                .with_text("sections", "Shapes\nText\nColors")
                .with_bool("multiple", true)
                .with_int("open", 2),
        )
        .unwrap();
    let accordion = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<Accordion>()
        .unwrap();

    assert!(!accordion.is_open(0));
    assert!(accordion.is_open(2));
    assert_eq!(
        registry.default_event("extra.accordion").map(|e| e.name),
        Some("SectionChanged")
    );
}

#[test]
fn a_written_accordion_loads_with_its_sections_and_open_one() {
    for open in [Some(1), None] {
        let mut built: Engine<()> = Engine::new(size(320, 240), 30);
        let mut accordion = Accordion::new(["Shapes", "Text"]);

        accordion.set_open(0, false);

        if let Some(index) = open {
            accordion.set_open(index, true);
        }

        let id = built.add_widget(accordion);
        let mut writer = FormWriter::new();

        writer.register_type::<Accordion>("extra.accordion");
        writer.add_form("main", built.widgets(), id).unwrap();

        let mut engine: Engine<()> = Engine::new(size(320, 240), 30);

        pushrod_extra_widgets::register(engine.widget_registry());

        let form = engine.load_form(writer.file(), "main").unwrap();
        let loaded = engine.widgets().get_as::<Accordion>(form.root()).unwrap();

        assert!(loaded.part("header:1").is_some());
        assert_eq!(loaded.is_open(0), open == Some(0));
        assert_eq!(loaded.is_open(1), open == Some(1));
    }
}

#[test]
fn a_registered_editable_list_takes_its_items_and_unique() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.editable_list",
            &Properties::new()
                .with_text("items", "/usr/share/fonts\n/opt/fonts")
                .with_bool("unique", true),
        )
        .unwrap();
    let list = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<EditableList>()
        .unwrap();
    let unique = list
        .properties()
        .into_iter()
        .find(|p| p.name == "unique")
        .unwrap();

    assert!(matches!(unique.value, PropertyValue::Bool(true)));
    assert_eq!(list.items(), ["/usr/share/fonts", "/opt/fonts"]);
    assert_eq!(
        registry
            .default_event("extra.editable_list")
            .map(|e| e.name),
        Some("ItemsChanged")
    );
}

#[test]
fn a_registered_sidebar_takes_its_items_selection_and_filter() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.sidebar",
            &Properties::new()
                .with_text("items", "# System\nStorage\nUpdates\t3")
                .with_int("selected", 1)
                .with_bool("filter", true),
        )
        .unwrap();
    let sidebar = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<Sidebar>()
        .unwrap();

    assert_eq!(sidebar.selected(), Some(1));
    assert!(sidebar.properties().iter().any(|property| {
        property.name == "items"
            && property.value == PropertyValue::Text("# System\nStorage\nUpdates\t3".into())
    }));
    assert_eq!(
        registry.default_event("extra.sidebar").map(|e| e.name),
        Some("SelectionChanged")
    );
}

#[test]
fn a_registered_input_dialog_takes_its_kind_and_start_value() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let kind = |name: &str| Properties::new().with_text("kind", name);

    for (properties, number) in [
        (Properties::new().with_text("value", "Invoices"), false),
        (kind("choice").with_text("items", "A4\nLetter"), false),
        (kind("number").with_float("number", 2.0), true),
    ] {
        let made = registry.create("extra.input_dialog", &properties).unwrap();
        let widget = made.as_ref() as &dyn std::any::Any;

        assert_eq!(widget.is::<InputDialog<f64>>(), number);
        assert_eq!(widget.is::<InputDialog<String>>(), !number);
    }

    assert!(
        registry
            .create("extra.input_dialog", &kind("date"))
            .is_err()
    );
}

#[test]
fn a_registered_recent_files_menu_takes_its_maximum() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.recent_files_menu",
            &Properties::new().with_int("max", 4),
        )
        .unwrap();

    assert!(made.properties().contains(&LiveProperty::int("max", 4)));
    assert!(made.is_hidden());
    assert_eq!(
        registry
            .default_event("extra.recent_files_menu")
            .map(|e| e.name),
        Some("RecentChosen")
    );
}

#[test]
fn a_registered_icon_grid_takes_its_items_and_cell_size() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.icon_grid",
            &Properties::new()
                .with_text("items", "Report\tdocument.png\nNotes")
                .with_int("cell_width", 96)
                .with_int("cell_height", 72),
        )
        .unwrap();
    let made: &dyn std::any::Any = made.as_ref();
    let grid = made.downcast_ref::<IconGrid>().unwrap();

    assert_eq!(grid.len(), 2);
    assert_eq!(grid.caption(0).as_deref(), Some("Report"));
    assert_eq!(grid.caption(1).as_deref(), Some("Notes"));
    assert_eq!(grid.get_cell_size(), size(96, 72));
    assert_eq!(
        registry.default_event("extra.icon_grid").map(|e| e.name),
        Some("SelectionChanged")
    );
    assert!(
        registry
            .create(
                "extra.icon_grid",
                &Properties::new().with_int("cell_height", 3)
            )
            .is_err()
    );
}

#[test]
fn a_registered_data_grid_takes_its_columns_rows_and_options() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.data_grid",
            &Properties::new()
                .with_text("columns", "Item, Qty:number, Paid: check, Due:date")
                .with_text("rows", "Paper\t4\ttrue\t2026-11-24\nPens\t10\tfalse")
                .with_bool("new_row", true)
                .with_bool("deletable", true),
        )
        .unwrap();
    let made: &dyn std::any::Any = made.as_ref();
    let grid = made.downcast_ref::<DataGrid>().unwrap();
    let editors: Vec<&CellEditor> = grid.columns().iter().map(|c| &c.editor).collect();

    assert_eq!(
        editors,
        [
            &CellEditor::Text,
            &CellEditor::Number,
            &CellEditor::CheckBox,
            &CellEditor::Date
        ]
    );
    assert_eq!(grid.columns()[2].title, "Paid");
    assert_eq!(grid.row_count(), 2);
    assert_eq!(grid.cell(0, 3), "2026-11-24");
    assert_eq!(grid.cell(1, 1), "10");
    assert!(
        grid.properties()
            .iter()
            .any(|p| p.name == "new_row" && p.value == PropertyValue::Bool(true))
    );
    assert_eq!(
        registry.default_event("extra.data_grid").map(|e| e.name),
        Some("CellEdited")
    );
    assert!(
        registry
            .create(
                "extra.data_grid",
                &Properties::new().with_text("columns", "Item:slider")
            )
            .is_err()
    );
}

#[test]
fn a_registered_image_well_takes_its_image_and_crop() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.image_well",
            &Properties::new()
                .with_text("image", "avatar.png")
                .with_bool("square_crop", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let well = widget
        .downcast_ref::<pushrod_extra_widgets::ImageWell>()
        .unwrap();

    assert_eq!(well.get_image(), Some("avatar.png"));
    assert_eq!(
        registry.default_event("extra.image_well").map(|e| e.name),
        Some("ImageChanged")
    );
}

#[test]
fn a_registered_image_viewer_takes_its_image_zoom_and_bar() {
    use pushrod_extra_widgets::image_viewer::ZoomMode;

    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let make = |properties: &Properties| {
        let widget = registry.create("extra.image_viewer", properties).unwrap();
        let widget: &dyn std::any::Any = widget.as_ref();

        widget
            .downcast_ref::<pushrod_extra_widgets::ImageViewer>()
            .map(|viewer| {
                (
                    viewer.image().to_string(),
                    viewer.get_zoom_mode(),
                    viewer.has_zoom_bar(),
                )
            })
            .unwrap()
    };

    assert_eq!(
        make(&Properties::new()),
        (String::new(), ZoomMode::Fit, false)
    );
    assert_eq!(
        make(
            &Properties::new()
                .with_text("image", "photo.png")
                .with_text("zoom_mode", "fill")
                .with_bool("zoom_bar", true)
        ),
        ("photo.png".to_string(), ZoomMode::Fill, true)
    );
    assert_eq!(
        make(&Properties::new().with_float("zoom", 2.0)).1,
        ZoomMode::Factor(2.0)
    );
    assert!(
        registry
            .create(
                "extra.image_viewer",
                &Properties::new().with_text("zoom_mode", "huge")
            )
            .is_err()
    );
    assert_eq!(
        registry.default_event("extra.image_viewer").map(|e| e.name),
        Some("ZoomChanged")
    );
}

#[test]
fn a_registered_document_tabs_takes_its_tabs_active_and_modified() {
    use pushrod_extra_widgets::DocumentTabs;

    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.document_tabs",
            &Properties::new()
                .with_text("tabs", "main.rs\nlib.rs\nnotes.md")
                .with_int("active", 2)
                .with_text("modified", "1"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let tabs = widget.downcast_ref::<DocumentTabs>().unwrap();

    assert_eq!(tabs.tab_count(), 3);
    assert_eq!(tabs.title(1), Some("lib.rs"));
    assert_eq!(tabs.active(), Some(2));
    assert!(tabs.is_modified(1));
    assert!(!tabs.is_modified(0));

    let empty = registry
        .create("extra.document_tabs", &Properties::new())
        .unwrap();
    let empty: &dyn std::any::Any = empty.as_ref();

    assert_eq!(empty.downcast_ref::<DocumentTabs>().unwrap().active(), None);
    assert!(
        registry
            .create(
                "extra.document_tabs",
                &Properties::new()
                    .with_text("tabs", "a")
                    .with_text("modified", "4")
            )
            .is_err()
    );
    assert_eq!(
        registry
            .default_event("extra.document_tabs")
            .map(|e| e.name),
        Some("TabActivated")
    );
}

#[test]
fn a_registered_rule_editor_takes_its_fields_and_groups() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.rule_editor",
            &Properties::new()
                .with_text("fields", "Subject: text\nPriority: choice High, Low")
                .with_bool("groups", true),
        )
        .unwrap();
    let listed = widget.properties();
    let widget: &dyn std::any::Any = widget.as_ref();
    let editor = widget.downcast_ref::<RuleEditor>().unwrap();

    assert_eq!(
        editor.fields(),
        [
            Field::text("Subject"),
            Field::choice("Priority", ["High", "Low"])
        ]
    );
    assert_eq!(editor.rules().items.len(), 1);
    assert!(
        listed
            .iter()
            .any(|p| p.name == "groups" && p.value == PropertyValue::Bool(true))
    );
    assert_eq!(
        registry.default_event("extra.rule_editor").map(|e| e.name),
        Some("RulesChanged")
    );

    let empty = registry
        .create("extra.rule_editor", &Properties::new())
        .unwrap();
    let empty: &dyn std::any::Any = empty.as_ref();
    let empty = empty.downcast_ref::<RuleEditor>().unwrap();

    assert!(empty.fields().is_empty());
    assert!(empty.rules().items.is_empty());
}

#[test]
fn a_registered_ruler_takes_its_orientation_unit_and_markers() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.ruler",
            &Properties::new()
                .with_text("orientation", "vertical")
                .with_text("unit", "inches")
                .with_text("markers", "1, 2"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let ruler = widget.downcast_ref::<Ruler>().unwrap();

    assert_eq!(ruler.get_unit(), RulerUnit::Inches);
    assert_eq!(ruler.get_markers(), [1.0, 2.0]);
    assert_eq!(
        (ruler.get_markers().len(), ruler.get_unit()),
        (2, RulerUnit::Inches)
    );
    assert_eq!(
        registry.default_event("extra.ruler").map(|e| e.name),
        Some("MarkerMoved")
    );
}

#[test]
fn a_registered_shortcut_field_takes_its_value() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.shortcut_field",
            &Properties::new().with_text("value", "Ctrl+Shift+S"),
        )
        .unwrap();
    let field = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<ShortcutField>()
        .unwrap();

    assert_eq!(
        field.get_value(),
        Some(Shortcut::new(
            Key::Char('s'),
            Modifiers::CTRL | Modifiers::SHIFT
        ))
    );
    assert!(
        registry
            .create(
                "extra.shortcut_field",
                &Properties::new().with_text("value", "Hyper+S")
            )
            .is_err()
    );
    assert_eq!(
        registry
            .default_event("extra.shortcut_field")
            .map(|e| e.name),
        Some("ShortcutChanged")
    );
}

#[test]
fn a_registered_new_password_takes_its_minimum_length() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.new_password",
            &Properties::new().with_int("min_length", 12),
        )
        .unwrap();
    let fields = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<NewPassword>()
        .unwrap();

    assert!(fields.properties().iter().any(|property| {
        property.name == "min_length" && property.value == PropertyValue::Int(12)
    }));
    assert_eq!(
        registry.default_event("extra.new_password").map(|e| e.name),
        Some("PasswordChanged")
    );
}

#[test]
fn a_registered_character_picker_takes_its_properties() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.character_picker",
            &Properties::new()
                .with_text("font_family", "Symbols")
                .with_text("font_style", "bold")
                .with_text("value", "→")
                .with_text("recent", "—…•"),
        )
        .unwrap();
    let picker = (made.as_ref() as &dyn std::any::Any)
        .downcast_ref::<CharacterPicker>()
        .unwrap();

    assert_eq!(picker.get_value(), Some('→'));
    assert_eq!(picker.get_recent(), ['—', '…', '•']);

    for (name, value) in [("font_family", "Symbols"), ("font_style", "bold")] {
        assert!(picker.properties().iter().any(|property| {
            property.name == name && property.value == PropertyValue::Text(value.to_string())
        }));
    }

    for value in ["", "→→", "a"] {
        assert!(
            registry
                .create(
                    "extra.character_picker",
                    &Properties::new().with_text("value", value),
                )
                .is_err(),
            "{value}"
        );
    }

    assert_eq!(
        registry
            .default_event("extra.character_picker")
            .map(|e| e.name),
        Some("CharacterChosen")
    );
}

#[test]
fn a_registered_terminal_view_takes_its_screen_scrollback_and_cursor() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.terminal_view",
            &Properties::new()
                .with_int("columns", 132)
                .with_int("rows", 43)
                .with_int("scrollback", 250)
                .with_text("cursor", "underline")
                .with_bool("blinking", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let view = widget.downcast_ref::<TerminalView>().unwrap();

    assert_eq!((view.columns(), view.rows()), (132, 43));
    assert_eq!(view.get_scrollback(), 250);
    assert_eq!(view.get_cursor_style(), CursorStyle::Underline);
    assert!(view.is_cursor_blinking());
    assert_eq!(view.get_size(), view.grid_size());
    assert_eq!(
        registry
            .default_event("extra.terminal_view")
            .map(|e| e.name),
        Some("TextCopied")
    );

    // Without properties: the usual 80 by 24 screen, with a steady block cursor.
    let plain = registry
        .create("extra.terminal_view", &Properties::new())
        .unwrap();
    let plain: &dyn std::any::Any = plain.as_ref();
    let plain = plain.downcast_ref::<TerminalView>().unwrap();

    assert_eq!((plain.columns(), plain.rows()), (80, 24));
    assert_eq!(plain.get_scrollback(), 1000);
    assert_eq!(plain.get_cursor_style(), CursorStyle::Block);
    assert!(!plain.is_cursor_blinking());

    assert!(
        registry
            .create(
                "extra.terminal_view",
                &Properties::new().with_text("cursor", "beam")
            )
            .is_err()
    );
}

#[test]
fn a_registered_hex_view_takes_its_row_width_and_editing() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.hex_view",
            &Properties::new()
                .with_int("bytes_per_row", 8)
                .with_bool("editable", true)
                .with_text("mode", "insert"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let view = widget.downcast_ref::<HexView>().unwrap();

    assert_eq!(view.get_bytes_per_row(), 8);
    assert!(view.is_editable());
    assert_eq!(view.get_edit_mode(), EditMode::Insert);
    // Sized to its narrower rows.
    assert_eq!(view.get_size().w, view.fitting_width());
    assert_eq!(
        registry.default_event("extra.hex_view").map(|e| e.name),
        Some("ValueChanged")
    );

    // Without properties: 16 bytes a row, read-only, overwriting.
    let plain = registry
        .create("extra.hex_view", &Properties::new())
        .unwrap();
    let plain: &dyn std::any::Any = plain.as_ref();
    let plain = plain.downcast_ref::<HexView>().unwrap();

    assert_eq!(plain.get_bytes_per_row(), 16);
    assert!(!plain.is_editable());
    assert_eq!(plain.get_edit_mode(), EditMode::Overwrite);

    // Too many bytes a row is the most a row holds; an unknown mode is an error.
    let wide = registry
        .create(
            "extra.hex_view",
            &Properties::new().with_int("bytes_per_row", 500),
        )
        .unwrap();
    let wide: &dyn std::any::Any = wide.as_ref();

    assert_eq!(
        wide.downcast_ref::<HexView>().unwrap().get_bytes_per_row(),
        64
    );
    assert!(
        registry
            .create(
                "extra.hex_view",
                &Properties::new().with_text("mode", "replace")
            )
            .is_err()
    );
}

#[test]
fn a_registered_activity_list_starts_with_an_empty_model() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create("extra.activity_list", &Properties::new())
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let list = widget.downcast_ref::<ActivityList>().unwrap();

    assert!(list.model().is_empty());
    assert_eq!(list.selected(), None);
    assert_eq!(
        registry
            .default_event("extra.activity_list")
            .map(|e| e.name),
        Some("JobRequested")
    );
}

#[test]
fn a_registered_diff_view_compares_its_two_texts() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.diff_view",
            &Properties::new()
                .with_text("old", "a\nb\n")
                .with_text("new", "a\nc\n")
                .with_text("old_title", "v1")
                .with_text("new_title", "v2")
                .with_text("mode", "inline"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let view = widget.downcast_ref::<DiffView>().unwrap();

    assert_eq!(view.get_mode(), DiffMode::Inline);
    assert_eq!(view.get_titles(), ("v1", "v2"));
    assert_eq!(view.lines()[1].change, Change::Changed);
    assert_eq!(view.change_count(), 1);
    assert_eq!(
        registry.default_event("extra.diff_view").map(|e| e.name),
        Some("ChangeReached")
    );

    let empty = registry
        .create("extra.diff_view", &Properties::new())
        .unwrap();
    let empty: &dyn std::any::Any = empty.as_ref();
    let empty = empty.downcast_ref::<DiffView>().unwrap();

    assert_eq!(empty.get_mode(), DiffMode::SideBySide);
    assert_eq!(empty.get_titles(), ("Old", "New"));
    assert_eq!(empty.change_count(), 0);
    assert!(
        registry
            .create(
                "extra.diff_view",
                &Properties::new().with_text("mode", "split")
            )
            .is_err()
    );
}

#[test]
fn a_registered_record_navigator_starts_with_every_button_disabled() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create("extra.record_navigator", &Properties::new())
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let bar = widget.downcast_ref::<RecordNavigator>().unwrap();

    assert!(!bar.is_command_enabled(RecordCommand::Next));
    assert!(!bar.is_command_enabled(RecordCommand::Save));
    assert_eq!(
        registry
            .default_event("extra.record_navigator")
            .map(|e| e.name),
        Some("RecordCommanded")
    );
}

#[test]
fn a_registered_help_view_shows_its_markdown_as_the_index_page() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.help_view",
            &Properties::new()
                .with_text("markdown", "# Welcome\n\nRead the guide.")
                .with_bool("open_links", false),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let view = widget.downcast_ref::<HelpView>().unwrap();

    assert_eq!(view.current_page(), Some("index"));
    assert_eq!(view.title(), "Welcome");
    assert!(!view.get_open_links());
    assert_eq!(
        registry.default_event("extra.help_view").map(|e| e.name),
        Some("HelpPageOpened")
    );
}

#[test]
fn a_registered_rich_text_editor_takes_its_document_and_can_be_read_only() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let properties = Properties::new()
        .with_text("markdown", "# Notes\n\nSome **bold** text")
        .with_bool("read_only", true);

    let widget = registry
        .create("extra.rich_text_editor", &properties)
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let editor = widget.downcast_ref::<RichTextEditor>().unwrap();

    assert_eq!(editor.text(), "Notes\nSome bold text");
    assert!(editor.is_read_only());

    let plain = registry
        .create("extra.rich_text_editor", &Properties::new())
        .unwrap();
    let plain: &dyn std::any::Any = plain.as_ref();
    let plain = plain.downcast_ref::<RichTextEditor>().unwrap();

    assert_eq!(plain.text(), "");
    assert!(!plain.is_read_only());
    assert_eq!(
        registry
            .default_event("extra.rich_text_editor")
            .map(|e| e.name),
        Some("TextChanged")
    );
}

#[test]
fn a_registered_scheduler_takes_its_view_date_and_snap_and_has_no_events() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.scheduler",
            &Properties::new()
                .with_text("view", "month")
                .with_text("date", "2026-11-24")
                .with_int("snap", 15)
                .with_text("first_weekday", "sunday"),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let scheduler = widget.downcast_ref::<Scheduler>().unwrap();
    let (first, last) = scheduler.visible_range();

    assert_eq!(scheduler.get_view(), ScheduleView::Month);
    assert_eq!(scheduler.get_snap(), 15);
    assert_eq!(
        (first.to_string(), last.to_string()),
        ("2026-11-01".to_string(), "2026-12-12".to_string())
    );
    assert_eq!(scheduler.selected(), None);
    assert!(
        registry
            .create(
                "extra.scheduler",
                &Properties::new().with_text("view", "year")
            )
            .is_err()
    );
    assert_eq!(
        registry.default_event("extra.scheduler").map(|e| e.name),
        Some("ScheduleChanged")
    );
}

#[test]
fn a_registered_node_graph_takes_its_content_size_grid_and_zoom_and_has_no_nodes() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.node_graph",
            &Properties::new()
                .with_int("content_width", 1200)
                .with_int("content_height", 900)
                .with_text("grid", "dots")
                .with_int("grid_spacing", 10)
                .with_bool("snap", true)
                .with_bool("minimap", false)
                .with_float("zoom", 2.0),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let graph = widget.downcast_ref::<NodeGraph>().unwrap();

    assert_eq!(graph.content_size(), size(1200, 900));
    assert_eq!(graph.get_grid(), CanvasGrid::Dots { spacing: 10 });
    assert!(graph.snaps());
    assert!(!graph.has_minimap());
    assert_eq!(graph.get_zoom(), 2.0);
    assert!(graph.nodes().is_empty());
    assert!(graph.wires().is_empty());

    let plain = registry
        .create("extra.node_graph", &Properties::new())
        .unwrap();
    let plain: &dyn std::any::Any = plain.as_ref();
    let plain = plain.downcast_ref::<NodeGraph>().unwrap();

    assert_eq!(plain.content_size(), size(4000, 3000));
    assert_eq!(plain.get_grid(), CanvasGrid::None);
    assert!(plain.has_minimap());
    assert!(
        registry
            .create(
                "extra.node_graph",
                &Properties::new().with_text("grid", "hexagons")
            )
            .is_err()
    );
    assert_eq!(
        registry.default_event("extra.node_graph").map(|e| e.name),
        Some("GraphEdited")
    );
}

#[test]
fn a_registered_timeline_takes_its_zoom_editing_and_list_and_has_no_rows() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.timeline",
            &Properties::new()
                .with_text("zoom", "weeks")
                .with_bool("editable", true)
                .with_int("list_width", 180),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let timeline = widget.downcast_ref::<Timeline>().unwrap();

    assert_eq!(timeline.get_zoom(), TimelineZoom::Weeks);
    assert!(timeline.is_editable());
    assert_eq!(timeline.get_list_width(), 180);
    assert!(timeline.get_items().is_empty());
    assert!(
        registry
            .create(
                "extra.timeline",
                &Properties::new().with_text("zoom", "centuries")
            )
            .is_err()
    );
    assert_eq!(
        registry.default_event("extra.timeline").map(|e| e.name),
        Some("TimelineChanged")
    );
}

#[test]
fn a_registered_waveform_takes_its_looping_and_has_no_audio() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.waveform",
            &Properties::new().with_bool("looping", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let waveform = widget.downcast_ref::<Waveform>().unwrap();

    assert!(waveform.is_looping());
    assert_eq!(waveform.frames(), 0);
    assert!(
        registry
            .create(
                "extra.waveform",
                &Properties::new().with_text("looping", "often")
            )
            .is_err()
    );
    assert_eq!(
        registry.default_event("extra.waveform").map(|e| e.name),
        Some("WaveformChanged")
    );
}

#[test]
fn a_registered_onscreen_keyboard_takes_its_layout_and_follow_focus() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.onscreen_keyboard",
            &Properties::new()
                .with_text("layout", "numeric_keypad")
                .with_bool("follow_focus", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let keypad = widget.downcast_ref::<OnscreenKeyboard>().unwrap();

    assert_eq!(keypad.get_layout(), &KeyboardLayout::numeric_keypad());
    assert!(keypad.is_following_focus());

    let widget = registry
        .create("extra.onscreen_keyboard", &Properties::new())
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let keyboard = widget.downcast_ref::<OnscreenKeyboard>().unwrap();

    assert_eq!(keyboard.get_layout(), &KeyboardLayout::us_english());
    assert!(
        registry
            .create(
                "extra.onscreen_keyboard",
                &Properties::new().with_text("layout", "dvorak")
            )
            .is_err()
    );
    assert_eq!(
        registry
            .default_event("extra.onscreen_keyboard")
            .map(|e| e.name),
        Some("KeyTapped")
    );
}

#[test]
fn a_registered_gauge_takes_its_scale_ranges_and_look() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.gauge",
            &Properties::new()
                .with_float("min", 0.0)
                .with_float("max", 10.0)
                .with_float("value", 3.5)
                .with_float("warning", 7.0)
                .with_float("danger", 9.0)
                .with_int("ticks", 2)
                .with_text("label", "Pressure")
                .with_text("unit", "bar")
                .with_bool("smoothing", true),
        )
        .unwrap();
    let widget: &dyn std::any::Any = widget.as_ref();
    let gauge = widget.downcast_ref::<Gauge>().unwrap();

    assert_eq!(gauge.range(), (0.0, 10.0));
    assert_eq!(gauge.get_value(), 3.5);
    assert_eq!(gauge.get_warning(), Some(7.0));
    assert_eq!(gauge.get_danger(), Some(9.0));
    assert_eq!(gauge.get_ticks(), 2);
    assert_eq!(gauge.get_label(), "Pressure");
    assert_eq!(gauge.get_unit(), "bar");
    assert!(gauge.is_smoothing());
}
