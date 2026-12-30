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

//! The operating system's notifications, sent for `ui.notify` while the window is in the
//! background (see `pushrod::desktop::notify`).
//!
//! With the `notifications` feature, they go through the `notify-rust` crate: D-Bus on Linux
//! and the BSDs, toast notifications on Windows, and the notification center on macOS.  Without
//! it, the backend sends none and every notification is a toast.
//!
//! On Linux and Windows a thread waits for each notification to be clicked or closed, and a
//! click is handed to the window through its waker, so the window comes forward and the engine
//! emits `NotificationActivated`.  macOS shows the notification, and clicking it brings the
//! application forward, but reports nothing back to the window.

use pushrod::action::ActionId;
use pushrod::backend::Waker;
use pushrod::desktop::notify::{Notification, NotificationId};
use std::sync::{Arc, Mutex};

/// The key a notification reports for a click on the notification itself.
const DEFAULT_KEY: &str = "default";

/// Sends one window's system notifications, and collects the clicks they report.
pub(crate) struct Notifier {
    /// The clicks reported since the last [`Notifier::take_activations`]: the notification and
    /// the key of what was clicked.
    activations: Arc<Mutex<Vec<(NotificationId, String)>>>,
    /// Wakes the window's loop when a click is reported.  macOS reports none.
    #[cfg_attr(
        any(not(feature = "notifications"), target_os = "macos"),
        allow(dead_code)
    )]
    waker: Option<Waker>,
}

impl Notifier {
    /// Creates a notifier with no clicks reported.
    ///
    /// # Arguments
    ///
    /// * `waker` - Wakes the window's loop from another thread, or `None` if it can't be.
    ///
    /// # Returns
    ///
    /// The notifier.
    pub(crate) fn new(waker: Option<Waker>) -> Self {
        Self {
            activations: Arc::new(Mutex::new(Vec::new())),
            waker,
        }
    }

    /// Returns whether system notifications can be sent: only with the `notifications` feature.
    ///
    /// # Returns
    ///
    /// `true` with the feature.
    pub(crate) fn is_available() -> bool {
        cfg!(feature = "notifications")
    }

    /// Takes the clicks reported since the last call.
    ///
    /// # Returns
    ///
    /// Each clicked notification, and the action of the button clicked, or `None` for the
    /// notification itself.
    pub(crate) fn take_activations(&self) -> Vec<(NotificationId, Option<ActionId>)> {
        let taken = match self.activations.lock() {
            Ok(mut activations) => std::mem::take(&mut *activations),
            Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
        };

        taken
            .into_iter()
            .filter_map(|(id, key)| activation(&key).map(|action| (id, action)))
            .collect()
    }

    /// Sends the system's notification.
    ///
    /// # Arguments
    ///
    /// * `id` - The notification's ID, reported back when it is clicked.
    /// * `notification` - The title, body, and icon.
    /// * `buttons` - The buttons to offer: each action's ID and label.
    ///
    /// # Returns
    ///
    /// `Ok(())` once the system has it.
    ///
    /// # Errors
    ///
    /// Returns the system's reason it could not be sent, or that the backend was built without
    /// the `notifications` feature.
    #[cfg(feature = "notifications")]
    pub(crate) fn send(
        &self,
        id: NotificationId,
        notification: &Notification,
        buttons: &[(ActionId, String)],
    ) -> Result<(), String> {
        let (summary, body) = summary_and_body(notification);
        let mut system = notify_rust::Notification::new();

        system.summary(summary).body(body);

        if let Some(icon) = &notification.icon {
            system.icon(&icon.to_string_lossy());
        }

        // XDG servers report a click on the notification itself as the default action.
        #[cfg(all(unix, not(target_os = "macos")))]
        system.action(DEFAULT_KEY, DEFAULT_KEY);

        for (action, label) in buttons {
            system.action(&action.0.to_string(), label);
        }

        let handle = system.show().map_err(|error| error.to_string())?;

        self.wait_for_click(id, handle);

        Ok(())
    }

    /// Fails: the backend was built without the `notifications` feature.
    ///
    /// # Arguments
    ///
    /// * `id` - The notification's ID.
    /// * `notification` - The notification.
    /// * `buttons` - The buttons.
    ///
    /// # Returns
    ///
    /// Never `Ok`.
    ///
    /// # Errors
    ///
    /// Always, naming the missing feature.
    #[cfg(not(feature = "notifications"))]
    pub(crate) fn send(
        &self,
        id: NotificationId,
        notification: &Notification,
        buttons: &[(ActionId, String)],
    ) -> Result<(), String> {
        let _ = (id, notification, buttons);

        Err("pushrod-sdl3 was built without the `notifications` feature".to_string())
    }

