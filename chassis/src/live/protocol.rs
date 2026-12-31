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

//! # What the devtools agent says
//!
//! Reads the agent's JSON (see Pushrod's `pushrod::devtools`) into plain values: the widget trees
//! of the running application ([`LiveWindow`]) and a widget's properties, and writes a property's
//! value back as JSON.

use pushrod::color::Color;
use pushrod::properties::Property;
use pushrod::registry::PropertyValue;
use pushrod::widget::WidgetId;
use serde_json::{Value, json};

/// A widget of the running application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Target {
    /// The window it is in, as the agent numbers them.
    pub window: u64,
    /// Its ID in that window.
    pub widget: WidgetId,
}

impl Target {
    /// Returns the item of the live tree that shows the widget.
    ///
    /// # Returns
    ///
    /// A number that holds the window and the widget; [`Target::of_item`] reads it back.
    pub fn item(self) -> u64 {
        (self.window << 32) | u64::from(self.widget)
    }

    /// Returns the widget an item of the live tree shows.
    ///
    /// # Arguments
    ///
    /// * `item` - The item, from [`Target::item`].
    ///
    /// # Returns
    ///
    /// The widget.
    pub fn of_item(item: u64) -> Self {
        Self {
            window: item >> 32,
            widget: (item & u64::from(u32::MAX)) as WidgetId,
        }
    }
}

/// One widget of a [`LiveWindow`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveNode {
    /// Its ID.
    pub id: WidgetId,
    /// The widget it is in; `None` for the window's root.
    pub parent: Option<WidgetId>,
    /// The widgets in it, in order.
    pub children: Vec<WidgetId>,
    /// Its type's name without the path, such as `Button`.
    pub type_name: String,
    /// Its name, which a form gives it from the resource file, such as `OkButton`.
    pub name: Option<String>,
}

impl LiveNode {
    /// Returns the widget's row in the live tree.
    ///
    /// # Returns
    ///
    /// `OkButton (Button)`, or `Button` for a widget without a name.
    pub fn label(&self) -> String {
        match &self.name {
            Some(name) => format!("{name} ({})", self.type_name),
            None => self.type_name.clone(),
        }
    }
}

/// The widget tree of one window of the running application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveWindow {
    /// The window, as the agent numbers them.
    pub id: u64,
    /// Its widgets.
    pub nodes: Vec<LiveNode>,
}

impl LiveWindow {
    /// Reads the result of the agent's `tree` method.
    ///
    /// # Arguments
    ///
    /// * `result` - The result.
    ///
    /// # Returns
    ///
    /// The tree; `None` if it is not one.
    pub fn read(result: &Value) -> Option<Self> {
        let nodes = result["widgets"].as_array()?.iter().filter_map(read_node);

        Some(Self {
            id: result["window"].as_u64()?,
            nodes: nodes.collect(),
        })
    }

    /// Finds a widget.
    ///
    /// # Arguments
    ///
    /// * `id` - Its ID.
    ///
    /// # Returns
    ///
    /// The widget; `None` if the window has none with the ID.
    pub fn node(&self, id: WidgetId) -> Option<&LiveNode> {
        self.nodes.iter().find(|node| node.id == id)
    }
}

/// One frame of the agent's `stats` method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Its number in its window, counted from 1.
    pub number: u64,
    /// How long ago it was drawn, in milliseconds.
    pub age_ms: u64,
    /// How long it took to paint and present, in microseconds.
    pub time_us: u64,
    /// The widgets it painted because they asked to be.
    pub invalidated: Vec<WidgetId>,
    /// How many widgets it painted.
    pub repainted: u64,
}

/// What the agent's `stats` method says about one window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowStats {
    /// The window, as the agent numbers them.
    pub window: u64,
    /// How many textures it holds.
    pub textures: u64,
    /// The bytes they use.
    pub texture_bytes: u64,
    /// The most bytes it keeps; `None` for no limit.
    pub texture_budget: Option<u64>,
    /// The frames drawn since the ones asked about; `None` from a Pushrod that lists none.
    pub frames: Option<Vec<Frame>>,
}

impl WindowStats {
    /// Reads the result of the agent's `stats` method.
    ///
    /// # Arguments
    ///
    /// * `result` - The result.
    ///
    /// # Returns
    ///
    /// The statistics; `None` if it is not them.
    pub fn read(result: &Value) -> Option<Self> {
        let frames = result["recent"]
            .as_array()
            .map(|frames| frames.iter().filter_map(read_frame).collect());

        Some(Self {
            window: result["window"].as_u64()?,
            textures: result["texture_count"].as_u64()?,
            texture_bytes: result["texture_bytes"].as_u64()?,
            texture_budget: result["texture_budget"].as_u64(),
            frames,
        })
    }
}

/// Reads one frame of a `stats` result.
fn read_frame(value: &Value) -> Option<Frame> {
    Some(Frame {
        number: value["frame"].as_u64()?,
        age_ms: value["age_ms"].as_u64()?,
        time_us: value["time_us"].as_u64()?,
        invalidated: value["invalidated"]
            .as_array()?
            .iter()
            .filter_map(read_id)
            .collect(),
        repainted: value["repainted"].as_u64()?,
    })
}

/// Reads a widget's ID.
///
/// # Arguments
///
/// * `value` - The JSON number.
///
/// # Returns
///
/// The ID; `None` for anything else.
pub fn read_id(value: &Value) -> Option<WidgetId> {
    value.as_u64().and_then(|id| WidgetId::try_from(id).ok())
}

