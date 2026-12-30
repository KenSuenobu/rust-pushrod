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

//! # The widget palette
//!
//! The Palette section at the bottom of the left drawer: every widget type in the [widget
//! registry](pushrod::registry::WidgetRegistry), with its icon and display name, ready to be
//! dragged onto the form.
//!
//! ```text
//!   Palette pane (PaletteLayout)
//!    ├── "PALETTE"              the caption (added by the workspace)
//!    ├── [Search widgets]       a text field that filters every section
//!    └── Container              the scroller: its content (SectionStack) holds the sections
//!         ├── Expander  Basic       ─┐
//!         ├── Expander  Values       │ one per category that has types, each holding a
//!         ├── Expander  Containers   │ ToolPalette in its List layout and Drag mode
//!         ├── Expander  Lists        │
//!         ├── Expander  Layouts      │
//!         └── Expander  Acme        ─┘ one per other widget library, by its type-name prefix
//! ```
//!
//! * **Sections** come from the registry ([`groups`]), with the designer's Column, Row, and Form
//!   layouts added to Layouts (see the [`layouts`](super::layouts) module).  The standard
//!   `pushrod.` types sit in Basic, Values, Containers, Lists, and Layouts, in the order of
//!   [`STANDARD`]; a standard type Chassis does not know yet goes to Layouts if its name holds `layout`, or else to Basic.
//!   Every other prefix is a widget library, and gets a section of its own, titled from the
//!   prefix (`acme_charts.pie` is **Pie** in **Acme Charts**).  So a library that registers its
//!   types appears without any change to Chassis.  A category with no types has no section.
//! * **Search** ([`search`]) keeps only the types whose name holds the text, ignoring case.
//!   Sections without a match hide, the others open; clearing the search puts every section
//!   back as it was.
//! * **Basic** starts expanded and the others collapsed, as in the mockup.
//! * **Scrolling:** when the shown sections are taller than the pane, a vertical scroll bar
//!   shows by itself, and the wheel scrolls the sections; it hides again once they fit.  The
//!   caption and the search field stay at the top.
//! * Each section is an extra-widgets [`ToolPalette`] in Drag mode: pressing a type selects it,
//!   and dragging it out carries a `ToolDrag` naming its display name.  Placing it on the form
//!   is the designer's drag and drop (3.3).
//!
//! ```mermaid
//! flowchart LR
//!     registry[Widget registry] --> groups[groups: categories and libraries]
//!     groups --> sections[One expander and tool palette per group]
//!     typed[Typing in Search widgets] --> search[search]
//!     search --> filter[Each tool palette filters its types]
//!     filter --> hide[Sections without a match hide; the others open]
//! ```

use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Column, Layout, LayoutParams, Margin, SizeHint};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_extra_widgets::tool_palette::{ToolItem, ToolLayout, ToolMode, ToolPalette};
use pushrod_widgets::expander::{Expander, HEADER_HEIGHT};
use pushrod_widgets::text_field::TextField;

use crate::designer::layouts::LayoutKind;
use crate::workspace::{self, DRAWER_W, PANE_COLOR};

/// The type-name prefix of the standard widgets, which Chassis sorts into its own categories.
pub const STANDARD_PREFIX: &str = "pushrod";

/// What the search field shows while empty.
pub const SEARCH_PLACEHOLDER: &str = "Search widgets";

/// Where the search field starts, from the top of the pane, in pixels: under the caption.
pub const SEARCH_TOP: i32 = 32;

/// The search field's height, in pixels.
pub const SEARCH_H: u32 = 22;

/// The space between the search field and the first section, in pixels.
pub const SEARCH_GAP: i32 = 8;

/// Where the sections start, from the left edge of the pane, in pixels: the triangles line up
/// with the `PALETTE` caption, as the Project sections do.
pub const SECTION_X: i32 = 9;

/// The space before a type's icon, in pixels: the icons line up with the section titles.
pub const ROW_INDENT: u32 = 10;

/// The height of a type's row, in pixels: the same as a row of the Project sections.
pub const ROW_H: u32 = pushrod_widgets::list_view::DEFAULT_ROW_HEIGHT;

