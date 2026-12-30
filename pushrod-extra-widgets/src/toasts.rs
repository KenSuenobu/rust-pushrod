// Toast Notifications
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

//! # Toast notifications
//!
//! Short-lived messages in a corner of the window, with an optional action such as Undo, that
//! stack and clear themselves.
//!
//! ```text
//!  +--------------------------- window ----------------------------+
//!  |                                                               |
//!  |                      |#| Disk almost full                  × ||
//!  |                      |#| Contact deleted            Undo   × ||
//!  +---------------------------------------------------------------+
//! ```
//!
//! Add one [`ToastHost`] to the window, call [`ToastCallbacks::install_toasts`] once, and show a
//! toast from any callback with [`ToastUi::toast`]:
//!
//! - **It clears itself** after 5 seconds, or 10 with an action ([`Toast::timeout`] changes it).
//!   The time stands still while the pointer is over the toast or the keyboard focus is in it.
//! - **Several stack**, the newest at the bottom.  Past the most shown at once
//!   ([`ToastHost::max`], 3 unless changed) the oldest leaves.
//! - **An action** ([`Toast::action`]) is a Pushrod [action](pushrod::action): choosing it runs
//!   the action's own callbacks, then closes the toast.
//! - **The keyboard** reaches the newest toast with F8 ([`ToastHost::shortcut`] changes it).  Tab
//!   moves on, Return or Space chooses, and Escape closes the toast; the focus then goes back
//!   to where it was.
//! - **Screen readers** read a toast's text when it appears, without the focus moving.
//! - **It slides in** from the side of the window, or appears at once with reduced motion.
//!
//! The kind ([`ToastKind`]) only colors the bar on the toast's edge, so the text must say what
//! happened by itself.  Each toast has one line; keep it short.  A longer text is cut with an
//! ellipsis on screen, and read in full by a screen reader.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Shown: ui.toast (ToastShown)
//!     Shown --> Paused: pointer over it, or focus in it
//!     Paused --> Shown: pointer and focus leave
//!     Shown --> [*]: timeout, or a newer toast needs the room (ToastClosed)
//!     Paused --> [*]: ×, Escape, or its action (ToastClosed)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::action::Action;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::toasts::{Toast, ToastCallbacks, ToastHost, ToastKind, ToastUi};
//!
//! let mut engine: Engine<u32> = Engine::new(size(640, 400), 30);
//! let host = engine.add_widget(ToastHost::new());
//! let undo = engine.add_action(Action::new("_Undo"));
//! let delete = engine.add_action(Action::new("Delete"));
//!
//! engine.install_toasts(host);
//! engine.on_action(undo, |deleted, _ui| *deleted -= 1);
//! engine.on_action(delete, move |deleted, ui| {
//!     *deleted += 1;
//!     ui.toast(Toast::new("Contact deleted").action(undo));
//!     ui.toast(Toast::new("Disk almost full").kind(ToastKind::Warning));
//! });
//! ```

use std::collections::VecDeque;
use std::time::Duration;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::action::{Action, ActionId, Shortcut};
use pushrod::animation::{AnimationId, DEFAULT_DURATION, Easing};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, EngineEventKind, Event, EventCtx, EventKind, EventMask, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_int, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};

/// A toast's width and height; a narrow window makes it narrower.
const WIDTH: u32 = 290;
const HEIGHT: u32 = 40;

/// The space between a toast and the side of the window, and the top or bottom of it.
const SIDE_MARGIN: i32 = 10;
const END_MARGIN: i32 = 20;

/// The space between two toasts.
const GAP: i32 = 8;

/// The width of the colored bar on a toast's edge.
const BAR: u32 = 4;

/// Where the text starts.
const TEXT_X: i32 = 14;

/// Where the × and the action end, from the toast's right edge.
const CLOSE_RIGHT: i32 = 2;
const ACTION_RIGHT: i32 = 33;

/// The width of the × button, and the height of it and the action.
const CLOSE_WIDTH: u32 = 24;
const BUTTON_HEIGHT: u32 = 24;

/// The widest an action gets.
const MAX_ACTION_WIDTH: u32 = 140;

/// About how many pixels a character of the action's label is wide.
const CHARACTER: u32 = 8;

/// The color of the ×.
const DARK: Color = Color::RGB(90, 90, 90);

/// How many toasts show at once unless [`ToastHost::max`] changes it.
const DEFAULT_MAX: usize = 3;

/// How long a toast stays, without and with an action.
const TIMEOUT: Duration = Duration::from_secs(5);
const ACTION_TIMEOUT: Duration = Duration::from_secs(10);

/// The list of a host's parts, and a toast's parts.
const TOAST_LIST: &str = "toast";
const MESSAGE_PART: &str = "message";
const ACTION_PART: &str = "action";
const CLOSE_PART: &str = "close";

/// The properties a form file can give a host.
pub(crate) const PROPERTY_NAMES: [&str; 2] = ["corner", "max"];

/// The events a host emits, for the registry.
pub(crate) const TOAST_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ToastShown",
        "A toast appeared.",
        EventKind::Custom,
        &[PayloadField::new("id", "ToastId")],
    )
    .with_callback("on_toast_shown"),
    EventInfo::new(
        "ToastAction",
        "A toast's action was chosen; the action's own callbacks run.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "ToastId"),
            PayloadField::new("action", "ActionId"),
        ],
    ),
    EventInfo::new(
        "ToastClosed",
        "A toast went away.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "ToastId"),
            PayloadField::new("reason", "ToastCloseReason"),
        ],
    )
    .default_event()
    .with_callback("on_toast_closed"),
];

/// Names one toast, from [`ToastUi::toast`] until its [`ToastClosed`].  Numbers are not reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ToastId(pub u64);

