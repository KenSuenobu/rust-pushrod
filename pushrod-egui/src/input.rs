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

//! Translates Pushrod's input to egui's, and egui's cursors to Pushrod's pointer shapes.

use egui::CursorIcon;
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::pointer::PointerShape;

/// A clipboard key combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clipboard {
    /// Copy the selection.
    Copy,
    /// Copy the selection and delete it.
    Cut,
    /// Insert the clipboard's text.
    Paste,
}

/// Returns the clipboard command a key press stands for: Command (macOS) or Ctrl with C, X, or V,
/// and elsewhere Ctrl+Insert, Shift+Delete, and Shift+Insert too.
///
/// # Arguments
///
/// * `key` - The key.
/// * `modifiers` - The modifiers held.
///
/// # Returns
///
/// The command, or `None`.
pub(crate) fn clipboard(key: Key, modifiers: Modifiers) -> Option<Clipboard> {
    let egui = translate_modifiers(modifiers);

    if egui.command && !egui.alt {
        match key {
            Key::Char('c') => return Some(Clipboard::Copy),
            Key::Char('x') => return Some(Clipboard::Cut),
            Key::Char('v') => return Some(Clipboard::Paste),
            _ => {}
        }
    }

    if cfg!(target_os = "macos") {
        return None;
    }

    match key {
        Key::Insert if egui.command_only() => Some(Clipboard::Copy),
        Key::Delete if egui.shift_only() => Some(Clipboard::Cut),
        Key::Insert if egui.shift_only() => Some(Clipboard::Paste),
        _ => None,
    }
}

/// Translates the modifiers held.
///
/// # Arguments
///
/// * `modifiers` - Pushrod's modifiers.
///
/// # Returns
///
/// egui's modifiers.
pub(crate) fn translate_modifiers(modifiers: Modifiers) -> egui::Modifiers {
    let mac = cfg!(target_os = "macos");
    let ctrl = modifiers.contains(Modifiers::CTRL);
    let mac_cmd = mac && modifiers.contains(Modifiers::GUI);

    egui::Modifiers {
        alt: modifiers.contains(Modifiers::ALT),
        ctrl,
        shift: modifiers.contains(Modifiers::SHIFT),
        mac_cmd,
        command: if mac { mac_cmd } else { ctrl },
    }
}

/// Translates a key.
///
/// # Arguments
///
/// * `key` - Pushrod's key.
///
/// # Returns
///
/// egui's key, or `None` for one egui has no name for.
pub(crate) fn translate_key(key: Key) -> Option<egui::Key> {
    Some(match key {
        Key::Char(c) => return egui::Key::from_name(&c.to_uppercase().to_string()),
        Key::F(n) => return egui::Key::from_name(&format!("F{n}")),
        Key::Tab => egui::Key::Tab,
        Key::Return | Key::KpEnter => egui::Key::Enter,
        Key::Escape => egui::Key::Escape,
        Key::Backspace => egui::Key::Backspace,
        Key::Delete => egui::Key::Delete,
        Key::Insert => egui::Key::Insert,
        Key::Home => egui::Key::Home,
        Key::End => egui::Key::End,
        Key::PageUp => egui::Key::PageUp,
        Key::PageDown => egui::Key::PageDown,
        Key::Up => egui::Key::ArrowUp,
        Key::Down => egui::Key::ArrowDown,
        Key::Left => egui::Key::ArrowLeft,
        Key::Right => egui::Key::ArrowRight,
        _ => return None,
    })
}

/// Translates a mouse button.
///
/// # Arguments
///
/// * `button` - Pushrod's button.
///
/// # Returns
///
/// egui's button, or `None` for an extra button, whose number depends on the backend.
pub(crate) fn translate_button(button: MouseButton) -> Option<egui::PointerButton> {
    match button {
        MouseButton::Left => Some(egui::PointerButton::Primary),
        MouseButton::Right => Some(egui::PointerButton::Secondary),
        MouseButton::Middle => Some(egui::PointerButton::Middle),
        _ => None,
    }
}

