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

//! # GEM resource files
//!
//! Reads the `.rsc` files of Atari GEM (big-endian) and PC GEM (little-endian).
//!
//! * **A dialog tree** becomes a form.  **A menu tree**, one with titles, becomes a form with that
//!   menu bar.
//! * **Free strings** become string resources, and those written as alerts,
//!   `[1][Text|more][OK]`, become alert resources.  **Free images** become images.
//! * **Positions** are in characters, with a pixel offset in the high byte; a character is
//!   `CELL_WIDTH` by `CELL_HEIGHT` pixels, which holds a line of Pushrod's text.
//! * **The flags** make radio buttons, and default and exit buttons.  A radio group is the
//!   buttons of one parent, in GEM as in Pushrod.
//! * **Names** come from the `.hrd`, `.rsd`, or `.h` file beside it (`names`).
//! * **An extended object type** is listed in the report, on its widget.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use pushrod::widget::Behavior;

use super::captions::{text_width, widen};
use super::matching::{Table, row, rows};
use super::model::{
    ImportedEvent, ImportedForm, ImportedMenu, ImportedProperty, ImportedResource, ImportedValue,
    ImportedWidget,
};
use super::pictures::MAX_PIXELS;
use super::{Beside, ImportError, MAX_DEPTH, MAX_WIDGETS, Reader};

mod names;
mod rsc;

use names::Names;
use rsc::{Object, Rsc, damaged};

/// The width of a character, in pixels.
const CELL_WIDTH: i64 = 9;

/// The height of a character, in pixels.
const CELL_HEIGHT: i64 = 20;

/// The least height of a text field, in pixels.
const FIELD_HEIGHT: i64 = 24;

/// The height of an icon's caption and the space around it, in pixels.
const ICON_CAPTION: i64 = 28;

/// The most bytes of one text.
const MAX_TEXT: usize = 2048;

/// The widest and highest icon or image, in pixels.
const MAX_SIDE: usize = 1024;

/// The most free strings or images of one file.
const MAX_FREE: usize = 1000;

/// The most buttons of an alert: GEM shows three.  A string with more is no alert.
const MAX_BUTTONS: usize = 3;

/// The widest border a frame gets, in pixels.
const MAX_BORDER: u32 = 8;

/// A picture and its mask, as PNG files.
type Pictures = (Arc<[u8]>, Arc<[u8]>);

/// The object types.
mod kind {
    /// A box.
    pub const BOX: u8 = 20;
    /// A text.
    pub const TEXT: u8 = 21;
    /// A text in a box.
    pub const BOXTEXT: u8 = 22;
    /// An image.
    pub const IMAGE: u8 = 23;
    /// A box with no border.
    pub const IBOX: u8 = 25;
    /// A button.
    pub const BUTTON: u8 = 26;
    /// A character in a box.
    pub const BOXCHAR: u8 = 27;
    /// A string.
    pub const STRING: u8 = 28;
    /// A formatted text.
    pub const FTEXT: u8 = 29;
    /// A formatted text in a box.
    pub const FBOXTEXT: u8 = 30;
    /// An icon.
    pub const ICON: u8 = 31;
    /// A menu title.
    pub const TITLE: u8 = 32;
}

/// The object flags.
mod flag {
    /// Can be selected.
    pub const SELECTABLE: u16 = 0x0001;
    /// Chosen by Return.
    pub const DEFAULT: u16 = 0x0002;
    /// Ends the dialog.
    pub const EXIT: u16 = 0x0004;
    /// Can be typed in.
    pub const EDITABLE: u16 = 0x0008;
    /// A radio button.
    pub const RBUTTON: u16 = 0x0010;
    /// Ends the dialog when the mouse goes down.
    pub const TOUCHEXIT: u16 = 0x0040;
    /// Neither it nor what is in it is shown.
    pub const HIDETREE: u16 = 0x0080;
    /// What it shows is found through a pointer.
    pub const INDIRECT: u16 = 0x0100;
}

/// The object states.
mod state {
    /// Selected.
    pub const SELECTED: u16 = 0x0001;
    /// Crossed out.
    pub const CROSSED: u16 = 0x0002;
    /// With a check mark.
    pub const CHECKED: u16 = 0x0004;
    /// Cannot be chosen.
    pub const DISABLED: u16 = 0x0008;
    /// With an outline.
    pub const OUTLINED: u16 = 0x0010;
    /// With a shadow.
    pub const SHADOWED: u16 = 0x0020;
}

