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

//! # Designer and Code tabs
//!
//! The editor shows the open form in one of two tabs: **Designer**, the form as it looks, and
//! **Code**, its handler file.  A strip above the editor holds the two tabs on the left and, on
//! the right, the form's name and a reminder that **F12** (Alt+Shift+S in a browser) switches.  While the Code tab shows,
//! a **Recipes…** button follows the tabs; it opens the
//! [Recipes dialog](crate::code::recipe_dialog).
//!
//! ```text
//!   editor pane
//!    ├── TabView           [Designer] [Code]
//!    │    ├── page 0       the Designer page
//!    │    └── page 1       the Code page
//!    ├── Text              ContactDialog   F12 switches     (right of the tabs)
//!    └── Button            Recipes…                         (after the tabs, Code tab only)
//! ```
//!
//! * **Clicking** a tab, **F12**, or **View ▸ Switch Tab** switches between them.
//! * **Each tab keeps its own place** for each form: the Designer its selection and scroll
//!   position ([`DesignerView`]), the Code tab its caret and scroll position ([`CodeView`]).
//!   Switching tabs never resets them, and coming back to a form finds them as they were.
//! * **Opening another form keeps the active tab**: in the Code tab, the next form opens in the
//!   Code tab too.
//!
//! [`EditorTabs`] is the model, with no widgets, so it is tested on its own; [`build`] adds the
//! widgets and [`show`] makes them match the model.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Designer
//!     Designer --> Code: F12 or click Code
//!     Code --> Designer: F12 or click Designer
//!     Designer --> Designer: open another form
//!     Code --> Code: open another form
//! ```

use crate::web;
use std::collections::HashMap;

use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::paint::TextJustify;
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;

use crate::workspace;

/// The reminder shown after the form's name on the right of the tab strip.
pub const SWITCH_HINT: &str = if web::BROWSER {
    "Alt+Shift+S switches"
} else {
    "F12 switches"
};

/// The height of the tab strip, in pixels: the height of a `TabView`'s tabs.
pub const STRIP_H: u32 = 24;

/// The width of the form's name and the reminder, on the right of the tab strip, in pixels.
pub const LABEL_W: u32 = 300;

/// The height of the label: the strip, less the line under the tabs and a pixel of space.
pub const LABEL_H: u32 = STRIP_H - 2;

/// The space between the label and the right-hand edge of the editor, in pixels.
pub const LABEL_INSET: u32 = 12;

/// The left edge of the **Recipes…** button, from the editor's left edge, in pixels: a little
/// after the Designer and Code tabs.
pub const RECIPES_X: i32 = 152;

/// The width of the **Recipes…** button, in pixels.
pub const RECIPES_W: u32 = 84;

/// The width of the **Open in IDE** button, in pixels: room for **Open in RustRover**.
pub const OPEN_IN_IDE_W: u32 = 148;

/// The gray of the form's name and the reminder.
pub const LABEL_COLOR: Color = Color::RGB(150, 150, 150);

/// The color behind the tabs: the strip, and the tabs that are not shown.
pub const STRIP_COLOR: Color = Color::RGB(235, 235, 235);

/// The color of the shown tab and of the Code page.
pub const PAGE_COLOR: Color = Color::WHITE;

/// The color of the labels of the tabs that are not shown.
pub const IDLE_TEXT_COLOR: Color = Color::RGB(120, 120, 120);

/// The size of the label's font, in points.
const LABEL_SIZE: u16 = 13;

/// The space between the form's name and the reminder.
const LABEL_GAP: &str = "   ";

/// One of the editor's two tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum EditorTab {
    /// The form as it looks, to place and arrange widgets.
    #[default]
    Designer,
    /// The form's handler file.
    Code,
}

impl EditorTab {
    /// Both tabs, left to right.
    pub const ALL: [EditorTab; 2] = [EditorTab::Designer, EditorTab::Code];

    /// Returns the tab's title.
    ///
    /// # Returns
    ///
    /// `Designer` or `Code`.
    pub fn title(self) -> &'static str {
        match self {
            EditorTab::Designer => "Designer",
            EditorTab::Code => "Code",
        }
    }

    /// Returns the tab's position in the strip.
    ///
    /// # Returns
    ///
    /// 0 for Designer, 1 for Code.
    pub fn index(self) -> usize {
        match self {
            EditorTab::Designer => 0,
            EditorTab::Code => 1,
        }
    }

    /// Returns the tab at a position in the strip.
    ///
    /// # Arguments
    ///
    /// * `index` - The position, from 0.
    ///
    /// # Returns
    ///
    /// The tab, or `None` past the last one.
    pub fn from_index(index: usize) -> Option<EditorTab> {
        EditorTab::ALL.get(index).copied()
    }

    /// Returns the other tab, the one **F12** switches to.
    ///
    /// # Returns
    ///
    /// Code for Designer, Designer for Code.
    pub fn other(self) -> EditorTab {
        match self {
            EditorTab::Designer => EditorTab::Code,
            EditorTab::Code => EditorTab::Designer,
        }
    }
}

