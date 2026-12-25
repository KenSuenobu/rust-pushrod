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

//! # Matching imported widgets to Pushrod's
//!
//! Each reader has a [`Table`]: which Pushrod widget stands for each of the original's, and which
//! property and event each of their names becomes.  [`convert`] turns the model a reader filled
//! in into forms of a resource file with it, and accounts for everything in the [`Report`]: a
//! widget with no match becomes a labelled group box where it was, and a property or event with
//! no match is listed with its value.
//!
//! A picture becomes an image resource, and the form's menus become menu resources: one for the
//! menu bar, and one for each context menu.
//!
//! Positions stay as they were.  A reader may give a widget a layout, or anchors, which it
//! keeps unless it leaves the widget it was in.  A widget inside one that cannot hold others in Pushrod goes
//! into the nearest one that can, at the same place on the form.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use pushrod::color::Color;
use pushrod::form::codegen::constant_name;
use pushrod::form::{
    AlertKind, AlertResource, ChildLayout, FormFile, FormValue, IconResource, LayoutSpec, MenuItem,
    MenuKind, MenuResource, ObjectRecord, Property, SymbolKind,
};
use pushrod::geometry::Size;
use pushrod::layout::{Align, Anchors};
use pushrod::registry::{Properties, PropertyValue, WidgetRegistry};
use pushrod::widget::Behavior;

use super::code::{Call, Function, Handler, handler_text};
use super::model::{
    ImportedEvent, ImportedForm, ImportedLayout, ImportedMenu, ImportedProperty, ImportedResource,
    ImportedValue, ImportedWidget,
};
use super::report::{Outcome, Report};
use super::{ImportError, MAX_DEPTH, MAX_FORMS, MAX_WIDGETS};
use crate::code::handlers::callback_params;
use crate::designer::placement::{UNKNOWN_SIZE, starting_properties};
use crate::designer::structure::is_container_type;
use crate::editors::images;
use crate::editors::import::unused_name;
use crate::project::form_module;
use crate::project::resources::{self, ResourceKind};

/// The widget that stands for one with no match: a group box, since it shows a label and can
/// hold the widgets that were inside.
pub const PLACEHOLDER: &str = "pushrod.group_box";

/// The longest form or widget name kept, in characters.
const MAX_NAME: usize = 64;

/// The largest width or height kept, in pixels.
const MAX_SIZE: i64 = 8192;

/// The farthest position kept, in pixels.
const MAX_POSITION: i64 = 32_767;

/// The largest number a property keeps.
const MAX_NUMBER: f64 = 1e9;

/// What a property's value becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Text.
    Text,
    /// A number.
    Number,
    /// A whole number.
    Whole,
    /// True or false.
    Bool,
    /// The opposite of a true or false value, as when `Visible` becomes `hidden`.
    Not,
    /// A color.
    Color,
    /// An image resource, added for the picture.
    Image,
}

/// A property and the Pushrod property it becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropertyMatch {
    /// The original name, compared without regard to case.
    pub from: &'static str,
    /// The Pushrod property.
    pub to: &'static str,
    /// What its value becomes.
    pub kind: Kind,
}

/// An event and the Pushrod event it becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventMatch {
    /// The original name, compared without regard to case.
    pub from: &'static str,
    /// The Pushrod event, such as `Clicked`.
    pub to: &'static str,
}

/// A widget and the Pushrod widget it becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetMatch {
    /// The original type, compared without regard to case.
    pub from: &'static str,
    /// The registered Pushrod type, such as `pushrod.button`.
    pub to: &'static str,
    /// Its properties, besides the table's common ones.
    pub properties: &'static [PropertyMatch],
    /// Its events, besides the table's common ones.
    pub events: &'static [EventMatch],
}

/// Shortens the rows of a table: properties, or events.
macro_rules! rows {
    ($($from:literal => $to:literal $kind:ident),* $(,)?) => {
        &[$($crate::import::matching::PropertyMatch {
            from: $from,
            to: $to,
            kind: $crate::import::matching::Kind::$kind,
        }),*]
    };
    ($($from:literal => $to:literal),* $(,)?) => {
        &[$($crate::import::matching::EventMatch { from: $from, to: $to }),*]
    };
}

pub(crate) use rows;

/// Makes a row for a widget.
///
/// # Arguments
///
/// * `from` - The original type.
/// * `to` - The Pushrod type.
/// * `properties` - Its properties.
/// * `events` - Its events.
///
/// # Returns
///
/// The row.
pub(crate) const fn row(
    from: &'static str,
    to: &'static str,
    properties: &'static [PropertyMatch],
    events: &'static [EventMatch],
) -> WidgetMatch {
    WidgetMatch {
        from,
        to,
        properties,
        events,
    }
}

/// What a reader's names become in Pushrod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table {
    /// The widgets.
    pub widgets: &'static [WidgetMatch],
    /// The properties of a form.
    pub form: &'static [PropertyMatch],
    /// The properties every matched widget has.
    pub properties: &'static [PropertyMatch],
    /// The events every matched widget has.
    pub events: &'static [EventMatch],
}

/// A form that was imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewForm {
    /// The form's name in the resource file.
    pub name: String,
    /// Its stable ID.
    pub id: u32,
    /// Its handler file's new text; `None` when it handles no event.
    pub code: Option<String>,
}

/// Returns a form's handler file as it is now, from the form's ID and name, or why it cannot be
/// read.
pub type CodeOf<'a> = dyn Fn(u32, &str) -> Result<String, String> + 'a;

/// The result of an import.
#[derive(Debug, Clone)]
pub struct Imported {
    /// The resource file with the new forms added.
    pub file: FormFile,
    /// The new forms.
    pub forms: Vec<NewForm>,
    /// What came across.
    pub report: Report,
}

