// Input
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

//! # Input
//!
//! Pushrod's own input vocabulary: [`Key`], [`Modifiers`], [`MouseButton`], and the
//! [`InputEvent`]s a [`Backend`](crate::backend::Backend) delivers to the engine.  No windowing
//! library type appears here, so a widget library never compiles against one.
//!
//! Touch and trackpad gestures (pinch, rotate, two-finger pan, long press, swipe) and kinetic
//! scrolling are in the [`gestures`] submodule.

pub mod gestures;

use crate::event::EventMask;
use crate::geometry::{Point, Size, Vector};
use bitflags::bitflags;

/// Where a finger is in its contact with a touch screen or trackpad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TouchPhase {
    /// The finger touched down.
    Down,
    /// The finger moved while touching.
    Moved,
    /// The finger lifted.
    Up,
    /// The system took the touch away (another window, a system gesture); treat it as lifted
    /// without acting on it.
    Cancelled,
}

/// The kind of surface a finger touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TouchDevice {
    /// A touch screen: the finger is on the window itself, at the position reported.
    #[default]
    Direct,
    /// A trackpad: the finger is off screen.  The backend places it around the pointer, so a
    /// gesture's center is near the pointer.  The engine leaves taps and one-finger movement to
    /// the pointer and wheel events the system already sends for trackpads.
    Indirect,
}

/// A keyboard key, by what it means rather than where it sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Key {
    /// A printable key, as its lowercase character: `Char('a')`, `Char('.')`, `Char(' ')`.
    Char(char),
    /// The Tab key.
    Tab,
    /// The Return (Enter) key.
    Return,
    /// The Enter key on the numeric keypad.
    KpEnter,
    /// The Escape key.
    Escape,
    /// The Menu (context menu) key, found between the right Alt and Ctrl keys on many keyboards.
    Menu,
    /// The Backspace key.
    Backspace,
    /// The Delete key.
    Delete,
    /// The Insert key.
    Insert,
    /// The Home key.
    Home,
    /// The End key.
    End,
    /// The Page Up key.
    PageUp,
    /// The Page Down key.
    PageDown,
    /// The Up arrow.
    Up,
    /// The Down arrow.
    Down,
    /// The Left arrow.
    Left,
    /// The Right arrow.
    Right,
    /// A function key, `F(1)` through `F(12)`.
    F(u8),
    /// A key the backend could not name; the number is the backend's own code.
    Other(u32),
}

bitflags! {
    /// The modifier keys held during a key event.  Left and right keys are not distinguished.
    ///
    /// [`CAPS_LOCK`](Modifiers::CAPS_LOCK) is a lock state rather than a held key, so a key event
    /// can carry it with nothing held: test for the keys you want with `contains` or
    /// `intersects` instead of comparing the whole set.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct Modifiers: u8 {
        /// A Shift key.
        const SHIFT = 1;
        /// A Control key.
        const CTRL = 1 << 1;
        /// An Alt (Option) key.
        const ALT = 1 << 2;
        /// A GUI key (Command on macOS, Windows key elsewhere).
        const GUI = 1 << 3;
        /// Caps Lock is on.  Set on key events.
        const CAPS_LOCK = 1 << 4;
    }
}

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MouseButton {
    /// The left (primary) button.
    Left,
    /// The middle button.
    Middle,
    /// The right (secondary) button.
    Right,
    /// An extra button; the number is the backend's own code.
    Other(u8),
}