/// What a toast is about: the color of the bar on its edge.  The text must say it too, since not
/// everyone sees the color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ToastKind {
    /// Something happened: a black bar.
    #[default]
    Info,
    /// Something worked: a green bar.
    Success,
    /// Something needs attention soon: a yellow bar.
    Warning,
    /// Something failed: a red bar.
    Error,
}

impl ToastKind {
    /// Returns the color of the bar.
    fn color(self) -> Color {
        match self {
            Self::Info => Color::BLACK,
            Self::Success => Color::RGB(70, 120, 70),
            Self::Warning => Color::RGB(204, 160, 0),
            Self::Error => Color::ERROR,
        }
    }
}

/// The corner of the window toasts stack in.  A right-to-left window doesn't swap left and right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ToastCorner {
    /// The upper left-hand corner.
    TopLeft,
    /// The upper right-hand corner.
    TopRight,
    /// The lower left-hand corner.
    BottomLeft,
    /// The lower right-hand corner.
    #[default]
    BottomRight,
}

impl ToastCorner {
    /// Every corner, with its name in a form file.
    const NAMES: [(Self, &str); 4] = [
        (Self::TopLeft, "top_left"),
        (Self::TopRight, "top_right"),
        (Self::BottomLeft, "bottom_left"),
        (Self::BottomRight, "bottom_right"),
    ];

    /// Returns the corner's name in a form file.
    fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(corner, _)| *corner == self)
            .map_or("", |(_, name)| name)
    }

    /// Reads a corner from its name in a form file, in any case.
    fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(_, known)| known.eq_ignore_ascii_case(name))
            .map(|(corner, _)| *corner)
    }

    /// Returns whether the corner is on the left.
    fn is_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    /// Returns whether the corner is at the top.
    fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }
}

/// Why a toast went away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToastCloseReason {
    /// Its time was up.
    Timeout,
    /// The user closed it, with × or Escape.
    Dismissed,
    /// It was the oldest, and a newer toast needed the room.
    Replaced,
    /// The user chose its action.
    Action,
}

/// Payload of the custom event posted when a toast appears.  Receive it with
/// [`ToastCallbacks::on_toast_shown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToastShown {
    /// The toast.
    pub id: ToastId,
}

/// Payload of the custom event posted when a toast's action is chosen.
/// [`ToastCallbacks::install_toasts`] answers it by running the action, so an application
/// normally registers a callback on the action instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToastAction {
    /// The toast.
    pub id: ToastId,
    /// Its action.
    pub action: ActionId,
}

/// Payload of the custom event posted when a toast goes away.  Receive it with
/// [`ToastCallbacks::on_toast_closed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToastClosed {
    /// The toast.
    pub id: ToastId,
    /// Why it went away.
    pub reason: ToastCloseReason,
}

/// A message to show with [`ToastUi::toast`].  A plain string is a toast too: `ui.toast("Saved")`.
///
/// # Examples
///
/// ```rust
/// use std::time::Duration;
/// use pushrod_extra_widgets::toasts::{Toast, ToastKind};
///
/// let toast = Toast::new("Upload failed")
///     .kind(ToastKind::Error)
///     .timeout(Duration::from_secs(8));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    /// What it says.
    text: String,
    /// What it is about.
    kind: ToastKind,
    /// The action it offers.
    action: Option<ActionId>,
    /// How long it stays; `None` for the default.
    timeout: Option<Duration>,
}

impl Toast {
    /// Creates an [`Info`](ToastKind::Info) toast with no action.
    ///
    /// # Arguments
    ///
    /// * `text` - What it says, in one short line.
    ///
    /// # Returns
    ///
    /// The toast, to show with [`ToastUi::toast`].
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ToastKind::default(),
            action: None,
            timeout: None,
        }
    }

    /// Sets what the toast is about.
    ///
    /// # Arguments
    ///
    /// * `kind` - The kind, which colors the bar on the toast's edge.
    ///
    /// # Returns
    ///
    /// The toast, for chaining.
    #[must_use]
    pub fn kind(mut self, kind: ToastKind) -> Self {
        self.kind = kind;
        self
    }

    /// Offers an action, such as Undo, beside the text, under the action's own label.
    ///
    /// # Arguments
    ///
    /// * `action` - A registered action; an unknown or disabled one is left out, and so is one
    ///   disabled while the toast shows.
    ///
    /// # Returns
    ///
    /// The toast, for chaining.
    #[must_use]
    pub fn action(mut self, action: ActionId) -> Self {
        self.action = Some(action);
        self
    }

    /// Sets how long the toast stays.  Give people time to read it.
    ///
    /// # Arguments
    ///
    /// * `timeout` - The time, not counting while the toast is paused; 5 seconds by default, or
    ///   10 with an action.
    ///
    /// # Returns
    ///
    /// The toast, for chaining.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }
}