/// What GEM's object types become in Pushrod.  The types with something in parentheses are the
/// reader's own.
pub static TABLE: Table = Table {
    widgets: &[
        row(
            "G_BUTTON",
            "pushrod.button",
            rows!["Caption" => "text" Text],
            rows!["Click" => "Clicked"],
        ),
        row(
            "G_BUTTON (radio)",
            "pushrod.radio_button",
            rows!["Caption" => "text" Text, "Value" => "checked" Bool],
            rows!["Click" => "Toggled"],
        ),
        row(
            "G_BUTTON (toggle)",
            "pushrod.check_box",
            rows!["Caption" => "text" Text, "Value" => "checked" Bool],
            rows!["Click" => "Toggled"],
        ),
        row(
            "G_STRING",
            "pushrod.text",
            rows!["Caption" => "text" Text],
            rows![],
        ),
        row(
            "G_TEXT",
            "pushrod.text",
            rows!["Caption" => "text" Text],
            rows![],
        ),
        row(
            "G_FTEXT",
            "pushrod.text",
            rows!["Caption" => "text" Text],
            rows![],
        ),
        row(
            "G_TITLE",
            "pushrod.text",
            rows!["Caption" => "text" Text],
            rows![],
        ),
        row(
            "G_BOXTEXT",
            "pushrod.boxed_label",
            rows!["Caption" => "text" Text],
            rows![],
        ),
        row(
            "G_FBOXTEXT",
            "pushrod.boxed_label",
            rows!["Caption" => "text" Text],
            rows![],
        ),
        row(
            "G_BOXCHAR",
            "pushrod.boxed_label",
            rows!["Caption" => "text" Text],
            rows![],
        ),
        row(
            "G_FTEXT (editable)",
            "pushrod.text_field",
            rows!["Text" => "text" Text],
            rows![],
        ),
        row(
            "G_FBOXTEXT (editable)",
            "pushrod.text_field",
            rows!["Text" => "text" Text],
            rows![],
        ),
        row(
            "G_BOX",
            "pushrod.frame",
            rows!["BorderWidth" => "border_width" Whole],
            rows![],
        ),
        row("G_IBOX", "pushrod.panel", rows![], rows![]),
        row(
            "G_IMAGE",
            "pushrod.image",
            rows!["Picture" => "path" Image],
            rows![],
        ),
        row(
            "G_ICON",
            "pushrod.icon",
            rows!["Picture" => "path" Image],
            rows!["Click" => "Clicked"],
        ),
    ],
    form: rows![],
    properties: rows!["Enabled" => "enabled" Bool, "Visible" => "hidden" Not],
    events: rows![],
};

/// The reader of GEM resource files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Gem;

impl Reader for Gem {
    /// Returns the format's name.
    ///
    /// # Returns
    ///
    /// `GEM resource file`.
    fn name(&self) -> &'static str {
        "GEM resource file"
    }

    /// Returns how the names of resource files end.
    ///
    /// # Returns
    ///
    /// `.rsc`.
    fn extensions(&self) -> &'static [&'static str] {
        &[".rsc"]
    }

    /// Returns what GEM's types become in Pushrod.
    ///
    /// # Returns
    ///
    /// [`TABLE`].
    fn table(&self) -> &'static Table {
        &TABLE
    }

    /// Reads a file as if no name file were beside it.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The `.rsc` file.
    ///
    /// # Returns
    ///
    /// Its forms.
    ///
    /// # Errors
    ///
    /// The errors of [`read_with`](Self::read_with).
    fn read(&self, bytes: &[u8]) -> Result<Vec<ImportedForm>, ImportError> {
        self.read_with(bytes, &|_| Err("it is not beside the form".to_string()))
    }

    /// Reads a file, with the names of the `.hrd`, `.rsd`, or `.h` file beside it.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The `.rsc` file.
    /// * `beside` - Returns a name file.
    ///
    /// # Returns
    ///
    /// A form for each tree; the first also has the free strings, alerts, and images.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is no resource file, is damaged, or is too large.
    fn read_with(
        &self,
        bytes: &[u8],
        beside: &Beside<'_>,
    ) -> Result<Vec<ImportedForm>, ImportError> {
        let rsc = Rsc::new(bytes)?;
        let mut notes = Vec::new();
        let names = read_names(beside, &mut notes);
        let mut converter = Converter {
            rsc,
            names,
            seen: HashSet::new(),
            pictures: HashMap::new(),
            pixels: MAX_PIXELS / 16,
            changes: Vec::new(),
            notes,
        };

        converter.file()
    }
}

/// Reads the first name file beside the resource file.
///
/// # Arguments
///
/// * `beside` - Returns a file beside it.
/// * `notes` - Gets what was wrong.
///
/// # Returns
///
/// The names; none when there is no such file.
fn read_names(beside: &Beside<'_>, notes: &mut Vec<String>) -> Names {
    for ending in [".hrd", ".rsd", ".h"] {
        let Ok(bytes) = beside(ending) else {
            continue;
        };
        let names = match ending {
            ".hrd" => names::hrd(&bytes),
            ".rsd" => names::rsd(&bytes),
            _ => Some(names::header(&bytes)),
        };
        let Some(names) = names else {
            notes.push(format!(
                "the names in the {ending} file beside it could not be read"
            ));
            continue;
        };

        if names.unplaced > 0 {
            notes.push(format!(
                "{} names of the {ending} file do not say what they are of, so they are not used",
                names.unplaced
            ));
        }

        return names;
    }

    notes.push(
        "no .hrd, .rsd, or .h file beside it could be read, so its objects have made-up names"
            .to_string(),
    );
    Names::default()
}

/// Turns the bytes of a text into text, in the character set of the Atari and the PC.
///
/// # Arguments
///
/// * `bytes` - The text.
///
/// # Returns
///
/// The text, without control characters.
fn text(bytes: &[u8]) -> String {
    /// The characters of bytes `80` to `A8`, the same on both machines, except `9E`.
    const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥ßƒáíóúñÑªº¿";

    bytes
        .iter()
        .filter(|b| **b >= b' ')
        .map(|b| match b {
            0x80..=0xA8 => HIGH.chars().nth(usize::from(*b - 0x80)).unwrap_or('?'),
            0xE1 => 'ß',
            0x20..=0x7E => char::from(*b),
            _ => '?',
        })
        .collect()
}

/// Turns a `_` into Pushrod's way of showing one in a widget with access keys.
///
/// # Arguments
///
/// * `caption` - The caption.
///
/// # Returns
///
/// The caption.
fn literal(caption: &str) -> String {
    caption.replace('_', "__")
}

