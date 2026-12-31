// Devtools Inspection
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

//! The requests that read or change the widget tree.  Every function here runs on the UI thread,
//! between frames: it is the only part of the agent that calls `Widget` code.

use super::protocol::{self, Failure};
use crate::cache::{FramePaint, WidgetCache};
use crate::geometry::make_rect;
use crate::widget::{ROOT_WIDGET_ID, WidgetId};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The most frames kept for `stats`: ten seconds of them at 60 frames a second.
const RECENT_FRAMES: usize = 600;

/// One drawn frame, as `stats` reports it.
#[derive(Debug, Clone)]
struct Frame {
    /// Its number, counted from 1.
    number: u64,
    /// When it was drawn.
    at: Instant,
    /// How long it took to paint and present.
    elapsed: Duration,
    /// What it painted.
    paint: FramePaint,
}

/// How long the frames of one window took to draw.
#[derive(Debug, Default)]
pub(super) struct FrameTimes {
    /// How many frames were drawn.
    frames: u64,
    /// The drawing time of the last frame.
    last: Duration,
    /// The longest drawing time of any frame.
    longest: Duration,
    /// The drawing time of all frames together.
    total: Duration,
    /// The last frames, oldest first.
    recent: VecDeque<Frame>,
}

impl FrameTimes {
    /// Adds a drawn frame.
    ///
    /// # Arguments
    ///
    /// * `elapsed` - How long the frame took to paint and present.
    /// * `paint` - What it painted.
    pub(super) fn record(&mut self, elapsed: Duration, paint: FramePaint) {
        self.frames += 1;
        self.last = elapsed;
        self.longest = self.longest.max(elapsed);
        self.total = self.total.saturating_add(elapsed);

        if self.recent.len() == RECENT_FRAMES {
            self.recent.pop_front();
        }

        self.recent.push_back(Frame {
            number: self.frames,
            at: Instant::now(),
            elapsed,
            paint,
        });
    }

    /// Lists the kept frames drawn after a given one.
    ///
    /// # Arguments
    ///
    /// * `since` - The number of the last frame the client has.
    ///
    /// # Returns
    ///
    /// `[{"frame":…,"age_ms":…,"time_us":…,"invalidated":[…],"repainted":…}]`, oldest first.
    fn after(&self, since: u64) -> Vec<Value> {
        self.recent
            .iter()
            .filter(|frame| frame.number > since)
            .map(|frame| {
                json!({
                    "frame": frame.number,
                    "age_ms": u64::try_from(frame.at.elapsed().as_millis()).unwrap_or(u64::MAX),
                    "time_us": micros(frame.elapsed),
                    "invalidated": frame.paint.invalidated,
                    "repainted": frame.paint.repainted,
                })
            })
            .collect()
    }

    /// Returns the average drawing time of a frame.
    ///
    /// # Returns
    ///
    /// The average; zero before the first frame.
    fn average(&self) -> Duration {
        match u32::try_from(self.frames) {
            Ok(0) => Duration::ZERO,
            Ok(frames) => self.total / frames,
            // More frames than a `u32` counts: divide the seconds instead.
            Err(_) => Duration::from_secs_f64(self.total.as_secs_f64() / self.frames as f64),
        }
    }
}

/// Returns a time in whole microseconds, for JSON.
///
/// # Arguments
///
/// * `time` - The time.
///
/// # Returns
///
/// The microseconds, capped at what a `u64` holds.
fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

/// Answers `tree`: every `Widget` of the window.
///
/// # Arguments
///
/// * `cache` - The window's widget tree.
/// * `window` - The window's number.
///
/// # Returns
///
/// `{"window":…,"focused":…,"widgets":[…]}`.  Each `Widget` has its `id`, `parent` (`null` for
/// the root), `children`, `type` (the Rust type's name), `name` (or `null`), `bounds` (in window
/// coordinates), `origin` (relative to the parent), and `flags`.
pub(super) fn tree(cache: &WidgetCache, window: u64) -> Value {
    let focused = cache.focused();
    let widgets: Vec<Value> = cache
        .devtools_widget_ids()
        .into_iter()
        .filter_map(|id| {
            let widget = cache.get(id)?;
            let origin = widget.get_origin();
            let bounds = make_rect(cache.absolute_origin(id), widget.get_size());
            let parent = (id != ROOT_WIDGET_ID).then(|| widget.get_parent());

            Some(json!({
                "id": id,
                "parent": parent,
                "children": cache.children_of(id),
                "type": widget.type_name(),
                "name": widget.name(),
                "bounds": { "x": bounds.x, "y": bounds.y, "w": bounds.w, "h": bounds.h },
                "origin": { "x": origin.x, "y": origin.y },
                "flags": {
                    "hidden": widget.is_hidden(),
                    "enabled": widget.is_enabled(),
                    "focusable": widget.is_focusable(),
                    "focused": focused == Some(id),
                    "invalidated": widget.is_invalidated(),
                    "own_texture": cache.has_own_texture(id),
                },
            }))
        })
        .collect();

    json!({ "window": window, "focused": focused, "widgets": widgets })
}

