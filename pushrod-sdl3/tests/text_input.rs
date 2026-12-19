//! What the `SDL3` backend asks of SDL while the user types (issue #135): when text input runs,
//! where the caret is said to be, and how often the clipboard is read.
//!
//! These are the checks `pushrod-widgets` makes against the headless backend (issues #438, #439,
//! #441 and #442), made again against SDL itself.  Runs on SDL's dummy video driver with the
//! software renderer, so no display is needed.  The checks share one test function because SDL's
//! video subsystem is initialized once.

use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::TextInputPurpose;
use pushrod::widget::WidgetId;
use pushrod::window::WindowId;
use pushrod_sdl3::sdl3::event::Event as SdlEvent;
use pushrod_sdl3::sdl3::keyboard::{Keycode, Mod, Scancode};
use pushrod_sdl3::sdl3::mouse::MouseButton;
use pushrod_sdl3::sdl3::sys;
use pushrod_sdl3::{Application, WindowSettings};
use pushrod_widgets::prelude::*;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A place inside the text of the password field, which is at the top of the window.
const PASSWORD: (f32, f32) = (30.0, 20.0);

/// A place inside the text of the name field, below it.
const NAME: (f32, f32) = (30.0, 70.0);

/// The text the pretend clipboard holds.
const COPIED: &CStr = c"Aiko Tanaka";

/// How many times the pretend clipboard was read.
static READS: AtomicUsize = AtomicUsize::new(0);

/// The running application, its one window, and the fields in it.
struct Form {
    app: Application<()>,
    window: WindowId,
    password: WidgetId,
    name: WidgetId,
}

impl Form {
    /// Opens the window with both fields empty and nothing focused.
    fn open() -> Self {
        let mut engine: Engine<()> = Engine::new(size(300, 100), 500);
        let password = engine.add_widget(TextField::new().at(10, 8).size(200, 26).password());
        let name = engine.add_widget(TextField::new().at(10, 58).size(200, 26));
        let mut app = Application::new(()).unwrap();
        let window = app
            .open_window(engine, WindowSettings::new("Sign in", size(300, 100)))
            .unwrap();

        assert!(app.step());

        Self {
            app,
            window,
            password,
            name,
        }
    }

    /// Runs the loop until what was pushed is handled and painted.
    fn settle(&mut self) {
        for _ in 0..3 {
            assert!(self.app.step());
        }
    }

    /// The window's `SDL3` ID, which events name.
    fn sdl_id(&mut self) -> u32 {
        self.app.backend(self.window).unwrap().sdl_window_id()
    }

    /// Clicks at a place in the window.
    fn click(&mut self, (x, y): (f32, f32)) {
        let window_id = self.sdl_id();

        push(SdlEvent::MouseButtonDown {
            timestamp: 0,
            window_id,
            which: 0,
            mouse_btn: MouseButton::Left,
            clicks: 1,
            x,
            y,
        });
        push(SdlEvent::MouseButtonUp {
            timestamp: 0,
            window_id,
            which: 0,
            mouse_btn: MouseButton::Left,
            clicks: 1,
            x,
            y,
        });
        self.settle();
    }

    /// Presses the platform's Paste shortcut.
    fn paste(&mut self) {
        let keymod = if cfg!(target_os = "macos") {
            Mod::LGUIMOD
        } else {
            Mod::LCTRLMOD
        };

        let window_id = self.sdl_id();

        push(SdlEvent::KeyDown {
            timestamp: 0,
            window_id,
            keycode: Some(Keycode::V),
            scancode: Some(Scancode::V),
            keymod,
            repeat: false,
            which: 0,
            raw: 0,
        });
        self.settle();
    }

    /// Commits text, as a key or an input method does.  The `sdl3` crate doesn't push this event,
    /// so SDL is called itself.
    fn commit(&mut self, text: &'static CStr) {
        let mut event = sys::events::SDL_Event {
            text: sys::events::SDL_TextInputEvent {
                r#type: sys::events::SDL_EVENT_TEXT_INPUT,
                windowID: sys::video::SDL_WindowID(self.sdl_id()),
                text: text.as_ptr(),
                ..Default::default()
            },
        };

        // SAFETY: the event is a whole text event, and its text lives for the whole program.
        assert!(unsafe { sys::events::SDL_PushEvent(&raw mut event) });
        self.settle();
    }

    /// The text of one field.
    fn text(&mut self, field: WidgetId) -> String {
        self.app
            .engine(self.window)
            .unwrap()
            .widgets()
            .get_as::<TextField>(field)
            .unwrap()
            .text()
            .to_string()
    }

