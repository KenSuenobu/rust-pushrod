// Property Grid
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

//! # Property grid
//!
//! A name and value inspector: two columns, names on the left and values on the right, grouped
//! under collapsible category header rows (Identity, Layout, Appearance, Behavior, ...).
//!
//! ```text
//!   ▼ Identity
//!       Name         SaveButton
//!   ▼ Appearance
//!       Text         Save            bold: changed from its default
//!       Background   ■ #3250A0       a color: swatch and hex
//!       Align        Center      ▼   an enumeration: a pop-up list
//!   ▼ Behavior
//!       Default      ☑               a boolean: a check box
//! ```
//!
//! The values come from a [`PropertySource`]: a [`PropertyList`] the application fills, a
//! [`WidgetProperties`] that reads any widget's properties through Pushrod's property
//! introspection ([`Widget::properties`]), or the application's own type.
//!
//! - **Clicking a category header** collapses or expands it.
//! - **Clicking a value** edits it in place, by its [`PropertyEditor`]: a text field for text,
//!   numbers, colors (`#RRGGBB`), fonts, and custom editors (Return commits, Escape cancels, a
//!   click elsewhere commits); a pop-up list for an enumeration; a click toggles a check box.
//! - **Dragging the divider** between the columns resizes them.
//! - **Scrolling:** while there are more rows than fit, a vertical scroll bar (the `"scroll"`
//!   part, [`SCROLL_PART`]) shows along the right edge by itself, and the rows end at its left
//!   edge; it hides again once they fit.  The wheel, the scroll bar, and moving the selection
//!   scroll the rows.
//! - **Keyboard**: Up and Down select, Left and Right collapse and expand the selected row's
//!   category, Return or F2 edits, Space toggles a check box, and Delete resets the value to its
//!   default.
//! - **Values changed from their defaults** are drawn in bold; [`PropertyGrid::reset`] (or
//!   Delete) sets the default back.
//! - **Mixed values**: a row marked [`GridProperty::mixed`] stands for several values that
//!   differ (one property of several selected objects).  Its value is drawn blank, a check box
//!   empty, and any value committed is applied, so one edit sets them all.
//! - **Bind buttons**: the rows named with [`PropertyGrid::set_bindable`] show a small link mark
//!   at the right of their name, in gray; clicking it posts [`PropertyBindRequested`], so the
//!   application can ask what the property follows.  The rows named with
//!   [`PropertyGrid::set_linked`] are bound already: their mark is drawn in ink.
//!
//! Every committed edit is applied to the source at once, then posts [`PropertyChanged`] with the
//! old and new values, so the application can record it for undo.  A value that is not valid, or
//! that the source refuses, is marked ([`PropertyGrid::invalid`]) and posts [`PropertyRefused`],
//! so the application can say why.
//!
//! `PropertyGrid` is a [`Composite`] with two parts: the `"editor"` (a standard `TextField`, shown
//! only while a value is edited) and the `"menu"` (a standard `Menu`, for enumerations).
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Browsing
//!     Browsing --> Editing: text value clicked, Return, or F2
//!     Editing --> Browsing: Return or a click elsewhere (PropertyChanged)
//!     Editing --> Browsing: Escape
//!     Browsing --> Choosing: enumeration clicked
//!     Choosing --> Browsing: choice made (PropertyChanged)
//!     Choosing --> Browsing: Escape, or a press outside
//!     Browsing --> Browsing: check box clicked, or Delete (PropertyChanged)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod::registry::PropertyValue;
//! use pushrod_extra_widgets::property_grid::{
//!     GridProperty, PropertyEditor, PropertyGrid, PropertyGridCallbacks, PropertyList,
//! };
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(400, 300), 30);
//! let source = PropertyList::new([
//!     GridProperty::new("Identity", "name", PropertyValue::Text("SaveButton".into())),
//!     GridProperty::new("Behavior", "default", PropertyValue::Bool(true))
//!         .default_value(PropertyValue::Bool(false)),
//!     GridProperty::new("Appearance", "align", PropertyValue::Text("center".into()))
//!         .editor(PropertyEditor::choice(["start", "center", "end"])),
//! ]);
//! let grid = engine.add_widget(PropertyGrid::new(source).at(10, 10).size(266, 200));
//!
//! engine.on_property_change(grid, |log, _ui, _id, change| {
//!     log.push(format!("{}: {:?} -> {:?}", change.name, change.old, change.new));
//! });
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::properties::{Property, PropertyKind};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::menu::{Menu, MenuItem};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};
use pushrod_widgets::text_field::TextField;

use crate::drag_value;

/// The name of the in-place text editor part.
pub const EDITOR_PART: &str = "editor";

/// The name of the enumeration menu part.
pub const MENU_PART: &str = "menu";

/// The name of the vertical scroll bar part, shown only while there are more rows than fit.
pub const SCROLL_PART: &str = "scroll";

/// The height of every row, in pixels.
pub const ROW_HEIGHT: u32 = 20;

/// The width of the name column of a new grid, in pixels.
pub const DEFAULT_DIVIDER: u32 = 110;

/// The narrowest either column can be dragged to, in pixels.
pub const MIN_COLUMN: u32 = 40;

/// How far from the divider, in pixels, a press starts dragging it.
pub const DIVIDER_GRIP: i32 = 3;

/// The fill of a category header row.
pub const HEADER_COLOR: Color = Color::RGBA(200, 200, 200, 255);

/// The lines between rows and between the two columns.
pub const GRID_LINE_COLOR: Color = Color::RGBA(220, 220, 220, 255);

/// The text, border, and selection color.
pub const INK: Color = Color::BLACK;

/// The text color of a read-only value.
pub const READ_ONLY_COLOR: Color = Color::RGBA(120, 120, 120, 255);

/// The mark of a value that was typed but not applied: a bar at the left of its row, and its
/// name in this color.
pub const INVALID_COLOR: Color = Color::RGBA(200, 0, 0, 255);

/// The width of the bar that marks a value not applied, in pixels.
const INVALID_BAR: u32 = 4;

/// The category given to a [`WidgetProperties`] property it has no other category for.
pub const OTHER_CATEGORY: &str = "Appearance";

/// The categories [`WidgetProperties`] lists first, in this order; others follow.
pub const CATEGORY_ORDER: [&str; 4] = ["Identity", "Appearance", "Layout", "Behavior"];

/// The font size of names and values.
const FONT_SIZE: u16 = 13;

/// How far in from the left edge a property name starts, in pixels.
const NAME_INDENT: i32 = 18;

/// How far in from the left edge a category name starts, in pixels.
const CATEGORY_INDENT: i32 = 20;

/// The space before a value, in pixels.
const VALUE_PADDING: i32 = 6;

/// The side of a check box, in pixels.
const CHECK_SIZE: u32 = 13;

/// The width and height of a color swatch, in pixels.
const SWATCH: Size = Size { w: 14, h: 12 };

/// The width of a triangle (category header and enumeration arrow), in pixels.
const TRIANGLE: i32 = 9;

/// The space an enumeration's arrow takes at the right of its value, in pixels.
const ARROW_SPACE: u32 = 18;

/// The width of the bind button at the right of a property's name, in pixels.
pub const BIND_BUTTON: u32 = 16;

/// The color of the link mark of a property that can be bound but is not.
pub const UNLINKED_COLOR: Color = Color::RGBA(170, 170, 170, 255);

/// How many rows one wheel step scrolls.
const WHEEL_ROWS: i32 = 3;

/// The size of a grid made by [`PropertyGrid::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 266, h: 240 };

/// The events a property grid emits, for the registry.
pub const PROPERTY_GRID_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "PropertyChanged",
        "A value was committed: typed, chosen, toggled, or reset.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("name", "String"),
            PayloadField::new("old", "PropertyValue"),
            PayloadField::new("new", "PropertyValue"),
        ],
    )
    .default_event()
    .with_callback("on_property_change"),
    EventInfo::new(
        "PropertyRefused",
        "A value was not applied: its text is not valid, or the source refused it.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("name", "String"),
            PayloadField::new("text", "String"),
        ],
    )
    .with_callback("on_property_refused"),
    EventInfo::new(
        "PropertyPickRequested",
        "A value with a picker editor was clicked: the application shows its picker.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("name", "String"),
        ],
    )
    .with_callback("on_property_pick"),
    EventInfo::new(
        "PropertyBindRequested",
        "The bind button of a property was clicked: the application asks what it follows.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("name", "String"),
        ],
    ),
];

/// Payload of the custom event posted when a value is committed and applied to the source.
/// Receive it with [`PropertyGridCallbacks::on_property_change`], or with
/// `Engine::on_custom::<PropertyChanged, _>`.  Not to be confused with the core's
/// `EngineEvent::PropertyChanged`, which a [`WidgetProperties`] source also causes.
#[derive(Debug, Clone, PartialEq)]
pub struct PropertyChanged {
    /// The property grid.
    pub id: WidgetId,
    /// The property's name.
    pub name: String,
    /// The value before the edit, for undo.
    pub old: PropertyValue,
    /// The value after the edit, as the source holds it.
    pub new: PropertyValue,
}

/// Payload of the custom event posted when a value is not applied: the typed text is not valid,
/// or the source refused the value.  The property is marked ([`PropertyGrid::invalid`]).
/// Receive it with [`PropertyGridCallbacks::on_property_refused`], or with
/// `Engine::on_custom::<PropertyRefused, _>`, to tell the user why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyRefused {
    /// The property grid.
    pub id: WidgetId,
    /// The property's name.
    pub name: String,
    /// The text that was typed, or the refused value as text.
    pub text: String,
}

/// Payload of the custom event posted when a [`PropertyEditor::Picker`] value is activated.
/// The application shows its own picker and applies the choice, for example with
/// [`PropertyGrid::set_value`].  Receive it with [`PropertyGridCallbacks::on_property_pick`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyPickRequested {
    /// The property grid.
    pub id: WidgetId,
    /// The property's name.
    pub name: String,
}

/// Payload of the custom event posted when a property's bind button is clicked (see
/// [`PropertyGrid::set_bindable`]).  The application asks what the property follows.  Receive it
/// with `Engine::on_custom::<PropertyBindRequested, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyBindRequested {
    /// The property grid.
    pub id: WidgetId,
    /// The property's name.
    pub name: String,
}

/// How a property's value is shown and edited.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PropertyEditor {
    /// Text, edited in a text field.
    Text,
    /// A whole number, edited in a text field; values outside the range are clamped into it.
    Integer {
        /// The smallest value allowed.
        min: i64,
        /// The largest value allowed.
        max: i64,
    },
    /// A whole number shown as a drag value (as the extra-widgets
    /// [`DragValue`](crate::drag_value::DragValue)): drag the value sideways to change it by one
    /// per pixel (Shift for a tenth, Ctrl for ten), or click it to type a number or arithmetic
    /// such as `12*4+2`.  Values outside the range are clamped into it.
    Drag {
        /// The smallest value allowed.
        min: i64,
        /// The largest value allowed.
        max: i64,
    },
    /// A number with a fractional part, edited in a text field.
    Float,
    /// True or false, shown as a check box that a click toggles.
    Bool,
    /// One of a fixed list of names, chosen from a pop-up list.  A text value holds the name; a
    /// whole-number value holds the position in the list.
    Choice(Vec<String>),
    /// A color, shown as a swatch and `#RRGGBB` (`#RRGGBBAA` when not opaque), edited as hex.
    Color,
    /// A font, edited as text (such as `Open Sans 13`).
    Font,
    /// An editor the application registered with [`PropertyGrid::register_editor`], by kind name.
    Custom(String),
    /// A value chosen in a picker the application shows: the value is drawn with an ellipsis
    /// (`...`), and a click or Return posts [`PropertyPickRequested`].
    Picker,
}

