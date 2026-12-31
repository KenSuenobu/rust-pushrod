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

//! # Find in project
//!
//! **Edit ▸ Find in Project…** (**Ctrl+Shift+F**, **Cmd+Shift+F** on macOS) opens the search
//! panel below the editor, in the output panel's place.  One query searches the whole project:
//!
//! * **Forms:** each form's name, and in every form each widget's name and the value of each of
//!   its properties ([`search_forms`]).  A property that refers to a string, an image, or an icon
//!   is matched by what it shows: the string's text, the image's or the icon's name
//!   ([`value_text`]).
//! * **Resources:** the names of the menus, strings, images, icons, and files, and the strings'
//!   text ([`search_resources`]).
//! * **Code:** every line of each form's handler file, with its unsaved edits in the Code tab
//!   ([`search_code`]).
//!
//! The search ignores case and runs as the query is typed.  The results are grouped by kind,
//! under one heading row per group that counts them, and the caption counts them all
//! (`SEARCH · 4 results`).  A search stops at [`MAX_RESULTS`] results.
//!
//! ```text
//!   SEARCH · 4 results   [ name                                   ]      [Close]
//!   FORMS · 2
//!     ContactDialog ▸ NameLabel  text: Name
//!     ContactDialog ▸ NameField  name: NameField
//!   RESOURCES · 1
//!     String NAME_LABEL: Name
//!   CODE · 1
//!     src/forms/contact_dialog.rs:12  let name = state.name.clone();
//! ```
//!
//! **Choosing a result opens its source** ([`go_to`]): a form's widget opens the form in the
//! Designer with the widget selected; a resource opens its editor (a string is selected in the
//! string table); a line of code opens the form in the Code tab with the caret on the line.
//!
//! **Close** hides the panel, bringing the output back, and collapses the pane again if it was
//! collapsed when the search opened.  **Run** and **View ▸ Toggle Output** also bring the output
//! back.
//!
//! The panel is drawn flat, as the rest of Chassis: no bevels, gradients, shadows, or rounded
//! corners.
//!
//! ```mermaid
//! flowchart LR
//!     key[Ctrl+Shift+F] --> open[open: the panel, the field focused]
//!     open --> typed[The query is typed] --> search[search]
//!     search --> forms[search_forms]
//!     search --> resources[search_resources]
//!     search --> code[search_code]
//!     forms --> list[Results, grouped by kind]
//!     resources --> list
//!     code --> list
//!     list -->|click| go[go_to]
//!     go --> designer[Designer: the widget selected]
//!     go --> editor[The resource's editor]
//!     go --> codetab[Code tab: the caret at the line]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::form::{FormEntry, FormFile, FormValue, Property, SymbolKind};
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, LayoutParams, SizeHint};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::app::{self, ChassisState};
use crate::code::{handlers, view};
use crate::commands::CommandHost;
use crate::designer::history::subtree;
use crate::designer::selection::display_type;
use crate::editor_tabs::EditorTab;
use crate::editors::strings;
use crate::output_panel::{self, OVERLAY};
use crate::project::resources::{self, ResourceKind};
use crate::workspace;

/// The panel's caption.
pub const CAPTION: &str = "SEARCH";

/// What the query field shows while it is empty.
pub const PLACEHOLDER: &str = "Find in forms, resources, and code";

/// The most results one search lists; the caption says when there were more.
pub const MAX_RESULTS: usize = 1000;

/// The height of the row with the caption, the query field, and **Close**, in pixels.
pub const HEADER_H: u32 = output_panel::HEADER_H;

/// The width of the caption, in pixels.
pub const CAPTION_W: u32 = 168;

/// The width of the **Close** button, in pixels.
pub const CLOSE_W: u32 = output_panel::STOP_W;

/// The height of the query field and the **Close** button, in pixels.
pub const CONTROL_H: u32 = output_panel::STOP_H;

/// The space between the header's controls and its edges, in pixels.
const INSET: u32 = 4;

/// The separator between a form's name and a widget's in a result.
const PATH_SEPARATOR: &str = " ▸ ";

/// The kinds of result, each listed under its own heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResultGroup {
    /// Forms, their widgets, and the widgets' properties.
    Forms,
    /// Menus, strings, images, icons, and files.
    Resources,
    /// Lines of the forms' handler files.
    Code,
}