/// Where the Designer tab was for a form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesignerView {
    /// The selected widget's name; `None` when nothing is selected.
    pub selected: Option<String>,
    /// How far the form is scrolled, in pixels.
    pub scroll: Point,
}

/// A position in the code: a line and a column, both counted from 1, as the status bar shows
/// them (`Ln 9, Col 5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caret {
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1.
    pub column: usize,
}

impl Default for Caret {
    /// The start of the file.
    ///
    /// # Returns
    ///
    /// Line 1, column 1.
    fn default() -> Self {
        Self { line: 1, column: 1 }
    }
}

/// Where the Code tab was for a form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeView {
    /// The caret.
    pub caret: Caret,
    /// How far the code is scrolled, in pixels.
    pub scroll: Point,
}

/// Where both tabs were for one form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormViews {
    /// The Designer tab's place.
    pub designer: DesignerView,
    /// The Code tab's place.
    pub code: CodeView,
}

/// The editor's tabs: which one is active, the open form, and each form's place in both tabs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditorTabs {
    /// The active tab.
    active: EditorTab,
    /// The open form's name; `None` when no form is open.
    form: Option<String>,
    /// Each form's place in both tabs, by the form's name.
    views: HashMap<String, FormViews>,
}

impl EditorTabs {
    /// Creates the tabs with no form open and the Designer active.
    ///
    /// # Returns
    ///
    /// The tabs.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the active tab.
    ///
    /// # Returns
    ///
    /// The tab.
    pub fn active(&self) -> EditorTab {
        self.active
    }

    /// Makes a tab the active one.  Neither tab's place changes.
    ///
    /// # Arguments
    ///
    /// * `tab` - The tab.
    ///
    /// # Returns
    ///
    /// `true` if the active tab changed.
    pub fn select(&mut self, tab: EditorTab) -> bool {
        let changed = self.active != tab;

        self.active = tab;
        changed
    }

    /// Switches to the other tab, as **F12** does.  Neither tab's place changes.
    ///
    /// # Returns
    ///
    /// The tab now active.
    pub fn switch(&mut self) -> EditorTab {
        self.active = self.active.other();
        self.active
    }

    /// Returns the open form's name.
    ///
    /// # Returns
    ///
    /// The name, or `None` when no form is open.
    pub fn form(&self) -> Option<&str> {
        self.form.as_deref()
    }

    /// Opens a form, or closes the open one.  The active tab stays as it is, and a form opened
    /// before comes back with both tabs where they were.
    ///
    /// # Arguments
    ///
    /// * `form` - The form's name; `None` to close the open form.
    pub fn open_form(&mut self, form: Option<&str>) {
        self.form = form.map(str::to_string);

        if let Some(name) = form {
            self.views.entry(name.to_string()).or_default();
        }
    }

    /// Returns the open form's place in both tabs.
    ///
    /// # Returns
    ///
    /// The places, or `None` when no form is open.
    pub fn views(&self) -> Option<&FormViews> {
        self.form.as_ref().and_then(|name| self.views.get(name))
    }

    /// Returns the open form's place in both tabs, to change.  The designer and the code editor
    /// update it as the selection, the caret, or the scroll position changes.
    ///
    /// # Returns
    ///
    /// The places, or `None` when no form is open.
    pub fn views_mut(&mut self) -> Option<&mut FormViews> {
        self.form.as_ref().and_then(|name| self.views.get_mut(name))
    }

    /// Returns the text on the right of the tab strip.
    ///
    /// # Returns
    ///
    /// The form's name and the reminder (`ContactDialog   F12 switches`), or an empty string
    /// when no form is open.
    pub fn label(&self) -> String {
        self.form
            .as_ref()
            .map(|name| format!("{name}{LABEL_GAP}{SWITCH_HINT}"))
            .unwrap_or_default()
    }
}

/// The IDs of the tab strip's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditorTabIds {
    /// The tab view holding both tabs and their pages.
    pub tabs: WidgetId,
    /// The Designer page, which the designer adds its widgets to.
    pub designer: WidgetId,
    /// The Code page, which the code editor adds its widgets to.
    pub code: WidgetId,
    /// The form's name and the reminder, on the right of the strip.
    pub label: WidgetId,
    /// The **Recipes…** button after the tabs, shown with the Code tab.
    pub recipes: WidgetId,
    /// The **Open in IDE** button after **Recipes…**, shown with the Code tab while there is a
    /// preferred IDE.
    pub open_in_ide: WidgetId,
}

/// The editor pane's layout: the tab view fills the pane, the label sits on the right of the tab
/// strip, on top of it, and the **Recipes…** and **Open in IDE** buttons after the tabs.
#[derive(Debug)]
pub struct EditorLayout;

impl Layout for EditorLayout {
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

    /// Places the tab view over the whole pane and the label at the right of the strip.
    ///
    /// # Arguments
    ///
    /// * `children` - The tab view, then the label, then the **Recipes…** and **Open in IDE**
    ///   buttons.
    /// * `bounds` - The pane's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let label_w = LABEL_W.min(bounds.w.saturating_sub(LABEL_INSET));
        let label_x = bounds.x + bounds.w.saturating_sub(label_w + LABEL_INSET) as i32;

