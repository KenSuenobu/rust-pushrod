// Rich Text View Tests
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

//! Tests that drive a rich text view through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which lays the text out with the
//! painter and arranges the scroll bar), and the queued events reach the callbacks.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::pointer::PointerShape;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::rich_text_view::{
    CODE_FILL, PADDING, RichTextView, RichTextViewCallbacks,
};
use pushrod_widgets::link_label::LINK_COLOR;

/// The window's width and height.
const WINDOW: (u32, u32) = (440, 260);

/// Where the view is in the window.
const AT: Point = Point { x: 10, y: 10 };

/// The mockup's release notes.
const NOTES: &str = "# Release notes\n\n\
                     Version 1.2 adds **wrapped labels** and fixes:\n\n\
                     - Text no longer overflows buttons\n\
                     - Faster list scrolling\n\n\
                     ```\n[dependencies]\npushrod = \"1.2\"\n```\n\n\
                     See the [upgrade guide](https://example.com/upgrade) for details.";

/// The application's state: the links it was told about, and whether it cancels opening them.
#[derive(Default)]
struct State {
    /// The URLs of the activated links, in order.
    links: Vec<String>,
    /// Whether the callback keeps the browser from opening.
    cancel: bool,
}

/// A window holding a rich text view at (10, 10).
struct Fixture {
    engine: Engine<State>,
    backend: HeadlessBackend,
    state: State,
    view: WidgetId,
}

