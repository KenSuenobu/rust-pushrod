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

//! # The project drawer
//!
//! The Project section at the top of the left drawer: everything in the resource file, one
//! double-click from its editor.
//!
//! ```text
//!   Project pane (ProjectLayout)
//!    ├── "PROJECT"          the caption (added by the workspace)
//!    ├── contacts.prsc      the resource file's name, on the right
//!    ├── Resources | Live   while an application runs: Live shows its widgets instead of the
//!    │                      sections (see live::pane)
//!    └── Container          the scroller: its content (SectionStack) holds the sections
//!         ├── Expander  Forms (2)     ─┐
//!         ├── Expander  Menus (1)      │ one per ResourceKind, stacked; each holds a
//!         ├── Expander  Strings (12)   │ ListView of its entries, with an icon per entry
//!         ├── Expander  Images (1)     │
//!         ├── Expander  Icons (4)      │
//!         └── Expander  Files (0)     ─┘
//! ```
//!
//! * **Sections** expand and collapse with a click on their header; each title carries the
//!   number of entries, such as `Strings (12)`.  Forms starts expanded.  A section shows at most
//!   [`MAX_ROWS`] entries and scrolls the rest.
//! * **Scrolling:** when the expanded sections are taller than the pane, a vertical scroll bar
//!   shows by itself, and the wheel scrolls the sections; it hides again once they fit.  The
//!   caption and the file name stay at the top.
//! * **Double-click** (or Return) on an entry opens it: a form opens in the Designer, and the
//!   other kinds name their editor in the status bar until it exists ([`ResourceKind::editor`]).
//! * **Selection follows the open form**: opening a form, from the drawer or by opening a
//!   project, selects it in Forms ([`follow_form`]).  One entry is selected across the drawer.
//!
//! * **Source control:** in a Git repository, a changed entry shows `M` after its name and a new
//!   one `A` ([`crate::project::vcs`]); outside one, nothing is marked.
//!
//! There is no tree view: the structure inside a form is navigated with the designer's
//! breadcrumb.
//!
//! ```mermaid
//! flowchart LR
//!     project[Project opened] --> show[show: name, counts, entries]
//!     click[Double-click an entry] --> open{Kind?}
//!     open -->|Form| designer[Open it in the Designer]
//!     open -->|Other| status[Name its editor in the status bar]
//!     designer --> follow[follow_form selects it in Forms]
//! ```

use pushrod::appearance::StateStyle;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::form::FormFile;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Column, Layout, SizeHint};
use pushrod::paint::TextJustify;
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_widgets::expander::{Expander, HEADER_HEIGHT};
use pushrod_widgets::list_view::{DEFAULT_ROW_HEIGHT, ListModel, ListView, RowStyle, VecModel};
use pushrod_widgets::text::Text;

use crate::live::pane::{self, LivePaneIds, TABS_H};
pub use crate::project::resources::ResourceKind;
use crate::project::vcs::{self, VcsStatus};
use crate::workspace::{self, CAPTION_COLOR, CAPTION_SIZE, DRAWER_W, PANE_COLOR};

/// The most entries a section shows before its list scrolls.
pub const MAX_ROWS: usize = 6;

/// Where the sections start, from the left edge of the pane, in pixels: the triangles line up
/// with the `PROJECT` caption.
pub const SECTION_X: i32 = 9;

/// Where the first section starts, from the top of the pane, in pixels: under the caption.
pub const SECTIONS_TOP: i32 = 32;

/// The space under the Resources / Live switch, in pixels.
const TABS_GAP: i32 = 6;

/// The space before an entry's icon, in pixels: the icons line up with the section titles.
pub const ROW_INDENT: u32 = 18;

impl ResourceKind {
    /// Returns the icon drawn before each entry of this kind.
    ///
    /// # Returns
    ///
    /// The image store key of a 16 by 16 icon embedded from `chassis/assets` (see
    /// [`assets`](crate::assets)), such as `chassis:assets/form.png`.
    pub fn icon(self) -> &'static str {
        crate::assets::install();

