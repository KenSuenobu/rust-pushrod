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

//! `pushrod.table_view` from the registry, and the `sample_rows` of lists and tables (#628).

use pushrod::registry::{Properties, PropertyValue, WidgetRegistry};
use pushrod::widget::Widget;
use pushrod_widgets::list_view::{ListModel, ListView, VecModel};
use pushrod_widgets::table_view::{TableModel, TableView, VecTable};
use std::any::Any;

/// Builds a widget through the standard registry.
fn create(type_name: &str, props: &Properties) -> pushrod::error::Result<Box<dyn Widget>> {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry.create(type_name, props)
}

/// Returns a boxed widget as its concrete type.
fn cast<T: Widget>(widget: &dyn Widget) -> &T {
    let any: &dyn Any = widget;

    any.downcast_ref::<T>().expect("the registered type")
}

/// Returns a table's column titles.
fn titles(table: &TableView) -> Vec<&str> {
    table.columns().iter().map(|c| c.title.as_str()).collect()
}

#[test]
fn a_table_has_default_columns_and_no_rows() {
    let widget = create("pushrod.table_view", &Properties::new()).unwrap();
    let table: &TableView = cast(widget.as_ref());

    assert_eq!(titles(table), ["Name", "City", "Email"]);
    assert_eq!(table.row_count(), 0);
}

#[test]
fn a_table_reads_columns_and_sample_rows() {
    let props = Properties::new()
        .with_text("columns", "Who, , Where")
        .with_text("sample_rows", "Jane Doe\tAnytown\nJohn Doe\tSpringfield");
    let widget = create("pushrod.table_view", &props).unwrap();
    let table: &TableView = cast(widget.as_ref());

    assert_eq!(titles(table), ["Who", "Where"]);
    assert_eq!(table.row_count(), 2);
    assert_eq!(table.model::<VecTable>().unwrap().cell(1, 1), "Springfield");
}

#[test]
fn setting_columns_renames_adds_and_removes() {
    let mut widget = create("pushrod.table_view", &Properties::new()).unwrap();
    let mut set = |text: &str| {
        widget
            .set_property("columns", &PropertyValue::Text(text.into()))
            .unwrap()
    };

    assert!(set("Item"));
    assert!(!set("Item"));
    assert!(set("Item, Qty"));
    assert_eq!(titles(cast(widget.as_ref())), ["Item", "Qty"]);
}

#[test]
fn a_list_shows_the_first_cell_of_sample_rows_instead_of_its_items() {
    let props = Properties::new()
        .with_text("items", "Authored")
        .with_text("sample_rows", "Jane Doe\tAnytown");
    let widget = create("pushrod.list_view", &props).unwrap();
    let list: &ListView = cast(widget.as_ref());
    let model = list.model::<VecModel>().unwrap();

    assert_eq!(model.len(), 1);
    assert_eq!(model.item(0), "Jane Doe");
}

#[test]
fn a_wrong_selection_mode_or_height_is_refused() {
    for props in [
        Properties::new().with_text("selection_mode", "all"),
        Properties::new().with_int("row_height", 0),
        Properties::new().with_int("header_height", -1),
    ] {
        assert!(create("pushrod.table_view", &props).is_err());
    }
}
