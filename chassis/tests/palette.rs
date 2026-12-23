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

//! Tests for the widget palette: sorting the registry's types into sections, the sections a
//! widget library adds, searching, and the palette in the window, driven headless.

use std::time::Instant;

use chassis::app::{self, ChassisState};
use chassis::designer::layouts::LayoutKind;
use chassis::designer::palette::{
    self, Category, PaletteEntry, SEARCH_PLACEHOLDER, STANDARD, WidgetPalette, groups, words,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Size, point};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::tool_palette::{ToolIcon, ToolPalette};
use pushrod_widgets::expander::Expander;
use pushrod_widgets::text_field::TextField;

/// The window size the mockup is drawn at.
const WINDOW: Size = Size { w: 1200, h: 760 };

/// The first types of Basic, as the mockup lists them.
const MOCKUP_BASIC: [&str; 8] = [
    "Label",
    "Boxed Label",
    "Button",
    "Image Button",
    "Check Box",
    "Radio Button",
    "Text Field",
    "Separator",
];

/// Returns a registry with the standard widgets and the example `acme` library.
fn with_acme() -> WidgetRegistry {
    let mut registry = app::registry();

    acme_widgets::register(&mut registry);
    registry
}

/// Builds the window and lays it out.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(WINDOW, 30);
    let mut state = app::build(&mut engine);

    settle(&mut engine, &mut state);
    (engine, state)
}

/// Draws and runs a few frames, so layout and parts are up to date.
fn settle(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(WINDOW);

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.advance(Instant::now(), state);
    }
}

/// Returns the names a section's tool palette lists, filtered or not.
fn names(engine: &mut Engine<ChassisState>, tools: WidgetId) -> Vec<String> {
    engine
        .widgets()
        .get_as::<ToolPalette>(tools)
        .unwrap()
        .items()
        .map(|item| item.name.clone())
        .collect()
}

/// Returns whether a section's expander is shown and expanded.
fn shown_and_expanded(engine: &mut Engine<ChassisState>, expander: WidgetId) -> (bool, bool) {
    let widget = engine.widgets().get_as::<Expander>(expander).unwrap();

    (!widget.is_hidden(), widget.is_expanded())
}

#[test]
fn every_registered_type_is_listed_once() {
    let registry = app::registry();
    let groups = groups(&registry);
    let mut listed: Vec<String> = groups
        .iter()
        .flat_map(|g| g.entries.iter().map(|e| e.type_name.clone()))
        // The designer's own layouts are panels, not registered types.
        .filter(|name| LayoutKind::of_type(name).is_none())
        .collect();

    listed.sort();
    assert_eq!(listed, registry.names());

    // The designer's layouts are listed too, each with an icon.
    for kind in LayoutKind::PLACEABLE {
        let entry = PaletteEntry::of(kind.type_name().unwrap());

        assert_eq!(entry.name, kind.name());
        assert_eq!(entry.category, Category::Layouts);
        assert!(
            pushrod::image_data::get(&entry.icon).is_some(),
            "{kind:?} has no icon"
        );
    }

    // Every standard type has a name, a category, and an icon of its own.
    for name in registry.names() {
        let local = name.strip_prefix("pushrod.").unwrap();

        assert!(
            STANDARD.iter().any(|(known, ..)| *known == local),
            "{name} is not in palette::STANDARD"
        );
        assert!(
            pushrod::image_data::get(&PaletteEntry::of(name).icon).is_some(),
            "{name} has no icon"
        );
    }
}

#[test]
fn the_standard_types_sit_in_the_mockups_sections_in_order() {
    let groups = groups(&app::registry());
    let titles: Vec<String> = groups.iter().map(|g| g.category.title()).collect();

    assert_eq!(
        titles,
        ["Basic", "Values", "Containers", "Lists", "Layouts"]
    );

    // Layouts lists the designer's layouts first, then the spacer, as in the ticket.
    let layouts: Vec<&str> = groups[4].entries.iter().map(|e| e.name.as_str()).collect();

    assert_eq!(layouts, ["Column", "Row", "Form", "Spacer"]);

    let basic: Vec<&str> = groups[0].entries.iter().map(|e| e.name.as_str()).collect();

    assert_eq!(basic[..MOCKUP_BASIC.len()], MOCKUP_BASIC);
}

#[test]
fn a_widget_library_gets_a_section_of_its_own() {
    let groups = groups(&with_acme());
    let last = groups.last().unwrap();

    assert_eq!(last.category, Category::Library("acme".to_string()));
    assert_eq!(last.category.title(), "Acme");
    assert_eq!(last.entries.len(), 1);
    assert_eq!(last.entries[0].name, "Rating");
    assert_eq!(last.entries[0].type_name, "acme.rating");
}