/// A window-system event a backend delivers to the engine, in window coordinates.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum InputEvent {
    /// The user asked to close the window.
    Quit,
    /// The window needs repainting.
    Exposed,
    /// The window changed size, in logical pixels.
    Resized(Size),
    /// The window's scale factor changed (it moved to a display with a different pixel
    /// density): the new number of physical pixels per logical pixel.
    ScaleChanged(f32),
    /// The window gained or lost keyboard focus.
    FocusChanged(bool),
    /// Assistive technology started (`true`) or stopped (`false`) using the window.  The
    /// `Engine` builds the accessibility tree only while it is active.
    AccessibilityActivated(bool),
    /// Assistive technology asked a `Widget` to act.
    AccessAction {
        /// The `Widget` the request is for.
        id: crate::widget::WidgetId,
        /// What it is asked to do.
        action: crate::accessibility::AccessAction,
    },
    /// A mouse button went down.
    MouseDown {
        /// The pointer position.
        position: Point,
        /// The button.
        button: MouseButton,
        /// The click count (1 single, 2 double).
        clicks: u8,
    },
    /// A mouse button went up.
    MouseUp {
        /// The pointer position.
        position: Point,
        /// The button.
        button: MouseButton,
        /// The click count (1 single, 2 double).
        clicks: u8,
    },
    /// The pointer moved.
    MouseMove {
        /// The pointer position.
        position: Point,
    },
    /// The wheel or trackpad scrolled.  Build one with [`InputEvent::wheel`] or
    /// [`InputEvent::precise_wheel`].
    Wheel {
        /// How far it scrolled, horizontally (`x`) and vertically (`y`), in whole wheel steps.
        delta: Point,
        /// The same distance with fractions kept, for smooth trackpad scrolling.  Equal to
        /// `delta` for a mouse wheel that reports whole steps only.
        precise: Vector,
    },
    /// A finger touched, moved on, or lifted from a touch screen or trackpad.
    ///
    /// The engine sends it to the `Widget` under the first finger as [`Event::Touch`](crate::event::Event::Touch),
    /// and keeps sending that finger's and every other finger's events to it until the last
    /// finger lifts.  On a touch screen, a single finger that lifts without moving is also a
    /// left-button click at that spot; one that moves is not, so a scrollable `Widget` scrolls
    /// rather than selecting.
    Touch {
        /// The finger, as the backend numbers it; unique while it touches.
        finger: u64,
        /// Down, moved, up, or cancelled.
        phase: TouchPhase,
        /// Where the finger is, in window coordinates.
        position: Point,
        /// A touch screen or a trackpad.
        device: TouchDevice,
    },
    /// Files were dropped on the window from the operating system.
    FilesDropped {
        /// Where the pointer was, in window coordinates.
        position: Point,
        /// The dropped files, in the order the system reported them.
        paths: Vec<std::path::PathBuf>,
    },
    /// Files dragged from the operating system are over the window, or have left it.  A backend
    /// sends it each time the drag moves; the engine reports the drop target under it with
    /// [`EngineEvent::FilesHovered`](crate::event::EngineEvent::FilesHovered).  The `SDL3`
    /// backend sends it; `SDL2` doesn't report a drag before the drop.
    FilesHovered {
        /// Where the drag is, in window coordinates, or `None` when it left without a drop.
        position: Option<Point>,
    },
    /// A key went down (or repeated).
    KeyDown {
        /// The key.
        key: Key,
        /// The modifier keys held.
        modifiers: Modifiers,
        /// `true` if this is an auto-repeat.
        repeat: bool,
    },
    /// A key went up.
    KeyUp {
        /// The key.
        key: Key,
        /// The modifier keys held.
        modifiers: Modifiers,
    },
    /// Text was typed.
    Text(String),
    /// The input method changed its composition (pre-edit) text.
    ///
    /// The text is not part of any field's content until it is committed, which arrives as
    /// [`InputEvent::Text`].  An empty `text` means the composition ended or was cancelled.
    Composition {
        /// The composition text so far.
        text: String,
        /// Where the input method's cursor or selection starts inside `text`, in characters.
        start: i32,
        /// How many characters the input method's selection covers (zero for a plain cursor).
        length: i32,
    },
    /// Another thread asked the loop to wake; see [`Backend::waker`](crate::backend::Backend::waker).
    Wake,
    /// The modifier keys held right now.  A backend sends it before a mouse press, because
    /// pointer events carry no modifiers; `Widget`s read them with
    /// [`EventCtx::modifiers`](crate::event::EventCtx::modifiers) (Shift-click, Ctrl-click).
    ModifiersChanged(Modifiers),
    /// The GPU lost the contents of every render target (`SDL_RENDER_TARGETS_RESET`), so each
    /// `Widget`'s cached texture must be painted again.  The textures themselves are still valid.
    ///
    /// On Windows (Direct3D) it happens after Alt+Enter, the screensaver, locking the screen,
    /// another program going full screen, a driver update, sleep and resume, and remote desktop.
    /// The engine repaints every `Widget` on the next frame and emits
    /// [`EngineEvent::RenderReset`](crate::event::EngineEvent::RenderReset) with `device: false`.
    RenderTargetsReset,
    /// The GPU device itself was reset (`SDL_RENDER_DEVICE_RESET`), and every texture it held is
    /// gone.
    ///
    /// A backend forgets all of its GPU resources (without destroying them, since the device
    /// already freed them) *before* it delivers this event, and creates them again as they are
    /// needed.  The engine then repaints every `Widget` on the next frame and emits
    /// [`EngineEvent::RenderReset`](crate::event::EngineEvent::RenderReset) with `device: true`.
    RenderDeviceReset,
    /// The operating system's display preferences changed: high contrast, reduced motion, text
    /// size, or dark appearance.  A backend that watches them
    /// ([`Backend::watch_system_preferences`](crate::backend::Backend::watch_system_preferences))
    /// delivers the whole new reading; the engine applies the preferences the application
    /// follows and emits
    /// [`EngineEvent::PreferencesChanged`](crate::event::EngineEvent::PreferencesChanged).
    PreferencesChanged(crate::preferences::SystemPreferences),
    /// The tray icon ([`Tray`](crate::desktop::Tray)) was clicked.  Only a backend that reports
    /// clicks on the icon sends it; the engine emits
    /// [`EngineEvent::TrayClicked`](crate::event::EngineEvent::TrayClicked).  `SDL3` (3.4) reports
    /// none, so the `SDL3` backend shows the system's tray menu instead.
    TrayClicked {
        /// The button.
        button: MouseButton,
    },
    /// The tray icon was double-clicked.  Only a backend that reports clicks on the icon sends
    /// it; the engine emits
    /// [`EngineEvent::TrayDoubleClicked`](crate::event::EngineEvent::TrayDoubleClicked).
    TrayDoubleClicked,
    /// An item of the tray icon's menu was chosen.  The engine triggers the registered action of
    /// that name and emits [`Event::Triggered`](crate::event::Event::Triggered); a name no enabled
    /// command of the tray's menu has is ignored.
    TrayItemChosen {
        /// The chosen command's action name.
        action: String,
    },
    /// The user clicked a system notification the backend sent with
    /// [`Backend::send_notification`](crate::backend::Backend::send_notification), or one of its
    /// buttons.  The backend raises the window before it delivers this.  The engine triggers the
    /// button's action and emits
    /// [`EngineEvent::NotificationActivated`](crate::event::EngineEvent::NotificationActivated).
    NotificationActivated {
        /// The notification.
        id: crate::desktop::notify::NotificationId,
        /// The action of the button clicked, or `None` for the notification itself.
        action: Option<crate::action::ActionId>,
    },
}

