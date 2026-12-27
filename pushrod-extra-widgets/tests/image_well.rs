// Image Well Tests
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

//! Drives an image well in an engine: drops, pastes, the file chooser, clearing, the crop
//! square, and what it draws.

use std::path::PathBuf;
use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::color::Color;
use pushrod::composite::Composite;
use pushrod::dnd::{DragPayload, DragSource};
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::text::KeyBindings;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::image_well::{ImageWell, ImageWellCallbacks};
use pushrod_widgets::button::Button;
use pushrod_widgets::file_chooser::FileChooser;

/// The pictures reported: what the well held at each change.
type Log = Vec<Option<String>>;

/// A window with a well at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    well: WidgetId,
}

impl Fixture {
    /// Builds the window around a well.
    fn new(well: ImageWell) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 240), 30);
        let well = engine.add_widget(well.at(10, 10));

        engine.set_key_bindings(KeyBindings::pc());

        engine.on_image_change(well, |log: &mut Log, ui, id| {
            let image = ui
                .get::<ImageWell>(id)
                .and_then(|well| well.get_image())
                .map(str::to_string);

            log.push(image);
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 240)),
            log: Log::new(),
            well,
        };

        fixture.frame();
        fixture
    }

    /// Draws frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Sends one input event, then runs frames.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Presses Ctrl+V.  Only the run loop reads the clipboard, so the key goes through it.
    fn paste(&mut self) {
        self.backend.push_event(InputEvent::KeyDown {
            key: Key::Char('v'),
            modifiers: Modifiers::CTRL,
            repeat: false,
        });
        self.log = self
            .engine
            .run(&mut self.backend, std::mem::take(&mut self.log));
        self.frame();
    }

    /// Presses and releases the left button at a point.
    fn click(&mut self, x: i32, y: i32, clicks: u8) {
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button: MouseButton::Left,
            clicks,
        });
        self.send(InputEvent::MouseUp {
            position: point(x, y),
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Drops files on the well.
    fn drop_files(&mut self, paths: Vec<PathBuf>) {
        self.send(InputEvent::FilesDropped {
            position: point(60, 60),
            paths,
        });
    }

    /// Returns the well.
    fn well(&mut self) -> &ImageWell {
        self.engine
            .widgets()
            .get_as::<ImageWell>(self.well)
            .unwrap()
    }

    /// Returns the calls of the well's latest paint.
    fn painted(&self) -> Vec<PaintCall> {
        self.backend
            .painted
            .iter()
            .rev()
            .find(|(id, _)| *id == self.well)
            .map(|(_, calls)| calls.clone())
            .unwrap()
    }
}

/// Returns the header of a PNG file of a size, which is all the headless painter reads.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];

    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes
}

/// Makes a folder holding an image file and a text file, named for one test.
fn files(test: &str) -> (PathBuf, PathBuf, PathBuf) {
    let folder =
        std::env::temp_dir().join(format!("pushrod-image-well-{test}-{}", std::process::id()));
    let (picture, notes) = (folder.join("photo.png"), folder.join("notes.txt"));

    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(&picture, png(4, 4)).unwrap();
    std::fs::write(&notes, b"text").unwrap();

    (folder, picture, notes)
}

/// Returns a well holding a picture of 212 by 212 pixels, drawn at half size from (16, 16).
fn cropping() -> Fixture {
    let key = pushrod::image_data::register(png(212, 212));

    Fixture::new(ImageWell::new().image(key).square_crop(true))
}

#[test]
fn an_empty_well_says_so_in_its_frame() {
    let fixture = Fixture::new(ImageWell::new());
    let calls = fixture.painted();

    assert!(calls.contains(&PaintCall::FillRect(
        Rect::new(4, 4, 110, 110),
        Color::WHITE
    )));
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, PaintCall::Text(_, text, _) if text == "No image"))
    );
}

