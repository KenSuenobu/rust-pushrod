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

//! Layouts stored in a form file: a Form layout whose rows come from its children's grid cells,
//! a Form layout's wrap width, a column that aligns every child across it, the writer keeping
//! all of them, and an empty layout keeping its own size inside another.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::form::loader::{self, FIELD_CELL, FormHandle, FormRole, LABEL_CELL};
use pushrod::form::{ChildLayout, FormFile, FormWriter, LayoutSpec, ObjectRecord, Property};
use pushrod::geometry::{Rect, point, size};
use pushrod::layout::{Align, Column, FormLayout, Layout, Margin, Row};
use pushrod::registry::WidgetRegistry;
use pushrod::root_widget::RootWidget;
use pushrod::widget::WidgetId;

/// The width and height of the window the forms load into.
const WINDOW: (u32, u32) = (640, 480);

/// Returns a registry with one type, `demo.box`: a plain widget the loader sizes.
fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    registry.register("demo.box", |_| Ok(Box::new(RootWidget::new(size(0, 0)))));
    registry
}

/// Returns a `demo.box` object of a size, with a grid cell when one is given.
fn object(w: u32, h: u32, cell: Option<[u16; 4]>) -> ObjectRecord {
    let mut record = ObjectRecord::new("demo.box");

    record.width = w;
    record.height = h;

    if let Some(cell) = cell {
        let mut child = ChildLayout::default();

        child.cell = cell;
        record.properties.push(Property::ChildLayout(child));
    }

    record
}

/// Builds a file with one form, `Main`: a 300 by 200 root with a layout, holding children.
///
/// # Arguments
///
/// * `layout` - The root's layout.
/// * `children` - The root's children.
fn file(layout: LayoutSpec, children: Vec<ObjectRecord>) -> FormFile {
    let mut file = FormFile::new();
    let mut root = object(300, 200, None);

    root.properties.push(Property::Layout(layout));

    let root = file.add_object(None, root);

    for child in children {
        file.add_object(Some(root), child);
    }

    file.add_form("Main", root);
    file
}

/// Loads a file's `Main` form into a window and lays it out.
fn load(file: &FormFile) -> (WidgetCache, FormHandle) {
    let mut cache = WidgetCache::new();
    let window = cache.add(Box::new(RootWidget::new(size(WINDOW.0, WINDOW.1))));
    let handle = loader::load(&mut cache, &registry(), window, file, "Main").unwrap();

    cache.draw_loop(&mut HeadlessBackend::new(size(WINDOW.0, WINDOW.1)));
    (cache, handle)
}

/// Returns a widget's place in its parent.
fn bounds(cache: &WidgetCache, id: WidgetId) -> Rect {
    let widget = cache.get(id).unwrap();
    let (origin, extent) = (widget.get_origin(), widget.get_size());

    Rect::new(origin.x, origin.y, extent.w, extent.h)
}

/// A Form layout's children: a 40 pixel label and its field, a 100 pixel label and its field,
/// a check box in the field column, and a banner across the form.
fn form_children() -> Vec<ObjectRecord> {
    vec![
        object(40, 16, Some(LABEL_CELL)),
        object(120, 24, Some(FIELD_CELL)),
        object(100, 16, Some(LABEL_CELL)),
        object(120, 24, Some(FIELD_CELL)),
        object(150, 20, Some(FIELD_CELL)),
        object(200, 20, None),
    ]
}

#[test]
fn a_stored_form_layout_takes_its_rows_from_its_children() {
    // Row spacing 6, margin 10, column spacing 8, labels right-aligned, no wrap width.
    let file = file(LayoutSpec::new(3, vec![6, 10, 8, 2, 0]), form_children());
    let (cache, form) = load(&file);
    let at = |number: u32| bounds(&cache, form.id(number).unwrap());

    // The label column is as wide as the widest label (100), right-aligned.
    assert_eq!(at(1).x, 10 + 60);
    assert_eq!(at(3).x, 10);

    // Fields start after the label column and the column spacing, and fill the rest.
    assert_eq!(at(2), Rect::new(118, 10, 172, 24));
    assert_eq!(at(4).x, 118);

    // A field with no label sits in the field column, lined up with the fields above.
    assert_eq!(at(5).x, 118);
    assert_eq!(at(5).y, 10 + 24 + 6 + 24 + 6);

    // A child with no cell spans the form.
    assert_eq!(at(6), Rect::new(10, at(5).y + 20 + 6, 280, 20));
}

#[test]
fn a_form_layout_puts_labels_above_fields_below_its_wrap_width() {
    // Wider than the form, so the labels always go above.
    let file = file(LayoutSpec::new(3, vec![0, 0, 8, 2, 400]), form_children());
    let (cache, form) = load(&file);
    let at = |number: u32| bounds(&cache, form.id(number).unwrap());

    assert_eq!(at(1), Rect::new(0, 0, 40, 16));
    assert_eq!(at(2), Rect::new(0, 16, 300, 24));
    assert_eq!(at(5).x, 0);
}

#[test]
fn a_lone_label_and_a_field_without_a_label_get_rows_of_their_own() {
    let children = vec![
        object(40, 16, Some(LABEL_CELL)),
        object(60, 20, None),
        object(120, 24, Some(FIELD_CELL)),
    ];
    let file = file(LayoutSpec::new(3, vec![0, 0, 0]), children);

    assert_eq!(loader::form_role(&file, 1), FormRole::Label);
    assert_eq!(loader::form_role(&file, 2), FormRole::Full);
    assert_eq!(loader::form_role(&file, 3), FormRole::Field);

    let (cache, form) = load(&file);
    let at = |number: u32| bounds(&cache, form.id(number).unwrap());

    // The label is not followed by a field, so it spans its row.
    assert_eq!(at(1), Rect::new(0, 0, 300, 16));
    assert_eq!(at(3).y, 16 + 20);
}