impl ResultGroup {
    /// Every group, in the order the results list them.
    pub const ALL: [ResultGroup; 3] = [
        ResultGroup::Forms,
        ResultGroup::Resources,
        ResultGroup::Code,
    ];

    /// Returns the group's heading.
    ///
    /// # Returns
    ///
    /// `FORMS`, `RESOURCES`, or `CODE`.
    pub fn title(self) -> &'static str {
        match self {
            ResultGroup::Forms => "FORMS",
            ResultGroup::Resources => "RESOURCES",
            ResultGroup::Code => "CODE",
        }
    }
}

/// Where a result leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A form in the Designer.
    Form {
        /// The form's name.
        form: String,
        /// The object to select: a widget, or the form's root; `None` to select nothing, for a
        /// match on the form's name.
        object: Option<u32>,
    },
    /// A resource in its editor.
    Resource {
        /// The resource's kind; never [`ResourceKind::Forms`], which are [`Target::Form`].
        kind: ResourceKind,
        /// The resource's name.
        name: String,
    },
    /// A place in a form's handler file, in the Code tab.
    Code {
        /// The form's name.
        form: String,
        /// The line, from 1.
        line: usize,
        /// The column where the match starts, from 1, in characters.
        column: usize,
    },
}

impl Target {
    /// Returns the group the target's results are listed in.
    ///
    /// # Returns
    ///
    /// The group.
    pub fn group(&self) -> ResultGroup {
        match self {
            Target::Form { .. } => ResultGroup::Forms,
            Target::Resource { .. } => ResultGroup::Resources,
            Target::Code { .. } => ResultGroup::Code,
        }
    }
}

/// One match: where it leads, and its row in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    /// Where choosing it leads.
    pub target: Target,
    /// The row's text, such as `ContactDialog ▸ OkButton  text: OK`.
    pub text: String,
}

/// What the search panel remembers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchState {
    /// The query, as typed.
    pub query: String,
    /// The results of the last search, grouped: forms first, then resources, then code.
    pub results: Vec<SearchResult>,
    /// The last search found more than [`MAX_RESULTS`] results, and listed only the first.
    pub truncated: bool,
    /// The output pane was collapsed when the search opened, so **Close** collapses it again.
    pub collapse_on_close: bool,
}

/// Prepares a query for matching: without the spaces around it, and in lower case.
///
/// # Arguments
///
/// * `query` - The query, as typed.
///
/// # Returns
///
/// The query to match; empty when there is nothing to search for.
pub fn normalize(query: &str) -> String {
    query.trim().to_lowercase()
}

/// Returns whether text holds a normalized query, ignoring case.
///
/// # Arguments
///
/// * `text` - The text searched.
/// * `query` - The query, from [`normalize`]; never empty.
///
/// # Returns
///
/// `true` on a match.
fn holds(text: &str, query: &str) -> bool {
    text.to_lowercase().contains(query)
}

/// Returns a property value as the search sees it: text and numbers as written, and a reference
/// to a resource as what it shows.
///
/// # Arguments
///
/// * `file` - The resource file, to read the referred resources.
/// * `value` - The property's value.
///
/// # Returns
///
/// The text: a string's text, an image's or an icon's name, `true` or `false`, a number; `None`
/// for a value with no text, such as a color, or a reference to a missing resource.
pub fn value_text(file: &FormFile, value: &FormValue) -> Option<String> {
    let res = &file.resources;

    match value {
        FormValue::Text(text) => Some(text.clone()),
        FormValue::Bool(on) => Some(on.to_string()),
        FormValue::Int(number) => Some(number.to_string()),
        FormValue::Float(number) => Some(number.to_string()),
        FormValue::String(id) => res.strings.get(*id).map(|e| e.value.clone()),
        FormValue::ImageResource(id) => res.images.get(*id).map(|e| e.name.clone()),
        FormValue::IconResource(id) => res.icons.get(*id).map(|e| e.name.clone()),
        _ => None,
    }
}

/// Returns how a result names a widget: its name, or its type and object number when it has
/// none.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The name, such as `OkButton`, or `Button 3`.
fn widget_label(file: &FormFile, object: u32) -> String {
    widget_symbol(file, object).map_or_else(
        || {
            let kind = file
                .objects
                .get(object as usize)
                .map_or_else(String::new, |record| display_type(&record.type_name));

            format!("{kind} {object}")
        },
        str::to_string,
    )
}