impl From<&str> for Toast {
    /// Makes a toast of a text.
    ///
    /// # Arguments
    ///
    /// * `text` - What it says.
    ///
    /// # Returns
    ///
    /// The toast.
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Toast {
    /// Makes a toast of a text.
    ///
    /// # Arguments
    ///
    /// * `text` - What it says.
    ///
    /// # Returns
    ///
    /// The toast.
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

/// Shows toasts from a callback.
pub trait ToastUi {
    /// Shows a toast in the window's [`ToastHost`].
    ///
    /// # Arguments
    ///
    /// * `toast` - The toast, or just its text.
    ///
    /// # Returns
    ///
    /// The toast's ID, or `None` if the window has no `ToastHost`.
    fn toast(&mut self, toast: impl Into<Toast>) -> Option<ToastId>;
}

impl<S> ToastUi for Ui<'_, S> {
    /// See [`ToastUi::toast`].
    ///
    /// # Arguments
    ///
    /// * `toast` - The toast, or just its text.
    ///
    /// # Returns
    ///
    /// The toast's ID, or `None` if the window has no `ToastHost`.
    fn toast(&mut self, toast: impl Into<Toast>) -> Option<ToastId> {
        let toast = toast.into();
        let action = toast
            .action
            .and_then(|id| self.action(id))
            .filter(|action| action.enabled)
            .map(|action| (action.id, action.label.clone()));
        let cache = self.widgets();
        let host = (0..cache.len() as WidgetId).find(|&id| cache.get_as::<ToastHost>(id).is_some());

        host.and_then(|host| ToastHost::show(cache, host, toast, action))
    }
}

/// Connects toasts to an [`Engine`].
pub trait ToastCallbacks<S> {
    /// Makes a toast's action run, and registers the shortcut that moves the focus to the newest
    /// toast (F8 unless [`ToastHost::shortcut`] changed it).  Call it once, after adding the host
    /// to the window; a second call changes nothing.
    ///
    /// It also shows notifications from `ui.notify` (see [`pushrod::desktop::notify`]) as
    /// toasts while the window has the focus: the notification's body, or its title when it has
    /// no body, with its first action.
    ///
    /// # Arguments
    ///
    /// * `host` - The host.
    ///
    /// # Returns
    ///
    /// The ID of the action that moves the focus, for a menu item.
    fn install_toasts(&mut self, host: WidgetId) -> ActionId;

    /// Registers a callback that runs each time a toast appears.
    ///
    /// # Arguments
    ///
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the toast.
    fn on_toast_shown<F>(&mut self, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, ToastId) + 'static;

    /// Registers a callback that runs each time a toast goes away.
    ///
    /// # Arguments
    ///
    /// * `callback` - Called with the application state, a [`Ui`] handle, the toast, and why it
    ///   went away.
    fn on_toast_closed<F>(&mut self, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, ToastId, ToastCloseReason) + 'static;
}

impl<S: 'static> ToastCallbacks<S> for Engine<S> {
    /// See [`ToastCallbacks::install_toasts`].
    ///
    /// # Arguments
    ///
    /// * `host` - The host.
    ///
    /// # Returns
    ///
    /// The ID of the action that moves the focus.
    fn install_toasts(&mut self, host: WidgetId) -> ActionId {
        let known = self.widgets().get_as::<ToastHost>(host);

        if let Some(installed) = known.and_then(|host| host.focus_action) {
            return installed;
        }

        let shortcut = known.map_or_else(default_shortcut, |host| host.shortcut);
        let focus = self.add_action(Action::new("Go to Notification").shortcut(shortcut));

        if let Some(host) = self.widgets().get_as_mut::<ToastHost>(host) {
            host.focus_action = Some(focus);
        }

        self.on_action(focus, move |_state, ui| {
            ToastHost::focus_newest(ui.widgets(), host);
        });
        self.on_custom::<ToastAction, _>(|_state, ui, _source, chosen| {
            ui.trigger_action(chosen.action);
        });
        self.on_notification_toast(|ui, notification| {
            let mut toast = Toast::new(notification.toast_text());

            if let Some(action) = notification.actions.first() {
                toast = toast.action(*action);
            }

            ui.toast(toast).is_some()
        });
        self.on_engine_event_filtered(
            &[EngineEventKind::ActionChanged],
            move |_state, ui, event| {
                if let EngineEvent::ActionChanged { action } = event
                    && ui.action(*action).is_some_and(|action| !action.enabled)
                {
                    ToastHost::withdraw(ui.widgets(), host, *action);
                }
            },
        );

        focus
    }

    /// See [`ToastCallbacks::on_toast_shown`].
    ///
    /// # Arguments
    ///
    /// * `callback` - The callback.
    fn on_toast_shown<F>(&mut self, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, ToastId) + 'static,
    {
        self.on_custom::<ToastShown, _>(move |state, ui, _source, shown| {
            callback(state, ui, shown.id);
        });
    }

    /// See [`ToastCallbacks::on_toast_closed`].
    ///
    /// # Arguments
    ///
    /// * `callback` - The callback.
    fn on_toast_closed<F>(&mut self, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, ToastId, ToastCloseReason) + 'static,
    {
        self.on_custom::<ToastClosed, _>(move |state, ui, _source, closed| {
            callback(state, ui, closed.id, closed.reason);
        });
    }
}

/// Returns the shortcut that moves the focus to the newest toast unless the host changes it: F8.
fn default_shortcut() -> Shortcut {
    Shortcut::new(Key::F(8), Modifiers::empty())
}

/// A toast's action and its label.
type Offer = (ActionId, String);

/// A card and its parts.  Cards are used again, because the IDs of removed widgets are not.
#[derive(Debug, Clone, Copy)]
struct Slot {
    /// The card and its two buttons.
    card: WidgetId,
    action: WidgetId,
    close: WidgetId,
}

impl Slot {
    /// Returns whether a widget is the card or one of its buttons.
    fn holds(&self, id: WidgetId) -> bool {
        [self.card, self.action, self.close].contains(&id)
    }
}

/// A toast on screen.
#[derive(Debug)]
struct Shown {
    /// The toast.
    id: ToastId,
    /// The card showing it.
    slot: Slot,
    /// Its action.
    action: Option<ActionId>,
    /// Where the card slides or has slid to, once it has been placed.
    x: Option<i32>,
    /// The slide.
    slide: Option<AnimationId>,
}