impl PropertyEditor {
    /// Creates an enumeration editor.
    ///
    /// # Arguments
    ///
    /// * `choices` - The names to choose from, in list order.
    ///
    /// # Returns
    ///
    /// [`PropertyEditor::Choice`].
    pub fn choice<I>(choices: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        Self::Choice(choices.into_iter().map(Into::into).collect())
    }

    /// Returns the editor that suits a value's kind: a check box for booleans, an unbounded
    /// integer field for whole numbers, and so on.
    ///
    /// # Arguments
    ///
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// The editor.
    pub fn for_value(value: &PropertyValue) -> Self {
        match PropertyKind::of(value) {
            PropertyKind::Bool => Self::Bool,
            PropertyKind::Int => Self::Integer {
                min: i64::MIN,
                max: i64::MAX,
            },
            PropertyKind::Float => Self::Float,
            PropertyKind::Color => Self::Color,
            _ => Self::Text,
        }
    }

    /// Returns whether the value is edited by typing in the in-place text field.
    ///
    /// # Returns
    ///
    /// `false` for [`PropertyEditor::Bool`], [`PropertyEditor::Choice`], and
    /// [`PropertyEditor::Picker`].
    pub fn is_typed(&self) -> bool {
        !matches!(self, Self::Bool | Self::Choice(_) | Self::Picker)
    }
}

/// An editor for a kind of value the grid doesn't know, registered by kind name with
/// [`PropertyGrid::register_editor`] and used by properties whose editor is
/// [`PropertyEditor::Custom`] with that name.  The value is shown as [`CustomEditor::format`]
/// gives it and edited as text, read back with [`CustomEditor::parse`].
pub trait CustomEditor: fmt::Debug {
    /// Turns a value into the text shown and edited.
    ///
    /// # Arguments
    ///
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// The text.
    fn format(&self, value: &PropertyValue) -> String;

    /// Reads a value from the text typed.
    ///
    /// # Arguments
    ///
    /// * `text` - What was typed.
    /// * `current` - The value before the edit.
    ///
    /// # Returns
    ///
    /// The new value, or `None` to reject the text and keep the current value.
    fn parse(&self, text: &str, current: &PropertyValue) -> Option<PropertyValue>;
}

/// One row of a property grid: a named, categorized value with its editor and default.
#[derive(Debug, Clone, PartialEq)]
pub struct GridProperty {
    /// The name shown in the left column and reported in [`PropertyChanged`].
    pub name: String,
    /// The category header the row is listed under.
    pub category: String,
    /// How the value is shown and edited.
    pub editor: PropertyEditor,
    /// The current value.
    pub value: PropertyValue,
    /// The default value; `None` when there is none, so the value is never shown as changed.
    pub default: Option<PropertyValue>,
    /// Whether the value is shown but cannot be edited.
    pub read_only: bool,
    /// Whether the row stands for several values that differ, such as one property of several
    /// selected objects: the value is drawn blank (a check box empty), never bold, and any
    /// value committed is applied, even the one [`GridProperty::value`] holds.
    pub mixed: bool,
}

impl GridProperty {
    /// Creates a property with the editor that suits its value ([`PropertyEditor::for_value`]),
    /// no default, and editable.
    ///
    /// # Arguments
    ///
    /// * `category` - The category header to list it under.
    /// * `name` - The property's name.
    /// * `value` - The current value.
    ///
    /// # Returns
    ///
    /// The property.
    pub fn new(category: impl Into<String>, name: impl Into<String>, value: PropertyValue) -> Self {
        Self {
            name: name.into(),
            category: category.into(),
            editor: PropertyEditor::for_value(&value),
            value,
            default: None,
            read_only: false,
            mixed: false,
        }
    }

    /// Sets how the value is shown and edited.
    ///
    /// # Arguments
    ///
    /// * `editor` - The editor.
    ///
    /// # Returns
    ///
    /// The property, for chaining.
    #[must_use]
    pub fn editor(mut self, editor: PropertyEditor) -> Self {
        self.editor = editor;
        self
    }

    /// Sets the default value: a different current value is drawn in bold, and reset sets it.
    ///
    /// # Arguments
    ///
    /// * `default` - The default.
    ///
    /// # Returns
    ///
    /// The property, for chaining.
    #[must_use]
    pub fn default_value(mut self, default: PropertyValue) -> Self {
        self.default = Some(default);
        self
    }

    /// Makes the value read-only, or editable again.
    ///
    /// # Arguments
    ///
    /// * `read_only` - `true` to show the value without letting it be edited.
    ///
    /// # Returns
    ///
    /// The property, for chaining.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Marks the row as standing for several values that differ, or for one value again.
    ///
    /// # Arguments
    ///
    /// * `mixed` - `true` to draw the value blank, as several values that differ.
    ///
    /// # Returns
    ///
    /// The property, for chaining.
    #[must_use]
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }

    /// Returns whether the value differs from its default.
    ///
    /// # Returns
    ///
    /// `true` when there is a default and the value is not it; `false` for a mixed row, whose
    /// values differ among themselves.
    pub fn is_changed(&self) -> bool {
        !self.mixed && self.default.as_ref().is_some_and(|d| *d != self.value)
    }
}

/// Where a property grid's rows come from, and where its edits go.
///
/// Both methods get the window's widgets, so a source can read and change widgets (as
/// [`WidgetProperties`] does); a source holding its own data ignores them.
pub trait PropertySource: fmt::Debug {
    /// Lists the properties to show, in order.  Rows are grouped under their categories, which
    /// appear in the order they are first met.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    ///
    /// # Returns
    ///
    /// The properties with their current values.
    fn properties(&self, cache: &WidgetCache) -> Vec<GridProperty>;

    /// Changes a property.  The grid lists the properties again afterwards, so the source may
    /// adjust the value it was given.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `name` - The property's name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the value is applied.
    ///
    /// # Errors
    ///
    /// An error when the property is unknown or the value is not accepted; the grid then keeps
    /// the old value and logs the error.
    fn set_property(
        &mut self,
        cache: &mut WidgetCache,
        name: &str,
        value: &PropertyValue,
    ) -> Result<()>;
}

/// A [`PropertySource`] that holds its properties itself: for settings, documents, or any
/// application data.  Read the edited values back with [`PropertyGrid::value`] or the
/// [`PropertyChanged`] event.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PropertyList {
    /// The properties, in order.
    properties: Vec<GridProperty>,
}

impl PropertyList {
    /// Creates a list of properties.
    ///
    /// # Arguments
    ///
    /// * `properties` - The properties, in order.
    ///
    /// # Returns
    ///
    /// The source.
    pub fn new(properties: impl IntoIterator<Item = GridProperty>) -> Self {
        Self {
            properties: properties.into_iter().collect(),
        }
    }

    /// Returns the properties.
    ///
    /// # Returns
    ///
    /// The properties, in order, with their current values.
    pub fn get_properties(&self) -> &[GridProperty] {
        &self.properties
    }
}

impl PropertySource for PropertyList {
    /// Lists the properties held.
    ///
    /// # Arguments
    ///
    /// * `_cache` - Not used.
    ///
    /// # Returns
    ///
    /// A copy of the properties.
    fn properties(&self, _cache: &WidgetCache) -> Vec<GridProperty> {
        self.properties.clone()
    }

    /// Changes a property held, keeping its kind; a mixed property holds one value from then
    /// on.
    ///
    /// # Arguments
    ///
    /// * `_cache` - Not used.
    /// * `name` - The property's name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the value is applied.
    ///
    /// # Errors
    ///
    /// [`Error::Property`] if there is no such property, it is read-only, or the value is of
    /// another kind.
    fn set_property(
        &mut self,
        _cache: &mut WidgetCache,
        name: &str,
        value: &PropertyValue,
    ) -> Result<()> {
        let property = self
            .properties
            .iter_mut()
            .find(|p| p.name == name)
            .ok_or_else(|| Error::property(name, "no such property"))?;

        if property.read_only {
            return Err(Error::property(name, "read-only"));
        }

        if PropertyKind::of(&property.value) != PropertyKind::of(value) {
            return Err(Error::property(name, "a value of another kind"));
        }

        property.value = value.clone();
        property.mixed = false;

        Ok(())
    }
}

/// A [`PropertySource`] that shows a widget's properties through Pushrod's property
/// introspection ([`Widget::properties`] and [`WidgetCache::set_property`]), so any widget,
/// registered or not, appears without code of its own.  Edits also emit the core's
/// `EngineEvent::PropertyChanged`.
///
/// The widget's name ([`Widget::name`]) is listed first, as `name` under Identity.  The other
/// properties get a category from [`category_for`] and an editor from [`editor_for`], unless set
/// with [`WidgetProperties::category`] or [`WidgetProperties::editor`].  Values are shown as
/// changed only against defaults given with [`WidgetProperties::defaults_from`] or
/// [`WidgetProperties::defaults`].
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetProperties {
    /// The widget shown.
    target: WidgetId,
    /// The default of each property, by name.
    defaults: BTreeMap<String, PropertyValue>,
    /// Categories set by the application, by property name.
    categories: BTreeMap<String, String>,
    /// Editors set by the application, by property name.
    editors: BTreeMap<String, PropertyEditor>,
}

impl WidgetProperties {
    /// Creates a source showing a widget's properties, with no defaults.
    ///
    /// # Arguments
    ///
    /// * `target` - The widget.
    ///
    /// # Returns
    ///
    /// The source.
    pub fn new(target: WidgetId) -> Self {
        Self {
            target,
            defaults: BTreeMap::new(),
            categories: BTreeMap::new(),
            editors: BTreeMap::new(),
        }
    }

    /// Takes the defaults from a widget of the same type as made fresh, such as
    /// `Button::new("")` or one made by the registry with no properties.
    ///
    /// # Arguments
    ///
    /// * `fresh` - The freshly made widget.
    ///
    /// # Returns
    ///
    /// The source, for chaining.
    #[must_use]
    pub fn defaults_from(self, fresh: &dyn Widget) -> Self {
        let mut defaults = fresh.properties();

        defaults.push(Property::text("name", fresh.name().unwrap_or_default()));
        self.defaults(defaults)
    }

    /// Sets the default of each property listed.
    ///
    /// # Arguments
    ///
    /// * `defaults` - The defaults.
    ///
    /// # Returns
    ///
    /// The source, for chaining.
    #[must_use]
    pub fn defaults(mut self, defaults: impl IntoIterator<Item = Property>) -> Self {
        self.defaults
            .extend(defaults.into_iter().map(|p| (p.name, p.value)));
        self
    }

    /// Lists a property under another category than [`category_for`] gives.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    /// * `category` - The category.
    ///
    /// # Returns
    ///
    /// The source, for chaining.
    #[must_use]
    pub fn category(mut self, name: impl Into<String>, category: impl Into<String>) -> Self {
        self.categories.insert(name.into(), category.into());
        self
    }

    /// Edits a property with another editor than [`editor_for`] gives, such as a
    /// [`PropertyEditor::Custom`] one.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    /// * `editor` - The editor.
    ///
    /// # Returns
    ///
    /// The source, for chaining.
    #[must_use]
    pub fn editor(mut self, name: impl Into<String>, editor: PropertyEditor) -> Self {
        self.editors.insert(name.into(), editor);
        self
    }

