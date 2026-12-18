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

//! Follows the tutorial of the documentation's "Getting started with Chassis" page in the window
//! (issue #198), driven headless, and checks that it builds the Showcase's Button page: a change
//! to Chassis, to the Showcase's page, or to the tutorial's text that breaks it fails here.

use chassis::app;
use chassis::cli;
use chassis::project::open_project;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::properties::Property;
use pushrod::widget::WidgetId;
use pushrod_showcase::shell::{self, ShowcaseState};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;
use tempfile::TempDir;

#[path = "../examples/tutorial/mod.rs"]
mod tutorial;

use tutorial::{CANCEL_CODE, OK_CODE, PROJECT, Step, Tutorial, WIDGETS, application};

/// The documentation page the tutorial is on.
const PAGE: &str = include_str!("../../pushrod-docs/docs/chassis/getting-started.md");

/// Follows the whole tutorial.
fn follow(dir: &TempDir) -> Tutorial<HeadlessBackend> {
    let mut tutorial = Tutorial::new(dir.path(), HeadlessBackend::new(app::window_size()));

    for step in Step::ALL {
        tutorial
            .take(step)
            .unwrap_or_else(|error| panic!("{step:?}: {error}"));
    }

    tutorial
}

/// Returns each child of a widget, in order: whether it is a button or a label, and every
/// property.
fn children(cache: &WidgetCache, root: WidgetId) -> Vec<(bool, bool, Vec<Property>)> {
    cache
        .children_of(root)
        .iter()
        .map(|&id| {
            (
                cache.get_as::<Button>(id).is_some(),
                cache.get_as::<Text>(id).is_some(),
                cache.get(id).unwrap().properties(),
            )
        })
        .collect()
}

#[test]
fn the_tutorial_builds_the_showcases_button_page() {
    let dir = TempDir::new().unwrap();
    let root = follow(&dir).root();
    let (mut built, form) = application(&root).unwrap();

    let mut showcase: Engine<ShowcaseState> = Engine::new(app::window_size(), 30);
    let mut state = shell::build(&mut showcase, None);

    state.start_page = Some("Button".to_string());
    showcase.run_idle(&mut state);

    let page = state.page_root.expect("the Button page is shown");
    let expected = children(showcase.widgets(), page);

    assert_eq!(expected.len(), WIDGETS.len());
    assert_eq!(children(built.widgets(), form), expected);
}

#[test]
fn the_tutorials_handlers_are_saved_and_wired() {
    let dir = TempDir::new().unwrap();
    let root = follow(&dir).root();
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
    let code = read("src/forms/main_window.rs");

    for line in [OK_CODE, CANCEL_CODE] {
        assert!(code.contains(line), "{code}");
    }

    let wiring = read("src/generated/main_window_wiring.rs");

    for handler in ["on_ok_button_clicked", "on_cancel_button_clicked"] {
        assert!(wiring.contains(handler), "{wiring}");
    }

    let project = open_project(&root).unwrap();

    assert_eq!(cli::check(&project, &app::registry()), []);
}

#[test]
fn the_page_gives_the_tutorials_values() {
    for (number, widget) in WIDGETS.iter().enumerate() {
        let [x, y, width, height] = widget.bounds;
        let row = format!(
            "| {} | {} | `{}` | `{}` | {x} | {y} | {width} | {height} |",
            number + 1,
            widget.tool,
            widget.name,
            widget.text
        );

        assert!(PAGE.contains(&row), "the table has no row {row}");
    }

    for text in [PROJECT, OK_CODE, CANCEL_CODE] {
        assert!(PAGE.contains(text), "the page does not mention {text}");
    }
}