/// Turns a property's value into what a Pushrod property holds.
///
/// # Arguments
///
/// * `value` - The original value.
/// * `kind` - What it becomes.
///
/// # Returns
///
/// The value; `None` when it cannot become that, such as `abc` a number, or it is a picture, which
/// needs a resource.
fn value_as(value: &ImportedValue, kind: Kind) -> Option<FormValue> {
    let number = || {
        let n = match value {
            ImportedValue::Number(n) => *n,
            ImportedValue::Text(text) => text.trim().parse().ok()?,
            _ => return None,
        };

        // Also refuses NaN.
        (n.abs() <= MAX_NUMBER).then_some(n)
    };
    let truth = || match value {
        ImportedValue::Bool(b) => Some(*b),
        ImportedValue::Number(n) => Some(*n != 0.0),
        ImportedValue::Text(text) => text.trim().to_ascii_lowercase().parse().ok(),
        _ => None,
    };

    Some(match kind {
        Kind::Text => FormValue::Text(match value {
            ImportedValue::Text(text) => text.clone(),
            other => other.to_string(),
        }),
        Kind::Number => FormValue::Float(number()?),
        Kind::Whole => FormValue::Int(number().filter(|n| n.fract() == 0.0)? as i64),
        Kind::Bool => FormValue::Bool(truth()?),
        Kind::Not => FormValue::Bool(!truth()?),
        Kind::Color => match value {
            ImportedValue::Color(r, g, b) => FormValue::Color(Color::RGB(*r, *g, *b)),
            _ => return None,
        },
        Kind::Image => return None,
    })
}

/// Turns a name into an identifier the generated code can use.
///
/// # Arguments
///
/// * `name` - The original name.
/// * `default` - The name used when it has no letters or digits, and put before one that starts
///   with a digit.
///
/// # Returns
///
/// The identifier.
pub(super) fn identifier(name: &str, default: &str) -> String {
    let mapped: String = name
        .chars()
        .take(MAX_NAME)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = mapped.trim_matches('_');

    match trimmed.chars().next() {
        None => default.to_string(),
        Some(c) if c.is_ascii_digit() => format!("{default}_{trimmed}"),
        Some(_) => trimmed.to_string(),
    }
}

/// Turns a layout into the one a form file stores.
///
/// # Arguments
///
/// * `layout` - The layout.
///
/// # Returns
///
/// The property.
fn layout_property(layout: ImportedLayout) -> Property {
    let kind = match layout {
        ImportedLayout::Column => 1,
        ImportedLayout::Row => 2,
    };

    // No spacing and no margin: each widget has its own.
    Property::Layout(LayoutSpec::new(kind, vec![0, 0]))
}

/// Checks that a form is not too large or too deep to import.
///
/// # Arguments
///
/// * `form` - The form.
///
/// # Returns
///
/// The number of widgets.
///
/// # Errors
///
/// An [`ImportError`] naming the limit it passes.
fn check_size(form: &ImportedForm) -> Result<usize, ImportError> {
    let mut count = 0;
    let mut stack: Vec<(&ImportedWidget, usize)> = form.widgets.iter().map(|w| (w, 1)).collect();

    while let Some((widget, depth)) = stack.pop() {
        count += 1;

        if depth > MAX_DEPTH {
            return Err(ImportError(format!(
                "widgets are inside each other more than {MAX_DEPTH} deep"
            )));
        }

        if count > MAX_WIDGETS {
            return Err(ImportError(format!(
                "a form has more than {MAX_WIDGETS} widgets"
            )));
        }

        stack.extend(widget.children.iter().map(|c| (c, depth + 1)));
    }

    Ok(count)
}

/// Checks that a form's menus are not too large or too deep to import.
///
/// # Arguments
///
/// * `form` - The form.
///
/// # Returns
///
/// The number of menus and items.
///
/// # Errors
///
/// An [`ImportError`] naming the limit it passes.
fn check_menus(form: &ImportedForm) -> Result<usize, ImportError> {
    let mut count = 0;
    let mut stack: Vec<(&ImportedMenu, usize)> = form.menus.iter().map(|m| (m, 1)).collect();

    while let Some((menu, depth)) = stack.pop() {
        count += 1;

        if depth > MAX_DEPTH {
            return Err(ImportError(format!(
                "menus are inside each other more than {MAX_DEPTH} deep"
            )));
        }

        stack.extend(menu.items.iter().map(|m| (m, depth + 1)));
    }

    Ok(count)
}

/// Where a widget's children go.
#[derive(Clone, Copy)]
struct Place {
    /// The object that holds them.
    parent: u32,
    /// What is added to their positions, for a container that was left out.
    offset: (i64, i64),
    /// Whether the widget they were in cannot hold them.
    moved: bool,
}

/// Adds the widgets of one form.
struct Builder<'a> {
    /// The resource file.
    file: &'a mut FormFile,
    /// The widget registry.
    registry: &'a WidgetRegistry,
    /// The reader's table.
    table: &'static Table,
    /// The report.
    report: &'a mut Report,
    /// The form's index in the report.
    form: usize,
    /// The constants of the IDs used.
    used: HashSet<String>,
    /// The next number to try after each ID that was taken.
    numbers: HashMap<String, usize>,
    /// Each type's required text properties and default size.
    defaults: HashMap<String, (Vec<String>, Size)>,
    /// The widgets added, by ID, with their types.
    added: Vec<(String, &'static str)>,
    /// The handlers to write, in the original's order.
    handlers: Vec<Handler>,
    /// The code of events with no match: what it belongs to, and the code.
    kept: Vec<(String, String)>,
    /// The functions to write that are no widget's handler.
    functions: Vec<Function>,
    /// The functions several widgets share, by the original handler's name in lowercase.
    shared: HashMap<String, usize>,
    /// The image resources added, by the address of the picture's bytes.
    pictures: HashMap<*const u8, u32>,
    /// The form's name.
    name: String,
}