    /// Returns the widget shown.
    ///
    /// # Returns
    ///
    /// Its ID.
    pub fn target(&self) -> WidgetId {
        self.target
    }

    /// Turns one introspected property into a row.
    ///
    /// # Arguments
    ///
    /// * `property` - The property.
    ///
    /// # Returns
    ///
    /// The row, with its category, editor, and default.
    fn row(&self, property: &Property) -> GridProperty {
        let category = self
            .categories
            .get(&property.name)
            .cloned()
            .unwrap_or_else(|| category_for(property).to_string());
        let editor = self
            .editors
            .get(&property.name)
            .cloned()
            .unwrap_or_else(|| editor_for(property));

        GridProperty {
            name: property.name.clone(),
            category,
            editor,
            value: property.value.clone(),
            default: self.defaults.get(&property.name).cloned(),
            read_only: false,
            mixed: false,
        }
    }
}

impl PropertySource for WidgetProperties {
    /// Lists the widget's name and properties, sorted by category ([`CATEGORY_ORDER`] first),
    /// keeping the widget's order within each.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    ///
    /// # Returns
    ///
    /// The rows; none if the widget is gone.
    fn properties(&self, cache: &WidgetCache) -> Vec<GridProperty> {
        let Some(widget) = cache.get(self.target) else {
            return Vec::new();
        };
        let mut listed = widget.properties();

        if !listed.iter().any(|p| p.name == "name") {
            listed.insert(0, Property::text("name", widget.name().unwrap_or_default()));
        }

        let mut rows: Vec<GridProperty> = listed.iter().map(|p| self.row(p)).collect();
        let rank = |category: &str| {
            CATEGORY_ORDER
                .iter()
                .position(|c| *c == category)
                .unwrap_or(CATEGORY_ORDER.len())
        };

        rows.sort_by_key(|row| rank(&row.category));
        rows
    }

    /// Changes the widget's property, or its name.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `name` - The property's name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the value is applied.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownWidget`] if the widget is gone, or the widget's [`Error::Property`].
    fn set_property(
        &mut self,
        cache: &mut WidgetCache,
        name: &str,
        value: &PropertyValue,
    ) -> Result<()> {
        let target = self.target;
        let widget = cache
            .get_mut(target)
            .ok_or(Error::UnknownWidget { id: target })?;

        if name == "name" && !widget.properties().iter().any(|p| p.name == "name") {
            let PropertyValue::Text(text) = value else {
                return Err(Error::property(name, "must be text"));
            };

            widget.set_name((!text.is_empty()).then_some(text.as_str()));
            return Ok(());
        }

        cache.set_property(target, name, value).map(|_| ())
    }
}

/// Chooses the category of an introspected property: `name` under Identity, position, size,
/// stretch, margins, and alignment under Layout, `hidden`, `enabled`, `tooltip`, `cursor`,
/// `behavior`, `state`, and other true-or-false values under Behavior, and the rest under
/// Appearance ([`OTHER_CATEGORY`]).
///
/// # Arguments
///
/// * `property` - The property.
///
/// # Returns
///
/// The category.
pub fn category_for(property: &Property) -> &'static str {
    match property.name.as_str() {
        "name" | "id" => "Identity",
        "x" | "y" | "width" | "height" | "stretch" => "Layout",
        name if name.starts_with("margin_") || name.starts_with("align_") => "Layout",
        "hidden" | "enabled" | "tooltip" | "cursor" | "behavior" | "state" => "Behavior",
        _ if property.kind == PropertyKind::Bool => "Behavior",
        _ => OTHER_CATEGORY,
    }
}

/// Chooses the editor of an introspected property: the alignments choose from `start`,
/// `center`, `end`, and `fill`; positions and sizes are whole numbers in the ranges the core
/// accepts; a property named `font` is a font; the rest follow [`PropertyEditor::for_value`].
///
/// # Arguments
///
/// * `property` - The property.
///
/// # Returns
///
/// The editor.
pub fn editor_for(property: &Property) -> PropertyEditor {
    match (property.name.as_str(), property.kind) {
        ("align_horizontal" | "align_vertical", PropertyKind::Text) => {
            PropertyEditor::choice(["start", "center", "end", "fill"])
        }
        ("x" | "y", PropertyKind::Int) => PropertyEditor::Integer {
            min: i64::from(i32::MIN),
            max: i64::from(i32::MAX),
        },
        ("width" | "height", PropertyKind::Int) => PropertyEditor::Integer {
            min: 0,
            max: i64::from(u32::MAX),
        },
        ("font", PropertyKind::Text) => PropertyEditor::Font,
        _ => PropertyEditor::for_value(&property.value),
    }
}

/// Formats a value as the grid shows it: colors as `#RRGGBB`, or `#RRGGBBAA` when not opaque.
///
/// # Arguments
///
/// * `value` - The value.
///
/// # Returns
///
/// The text.
pub fn format_value(value: &PropertyValue) -> String {
    match value {
        PropertyValue::Bool(b) => b.to_string(),
        PropertyValue::Int(i) => i.to_string(),
        PropertyValue::Float(f) => f.to_string(),
        PropertyValue::Text(t) => t.clone(),
        PropertyValue::Color(c) if c.a == 255 => format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b),
        PropertyValue::Color(c) => format!("#{:02X}{:02X}{:02X}{:02X}", c.r, c.g, c.b, c.a),
        // A kind added in a later 1.x release: show its debug form until the grid learns it.
        other => format!("{other:?}"),
    }
}

/// Rounds a number to a whole number within a range.
///
/// # Arguments
///
/// * `value` - The number.
/// * `min` - The smallest value allowed.
/// * `max` - The largest value allowed.
///
/// # Returns
///
/// The whole number, clamped into the range.
fn clamp_whole(value: f64, min: i64, max: i64) -> i64 {
    (value.round() as i64).clamp(min, max.max(min))
}

/// Reads `#RRGGBB` or `#RRGGBBAA` (the `#` may be left out; either case).
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The color, or `None` if the text is in neither form.
pub fn parse_color(text: &str) -> Option<Color> {
    let text = text.trim();
    let hex = text.strip_prefix('#').unwrap_or(text);

    if (hex.len() != 6 && hex.len() != 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }

    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();

    Some(Color::RGBA(
        byte(0)?,
        byte(2)?,
        byte(4)?,
        if hex.len() == 8 { byte(6)? } else { 255 },
    ))
}

/// A row as shown, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridRow {
    /// A category header, by its position in [`PropertyGrid::categories`].
    Category(usize),
    /// A property, by its position in [`PropertyGrid::properties`].
    Property(usize),
}

/// A change made the next time the parts are synced, where the source and the parts can be
/// reached.
#[derive(Debug, Clone, PartialEq)]
enum Request {
    /// List the properties from the source again.
    Load,
    /// Open the text editor on a property.
    Edit(String),
    /// Open the enumeration menu of a property.
    Choose(String),
    /// Commit what the text editor holds to a property, and close it.
    Commit(String),
    /// Return was pressed in the text editor: commit, or keep it open when the text is not a
    /// valid value.
    Submit(String),
    /// The text editor lost the focus: commit unless the edit is already over.
    Finish,
    /// Close the text editor without committing.
    Cancel,
    /// Apply a value to a property.
    Set(String, PropertyValue),
    /// Ask the application to show its picker for a property.
    Pick(String),
    /// Ask the application what a property follows: its bind button was clicked.
    Bind(String),
}

/// A name and value inspector.  See the [module documentation](self).
#[derive(Debug)]
pub struct PropertyGrid {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: `"editor"`, `"menu"`, and `"scroll"`.
    parts: PartList,
    /// Where the properties come from.
    source: Box<dyn PropertySource>,
    /// The properties as last listed by the source.
    properties: Vec<GridProperty>,
    /// The categories, in the order they are first met.
    categories: Vec<String>,
    /// The collapsed categories, by name.
    collapsed: BTreeSet<String>,
    /// The editors registered for [`PropertyEditor::Custom`] kinds, by kind name.
    custom: BTreeMap<String, Box<dyn CustomEditor>>,
    /// The width of the name column, in pixels.
    divider: u32,
    /// Whether the divider is being dragged.
    dragging: bool,
    /// The first row shown.
    scroll: usize,
    /// Whether the user moved the scroll bar since the parts were last synced.
    scroll_moved: bool,
    /// The selected property, by name.
    selected: Option<String>,
    /// The property the text editor is open on (or about to be), by name.
    editing: Option<String>,
    /// The property whose enumeration menu is open, by name.
    choosing: Option<String>,
    /// The changes waiting for the next sync, in order.
    requests: Vec<Request>,
    /// The font of names and values.
    font: Font,
    /// The property whose typed value was not applied, by name; marked until it is edited again.
    invalid: Option<String>,
    /// A drag value being pressed or dragged.
    scrub: Option<Scrub>,
    /// The properties that show a bind button, by name.
    bindable: BTreeSet<String>,
    /// The properties that are bound, whose link mark is drawn in ink, by name.
    linked: BTreeSet<String>,
}

/// A press on a [`PropertyEditor::Drag`] value: a drag in progress, or a click if the pointer
/// does not move.
#[derive(Debug, Clone, PartialEq)]
struct Scrub {
    /// The property, by name.
    name: String,
    /// Where the press was, relative to the grid.
    start_x: i32,
    /// Where the pointer was at the last step.
    last_x: i32,
    /// Whether the pointer has moved past the drag threshold, so this is a drag.
    moved: bool,
    /// The value so far, unrounded.
    value: f64,
    /// The smallest value allowed.
    min: i64,
    /// The largest value allowed.
    max: i64,
}

impl PropertyGrid {
    /// Creates a grid showing a source's properties, 266 by 240 pixels.  The properties are
    /// listed when the grid is added to a window.
    ///
    /// # Arguments
    ///
    /// * `source` - Where the properties come from: a [`PropertyList`], a
    ///   [`WidgetProperties`], or the application's own [`PropertySource`].
    ///
    /// # Returns
    ///
    /// The new grid.
    pub fn new(source: impl PropertySource + 'static) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD
                | EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::ENGINE,
        );

        let mut grid = Self {
            core,
            parts: PartList::new(),
            source: Box::new(source),
            properties: Vec::new(),
            categories: Vec::new(),
            collapsed: BTreeSet::new(),
            custom: BTreeMap::new(),
            divider: DEFAULT_DIVIDER,
            dragging: false,
            scroll: 0,
            scroll_moved: false,
            selected: None,
            editing: None,
            choosing: None,
            requests: vec![Request::Load],
            font: Font::default().with_size(FONT_SIZE),
            invalid: None,
            scrub: None,
            bindable: BTreeSet::new(),
            linked: BTreeSet::new(),
        };

