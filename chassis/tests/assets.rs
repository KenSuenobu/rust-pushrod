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

//! The icons compiled into Chassis (issue #206): every PNG in `chassis/assets` is embedded, and
//! the names widgets draw by find their pictures in the image store rather than on disk, so a
//! release build draws them on a machine with no source tree.

use chassis::app::RUN_ICON;
use chassis::assets::{self, ICONS, PREFIX};
use chassis::designer::palette::{PaletteEntry, icon_path};
use chassis::project_drawer::ResourceKind;
use pushrod::image_data;
use std::path::Path;

/// The PNG files under a directory of `chassis/assets`, as paths relative to `chassis/assets`.
fn pngs(sub: &str) -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(sub);
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();

            name.ends_with(".png").then(|| {
                if sub.is_empty() {
                    name
                } else {
                    format!("{sub}/{name}")
                }
            })
        })
        .collect();

    names.sort();
    names
}

#[test]
fn every_asset_is_embedded() {
    let mut files = pngs("");

    files.extend(pngs("palette"));
    files.sort();

    let mut embedded: Vec<String> = ICONS.iter().map(|(name, _)| name.to_string()).collect();

    embedded.sort();
    assert_eq!(embedded, files);

    for (name, data) in ICONS {
        let on_disk = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join(name),
        );

        assert_eq!(on_disk.unwrap(), *data, "{name} matches its file");
        assert!(image_data::is_png(data), "{name} is a PNG");
    }
}

#[test]
fn icons_are_drawn_from_the_image_store() {
    assets::install();
    assert!(RUN_ICON.starts_with(PREFIX));
    assert!(image_data::get(RUN_ICON).is_some());

    for kind in ResourceKind::ALL {
        assert!(image_data::get(kind.icon()).is_some(), "{kind:?}");
    }

    assert_eq!(icon_path("button"), "chassis:assets/palette/button.png");
    assert!(image_data::get(&icon_path("button")).is_some());
    assert!(image_data::get(&PaletteEntry::of("pushrod.button").icon).is_some());
    assert!(image_data::get(&PaletteEntry::of("acme.gauge").icon).is_some());
    assert!(image_data::get(&assets::key("no-such-icon.png")).is_none());
}