/// Answers `get_properties`: the properties a `Widget` lists.
///
/// # Arguments
///
/// * `cache` - The window's widget tree.
/// * `params` - The request's parameters: `widget`.
///
/// # Returns
///
/// `{"widget":…,"properties":[{"name":…,"kind":…,"value":…}]}`.
///
/// # Errors
///
/// [`INVALID_REQUEST`](protocol::INVALID_REQUEST) without a `widget`, and
/// [`UNKNOWN_WIDGET`](protocol::UNKNOWN_WIDGET) if it does not exist.
pub(super) fn get_properties(cache: &WidgetCache, params: &Value) -> Result<Value, Failure> {
    let id = protocol::widget_param(params)?;
    let widget = cache.get(id).ok_or_else(|| unknown_widget(id))?;
    let properties: Vec<Value> = widget
        .properties()
        .iter()
        .map(|property| {
            json!({
                "name": property.name,
                "kind": protocol::kind_name(property.kind),
                "value": protocol::value_to_json(&property.value),
            })
        })
        .collect();

    Ok(json!({ "widget": id, "properties": properties }))
}

/// Answers `set_property`: changes one property of a `Widget` by name, as
/// [`WidgetCache::set_property`] does, so the application hears
/// [`EngineEvent::PropertyChanged`](crate::event::EngineEvent::PropertyChanged).
///
/// # Arguments
///
/// * `cache` - The window's widget tree.
/// * `params` - The request's parameters: `widget`, `name`, and `value`.
///
/// # Returns
///
/// `{"widget":…,"name":…,"changed":…}`; `changed` is `false` when the `Widget` already had the
/// value.
///
/// # Errors
///
/// [`INVALID_REQUEST`](protocol::INVALID_REQUEST) without a `widget`, `name`, or `value`;
/// [`UNKNOWN_WIDGET`](protocol::UNKNOWN_WIDGET) if the `Widget` does not exist; and
/// [`INVALID_PROPERTY`](protocol::INVALID_PROPERTY) if the value does not fit the property or
/// the `Widget` refuses it.
pub(super) fn set_property(cache: &mut WidgetCache, params: &Value) -> Result<Value, Failure> {
    let id = protocol::widget_param(params)?;
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::new(protocol::INVALID_REQUEST, "name is a property name"))?;
    let value = params
        .get("value")
        .ok_or_else(|| Failure::new(protocol::INVALID_REQUEST, "value is the new value"))?;
    let widget = cache.get(id).ok_or_else(|| unknown_widget(id))?;
    // The kind the `Widget` lists decides how the JSON is read: `2` is an int or a float.
    let kind = widget
        .properties()
        .iter()
        .find(|property| property.name == name)
        .map(|property| property.kind);
    let value = protocol::value_from_json(kind, value)?;
    let changed = cache
        .set_property(id, name, &value)
        .map_err(|error| Failure::new(protocol::INVALID_PROPERTY, error.to_string()))?;

    Ok(json!({ "widget": id, "name": name, "changed": changed }))
}

/// Answers `stats`: the frame statistics of the window.
///
/// # Arguments
///
/// * `cache` - The window's widget tree.
/// * `frames` - The drawing times of the window's frames.
/// * `window` - The window's number.
/// * `params` - The request's parameters: `since` (optional), the number of the last frame the
///   client has.
///
/// # Returns
///
/// `{"window":…,"widgets":…,"frames":…,"frame_time_us":…,"average_frame_time_us":…,
/// "longest_frame_time_us":…,"invalidations":…,"texture_count":…,"texture_bytes":…}`: times
/// are the microseconds a frame took to paint and present, and `invalidations` counts the
/// textures repainted since the window opened.  `texture_budget` is the most bytes of texture
/// kept, or `null`, and `recent` lists the kept frames after `since` (all of them without it):
/// each with its number `frame`, its age `age_ms`, its `time_us`, the IDs of the `invalidated`
/// `Widget`s it painted, and how many `Widget`s it `repainted`.
pub(super) fn stats(
    cache: &WidgetCache,
    frames: &FrameTimes,
    window: u64,
    params: &Value,
) -> Value {
    let since = params.get("since").and_then(Value::as_u64).unwrap_or(0);

    json!({
        "window": window,
        "widgets": cache.devtools_widget_ids().len(),
        "frames": frames.frames,
        "frame_time_us": micros(frames.last),
        "average_frame_time_us": micros(frames.average()),
        "longest_frame_time_us": micros(frames.longest),
        "invalidations": cache.devtools_repaints(),
        "texture_count": cache.texture_count(),
        "texture_bytes": cache.texture_memory(),
        "texture_budget": cache.texture_budget(),
        "recent": frames.after(since),
    })
}

