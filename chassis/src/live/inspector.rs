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

//! # The live inspector's values and events
//!
//! What the inspector drawer shows for a widget selected in the [Live tab](super::pane): its
//! values in the running application, brought up to date as they change, and its events as they
//! happen.
//!
//! A value changed here is changed in the running application only, so its row is marked with
//! [`MARK`] and is bold; **Delete** on the row takes the change back.  **Apply to form** copies
//! the marked values into the form file ([`apply`]).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::OnceLock;

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::error::{Error, Result};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::properties::{Property, core_properties};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::log_view::{LogLevel, LogView};
use pushrod_extra_widgets::property_grid::{
    GridProperty, PropertyEditor, PropertyGrid, PropertyGridCallbacks, PropertySource, editor_for,
};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use super::client::Request;
use super::protocol::Target;
use super::{LOG_LINES, apply};
use crate::app::ChassisState;
use crate::designer::selection::{INSPECTOR_INK, INSPECTOR_NAME_SIZE, INSPECTOR_TEXT_SIZE};
use crate::inspector::editors::{self, BEHAVIOR_PROPERTY, ResourceNames};
use crate::inspector::grid::{NAME, category_of, rank};
use crate::inspector::{DETAILS_H, NAME_H};
use crate::workspace::{
    CAPTION_COLOR, CAPTION_H, CAPTION_INSET, CAPTION_SIZE, INSPECTOR_W, PANE_COLOR,
};

/// What marks a value that was changed in the running application only.
pub const MARK: &str = "• ";

/// The line under the details while no value is marked.
const UNCHANGED: &str = "Changes go to the running application";

/// The line under the details while one is.
const CHANGED: &str = "• live: only in the running application";

/// The height of the **Apply to form** button and the filter, in pixels.
const CONTROL_H: u32 = 24;

/// The width of the **Apply to form** button, in pixels.
const APPLY_W: u32 = 120;

/// The space between the live inspector's parts, in pixels.
const GAP: u32 = 6;

/// The width of the `EVENTS` caption, in pixels.
const EVENTS_W: u32 = 60;

/// The share of the height the values get, in tenths; the log gets the rest.
const GRID_SHARE: u32 = 6;

/// The selected widget's values.
#[derive(Debug, Default)]
struct Values {
    /// The widget; `None` shows nothing.
    target: Option<Target>,
    /// Its type's name, which heads its own properties.
    type_name: String,
    /// Its properties, as the application last reported them or the person changed them.
    properties: Vec<Property>,
    /// The font families a font can be chosen from.
    fonts: Vec<String>,
    /// Every widget's changed rows, with the value each had before.
    edits: BTreeMap<Target, BTreeMap<String, PropertyValue>>,
    /// How many changes of each property the application has not answered yet.  Until it has, a
    /// report may be from before the change.
    asked: BTreeMap<String, usize>,
    /// Rows whose last change the application refused: the mark goes if the next report has the
    /// value from before.
    refused: BTreeSet<String>,
}

impl Values {
    /// Lists the rows by the properties' own names, in the grid's order.
    fn rows(&self) -> Vec<GridProperty> {
        let mut rows = Vec::new();

        for property in &self.properties {
            let name = property.name.as_str();

            if name == BEHAVIOR_PROPERTY
                && let Some(bits) = editors::bits_of(&property.value)
            {
                rows.extend(editors::flag_rows(bits, None));
                continue;
            }

            let category = category_of(property, is_core(name), &self.type_name);

            rows.push(
                GridProperty::new(category, name, property.value.clone())
                    .editor(editor_of(property, &self.fonts))
                    // The name is how the form file and the application agree on the widget.
                    .read_only(name == NAME),
            );
        }

        rows.sort_by_key(|row| rank(&row.category));
        rows
    }

    /// Returns the selected widget's changed rows, with the value each had before.
    fn edited(&self) -> Option<&BTreeMap<String, PropertyValue>> {
        self.edits.get(&self.target?)
    }

