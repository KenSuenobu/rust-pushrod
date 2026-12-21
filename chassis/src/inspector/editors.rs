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

//! # Typed property editors
//!
//! Each kind of property gets an editor in the property grid that only accepts valid values.
//! A value that is not valid is marked in the grid and not applied.
//!
//! | Kind | Editor | Accepts |
//! |---|---|---|
//! | Text | text field ([`TEXT_EDITOR`]) | any text, or `@strings.NAME` naming a string |
//! | Position and size | drag value | whole numbers in range, dragged or typed |
//! | Other whole numbers | number field | whole numbers, clamped into range |
//! | Behavior flags | grouped check boxes ([`FLAGS`]) | on or off |
//! | Other true or false | check box | on or off |
//! | Enumerations | choice button | the listed names ([`cursor_choices`], alignments) |
//! | Color | swatch and hex field | `#RRGGBB` or `#RRGGBBAA` |
//! | Font | choice button ([`font_choices`]) | a registered font at a listed size |
//! | Image | choice button ([`image_choices`]) | `@images.NAME` or `@icons.NAME` |
//! | Icon | the [icon picker](crate::inspector::icon_picker) | `icon:NAME`, `@images.NAME`, or `@icons.NAME` |
//!
//! A property that refers to a resource is stored in the resource file by the resource's ID
//! ([`FormValue::String`], [`FormValue::ImageResource`], [`FormValue::IconResource`]); the grid
//! shows the reference (`@strings.OK_TEXT`) and the widget on the surface shows what it refers to.
//!
//! ```mermaid
//! flowchart LR
//!     property[Introspected property] --> choose[editor_of]
//!     names[Resource names and fonts] --> choose
//!     choose --> editor[PropertyEditor]
//!     editor -->|valid| apply[Applied: InspectorEdit]
//!     editor -->|not valid| mark[Marked, not applied]
//! ```

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use pushrod::font::{BUILT_IN_FAMILY, DEFAULT_SIZE};
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property as Stored};
use pushrod::pointer::PointerShape;
use pushrod::properties::{Property, PropertyKind};
use pushrod::registry::PropertyValue;
use pushrod::widget::Behavior;
use pushrod_extra_widgets::property_grid::{
    CustomEditor, GridProperty, PropertyEditor, editor_for,
};

use crate::editors::{icons, images, strings};
use crate::inspector::grid::{BEHAVIOR, Snapshot};
use crate::project::resources::{self, ResourceKind};

/// The kind name of the text editor that also takes string references, registered on the grid.
pub const TEXT_EDITOR: &str = "chassis.text";

/// The property that holds a widget's behavior flags, shown as [`FLAGS`] instead.
pub const BEHAVIOR_PROPERTY: &str = "behavior";

/// The behavior flags shown as check boxes, grouped under Behavior, in order: the row's name and
/// the flag.
pub const FLAGS: [(&str, Behavior); 7] = [
    ("Default", Behavior::DEFAULT_ACTION),
    ("Cancel", Behavior::CANCEL_ACTION),
    ("Toggle", Behavior::TOGGLE),
    ("Focusable", Behavior::FOCUSABLE),
    ("Dismisses dialog", Behavior::DISMISSES_DIALOG),
    ("Activate on press", Behavior::ACTIVATE_ON_PRESS),
    ("Exclusive", Behavior::EXCLUSIVE),
];

/// The font sizes a font can be chosen at, in points.
pub const FONT_SIZES: [u16; 8] = [9, 10, 11, 12, 13, 14, 16, 18];

/// The names of the resources a property can refer to, from the resource file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResourceNames {
    /// The strings' names, in ID order.
    pub strings: Vec<String>,
    /// The images' names, in ID order.
    pub images: Vec<String>,
    /// The icons' names, in ID order.
    pub icons: Vec<String>,
}

impl ResourceNames {
    /// Lists the names of a resource file's strings, images, and icons.
    ///
    /// # Arguments
    ///
    /// * `file` - The resource file.
    ///
    /// # Returns
    ///
    /// The names.
    pub fn of(file: &FormFile) -> Self {
        let res = &file.resources;

        Self {
            strings: res.strings.iter().map(|e| e.name.clone()).collect(),
            images: res.images.iter().map(|e| e.name.clone()).collect(),
            icons: res.icons.iter().map(|e| e.name.clone()).collect(),
        }
    }
}

/// A property's reference to a resource, as the grid shows it: `@strings.NAME`,
/// `@images.NAME`, or `@icons.NAME`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reference {
    /// A string, by name.
    String(String),
    /// An image, by name.
    Image(String),
    /// An icon, by name.
    Icon(String),
}