        grid.set_behavior(Behavior::FOCUSABLE);
        grid.set_color(Color::WHITE);
        grid
    }

    /// Sets the grid's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The grid, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the grid's size.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The grid, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the width of the name column.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels; kept so both columns are at least [`MIN_COLUMN`] wide.
    ///
    /// # Returns
    ///
    /// The grid, for chaining.
    #[must_use]
    pub fn divider(mut self, width: u32) -> Self {
        self.set_divider(width);
        self
    }

    /// Registers an editor for a custom kind of value, used by properties whose editor is
    /// [`PropertyEditor::Custom`] with the same kind name.  A kind registered again is replaced.
    ///
    /// # Arguments
    ///
    /// * `kind` - The kind name, such as `"percent"`.
    /// * `editor` - The editor.
    ///
    /// # Returns
    ///
    /// The grid, for chaining.
    #[must_use]
    pub fn with_editor(
        mut self,
        kind: impl Into<String>,
        editor: impl CustomEditor + 'static,
    ) -> Self {
        self.register_editor(kind, editor);
        self
    }

    /// Registers an editor for a custom kind of value.  See [`PropertyGrid::with_editor`].
    ///
    /// # Arguments
    ///
    /// * `kind` - The kind name.
    /// * `editor` - The editor.
    pub fn register_editor(
        &mut self,
        kind: impl Into<String>,
        editor: impl CustomEditor + 'static,
    ) {
        self.custom.insert(kind.into(), Box::new(editor));
        self.set_invalidated(true);
    }

    /// Replaces the source.  Its properties are listed the next time the grid is drawn; an edit
    /// in progress is dropped, and so is the invalid mark ([`PropertyGrid::invalid`]), which
    /// named a property of the old source.  Collapsed categories stay collapsed.
    ///
    /// # Arguments
    ///
    /// * `source` - The new source.
    pub fn set_source(&mut self, source: impl PropertySource + 'static) {
        self.source = Box::new(source);
        self.scroll = 0;
        self.selected = None;
        self.invalid = None;

        if self.editing.take().is_some() {
            self.ask(Request::Cancel);
        }

        self.ask(Request::Load);
    }

    /// Returns the source.
    ///
    /// # Returns
    ///
    /// The source the grid lists and edits.
    pub fn source(&self) -> &dyn PropertySource {
        self.source.as_ref()
    }

    /// Lists the properties from the source again the next time the grid is drawn, such as
    /// after the application changed the widget or data shown.
    pub fn refresh(&mut self) {
        self.ask(Request::Load);
    }

    /// Changes a property as if the user had: the value is applied to the source and
    /// [`PropertyChanged`] is posted, the next time the grid is drawn.  Use it for undo and redo.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    /// * `value` - The new value.
    pub fn set_value(&mut self, name: impl Into<String>, value: PropertyValue) {
        self.ask(Request::Set(name.into(), value));
    }

    /// Sets a property back to its default, as Delete does.  Nothing happens for a property
    /// with no default, a read-only one, or one already at its default; a mixed one is reset,
    /// as some of its values may differ from the default.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// `true` if a reset was queued.
    pub fn reset(&mut self, name: &str) -> bool {
        let Some(property) = self.property(name) else {
            return false;
        };

        if property.read_only || !(property.is_changed() || property.mixed) {
            return false;
        }

        let Some(default) = property.default.clone() else {
            return false;
        };

        self.ask(Request::Set(name.to_string(), default));
        true
    }

    /// Returns the properties shown, as the source last listed them.
    ///
    /// # Returns
    ///
    /// The properties, in the source's order; empty until the grid is first drawn.
    pub fn properties(&self) -> &[GridProperty] {
        &self.properties
    }

    /// Finds a property by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// The property, or `None` if it is not shown.
    pub fn property(&self, name: &str) -> Option<&GridProperty> {
        self.properties.iter().find(|p| p.name == name)
    }

    /// Returns a property's current value.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// The value, or `None` if the property is not shown.
    pub fn value(&self, name: &str) -> Option<&PropertyValue> {
        self.property(name).map(|p| &p.value)
    }

    /// Returns the categories, in the order they are shown.
    ///
    /// # Returns
    ///
    /// The category names.
    pub fn categories(&self) -> &[String] {
        &self.categories
    }

    /// Collapses or expands a category.
    ///
    /// # Arguments
    ///
    /// * `category` - The category's name.
    /// * `collapsed` - `true` to hide its rows.
    pub fn set_collapsed(&mut self, category: &str, collapsed: bool) {
        let changed = if collapsed {
            self.collapsed.insert(category.to_string())
        } else {
            self.collapsed.remove(category)
        };

        if changed {
            if collapsed
                && let Some(editing) = self.editing.clone()
                && self
                    .property(&editing)
                    .is_some_and(|p| p.category == category)
            {
                self.editing = None;
                self.ask(Request::Commit(editing));
            }

            self.clamp_scroll();
            // The number of rows changed, so the scroll bar may show, hide, or move.
            self.request_arrange_parts();
            self.set_invalidated(true);
        }
    }

    /// Returns whether a category is collapsed.
    ///
    /// # Arguments
    ///
    /// * `category` - The category's name.
    ///
    /// # Returns
    ///
    /// `true` while its rows are hidden.
    pub fn is_collapsed(&self, category: &str) -> bool {
        self.collapsed.contains(category)
    }

    /// Changes the width of the name column.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels; kept so both columns are at least [`MIN_COLUMN`] wide.
    pub fn set_divider(&mut self, width: u32) {
        let widest = self.get_size().w.saturating_sub(MIN_COLUMN).max(MIN_COLUMN);
        let divider = width.clamp(MIN_COLUMN, widest);

        if divider != self.divider {
            self.divider = divider;
            self.request_arrange_parts();
            self.set_invalidated(true);
        }
    }

    /// Returns the width of the name column.
    ///
    /// # Returns
    ///
    /// The width, in pixels: where the divider is.
    pub fn get_divider(&self) -> u32 {
        self.divider
    }

    /// Selects a property, scrolling it into view.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name, or `None` to select nothing.
    pub fn select(&mut self, name: Option<&str>) {
        self.selected = name
            .filter(|n| self.property(n).is_some())
            .map(str::to_string);

        if let Some(index) = self
            .selected
            .as_deref()
            .and_then(|n| self.visible_index_of(n))
        {
            self.scroll_to(index);
        }

        self.set_invalidated(true);
    }

    /// Returns the selected property.
    ///
    /// # Returns
    ///
    /// Its name, or `None`.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Returns the property being edited in place.
    ///
    /// # Returns
    ///
    /// Its name, or `None` when no text editor is open.
    pub fn editing(&self) -> Option<&str> {
        self.editing.as_deref()
    }

    /// Returns the rows shown when nothing is scrolled: each category header, followed by its
    /// properties unless it is collapsed.
    ///
    /// # Returns
    ///
    /// The rows, top to bottom.
    pub fn rows(&self) -> Vec<GridRow> {
        let mut rows = Vec::new();

        for (index, category) in self.categories.iter().enumerate() {
            rows.push(GridRow::Category(index));

            if !self.collapsed.contains(category) {
                rows.extend(
                    self.properties
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.category == *category)
                        .map(|(i, _)| GridRow::Property(i)),
                );
            }
        }

        rows
    }

    /// Returns the first row shown.
    ///
    /// # Returns
    ///
    /// Its position in [`PropertyGrid::rows`].
    pub fn get_scroll(&self) -> usize {
        self.scroll
    }

    /// Finds the row at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the grid.
    ///
    /// # Returns
    ///
    /// The row, or `None` below the last row or outside the grid.
    pub fn row_at(&self, at: Point) -> Option<GridRow> {
        let bounds = self.get_size();

        if at.x < 0 || at.x > self.rows_width() as i32 || at.y < 1 || at.y >= bounds.h as i32 - 1 {
            return None;
        }

        let index = self.scroll + ((at.y - 1) / ROW_HEIGHT as i32) as usize;

        self.rows().get(index).copied()
    }

    /// Returns the rectangle of a row, relative to the grid.
    ///
    /// # Arguments
    ///
    /// * `row` - The row.
    ///
    /// # Returns
    ///
    /// The whole row, or `None` when it is collapsed or scrolled out of view.
    pub fn row_rect(&self, row: GridRow) -> Option<Rect> {
        let index = self.rows().iter().position(|r| *r == row)?;

        if index < self.scroll || index >= self.scroll + self.rows_shown() {
            return None;
        }

        let y = 1 + ((index - self.scroll) as u32 * ROW_HEIGHT) as i32;

        Some(Rect::new(1, y, self.rows_width(), ROW_HEIGHT))
    }

    /// Returns the rectangle of a property's value cell, relative to the grid.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// The value cell, or `None` when the row is not shown.
    pub fn value_rect(&self, name: &str) -> Option<Rect> {
        let index = self.properties.iter().position(|p| p.name == name)?;
        let row = self.row_rect(GridRow::Property(index))?;
        let x = self.divider as i32 + 1;

        Some(Rect::new(
            x,
            row.y,
            (row.x + row.w as i32 - x).max(0) as u32,
            row.h,
        ))
    }

    /// Gives the named properties a bind button: a link mark at the right of the name, which
    /// posts [`PropertyBindRequested`] when clicked.  Every other property has none.
    ///
    /// # Arguments
    ///
    /// * `names` - The properties' names.
    pub fn set_bindable<I, S>(&mut self, names: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let names: BTreeSet<String> = names.into_iter().map(Into::into).collect();

        if names != self.bindable {
            self.bindable = names;
            self.set_invalidated(true);
        }
    }

    /// Returns whether a property has a bind button.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// `true` if [`PropertyGrid::set_bindable`] named it.
    pub fn is_bindable(&self, name: &str) -> bool {
        self.bindable.contains(name)
    }

    /// Marks the named properties as bound: their link mark is drawn in ink, also on a row with
    /// no bind button.  Every other property is not marked.
    ///
    /// # Arguments
    ///
    /// * `names` - The properties' names.
    pub fn set_linked<I, S>(&mut self, names: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let names: BTreeSet<String> = names.into_iter().map(Into::into).collect();

        if names != self.linked {
            self.linked = names;
            self.set_invalidated(true);
        }
    }

    /// Returns whether a property is marked as bound.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// `true` if [`PropertyGrid::set_linked`] named it.
    pub fn is_linked(&self, name: &str) -> bool {
        self.linked.contains(name)
    }

    /// Returns the rectangle of a property's bind button, relative to the grid: the right end of
    /// its name cell, clear of the divider's grip.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// The button, or `None` when the property has neither a bind button nor a link mark, or
    /// its row is not shown.
    pub fn bind_rect(&self, name: &str) -> Option<Rect> {
        if !self.is_bindable(name) && !self.is_linked(name) {
            return None;
        }

        let index = self.properties.iter().position(|p| p.name == name)?;
        let row = self.row_rect(GridRow::Property(index))?;

        Some(self.bind_cell(row.y))
    }

    /// Returns where the bind button of the row at a height goes.
    ///
    /// # Arguments
    ///
    /// * `y` - The row's top edge, relative to the grid.
    ///
    /// # Returns
    ///
    /// The button: [`BIND_BUTTON`] wide, ending just left of the divider's grip.
    fn bind_cell(&self, y: i32) -> Rect {
        let x = self.divider as i32 - DIVIDER_GRIP - BIND_BUTTON as i32;

        Rect::new(x.max(1), y, BIND_BUTTON, ROW_HEIGHT)
    }

    /// Returns the text a property's value is shown and edited as.
    ///
    /// # Arguments
    ///
    /// * `property` - The property.
    ///
    /// # Returns
    ///
    /// The text: empty for a mixed row; otherwise a custom editor's format, an enumeration's
    /// name, or [`format_value`].
    pub fn display_text(&self, property: &GridProperty) -> String {
        if property.mixed {
            return String::new();
        }

        match (&property.editor, &property.value) {
            (PropertyEditor::Custom(kind), value) => self
                .custom
                .get(kind)
                .map_or_else(|| format_value(value), |editor| editor.format(value)),
            (PropertyEditor::Choice(choices), PropertyValue::Int(index)) => usize::try_from(*index)
                .ok()
                .and_then(|i| choices.get(i))
                .cloned()
                .unwrap_or_else(|| index.to_string()),
            (_, value) => format_value(value),
        }
    }

    /// Reads the value typed for a property.
    ///
    /// # Arguments
    ///
    /// * `property` - The property.
    /// * `text` - What was typed.
    ///
    /// # Returns
    ///
    /// The value, or `None` when the text is not a valid value for the editor.
    pub fn parse_text(&self, property: &GridProperty, text: &str) -> Option<PropertyValue> {
        match &property.editor {
            PropertyEditor::Text => Some(PropertyValue::Text(text.to_string())),
            PropertyEditor::Font => Some(PropertyValue::Text(text.trim().to_string())),
            PropertyEditor::Integer { min, max } => text
                .trim()
                .parse::<i64>()
                .ok()
                .map(|n| PropertyValue::Int(n.clamp(*min, (*max).max(*min)))),
            PropertyEditor::Drag { min, max } => drag_value::evaluate(text)
                .filter(|f| f.is_finite())
                .map(|f| PropertyValue::Int(clamp_whole(f, *min, *max))),
            PropertyEditor::Float => text
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|f| f.is_finite())
                .map(PropertyValue::Float),
            PropertyEditor::Color => parse_color(text).map(PropertyValue::Color),
            PropertyEditor::Custom(kind) => self
                .custom
                .get(kind)
                .and_then(|editor| editor.parse(text, &property.value)),
            PropertyEditor::Bool | PropertyEditor::Choice(_) | PropertyEditor::Picker => None,
        }
    }

    /// Returns the property whose typed value was not applied: the text was not a valid value,
    /// or the source refused it.  It is marked in the grid until it is edited again.
    ///
    /// # Returns
    ///
    /// The property's name, or `None`.
    pub fn invalid(&self) -> Option<&str> {
        self.invalid.as_deref()
    }

    /// Returns the drag value being dragged, and the value it shows.
    ///
    /// # Returns
    ///
    /// The property's name and the value, or `None` when nothing is dragged.
    pub fn scrubbing(&self) -> Option<(&str, i64)> {
        self.scrub
            .as_ref()
            .filter(|scrub| scrub.moved)
            .map(|scrub| {
                (
                    scrub.name.as_str(),
                    clamp_whole(scrub.value, scrub.min, scrub.max),
                )
            })
    }

    /// Returns the text editor part.
    ///
    /// # Returns
    ///
    /// The `TextField`'s ID, or `None` before the grid is added to a window.
    pub fn editor(&self) -> Option<WidgetId> {
        self.part(EDITOR_PART)
    }

    /// Returns the enumeration menu part.
    ///
    /// # Returns
    ///
    /// The `Menu`'s ID, or `None` before the grid is added to a window.
    pub fn menu(&self) -> Option<WidgetId> {
        self.part(MENU_PART)
    }

    /// Records a change, made when the parts are next synced.
    ///
    /// # Arguments
    ///
    /// * `request` - The change.
    fn ask(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns how many whole rows fit.
    ///
    /// # Returns
    ///
    /// The number of rows, at least 1.
    fn rows_shown(&self) -> usize {
        ((self.get_size().h.saturating_sub(2) / ROW_HEIGHT) as usize).max(1)
    }

    /// Returns the furthest the rows can scroll: the rows that do not fit.
    ///
    /// # Returns
    ///
    /// The largest first row shown.
    fn max_scroll(&self) -> usize {
        self.rows().len().saturating_sub(self.rows_shown())
    }

    /// Keeps the scroll position within the rows.
    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.min(self.max_scroll());
    }

    /// Scrolls just enough to show a row.
    ///
    /// # Arguments
    ///
    /// * `index` - The row's position in [`PropertyGrid::rows`].
    fn scroll_to(&mut self, index: usize) {
        let shown = self.rows_shown();
        let before = self.scroll;

        if index < self.scroll {
            self.scroll = index;
        } else if index >= self.scroll + shown {
            self.scroll = index + 1 - shown;
        }

        if self.scroll != before {
            self.request_arrange_parts();
        }
    }

    /// Returns whether the scroll bar is shown.
    ///
    /// # Returns
    ///
    /// `true` while there are more rows than fit.
    pub fn scroll_bar_shown(&self) -> bool {
        self.rows().len() > self.rows_shown()
    }

    /// Returns the width of the rows: inside the one-pixel frame, and left of the scroll bar
    /// while it is shown.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    fn rows_width(&self) -> u32 {
        let w = self.get_size().w;

        if self.scroll_bar_shown() {
            w.saturating_sub(1 + DEFAULT_THICKNESS)
        } else {
            w.saturating_sub(2)
        }
    }

    /// Shows or hides the scroll bar and sets its thumb from the first row shown.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the bar.
    /// * `id` - The bar's ID.
    fn update_scroll_bar(&self, cache: &mut WidgetCache, id: WidgetId) {
        let shown = self.scroll_bar_shown();

        if let Some(widget) = cache.get_mut(id)
            && widget.is_hidden() == shown
        {
            widget.set_hidden(!shown);
        }

        let Some(bar) = cache.get_as_mut::<ScrollBar>(id) else {
            return;
        };
        let max = self.max_scroll();

        bar.set_proportion(self.rows_shown() as f64, self.rows().len().max(1) as f64);

        if max == 0 {
            bar.set_step(0.0);
            bar.set_value(0.0);
            return;
        }

        bar.set_step(1.0 / max as f64);

        if (bar.get_value() * max as f64).round() as usize != self.scroll {
            bar.set_value(self.scroll as f64 / max as f64);
        }
    }

    /// Finds where a property is among the rows.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// Its position in [`PropertyGrid::rows`], or `None` when collapsed or unknown.
    fn visible_index_of(&self, name: &str) -> Option<usize> {
        let index = self.properties.iter().position(|p| p.name == name)?;

        self.rows()
            .iter()
            .position(|r| *r == GridRow::Property(index))
    }

    /// Commits an open text editor, if any, before something else happens.
    fn commit_editing(&mut self) {
        if let Some(editing) = self.editing.take() {
            self.ask(Request::Commit(editing));
        }
    }

    /// Handles a press on a property's value: a drag value waits to see whether it is dragged or
    /// clicked; anything else starts editing at once.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    /// * `x` - Where the press was, relative to the grid.
    fn press_value(&mut self, name: String, x: i32) {
        let drag = self
            .property(&name)
            .and_then(|p| match (&p.editor, &p.value) {
                (&PropertyEditor::Drag { min, max }, PropertyValue::Int(n)) if !p.read_only => {
                    Some((min, max, *n))
                }
                _ => None,
            });

        match drag {
            Some((min, max, n)) => {
                self.scrub = Some(Scrub {
                    name,
                    start_x: x,
                    last_x: x,
                    moved: false,
                    value: n as f64,
                    min,
                    max,
                });
            }
            None => self.activate(&name),
        }
    }

    /// Follows the pointer while a drag value is pressed: past the drag threshold it becomes a
    /// drag, and each pixel changes the value by one (a tenth with Shift, ten with Ctrl).
    ///
    /// # Arguments
    ///
    /// * `x` - The pointer's position, relative to the grid.
    /// * `modifiers` - The modifier keys held.
    fn follow(&mut self, x: i32, modifiers: Modifiers) {
        let Some(scrub) = self.scrub.as_mut() else {
            return;
        };
        let mut steps = x - scrub.last_x;

        if !scrub.moved {
            if (x - scrub.start_x).abs() < drag_value::DRAG_THRESHOLD {
                return;
            }

            scrub.moved = true;
            steps = x - scrub.start_x;
        }

        let factor = if modifiers.contains(Modifiers::SHIFT) {
            drag_value::FINE_FACTOR
        } else if modifiers.contains(Modifiers::CTRL) {
            drag_value::COARSE_FACTOR
        } else {
            1.0
        };

        scrub.last_x = x;
        scrub.value = (scrub.value + f64::from(steps) * drag_value::DEFAULT_SPEED * factor)
            .clamp(scrub.min as f64, scrub.max as f64);
        self.set_invalidated(true);
    }

    /// Ends a press on a drag value: a drag applies the value it reached, as one change; a click
    /// opens the text editor.
    fn release_scrub(&mut self) {
        let Some(scrub) = self.scrub.take() else {
            return;
        };

        if scrub.moved {
            let value = clamp_whole(scrub.value, scrub.min, scrub.max);

            self.ask(Request::Set(scrub.name, PropertyValue::Int(value)));
        } else {
            self.activate(&scrub.name);
        }

        self.set_invalidated(true);
    }

    /// Starts editing a property's value as its editor says: toggles a check box, opens an
    /// enumeration's list, or opens the text editor.  A read-only property is only selected.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    fn activate(&mut self, name: &str) {
        let Some(property) = self.property(name) else {
            return;
        };

        if property.read_only {
            return;
        }

        match (&property.editor, &property.value) {
            (PropertyEditor::Bool, PropertyValue::Bool(on)) => {
                // A mixed check box is empty, so a click checks it.
                let flipped = PropertyValue::Bool(property.mixed || !on);

                self.ask(Request::Set(name.to_string(), flipped));
            }
            (PropertyEditor::Bool, _) => {}
            (PropertyEditor::Choice(choices), _) if !choices.is_empty() => {
                self.choosing = Some(name.to_string());
                self.ask(Request::Choose(name.to_string()));
            }
            (PropertyEditor::Choice(_), _) => {}
            (PropertyEditor::Picker, _) => self.ask(Request::Pick(name.to_string())),
            _ => {
                if let Some(index) = self.visible_index_of(name) {
                    self.scroll_to(index);
                }

                self.editing = Some(name.to_string());
                self.ask(Request::Edit(name.to_string()));
            }
        }
    }

    /// Handles a left button press: drags the divider, toggles a category, selects a property,
    /// or starts editing a value.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the grid.
    fn press(&mut self, at: Point) {
        let row = self.row_at(at);

        if row.is_some() && (at.x - self.divider as i32).abs() <= DIVIDER_GRIP {
            self.commit_editing();
            self.dragging = true;
            self.set_invalidated(true);
            return;
        }

        match row {
            Some(GridRow::Category(index)) => {
                self.commit_editing();

                if let Some(category) = self.categories.get(index).cloned() {
                    let collapsed = self.is_collapsed(&category);

                    self.set_collapsed(&category, !collapsed);
                }
            }
            Some(GridRow::Property(index)) => {
                let Some(name) = self.properties.get(index).map(|p| p.name.clone()) else {
                    return;
                };

                if self.editing.as_deref() != Some(name.as_str()) {
                    self.commit_editing();
                }

                self.selected = Some(name.clone());
                self.set_invalidated(true);

                if self.is_bindable(&name)
                    && self
                        .bind_rect(&name)
                        .is_some_and(|rect| rect.contains(at.x, at.y))
                {
                    self.commit_editing();
                    self.ask(Request::Bind(name));
                    return;
                }

                if at.x > self.divider as i32 && self.editing.is_none() {
                    self.press_value(name, at.x);
                }
            }
            None => self.commit_editing(),
        }
    }

    /// Moves the selection to the next or previous property shown.
    ///
    /// # Arguments
    ///
    /// * `down` - `true` to move down.
    fn step(&mut self, down: bool) {
        let shown: Vec<usize> = self
            .rows()
            .into_iter()
            .filter_map(|row| match row {
                GridRow::Property(index) => Some(index),
                GridRow::Category(_) => None,
            })
            .collect();
        let Some(&first) = shown.first() else {
            return;
        };
        let current = self
            .selected
            .as_deref()
            .and_then(|n| self.properties.iter().position(|p| p.name == n))
            .and_then(|index| shown.iter().position(|&i| i == index));
        let next = match current {
            None => first,
            Some(at) if down => shown[(at + 1).min(shown.len() - 1)],
            Some(at) => shown[at.saturating_sub(1)],
        };
        let name = self.properties[next].name.clone();

        self.select(Some(&name));
    }

    /// Handles a key pressed while the grid (or its text editor) has the focus.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `ctx` - Gives the focus back to the grid when the text editor closes.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if the grid used the key.
    fn key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        if let Some(editing) = self.editing.clone() {
            match key {
                Key::Return | Key::KpEnter => {
                    self.editing = None;
                    self.ask(Request::Submit(editing));
                }
                Key::Escape => {
                    self.editing = None;
                    self.invalid = None;
                    self.ask(Request::Cancel);
                }
                _ => return Propagation::Continue,
            }

            ctx.request_focus(self.get_id());
            return Propagation::Stop;
        }

        let selected = self.selected.clone();
        let category = selected
            .as_deref()
            .and_then(|n| self.property(n))
            .map(|p| p.category.clone());

        match (key, selected, category) {
            (Key::Up, ..) => self.step(false),
            (Key::Down, ..) => self.step(true),
            (Key::Left, _, Some(category)) => self.set_collapsed(&category, true),
            (Key::Right, _, Some(category)) => self.set_collapsed(&category, false),
            (Key::Return | Key::KpEnter | Key::F(2), Some(name), _) => self.activate(&name),
            (Key::Char(' '), Some(name), _)
                if self.property(&name).map(|p| &p.editor) == Some(&PropertyEditor::Bool) =>
            {
                self.activate(&name);
            }
            (Key::Delete, Some(name), _) => {
                self.reset(&name);
            }
            _ => return Propagation::Continue,
        }

        // A collapsed category hides the selection.
        if self
            .selected
            .as_deref()
            .is_some_and(|n| self.visible_index_of(n).is_none())
        {
            self.selected = None;
        }

        self.set_invalidated(true);
        Propagation::Stop
    }

    /// Lists the properties from the source, keeping the selection and the collapsed
    /// categories by name.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    fn load(&mut self, cache: &WidgetCache) {
        self.properties = self.source.properties(cache);
        self.categories.clear();

        for property in &self.properties {
            if !self.categories.contains(&property.category) {
                self.categories.push(property.category.clone());
            }
        }

        if self
            .selected
            .as_deref()
            .is_some_and(|n| self.property(n).is_none())
        {
            self.selected = None;
        }

        if self
            .invalid
            .as_deref()
            .is_some_and(|n| self.property(n).is_none())
        {
            self.invalid = None;
        }

        self.clamp_scroll();
        self.set_invalidated(true);
    }

    /// Applies a value to the source, lists the properties again, and posts
    /// [`PropertyChanged`].  Nothing happens for an unknown or read-only property or the value it
    /// already has (a mixed property has none, so any value applies); an error from the source
    /// is logged, and posts [`PropertyRefused`].
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`PropertyChanged`] or [`PropertyRefused`].
    /// * `name` - The property's name.
    /// * `value` - The new value.
    fn apply(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        name: &str,
        value: PropertyValue,
    ) {
        let id = self.get_id();
        let Some(property) = self.property(name) else {
            return;
        };

        if property.read_only || (!property.mixed && property.value == value) {
            return;
        }

        let old = property.value.clone();
        let mixed = property.mixed;

        if let Err(error) = self.source.set_property(cache, name, &value) {
            log::warn!("property grid {id}: cannot set {name}: {error}");
            self.refused(ctx, name, format_value(&value));
            return;
        }

        if self.invalid.as_deref() == Some(name) {
            self.invalid = None;
        }

        self.load(cache);

        let new = self.value(name).cloned().unwrap_or(value);

        if new != old || mixed {
            ctx.post(
                EventTarget::ApplicationOnly,
                PropertyChanged {
                    id,
                    name: name.to_string(),
                    old,
                    new,
                },
            );
        }
    }

    /// Marks a property whose value was not applied, and posts [`PropertyRefused`].
    ///
    /// # Arguments
    ///
    /// * `ctx` - Posts the event.
    /// * `name` - The property's name.
    /// * `text` - What was typed, or the refused value as text.
    fn refused(&mut self, ctx: &mut EventCtx, name: &str, text: String) {
        self.invalid = Some(name.to_string());
        ctx.post(
            EventTarget::ApplicationOnly,
            PropertyRefused {
                id: self.get_id(),
                name: name.to_string(),
                text,
            },
        );
    }

    /// Shows the text editor over a property's value, holding the value's text, and focuses it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `editor` - The text editor part.
    /// * `name` - The property's name.
    fn open_editor(&mut self, cache: &mut WidgetCache, editor: WidgetId, name: &str) {
        let Some(text) = self.property(name).map(|p| self.display_text(p)) else {
            self.editing = None;
            return;
        };

        if let Some(field) = cache.get_as_mut::<TextField>(editor) {
            field.set_text(&text);
            field.set_hidden(false);
        }

        cache.set_focus(editor);
    }

    /// Hides the text editor; if it had the focus, the focus is cleared.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `editor` - The text editor part.
    fn close_editor(&self, cache: &mut WidgetCache, editor: WidgetId) {
        if cache.focused() == Some(editor) {
            cache.clear_focus();
        }

        if let Some(field) = cache.get_mut(editor)
            && !field.is_hidden()
        {
            field.set_hidden(true);
        }
    }

    /// Commits what the text editor holds to a property and hides the editor.  Text that is
    /// not a valid value is not applied: the property is marked ([`PropertyGrid::invalid`]), and
    /// with `keep_open` the editor stays open on the text so it can be corrected.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`PropertyChanged`].
    /// * `editor` - The text editor part.
    /// * `name` - The property's name.
    /// * `keep_open` - `true` when Return was pressed, so the editor stays open on invalid text;
    ///   it does only if no other edit has started meanwhile.
    fn commit_text(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        editor: WidgetId,
        name: &str,
        keep_open: bool,
    ) {
        let text = cache
            .get_as::<TextField>(editor)
            .map(TextField::text)
            .unwrap_or_default();
        let parsed = self.property(name).and_then(|p| self.parse_text(p, &text));

        match parsed {
            Some(value) => {
                self.close_editor(cache, editor);

                if self.invalid.as_deref() == Some(name) {
                    self.invalid = None;
                }

                self.apply(cache, ctx, name, value);
            }
            None => {
                log::debug!("property grid: {text:?} is not a value for {name}");
                self.refused(ctx, name, text);

                if keep_open && self.editing.is_none() {
                    self.editing = Some(name.to_string());
                    cache.set_focus(editor);
                } else {
                    self.close_editor(cache, editor);
                }
            }
        }
    }

    /// Fills the menu with a property's choices, checking none, places it under the value, and
    /// opens it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `menu` - The menu part.
    /// * `name` - The property's name.
    ///
    /// # Errors
    ///
    /// The cache's error if the menu cannot be filled or opened.
    fn open_menu(&self, cache: &mut WidgetCache, menu: WidgetId, name: &str) -> Result<()> {
        let (Some(property), Some(cell)) = (self.property(name), self.value_rect(name)) else {
            return Ok(());
        };
        let PropertyEditor::Choice(choices) = &property.editor else {
            return Ok(());
        };

        fill_menu(cache, menu, choices)?;

        let extent = cache.get(menu).map_or_else(Size::default, |m| m.get_size());
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(extent, |root| root.get_size());
        // While the grid is being synced only its parent's position can be asked for.
        let parent = self.get_parent();
        let base = if parent == ROOT_WIDGET_ID {
            point(0, 0)
        } else {
            cache.absolute_origin(parent)
        };
        let origin = point(base.x + self.get_origin().x, base.y + self.get_origin().y);
        let (width, height) = (extent.w as i32, extent.h as i32);
        let x = cell
            .x
            .min(window.w as i32 - width - origin.x)
            .max(-origin.x);
        let below = cell.y + cell.h as i32;
        let above = cell.y - height;
        let y = if origin.y + below + height > window.h as i32 && origin.y + above >= 0 {
            above
        } else {
            below
        };

        if let Some(menu) = cache.get_as_mut::<Menu>(menu) {
            menu.set_origin(point(x, y));
        }

        cache.open_popup(menu, self.get_id())
    }

    /// Paints a property's value in its cell, as its editor shows it.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `property` - The property.
    /// * `cell` - The value cell.
    /// * `font` - The regular font.
    fn paint_value(&self, p: &mut dyn Painter, property: &GridProperty, cell: Rect, font: &Font) {
        let font = if property.is_changed() {
            font.with_style(FontStyle::BOLD)
        } else {
            font.clone()
        };
        let ink = if property.read_only {
            READ_ONLY_COLOR
        } else {
            INK
        };
        let style = TextStyle::new(font, ink, TextJustify::Left);
        let left = cell.x + VALUE_PADDING;
        let text_in = |from: i32, right_space: u32| {
            Rect::new(
                from,
                cell.y,
                ((cell.x + cell.w as i32 - from).max(0) as u32).saturating_sub(right_space),
                cell.h,
            )
        };

        if let Some((name, value)) = self.scrubbing()
            && name == property.name
        {
            // Inverted while dragged, as a drag value is.
            p.fill_rect(cell, INK);
            paint::text(
                p,
                text_in(left, 0),
                &style,
                Color::WHITE,
                &value.to_string(),
                Truncate::End,
            );
            return;
        }

        match (&property.editor, &property.value) {
            (PropertyEditor::Bool, PropertyValue::Bool(on)) => {
                let on = *on && !property.mixed;
                let square = Rect::new(
                    left,
                    cell.y + (cell.h as i32 - CHECK_SIZE as i32) / 2,
                    CHECK_SIZE,
                    CHECK_SIZE,
                );

                p.fill_rect(square, Color::WHITE);
                p.rect(square, ink);

                if on {
                    paint_check(p, square, ink);
                }
            }
            (PropertyEditor::Color, PropertyValue::Color(color)) if !property.mixed => {
                let swatch = Rect::new(
                    left,
                    cell.y + (cell.h as i32 - SWATCH.h as i32) / 2,
                    SWATCH.w,
                    SWATCH.h,
                );

                p.fill_rect(swatch, *color);
                p.rect(swatch, INK);

                let text = format_value(&property.value);

                paint::text(p, text_in(left + 20, 0), &style, ink, &text, Truncate::End);
            }
            (PropertyEditor::Picker, _) => {
                let text = self.display_text(property);
                let mark = cell.x + cell.w as i32 - ARROW_SPACE as i32;

                paint::text(
                    p,
                    text_in(left, ARROW_SPACE),
                    &style,
                    ink,
                    &text,
                    Truncate::End,
                );
                paint::text(p, text_in(mark, 0), &style, ink, "...", Truncate::End);
            }
            (PropertyEditor::Choice(_), _) => {
                let text = self.display_text(property);

                paint::text(
                    p,
                    text_in(left, ARROW_SPACE),
                    &style,
                    ink,
                    &text,
                    Truncate::End,
                );
                paint_triangle(
                    p,
                    point(
                        cell.x + cell.w as i32 - ARROW_SPACE as i32 / 2,
                        cell.y + cell.h as i32 / 2,
                    ),
                    true,
                    ink,
                );
            }
            _ => {
                let text = self.display_text(property);

                paint::text(p, text_in(left, 0), &style, ink, &text, Truncate::End);
            }
        }
    }
}

