// Input conversion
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

//! Converts `SDL3` input events, keys, modifiers and buttons to Pushrod's own types, and works
//! out which `SDL3` event types an event mask lets the backend disable.
//!
//! Touch: `SDL3` finger events become [`InputEvent::Touch`], placed in the window (touch screen)
//! or around the pointer (trackpad).  While touches are delivered, the mouse events `SDL3` makes
//! up from a touch screen are dropped, because the engine makes its own clicks from taps.  The
//! wheel's fractional distance is kept for smooth trackpad scrolling.
//!
//! Positions and sizes arrive in window coordinates and are converted to logical pixels (see
//! [`crate::units`]).

use crate::units::Unit;
use pushrod::event::EventMask;
use pushrod::geometry::{Point, Size, Vector};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton, TouchDevice, TouchPhase};
use sdl3::event::{Event, EventType, WindowEvent};
use sdl3::keyboard::{Keycode, Mod, Scancode};
use sdl3::mouse::MouseButton as SdlButton;
use sdl3::sys::events::SDL_EventType;
use sdl3::sys::keyboard::SDL_GetKeyFromScancode;
use sdl3::sys::keycode::SDL_Keymod;
use sdl3::sys::scancode::SDL_Scancode;
use sdl3::sys::touch::{
    SDL_GetTouchDeviceType, SDL_TOUCH_DEVICE_INDIRECT_ABSOLUTE, SDL_TOUCH_DEVICE_INDIRECT_RELATIVE,
    SDL_TOUCH_MOUSEID, SDL_TouchID,
};
use std::path::PathBuf;

/// The `SDL3` user event the run loop wakes on when another thread posts; it carries no data.
pub(crate) struct Wake;

/// Converts an `SDL3` keycode to a Pushrod [`Key`].
///
/// # Arguments
///
/// * `code` - The `SDL3` keycode.
///
/// # Returns
///
/// The key: a named key, `Char` for printable ASCII (lowercase), or `Other` with the raw code.
pub(crate) fn to_key(code: Keycode) -> Key {
    match code {
        Keycode::Tab => Key::Tab,
        Keycode::Return => Key::Return,
        Keycode::KpEnter => Key::KpEnter,
        Keycode::Escape => Key::Escape,
        Keycode::Application => Key::Menu,
        Keycode::Backspace => Key::Backspace,
        Keycode::Delete => Key::Delete,
        Keycode::Insert => Key::Insert,
        Keycode::Home => Key::Home,
        Keycode::End => Key::End,
        Keycode::PageUp => Key::PageUp,
        Keycode::PageDown => Key::PageDown,
        Keycode::Up => Key::Up,
        Keycode::Down => Key::Down,
        Keycode::Left => Key::Left,
        Keycode::Right => Key::Right,
        Keycode::F1 => Key::F(1),
        Keycode::F2 => Key::F(2),
        Keycode::F3 => Key::F(3),
        Keycode::F4 => Key::F(4),
        Keycode::F5 => Key::F(5),
        Keycode::F6 => Key::F(6),
        Keycode::F7 => Key::F(7),
        Keycode::F8 => Key::F(8),
        Keycode::F9 => Key::F(9),
        Keycode::F10 => Key::F(10),
        Keycode::F11 => Key::F(11),
        Keycode::F12 => Key::F(12),
        other => to_unnamed_key(other as u32),
    }
}

/// Converts the code of a key without a name of its own.
///
/// # Arguments
///
/// * `code` - The raw `SDL3` keycode.
///
/// # Returns
///
/// `Char` for printable ASCII (lowercase), or `Other` with the code.
fn to_unnamed_key(code: u32) -> Key {
    match code {
        0x20..=0x7e => Key::Char((code as u8 as char).to_ascii_lowercase()),
        code => Key::Other(code),
    }
}

/// Converts the key of a key event.  The `sdl3` crate knows only the keycodes `SDL3` names, so a
/// key such as `é` arrives without one, and the keyboard layout is asked for it.
///
/// # Arguments
///
/// * `keycode` - The event's keycode.
/// * `scancode` - The event's physical key.
/// * `keymod` - The modifier keys held.
///
/// # Returns
///
/// The key, or `None` if the event names none.
fn event_key(keycode: Option<Keycode>, scancode: Option<Scancode>, keymod: Mod) -> Option<Key> {
    if let Some(code) = keycode {
        return Some(to_key(code));
    }

    // SAFETY: `SDL_GetKeyFromScancode` only reads the keyboard layout, for any scancode.
    let code = unsafe {
        SDL_GetKeyFromScancode(
            SDL_Scancode(scancode? as i32),
            SDL_Keymod(keymod.bits()),
            true,
        )
    };

    (code.0 != 0).then(|| to_unnamed_key(code.0))
}

