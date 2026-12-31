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

//! # The checks panel
//!
//! **Form ▸ Check Accessibility** checks every form of the project (see [`checks`]) and lists
//! the problems below the editor, in the output panel's place, under one heading row per form
//! that counts them.  The caption counts them all (`CHECKS · 3 problems`).
//!
//! ```text
//!   CHECKS · 3 problems                                       [Close]
//!   ContactDialog · 3
//!     NameField: has no label: put a label just before it in Tab order, …
//!     SaveButton: mnemonic Alt+S is also SendButton's
//!     the dialog has no cancel button, which Escape activates
//! ```
//!
//! **Choosing a problem selects its widget**: the form opens in the Designer with the widget
//! selected, or the form's root for a problem of the whole form.  The panel stays open for the
//! next problem.  The forms are checked again each time the command runs.
//!
//! **Close** hides the panel, bringing the output back, and collapses the pane again if it was
//! collapsed when the panel opened.  **Run**, **View ▸ Toggle Output**, and **Find in
//! Project…** also bring the output back.
//!
//! The panel is drawn flat, as the rest of Chassis: no bevels, gradients, shadows, or rounded
//! corners.
//!
//! ```mermaid
//! flowchart LR
//!     command[Form ▸ Check Accessibility] --> open[open: the panel below the editor]
//!     open --> check[checks::check_project]
//!     check --> list[Problems, grouped by form]
//!     list -->|click| select[The form in the Designer, the widget selected]
//!     close[Close, Run, Toggle Output, Find in Project] --> output[The output shows again]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, LayoutParams, SizeHint};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

use crate::app::{self, ChassisState};
use crate::commands::CommandHost;
use crate::designer::checks::{self, CheckProblem};
use crate::output_panel::{self, OVERLAY};
use crate::search::{self, Target};
use crate::workspace;

/// The panel's caption.
pub const CAPTION: &str = "CHECKS";

/// The height of the row with the caption and **Close**, in pixels.
pub const HEADER_H: u32 = output_panel::HEADER_H;

/// The width of **Close**, in pixels.
pub const CLOSE_W: u32 = output_panel::STOP_W;

/// The height of **Close**, in pixels.
pub const CONTROL_H: u32 = output_panel::STOP_H;

/// The space between **Close** and the header's edges, in pixels.
const INSET: u32 = 4;

/// What the checks panel remembers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChecksState {
    /// The problems the last check found, form by form.
    pub problems: Vec<CheckProblem>,
    /// The forms have been checked since the project opened, so the caption counts problems.
    pub checked: bool,
    /// The output pane was collapsed when the panel opened, so **Close** collapses it again.
    pub collapse_on_close: bool,
}

/// The IDs of the checks panel's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecksPanelIds {
    /// The panel, over the output pane; hidden until **Check Accessibility** opens it.
    pub root: WidgetId,
    /// The caption, which counts the problems.
    pub caption: WidgetId,
    /// The **Close** button, on the right of the header.
    pub close: WidgetId,
    /// The problems.
    pub list: WidgetId,
}

/// Lays out the list's rows: one heading per form with problems, which counts them, and its
/// problems under it.
///
/// # Arguments
///
/// * `problems` - The problems, form by form.
///
/// # Returns
///
/// Each row's text, and the index in `problems` of the problem it shows; `None` for a heading.
pub fn rows(problems: &[CheckProblem]) -> Vec<(String, Option<usize>)> {
    let mut rows = Vec::new();
    let mut forms: Vec<&str> = Vec::new();

    for problem in problems {
        if !forms.contains(&problem.form.as_str()) {
            forms.push(&problem.form);
        }
    }

    for form in forms {
        let members: Vec<usize> = (0..problems.len())
            .filter(|&i| problems[i].form == form)
            .collect();

        rows.push((format!("{form} · {}", members.len()), None));
        rows.extend(
            members
                .into_iter()
                .map(|i| (format!("  {}", problems[i].text()), Some(i))),
        );
    }

    rows
}

/// Returns the panel's caption.
///
/// # Arguments
///
/// * `checked` - The forms have been checked.
/// * `count` - How many problems were found.
///
/// # Returns
///
/// `CHECKS` before a check, otherwise `CHECKS · No problems`, `CHECKS · 1 problem`, or
/// `CHECKS · 3 problems`.
pub fn caption(checked: bool, count: usize) -> String {
    if !checked {
        return CAPTION.to_string();
    }

    match count {
        0 => format!("{CAPTION} · No problems"),
        1 => format!("{CAPTION} · 1 problem"),
        n => format!("{CAPTION} · {n} problems"),
    }
}

/// The panel's layout: the caption and **Close** in a row, and the problems filling the rest.
#[derive(Debug)]
pub struct ChecksLayout;

impl Layout for ChecksLayout {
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

