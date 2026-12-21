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

//! Tests for image list resources (issue #622): the form file table, validation, loading by
//! typed ID, installing for `icon("name")` references, and generated constants.  Sample data is
//! fictional.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::form::codegen::generate_ids;
use pushrod::form::loader::load;
use pushrod::form::{
    FormError, FormFile, ImageListIcon, ImageListResource, MAX_IMAGE_LIST_SIZE, ObjectRecord,
};
use pushrod::geometry::size;
use pushrod::image::Image;
use pushrod::registry::WidgetRegistry;
use pushrod::resource::image_list::resolve;
use pushrod::resource::{ImageListId, Resources, icon};
use pushrod::root_widget::RootWidget;

/// Encodes a white, opaque square PNG.
///
/// # Arguments
///
/// * `side` - The width and height in pixels.
///
/// # Returns
///
/// The PNG bytes.
fn white(side: u32) -> Vec<u8> {
    Image::new(side, side, vec![255; (side * side * 4) as usize])
        .unwrap()
        .encode_png()
        .unwrap()
}

/// Builds a file with a monochrome 16-pixel image list of two icons, `name_a` and `name_b`;
/// the first has a 2x image.
///
/// # Arguments
///
/// * `name_a` - The first icon's name.
/// * `name_b` - The second icon's name.
///
/// # Returns
///
/// The file.
fn sample(name_a: &str, name_b: &str) -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("main", root);

    let r = &mut file.resources;
    let one = r.images.add("SAVE_16", white(16)).unwrap();
    let two = r.images.add("SAVE_32", white(32)).unwrap();
    let other = r.images.add("OPEN_16", white(16)).unwrap();

    r.image_lists
        .add(
            "TOOLBAR",
            ImageListResource::new(
                16,
                true,
                vec![
                    ImageListIcon::new(name_a, one, Some(two)),
                    ImageListIcon::new(name_b, other, None),
                ],
            ),
        )
        .unwrap();
    file
}

#[test]
fn an_image_list_round_trips_through_the_file() {
    let file = sample("save", "open");
    let back = FormFile::from_bytes(&file.to_bytes().unwrap()).unwrap();
    let list = &back.resources.image_lists.by_name("TOOLBAR").unwrap().value;

    assert_eq!(back.resources, file.resources);
    assert_eq!(list.size, 16);
    assert!(list.monochrome);
    assert_eq!(list.icons[0].name, "save");
    assert_eq!(list.icons[0].image_2x, Some(2));
    assert_eq!(list.icons[1].image_2x, None);
}

#[test]
fn a_list_naming_a_missing_image_is_rejected() {
    let mut file = sample("save", "open");

    file.resources
        .image_lists
        .add(
            "BROKEN",
            ImageListResource::new(16, false, vec![ImageListIcon::new("x", 99, None)]),
        )
        .unwrap();

    assert!(matches!(file.to_bytes(), Err(FormError::Invalid { .. })));
}

#[test]
fn repeated_or_empty_icon_names_are_rejected() {
    assert!(sample("save", "save").to_bytes().is_err());
    assert!(sample("", "open").to_bytes().is_err());
}

#[test]
fn a_size_out_of_range_is_rejected() {
    for size in [0, MAX_IMAGE_LIST_SIZE + 1] {
        let mut file = sample("save", "open");
        let id = file.resources.image_lists.by_name("TOOLBAR").unwrap().id;

        file.resources.image_lists.get_mut(id).unwrap().size = size;
        assert!(file.to_bytes().is_err(), "size {size}");
    }
}

#[test]
fn a_truncated_image_list_table_is_an_error_not_a_panic() {
    let bytes = sample("save", "open").to_bytes().unwrap();

    for cut in (bytes.len() - 40)..bytes.len() {
        let _ = FormFile::from_bytes(&bytes[..cut]);
    }
}

#[test]
fn a_loaded_list_supplies_icons_by_name() {
    let file = sample("t622-save", "t622-open");
    let resources = Resources::from_bytes(&file.to_bytes().unwrap()).unwrap();
    let id: ImageListId = resources.find("TOOLBAR").unwrap();
    let list = resources.image_list(id).unwrap();

    assert_eq!(id, ImageListId(1));
    assert_eq!(list.name(), "TOOLBAR");
    assert_eq!(list.size(), 16);
    assert_eq!(list.len(), 2);
    assert_eq!(list.index_of("t622-open"), Some(1));
    assert!(list.get(0).unwrap().image_2x().is_some());
    assert!(resources.image_list(ImageListId(7)).is_none());

    list.install();

    let standard = resolve(&icon("t622-save"), Color::BLACK, 1.0).unwrap();
    let sharp = resolve(&icon("t622-save"), Color::BLACK, 2.0).unwrap();

    assert_eq!(standard.size, 16);
    assert!(standard.monochrome);
    assert_ne!(standard.key, sharp.key);
}

#[test]
fn codegen_writes_image_list_constants() {
    let source = generate_ids(&sample("save", "open")).unwrap();

    assert!(source.contains("pub mod image_lists {"));
    assert!(source.contains("pub const TOOLBAR: ImageListId = ImageListId(1);"));
}

#[test]
fn loading_a_form_installs_its_image_lists() {
    let file = sample("load-save", "load-open");
    let mut registry = WidgetRegistry::new();

    registry.register("pushrod.panel", |_| {
        Ok(Box::new(RootWidget::new(size(40, 20))))
    });

    let mut cache = WidgetCache::new();
    let window = cache.add(Box::new(RootWidget::new(size(320, 200))));

    assert!(resolve(&icon("load-save"), Color::BLACK, 1.0).is_none());
    load(&mut cache, &registry, window, &file, "main").unwrap();
    assert!(resolve(&icon("load-save"), Color::BLACK, 2.0).is_some());
    assert!(resolve(&icon("load-open"), Color::BLACK, 1.0).is_some());
}
