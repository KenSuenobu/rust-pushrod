// Hex View Page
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

//! The Hex View page: the roadmap mockup's PNG file in an editable hex view, a find field with
//! Find Text and Find Hex, an offset field with Go To, the bytes per row, Undo and Redo, and
//! "Open 1 GB", which shows a made-up gigabyte read only where the view looks.  A line at the
//! bottom shows the cursor, the selection, the mode, and what was copied last.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::hex_view::{ByteSource, BytesCopied, EditMode, HexView, parse_hex};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("hex_view.rs")));

/// The buttons of the second row, left to right.
const BUTTONS: [&str; 6] = ["8 / Row", "16 / Row", "Open 1 GB", "Sample", "Undo", "Redo"];

/// The length of "Open 1 GB"'s made-up data.
const GIGABYTE: u64 = 1 << 30;

/// The start of the mockup's PNG file; the page's sample goes on with made-up image data.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x01\x00\x00\x00\x00\xc0\x08\x06\x00\x00\x00\x5c\x72\xa8\
\x66\x00\x00\x00\x1ftEXtComment\x00Made with Pushrod\x9a\x3c\x51\x07\x00\x00\x00\x09pHYs\x00\x00\
\x0e\xc4\x00\x00\x0e\xc4\x01\x95\x2b\x0e\x1b\x00\x00\x20\x00IDATx\x9c";

/// Returns the page's sample: the mockup's PNG file, then 4 KiB of made-up image data.
///
/// # Returns
///
/// The bytes.
fn sample() -> Vec<u8> {
    let mut bytes = PNG.to_vec();

    bytes.extend((0..4096u32).map(|n| (n.wrapping_mul(37).wrapping_add(11) % 256) as u8));
    bytes
}

/// A gigabyte made up as it is read: each row of 16 bytes reads `@` and its offset in hex,
/// ` bytes`, and a line break, so every row says where it is.  Nothing is held in memory.
#[derive(Debug)]
struct MadeUpGigabyte;