/// A group of widget types in the palette.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    /// Labels, buttons, check boxes, text fields, and other simple controls.
    Basic,
    /// Controls that show or pick a number: sliders, progress bars, scroll bars.
    Values,
    /// Widgets that hold other widgets: group boxes, frames, panels, tab views.
    Containers,
    /// Lists of rows.
    Lists,
    /// Layouts that arrange the widgets inside them.
    Layouts,
    /// The types of one widget library other than pushrod-widgets, by its type-name prefix,
    /// such as `acme`.
    Library(String),
}

impl Category {
    /// Returns the section's title.
    ///
    /// # Returns
    ///
    /// `Basic`, `Values`, `Containers`, `Lists`, or `Layouts`; for a library, its prefix as
    /// words, such as `Acme Charts` for `acme_charts`; `Other` for types named without a prefix.
    pub fn title(&self) -> String {
        match self {
            Category::Basic => "Basic".to_string(),
            Category::Values => "Values".to_string(),
            Category::Containers => "Containers".to_string(),
            Category::Lists => "Lists".to_string(),
            Category::Layouts => "Layouts".to_string(),
            Category::Library(prefix) if prefix.is_empty() => "Other".to_string(),
            Category::Library(prefix) => words(prefix),
        }
    }
}

/// A standard widget type Chassis knows: its type name without the `pushrod.` prefix, its
/// display name, its category, and its icon's file name in `chassis/assets/palette`.
pub type StandardType = (&'static str, &'static str, Category, &'static str);

/// The standard widget types, in the order the palette lists them.  The first of Basic follow
/// the mockup.
pub const STANDARD: &[StandardType] = &[
    ("text", "Label", Category::Basic, "label"),
    ("boxed_label", "Boxed Label", Category::Basic, "boxed_label"),
    ("button", "Button", Category::Basic, "button"),
    (
        "image_button",
        "Image Button",
        Category::Basic,
        "image_button",
    ),
    ("check_box", "Check Box", Category::Basic, "check_box"),
    (
        "radio_button",
        "Radio Button",
        Category::Basic,
        "radio_button",
    ),
    ("text_field", "Text Field", Category::Basic, "text_field"),
    ("separator", "Separator", Category::Basic, "separator"),
    (
        "glyph_button",
        "Glyph Button",
        Category::Basic,
        "glyph_button",
    ),
    ("image", "Image", Category::Basic, "image"),
    ("icon", "Icon", Category::Basic, "icon"),
    ("link_label", "Link Label", Category::Basic, "link_label"),
    (
        "validation_summary",
        "Validation Summary",
        Category::Basic,
        "validation_summary",
    ),
    ("switch", "Switch", Category::Basic, "switch"),
    ("spinner", "Spinner", Category::Basic, "spinner"),
    ("slider", "Slider", Category::Values, "slider"),
    ("spin_box", "Spin Box", Category::Values, "spin_box"),
    (
        "progress_bar",
        "Progress Bar",
        Category::Values,
        "progress_bar",
    ),
    ("scroll_bar", "Scroll Bar", Category::Values, "scroll_bar"),
    ("group_box", "Group Box", Category::Containers, "group_box"),
    ("frame", "Frame", Category::Containers, "frame"),
    ("panel", "Panel", Category::Containers, "panel"),
    ("tab_view", "Tab View", Category::Containers, "tab_view"),
    ("list_view", "List View", Category::Lists, "list_view"),
    ("table_view", "Table View", Category::Lists, "table_view"),
    ("spacer", "Spacer", Category::Layouts, "spacer"),
];

/// The icon of a layout Chassis does not know by name.
const LAYOUT_ICON: &str = "layout";

/// The icon of a type Chassis does not know by name, such as one from another library.
const WIDGET_ICON: &str = "widget";

/// Returns the name a palette icon is drawn by.
///
/// # Arguments
///
/// * `name` - The icon's file name, without `.png`.
///
/// # Returns
///
/// The image store key of the 16 by 16 image embedded from `chassis/assets/palette` (see
/// [`assets`](crate::assets)), such as `chassis:assets/palette/button.png`.
pub fn icon_path(name: &str) -> String {
    crate::assets::key(&format!("palette/{name}.png"))
}

/// Turns a snake-case name into words with capitals.
///
/// # Arguments
///
/// * `name` - The name, such as `tree_view`.
///
/// # Returns
///
/// The words, such as `Tree View`.  Empty parts are skipped.
pub fn words(name: &str) -> String {
    name.split(['_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();

            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// One widget type as the palette lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    /// The registered type name, such as `pushrod.button`.
    pub type_name: String,
    /// The name the palette shows, such as `Button`.
    pub name: String,
    /// The section it is listed in.
    pub category: Category,
    /// The image store key of its 16 by 16 icon (see [`icon_path`]).
    pub icon: String,
}

impl PaletteEntry {
    /// Describes a registered type: its display name, category, and icon.
    ///
    /// # Arguments
    ///
    /// * `type_name` - The registered type name, such as `pushrod.button` or `acme.gauge`.
    ///
    /// # Returns
    ///
    /// The entry.  A standard type in [`STANDARD`] takes its name, category, and icon from
    /// there; any other type is named from what follows its prefix, and goes to Layouts, Basic,
    /// or its library's section.
    pub fn of(type_name: &str) -> Self {
        if let Some(kind) = LayoutKind::of_type(type_name) {
            return Self {
                type_name: type_name.to_string(),
                name: kind.name().to_string(),
                category: Category::Layouts,
                icon: icon_path(kind.name().to_lowercase().as_str()),
            };
        }

        let (prefix, local) = type_name.split_once('.').unwrap_or(("", type_name));
        let (name, category, icon) = if prefix == STANDARD_PREFIX {
            match STANDARD.iter().find(|(known, ..)| *known == local) {
                Some((_, name, category, icon)) => (name.to_string(), category.clone(), *icon),
                None if local.contains("layout") => (words(local), Category::Layouts, LAYOUT_ICON),
                None => (words(local), Category::Basic, WIDGET_ICON),
            }
        } else {
            (
                words(local),
                Category::Library(prefix.to_string()),
                WIDGET_ICON,
            )
        };

        Self {
            type_name: type_name.to_string(),
            name,
            category,
            icon: icon_path(icon),
        }
    }

    /// Returns where the entry sorts within its section: the designer's layouts first
    /// ([`LayoutKind::PLACEABLE`]), then the standard types in [`STANDARD`] order, then the
    /// others by name.
    ///
    /// # Returns
    ///
    /// The position among the layouts, or after them in [`STANDARD`] (or past its end when not
    /// there), and the display name.
    fn order(&self) -> (usize, String) {
        let layouts = LayoutKind::PLACEABLE.len();

        if let Some(at) = LayoutKind::PLACEABLE
            .iter()
            .position(|kind| kind.type_name() == Some(self.type_name.as_str()))
        {
            return (at, self.name.clone());
        }

        let known = self
            .type_name
            .strip_prefix(STANDARD_PREFIX)
            .and_then(|rest| rest.strip_prefix('.'))
            .and_then(|local| STANDARD.iter().position(|(name, ..)| *name == local));

        (layouts + known.unwrap_or(STANDARD.len()), self.name.clone())
    }
}

/// One section of the palette: a category and its types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteGroup {
    /// The category.
    pub category: Category,
    /// Its types, in the order listed.
    pub entries: Vec<PaletteEntry>,
}

/// Sorts every registered type into the palette's sections.
///
/// # Arguments
///
/// * `registry` - The widget registry.
///
/// # Returns
///
/// The sections that have types: Basic, Values, Containers, Lists, and Layouts, then one per
/// widget library in the order of its prefix.  Layouts always lists the designer's Column, Row,
/// and Form layouts first ([`LayoutKind::PLACEABLE`]), then Spacer.
pub fn groups(registry: &WidgetRegistry) -> Vec<PaletteGroup> {
    let mut entries: Vec<PaletteEntry> =
        registry.names().into_iter().map(PaletteEntry::of).collect();

    // The designer's layouts are panels with a layout, not registered types.
    entries.extend(
        LayoutKind::PLACEABLE
            .iter()
            .filter_map(|kind| kind.type_name())
            .map(PaletteEntry::of),
    );

    entries.sort_by_key(|entry| (entry.category.clone(), entry.order()));

    let mut groups: Vec<PaletteGroup> = Vec::new();

    for entry in entries {
        match groups.last_mut() {
            Some(group) if group.category == entry.category => group.entries.push(entry),
            _ => groups.push(PaletteGroup {
                category: entry.category.clone(),
                entries: vec![entry],
            }),
        }
    }

    groups
}

/// One section of the palette on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteSection {
    /// The category it lists.
    pub category: Category,
    /// Its expander.
    pub expander: WidgetId,
    /// The tool palette inside the expander.
    pub tools: WidgetId,
    /// The registered type name of each item, in the tool palette's order.
    pub type_names: Vec<String>,
}

/// The widget palette: its widgets and its search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetPalette {
    /// The search field.
    pub search_field: WidgetId,
    /// The scroller holding the sections: a `Container` whose vertical scroll bar shows while
    /// the sections are taller than the pane.
    pub scroller: WidgetId,
    /// The sections, top to bottom.
    pub sections: Vec<PaletteSection>,
    /// The text searched for; empty shows every type.
    pub search: String,
    /// Whether each section was expanded when the search began, to put back when it is
    /// cleared; `None` while there is no search.
    pub expanded_before_search: Option<Vec<bool>>,
}