        match self {
            ResourceKind::Forms => "chassis:assets/form.png",
            ResourceKind::Menus => "chassis:assets/menu.png",
            ResourceKind::Strings => "chassis:assets/string.png",
            ResourceKind::Images => "chassis:assets/image.png",
            ResourceKind::Icons => "chassis:assets/icon.png",
            ResourceKind::Files => "chassis:assets/file.png",
        }
    }

    /// Returns the name of the editor that opens this kind of resource.
    ///
    /// # Returns
    ///
    /// `Designer` for forms; `Strings editor`, `Images editor`, and so on for the others.
    pub fn editor(self) -> String {
        match self {
            ResourceKind::Forms => "Designer".to_string(),
            kind => format!("{} editor", kind.title()),
        }
    }

    /// Returns the section's title with its count, as its header shows it.
    ///
    /// # Arguments
    ///
    /// * `count` - How many entries the section holds.
    ///
    /// # Returns
    ///
    /// The title, such as `Strings (12)`.
    pub fn heading(self, count: usize) -> String {
        format!("{} ({count})", self.title())
    }
}

/// Returns the names of a resource file's entries of one kind.
///
/// # Arguments
///
/// * `file` - The resource file; `None` when no project is open.
/// * `kind` - The kind of resource.
///
/// # Returns
///
/// The names, in the resource file's order; empty without a file.
pub fn entries(file: Option<&FormFile>, kind: ResourceKind) -> Vec<String> {
    file.map(|file| crate::project::resources::names(file, kind))
        .unwrap_or_default()
}

/// Returns the height of a section's list: one row per entry, up to [`MAX_ROWS`].
///
/// # Arguments
///
/// * `count` - How many entries the section holds.
///
/// # Returns
///
/// The height in pixels; zero for an empty section.
pub fn list_height(count: usize) -> u32 {
    count.min(MAX_ROWS) as u32 * DEFAULT_ROW_HEIGHT
}

/// One section of the drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    /// The kind of resource it lists.
    pub kind: ResourceKind,
    /// Its expander.
    pub expander: WidgetId,
    /// The list inside the expander.
    pub list: WidgetId,
}

/// The IDs of the project drawer's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectDrawerIds {
    /// The resource file's name, on the right of the caption.
    pub file_label: WidgetId,
    /// The scroller holding the sections: a `Container` whose vertical scroll bar shows while
    /// the sections are taller than the pane.
    pub scroller: WidgetId,
    /// The sections, in [`ResourceKind::ALL`] order.
    pub sections: [Section; 6],
    /// The switch between the resources and the running application, hidden while none runs.
    pub tabs: WidgetId,
    /// The running application's widgets, shown instead of the scroller.
    pub live: LivePaneIds,
}

impl ProjectDrawerIds {
    /// Returns the section of one kind of resource.
    ///
    /// # Arguments
    ///
    /// * `kind` - The kind.
    ///
    /// # Returns
    ///
    /// The section.
    pub fn section(&self, kind: ResourceKind) -> Section {
        self.sections[kind as usize]
    }

    /// Returns the section a list belongs to.
    ///
    /// # Arguments
    ///
    /// * `list` - A list's ID.
    ///
    /// # Returns
    ///
    /// The section, or `None` if the list is not one of the drawer's.
    pub fn section_of(&self, list: WidgetId) -> Option<Section> {
        self.sections.iter().copied().find(|s| s.list == list)
    }
}

/// The Project pane's layout: the caption at the upper left, the file name at the upper right,
/// and the scroller holding the sections, or the Live tab, filling the rest of the pane below them.
/// The Resources / Live switch goes between, while it shows.
#[derive(Debug)]
pub struct ProjectLayout;

impl Layout for ProjectLayout {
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

    /// Places the caption, the file name, the switch, and what it switches between.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible ones: the caption, the file name, the switch while an
    ///   application runs, then the scroller or the Live tab.
    /// * `bounds` - The pane's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let (inset_x, inset_y) = workspace::CAPTION_INSET;
        let half = bounds.w.saturating_sub(2 * inset_x as u32) / 2;
        let switch = (children.len() > 3).then(|| {
            Rect::new(
                bounds.x + SECTION_X,
                bounds.y + SECTIONS_TOP,
                bounds.w.saturating_sub(2 * SECTION_X as u32),
                TABS_H,
            )
        });
        let top = SECTIONS_TOP + switch.map_or(0, |switch| switch.h as i32 + TABS_GAP);

