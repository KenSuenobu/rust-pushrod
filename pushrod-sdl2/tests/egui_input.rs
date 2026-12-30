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

//! An egui panel in a real `SDL2` window (issue #791): clicks, typed text, keys, and the clipboard
//! reach egui as `SDL2` events, and what egui copies reaches `SDL2`'s clipboard.
//!
//! Runs on SDL's dummy video driver, whose clipboard is its own, so the desktop's is untouched.

use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::widget::WidgetId;
use pushrod::window::WindowId;
use pushrod_egui::{EguiWidget, egui};
use pushrod_sdl2::sdl2::event::Event as SdlEvent;
use pushrod_sdl2::sdl2::keyboard::{Keycode, Mod, Scancode};
use pushrod_sdl2::sdl2::mouse::MouseButton;
use pushrod_sdl2::sdl2::sys;
use pushrod_sdl2::{Application, WindowSettings};
use std::ffi::CStr;

/// The two fields of the panel.
type Fields = [String; 2];

/// A place inside the first field, in the window.
const FIRST: (i32, i32) = (60, 30);

/// A place inside the second field.
const SECOND: (i32, i32) = (60, 70);

/// The platform's shortcut key.
const COMMAND: Mod = if cfg!(target_os = "macos") {
    Mod::LGUIMOD
} else {
    Mod::LCTRLMOD
};

/// The running application, its window, and the panel in it.
struct Bench {
    app: Application<()>,
    window: WindowId,
    panel: WidgetId,
}

impl Bench {
    /// Opens the window.
    fn open() -> Self {
        let mut engine: Engine<()> = Engine::new(size(200, 100), 500);
        let panel = engine.add_widget(EguiWidget::with_data(
            point(10, 10),
            size(180, 80),
            Fields::default(),
            |ui, fields: &mut Fields| {
                for (field, y) in fields.iter_mut().zip([10.0, 50.0]) {
                    let area =
                        egui::Rect::from_min_size(egui::pos2(10.0, y), egui::vec2(150.0, 22.0));

                    ui.put(area, egui::TextEdit::singleline(field));
                }
            },
        ));
        let mut app = Application::new(()).unwrap();
        let window = app
            .open_window(engine, WindowSettings::new("egui", size(200, 100)))
            .unwrap();

        assert!(app.step());

        Self { app, window, panel }
    }

    /// Runs the loop until what was pushed is handled and painted.
    fn settle(&mut self) {
        for _ in 0..4 {
            assert!(self.app.step());
        }
    }

    /// The window's `SDL2` ID, which events name.
    fn window_id(&mut self) -> u32 {
        self.app.backend(self.window).unwrap().sdl_window_id()
    }

    /// Clicks at a place in the window.
    fn click(&mut self, (x, y): (i32, i32)) {
        let window_id = self.window_id();
        let (timestamp, which, mouse_btn, clicks) = (0, 0, MouseButton::Left, 1);

        push(SdlEvent::MouseButtonDown {
            timestamp,
            window_id,
            which,
            mouse_btn,
            clicks,
            x,
            y,
        });
        self.settle();
        push(SdlEvent::MouseButtonUp {
            timestamp,
            window_id,
            which,
            mouse_btn,
            clicks,
            x,
            y,
        });
        self.settle();
    }

    /// Presses the platform's shortcut key with a letter.
    fn command(&mut self, keycode: Keycode, scancode: Scancode) {
        let window_id = self.window_id();

        push(SdlEvent::KeyDown {
            timestamp: 0,
            window_id,
            keycode: Some(keycode),
            scancode: Some(scancode),
            keymod: COMMAND,
            repeat: false,
        });
        self.settle();
    }

    /// Types text.  The `sdl2` crate doesn't push this event, so SDL is called itself.
    ///
    /// `sdl2-compat`, which stands in for `SDL2` on some systems, crashes on a text event pushed
    /// by a program, so there the text is pasted.
    fn text(&mut self, text: &'static CStr) {
        if pushrod_sdl2::sdl2::version::version().patch >= 50 {
            let sdl = pushrod_sdl2::sdl2::init().unwrap();
            let clipboard = sdl.video().unwrap().clipboard();

            clipboard
                .set_clipboard_text(text.to_str().unwrap())
                .unwrap();
            self.command(Keycode::V, Scancode::V);
            return;
        }

        let mut letters = [0; 32];

        for (to, from) in letters.iter_mut().zip(text.to_bytes()) {
            *to = *from as std::ffi::c_char;
        }

        let mut event = sys::SDL_Event {
            text: sys::SDL_TextInputEvent {
                type_: sys::SDL_EventType::SDL_TEXTINPUT as u32,
                timestamp: 0,
                windowID: self.window_id(),
                text: letters,
            },
        };

        // SAFETY: the event is a whole text event, and SDL copies it.
        assert_eq!(unsafe { sys::SDL_PushEvent(&raw mut event) }, 1);
        self.settle();
    }

    /// What the two fields hold.
    fn fields(&mut self) -> Fields {
        self.app
            .engine(self.window)
            .unwrap()
            .widgets()
            .get_as::<EguiWidget<Fields>>(self.panel)
            .unwrap()
            .data()
            .clone()
    }
}

/// Pushes an event as if the platform had sent it.
fn push(event: SdlEvent) {
    let sdl = pushrod_sdl2::sdl2::init().unwrap();

    sdl.event().unwrap().push_event(event).unwrap();
}

#[test]
fn typing_and_the_clipboard_work_through_sdl2() {
    // SAFETY: set before any other thread in this test binary reads the environment.
    unsafe {
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        std::env::set_var("SDL_RENDER_DRIVER", "software");
    }

    let mut bench = Bench::open();
    let sdl = pushrod_sdl2::sdl2::init().unwrap();
    let clipboard = sdl.video().unwrap().clipboard();

    bench.click(FIRST);
    bench.text(c"h\u{e9}llo");
    assert_eq!(bench.fields(), ["h\u{e9}llo", ""]);

    // From egui to the clipboard.
    bench.command(Keycode::A, Scancode::A);
    bench.command(Keycode::C, Scancode::C);
    assert_eq!(clipboard.clipboard_text().unwrap(), "h\u{e9}llo");

    // From the clipboard to egui.
    clipboard.set_clipboard_text("from outside").unwrap();
    bench.click(SECOND);
    bench.command(Keycode::V, Scancode::V);
    assert_eq!(bench.fields(), ["h\u{e9}llo", "from outside"]);

    // Cut takes the text out of the field.
    bench.command(Keycode::A, Scancode::A);
    bench.command(Keycode::X, Scancode::X);
    assert_eq!(bench.fields(), ["h\u{e9}llo", ""]);
    assert_eq!(clipboard.clipboard_text().unwrap(), "from outside");
}