        children
            .iter()
            .enumerate()
            .map(|(i, _)| match i {
                0 => bounds,
                // Above the line under the tabs, which neither may cover.
                1 => Rect::new(label_x, bounds.y, label_w, LABEL_H),
                2 => Rect::new(bounds.x + RECIPES_X, bounds.y + 1, RECIPES_W, LABEL_H - 1),
                _ => Rect::new(
                    bounds.x + RECIPES_X + RECIPES_W as i32,
                    bounds.y + 1,
                    OPEN_IN_IDE_W,
                    LABEL_H - 1,
                ),
            })
            .collect()
    }
}

/// Adds the tab strip to the editor pane: the Designer and Code tabs with their pages, filling
/// the pane, and the label on the right of the strip.  The Designer is shown first.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The editor pane.
///
/// # Returns
///
/// The strip's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> EditorTabIds {
    let extent = engine
        .widgets()
        .get(pane)
        .map_or(size(STRIP_H * 4, STRIP_H * 4), |p| p.get_size());

    if let Some(pane) = engine.widgets().get_mut(pane) {
        pane.set_layout(Box::new(EditorLayout));
    }

    let mut view = TabView::new().size(extent.w, extent.h);

    for tab in EditorTab::ALL {
        view = view.with_page(tab.title());
    }

    view.set_color(STRIP_COLOR);

    let tabs = engine.add_child_widget(pane, view);

    let mut label = Text::new("")
        .size(LABEL_W, LABEL_H)
        .font(Font::default().with_size(LABEL_SIZE))
        .font_color(LABEL_COLOR)
        .justify(TextJustify::Right);

    label.set_color(STRIP_COLOR);

    let label = engine.add_child_widget(pane, label);
    let recipes = add_strip_button(engine, pane, "Recipes…", RECIPES_W);
    let open_in_ide = add_strip_button(engine, pane, "Open in IDE", OPEN_IN_IDE_W);
    let (buttons, pages) = engine
        .widgets()
        .get_as::<TabView>(tabs)
        .map(|v| (v.tabs(), v.pages()))
        .unwrap_or_default();

    // As in the mockups: the shown tab is white with black text, the others gray with gray
    // text; the Designer page is the editor's gray and the Code page is white.
    for &button in &buttons {
        if let Some(button) = engine.widgets().get_as_mut::<Button>(button) {
            button.set_style(
                VisualState::CHECKED,
                StateStyle::default()
                    .with_background(PAGE_COLOR)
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

    for (tab, color) in [
        (EditorTab::Designer, workspace::EDITOR_COLOR),
        (EditorTab::Code, PAGE_COLOR),
    ] {
        if let Some(&page) = pages.get(tab.index())
            && let Some(panel) = engine.widgets().get_as_mut::<Panel>(page)
        {
            panel.set_color(color);
        }
    }

    let page = |tab: EditorTab| pages.get(tab.index()).copied().unwrap_or(tabs);

    EditorTabIds {
        tabs,
        designer: page(EditorTab::Designer),
        code: page(EditorTab::Code),
        label,
        recipes,
        open_in_ide,
    }
}

/// Adds a button that is flat on the strip, as the tabs are, and hidden until it applies.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The editor pane.
/// * `text` - The button's text.
/// * `width` - Its width, in pixels.
///
/// # Returns
///
/// The button's ID.
fn add_strip_button<S: 'static>(
    engine: &mut Engine<S>,
    pane: WidgetId,
    text: &str,
    width: u32,
) -> WidgetId {
    let mut button = Button::new(text).size(width, LABEL_H - 1);

    button.set_style(
        VisualState::empty(),
        StateStyle::default()
            .with_background(STRIP_COLOR)
            .with_foreground(Color::BLACK),
    );
    button.set_hidden(true);
    engine.add_child_widget(pane, button)
}

/// Returns the tab the tab view shows.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The strip's widgets.
///
/// # Returns
///
/// The tab, or `None` if the tab view is missing.
pub fn shown_tab(cache: &WidgetCache, ids: &EditorTabIds) -> Option<EditorTab> {
    cache
        .get_as::<TabView>(ids.tabs)
        .and_then(TabView::selected_page)
        .and_then(EditorTab::from_index)
}

/// Makes the widgets match the model: shows the active tab's page and writes the label.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The strip's widgets.
/// * `tabs` - The model.
pub fn show(cache: &mut WidgetCache, ids: &EditorTabIds, tabs: &EditorTabs) {
    if let Some(view) = cache.get_as_mut::<TabView>(ids.tabs)
        && view.selected_page() != Some(tabs.active().index())
    {
        view.select_page(tabs.active().index());
    }

    let label = tabs.label();

    if let Some(text) = cache.get_as_mut::<Text>(ids.label)
        && text.get_text() != label
    {
        text.set_text(label);
    }
}
