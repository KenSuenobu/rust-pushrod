// Standard Widget Registration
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

//! # Registering the standard widgets
//!
//! [`register`] adds every standard widget that can be built from properties alone to a
//! [`WidgetRegistry`], under the `pushrod.` prefix, so form files can create them by type name.
//!
//! | Type name | Properties (besides `x`, `y`, `width`, `height`, `hidden`, `color`) |
//! | --- | --- |
//! | `pushrod.button` | `text` |
//! | `pushrod.check_box` | `text`, `checked` |
//! | `pushrod.radio_button` | `text`, `checked` |
//! | `pushrod.switch` | `text`, `checked` |
//! | `pushrod.text` | `text` |
//! | `pushrod.boxed_label` | `text` |
//! | `pushrod.group_box` | `title` |
//! | `pushrod.glyph_button` | `glyph` (one character) |
//! | `pushrod.image` | `path` |
//! | `pushrod.icon` | `path`, `text` (the caption, optional), `selected_image` (optional) |
//! | `pushrod.image_button` | `image` (path), `text` (optional) |
//! | `pushrod.link_label` | `text`, `target` (a URL, optional), `visited` |
//! | `pushrod.progress_bar` | `max` (default 100), `value` |
//! | `pushrod.spinner` | `running`, `hide_when_stopped` |
//! | `pushrod.slider` | `min` (default 0), `max` (default 100), `step`, `value`, `vertical` |
//! | `pushrod.spin_box` | `min` (default 0), `max` (default 100), `step` (default 1), `decimals` (default 0), `value` |
//! | `pushrod.separator` | `vertical` |
//! | `pushrod.text_field` | none |
//! | `pushrod.frame` | none |
//! | `pushrod.panel` | none |
//! | `pushrod.spacer` | none: an invisible [`Spacer`] that takes the extra space in a row or column (stretch `1`); its `width` and `height` are its minimum size |
//! | `pushrod.list_view` | `items` (one row per line), `selection_mode` (`single`, `range`, or `multiple`), `row_height`, `sample_rows` |
//! | `pushrod.table_view` | `columns` (titles separated by commas, default [`DEFAULT_TABLE_COLUMNS`]), `selection_mode`, `row_height`, `header_height`, `sample_rows` |
//! | `pushrod.tab_view` | `pages` (one tab title per line) |
//! | `pushrod.scroll_bar` | `vertical` (default `true`), `value`, `page_size`, `step` |
//! | `pushrod.validation_summary` | `title` (optional) |
//!
//! Each type also declares its events (see [`WidgetRegistry::events`]): `Clicked` for `button`,
//! `glyph_button` and `image_button`; `Clicked` and `Activated` for `icon`; `Activated` for `link_label`; `Toggled` for `check_box`, `radio_button` and `switch`; `ValueChanged` and
//! `EditingFinished` for `slider`; `ValueChanged` for `spin_box`; `TextChanged` and `EditingFinished` for `text_field`.  The
//! others (`image` is display only when built from properties) only receive the shared pointer, key, and focus events.
//!
//! [`register_form_types`] teaches a [`FormWriter`] the same names, so saved forms load again.
//!
//! `sample_rows` holds the sample data a designer such as Chassis was told to ship: one row per
//! line, its cells separated by tabs.  A list shows each row's first cell, instead of `items`.
//!
//! Widgets that need code, not data (`CustomPaint`), or that are built from other widgets
//! (`Container`, `Alert`) are not registered.  [`UNREGISTERED`] lists every public widget type
//! that is not registered, with the reason; a test fails when a widget type is in neither place.
//!
//! ```rust
//! use pushrod::registry::{Properties, WidgetRegistry};
//!
//! let mut registry = WidgetRegistry::new();
//!
//! pushrod_widgets::register(&mut registry);
//!
//! let ok = registry
//!     .create("pushrod.button", &Properties::new().with_text("text", "OK").with_int("width", 80))
//!     .unwrap();
//!
//! assert_eq!(ok.get_size().w, 80);
//! ```

use crate::prelude::*;
use crate::table_view::{DEFAULT_COLUMN_WIDTH, column_titles};
use pushrod::error::{Error, Result};
use pushrod::event::EventKind;
use pushrod::form::FormWriter;
use pushrod::layout::Spacer;
use pushrod::registry::{EventInfo, PayloadField, Properties, WidgetRegistry};
use pushrod::widget::Widget;

