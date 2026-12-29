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

//! System notifications: one call that shows a toast while the window is in front, and the
//! operating system's notification while it isn't.
//!
//! A toast (`pushrod_extra_widgets::toasts`) reaches people only while they look at the window.
//! An application that finishes a long task in the background, or receives a message, calls
//! [`Ui::notify`] instead, and Pushrod picks where the message goes:
//!
//! - **The window has the keyboard focus:** a toast, drawn by Pushrod in the window.
//! - **The window is hidden, minimized, or behind another application:** the operating
//!   system's notification, drawn by the system with the application's icon.  Clicking it
//!   raises the window and emits [`EngineEvent::NotificationActivated`].
//!
//! ```mermaid
//! flowchart TD
//!     N[ui.notify] --> R{route}
//!     R -->|ToastsOnly| T[A toast in the window]
//!     R -->|SystemOnly| S{the backend can send one, and under the rate limit?}
//!     R -->|Automatic| F{the window has the focus?}
//!     F -->|yes| T
//!     F -->|no| S
//!     S -->|yes| O[The system's notification: NotificationSent]
//!     S -->|no| T
//!     O -->|clicked| A[The window is raised: NotificationActivated]
//! ```
//!
//! [`Engine::set_notification_route`] forces either destination.  Without a backend that
//! sends system notifications (`pushrod-sdl3` built without its `notifications` feature, or
//! the headless backend), every notification is a toast.  A toast needs a `ToastHost` in the
//! window and `install_toasts` called once (both from `pushrod-extra-widgets`).
//!
//! The system stays in charge of its own notifications: when the user has turned them off for
//! the application, the system shows nothing, and Pushrod never sends more than 5 in 30
//! seconds, so a busy application can't flood the screen.  Past the limit, the notification is a
//! toast instead.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::desktop::notify::Notification;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//!
//! let mut engine: Engine = Engine::new(size(640, 400), 30);
//!
//! engine.on_start(|_, ui| {
//!     ui.notify(Notification::new("Sync Tool", "Sync finished"));
//! });
//! ```
//!
//! [`Ui::notify`]: crate::engine::Ui::notify
//! [`Engine::set_notification_route`]: crate::engine::Engine::set_notification_route
//! [`EngineEvent::NotificationActivated`]: crate::event::EngineEvent::NotificationActivated

use crate::action::ActionId;
use crate::engine::Ui;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The most system notifications Pushrod sends in [`RATE_WINDOW`].  Past it, a notification is
/// shown as a toast instead.
const RATE_LIMIT: usize = 5;

/// The time [`RATE_LIMIT`] counts over.
const RATE_WINDOW: Duration = Duration::from_secs(30);

/// Names one notification, from [`Ui::notify`](crate::engine::Ui::notify) on.  Numbers are not
/// reused while the engine runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NotificationId(pub u64);

/// Where [`Ui::notify`](crate::engine::Ui::notify) sends a notification; see
/// [`Engine::set_notification_route`](crate::engine::Engine::set_notification_route).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum NotificationRoute {
    /// A toast while the window has the keyboard focus, and the system's notification while it
    /// is hidden, minimized, or behind another application.
    #[default]
    Automatic,
    /// Always a toast, drawn by Pushrod in the window.
    ToastsOnly,
    /// Always the system's notification, where the backend can send one; a toast elsewhere.
    SystemOnly,
}

/// A message for [`Ui::notify`](crate::engine::Ui::notify): a title, a body, and optionally an
/// icon and actions.
///
/// Shown as the system's notification, the title is the first line (usually the application's
/// name) and the body the message under it.  Shown as a toast, which has one line, only the
/// body is shown, or the title when the body is empty.
///
/// # Examples
///
/// ```rust
/// use pushrod::action::ActionId;
/// use pushrod::desktop::notify::Notification;
///
/// let open = ActionId(7);
/// let notification = Notification::new("Sync Tool", "Sync finished").action(open);
///
/// assert_eq!(notification.title, "Sync Tool");
/// assert_eq!(notification.toast_text(), "Sync finished");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Notification {
    /// The first line: usually the application's name, such as `"Sync Tool"`.
    pub title: String,
    /// The message: `"Sync finished"`.
    pub body: String,
    /// A PNG file shown with the system's notification, or `None` for the application's own
    /// icon.  macOS always shows the application's icon.  Toasts show no icon.
    pub icon: Option<PathBuf>,
    /// Registered actions offered as buttons, where the system shows buttons (Linux desktops
    /// and Windows do; macOS shows none here).  A toast offers the first one.  Unknown and
    /// disabled actions are left out.
    pub actions: Vec<ActionId>,
}

