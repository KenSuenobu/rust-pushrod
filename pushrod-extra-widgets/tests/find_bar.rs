// Find Bar Tests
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

//! Tests that drive a find bar bound to a text area through a headless engine, frame by frame,
//! the way `Engine::run` does.

use std::ops::Range;
use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EventCtx;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::properties::Property;
use pushrod::registry::{Properties, WidgetRegistry};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::find_bar::{
    FindBar, FindBarCallbacks, Replaced, SearchChanged, SearchQuery, Searchable,
};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::{TextArea, TextPosition};

/// The mockup's code, with four matches of `item`, three of them whole words.
const CODE: &str = "let total = items.len();\nfor item in item {\n    total += item.price;\n}";

/// What the bar reported.
#[derive(Debug, Default)]
struct Log {
    searches: Vec<SearchChanged>,
    replaced: Vec<Replaced>,
}

/// A 560 by 220 window: the text area at (10, 10), the bar at (10, 120).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    area: WidgetId,
    bar: WidgetId,
}

/// The parts' centers in the window.
const FIND: (i32, i32) = (150, 139);
const PREVIOUS: (i32, i32) = (243, 139);
const NEXT: (i32, i32) = (263, 139);
const MATCH_CASE: (i32, i32) = (350, 139);
const WHOLE_WORD: (i32, i32) = (410, 139);
const REGEX: (i32, i32) = (478, 139);
const CLOSE: (i32, i32) = (530, 139);
const REPLACEMENT: (i32, i32) = (150, 171);
const REPLACE: (i32, i32) = (269, 171);
const REPLACE_ALL: (i32, i32) = (355, 171);

impl Fixture {
    /// Adds a text area holding `text` and a bar bound to it, and draws them.
    fn new(text: &str, replace: bool) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(560, 220), 30);
        let area = engine.add_widget(TextArea::new().with_text(text).at(10, 10).size(540, 100));
        let bar = engine.add_widget(FindBar::attach(area).at(10, 120).with_replace(replace));

        engine.install_find_bars();
        engine.on_search_change(bar, |log: &mut Log, _, changed| log.searches.push(*changed));
        engine.on_replace(bar, |log: &mut Log, _, replaced| {
            log.replaced.push(*replaced)
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(560, 220)),
            log: Log::default(),
            area,
            bar,
        };

        fixture.frame();
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs two frames.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
        self.frame();
    }

    /// Clicks at a window position.
    fn click(&mut self, (x, y): (i32, i32)) {
        let position = point(x, y);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Types text where the focus is.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.into()));
    }

    /// Presses a key with modifiers.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::KeyUp { key, modifiers });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Clicks the find field and types a query.
    fn find(&mut self, query: &str) {
        self.click(FIND);
        self.type_text(query);
    }

    /// Returns a part of the bar.
    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.bar, name).unwrap()
    }

    /// Whether a part is shown.
    fn shown(&mut self, name: &str) -> bool {
        let part = self.part(name);

        !self.engine.widgets().get(part).unwrap().is_hidden()
    }

    /// What the count shows.
    fn count(&mut self) -> String {
        let part = self.part("count");

        self.engine
            .widgets()
            .get_as::<Text>(part)
            .unwrap()
            .get_text()
    }

    /// The text area.
    fn area(&mut self) -> &mut TextArea {
        let area = self.area;

        self.engine.widgets().get_as_mut::<TextArea>(area).unwrap()
    }

    /// Whether the bar is hidden.
    fn bar_hidden(&mut self) -> bool {
        let bar = self.bar;

        self.engine.widgets().get(bar).unwrap().is_hidden()
    }
}

/// Returns the modifier the platform's shortcuts use: Cmd on macOS, Ctrl elsewhere.
///
/// # Returns
///
/// The modifier to hold with a key.
fn command() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::GUI
    } else {
        Modifiers::CTRL
    }
}

#[test]
fn typing_counts_the_matches_and_selects_the_first() {
    let mut f = Fixture::new(CODE, false);

    assert_eq!(f.count(), "");

    f.find("item");

    assert_eq!(f.count(), "1 of 4");
    assert_eq!(f.area().selected_text(), "item");
    assert_eq!(f.area().caret(), TextPosition::new(0, 16));
    assert_eq!(f.log.searches.last().unwrap().matches, 4);
    assert_eq!(f.log.searches.last().unwrap().id, f.bar);
}