/// Shows the window's toasts, stacked in a corner.  See the [module documentation](self).
///
/// Add one to the window, as a child of the root.  It takes no room itself: each toast is a part
/// (`"toast:0"`, `"toast:1"`), drawn above the window's content, with the parts `"message"`,
/// `"action"`, and `"close"`.
#[derive(Debug)]
pub struct ToastHost {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The cards, in use or not.
    parts: PartList,
    /// The corner the toasts stack in.
    corner: ToastCorner,
    /// How many show at once, at least 1.
    max: usize,
    /// The shortcut that moves the focus to the newest toast.
    shortcut: Shortcut,
    /// The action with that shortcut, once installed.
    focus_action: Option<ActionId>,
    /// The number of the next toast.
    next_id: u64,
    /// Toasts waiting for [`Composite::sync_parts`], with the action's ID and label.
    waiting: Vec<(ToastId, Toast, Option<Offer>)>,
    /// The toasts on screen, oldest first.
    shown: Vec<Shown>,
    /// The cards not in use, the one used longest ago first.
    free: VecDeque<Slot>,
    /// What had the focus before a toast did.
    focus_before: Option<WidgetId>,
}

impl Default for ToastHost {
    /// Creates a host in the lower right-hand corner.
    ///
    /// # Returns
    ///
    /// The host.
    fn default() -> Self {
        Self::new()
    }
}

impl ToastHost {
    /// Creates a host that shows up to three toasts in the lower right-hand corner.
    ///
    /// # Returns
    ///
    /// The host.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, 0));

        // The window's size places the toasts; the focus is tracked to give it back.
        core.set_event_mask(EventMask::WINDOW | EventMask::ENGINE);

        Self {
            core,
            parts: PartList::new(),
            corner: ToastCorner::default(),
            max: DEFAULT_MAX,
            shortcut: default_shortcut(),
            focus_action: None,
            next_id: 1,
            waiting: Vec::new(),
            shown: Vec::new(),
            free: VecDeque::new(),
            focus_before: None,
        }
    }

    /// Sets the corner the toasts stack in.
    ///
    /// # Arguments
    ///
    /// * `corner` - The corner; the lower right-hand one by default.
    ///
    /// # Returns
    ///
    /// The host, for chaining.
    #[must_use]
    pub fn corner(mut self, corner: ToastCorner) -> Self {
        self.corner = corner;
        self
    }

    /// Sets how many toasts show at once; one more makes the oldest leave.
    ///
    /// # Arguments
    ///
    /// * `max` - The number; 3 by default, and 0 counts as 1.
    ///
    /// # Returns
    ///
    /// The host, for chaining.
    #[must_use]
    pub fn max(mut self, max: usize) -> Self {
        self.max = max.max(1);
        self
    }

    /// Sets the shortcut that moves the focus to the newest toast.  Takes effect when
    /// [`ToastCallbacks::install_toasts`] is called.
    ///
    /// # Arguments
    ///
    /// * `shortcut` - The shortcut; F8 by default.
    ///
    /// # Returns
    ///
    /// The host, for chaining.
    #[must_use]
    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = shortcut;
        self
    }

    /// Shows a toast.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `host` - The host.
    /// * `toast` - The toast.
    /// * `action` - Its action's ID and label.
    ///
    /// # Returns
    ///
    /// The toast's ID, or `None` if `host` is not a host.
    fn show(
        cache: &mut WidgetCache,
        host: WidgetId,
        toast: Toast,
        action: Option<Offer>,
    ) -> Option<ToastId> {
        let widget = cache.get_as::<ToastHost>(host)?;

        // A part can't be added while the parts are being synced, so make room here.  One card
        // more than the most shown lets a new toast appear on another card than the one leaving.
        if widget.free.is_empty() {
            let name = format!("{TOAST_LIST}:{}", widget.parts.len());
            let card = cache.add_part(host, name, Box::new(Card::new())).ok()?;
            let slot = Slot {
                card,
                action: cache.part(card, ACTION_PART)?,
                close: cache.part(card, CLOSE_PART)?,
            };

            cache.get_as_mut::<ToastHost>(host)?.free.push_back(slot);
        }

        let widget = cache.get_as_mut::<ToastHost>(host)?;
        let id = ToastId(widget.next_id);

        widget.next_id += 1;
        widget.waiting.push((id, toast, action));
        cache.arrange_parts(host).ok()?;

        Some(id)
    }

    /// Moves the focus to the newest toast's action, or its × when it has none.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `host` - The host.
    fn focus_newest(cache: &mut WidgetCache, host: WidgetId) {
        let Some(newest) = cache
            .get_as::<ToastHost>(host)
            .and_then(|host| host.shown.last())
        else {
            return;
        };
        let button = match newest.action {
            Some(_) => newest.slot.action,
            None => newest.slot.close,
        };

        if cache.set_focus(button) {
            // The button is in no group, so this moves nothing: it tells the cache that the
            // keyboard is in use, which shows the focus outline.
            cache.focus_in_group(true);
        }
    }

    /// Takes a disabled action off the toasts that offer it.  The toasts stay, with their ×.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `host` - The host.
    /// * `action` - The action.
    fn withdraw(cache: &mut WidgetCache, host: WidgetId, action: ActionId) {
        let Some(widget) = cache.get_as_mut::<ToastHost>(host) else {
            return;
        };
        let mut slots = Vec::new();

        for shown in &mut widget.shown {
            if shown.action == Some(action) {
                shown.action = None;
                slots.push(shown.slot);
            }
        }

        for slot in slots {
            if cache.focused() == Some(slot.action) {
                cache.set_focus(slot.close);
            }

            if let Some(card) = cache.get_as_mut::<Card>(slot.card) {
                card.label = None;
            }

            // Arranging fails only when the card is gone; there is then nothing to change.
            let _ = cache.arrange_parts(slot.card);
        }
    }

    /// Returns whether a widget is a toast or a button on one.
    fn holds(&self, id: WidgetId) -> bool {
        self.shown.iter().any(|shown| shown.slot.holds(id))
            || self.free.iter().any(|slot| slot.holds(id))
    }

    /// Puts a waiting toast on a free card.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`ToastShown`].
    /// * `id` - The toast's ID.
    /// * `toast` - The toast.
    /// * `action` - Its action's ID and label.
    fn open(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        id: ToastId,
        toast: Toast,
        action: Option<Offer>,
    ) {
        let Some(slot) = self.free.pop_front() else {
            return;
        };
        let (action, label) = match action {
            Some((action, label)) => (Some(action), Some(label)),
            None => (None, None),
        };

        if let Some(card) = cache.get_as_mut::<Card>(slot.card) {
            card.start(toast, label);
        }

        self.shown.push(Shown {
            id,
            slot,
            action,
            x: None,
            slide: None,
        });
        ctx.post(EventTarget::ApplicationOnly, ToastShown { id });
    }

    /// Takes a toast off the screen.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts [`ToastClosed`], after [`ToastAction`] when its action was chosen.
    /// * `index` - The toast's position, from the oldest.
    /// * `reason` - Why it goes.
    fn close(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        index: usize,
        reason: ToastCloseReason,
    ) {
        let Shown {
            id, slot, action, ..
        } = self.shown.remove(index);

        if cache.focused().is_some_and(|focused| slot.holds(focused))
            && !self
                .focus_before
                .take()
                .is_some_and(|before| cache.set_focus(before))
        {
            cache.clear_focus();
        }

        if let Some(card) = cache.get_mut(slot.card) {
            card.set_hidden(true);
        }

        self.free.push_back(slot);

        if let (ToastCloseReason::Action, Some(action)) = (reason, action) {
            ctx.post(EventTarget::ApplicationOnly, ToastAction { id, action });
        }

        ctx.post(EventTarget::ApplicationOnly, ToastClosed { id, reason });
    }

    /// Puts the toasts where they belong; a new one slides in from the side of the window.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    fn place(&mut self, cache: &mut WidgetCache) {
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(size(0, 0), |root| root.get_size());
        // The host is out of the cache here, so its own origin is added to its parent's.
        let parent = cache.absolute_origin(self.get_parent());
        let origin = point(
            parent.x + self.get_origin().x,
            parent.y + self.get_origin().y,
        );
        let count = self.shown.len();
        let bounds = card_size(window);
        let pointer = cache.pointer_position();

        for (index, shown) in self.shown.iter_mut().enumerate() {
            let card = shown.slot.card;
            let rect = placed(window, self.corner, index, count);
            let (x, y) = (rect.x - origin.x, rect.y - origin.y);
            let first = shown.x.is_none();
            let moved = shown.x != Some(x);

            if moved && let Some(slide) = shown.slide.take() {
                cache.cancel_animation(slide);
            }

            shown.x = Some(x);

            if let Some(widget) = cache.get_as_mut::<Card>(card) {
                let outside = if self.corner.is_left() {
                    -(bounds.w as i32)
                } else {
                    window.w as i32
                };
                let from = if first {
                    outside - origin.x
                } else if moved {
                    x
                } else {
                    widget.get_origin().x
                };

                widget.set_origin(point(from, y));
                widget.set_size(bounds);
                widget.set_hidden(false);
                // The cache reports the pointer leaving only when the mouse moves.
                widget.set_moved_away(pointer.is_some_and(|at| !rect.contains(at.x, at.y)));
            }

            // Arranging fails only when the card is gone; there is then nothing to place.
            let _ = cache.arrange_parts(card);

            if first {
                shown.slide = cache
                    .animate(card, "x", f64::from(x), DEFAULT_DURATION, Easing::EaseOut)
                    .ok();
            }

            // The time starts, and goes on if the host was hidden for a while.
            cache.request_animation(card);
        }
    }
}

