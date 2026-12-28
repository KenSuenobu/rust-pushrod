// About Dialog Tests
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

//! Tests that drive an About dialog through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::about_dialog::AboutDialog;
use pushrod_widgets::link_label::LinkLabel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::TextArea;

/// How many times the dialog closed.
#[derive(Debug, Default)]
struct Log {
    closed: u32,
}

/// A 480 by 320 window, in which the dialog's upper left-hand corner is at (80, 25).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    dialog: WidgetId,
}

/// The buttons' centers in the window.
const CREDITS: (i32, i32) = (139, 261);
const LICENSE: (i32, i32) = (227, 261);
const BACK: (i32, i32) = (140, 261);
const OK: (i32, i32) = (340, 261);

/// The About box of a made-up application.
fn sample() -> AboutDialog {
    AboutDialog::new("Sample App")
        .version("1.2.0")
        .copyright("(c) 2026 Example Corp.")
        .website("https://www.example.com")
        .credits("Jane Doe: design\nJohn Doe: code")
        .license("Example License")
}

impl Fixture {
    /// Opens `dialog` from the first idle moment and draws it.
    fn new(dialog: AboutDialog) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(480, 320), 30);
        let id = std::rc::Rc::new(std::cell::RefCell::new(0));
        let slot = id.clone();
        let mut dialog = Some(dialog);

        engine.on_idle(move |_, ui| {
            if let Some(dialog) = dialog.take() {
                *slot.borrow_mut() = dialog.open(ui, |log: &mut Log, _| log.closed += 1);
            }
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(480, 320)),
            log: Log::default(),
            dialog: 0,
        };

        fixture.engine.run_idle(&mut fixture.log);
        fixture.frame();
        fixture.frame();
        fixture.dialog = *id.borrow();
        assert_eq!(fixture.engine.widgets().top_modal(), Some(fixture.dialog));
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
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

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Returns a part of the dialog.
    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.dialog, name).unwrap()
    }

    /// Whether a part is shown.
    fn shown(&mut self, name: &str) -> bool {
        let part = self.part(name);

        !self.engine.widgets().get(part).unwrap().is_hidden()
    }

    /// Whether the dialog is still in the window.
    fn open(&mut self) -> bool {
        self.engine.widgets().top_modal() == Some(self.dialog)
    }

    /// The text of a `Text` part.
    fn line(&mut self, name: &str) -> String {
        let part = self.part(name);

        self.engine
            .widgets()
            .get_as::<Text>(part)
            .unwrap()
            .get_text()
    }
}

#[test]
fn the_about_page_shows_the_name_version_copyright_and_website() {
    let mut f = Fixture::new(sample());

    assert_eq!(f.line("name"), "Sample App");
    assert_eq!(f.line("version"), "Version 1.2.0");
    assert_eq!(f.line("copyright"), "(c) 2026 Example Corp.");

    let website = f.part("website");
    let link = f.engine.widgets().get_as::<LinkLabel>(website).unwrap();

    assert_eq!(link.get_text(), "www.example.com");
    assert_eq!(link.target(), Some("https://www.example.com"));

    for name in [
        "name",
        "version",
        "copyright",
        "website",
        "credits",
        "license",
    ] {
        assert!(f.shown(name), "{name} is shown");
    }

    for name in ["heading", "text", "back"] {
        assert!(!f.shown(name), "{name} is hidden");
    }
}

#[test]
fn credits_and_license_switch_to_text_pages_and_back_returns() {
    let mut f = Fixture::new(sample());

    f.click(CREDITS);
    assert_eq!(f.line("heading"), "Credits");

    let text = f.part("text");

    assert_eq!(
        f.engine.widgets().get_as::<TextArea>(text).unwrap().text(),
        "Jane Doe: design\nJohn Doe: code"
    );
    assert!(f.shown("text") && f.shown("back"));
    assert!(!f.shown("name") && !f.shown("credits") && !f.shown("license"));

    f.click(BACK);
    assert!(f.shown("name") && !f.shown("text"));

    f.click(LICENSE);
    assert_eq!(f.line("heading"), "License");
    assert_eq!(
        f.engine.widgets().get_as::<TextArea>(text).unwrap().text(),
        "Example License"
    );
    assert!(f.open());
}

#[test]
fn the_text_page_is_read_only() {
    let mut f = Fixture::new(sample());

    f.click(CREDITS);

    let text = f.part("text");

    assert!(
        f.engine
            .widgets()
            .get_as::<TextArea>(text)
            .unwrap()
            .is_read_only()
    );
}

#[test]
fn ok_closes_the_dialog() {
    let mut f = Fixture::new(sample());

    f.click(OK);
    assert!(!f.open());
    assert_eq!(f.log.closed, 1);
}

#[test]
fn return_closes_the_dialog() {
    let mut f = Fixture::new(sample());

    f.key(Key::Return);
    assert!(!f.open());
    assert_eq!(f.log.closed, 1);
}

#[test]
fn escape_closes_the_dialog_from_the_about_page_and_a_text_page() {
    let mut f = Fixture::new(sample());

    f.key(Key::Escape);
    assert!(!f.open());
    assert_eq!(f.log.closed, 1);

    let mut f = Fixture::new(sample());

    f.click(LICENSE);
    f.key(Key::Escape);
    assert!(!f.open());
    assert_eq!(f.log.closed, 1);
}

#[test]
fn text_that_was_not_set_has_no_line_or_button() {
    let mut f = Fixture::new(AboutDialog::new("Bare"));

    assert_eq!(f.line("name"), "Bare");

    for name in ["version", "copyright", "website", "credits", "license"] {
        assert!(!f.shown(name), "{name} is hidden");
    }

    assert!(f.shown("ok"));
}

#[test]
fn from_cargo_reads_this_crates_metadata() {
    let mut f = Fixture::new(pushrod_extra_widgets::from_cargo!());

    assert_eq!(f.line("name"), env!("CARGO_PKG_NAME"));
    assert_eq!(
        f.line("version"),
        format!("Version {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn from_metadata_splits_authors_into_credits() {
    let about = AboutDialog::from_metadata("App", "2.0", "Jane Doe:John Doe", "MIT", "");
    let mut f = Fixture::new(about);

    f.click(CREDITS);

    let text = f.part("text");

    assert_eq!(
        f.engine.widgets().get_as::<TextArea>(text).unwrap().text(),
        "Jane Doe\nJohn Doe"
    );
    assert!(!f.shown("website"));
}