/// The `Clicked` event of a button-like widget.
const CLICKED: &[EventInfo] = &[EventInfo::new(
    "Clicked",
    "The widget was clicked.",
    EventKind::Clicked,
    &[
        PayloadField::new("button", "MouseButton"),
        PayloadField::new("count", "u8"),
    ],
)
.default_event()
.with_callback("on_click")];

/// The events of an icon: `Clicked` (the default) and `Activated`.
const ICON_EVENTS: &[EventInfo] = &[
    CLICKED[0],
    EventInfo::new(
        "Activated",
        "The icon was double-clicked, or Return was pressed while it had focus.",
        EventKind::Activated,
        &[],
    )
    .with_callback("on_activate"),
];

/// The `Activated` event of a link label.
const ACTIVATED: &[EventInfo] = &[EventInfo::new(
    "Activated",
    "The link was clicked, or Return or Space was pressed while it had focus.",
    EventKind::Activated,
    &[],
)
.default_event()
.with_callback("on_activate")];

/// The `Toggled` event of a check box or radio button.
const TOGGLED: &[EventInfo] = &[EventInfo::new(
    "Toggled",
    "The checked state changed.",
    EventKind::Toggled,
    &[PayloadField::new("checked", "bool")],
)
.default_event()
.with_callback("on_toggle")];

/// The events of a slider.
const SLIDER_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The value changed.",
        EventKind::ValueChanged,
        &[],
    )
    .default_event()
    .with_callback("on_value_change"),
    EventInfo::new(
        "EditingFinished",
        "The user let go of the slider or left it.",
        EventKind::EditingFinished,
        &[],
    )
    .with_callback("on_editing_finished"),
];

/// The events of a spin box.
const SPIN_BOX_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ValueChanged",
    "The value changed.",
    EventKind::ValueChanged,
    &[],
)
.default_event()
.with_callback("on_value_change")];

/// The events of a text field.
const TEXT_FIELD_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "TextChanged",
        "The text changed.",
        EventKind::TextChanged,
        &[],
    )
    .default_event()
    .with_callback("on_text_change"),
    EventInfo::new(
        "EditingFinished",
        "Return was pressed or the field lost focus.",
        EventKind::EditingFinished,
        &[],
    )
    .with_callback("on_editing_finished"),
];

/// The events of a list view.
const LIST_VIEW_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SelectionChanged",
        "The selected rows changed.",
        EventKind::SelectionChanged,
        &[],
    )
    .default_event()
    .with_callback("on_selection_change"),
    EventInfo::new(
        "Activated",
        "A row was double-clicked, or Return was pressed.",
        EventKind::Activated,
        &[],
    )
    .with_callback("on_activate"),
];

/// The `Toggled` event a tab view's tab buttons emit as the shown page changes.
const TOGGLED_TAB: EventInfo = EventInfo::new(
    "Toggled",
    "A tab's button was toggled; it follows the shown page.",
    EventKind::Toggled,
    &[PayloadField::new("checked", "bool")],
)
.with_callback("on_toggle");

/// The events of a tab view: `SelectionChanged`, and the `Toggled` its tab buttons emit.
const TAB_VIEW_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SelectionChanged",
        "A different page was shown.",
        EventKind::SelectionChanged,
        &[],
    )
    .default_event()
    .with_callback("on_selection_change"),
    TOGGLED_TAB,
];

/// The events of a scroll bar.
const SCROLL_BAR_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ValueChanged",
    "The scroll position changed.",
    EventKind::ValueChanged,
    &[],
)
.default_event()
.with_callback("on_value_change")];