/// Makes a menu list names, reusing the items it has.  The items are check items, none checked:
/// choosing one checks it, which is how the grid learns the choice.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `menu` - The menu.
/// * `names` - The names to list.
///
/// # Errors
///
/// The cache's error if `menu` is not a menu.
fn fill_menu(cache: &mut WidgetCache, menu: WidgetId, names: &[String]) -> Result<()> {
    let mut items = cache
        .get_as::<Menu>(menu)
        .map_or_else(Vec::new, Menu::items);

    while items.len() > names.len() {
        items.pop();
        Menu::remove_item(cache, menu, items.len())?;
    }

    for (index, name) in names.iter().enumerate() {
        // A name is data, so its underscores are not mnemonic markers.
        let label = name.replace('_', "__");

        match items.get(index) {
            Some(&id) => {
                if let Some(item) = cache.get_as_mut::<MenuItem>(id) {
                    item.set_text(label);
                    item.set_checked(false);
                }
            }
            None => {
                Menu::add_item(cache, menu, MenuItem::new(label).checkable(false))?;
            }
        }
    }

    cache.arrange_parts(menu)?;

    Ok(())
}

/// Returns the position of the chosen item of a menu filled by [`fill_menu`].
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `menu` - The menu.
///
/// # Returns
///
/// The checked item's position, or `None` if nothing was chosen.
fn chosen_item(cache: &WidgetCache, menu: WidgetId) -> Option<usize> {
    cache
        .get_as::<Menu>(menu)?
        .items()
        .into_iter()
        .position(|id| {
            cache
                .get_as::<MenuItem>(id)
                .is_some_and(MenuItem::is_checked)
        })
}