    /// Returns the property a row is part of, and its value now, as the application takes them.
    fn wire(&self, row: &str) -> Option<(String, PropertyValue)> {
        let name = match editors::flag_of(row) {
            Some(_) => BEHAVIOR_PROPERTY,
            None => row,
        };

        self.properties
            .iter()
            .find(|property| property.name == name)
            .map(|property| (name.to_string(), property.value.clone()))
    }

    /// Changes a row, and remembers the value it had before the first change.
    fn set(&mut self, row: &str, value: &PropertyValue) -> Result<()> {
        let target = self.target.ok_or(Error::UnknownWidget { id: 0 })?;
        let before = self
            .rows()
            .into_iter()
            .find(|known| known.name == row && !known.read_only)
            .ok_or_else(|| Error::property(row, "can't be changed"))?
            .value;
        let (name, now) = self
            .wire(row)
            .ok_or_else(|| Error::property(row, "no such property"))?;
        let next = match (editors::flag_of(row), value) {
            (Some(flag), PropertyValue::Bool(on)) => {
                let bits = editors::bits_of(&now).unwrap_or_default();

                PropertyValue::Int(i64::from(editors::with_flag(bits, flag, *on)))
            }
            _ => value.clone(),
        };

        for property in &mut self.properties {
            if property.name == name {
                property.value = next.clone();
            }
        }

        let edits = self.edits.entry(target).or_default();

        if edits.entry(row.to_string()).or_insert(before) == value {
            edits.remove(row);
        }

        if edits.is_empty() {
            self.edits.remove(&target);
        }

        Ok(())
    }
}

/// Returns whether every widget has a property.
fn is_core(name: &str) -> bool {
    static CORE: OnceLock<Vec<String>> = OnceLock::new();

    CORE.get_or_init(|| {
        core_properties(&Panel::new())
            .into_iter()
            .map(|property| property.name)
            .collect()
    })
    .iter()
    .any(|core| core == name)
}

/// Chooses a property's editor: the designer's own for the position, size, state, cursor, and
/// font, and the property grid's for the rest, as the running application has no string or image
/// references to choose from.
fn editor_of(property: &Property, fonts: &[String]) -> PropertyEditor {
    match property.name.as_str() {
        "x" | "y" | "width" | "height" | "state" | "cursor" | "font" => {
            editors::editor_of(property, &ResourceNames::default(), fonts)
        }
        _ => editor_for(property),
    }
}

/// The selected widget's values, shared by the application's state and the grid that lists and
/// edits them.
#[derive(Debug, Clone, Default)]
pub struct LiveValues {
    /// The values.
    shared: Rc<RefCell<Values>>,
}

impl LiveValues {
    /// Forgets everything but the font families: the application has ended.
    pub(super) fn clear(&self) {
        let mut values = self.shared.borrow_mut();

        *values = Values {
            fonts: std::mem::take(&mut values.fonts),
            ..Values::default()
        };
    }

    /// Follows another widget.  Its values are empty until the application reports them.
    ///
    /// # Arguments
    ///
    /// * `target` - The widget; `None` for none.
    /// * `type_name` - Its type's name, without the path.
    pub(super) fn select(&self, target: Option<Target>, type_name: String) {
        let mut values = self.shared.borrow_mut();

        values.target = target;
        values.type_name = type_name;
        values.properties.clear();
        values.asked.clear();
        values.refused.clear();
    }

    /// Takes the values the application reports.
    ///
    /// # Arguments
    ///
    /// * `properties` - The selected widget's properties.
    pub(super) fn receive(&self, properties: &[Property]) {
        let mut values = self.shared.borrow_mut();

        let mut properties = properties.to_vec();

        // What was typed since stays, or Apply to form could copy the value from before.
        for property in &mut properties {
            if values.asked.contains_key(&property.name)
                && let Some((_, typed)) = values.wire(&property.name)
            {
                property.value = typed;
            }
        }

        values.properties = properties;

        for name in std::mem::take(&mut values.refused) {
            let now = values
                .rows()
                .into_iter()
                .find(|row| row.name == name)
                .map(|row| row.value);

            if let Some(target) = values.target
                && let Some(edits) = values.edits.get_mut(&target)
                && edits.get(&name) == now.as_ref()
            {
                edits.remove(&name);
            }
        }

        values.edits.retain(|_, edits| !edits.is_empty());
    }