#[test]
fn unknown_types_are_named_from_their_type_names() {
    let layout = PaletteEntry::of("pushrod.grid_layout");
    let basic = PaletteEntry::of("pushrod.spinner");
    let library = PaletteEntry::of("acme_charts.pie_chart");
    let bare = PaletteEntry::of("gauge");

    assert_eq!(
        (layout.name.as_str(), layout.category),
        ("Grid Layout", Category::Layouts)
    );
    assert_eq!(
        (basic.name.as_str(), basic.category),
        ("Spinner", Category::Basic)
    );
    assert_eq!(library.name, "Pie Chart");
    assert_eq!(library.category.title(), "Acme Charts");
    assert_eq!(
        (bare.name.as_str(), bare.category.title()),
        ("Gauge", "Other".to_string())
    );
    assert_eq!(words("__tree--view_"), "Tree View");
    assert_eq!(words(""), "");
}

#[test]
fn a_layout_registered_later_gets_the_layouts_section() {
    let mut registry = app::registry();

    registry.register("pushrod.row_layout", |_| {
        Ok(Box::new(pushrod_widgets::panel::Panel::new()))
    });

    let titles: Vec<String> = groups(&registry)
        .iter()
        .map(|g| g.category.title())
        .collect();

    assert_eq!(
        titles,
        ["Basic", "Values", "Containers", "Lists", "Layouts"]
    );
}

#[test]
fn the_window_shows_a_search_field_and_a_section_per_category() {
    let (mut engine, state) = start();
    let palette = &state.widget_palette;
    let field = engine
        .widgets()
        .get_as::<TextField>(palette.search_field)
        .unwrap();

    assert!(field.text().is_empty());
    assert_eq!(SEARCH_PLACEHOLDER, "Search widgets");
    assert_eq!(palette.sections.len(), 5);

    // Basic starts expanded and the others collapsed, as in the mockup.
    let states: Vec<(bool, bool)> = palette
        .sections
        .iter()
        .map(|s| shown_and_expanded(&mut engine, s.expander))
        .collect();

    assert_eq!(
        states,
        [
            (true, true),
            (true, false),
            (true, false),
            (true, false),
            (true, false)
        ]
    );

    // The search field sits under the caption, and the sections below it, inside the pane.
    let pane = engine
        .widgets()
        .absolute_origin(state.ids.workspace.palette);
    let search = engine.widgets().absolute_origin(palette.search_field);
    let basic = engine
        .widgets()
        .absolute_origin(palette.sections[0].expander);
    let values = engine
        .widgets()
        .absolute_origin(palette.sections[1].expander);

    assert!(pane.y < search.y && search.y < basic.y && basic.y < values.y);

    // Each section is a tool palette in its List layout and Drag mode, with an image icon.
    let tools = engine
        .widgets()
        .get_as::<ToolPalette>(palette.sections[0].tools)
        .unwrap();

    assert_eq!(
        tools.get_layout(),
        pushrod_extra_widgets::tool_palette::ToolLayout::List
    );
    assert_eq!(
        tools.get_mode(),
        pushrod_extra_widgets::tool_palette::ToolMode::Drag
    );
    assert!(!tools.has_lines());
    assert!(matches!(
        tools.get_item(0).unwrap().icon,
        ToolIcon::Image(_)
    ));
    assert_eq!(names(&mut engine, palette.sections[0].tools)[0], "Label");
    assert_eq!(
        palette.type_at(palette.sections[0].tools, 2),
        Some("pushrod.button")
    );
    assert_eq!(palette.type_at(palette.sections[0].tools, 99), None);
}

#[test]
fn typing_in_the_search_field_filters_the_sections() {
    let (mut engine, mut state) = start();
    let palette = state.widget_palette.clone();
    let values = palette.section(&Category::Values).unwrap().clone();
    let basic = palette.section(&Category::Basic).unwrap().clone();

    engine.widgets().set_focus(palette.search_field);
    engine.dispatch(InputEvent::Text("SLID".into()), &mut state);
    settle(&mut engine, &mut state);

    assert_eq!(state.widget_palette.search, "SLID");

    // Only Values has a match: it opens, and the others hide.
    assert_eq!(
        shown_and_expanded(&mut engine, values.expander),
        (true, true)
    );
    assert!(!shown_and_expanded(&mut engine, basic.expander).0);

    let slots = engine
        .widgets()
        .get_as::<ToolPalette>(values.tools)
        .unwrap()
        .slots();

    assert_eq!(slots.len(), 1);

    // The Values section follows the narrowed palette's height.
    let content = engine
        .widgets()
        .get_as::<Expander>(values.expander)
        .unwrap()
        .content_height();

    assert_eq!(content, palette::ROW_H + 1);
}