/// Converts `SDL3` modifier flags to Pushrod [`Modifiers`], merging left and right keys.  Caps
/// Lock being on (`KMOD_CAPS`) becomes [`Modifiers::CAPS_LOCK`].
///
/// # Arguments
///
/// * `keymod` - The `SDL3` modifier flags.
///
/// # Returns
///
/// The modifiers.
pub(crate) fn to_modifiers(keymod: Mod) -> Modifiers {
    let mut out = Modifiers::empty();

    if keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) {
        out |= Modifiers::SHIFT;
    }

    if keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) {
        out |= Modifiers::CTRL;
    }

    if keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) {
        out |= Modifiers::ALT;
    }

    if keymod.intersects(Mod::LGUIMOD | Mod::RGUIMOD) {
        out |= Modifiers::GUI;
    }

    if keymod.intersects(Mod::CAPSMOD) {
        out |= Modifiers::CAPS_LOCK;
    }

    out
}

/// Converts an `SDL3` mouse button to a Pushrod [`MouseButton`].
///
/// # Arguments
///
/// * `button` - The `SDL3` button.
///
/// # Returns
///
/// The button; `X1` and `X2` become `Other(1)` and `Other(2)`, an unknown button `Other(0)`.
pub(crate) fn to_button(button: SdlButton) -> MouseButton {
    match button {
        SdlButton::Left => MouseButton::Left,
        SdlButton::Middle => MouseButton::Middle,
        SdlButton::Right => MouseButton::Right,
        SdlButton::X1 => MouseButton::Other(1),
        SdlButton::X2 => MouseButton::Other(2),
        SdlButton::Unknown => MouseButton::Other(0),
    }
}

/// Converts an `SDL3` event to an [`InputEvent`].
///
/// # Arguments
///
/// * `event` - The `SDL3` event.
/// * `unit` - The window's unit.
///
/// # Returns
///
/// The input event, or `None` for an event Pushrod does not use.
pub(crate) fn to_input_event(event: Event, unit: Unit) -> Option<InputEvent> {
    Some(match event {
        Event::Quit { .. } => InputEvent::Quit,
        Event::Window { win_event, .. } => match win_event {
            WindowEvent::Exposed => InputEvent::Exposed,
            WindowEvent::Resized(w, h) => {
                InputEvent::Resized(unit.to_logical_size(w.max(0) as u32, h.max(0) as u32))
            }
            // `SDL3` is told not to add a `Quit` of its own (see `SdlContext::new`).
            WindowEvent::CloseRequested => InputEvent::Quit,
            WindowEvent::FocusGained => InputEvent::FocusChanged(true),
            WindowEvent::FocusLost => InputEvent::FocusChanged(false),
            _ => return None,
        },
        Event::MouseButtonDown {
            x,
            y,
            mouse_btn,
            clicks,
            ..
        } => InputEvent::MouseDown {
            position: unit.to_logical_point(x, y),
            button: to_button(mouse_btn),
            clicks,
        },
        Event::MouseButtonUp {
            x,
            y,
            mouse_btn,
            clicks,
            ..
        } => InputEvent::MouseUp {
            position: unit.to_logical_point(x, y),
            button: to_button(mouse_btn),
            clicks,
        },
        Event::MouseMotion { x, y, .. } => InputEvent::MouseMove {
            position: unit.to_logical_point(x, y),
        },
        Event::MouseWheel {
            x,
            y,
            integer_x,
            integer_y,
            ..
        } => to_wheel(Point::new(integer_x, integer_y), Vector::new(x, y)),
        Event::KeyDown {
            keycode,
            scancode,
            keymod,
            repeat,
            ..
        } => InputEvent::KeyDown {
            key: event_key(keycode, scancode, keymod)?,
            modifiers: to_modifiers(keymod),
            repeat,
        },
        Event::KeyUp {
            keycode,
            scancode,
            keymod,
            ..
        } => InputEvent::KeyUp {
            key: event_key(keycode, scancode, keymod)?,
            modifiers: to_modifiers(keymod),
        },
        Event::TextInput { text, .. } => InputEvent::Text(text),
        Event::TextEditing {
            text,
            start,
            length,
            ..
        } => InputEvent::Composition {
            text,
            start,
            length,
        },
        Event::RenderTargetsReset { .. } => InputEvent::RenderTargetsReset,
        Event::RenderDeviceReset { .. } => InputEvent::RenderDeviceReset,
        other if other.as_user_event_type::<Wake>().is_some() => InputEvent::Wake,
        _ => return None,
    })
}