/// Turns a character position into pixels.
///
/// # Arguments
///
/// * `value` - The position: characters in the low byte, a signed pixel offset in the high one.
/// * `cell` - The pixels in a character.
///
/// # Returns
///
/// The pixels.
fn pixels(value: u16, cell: i64) -> i64 {
    let [offset, characters] = value.to_be_bytes();

    i64::from(characters) * cell + i64::from(offset as i8)
}

/// Widens widgets whose text doesn't fit, and those inside them, each within its container.
///
/// # Arguments
///
/// * `widgets` - The widgets of one container.
/// * `width` - The container's width.
/// * `beside` - The pixels a widget needs beside its text; none for one that isn't widened.
///
/// # Returns
///
/// What the report says about them.
fn widen_all(
    widgets: &mut [ImportedWidget],
    width: i64,
    beside: &dyn Fn(&ImportedWidget) -> Option<i64>,
) -> Vec<String> {
    let mut changes = widen(widgets, width, beside);

    for widget in widgets {
        changes.extend(widen_all(&mut widget.children, widget.width, beside));
    }

    changes
}

/// Returns a property.
///
/// # Arguments
///
/// * `name` - Its name.
/// * `value` - Its value.
///
/// # Returns
///
/// The property.
fn property(name: &str, value: ImportedValue) -> ImportedProperty {
    ImportedProperty {
        name: name.to_string(),
        value,
    }
}

/// Takes the shortcut off the end of a menu item's text, such as `^O`.
///
/// # Arguments
///
/// * `raw` - The item's bytes.
///
/// # Returns
///
/// The label, and the shortcut; empty for none.
fn shortcut(raw: &[u8]) -> (String, String) {
    let raw = raw.trim_ascii();
    let start = raw.iter().rposition(|b| *b == b' ').map_or(0, |at| at + 1);
    let mut key = &raw[start..];
    let mut held = [false; 3];

    // Control, Alternate, and Shift, as GEM's menus show them.
    while let [first, rest @ ..] = key {
        match first {
            b'^' => held[0] = true,
            0x07 => held[1] = true,
            0x01 => held[2] = true,
            _ => break,
        }

        key = rest;
    }

    let function = matches!(key, [b'F', b'1'..=b'9'] | [b'F', b'1', b'0']);
    let single = key.len() == 1 && key[0].is_ascii_graphic() && held.contains(&true);

    if start == 0 || !(function || single) {
        return (text(raw).trim().to_string(), String::new());
    }

    let mut shortcut = String::new();

    for (held, name) in held.into_iter().zip(["Ctrl+", "Alt+", "Shift+"]) {
        if held {
            shortcut.push_str(name);
        }
    }

    shortcut.push_str(&text(key));

    (text(&raw[..start]).trim().to_string(), shortcut)
}

/// Splits a string written as an alert, `[1][Text|more][OK|Cancel]`.
///
/// # Arguments
///
/// * `string` - The string.
///
/// # Returns
///
/// Its icon's number, its message, and its buttons; `None` when it is not an alert.
fn alert(string: &str) -> Option<(u8, String, Vec<String>)> {
    let inside = string.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut parts = inside.split("][");
    let icon = parts
        .next()?
        .trim()
        .parse()
        .ok()
        .filter(|icon| *icon <= 3)?;
    let message = parts.next()?.replace('|', "\n");
    let buttons = parts.next()?.split('|').map(|b| b.trim().to_string());

    let buttons: Vec<String> = buttons.take(MAX_BUTTONS + 1).collect();

    (parts.next().is_none() && buttons.len() <= MAX_BUTTONS).then_some((icon, message, buttons))
}

/// Turns one resource file into the model.
struct Converter<'a> {
    /// The file.
    rsc: Rsc<'a>,
    /// The names.
    names: Names,
    /// The objects already read: each is in one place only.
    seen: HashSet<usize>,
    /// The pictures already made, by where their blocks are: the picture and its mask.
    pictures: HashMap<u32, Pictures>,
    /// The pixels that may still be made.
    pixels: u64,
    /// What changed in the form being read.
    changes: Vec<String>,
    /// What could not be read of it.
    notes: Vec<String>,
}