    /// Notes that the application answered a change of a widget's property.
    ///
    /// # Arguments
    ///
    /// * `target` - The widget.
    /// * `name` - The property.
    /// * `refused` - `true` when the application did not change it.
    pub(super) fn answered(&self, target: Target, name: &str, refused: bool) {
        let mut values = self.shared.borrow_mut();

        if values.target != Some(target) {
            return;
        }

        match values.asked.get_mut(name) {
            Some(left) if *left > 1 => *left -= 1,
            _ => {
                values.asked.remove(name);
            }
        }

        if refused {
            let rows: Vec<String> = values
                .edited()
                .into_iter()
                .flat_map(BTreeMap::keys)
                .filter(|row| {
                    *row == name || (name == BEHAVIOR_PROPERTY && editors::flag_of(row).is_some())
                })
                .cloned()
                .collect();

            values.refused.extend(rows);
        }
    }

    /// Forgets the changes made to the widgets that are gone.
    ///
    /// # Arguments
    ///
    /// * `exists` - Returns whether the application still has a widget.
    pub(super) fn keep(&self, exists: impl Fn(Target) -> bool) {
        self.shared
            .borrow_mut()
            .edits
            .retain(|&target, _| exists(target));
    }

    /// Returns the values changed in the running application only.
    ///
    /// # Returns
    ///
    /// Each changed property of the selected widget by name, with its value now.
    pub fn edits(&self) -> Vec<(String, PropertyValue)> {
        let values = self.shared.borrow();
        let Some(edited) = values.edited() else {
            return Vec::new();
        };

        values
            .rows()
            .into_iter()
            .filter(|row| edited.contains_key(&row.name))
            .map(|row| (row.name, row.value))
            .collect()
    }

    /// Takes the mark off values that are now in the form file.
    ///
    /// # Arguments
    ///
    /// * `names` - The rows, by their properties' names.
    pub(super) fn applied(&self, names: &[String]) {
        let mut values = self.shared.borrow_mut();

        if let Some(target) = values.target
            && let Some(edits) = values.edits.get_mut(&target)
        {
            edits.retain(|name, _| !names.contains(name));
        }

        values.edits.retain(|_, edits| !edits.is_empty());
    }

    /// Returns what a changed row asks of the application, whose answer is awaited from now on.
    fn request(&self, row: &str) -> Option<Request> {
        let mut values = self.shared.borrow_mut();
        let (name, value) = values.wire(row)?;
        let target = values.target?;

        *values.asked.entry(name.clone()).or_default() += 1;

        Some(Request::Set {
            target,
            name,
            value,
        })
    }
}

/// Returns a row's property, without the mark.
fn plain(row: &str) -> &str {
    row.strip_prefix(MARK).unwrap_or(row)
}

impl PropertySource for LiveValues {
    /// Lists the selected widget's values, the changed ones marked with [`MARK`] and with the
    /// value they had before as their default.
    ///
    /// # Arguments
    ///
    /// * `_cache` - Chassis's own widgets, which have nothing to do with it.
    ///
    /// # Returns
    ///
    /// The rows, by header.
    fn properties(&self, _cache: &WidgetCache) -> Vec<GridProperty> {
        let values = self.shared.borrow();
        let mut rows = values.rows();

        for row in &mut rows {
            if let Some(before) = values.edited().and_then(|edits| edits.get(&row.name)) {
                row.name.insert_str(0, MARK);
                row.default = Some(before.clone());
            }
        }

        rows
    }

