// Devtools Picking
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
//! Picking a `Widget` with the pointer: a client asks with `pick`, the `Widget` under the pointer
//! is outlined, and a press tells the client which one it is.  The application sees none of the
//! pointer input meanwhile, so picking a button does not click it.

use super::Client;
use super::protocol::{self, Failure};
use crate::cache::WidgetCache;
use crate::geometry::Point;
use crate::input::{InputEvent, Key, TouchPhase};
use serde_json::{Value, json};
use std::sync::{Arc, Weak};

/// Whether a client is picking a `Widget` in a window.
#[derive(Default)]
pub(super) struct Picker {
    /// The client that asked.  Weak, so the pick ends when the client disconnects.
    client: Option<Weak<Client>>,
    /// A press picked a `Widget`, and its release is still to come: the application, which did
    /// not see the press, must not see the release either.
    releasing: bool,
}

impl Picker {
    /// Answers `pick`: starts or stops picking.
    ///
    /// # Arguments
    ///
    /// * `client` - Who asked.
    /// * `params` - The request's parameters: `enabled` (`true` unless given).
    /// * `cache` - The window's widget tree.  Stopping a pick removes the outline.
    ///
    /// # Returns
    ///
    /// `{"picking":…}`.
    ///
    /// # Errors
    ///
    /// [`INVALID_REQUEST`](protocol::INVALID_REQUEST) if `enabled` is not a boolean.
    pub(super) fn request(
        &mut self,
        client: &Arc<Client>,
        params: &Value,
        cache: &mut WidgetCache,
    ) -> Result<Value, Failure> {
        let enabled = match params.get("enabled") {
            None | Some(Value::Null) => true,
            Some(enabled) => enabled.as_bool().ok_or_else(|| {
                Failure::new(protocol::INVALID_REQUEST, "enabled is true or false")
            })?,
        };

        if enabled {
            self.client = Some(Arc::downgrade(client));
        } else if self.client.take().is_some() {
            cache.set_devtools_highlight(None);
        }

        Ok(json!({ "picking": enabled }))
    }

    /// Takes an input event, if a client is picking.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widget tree.
    /// * `window` - The window's number.
    /// * `event` - The event.
    ///
    /// # Returns
    ///
    /// `true` if the event was the client's, so the application must not see it: pointer
    /// movement, the press or touch that picks with its release, and Escape, which ends the
    /// pick.  The wheel, the other keys, and the release of a press from before the pick still
    /// reach the application.
    pub(super) fn input(
        &mut self,
        cache: &mut WidgetCache,
        window: u64,
        event: &InputEvent,
    ) -> bool {
        if self.releasing {
            match event {
                InputEvent::MouseUp { .. }
                | InputEvent::Touch {
                    phase: TouchPhase::Up | TouchPhase::Cancelled,
                    ..
                } => {
                    self.releasing = false;
                    return true;
                }
                InputEvent::Touch {
                    phase: TouchPhase::Moved,
                    ..
                } => return true,
                // The release was lost, such as outside the window: a new press is a new gesture.
                InputEvent::MouseDown { .. } | InputEvent::Touch { .. } => self.releasing = false,
                _ => {}
            }
        }

        let Some(client) = self.client.as_ref() else {
            return false;
        };
        // A client that went away without stopping leaves the application as it was.
        let Some(client) = client.upgrade() else {
            self.client = None;
            cache.set_devtools_highlight(None);
            return false;
        };

        match event {
            InputEvent::MouseMove { position } => self.point_at(cache, *position),
            InputEvent::MouseDown { position, .. }
            | InputEvent::Touch {
                phase: TouchPhase::Down,
                position,
                ..
            } => {
                self.point_at(cache, *position);
                self.releasing = true;
                self.client = None;
                client.send(protocol::picked_line(window, cache.devtools_highlight()));
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            } => {
                self.client = None;
                cache.set_devtools_highlight(None);
                client.send(protocol::picked_line(window, None));
            }
            _ => return false,
        }

        true
    }

    /// Outlines the `Widget` at a point.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widget tree.
    /// * `at` - The point, in window coordinates.
    fn point_at(&self, cache: &mut WidgetCache, at: Point) {
        let hit = cache.devtools_widget_at(at);

        cache.set_devtools_highlight(Some(hit));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{point, size};
    use crate::input::{Modifiers, MouseButton};
    use crate::root_widget::RootWidget;
    use crate::widget::{Widget, WidgetId};
    use std::sync::mpsc;

    /// A tree with a disabled 40 by 20 child at (10, 30), a client, and the client's lines.
    fn setup() -> (WidgetCache, WidgetId, Arc<Client>, mpsc::Receiver<String>) {
        let mut cache = WidgetCache::new();
        let mut child = RootWidget::new(size(40, 20));
        let (out, lines) = mpsc::channel();

        child.set_origin(point(10, 30));
        child.set_enabled(false);
        cache.add(Box::new(RootWidget::new(size(200, 100))));

        let child = cache.add(Box::new(child));

        (cache, child, Arc::new(Client::new(out)), lines)
    }

    /// The pointer at a place.
    fn moved(x: i32, y: i32) -> InputEvent {
        InputEvent::MouseMove {
            position: point(x, y),
        }
    }

    /// A press of the left button at a place, or its release.
    fn button(down: bool, x: i32, y: i32) -> InputEvent {
        let (position, button, clicks) = (point(x, y), MouseButton::Left, 1);

        if down {
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            }
        }
    }