    /// Places the caption, **Close**, and the problems.
    ///
    /// # Arguments
    ///
    /// * `children` - The caption, the button, then the problems.
    /// * `bounds` - The panel's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let (inset_x, inset_y) = workspace::CAPTION_INSET;
        let close_x = bounds.w.saturating_sub(CLOSE_W + INSET);
        let places = [
            Rect::new(
                bounds.x + inset_x,
                bounds.y + inset_y,
                close_x.saturating_sub(2 * inset_x as u32),
                workspace::CAPTION_H,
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

/// Adds the checks panel, hidden, to the output pane, over the output panel.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The output pane, [`WorkspaceIds::output`](crate::workspace::WorkspaceIds::output).
///
/// # Returns
///
/// The panel's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> ChecksPanelIds {
    let mut panel = Panel::new().size(workspace::EDITOR_MIN, workspace::OUTPUT_MIN);

    panel.set_color(workspace::PANE_COLOR);
    panel.set_hidden(true);
    panel.set_layout(Box::new(ChecksLayout));
    panel.set_layout_params(LayoutParams {
        stretch: OVERLAY,
        ..LayoutParams::default()
    });

    let root = engine.add_child_widget(pane, panel);
    let mut caption = Text::new(CAPTION)
        .size(workspace::EDITOR_MIN, workspace::CAPTION_H)
        .font(Font::default().with_size(workspace::CAPTION_SIZE))
        .font_color(workspace::CAPTION_COLOR);

    caption.set_color(workspace::PANE_COLOR);

    let caption = engine.add_child_widget(root, caption);
    let close = engine.add_child_widget(root, Button::new("Close").size(CLOSE_W, CONTROL_H));
    let list = engine.add_child_widget(
        root,
        ListView::new(VecModel::default()).size(workspace::EDITOR_MIN, workspace::OUTPUT_MIN),
    );

    ChecksPanelIds {
        root,
        caption,
        close,
        list,
    }
}

/// Returns whether the checks panel is showing.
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
        .get(state.ids.checks.root)
        .is_some_and(|panel| !panel.is_hidden())
        && output_panel::visible(cache, &state.ids.workspace)
}

/// Opens the checks panel, as **Check Accessibility** does: hides the search panel, opens the
/// pane below the editor if it is collapsed, checks every form of the project, and lists the
/// problems.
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
        .get(state.ids.checks.root)
        .is_some_and(|panel| !panel.is_hidden());

    // The search panel gives way; if it opened the pane, closing this panel collapses it.
    let search_opened_pane =
        search::is_open(host.widgets(), state) && state.search.collapse_on_close;

    if !panel_was_open || !pane_was_open {
        state.checks.collapse_on_close = !pane_was_open || search_opened_pane;
    }

    search::hide(state, host.widgets());
    output_panel::show(host.widgets(), &state.ids.workspace, true);
    set_panel_hidden(host.widgets(), &state.ids.checks, false);
    run(state, host);
}

/// Closes the checks panel, bringing the output back, and collapses the pane again if it was
/// collapsed when the panel opened.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn close(state: &mut ChassisState, host: &mut impl CommandHost) {
    set_panel_hidden(host.widgets(), &state.ids.checks, true);

    if std::mem::take(&mut state.checks.collapse_on_close) {
        output_panel::show(host.widgets(), &state.ids.workspace, false);
    }
}

/// Hides the checks panel so that the output or the search shows, as **Run**, **Toggle
/// Output**, and **Find in Project…** do; the pane itself is left as it is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub fn hide(state: &mut ChassisState, cache: &mut WidgetCache) {
    state.checks.collapse_on_close = false;
    set_panel_hidden(cache, &state.ids.checks, true);
}

/// Shows or hides the panel, if it is not that way already.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The panel's widgets.
/// * `hidden` - `true` to hide it.
fn set_panel_hidden(cache: &mut WidgetCache, ids: &ChecksPanelIds, hidden: bool) {
    if let Some(panel) = cache.get_mut(ids.root)
        && panel.is_hidden() != hidden
    {
        panel.set_hidden(hidden);
    }
}

/// Checks every form of the open project as it is now, unsaved changes included, and shows
/// the problems.  Without a project, nothing is found.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn run(state: &mut ChassisState, host: &mut impl CommandHost) {
    let problems = match (&state.project, &state.resources) {
        (Some(project), Some(file)) => checks::check_project_file(project, file, &app::registry()),
        _ => Vec::new(),
    };

    state.checks.problems = problems;
    state.checks.checked = state.resources.is_some();
    show(host.widgets(), state);
}

/// Writes the problems into the panel: the caption and the list's rows.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show(cache: &mut WidgetCache, state: &ChassisState) {
    let ids = &state.ids.checks;
    let caption = caption(state.checks.checked, state.checks.problems.len());

    if let Some(text) = cache.get_as_mut::<Text>(ids.caption)
        && text.get_text() != caption
    {
        text.set_text(caption);
    }

    let items = rows(&state.checks.problems)
        .into_iter()
        .map(|(text, _)| text)
        .collect();

    crate::inspector::events::set_items(cache, ids.list, items);
}

/// Selects the widget of the problem shown on a row of the list: its form opens in the
/// Designer with the widget selected.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `row` - The row; a heading row leads nowhere.
///
/// # Returns
///
/// `true` if the widget is selected.
pub fn go_to_row(state: &mut ChassisState, host: &mut impl CommandHost, row: usize) -> bool {
    let index = rows(&state.checks.problems)
        .get(row)
        .and_then(|(_, index)| *index);
    let Some(problem) = index.and_then(|i| state.checks.problems.get(i).cloned()) else {
        return false;
    };

    search::go_to(
        state,
        host,
        &Target::Form {
            form: problem.form,
            object: Some(problem.object),
        },
    )
}

/// Connects the panel: a click on a problem selects its widget, and **Close** closes the panel.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The panel's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: ChecksPanelIds) {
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