/// Every public type in `pushrod-widgets` that implements `Widget` but is not registered, with
/// the reason.  The completeness test (`tests/registry_complete.rs`) fails when a widget type
/// is registered by neither [`register`] nor this list, so a new widget cannot be forgotten.
///
/// A type that a registered widget builds for itself (rows, tabs, dividers) is listed with the
/// widget that owns it.
pub const UNREGISTERED: &[(&str, &str)] = &[
    (
        "Alert",
        "built from other widgets and shown through the dialog API",
    ),
    (
        "Tooltip",
        "drawn by the engine near the pointer, turned on with `enable_tooltips`",
    ),
    ("ChoiceButton", "built from options in code"),
    ("ComboBox", "built from suggestions in code"),
    ("MessageBar", "built in code with its action buttons"),
    (
        "Container",
        "a scrolling container the application fills with children in code",
    ),
    (
        "CustomPaint",
        "needs a paint callback, which is code, not data",
    ),
    (
        "DragOutline",
        "a part of SplitView, never created on its own",
    ),
    (
        "Expander",
        "needs a content widget, which properties cannot supply",
    ),
    (
        "FileChooser",
        "opens from code with a start folder and filters",
    ),
    (
        "HeaderCell",
        "a part of TableView, never created on its own",
    ),
    ("ListRow", "a part of ListView, never created on its own"),
    ("Menu", "built from menu items in code"),
    ("MenuBar", "built from menus in code"),
    ("MenuItem", "a part of Menu, never created on its own"),
    (
        "SplitDivider",
        "a part of SplitView, never created on its own",
    ),
    (
        "SplitView",
        "needs two content widgets, which properties cannot supply",
    ),
    ("StatusBar", "built from sections in code"),
    ("TableRow", "a part of TableView, never created on its own"),
    (
        "TextArea",
        "a multi-line editor created in code; forms do not save it yet",
    ),
    ("Toolbar", "built from tool items in code"),
];

/// The columns of a `pushrod.table_view` made without a `columns` property.
pub const DEFAULT_TABLE_COLUMNS: &str = "Name, City, Email";

/// Reads the `selection_mode` property.
///
/// # Arguments
///
/// * `props` - The properties.
///
/// # Returns
///
/// The mode; [`SelectionMode::Single`] when the property is missing.
///
/// # Errors
///
/// Returns [`Error::Property`] for a value other than `single`, `range`, or `multiple`.
fn selection_mode(props: &Properties) -> Result<SelectionMode> {
    match props.get_text("selection_mode") {
        None | Some("single") => Ok(SelectionMode::Single),
        Some("range") => Ok(SelectionMode::Range),
        Some("multiple") => Ok(SelectionMode::Multiple),
        Some(_) => Err(Error::property(
            "selection_mode",
            "must be single, range, or multiple",
        )),
    }
}

/// Reads an optional height property.
///
/// # Arguments
///
/// * `props` - The properties.
/// * `name` - The property name.
///
/// # Returns
///
/// The height in pixels, or `None` when the property is missing.
///
/// # Errors
///
/// Returns [`Error::Property`] if the height is not a positive number.
fn height(props: &Properties, name: &str) -> Result<Option<u32>> {
    props
        .get_int(name)
        .map(|value| match u32::try_from(value) {
            Ok(pixels) if pixels > 0 => Ok(pixels),
            _ => Err(Error::property(name, "must be a positive number")),
        })
        .transpose()
}

/// Splits the `sample_rows` property into rows of cells.
///
/// # Arguments
///
/// * `text` - One row per line, its cells separated by tabs.
///
/// # Returns
///
/// The rows, in order.
fn sample_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .map(|line| line.split('\t').map(String::from).collect())
        .collect()
}

/// Returns a required text property.
///
/// # Arguments
///
/// * `props` - The properties.
/// * `name` - The property name.
///
/// # Returns
///
/// The text.
///
/// # Errors
///
/// Returns [`Error::Property`] if the property is missing or is not text.
fn text<'a>(props: &'a Properties, name: &str) -> Result<&'a str> {
    props
        .get_text(name)
        .ok_or_else(|| Error::property(name, "required text property is missing"))
}

/// Boxes a constructed widget.
///
/// # Arguments
///
/// * `widget` - The widget.
///
/// # Returns
///
/// The widget as a trait object, wrapped in `Ok`.
fn done<W: Widget>(widget: W) -> Result<Box<dyn Widget>> {
    Ok(Box::new(widget))
}

