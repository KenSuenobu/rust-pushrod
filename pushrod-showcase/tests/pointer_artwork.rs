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

//! Golden images of Pushrod's pointer set at 1x and 2x.  The artwork is drawn by Pushrod with no
//! platform code, so it is the same on every system; these images pin it down.
//!
//! Set `PUSHROD_UPDATE_GOLDEN=1` to rewrite the goldens after changing the artwork on purpose.

use pushrod::pointer::{POINTER_SIZE, PointerShape, artwork};
use pushrod_showcase::golden::{self, Pixels};
use std::path::PathBuf;

/// The number of shapes in each row of the sheet.
const COLUMNS: u32 = 6;

/// Draws every shape on one light gray sheet, in the order of the mockup, with a gap around each.
///
/// # Arguments
///
/// * `scale` - The scale the artwork is drawn at.
///
/// # Returns
///
/// The sheet.
fn sheet(scale: f32) -> Pixels {
    let side = (POINTER_SIZE as f32 * scale) as u32;
    let gap = (4.0 * scale) as u32;
    let rows = (PointerShape::ALL.len() as u32).div_ceil(COLUMNS);
    let (w, h) = (COLUMNS * (side + gap) + gap, rows * (side + gap) + gap);
    let mut rgba: Vec<u8> = [200, 200, 200, 255]
        .iter()
        .copied()
        .cycle()
        .take((w * h * 4) as usize)
        .collect();

    for (i, shape) in PointerShape::ALL.into_iter().enumerate() {
        let art = artwork(shape, scale);
        let i = i as u32;
        let (left, top) = (
            gap + (i % COLUMNS) * (side + gap),
            gap + (i / COLUMNS) * (side + gap),
        );

        for y in 0..art.height {
            for x in 0..art.width {
                let pixel = art.pixel(x, y).unwrap();

                if pixel[3] == 255 {
                    let at = (((top + y) * w + left + x) * 4) as usize;

                    rgba[at..at + 4].copy_from_slice(&pixel);
                }
            }
        }
    }

    Pixels { w, h, rgba }
}

/// Compares a sheet with its golden, or rewrites the golden when asked.
fn check(name: &str, actual: &Pixels) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("{name}.png"));

    if std::env::var_os("PUSHROD_UPDATE_GOLDEN").is_some() {
        golden::save_png(actual, &path).unwrap();
        return;
    }

    let expected = golden::load_png(&path)
        .unwrap_or_else(|| panic!("{}: no golden; set PUSHROD_UPDATE_GOLDEN=1", path.display()));

    assert_eq!((actual.w, actual.h), (expected.w, expected.h), "{name}");
    // The artwork is exact: no pixel may differ.
    assert!(
        actual.rgba == expected.rgba,
        "{name} differs from its golden"
    );
}

#[test]
fn the_pointer_set_matches_its_golden_at_1x() {
    check("pointers-1x", &sheet(1.0));
}

#[test]
fn the_pointer_set_matches_its_golden_at_2x() {
    check("pointers-2x", &sheet(2.0));
}