/// Builds a wheel event, keeping fractions.  A distance that isn't a number (no real device
/// reports one) falls back to the whole steps.
///
/// # Arguments
///
/// * `delta` - The whole steps.
/// * `precise` - The fractional distance.
///
/// # Returns
///
/// The [`InputEvent::Wheel`].
pub(crate) fn to_wheel(delta: Point, precise: Vector) -> InputEvent {
    let precise = if !precise.is_finite() {
        Vector::from(delta)
    } else {
        precise
    };

    InputEvent::Wheel { delta, precise }
}

/// What converting a batch of events needs to know about the window.
pub(crate) struct InputContext<'a> {
    /// Where the pointer is now: the drop position, and the center of trackpad fingers.
    pub pointer: Point,
    /// The window's size in logical pixels, to place fingers.
    pub window: Size,
    /// The window's unit, to convert positions and sizes.
    pub unit: Unit,
    /// Whether touches are delivered ([`EventMask::TOUCH`] is on).  While they are, mouse
    /// events `SDL3` makes up from a touch screen are dropped.
    pub touch: bool,
    /// Tells a touch screen from a trackpad, by `SDL3` touch device ID.
    pub device: &'a dyn Fn(u64) -> TouchDevice,
}

impl InputContext<'_> {
    /// Places a finger in the window.  A touch screen's normalized position is scaled to the
    /// window; a trackpad's is placed around the pointer, so the middle of the pad is the
    /// pointer.
    ///
    /// # Arguments
    ///
    /// * `device` - The kind of surface.
    /// * `x`, `y` - The finger's normalized position, `0.0` to `1.0`.
    ///
    /// # Returns
    ///
    /// The position in window coordinates.
    fn place(&self, device: TouchDevice, x: f32, y: f32) -> Point {
        let (w, h) = (self.window.w as f32, self.window.h as f32);
        let (x, y) = (
            if x.is_finite() { x } else { 0.0 },
            if y.is_finite() { y } else { 0.0 },
        );

        match device {
            TouchDevice::Indirect => Point::new(
                self.pointer
                    .x
                    .saturating_add(((x - 0.5) * w).round() as i32),
                self.pointer
                    .y
                    .saturating_add(((y - 0.5) * h).round() as i32),
            ),
            _ => Point::new((x * w).round() as i32, (y * h).round() as i32),
        }
    }

    /// Converts an `SDL3` finger event.
    ///
    /// # Arguments
    ///
    /// * `phase` - Down, moved, up, or cancelled.
    /// * `touch_id` - The touch device.
    /// * `finger_id` - The finger.
    /// * `x`, `y` - The finger's normalized position.
    ///
    /// # Returns
    ///
    /// The [`InputEvent::Touch`].
    fn finger(
        &self,
        phase: TouchPhase,
        touch_id: u64,
        finger_id: u64,
        x: f32,
        y: f32,
    ) -> InputEvent {
        let device = (self.device)(touch_id);

        InputEvent::Touch {
            finger: finger_id,
            phase,
            position: self.place(device, x, y),
            device,
        }
    }
}

/// Asks `SDL3` what kind of surface a touch device is.
///
/// # Arguments
///
/// * `touch_id` - The `SDL3` touch device ID.
///
/// # Returns
///
/// [`TouchDevice::Direct`] for a touch screen (and for a device `SDL3` cannot name),
/// [`TouchDevice::Indirect`] for a trackpad.
pub(crate) fn touch_device_type(touch_id: u64) -> TouchDevice {
    // SAFETY: `SDL_GetTouchDeviceType` only reads SDL's list of touch devices and returns
    // `SDL_TOUCH_DEVICE_INVALID` for an unknown ID; it is called on the thread that polls events.
    match unsafe { SDL_GetTouchDeviceType(SDL_TouchID(touch_id)) } {
        SDL_TOUCH_DEVICE_INDIRECT_ABSOLUTE | SDL_TOUCH_DEVICE_INDIRECT_RELATIVE => {
            TouchDevice::Indirect
        }
        _ => TouchDevice::Direct,
    }
}

