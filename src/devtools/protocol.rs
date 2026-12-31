// Devtools Protocol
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

//! The text of the devtools messages: one JSON object per line.  Reads a request, writes a
//! reply or an event, and turns property values to and from JSON.  Nothing here touches a
//! `Widget`, so the socket threads may use all of it.

use crate::color::Color;
use crate::event::Event;
use crate::properties::PropertyKind;
use crate::registry::PropertyValue;
use crate::widget::WidgetId;
use serde_json::{Map, Value, json};

/// The version of the protocol this agent speaks.  It changes when a message changes in a way an
/// older client could not read.
pub(super) const PROTOCOL_VERSION: u64 = 1;

/// The longest request line the agent reads, in bytes.
pub(super) const MAX_LINE: usize = 1 << 20;

/// The request had no valid token: `hello` was not sent, or its token was wrong.
pub(super) const UNAUTHORIZED: &str = "unauthorized";
/// The line was not a request: not JSON, no `method`, or a parameter of the wrong kind.
pub(super) const INVALID_REQUEST: &str = "invalid_request";
/// The agent has no such method.
pub(super) const UNKNOWN_METHOD: &str = "unknown_method";
/// The client speaks a protocol version the agent does not.
pub(super) const UNSUPPORTED_VERSION: &str = "unsupported_version";
/// No window has the given ID, or no window is open yet.
pub(super) const UNKNOWN_WINDOW: &str = "unknown_window";
/// No `Widget` has the given ID.
pub(super) const UNKNOWN_WIDGET: &str = "unknown_widget";
/// The `Widget` refused the property: no such name, a value of the wrong kind, or read-only.
pub(super) const INVALID_PROPERTY: &str = "invalid_property";
/// The method is part of the protocol, but this version of Pushrod does not carry it out.
pub(super) const NOT_IMPLEMENTED: &str = "not_implemented";

/// Why a request was refused: a code a program can test, and a message a person can read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Failure {
    /// One of the codes above, such as [`UNAUTHORIZED`].
    pub(super) code: &'static str,
    /// What went wrong.
    pub(super) message: String,
}

impl Failure {
    /// Creates a failure.
    ///
    /// # Arguments
    ///
    /// * `code` - One of the codes above.
    /// * `message` - What went wrong, for a person.
    ///
    /// # Returns
    ///
    /// The failure.
    pub(super) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// One request, as read from a line.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Call {
    /// The client's ID for the request, repeated in the reply; `null` when it gave none.
    pub(super) id: Value,
    /// The method's name, such as `tree`.
    pub(super) method: String,
    /// The method's parameters: an object, or `null` when the client gave none.
    pub(super) params: Value,
}

/// Reads a request from a line.
///
/// # Arguments
///
/// * `line` - The line, with or without its line feed.
///
/// # Returns
///
/// The request.
///
/// # Errors
///
/// [`INVALID_REQUEST`] if the line is not a JSON object with a `method` that is a string, or its
/// `params` is neither an object nor absent.
pub(super) fn parse(line: &str) -> Result<Call, Failure> {
    let value: Value = serde_json::from_str(line.trim())
        .map_err(|error| Failure::new(INVALID_REQUEST, format!("not JSON: {error}")))?;
    let Value::Object(mut request) = value else {
        return Err(Failure::new(INVALID_REQUEST, "a request is a JSON object"));
    };
    let Some(Value::String(method)) = request.remove("method") else {
        return Err(Failure::new(
            INVALID_REQUEST,
            "a request names its method, as a string",
        ));
    };
    let params = request.remove("params").unwrap_or(Value::Null);

    if !(params.is_object() || params.is_null()) {
        return Err(Failure::new(INVALID_REQUEST, "params is an object"));
    }

    Ok(Call {
        id: request.remove("id").unwrap_or(Value::Null),
        method,
        params,
    })
}

/// Writes the reply to a request.
///
/// # Arguments
///
/// * `id` - The request's ID.
/// * `outcome` - The result, or why the request was refused.
///
/// # Returns
///
/// The reply's line, without a line feed: `{"id":…,"ok":true,"result":…}` or
/// `{"id":…,"ok":false,"error":{"code":…,"message":…}}`.
pub(super) fn reply(id: &Value, outcome: Result<Value, Failure>) -> String {
    match outcome {
        Ok(result) => json!({ "id": id, "ok": true, "result": result }),
        Err(failure) => json!({
            "id": id,
            "ok": false,
            "error": { "code": failure.code, "message": failure.message },
        }),
    }
    .to_string()
}

/// Returns the name a subscription filters an event by.
///
/// # Arguments
///
/// * `event` - The event.
///
/// # Returns
///
/// The name of its [`EventKind`](crate::event::EventKind), such as `Clicked`.
pub(super) fn event_kind(event: &Event) -> String {
    format!("{:?}", event.kind())
}