impl Converter<'_> {
    /// Reads the whole file.
    ///
    /// # Returns
    ///
    /// The forms.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn file(&mut self) -> Result<Vec<ImportedForm>, ImportError> {
        let mut forms = Vec::new();

        if self.rsc.trees() > super::MAX_FORMS {
            return Err(ImportError(format!(
                "it holds more than {} trees",
                super::MAX_FORMS
            )));
        }

        for tree in 0..self.rsc.trees() {
            let root = self.rsc.root(tree)?;
            let form = self.tree(tree, root)?;

            forms.push(form);
        }

        let resources = self.resources()?;

        if forms.is_empty() && !resources.is_empty() {
            forms.push(ImportedForm {
                name: "Resources".to_string(),
                changes: vec![
                    "the file has no tree, so this empty form stands for its free strings"
                        .to_string(),
                ],
                ..ImportedForm::default()
            });
        }

        if let Some(first) = forms.first_mut() {
            first.resources = resources;
            first.notes.append(&mut self.notes);
        }

        Ok(forms)
    }

    /// Returns the children of an object.
    ///
    /// # Arguments
    ///
    /// * `root` - The number of the tree's root among all objects.
    /// * `parent` - The object's number within the tree.
    ///
    /// # Returns
    ///
    /// Each child's number within the tree, and the child, back to front.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the links do not make a tree, or it has too many objects.
    fn children(
        &mut self,
        root: usize,
        parent: usize,
    ) -> Result<Vec<(usize, Object)>, ImportError> {
        let mut children = Vec::new();
        let mut next = self.rsc.object(root + parent)?.head;

        // The last child links back to its parent.
        while let Ok(index) = usize::try_from(next) {
            if index == parent {
                break;
            }

            let object = self.rsc.object(root + index)?;

            if index == 0 || !self.seen.insert(root + index) {
                return Err(damaged("its objects do not make a tree"));
            }

            if self.seen.len() > MAX_WIDGETS {
                return Err(ImportError(format!(
                    "it has more than {MAX_WIDGETS} objects"
                )));
            }

            next = object.next;
            children.push((index, object));
        }

        Ok(children)
    }

    /// Returns what an object's `spec` is, following the pointer of an indirect one.
    ///
    /// # Arguments
    ///
    /// * `object` - The object.
    ///
    /// # Returns
    ///
    /// The value.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the pointer is past the end of the file.
    fn spec(&self, object: &Object) -> Result<u32, ImportError> {
        if object.flags & flag::INDIRECT != 0 {
            self.rsc.long(object.spec as usize)
        } else {
            Ok(object.spec)
        }
    }

    /// Returns the word that says an object's colors and fill.
    ///
    /// # Arguments
    ///
    /// * `object` - The object.
    ///
    /// # Returns
    ///
    /// The word; `None` for a type with no colors of its own.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is past the end of the file.
    fn color_word(&self, object: &Object) -> Result<Option<u16>, ImportError> {
        let spec = self.spec(object)?;

        Ok(match object.kind as u8 {
            kind::BOX | kind::IBOX | kind::BOXCHAR => Some(spec as u16),
            kind::TEXT | kind::BOXTEXT | kind::FTEXT | kind::FBOXTEXT => {
                Some(self.rsc.word(spec as usize + 18)?)
            }
            _ => None,
        })
    }

    /// Returns the bytes of the text an object shows.
    ///
    /// # Arguments
    ///
    /// * `object` - The object.
    ///
    /// # Returns
    ///
    /// The bytes; empty for a type with no text.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the text is past the end of the file.
    fn caption(&self, object: &Object) -> Result<Vec<u8>, ImportError> {
        let spec = self.spec(object)?;

        Ok(match object.kind as u8 {
            kind::BUTTON | kind::STRING | kind::TITLE => self.rsc.string(spec, MAX_TEXT)?.to_vec(),
            kind::TEXT | kind::BOXTEXT | kind::FTEXT | kind::FBOXTEXT => {
                let at = self.rsc.long(spec as usize)?;

                self.rsc.string(at, MAX_TEXT)?.to_vec()
            }
            kind::BOXCHAR => vec![(spec >> 24) as u8],
            _ => Vec::new(),
        })
    }

    /// Reads one tree.
    ///
    /// # Arguments
    ///
    /// * `tree` - Its number.
    /// * `root` - The number of its root among all objects.
    ///
    /// # Returns
    ///
    /// Its form.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn tree(&mut self, tree: usize, root: usize) -> Result<ImportedForm, ImportError> {
        let object = self.rsc.object(root)?;
        let menu = self.is_menu(root)?;
        let name =
            self.names.trees.get(&tree).cloned().unwrap_or_else(|| {
                format!("{}_{}", if menu { "Menu" } else { "Dialog" }, tree + 1)
            });
        let mut form = ImportedForm {
            name,
            width: pixels(object.width, CELL_WIDTH),
            height: pixels(object.height, CELL_HEIGHT),
            ..ImportedForm::default()
        };

        if !self.seen.insert(root) {
            return Err(damaged("two trees share an object"));
        }

        if menu {
            form.menus = self.menu(tree, root)?;
        } else if matches!(object.kind as u8, kind::BOX | kind::IBOX) {
            for (index, child) in self.children(root, 0)? {
                self.widget(tree, root, index, child, 1, &mut form.widgets)?;
            }
        } else {
            // A tree of one thing, or one that starts with something else.
            self.widget(tree, root, 0, object, 1, &mut form.widgets)?;
        }

        let beside = |w: &ImportedWidget| match w.class.as_str() {
            "G_BUTTON (radio)" | "G_BUTTON (toggle)" => Some(30),
            "G_STRING" | "G_TEXT" => Some(4),
            _ => None,
        };

        self.changes
            .extend(widen_all(&mut form.widgets, form.width, &beside));
        form.changes = std::mem::take(&mut self.changes);

        Ok(form)
    }

    /// Returns whether a tree is a menu: it has titles.
    ///
    /// # Arguments
    ///
    /// * `root` - The number of its root among all objects.
    ///
    /// # Returns
    ///
    /// Whether it is.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when an object is missing.
    fn is_menu(&self, root: usize) -> Result<bool, ImportError> {
        // A tree's objects are together, up to the one marked as the last.
        for index in root..self.rsc.objects() {
            let object = self.rsc.object(index)?;

            if object.kind as u8 == kind::TITLE {
                return Ok(true);
            }

            // LASTOB
            if object.flags & 0x0020 != 0 {
                break;
            }
        }

        Ok(false)
    }

    /// Reads a menu tree: a bar of titles, and a box of items for each.
    ///
    /// # Arguments
    ///
    /// * `tree` - Its number.
    /// * `root` - The number of its root among all objects.
    ///
    /// # Returns
    ///
    /// The menus.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn menu(&mut self, tree: usize, root: usize) -> Result<Vec<ImportedMenu>, ImportError> {
        let parts = self.children(root, 0)?;
        let [(bar, _), (screen, _), ..] = parts[..] else {
            return Err(damaged("a menu has no bar or no boxes"));
        };
        let mut titles = Vec::new();

        for (inner, _) in self.children(root, bar)? {
            titles.extend(self.children(root, inner)?);
        }

        let boxes = self.children(root, screen)?;

        if boxes.len() != titles.len() {
            self.notes.push(format!(
                "a menu has {} titles and {} boxes of items",
                titles.len(),
                boxes.len()
            ));
        }

        let mut menus = Vec::new();

        for (at, (index, title)) in titles.into_iter().enumerate() {
            let label = text(&self.caption(&title)?).trim().to_string();
            let mut menu = ImportedMenu {
                name: self.object_name(tree, index, "title"),
                label: literal(&label),
                ..ImportedMenu::default()
            };
            let items = match boxes.get(at) {
                Some((inside, _)) => self.children(root, *inside)?,
                None => Vec::new(),
            };

            for (index, item) in items {
                let (label, shortcut) = shortcut(&self.caption(&item)?);
                let disabled = item.state & state::DISABLED != 0;
                let separator = disabled && label.starts_with('-');

                // The first menu goes on with the places of the desk accessories.
                if at == 0 && separator {
                    self.changes.push(format!(
                        "the places for desk accessories in the menu {} are left out",
                        menu.label
                    ));
                    break;
                }

                if label.is_empty() && !separator {
                    self.notes.push(format!(
                        "an item with no text, of type {}, in the menu {}",
                        item.kind as u8, menu.label
                    ));
                    continue;
                }

                menu.items.push(ImportedMenu {
                    name: self.object_name(tree, index, "item"),
                    label: literal(&label),
                    shortcut,
                    separator,
                    disabled,
                    checked: item.state & state::CHECKED != 0,
                    ..ImportedMenu::default()
                });
            }

            menus.push(menu);
        }

        Ok(menus)
    }

    /// Returns an object's name: the name file's, else one made from its kind and number.
    ///
    /// # Arguments
    ///
    /// * `tree` - The tree.
    /// * `index` - The object's number within it.
    /// * `what` - What it is.
    ///
    /// # Returns
    ///
    /// The name.
    fn object_name(&self, tree: usize, index: usize, what: &str) -> String {
        self.names
            .objects
            .get(&(tree, index))
            .cloned()
            .unwrap_or_else(|| format!("{what}_{index}"))
    }

    /// Reads an object and what is inside it.
    ///
    /// # Arguments
    ///
    /// * `tree` - The tree.
    /// * `root` - The number of its root among all objects.
    /// * `index` - The object's number within the tree.
    /// * `object` - The object.
    /// * `depth` - How deep it is.
    /// * `out` - Gets the widget, and the label of a text field.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn widget(
        &mut self,
        tree: usize,
        root: usize,
        index: usize,
        object: Object,
        depth: usize,
        out: &mut Vec<ImportedWidget>,
    ) -> Result<(), ImportError> {
        if depth > MAX_DEPTH {
            return Err(ImportError(format!(
                "objects are inside each other more than {MAX_DEPTH} deep"
            )));
        }

        let [extended, base] = object.kind.to_be_bytes();
        let has = |bit: u16| object.flags & bit != 0;
        let selected = object.state & state::SELECTED != 0;
        let exit = has(flag::EXIT | flag::TOUCHEXIT);
        let raw = self.caption(&object)?;
        let children = self.children(root, index)?;
        let textual = matches!(
            base,
            kind::BUTTON
                | kind::STRING
                | kind::BOXCHAR
                | kind::TEXT
                | kind::BOXTEXT
                | kind::FTEXT
                | kind::FBOXTEXT
        );
        let editable = has(flag::EDITABLE) && matches!(base, kind::FTEXT | kind::FBOXTEXT);
        let empty_box = matches!(base, kind::BOX | kind::IBOX) && children.is_empty();
        let kind_name = match base {
            kind::BOX => "G_BOX",
            kind::TEXT => "G_TEXT",
            kind::BOXTEXT => "G_BOXTEXT",
            kind::IMAGE => "G_IMAGE",
            24 => "G_USERDEF",
            kind::IBOX => "G_IBOX",
            kind::BUTTON => "G_BUTTON",
            kind::BOXCHAR => "G_BOXCHAR",
            kind::STRING => "G_STRING",
            kind::FTEXT => "G_FTEXT",
            kind::FBOXTEXT => "G_FBOXTEXT",
            kind::ICON => "G_ICON",
            kind::TITLE => "G_TITLE",
            33 => "G_CICON",
            _ => "G_UNKNOWN",
        };
        let class = if editable {
            format!("{kind_name} (editable)")
        } else if has(flag::RBUTTON) && textual {
            "G_BUTTON (radio)".to_string()
        } else if exit && (textual || empty_box) {
            "G_BUTTON".to_string()
        } else if base == kind::BUTTON && has(flag::SELECTABLE) && !has(flag::DEFAULT) {
            "G_BUTTON (toggle)".to_string()
        } else {
            kind_name.to_string()
        };
        let name = self.object_name(
            tree,
            index,
            class
                .trim_start_matches("G_")
                .split(' ')
                .next()
                .unwrap_or("object")
                .to_ascii_lowercase()
                .as_str(),
        );
        let mut widget = ImportedWidget {
            x: pixels(object.x, CELL_WIDTH),
            y: pixels(object.y, CELL_HEIGHT),
            width: pixels(object.width, CELL_WIDTH),
            height: pixels(object.height, CELL_HEIGHT),
            name,
            class,
            ..ImportedWidget::default()
        };
        let mut label = None;

        if widget.class.starts_with("G_BUTTON") && kind_name != "G_BUTTON" {
            self.changes.push(format!(
                "{}: a {kind_name} that ends the dialog, or is one of a group, is a button",
                widget.name
            ));
        }

        match widget.class.as_str() {
            "G_BUTTON" | "G_BUTTON (radio)" | "G_BUTTON (toggle)" => {
                widget.properties.push(property(
                    "Caption",
                    ImportedValue::Text(literal(text(&raw).trim())),
                ));

                if widget.class != "G_BUTTON" {
                    widget
                        .properties
                        .push(property("Value", ImportedValue::Bool(selected)));
                }
            }
            "G_STRING" | "G_TEXT" | "G_BOXTEXT" | "G_BOXCHAR" | "G_TITLE" => {
                widget.properties.push(property(
                    "Caption",
                    ImportedValue::Text(text(&raw).trim_end().to_string()),
                ));
            }
            "G_FTEXT" | "G_FBOXTEXT" => {
                let (template, value) = self.template(&object)?;
                let merged = merge(&template, &value);

                widget
                    .properties
                    .push(property("Caption", ImportedValue::Text(merged)));
            }
            "G_FTEXT (editable)" | "G_FBOXTEXT (editable)" => {
                label = self.field(&object, &mut widget)?;
            }
            "G_BOX" => {
                let thickness = i32::from((self.spec(&object)? >> 16) as u8 as i8);

                widget.properties.push(property(
                    "BorderWidth",
                    ImportedValue::Number(f64::from(thickness.unsigned_abs().min(MAX_BORDER))),
                ));
            }
            "G_IMAGE" => {
                let at = self.spec(&object)?;
                let (picture, _) = self.bitblk(at)?;

                widget
                    .properties
                    .push(property("Picture", ImportedValue::Picture(picture)));
            }
            "G_ICON" => {
                let at = self.spec(&object)?;
                let (image, mask) = self.iconblk(at)?;
                let caption = self.rsc.long(at as usize + 8)?;
                let caption = text(self.rsc.string(caption, MAX_TEXT)?).trim().to_string();
                let icon_width = i64::from(self.rsc.word(at as usize + 22)?);
                let icon_height = i64::from(self.rsc.word(at as usize + 24)?);

                widget.width = widget
                    .width
                    .max(icon_width + 8)
                    .max(text_width(&caption) + 8);
                widget.height = widget.height.max(icon_height + ICON_CAPTION);

                widget.properties.push(property(
                    "Picture",
                    ImportedValue::Icon {
                        image,
                        mask,
                        caption,
                    },
                ));
            }
            _ => {}
        }

        if object.state & state::DISABLED != 0 {
            widget
                .properties
                .push(property("Enabled", ImportedValue::Bool(false)));
        }

        if has(flag::HIDETREE) {
            widget
                .properties
                .push(property("Visible", ImportedValue::Bool(false)));
        }

        for (bit, name) in [
            (state::CROSSED, "Crossed"),
            (state::CHECKED, "Checked"),
            (state::OUTLINED, "Outlined"),
            (state::SHADOWED, "Shadowed"),
        ] {
            if object.state & bit != 0 {
                widget
                    .properties
                    .push(property(name, ImportedValue::Bool(true)));
            }
        }

        if selected
            && !matches!(
                widget.class.as_str(),
                "G_BUTTON (radio)" | "G_BUTTON (toggle)"
            )
        {
            widget
                .properties
                .push(property("Selected", ImportedValue::Bool(true)));
        }

        if let Some(color) = self.color_word(&object)?
            // Black on white, opaque or not.
            && color & !0x0080 != 0x1100
        {
            widget.properties.push(property(
                "Color",
                ImportedValue::Text(format!("{color:#06X}")),
            ));
        }

        if extended != 0 {
            widget.properties.push(property(
                "ExtendedType",
                ImportedValue::Number(f64::from(extended)),
            ));
        }

        let clicks = matches!(widget.class.as_str(), "G_BUTTON" | "G_ICON");

        if clicks && has(flag::DEFAULT) {
            widget.behavior |= Behavior::DEFAULT_ACTION;
        }

        if clicks && has(flag::EXIT) {
            widget.behavior |= Behavior::DISMISSES_DIALOG;
        }

        if exit {
            widget.events.push(ImportedEvent {
                name: "Click".to_string(),
                ..ImportedEvent::default()
            });
        }

        for (inside, child) in children {
            self.widget(tree, root, inside, child, depth + 1, &mut widget.children)?;
        }

        // The label is part of the same object, so it is hidden or disabled with its field.
        if let Some(mut label) = label {
            let shared = widget
                .properties
                .iter()
                .filter(|p| matches!(p.name.as_str(), "Enabled" | "Visible"));

            label.properties.extend(shared.cloned());
            out.push(label);
        }

        out.push(widget);

        Ok(())
    }

    /// Returns the template and the text of a formatted text.
    ///
    /// # Arguments
    ///
    /// * `object` - The object.
    ///
    /// # Returns
    ///
    /// The template, whose `_` are where the text goes, and the text.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when they are past the end of the file.
    fn template(&self, object: &Object) -> Result<(String, String), ImportError> {
        let at = self.spec(object)? as usize;
        let value = self.rsc.long(at)?;
        let template = self.rsc.long(at + 4)?;
        let value = self.rsc.string(value, MAX_TEXT)?;
        // A text that starts with `@` is empty.
        let value = if value.starts_with(b"@") {
            String::new()
        } else {
            text(value)
        };

        Ok((text(self.rsc.string(template, MAX_TEXT)?), value))
    }

    /// Makes a widget the text field of a formatted text: it takes the place of the template's
    /// `_`, and what comes before them becomes a label.
    ///
    /// # Arguments
    ///
    /// * `object` - The object.
    /// * `widget` - The widget.
    ///
    /// # Returns
    ///
    /// The label, when the template has one.
    ///
    /// # Errors
    ///
    /// The errors of [`template`](Self::template).
    fn field(
        &mut self,
        object: &Object,
        widget: &mut ImportedWidget,
    ) -> Result<Option<ImportedWidget>, ImportError> {
        let (template, value) = self.template(object)?;
        let letters: Vec<char> = template.chars().collect();
        let first = letters.iter().position(|c| *c == '_');
        let last = letters.iter().rposition(|c| *c == '_');
        // Where the template starts, justified as the object says.
        let spare = widget.width - letters.len() as i64 * CELL_WIDTH;
        let justify = self.rsc.word(self.spec(object)? as usize + 16)?;
        let start = match justify {
            1 => spare,
            2 => spare / 2,
            _ => 0,
        }
        .max(0);
        let mut label = None;

        widget
            .properties
            .push(property("Text", ImportedValue::Text(value)));
        widget.y -= (FIELD_HEIGHT - widget.height).max(0) / 2;
        widget.height = widget.height.max(FIELD_HEIGHT);

        let valid = self.rsc.long(self.spec(object)? as usize + 8)?;
        let valid = text(self.rsc.string(valid, MAX_TEXT)?);

        // `X` takes any character.
        if valid.chars().any(|c| c != 'X') {
            widget
                .properties
                .push(property("Validation", ImportedValue::Text(valid)));
        }

        let (Some(first), Some(last)) = (first, last) else {
            return Ok(None);
        };
        let before: String = letters[..first].iter().collect();
        let before = before.trim_end();

        if letters[first..=last].iter().any(|c| *c != '_') || last + 1 < letters.len() {
            self.changes.push(format!(
                "{}: the template {template:?} is not kept, only its field",
                widget.name
            ));
        }

        if !before.is_empty() {
            label = Some(ImportedWidget {
                class: "G_STRING".to_string(),
                name: format!("{}_label", widget.name),
                x: widget.x + start,
                y: widget.y + (widget.height - CELL_HEIGHT) / 2,
                width: (before.chars().count() as i64 * CELL_WIDTH).max(text_width(before)),
                height: CELL_HEIGHT,
                properties: vec![property("Caption", ImportedValue::Text(before.to_string()))],
                ..ImportedWidget::default()
            });
        }

        widget.x += start + first as i64 * CELL_WIDTH;
        widget.width = (last - first + 2) as i64 * CELL_WIDTH;

        Ok(label)
    }

    /// Reads the rows of a one-bit picture.
    ///
    /// # Arguments
    ///
    /// * `at` - Where its words start.
    /// * `row` - The bytes of a row.
    /// * `width` - The width in pixels.
    /// * `height` - The height in pixels.
    ///
    /// # Returns
    ///
    /// Whether each pixel is set, row by row.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the picture is too large or past the end of the file.
    fn bits(
        &mut self,
        at: u32,
        row: usize,
        width: usize,
        height: usize,
    ) -> Result<Vec<bool>, ImportError> {
        // A row is whole words.
        if !row.is_multiple_of(2)
            || width == 0
            || height == 0
            || width > MAX_SIDE
            || height > MAX_SIDE
            || width > row * 8
        {
            return Err(damaged("a picture in it has an impossible size"));
        }

        self.pixels = self
            .pixels
            .checked_sub((width * height) as u64)
            .ok_or_else(|| ImportError("its pictures are too large together".to_string()))?;

        let data = self.rsc.slice(at as usize, row * height)?;
        // The words of a PC's picture have their low byte first.
        let swap = usize::from(self.rsc.little);

        Ok((0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let byte = data[y * row + ((x / 8) ^ swap)];

                    byte & (0x80 >> (x % 8)) != 0
                })
            })
            .collect())
    }

    /// Turns a `BITBLK` into a PNG file, with the pixels that are not set left clear.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the block is.
    ///
    /// # Returns
    ///
    /// The picture, twice.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn bitblk(&mut self, at: u32) -> Result<Pictures, ImportError> {
        if let Some(made) = self.pictures.get(&at) {
            return Ok(made.clone());
        }

        let start = at as usize;
        let data = self.rsc.long(start)?;
        let row = usize::from(self.rsc.word(start + 4)?);
        let height = usize::from(self.rsc.word(start + 6)?);
        let ink = color(self.rsc.word(start + 12)?);
        let width = row.saturating_mul(8);
        let set = self.bits(data, row, width, height)?;
        let picture = png(width, height, |i| set[i].then_some(ink))?;
        let made = (Arc::clone(&picture), picture);

        self.pictures.insert(at, made.clone());
        Ok(made)
    }

    /// Turns an `ICONBLK` into PNG files.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the block is.
    ///
    /// # Returns
    ///
    /// The icon as GEM draws it, clear outside its mask, and the mask.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn iconblk(&mut self, at: u32) -> Result<Pictures, ImportError> {
        if let Some(made) = self.pictures.get(&at) {
            return Ok(made.clone());
        }

        let start = at as usize;
        let mask = self.rsc.long(start)?;
        let data = self.rsc.long(start + 4)?;
        let colors = self.rsc.word(start + 12)?;
        let width = usize::from(self.rsc.word(start + 22)?);
        let height = usize::from(self.rsc.word(start + 24)?);
        let row = width.div_ceil(16) * 2;
        let mask = self.bits(mask, row, width, height)?;
        let data = self.bits(data, row, width, height)?;
        let (ink, paper) = (color(colors >> 12), color(colors >> 8));
        let image = png(width, height, |i| {
            if data[i] {
                Some(ink)
            } else {
                mask[i].then_some(paper)
            }
        })?;
        let mask = png(width, height, |i| mask[i].then_some([0, 0, 0]))?;

        self.pictures
            .insert(at, (Arc::clone(&image), Arc::clone(&mask)));
        Ok((image, mask))
    }

    /// Reads the free strings, alerts, and images.
    ///
    /// # Returns
    ///
    /// The resources.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when one is damaged or there are too many.
    fn resources(&mut self) -> Result<Vec<ImportedResource>, ImportError> {
        if self.rsc.strings() > MAX_FREE || self.rsc.images() > MAX_FREE {
            return Err(ImportError(format!(
                "it has more than {MAX_FREE} free strings or images"
            )));
        }

        let mut resources = Vec::new();
        // A name used twice is numbered instead: finding it a free name each time takes long.
        let mut used = HashSet::new();
        let mut once = |name: Option<&String>| name.filter(|n| used.insert((*n).clone())).cloned();

        for index in 0..self.rsc.strings() {
            let at = self.rsc.free_string(index)?;
            let string = text(self.rsc.string(at, MAX_TEXT)?);
            let name = once(self.names.strings.get(&index));

            resources.push(match alert(&string) {
                Some((icon, message, buttons)) => ImportedResource::Alert {
                    name: name.unwrap_or_else(|| format!("ALERT_{index}")),
                    icon,
                    message,
                    buttons,
                },
                None => ImportedResource::String {
                    name: name.unwrap_or_else(|| format!("STRING_{index}")),
                    text: string,
                },
            });
        }

        for index in 0..self.rsc.images() {
            let at = self.rsc.free_image(index)?;
            let (png, _) = self.bitblk(at)?;
            let name = once(self.names.images.get(&index));

            resources.push(ImportedResource::Image {
                name: name.unwrap_or_else(|| format!("IMAGE_{index}")),
                png,
            });
        }

        Ok(resources)
    }
}

