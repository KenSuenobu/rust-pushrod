// Hex View Tests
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

//! Tests that drive a hex view through a headless engine, frame by frame, the way
//! `Engine::run` does: the mouse moves the cursor and selects in either column, the keys move,
//! select, copy, edit, undo, and redo, typed text overwrites or inserts, find and go to offset
//! select and scroll, and a gigabyte scrolls by the scroll bar.

use std::time::Instant;

use pushrod::accessibility::Role;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::hex_view::{
    ByteSource, BytesCopied, EditMode, HexColumn, HexView, HexViewCallbacks, parse_hex,
};
use pushrod_widgets::scroll_bar::ScrollBar;

/// The window's width and height.
const WINDOW: (u32, u32) = (700, 360);

/// Where the view is in the window.
const AT: Point = Point { x: 10, y: 10 };

/// The start of the mockup's PNG file.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x01\x00\x00\x00\x00\xc0\x08\x06\x00\x00\x00\x5c\x72\xa8\
\x66\x00\x00\x00\x1ftEXtComment\x00Made with Pushrod\x9a\x3c\x51\x07\x00\x00\x00\x09pHYs\x00\x00";

/// What the callbacks reported.
#[derive(Default)]
struct Log {
    /// From `on_bytes_copied`: the text copied.
    copied: Vec<String>,
    /// How many times the bytes changed.
    edits: usize,
    /// How many times the selection changed.
    selections: usize,
}

/// A window holding a hex view at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    view: WidgetId,
}

impl Fixture {
    /// Builds the window around a view of the mockup's bytes, and draws it.
    ///
    /// # Arguments
    ///
    /// * `editable` - Whether the view may be edited.
    fn new(editable: bool) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let view = engine.add_widget(
            HexView::new()
                .data(PNG.to_vec())
                .editable(editable)
                .at(AT.x, AT.y)
                .size(629, 200),
        );

        engine.on_bytes_copied(view, |log: &mut Log, _ui, _id, text| {
            log.copied.push(text.to_string());
        });
        engine.on_value_change(view, |log: &mut Log, _ui| log.edits += 1);
        engine.on_selection_change(view, |log: &mut Log, _ui| log.selections += 1);

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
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
    fn view(&mut self) -> &mut HexView {
        self.engine
            .widgets()
            .get_as_mut::<HexView>(self.view)
            .unwrap()
    }

    /// Returns the middle of a byte in a column, in window coordinates.
    fn byte(&mut self, offset: u64, column: HexColumn) -> Point {
        let rect = self.view().byte_rect(offset, column).unwrap();

        point(
            AT.x + rect.x + rect.w as i32 / 2,
            AT.y + rect.y + rect.h as i32 / 2,
        )
    }