impl Reference {
    /// Reads a reference from text.
    ///
    /// # Arguments
    ///
    /// * `text` - The text, such as `@strings.OK_TEXT`.
    ///
    /// # Returns
    ///
    /// The reference, or `None` if the text starts with no reference prefix or names nothing
    /// after it.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        /// Makes a reference of one kind from a name.
        type Make = fn(String) -> Reference;

        let kinds: [(&str, Make); 3] = [
            (strings::REFERENCE_PREFIX, Self::String),
            (images::REFERENCE_PREFIX, Self::Image),
            (icons::REFERENCE_PREFIX, Self::Icon),
        ];

        kinds.iter().find_map(|(prefix, make)| {
            text.strip_prefix(prefix)
                .filter(|name| !name.is_empty())
                .map(|name| make(name.to_string()))
        })
    }

    /// Returns whether the resource the reference names exists.
    ///
    /// # Arguments
    ///
    /// * `names` - The resource file's names.
    ///
    /// # Returns
    ///
    /// `true` if there is a resource of that kind and name.
    pub fn exists(&self, names: &ResourceNames) -> bool {
        match self {
            Self::String(name) => names.strings.contains(name),
            Self::Image(name) => names.images.contains(name),
            Self::Icon(name) => names.icons.contains(name),
        }
    }

    /// Returns the value the resource file stores for the reference.
    ///
    /// # Arguments
    ///
    /// * `file` - The resource file.
    ///
    /// # Returns
    ///
    /// The stored reference by ID, or `None` if the resource does not exist.
    pub fn stored(&self, file: &FormFile) -> Option<FormValue> {
        match self {
            Self::String(name) => {
                resources::id_of(file, ResourceKind::Strings, name).map(FormValue::String)
            }
            Self::Image(name) => {
                resources::id_of(file, ResourceKind::Images, name).map(FormValue::ImageResource)
            }
            Self::Icon(name) => {
                resources::id_of(file, ResourceKind::Icons, name).map(FormValue::IconResource)
            }
        }
    }
}

/// Returns whether text starts like a resource reference, valid or not.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// `true` if it starts with `@strings.`, `@images.`, or `@icons.`.
pub fn looks_like_reference(text: &str) -> bool {
    let text = text.trim_start();

    [
        strings::REFERENCE_PREFIX,
        images::REFERENCE_PREFIX,
        icons::REFERENCE_PREFIX,
    ]
    .iter()
    .any(|prefix| text.starts_with(prefix))
}

/// Returns the reference a stored value makes, as the grid shows it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `value` - The stored value.
///
/// # Returns
///
/// `@strings.NAME`, `@images.NAME`, or `@icons.NAME`; `None` for a plain value or a reference to
/// nothing.
pub fn reference_label(file: &FormFile, value: &FormValue) -> Option<String> {
    match value {
        FormValue::String(id) => strings::reference_label(file, *id),
        FormValue::ImageResource(id) => images::reference_label(file, *id),
        FormValue::IconResource(id) => icons::reference_label(file, *id),
        _ => None,
    }
}

/// Lists an object's properties that refer to resources, as the grid shows them.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `record` - The object.
///
/// # Returns
///
/// Each referring property's name and its reference, such as `text` and `@strings.OK_TEXT`.
pub fn references_of(file: &FormFile, record: &ObjectRecord) -> BTreeMap<String, String> {
    record
        .properties
        .iter()
        .filter_map(|property| match property {
            Stored::Named { name, value } => {
                reference_label(file, value).map(|label| (name.clone(), label))
            }
            _ => None,
        })
        .collect()
}

/// Returns what a reference gives the widget: a string's text, or the key that draws an image or
/// an icon's image.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `reference` - The reference.
///
/// # Returns
///
/// The widget's value, or `None` if the resource does not exist or holds no picture.
pub fn resolve(file: &FormFile, reference: &Reference) -> Option<PropertyValue> {
    let image = |id: u32| images::picture(file, id).map(|(key, _)| PropertyValue::Text(key));

    match reference.stored(file)? {
        FormValue::String(id) => file
            .resources
            .strings
            .get(id)
            .map(|e| PropertyValue::Text(e.value.clone())),
        FormValue::ImageResource(id) => image(id),
        FormValue::IconResource(id) => image(file.resources.icons.get(id)?.value.image),
        _ => None,
    }
}