/// Returns a widget's name: its ID symbol.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The name, such as `OkButton`; `None` when it has none.
fn widget_symbol(file: &FormFile, object: u32) -> Option<&str> {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == object)
        .map(|s| s.name.as_str())
}

/// Searches the forms: each form's name, and its widgets' names and property values.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `query` - The query, from [`normalize`]; an empty one finds nothing.
///
/// # Returns
///
/// The matches, form by form in the file's order, each form's widgets from the form's root
/// down, a widget's name before its properties.
pub fn search_forms(file: &FormFile, query: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();

    if query.is_empty() {
        return results;
    }

    for form in &file.forms {
        if holds(&form.name, query) {
            results.push(SearchResult {
                target: Target::Form {
                    form: form.name.clone(),
                    object: None,
                },
                text: format!("{}  form", form.name),
            });
        }

        for object in subtree(file, form.root) {
            results.extend(search_object(file, form, object, query));
        }
    }

    results
}

/// Searches one object of a form: its name (except the form's root, whose name is the form's)
/// and its property values.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form.
/// * `object` - The object's number.
/// * `query` - The query, from [`normalize`].
///
/// # Returns
///
/// The matches: the name first, then the properties in their order.
fn search_object(file: &FormFile, form: &FormEntry, object: u32, query: &str) -> Vec<SearchResult> {
    let Some(record) = file.objects.get(object as usize) else {
        return Vec::new();
    };
    let is_root = object == form.root;
    let place = if is_root {
        form.name.clone()
    } else {
        format!(
            "{}{PATH_SEPARATOR}{}",
            form.name,
            widget_label(file, object)
        )
    };
    let result = |detail: String| SearchResult {
        target: Target::Form {
            form: form.name.clone(),
            object: Some(object),
        },
        text: format!("{place}  {detail}"),
    };
    let mut results = Vec::new();

    if !is_root
        && let Some(name) = widget_symbol(file, object)
        && holds(name, query)
    {
        results.push(result(format!("name: {name}")));
    }

    for property in &record.properties {
        if let Property::Named { name, value } = property
            && !crate::designer::inheritance::is_mark(name)
            && let Some(text) = value_text(file, value)
            && holds(&text, query)
        {
            results.push(result(format!("{name}: {}", one_line(&text))));
        }
    }

    results
}

/// Searches the resources other than forms: their names, and the strings' text.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `query` - The query, from [`normalize`]; an empty one finds nothing.
///
/// # Returns
///
/// The matches, kind by kind in the project drawer's order, each kind in the file's order.
pub fn search_resources(file: &FormFile, query: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();

    if query.is_empty() {
        return results;
    }

    for kind in ResourceKind::ALL {
        if kind == ResourceKind::Forms {
            continue;
        }

        let noun = capitalized(kind.noun());

        for name in resources::names(file, kind) {
            let text = (kind == ResourceKind::Strings)
                .then(|| file.resources.strings.by_name(&name))
                .flatten()
                .map(|entry| entry.value.clone());
            let found =
                holds(&name, query) || text.as_deref().is_some_and(|text| holds(text, query));

            if found {
                let row = match &text {
                    Some(text) => format!("{noun} {name}: {}", one_line(text)),
                    None => format!("{noun} {name}"),
                };

                results.push(SearchResult {
                    target: Target::Resource { kind, name },
                    text: row,
                });
            }
        }
    }

    results
}

/// Searches one form's handler file, line by line.
///
/// # Arguments
///
/// * `form` - The form's name.
/// * `file` - The file's name in the results, such as `src/forms/contact_dialog.rs`.
/// * `text` - The file's text.
/// * `query` - The query, from [`normalize`]; an empty one finds nothing.
///
/// # Returns
///
/// One match per line that holds the query, at its first match, top to bottom.
pub fn search_code(form: &str, file: &str, text: &str, query: &str) -> Vec<SearchResult> {
    if query.is_empty() {
        return Vec::new();
    }

    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let column = match_column(line, query)?;

            Some(SearchResult {
                target: Target::Code {
                    form: form.to_string(),
                    line: index + 1,
                    column,
                },
                text: format!("{file}:{}  {}", index + 1, line.trim()),
            })
        })
        .collect()
}