    /// Sends one input event and draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Drags from one byte to another in a column; from a byte to itself is a click.
    fn drag(&mut self, from: u64, to: u64, column: HexColumn) {
        let start = self.byte(from, column);
        let end = self.byte(to, column);

        self.send(InputEvent::MouseMove { position: start });
        self.send(InputEvent::MouseDown {
            position: start,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseMove { position: end });
        self.send(InputEvent::MouseUp {
            position: end,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Presses a key with modifier keys held, and lets them go.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Types text, as the keyboard's input method delivers it.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.to_string()));
    }

    /// Returns bytes of the view's data.
    fn bytes(&mut self, offset: u64, count: usize) -> Vec<u8> {
        let mut buf = vec![0; count];
        let read = self.view().read(offset, &mut buf);

        buf.truncate(read);
        buf
    }
}

/// A source of a gigabyte whose bytes are their offset's low byte, made up as they are read.
#[derive(Debug)]
struct Gigabyte;

impl ByteSource for Gigabyte {
    fn len(&self) -> u64 {
        1 << 30
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> usize {
        let count = ((1u64 << 30) - offset).min(buf.len() as u64) as usize;

        for (n, byte) in buf[..count].iter_mut().enumerate() {
            *byte = (offset + n as u64) as u8;
        }

        count
    }
}

#[test]
fn dragging_in_the_hex_column_selects_and_ctrl_c_copies_hex() {
    let mut fixture = Fixture::new(false);

    // As in the mockup: IHDR, from 0C to 0F.
    fixture.drag(0x0C, 0x0F, HexColumn::Hex);

    assert_eq!(fixture.view().selection(), Some(0x0C..0x10));
    assert_eq!(fixture.view().cursor(), 0x0F);
    assert_eq!(fixture.view().active_column(), HexColumn::Hex);
    assert_eq!(fixture.log.selections, 1);

    fixture.key(Key::Char('c'), Modifiers::CTRL);
    assert_eq!(
        fixture.engine.widgets().take_clipboard_write().as_deref(),
        Some("49 48 44 52")
    );

    // Ctrl+Shift+C copies as the other column shows it.
    fixture.key(Key::Char('c'), Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(
        fixture.engine.widgets().take_clipboard_write().as_deref(),
        Some("IHDR")
    );
    assert_eq!(fixture.log.copied, ["49 48 44 52", "IHDR"]);
}

#[test]
fn the_text_column_selects_the_same_bytes_and_copies_text() {
    let mut fixture = Fixture::new(false);
    let start = PNG.windows(7).position(|w| w == b"Pushrod").unwrap() as u64;

    // Backwards, from the last letter to the first.
    fixture.drag(start + 6, start, HexColumn::Text);

    assert_eq!(fixture.view().selection(), Some(start..start + 7));
    assert_eq!(fixture.view().active_column(), HexColumn::Text);
    assert_eq!(
        fixture.view().selected_hex().as_deref(),
        Some("50 75 73 68 72 6F 64")
    );

    fixture.key(Key::Insert, Modifiers::CTRL);
    assert_eq!(fixture.log.copied, ["Pushrod"]);

    // A byte that is not printable is copied as the text column shows it: a dot.
    fixture.view().select(0..4);
    assert_eq!(fixture.view().selected_text().as_deref(), Some(".PNG"));
}

#[test]
fn keys_move_the_cursor_and_shift_selects() {
    let mut fixture = Fixture::new(false);

    fixture.drag(0x10, 0x10, HexColumn::Hex);
    assert_eq!(fixture.view().selection(), None);
    assert_eq!(fixture.view().cursor(), 0x10);

    fixture.key(Key::Right, Modifiers::empty());
    fixture.key(Key::Down, Modifiers::empty());
    assert_eq!(fixture.view().cursor(), 0x21);

    fixture.key(Key::End, Modifiers::empty());
    assert_eq!(fixture.view().cursor(), 0x2F);
    fixture.key(Key::Home, Modifiers::SHIFT);
    assert_eq!(fixture.view().selection(), Some(0x20..0x30));

    fixture.key(Key::End, Modifiers::CTRL);
    assert_eq!(fixture.view().cursor(), PNG.len() as u64 - 1);
    assert_eq!(fixture.view().selection(), None);

    fixture.key(Key::Char('a'), Modifiers::CTRL);
    assert_eq!(fixture.view().selection(), Some(0..PNG.len() as u64));

    // Tab gives the text column the keyboard; Shift+Tab gives it back.
    fixture.key(Key::Tab, Modifiers::empty());
    assert_eq!(fixture.view().active_column(), HexColumn::Text);
    fixture.key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(fixture.view().active_column(), HexColumn::Hex);

    assert!(fixture.log.selections >= 5);
    assert_eq!(fixture.log.edits, 0);
}

#[test]
fn a_read_only_view_ignores_typing_and_deleting() {
    let mut fixture = Fixture::new(false);

    fixture.drag(0, 0, HexColumn::Hex);
    fixture.type_text("ff");
    fixture.key(Key::Delete, Modifiers::empty());
    fixture.key(Key::Char('z'), Modifiers::CTRL);

    assert_eq!(fixture.bytes(0, 2), [0x89, 0x50]);
    assert_eq!(fixture.view().len(), PNG.len() as u64);
    assert!(!fixture.view().is_modified());
    assert_eq!(fixture.log.edits, 0);
}

#[test]
fn overwriting_hex_digits_and_text_then_undo_and_redo() {
    let mut fixture = Fixture::new(true);

    fixture.drag(0x10, 0x10, HexColumn::Hex);
    fixture.type_text("4");
    assert_eq!(fixture.bytes(0x10, 1), [0x40]);
    assert_eq!(fixture.view().cursor(), 0x10);

    fixture.type_text("1");
    assert_eq!(fixture.bytes(0x10, 2), [0x41, 0x00]);
    assert_eq!(fixture.view().cursor(), 0x11);
    assert_eq!(fixture.view().len(), PNG.len() as u64);

    // A character that is not a hex digit is ignored.
    fixture.type_text("g");
    assert_eq!(fixture.bytes(0x11, 1), [0x00]);

    // In the text column, a character is a byte.
    fixture.drag(0x12, 0x12, HexColumn::Text);
    fixture.type_text("Hi");
    assert_eq!(fixture.bytes(0x10, 4), b"A\x00Hi");
    assert_eq!(fixture.log.edits, 3);

    // The two digits of 41 are one step.
    fixture.key(Key::Char('z'), Modifiers::CTRL);
    fixture.key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(fixture.bytes(0x10, 4), [0x41, 0x00, 0x01, 0x00]);
    fixture.key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(fixture.bytes(0x10, 1), [0x00]);
    assert_eq!(fixture.view().cursor(), 0x10);
    assert!(!fixture.view().is_modified());

    fixture.key(Key::Char('y'), Modifiers::CTRL);
    fixture.key(Key::Char('z'), Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(fixture.bytes(0x10, 3), [0x41, 0x00, b'H']);
    assert!(fixture.view().can_redo());
    assert_eq!(fixture.log.edits, 8);
}

#[test]
fn insert_mode_pushes_the_rest_along_and_deleting_takes_bytes_out() {
    let mut fixture = Fixture::new(true);
    let len = PNG.len() as u64;

    fixture.drag(0x10, 0x10, HexColumn::Hex);
    fixture.key(Key::Insert, Modifiers::empty());
    assert_eq!(fixture.view().get_edit_mode(), EditMode::Insert);

    fixture.type_text("CAFE");
    assert_eq!(fixture.bytes(0x0F, 4), [0x52, 0xCA, 0xFE, 0x00]);
    assert_eq!(fixture.view().len(), len + 2);
    assert_eq!(fixture.view().cursor(), 0x12);

    fixture.key(Key::Backspace, Modifiers::empty());
    assert_eq!(fixture.bytes(0x10, 2), [0xCA, 0x00]);
    fixture.key(Key::Delete, Modifiers::empty());
    assert_eq!(fixture.view().len(), len);

    // A selection is replaced by what is typed.
    fixture.drag(0x0C, 0x0F, HexColumn::Text);
    fixture.type_text("X");
    assert_eq!(fixture.bytes(0x0B, 3), [0x0D, b'X', 0xCA]);
    assert_eq!(fixture.view().len(), len - 3);

    for _ in 0..5 {
        fixture.key(Key::Char('z'), Modifiers::CTRL);
    }

    assert_eq!(fixture.bytes(0, PNG.len()), PNG);
    assert_eq!(fixture.view().len(), len);
    assert!(!fixture.view().can_undo());

    // Typing at the end adds bytes, in either mode.
    fixture.key(Key::Insert, Modifiers::empty());
    assert_eq!(fixture.view().get_edit_mode(), EditMode::Overwrite);
    fixture.key(Key::Tab, Modifiers::SHIFT);
    fixture.key(Key::End, Modifiers::CTRL);
    assert_eq!(fixture.view().cursor(), len);
    fixture.type_text("0D0A");
    assert_eq!(fixture.view().len(), len + 2);
    assert_eq!(fixture.bytes(len, 2), [0x0D, 0x0A]);
}

#[test]
fn find_selects_matches_both_ways_and_go_to_moves() {
    let mut fixture = Fixture::new(false);
    let text = PNG.windows(4).position(|w| w == b"tEXt").unwrap() as u64;

    assert_eq!(
        fixture.view().find(&parse_hex("00 00 00").unwrap()),
        Some(8)
    );
    assert_eq!(
        fixture.view().find(&parse_hex("00 00 00").unwrap()),
        Some(0x13)
    );
    assert_eq!(fixture.view().find(b"tEXt"), Some(text));
    assert_eq!(fixture.view().selection(), Some(text..text + 4));

    // Going round: the only IHDR is found from past it.
    assert_eq!(fixture.view().find(b"IHDR"), Some(12));
    assert_eq!(fixture.view().find_previous(b"IHDR"), Some(12));
    assert_eq!(fixture.view().find_previous(b"\x00\x00\x00"), Some(8));
    assert_eq!(fixture.view().find(b"absent"), None);
    assert_eq!(fixture.view().selection(), Some(8..11));

    assert!(fixture.view().go_to(0x20));
    assert_eq!(
        (fixture.view().cursor(), fixture.view().selection()),
        (0x20, None)
    );
    assert!(!fixture.view().go_to(PNG.len() as u64));
}

#[test]
fn a_gigabyte_scrolls_by_wheel_keys_and_scroll_bar() {
    let mut fixture = Fixture::new(false);

    fixture.view().set_source(Gigabyte);
    fixture.frame();
    assert_eq!(fixture.view().first_visible_offset(), 0);

    let rows = 10;
    let wheel_at = fixture.byte(0, HexColumn::Hex);

    fixture.send(InputEvent::MouseMove { position: wheel_at });
    fixture.send(InputEvent::wheel(point(0, -2)));
    assert_eq!(fixture.view().first_visible_offset(), 6 * 16);

    // Go to the end, then find a byte pattern near it.
    assert!(fixture.view().go_to((1 << 30) - 1));
    fixture.frame();
    assert_eq!(fixture.view().first_visible_offset(), (1 << 30) - rows * 16);

    let bar = fixture.view().scroll_bar().unwrap();
    let value = |fixture: &mut Fixture| {
        fixture
            .engine
            .widgets()
            .get_as::<ScrollBar>(bar)
            .unwrap()
            .get_value()
    };

    assert_eq!(value(&mut fixture), 1.0);

    // The bar's up arrow is its top square: one row back.
    let width = fixture.view().get_size().w as i32;
    let position = point(AT.x + width - 8, AT.y + 8);

    fixture.send(InputEvent::MouseMove { position });
    fixture.send(InputEvent::MouseDown {
        position,
        button: MouseButton::Left,
        clicks: 1,
    });
    fixture.send(InputEvent::MouseUp {
        position,
        button: MouseButton::Left,
        clicks: 1,
    });
    assert_eq!(
        fixture.view().first_visible_offset(),
        (1 << 30) - (rows + 1) * 16
    );
    assert!(value(&mut fixture) < 1.0);

    fixture.key(Key::PageDown, Modifiers::empty());
    assert_eq!(fixture.view().selection(), None);
    assert!(fixture.view().find(&[0xFE, 0xFF, 0x00]).is_some());
}

#[test]
fn a_screen_reader_hears_the_cursor_or_the_selection() {
    let mut fixture = Fixture::new(false);

    fixture.drag(1, 3, HexColumn::Hex);

    let info = fixture.view().accessibility();

    assert_eq!(info.role, Role::Group);
    assert_eq!(
        info.value.as_deref(),
        Some("Selected 3 bytes from offset 1: 50 4E 47")
    );

    fixture.view().clear_selection();
    assert_eq!(
        fixture.view().accessibility().value.as_deref(),
        Some("Offset 3: 47")
    );

    // The event payload carries the view and the text.
    let copied = BytesCopied {
        id: fixture.view,
        text: "47".into(),
    };

    assert_eq!(copied.clone(), copied);
}