/// Returns whether a property holds an image: `image`, `icon`, `path`, or a name ending in
/// `_image` or `_icon`, holding text.
///
/// # Arguments
///
/// * `property` - The introspected property.
///
/// # Returns
///
/// `true` for an image or icon property.
pub fn is_image_property(property: &Property) -> bool {
    let name = property.name.as_str();

    property.kind == PropertyKind::Text
        && (matches!(name, "image" | "icon" | "path")
            || name.ends_with("_image")
            || name.ends_with("_icon"))
}

/// Returns the images and icons an image property can show.
///
/// # Arguments
///
/// * `names` - The resource file's names.
///
/// # Returns
///
/// `@images.NAME` for each image, then `@icons.NAME` for each icon.
pub fn image_choices(names: &ResourceNames) -> Vec<String> {
    names
        .images
        .iter()
        .map(|n| format!("{}{n}", images::REFERENCE_PREFIX))
        .chain(
            names
                .icons
                .iter()
                .map(|n| format!("{}{n}", icons::REFERENCE_PREFIX)),
        )
        .collect()
}

/// Returns the fonts a font property can be set to: each registered family at each of
/// [`FONT_SIZES`], such as `Open Sans 14`.
///
/// # Arguments
///
/// * `families` - The registered font families; the built-in family when empty.
/// * `current` - The property's value, listed first if it is not among them.
///
/// # Returns
///
/// The choices.
pub fn font_choices(families: &[String], current: &str) -> Vec<String> {
    let built_in = [BUILT_IN_FAMILY.to_string()];
    let families = if families.is_empty() {
        &built_in[..]
    } else {
        families
    };
    let mut choices: Vec<String> = families
        .iter()
        .flat_map(|family| {
            FONT_SIZES
                .iter()
                .map(move |size| format!("{family} {size}"))
        })
        .collect();

    if !current.is_empty() && !choices.iter().any(|c| c == current) {
        choices.insert(0, current.to_string());
    }

    choices
}

/// Returns the default font as [`font_choices`] names it.
///
/// # Returns
///
/// `Open Sans 14`.
pub fn default_font_choice() -> String {
    format!("{BUILT_IN_FAMILY} {DEFAULT_SIZE}")
}

/// Returns the pointer shapes a cursor property can be set to.
///
/// # Returns
///
/// The shapes' names, such as `arrow` and `text`.
pub fn cursor_choices() -> Vec<String> {
    PointerShape::ALL
        .iter()
        .map(|shape| shape.name().to_string())
        .collect()
}

/// Chooses the editor of an introspected widget property.
///
/// # Arguments
///
/// * `property` - The property.
/// * `names` - The resource file's names, for the image choices.
/// * `fonts` - The registered font families, for the font choices.
///
/// # Returns
///
/// Drag values for the position and size, a choice button for the cursor, fonts, images, and
/// icons, the text editor that takes string references for other text, a bounded number field
/// for the visual state, and otherwise the property grid's own choice (check box, number field,
/// color swatch).
pub fn editor_of(property: &Property, names: &ResourceNames, fonts: &[String]) -> PropertyEditor {
    let text = |value: &PropertyValue| match value {
        PropertyValue::Text(t) => t.clone(),
        _ => String::new(),
    };

    match (property.name.as_str(), property.kind) {
        ("x" | "y", PropertyKind::Int) => PropertyEditor::Drag {
            min: i64::from(i32::MIN),
            max: i64::from(i32::MAX),
        },
        ("width" | "height", PropertyKind::Int) => PropertyEditor::Drag {
            min: 0,
            max: i64::from(i32::MAX),
        },
        ("state", PropertyKind::Int) => PropertyEditor::Integer {
            min: 0,
            max: i64::from(u16::MAX),
        },
        ("cursor", PropertyKind::Text) => PropertyEditor::Choice(cursor_choices()),
        ("font", PropertyKind::Text) => {
            PropertyEditor::Choice(font_choices(fonts, &text(&property.value)))
        }
        _ if is_image_property(property) => PropertyEditor::Choice(image_choices(names)),
        (_, PropertyKind::Text) if matches!(editor_for(property), PropertyEditor::Text) => {
            PropertyEditor::Custom(TEXT_EDITOR.to_string())
        }
        _ => editor_for(property),
    }
}

/// Returns the flag a behavior row edits.
///
/// # Arguments
///
/// * `name` - The row's name, such as `Default`.
///
/// # Returns
///
/// The flag, or `None` if the row is not one of [`FLAGS`].
pub fn flag_of(name: &str) -> Option<Behavior> {
    FLAGS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, flag)| *flag)
}

/// Turns one flag on or off.
///
/// # Arguments
///
/// * `bits` - The flags.
/// * `flag` - The flag to change.
/// * `on` - `true` to turn it on.
///
/// # Returns
///
/// The flags with it changed.
pub fn with_flag(bits: u32, flag: Behavior, on: bool) -> u32 {
    let flag = u32::from(flag.bits());

    if on { bits | flag } else { bits & !flag }
}