/// Returns a toast's size in a window: narrower than usual when the window is.
fn card_size(window: Size) -> Size {
    size(
        WIDTH.min(window.w.saturating_sub(2 * SIDE_MARGIN as u32)),
        HEIGHT,
    )
}

/// Returns where a toast goes in a window.
///
/// # Arguments
///
/// * `window` - The window's size.
/// * `corner` - The corner the toasts stack in.
/// * `index` - The toast's position, from the oldest.
/// * `count` - How many toasts there are.
fn placed(window: Size, corner: ToastCorner, index: usize, count: usize) -> Rect {
    let card = card_size(window);
    let step = card.h as i32 + GAP;
    let x = if corner.is_left() {
        SIDE_MARGIN
    } else {
        window.w as i32 - SIDE_MARGIN - card.w as i32
    };
    let y = if corner.is_top() {
        END_MARGIN + index as i32 * step
    } else {
        window.h as i32 - END_MARGIN - card.h as i32 - (count - 1 - index) as i32 * step
    };

    Rect::new(x, y, card.w, card.h)
}

impl Widget for ToastHost {
    /// Returns the host's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the host's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the core properties, `corner`, and `max`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.extend([
            Property::text("corner", self.corner.name()),
            Property::int("max", self.max as i64),
        ]);
        list
    }

    /// Sets a property by name; the host's own, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if there is no such property or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "corner" => {
                let corner =
                    ToastCorner::from_name(expect_text(name, value)?).ok_or_else(|| {
                        Error::property(
                            name,
                            "must be top_left, top_right, bottom_left, or bottom_right",
                        )
                    })?;

                self.request_arrange_parts();
                track(self, |host| host.corner = corner)
            }
            "max" => {
                let max = usize::try_from(expect_int(name, value)?)
                    .ok()
                    .filter(|max| *max > 0)
                    .ok_or_else(|| Error::property(name, "must be at least 1"))?;

                self.request_arrange_parts();
                track(self, |host| host.max = max)
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Draws nothing: the toasts draw themselves.
    ///
    /// # Arguments
    ///
    /// * `_p` - The painter.
    fn paint(&self, _p: &mut dyn Painter) {}

    /// Follows the window's size, and remembers what had the focus before a toast.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - Not used.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::WindowResized { .. } => self.request_arrange_parts(),
            Event::Engine(EngineEvent::FocusChanged {
                old: Some(old),
                new: Some(new),
            }) if self.holds(*new) && !self.holds(*old) => self.focus_before = Some(*old),
            _ => {}
        }

        Propagation::Continue
    }

    /// Returns the host as a [`Composite`].
    ///
    /// # Returns
    ///
    /// The host.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the host as a mutable [`Composite`].
    ///
    /// # Returns
    ///
    /// The host.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ToastHost {
    /// Creates nothing: a card is added when a toast needs one.
    ///
    /// # Arguments
    ///
    /// * `_parts` - Not used.
    fn build(&mut self, _parts: &mut PartsBuilder) {}

    /// Returns the cards.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the cards for modification.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Closes the toasts that are done, shows the waiting ones, and places them all.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts the events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        while let Some((index, reason)) =
            self.shown.iter().enumerate().find_map(|(index, shown)| {
                let card = cache.get_as::<Card>(shown.slot.card)?;

                Some((index, card.done?))
            })
        {
            self.close(cache, ctx, index, reason);
        }

        for (id, toast, action) in std::mem::take(&mut self.waiting) {
            self.open(cache, ctx, id, toast, action);
        }

        while self.shown.len() > self.max {
            self.close(cache, ctx, 0, ToastCloseReason::Replaced);
        }

        self.place(cache);
    }

    /// Hears a card say that it is done.
    ///
    /// # Arguments
    ///
    /// * `_part` - The card.
    /// * `event` - What it emitted.
    /// * `_ctx` - Not used.
    fn handle_part_event(&mut self, _part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::Activated { .. }) {
            self.request_arrange_parts();
        }
    }
}

