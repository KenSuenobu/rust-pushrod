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

//! The golden-image tour: every page of the Chassis Showcase, left to right and right to left,
//! compared with the golden image of the same page of the hand-written Showcase
//! (`pushrod-showcase/tests/golden`).  The two applications share one set of goldens, so a page
//! that drifts from its hand-written twin fails here.
//!
//! Differences are written to `$PUSHROD_GOLDEN_DIFF_DIR` (`target/golden-diff` by default) as
//! `chassis-<page>.actual.png`, `.expected.png`, and `.diff.png`.  Set `CHASSIS_SHOWCASE_PAGE`
//! to a page's name to render only that page.
//!
//! Like the hand-written tour, it runs only where `PUSHROD_GOLDEN=1` is set (the `golden` CI
//! job), because it needs SDL's video subsystem.

use chassis_showcase::app::{WINDOW_H, WINDOW_W};
use chassis_showcase::pages::PAGES;
use chassis_showcase::tour::{prepare_sdl, render_page};
use pushrod::geometry::size;
use pushrod_showcase::golden;
use pushrod_showcase::tour::{DIRECTIONS, diff_dir, golden_dir, golden_stem};

/// Makes the next resource set the application loads the one the hand-written tour had at the
/// same render.
///
/// The "Strings and Images by ID" page prints its image's key, such as `resource:148/image/1`.
/// The number counts the resource sets the process has loaded so far.  The hand-written tour
/// loads two sets per render and this one loads one, so by that page the numbers differ by a
/// digit, and the line no longer fits its golden when it is laid out from the right.  Loading
/// spare sets here keeps the two tours in step.
///
/// # Arguments
///
/// * `render` - The render's number in the hand-written tour: twice the page's index, plus one
///   for the right-to-left render.
fn match_resource_set_number(render: usize) {
    // The hand-written tour's first render showed set 4.
    let wanted = 4 + 2 * render as u64;

    loop {
        let spare = pushrod_showcase::resources::load();
        let number = spare
            .image(pushrod_showcase::resources::LOGO)
            .and_then(|image| {
                image
                    .key()
                    .strip_prefix("resource:")?
                    .split('/')
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
            .expect("an image key names its resource set");

        if number + 1 >= wanted {
            break;
        }
    }
}

#[test]
fn every_page_matches_the_hand_written_showcase() {
    if std::env::var_os("PUSHROD_GOLDEN").is_none() {
        eprintln!(
            "skipped: set PUSHROD_GOLDEN=1 to render every page and compare with the goldens"
        );

        return;
    }

    prepare_sdl();

    let only = std::env::var("CHASSIS_SHOWCASE_PAGE").ok();
    let scratch =
        std::env::temp_dir().join(format!("chassis-showcase-tour-{}", std::process::id()));
    let mut failures = Vec::new();

    for (index, page) in PAGES.iter().enumerate() {
        if only.as_deref().is_some_and(|name| name != page.name) {
            continue;
        }

        for (turn, (direction, suffix)) in DIRECTIONS.into_iter().enumerate() {
            match_resource_set_number(2 * index + turn);

            let stem = golden_stem(page.name, suffix);
            let path = scratch.join(format!("{stem}.png"));

            render_page(page.name, direction, size(WINDOW_W, WINDOW_H), &path)
                .unwrap_or_else(|error| panic!("{}: {error}", page.name));

            let actual = golden::load_png(&path).expect("the render can be read");
            let expected = golden::load_png(&golden_dir().join(format!("{stem}.png")))
                .unwrap_or_else(|| panic!("{stem}: the hand-written Showcase has no golden"));
            let result = golden::compare(&actual, &expected);

            if !result.matches {
                golden::write_diffs(
                    &diff_dir(),
                    &format!("chassis-{stem}"),
                    &actual,
                    Some(&expected),
                )
                .expect("the diff images can be written");
                failures.push(format!("{stem}: {} pixels differ", result.bad));
            }
        }
    }

    let _ = std::fs::remove_dir_all(&scratch);

    assert!(
        failures.is_empty(),
        "pages differ from the hand-written Showcase (diffs in {}):\n{}",
        diff_dir().display(),
        failures.join("\n")
    );
}