/// Returns whether a mouse event is one `SDL3` made up from a touch screen.
///
/// # Arguments
///
/// * `event` - The event.
///
/// # Returns
///
/// `true` for a mouse event whose mouse is the touch screen.
fn is_made_from_touch(event: &Event) -> bool {
    match event {
        Event::MouseMotion { which, .. }
        | Event::MouseButtonDown { which, .. }
        | Event::MouseButtonUp { which, .. }
        | Event::MouseWheel { which, .. } => *which == SDL_TOUCH_MOUSEID.0,
        _ => false,
    }
}

/// The number `SDL3` gives the event that says where a drag of files from the system is.
pub(crate) const DROP_POSITION: u32 = SDL_EventType::DROP_POSITION.0;

/// Keeps a drag's position and window, which the `sdl3` crate leaves out, as a user event.
/// `SDL3` gives [`DROP_POSITION`] to no user event.
///
/// # Arguments
///
/// * `window_id` - The window the drag is over.
/// * `x` - Horizontal position in the window.
/// * `y` - Vertical position in the window.
///
/// # Returns
///
/// The event.  The pointers carry the bits of the coordinates and are never followed.
pub(crate) fn hovered_event(window_id: u32, x: f32, y: f32) -> Event {
    let carry = |value: f32| std::ptr::without_provenance_mut(value.to_bits() as usize);

    Event::User {
        timestamp: 0,
        window_id,
        type_: DROP_POSITION,
        code: 0,
        data1: carry(x),
        data2: carry(y),
    }
}

/// Converts a batch of `SDL3` events, gathering the files of each drop into one
/// [`InputEvent::FilesDropped`], and converting finger events to [`InputEvent::Touch`].
///
/// `SDL3` reports a drop as `DropBegin`, one `DropFile` per file, then `DropComplete`; the `sdl3`
/// crate leaves out the position, so the pointer position is supplied by the caller.
///
/// # Arguments
///
/// * `events` - The `SDL3` events, in order.
/// * `context` - The pointer position, the window size, and how to treat touches.
/// * `pending` - The files of a drop still in progress; kept between calls because a drop can
///   span two polls.
///
/// # Returns
///
/// The input events, with a `FilesDropped` at each `DropComplete`.
pub(crate) fn to_input_events(
    events: impl IntoIterator<Item = Event>,
    context: &InputContext<'_>,
    pending: &mut Vec<PathBuf>,
) -> Vec<InputEvent> {
    let pointer = context.pointer;
    let mut out = Vec::new();

    for event in events {
        match event {
            // The engine makes its own clicks from taps, and scrolls on a drag.
            ref mouse if context.touch && is_made_from_touch(mouse) => {}
            Event::FingerDown {
                touch_id,
                finger_id,
                x,
                y,
                ..
            } => out.push(context.finger(TouchPhase::Down, touch_id, finger_id, x, y)),
            Event::FingerMotion {
                touch_id,
                finger_id,
                x,
                y,
                ..
            } => out.push(context.finger(TouchPhase::Moved, touch_id, finger_id, x, y)),
            Event::FingerUp {
                touch_id,
                finger_id,
                x,
                y,
                ..
            } => out.push(context.finger(TouchPhase::Up, touch_id, finger_id, x, y)),
            Event::FingerCanceled {
                touch_id,
                finger_id,
                x,
                y,
                ..
            } => out.push(context.finger(TouchPhase::Cancelled, touch_id, finger_id, x, y)),
            Event::User {
                type_,
                data1,
                data2,
                ..
            } if type_ == DROP_POSITION => {
                let read = |data: *mut std::ffi::c_void| f32::from_bits(data.addr() as u32);

                out.push(InputEvent::FilesHovered {
                    position: Some(context.unit.to_logical_point(read(data1), read(data2))),
                });
            }
            Event::DropBegin { .. } => pending.clear(),
            Event::DropFile { filename, .. } => pending.push(PathBuf::from(filename)),
            Event::DropComplete { .. } => {
                // Also how `SDL3` says the drag left the window: then there are no files.
                if pending.is_empty() {
                    out.push(InputEvent::FilesHovered { position: None });
                } else {
                    out.push(InputEvent::FilesDropped {
                        position: pointer,
                        paths: std::mem::take(pending),
                    });
                }
            }
            other => out.extend(to_input_event(other, context.unit)),
        }
    }

    out
}