impl Fixture {
    /// Builds the window with a view of Markdown, and draws it.
    ///
    /// # Arguments
    ///
    /// * `markdown` - The document.
    /// * `height` - The view's height.
    fn new(markdown: &str, height: u32) -> Self {
        let mut engine: Engine<State> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let view = engine.add_widget(
            RichTextView::markdown(markdown)
                .at(AT.x, AT.y)
                .size(420, height),
        );

        engine.on_link_activate(view, |state: &mut State, ui, _id, url| {
            state.links.push(url.to_string());

            if state.cancel {
                ui.cancel_open_url();
            }
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            state: State::default(),
            view,
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Returns the view.
    fn view(&mut self) -> &mut RichTextView {
        self.engine
            .widgets()
            .get_as_mut::<RichTextView>(self.view)
            .unwrap()
    }

    /// Finds where a piece of the view's text is drawn.
    ///
    /// # Arguments
    ///
    /// * `text` - The drawn text to look for.
    ///
    /// # Returns
    ///
    /// The middle of its first character, in window coordinates.
    fn find(&mut self, text: &str) -> Point {
        let mut painter = RecordingPainter::default();

        self.view().paint(&mut painter);

        painter
            .calls
            .iter()
            .find_map(|call| match call {
                PaintCall::Text(bounds, msg, _) if msg.starts_with(text) => Some(point(
                    AT.x + bounds.x + 3,
                    AT.y + bounds.y + bounds.h as i32 / 2,
                )),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{text:?} is not drawn"))
    }

    /// Presses the left button at one position and releases it at another.
    ///
    /// # Arguments
    ///
    /// * `from` - Where the button goes down, in window coordinates.
    /// * `to` - Where it goes up.
    /// * `shift` - Whether Shift is held.
    fn drag(&mut self, from: Point, to: Point, shift: bool) {
        if shift {
            self.engine.dispatch(
                InputEvent::ModifiersChanged(Modifiers::SHIFT),
                &mut self.state,
            );
        }

        self.engine
            .dispatch(InputEvent::MouseMove { position: from }, &mut self.state);
        self.engine.dispatch(
            InputEvent::MouseDown {
                position: from,
                button: MouseButton::Left,
                clicks: 1,
            },
            &mut self.state,
        );
        self.engine
            .dispatch(InputEvent::MouseMove { position: to }, &mut self.state);
        self.engine.dispatch(
            InputEvent::MouseUp {
                position: to,
                button: MouseButton::Left,
                clicks: 1,
            },
            &mut self.state,
        );

        if shift {
            self.engine.dispatch(
                InputEvent::ModifiersChanged(Modifiers::empty()),
                &mut self.state,
            );
        }

        self.frame();
    }

    /// Clicks the left button.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, in window coordinates.
    fn click(&mut self, at: Point) {
        self.drag(at, at, false);
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut self.state,
        );
        self.frame();
    }

    /// Gives the view the keyboard focus.
    fn focus(&mut self) {
        assert!(self.engine.widgets().set_focus(self.view));
        self.frame();
    }
}

#[test]
fn every_kind_of_block_is_drawn() {
    let mut fixture = Fixture::new(NOTES, 240);
    let mut painter = RecordingPainter::default();

    fixture.view().paint(&mut painter);

    let texts = painter
        .calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, msg, _) => Some(msg.as_str()),
            _ => None,
        })
        .collect::<String>();

    assert!(texts.contains("Release notes"));
    assert!(texts.contains("wrapped labels"));
    assert!(texts.contains("•"));
    assert!(texts.contains("Text no longer"));
    assert!(texts.contains("[dependencies]"));
    assert!(texts.contains("upgrade guide"));

    let code_box = painter
        .calls
        .iter()
        .any(|call| matches!(call, PaintCall::FillRect(_, color) if *color == CODE_FILL));
    let underline = painter
        .calls
        .iter()
        .any(|call| matches!(call, PaintCall::Line(_, _, color) if *color == LINK_COLOR));

    assert!(code_box, "the code block is shaded");
    assert!(underline, "the link is underlined");
}

#[test]
fn text_wraps_to_a_narrow_view() {
    let mut fixture = Fixture::new(NOTES, 240);
    let wide = fixture.view().content_height();

    fixture.view().set_size(size(160, 240));
    fixture.frame();

    assert!(fixture.view().content_height() > wide);
}

#[test]
fn clicking_a_link_posts_it_and_opens_it_in_the_browser() {
    let mut fixture = Fixture::new(NOTES, 240);
    let link = fixture.find("upgrade");

    assert_eq!(
        fixture.view().link_at(point(link.x - AT.x, link.y - AT.y)),
        Some("https://example.com/upgrade".to_string())
    );

    fixture.click(link);

    assert_eq!(fixture.state.links, ["https://example.com/upgrade"]);
    assert_eq!(
        fixture.engine.widgets().take_open_url().as_deref(),
        Some("https://example.com/upgrade")
    );
    assert_eq!(fixture.view().selection(), None);
}

#[test]
fn the_callback_can_keep_the_browser_closed() {
    let mut fixture = Fixture::new(NOTES, 240);
    let link = fixture.find("upgrade");

    fixture.state.cancel = true;
    fixture.click(link);

    assert_eq!(fixture.state.links.len(), 1);
    assert_eq!(fixture.engine.widgets().take_open_url(), None);
}

#[test]
fn a_view_that_does_not_open_links_only_posts_them() {
    let mut fixture = Fixture::new(NOTES, 240);
    let link = fixture.find("upgrade");

    fixture.view().set_open_links(false);
    fixture.click(link);

    assert_eq!(fixture.state.links.len(), 1);
    assert_eq!(fixture.engine.widgets().take_open_url(), None);
}

#[test]
fn clicking_plain_text_activates_nothing() {
    let mut fixture = Fixture::new(NOTES, 240);
    let plain = fixture.find("Version");

    fixture.click(plain);

    assert!(fixture.state.links.is_empty());
    assert_eq!(fixture.view().selection(), None);
}

#[test]
fn dragging_selects_text_and_ctrl_c_copies_it() {
    let mut fixture = Fixture::new(NOTES, 240);
    let from = fixture.find("Release");
    let to = fixture.find("Version");

    fixture.drag(from, point(to.x + 5, to.y), false);

    let selected = fixture.view().selected_text().unwrap();

    assert!(selected.starts_with("Release notes\nV"), "{selected:?}");

    fixture.focus();
    fixture.key(Key::Char('a'), Modifiers::CTRL);
    fixture.key(Key::Char('c'), Modifiers::CTRL);

    let copied = fixture
        .engine
        .widgets()
        .take_clipboard_write()
        .unwrap_or_default();

    assert!(copied.starts_with("Release notes\nVersion 1.2 adds wrapped labels"));
    assert!(copied.ends_with("See the upgrade guide for details."));
}

#[test]
fn dragging_across_a_link_selects_instead_of_activating() {
    let mut fixture = Fixture::new(NOTES, 240);
    let link = fixture.find("upgrade");

    fixture.drag(link, point(link.x + 40, link.y), false);

    assert!(fixture.state.links.is_empty());
    assert!(fixture.view().selection().is_some());
}

#[test]
fn shift_click_extends_the_selection() {
    let mut fixture = Fixture::new(NOTES, 240);
    let release = fixture.find("Release");
    let version = fixture.find("Version");

    fixture.click(release);
    fixture.drag(version, version, true);

    let (first, last) = fixture.view().selection().unwrap();

    assert!(first <= 1);
    assert!(last >= "Release notes\n".len());
}

#[test]
fn long_text_scrolls_with_the_wheel_and_keys() {
    let long = (0..30)
        .map(|n| format!("Paragraph {n} of the license text."))
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut fixture = Fixture::new(&long, 120);
    let max = fixture.view().max_scroll();

    assert!(max > 0);

    let middle = point(AT.x + 100, AT.y + 60);

    fixture.engine.dispatch(
        InputEvent::MouseMove { position: middle },
        &mut fixture.state,
    );
    fixture
        .engine
        .dispatch(InputEvent::wheel(point(0, -1)), &mut fixture.state);
    fixture.frame();
    assert!(fixture.view().scroll_offset() > 0);

    fixture.focus();
    fixture.key(Key::End, Modifiers::empty());
    assert_eq!(fixture.view().scroll_offset(), max);

    fixture.key(Key::PageUp, Modifiers::empty());
    assert!(fixture.view().scroll_offset() < max);

    fixture.key(Key::Home, Modifiers::empty());
    assert_eq!(fixture.view().scroll_offset(), 0);

    fixture.key(Key::Down, Modifiers::empty());
    assert!(fixture.view().scroll_offset() > 0);
}

#[test]
fn the_pointer_is_a_hand_over_links_and_an_i_beam_over_text() {
    let mut fixture = Fixture::new(NOTES, 240);
    let link = fixture.find("upgrade");
    let plain = fixture.find("Version");
    let local = |p: Point| point(p.x - AT.x, p.y - AT.y);

    assert_eq!(
        fixture.view().pointer_shape(local(link)),
        Some(PointerShape::Link)
    );
    assert_eq!(
        fixture.view().pointer_shape(local(plain)),
        Some(PointerShape::Text)
    );
    assert_eq!(fixture.view().pointer_shape(point(0, 0)), None);
}

#[test]
fn offsets_above_and_below_the_text_are_its_ends() {
    let mut fixture = Fixture::new(NOTES, 240);
    let length = fixture.view().text().chars().count();

    assert_eq!(fixture.view().offset_at(point(PADDING as i32, 2)), 0);
    assert_eq!(fixture.view().offset_at(point(50, 10_000)), length);
}