/// One toast on screen: its text, its action, and its ×.  It counts its own time.
#[derive(Debug)]
struct Card {
    core: WidgetCore,
    parts: PartList,
    text: String,
    kind: ToastKind,
    /// The action's label, or `None` without an action.
    label: Option<String>,
    /// The time left.
    remaining: Duration,
    /// Whether the time runs: the first tick only starts it, since the frame before may have
    /// been long ago.
    primed: bool,
    /// The card or the part the pointer is over.
    hovered: Option<WidgetId>,
    /// Whether the card has moved from under the pointer, which `hovered` doesn't know yet.
    moved_away: bool,
    /// Whether the focus is in the card.
    focused: bool,
    /// Why the card is done, once it is.
    done: Option<ToastCloseReason>,
}

impl Card {
    /// Creates a hidden card with nothing on it.
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, HEIGHT));

        core.set_event_mask(
            EventMask::HOVER | EventMask::KEYBOARD | EventMask::TIMER | EventMask::ENGINE,
        );

        let mut card = Self {
            core,
            parts: PartList::new(),
            text: String::new(),
            kind: ToastKind::default(),
            label: None,
            remaining: Duration::ZERO,
            primed: false,
            hovered: None,
            moved_away: false,
            focused: false,
            done: None,
        };

        card.set_color(Color::WHITE);
        card.set_behavior(Behavior::OVERLAY);
        card.set_hidden(true);
        card
    }

    /// Puts a toast on the card and starts its time.
    ///
    /// # Arguments
    ///
    /// * `toast` - The toast.
    /// * `label` - Its action's label.
    fn start(&mut self, toast: Toast, label: Option<String>) {
        self.remaining = toast.timeout.unwrap_or(if label.is_some() {
            ACTION_TIMEOUT
        } else {
            TIMEOUT
        });
        self.text = toast.text;
        self.kind = toast.kind;
        self.label = label;
        self.primed = false;
        self.hovered = None;
        self.moved_away = false;
        self.focused = false;
        self.done = None;
        self.set_invalidated(true);
    }

    /// Returns whether the time stands still.
    fn paused(&self) -> bool {
        (self.hovered.is_some() && !self.moved_away) || self.focused
    }

    /// Notes whether the card has moved from under the pointer.  The time then starts afresh, so
    /// that what passed while it stood still doesn't count.
    fn set_moved_away(&mut self, moved_away: bool) {
        if self.moved_away != moved_away {
            self.moved_away = moved_away;
            self.primed = false;
        }
    }

    /// Says that the card is done, once.
    fn finish(&mut self, reason: ToastCloseReason, ctx: &mut EventCtx) {
        if self.done.is_none() && !self.is_hidden() {
            self.done = Some(reason);
            ctx.emit(Event::Activated { id: self.get_id() });
        }
    }

    /// Asks for the next tick, unless the time stands still.
    fn go_on(&mut self, ctx: &mut EventCtx) {
        if self.paused() {
            self.primed = false;
        } else if self.done.is_none() && !self.is_hidden() {
            ctx.request_animation();
        }
    }

    /// Notes the pointer arriving at the card or a part, or leaving it.
    fn hover(&mut self, event: &Event, ctx: &mut EventCtx) {
        match event {
            Event::PointerEntered { id } => {
                self.hovered = Some(*id);
                self.moved_away = false;
            }
            Event::PointerExited { id } if self.hovered == Some(*id) => self.hovered = None,
            _ => return,
        }

        self.go_on(ctx);
    }
}

