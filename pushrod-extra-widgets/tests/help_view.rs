// Help View Tests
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

//! Tests that drive a help view through a headless engine, frame by frame, the way
//! `Engine::run` does: a guide renders its headings, lists, code, table, and image; clicking an
//! internal link opens its page and Back and Forward step through the history; a contents entry
//! scrolls to its heading; and typing in the find field marks the matches.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::help_view::{HelpView, HelpViewCallbacks};
use pushrod_extra_widgets::rich_text_view::RichTextViewCallbacks;

/// Where the view is in the window.
const AT: Point = Point { x: 10, y: 10 };

/// The guide, as in the mockup.
const GUIDE: &str = "# Getting started

Welcome to Sketchpad. This guide covers the basics; see [Keyboard shortcuts](shortcuts) for every key.

## Drawing a shape

1. Choose a tool from the palette.
2. Drag on the canvas.
3. Press Escape to stop.

![The tool palette](help-test-palette.png)

## Saving your work

Save often: Sketchpad keeps nothing on its own.

| Command | Keys | What it writes |
|---|---|---|
| Save | Ctrl+S | The open drawing |
| Save All | Ctrl+Shift+S | Every open drawing |

```
sketchpad --open drawing.sketch
```

## Getting help

Press F1 anywhere, or visit [the website](https://example.com/help).
";

/// The shortcuts page.
const SHORTCUTS: &str = "# Keyboard shortcuts

## Drawing

| Keys | What it does |
|---|---|
| Escape | Stops drawing |

## Files

Back to [Getting started](index#saving-your-work).
";

/// What the callbacks reported.
#[derive(Default)]
struct Log {
    /// From `on_help_page_open`: the page and anchor.
    opened: Vec<(String, Option<String>)>,
    /// From `on_link_activate`: the URL.
    links: Vec<String>,
}

/// A window holding a help view at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    view: WidgetId,
}

impl Fixture {
    /// Builds the window around the guide and the shortcuts, and draws it.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(600, 362), 30);
        let view = engine.add_widget(
            HelpView::new()
                .page("index", GUIDE)
                .page("shortcuts", SHORTCUTS)
                .open_links(false)
                .at(AT.x, AT.y)
                .size(580, 342),
        );

        engine.on_help_page_open(view, |log: &mut Log, _ui, _id, page, anchor| {
            log.opened
                .push((page.to_string(), anchor.map(str::to_string)));
        });
        engine.on_link_activate(view, |log: &mut Log, _ui, _id, url| {
            log.links.push(url.to_string());
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(600, 362)),
            log: Log::default(),
            view,
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Returns the view.
    fn view(&mut self) -> &mut HelpView {
        self.engine
            .widgets()
            .get_as_mut::<HelpView>(self.view)
            .unwrap()
    }

    /// Sends one input event and draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Clicks a point, in window coordinates.
    fn click(&mut self, at: Point) {
        self.send(InputEvent::MouseMove { position: at });

        for down in [true, false] {
            let (position, button, clicks) = (at, MouseButton::Left, 1);

            self.send(if down {
                InputEvent::MouseDown {
                    position,
                    button,
                    clicks,
                }
            } else {
                InputEvent::MouseUp {
                    position,
                    button,
                    clicks,
                }
            });
        }
    }

    /// Clicks the middle of a part.
    fn click_part(&mut self, name: &str) {
        let part = self.view().part_list().get(name).unwrap();
        let origin = self.engine.widgets().absolute_origin(part);
        let size = self.engine.widgets().get(part).unwrap().get_size();

        self.click(point(
            origin.x + size.w as i32 / 2,
            origin.y + size.h as i32 / 2,
        ));
    }

    /// Returns a point, in window coordinates, on the link with a destination.
    fn link(&mut self, url: &str) -> Point {
        for y in (0..342).step_by(3) {
            for x in (151..564).step_by(3) {
                if self.view().link_at(point(x, y)).as_deref() == Some(url) {
                    return point(AT.x + x + 1, AT.y + y + 1);
                }
            }
        }

        panic!("no link to {url}");
    }

    /// Presses a key with modifier keys held.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }
}

#[test]
fn a_guide_renders_headings_lists_code_tables_and_images() {
    let mut fixture = Fixture::new();
    let view = fixture.view();
    let text = view.text();

    assert_eq!(view.title(), "Getting started");
    assert!(text.starts_with("Getting started\nWelcome to Sketchpad."));
    assert!(text.contains("Choose a tool from the palette.\nDrag on the canvas."));
    assert!(text.contains("Command\tKeys\tWhat it writes\nSave\tCtrl+S\tThe open drawing"));
    assert!(text.contains("sketchpad --open drawing.sketch"));

    let titles: Vec<_> = view.contents().iter().map(|e| e.title.as_str()).collect();

    assert_eq!(
        titles,
        [
            "Getting started",
            "Drawing a shape",
            "Saving your work",
            "Getting help"
        ]
    );
    assert_eq!(view.current_entry(), Some(0));
    assert!(view.max_scroll() > 0);
}

#[test]
fn an_internal_link_opens_its_page_and_back_and_forward_return() {
    let mut fixture = Fixture::new();
    let link = fixture.link("shortcuts");

    fixture.click(link);
    assert_eq!(fixture.view().current_page(), Some("shortcuts"));
    assert_eq!(fixture.view().title(), "Keyboard shortcuts");
    assert_eq!(fixture.log.opened, [("shortcuts".to_string(), None)]);

    // Back is enabled, Forward is not.
    let back = fixture.view().part_list().get("back").unwrap();
    let forward = fixture.view().part_list().get("forward").unwrap();

    assert!(fixture.engine.widgets().get(back).unwrap().is_enabled());
    assert!(!fixture.engine.widgets().get(forward).unwrap().is_enabled());

    fixture.click_part("back");
    assert_eq!(fixture.view().current_page(), Some("index"));
    assert!(fixture.view().can_go_forward());

    fixture.click_part("forward");
    assert_eq!(fixture.view().current_page(), Some("shortcuts"));

    // A link to a heading of another page scrolls to it.
    let link = fixture.link("index#saving-your-work");

    fixture.click(link);
    assert_eq!(fixture.view().current_page(), Some("index"));
    assert_eq!(fixture.view().current_entry(), Some(2));
    assert!(fixture.view().scroll_offset() > 0);

    // Alt+Left goes back.
    fixture.key(Key::Left, Modifiers::ALT);
    assert_eq!(fixture.view().current_page(), Some("shortcuts"));

    let pages: Vec<_> = fixture.log.opened.iter().map(|o| o.0.as_str()).collect();

    assert_eq!(
        pages,
        ["shortcuts", "index", "shortcuts", "index", "shortcuts"]
    );
    assert_eq!(fixture.log.opened[3].1.as_deref(), Some("saving-your-work"));
}

#[test]
fn a_contents_entry_scrolls_to_its_heading() {
    let mut fixture = Fixture::new();

    // The third entry, "Saving your work".
    fixture.click(point(AT.x + 60, AT.y + 32 + 26 + 2 * 20 + 8));

    assert_eq!(fixture.view().current_entry(), Some(2));
    assert!(fixture.view().scroll_offset() > 0);
    // The contents do not open pages.
    assert!(fixture.log.opened.is_empty());
}

#[test]
fn find_marks_the_matches_and_return_goes_to_the_next() {
    let mut fixture = Fixture::new();

    fixture.click_part("find");
    fixture.send(InputEvent::Text("save".to_string()));

    assert_eq!(fixture.view().find_text(), "save");
    // "Save often", "Save", and "Save All".
    assert_eq!(fixture.view().match_count(), 3);
    assert_eq!(fixture.view().current_match(), Some(0));

    fixture.key(Key::Return, Modifiers::empty());
    assert_eq!(fixture.view().current_match(), Some(1));

    fixture.key(Key::Return, Modifiers::SHIFT);
    assert_eq!(fixture.view().current_match(), Some(0));

    fixture.key(Key::Escape, Modifiers::empty());
    assert_eq!(fixture.view().find_text(), "");
    assert_eq!(fixture.view().match_count(), 0);
}

#[test]
fn an_external_link_posts_link_activated() {
    let mut fixture = Fixture::new();

    fixture.view().scroll_to(10_000);
    fixture.frame();

    let link = fixture.link("https://example.com/help");

    fixture.click(link);
    assert_eq!(fixture.log.links, ["https://example.com/help"]);
    assert_eq!(fixture.view().current_page(), Some("index"));
    assert!(fixture.log.opened.is_empty());
}

#[test]
fn an_image_from_image_data_takes_its_size() {
    // A 1 by 1 PNG, registered under the key the guide names.
    const PIXEL: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x80, 0x00, 0x00, 0x00, 0x28, 0x08, 0x02, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00,
    ];

    pushrod::image_data::insert("help-test-palette.png", PIXEL);

    let mut view = HelpView::new().page("index", GUIDE).size(580, 342);
    let before = view.content_height();

    view.add_page(
        "index",
        &GUIDE.replace("help-test-palette.png", "missing.png"),
    );

    // The registered image is 40 pixels tall; the missing one is a box of one line.
    assert!(before > view.content_height(), "{before}");
}