/// Finds where a line first holds a query, ignoring case.
///
/// # Arguments
///
/// * `line` - The line.
/// * `query` - The query, from [`normalize`].
///
/// # Returns
///
/// The column of the match's first character, from 1, in characters; `None` without a match.
fn match_column(line: &str, query: &str) -> Option<usize> {
    let wanted: Vec<char> = query.chars().collect();
    let chars: Vec<char> = line.chars().collect();

    (0..chars.len()).find_map(|start| {
        let mut lowered = chars[start..].iter().flat_map(|c| c.to_lowercase());
        let found = wanted.iter().all(|w| lowered.next() == Some(*w));

        found.then_some(start + 1)
    })
}

/// Searches the whole project: the forms, the resources, and the code, in that order.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `code_of` - Returns a form's handler file: its name in the results and its text; `None`
///   for a form with no handler file.
/// * `query` - The query, as typed; one that is empty or only spaces finds nothing.
///
/// # Returns
///
/// The results, at most [`MAX_RESULTS`], and whether there were more.
pub fn search(
    file: &FormFile,
    code_of: impl Fn(&FormEntry) -> Option<(String, String)>,
    query: &str,
) -> (Vec<SearchResult>, bool) {
    let query = normalize(query);
    let mut results = search_forms(file, &query);

    results.extend(search_resources(file, &query));

    if !query.is_empty() {
        for form in &file.forms {
            if let Some((name, text)) = code_of(form) {
                results.extend(search_code(&form.name, &name, &text, &query));
            }

            if results.len() > MAX_RESULTS {
                break;
            }
        }
    }

    let truncated = results.len() > MAX_RESULTS;

    results.truncate(MAX_RESULTS);
    (results, truncated)
}

/// Returns the list's rows: a heading per group that has results, counting them, and the
/// group's results under it, indented.
///
/// # Arguments
///
/// * `results` - The results, grouped as [`search`] returns them.
///
/// # Returns
///
/// Each row's text, and the index in `results` of the result it shows; `None` for a heading.
pub fn rows(results: &[SearchResult]) -> Vec<(String, Option<usize>)> {
    let mut rows = Vec::new();

    for group in ResultGroup::ALL {
        let members: Vec<usize> = (0..results.len())
            .filter(|&i| results[i].target.group() == group)
            .collect();

        if members.is_empty() {
            continue;
        }

        rows.push((format!("{} · {}", group.title(), members.len()), None));
        rows.extend(
            members
                .into_iter()
                .map(|i| (format!("  {}", results[i].text), Some(i))),
        );
    }

    rows
}

/// Returns the panel's caption.
///
/// # Arguments
///
/// * `query` - The query, as typed.
/// * `count` - How many results are listed.
/// * `truncated` - There were more than [`MAX_RESULTS`].
///
/// # Returns
///
/// `SEARCH` before a query, otherwise `SEARCH · No results`, `SEARCH · 1 result`,
/// `SEARCH · 4 results`, or `SEARCH · 1000+ results`.
pub fn caption(query: &str, count: usize, truncated: bool) -> String {
    if normalize(query).is_empty() {
        return CAPTION.to_string();
    }

    match (count, truncated) {
        (_, true) => format!("{CAPTION} · {count}+ results"),
        (0, _) => format!("{CAPTION} · No results"),
        (1, _) => format!("{CAPTION} · 1 result"),
        (n, _) => format!("{CAPTION} · {n} results"),
    }
}

/// Returns a value's first line, so a result is one row.
///
/// # Arguments
///
/// * `text` - The value.
///
/// # Returns
///
/// The first line, with `…` after it when there are more.
fn one_line(text: &str) -> String {
    match text.split_once('\n') {
        Some((first, _)) => format!("{}…", first.trim_end_matches('\r')),
        None => text.to_string(),
    }
}

/// Returns a word with its first letter in upper case.
///
/// # Arguments
///
/// * `word` - The word, such as `string`.
///
/// # Returns
///
/// The word, such as `String`.
fn capitalized(word: &str) -> String {
    let mut chars = word.chars();

    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The IDs of the search panel's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchPanelIds {
    /// The panel, over the output pane; hidden until the search opens.
    pub root: WidgetId,
    /// The caption, which counts the results.
    pub caption: WidgetId,
    /// The query field.
    pub field: WidgetId,
    /// The **Close** button, on the right of the header.
    pub close: WidgetId,
    /// The results.
    pub list: WidgetId,
}