impl Widget for Card {
    /// Returns the shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the card to a screen reader as a group.
    ///
    /// # Returns
    ///
    /// The role.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
    }

    /// Draws the frame and the bar in the kind's color.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let bounds = self.get_size();
        let bar = Rect::new(0, 0, BAR.min(bounds.w), bounds.h);

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::border(
            p,
            bounds,
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(1),
        );
        p.fill_rect(
            if self.is_rtl() {
                mirror(bar, bounds.w)
            } else {
                bar
            },
            self.kind.color(),
        );
    }

    /// Counts the time, stops it for the pointer and the focus, and closes on Escape.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Asks for ticks, and says when the card is done.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for Escape.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::Tick { elapsed } if !self.paused() && self.done.is_none() => {
                if !self.primed {
                    self.primed = true;
                } else {
                    self.remaining = self.remaining.saturating_sub(*elapsed);
                }

                if self.remaining.is_zero() {
                    self.finish(ToastCloseReason::Timeout, ctx);
                }

                self.go_on(ctx);
            }
            Event::PointerEntered { .. } | Event::PointerExited { .. } => self.hover(event, ctx),
            Event::Engine(EngineEvent::FocusChanged { new, .. }) => {
                let focused = new.is_some_and(|id| self.parts.contains(id));

                if self.focused != focused {
                    self.focused = focused;
                    self.go_on(ctx);
                }
            }
            Event::KeyPressed {
                key: Key::Escape,
                modifiers,
                ..
            } if modifiers.is_empty() => {
                self.finish(ToastCloseReason::Dismissed, ctx);
                return Propagation::Stop;
            }
            _ => {}
        }

        Propagation::Continue
    }

    /// Returns the card as a [`Composite`].
    ///
    /// # Returns
    ///
    /// The card.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the card as a mutable [`Composite`].
    ///
    /// # Returns
    ///
    /// The card.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Card {
    /// Creates the text, the action, and the ×.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(MESSAGE_PART, Message::new());
        parts.add(ACTION_PART, ToastButton::new("", Color::BLACK));
        parts.add(CLOSE_PART, ToastButton::new("\u{D7}", DARK));
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts for modification.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Says that a right-to-left card is mirrored.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Gives the parts the toast's text and label.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `_ctx` - Not used.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        if let Some(message) = self
            .part(MESSAGE_PART)
            .and_then(|id| cache.get_as_mut::<Message>(id))
            && message.text != self.text
        {
            message.text = self.text.clone();
            message.set_invalidated(true);
        }

        if let Some(button) = self
            .part(ACTION_PART)
            .and_then(|id| cache.get_as_mut::<ToastButton>(id))
        {
            let label = self.label.as_deref().unwrap_or("");

            if button.label != label {
                button.label = label.to_string();
                button.set_invalidated(true);
            }

            button.set_hidden(self.label.is_none());
        }
    }

    /// Places the text at the start, and the action and the × at the end.
    ///
    /// # Returns
    ///
    /// Each part's place.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let width = bounds.w as i32;
        let top = (bounds.h.saturating_sub(BUTTON_HEIGHT) / 2) as i32;
        let close = Rect::new(
            width - CLOSE_RIGHT - CLOSE_WIDTH as i32,
            top,
            CLOSE_WIDTH,
            BUTTON_HEIGHT,
        );
        let mut end = close.x;
        let mut placed = Vec::new();

        if let Some(label) = &self.label {
            let action = action_width(label);

            end = width - ACTION_RIGHT - action as i32;
            placed.push((ACTION_PART, Rect::new(end, top, action, BUTTON_HEIGHT)));
        }

        let text = Rect::new(
            TEXT_X,
            1,
            (end - TEXT_X).max(0) as u32,
            bounds.h.saturating_sub(2),
        );

        placed.extend([(MESSAGE_PART, text), (CLOSE_PART, close)]);
        placed
            .into_iter()
            .filter_map(|(name, rect)| Some((self.part(name)?, rect)))
            .collect()
    }

    /// Closes the card for a chosen button, and follows the pointer over the parts.
    ///
    /// # Arguments
    ///
    /// * `part` - The part.
    /// * `event` - What it emitted.
    /// * `ctx` - Asks for ticks, and says when the card is done.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        match event {
            Event::Clicked { .. } if self.part(CLOSE_PART) == Some(part) => {
                self.finish(ToastCloseReason::Dismissed, ctx);
            }
            Event::Clicked { .. } if self.part(ACTION_PART) == Some(part) => {
                self.finish(ToastCloseReason::Action, ctx);
            }
            _ => self.hover(event, ctx),
        }
    }
}

/// Returns the width of an action's button, by an estimate of its label's.
fn action_width(label: &str) -> u32 {
    let characters = paint::parse_mnemonic(label).0.chars().count() as u32;

    ((characters + 1) * CHARACTER).min(MAX_ACTION_WIDTH)
}

/// Returns the text style of a toast's parts.
fn font(points: u16, color: Color, justify: TextJustify) -> TextStyle {
    TextStyle::new(Font::new("", points, FontStyle::NORMAL), color, justify)
}

/// A toast's text, which screen readers read when it appears.
#[derive(Debug)]
struct Message {
    core: WidgetCore,
    text: String,
}

impl Message {
    /// Creates an empty text.
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, 0));

        core.set_event_mask(EventMask::HOVER);

        let mut message = Self {
            core,
            text: String::new(),
        };

        message.set_color(Color::WHITE);
        message
    }
}

impl Widget for Message {
    /// Returns the shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the text as a label that is read aloud when it appears.
    ///
    /// # Returns
    ///
    /// The role and the text.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Label)
            .with_literal_name(&self.text)
            .with_announced(true)
    }

    /// Draws the text on one line.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let bounds = self.get_size();
        let ink = style.foreground.unwrap_or(Color::BLACK);

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::text(
            p,
            Rect::new(0, 0, bounds.w, bounds.h),
            &font(13, ink, TextJustify::Left),
            ink,
            &self.text,
            Truncate::End,
        );
    }

    /// Passes the pointer's coming and going on to the card.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits it again.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        // The card stops its time while the pointer is over any of its parts.
        if matches!(
            event,
            Event::PointerEntered { .. } | Event::PointerExited { .. }
        ) {
            ctx.emit(event.clone());
        }

        Propagation::Continue
    }
}