#[test]
fn a_dropped_image_file_is_shown_and_reported_once() {
    let (folder, picture, notes) = files("drop");
    let mut fixture = Fixture::new(ImageWell::new());
    let path = picture.to_string_lossy().into_owned();

    fixture.drop_files(vec![notes.clone()]);
    assert!(fixture.log.is_empty());

    fixture.drop_files(vec![notes, picture.clone()]);
    fixture.drop_files(vec![picture]);

    assert_eq!(fixture.well().get_image(), Some(path.as_str()));
    assert_eq!(fixture.log, [Some(path)]);

    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn delete_clears_the_well() {
    let mut fixture = Fixture::new(ImageWell::new().image("photo.png"));

    fixture.click(60, 60, 1);
    fixture.key(Key::Delete, Modifiers::empty());
    fixture.key(Key::Delete, Modifiers::empty());

    assert_eq!(fixture.well().get_image(), None);
    assert_eq!(fixture.log, [None]);
}

#[test]
fn ctrl_v_pastes_the_clipboard_picture() {
    let mut fixture = Fixture::new(ImageWell::new());

    fixture.backend.clipboard_image = Some(png(8, 8));
    fixture.click(60, 60, 1);
    fixture.paste();

    let key = fixture.well().get_image().unwrap().to_string();

    assert_eq!(
        pushrod::image_data::get(&key).as_deref(),
        Some(png(8, 8).as_slice())
    );
    assert_eq!(fixture.log, [Some(key)]);
}

#[test]
fn without_a_picture_ctrl_v_loads_the_file_whose_path_was_copied() {
    let (folder, picture, notes) = files("paste");
    let mut fixture = Fixture::new(ImageWell::new());
    let path = picture.to_string_lossy().into_owned();

    fixture.click(60, 60, 1);
    fixture.backend.clipboard = Some(notes.to_string_lossy().into_owned());
    fixture.paste();
    assert!(fixture.log.is_empty());

    fixture.backend.clipboard = Some(format!("{path}\n"));
    fixture.paste();

    assert_eq!(fixture.log, [Some(path)]);

    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_double_click_opens_the_file_chooser() {
    let mut fixture = Fixture::new(ImageWell::new());

    fixture.click(60, 60, 1);
    assert!(fixture.engine.widgets().open_modals().is_empty());

    fixture.click(60, 60, 2);
    assert_eq!(fixture.engine.widgets().open_modals().len(), 1);

    // Escape closes it, and leaves the well as it was.
    fixture.key(Key::Escape, Modifiers::empty());
    assert!(fixture.engine.widgets().open_modals().is_empty());
    assert!(fixture.log.is_empty());
}

#[test]
fn choosing_a_file_in_the_chooser_shows_and_reports_it() {
    let (folder, _, _) = files("choose");
    // The chooser answers with the folder's real path, which the temporary folder's may not be.
    let folder = folder.canonicalize().unwrap();
    let picture = folder.join("photo.png");
    let first = folder.join("avatar.png");

    std::fs::write(&first, png(4, 4)).unwrap();

    // The chooser starts in the folder of the well's picture, and lists its files by name.
    let well = ImageWell::new().image(first.to_string_lossy());
    let mut fixture = Fixture::new(well);
    let path = picture.to_string_lossy().into_owned();

    fixture.click(60, 60, 1);
    fixture.key(Key::Return, Modifiers::empty());

    // Type the second picture's name in the chooser's name field, and confirm.
    let chooser = fixture.engine.widgets().open_modals()[0];
    let name = fixture
        .engine
        .widgets()
        .get_as::<FileChooser>(chooser)
        .and_then(|chooser| chooser.part_list().get("name"))
        .unwrap();

    assert!(fixture.engine.widgets().set_focus(name));
    fixture.send(InputEvent::Text("photo.png".to_string()));
    fixture.key(Key::Return, Modifiers::empty());

    assert!(fixture.engine.widgets().open_modals().is_empty());
    assert_eq!(fixture.well().get_image(), Some(path.as_str()));
    assert_eq!(fixture.log, [Some(path)]);

    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn files_hovering_from_the_system_outline_the_well_until_they_leave_or_drop() {
    let (folder, picture, _) = files("hover");
    let mut fixture = Fixture::new(ImageWell::new());
    let outlined = |fixture: &Fixture| {
        fixture
            .painted()
            .iter()
            .any(|call| matches!(call, PaintCall::DitherOverlay(..)))
    };
    let hover = |x, y| InputEvent::FilesHovered {
        position: Some(point(x, y)),
    };

    fixture.send(hover(60, 60));
    assert!(outlined(&fixture));

    // Off the well, then back, then out of the window.
    fixture.send(hover(250, 200));
    assert!(!outlined(&fixture));

    fixture.send(hover(60, 60));
    fixture.send(InputEvent::FilesHovered { position: None });
    assert!(!outlined(&fixture));

    fixture.send(hover(60, 60));
    fixture.drop_files(vec![picture.clone()]);
    assert!(!outlined(&fixture));
    assert_eq!(fixture.log, [Some(picture.to_string_lossy().into_owned())]);

    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_crop_square_starts_in_the_middle_and_drags() {
    let mut fixture = cropping();

    assert_eq!(
        fixture.well().selection(),
        Some(Rect::new(35, 35, 141, 141))
    );

    // Drag the square 5 pixels right and down: 10 picture pixels.
    fixture.send(InputEvent::MouseDown {
        position: point(60, 60),
        button: MouseButton::Left,
        clicks: 1,
    });
    fixture.send(InputEvent::MouseMove {
        position: point(65, 65),
    });
    fixture.send(InputEvent::MouseUp {
        position: point(65, 65),
        button: MouseButton::Left,
        clicks: 1,
    });

    assert_eq!(
        fixture.well().selection(),
        Some(Rect::new(45, 45, 141, 141))
    );
    assert!(fixture.log.is_empty(), "moving the square changes no image");
}

#[test]
fn the_crop_square_stays_on_the_picture_and_can_be_drawn_again() {
    let mut fixture = cropping();

    fixture.click(60, 60, 1);

    for _ in 0..10 {
        fixture.key(Key::Left, Modifiers::SHIFT);
    }

    assert_eq!(fixture.well().selection(), Some(Rect::new(0, 35, 141, 141)));

    // A press outside the square draws a new one from there.
    fixture.send(InputEvent::MouseDown {
        position: point(100, 100),
        button: MouseButton::Left,
        clicks: 1,
    });
    fixture.send(InputEvent::MouseMove {
        position: point(80, 90),
    });
    fixture.send(InputEvent::MouseUp {
        position: point(80, 90),
        button: MouseButton::Left,
        clicks: 1,
    });

    assert_eq!(
        fixture.well().selection(),
        Some(Rect::new(128, 128, 40, 40))
    );
}

#[test]
fn without_crop_or_a_picture_there_is_no_selection() {
    let key = pushrod::image_data::register(png(20, 20));
    let mut shown = Fixture::new(ImageWell::new().image(key));
    let mut empty = Fixture::new(ImageWell::new().square_crop(true));

    assert_eq!(shown.well().selection(), None);
    assert_eq!(empty.well().selection(), None);
}

#[test]
fn a_disabled_well_ignores_drops_and_keys() {
    let (folder, picture, _) = files("disabled");
    let mut well = ImageWell::new().image("kept.png");

    well.set_enabled(false);

    let mut fixture = Fixture::new(well);

    fixture.drop_files(vec![picture]);
    fixture.click(60, 60, 2);
    fixture.key(Key::Delete, Modifiers::empty());

    assert_eq!(fixture.well().get_image(), Some("kept.png"));
    assert!(fixture.engine.widgets().open_modals().is_empty());

    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_drag_within_the_window_outlines_the_well_until_it_is_dropped() {
    let (folder, picture, _) = files("drag");
    let mut fixture = Fixture::new(ImageWell::new());
    let source = fixture
        .engine
        .add_widget(Button::new("Photo").at(200, 10).size(80, 30));
    let dragged = picture.clone();

    fixture.engine.set_drag_source(
        source,
        DragSource::new(move || DragPayload::new(dragged.clone())),
    );
    fixture.frame();

    let outlined = |fixture: &Fixture| {
        fixture
            .painted()
            .iter()
            .any(|call| matches!(call, PaintCall::DitherOverlay(..)))
    };

    fixture.send(InputEvent::MouseDown {
        position: point(220, 20),
        button: MouseButton::Left,
        clicks: 1,
    });
    fixture.send(InputEvent::MouseMove {
        position: point(60, 60),
    });
    assert!(outlined(&fixture));

    fixture.send(InputEvent::MouseUp {
        position: point(60, 60),
        button: MouseButton::Left,
        clicks: 1,
    });

    assert!(!outlined(&fixture));
    assert_eq!(fixture.log, [Some(picture.to_string_lossy().into_owned())]);

    std::fs::remove_dir_all(folder).unwrap();
}