/// The panel's layout: the caption, the query field, and **Close** in a row, and the results
/// filling the rest.
#[derive(Debug)]
pub struct SearchLayout;

impl Layout for SearchLayout {
    /// Measures the panel: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The panel's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places the caption, the field, **Close**, and the results.
    ///
    /// # Arguments
    ///
    /// * `children` - The caption, the field, the button, then the results.
    /// * `bounds` - The panel's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let (inset_x, inset_y) = workspace::CAPTION_INSET;
        let close_x = bounds.w.saturating_sub(CLOSE_W + INSET);
        let field_x = inset_x as u32 + CAPTION_W + INSET;
        let field_w = close_x.saturating_sub(field_x + INSET);
        let places = [
            Rect::new(
                bounds.x + inset_x,
                bounds.y + inset_y,
                CAPTION_W.min(bounds.w),
                workspace::CAPTION_H,
            ),
            Rect::new(
                bounds.x + field_x as i32,
                bounds.y + INSET as i32,
                field_w,
                CONTROL_H,
            ),
            Rect::new(
                bounds.x + close_x as i32,
                bounds.y + INSET as i32,
                CLOSE_W,
                CONTROL_H,
            ),
            Rect::new(
                bounds.x,
                bounds.y + HEADER_H as i32,
                bounds.w,
                bounds.h.saturating_sub(HEADER_H),
            ),
        ];

        places.into_iter().take(children.len()).collect()
    }
}

/// Adds the search panel, hidden, to the output pane, over the output panel.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The output pane, [`WorkspaceIds::output`](crate::workspace::WorkspaceIds::output).
///
/// # Returns
///
/// The panel's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> SearchPanelIds {
    let mut panel = Panel::new().size(workspace::EDITOR_MIN, workspace::OUTPUT_MIN);

    panel.set_color(workspace::PANE_COLOR);
    panel.set_hidden(true);
    panel.set_layout(Box::new(SearchLayout));
    panel.set_layout_params(LayoutParams {
        stretch: OVERLAY,
        ..LayoutParams::default()
    });

    let root = engine.add_child_widget(pane, panel);
    let mut caption = Text::new(CAPTION)
        .size(CAPTION_W, workspace::CAPTION_H)
        .font(Font::default().with_size(workspace::CAPTION_SIZE))
        .font_color(workspace::CAPTION_COLOR);

    caption.set_color(workspace::PANE_COLOR);

    let caption = engine.add_child_widget(root, caption);
    let field = engine.add_child_widget(
        root,
        TextField::search()
            .placeholder(PLACEHOLDER)
            .size(workspace::EDITOR_MIN, CONTROL_H),
    );
    let close = engine.add_child_widget(root, Button::new("Close").size(CLOSE_W, CONTROL_H));
    let list = engine.add_child_widget(
        root,
        ListView::new(VecModel::default()).size(workspace::EDITOR_MIN, workspace::OUTPUT_MIN),
    );

    SearchPanelIds {
        root,
        caption,
        field,
        close,
        list,
    }
}

/// Returns whether the search panel is showing.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// `true` while the panel is open and its pane is not collapsed.
pub fn is_open(cache: &WidgetCache, state: &ChassisState) -> bool {
    cache
        .get(state.ids.search.root)
        .is_some_and(|panel| !panel.is_hidden())
        && output_panel::visible(cache, &state.ids.workspace)
}

/// Opens the search panel, as **Find in Project…** does: opens the pane below the editor if it
/// is collapsed, shows the panel over the output, searches again (the project may have changed),
/// and gives the query field the keyboard.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn open(state: &mut ChassisState, host: &mut impl CommandHost) {
    // The Performance panel covers the same pane; if it opened the pane, it collapses it first.
    crate::live::performance::close(state, host);

    let pane_was_open = output_panel::visible(host.widgets(), &state.ids.workspace);
    let panel_was_open = host
        .widgets()
        .get(state.ids.search.root)
        .is_some_and(|panel| !panel.is_hidden());

    if !panel_was_open || !pane_was_open {
        state.search.collapse_on_close = !pane_was_open;
    }

    output_panel::show(host.widgets(), &state.ids.workspace, true);

    // The split view shows a restored pane at its next layout; show it now, so the field can
    // take the keyboard at once.
    if let Some(pane) = host.widgets().get_mut(state.ids.workspace.output)
        && pane.is_hidden()
    {
        pane.set_hidden(false);
    }

    set_panel_hidden(host.widgets(), &state.ids.search, false);
    run(state, host);
    host.widgets().set_focus(state.ids.search.field);
}