impl Builder<'_> {
    /// Adds a line to the report.
    ///
    /// # Arguments
    ///
    /// * `outcome` - What happened.
    /// * `text` - The line.
    fn say(&mut self, outcome: Outcome, text: String) {
        self.report.add(outcome, self.form, text);
    }

    /// Returns an ID no other widget of the form has.
    ///
    /// # Arguments
    ///
    /// * `base` - The identifier wanted.
    ///
    /// # Returns
    ///
    /// The ID: `base`, else `base_2`, `base_3`, and so on.
    fn unique(&mut self, base: &str) -> String {
        let constant = |name: &str| constant_name(name).unwrap_or_else(|_| name.to_uppercase());
        let mut name = base.to_string();
        let next = self.numbers.entry(constant(base)).or_insert(2);

        while !self.used.insert(constant(&name)) {
            name = format!("{base}_{next}");
            *next += 1;
        }

        name
    }

    /// Returns what a type needs to be built: its required text properties and default size.
    ///
    /// # Arguments
    ///
    /// * `type_name` - The registered type.
    ///
    /// # Returns
    ///
    /// The properties' names, and the size.
    fn defaults(&mut self, type_name: &str) -> (Vec<String>, Size) {
        let registry = self.registry;

        self.defaults
            .entry(type_name.to_string())
            .or_insert_with(|| {
                starting_properties(registry, type_name, "").map_or_else(
                    |_| (Vec::new(), UNKNOWN_SIZE),
                    |(required, size)| (required.into_iter().map(|(n, _)| n).collect(), size),
                )
            })
            .clone()
    }

    /// Fits a widget's position and size into what a form holds, and reports what changed.
    ///
    /// # Arguments
    ///
    /// * `record` - The object.
    /// * `widget` - The widget.
    /// * `place` - Where it goes.
    /// * `id` - Its ID, for the report.
    /// * `default` - The size used when it has none.
    fn set_bounds(
        &mut self,
        record: &mut ObjectRecord,
        widget: &ImportedWidget,
        place: Place,
        id: &str,
        default: Size,
    ) {
        let x = widget.x.saturating_add(place.offset.0);
        let y = widget.y.saturating_add(place.offset.1);
        let at = |v: i64| v.clamp(-MAX_POSITION, MAX_POSITION);
        let extent = |v: i64, default: u32| {
            if v <= 0 {
                default
            } else {
                v.min(MAX_SIZE) as u32
            }
        };

        record.x = at(x) as i32;
        record.y = at(y) as i32;
        record.width = extent(widget.width, default.w);
        record.height = extent(widget.height, default.h);

        if (at(x), at(y)) != (x, y) {
            self.say(
                Outcome::Changed,
                format!(
                    "{id}: moved from {x}, {y} to {}, {}, the farthest a form holds",
                    record.x, record.y
                ),
            );
        }

        if (i64::from(record.width), i64::from(record.height)) != (widget.width, widget.height) {
            self.say(
                Outcome::Changed,
                format!(
                    "{id}: its size of {} by {} is now {} by {}",
                    widget.width, widget.height, record.width, record.height
                ),
            );
        }
    }

    /// Sets the properties that have a match and reports the others.
    ///
    /// # Arguments
    ///
    /// * `record` - The object.
    /// * `properties` - The original properties.
    /// * `matches` - What they become; empty for a placeholder.
    /// * `id` - Its ID, for the report.
    ///
    /// # Returns
    ///
    /// The names of the properties that were set.
    fn set_properties(
        &mut self,
        record: &mut ObjectRecord,
        properties: &[ImportedProperty],
        matches: [&'static [PropertyMatch]; 2],
        id: &str,
    ) -> Vec<String> {
        let mut set: Vec<(&str, String)> = Vec::new();

        for property in properties {
            let what = format!("{id}: {} = {}", property.name, property.value);
            let found = matches
                .into_iter()
                .flatten()
                .find(|p| p.from.eq_ignore_ascii_case(&property.name));
            let Some(found) = found else {
                self.say(Outcome::NotSupported, what);
                continue;
            };
            let value = match (&property.value, found.kind) {
                (ImportedValue::Picture(png), Kind::Image) => {
                    self.picture(png, id).map(FormValue::ImageResource)
                }
                (
                    ImportedValue::Icon {
                        image,
                        mask,
                        caption,
                    },
                    Kind::Image,
                ) => self
                    .icon(image, mask, caption, id)
                    .map(FormValue::IconResource),
                (value, kind) => value_as(value, kind),
            };
            let Some(value) = value else {
                self.say(
                    Outcome::NotSupported,
                    format!("{what} is not a value {} takes", found.to),
                );
                continue;
            };

            if let Some((_, first)) = set.iter().find(|(to, _)| *to == found.to) {
                let first = first.clone();

                self.say(
                    Outcome::NotSupported,
                    format!("{what}, since {first} already sets {}", found.to),
                );
                continue;
            }

            set.push((found.to, property.name.clone()));
            record.properties.push(Property::named(found.to, value));
        }

        set.into_iter().map(|(_, from)| from).collect()
    }

    /// Adds a picture as an image resource, once for all the widgets that show it.
    ///
    /// # Arguments
    ///
    /// * `png` - The picture.
    /// * `id` - The first widget that shows it, for the resource's name.
    ///
    /// # Returns
    ///
    /// The resource's ID; `None` if it cannot be added.
    fn picture(&mut self, png: &Arc<[u8]>, id: &str) -> Option<u32> {
        if let Some(image) = self.pictures.get(&png.as_ptr()) {
            return Some(*image);
        }

        let base = format!("{}_{id}", self.name);
        let name = images::import_bytes(self.file, &base, png.to_vec()).ok()?;
        let image = self.file.resources.images.by_name(&name)?.id;

        self.pictures.insert(png.as_ptr(), image);
        Some(image)
    }

    /// Adds an icon resource, with its picture and mask as images.
    ///
    /// # Arguments
    ///
    /// * `image` - The picture.
    /// * `mask` - The mask.
    /// * `caption` - The text under it.
    /// * `id` - The widget that shows it, for the resource's name.
    ///
    /// # Returns
    ///
    /// The resource's ID; `None` if it cannot be added.
    fn icon(
        &mut self,
        image: &Arc<[u8]>,
        mask: &Arc<[u8]>,
        caption: &str,
        id: &str,
    ) -> Option<u32> {
        let image = self.picture(image, id)?;
        let mask = self.picture(mask, &format!("{id}_mask"))?;
        let base = format!("{}_{id}", self.name);
        let name = unused_name(self.file, ResourceKind::Icons, &base);
        let icon = IconResource::new(image, Some(mask), None, caption.to_string());

        self.file.resources.icons.add(&name, icon).ok()
    }

    /// Adds a string resource.
    ///
    /// # Arguments
    ///
    /// * `base` - The name wanted.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// Its name and ID.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it cannot be added.
    fn add_string(&mut self, base: &str, text: &str) -> Result<(String, u32), ImportError> {
        let name = unused_name(self.file, ResourceKind::Strings, base);
        let id = self
            .file
            .resources
            .strings
            .add(&name, text.to_string())
            .map_err(|e| ImportError(e.to_string()))?;

        Ok((name, id))
    }

    /// Adds what the file holds besides its forms.
    ///
    /// # Arguments
    ///
    /// * `resources` - The texts, messages, and pictures.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when one cannot be added.
    fn add_resources(&mut self, resources: &[ImportedResource]) -> Result<(), ImportError> {
        for resource in resources {
            match resource {
                ImportedResource::String { name, text } => {
                    let (name, _) = self.add_string(&identifier(name, "STRING"), text)?;

                    self.say(Outcome::Brought, format!("{name}: a string"));
                }
                ImportedResource::Alert {
                    name,
                    icon,
                    message,
                    buttons,
                } => {
                    let base = identifier(name, "ALERT");
                    // The drawer has no alerts, so their names are checked here.
                    let mut name = base.clone();

                    for number in 2.. {
                        if self.file.resources.alerts.by_name(&name).is_none() {
                            break;
                        }

                        name = format!("{base}_{number}");
                    }

                    let (kind, title) = match icon {
                        1 => (AlertKind::Warning, "Warning"),
                        2 => (AlertKind::Question, "Question"),
                        3 => (AlertKind::Error, "Stop"),
                        _ => (AlertKind::Info, "Note"),
                    };
                    let (_, title) = self.add_string(&format!("{name}_TITLE"), title)?;
                    let (_, message) = self.add_string(&name, message)?;
                    let mut ids = Vec::new();

                    for (at, button) in buttons.iter().enumerate() {
                        let base = format!("{name}_BUTTON_{}", at + 1);

                        ids.push(self.add_string(&base, button)?.1);
                    }

                    self.file
                        .resources
                        .alerts
                        .add(&name, AlertResource::new(kind, title, message, ids))
                        .map_err(|e| ImportError(e.to_string()))?;
                    self.say(Outcome::Brought, format!("{name}: an alert"));
                }
                ImportedResource::Image { name, png } => {
                    let base = identifier(name, "IMAGE");
                    let name = images::import_bytes(self.file, &base, png.to_vec())
                        .map_err(|e| ImportError(e.to_string()))?;

                    self.say(Outcome::Brought, format!("{name}: an image"));
                }
            }
        }

        Ok(())
    }

    /// Adds the function an original handler becomes when no widget's handler stands for it.
    ///
    /// # Arguments
    ///
    /// * `source` - The original handler's name.
    /// * `event` - The event.
    ///
    /// # Returns
    ///
    /// The function's index.  Widgets that share the handler get the same one.
    fn function(&mut self, source: &str, event: &ImportedEvent) -> usize {
        let key = source.to_lowercase();
        let shares = event.named || event.index.is_some();

        if shares && let Some(&at) = self.shared.get(&key) {
            let code = &mut self.functions[at].source.1;

            if code.is_empty() {
                code.clone_from(&event.code);
            }

            return at;
        }

        self.functions.push(Function {
            name: form_module(&identifier(source, "handler")),
            indexed: event.index.is_some(),
            called: false,
            source: (source.to_string(), event.code.clone()),
        });

        let at = self.functions.len() - 1;

        if shares {
            self.shared.insert(key, at);
        }

        at
    }

    /// Notes the handler of each event that has a match and reports the others.
    ///
    /// # Arguments
    ///
    /// * `events` - The original events.
    /// * `matched` - The widget's row of the table; `None` for a placeholder or the form.
    /// * `id` - The widget's ID, or the form's name.
    ///
    /// # Returns
    ///
    /// The names of the events that get a handler.
    fn add_events(
        &mut self,
        events: &[ImportedEvent],
        matched: Option<&WidgetMatch>,
        id: &str,
    ) -> Vec<String> {
        let mut handled = Vec::new();

        for event in events {
            let known = matched.and_then(|m| {
                let to = m
                    .events
                    .iter()
                    .chain(self.table.events)
                    .find(|e| e.from.eq_ignore_ascii_case(&event.name))?
                    .to;
                let callback = self
                    .registry
                    .all_events(m.to)?
                    .into_iter()
                    .find(|e| e.name == to)?
                    .callback?;

                Some((to, callback, callback_params(callback)?))
            });
            let source = if event.handler.is_empty() {
                format!("{id} {}", event.name)
            } else {
                event.handler.clone()
            };

            if let Some((to, callback, params)) = known {
                let name = format!("on_{}_{}", form_module(id), form_module(to));

                handled.push(event.name.clone());

                // One handler gets every event with the same registration method, as getting and
                // losing the focus.
                let call = (event.named || event.index.is_some()).then(|| Call {
                    function: self.function(&source, event),
                    index: event.index,
                    focused: match to {
                        "FocusGained" => Some(true),
                        "FocusLost" => Some(false),
                        _ => None,
                    },
                });
                // The function that is called has the code.
                let code = if call.is_some() {
                    String::new()
                } else {
                    event.code.clone()
                };
                let shared = self
                    .handlers
                    .iter_mut()
                    .find(|h| h.widget == id && h.callback == callback);

                match shared {
                    Some(handler) => {
                        handler.sources.push((source, code));
                        handler.calls.extend(call);
                        handler.always |= event.always;
                    }
                    None => self.handlers.push(Handler {
                        name,
                        widget: id.to_string(),
                        callback,
                        params,
                        sources: vec![(source, code)],
                        calls: call.into_iter().collect(),
                        always: event.always,
                    }),
                }
            } else if event.always || event.named || event.index.is_some() {
                // Another event may call one with a name of its own.
                let calls = if event.named {
                    "this event does not call it"
                } else {
                    "nothing calls it"
                };

                self.function(&source, event);
                self.say(
                    Outcome::NotSupported,
                    format!(
                        "{id}: event {}: {source} is a function in the handler file, and {calls}",
                        event.name
                    ),
                );
            } else {
                let handler = if event.handler.is_empty() {
                    String::new()
                } else {
                    format!(", handled by {}", event.handler)
                };
                let code = if event.code.is_empty() {
                    ""
                } else {
                    "; its code is a comment in the handler file"
                };

                if !event.code.is_empty() {
                    self.kept.push((source, event.code.clone()));
                }

                self.say(
                    Outcome::NotSupported,
                    format!("{id}: event {}{handler}{code}", event.name),
                );
            }
        }

        handled
    }

    /// Adds a widget and what is inside it.
    ///
    /// # Arguments
    ///
    /// * `widget` - The widget.
    /// * `place` - Where it goes.
    fn add(&mut self, widget: &ImportedWidget, place: Place) {
        let table = self.table;
        let matched = table
            .widgets
            .iter()
            .find(|m| m.from.eq_ignore_ascii_case(&widget.class));
        let type_name = matched.map_or(PLACEHOLDER, |m| m.to);
        let base = identifier(
            &widget.name,
            &identifier(&widget.class, "widget").to_ascii_lowercase(),
        );
        let id = self.unique(&base);
        let (required, default) = self.defaults(type_name);
        let mut record = ObjectRecord::new(type_name);

        if !widget.name.is_empty() && widget.name != id {
            self.say(
                Outcome::Changed,
                format!(
                    "{id}: named {} in the original",
                    ImportedValue::Text(widget.name.clone())
                ),
            );
        }

        self.set_bounds(&mut record, widget, place, &id, default);

        if place.moved {
            self.say(
                Outcome::Changed,
                format!("{id}: no longer inside its widget, which holds none in Pushrod"),
            );
        }

        if matched.is_none() {
            let class: String = widget.class.chars().take(MAX_NAME).collect();
            let label = format!("{class}: {id}");

            record
                .properties
                .push(Property::named("title", FormValue::Text(label)));
            self.say(
                Outcome::NotSupported,
                format!(
                    "{id}: {} has no match in Pushrod; a labelled placeholder is in its place",
                    widget.class
                ),
            );
        }

        let matches = matched.map_or([&[][..]; 2], |m| [m.properties, table.properties]);
        let set = self.set_properties(&mut record, &widget.properties, matches, &id);
        let handled = self.add_events(&widget.events, matched, &id);

        for name in required {
            let missing = !record
                .properties
                .iter()
                .any(|p| matches!(p, Property::Named { name: n, .. } if *n == name));

            if missing {
                record
                    .properties
                    .push(Property::named(&name, FormValue::Text(String::new())));
            }
        }

        if matched.is_some() {
            let kind = type_name.trim_start_matches("pushrod.").replace('_', " ");
            let article = if kind.starts_with('i') { "an" } else { "a" };
            let mut line = format!("{id}: {} is {article} {kind}", widget.class);

            if !set.is_empty() {
                line.push_str(&format!(", with {}", set.join(", ")));
            }

            if !handled.is_empty() {
                line.push_str(&format!("; a handler for {}", handled.join(", ")));
            }

            self.say(Outcome::Brought, line);
        }

        if matched.is_some() && !widget.behavior.is_empty() {
            self.add_behavior(&mut record, type_name, widget.behavior, &id);
        }

        // Outside the widget it was in, both would mean something else.
        if !place.moved {
            self.follow(&mut record, widget, &id);
        }

        let (x, y) = (i64::from(record.x), i64::from(record.y));
        let number = self.file.add_object(Some(place.parent), record);

        self.file.add_symbol(SymbolKind::Id, number, &id);

        let holds = is_container_type(type_name);

        if let Some(layout) = widget.layout.filter(|_| holds) {
            self.lay_out(number, layout, &id);
        }

        self.added.push((id, type_name));

        let inside = if holds {
            Place {
                parent: number,
                offset: (0, 0),
                moved: false,
            }
        } else {
            Place {
                parent: place.parent,
                offset: (x, y),
                moved: true,
            }
        };

        for child in &widget.children {
            self.add(child, inside);
        }
    }

    /// Adds to what a widget does, keeping what its type does already.
    ///
    /// # Arguments
    ///
    /// * `record` - The object.
    /// * `type_name` - Its type.
    /// * `behavior` - What it does besides.
    /// * `id` - Its ID, for the report.
    fn add_behavior(
        &mut self,
        record: &mut ObjectRecord,
        type_name: &str,
        behavior: Behavior,
        id: &str,
    ) {
        let mut properties = Properties::new();

        for (name, value) in starting_properties(self.registry, type_name, "")
            .map(|(required, _)| required)
            .unwrap_or_default()
        {
            properties.set(name, PropertyValue::Text(value));
        }

        let Ok(widget) = self.registry.create(type_name, &properties) else {
            return;
        };

        record.behavior = u32::from((widget.behavior() | behavior).bits());

        for (flag, what) in [
            (Behavior::DEFAULT_ACTION, "the default button"),
            (Behavior::DISMISSES_DIALOG, "closes its dialog"),
        ] {
            if behavior.contains(flag) {
                self.say(Outcome::Brought, format!("{id}: {what}"));
            }
        }
    }

    /// Gives a widget its place in a layout, or its anchors.
    ///
    /// # Arguments
    ///
    /// * `record` - The object.
    /// * `widget` - The widget.
    /// * `id` - Its ID, for the report.
    fn follow(&mut self, record: &mut ObjectRecord, widget: &ImportedWidget, id: &str) {
        if let Some(slot) = widget.slot {
            let mut child = ChildLayout::default();

            child.stretch = slot.stretch.into();
            child.horizontal = Align::Fill.code();
            child.vertical = Align::Fill.code();
            child.margins = slot.margins;
            record.properties.push(Property::ChildLayout(child));
        }

        if widget.anchors.is_empty() {
            return;
        }

        let edges: Vec<&str> = [
            (Anchors::LEFT, "left"),
            (Anchors::TOP, "top"),
            (Anchors::RIGHT, "right"),
            (Anchors::BOTTOM, "bottom"),
        ]
        .into_iter()
        .filter(|(edge, _)| widget.anchors.contains(*edge))
        .map(|(_, name)| name)
        .collect();

        record.anchors = widget.anchors.bits().into();
        self.say(
            Outcome::Brought,
            format!("{id}: anchored to: {}", edges.join(", ")),
        );
    }

    /// Gives a widget or the form a layout.
    ///
    /// # Arguments
    ///
    /// * `object` - The object.
    /// * `layout` - The layout.
    /// * `id` - Its ID, for the report.
    fn lay_out(&mut self, object: u32, layout: ImportedLayout, id: &str) {
        let name = match layout {
            ImportedLayout::Column => "column",
            ImportedLayout::Row => "row",
        };

        self.file.objects[object as usize]
            .properties
            .push(layout_property(layout));
        self.say(
            Outcome::Brought,
            format!("{id}: a {name} layout arranges what is in it"),
        );
    }

    /// Returns the name of the action a menu item runs.
    ///
    /// # Arguments
    ///
    /// * `menu` - The item.
    ///
    /// # Returns
    ///
    /// The action.
    fn action(menu: &ImportedMenu) -> String {
        let name = if menu.action.is_empty() {
            &menu.name
        } else {
            &menu.action
        };

        identifier(name, "menu")
    }

    /// Builds the items of a menu, and adds the functions of their events.
    ///
    /// # Arguments
    ///
    /// * `menus` - The items.
    /// * `resource` - The menu resource's name, for the report.
    ///
    /// # Returns
    ///
    /// The items.
    fn menu_items(&mut self, menus: &[ImportedMenu], resource: &str) -> Vec<MenuItem> {
        menus
            .iter()
            .map(|menu| self.menu_item(menu, resource))
            .collect()
    }

    /// Builds one item of a menu, and what it opens.
    ///
    /// # Arguments
    ///
    /// * `menu` - The item.
    /// * `resource` - The menu resource's name, for the report.
    ///
    /// # Returns
    ///
    /// The item.
    fn menu_item(&mut self, menu: &ImportedMenu, resource: &str) -> MenuItem {
        let id = identifier(&menu.name, "menu");
        let action = Self::action(menu);

        for property in &menu.properties {
            self.say(
                Outcome::NotSupported,
                format!("{id}: {} = {}", property.name, property.value),
            );
        }

        self.add_events(&menu.events, None, &id);

        if !menu.items.is_empty() {
            for (lost, what) in [(menu.disabled, "disabled"), (menu.checked, "checked")] {
                if lost {
                    self.say(
                        Outcome::NotSupported,
                        format!("{id}: a submenu cannot be {what}"),
                    );
                }
            }

            self.say(
                Outcome::Brought,
                format!("{id}: a submenu of the menu {resource}"),
            );

            return MenuItem::submenu(&menu.label, self.menu_items(&menu.items, resource));
        }

        if menu.separator {
            self.say(
                Outcome::Brought,
                format!("{id}: a separator of the menu {resource}"),
            );
            return MenuItem::Separator;
        }

        let mut item = MenuItem::command(&menu.label, &action).with_enabled(!menu.disabled);

        if !menu.shortcut.is_empty() {
            item = item.with_shortcut(&menu.shortcut);
        }

        if menu.checked {
            item = item.with_check(true);
        }

        self.say(
            Outcome::Brought,
            format!("{id}: a command of the menu {resource}, with the action {action}"),
        );
        item
    }

    /// Adds the form's menus as menu resources: one for its menu bar, and one for each context
    /// menu.
    ///
    /// # Arguments
    ///
    /// * `menus` - The menus.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when a resource cannot be added.
    fn add_menus(&mut self, menus: &[ImportedMenu]) -> Result<(), ImportError> {
        let (context, bar): (Vec<&ImportedMenu>, Vec<&ImportedMenu>) =
            menus.iter().partition(|m| m.context);

        if !bar.is_empty() {
            let base = format!("{}Menu", self.name);
            let resource = unused_name(self.file, ResourceKind::Menus, &base);
            let mut items = Vec::new();

            for menu in bar {
                let item = self.menu_item(menu, &resource);

                // A menu bar shows only menus.
                items.push(if matches!(item, MenuItem::Command { .. }) {
                    self.say(
                        Outcome::Changed,
                        format!(
                            "{}: it opened no menu, so it is now the only item of its own",
                            identifier(&menu.name, "menu")
                        ),
                    );
                    MenuItem::submenu(&menu.label, vec![item])
                } else {
                    item
                });
            }

            self.add_menu(&resource, MenuResource::new(MenuKind::Bar, items))?;
            self.say(
                Outcome::Changed,
                format!(
                    "{}: its menu bar is the menu {resource}, which the program adds to the window",
                    self.name
                ),
            );
        }

        for menu in context {
            let base = identifier(&menu.name, "ContextMenu");
            let resource = unused_name(self.file, ResourceKind::Menus, &base);
            let item = self.menu_item(menu, &resource);
            let items = match item {
                MenuItem::Submenu { items, .. } => items,
                item => vec![item],
            };

            self.add_menu(&resource, MenuResource::new(MenuKind::Context, items))?;
            self.say(
                Outcome::Changed,
                format!(
                    "{}: its hidden menu is the context menu {resource}, which the program opens",
                    self.name
                ),
            );
        }

        Ok(())
    }

    /// Adds a menu resource.
    ///
    /// # Arguments
    ///
    /// * `name` - Its name, which no other menu has.
    /// * `menu` - The menu.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it cannot be added.
    fn add_menu(&mut self, name: &str, menu: MenuResource) -> Result<(), ImportError> {
        self.file
            .resources
            .menus
            .add(name, menu)
            .map(|_| ())
            .map_err(|e| ImportError(e.to_string()))
    }

    /// Settles the names of the functions, so that none is a handler's, is in the file already, or
    /// means something to the generated code, and which of them are called.
    ///
    /// # Arguments
    ///
    /// * `existing` - The functions the handler file has already.
    /// * `handlers` - Every name a handler of the form's widgets can have.
    fn name_functions(&mut self, existing: &HashSet<String>, handlers: &HashMap<String, usize>) {
        let mut used: HashSet<String> = existing.clone();
        let mut numbers: HashMap<String, usize> = HashMap::new();

        used.insert("bind_properties".to_string());

        for function in &mut self.functions {
            let base = function.name.clone();
            let next = numbers.entry(base.clone()).or_insert(2);

            while handlers.contains_key(&function.name)
                || syn::parse_str::<syn::Ident>(&function.name).is_err()
                || !used.insert(function.name.clone())
            {
                function.name = format!("{base}_{next}");
                *next += 1;
            }
        }

        for call in self.handlers.iter().flat_map(|h| &h.calls) {
            self.functions[call.function].called = true;
        }
    }

    /// Takes out the handlers whose name would mean two widgets, or that the form's file already
    /// has, and reports them.
    ///
    /// # Arguments
    ///
    /// * `existing` - The functions the handler file has already.
    ///
    /// # Returns
    ///
    /// Every name a handler of the form's widgets can have, and how many widgets it would mean.
    fn check_handlers(&mut self, existing: &HashSet<String>) -> HashMap<String, usize> {
        let mut names: HashMap<String, usize> = HashMap::new();

        for (id, type_name) in &self.added {
            for event in self.registry.all_events(type_name).unwrap_or_default() {
                let name = format!("on_{}_{}", form_module(id), form_module(event.name));

                *names.entry(name).or_default() += 1;
            }
        }

        for handler in std::mem::take(&mut self.handlers) {
            let why = if names.get(&handler.name).is_some_and(|n| *n > 1) {
                "would be the handler of two widgets"
            } else if existing.contains(&handler.name) {
                "is already in the handler file"
            } else {
                self.handlers.push(handler);
                continue;
            };

            // The shared functions it calls have the code.
            if !handler.calls.is_empty() {
                self.say(
                    Outcome::Changed,
                    format!("{} {why}, so none was added", handler.name),
                );
                continue;
            }

            if handler.always {
                self.say(
                    Outcome::Changed,
                    format!(
                        "{} {why}, so the original code has a function nothing calls",
                        handler.name
                    ),
                );
                self.functions
                    .extend(handler.sources.into_iter().map(|source| Function {
                        name: form_module(&identifier(&source.0, "handler")),
                        indexed: false,
                        called: false,
                        source,
                    }));
                continue;
            }

            self.say(
                Outcome::Changed,
                format!(
                    "{} {why}, so none was added; the original code is a comment in the handler file",
                    handler.name
                ),
            );
            self.kept.extend(
                handler
                    .sources
                    .into_iter()
                    .filter(|(_, code)| !code.is_empty()),
            );
        }

        names
    }
}

