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
//!    ├── Expander  Forms (2)     ─┐
//!    ├── Expander  Menus (1)      │ one per ResourceKind, stacked; each holds a
//!    ├── Expander  Strings (12)   │ ListView of its entries, with an icon per entry
//!    ├── Expander  Images (1)     │
//!    ├── Expander  Icons (4)      │
//!    └── Expander  Files (0)     ─┘
//! ```
//!
//! * **Sections** expand and collapse with a click on their header; each title carries the
//!   number of entries, such as `Strings (12)`.  Forms starts expanded.  A section shows at most
//!   [`MAX_ROWS`] entries and scrolls the rest.
//! * **Double-click** (or Return) on an entry opens it: a form opens in the Designer, and the
//!   other kinds name their editor in the status bar until it exists ([`ResourceKind::editor`]).
//! * **Selection follows the open form**: opening a form, from the drawer or by opening a
//!   project, selects it in Forms ([`follow_form`]).  One entry is selected across the drawer.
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

use crate::workspace::{self, CAPTION_COLOR, CAPTION_SIZE, DRAWER_W, PANE_COLOR};

/// The most entries a section shows before its list scrolls.
pub const MAX_ROWS: usize = 6;

/// Where the sections start, from the left edge of the pane, in pixels: the triangles line up
/// with the `PROJECT` caption.
pub const SECTION_X: i32 = 9;

/// Where the first section starts, from the top of the pane, in pixels: under the caption.
pub const SECTIONS_TOP: i32 = 32;

/// The space before an entry's icon, in pixels: the icons line up with the section titles.
pub const ROW_INDENT: u32 = 18;

/// The kinds of resource the drawer lists, one section each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    /// Forms: windows and dialogs, edited in the Designer.
    Forms,
    /// Menus: menu bars and pop-up menus.
    Menus,
    /// Strings: the string table.
    Strings,
    /// Images: pictures.
    Images,
    /// Icons: pictures with a caption.
    Icons,
    /// Files: any other file bundled with the program.
    Files,
}

impl ResourceKind {
    /// Every kind, in the drawer's order, top to bottom.
    pub const ALL: [ResourceKind; 6] = [
        ResourceKind::Forms,
        ResourceKind::Menus,
        ResourceKind::Strings,
        ResourceKind::Images,
        ResourceKind::Icons,
        ResourceKind::Files,
    ];

    /// Returns the section's title, without its count.
    ///
    /// # Returns
    ///
    /// `Forms`, `Menus`, `Strings`, `Images`, `Icons`, or `Files`.
    pub fn title(self) -> &'static str {
        match self {
            ResourceKind::Forms => "Forms",
            ResourceKind::Menus => "Menus",
            ResourceKind::Strings => "Strings",
            ResourceKind::Images => "Images",
            ResourceKind::Icons => "Icons",
            ResourceKind::Files => "Files",
        }
    }

    /// Returns the icon drawn before each entry of this kind.
    ///
    /// # Returns
    ///
    /// The path of a 16 by 16 image in `chassis/assets`.
    pub fn icon(self) -> &'static str {
        match self {
            ResourceKind::Forms => concat!(env!("CARGO_MANIFEST_DIR"), "/assets/form.png"),
            ResourceKind::Menus => concat!(env!("CARGO_MANIFEST_DIR"), "/assets/menu.png"),
            ResourceKind::Strings => concat!(env!("CARGO_MANIFEST_DIR"), "/assets/string.png"),
            ResourceKind::Images => concat!(env!("CARGO_MANIFEST_DIR"), "/assets/image.png"),
            ResourceKind::Icons => concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.png"),
            ResourceKind::Files => concat!(env!("CARGO_MANIFEST_DIR"), "/assets/file.png"),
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
    let Some(file) = file else {
        return Vec::new();
    };
    let res = &file.resources;

    match kind {
        ResourceKind::Forms => file.forms.iter().map(|f| f.name.clone()).collect(),
        ResourceKind::Menus => res.menus.iter().map(|e| e.name.clone()).collect(),
        ResourceKind::Strings => res.strings.iter().map(|e| e.name.clone()).collect(),
        ResourceKind::Images => res.images.iter().map(|e| e.name.clone()).collect(),
        ResourceKind::Icons => res.icons.iter().map(|e| e.name.clone()).collect(),
        ResourceKind::Files => res.files.iter().map(|e| e.name.clone()).collect(),
    }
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
    /// The sections, in [`ResourceKind::ALL`] order.
    pub sections: [Section; 6],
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
/// and the sections stacked below them, each as tall as it asks to be (only its header while
/// collapsed).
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

    /// Places the caption, the file name, and the sections.
    ///
    /// # Arguments
    ///
    /// * `children` - The caption, the file name, then the sections' expanders.
    /// * `bounds` - The pane's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let (inset_x, inset_y) = workspace::CAPTION_INSET;
        let half = bounds.w.saturating_sub(2 * inset_x as u32) / 2;
        let mut y = bounds.y + SECTIONS_TOP;

        children
            .iter()
            .enumerate()
            .map(|(i, child)| match i {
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
                _ => {
                    let h = child.hint.preferred.h;
                    let rect = Rect::new(
                        bounds.x + SECTION_X,
                        y,
                        bounds.w.saturating_sub(SECTION_X as u32),
                        h,
                    );

                    y += h as i32;
                    rect
                }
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
    let sections = ResourceKind::ALL.map(|kind| add_section(engine, pane, kind, width));

    ProjectDrawerIds {
        file_label,
        sections,
    }
}

/// Adds one empty section: an expander, flat and white as in the mockup, holding a list whose
/// rows carry the kind's icon.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The Project pane.
/// * `kind` - The kind of resource the section lists.
/// * `width` - The section's width.
///
/// # Returns
///
/// The section's IDs.
fn add_section<S: 'static>(
    engine: &mut Engine<S>,
    pane: WidgetId,
    kind: ResourceKind,
    width: u32,
) -> Section {
    let mut expander = Expander::new(kind.heading(0))
        .size(width, HEADER_HEIGHT)
        .expanded(kind == ResourceKind::Forms);

    expander.set_color(PANE_COLOR);
    expander.set_style(
        VisualState::empty(),
        StateStyle {
            border_width: Some(0),
            ..StateStyle::default()
        },
    );

    let expander = engine.add_child_widget(pane, expander);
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
        .row_style(move |_| RowStyle {
            icon: Some(icon.to_string()),
            indent: Some(ROW_INDENT),
            ..RowStyle::default()
        });

    workspace::fill(&mut list);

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
    if let Some(label) = cache.get_as_mut::<Text>(ids.file_label) {
        label.set_text(name.unwrap_or_default().to_string());
    }

    for section in ids.sections {
        let names = entries(file, section.kind);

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
                model.reset(names);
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
            .and_then(|model| (0..model.len()).find(|&i| model.item(i) == name))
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

    (row < model.len()).then(|| (section.kind, model.item(row)))
}