        (0..children.len())
            .map(|i| match i {
                0 => Rect::new(
                    bounds.x + inset_x,
                    bounds.y + inset_y,
                    half,
                    workspace::CAPTION_H,
                ),
                1 => Rect::new(
                    bounds.x + inset_x + half as i32,
                    bounds.y + inset_y,
                    half,
                    workspace::CAPTION_H,
                ),
                2 if let Some(switch) = switch => switch,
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

/// Fills the Project pane: the file name, and an empty, collapsed section per resource kind
/// (Forms expanded).  [`show`] fills them once a project is open.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The Project pane, which already holds its caption.
///
/// # Returns
///
/// The drawer's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> ProjectDrawerIds {
    let width = DRAWER_W.saturating_sub(SECTION_X as u32);

    if let Some(pane) = engine.widgets().get_mut(pane) {
        pane.set_layout(Box::new(ProjectLayout));
    }

    let mut label = Text::new("")
        .size(DRAWER_W / 2, workspace::CAPTION_H)
        .font(Font::default().with_size(CAPTION_SIZE))
        .font_color(CAPTION_COLOR)
        .justify(TextJustify::Right);

    label.set_color(PANE_COLOR);

    let file_label = engine.add_child_widget(pane, label);
    let tabs = pane::build_tabs(engine, pane);
    let (scroller, content) = workspace::add_scroller(engine, pane, SECTION_X);
    let sections = ResourceKind::ALL.map(|kind| add_section(engine, content, kind, width));

    ProjectDrawerIds {
        file_label,
        scroller,
        sections,
        tabs,
        live: pane::build(engine, pane),
    }
}

/// Adds one empty section: an expander, flat and white as in the mockup, holding a list whose
/// rows carry the kind's icon.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `parent` - The scroller's content, which stacks the sections.
/// * `kind` - The kind of resource the section lists.
/// * `width` - The section's width.
///
/// # Returns
///
/// The section's IDs.
fn add_section<S: 'static>(
    engine: &mut Engine<S>,
    parent: WidgetId,
    kind: ResourceKind,
    width: u32,
) -> Section {
    let mut expander = Expander::new(kind.heading(0))
        .size(width, HEADER_HEIGHT)
        .expanded(kind == ResourceKind::Forms);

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

    // The list fills the content panel, which follows the expander's width.
    if let Some(content) = engine.widgets().get_mut(content) {
        content.set_layout(Box::new(Column::new()));
    }

    let icon = kind.icon();
    let mut list = ListView::new(VecModel::default())
        .size(width, DEFAULT_ROW_HEIGHT)
        .max_visible_rows(MAX_ROWS)
        .row_style(move |_| RowStyle::default().with_icon(icon).with_indent(ROW_INDENT));

    workspace::fill(&mut list);

    // The mockup's drawer lists sit flat in the pane, without a frame.
    list.set_style(
        VisualState::empty(),
        StateStyle::default().with_border_width(0),
    );

    let list = engine.add_child_widget(content, list);

    Section {
        kind,
        expander,
        list,
    }
}

/// Shows a project in the drawer: the resource file's name, and each section's entries and
/// count.  Every section keeps whether it is expanded; the selection is cleared, so call
/// [`follow_form`] afterwards to select the open form.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The drawer's widgets.
/// * `name` - The resource file's name, such as `contacts.prsc`; `None` when no project is open.
/// * `file` - The resource file; `None` when no project is open.
pub fn show(
    cache: &mut WidgetCache,
    ids: &ProjectDrawerIds,
    name: Option<&str>,
    file: Option<&FormFile>,
) {
    show_with(cache, ids, name, file, None);
}

/// Shows a project in the drawer, as [`show`] does, and marks the entries that changed since the
/// last Git commit with `M` (changed) or `A` (new) after their names.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The drawer's widgets.
/// * `name` - The resource file's name; `None` when no project is open.
/// * `file` - The resource file; `None` when no project is open.
/// * `vcs` - The project's Git status; `None` outside a Git repository, where nothing is marked.
pub fn show_with(
    cache: &mut WidgetCache,
    ids: &ProjectDrawerIds,
    name: Option<&str>,
    file: Option<&FormFile>,
    vcs: Option<&VcsStatus>,
) {
    if let Some(label) = cache.get_as_mut::<Text>(ids.file_label) {
        label.set_text(name.unwrap_or_default().to_string());
    }

    for section in ids.sections {
        let names = entries(file, section.kind);
        let items: Vec<String> = names
            .iter()
            .map(|name| vcs::label(name, vcs.and_then(|vcs| vcs.change(section.kind, name))))
            .collect();

        if let Some(expander) = cache.get_as_mut::<Expander>(section.expander) {
            expander.set_title(section.kind.heading(names.len()));
            // The content panel sits one pixel inside the expander's (invisible) border.
            expander.set_content_height(match list_height(names.len()) {
                0 => 0,
                h => h + 1,
            });
        }

        if let Some(list) = cache.get_as_mut::<ListView>(section.list) {
            let changes = list.model_mut::<VecModel>().map(|model| {
                model.reset(items);
                model.take_changes()
            });

            // Applied now rather than at the next frame, so that a selection made straight
            // after (by follow_form) is not forgotten.
            for change in changes.unwrap_or_default() {
                list.apply_change(change);
            }
        }
    }
}

/// Selects the open form in Forms, and clears the selection in every other section.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The drawer's widgets.
/// * `form` - The open form's name; `None` when no form is open.
pub fn follow_form(cache: &mut WidgetCache, ids: &ProjectDrawerIds, form: Option<&str>) {
    let forms = ids.section(ResourceKind::Forms).list;

    select_only(cache, ids, forms);

    let Some(list) = cache.get_as_mut::<ListView>(forms) else {
        return;
    };
    let row = form.and_then(|name| {
        list.model::<VecModel>()
            .and_then(|model| (0..model.len()).find(|&i| vcs::plain(&model.item(i)) == name))
    });

    match row {
        Some(row) => list.select(row),
        None => list.clear_selection(),
    }
}

/// Clears the selection in every section except one, so that one entry is selected across the
/// drawer.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The drawer's widgets.
/// * `keep` - The list whose selection stays.
pub fn select_only(cache: &mut WidgetCache, ids: &ProjectDrawerIds, keep: WidgetId) {
    for section in ids.sections.iter().filter(|s| s.list != keep) {
        if let Some(list) = cache.get_as_mut::<ListView>(section.list)
            && !list.selected_rows().is_empty()
        {
            list.clear_selection();
        }
    }
}

/// Selects one entry, and clears the selection in every other section.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The drawer's widgets.
/// * `kind` - The entry's kind.
/// * `name` - The entry's name.
///
/// # Returns
///
/// `true` if the entry was found and selected.
pub fn select_entry(
    cache: &mut WidgetCache,
    ids: &ProjectDrawerIds,
    kind: ResourceKind,
    name: &str,
) -> bool {
    let list = ids.section(kind).list;

    select_only(cache, ids, list);

    let Some(view) = cache.get_as_mut::<ListView>(list) else {
        return false;
    };
    let row = view
        .model::<VecModel>()
        .and_then(|model| (0..model.len()).find(|&i| vcs::plain(&model.item(i)) == name));

    match row {
        Some(row) => {
            view.select(row);
            true
        }
        None => {
            view.clear_selection();
            false
        }
    }
}

/// Returns the entry selected in the drawer, in any section.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The drawer's widgets.
///
/// # Returns
///
/// The entry's kind and name, or `None` when nothing is selected.
pub fn selection(cache: &WidgetCache, ids: &ProjectDrawerIds) -> Option<(ResourceKind, String)> {
    ids.sections
        .iter()
        .find_map(|section| selected_entry(cache, ids, section.list))
}

/// Returns the entry selected in a list.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The drawer's widgets.
/// * `list` - One of the drawer's lists.
///
/// # Returns
///
/// The entry's kind and name, or `None` if nothing is selected or `list` is not the drawer's.
pub fn selected_entry(
    cache: &WidgetCache,
    ids: &ProjectDrawerIds,
    list: WidgetId,
) -> Option<(ResourceKind, String)> {
    let section = ids.section_of(list)?;
    let view = cache.get_as::<ListView>(list)?;
    let row = *view.selected_rows().first()?;
    let model = view.model::<VecModel>()?;

    (row < model.len()).then(|| (section.kind, vcs::plain(&model.item(row)).to_string()))
}