    /// A press of Escape.
    fn escape() -> InputEvent {
        InputEvent::KeyDown {
            key: Key::Escape,
            modifiers: Modifiers::empty(),
            repeat: false,
        }
    }

    #[test]
    fn the_application_gets_its_input_while_nobody_picks() {
        let (mut cache, ..) = setup();
        let mut picker = Picker::default();

        for event in [moved(12, 32), button(true, 12, 32), escape()] {
            assert!(!picker.input(&mut cache, 1, &event), "{event:?}");
        }

        assert_eq!(cache.devtools_highlight(), None);
    }

    #[test]
    fn moving_outlines_and_a_press_picks_without_the_application_seeing_it() {
        let (mut cache, child, client, lines) = setup();
        let mut picker = Picker::default();

        assert_eq!(
            picker.request(&client, &Value::Null, &mut cache),
            Ok(json!({ "picking": true }))
        );
        assert!(picker.input(&mut cache, 7, &moved(12, 32)));
        assert_eq!(
            cache.devtools_highlight(),
            Some(child),
            "disabled, still found"
        );
        assert!(picker.input(&mut cache, 7, &button(true, 12, 32)));

        let line: Value = serde_json::from_str(&lines.try_recv().unwrap()).unwrap();

        assert_eq!(line, json!({ "picked": child, "window": 7 }));

        // The release belongs to the press; what follows is the application's again.
        assert!(picker.input(&mut cache, 7, &button(false, 12, 32)));
        assert!(!picker.input(&mut cache, 7, &moved(12, 32)));
        assert!(!picker.input(&mut cache, 7, &button(true, 12, 32)));
        assert!(!picker.input(&mut cache, 7, &button(false, 12, 32)));
        assert!(lines.try_recv().is_err(), "picked once");
    }

    #[test]
    fn the_release_of_an_earlier_press_and_the_wheel_reach_the_application() {
        let (mut cache, _, client, _lines) = setup();
        let mut picker = Picker::default();

        picker.request(&client, &Value::Null, &mut cache).unwrap();

        assert!(!picker.input(&mut cache, 1, &button(false, 12, 32)));
        assert!(!picker.input(
            &mut cache,
            1,
            &InputEvent::KeyDown {
                key: Key::Return,
                modifiers: Modifiers::empty(),
                repeat: false,
            }
        ));
    }

    #[test]
    fn escape_ends_the_pick_and_removes_the_outline() {
        let (mut cache, _, client, lines) = setup();
        let mut picker = Picker::default();

        picker.request(&client, &Value::Null, &mut cache).unwrap();
        picker.input(&mut cache, 1, &moved(12, 32));

        assert!(picker.input(&mut cache, 1, &escape()));
        assert_eq!(cache.devtools_highlight(), None);

        let line: Value = serde_json::from_str(&lines.try_recv().unwrap()).unwrap();

        assert_eq!(line, json!({ "picked": null, "window": 1 }));
        assert!(!picker.input(&mut cache, 1, &escape()));
    }

    #[test]
    fn a_pick_ends_when_its_client_stops_it_or_goes_away() {
        let (mut cache, _, client, _lines) = setup();
        let mut picker = Picker::default();

        picker.request(&client, &Value::Null, &mut cache).unwrap();
        picker.input(&mut cache, 1, &moved(12, 32));

        assert_eq!(
            picker.request(&client, &json!({ "enabled": false }), &mut cache),
            Ok(json!({ "picking": false }))
        );
        assert_eq!(cache.devtools_highlight(), None);
        assert!(!picker.input(&mut cache, 1, &moved(12, 32)));

        picker.request(&client, &Value::Null, &mut cache).unwrap();
        picker.input(&mut cache, 1, &moved(12, 32));
        drop(client);

        assert!(!picker.input(&mut cache, 1, &button(true, 12, 32)));
        assert_eq!(cache.devtools_highlight(), None);
    }

    #[test]
    fn enabled_must_be_a_boolean() {
        let (mut cache, _, client, _lines) = setup();
        let refused = Picker::default().request(&client, &json!({ "enabled": 1 }), &mut cache);

        assert_eq!(refused.unwrap_err().code, protocol::INVALID_REQUEST);
    }
}
