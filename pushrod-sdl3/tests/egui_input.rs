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

//! An egui panel in a real `SDL3` window (issue #791): clicks, typed text, keys, and the clipboard
//! reach egui as `SDL3` events, and what egui copies reaches `SDL3`'s clipboard.
//!
//! Runs on SDL's dummy video driver, whose clipboard is its own, so the desktop's is untouched.

use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::widget::WidgetId;
use pushrod::window::WindowId;
use pushrod_egui::{EguiWidget, egui};
use pushrod_sdl3::sdl3::event::Event as SdlEvent;
use pushrod_sdl3::sdl3::keyboard::{Keycode, Mod, Scancode};
use pushrod_sdl3::sdl3::mouse::MouseButton;
use pushrod_sdl3::sdl3::sys;
use pushrod_sdl3::{Application, WindowSettings};
use std::ffi::CStr;

/// The two fields of the panel.
type Fields = [String; 2];

/// A place inside the first field, in the window.
const FIRST: (f32, f32) = (60.0, 30.0);

/// A place inside the second field.
const SECOND: (f32, f32) = (60.0, 70.0);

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

    /// The window's `SDL3` ID, which events name.
    fn window_id(&mut self) -> u32 {
        self.app.backend(self.window).unwrap().sdl_window_id()
    }

    /// Clicks at a place in the window.
    fn click(&mut self, (x, y): (f32, f32)) {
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
            which: 0,
            raw: 0,
        });
        self.settle();
    }

    /// Types text.  The `sdl3` crate doesn't push this event, so SDL is called itself.
    fn text(&mut self, text: &'static CStr) {
        let mut event = sys::events::SDL_Event {
            text: sys::events::SDL_TextInputEvent {
                r#type: sys::events::SDL_EVENT_TEXT_INPUT,
                windowID: sys::video::SDL_WindowID(self.window_id()),
                text: text.as_ptr(),
                ..Default::default()
            },
        };

        // SAFETY: the event is a whole text event, and its text lives for the whole program.
        assert!(unsafe { sys::events::SDL_PushEvent(&raw mut event) });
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
    let sdl = pushrod_sdl3::sdl3::init().unwrap();

    sdl.event().unwrap().push_event(event).unwrap();
}

#[test]
fn typing_and_the_clipboard_work_through_sdl3() {
    // SAFETY: set before any other thread in this test binary reads the environment.
    unsafe {
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        std::env::set_var("SDL_VIDEO_DRIVER", "dummy");
        std::env::set_var("SDL_RENDER_DRIVER", "software");
    }

    let mut bench = Bench::open();
    let sdl = pushrod_sdl3::sdl3::init().unwrap();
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
