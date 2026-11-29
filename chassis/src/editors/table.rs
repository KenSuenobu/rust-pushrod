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

//! # Shared helpers for the resource editors
//!
//! Every resource editor lists its resources in a [`TableView`] over a [`VecTable`] whose first
//! column is the resource's name.  These functions keep such a table in step with the resource
//! file without disturbing the user's sort or selection, and read the selection back by name.

use pushrod::cache::WidgetCache;
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::ModelChange;
use pushrod_widgets::table_view::{TableModel, TableView, VecTable};

/// The column every editor's table shows the resource's name in.
pub const NAME_COLUMN: usize = 0;

/// Hides or shows a widget, only if that changes it (so nothing is repainted needlessly).
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The widget.
/// * `hidden` - Whether to hide it.
pub fn set_hidden(cache: &mut WidgetCache, id: WidgetId, hidden: bool) {
    if let Some(widget) = cache.get_mut(id)
        && widget.is_hidden() != hidden
    {
        widget.set_hidden(hidden);
    }
}

/// Enables or disables a widget, only if that changes it.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The widget.
/// * `enabled` - Whether to enable it.
pub fn set_enabled(cache: &mut WidgetCache, id: WidgetId, enabled: bool) {
    if let Some(widget) = cache.get_mut(id)
        && widget.is_enabled() != enabled
    {
        widget.set_enabled(enabled);
    }
}

/// Returns the rows a table shows, in its order.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `table` - The table.
/// * `columns` - How many cells to read from each row.
///
/// # Returns
///
/// Each row's cells; empty if the table is missing.
pub fn rows(cache: &WidgetCache, table: WidgetId, columns: usize) -> Vec<Vec<String>> {
    cache
        .get_as::<TableView>(table)
        .and_then(TableView::model::<VecTable>)
        .map(|model| {
            (0..model.row_count())
                .map(|row| (0..columns).map(|column| model.cell(row, column)).collect())
                .collect()
        })
        .unwrap_or_default()
}

/// Gives a table the rows to show.  The table is left alone when it already shows them (in
/// whatever order its sort put them); otherwise its rows are replaced, its sort applied again,
/// and the resource that was selected selected again.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `table` - The table.
/// * `wanted` - The rows to show, each starting with the resource's name.
pub fn sync(cache: &mut WidgetCache, table: WidgetId, wanted: Vec<Vec<String>>) {
    let columns = wanted.first().map_or(0, Vec::len);
    let mut shown = rows(cache, table, columns);
    let mut sorted_wanted = wanted.clone();

    shown.sort();
    sorted_wanted.sort();

    if shown == sorted_wanted {
        return;
    }

    let selected = selected_name(cache, table);
    let Some(view) = cache.get_as_mut::<TableView>(table) else {
        return;
    };
    let sorted = view.sorted_by();

    if let Some(model) = view.model_mut::<VecTable>() {
        model.reset(wanted);

        if let Some((column, ascending)) = sorted {
            model.sort(column, ascending);
        }

        // The table would apply the reset on the next frame, clearing the selection made below.
        model.take_changes();
    }

    view.apply_change(ModelChange::Reset);

    if let Some(name) = selected {
        select_in(view, &name);
    }
}

/// Selects the row of a resource, and scrolls it into view.
///
/// # Arguments
///
/// * `view` - The table.
/// * `name` - The resource's name.
fn select_in(view: &mut TableView, name: &str) {
    let row = view
        .model::<VecTable>()
        .and_then(|model| (0..model.row_count()).find(|&row| model.cell(row, NAME_COLUMN) == name));

    if let Some(row) = row {
        view.select(row);
        view.scroll_to_row(row);
    }
}

/// Selects a resource's row in a table.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `table` - The table.
/// * `name` - The resource's name.
pub fn select(cache: &mut WidgetCache, table: WidgetId, name: &str) {
    if let Some(view) = cache.get_as_mut::<TableView>(table) {
        select_in(view, name);
    }
}

/// Returns the row of a table that is selected.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `table` - The table.
///
/// # Returns
///
/// The row, or `None` when none is selected.
pub fn selected_row(cache: &WidgetCache, table: WidgetId) -> Option<usize> {
    cache
        .get_as::<TableView>(table)
        .and_then(|view| view.selected_rows().first().copied())
}

/// Returns the name of the resource selected in a table.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `table` - The table.
///
/// # Returns
///
/// The name, or `None` when no row is selected.
pub fn selected_name(cache: &WidgetCache, table: WidgetId) -> Option<String> {
    let row = selected_row(cache, table)?;

    cache
        .get_as::<TableView>(table)
        .and_then(TableView::model::<VecTable>)
        .filter(|model| row < model.row_count())
        .map(|model| model.cell(row, NAME_COLUMN))
}