/// Registers the standard widgets under the `pushrod.` prefix.
///
/// Calling it again, or registering one of these names afterward, replaces the constructor, so
/// another library can restyle a standard widget for existing forms.
///
/// # Arguments
///
/// * `registry` - The registry to add the widgets to.
pub fn register(registry: &mut WidgetRegistry) {
    registry.register_with_events("pushrod.button", CLICKED, |p| {
        done(Button::new(text(p, "text")?))
    });
    registry.register_with_events("pushrod.check_box", TOGGLED, |p| {
        let mut w = CheckBox::new(text(p, "text")?);

        w.set_checked(p.get_bool("checked").unwrap_or(false));
        done(w)
    });
    registry.register_with_events("pushrod.radio_button", TOGGLED, |p| {
        let mut w = RadioButton::new(text(p, "text")?);

        w.set_checked(p.get_bool("checked").unwrap_or(false));
        done(w)
    });
    registry.register_with_events("pushrod.switch", TOGGLED, |p| {
        let mut w = Switch::new(text(p, "text")?);

        w.set_checked(p.get_bool("checked").unwrap_or(false));
        done(w)
    });
    registry.register("pushrod.text", |p| done(Text::new(text(p, "text")?)));
    registry.register("pushrod.boxed_label", |p| {
        done(BoxedLabel::new(text(p, "text")?))
    });
    registry.register("pushrod.group_box", |p| {
        done(GroupBox::new(text(p, "title")?))
    });
    registry.register_with_events("pushrod.glyph_button", CLICKED, |p| {
        let mut chars = text(p, "glyph")?.chars();

        match (chars.next(), chars.next()) {
            (Some(glyph), None) => done(GlyphButton::new(glyph)),
            _ => Err(Error::property("glyph", "must be exactly one character")),
        }
    });
    registry.register_with_events("pushrod.image_button", CLICKED, |p| {
        done(ImageButton::new(
            text(p, "image")?,
            p.get_text("text").unwrap_or_default(),
        ))
    });
    registry.register_with_events("pushrod.link_label", ACTIVATED, |p| {
        let mut link = LinkLabel::new(text(p, "text")?);

        if let Some(target) = p.get_text("target") {
            link.set_target(Some(target.to_string()));
        }

        link.set_visited(p.get_bool("visited").unwrap_or(false));

        done(link)
    });
    registry.register("pushrod.image", |p| {
        done(ImageWidget::new(text(p, "path")?))
    });
    registry.register_with_events("pushrod.icon", ICON_EVENTS, |p| {
        done(IconWidget::new(
            text(p, "path")?,
            p.get_text("text").unwrap_or_default(),
        ))
    });
    registry.register("pushrod.progress_bar", |p| {
        let mut w = ProgressBar::new(p.get_float("max").unwrap_or(100.0));

        if let Some(value) = p.get_float("value") {
            w.set_value(Some(value));
        }

        done(w)
    });
    registry.register("pushrod.spinner", |p| {
        done(
            Spinner::new()
                .running(p.get_bool("running").unwrap_or(false))
                .hide_when_stopped(p.get_bool("hide_when_stopped").unwrap_or(false)),
        )
    });
    registry.register_with_events("pushrod.slider", SLIDER_EVENTS, |p| {
        let min = p.get_float("min").unwrap_or(0.0);
        let max = p.get_float("max").unwrap_or(100.0);
        let mut w = Slider::new(min, max);

        if p.get_bool("vertical").unwrap_or(false) {
            w = w.vertical();
        }

        if let Some(step) = p.get_float("step") {
            w.set_step(step);
        }

        if let Some(value) = p.get_float("value") {
            w.set_value(value);
        }

        done(w)
    });
    registry.register_with_events("pushrod.spin_box", SPIN_BOX_EVENTS, |p| {
        let min = p.get_float("min").unwrap_or(0.0);
        let max = p.get_float("max").unwrap_or(100.0);
        let mut w = SpinBox::new(min, max);

        if let Some(step) = p.get_float("step") {
            w.set_step(step);
        }

        if let Some(decimals) = p.get_int("decimals") {
            w.set_decimals(usize::try_from(decimals).unwrap_or(0));
        }

        if let Some(value) = p.get_float("value") {
            w.set_value(value);
        }

        done(w)
    });
    registry.register("pushrod.separator", |p| {
        if p.get_bool("vertical").unwrap_or(false) {
            done(Separator::vertical(1))
        } else {
            done(Separator::horizontal(1))
        }
    });
    registry.register_with_events("pushrod.text_field", TEXT_FIELD_EVENTS, |_| {
        done(TextField::new())
    });
    registry.register("pushrod.frame", |_| done(Frame::new()));
    registry.register("pushrod.validation_summary", |p| {
        let mut w = ValidationSummary::new();

        if let Some(title) = p.get_text("title") {
            w.set_title(title);
        }

        done(w)
    });
    registry.register("pushrod.panel", |_| done(Panel::new()));
    registry.register("pushrod.spacer", |_| done(Spacer::stretch()));
    registry.register_with_events("pushrod.list_view", LIST_VIEW_EVENTS, |p| {
        let rows = match p.get_text("sample_rows") {
            Some(text) => sample_rows(text)
                .into_iter()
                .map(|cells| cells.into_iter().next().unwrap_or_default())
                .collect(),
            None => lines(p.get_text("items").unwrap_or_default()),
        };
        let mut w = ListView::new(VecModel::new(rows));

        w.set_selection_mode(selection_mode(p)?);

        if let Some(pixels) = height(p, "row_height")? {
            w.set_row_height(pixels);
        }

        done(w)
    });
    registry.register_with_events("pushrod.table_view", LIST_VIEW_EVENTS, |p| {
        let rows = sample_rows(p.get_text("sample_rows").unwrap_or_default());
        let mut w = TableView::new(VecTable::new(rows));

        for title in column_titles(p.get_text("columns").unwrap_or(DEFAULT_TABLE_COLUMNS)) {
            w.add_column(TableColumn::new(title, DEFAULT_COLUMN_WIDTH));
        }

        w.set_selection_mode(selection_mode(p)?);

        if let Some(pixels) = height(p, "row_height")? {
            w.set_row_height(pixels);
        }

        if let Some(pixels) = height(p, "header_height")? {
            w.set_header_height(pixels);
        }

        done(w)
    });
    registry.register_with_events("pushrod.tab_view", TAB_VIEW_EVENTS, |p| {
        let mut w = TabView::new();

        for title in lines(p.get_text("pages").unwrap_or_default()) {
            w = w.with_page(title);
        }

        done(w)
    });
    registry.register_with_events("pushrod.scroll_bar", SCROLL_BAR_EVENTS, |p| {
        let mut w = if p.get_bool("vertical").unwrap_or(true) {
            ScrollBar::vertical()
        } else {
            ScrollBar::horizontal()
        };

        if let Some(page_size) = p.get_float("page_size") {
            w.set_page_size(page_size);
        }

        if let Some(step) = p.get_float("step") {
            w.set_step(step);
        }

        if let Some(value) = p.get_float("value") {
            w.set_value(value);
        }

        done(w)
    });
}