/// Paints a flat triangle, pointing down (an open category, an enumeration) or right (a
/// collapsed category).
///
/// # Arguments
///
/// * `p` - The painter.
/// * `center` - The triangle's middle.
/// * `down` - `true` to point down.
/// * `color` - The fill.
fn paint_triangle(p: &mut dyn Painter, center: Point, down: bool, color: Color) {
    let half = TRIANGLE / 2;

    // One line per step, shorter towards the tip.
    for step in 0..=half {
        if down {
            let y = center.y - half / 2 + step;

            p.line(
                point(center.x - half + step, y),
                point(center.x + half - step, y),
                color,
            );
        } else {
            let x = center.x - half / 2 + step;

            p.line(
                point(x, center.y - half + step),
                point(x, center.y + half - step),
                color,
            );
        }
    }
}

/// Paints a link mark: two chain links side by side, overlapping, drawn flat in outline.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `cell` - The bind button's cell; the mark is centered in it.
/// * `color` - The mark's color.
fn paint_link(p: &mut dyn Painter, cell: Rect, color: Color) {
    let center = point(cell.x + cell.w as i32 / 2, cell.y + cell.h as i32 / 2);

    p.rect(Rect::new(center.x - 6, center.y - 3, 8, 6), color);
    p.rect(Rect::new(center.x - 2, center.y - 3, 8, 6), color);
}