/// Puts a text into the `_` of its template, as GEM shows a formatted text.
///
/// # Arguments
///
/// * `template` - The template.
/// * `value` - The text.
///
/// # Returns
///
/// What is shown.
fn merge(template: &str, value: &str) -> String {
    let mut value = value.chars();

    template
        .chars()
        .map(|c| match c {
            '_' => value.next().unwrap_or('_'),
            c => c,
        })
        .collect()
}

/// Returns a color of GEM's palette.
///
/// # Arguments
///
/// * `index` - The color's number, in the low four bits.
///
/// # Returns
///
/// Red, green, and blue.
fn color(index: u16) -> [u8; 3] {
    const PALETTE: [[u8; 3]; 16] = [
        [255, 255, 255],
        [0, 0, 0],
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [0, 255, 255],
        [255, 255, 0],
        [255, 0, 255],
        [204, 204, 204],
        [136, 136, 136],
        [136, 0, 0],
        [0, 136, 0],
        [0, 0, 136],
        [0, 136, 136],
        [136, 136, 0],
        [136, 0, 136],
    ];

    PALETTE[usize::from(index & 0x0F)]
}

/// Makes a PNG file.
///
/// # Arguments
///
/// * `width` - The width in pixels.
/// * `height` - The height in pixels.
/// * `pixel` - Returns a pixel's color by its number, row by row; `None` for a clear one.
///
/// # Returns
///
/// The file.
///
/// # Errors
///
/// An [`ImportError`] when it cannot be encoded.
fn png(
    width: usize,
    height: usize,
    pixel: impl Fn(usize) -> Option<[u8; 3]>,
) -> Result<Arc<[u8]>, ImportError> {
    let rgba = (0..width * height)
        .flat_map(|i| pixel(i).map_or([0; 4], |[r, g, b]| [r, g, b, 255]))
        .collect();

    pushrod::image::Image::new(width as u32, height as u32, rgba)
        .ok_or_else(|| damaged("a picture in it is empty"))?
        .encode_png()
        .map(Arc::from)
        .map_err(|e| ImportError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_taken_off_menu_items() {
        let split = |raw: &[u8]| shortcut(raw);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());

        assert_eq!(split(b"  Open...   ^O "), pair("Open...", "Ctrl+O"));
        assert_eq!(split(b"  Quit   \x07X"), pair("Quit", "Alt+X"));
        assert_eq!(
            split(b"  Save as   \x01^S"),
            pair("Save as", "Ctrl+Shift+S")
        );
        assert_eq!(split(b"  Help   F1"), pair("Help", "F1"));
        assert_eq!(split(b"  Plan B"), pair("Plan B", ""));
        assert_eq!(split(b"^O"), pair("^O", ""));
    }

    #[test]
    fn alerts_have_an_icon_a_message_and_buttons() {
        let buttons = vec!["OK".to_string(), "Cancel".to_string()];

        assert_eq!(
            alert("[2][Really|quit?][ OK |Cancel]"),
            Some((2, "Really\nquit?".to_string(), buttons))
        );
        assert_eq!(alert("[9][x][OK]"), None);
        assert_eq!(alert("[1][x]"), None);
        assert_eq!(alert("[1][x][a|b|c|d]"), None);
        assert_eq!(alert("Plain"), None);
    }

    #[test]
    fn positions_are_characters_and_a_pixel_offset() {
        assert_eq!(pixels(0x0002, 8), 16);
        assert_eq!(pixels(0x0302, 8), 19);
        assert_eq!(pixels(0xFF02, 8), 15);
        assert_eq!(text(b"Gr\x81n\x9E \x01"), "Grünß ");
        assert_eq!(merge("__:__", "12"), "12:__");
    }
}
