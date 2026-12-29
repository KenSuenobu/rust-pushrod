// Pushrod Extra Showcase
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

//! The Pushrod Extra Showcase: an interactive demo of every widget in `pushrod-extra-widgets`.
//!
//! Run it with `cargo run -p pushrod-extra-showcase`.  It uses the Pushrod Showcase's shell
//! (`pushrod_showcase::shell::build_with`): a searchable page list on the left, the selected
//! page on the right with its title and description, the event log under it, the property panel
//! at the far right, and a **Source** button that shows the page's `build` function.
//!
//! To add a page for a new extra widget, implement `pushrod_showcase::page::Page` (group
//! `Group::Extra`) in a new file under `pages/` and add one line to [`pages::register_all`].
//! The completeness test fails while a widget `pushrod_extra_widgets::register` adds has no page.

#![warn(
    missing_docs,
    missing_debug_implementations,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc
)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod pages;

use std::path::PathBuf;
use std::time::Duration;

use pushrod::action::{Action, Shortcut, ShortcutScope};
use pushrod::color::Color;
use pushrod::desktop::notify::Notification;
use pushrod::engine::Engine;
use pushrod::event::EventTarget;
use pushrod::input::{Key, Modifiers};
use pushrod::layout::LayoutParams;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::activity_list::{JobRequested, RowsCleared};
use pushrod_extra_widgets::breadcrumb_bar::{SegmentActivated, SiblingChosen};
use pushrod_extra_widgets::calendar::{DateSelected, MonthChanged};
use pushrod_extra_widgets::canvas_view::{ItemsMoved, ViewChanged};
use pushrod_extra_widgets::character_picker::CharacterChosen;
use pushrod_extra_widgets::charts::{PointClicked, PointHovered, SliceClicked};
use pushrod_extra_widgets::color_picker::ColorChanged;
use pushrod_extra_widgets::column_browser::{PathActivated, PathSelected};
use pushrod_extra_widgets::command_palette::{
    CommandPalette, CommandPaletteCallbacks, CommandRun, PaletteClosed, SourceItem,
};
use pushrod_extra_widgets::data_grid::{CellEdited, CellRefused, RowAdded, RowsDeleted};
use pushrod_extra_widgets::date_picker::DateChanged;
use pushrod_extra_widgets::diff_view::{ChangeReached, EntryActivated};
use pushrod_extra_widgets::dock_layout::{
    DockPreview, PaneActivated, PaneClosed, PaneFloated, PaneHidden, PaneMoved, PaneRestored,
};
use pushrod_extra_widgets::document_tabs::{
    CloseRequested as TabCloseRequested, TabActivated, TabMoved,
};
use pushrod_extra_widgets::drawer::{self, Drawer, DrawerCollapsed, DrawerExpanded, DrawerResized};
use pushrod_extra_widgets::dual_list::ChosenChanged;
use pushrod_extra_widgets::filter_field::FilterChanged;
use pushrod_extra_widgets::find_bar::{FindBarCallbacks, Replaced, SearchChanged};
use pushrod_extra_widgets::font_chooser::FontChanged;
use pushrod_extra_widgets::help_view::HelpPageOpened;
use pushrod_extra_widgets::hex_view::BytesCopied;
use pushrod_extra_widgets::icon_grid::{IconActivated, Renamed};
use pushrod_extra_widgets::image_viewer::ZoomChanged;
use pushrod_extra_widgets::image_well::ImageChanged;
use pushrod_extra_widgets::log_view::LineActivated;
use pushrod_extra_widgets::menu_button::MenuOpened;
use pushrod_extra_widgets::new_password::PasswordChanged;
use pushrod_extra_widgets::node_graph::GraphEdited;
use pushrod_extra_widgets::onscreen_keyboard::KeyTapped;
use pushrod_extra_widgets::path_field::PathChanged;
use pushrod_extra_widgets::popover::{PopoverCloseReason, PopoverClosed, PopoverOpened};
use pushrod_extra_widgets::property_grid::{
    PropertyBindRequested, PropertyChanged, PropertyRefused, format_value,
};
use pushrod_extra_widgets::range_slider::RangeChanged;
use pushrod_extra_widgets::record_navigator::RecordCommanded;
use pushrod_extra_widgets::rich_text_view::LinkActivated;
use pushrod_extra_widgets::rule_editor::RulesChanged;
use pushrod_extra_widgets::ruler::{MarkerMoved, RulerCallbacks};
use pushrod_extra_widgets::scheduler::{ScheduleChanged, ScheduleViewChanged};
use pushrod_extra_widgets::segmented_control::{SegmentSelected, SegmentToggled};
use pushrod_extra_widgets::settings_dialog::{Applied, DefaultsRestored};
use pushrod_extra_widgets::shortcut_field::ShortcutChanged;
use pushrod_extra_widgets::shortcuts_editor::ShortcutsChanged;
use pushrod_extra_widgets::sidebar::SelectionChanged;
use pushrod_extra_widgets::terminal_view::TextCopied;
use pushrod_extra_widgets::timeline::TimelineChanged;
use pushrod_extra_widgets::toasts::{ToastAction, ToastCallbacks, ToastHost};
use pushrod_extra_widgets::token_field::TokensChanged;
use pushrod_extra_widgets::tool_palette::{ToolActivated, ToolDragStarted, ToolSelectionChanged};
use pushrod_extra_widgets::tree_view::{
    ItemActivated, ItemCollapsed, ItemExpanded, ItemMoved, TreeColumnResized, TreeSorted,
};
use pushrod_extra_widgets::waveform::{TransportChanged, WaveformChanged};
use pushrod_extra_widgets::wizard::PageChanged as WizardPageChanged;
use pushrod_showcase::event_log::{self, Described};
use pushrod_showcase::registry::Registry;
use pushrod_showcase::shell::{self, FLOATING, ShowcaseState};
use pushrod_widgets::menu::shortcut_label;