/// Paints a check mark (a short stroke down, a long stroke up) inside a check box.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `square` - The check box.
/// * `color` - The mark's color.
fn paint_check(p: &mut dyn Painter, square: Rect, color: Color) {
    let (x, y) = (square.x, square.y);

    for offset in 0..2 {
        p.line(
            point(x + 3, y + 6 + offset),
            point(x + 5, y + 8 + offset),
            color,
        );
        p.line(
            point(x + 5, y + 8 + offset),
            point(x + 10, y + 3 + offset),
            color,
        );
    }
}

impl Widget for PropertyGrid {
    /// Returns the grid's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the grid's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the grid to a screen reader.
    ///
    /// # Returns
    ///
    /// A group named "Properties", whose value is the selected property and its value.
    fn accessibility(&self) -> AccessInfo {
        let value = self
            .selected
            .as_deref()
            .and_then(|n| self.property(n))
            .map(|p| format!("{} {}", p.name, self.display_text(p)))
            .unwrap_or_default();

        AccessInfo::of(self, Role::Group)
            .with_literal_name("Properties")
            .with_value(value)
    }

    /// Draws the grid flat: gray category headers with their triangles, property rows with the
    /// name on the left and the value on the right separated by light lines, the selected name
    /// inverted, changed values in bold, and a black border.  While the divider is dragged it is
    /// drawn black from top to bottom.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the grid.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let font = appearance.font.as_ref().map_or(&self.font, |s| &s.font);
        let name_style = TextStyle::new(font.clone(), INK, TextJustify::Left);
        let bounds = self.get_size();
        // The rows' right edge: the frame, or the scroll bar's left border while it is shown.
        let width = self.rows_width() as i32 + 2;
        let divider = self.divider as i32;

        paint::fill(p, appearance.background.unwrap_or(self.get_color()));

        let rows = self.rows();

        for (shown, row) in rows
            .iter()
            .skip(self.scroll)
            .take(self.rows_shown())
            .enumerate()
        {
            let y = 1 + (shown as u32 * ROW_HEIGHT) as i32;
            let whole = Rect::new(1, y, self.rows_width(), ROW_HEIGHT);

            match *row {
                GridRow::Category(index) => {
                    let category = &self.categories[index];

                    p.fill_rect(whole, HEADER_COLOR);
                    paint_triangle(
                        p,
                        point(10, y + ROW_HEIGHT as i32 / 2),
                        !self.is_collapsed(category),
                        INK,
                    );
                    paint::text(
                        p,
                        Rect::new(
                            CATEGORY_INDENT,
                            y,
                            (width - CATEGORY_INDENT - 2).max(0) as u32,
                            ROW_HEIGHT,
                        ),
                        &name_style,
                        INK,
                        category,
                        Truncate::End,
                    );
                }
                GridRow::Property(index) => {
                    let property = &self.properties[index];
                    let name_cell = Rect::new(1, y, (divider - 1).max(0) as u32, ROW_HEIGHT);
                    let mut ink = INK;

                    if self.selected.as_deref() == Some(property.name.as_str()) {
                        p.fill_rect(name_cell, INK);
                        ink = Color::WHITE;
                    }

                    if self.invalid.as_deref() == Some(property.name.as_str()) {
                        p.fill_rect(Rect::new(1, y, INVALID_BAR, ROW_HEIGHT), INVALID_COLOR);
                        ink = INVALID_COLOR;
                    }

                    let bindable = self.is_bindable(&property.name);
                    let linked = self.is_linked(&property.name);
                    let mark = (bindable || linked).then(|| self.bind_cell(y));
                    let name_right = mark.map_or(divider - 2, |cell| cell.x);

                    paint::text(
                        p,
                        Rect::new(
                            NAME_INDENT,
                            y,
                            (name_right - NAME_INDENT).max(0) as u32,
                            ROW_HEIGHT,
                        ),
                        &name_style,
                        ink,
                        &property.name,
                        Truncate::End,
                    );

                    if let Some(cell) = mark {
                        let color = match (linked, ink == Color::WHITE) {
                            (true, _) => ink,
                            (false, true) => READ_ONLY_COLOR,
                            (false, false) => UNLINKED_COLOR,
                        };

                        paint_link(p, cell, color);
                    }

                    if self.editing.as_deref() != Some(property.name.as_str()) {
                        let cell = Rect::new(
                            divider + 1,
                            y,
                            (width - divider - 2).max(0) as u32,
                            ROW_HEIGHT,
                        );

                        self.paint_value(p, property, cell, font);
                    }

                    let bottom = y + ROW_HEIGHT as i32 - 1;

                    p.line(point(1, bottom), point(width - 2, bottom), GRID_LINE_COLOR);
                    p.line(point(divider, y), point(divider, bottom), GRID_LINE_COLOR);
                }
            }
        }

        if self.dragging {
            p.fill_rect(
                Rect::new(divider - 1, 1, 2, bounds.h.saturating_sub(2)),
                INK,
            );
        }