/// Writes an event of the engine's event stream.
///
/// # Arguments
///
/// * `window` - The number of the window the event happened in.
/// * `event` - The event.
///
/// # Returns
///
/// The event's line, without a line feed: its kind, the `Widget` it concerns (or `null`), the
/// kind of engine event when it is one, and the event as Rust's `Debug` writes it.
pub(super) fn event_line(window: u64, event: &Event) -> String {
    let mut line = Map::new();

    line.insert("event".into(), json!(event_kind(event)));
    line.insert("window".into(), json!(window));
    line.insert("widget".into(), json!(event.widget()));

    if let Event::Engine(engine) = event {
        line.insert("engine".into(), json!(format!("{:?}", engine.kind())));
    }

    line.insert("debug".into(), json!(format!("{event:?}")));
    Value::Object(line).to_string()
}

/// Writes how a pick ended.
///
/// # Arguments
///
/// * `window` - The number of the window.
/// * `widget` - The picked `Widget`; `None` when Escape ended the pick.
///
/// # Returns
///
/// The line, without a line feed: `{"picked":…,"window":…}`.
pub(super) fn picked_line(window: u64, widget: Option<WidgetId>) -> String {
    json!({ "picked": widget, "window": window }).to_string()
}

/// Returns the name of a property kind in the protocol.
///
/// # Arguments
///
/// * `kind` - The kind.
///
/// # Returns
///
/// `bool`, `int`, `float`, `text`, or `color`.
pub(super) fn kind_name(kind: PropertyKind) -> &'static str {
    match kind {
        PropertyKind::Bool => "bool",
        PropertyKind::Int => "int",
        PropertyKind::Float => "float",
        PropertyKind::Text => "text",
        PropertyKind::Color => "color",
    }
}

/// Turns a property value into JSON.
///
/// # Arguments
///
/// * `value` - The value.
///
/// # Returns
///
/// A JSON boolean, number, or string; a color is `{"r":…,"g":…,"b":…,"a":…}`.  A float that is
/// not finite has no JSON number, and becomes `null`.
pub(super) fn value_to_json(value: &PropertyValue) -> Value {
    match value {
        PropertyValue::Bool(on) => json!(on),
        PropertyValue::Int(number) => json!(number),
        PropertyValue::Float(number) => json!(number),
        PropertyValue::Text(text) => json!(text),
        PropertyValue::Color(color) => {
            json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a })
        }
    }
}

/// Reads a property value from JSON.
///
/// # Arguments
///
/// * `kind` - The kind the property holds, when the `Widget` lists it; `None` to go by the JSON
///   value alone.
/// * `value` - The JSON value.
///
/// # Returns
///
/// The value.  A whole JSON number is accepted for a float property.
///
/// # Errors
///
/// [`INVALID_PROPERTY`] if the JSON value does not fit the kind.
pub(super) fn value_from_json(
    kind: Option<PropertyKind>,
    value: &Value,
) -> Result<PropertyValue, Failure> {
    let kind = match kind {
        Some(kind) => kind,
        None => match value {
            Value::Bool(_) => PropertyKind::Bool,
            Value::Number(number) if number.is_f64() => PropertyKind::Float,
            Value::Number(_) => PropertyKind::Int,
            Value::String(_) => PropertyKind::Text,
            Value::Object(_) => PropertyKind::Color,
            Value::Null | Value::Array(_) => {
                return Err(Failure::new(
                    INVALID_PROPERTY,
                    "a value is a boolean, a number, a string, or a color object",
                ));
            }
        },
    };
    let read = match kind {
        PropertyKind::Bool => value.as_bool().map(PropertyValue::Bool),
        PropertyKind::Int => value.as_i64().map(PropertyValue::Int),
        PropertyKind::Float => value.as_f64().map(PropertyValue::Float),
        PropertyKind::Text => value
            .as_str()
            .map(|text| PropertyValue::Text(text.to_string())),
        PropertyKind::Color => color_from_json(value).map(PropertyValue::Color),
    };

    read.ok_or_else(|| {
        Failure::new(
            INVALID_PROPERTY,
            format!("the value is not a {}", kind_name(kind)),
        )
    })
}

/// Reads a color from `{"r":…,"g":…,"b":…,"a":…}`; without `a` it is opaque.
///
/// # Arguments
///
/// * `value` - The JSON value.
///
/// # Returns
///
/// The color, or `None` if the value is not such an object or a channel is not `0` to `255`.
fn color_from_json(value: &Value) -> Option<Color> {
    let channels = value.as_object()?;
    let channel = |name: &str| {
        channels
            .get(name)
            .and_then(Value::as_u64)
            .and_then(|number| u8::try_from(number).ok())
    };
    let alpha = match channels.get("a") {
        Some(_) => channel("a")?,
        None => u8::MAX,
    };

    Some(Color::RGBA(
        channel("r")?,
        channel("g")?,
        channel("b")?,
        alpha,
    ))
}

/// Reads the `widget` parameter of a request.
///
/// # Arguments
///
/// * `params` - The request's parameters.
///
/// # Returns
///
/// The `Widget`'s ID.
///
/// # Errors
///
/// [`INVALID_REQUEST`] if there is no `widget`, or it is not a `Widget` ID.
pub(super) fn widget_param(params: &Value) -> Result<WidgetId, Failure> {
    params
        .get("widget")
        .and_then(Value::as_u64)
        .and_then(|id| WidgetId::try_from(id).ok())
        .ok_or_else(|| Failure::new(INVALID_REQUEST, "widget is a widget ID"))
}