    /// Changes a value here; the application is asked to when the grid reports the change.
    ///
    /// # Arguments
    ///
    /// * `_cache` - Chassis's own widgets.
    /// * `name` - The row.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `Ok(())` once changed.
    ///
    /// # Errors
    ///
    /// [`Error::Property`] for a row that can't be changed.
    fn set_property(
        &mut self,
        _cache: &mut WidgetCache,
        name: &str,
        value: &PropertyValue,
    ) -> Result<()> {
        self.shared.borrow_mut().set(plain(name), value)
    }
}

/// The IDs of the live inspector's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveInspectorIds {
    /// The panel that holds the rest, over the inspector's own widgets.
    pub root: WidgetId,
    /// The widget's name, such as `OkButton (live)`.
    pub name: WidgetId,
    /// Its type, ID, and window.
    pub details: WidgetId,
    /// Whether values are changed in the running application only.
    pub note: WidgetId,
    /// Its values.
    pub grid: WidgetId,
    /// The **Apply to form** button.
    pub apply: WidgetId,
    /// What the shown events contain.
    pub filter: WidgetId,
    /// Its events.
    pub log: WidgetId,
}

/// The live inspector's layout, top to bottom: the three lines, the values, the button, the
/// caption and the filter in a row, and the log.
#[derive(Debug)]
struct LiveLayout;

impl Layout for LiveLayout {
    /// Measures the panel: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The panel's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places the panel's children.
    ///
    /// # Arguments
    ///
    /// * `children` - The name, the details, the note, the grid, the button, the caption, the
    ///   filter, and the log.
    /// * `bounds` - The panel's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let (inset, top) = CAPTION_INSET;
        let inner = bounds.w.saturating_sub(2 * inset as u32);
        let fixed = top as u32 + NAME_H + 2 * DETAILS_H + 2 * CONTROL_H + 4 * GAP;
        let left = bounds.h.saturating_sub(fixed);
        let grid = left * GRID_SHARE / 10;
        let mut y = bounds.y + top;
        let mut row = |x: i32, width: u32, height: u32, gap: u32| {
            let rect = Rect::new(bounds.x + x, y, width, height);

            y += (height + gap) as i32;
            rect
        };
        let name = row(inset, inner, NAME_H, 0);
        let details = row(inset, inner, DETAILS_H, 0);
        let note = row(inset, inner, DETAILS_H, GAP);
        let values = row(0, bounds.w, grid, GAP);
        let apply = row(inset, APPLY_W.min(inner), CONTROL_H, GAP);
        let events = row(inset, inner, CONTROL_H, GAP);
        let log = row(0, bounds.w, left - grid, 0);
        let caption_y = events.y + (CONTROL_H - CAPTION_H.min(CONTROL_H)) as i32 / 2;
        let caption = Rect::new(events.x, caption_y, EVENTS_W, CAPTION_H);
        let filter = Rect::new(
            events.x + EVENTS_W as i32,
            events.y,
            inner.saturating_sub(EVENTS_W),
            CONTROL_H,
        );

        [name, details, note, values, apply, caption, filter, log]
            .into_iter()
            .cycle()
            .take(children.len())
            .collect()
    }
}

/// Adds the live inspector to the inspector's pane, hidden until a widget is selected in the Live
/// tab.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The inspector's pane.
///
/// # Returns
///
/// Its widgets.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> LiveInspectorIds {
    let mut root = Panel::new().size(INSPECTOR_W, INSPECTOR_W);

    root.set_color(PANE_COLOR);
    root.set_layout(Box::new(LiveLayout));
    root.set_hidden(true);

    let root = engine.add_child_widget(pane, root);
    let mut line = |text: &str, points: u16, color| {
        let mut line = Text::new(text)
            .font(Font::default().with_size(points))
            .font_color(color);

        line.set_color(PANE_COLOR);
        engine.add_child_widget(root, line)
    };
    let name = line("", INSPECTOR_NAME_SIZE, INSPECTOR_INK);
    let details = line("", INSPECTOR_TEXT_SIZE, CAPTION_COLOR);
    let note = line(UNCHANGED, CAPTION_SIZE, CAPTION_COLOR);
    // The grid gets the shared values once the state has them: see `reset`.
    let grid = engine.add_child_widget(root, PropertyGrid::new(LiveValues::default()));
    let mut button = Button::new("Apply to form");

    button.set_enabled(false);

    let apply = engine.add_child_widget(root, button);
    let mut caption = Text::new("EVENTS")
        .font(Font::default().with_size(CAPTION_SIZE))
        .font_color(CAPTION_COLOR);

    caption.set_color(PANE_COLOR);
    engine.add_child_widget(root, caption);

    let filter = engine.add_child_widget(root, TextField::new().placeholder("Filter"));
    let log = engine.add_child_widget(root, LogView::new(LOG_LINES));

    LiveInspectorIds {
        root,
        name,
        details,
        note,
        grid,
        apply,
        filter,
        log,
    }
}