/// Works out the modifier keys held from the state of individual keys.
///
/// # Arguments
///
/// * `pressed` - Tells whether a key is held.
///
/// # Returns
///
/// The modifiers held (left and right keys are not distinguished).
pub(crate) fn scancode_modifiers(pressed: impl Fn(Scancode) -> bool) -> Modifiers {
    let any = |a: Scancode, b: Scancode| pressed(a) || pressed(b);
    let mut held = Modifiers::empty();

    held.set(Modifiers::SHIFT, any(Scancode::LShift, Scancode::RShift));
    held.set(Modifiers::CTRL, any(Scancode::LCtrl, Scancode::RCtrl));
    held.set(Modifiers::ALT, any(Scancode::LAlt, Scancode::RAlt));
    held.set(Modifiers::GUI, any(Scancode::LGui, Scancode::RGui));
    held
}

/// Puts an [`InputEvent::ModifiersChanged`] before each mouse press.
///
/// # Arguments
///
/// * `events` - The input events, in order.
/// * `held` - The modifier keys held.
///
/// # Returns
///
/// The events with the modifiers reported ahead of every `MouseDown`.
pub(crate) fn with_modifiers(events: Vec<InputEvent>, held: Modifiers) -> Vec<InputEvent> {
    let mut out = Vec::with_capacity(events.len() + 1);

    for event in events {
        if matches!(event, InputEvent::MouseDown { .. }) {
            out.push(InputEvent::ModifiersChanged(held));
        }

        out.push(event);
    }

    out
}