/// Translates the cursor egui asks for.
///
/// # Arguments
///
/// * `icon` - egui's cursor.
///
/// # Returns
///
/// The pointer shape, or `None` for the `Widget`'s own.
pub(crate) fn translate_cursor(icon: CursorIcon) -> Option<PointerShape> {
    Some(match icon {
        // Pushrod has no shape for "none": the pointer stays as it is.
        CursorIcon::Default | CursorIcon::None => return None,
        CursorIcon::ContextMenu => PointerShape::Arrow,
        CursorIcon::Help => PointerShape::Help,
        CursorIcon::PointingHand | CursorIcon::Alias => PointerShape::Link,
        CursorIcon::Progress => PointerShape::Progress,
        CursorIcon::Wait => PointerShape::Wait,
        CursorIcon::Cell => PointerShape::Cell,
        CursorIcon::Crosshair => PointerShape::Crosshair,
        CursorIcon::Text | CursorIcon::VerticalText => PointerShape::Text,
        CursorIcon::Copy => PointerShape::Copy,
        CursorIcon::Move | CursorIcon::AllScroll => PointerShape::Move,
        CursorIcon::NoDrop => PointerShape::NoDrop,
        CursorIcon::NotAllowed => PointerShape::NotAllowed,
        CursorIcon::Grab => PointerShape::Grab,
        CursorIcon::Grabbing => PointerShape::Grabbing,
        CursorIcon::ResizeHorizontal | CursorIcon::ResizeEast | CursorIcon::ResizeWest => {
            PointerShape::ResizeEW
        }
        CursorIcon::ResizeVertical | CursorIcon::ResizeNorth | CursorIcon::ResizeSouth => {
            PointerShape::ResizeNS
        }
        CursorIcon::ResizeNeSw | CursorIcon::ResizeNorthEast | CursorIcon::ResizeSouthWest => {
            PointerShape::ResizeNESW
        }
        CursorIcon::ResizeNwSe | CursorIcon::ResizeNorthWest | CursorIcon::ResizeSouthEast => {
            PointerShape::ResizeNWSE
        }
        CursorIcon::ResizeColumn => PointerShape::ColumnResize,
        CursorIcon::ResizeRow => PointerShape::RowResize,
        CursorIcon::ZoomIn => PointerShape::ZoomIn,
        CursorIcon::ZoomOut => PointerShape::ZoomOut,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The modifier of clipboard shortcuts on this platform.
    const COMMAND: Modifiers = if cfg!(target_os = "macos") {
        Modifiers::GUI
    } else {
        Modifiers::CTRL
    };

    #[test]
    fn letters_digits_symbols_and_function_keys_have_egui_names() {
        for (key, egui) in [
            (Key::Char('a'), egui::Key::A),
            (Key::Char('7'), egui::Key::Num7),
            (Key::Char(' '), egui::Key::Space),
            (Key::Char(','), egui::Key::Comma),
            (Key::F(5), egui::Key::F5),
            (Key::KpEnter, egui::Key::Enter),
        ] {
            assert_eq!(translate_key(key), Some(egui), "{key:?}");
        }

        assert_eq!(translate_key(Key::Menu), None);
    }

    #[test]
    fn the_command_key_with_c_x_and_v_uses_the_clipboard() {
        assert_eq!(clipboard(Key::Char('c'), COMMAND), Some(Clipboard::Copy));
        assert_eq!(clipboard(Key::Char('x'), COMMAND), Some(Clipboard::Cut));
        assert_eq!(clipboard(Key::Char('v'), COMMAND), Some(Clipboard::Paste));
        assert_eq!(clipboard(Key::Char('v'), Modifiers::empty()), None);
        assert_eq!(clipboard(Key::Char('c'), COMMAND | Modifiers::ALT), None);
    }

    #[test]
    fn every_egui_cursor_but_the_default_and_none_has_a_shape() {
        for icon in CursorIcon::ALL {
            let plain = matches!(icon, CursorIcon::Default | CursorIcon::None);

            assert_eq!(translate_cursor(icon).is_none(), plain, "{icon:?}");
        }
    }
}