/// Adds the forms a reader found to a resource file.
///
/// # Arguments
///
/// * `file` - The resource file; it is not changed.
/// * `registry` - The widget registry.
/// * `table` - The reader's table.
/// * `forms` - The forms.
/// * `code_of` - Returns a form's handler file as it is now, from its ID and name.
///
/// # Returns
///
/// The file with the forms added, their handler code, and the report.
///
/// # Errors
///
/// An [`ImportError`] when there is no form, there are more than [`MAX_FORMS`], one is too large
/// ([`MAX_WIDGETS`], [`MAX_DEPTH`]), or a handler file cannot be read.
pub fn convert(
    file: &FormFile,
    registry: &WidgetRegistry,
    table: &'static Table,
    forms: &[ImportedForm],
    code_of: &CodeOf<'_>,
) -> Result<Imported, ImportError> {
    if forms.is_empty() {
        return Err(ImportError("it holds no form".to_string()));
    }

    if forms.len() > MAX_FORMS {
        return Err(ImportError(format!("it holds more than {MAX_FORMS} forms")));
    }

    let mut count = 0;

    for form in forms {
        count += check_size(form)? + check_menus(form)?;
    }

    if count > MAX_WIDGETS {
        return Err(ImportError(format!(
            "its forms have more than {MAX_WIDGETS} widgets"
        )));
    }

    let mut out = Imported {
        file: file.clone(),
        forms: Vec::new(),
        report: Report::default(),
    };

    for (index, form) in forms.iter().enumerate() {
        let new = add_form(&mut out, registry, table, index, form, code_of)?;

        out.forms.push(new);
    }

    out.file
        .validate()
        .map_err(|e| ImportError(e.to_string()))?;

    Ok(out)
}