#[test]
fn return_and_next_go_forward_and_wrap_round() {
    let mut f = Fixture::new(CODE, false);

    f.find("item");
    f.key(Key::Return);
    assert_eq!(f.count(), "2 of 4");
    assert_eq!(f.area().caret(), TextPosition::new(1, 8));

    f.click(NEXT);
    f.click(NEXT);
    assert_eq!(f.count(), "4 of 4");
    assert_eq!(f.area().caret(), TextPosition::new(2, 17));

    f.key(Key::Return);
    assert_eq!(f.count(), "1 of 4");
}

#[test]
fn shift_return_and_previous_go_back_and_wrap_round() {
    let mut f = Fixture::new(CODE, false);

    f.find("item");
    f.key_with(Key::Return, Modifiers::SHIFT);
    assert_eq!(f.count(), "4 of 4");

    f.click(PREVIOUS);
    assert_eq!(f.count(), "3 of 4");
    assert_eq!(f.area().selected_text(), "item");
    assert_eq!(f.area().caret(), TextPosition::new(1, 16));
}

#[test]
fn a_query_with_no_match_says_so() {
    let mut f = Fixture::new(CODE, false);

    f.find("missing");

    assert_eq!(f.count(), "No matches");
    assert_eq!(f.log.searches.last().unwrap().matches, 0);
}

#[test]
fn whole_word_leaves_out_matches_inside_words() {
    let mut f = Fixture::new(CODE, false);

    f.find("item");
    f.click(WHOLE_WORD);

    assert_eq!(f.count(), "1 of 3");
    assert_eq!(f.log.searches.last().unwrap().matches, 3);
}

#[test]
fn match_case_keeps_only_the_exact_case() {
    let mut f = Fixture::new("Item item ITEM", false);

    f.find("item");
    assert_eq!(f.count(), "1 of 3");

    f.click(MATCH_CASE);
    assert_eq!(f.count(), "1 of 1");
    assert_eq!(f.area().caret(), TextPosition::new(0, 9));
}

#[test]
fn the_regular_expression_option_reads_a_pattern_and_reports_a_bad_one() {
    let mut f = Fixture::new(CODE, false);

    f.find("tot[a-z]+");
    assert_eq!(f.count(), "No matches");

    f.click(REGEX);
    assert_eq!(f.count(), "1 of 2");
    assert_eq!(f.area().selected_text(), "total");

    f.click(FIND);
    f.type_text("(");
    assert_eq!(f.count(), "Invalid pattern");
}

#[test]
fn the_replace_row_shows_only_when_asked() {
    let mut f = Fixture::new(CODE, false);

    for name in ["replace_label", "replacement", "replace", "replace_all"] {
        assert!(!f.shown(name), "{name} is hidden");
    }

    let bar = f.bar;

    assert_eq!(f.engine.widgets().get(bar).unwrap().get_size().h, 38);

    let mut f = Fixture::new(CODE, true);

    for name in ["replace_label", "replacement", "replace", "replace_all"] {
        assert!(f.shown(name), "{name} is shown");
    }

    assert_eq!(f.engine.widgets().get(bar).unwrap().get_size().h, 70);
}

#[test]
fn replace_changes_the_current_match_and_selects_the_next() {
    let mut f = Fixture::new(CODE, true);

    f.find("item");
    f.click(WHOLE_WORD);
    f.click(REPLACEMENT);
    f.type_text("entry");
    f.click(REPLACE);

    assert_eq!(
        f.area().text(),
        "let total = items.len();\nfor entry in item {\n    total += item.price;\n}"
    );
    assert_eq!(f.count(), "1 of 2");
    assert_eq!(f.area().caret(), TextPosition::new(1, 17));
    assert_eq!(
        f.log.replaced,
        vec![Replaced {
            id: f.bar,
            count: 1
        }]
    );
}

#[test]
fn replace_all_changes_every_match_at_once() {
    let mut f = Fixture::new(CODE, true);

    f.find("item");
    f.click(WHOLE_WORD);
    f.click(REPLACEMENT);
    f.type_text("entry");
    f.click(REPLACE_ALL);

    assert_eq!(
        f.area().text(),
        "let total = items.len();\nfor entry in entry {\n    total += entry.price;\n}"
    );
    assert_eq!(f.count(), "No matches");
    assert_eq!(
        f.log.replaced,
        vec![Replaced {
            id: f.bar,
            count: 3
        }]
    );
}

#[test]
fn an_empty_replacement_deletes_the_match() {
    let mut f = Fixture::new("a-b-c", true);

    f.find("-");
    f.click(REPLACE_ALL);

    assert_eq!(f.area().text(), "abc");
    assert_eq!(f.log.replaced.last().unwrap().count, 2);

    let mut f = Fixture::new("a-b-c", true);

    f.find("-");
    f.click(REPLACE);

    assert_eq!(f.area().text(), "ab-c");
    assert_eq!(f.count(), "1 of 1");
}