/// Closes the search panel, bringing the output back, and collapses the pane again if it was
/// collapsed when the search opened.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn close(state: &mut ChassisState, host: &mut impl CommandHost) {
    set_panel_hidden(host.widgets(), &state.ids.search, true);

    if std::mem::take(&mut state.search.collapse_on_close) {
        output_panel::show(host.widgets(), &state.ids.workspace, false);
    }
}

/// Hides the search panel so that the output shows, as **Run** and **Toggle Output** do; the
/// pane itself is left as it is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub fn hide(state: &mut ChassisState, cache: &mut WidgetCache) {
    state.search.collapse_on_close = false;
    set_panel_hidden(cache, &state.ids.search, true);
}

/// Shows or hides the panel, if it is not that way already.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The panel's widgets.
/// * `hidden` - `true` to hide it.
fn set_panel_hidden(cache: &mut WidgetCache, ids: &SearchPanelIds, hidden: bool) {
    if let Some(panel) = cache.get_mut(ids.root)
        && panel.is_hidden() != hidden
    {
        panel.set_hidden(hidden);
    }
}

/// Searches the open project for the query in [`SearchState::query`], and shows the results.
/// Without a project, nothing is found.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn run(state: &mut ChassisState, host: &mut impl CommandHost) {
    let (results, truncated) = match &state.resources {
        Some(file) => search(file, |form| code_text(state, form), &state.search.query),
        None => (Vec::new(), false),
    };

    state.search.results = results;
    state.search.truncated = truncated;
    show(host.widgets(), state);
}

/// Returns a form's handler file for the search, as the Code tab shows it: with its unsaved
/// edits, and the starting stub for a form with no handler file yet.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form.
///
/// # Returns
///
/// The file's name, such as `src/forms/contact_dialog.rs`, and its text; `None` without a
/// project, or when the file cannot be read.
fn code_text(state: &ChassisState, form: &FormEntry) -> Option<(String, String)> {
    let project = state.project.as_ref()?;
    let name = project
        .code_path(form.id, &form.name)
        .to_string_lossy()
        .replace('\\', "/");
    let text = view::code_of(state, form.id, &form.name).ok()?;

    Some((name, text))
}

/// Writes the results into the panel: the caption and the list's rows.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show(cache: &mut WidgetCache, state: &ChassisState) {
    let ids = &state.ids.search;
    let search = &state.search;
    let caption = caption(&search.query, search.results.len(), search.truncated);

    if let Some(text) = cache.get_as_mut::<Text>(ids.caption)
        && text.get_text() != caption
    {
        text.set_text(caption);
    }

    let items = rows(&search.results)
        .into_iter()
        .map(|(text, _)| text)
        .collect();

    crate::inspector::events::set_items(cache, ids.list, items);
}

/// Opens the source of the result shown on a row of the list.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `row` - The row; a heading row leads nowhere.
///
/// # Returns
///
/// `true` if the result's source was opened.
pub fn go_to_row(state: &mut ChassisState, host: &mut impl CommandHost, row: usize) -> bool {
    let index = rows(&state.search.results)
        .get(row)
        .and_then(|(_, index)| *index);
    let Some(result) = index.and_then(|i| state.search.results.get(i).cloned()) else {
        return false;
    };

    go_to(state, host, &result.target)
}

/// Opens a result's source: a form in the Designer with the widget selected, a resource in its
/// editor, or a form's code in the Code tab with the caret at the line.  When the source is gone,
/// since the project changed after the search, the status bar says so.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `target` - Where the result leads.
///
/// # Returns
///
/// `true` if the source was opened.
pub fn go_to(state: &mut ChassisState, host: &mut impl CommandHost, target: &Target) -> bool {
    match target {
        Target::Form { form, object } => go_to_widget(state, host, form, *object),
        Target::Resource { kind, name } => go_to_resource(state, host, *kind, name),
        Target::Code { form, line, column } => go_to_code(state, host, form, *line, *column),
    }
}