/// Lists the behavior flags as check boxes, grouped under Behavior.
///
/// # Arguments
///
/// * `bits` - The widget's flags.
/// * `default` - The flags of a fresh widget of its type, for the changed marking; `None` if
///   unknown.
///
/// # Returns
///
/// One row per flag in [`FLAGS`].
pub fn flag_rows(bits: u32, default: Option<u32>) -> Vec<GridProperty> {
    let on = |bits: u32, flag: Behavior| PropertyValue::Bool(bits & u32::from(flag.bits()) != 0);

    FLAGS
        .iter()
        .map(|(name, flag)| {
            let row =
                GridProperty::new(BEHAVIOR, *name, on(bits, *flag)).editor(PropertyEditor::Bool);

            match default {
                Some(default) => row.default_value(on(default, *flag)),
                None => row,
            }
        })
        .collect()
}

/// Reads a whole number property value as flags.
///
/// # Arguments
///
/// * `value` - The value.
///
/// # Returns
///
/// The flags, or `None` if the value is not a whole number that fits.
pub fn bits_of(value: &PropertyValue) -> Option<u32> {
    match value {
        PropertyValue::Int(n) => u32::try_from(*n).ok(),
        _ => None,
    }
}

/// Works out what the widget on the surface is given for an edited row, from the resource file
/// the edit is (or was) in.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `record` - The edited object, in that file.
/// * `name` - The row.
/// * `value` - The row's value.
///
/// # Returns
///
/// The widget property and its value: `behavior` and the stored flags for a flag row; the text or
/// image key for a reference; otherwise the row's own name and value.  `None` for a reference to
/// nothing.
pub fn widget_value(
    file: &FormFile,
    record: &ObjectRecord,
    name: &str,
    value: &PropertyValue,
) -> Option<(String, PropertyValue)> {
    if flag_of(name).is_some() {
        return Some((
            BEHAVIOR_PROPERTY.to_string(),
            PropertyValue::Int(i64::from(record.behavior)),
        ));
    }

    match value {
        PropertyValue::Text(text) => match Reference::parse(text) {
            Some(reference) => resolve(file, &reference).map(|v| (name.to_string(), v)),
            None => Some((name.to_string(), value.clone())),
        },
        _ => Some((name.to_string(), value.clone())),
    }
}

/// The grid's text editor ([`TEXT_EDITOR`]): any text, or a reference to one of the resource
/// file's strings as `@strings.NAME`.  A reference to a string that does not exist, or to an image
/// or icon, is not valid.
#[derive(Debug, Clone)]
pub struct ResourceTextEditor {
    /// What the grid shows, for the resource file's names.
    shared: Rc<RefCell<Snapshot>>,
}

impl ResourceTextEditor {
    /// Creates the editor.
    ///
    /// # Arguments
    ///
    /// * `shared` - The grid's snapshot.
    ///
    /// # Returns
    ///
    /// The editor.
    pub fn new(shared: Rc<RefCell<Snapshot>>) -> Self {
        Self { shared }
    }
}

/// Reads text typed into a text property.
///
/// # Arguments
///
/// * `text` - What was typed.
/// * `names` - The resource file's names.
///
/// # Returns
///
/// The text, or the reference `@strings.NAME` trimmed; `None` for a reference to a string that
/// does not exist, or to an image or icon.
pub fn parse_text(text: &str, names: &ResourceNames) -> Option<PropertyValue> {
    if !looks_like_reference(text) {
        return Some(PropertyValue::Text(text.to_string()));
    }

    match Reference::parse(text)? {
        reference @ Reference::String(_) if reference.exists(names) => {
            Some(PropertyValue::Text(text.trim().to_string()))
        }
        _ => None,
    }
}

impl CustomEditor for ResourceTextEditor {
    /// Shows the text, or the reference.
    ///
    /// # Arguments
    ///
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// The text.
    fn format(&self, value: &PropertyValue) -> String {
        match value {
            PropertyValue::Text(text) => text.clone(),
            other => format!("{other:?}"),
        }
    }

    /// Reads what was typed: see [`parse_text`].
    ///
    /// # Arguments
    ///
    /// * `text` - What was typed.
    /// * `_current` - The value before the edit.
    ///
    /// # Returns
    ///
    /// The value, or `None` when it is not valid.
    fn parse(&self, text: &str, _current: &PropertyValue) -> Option<PropertyValue> {
        parse_text(text, &self.shared.borrow().names)
    }
}