/// The kind of text a text editor takes, so the backend can treat passwords differently.
///
/// A `Widget` reports it with
/// [`Widget::text_input_purpose`](crate::widget::Widget::text_input_purpose), and the engine
/// passes it to [`Backend::set_text_input`](crate::backend::Backend::set_text_input) whenever it
/// starts text input or the purpose changes.  For either password purpose the engine never sends
/// the caret rectangle ([`Backend::set_text_input_rect`](crate::backend::Backend::set_text_input_rect)),
/// so the platform's candidate window has nowhere to show a secret next to the field.
///
/// How each backend honors it:
///
/// | Backend | `Text` | `PasswordHidden` and `PasswordVisible` |
/// |---|---|---|
/// | Headless | Recorded | Recorded, for tests |
/// | SDL2 on Windows | Input method on | Input method detached from the window; typed keys still arrive as plain text |
/// | SDL2 on macOS | Input method on | Input method left on (SDL2 can't turn it off); secure event input, on for `PasswordHidden`, limits typing to Roman input sources |
/// | SDL2 on Linux (X11 with IBus or Fcitx) | Input method on | Input method left on (SDL2 can't turn it off without losing text); no caret rectangle |
/// | SDL3 | `SDL_TEXTINPUT_TYPE_TEXT` | `SDL_TEXTINPUT_TYPE_TEXT_PASSWORD_HIDDEN` or `..._VISIBLE`; what SDL3 doesn't pass on (Windows, macOS, X11) is handled as under SDL2 |
///
/// See the "Password fields: SDL2 and SDL3" section of the Text input and IME guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TextInputPurpose {
    /// Ordinary text; the input method is on (the default).
    #[default]
    Text,
    /// A password whose characters are hidden (drawn as bullets).
    PasswordHidden,
    /// A password whose characters are shown, after the user revealed it.
    PasswordVisible,
}