/// Makes the grid show the newly selected widget, dropping an edit in progress on the old one.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub(super) fn reset(cache: &mut WidgetCache, state: &ChassisState) {
    if let Some(grid) = cache.get_as_mut::<PropertyGrid>(state.ids.inspector.live.grid) {
        grid.set_source(state.live.values.clone());
    }
}

/// Lists the values again, without interrupting an edit in progress.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub(super) fn refresh(cache: &mut WidgetCache, state: &ChassisState) {
    if let Some(grid) = cache.get_as_mut::<PropertyGrid>(state.ids.inspector.live.grid) {
        grid.refresh();
    }

    show(cache, state);
}

/// Brings the lines and the button up to date.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub(super) fn show(cache: &mut WidgetCache, state: &ChassisState) {
    let ids = state.ids.inspector.live;
    let live = &state.live;
    let Some((target, node)) = live
        .selected()
        .and_then(|target| Some((target, live.node(target)?)))
    else {
        return;
    };
    let edited = !live.values.edits().is_empty();
    let name = node.name.as_ref().unwrap_or(&node.type_name);
    let lines = [
        (ids.name, format!("{name} (live)")),
        (
            ids.details,
            format!(
                "{} · ID {} · window {}",
                node.type_name, target.widget, target.window
            ),
        ),
        (
            ids.note,
            if edited { CHANGED } else { UNCHANGED }.to_string(),
        ),
    ];

    for (id, line) in lines {
        if let Some(text) = cache.get_as_mut::<Text>(id)
            && text.get_text() != line
        {
            text.set_text(line);
        }
    }

    let enabled = edited && apply::object_of(state).is_some();

    if let Some(button) = cache.get_mut(ids.apply)
        && button.is_enabled() != enabled
    {
        button.set_enabled(enabled);
    }
}

/// Adds events to the log view.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The live inspector's widgets.
/// * `events` - The events, which pass the filter.
pub(super) fn append<'a>(
    cache: &mut WidgetCache,
    ids: &LiveInspectorIds,
    events: impl Iterator<Item = &'a String>,
) {
    if let Some(log) = cache.get_as_mut::<LogView>(ids.log) {
        for event in events {
            log.append(event, LogLevel::Plain);
        }
    }
}

/// Shows the log again from its start, after the selection or the filter changed.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub(super) fn show_log(cache: &mut WidgetCache, state: &ChassisState) {
    if let Some(log) = cache.get_as_mut::<LogView>(state.ids.inspector.live.log) {
        log.clear();

        for event in state.live.shown_events() {
            log.append(event, LogLevel::Plain);
        }
    }
}

/// Makes a changed value go to the application, the button apply the changes to the form, and the
/// filter filter.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The live inspector's widgets.
pub(super) fn connect(engine: &mut Engine<ChassisState>, ids: &LiveInspectorIds) {
    engine.on_property_change(ids.grid, |state: &mut ChassisState, ui, _, change| {
        if let Some(request) = state.live.values.request(plain(&change.name)) {
            state.live.ask(request);
        }

        refresh(ui.widgets(), state);
    });
    engine.on_click(ids.apply, |state: &mut ChassisState, ui| {
        apply::apply(state, ui);
    });
    let filter = ids.filter;

    engine.on_text_change(filter, move |state: &mut ChassisState, ui| {
        state.live.filter = ui
            .widgets()
            .get_as::<TextField>(filter)
            .map(TextField::text)
            .unwrap_or_default();
        show_log(ui.widgets(), state);
    });
}