/// Reads the optional `window` parameter of a request.
///
/// # Arguments
///
/// * `params` - The request's parameters.
///
/// # Returns
///
/// The window's number, or `None` when the request names no window.
///
/// # Errors
///
/// [`INVALID_REQUEST`] if `window` is not a number.
pub(super) fn window_param(params: &Value) -> Result<Option<u64>, Failure> {
    match params.get("window") {
        None | Some(Value::Null) => Ok(None),
        Some(window) => window
            .as_u64()
            .map(Some)
            .ok_or_else(|| Failure::new(INVALID_REQUEST, "window is a window ID")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_read_with_its_id_and_parameters() {
        let call = parse(r#"{"id": 7, "method": "tree", "params": {"window": 2}}"#).unwrap();

        assert_eq!(call.id, json!(7));
        assert_eq!(call.method, "tree");
        assert_eq!(window_param(&call.params), Ok(Some(2)));
    }

    #[test]
    fn id_and_parameters_may_be_left_out() {
        let call = parse("{\"method\": \"stats\"}\n").unwrap();

        assert_eq!(call.id, Value::Null);
        assert_eq!(window_param(&call.params), Ok(None));
    }

    #[test]
    fn what_is_not_a_request_is_refused() {
        for line in [
            "tree",
            "[1]",
            "{}",
            r#"{"method": 4}"#,
            r#"{"method": "tree", "params": [1]}"#,
        ] {
            assert_eq!(parse(line).unwrap_err().code, INVALID_REQUEST, "{line}");
        }
    }

    #[test]
    fn replies_carry_the_id_and_the_result_or_the_error() {
        let ok: Value = serde_json::from_str(&reply(&json!(3), Ok(json!({ "a": 1 })))).unwrap();
        let refused: Value = serde_json::from_str(&reply(
            &json!("x"),
            Err(Failure::new(UNAUTHORIZED, "say hello first")),
        ))
        .unwrap();

        assert_eq!(ok, json!({ "id": 3, "ok": true, "result": { "a": 1 } }));
        assert_eq!(refused["ok"], json!(false));
        assert_eq!(refused["id"], json!("x"));
        assert_eq!(refused["error"]["code"], json!(UNAUTHORIZED));
    }

    #[test]
    fn values_survive_the_trip_through_json() {
        for value in [
            PropertyValue::Bool(true),
            PropertyValue::Int(-4),
            PropertyValue::Float(1.5),
            PropertyValue::Text("Save".into()),
            PropertyValue::Color(Color::RGBA(1, 2, 3, 4)),
        ] {
            let kind = PropertyKind::of(&value);
            let json = value_to_json(&value);

            assert_eq!(value_from_json(Some(kind), &json), Ok(value.clone()));
            assert_eq!(value_from_json(None, &json), Ok(value));
        }
    }

    #[test]
    fn a_whole_number_fits_a_float_property_and_a_color_may_omit_alpha() {
        assert_eq!(
            value_from_json(Some(PropertyKind::Float), &json!(2)),
            Ok(PropertyValue::Float(2.0))
        );
        assert_eq!(
            value_from_json(
                Some(PropertyKind::Color),
                &json!({ "r": 9, "g": 8, "b": 7 })
            ),
            Ok(PropertyValue::Color(Color::RGB(9, 8, 7)))
        );
    }

    #[test]
    fn a_value_of_the_wrong_kind_is_refused() {
        for (kind, value) in [
            (Some(PropertyKind::Int), json!("12")),
            (Some(PropertyKind::Int), json!(1.5)),
            (Some(PropertyKind::Bool), json!(1)),
            (
                Some(PropertyKind::Color),
                json!({ "r": 300, "g": 0, "b": 0 }),
            ),
            (None, json!(null)),
            (None, json!([1])),
        ] {
            assert_eq!(
                value_from_json(kind, &value).unwrap_err().code,
                INVALID_PROPERTY,
                "{value}"
            );
        }
    }

    #[test]
    fn an_event_line_names_the_kind_window_and_widget() {
        let line: Value =
            serde_json::from_str(&event_line(4, &Event::FocusGained { id: 9 })).unwrap();

        assert_eq!(line["event"], json!("FocusGained"));
        assert_eq!(line["window"], json!(4));
        assert_eq!(line["widget"], json!(9));
        assert!(line["debug"].as_str().unwrap().contains("FocusGained"));
    }

    #[test]
    fn widget_and_window_parameters_must_be_ids() {
        assert_eq!(widget_param(&json!({ "widget": 3 })), Ok(3));
        assert_eq!(
            widget_param(&json!({ "widget": "3" })).unwrap_err().code,
            INVALID_REQUEST
        );
        assert_eq!(
            widget_param(&Value::Null).unwrap_err().code,
            INVALID_REQUEST
        );
        assert_eq!(
            window_param(&json!({ "window": -1 })).unwrap_err().code,
            INVALID_REQUEST
        );
    }
}