impl ByteSource for MadeUpGigabyte {
    fn len(&self) -> u64 {
        GIGABYTE
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> usize {
        let count = (GIGABYTE.saturating_sub(offset)).min(buf.len() as u64) as usize;

        for (n, byte) in buf[..count].iter_mut().enumerate() {
            let at = offset + n as u64;
            let row = format!("@{:08X} bytes\n", at - at % 16);

            *byte = row.as_bytes()[(at % 16) as usize];
        }

        count
    }
}

/// The Hex View page.
#[derive(Debug)]
pub struct HexViewPage;

impl Page for HexViewPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Hex View"`.
    fn name(&self) -> &'static str {
        "Hex View"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.hex_view"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.hex_view"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "Offset, hex, and text columns with selection, find, go to offset, and editing with undo."
    }

    /// Builds the page: an editable hex view of the mockup's PNG file, a find field and an
    /// offset field with their buttons, a row of buttons, an Editable check box, and a status
    /// line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(649, 372));

        label(
            ui,
            root,
            10,
            10,
            629,
            "Click or drag in either column. Type to overwrite; Insert inserts; Ctrl+Z undoes.",
        );

        let view = HexView::new()
            .data(sample())
            .editable(true)
            .at(10, 36)
            .size(629, 228);
        let first_line = describe(&view);

        ui.widgets().add_child(root, Box::new(view));

        let find = TextField::new().at(10, 274).size(160, 26).with_text("IHDR");

        ui.widgets().add_child(root, Box::new(find));

        for (n, name) in ["Find Text", "Find Hex", "Previous"]
            .into_iter()
            .enumerate()
        {
            let button = Button::new(name).at(176 + n as i32 * 84, 274).size(80, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let offset = TextField::new()
            .at(434, 274)
            .size(120, 26)
            .with_text("3FFFFFC0");

        ui.widgets().add_child(root, Box::new(offset));
        ui.widgets().add_child(
            root,
            Box::new(Button::new("Go To").at(559, 274).size(80, 26)),
        );

        for (n, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name).at(10 + n as i32 * 84, 308).size(80, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut editable = CheckBox::new("Editable").at(526, 311).size(110, 20);

        editable.set_checked(true);
        ui.widgets().add_child(root, Box::new(editable));

        let mut status = Text::new(first_line).at(10, 344).size(629, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Follows the page's controls: the buttons find, go to, change the rows, open the
    /// gigabyte or the sample, undo, and redo; Editable makes the view editable; and the status
    /// line follows the view.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(view) = children
            .iter()
            .copied()
            .find(|&id| ui.get::<HexView>(id).is_some())
        else {
            return;
        };
        let fields: Vec<WidgetId> = children
            .iter()
            .copied()
            .filter(|&id| ui.get::<TextField>(id).is_some())
            .collect();
        let Some(status) = children
            .iter()
            .copied()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some())
        else {
            return;
        };

        let note = match event {
            Event::Clicked { id, .. } if children.contains(id) => {
                let Some(name) = ui.get::<Button>(*id).map(Button::get_text) else {
                    return;
                };
                let field = |ui: &mut ShowcaseUi<'_>, n: usize| {
                    fields
                        .get(n)
                        .and_then(|&id| ui.get::<TextField>(id))
                        .map(TextField::text)
                        .unwrap_or_default()
                };
                let find = field(ui, 0);
                let offset = field(ui, 1);
                let Some(hex) = ui.get_mut::<HexView>(view) else {
                    return;
                };

                press(hex, &name, &find, &offset)
            }
            Event::Toggled { id, checked } if children.contains(id) => {
                if let Some(hex) = ui.get_mut::<HexView>(view) {
                    hex.set_editable(*checked);
                }

                None
            }
            Event::Custom(custom) => match custom.payload::<BytesCopied>() {
                Some(copied) => Some(format!("Copied: {}", copied.text)),
                None => return,
            },
            Event::SelectionChanged { id } | Event::ValueChanged { id } if *id == view => None,
            _ => return,
        };
        let Some(hex) = ui.get::<HexView>(view) else {
            return;
        };
        let line = note.unwrap_or_else(|| describe(hex));

        if let Some(text) = ui.get_mut::<Text>(status) {
            text.set_text(line);
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}

/// Does what a button of the page does.
///
/// # Arguments
///
/// * `hex` - The page's hex view.
/// * `name` - The button's label.
/// * `find` - The find field's text.
/// * `offset` - The offset field's text.
///
/// # Returns
///
/// What the status line shows instead of the cursor and the selection, if anything.
fn press(hex: &mut HexView, name: &str, find: &str, offset: &str) -> Option<String> {
    match name {
        "Find Text" | "Previous" if find.is_empty() => Some("Type something to find.".into()),
        "Find Text" => hex
            .find(find.as_bytes())
            .is_none()
            .then(|| format!("No match for \"{find}\".")),
        "Previous" => hex
            .find_previous(find.as_bytes())
            .is_none()
            .then(|| format!("No match for \"{find}\".")),
        "Find Hex" => match parse_hex(find) {
            Some(bytes) => hex
                .find(&bytes)
                .is_none()
                .then(|| format!("No match for {find}.")),
            None => Some(format!("\"{find}\" is not hex, such as 49 48 44 52.")),
        },
        "Go To" => {
            let digits = offset.trim().trim_start_matches("0x");

            match u64::from_str_radix(digits, 16) {
                Ok(at) if hex.go_to(at) => None,
                Ok(_) => Some(format!("{offset} is past the end.")),
                Err(_) => Some(format!("\"{offset}\" is not an offset in hex.")),
            }
        }
        "8 / Row" => {
            hex.set_bytes_per_row(8);
            None
        }
        "16 / Row" => {
            hex.set_bytes_per_row(16);
            None
        }
        "Open 1 GB" => {
            hex.set_source(MadeUpGigabyte);
            None
        }
        "Sample" => {
            hex.set_data(sample());
            None
        }
        "Undo" => {
            hex.undo();
            None
        }
        "Redo" => {
            hex.redo();
            None
        }
        _ => None,
    }
}

/// Describes the view for the status line.
///
/// # Arguments
///
/// * `hex` - The page's hex view.
///
/// # Returns
///
/// The cursor's offset, the selection, the mode, and whether the bytes were changed.
fn describe(hex: &HexView) -> String {
    let mut parts = vec![format!("Offset {:08X}", hex.cursor())];

    if let Some(range) = hex.selection() {
        parts.push(format!("{} bytes selected", range.end - range.start));
    }

    if hex.is_editable() {
        parts.push(match hex.get_edit_mode() {
            EditMode::Overwrite => "Overwrite".into(),
            EditMode::Insert => "Insert".into(),
        });
    } else {
        parts.push("Read only".into());
    }

    if hex.is_modified() {
        parts.push("modified".into());
    }

    parts.push(format!("{} bytes", hex.len()));
    parts.join(" · ")
}