/// Adds a page for every extra widget to a showcase registry, all under the **Extra widgets**
/// group.  This is the one call that lists the extra widgets in a Showcase: [`build`] uses it,
/// and the completeness test checks that the pages cover every `extra.` type
/// `pushrod_extra_widgets::register` adds.
///
/// The pages live in this crate, not in `pushrod-extra-widgets`, because a page implements
/// `pushrod_showcase::page::Page` and the Showcase's shell is a separate crate: putting the
/// pages in the widget crate would make the widget crate depend on the Showcase.
///
/// # Arguments
///
/// * `registry` - The page registry to add the pages to.
pub fn showcase_pages(registry: &mut Registry) {
    pages::register_all(registry);
}

/// The window's title.
pub const TITLE: &str = "Pushrod Extra Showcase";

/// Builds the extra showcase: the showcase shell listing the extra widget pages, with the extra
/// widgets registered, their custom events shown in the event log, the "Toggle drawers" action
/// (Ctrl+D), which collapses or expands every drawer on the page shown, a command palette
/// (Ctrl+Shift+P) listing a few sample commands on every page, and the host that shows the
/// Toasts page's toasts.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
/// * `settings_path` - Where the last page is remembered; `None` to not remember it.
///
/// # Returns
///
/// The application state to run the engine with.
pub fn build(engine: &mut Engine<ShowcaseState>, settings_path: Option<PathBuf>) -> ShowcaseState {
    let mut registry = Registry::new();

    showcase_pages(&mut registry);

    let widgets = engine.widget_registry();

    pushrod_widgets::register(widgets);
    pushrod_extra_widgets::register(widgets);

    // The families the Font Chooser page offers, and the Character Picker page's, so the window
    // can draw them.
    pages::font_chooser::register_samples(engine.fonts());
    pages::character_picker::register_symbols(engine.fonts());

    let state = shell::build_with(engine, settings_path, registry);

    // Extra widgets report through custom events, which the shell's log does not know about.
    engine.on_custom::<PopoverOpened, _>(|state, ui, _source, opened| {
        event_log::record(state, ui, logged("PopoverOpened", opened.id, None), false);
    });
    engine.on_custom::<PopoverClosed, _>(|state, ui, _source, closed| {
        event_log::record(
            state,
            ui,
            logged("PopoverClosed", closed.id, Some(closed.reason)),
            false,
        );
    });

    engine.on_custom::<MenuOpened, _>(|state, ui, _source, opened| {
        event_log::record(state, ui, logged("MenuOpened", opened.id, None), false);
    });

    engine.on_custom::<SegmentSelected, _>(|state, ui, _source, selected| {
        let mut entry = logged("SegmentSelected", selected.id, None);

        entry.payload = format!("index: {}", selected.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<SegmentToggled, _>(|state, ui, _source, toggled| {
        let mut entry = logged("SegmentToggled", toggled.id, None);

        entry.payload = format!("index: {}, on: {}", toggled.index, toggled.on);
        event_log::record(state, ui, entry, false);
    });

    engine.on_custom::<SelectionChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("SelectionChanged", changed.id, None);

        entry.payload = format!("index: {}", changed.index);
        event_log::record(state, ui, entry, false);
    });

    engine.on_custom::<DrawerCollapsed, _>(|state, ui, _source, collapsed| {
        event_log::record(
            state,
            ui,
            logged("DrawerCollapsed", collapsed.id, None),
            false,
        );
    });
    engine.on_custom::<DrawerExpanded, _>(|state, ui, _source, expanded| {
        event_log::record(
            state,
            ui,
            logged("DrawerExpanded", expanded.id, None),
            false,
        );
    });
    engine.on_custom::<DrawerResized, _>(|state, ui, _source, resized| {
        let mut entry = logged("DrawerResized", resized.id, None);

        entry.payload = format!("width: {}", resized.width);
        event_log::record(state, ui, entry, false);
    });

    engine.on_custom::<ToolSelectionChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("ToolSelectionChanged", changed.id, None);

        entry.payload = format!("index: {}", changed.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ToolActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("ToolActivated", activated.id, None);

        entry.payload = format!("index: {}", activated.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ToolDragStarted, _>(|state, ui, _source, started| {
        let mut entry = logged("ToolDragStarted", started.id, None);

        entry.payload = format!("index: {}", started.index);
        event_log::record(state, ui, entry, false);
    });

    engine.on_custom::<PropertyChanged, _>(|state, ui, _source, change| {
        let mut entry = logged("PropertyChanged", change.id, None);

        entry.payload = format!(
            "name: {}, old: {}, new: {}",
            change.name,
            format_value(&change.old),
            format_value(&change.new)
        );
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PropertyRefused, _>(|state, ui, _source, refused| {
        let mut entry = logged("PropertyRefused", refused.id, None);

        entry.payload = format!("name: {}, text: {}", refused.name, refused.text);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PropertyBindRequested, _>(|state, ui, _source, request| {
        let mut entry = logged("PropertyBindRequested", request.id, None);

        entry.payload = format!("name: {}", request.name);
        event_log::record(state, ui, entry, false);
    });

    engine.on_custom::<ItemsMoved, _>(|state, ui, _source, moved| {
        let mut entry = logged("ItemsMoved", moved.id, None);

        entry.payload = format!("delta: {}, {}", moved.delta.x, moved.delta.y);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ViewChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("ViewChanged", changed.id, None);

        entry.payload = format!(
            "zoom: {:.2}, offset: {}, {}",
            changed.zoom, changed.offset.x, changed.offset.y
        );
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<SegmentActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("SegmentActivated", activated.id, None);

        entry.payload = format!("index: {}", activated.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<LineActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("LineActivated", activated.id, None);

        entry.payload = format!("line: {}", activated.line);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<LinkActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("LinkActivated", activated.id, None);

        entry.payload = format!("url: {}", activated.url);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<RangeChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("RangeChanged", changed.id, None);

        entry.payload = format!("low: {}, high: {}", changed.low, changed.high);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<MarkerMoved, _>(|state, ui, _source, moved| {
        let mut entry = logged("MarkerMoved", moved.id, None);

        entry.payload = format!("index: {}, position: {:.2}", moved.index, moved.position);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<DateSelected, _>(|state, ui, _source, selected| {
        let mut entry = logged("DateSelected", selected.id, None);

        entry.payload = format!("start: {}, end: {}", selected.start, selected.end);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<MonthChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("MonthChanged", changed.id, None);

        entry.payload = format!("month: {}", changed.month);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<DateChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("DateChanged", changed.id, None);

        entry.payload = format!("date: {}", changed.date);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ColorChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("ColorChanged", changed.id, None);
        let Color { r, g, b, .. } = changed.color;

        entry.payload = format!("color: #{r:02X}{g:02X}{b:02X}");
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<FontChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("FontChanged", changed.id, None);

        entry.payload = format!("font: {}", pages::font_chooser::describe(&changed.font));
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ImageChanged, _>(|state, ui, _source, changed| {
        let entry = logged("ImageChanged", changed.id, None);

        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TabActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("TabActivated", activated.id, None);

        entry.payload = format!("index: {}", activated.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TabCloseRequested, _>(|state, ui, _source, request| {
        let mut entry = logged("CloseRequested", request.id, None);

        entry.payload = format!("index: {}", request.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TabMoved, _>(|state, ui, _source, moved| {
        let mut entry = logged("TabMoved", moved.id, None);

        entry.payload = format!("from: {}, to: {}", moved.from, moved.to);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PaneMoved, _>(|state, ui, _source, moved| {
        let mut entry = logged("PaneMoved", moved.id, None);

        entry.payload = format!("pane: {}, to: {:?}", moved.pane, moved.to);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<DockPreview, _>(|state, ui, _source, preview| {
        let mut entry = logged("DockPreview", preview.id, None);

        entry.payload = format!("target: {:?}", preview.target);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PaneFloated, _>(|state, ui, _source, event| {
        let mut entry = logged("PaneFloated", event.id, None);

        entry.payload = format!("pane: {}", event.pane);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PaneClosed, _>(|state, ui, _source, event| {
        let mut entry = logged("PaneClosed", event.id, None);

        entry.payload = format!("pane: {}", event.pane);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PaneActivated, _>(|state, ui, _source, event| {
        let mut entry = logged("PaneActivated", event.id, None);

        entry.payload = format!("pane: {}", event.pane);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PaneHidden, _>(|state, ui, _source, event| {
        let mut entry = logged("PaneHidden", event.id, None);

        entry.payload = format!("pane: {}", event.pane);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PaneRestored, _>(|state, ui, _source, event| {
        let mut entry = logged("PaneRestored", event.id, None);

        entry.payload = format!("pane: {}", event.pane);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ZoomChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("ZoomChanged", changed.id, None);

        entry.payload = format!("factor: {:.2}", changed.factor);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<Applied, _>(|state, ui, _source, applied| {
        event_log::record(state, ui, logged("Applied", applied.id, None), false);
    });
    engine.on_custom::<DefaultsRestored, _>(|state, ui, _source, restored| {
        let mut entry = logged("DefaultsRestored", restored.id, None);

        entry.payload = format!("page: {}", restored.page);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<WizardPageChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("PageChanged", changed.id, None);

        entry.payload = format!("index: {}", changed.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PathChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("PathChanged", changed.id, None);

        entry.payload = format!("path: {}", changed.path.display());
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ShortcutChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("ShortcutChanged", changed.id, None);

        entry.payload = format!(
            "combo: {}",
            changed
                .combo
                .map_or_else(|| "none".to_string(), |combo| shortcut_label(&combo))
        );
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<CharacterChosen, _>(|state, ui, _source, chosen| {
        let mut entry = logged("CharacterChosen", chosen.id, None);

        entry.payload = format!("ch: U+{:04X}", u32::from(chosen.ch));
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PasswordChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("PasswordChanged", changed.id, None);

        entry.payload = format!("acceptable: {}", changed.acceptable);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TokensChanged, _>(|state, ui, _source, changed| {
        event_log::record(state, ui, logged("TokensChanged", changed.id, None), false);
    });
    engine.on_custom::<ItemExpanded, _>(|state, ui, _source, expanded| {
        let mut entry = logged("ItemExpanded", expanded.id, None);

        entry.payload = format!("item: {}", expanded.item);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ItemCollapsed, _>(|state, ui, _source, collapsed| {
        let mut entry = logged("ItemCollapsed", collapsed.id, None);

        entry.payload = format!("item: {}", collapsed.item);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ItemActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("ItemActivated", activated.id, None);

        entry.payload = format!("item: {}", activated.item);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ItemMoved, _>(|state, ui, _source, moved| {
        let mut entry = logged("ItemMoved", moved.id, None);

        entry.payload = format!(
            "item: {}, parent: {:?}, index: {}",
            moved.item, moved.parent, moved.index
        );
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TreeSorted, _>(|state, ui, _source, sorted| {
        let mut entry = logged("TreeSorted", sorted.id, None);

        entry.payload = format!("column: {}, ascending: {}", sorted.column, sorted.ascending);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TreeColumnResized, _>(|state, ui, _source, resized| {
        let mut entry = logged("TreeColumnResized", resized.id, None);

        entry.payload = format!("column: {}, width: {}", resized.column, resized.width);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PathSelected, _>(|state, ui, _source, selected| {
        let mut entry = logged("PathSelected", selected.id, None);

        entry.payload = format!("path: {:?}", selected.path);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PathActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("PathActivated", activated.id, None);

        entry.payload = format!("path: {:?}", activated.path);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ChosenChanged, _>(|state, ui, _source, changed| {
        let entry = logged("ChosenChanged", changed.id, None);

        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<RulesChanged, _>(|state, ui, _source, changed| {
        let entry = logged("RulesChanged", changed.id, None);

        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<FilterChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("FilterChanged", changed.id, None);

        entry.payload = format!("text: {:?}, matches: {}", changed.text, changed.matches);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<SearchChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("SearchChanged", changed.id, None);

        entry.payload = format!("matches: {}", changed.matches);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<Replaced, _>(|state, ui, _source, replaced| {
        let mut entry = logged("Replaced", replaced.id, None);

        entry.payload = format!("count: {}", replaced.count);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ShortcutsChanged, _>(|state, ui, _source, changed| {
        event_log::record(
            state,
            ui,
            logged("ShortcutsChanged", changed.id, None),
            false,
        );
    });
    engine.on_custom::<PointHovered, _>(|state, ui, _source, hovered| {
        let mut entry = logged("PointHovered", hovered.id, None);

        entry.payload = format!("series: {}, index: {}", hovered.series, hovered.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PointClicked, _>(|state, ui, _source, clicked| {
        let mut entry = logged("PointClicked", clicked.id, None);

        entry.payload = format!("series: {}, index: {}", clicked.series, clicked.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<SliceClicked, _>(|state, ui, _source, clicked| {
        let mut entry = logged("SliceClicked", clicked.id, None);

        entry.payload = format!("index: {}", clicked.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<JobRequested, _>(|state, ui, _source, requested| {
        let mut entry = logged("JobRequested", requested.id, None);

        entry.payload = format!("job: {:?}, request: {:?}", requested.job, requested.request);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<RecordCommanded, _>(|state, ui, _source, commanded| {
        let mut entry = logged("RecordCommanded", commanded.id, None);

        entry.payload = format!("command: {:?}", commanded.command);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<HelpPageOpened, _>(|state, ui, _source, opened| {
        let mut entry = logged("HelpPageOpened", opened.id, None);

        entry.payload = format!("page: {}, anchor: {:?}", opened.page, opened.anchor);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ScheduleChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("ScheduleChanged", changed.id, None);

        entry.payload = format!(
            "change: {:?}, event: {} {:?}",
            changed.change,
            changed.event.id(),
            changed.event.title()
        );
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<GraphEdited, _>(|state, ui, _source, edited| {
        let mut entry = logged("GraphEdited", edited.id, None);

        entry.payload = format!("cause: {:?}, edits: {}", edited.cause, edited.edits.len());
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ScheduleViewChanged, _>(|state, ui, _source, shown| {
        let mut entry = logged("ScheduleViewChanged", shown.id, None);

        entry.payload = format!(
            "view: {:?}, first: {}, last: {}",
            shown.view, shown.first, shown.last
        );
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TimelineChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("TimelineChanged", changed.id, None);

        entry.payload = format!(
            "change: {:?}, item: {} {:?}",
            changed.change,
            changed.item.id(),
            changed.item.name()
        );
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<WaveformChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("WaveformChanged", changed.id, None);

        entry.payload = format!("change: {:?}", changed.change);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TransportChanged, _>(|state, ui, _source, changed| {
        let mut entry = logged("TransportChanged", changed.id, None);

        entry.payload = format!("action: {:?}, at: {}", changed.action, changed.at);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<KeyTapped, _>(|state, ui, _source, tapped| {
        let mut entry = logged("KeyTapped", tapped.id, None);

        entry.payload = format!("key: {:?}, text: {:?}", tapped.key, tapped.text);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<RowsCleared, _>(|state, ui, _source, cleared| {
        let mut entry = logged("RowsCleared", cleared.id, None);

        entry.payload = format!("group: {:?}, rows: {}", cleared.group, cleared.jobs.len());
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ChangeReached, _>(|state, ui, _source, reached| {
        let mut entry = logged("ChangeReached", reached.id, None);

        entry.payload = format!("change: {}, count: {}", reached.change, reached.count);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<EntryActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("EntryActivated", activated.id, None);

        entry.payload = format!("path: {}, change: {:?}", activated.path, activated.change);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<TextCopied, _>(|state, ui, _source, copied| {
        let mut entry = logged("TextCopied", copied.id, None);

        entry.payload = format!("text: {}", copied.text.replace('\n', " / "));
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<BytesCopied, _>(|state, ui, _source, copied| {
        let mut entry = logged("BytesCopied", copied.id, None);

        entry.payload = format!("text: {}", copied.text);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<IconActivated, _>(|state, ui, _source, activated| {
        let mut entry = logged("IconActivated", activated.id, None);

        entry.payload = format!("index: {}", activated.index);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<Renamed, _>(|state, ui, _source, renamed| {
        let mut entry = logged("Renamed", renamed.id, None);

        entry.payload = format!("index: {}, text: {}", renamed.index, renamed.text);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<CellEdited, _>(|state, ui, _source, edited| {
        let mut entry = logged("CellEdited", edited.id, None);

        entry.payload = format!("row: {}, column: {}", edited.row, edited.column);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<RowAdded, _>(|state, ui, _source, added| {
        let mut entry = logged("RowAdded", added.id, None);

        entry.payload = format!("row: {}", added.row);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<RowsDeleted, _>(|state, ui, _source, deleted| {
        event_log::record(state, ui, logged("RowsDeleted", deleted.id, None), false);
    });
    engine.on_custom::<CellRefused, _>(|state, ui, _source, refused| {
        let mut entry = logged("CellRefused", refused.id, None);

        entry.payload = format!(
            "row: {}, column: {}, message: {}",
            refused.row, refused.column, refused.message
        );
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<SiblingChosen, _>(|state, ui, _source, chosen| {
        let mut entry = logged("SiblingChosen", chosen.id, None);

        entry.payload = format!("level: {}, item: {}", chosen.level, chosen.item);
        event_log::record(state, ui, entry, false);
    });

    // Ctrl+D toggles the drawers on the page shown, through an action, as an application would.
    let toggle = engine.add_action(
        Action::new("Toggle drawers").shortcut(Shortcut::new(Key::Char('d'), Modifiers::CTRL)),
    );

    engine.on_action(toggle, |state: &mut ShowcaseState, ui| {
        let Some(root) = state.page_root else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        for id in children {
            if ui.get::<Drawer>(id).is_some() {
                drawer::post_toggle(ui, id);
            }
        }
    });

    // The Ruler page's rulers follow its canvas.
    engine.install_rulers();
    // Ctrl+F and Ctrl+H open the Find Bar page's bar.
    engine.install_find_bars();
    add_command_palette(engine);
    add_toasts(engine);

    state
}

/// Adds the window's toast host, the F8 shortcut that moves the focus to the newest toast, the
/// Undo action the Toasts page offers, and the Notify action that sends a notification after a
/// pause.  Toasts and the actions are logged.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
fn add_toasts(engine: &mut Engine<ShowcaseState>) {
    let mut host = ToastHost::new();

    host.set_layout_params(LayoutParams {
        stretch: FLOATING,
        ..LayoutParams::default()
    });

    let host = engine.add_widget(host);
    let undo = engine.add_action(Action::new("_Undo").named(pages::toasts::UNDO));

    engine.install_toasts(host);
    engine.on_action(undo, move |state, ui| {
        let mut entry = logged("Action", host, None);

        entry.payload = "label: Undo".to_string();
        event_log::record(state, ui, entry, false);
    });
    engine.on_toast_shown(move |state, ui, id| {
        let mut entry = logged("ToastShown", host, None);

        entry.payload = format!("toast: {}", id.0);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<ToastAction, _>(move |state, ui, _source, chosen| {
        let mut entry = logged("ToastAction", host, None);

        entry.payload = format!("toast: {}", chosen.id.0);
        event_log::record(state, ui, entry, false);
    });
    engine.on_toast_closed(move |state, ui, id, reason| {
        let mut entry = logged("ToastClosed", host, None);

        entry.payload = format!("toast: {}, reason: {reason:?}", id.0);
        event_log::record(state, ui, entry, false);
    });

    // The pause runs on a thread, so the window stays responsive while it waits.
    let notify = engine.add_action(Action::new("Notify in 5 s").named(pages::toasts::NOTIFY));
    let sender = engine.sender();

    engine.on_action(notify, move |_state, _ui| {
        let sender = sender.clone();

        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(pages::toasts::NOTIFY_DELAY_SECONDS));
            sender.post(EventTarget::ApplicationOnly, pages::toasts::NotifyNow);
        });
    });
    engine.on_custom::<pages::toasts::NotifyNow, _>(move |state, ui, _source, _| {
        let id = ui.notify(Notification::new(TITLE, "Sync finished"));
        let mut entry = logged("Notify", host, None);

        entry.payload = format!("notification: {}", id.0);
        event_log::record(state, ui, entry, false);
    });
}

/// Adds the window's command palette, as in the roadmap mockup: sample commands with
/// categories and shortcuts (one disabled), an `@` source listing sample forms, and the
/// Ctrl+Shift+P shortcut.  Running a command and closing the palette are logged.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
///
/// # Returns
///
/// The palette's ID.
fn add_command_palette(engine: &mut Engine<ShowcaseState>) -> WidgetId {
    let mut palette = CommandPalette::new(engine.actions());

    palette.add_source(
        '@',
        "Form",
        vec![
            SourceItem::new("contacts.prsc", "~/forms"),
            SourceItem::new("settings.prsc", "~/forms"),
            SourceItem::new("old-demo.prsc", "~/archive"),
        ],
    );
    palette.set_layout_params(LayoutParams {
        stretch: FLOATING,
        ..LayoutParams::default()
    });

    let palette = engine.add_widget(palette);
    let shift = Modifiers::CTRL | Modifiers::SHIFT;
    let commands = [
        (
            "File",
            "Save All",
            Some(Shortcut::new(Key::Char('s'), shift)),
            true,
        ),
        (
            "Run",
            "Build and Run",
            Some(Shortcut::new(Key::F(5), Modifiers::empty())),
            true,
        ),
        (
            "View",
            "Toggle Inspector",
            Some(Shortcut::new(Key::F(4), Modifiers::empty())),
            true,
        ),
        ("Edit", "Bring to Front", None, false),
        ("File", "Save As…", None, true),
        (
            "Edit",
            "Select All",
            Some(Shortcut::new(Key::Char('a'), Modifiers::CTRL)),
            true,
        ),
    ];

    for (category, label, shortcut, enabled) in commands {
        let mut action = Action::new(label).enabled(enabled);

        if let Some(shortcut) = shortcut {
            // Scoped to the palette, so Ctrl+A and the rest never take a key from a page.
            action = action
                .shortcut(shortcut)
                .scope(ShortcutScope::Subtree(palette));
        }

        let id = engine.add_action(action);

        if let Some(palette) = engine.widgets().get_as_mut::<CommandPalette>(palette) {
            palette.set_category(id, category);
        }

        engine.on_action(id, move |state, ui| {
            let entry = Described {
                kind: "Action".to_string(),
                ids: vec![palette],
                payload: format!("label: {label}"),
            };

            event_log::record(state, ui, entry, false);
        });
    }

    engine.install_command_palette(palette);
    engine.on_custom::<CommandRun, _>(|state, ui, _source, run| {
        let mut entry = logged("CommandRun", run.id, None);

        entry.payload = format!("action: {:?}", run.action);
        event_log::record(state, ui, entry, false);
    });
    engine.on_custom::<PaletteClosed, _>(|state, ui, _source, closed| {
        event_log::record(state, ui, logged("PaletteClosed", closed.id, None), false);
    });

    palette
}

/// Describes an extra widget's event for the event log.
///
/// # Arguments
///
/// * `kind` - The event's name.
/// * `id` - The widget.
/// * `reason` - Why it closed, for `PopoverClosed`.
///
/// # Returns
///
/// The log entry.
fn logged(
    kind: &str,
    id: pushrod::widget::WidgetId,
    reason: Option<PopoverCloseReason>,
) -> Described {
    Described {
        kind: kind.to_string(),
        ids: vec![id],
        payload: reason.map_or_else(String::new, |r| format!("reason: {r:?}")),
    }
}
