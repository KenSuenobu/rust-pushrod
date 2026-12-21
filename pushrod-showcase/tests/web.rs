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

//! The experimental browser build (issue #629): the notes pages show in the browser, and the
//! script that writes to the browser's clipboard.  Run the shell tests with the notes on with
//! `cargo test -p pushrod-showcase --features web --test web`.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_showcase::pages;
use pushrod_showcase::registry::Registry;
use pushrod_showcase::shell::{self, ShowcaseState};
use pushrod_showcase::web;

/// A window tall enough to show every page button without scrolling the list.
const TALL_H: u32 = 1700;

/// The pages that show a browser note, with the note each shows.
const NOTED: [(&str, &str); 6] = [
    ("File Chooser", web::FILES),
    ("Dialogs and Alerts", web::WINDOWS),
    ("Text Field", web::CLIPBOARD),
    ("Text Area", web::CLIPBOARD),
    ("System Preferences", web::PREFERENCES),
    ("Split View", web::REMEMBERED),
];

/// Returns every page.
fn registry() -> Registry {
    let mut registry = Registry::new();

    pages::register_all(&mut registry);
    registry
}

/// Builds the shell headlessly and runs the first idle pass.
fn start() -> (Engine<ShowcaseState>, ShowcaseState) {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(900, TALL_H), 30);
    let mut state = shell::build(&mut engine, None);

    engine.run_idle(&mut state);
    settle(&mut engine);
    (engine, state)
}

/// Draws frames until the layout settles, so widgets have their places.
fn settle(engine: &mut Engine<ShowcaseState>) {
    let mut backend = HeadlessBackend::new(size(900, TALL_H));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }
}

#[test]
fn js_string_escapes_what_would_end_or_break_the_literal() {
    assert_eq!(web::js_string("plain"), "\"plain\"");
    assert_eq!(web::js_string("say \"hi\""), "\"say \\\"hi\\\"\"");
    assert_eq!(web::js_string("a\\b"), "\"a\\\\b\"");
    assert_eq!(web::js_string("one\ntwo\r\tend"), "\"one\\ntwo\\r\\tend\"");
    assert_eq!(web::js_string("</script>"), "\"\\u003c/script>\"");
    assert_eq!(web::js_string("\u{2028}\u{2029}"), "\"\\u2028\\u2029\"");
    assert_eq!(
        web::js_string("nul\0bell\u{7}"),
        "\"nul\\u0000bell\\u0007\""
    );
    assert_eq!(web::js_string("Grüße ✓"), "\"Grüße ✓\"");
}

#[test]
fn js_string_never_holds_a_raw_control_character() {
    let every_control: String = (0u32..0x20)
        .chain(0x7f..0xa0)
        .filter_map(char::from_u32)
        .collect();
    let literal = web::js_string(&every_control);

    assert!(!literal.chars().any(char::is_control), "{literal}");
}

#[test]
fn clipboard_script_writes_the_escaped_text_and_ignores_a_refusal() {
    let script = web::clipboard_script("fn build() {\n}");

    assert!(script.contains("navigator.clipboard.writeText(\"fn build() {\\n}\")"));
    assert!(script.starts_with("if (navigator.clipboard && navigator.clipboard.writeText)"));
    assert!(script.contains(".catch(function () {})"));
}

#[test]
fn copying_outside_a_browser_does_nothing() {
    web::copy_to_browser_clipboard("anything at all");
}

#[test]
fn every_difference_is_shown_on_a_page() {
    let registry = registry();

    assert_eq!(web::DIFFERENCES.len(), 5);

    for (topic, note) in web::DIFFERENCES {
        assert!(note.starts_with("In the browser: "), "{topic}");
        assert!(
            (0..registry.len()).any(|i| registry.get(i).unwrap().browser_note() == Some(note)),
            "no page shows the {topic} note"
        );
    }
}

#[test]
fn only_the_pages_that_differ_have_a_note() {
    let registry = registry();

    for index in 0..registry.len() {
        let page = registry.get(index).unwrap();
        let expected = NOTED
            .iter()
            .find(|(name, _)| *name == page.name())
            .map(|(_, note)| *note);

        assert_eq!(page.browser_note(), expected, "{}", page.name());
    }
}

#[test]
fn a_note_shows_only_in_the_browser_build() {
    let registry = registry();
    let index = registry.find("File Chooser").unwrap();
    let page = registry.get(index).unwrap();

    assert_eq!(web::BROWSER, cfg!(feature = "web"));
    assert_eq!(web::note_for(page), web::BROWSER.then_some(web::FILES));

    let button = registry.get(registry.find("Button").unwrap()).unwrap();

    assert_eq!(web::note_for(button), None);
}

#[test]
fn the_shell_has_a_note_line_only_in_the_browser_build() {
    let (_engine, state) = start();

    assert_eq!(state.shell.browser_note.is_some(), web::BROWSER);
}

/// The shell with the `web` feature: the note line under the description.
#[cfg(feature = "web")]
mod browser {
    use super::{NOTED, settle, start};
    use pushrod::engine::Engine;
    use pushrod::geometry::{Point, point};
    use pushrod::input::{InputEvent, MouseButton};
    use pushrod::widget::WidgetId;
    use pushrod_showcase::shell::ShowcaseState;
    use pushrod_widgets::text::Text;

    /// Returns the center of a widget, in window coordinates.
    fn center(engine: &mut Engine<ShowcaseState>, id: WidgetId) -> Point {
        let origin = engine.widgets().absolute_origin(id);
        let extent = engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// Opens a page by clicking its button in the list.
    fn open(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, name: &str) {
        let (button, _) = state
            .buttons
            .iter()
            .copied()
            .find(|(_, index)| state.registry.get(*index).unwrap().name() == name)
            .unwrap_or_else(|| panic!("no page named {name}"));
        let position = center(engine, button);

        for event in [
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            engine.dispatch(event, state);
        }

        settle(engine);
    }

    #[test]
    fn the_note_line_follows_the_selected_page() {
        let (mut engine, mut state) = start();
        let note = state.shell.browser_note.unwrap();
        let line = |engine: &mut Engine<ShowcaseState>| {
            let text = engine.widgets().get_as::<Text>(note).unwrap().get_text();
            let hidden = engine.widgets().get(note).unwrap().is_hidden();

            (text, hidden)
        };

        for (name, expected) in NOTED {
            open(&mut engine, &mut state, name);
            assert_eq!(line(&mut engine), (expected.to_string(), false), "{name}");
        }

        open(&mut engine, &mut state, "Button");
        assert_eq!(line(&mut engine), (String::new(), true));
    }
}