impl TextInputPurpose {
    /// Returns whether the text is a password, hidden or shown.
    ///
    /// # Returns
    ///
    /// `true` for [`TextInputPurpose::PasswordHidden`] and [`TextInputPurpose::PasswordVisible`].
    pub fn is_password(self) -> bool {
        !matches!(self, TextInputPurpose::Text)
    }
}

impl InputEvent {
    /// Creates a [`InputEvent::Wheel`] for a wheel that turns in whole steps.
    ///
    /// # Arguments
    ///
    /// * `delta` - How far it turned, horizontally and vertically.
    ///
    /// # Returns
    ///
    /// The event, with `precise` equal to `delta`.
    pub fn wheel(delta: Point) -> InputEvent {
        InputEvent::Wheel {
            delta,
            precise: Vector::from(delta),
        }
    }

    /// Creates a [`InputEvent::Wheel`] for a trackpad or smooth wheel that reports fractions of a
    /// step.
    ///
    /// # Arguments
    ///
    /// * `precise` - How far it scrolled, in wheel steps, with fractions.  A value that is not a
    ///   finite number is read as no movement.
    ///
    /// # Returns
    ///
    /// The event, with `delta` rounded toward zero, as `SDL` reports whole steps.
    pub fn precise_wheel(precise: Vector) -> InputEvent {
        let precise = if precise.is_finite() {
            precise
        } else {
            Vector::ZERO
        };

        InputEvent::Wheel {
            delta: Point::new(precise.x.trunc() as i32, precise.y.trunc() as i32),
            precise,
        }
    }