    /// Whether SDL is taking text for the window.
    fn takes_text(&mut self) -> bool {
        // SAFETY: the window is open, as `self.app` holds it, and SDL runs on this thread.
        unsafe {
            sys::keyboard::SDL_TextInputActive(sys::video::SDL_GetWindowFromID(
                sys::video::SDL_WindowID(self.sdl_id()),
            ))
        }
    }

    /// Where SDL was told the caret is: x, y, width and height.
    fn caret(&mut self) -> [c_int; 4] {
        let mut area = sys::rect::SDL_Rect::default();

        // SAFETY: the window is open, as `self.app` holds it; `area` outlives the call, and SDL
        // allows a null cursor.
        let known = unsafe {
            sys::keyboard::SDL_GetTextInputArea(
                sys::video::SDL_GetWindowFromID(sys::video::SDL_WindowID(self.sdl_id())),
                &raw mut area,
                std::ptr::null_mut(),
            )
        };

        assert!(known);
        [area.x, area.y, area.w, area.h]
    }
}

/// Pushes an event as if the platform had sent it.
fn push(event: SdlEvent) {
    pushrod_sdl3::sdl3::init()
        .unwrap()
        .event()
        .unwrap()
        .push_event(event)
        .unwrap();
}

/// Gives SDL the clipboard's text and counts the read.
unsafe extern "C" fn read_clipboard(
    _: *mut c_void,
    _: *const c_char,
    length: *mut usize,
) -> *const c_void {
    READS.fetch_add(1, Ordering::Relaxed);
    // SAFETY: SDL passes a valid place for the length.
    unsafe { *length = COPIED.to_bytes().len() };
    COPIED.as_ptr().cast()
}

/// Puts text on the clipboard that is made only when someone reads it.
fn offer_text() {
    let types = [c"text/plain;charset=utf-8".as_ptr()];

    // SAFETY: SDL copies the list of types, and the callback and the text live for the whole
    // program.
    assert!(unsafe {
        sys::clipboard::SDL_SetClipboardData(
            Some(read_clipboard),
            None,
            std::ptr::null_mut(),
            types.as_ptr(),
            types.len(),
        )
    });
    READS.store(0, Ordering::Relaxed);
}

/// Text input runs only while a field has the focus, and the caret of a password is never told.
fn purposes_and_carets() {
    let mut form = Form::open();
    let (password, name) = (form.password, form.name);

    assert!(!form.takes_text(), "no field has the focus");

    form.click(PASSWORD);
    assert!(form.takes_text());
    assert_eq!(form.caret(), [0; 4], "where the caret is in a password");

    form.commit(c"hunter2");
    assert_eq!(form.text(password), "hunter2");
    assert_eq!(form.caret(), [0; 4], "it moved, and is still not told");

    form.click(NAME);
    assert!(form.takes_text(), "the new purpose started it again");

    let [x, y, _, h] = form.caret();

    assert!((10..210).contains(&x) && (58..84).contains(&y) && h > 0);

    form.commit(c"日本");
    assert_eq!(form.text(name), "日本");

    let moved = form.caret();

    assert!(moved[0] > x, "the caret follows the text");

    form.click(PASSWORD);
    form.commit(c"!");
    assert_eq!(form.caret(), moved, "back in the password, nothing is told");

    // Outside both fields.
    form.click((280.0, 45.0));
    form.app
        .backend(form.window)
        .unwrap()
        .set_text_input(false, TextInputPurpose::Text);
    assert!(!form.takes_text());
}

/// The clipboard is read once for each paste, and never to see whether it holds text.
fn clipboard_reads() {
    let mut form = Form::open();
    let name = form.name;

    offer_text();
    form.click(NAME);
    assert_eq!(READS.load(Ordering::Relaxed), 0, "focus reads nothing");

    form.paste();
    assert_eq!(READS.load(Ordering::Relaxed), 1);
    assert_eq!(form.text(name), "Aiko Tanaka");

    let backend = form.app.backend(form.window).unwrap();

    assert!(backend.has_clipboard_text());
    assert_eq!(READS.load(Ordering::Relaxed), 1, "checking isn't reading");
}

#[test]
fn text_input_asks_sdl_for_no_more_than_it_needs() {
    // SAFETY: set before this test starts SDL; no other test in this binary reads or writes the
    // environment.
    unsafe {
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        std::env::set_var("SDL_RENDER_DRIVER", "software");
    }

    purposes_and_carets();
    clipboard_reads();
}