/// Says in the status bar that a result's source is gone.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `what` - The source, such as `OkButton on ContactDialog`.
///
/// # Returns
///
/// `false`, as the source was not opened.
fn gone(state: &mut ChassisState, host: &mut impl CommandHost, what: &str) -> bool {
    state.message = format!("{what} is no longer in the project: search again");
    app::refresh_status(host.widgets(), state);
    false
}

/// Opens a form, unless it is open already, and shows its editor's tabs.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `form` - The form's name.
///
/// # Returns
///
/// `true` if the form is open.
fn show_form(state: &mut ChassisState, host: &mut impl CommandHost, form: &str) -> bool {
    let exists = state
        .resources
        .as_ref()
        .is_some_and(|file| file.form(form).is_some());

    if !exists {
        return gone(state, host, form);
    }

    if state.editor.form() != Some(form) {
        return app::open_resource(state, host, ResourceKind::Forms, form);
    }

    // A resource editor over the tabs gives way to them.
    app::close_resource_editors(state);
    app::refresh(host, state);
    true
}

/// Opens a form in the Designer and selects one of its objects.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `form` - The form's name.
/// * `object` - The object to select; `None` to select nothing.
///
/// # Returns
///
/// `true` if the form is shown, with the object selected.
pub(crate) fn go_to_widget(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    form: &str,
    object: Option<u32>,
) -> bool {
    if !show_form(state, host, form) {
        return false;
    }

    state.editor.select(EditorTab::Designer);
    view::switched(state, host);

    let widget = object.and_then(|object| state.designer.form()?.id(object));

    if object.is_some() && widget.is_none() {
        return gone(state, host, form);
    }

    host.widgets()
        .set_design_selection(&widget.into_iter().collect::<Vec<_>>());
    app::refresh(host, state);
    true
}

/// Opens a resource in its editor; a string is selected in the string table.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `kind` - The resource's kind.
/// * `name` - Its name.
///
/// # Returns
///
/// `true` if its editor is open.
fn go_to_resource(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    kind: ResourceKind,
    name: &str,
) -> bool {
    let exists = state
        .resources
        .as_ref()
        .is_some_and(|file| resources::names(file, kind).iter().any(|n| n == name));

    if !exists {
        return gone(state, host, name);
    }

    if kind == ResourceKind::Strings {
        // A search in the string table that hides the string would leave nothing selected.
        state.strings.search.clear();

        if let Some(field) = host
            .widgets()
            .get_as_mut::<TextField>(state.ids.strings.search)
        {
            field.set_text("");
        }
    }

    let opened = app::open_resource(state, host, kind, name);

    if opened && kind == ResourceKind::Strings {
        strings::select(host.widgets(), &state.ids.strings, name);
    }

    opened
}

/// Opens a form's code in the Code tab with the caret at a place.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `form` - The form's name.
/// * `line` - The line, from 1.
/// * `column` - The column, from 1, in characters.
///
/// # Returns
///
/// `true` if the Code tab shows the place.
fn go_to_code(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    form: &str,
    line: usize,
    column: usize,
) -> bool {
    if !show_form(state, host, form) {
        return false;
    }

    handlers::show_code(state, host);
    view::go_to(state, host, line, column)
}

/// Connects the panel: typing searches, a click on a result opens its source, and **Close**
/// closes the panel.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The panel's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: SearchPanelIds) {
    engine.on_text_change(ids.field, move |state: &mut ChassisState, ui| {
        state.search.query = ui
            .widgets()
            .get_as::<TextField>(ids.field)
            .map(TextField::text)
            .unwrap_or_default();
        run(state, ui);
    });
    engine.on_click(ids.close, |state: &mut ChassisState, ui| close(state, ui));
    engine.on_selection_change(ids.list, move |state: &mut ChassisState, ui| {
        let Some(list) = ui.widgets().get_as_mut::<ListView>(ids.list) else {
            return;
        };
        let Some(&row) = list.selected_rows().first() else {
            return;
        };

        list.clear_selection();
        go_to_row(state, ui, row);
    });
}
