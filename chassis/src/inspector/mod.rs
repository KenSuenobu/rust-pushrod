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

//! # The inspector drawer
//!
//! The right-hand drawer: what is selected, and room to edit it without covering the form.  It
//! is a drawer, not a callout: it never covers the form, stays open between selections, and has
//! room for long lists.
//!
//! ```text
//!   Inspector pane (InspectorLayout)
//!    ├── "INSPECTOR"                  the caption, and the close button (×) at its right
//!    ├── OkButton                     the name
//!    ├── Button · ID 7 · pushrod.button   the type, object ID, and registry type name
//!    ├── TabView   [Properties] [Events] [Assistant]
//!    │    ├── Properties page         the property grid (see the grid module)
//!    │    ├── Events page             the handler the caret is in, and every event (see the
//!    │    │                           events module)
//!    │    └── Assistant               opens the chat
//!    ├── chat                         over all of these while it is open (see assistant::chat)
//!    └── live inspector               over them while the Live tab has a widget selected (see
//!                                     live::inspector)
//! ```
//!
//! * **It follows what you are looking at** ([`InspectorTarget`]).  In the Designer it shows the
//!   selected widget; with nothing selected, the form's own properties.  In the Code tab it
//!   follows the caret: the widget whose handler the caret is in, or the function itself when it
//!   is no widget's ([`function_at_caret`]).
//! * **F4 or the close button collapses it**, and F4 or **View ▸ Toggle Inspector** restores it
//!   ([`crate::workspace::toggle_inspector`]).  The pane keeps its place in the workspace's
//!   split view, so the editor takes the width while it is collapsed and gives it back.
//!
//! ```mermaid
//! flowchart LR
//!     select[Designer selection] --> target[InspectorTarget]
//!     caret[Code caret] --> handler[function_at_caret] --> target
//!     none[Nothing selected] --> form[The form's own properties] --> target
//!     target --> show[show: name, details, pages]
//!     close[F4 or the close button] --> collapse[Collapse or restore the pane]
//! ```

pub mod action_dialog;
pub mod behaviors;
pub mod bind_dialog;
pub mod bindings;
pub mod editors;
pub mod events;
pub mod grid;
pub mod icon_picker;
pub mod names;

use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;

use crate::app::ChassisState;
use crate::code::view::function_at_caret;
use crate::designer::selection::{self, InspectorIds, SelectionSummary};
use crate::editor_tabs::EditorTab;
use crate::workspace::{self, CAPTION_COLOR, CAPTION_H, CAPTION_INSET, CAPTION_SIZE, PANE_COLOR};

/// The glyph on the close button.
pub const CLOSE_GLYPH: char = '×';

/// The close button's width and height, in pixels.
pub const CLOSE_SIZE: u32 = 20;

/// The space between the close button and the pane's top and right edges, in pixels.
pub const CLOSE_INSET: i32 = 4;

/// Where the tab strip starts, from the top of the pane, in pixels: under the name and details.
pub const TABS_TOP: i32 = 90;

/// The color behind the tabs that are not shown.
pub const STRIP_COLOR: Color = Color::RGB(235, 235, 235);

/// The gray of the tab titles that are not shown.
pub const IDLE_TEXT_COLOR: Color = Color::RGB(150, 150, 150);

/// The height of the name's line, in pixels.
pub const NAME_H: u32 = 30;

/// The height of the details line, in pixels.
pub const DETAILS_H: u32 = 20;

/// The width of the caption, name, and details lines: the narrowest inspector, less the insets.
pub const LINE_W: u32 = workspace::INSPECTOR_MIN - 2 * CAPTION_INSET.0 as u32;

/// The pages of the inspector's tab view, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    /// The target's properties.
    Properties,
    /// The target's events and handlers.
    Events,
    /// Opens the [chat](crate::assistant::chat) over the inspector.
    Assistant,
}

impl InspectorTab {
    /// The tabs, in the order the tab view shows them.
    pub const ALL: [InspectorTab; 3] = [
        InspectorTab::Properties,
        InspectorTab::Events,
        InspectorTab::Assistant,
    ];

    /// Returns the tab's title.
    ///
    /// # Returns
    ///
    /// `Properties`, `Events`, or `Assistant`.
    pub fn title(self) -> &'static str {
        match self {
            InspectorTab::Properties => "Properties",
            InspectorTab::Events => "Events",
            InspectorTab::Assistant => "Assistant",
        }
    }

    /// Returns the tab's page number in the tab view.
    ///
    /// # Returns
    ///
    /// 0 for Properties, 1 for Events, 2 for Assistant.
    pub fn index(self) -> usize {
        match self {
            InspectorTab::Properties => 0,
            InspectorTab::Events => 1,
            InspectorTab::Assistant => 2,
        }
    }
}