impl WidgetPalette {
    /// Returns the section of a category.
    ///
    /// # Arguments
    ///
    /// * `category` - The category.
    ///
    /// # Returns
    ///
    /// The section, or `None` if no registered type is in that category.
    pub fn section(&self, category: &Category) -> Option<&PaletteSection> {
        self.sections.iter().find(|s| &s.category == category)
    }

    /// Returns the type a tool palette's item stands for.
    ///
    /// # Arguments
    ///
    /// * `tools` - One of the sections' tool palettes.
    /// * `index` - The item's index in it.
    ///
    /// # Returns
    ///
    /// The registered type name, or `None` if `tools` is not the palette's or `index` is out of
    /// range.
    pub fn type_at(&self, tools: WidgetId, index: usize) -> Option<&str> {
        self.sections
            .iter()
            .find(|s| s.tools == tools)
            .and_then(|s| s.type_names.get(index))
            .map(String::as_str)
    }
}

/// The Palette pane's layout: the caption at the upper left, the search field across the pane
/// under it, and the scroller holding the sections filling the rest of the pane below.
#[derive(Debug)]
pub struct PaletteLayout;

impl Layout for PaletteLayout {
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

    /// Places the caption, the search field, and the scroller.
    ///
    /// # Arguments
    ///
    /// * `children` - The caption, the search field, then the scroller.
    /// * `bounds` - The pane's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let (inset_x, inset_y) = workspace::CAPTION_INSET;
        let inner_w = bounds.w.saturating_sub(2 * inset_x as u32);
        let top = SEARCH_TOP + SEARCH_H as i32 + SEARCH_GAP;