impl Notification {
    /// Creates a notification with no icon of its own and no actions.
    ///
    /// # Arguments
    ///
    /// * `title` - The first line, usually the application's name.
    /// * `body` - The message.
    ///
    /// # Returns
    ///
    /// The notification, to send with [`Ui::notify`](crate::engine::Ui::notify).
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            icon: None,
            actions: Vec::new(),
        }
    }

    /// Shows a PNG file with the system's notification instead of the application's icon.
    ///
    /// # Arguments
    ///
    /// * `path` - The PNG file.
    ///
    /// # Returns
    ///
    /// The notification, for chaining.
    #[must_use]
    pub fn icon(mut self, path: impl Into<PathBuf>) -> Self {
        self.icon = Some(path.into());
        self
    }

    /// Offers an action as a button, under the action's own label.
    ///
    /// # Arguments
    ///
    /// * `action` - A registered action.  Choosing it runs the action's callbacks.
    ///
    /// # Returns
    ///
    /// The notification, for chaining.
    #[must_use]
    pub fn action(mut self, action: ActionId) -> Self {
        self.actions.push(action);
        self
    }

    /// Returns the one line a toast shows: the body, or the title when the body is empty.
    ///
    /// # Returns
    ///
    /// The text.
    pub fn toast_text(&self) -> &str {
        if self.body.is_empty() {
            &self.title
        } else {
            &self.body
        }
    }
}

impl From<&str> for Notification {
    /// Makes a notification with only a body: `ui.notify("Sync finished")`.
    ///
    /// # Arguments
    ///
    /// * `body` - The message.
    ///
    /// # Returns
    ///
    /// The notification.
    fn from(body: &str) -> Self {
        Self::new("", body)
    }
}

impl From<String> for Notification {
    /// Makes a notification with only a body.
    ///
    /// # Arguments
    ///
    /// * `body` - The message.
    ///
    /// # Returns
    ///
    /// The notification.
    fn from(body: String) -> Self {
        Self::new("", body)
    }
}

/// Where one notification goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Destination {
    /// A toast in the window.
    Toast,
    /// The system's notification.
    System,
}

/// The boxed callback that shows a notification as a toast; see
/// [`Engine::on_notification_toast`](crate::engine::Engine::on_notification_toast).
pub(crate) type ToastPresenter<S> = Box<dyn FnMut(&mut Ui<S>, &Notification) -> bool>;

/// One engine's notification setting, the notifications waiting to be delivered, and the
/// system notifications recently sent.
#[derive(Debug, Default)]
pub(crate) struct Notifications {
    /// Where notifications go.
    pub(crate) route: NotificationRoute,
    /// Whether the backend sends system notifications, as it said when the loop started.
    pub(crate) available: bool,
    /// The last ID given out.
    last_id: u64,
    /// The notifications to deliver, in the order they were sent.
    pub(crate) pending: VecDeque<(NotificationId, Notification)>,
    /// When each recent system notification was sent, oldest first.
    sent: VecDeque<Instant>,
}

impl Notifications {
    /// Queues a notification for delivery once the current callback has returned.
    ///
    /// # Arguments
    ///
    /// * `notification` - The notification.
    ///
    /// # Returns
    ///
    /// Its new ID.
    pub(crate) fn queue(&mut self, notification: Notification) -> NotificationId {
        self.last_id += 1;

        let id = NotificationId(self.last_id);

        self.pending.push_back((id, notification));
        id
    }