/// Adds one form.
///
/// # Arguments
///
/// * `out` - The import so far.
/// * `registry` - The widget registry.
/// * `table` - The reader's table.
/// * `index` - The form's index.
/// * `form` - The form.
/// * `code_of` - Returns a form's handler file as it is now.
///
/// # Returns
///
/// The form added.
///
/// # Errors
///
/// An [`ImportError`] when the form cannot be added or its handler file cannot be read.
fn add_form(
    out: &mut Imported,
    registry: &WidgetRegistry,
    table: &'static Table,
    index: usize,
    form: &ImportedForm,
    code_of: &CodeOf<'_>,
) -> Result<NewForm, ImportError> {
    let base = identifier(&form.name, "Form");
    let name = unused_name(&out.file, ResourceKind::Forms, &base);
    let id = resources::add(&mut out.file, ResourceKind::Forms, &name)
        .map_err(|e| ImportError(e.to_string()))?;
    let root = out
        .file
        .form_by_id(id)
        .map(|entry| entry.root)
        .ok_or_else(|| ImportError(format!("the form {name} was not added")))?;
    let mut builder = Builder {
        file: &mut out.file,
        registry,
        table,
        report: &mut out.report,
        form: index,
        used: HashSet::new(),
        numbers: HashMap::new(),
        defaults: HashMap::new(),
        added: Vec::new(),
        handlers: Vec::new(),
        kept: Vec::new(),
        functions: Vec::new(),
        shared: HashMap::new(),
        pictures: HashMap::new(),
        name: name.clone(),
    };

    builder.say(Outcome::Brought, format!("{name}: the form"));

    if name != form.name {
        builder.say(
            Outcome::Changed,
            if form.name.is_empty() {
                format!("{name}: the form had no name")
            } else {
                format!(
                    "{name}: the form was named {}",
                    ImportedValue::Text(form.name.clone())
                )
            },
        );
    }

    // The form's own size: what it does not give stays as a new form has it.
    let sizes = [form.width, form.height];
    let record = &mut builder.file.objects[root as usize];
    let mut fitted = [record.width, record.height];

    for (fitted, given) in fitted.iter_mut().zip(sizes) {
        if given > 0 {
            *fitted = given.min(MAX_SIZE) as u32;
        }
    }

    [record.width, record.height] = fitted;

    if fitted.map(i64::from) != sizes {
        builder.say(
            Outcome::Changed,
            format!(
                "{name}: its size of {} by {} is now {} by {}",
                sizes[0], sizes[1], fitted[0], fitted[1]
            ),
        );
    }

    let mut record = builder.file.objects[root as usize].clone();
    let set = builder.set_properties(&mut record, &form.properties, [table.form, &[]], &name);

    builder.file.objects[root as usize] = record;

    if !set.is_empty() {
        builder.say(
            Outcome::Brought,
            format!("{name}: the form's {}", set.join(", ")),
        );
    }

    builder.add_events(&form.events, None, &name);

    for change in &form.changes {
        builder.say(Outcome::Changed, format!("{name}: {change}"));
    }

    for note in &form.notes {
        builder.say(Outcome::NotSupported, format!("{name}: {note}"));
    }

    if let Some(layout) = form.layout {
        builder.lay_out(root, layout, &name);
    }

    for widget in &form.widgets {
        builder.add(
            widget,
            Place {
                parent: root,
                offset: (0, 0),
                moved: false,
            },
        );
    }

    builder.add_menus(&form.menus)?;
    builder.add_resources(&form.resources)?;

    if !form.code.is_empty() {
        builder
            .kept
            .push((format!("the rest of {name}"), form.code.clone()));
    }

    let code =
        if builder.handlers.is_empty() && builder.functions.is_empty() && builder.kept.is_empty() {
            None
        } else {
            let source = code_of(id, &name).map_err(ImportError)?;
            let functions = super::code::functions(&source).ok_or_else(|| {
                ImportError(format!(
                    "fix the syntax errors in {}.rs, then import again",
                    form_module(&name)
                ))
            })?;

            let names = builder.check_handlers(&functions);

            builder.name_functions(&functions, &names);
            Some(handler_text(
                &source,
                &builder.handlers,
                &builder.functions,
                &builder.kept,
            ))
        };

    Ok(NewForm { name, id, code })
}