        (0..children.len())
            .map(|i| match i {
                0 => Rect::new(
                    bounds.x + inset_x,
                    bounds.y + inset_y,
                    inner_w,
                    workspace::CAPTION_H,
                ),
                1 => Rect::new(bounds.x + inset_x, bounds.y + SEARCH_TOP, inner_w, SEARCH_H),
                _ => Rect::new(
                    bounds.x,
                    bounds.y + top,
                    bounds.w,
                    bounds.h.saturating_sub(top as u32),
                ),
            })
            .collect()
    }
}

/// Fills the Palette pane: the search field, and a section per [`groups`] entry, Basic
/// expanded.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The Palette pane, which already holds its caption.
/// * `registry` - The widget registry whose types the palette lists.
///
/// # Returns
///
/// The palette.
pub fn build<S: 'static>(
    engine: &mut Engine<S>,
    pane: WidgetId,
    registry: &WidgetRegistry,
) -> WidgetPalette {
    let width = DRAWER_W.saturating_sub(SECTION_X as u32);

    if let Some(pane) = engine.widgets().get_mut(pane) {
        pane.set_layout(Box::new(PaletteLayout));
    }

    let field = TextField::new()
        .placeholder(SEARCH_PLACEHOLDER)
        .size(DRAWER_W - 2 * workspace::CAPTION_INSET.0 as u32, SEARCH_H);
    let search_field = engine.add_child_widget(pane, field);
    let (scroller, content) = workspace::add_scroller(engine, pane, SECTION_X);
    let sections = groups(registry)
        .into_iter()
        .map(|group| add_section(engine, content, group, width))
        .collect();

    WidgetPalette {
        search_field,
        scroller,
        sections,
        search: String::new(),
        expanded_before_search: None,
    }
}