#[test]
fn a_column_stored_with_an_alignment_aligns_every_child_across_it() {
    let children = vec![object(40, 16, None), object(120, 24, None)];
    let file = file(LayoutSpec::new(1, vec![8, 12, 3]), children);
    let (cache, form) = load(&file);

    assert_eq!(
        bounds(&cache, form.id(1).unwrap()),
        Rect::new(12, 12, 276, 16)
    );
    assert_eq!(
        bounds(&cache, form.id(2).unwrap()),
        Rect::new(12, 36, 276, 24)
    );
}

#[test]
fn a_row_stored_with_a_centered_alignment_centers_its_children() {
    let children = vec![object(40, 10, None), object(40, 30, None)];
    let file = file(LayoutSpec::new(2, vec![0, 0, 1]), children);
    let (cache, form) = load(&file);

    assert_eq!(bounds(&cache, form.id(1).unwrap()).y, 95);
    assert_eq!(bounds(&cache, form.id(2).unwrap()).y, 85);
}

#[test]
fn a_negative_alignment_keeps_each_childs_own() {
    let layout = loader::stored_layout(&LayoutSpec::new(1, vec![0, 0, -1])).unwrap();

    assert_eq!(layout.unwrap().form_spec(), Some((1, vec![0, 0])));
}

#[test]
fn an_unknown_alignment_code_is_an_error() {
    for spec in [
        LayoutSpec::new(1, vec![0, 0, 9]),
        LayoutSpec::new(3, vec![0, 0, 0, 7]),
        LayoutSpec::new(3, vec![0, 0, -1]),
    ] {
        let bad = file(spec, Vec::new());
        let mut cache = WidgetCache::new();
        let window = cache.add(Box::new(RootWidget::new(size(100, 100))));

        assert!(loader::load(&mut cache, &registry(), window, &bad, "Main").is_err());
    }
}

#[test]
fn layouts_describe_themselves_for_a_form_file() {
    let form = FormLayout::new()
        .spacing(8)
        .margins(Margin::all(4))
        .column_spacing(6)
        .label_align(Align::Start)
        .wrap_below(280);

    assert_eq!(form.form_spec(), Some((3, vec![8, 4, 6, 0, 280])));
    assert_eq!(
        Row::new().spacing(2).align(Align::Center).form_spec(),
        Some((2, vec![2, 0, 1]))
    );
    assert_eq!(Column::new().form_spec(), Some((1, vec![0, 0])));
    assert_eq!(
        FormLayout::new()
            .margins(Margin {
                left: 1,
                ..Margin::default()
            })
            .form_spec(),
        None
    );
    assert_eq!(Align::from_code(Align::Fill.code()), Some(Align::Fill));
    assert_eq!(Align::from_code(4), None);
}

#[test]
fn a_saved_form_layout_loads_with_the_same_rows() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(WINDOW.0, WINDOW.1))));

    let root = cache.add_child(0, Box::new(RootWidget::new(size(300, 200))));
    let mut add = |w, h| cache.add_child(root, Box::new(RootWidget::new(size(w, h))));
    let (label, field, check, banner) = (add(40, 16), add(120, 24), add(150, 20), add(200, 20));
    let mut layout = FormLayout::new().spacing(6).column_spacing(8);

    layout
        .add_row(label, field)
        .add_field_row(check)
        .add_full_row(banner);
    cache.get_mut(root).unwrap().set_layout(Box::new(layout));

    let mut writer = FormWriter::new();

    writer.register_type::<RootWidget>("demo.box");
    writer.add_form("Main", &cache, root).unwrap();

    let saved = writer.file().clone();
    let cell = |number: usize| {
        saved.objects[number]
            .properties
            .iter()
            .find_map(|property| match property {
                Property::ChildLayout(child) => Some(child.cell),
                _ => None,
            })
    };

    assert_eq!(cell(1), Some(LABEL_CELL));
    assert_eq!(cell(2), Some(FIELD_CELL));
    assert_eq!(cell(3), Some(FIELD_CELL));
    assert_eq!(cell(4), None);

    let (loaded, form) = load(&saved);

    cache.draw_loop(&mut HeadlessBackend::new(size(WINDOW.0, WINDOW.1)));

    for (number, id) in [(1, label), (2, field), (3, check), (4, banner)] {
        assert_eq!(
            bounds(&loaded, form.id(number).unwrap()),
            bounds(&cache, id),
            "object {number}"
        );
    }
}

#[test]
fn an_empty_layout_keeps_its_own_size_inside_another() {
    let mut cache = WidgetCache::new();
    let mut backend = HeadlessBackend::new(size(200, 200));

    cache.add(Box::new(RootWidget::new(size(200, 200))));

    let inner = cache.add_child(0, Box::new(RootWidget::new(size(80, 30))));

    cache
        .get_mut(inner)
        .unwrap()
        .set_layout(Box::new(Row::new()));
    cache
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Column::new()));
    cache.draw_loop(&mut backend);

    // Empty, it keeps its size, so it can be seen and dropped into.
    assert_eq!(bounds(&cache, inner), Rect::new(0, 0, 80, 30));

    // With a child, it is as large as its layout measures.
    cache.add_child(inner, Box::new(RootWidget::new(size(20, 10))));
    cache.draw_loop(&mut backend);

    assert_eq!(cache.get(inner).unwrap().get_size(), size(20, 10));
    assert_eq!(cache.get(inner).unwrap().get_origin(), point(0, 0));
}