    /// Waits on a thread for a notification to be clicked or closed, and reports a click.
    ///
    /// # Arguments
    ///
    /// * `id` - The notification.
    /// * `handle` - The system's handle to it.
    #[cfg(all(feature = "notifications", not(target_os = "macos")))]
    fn wait_for_click(&self, id: NotificationId, handle: notify_rust::NotificationHandle) {
        let activations = Arc::clone(&self.activations);
        let waker = self.waker.clone();
        let spawned = std::thread::Builder::new()
            .name("pushrod-notification".to_string())
            .spawn(move || {
                handle.wait_for_action(|key| {
                    if activation(key).is_none() {
                        return;
                    }

                    match activations.lock() {
                        Ok(mut activations) => activations.push((id, key.to_string())),
                        Err(poisoned) => poisoned.into_inner().push((id, key.to_string())),
                    }

                    if let Some(waker) = &waker {
                        waker();
                    }
                });
            });

        if let Err(error) = spawned {
            log::warn!(
                "[Notifier::wait_for_click] Clicks on this notification won't reach the window: {error}"
            );
        }
    }

    /// Lets the notification go: on macOS, dropping the handle sends it, and clicking it brings
    /// the application forward without telling the window.
    ///
    /// # Arguments
    ///
    /// * `id` - The notification.
    /// * `handle` - The system's handle to it.
    #[cfg(all(feature = "notifications", target_os = "macos"))]
    fn wait_for_click(&self, id: NotificationId, handle: notify_rust::NotificationHandle) {
        let _ = id;

        drop(handle);
    }
}

/// Splits a notification into the system's summary and body.  A notification with no title
/// shows its body as the summary, since the system needs one.
///
/// # Arguments
///
/// * `notification` - The notification.
///
/// # Returns
///
/// The summary and the body.
#[cfg_attr(not(feature = "notifications"), allow(dead_code))]
fn summary_and_body(notification: &Notification) -> (&str, &str) {
    if notification.title.is_empty() {
        (&notification.body, "")
    } else {
        (&notification.title, &notification.body)
    }
}

/// Reads the key a notification reported.
///
/// # Arguments
///
/// * `key` - `default` for the notification itself, an action's number for one of its buttons,
///   or anything else (`__closed`) when it was closed.
///
/// # Returns
///
/// `Some(None)` for the notification itself, `Some(Some(action))` for a button, and `None` when
/// nothing was clicked.
fn activation(key: &str) -> Option<Option<ActionId>> {
    if key == DEFAULT_KEY {
        return Some(None);
    }

    key.parse().ok().map(|number| Some(ActionId(number)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_read_as_the_notification_a_button_or_nothing() {
        assert_eq!(activation("default"), Some(None));
        assert_eq!(activation("7"), Some(Some(ActionId(7))));
        assert_eq!(activation("__closed"), None);
        assert_eq!(activation(""), None);
    }

    #[test]
    fn clicks_are_taken_once_and_closes_are_left_out() {
        let notifier = Notifier::new(None);

        notifier.activations.lock().expect("unlocked").extend([
            (NotificationId(1), "default".to_string()),
            (NotificationId(2), "__closed".to_string()),
            (NotificationId(3), "4".to_string()),
        ]);

        assert_eq!(
            notifier.take_activations(),
            vec![
                (NotificationId(1), None),
                (NotificationId(3), Some(ActionId(4)))
            ]
        );
        assert!(notifier.take_activations().is_empty());
    }

    #[test]
    fn a_notification_without_a_title_shows_its_body_as_the_summary() {
        let titled = Notification::new("Sync Tool", "Sync finished");
        let untitled = Notification::from("Sync finished");

        assert_eq!(summary_and_body(&titled), ("Sync Tool", "Sync finished"));
        assert_eq!(summary_and_body(&untitled), ("Sync finished", ""));
    }

    #[test]
    fn the_feature_decides_whether_notifications_can_be_sent() {
        assert_eq!(Notifier::is_available(), cfg!(feature = "notifications"));
    }
}