/// Answers `highlight`: draws an outline around a `Widget`, or removes the outline.
///
/// # Arguments
///
/// * `cache` - The window's widget tree.
/// * `params` - The request's parameters: `widget`, or `null` (or nothing) for no outline.
///
/// # Returns
///
/// `{"highlighted":…}`: the outlined `Widget`, or `null`.
///
/// # Errors
///
/// [`INVALID_REQUEST`](protocol::INVALID_REQUEST) if `widget` is not an ID, and
/// [`UNKNOWN_WIDGET`](protocol::UNKNOWN_WIDGET) if it does not exist.
pub(super) fn highlight(cache: &mut WidgetCache, params: &Value) -> Result<Value, Failure> {
    let id = match params.get("widget") {
        None | Some(Value::Null) => None,
        Some(_) => Some(protocol::widget_param(params)?),
    };

    if let Some(id) = id
        && cache.get(id).is_none()
    {
        return Err(unknown_widget(id));
    }

    cache.set_devtools_highlight(id);
    Ok(json!({ "highlighted": id }))
}

/// Returns the failure for a `Widget` that does not exist.
///
/// # Arguments
///
/// * `id` - The ID the client gave.
///
/// # Returns
///
/// An [`UNKNOWN_WIDGET`](protocol::UNKNOWN_WIDGET) failure.
fn unknown_widget(id: WidgetId) -> Failure {
    Failure::new(protocol::UNKNOWN_WIDGET, format!("no widget has ID {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::size;
    use crate::root_widget::RootWidget;
    use crate::widget::Widget;

    /// Makes a tree of a 200 by 100 root and a named 40 by 20 child at (10, 30).
    fn cache() -> (WidgetCache, WidgetId) {
        let mut cache = WidgetCache::new();
        let mut child = RootWidget::new(size(40, 20));

        child.set_origin(crate::geometry::point(10, 30));
        child.set_name(Some("panel"));
        cache.add(Box::new(RootWidget::new(size(200, 100))));

        let child = cache.add(Box::new(child));

        (cache, child)
    }

    #[test]
    fn the_tree_lists_ids_types_names_bounds_and_flags() {
        let (cache, child) = cache();
        let tree = tree(&cache, 5);
        let widgets = tree["widgets"].as_array().unwrap();

        assert_eq!(tree["window"], json!(5));
        assert_eq!(widgets.len(), 2);
        assert_eq!(widgets[0]["parent"], Value::Null);
        assert_eq!(widgets[0]["children"], json!([child]));
        assert_eq!(widgets[1]["id"], json!(child));
        assert_eq!(widgets[1]["parent"], json!(ROOT_WIDGET_ID));
        assert_eq!(
            widgets[1]["type"],
            json!("pushrod::root_widget::RootWidget")
        );
        assert_eq!(widgets[1]["name"], json!("panel"));
        assert_eq!(
            widgets[1]["bounds"],
            json!({ "x": 10, "y": 30, "w": 40, "h": 20 })
        );
        assert_eq!(widgets[1]["flags"]["hidden"], json!(false));
        assert_eq!(widgets[1]["flags"]["enabled"], json!(true));
    }

    #[test]
    fn properties_are_listed_with_kind_and_value() {
        let (cache, child) = cache();
        let listed = get_properties(&cache, &json!({ "widget": child })).unwrap();
        let width = listed["properties"]
            .as_array()
            .unwrap()
            .iter()
            .find(|property| property["name"] == "width")
            .unwrap();

        assert_eq!(width["kind"], json!("int"));
        assert_eq!(width["value"], json!(40));
    }

    #[test]
    fn setting_a_property_changes_the_widget_and_says_whether_it_changed() {
        let (mut cache, child) = cache();
        let params = json!({ "widget": child, "name": "width", "value": 64 });

        assert_eq!(
            set_property(&mut cache, &params).unwrap()["changed"],
            json!(true)
        );
        assert_eq!(cache.get(child).unwrap().get_size(), size(64, 20));
        assert_eq!(
            set_property(&mut cache, &params).unwrap()["changed"],
            json!(false)
        );
    }

    #[test]
    fn a_bad_property_request_is_refused_and_changes_nothing() {
        let (mut cache, child) = cache();

        for (params, code) in [
            (
                json!({ "name": "width", "value": 1 }),
                protocol::INVALID_REQUEST,
            ),
            (
                json!({ "widget": child, "value": 1 }),
                protocol::INVALID_REQUEST,
            ),
            (
                json!({ "widget": child, "name": "width" }),
                protocol::INVALID_REQUEST,
            ),
            (
                json!({ "widget": 99, "name": "width", "value": 1 }),
                protocol::UNKNOWN_WIDGET,
            ),
            (
                json!({ "widget": child, "name": "width", "value": "wide" }),
                protocol::INVALID_PROPERTY,
            ),
            (
                json!({ "widget": child, "name": "no_such_property", "value": 1 }),
                protocol::INVALID_PROPERTY,
            ),
        ] {
            assert_eq!(
                set_property(&mut cache, &params).unwrap_err().code,
                code,
                "{params}"
            );
        }

        assert_eq!(cache.get(child).unwrap().get_size(), size(40, 20));
        assert_eq!(
            get_properties(&cache, &json!({ "widget": 99 }))
                .unwrap_err()
                .code,
            protocol::UNKNOWN_WIDGET
        );
    }

    #[test]
    fn highlight_sets_and_clears_the_outline() {
        let (mut cache, child) = cache();

        assert_eq!(
            highlight(&mut cache, &json!({ "widget": child })).unwrap(),
            json!({ "highlighted": child })
        );
        assert_eq!(cache.devtools_highlight(), Some(child));
        assert_eq!(
            highlight(&mut cache, &json!({ "widget": 99 }))
                .unwrap_err()
                .code,
            protocol::UNKNOWN_WIDGET
        );
        assert_eq!(
            cache.devtools_highlight(),
            Some(child),
            "a refusal keeps it"
        );
        assert_eq!(
            highlight(&mut cache, &json!({ "widget": null })).unwrap(),
            json!({ "highlighted": null })
        );
        assert_eq!(cache.devtools_highlight(), None);
    }

    #[test]
    fn stats_report_frames_times_and_textures() {
        let (cache, _) = cache();
        let mut frames = FrameTimes::default();

        frames.record(Duration::from_micros(300), FramePaint::default());
        frames.record(
            Duration::from_micros(100),
            FramePaint {
                invalidated: vec![1],
                repainted: 2,
            },
        );

        let all = stats(&cache, &frames, 2, &Value::Null);
        let stats = stats(&cache, &frames, 2, &json!({ "since": 1 }));

        assert_eq!(all["recent"].as_array().unwrap().len(), 2);
        assert_eq!(stats["recent"].as_array().unwrap().len(), 1);
        assert_eq!(stats["recent"][0]["frame"], json!(2));
        assert_eq!(stats["recent"][0]["invalidated"], json!([1]));
        assert_eq!(stats["recent"][0]["repainted"], json!(2));
        assert_eq!(stats["texture_budget"], json!(cache.texture_budget()));

        assert_eq!(stats["window"], json!(2));
        assert_eq!(stats["widgets"], json!(2));
        assert_eq!(stats["frames"], json!(2));
        assert_eq!(stats["frame_time_us"], json!(100));
        assert_eq!(stats["average_frame_time_us"], json!(200));
        assert_eq!(stats["longest_frame_time_us"], json!(300));
        assert_eq!(stats["invalidations"], json!(0));
        assert_eq!(stats["texture_count"], json!(0));
        assert_eq!(stats["texture_bytes"], json!(0));
    }

    #[test]
    fn only_the_last_frames_are_kept() {
        let mut frames = FrameTimes::default();

        for _ in 0..RECENT_FRAMES + 3 {
            frames.record(Duration::from_micros(1), FramePaint::default());
        }

        let kept = frames.after(0);

        assert_eq!(kept.len(), RECENT_FRAMES);
        assert_eq!(kept[0]["frame"], json!(4));
    }

    #[test]
    fn no_frames_average_to_zero() {
        assert_eq!(FrameTimes::default().average(), Duration::ZERO);
    }
}