/// Splits a multi-line property into its non-empty lines.
///
/// # Arguments
///
/// * `text` - The property's text.
///
/// # Returns
///
/// One string per non-empty line.
fn lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

/// Tells a form writer which type name each standard widget is saved as, the same names
/// [`register`] uses, and that the `path` property of an image widget names an image.
///
/// # Arguments
///
/// * `writer` - The writer to teach the standard widget types.
pub fn register_form_types(writer: &mut FormWriter) {
    writer.register_type::<Button>("pushrod.button");
    writer.register_type::<CheckBox>("pushrod.check_box");
    writer.register_type::<RadioButton>("pushrod.radio_button");
    writer.register_type::<Switch>("pushrod.switch");
    writer.register_type::<Text>("pushrod.text");
    writer.register_type::<BoxedLabel>("pushrod.boxed_label");
    writer.register_type::<GroupBox>("pushrod.group_box");
    writer.register_type::<GlyphButton>("pushrod.glyph_button");
    writer.register_type::<ImageWidget>("pushrod.image");
    writer.register_type::<IconWidget>("pushrod.icon");
    writer.register_type::<ImageButton>("pushrod.image_button");
    writer.register_type::<LinkLabel>("pushrod.link_label");
    writer.register_type::<ProgressBar>("pushrod.progress_bar");
    writer.register_type::<Spinner>("pushrod.spinner");
    writer.register_type::<Slider>("pushrod.slider");
    writer.register_type::<SpinBox>("pushrod.spin_box");
    writer.register_type::<Separator>("pushrod.separator");
    writer.register_type::<TextField>("pushrod.text_field");
    writer.register_type::<Frame>("pushrod.frame");
    writer.register_type::<Panel>("pushrod.panel");
    writer.register_type::<Spacer>("pushrod.spacer");
    writer.register_type::<ListView>("pushrod.list_view");
    writer.register_type::<TableView>("pushrod.table_view");
    writer.register_type::<TabView>("pushrod.tab_view");
    writer.register_type::<ScrollBar>("pushrod.scroll_bar");
    writer.register_type::<ValidationSummary>("pushrod.validation_summary");
    writer.image_property("path");
    writer.image_property("image");
}