#[test]
fn a_read_only_area_is_found_in_but_not_changed() {
    let mut f = Fixture::new(CODE, true);

    f.area().set_read_only(true);
    f.find("item");
    f.click(REPLACE_ALL);

    assert_eq!(f.area().text(), CODE);
    assert_eq!(f.count(), "1 of 4");
    assert!(f.log.replaced.is_empty());

    f.click(REPLACE);

    assert_eq!(f.area().text(), CODE);
    assert_eq!(f.count(), "1 of 4");
    assert!(f.log.replaced.is_empty());
}

#[test]
fn escape_and_close_hide_the_bar_and_return_the_focus() {
    let mut f = Fixture::new(CODE, false);

    f.find("item");
    f.key(Key::Escape);
    assert!(f.bar_hidden());
    assert_eq!(f.engine.widgets().focused(), Some(f.area));

    f.key_with(Key::Char('f'), command());
    assert!(!f.bar_hidden());

    let find = f.part("find");

    assert_eq!(f.engine.widgets().focused(), Some(find));

    f.click(CLOSE);
    assert!(f.bar_hidden());
    assert_eq!(f.engine.widgets().focused(), Some(f.area));
}

#[test]
fn the_find_and_replace_shortcuts_open_the_bar_bound_to_the_focused_widget() {
    let mut f = Fixture::new(CODE, false);
    let bar = f.bar;
    let area = f.area;

    f.engine.widgets().get_mut(bar).unwrap().set_hidden(true);
    f.engine.widgets().set_focus(area);
    f.frame();

    // Cmd+H hides the application on macOS, so the replace row has another shortcut there.
    if cfg!(target_os = "macos") {
        f.key_with(Key::Char('f'), Modifiers::GUI | Modifiers::ALT);
    } else {
        f.key_with(Key::Char('h'), Modifiers::CTRL);
    }
    assert!(!f.bar_hidden());
    assert!(f.shown("replacement"));

    let find = f.part("find");

    assert_eq!(f.engine.widgets().focused(), Some(find));

    f.key(Key::Escape);
    f.key_with(Key::Char('f'), command());
    assert!(!f.shown("replacement"));
}

#[test]
fn reopening_counts_again_after_the_text_changed() {
    let mut f = Fixture::new(CODE, false);

    f.find("item");
    f.key(Key::Escape);
    f.area().set_text("item item");
    f.key_with(Key::Char('f'), command());

    assert_eq!(f.count(), "1 of 2");
}

#[test]
fn registered_as_extra_find_bar_with_target_and_replace() {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    pushrod_extra_widgets::register(&mut registry);

    let properties = Properties::new()
        .with_int("target", 4)
        .with_bool("replace", true);
    let made = registry.create("extra.find_bar", &properties).unwrap();

    assert_eq!(
        registry.default_event("extra.find_bar").map(|e| e.name),
        Some("SearchChanged")
    );
    assert!(made.properties().contains(&Property::int("target", 4)));
    assert!(made.properties().contains(&Property::bool("replace", true)));
    assert_eq!(made.get_size().h, 70);
}

/// A widget of the application's own that searches a list of names.
#[derive(Debug, Default)]
struct Names {
    names: Vec<String>,
    selected: Option<Range<usize>>,
}

impl Searchable for Names {
    fn search_text(&self) -> String {
        self.names.join("\n")
    }

    fn select_match(&mut self, range: Range<usize>) {
        self.selected = Some(range);
    }

    fn replace_match(&mut self, range: Range<usize>, with: &str, _ctx: &mut EventCtx) -> bool {
        let mut text = self.search_text();

        text.replace_range(range, with);
        self.names = text.split('\n').map(str::to_string).collect();
        true
    }
}

#[test]
fn the_trait_s_defaults_find_and_replace_through_the_required_methods() {
    let mut names = Names {
        names: vec!["Ada".into(), "Grace".into(), "Alan".into()],
        selected: None,
    };
    let query = SearchQuery::new("a");
    let matches = names.find_all(&query);

    assert_eq!(matches.len(), 5);

    names.select_match(matches[1].clone());
    assert_eq!(names.selected, Some(2..3));

    let mut ctx = EventCtx::default();
    let count = names.replace_all(&matches, "o", &mut ctx);

    assert_eq!(count, 5);
    assert_eq!(names.names, vec!["odo", "Groce", "olon"]);
}