/// Reads one widget of a `tree` result.
fn read_node(value: &Value) -> Option<LiveNode> {
    Some(LiveNode {
        id: read_id(&value["id"])?,
        parent: read_id(&value["parent"]),
        children: value["children"]
            .as_array()?
            .iter()
            .filter_map(read_id)
            .collect(),
        type_name: short_type(value["type"].as_str()?),
        name: value["name"].as_str().map(str::to_string),
    })
}

/// Returns a Rust type's name without its path.
///
/// # Arguments
///
/// * `path` - The type, such as `pushrod_widgets::button::Button`.
///
/// # Returns
///
/// The name, such as `Button`; a generic type keeps its arguments as they are.
pub fn short_type(path: &str) -> String {
    let base = path.find('<').unwrap_or(path.len());
    let start = path[..base].rfind("::").map_or(0, |at| at + 2);

    path[start..].to_string()
}

/// Reads the result of the agent's `get_properties` method.
///
/// # Arguments
///
/// * `result` - The result.
///
/// # Returns
///
/// The properties, in the widget's order.  One whose value can't be read, such as a number that
/// is not finite, is left out.
pub fn read_properties(result: &Value) -> Vec<Property> {
    result["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let value = read_value(entry["kind"].as_str()?, &entry["value"])?;

            Some(Property::new(entry["name"].as_str()?, value))
        })
        .collect()
}

/// Reads a property's value.
fn read_value(kind: &str, value: &Value) -> Option<PropertyValue> {
    let channel = |name: &str| value[name].as_u64().and_then(|n| u8::try_from(n).ok());

    match kind {
        "bool" => value.as_bool().map(PropertyValue::Bool),
        "int" => value.as_i64().map(PropertyValue::Int),
        "float" => value.as_f64().map(PropertyValue::Float),
        "text" => value
            .as_str()
            .map(|text| PropertyValue::Text(text.to_string())),
        "color" => Some(PropertyValue::Color(Color::RGBA(
            channel("r")?,
            channel("g")?,
            channel("b")?,
            channel("a")?,
        ))),
        _ => None,
    }
}

/// Writes a property's value as the agent's `set_property` method takes it.
///
/// # Arguments
///
/// * `value` - The value.
///
/// # Returns
///
/// The JSON value.
pub fn write_value(value: &PropertyValue) -> Value {
    match value {
        PropertyValue::Bool(on) => json!(on),
        PropertyValue::Int(number) => json!(number),
        PropertyValue::Float(number) => json!(number),
        PropertyValue::Text(text) => json!(text),
        PropertyValue::Color(c) => json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a }),
        // A kind of value this version does not know; the agent refuses it.
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_item_names_its_window_and_widget() {
        let target = Target {
            window: 3,
            widget: u32::MAX,
        };

        assert_eq!(Target::of_item(target.item()), target);
    }

    #[test]
    fn types_lose_their_path_but_keep_their_arguments() {
        assert_eq!(short_type("pushrod_widgets::button::Button"), "Button");
        assert_eq!(short_type("Button"), "Button");
        assert_eq!(short_type("app::Chart<app::Row>"), "Chart<app::Row>");
    }

    #[test]
    fn a_tree_is_read_with_names_and_children() {
        let window = LiveWindow::read(&json!({ "window": 1, "focused": null, "widgets": [
            { "id": 0, "parent": null, "children": [4], "type": "a::RootWidget", "name": null },
            { "id": 4, "parent": 0, "children": [], "type": "a::Button", "name": "OkButton" },
        ]}))
        .unwrap();

        assert_eq!(window.nodes[0].label(), "RootWidget");
        assert_eq!(window.nodes[0].children, [4]);
        assert_eq!(window.node(4).unwrap().label(), "OkButton (Button)");
        assert_eq!(window.node(4).unwrap().parent, Some(0));
        assert_eq!(window.node(9), None);
        assert_eq!(LiveWindow::read(&json!({ "widgets": 1 })), None);
    }

    #[test]
    fn statistics_are_read_with_or_without_their_frames() {
        let mut result = json!({
            "window": 1, "texture_count": 2, "texture_bytes": 800, "texture_budget": null,
        });

        assert_eq!(WindowStats::read(&result).unwrap().frames, None);

        result["recent"] = json!([
            { "frame": 4, "age_ms": 5, "time_us": 90, "invalidated": [7], "repainted": 3 },
            { "frame": "five" },
        ]);

        let stats = WindowStats::read(&result).unwrap();
        let frames = stats.frames.unwrap();

        assert_eq!(stats.texture_budget, None);
        assert_eq!(frames.len(), 1);
        assert_eq!(
            (frames[0].number, &frames[0].invalidated[..]),
            (4, &[7][..])
        );
        assert_eq!(WindowStats::read(&json!({})), None);
    }

    #[test]
    fn values_survive_the_trip_through_json() {
        let values = [
            ("bool", PropertyValue::Bool(true)),
            ("int", PropertyValue::Int(-4)),
            ("float", PropertyValue::Float(2.0)),
            ("text", PropertyValue::Text("Save".into())),
            ("color", PropertyValue::Color(Color::RGBA(1, 2, 3, 4))),
        ];

        for (kind, value) in values {
            assert_eq!(read_value(kind, &write_value(&value)), Some(value));
        }
    }

    #[test]
    fn a_value_that_cannot_be_read_is_left_out() {
        let properties = read_properties(&json!({ "widget": 1, "properties": [
            { "name": "ratio", "kind": "float", "value": null },
            { "name": "size", "kind": "float", "value": 3 },
            { "name": "shape", "kind": "polygon", "value": 3 },
        ]}));

        assert_eq!(properties, [Property::float("size", 3.0)]);
        assert!(read_properties(&json!({})).is_empty());
    }
}