/// Returns the `SDL3` event types that feed only classes outside `mask`, and so can be disabled
/// in `SDL3` itself.
///
/// `Quit` and window events are never disabled: close requests are always delivered, and window
/// exposure and resizing keep the display up to date.
///
/// # Arguments
///
/// * `mask` - The run loop's event mask.
///
/// # Returns
///
/// The event types to disable.
pub(crate) fn types_to_disable(mask: EventMask) -> Vec<EventType> {
    let mut types = Vec::new();

    if !mask.contains(EventMask::POINTER_BUTTONS) {
        types.extend([EventType::MouseButtonDown, EventType::MouseButtonUp]);
    }

    // Hover is derived from motion, so motion is needed while either class is wanted.
    if !mask.intersects(EventMask::POINTER_MOTION | EventMask::HOVER) {
        types.push(EventType::MouseMotion);
    }

    if !mask.contains(EventMask::SCROLL) {
        types.push(EventType::MouseWheel);
    }

    if !mask.contains(EventMask::TOUCH) {
        types.extend([
            EventType::FingerDown,
            EventType::FingerUp,
            EventType::FingerMotion,
            EventType::FingerCanceled,
        ]);
    }

    if !mask.contains(EventMask::KEYBOARD) {
        types.extend([EventType::KeyDown, EventType::KeyUp]);
    }

    if !mask.contains(EventMask::TEXT) {
        types.extend([EventType::TextInput, EventType::TextEditing]);
    }

    types
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 200 x 100 window with touches on; touch ID 7 is a trackpad, every other a touch screen.
    fn context(pointer: Point) -> InputContext<'static> {
        InputContext {
            pointer,
            window: Size::new(200, 100),
            unit: Unit::ONE,
            touch: true,
            device: &|id| {
                if id == 7 {
                    TouchDevice::Indirect
                } else {
                    TouchDevice::Direct
                }
            },
        }
    }

    fn finger_down(touch_id: u64, x: f32, y: f32) -> Event {
        Event::FingerDown {
            timestamp: 0,
            touch_id,
            finger_id: 3,
            x,
            y,
            dx: 0.0,
            dy: 0.0,
            pressure: 1.0,
            window_id: 0,
        }
    }

    #[test]
    fn touch_screen_fingers_are_placed_in_the_window() {
        let out = to_input_events(
            [
                finger_down(1, 0.25, 0.5),
                Event::FingerMotion {
                    timestamp: 0,
                    touch_id: 1,
                    finger_id: 3,
                    x: 0.5,
                    y: 0.5,
                    dx: 0.25,
                    dy: 0.0,
                    pressure: 1.0,
                    window_id: 0,
                },
                Event::FingerUp {
                    timestamp: 0,
                    touch_id: 1,
                    finger_id: 3,
                    x: 1.0,
                    y: f32::NAN,
                    dx: 0.0,
                    dy: 0.0,
                    pressure: 0.0,
                    window_id: 0,
                },
            ],
            &context(Point { x: 0, y: 0 }),
            &mut Vec::new(),
        );
        let touch = |phase, x, y| InputEvent::Touch {
            finger: 3,
            phase,
            position: Point { x, y },
            device: TouchDevice::Direct,
        };

        assert_eq!(
            out,
            vec![
                touch(TouchPhase::Down, 50, 50),
                touch(TouchPhase::Moved, 100, 50),
                touch(TouchPhase::Up, 200, 0),
            ]
        );
    }

    #[test]
    fn trackpad_fingers_are_placed_around_the_pointer() {
        let out = to_input_events(
            [finger_down(7, 0.5, 0.75)],
            &context(Point { x: 60, y: 40 }),
            &mut Vec::new(),
        );

        assert_eq!(
            out,
            vec![InputEvent::Touch {
                finger: 3,
                phase: TouchPhase::Down,
                position: Point { x: 60, y: 65 },
                device: TouchDevice::Indirect,
            }]
        );
    }

    #[test]
    fn mouse_events_made_up_from_touches_are_dropped_while_touches_arrive() {
        let synthetic = || Event::MouseButtonDown {
            timestamp: 0,
            window_id: 0,
            which: SDL_TOUCH_MOUSEID.0,
            mouse_btn: SdlButton::Left,
            clicks: 1,
            x: 5.0,
            y: 6.0,
        };
        let mut without_touch = context(Point { x: 0, y: 0 });

        assert!(
            to_input_events(
                [synthetic()],
                &context(Point { x: 0, y: 0 }),
                &mut Vec::new()
            )
            .is_empty()
        );

        without_touch.touch = false;
        assert_eq!(
            to_input_events([synthetic()], &without_touch, &mut Vec::new()).len(),
            1
        );
    }

    /// A wheel event of `x`, `y`, which completes `integer_x`, `integer_y` whole steps.
    fn wheel(x: f32, y: f32, integer_x: i32, integer_y: i32) -> Event {
        Event::MouseWheel {
            timestamp: 0,
            window_id: 0,
            which: 0,
            x,
            y,
            direction: sdl3::mouse::MouseWheelDirection::Normal,
            mouse_x: 0.0,
            mouse_y: 0.0,
            integer_x,
            integer_y,
        }
    }

    #[test]
    fn the_wheel_keeps_fractions() {
        assert_eq!(
            to_input_event(wheel(0.0, -1.375, 0, -1), Unit::ONE),
            Some(InputEvent::Wheel {
                delta: Point { x: 0, y: -1 },
                precise: Vector::new(0.0, -1.375)
            })
        );
        assert_eq!(
            to_input_event(wheel(0.0, 2.0, 0, 2), Unit::ONE),
            Some(InputEvent::wheel(Point { x: 0, y: 2 }))
        );
        assert_eq!(
            to_input_event(wheel(0.0, f32::NAN, 0, 1), Unit::ONE),
            Some(InputEvent::wheel(Point { x: 0, y: 1 }))
        );
    }

    #[test]
    fn positions_and_sizes_are_converted_to_logical_pixels() {
        let motion = Event::MouseMotion {
            timestamp: 0,
            window_id: 0,
            which: 0,
            mousestate: sdl3::mouse::MouseState::from_sdl_state(0),
            x: 31.9,
            y: 60.5,
            xrel: 0.0,
            yrel: 0.0,
        };
        let resized = Event::Window {
            timestamp: 0,
            window_id: 0,
            win_event: WindowEvent::Resized(800, 600),
        };
        let unit = Unit::new(2.0);

        assert_eq!(
            to_input_event(motion, unit),
            Some(InputEvent::MouseMove {
                position: Point::new(15, 30)
            })
        );
        assert_eq!(
            to_input_event(resized, unit),
            Some(InputEvent::Resized(Size::new(400, 300)))
        );
    }

    #[test]
    fn a_cancelled_finger_is_reported_as_cancelled() {
        let cancelled = Event::FingerCanceled {
            timestamp: 0,
            touch_id: 1,
            finger_id: 3,
            x: 0.5,
            y: 0.5,
            dx: 0.0,
            dy: 0.0,
            pressure: 0.0,
            window_id: 0,
        };

        assert_eq!(
            to_input_events([cancelled], &context(Point { x: 0, y: 0 }), &mut Vec::new()),
            vec![InputEvent::Touch {
                finger: 3,
                phase: TouchPhase::Cancelled,
                position: Point { x: 100, y: 50 },
                device: TouchDevice::Direct,
            }]
        );
    }

    #[test]
    fn masking_touch_disables_finger_events() {
        let types = types_to_disable(EventMask::ALL & !EventMask::TOUCH);

        assert!(types.contains(&EventType::FingerDown));
        assert!(types.contains(&EventType::FingerMotion));
        assert!(types.contains(&EventType::FingerUp));
        assert!(types.contains(&EventType::FingerCanceled));
        assert!(!types.contains(&EventType::MouseWheel));
    }

    #[test]
    fn held_modifiers_are_read_from_individual_keys() {
        let held = scancode_modifiers(|code| matches!(code, Scancode::RShift | Scancode::LGui));

        assert_eq!(held, Modifiers::SHIFT | Modifiers::GUI);
        assert_eq!(scancode_modifiers(|_| false), Modifiers::empty());
    }

    #[test]
    fn modifiers_are_reported_before_each_press() {
        let down = InputEvent::MouseDown {
            position: Point { x: 1, y: 2 },
            button: MouseButton::Left,
            clicks: 1,
        };
        let out = with_modifiers(vec![InputEvent::Exposed, down.clone()], Modifiers::CTRL);

        assert_eq!(
            out,
            vec![
                InputEvent::Exposed,
                InputEvent::ModifiersChanged(Modifiers::CTRL),
                down
            ]
        );
    }

    #[test]
    fn editing_keys_are_named() {
        assert_eq!(to_key(Keycode::Insert), Key::Insert);
        assert_eq!(to_key(Keycode::Delete), Key::Delete);
        assert_eq!(to_key(Keycode::Backspace), Key::Backspace);
    }

    #[test]
    fn all_classes_disable_no_sdl_types() {
        assert!(types_to_disable(EventMask::ALL).is_empty());
    }

    #[test]
    fn hover_keeps_motion_enabled_but_neither_disables_it() {
        let without_motion = EventMask::ALL & !EventMask::POINTER_MOTION;
        let without_either = without_motion & !EventMask::HOVER;

        assert!(!types_to_disable(without_motion).contains(&EventType::MouseMotion));
        assert!(types_to_disable(without_either).contains(&EventType::MouseMotion));
    }

    #[test]
    fn an_empty_mask_disables_input_but_never_quit_or_window_events() {
        let types = types_to_disable(EventMask::NONE);

        for expected in [
            EventType::MouseButtonDown,
            EventType::MouseButtonUp,
            EventType::MouseWheel,
            EventType::KeyDown,
            EventType::KeyUp,
            EventType::TextInput,
        ] {
            assert!(types.contains(&expected));
        }

        assert!(!types.contains(&EventType::Quit));
        assert!(!types.contains(&EventType::WindowCloseRequested));
    }

    #[test]
    fn dropped_files_arrive_as_one_event_at_the_pointer() {
        let mut pending = Vec::new();
        let events = vec![
            Event::DropBegin {
                timestamp: 0,
                window_id: 0,
            },
            Event::DropFile {
                timestamp: 0,
                window_id: 0,
                filename: "/tmp/a.txt".to_string(),
            },
            Event::DropFile {
                timestamp: 0,
                window_id: 0,
                filename: "/tmp/b.txt".to_string(),
            },
            Event::DropComplete {
                timestamp: 0,
                window_id: 0,
            },
        ];
        let out = to_input_events(events, &context(Point { x: 5, y: 6 }), &mut pending);

        assert_eq!(
            out,
            vec![InputEvent::FilesDropped {
                position: Point { x: 5, y: 6 },
                paths: vec![PathBuf::from("/tmp/a.txt"), PathBuf::from("/tmp/b.txt")],
            }]
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn a_drag_of_files_keeps_its_position() {
        let out = to_input_events(
            [hovered_event(3, 12.0, 34.0)],
            &context(Point { x: 0, y: 0 }),
            &mut Vec::new(),
        );

        assert_eq!(
            out,
            vec![InputEvent::FilesHovered {
                position: Some(Point { x: 12, y: 34 }),
            }]
        );
    }

    #[test]
    fn a_drop_split_across_polls_is_joined_and_an_empty_one_ends_the_drag() {
        let mut pending = Vec::new();
        let file = Event::DropFile {
            timestamp: 0,
            window_id: 0,
            filename: "x".to_string(),
        };
        let complete = || Event::DropComplete {
            timestamp: 0,
            window_id: 0,
        };

        assert!(to_input_events([file], &context(Point { x: 0, y: 0 }), &mut pending).is_empty());
        assert_eq!(
            to_input_events([complete()], &context(Point { x: 0, y: 0 }), &mut pending).len(),
            1
        );
        // With no files, the drag only left the window.
        assert_eq!(
            to_input_events([complete()], &context(Point { x: 0, y: 0 }), &mut pending),
            vec![InputEvent::FilesHovered { position: None }]
        );
    }

    #[test]
    fn input_method_events_convert() {
        let editing = Event::TextEditing {
            timestamp: 0,
            window_id: 0,
            text: "にほん".to_string(),
            start: 2,
            length: 1,
        };
        let commit = Event::TextInput {
            timestamp: 0,
            window_id: 0,
            text: "日本".to_string(),
        };

        assert_eq!(
            to_input_event(editing, Unit::ONE),
            Some(InputEvent::Composition {
                text: "にほん".to_string(),
                start: 2,
                length: 1
            })
        );
        assert_eq!(
            to_input_event(commit, Unit::ONE),
            Some(InputEvent::Text("日本".to_string()))
        );
    }

    #[test]
    fn keys_map_to_named_and_printable_keys() {
        assert_eq!(to_key(Keycode::Tab), Key::Tab);
        assert_eq!(to_key(Keycode::KpEnter), Key::KpEnter);
        assert_eq!(to_key(Keycode::A), Key::Char('a'));
        assert_eq!(to_key(Keycode::Period), Key::Char('.'));
        assert_eq!(to_key(Keycode::F5), Key::F(5));
    }

    #[test]
    fn modifiers_merge_left_and_right() {
        assert_eq!(to_modifiers(Mod::NOMOD), Modifiers::empty());
        assert_eq!(
            to_modifiers(Mod::RSHIFTMOD | Mod::LGUIMOD),
            Modifiers::SHIFT | Modifiers::GUI
        );
        assert_eq!(to_modifiers(Mod::CAPSMOD), Modifiers::CAPS_LOCK);
    }

    #[test]
    fn mouse_and_window_events_convert() {
        let down = Event::MouseButtonDown {
            timestamp: 0,
            window_id: 0,
            which: 0,
            mouse_btn: SdlButton::Left,
            clicks: 2,
            x: 5.0,
            y: 6.0,
        };

        assert_eq!(
            to_input_event(down, Unit::ONE),
            Some(InputEvent::MouseDown {
                position: Point::new(5, 6),
                button: MouseButton::Left,
                clicks: 2
            })
        );
        assert_eq!(
            to_input_event(Event::Quit { timestamp: 0 }, Unit::ONE),
            Some(InputEvent::Quit)
        );
        assert_eq!(
            to_input_event(
                Event::Window {
                    timestamp: 0,
                    window_id: 0,
                    win_event: WindowEvent::CloseRequested
                },
                Unit::ONE
            ),
            Some(InputEvent::Quit)
        );
    }

    #[test]
    fn gpu_resets_are_translated_and_never_masked() {
        assert_eq!(
            to_input_event(Event::RenderTargetsReset { timestamp: 0 }, Unit::ONE),
            Some(InputEvent::RenderTargetsReset)
        );
        assert_eq!(
            to_input_event(Event::RenderDeviceReset { timestamp: 0 }, Unit::ONE),
            Some(InputEvent::RenderDeviceReset)
        );

        let disabled = types_to_disable(EventMask::NONE);

        assert!(!disabled.contains(&EventType::RenderTargetsReset));
        assert!(!disabled.contains(&EventType::RenderDeviceReset));
    }
}