/// Adds one section: an expander, flat and white as in the mockup, holding a tool palette of
/// its types in the List layout and Drag mode.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `parent` - The scroller's content, which stacks the sections.
/// * `group` - The category and its types.
/// * `width` - The section's width.
///
/// # Returns
///
/// The section.
fn add_section<S: 'static>(
    engine: &mut Engine<S>,
    parent: WidgetId,
    group: PaletteGroup,
    width: u32,
) -> PaletteSection {
    let mut expander = Expander::new(group.category.title())
        .size(width, HEADER_HEIGHT)
        .expanded(group.category == Category::Basic);

    expander.set_color(PANE_COLOR);
    expander.set_style(
        VisualState::empty(),
        StateStyle::default().with_border_width(0),
    );

    let expander = engine.add_child_widget(parent, expander);
    let content = engine
        .widgets()
        .get_as::<Expander>(expander)
        .and_then(Expander::content)
        .unwrap_or(expander);

    // The tool palette fills the content panel, which follows the expander's width.
    if let Some(content) = engine.widgets().get_mut(content) {
        content.set_layout(Box::new(Column::new()));
        content.set_color(PANE_COLOR);
    }

    let mut tools = ToolPalette::new()
        .layout(ToolLayout::List)
        .mode(ToolMode::Drag)
        .lines(false)
        .row_height(ROW_H);

    for entry in &group.entries {
        tools.add_item(ToolItem::new(entry.name.clone(), entry.icon.clone()));
    }

    let height = tools.content_size(width).h;

    tools.set_size(size(width.saturating_sub(ROW_INDENT), height));
    tools.set_color(PANE_COLOR);
    workspace::fill(&mut tools);
    tools.set_layout_params(LayoutParams {
        margin: Margin {
            left: ROW_INDENT,
            ..Margin::default()
        },
        ..tools.layout_params()
    });

    let tools = engine.add_child_widget(content, tools);

    if let Some(expander) = engine.widgets().get_as_mut::<Expander>(expander) {
        expander.set_content_height(content_height(height));
    }

    PaletteSection {
        category: group.category,
        expander,
        tools,
        type_names: group.entries.into_iter().map(|e| e.type_name).collect(),
    }
}

/// Returns the height of an expander's content for a tool palette's height.
///
/// # Arguments
///
/// * `tools` - The tool palette's content height.
///
/// # Returns
///
/// The height in pixels: the palette plus the expander's one-pixel inset; zero for none.
fn content_height(tools: u32) -> u32 {
    match tools {
        0 => 0,
        h => h + 1,
    }
}

/// Filters the palette: each section keeps only the types whose name holds the text, ignoring
/// case.  While searching, sections without a match hide and the others open; clearing the
/// search shows every section, expanded or collapsed as it was before the search began.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `palette` - The palette.
/// * `text` - The text to look for; empty (or only spaces) shows every type.
///
/// # Returns
///
/// How many types are shown.
pub fn search(cache: &mut WidgetCache, palette: &mut WidgetPalette, text: &str) -> usize {
    let text = text.trim().to_string();
    let searching = !text.is_empty();

    if searching && palette.expanded_before_search.is_none() {
        palette.expanded_before_search = Some(
            palette
                .sections
                .iter()
                .map(|s| {
                    cache
                        .get_as::<Expander>(s.expander)
                        .is_some_and(Expander::is_expanded)
                })
                .collect(),
        );
    }

    let restore = if searching {
        None
    } else {
        palette.expanded_before_search.take()
    };
    let mut shown = 0;

    for (i, section) in palette.sections.iter().enumerate() {
        let Some(tools) = cache.get_as_mut::<ToolPalette>(section.tools) else {
            continue;
        };

        tools.set_filter(&text);

        let matches = tools.slots().len();
        let height = tools.content_size(tools.get_size().w).h;

        shown += matches;

        if let Some(expander) = cache.get_as_mut::<Expander>(section.expander) {
            expander.set_content_height(content_height(height));
            expander.set_hidden(searching && matches == 0);

            if searching {
                expander.set_expanded(true);
            } else if let Some(expanded) = restore.as_ref().and_then(|r| r.get(i)) {
                expander.set_expanded(*expanded);
            }
        }
    }

    palette.search = text;
    shown
}