/// Gives the live values the font families a font can be chosen from.
///
/// # Arguments
///
/// * `values` - The live values.
/// * `families` - The families, such as the engine's `fonts().families()`.
pub(crate) fn set_fonts(values: &LiveValues, families: Vec<String>) {
    values.shared.borrow_mut().fonts = families;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The widget the tests change.
    const TARGET: Target = Target {
        window: 1,
        widget: 4,
    };

    /// Values with a button selected.
    fn values() -> LiveValues {
        let values = LiveValues::default();

        values.select(Some(TARGET), "Button".into());
        values.receive(&reported("Save"));
        values
    }

    /// What the application reports of the button.
    fn reported(text: &str) -> Vec<Property> {
        vec![
            Property::text("name", "OkButton"),
            Property::text("text", text),
            Property::int("behavior", 0),
        ]
    }

    /// Changes a row as the grid does.
    fn set(values: &LiveValues, row: &str, value: PropertyValue) -> Result<()> {
        values.shared.borrow_mut().set(row, &value)
    }

    #[test]
    fn an_edit_is_marked_until_its_first_value_is_back() {
        let values = values();

        set(&values, "text", PropertyValue::Text("Send".into())).unwrap();
        set(&values, "text", PropertyValue::Text("Go".into())).unwrap();
        assert_eq!(
            values.edits(),
            [("text".to_string(), PropertyValue::Text("Go".into()))]
        );

        set(&values, "text", PropertyValue::Text("Save".into())).unwrap();
        assert!(values.edits().is_empty());
    }

    #[test]
    fn a_flag_is_sent_as_all_the_flags() {
        let values = values();
        let (flag, bits) = editors::FLAGS[0];

        set(&values, flag, PropertyValue::Bool(true)).unwrap();

        let Some(Request::Set { name, value, .. }) = values.request(flag) else {
            panic!("no request");
        };

        assert_eq!(name, "behavior");
        assert_eq!(value, PropertyValue::Int(i64::from(bits.bits())));
    }

    #[test]
    fn a_refused_edit_loses_its_mark_once_the_old_value_is_reported() {
        let values = values();

        set(&values, "text", PropertyValue::Text("Send".into())).unwrap();
        values.answered(TARGET, "text", true);
        assert_eq!(values.edits().len(), 1);
        values.receive(&reported("Save"));
        assert!(values.edits().is_empty());
    }

    #[test]
    fn a_report_from_before_a_change_does_not_undo_it() {
        let values = values();
        let typed = [("text".to_string(), PropertyValue::Text("Send".into()))];

        set(&values, "text", typed[0].1.clone()).unwrap();
        values.request("text").unwrap();
        values.receive(&reported("Save"));
        assert_eq!(values.edits(), typed);

        values.answered(TARGET, "text", false);
        values.receive(&reported("SEND"));
        assert_eq!(
            values.edits()[0].1,
            PropertyValue::Text("SEND".into()),
            "what the application made of it"
        );
    }

    #[test]
    fn an_edit_stays_with_its_widget_while_the_widget_exists() {
        let values = values();

        set(&values, "text", PropertyValue::Text("Send".into())).unwrap();
        values.select(None, String::new());
        assert!(values.edits().is_empty());
        values.select(Some(TARGET), "Button".into());
        values.receive(&reported("Send"));
        assert_eq!(values.edits().len(), 1);
        values.keep(|_| false);
        assert!(values.edits().is_empty());
    }

    #[test]
    fn the_name_can_not_be_changed() {
        assert!(set(&values(), "name", PropertyValue::Text("X".into())).is_err());
        assert!(set(&values(), "nonsense", PropertyValue::Int(1)).is_err());
    }
}