    /// Decides where a notification goes now.
    ///
    /// # Arguments
    ///
    /// * `window_active` - Whether the window has the keyboard focus.
    /// * `now` - The current time, for the rate limit.
    ///
    /// # Returns
    ///
    /// The destination.
    pub(crate) fn destination(&mut self, window_active: bool, now: Instant) -> Destination {
        let wants_system = match self.route {
            NotificationRoute::ToastsOnly => false,
            NotificationRoute::SystemOnly => true,
            NotificationRoute::Automatic => !window_active,
        };

        if wants_system && self.available && self.under_limit(now) {
            Destination::System
        } else {
            Destination::Toast
        }
    }

    /// Notes that a system notification was sent, for the rate limit.
    ///
    /// # Arguments
    ///
    /// * `now` - When it was sent.
    pub(crate) fn record_sent(&mut self, now: Instant) {
        self.sent.push_back(now);
    }

    /// Forgets sends older than [`RATE_WINDOW`] and returns whether another may be sent.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    ///
    /// # Returns
    ///
    /// `true` if fewer than [`RATE_LIMIT`] were sent in the last [`RATE_WINDOW`].
    fn under_limit(&mut self, now: Instant) -> bool {
        while self
            .sent
            .front()
            .is_some_and(|sent| now.saturating_duration_since(*sent) >= RATE_WINDOW)
        {
            self.sent.pop_front();
        }

        self.sent.len() < RATE_LIMIT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds the state with a route and system notifications available or not.
    fn notifications(route: NotificationRoute, available: bool) -> Notifications {
        Notifications {
            route,
            available,
            ..Notifications::default()
        }
    }

    #[test]
    fn automatic_uses_a_toast_while_the_window_has_the_focus() {
        let mut n = notifications(NotificationRoute::Automatic, true);
        let now = Instant::now();

        assert_eq!(n.destination(true, now), Destination::Toast);
        assert_eq!(n.destination(false, now), Destination::System);
    }

    #[test]
    fn a_route_forces_either_destination() {
        let now = Instant::now();

        let mut toasts = notifications(NotificationRoute::ToastsOnly, true);
        assert_eq!(toasts.destination(false, now), Destination::Toast);

        let mut system = notifications(NotificationRoute::SystemOnly, true);
        assert_eq!(system.destination(true, now), Destination::System);
    }

    #[test]
    fn without_system_notifications_every_notification_is_a_toast() {
        let now = Instant::now();

        for route in [
            NotificationRoute::Automatic,
            NotificationRoute::SystemOnly,
            NotificationRoute::ToastsOnly,
        ] {
            assert_eq!(
                notifications(route, false).destination(false, now),
                Destination::Toast
            );
        }
    }

    #[test]
    fn past_the_rate_limit_a_notification_is_a_toast_until_the_window_passes() {
        let mut n = notifications(NotificationRoute::SystemOnly, true);
        let start = Instant::now();

        for _ in 0..RATE_LIMIT {
            assert_eq!(n.destination(true, start), Destination::System);
            n.record_sent(start);
        }

        assert_eq!(n.destination(true, start), Destination::Toast);
        assert_eq!(
            n.destination(true, start + RATE_WINDOW),
            Destination::System
        );
    }

    #[test]
    fn ids_count_up_and_notifications_wait_in_order() {
        let mut n = Notifications::default();
        let first = n.queue(Notification::from("one"));
        let second = n.queue(Notification::from("two".to_string()));

        assert_eq!(first, NotificationId(1));
        assert_eq!(second, NotificationId(2));
        assert_eq!(n.pending.len(), 2);
        assert_eq!(n.pending[0].1.body, "one");
    }

    #[test]
    fn a_toast_shows_the_body_or_the_title_when_there_is_no_body() {
        assert_eq!(Notification::new("App", "Done").toast_text(), "Done");
        assert_eq!(Notification::new("App", "").toast_text(), "App");
    }

    #[test]
    fn the_builder_sets_the_icon_and_the_actions() {
        let n = Notification::new("App", "Done")
            .icon("/tmp/icon.png")
            .action(ActionId(1))
            .action(ActionId(2));

        assert_eq!(n.icon, Some(PathBuf::from("/tmp/icon.png")));
        assert_eq!(n.actions, vec![ActionId(1), ActionId(2)]);
    }
}