#[test]
fn clearing_the_search_puts_the_sections_back() {
    let (mut engine, state) = start();
    let mut palette: WidgetPalette = state.widget_palette.clone();

    assert_eq!(palette::search(engine.widgets(), &mut palette, "  box "), 4);

    let found: Vec<(bool, bool)> = palette
        .sections
        .iter()
        .map(|s| shown_and_expanded(&mut engine, s.expander))
        .collect();

    // Boxed Label and Check Box in Basic, Spin Box in Values, Group Box in Containers.
    assert_eq!(
        found,
        [
            (true, true),
            (true, true),
            (true, true),
            (false, true),
            (false, true)
        ]
    );
    assert!(palette.expanded_before_search.is_some());

    let all = palette::search(engine.widgets(), &mut palette, "");
    let restored: Vec<(bool, bool)> = palette
        .sections
        .iter()
        .map(|s| shown_and_expanded(&mut engine, s.expander))
        .collect();

    assert_eq!(
        all,
        app::registry().names().len() + LayoutKind::PLACEABLE.len()
    );
    assert_eq!(
        restored,
        [
            (true, true),
            (true, false),
            (true, false),
            (true, false),
            (true, false)
        ]
    );
    assert!(palette.expanded_before_search.is_none());
    assert_eq!(palette.search, "");
}

#[test]
fn a_library_added_to_the_registry_appears_in_the_window() {
    let mut engine: Engine<ChassisState> = Engine::new(WINDOW, 30);
    let state = app::build(&mut engine);
    let palette = palette::build(&mut engine, state.ids.workspace.palette, &with_acme());
    let acme = palette
        .section(&Category::Library("acme".to_string()))
        .unwrap();

    assert_eq!(names(&mut engine, acme.tools), ["Rating"]);
    assert_eq!(
        engine
            .widgets()
            .get_as::<Expander>(acme.expander)
            .unwrap()
            .get_title(),
        "Acme"
    );
}

#[test]
fn dragging_a_type_out_of_the_palette_starts_a_drag() {
    let (mut engine, mut state) = start();
    let tools = state.widget_palette.sections[0].tools;
    let rect = engine
        .widgets()
        .get_as::<ToolPalette>(tools)
        .unwrap()
        .item_rect(2)
        .unwrap();
    let origin = engine.widgets().absolute_origin(tools);
    let at = point(
        origin.x + rect.x + rect.w as i32 / 2,
        origin.y + rect.y + rect.h as i32 / 2,
    );

    engine.dispatch(InputEvent::MouseMove { position: at }, &mut state);
    engine.dispatch(
        InputEvent::MouseDown {
            button: MouseButton::Left,
            position: at,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);

    // Pressing selects the type.
    assert_eq!(
        engine
            .widgets()
            .get_as::<ToolPalette>(tools)
            .unwrap()
            .selected(),
        Some(2)
    );

    engine.dispatch(
        InputEvent::MouseMove {
            position: point(at.x + 40, at.y),
        },
        &mut state,
    );
    settle(&mut engine, &mut state);
    assert!(engine.widgets().is_dragging());

    engine.dispatch(
        InputEvent::MouseUp {
            button: MouseButton::Left,
            position: point(at.x + 40, at.y),
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine, &mut state);
    assert!(!engine.widgets().is_dragging());
}

/// Whether the palette's scroller shows its vertical scroll bar.
fn scroll_bar_shown(engine: &mut Engine<ChassisState>, state: &ChassisState) -> bool {
    use pushrod::composite::TypedParts;
    use pushrod_widgets::container::Container;

    let bar = engine
        .widgets()
        .get_as::<Container>(state.widget_palette.scroller)
        .unwrap()
        .typed_parts()
        .vertical;

    !engine.widgets().get(bar).unwrap().is_hidden()
}

#[test]
fn the_sections_scroll_when_they_are_taller_than_the_pane() {
    let (mut engine, mut state) = start();
    let expanders: Vec<WidgetId> = state
        .widget_palette
        .sections
        .iter()
        .map(|s| s.expander)
        .collect();
    let set_all = |engine: &mut Engine<ChassisState>, open: bool| {
        for &expander in &expanders {
            engine
                .widgets()
                .get_as_mut::<Expander>(expander)
                .unwrap()
                .set_expanded(open);
        }
    };

    // Every section closed fits the pane: no scroll bar.
    set_all(&mut engine, false);
    settle(&mut engine, &mut state);
    assert!(!scroll_bar_shown(&mut engine, &state));

    // Every section open is far taller than the pane: the scroll bar shows by itself.
    set_all(&mut engine, true);
    settle(&mut engine, &mut state);
    assert!(scroll_bar_shown(&mut engine, &state));

    // The scroller sits under the search field and ends with the pane.
    let pane = state.ids.workspace.palette;
    let scroller = state.widget_palette.scroller;
    let pane_bottom = engine.widgets().absolute_origin(pane).y
        + engine.widgets().get(pane).unwrap().get_size().h as i32;
    let search_bottom = engine
        .widgets()
        .absolute_origin(state.widget_palette.search_field)
        .y
        + engine
            .widgets()
            .get(state.widget_palette.search_field)
            .unwrap()
            .get_size()
            .h as i32;
    let top = engine.widgets().absolute_origin(scroller).y;
    let bottom = top + engine.widgets().get(scroller).unwrap().get_size().h as i32;

    assert!(search_bottom <= top);
    assert_eq!(bottom, pane_bottom);

    set_all(&mut engine, false);
    settle(&mut engine, &mut state);
    assert!(!scroll_bar_shown(&mut engine, &state));
}