    /// The [`EventMask`] class this event belongs to.
    ///
    /// # Returns
    ///
    /// The class, or `None` for events that are never filtered: close requests, exposure,
    /// resizing, scale changes, preference changes, GPU resets and notification clicks keep the
    /// window alive and up to date.
    pub fn class(&self) -> Option<EventMask> {
        match self {
            InputEvent::Quit
            | InputEvent::Exposed
            | InputEvent::Resized(_)
            | InputEvent::ScaleChanged(_)
            | InputEvent::AccessibilityActivated(_)
            | InputEvent::AccessAction { .. }
            | InputEvent::ModifiersChanged(_)
            | InputEvent::FilesDropped { .. }
            | InputEvent::FilesHovered { .. }
            | InputEvent::RenderTargetsReset
            | InputEvent::RenderDeviceReset
            | InputEvent::PreferencesChanged(_)
            | InputEvent::TrayClicked { .. }
            | InputEvent::TrayDoubleClicked
            | InputEvent::TrayItemChosen { .. }
            | InputEvent::NotificationActivated { .. } => None,
            InputEvent::MouseDown { .. } | InputEvent::MouseUp { .. } => {
                Some(EventMask::POINTER_BUTTONS)
            }
            InputEvent::MouseMove { .. } => Some(EventMask::POINTER_MOTION | EventMask::HOVER),
            InputEvent::Wheel { .. } => Some(EventMask::SCROLL),
            InputEvent::Touch { .. } => Some(EventMask::TOUCH),
            InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } => Some(EventMask::KEYBOARD),
            InputEvent::Text(_) | InputEvent::Composition { .. } => Some(EventMask::TEXT),
            InputEvent::FocusChanged(_) => Some(EventMask::WINDOW),
            InputEvent::Wake => Some(EventMask::CUSTOM),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_and_repaint_events_are_never_filtered() {
        assert!(InputEvent::Quit.class().is_none());
        assert!(InputEvent::Exposed.class().is_none());
        assert!(InputEvent::Resized(Size { w: 1, h: 1 }).class().is_none());
        assert!(InputEvent::ScaleChanged(2.0).class().is_none());
        assert!(
            InputEvent::PreferencesChanged(crate::preferences::SystemPreferences::new())
                .class()
                .is_none()
        );
    }

    #[test]
    fn render_resets_are_never_filtered() {
        assert!(InputEvent::RenderTargetsReset.class().is_none());
        assert!(InputEvent::RenderDeviceReset.class().is_none());
    }

    #[test]
    fn input_events_map_to_their_mask_classes() {
        let down = InputEvent::KeyDown {
            key: Key::Tab,
            modifiers: Modifiers::empty(),
            repeat: false,
        };

        assert_eq!(down.class(), Some(EventMask::KEYBOARD));
        assert_eq!(InputEvent::Text("a".into()).class(), Some(EventMask::TEXT));
        assert_eq!(
            InputEvent::Composition {
                text: "に".into(),
                start: 1,
                length: 0
            }
            .class(),
            Some(EventMask::TEXT)
        );
        assert_eq!(InputEvent::Wake.class(), Some(EventMask::CUSTOM));
        assert_eq!(
            InputEvent::FocusChanged(true).class(),
            Some(EventMask::WINDOW)
        );
    }

    #[test]
    fn wheels_keep_whole_steps_and_fractions() {
        assert_eq!(
            InputEvent::wheel(Point { x: 0, y: -2 }),
            InputEvent::Wheel {
                delta: Point { x: 0, y: -2 },
                precise: Vector::new(0.0, -2.0)
            }
        );
        assert_eq!(
            InputEvent::precise_wheel(Vector::new(1.75, -0.25)),
            InputEvent::Wheel {
                delta: Point { x: 1, y: 0 },
                precise: Vector::new(1.75, -0.25)
            }
        );
        assert_eq!(
            InputEvent::precise_wheel(Vector::new(f32::NAN, 1.0)),
            InputEvent::wheel(Point { x: 0, y: 0 })
        );
    }

    #[test]
    fn touches_are_in_the_touch_class() {
        let touch = InputEvent::Touch {
            finger: 1,
            phase: TouchPhase::Down,
            position: Point { x: 3, y: 4 },
            device: TouchDevice::Direct,
        };

        assert_eq!(touch.class(), Some(EventMask::TOUCH));
        assert_eq!(
            InputEvent::wheel(Point { x: 0, y: 1 }).class(),
            Some(EventMask::SCROLL)
        );
    }

    #[test]
    fn modifiers_combine() {
        let m = Modifiers::SHIFT | Modifiers::GUI;

        assert!(m.contains(Modifiers::SHIFT));
        assert!(!m.intersects(Modifiers::CTRL | Modifiers::ALT));
    }
}