        p.rect(Rect::new(0, 0, bounds.w, bounds.h), INK);
    }

    /// Returns the focus outline: inside the selected property's name.
    ///
    /// # Returns
    ///
    /// The outline, or `None` with nothing selected or scrolled out of view.
    fn focus_rect(&self) -> Option<Rect> {
        let index = self
            .properties
            .iter()
            .position(|p| Some(p.name.as_str()) == self.selected.as_deref())?;
        let row = self.row_rect(GridRow::Property(index))?;
        let width = self.divider.saturating_sub(5);

        (width > 0).then(|| Rect::new(row.x + 2, row.y + 2, width, row.h.saturating_sub(4)))
    }

    /// Returns whether the focus outline is on a dark fill.
    ///
    /// # Returns
    ///
    /// `true`: the selected name is drawn inverted.
    fn focus_on_dark(&self) -> bool {
        self.selected.is_some()
    }

    /// Shows the column-resize pointer over the divider.
    ///
    /// # Arguments
    ///
    /// * `at` - The pointer position, relative to the grid.
    ///
    /// # Returns
    ///
    /// [`PointerShape::ColumnResize`] near the divider or while dragging it; otherwise `None`.
    fn pointer_shape(&self, at: Point) -> Option<PointerShape> {
        let near = self.row_at(at).is_some() && (at.x - self.divider as i32).abs() <= DIVIDER_GRIP;

        if near || self.dragging {
            return Some(PointerShape::ColumnResize);
        }

        let over_drag = at.x > self.divider as i32
            && match self.row_at(at) {
                Some(GridRow::Property(index)) => self.properties.get(index).is_some_and(|p| {
                    !p.read_only && matches!(p.editor, PropertyEditor::Drag { .. })
                }),
                _ => false,
            };

        (over_drag || self.scrubbing().is_some()).then_some(PointerShape::ResizeEW)
    }

    /// Handles clicks, divider drags, the wheel, the text editor losing the focus, and, while
    /// focused, the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Gives the grid's position, and moves the focus.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the grid used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: &Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == self.get_id() => {
                self.press(local(position));
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.dragging => {
                let x = local(position).x.max(0) as u32;

                self.set_divider(x);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.dragging => {
                self.dragging = false;
                self.set_invalidated(true);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.scrub.is_some() => {
                self.follow(local(position).x, ctx.modifiers());
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.scrub.is_some() => {
                self.release_scrub();
                Propagation::Stop
            }
            Event::Scrolled { delta, .. } => {
                let before = self.scroll;
                let wanted = self.scroll as i64 - i64::from(delta.y * WHEEL_ROWS);

                self.scroll = wanted.max(0) as usize;
                self.clamp_scroll();

                if self.scroll != before {
                    self.commit_editing();
                    self.request_arrange_parts();
                    self.set_invalidated(true);
                }

                Propagation::Stop
            }
            // The text editor losing the focus to anything else commits the edit.
            Event::Engine(EngineEvent::FocusChanged { old, new })
                if self.editing.is_some() && *old == self.editor() && *new != self.editor() =>
            {
                self.ask(Request::Finish);
                Propagation::Continue
            }
            // Keys the open menu passes up must not move the selection behind it.
            Event::KeyPressed { .. } if self.choosing.is_some() => Propagation::Stop,
            Event::KeyPressed { key, modifiers, .. }
                if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) =>
            {
                self.key(*key, ctx)
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the grid as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the grid as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for PropertyGrid {
    /// Creates the parts: the hidden text editor, the menu, and the hidden scroll bar.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut editor = TextField::new();

        editor.set_hidden(true);
        parts.add(EDITOR_PART, editor);
        parts.add(MENU_PART, Menu::new(""));

        let mut bar = ScrollBar::vertical();

        bar.set_hidden(true);
        parts.add(SCROLL_PART, bar);
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list: `"editor"`, `"menu"`, and `"scroll"`.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the text editor over the value it edits, and the scroll bar along the right
    /// edge.  The scroll bar is as tall as the grid, so its border shares the frame's top,
    /// right, and bottom edges.
    ///
    /// # Returns
    ///
    /// The scroll bar's rectangle, and the editor's while a value is edited.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let mut placed = Vec::with_capacity(2);

        if let Some(bar) = self.parts.get(SCROLL_PART) {
            let frame = self.get_size();
            let x = frame.w.saturating_sub(DEFAULT_THICKNESS) as i32;

            placed.push((bar, Rect::new(x, 0, DEFAULT_THICKNESS, frame.h)));
        }

        if let (Some(editor), Some(name)) = (self.editor(), self.editing.as_deref())
            && let Some(cell) = self.value_rect(name)
        {
            placed.push((editor, cell));
        }

        placed
    }

    /// Notes that the user moved the scroll bar, so the next sync scrolls the rows to it.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. })
            && self.parts.name_of(part) == Some(SCROLL_PART)
        {
            self.scroll_moved = true;
            self.request_arrange_parts();
        }
    }

    /// Applies a choice made in a menu that has closed, then makes the changes asked for: lists
    /// the properties, opens or commits the text editor, opens the menu, or applies a value.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`PropertyChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let (Some(editor), Some(menu)) = (self.editor(), self.menu()) else {
            return;
        };
        let bar = self.parts.get(SCROLL_PART);

        if std::mem::take(&mut self.scroll_moved)
            && let Some(value) = bar
                .and_then(|id| cache.get_as::<ScrollBar>(id))
                .map(ScrollBar::get_value)
        {
            let before = self.scroll;

            self.scroll = (value * self.max_scroll() as f64).round() as usize;
            self.clamp_scroll();

            if self.scroll != before {
                self.commit_editing();
            }
        }

        if let Some(name) = self.choosing.clone()
            && !self.requests.contains(&Request::Choose(name.clone()))
            && !cache.is_popup_open(menu)
        {
            self.choosing = None;
            self.set_invalidated(true);

            let choice = chosen_item(cache, menu).and_then(|item| {
                let property = self.property(&name)?;
                let PropertyEditor::Choice(choices) = &property.editor else {
                    return None;
                };

                match property.value {
                    PropertyValue::Int(_) => Some(PropertyValue::Int(item as i64)),
                    _ => choices.get(item).cloned().map(PropertyValue::Text),
                }
            });

            if let Some(value) = choice {
                self.apply(cache, ctx, &name, value);
            }
        }

        for request in std::mem::take(&mut self.requests) {
            match request {
                Request::Load => self.load(cache),
                Request::Edit(name) => {
                    if self.editing.as_deref() == Some(name.as_str()) {
                        self.open_editor(cache, editor, &name);
                    }
                }
                Request::Choose(name) => {
                    cache.close_popup(menu);

                    if let Err(error) = self.open_menu(cache, menu, &name) {
                        log::warn!(
                            "property grid {}: cannot open its menu: {error}",
                            self.get_id()
                        );
                    }

                    if !cache.is_popup_open(menu) {
                        self.choosing = None;
                    }
                }
                Request::Commit(name) => self.commit_text(cache, ctx, editor, &name, false),
                Request::Submit(name) => self.commit_text(cache, ctx, editor, &name, true),
                Request::Finish => {
                    // A finish reported after the editor moved on to another value is stale: the
                    // editor has the focus again.
                    if cache.focused() != Some(editor)
                        && let Some(name) = self.editing.take()
                    {
                        self.commit_text(cache, ctx, editor, &name, false);
                    }
                }
                Request::Cancel => self.close_editor(cache, editor),
                Request::Set(name, value) => self.apply(cache, ctx, &name, value),
                Request::Pick(name) => ctx.post(
                    EventTarget::ApplicationOnly,
                    PropertyPickRequested {
                        id: self.get_id(),
                        name,
                    },
                ),
                Request::Bind(name) => ctx.post(
                    EventTarget::ApplicationOnly,
                    PropertyBindRequested {
                        id: self.get_id(),
                        name,
                    },
                ),
            }
        }

        // A value dropped from the source, or a collapsed row, cannot be edited.
        if let Some(name) = self.editing.clone()
            && self.value_rect(&name).is_none()
        {
            self.editing = None;
            self.close_editor(cache, editor);
        }

        if let Some(bar) = bar {
            self.update_scroll_bar(cache, bar);
        }

        self.set_invalidated(true);
    }
}

/// Callbacks for property grid events, registered by grid ID.
pub trait PropertyGridCallbacks<S> {
    /// Registers a callback that runs each time a value is committed and applied.
    ///
    /// # Arguments
    ///
    /// * `id` - The grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the grid's ID, and
    ///   the change: the property's name with its old and new values.
    fn on_property_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &PropertyChanged) + 'static;

    /// Registers a callback that runs each time a value is not applied, such as to say why in a
    /// status bar.
    ///
    /// # Arguments
    ///
    /// * `id` - The grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the grid's ID, and
    ///   the property's name with the text that was refused.
    fn on_property_refused<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &PropertyRefused) + 'static;

    /// Registers a callback that runs each time a [`PropertyEditor::Picker`] value is activated.
    ///
    /// # Arguments
    ///
    /// * `id` - The grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the grid's ID, and
    ///   the property's name.
    fn on_property_pick<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &PropertyPickRequested) + 'static;
}

impl<S: 'static> PropertyGridCallbacks<S> for Engine<S> {
    /// See [`PropertyGridCallbacks::on_property_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the grid's ID, and
    ///   the change.
    fn on_property_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &PropertyChanged) + 'static,
    {
        self.on_custom::<PropertyChanged, _>(move |state, ui, _source, change| {
            if change.id == id {
                callback(state, ui, id, change);
            }
        });
    }

    /// See [`PropertyGridCallbacks::on_property_refused`].
    ///
    /// # Arguments
    ///
    /// * `id` - The grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the grid's ID, and
    ///   the refused text.
    fn on_property_refused<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &PropertyRefused) + 'static,
    {
        self.on_custom::<PropertyRefused, _>(move |state, ui, _source, refused| {
            if refused.id == id {
                callback(state, ui, id, refused);
            }
        });
    }

    /// See [`PropertyGridCallbacks::on_property_pick`].
    ///
    /// # Arguments
    ///
    /// * `id` - The grid.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the grid's ID, and
    ///   the request.
    fn on_property_pick<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, &PropertyPickRequested) + 'static,
    {
        self.on_custom::<PropertyPickRequested, _>(move |state, ui, _source, request| {
            if request.id == id {
                callback(state, ui, id, request);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid already listing a few properties, as the mockup shows them.
    fn grid() -> PropertyGrid {
        let mut grid = PropertyGrid::new(PropertyList::new([
            GridProperty::new("Identity", "Name", PropertyValue::Text("SaveButton".into())),
            GridProperty::new("Appearance", "Text", PropertyValue::Text("Save".into()))
                .default_value(PropertyValue::Text(String::new())),
            GridProperty::new("Appearance", "Align", PropertyValue::Text("Center".into()))
                .editor(PropertyEditor::choice(["Start", "Center", "End"])),
            GridProperty::new("Behavior", "Default", PropertyValue::Bool(true)),
        ]))
        .size(266, 200);

        grid.load(&WidgetCache::new());
        grid
    }

    #[test]
    fn rows_put_each_category_before_its_properties() {
        let grid = grid();

        assert_eq!(grid.categories(), ["Identity", "Appearance", "Behavior"]);
        assert_eq!(
            grid.rows(),
            vec![
                GridRow::Category(0),
                GridRow::Property(0),
                GridRow::Category(1),
                GridRow::Property(1),
                GridRow::Property(2),
                GridRow::Category(2),
                GridRow::Property(3),
            ]
        );
    }

    #[test]
    fn collapsing_hides_the_rows_and_the_selection() {
        let mut grid = grid();

        grid.select(Some("Text"));
        grid.set_collapsed("Appearance", true);

        assert_eq!(grid.rows().len(), 5);
        assert_eq!(grid.row_rect(GridRow::Property(1)), None);
        assert!(grid.is_collapsed("Appearance"));
    }

    #[test]
    fn rows_are_found_by_position() {
        let grid = grid();

        assert_eq!(grid.row_at(point(5, 1)), Some(GridRow::Category(0)));
        assert_eq!(grid.row_at(point(5, 21)), Some(GridRow::Property(0)));
        assert_eq!(grid.row_at(point(5, 199)), None);
        assert_eq!(
            grid.value_rect("Text"),
            Some(Rect::new(111, 61, 154, ROW_HEIGHT))
        );
    }

    #[test]
    fn the_divider_keeps_both_columns_usable() {
        let mut grid = grid();

        grid.set_divider(5);
        assert_eq!(grid.get_divider(), MIN_COLUMN);
        grid.set_divider(1000);
        assert_eq!(grid.get_divider(), 266 - MIN_COLUMN);
    }

    #[test]
    fn values_are_formatted_and_parsed_by_editor() {
        let grid = grid();
        let color = GridProperty::new(
            "A",
            "c",
            PropertyValue::Color(Color::RGBA(50, 80, 160, 255)),
        );
        let ranged = GridProperty::new("A", "n", PropertyValue::Int(1))
            .editor(PropertyEditor::Integer { min: 0, max: 10 });

        assert_eq!(format_value(&color.value), "#3250A0");
        assert_eq!(
            format_value(&PropertyValue::Color(Color::RGBA(1, 2, 3, 4))),
            "#01020304"
        );
        assert_eq!(
            grid.parse_text(&color, "#3250a0"),
            Some(PropertyValue::Color(Color::RGBA(50, 80, 160, 255)))
        );
        assert_eq!(grid.parse_text(&color, "blue"), None);
        assert_eq!(
            grid.parse_text(&ranged, " 42 "),
            Some(PropertyValue::Int(10))
        );
        assert_eq!(grid.parse_text(&ranged, "x"), None);
    }

    #[test]
    fn changed_values_are_those_differing_from_a_default() {
        let grid = grid();

        assert!(grid.property("Text").is_some_and(GridProperty::is_changed));
        assert!(!grid.property("Name").is_some_and(GridProperty::is_changed));
    }

    #[test]
    fn introspected_properties_get_categories_and_editors() {
        let align = Property::text("align_horizontal", "center");

        assert_eq!(category_for(&Property::int("x", 0)), "Layout");
        assert_eq!(category_for(&align), "Layout");
        assert_eq!(category_for(&Property::bool("checked", true)), "Behavior");
        assert_eq!(category_for(&Property::text("text", "")), OTHER_CATEGORY);
        assert!(matches!(editor_for(&align), PropertyEditor::Choice(c) if c.len() == 4));
        assert_eq!(
            editor_for(&Property::int("width", 1)),
            PropertyEditor::Integer {
                min: 0,
                max: i64::from(u32::MAX)
            }
        );
    }
}