/// What the inspector shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectorTarget {
    /// The selected widget (or several), in the Designer.
    Widget(SelectionSummary),
    /// The open form's own properties: nothing is selected.
    Form(String),
    /// The widget whose handler the Code tab's caret is in.
    HandlerWidget {
        /// The widget, which is selected.
        widget: SelectionSummary,
        /// The handler's name.
        handler: String,
    },
    /// The function the Code tab's caret is in, when it is no selected widget's handler.
    Handler {
        /// The handler's name.
        name: String,
        /// Its line in the handler file, from 1.
        line: usize,
    },
    /// No form is open.
    Nothing,
}

impl InspectorTarget {
    /// Returns the inspector's four lines for the target: the name, the details, the position,
    /// and the size.
    ///
    /// # Returns
    ///
    /// The lines; the position and size are empty unless a widget is selected.
    pub fn lines(&self) -> [String; 4] {
        match self {
            InspectorTarget::Widget(summary)
            | InspectorTarget::HandlerWidget {
                widget: summary, ..
            } => selection::inspector_lines(Some(summary)),
            InspectorTarget::Form(name) => [
                name.clone(),
                "Form properties".to_string(),
                String::new(),
                String::new(),
            ],
            InspectorTarget::Handler { name, line } => [
                name.clone(),
                format!("Handler · line {line}"),
                String::new(),
                String::new(),
            ],
            InspectorTarget::Nothing => selection::inspector_lines(None),
        }
    }

    /// Returns what the Events page says for the target.
    ///
    /// # Returns
    ///
    /// The text of the Events page.
    pub fn events_text(&self) -> String {
        match self {
            InspectorTarget::Handler { name, .. }
            | InspectorTarget::HandlerWidget { handler: name, .. } => format!("Handler: {name}"),
            InspectorTarget::Widget(summary) if summary.object.is_some() => {
                "EVENTS  (dot = has code)".to_string()
            }
            InspectorTarget::Widget(_) => "Select one widget to see its events".to_string(),
            InspectorTarget::Form(_) => "The form's handlers are in the Code tab".to_string(),
            InspectorTarget::Nothing => String::new(),
        }
    }
}

/// Works out what the inspector shows now.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `selection` - The Designer's selection; `None` when nothing is selected.
///
/// # Returns
///
/// In the Code tab, the widget whose handler the caret is in, or the function at the caret when
/// it is not the selected widget's; otherwise the selected widget, the form's own properties when nothing is selected, or nothing when no form is open.
pub fn target(state: &ChassisState, selection: Option<SelectionSummary>) -> InspectorTarget {
    let Some(form) = state.editor.form() else {
        return selection.map_or(InspectorTarget::Nothing, InspectorTarget::Widget);
    };

    if state.editor.active() == EditorTab::Code
        && let Some(function) = function_at_caret(state)
    {
        return match selection {
            Some(widget) if widget.object.is_some() && widget.object == function.object => {
                InspectorTarget::HandlerWidget {
                    widget,
                    handler: function.name.clone(),
                }
            }
            _ => InspectorTarget::Handler {
                name: function.name.clone(),
                line: function.line,
            },
        };
    }

    selection.map_or_else(
        || InspectorTarget::Form(form.to_string()),
        InspectorTarget::Widget,
    )
}

/// Makes the inspector show a target.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The inspector's widgets.
/// * `target` - What to show.
pub fn show(cache: &mut WidgetCache, ids: &InspectorIds, target: &InspectorTarget) {
    selection::show_lines(cache, ids, target.lines());
    show_events(cache, ids, target);
}

/// Writes the Events page's text for a target.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The inspector's widgets.
/// * `target` - What to show.
fn show_events(cache: &mut WidgetCache, ids: &InspectorIds, target: &InspectorTarget) {
    let events = target.events_text();

    if let Some(text) = cache.get_as_mut::<Text>(ids.events)
        && text.get_text() != events
    {
        text.set_text(events);
    }
}

/// Shows the inspector for the current selection and caret: its lines, its Events page, its
/// property grid, and what the [chat](crate::assistant::chat) attaches to the next message.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
/// * `summary` - The Designer's selection; `None` when nothing is selected.
pub fn refresh(cache: &mut WidgetCache, state: &ChassisState, summary: Option<SelectionSummary>) {
    let target = target(state, summary);

    show(cache, &state.ids.inspector, &target);
    grid::show(cache, state, &target);
    events::show(cache, state, &target);
    crate::designer::overlay::show(cache, state);
    crate::assistant::chat::show(cache, state);
}

/// The inspector pane's layout: the caption, name, and details at the top, the tab view filling
/// the rest, and the close button in the upper right-hand corner.
#[derive(Debug)]
pub struct InspectorLayout;