/// A toast's action or ×: a flat button without a frame.
#[derive(Debug)]
struct ToastButton {
    core: WidgetCore,
    label: String,
    ink: Color,
    pressed: bool,
}

impl ToastButton {
    /// Creates a button.
    fn new(label: &str, ink: Color) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, 0));

        // Set the mask first: adding a controller ORs in its own.
        core.set_event_mask(EventMask::KEYBOARD | EventMask::HOVER);
        core.add_controller(ClickController::new());

        let mut button = Self {
            core,
            label: label.to_string(),
            ink,
            pressed: false,
        };

        button.set_color(Color::WHITE);
        button.set_behavior(Behavior::FOCUSABLE);
        button
    }

    /// Returns whether the button is the ×, whose label is a drawing rather than a word.
    fn is_close(&self) -> bool {
        self.label == "\u{D7}"
    }

    /// Sets the pressed look, repainting only on a change.
    fn set_pressed(&mut self, pressed: bool) {
        if self.pressed != pressed {
            self.pressed = pressed;
            self.set_invalidated(true);
        }
    }

    /// Reports the choice.
    fn activate(&self, ctx: &mut EventCtx) {
        ctx.emit(Event::Clicked {
            id: self.get_id(),
            button: MouseButton::Left,
            count: 1,
        });
    }
}

impl Widget for ToastButton {
    /// Returns the shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the letter marked in the label.
    ///
    /// # Returns
    ///
    /// The letter, or `None`.
    fn mnemonic(&self) -> Option<char> {
        paint::mnemonic_of(&self.label)
    }

    /// Describes the button to a screen reader.
    ///
    /// # Returns
    ///
    /// The role, name, and actions.
    fn accessibility(&self) -> AccessInfo {
        let name = if self.is_close() {
            "Close"
        } else {
            &self.label
        };
        let mut info = AccessInfo::of(self, Role::Button).with_name(name);

        info.actions |= AccessActions::CLICK;
        info
    }

    /// Returns whether the focus outline must be white.
    ///
    /// # Returns
    ///
    /// `true` while pressed.
    fn focus_on_dark(&self) -> bool {
        self.pressed
    }

    /// Draws the label, inverted while pressed.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let bounds = self.get_size();
        let (fill, ink) = if self.pressed {
            (Color::BLACK, Color::WHITE)
        } else {
            (self.get_color(), self.ink)
        };
        let ink = style.foreground.unwrap_or(ink);
        let points = if self.is_close() { 14 } else { 13 };

        paint::fill(p, style.background.unwrap_or(fill));
        paint::text_with_mnemonic(
            p,
            Rect::new(0, 0, bounds.w, bounds.h),
            &font(points, ink, TextJustify::Center),
            ink,
            &self.label,
            Truncate::End,
        );
    }

    /// Chooses the button by key, mnemonic, or screen reader, and passes the pointer's coming
    /// and going on to the card.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits `Clicked`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys it handles.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            // Its mnemonic, or a screen reader.
            Event::Activated { id } if *id == self.get_id() => {
                self.activate(ctx);
                return Propagation::Continue;
            }
            Event::KeyPressed {
                key: Key::Char(' ') | Key::Return | Key::KpEnter,
                modifiers,
                repeat: false,
                ..
            } if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) => {
                self.activate(ctx);
                return Propagation::Stop;
            }
            Event::PointerEntered { .. } | Event::PointerExited { .. } => ctx.emit(event.clone()),
            _ => {}
        }

        self.feed_controllers(event, ctx);
        Propagation::Continue
    }

    /// Follows the click controller: shows the pressed look, and chooses on a click.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - Emits `Clicked`.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::ClickPressed => self.set_pressed(true),
            ControllerEvent::ClickArmed(armed) => self.set_pressed(*armed),
            ControllerEvent::Clicked { .. } => {
                self.set_pressed(false);
                self.activate(ctx);
            }
            ControllerEvent::ClickCancelled => self.set_pressed(false),
            _ => {}
        }

        Propagation::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toasts_sit_where_the_mockup_draws_them() {
        let window = size(420, 220);
        let corner = ToastCorner::BottomRight;

        assert_eq!(placed(window, corner, 0, 1), Rect::new(120, 160, 290, 40));
        assert_eq!(placed(window, corner, 0, 2), Rect::new(120, 112, 290, 40));
        assert_eq!(placed(window, corner, 1, 2), Rect::new(120, 160, 290, 40));
    }

    #[test]
    fn the_newest_is_at_the_bottom_in_every_corner() {
        for (corner, _) in ToastCorner::NAMES {
            let [old, new] = [0, 1].map(|index| placed(size(600, 400), corner, index, 2));

            assert!(old.y < new.y, "{corner:?}");
            assert_eq!(old.x < 300, corner.is_left());
            assert_eq!(old.y < 200, corner.is_top());
        }
    }

    #[test]
    fn a_narrow_window_makes_toasts_narrower() {
        let corner = ToastCorner::BottomLeft;

        assert_eq!(
            placed(size(200, 100), corner, 0, 1),
            Rect::new(10, 40, 180, 40)
        );
        assert_eq!(placed(size(5, 100), corner, 0, 1).w, 0);
    }

    #[test]
    fn corners_are_read_by_name() {
        for (corner, name) in ToastCorner::NAMES {
            assert_eq!(corner.name(), name);
            assert_eq!(ToastCorner::from_name(name), Some(corner));
        }

        assert_eq!(
            ToastCorner::from_name("TOP_LEFT"),
            Some(ToastCorner::TopLeft)
        );
        assert_eq!(ToastCorner::from_name("middle"), None);
    }

    #[test]
    fn an_action_s_width_follows_its_label_up_to_a_limit() {
        assert_eq!(action_width("_Undo"), 40);
        assert_eq!(action_width(&"x".repeat(100)), MAX_ACTION_WIDTH);
    }
}