impl Layout for InspectorLayout {
    /// Measures the pane: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The pane's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places the pane's children.  The chat, or the live inspector, hides the others while it
    /// shows, and fills the pane.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible ones: the caption, the name, the details, the tab view, and
    ///   the close button; or the chat, or the live inspector, alone.
    /// * `bounds` - The pane's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        if children.len() == 1 {
            return vec![bounds];
        }

        let x = bounds.x + CAPTION_INSET.0;
        let name_y = bounds.y + CAPTION_INSET.1 + CAPTION_H as i32 + 6;
        let close_x = bounds.x + bounds.w.saturating_sub(CLOSE_SIZE) as i32 - CLOSE_INSET;
        let tabs_h = bounds.h.saturating_sub(TABS_TOP as u32);

        (0..children.len())
            .map(|i| match i {
                0 => Rect::new(x, bounds.y + CAPTION_INSET.1, LINE_W, CAPTION_H),
                1 => Rect::new(x, name_y, LINE_W, NAME_H),
                2 => Rect::new(x, name_y + NAME_H as i32, LINE_W, DETAILS_H),
                3 => Rect::new(bounds.x, bounds.y + TABS_TOP, bounds.w, tabs_h),
                _ => Rect::new(close_x, bounds.y + CLOSE_INSET, CLOSE_SIZE, CLOSE_SIZE),
            })
            .collect()
    }
}

/// The widgets the inspector's tab view and close button add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelIds {
    /// The tab view.
    pub tabs: WidgetId,
    /// The Properties page.
    pub properties: WidgetId,
    /// The Events page's text.
    pub events: WidgetId,
    /// The Events page's list of events.
    pub event_list: WidgetId,
    /// The close button.
    pub close: WidgetId,
}

/// Adds the tab view and the close button to the inspector pane, after its caption, name, and
/// details, and gives the pane its layout.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The inspector's pane.
/// * `marks` - The breakpoint marks the Events list draws.
///
/// # Returns
///
/// The IDs of the tab view, its Properties page, the Events text, and the close button.
pub fn build_panel<S: 'static>(
    engine: &mut Engine<S>,
    pane: WidgetId,
    marks: events::Marks,
) -> PanelIds {
    if let Some(pane) = engine.widgets().get_mut(pane) {
        pane.set_layout(Box::new(InspectorLayout));
    }

    let mut view = TabView::new().size(workspace::INSPECTOR_W, workspace::INSPECTOR_W);

    for tab in InspectorTab::ALL {
        view = view.with_page(tab.title());
    }

    view.set_color(STRIP_COLOR);

    let tabs = engine.add_child_widget(pane, view);
    let (buttons, pages) = engine
        .widgets()
        .get_as::<TabView>(tabs)
        .map(|v| (v.tabs(), v.pages()))
        .unwrap_or_default();

    for &button in &buttons {
        if let Some(button) = engine.widgets().get_as_mut::<Button>(button) {
            button.set_style(
                VisualState::CHECKED,
                StateStyle::default()
                    .with_background(PANE_COLOR)
                    .with_foreground(Color::BLACK)
                    .with_border_width(0),
            );
            button.set_style(
                VisualState::empty(),
                StateStyle::default()
                    .with_background(STRIP_COLOR)
                    .with_foreground(IDLE_TEXT_COLOR)
                    .with_border_width(0),
            );
        }
    }

    let page = |tab: InspectorTab| pages.get(tab.index()).copied().unwrap_or(tabs);

    for tab in InspectorTab::ALL {
        if let Some(panel) = engine
            .widgets()
            .get_as_mut::<pushrod_widgets::panel::Panel>(page(tab))
        {
            panel.set_color(PANE_COLOR);
        }
    }

    let mut events = Text::new("")
        .at(CAPTION_INSET.0, CAPTION_INSET.1)
        .size(LINE_W, CAPTION_H)
        .font(Font::default().with_size(CAPTION_SIZE))
        .font_color(CAPTION_COLOR);

    events.set_color(PANE_COLOR);

    let events_page = page(InspectorTab::Events);
    let events = engine.add_child_widget(events_page, events);
    let event_list = events::build(engine, events_page, marks);
    let close = engine.add_child_widget(
        pane,
        GlyphButton::new(CLOSE_GLYPH)
            .size(CLOSE_SIZE, CLOSE_SIZE)
            .font_color(CAPTION_COLOR),
    );

    PanelIds {
        tabs,
        properties: page(InspectorTab::Properties),
        events,
        event_list,
        close,
    }
}

/// Makes the close button collapse the inspector, and a click on an event open its handler.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `close` - The close button.
/// * `event_list` - The Events page's list.
pub fn connect(engine: &mut Engine<ChassisState>, close: WidgetId, event_list: WidgetId) {
    events::connect(engine, event_list);

    engine.on_click(close, |state: &mut ChassisState, ui| {
        workspace::toggle_inspector(ui.widgets(), &state.ids.workspace);
    });
}
