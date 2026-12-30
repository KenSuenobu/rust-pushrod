// Event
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

//! # Events
//!
//! Events are objects that say what happened, in plain terms, with named fields.  They cover
//! the pointer, keyboard, focus, widget semantics, lifecycle, window, time, the engine, and
//! application-defined (custom) events.
//!
//! Events flow through Pushrod much like the event buffer in GEM on the Atari ST:
//!
//! ```text
//!  SDL2 Event ──> WidgetCache ──> Widget::handle_event(&mut self, event, ctx)
//!                                          │
//!                                    ctx.emit(Clicked { .. })
//!                                          │
//!                                          v
//!                                   event queue (Vec)
//!                                          │
//!            (after the Widget is no longer borrowed by the engine)
//!                                          v
//!                        Engine callbacks: on_click / on_event
//!                          FnMut(&mut AppState, &mut Ui)
//! ```
//!
//! Queueing the generated events, instead of calling application code from inside the `Widget`,
//! is what allows callbacks to receive mutable access to both the application state and every
//! `Widget` in the window without fighting the borrow checker.
//!
//! Every [`Event`] has a [`kind`](Event::kind) (used by masks and the callback registry) and an
//! optional [`widget`](Event::widget) it concerns.
//!
//! ## Event reference
//!
//! | Group | Event | Emitted when |
//! | --- | --- | --- |
//! | Pointer | `PointerEntered` | The pointer moves onto a widget. |
//! | Pointer | `PointerExited` | The pointer moves off a widget. |
//! | Pointer | `PointerMoved` | The pointer moves; sent to the capturing widget, or the one under the pointer. |
//! | Pointer | `PointerPressed` | A mouse button goes down over a widget. |
//! | Pointer | `PointerReleased` | A mouse button goes up; sent to the widget that captured the press. |
//! | Pointer | `Clicked` | A widget (such as a button) was pressed and released on itself. |
//! | Pointer | `Touch` | A finger touches, moves on, or lifts from a touch screen or trackpad. |
//! | Pointer | `Scrolled` | The wheel or trackpad scrolls over a widget. |
//! | Keyboard | `KeyPressed` | A key goes down (or repeats) while a widget has the keyboard. |
//! | Keyboard | `KeyReleased` | A key goes up. |
//! | Keyboard | `TextComposing` | The input method's pre-edit text changes; it is not field content until committed. |
//! | Keyboard | `TextEntered` | Text is typed, or an input-method composition is committed. |
//! | Keyboard | `PasteText` | The clipboard text a widget asked for with `EventCtx::request_paste`. |
//! | Keyboard | `PasteImage` | The clipboard picture a widget asked for with `EventCtx::request_image_paste`. |
//! | Focus | `FocusGained` | A widget becomes the keyboard focus. |
//! | Focus | `FocusLost` | A widget stops being the keyboard focus. |
//! | Semantic | `Activated` | A widget is activated (button, menu item, Return on a default action). |
//! | Semantic | `Toggled` | A checkable widget changes state; `checked` is the new state. |
//! | Semantic | `ValueChanged` | A slider, spinner, or similar changes value. |
//! | Semantic | `SelectionChanged` | The selection in a list, table, or tab set changes. |
//! | Semantic | `TextChanged` | The text of an editor changes. |
//! | Semantic | `EditingFinished` | An editor loses focus or the user confirms its text. |
//! | Semantic | `UndoStepEnded` | An editor ends the current undo step, so its next edit is never merged into the last one. |
//! | Semantic | `Dropped` | A drag payload, or files from the OS, was dropped on an accepting target. |
//! | Semantic | `AccessoryClicked` | A custom accessory button inside an editor is clicked; `which` is its side. |
//! | Semantic | `Triggered` | A named action is triggered (menu, shortcut, toolbar). |
//! | Semantic | `ContextMenuRequested` | The user asks for a context menu at `position`. |
//! | Semantic | `PropertyChanged` | A named property of a widget changes. |
//! | Semantic | `ViewportChanged` | A scrolling widget's visible area moves to `offset`. |
//! | Lifecycle | `Shown` / `Hidden` | A widget becomes visible / hidden. |
//! | Lifecycle | `Resized` / `Moved` | A widget's size / origin changes. |
//! | Lifecycle | `Removed` | A widget is removed from the tree. |
//! | Window | `WindowResized` | The window size changes. |
//! | Window | `WindowFocusChanged` | The window gains or loses focus. |
//! | Window | `CloseRequested` | The user asks to close the window. |
//! | Time | `Tick` | A frame passes while a widget animates; `elapsed` is the time since the last tick. |
//! | Engine | `Engine` | Pushrod performs an internal action ([`EngineEvent`]). |
//! | Extension | `Custom` | An application or library defines its own event ([`CustomEvent`]). |
//!
//! `BoundsChange` from the first release is now `PointerExited` followed by `PointerEntered`,
//! and `SystemEvent` is split into `PointerPressed`, `PointerReleased`, and `PointerMoved`.
//! Window-system input arrives as a backend's [`InputEvent`](crate::input::InputEvent).

use crate::action::ActionId;
use crate::animation::{AnimationId, AnimationRequest, Easing};
use crate::binding::BindingId;
use crate::design::DesignChangeKind;
use crate::desktop::notify::NotificationId;
use crate::dnd::DragPayload;
use crate::drawing_mode::{DrawingMode, DrawingModeReason, DrawingModeState};
use crate::engine::CallbackId;
use crate::error::Error;
use crate::filter::{FilterId, FilterTarget};
use crate::geometry::{Point, Rect, Size, Vector};
use crate::input::{Key, Modifiers, MouseButton, TouchDevice, TouchPhase};
use crate::pointer::{Busy, PointerShape, PointerStyle};
use crate::text::{EditCommand, KeyBindings};
use crate::timer::TimerId;
use crate::widget::WidgetId;
use std::any::Any;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Where a [`CustomEvent`] is delivered.
///
/// Whatever the target, the application's `on_custom` and `on_event` callbacks always receive the
/// event; the target only chooses which `Widget`s see it in `handle_event`.  A `Widget` receives it
/// only if [`EventMask::CUSTOM`] is in its mask (and in the run loop's mask).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EventTarget {
    /// One `Widget`.
    Widget(WidgetId),
    /// A `Widget` and all of its descendants, parents before children.
    Subtree(WidgetId),
    /// Every visible `Widget`, in drawing order.
    Broadcast,
    /// No `Widget`: only the application's callbacks receive it.
    ApplicationOnly,
}

/// An application- or library-defined event, carried by [`Event::Custom`].
///
/// The payload is any `'static` value; receivers read it back with [`CustomEvent::payload`], which
/// returns `None` for any other type.  Pushrod never looks inside a custom event, and it has no
/// side effects on focus, mouse capture, selection, or redrawing.
///
/// # Examples
///
/// ```rust
/// use pushrod::event::{CustomEvent, EventTarget};
/// use std::rc::Rc;
///
/// struct Saved(u32);
///
/// let event = CustomEvent {
///     source: None,
///     target: EventTarget::Broadcast,
///     payload: Rc::new(Saved(3)),
/// };
///
/// assert_eq!(event.payload::<Saved>().unwrap().0, 3);
/// assert!(event.payload::<String>().is_none());
/// ```
#[derive(Clone)]
pub struct CustomEvent {
    /// The `Widget` that posted the event, or `None` if the application or another thread did.
    pub source: Option<WidgetId>,
    /// Which `Widget`s receive the event.
    pub target: EventTarget,
    /// The application's data.
    pub payload: Rc<dyn Any>,
}

impl CustomEvent {
    /// Reads the payload as a `T`.
    ///
    /// # Returns
    ///
    /// The payload, or `None` if it is not a `T`.
    pub fn payload<T: Any>(&self) -> Option<&T> {
        self.payload.downcast_ref::<T>()
    }
}

impl fmt::Debug for CustomEvent {
    /// Formats the source and target; the payload is opaque, so it is not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CustomEvent")
            .field("source", &self.source)
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}

/// A set of event classes, used to filter events for the run loop and for each `Widget`.
///
/// An event is handled only when its class is in both the run loop's mask
/// ([`Engine::set_event_mask`](crate::engine::Engine::set_event_mask)) and the receiving
/// `Widget`'s mask ([`Widget::event_mask`](crate::widget::Widget::event_mask)).  Combine classes
/// with `|`.
///
/// # Examples
///
/// ```rust
/// use pushrod::event::EventMask;
///
/// let mask = EventMask::POINTER_BUTTONS | EventMask::KEYBOARD;
///
/// assert!(mask.contains(EventMask::KEYBOARD));
/// assert!(!mask.contains(EventMask::SCROLL));
/// assert!(EventMask::ALL.contains(mask));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EventMask(u16);

impl EventMask {
    /// No classes: nothing is delivered.
    pub const NONE: EventMask = EventMask(0);
    /// Mouse button presses and releases ([`Event::PointerPressed`], [`Event::PointerReleased`]).
    pub const POINTER_BUTTONS: EventMask = EventMask(1);
    /// Pointer movement ([`Event::PointerMoved`]).
    pub const POINTER_MOTION: EventMask = EventMask(1 << 1);
    /// The pointer entering or leaving a `Widget` ([`Event::PointerEntered`], [`Event::PointerExited`]).
    pub const HOVER: EventMask = EventMask(1 << 2);
    /// Scroll wheel and trackpad scrolling ([`Event::Scrolled`]).
    pub const SCROLL: EventMask = EventMask(1 << 3);
    /// Key presses and releases ([`Event::KeyPressed`], [`Event::KeyReleased`]).
    pub const KEYBOARD: EventMask = EventMask(1 << 4);
    /// Text input and input-method composition ([`Event::TextEntered`], [`Event::TextComposing`]).
    pub const TEXT: EventMask = EventMask(1 << 5);
    /// Keyboard focus changes ([`Event::FocusGained`], [`Event::FocusLost`]).
    pub const FOCUS: EventMask = EventMask(1 << 6);
    /// Window events ([`Event::WindowResized`], [`Event::WindowFocusChanged`]).
    pub const WINDOW: EventMask = EventMask(1 << 7);
    /// `Widget` lifecycle and layout changes ([`Event::Shown`], [`Event::Resized`], [`Event::Removed`], ...).
    pub const LIFECYCLE: EventMask = EventMask(1 << 8);
    /// Timer ticks ([`Event::Tick`]).  Without it the run loop blocks while idle.
    pub const TIMER: EventMask = EventMask(1 << 9);
    /// Custom events ([`Event::Custom`]) and backend wake-ups.
    pub const CUSTOM: EventMask = EventMask(1 << 10);
    /// Engine events ([`Event::Engine`]).  A `Widget` receives them only with this class in its mask.
    pub const ENGINE: EventMask = EventMask(1 << 11);
    /// Fingers on a touch screen or trackpad ([`Event::Touch`]).  Gesture controllers
    /// ([`GestureController`](crate::input::gestures::GestureController)) need it.
    pub const TOUCH: EventMask = EventMask(1 << 12);
    /// Every class.
    pub const ALL: EventMask = EventMask((1 << 13) - 1);

    /// Returns whether every class in `other` is in this mask.
    ///
    /// # Arguments
    ///
    /// * `other` - The classes to look for.
    ///
    /// # Returns
    ///
    /// `true` if all of `other`'s classes are present.
    pub fn contains(self, other: EventMask) -> bool {
        self.0 & other.0 == other.0
    }

    /// Returns whether this mask and `other` share at least one class.
    ///
    /// # Arguments
    ///
    /// * `other` - The classes to compare with.
    ///
    /// # Returns
    ///
    /// `true` if any class is in both.
    pub fn intersects(self, other: EventMask) -> bool {
        self.0 & other.0 != 0
    }

    /// Returns whether the mask holds no classes.
    ///
    /// # Returns
    ///
    /// `true` for [`EventMask::NONE`].
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl std::ops::BitOr for EventMask {
    type Output = EventMask;

    /// Returns the union of two masks.
    ///
    /// # Arguments
    ///
    /// * `rhs` - The classes to add.
    ///
    /// # Returns
    ///
    /// A mask with the classes of both.
    fn bitor(self, rhs: EventMask) -> EventMask {
        EventMask(self.0 | rhs.0)
    }
}

impl std::ops::BitAnd for EventMask {
    type Output = EventMask;

    /// Returns the classes present in both masks.
    ///
    /// # Arguments
    ///
    /// * `rhs` - The classes to keep.
    ///
    /// # Returns
    ///
    /// A mask with only the classes in both.
    fn bitand(self, rhs: EventMask) -> EventMask {
        EventMask(self.0 & rhs.0)
    }
}

impl std::ops::Not for EventMask {
    type Output = EventMask;

    /// Returns every class not in the mask.
    ///
    /// # Returns
    ///
    /// The complement of the mask within [`EventMask::ALL`].
    fn not(self) -> EventMask {
        EventMask(!self.0 & EventMask::ALL.0)
    }
}

/// What an event mask belongs to, in [`EngineEvent::EventMaskChanged`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MaskScope {
    /// The run loop's mask.
    RunLoop,
    /// The mask of one `Widget`.
    Widget(WidgetId),
}

/// The kind of an [`EngineEvent`], without its data.  Used to filter which engine events a
/// `Widget` or callback receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EngineEventKind {
    /// See [`EngineEvent::EventMaskChanged`].
    EventMaskChanged,
    /// See [`EngineEvent::WidgetAdded`].
    WidgetAdded,
    /// See [`EngineEvent::WidgetRemoved`].
    WidgetRemoved,
    /// See [`EngineEvent::WidgetReparented`].
    WidgetReparented,
    /// See [`EngineEvent::WidgetRestacked`].
    WidgetRestacked,
    /// See [`EngineEvent::PartsArranged`].
    PartsArranged,
    /// See [`EngineEvent::LayoutChanged`].
    LayoutChanged,
    /// See [`EngineEvent::AnchorsApplied`].
    AnchorsApplied,
    /// See [`EngineEvent::PageChanged`].
    PageChanged,
    /// See [`EngineEvent::EventBroadcast`].
    EventBroadcast,
    /// See [`EngineEvent::CustomEventDropped`].
    CustomEventDropped,
    /// See [`EngineEvent::FontLoaded`].
    FontLoaded,
    /// See [`EngineEvent::GlyphAtlasPageAdded`].
    GlyphAtlasPageAdded,
    /// See [`EngineEvent::FocusChanged`].
    FocusChanged,
    /// See [`EngineEvent::FocusRingVisibilityChanged`].
    FocusRingVisibilityChanged,
    /// See [`EngineEvent::StateSaved`].
    StateSaved,
    /// See [`EngineEvent::StateRestored`].
    StateRestored,
    /// See [`EngineEvent::ActionTriggered`].
    ActionTriggered,
    /// See [`EngineEvent::DialogDismissRequested`].
    DialogDismissRequested,
    /// See [`EngineEvent::ModalOpened`].
    ModalOpened,
    /// See [`EngineEvent::ModalClosed`].
    ModalClosed,
    /// See [`EngineEvent::MenuOpened`].
    MenuOpened,
    /// See [`EngineEvent::MenuClosed`].
    MenuClosed,
    /// See [`EngineEvent::PropertyChanged`].
    PropertyChanged,
    /// See [`EngineEvent::TimerFired`].
    TimerFired,
    /// See [`EngineEvent::TimerCancelled`].
    TimerCancelled,
    /// See [`EngineEvent::IdleRan`].
    IdleRan,
    /// See [`EngineEvent::AnimationTicked`].
    AnimationTicked,
    /// See [`EngineEvent::AnimationStarted`].
    AnimationStarted,
    /// See [`EngineEvent::AnimationFinished`].
    AnimationFinished,
    /// See [`EngineEvent::Error`].
    Error,
    /// See [`EngineEvent::ScaleFactorChanged`].
    ScaleFactorChanged,
    /// See [`EngineEvent::MinimumWindowSizeChanged`].
    MinimumWindowSizeChanged,
    /// See [`EngineEvent::CompositionStarted`].
    CompositionStarted,
    /// See [`EngineEvent::CompositionUpdated`].
    CompositionUpdated,
    /// See [`EngineEvent::CompositionEnded`].
    CompositionEnded,
    /// See [`EngineEvent::MnemonicActivated`].
    MnemonicActivated,
    /// See [`EngineEvent::MnemonicConflict`].
    MnemonicConflict,
    /// See [`EngineEvent::AccessibilityChanged`].
    AccessibilityChanged,
    /// See [`EngineEvent::AccessActionPerformed`].
    AccessActionPerformed,
    /// See [`EngineEvent::FormLoaded`].
    FormLoaded,
    /// See [`EngineEvent::ResourcesLoaded`].
    ResourcesLoaded,
    /// See [`EngineEvent::ResourcesFreed`].
    ResourcesFreed,
    /// See [`EngineEvent::ActionAdded`].
    ActionAdded,
    /// See [`EngineEvent::ActionChanged`].
    ActionChanged,
    /// See [`EngineEvent::ActionInvoked`].
    ActionInvoked,
    /// See [`EngineEvent::FormActionBound`].
    FormActionBound,
    /// See [`EngineEvent::FormActionUnbound`].
    FormActionUnbound,
    /// See [`EngineEvent::DragStarted`].
    DragStarted,
    /// See [`EngineEvent::DragEnded`].
    DragEnded,
    /// See [`EngineEvent::FilesDropped`].
    FilesDropped,
    /// See [`EngineEvent::FilesHovered`].
    FilesHovered,
    /// See [`EngineEvent::UndoStackChanged`].
    UndoStackChanged,
    /// See [`EngineEvent::CommandUndone`].
    CommandUndone,
    /// See [`EngineEvent::CommandRedone`].
    CommandRedone,
    /// See [`EngineEvent::RenderReset`].
    RenderReset,
    /// See [`EngineEvent::LayersChanged`].
    LayersChanged,
    /// See [`EngineEvent::TextureEvicted`].
    TextureEvicted,
    /// See [`EngineEvent::PartialRedraw`].
    PartialRedraw,
    /// See [`EngineEvent::WidgetRendered`].
    WidgetRendered,
    /// See [`EngineEvent::Started`].
    Started,
    /// See [`EngineEvent::CloseVetoed`].
    CloseVetoed,
    /// See [`EngineEvent::PointerShapeChanged`].
    PointerShapeChanged,
    /// See [`EngineEvent::PointerVisibilityChanged`].
    PointerVisibilityChanged,
    /// See [`EngineEvent::PointerStyleChanged`].
    PointerStyleChanged,
    /// See [`EngineEvent::BusyChanged`].
    BusyChanged,
    /// See [`EngineEvent::ValidationChanged`].
    ValidationChanged,
    /// See [`EngineEvent::ValidationFailed`].
    ValidationFailed,
    /// See [`EngineEvent::LocaleChanged`].
    LocaleChanged,
    /// See [`EngineEvent::StringChanged`].
    StringChanged,
    /// See [`EngineEvent::LayoutDirectionChanged`].
    LayoutDirectionChanged,
    /// See [`EngineEvent::ReducedMotionChanged`].
    ReducedMotionChanged,
    /// See [`EngineEvent::TouchRecognized`].
    TouchRecognized,
    /// See [`EngineEvent::BindingAdded`].
    BindingAdded,
    /// See [`EngineEvent::BindingRemoved`].
    BindingRemoved,
    /// See [`EngineEvent::CallbackDisconnected`].
    CallbackDisconnected,
    /// See [`EngineEvent::CallbackBlocked`].
    CallbackBlocked,
    /// See [`EngineEvent::CallbackUnblocked`].
    CallbackUnblocked,
    /// See [`EngineEvent::EventFilterAdded`].
    EventFilterAdded,
    /// See [`EngineEvent::EventFilterRemoved`].
    EventFilterRemoved,
    /// See [`EngineEvent::EventFiltered`].
    EventFiltered,
    /// See [`EngineEvent::DrawingModeChanged`].
    DrawingModeChanged,
    /// See [`EngineEvent::TooltipShown`].
    TooltipShown,
    /// See [`EngineEvent::TooltipHidden`].
    TooltipHidden,
    /// See [`EngineEvent::DesignModeChanged`].
    DesignModeChanged,
    /// See [`EngineEvent::DesignSelectionChanged`].
    DesignSelectionChanged,
    /// See [`EngineEvent::DesignChanged`].
    DesignChanged,
    /// See [`EngineEvent::PreferencesChanged`].
    PreferencesChanged,
    /// See [`EngineEvent::DragMoved`].
    // Kept after the variants published before it, so they keep their discriminants.
    DragMoved,
    /// See [`EngineEvent::DesignActivated`].
    // After them for the same reason.
    DesignActivated,
    /// See [`EngineEvent::WindowOpened`].
    // After them for the same reason, as is `WindowClosed`.
    WindowOpened,
    /// See [`EngineEvent::WindowClosed`].
    WindowClosed,
    /// See [`EngineEvent::FileChooserOpened`].
    // Last for the same reason, as is `FileChooserClosed`.
    FileChooserOpened,
    /// See [`EngineEvent::FileChooserClosed`].
    FileChooserClosed,
    /// See [`EngineEvent::TrayUpdated`].
    // After them for the same reason, as are the other tray and window visibility kinds.
    TrayUpdated,
    /// See [`EngineEvent::TrayRemoved`].
    TrayRemoved,
    /// See [`EngineEvent::TrayClicked`].
    TrayClicked,
    /// See [`EngineEvent::TrayDoubleClicked`].
    TrayDoubleClicked,
    /// See [`EngineEvent::WindowVisibilityChanged`].
    WindowVisibilityChanged,
    /// See [`EngineEvent::NotificationSent`].
    // After them for the same reason, as is `NotificationActivated`.
    NotificationSent,
    /// See [`EngineEvent::NotificationActivated`].
    NotificationActivated,
}

/// An action Pushrod performs internally, carried by [`Event::Engine`].
///
/// Engine events are broadcast after the action has completed, to `Widget`s whose mask includes
/// [`EventMask::ENGINE`], then to `Engine::on_engine_event` callbacks and `Engine::on_event`
/// callbacks.  They never cause further internal actions by themselves, so they cannot loop.
///
/// **Rule for contributors:** any change that adds an internal action must add a variant here and
/// emit it.  More variants are added as the engine gains the actions.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EngineEvent {
    /// A `Widget` was added to the window.  Not emitted for the root `Widget`.
    WidgetAdded {
        /// The ID of the new `Widget`.
        id: WidgetId,
        /// The ID of its parent.
        parent: WidgetId,
    },
    /// A `Widget` was removed from the window with `WidgetCache::remove` or
    /// `WidgetCache::remove_part`.  Sent once for each `Widget` in the removed subtree, parents
    /// first.  The ID is never reused.
    WidgetRemoved {
        /// The ID of the removed `Widget`.
        id: WidgetId,
        /// The ID of its parent.
        parent: WidgetId,
    },
    /// A `Widget` was moved to a new parent with `WidgetCache::reparent`, together with its
    /// descendants.  It is now the new parent's top-most child.
    WidgetReparented {
        /// The ID of the moved `Widget`.
        id: WidgetId,
        /// The ID of its previous parent.
        old_parent: WidgetId,
        /// The ID of its new parent.
        new_parent: WidgetId,
    },
    /// A `Widget` moved to a new place in its parent's stacking order with
    /// `WidgetCache::set_stacking_index`.  Index `0` is drawn first (bottom-most).
    WidgetRestacked {
        /// The ID of the moved `Widget`.
        id: WidgetId,
        /// The ID of its parent.
        parent: WidgetId,
        /// Its previous position among its siblings.
        old_index: usize,
        /// Its new position among its siblings.
        new_index: usize,
    },
    /// A composite `Widget` laid its parts out again, after it was built or a part was added,
    /// inserted, or removed.  See [`Composite::layout_parts`](crate::composite::Composite::layout_parts).
    PartsArranged {
        /// The ID of the composite `Widget`.
        id: WidgetId,
        /// How many parts it placed.
        placed: usize,
    },
    /// A container's layout manager measured and arranged its children before a frame.  See
    /// [`Layout`](crate::layout::Layout).
    LayoutChanged {
        /// The ID of the container that was arranged.
        container: WidgetId,
    },
    /// A container's children followed it after it was resized, according to their
    /// [`Anchors`](crate::layout::Anchors).  Sent once for each container, before a frame.
    AnchorsApplied {
        /// The ID of the container that was resized.
        container: WidgetId,
        /// How many children moved or were resized.
        children: usize,
    },
    /// A container with a [`Stack`](crate::layout::Stack) layout shows another page than
    /// before: [`WidgetCache::set_current`](crate::cache::WidgetCache::set_current) chose one,
    /// or the page that showed was removed.
    PageChanged {
        /// The ID of the container with the stack.
        container: WidgetId,
        /// The number of the page that shows now, from `0`.
        index: usize,
    },
    /// An event mask changed.
    EventMaskChanged {
        /// Whose mask changed.
        scope: MaskScope,
        /// The mask before the change.
        old: EventMask,
        /// The mask after the change.
        new: EventMask,
    },
    /// An event was broadcast to every interested `Widget`.
    EventBroadcast {
        /// The kind of the broadcast event.
        kind: EventKind,
        /// How many `Widget`s received it.
        recipients: usize,
    },
    /// A custom event was discarded because the per-frame limit on custom events was reached,
    /// which stops callbacks that re-post forever.
    CustomEventDropped {
        /// The target of the discarded event.
        target: EventTarget,
    },
    /// A font was loaded, the first time text was drawn with it.  Each
    /// `(family, size, style)` loads once per process run.
    FontLoaded {
        /// The font's family name, as registered with `Engine::fonts`.
        font_name: String,
        /// The font size in points.
        font_size: u16,
    },
    /// A glyph atlas texture was created because the existing ones were full (or none existed).
    GlyphAtlasPageAdded {
        /// How many atlas textures exist now.
        pages: usize,
    },
    /// The keyboard focus moved, by a click, Tab, an arrow key, or `set_focus`.
    FocusChanged {
        /// The `Widget` that had focus, if any.
        old: Option<WidgetId>,
        /// The `Widget` that has focus now, if any.
        new: Option<WidgetId>,
    },
    /// The focus outline appeared (after keyboard navigation) or disappeared (after a pointer
    /// press), or the [`FocusRing`](crate::focus::FocusRing) setting changed what it shows.
    /// See [`Engine::set_focus_ring`](crate::engine::Engine::set_focus_ring).
    FocusRingVisibilityChanged {
        /// `true` while the focused `Widget` draws its outline.
        visible: bool,
    },
    /// The window and layout state was written to the state file, by
    /// [`Engine::save_state`](crate::engine::Engine::save_state) or on close.
    StateSaved {
        /// The state file.
        path: std::path::PathBuf,
        /// How many named `Widget`s were saved.
        widgets: usize,
    },
    /// Remembered window and layout state was read from the state file and given back to the
    /// window and the named `Widget`s, by
    /// [`Engine::restore_state`](crate::engine::Engine::restore_state), at start, or after a form
    /// loaded.  Not sent when there is no state file yet.
    StateRestored {
        /// The state file.
        path: std::path::PathBuf,
        /// How many named `Widget`s were restored.
        widgets: usize,
        /// Whether the window's placement was restored.
        window: bool,
    },
    /// Return or Escape activated a form's default or cancel `Widget`.
    ActionTriggered {
        /// The `Widget` that was activated.
        id: WidgetId,
        /// `false` for the default action (Return), `true` for the cancel action (Escape).
        cancel: bool,
    },
    /// A `Widget` with [`Behavior::DISMISSES_DIALOG`](crate::widget::Behavior::DISMISSES_DIALOG)
    /// was clicked or activated (a `Button` emits it itself; for other `Widget`s the core does
    /// when it closes a dialog).  Inside the top modal dialog it closes the dialog, followed by
    /// [`EngineEvent::ModalClosed`]; outside any dialog it changes nothing.
    DialogDismissRequested {
        /// The `Widget` that asked for the dismissal.
        id: WidgetId,
    },
    /// A modal dialog opened with `Ui::open_modal` (or `WidgetCache::open_modal`): from now on
    /// only its subtree receives input.
    ModalOpened {
        /// The root `Widget` of the dialog.
        root: WidgetId,
    },
    /// A modal dialog closed because a dismissing `Widget` inside it was activated.  Its root
    /// is hidden again, and the callback given to `Ui::open_modal` runs.
    ModalClosed {
        /// The root `Widget` of the dialog.
        root: WidgetId,
        /// The [`Behavior::DISMISSES_DIALOG`](crate::widget::Behavior::DISMISSES_DIALOG)
        /// `Widget` that closed it.
        dismissed_by: WidgetId,
    },
    /// A menu (or any other pop-up) opened with `WidgetCache::open_popup`: it is shown in the
    /// overlay layer above every other `Widget`, and receives the keys until it closes (unless it
    /// is passive, see `WidgetCache::open_passive_popup`).
    MenuOpened {
        /// The pop-up that opened.
        id: WidgetId,
        /// The `Widget` that owns it (a menu bar, or the menu a submenu belongs to).  A press
        /// inside the owner does not close the pop-up.
        owner: WidgetId,
    },
    /// A menu (or any other pop-up) closed and is hidden again: an item was chosen, Escape was
    /// pressed, the mouse was pressed outside it, or `WidgetCache::close_popup` was called.
    MenuClosed {
        /// The pop-up that closed.
        id: WidgetId,
    },
    /// A widget's property was changed by name with `Engine::set_widget_property`.  Not sent
    /// when the value was already the one given.
    PropertyChanged {
        /// The widget whose property changed.
        id: WidgetId,
        /// The property's name.
        name: String,
    },
    /// A timer registered with `Engine::on_timer` fired and its callback ran.
    TimerFired {
        /// The timer that fired.
        id: TimerId,
        /// `true` if it repeats; `false` if this was its only firing.
        repeat: bool,
    },
    /// A timer was cancelled before it fired again, by `Ui::cancel_timer` or
    /// `Engine::cancel_timer`.  Not sent when a one-shot timer simply finishes.
    TimerCancelled {
        /// The timer that was cancelled.
        id: TimerId,
    },
    /// The idle callbacks ran because no events were pending.
    IdleRan {
        /// How many idle callbacks ran.
        callbacks: usize,
    },
    /// [`Event::Tick`] was delivered to the `Widget`s that requested animation.
    AnimationTicked {
        /// How many `Widget`s received the tick.
        recipients: usize,
        /// The time since the previous frame's tick.
        elapsed: Duration,
    },
    /// An animation started changing a `Widget`'s property; see
    /// [`animation`](crate::animation).
    AnimationStarted {
        /// The animation's handle.
        animation: AnimationId,
        /// The `Widget` being animated.
        id: WidgetId,
        /// The property being animated, such as `width`.
        property: String,
    },
    /// An animation ended: it reached its target, or it was cancelled.  Also sent when reduced
    /// motion made it finish at once.
    AnimationFinished {
        /// The animation's handle.
        animation: AnimationId,
        /// The `Widget` that was animated.
        id: WidgetId,
        /// The property that was animated.
        property: String,
        /// `true` if it stopped before its target: cancelled with `cancel_animation`, replaced
        /// by a new animation of the same property, or its `Widget` was removed.  The property
        /// keeps the value it had reached.
        cancelled: bool,
    },
    /// An operation failed while the run loop was running (a font that would not load, a texture
    /// the driver could not create).  The loop keeps running; the failed drawing is skipped.
    Error {
        /// What failed.
        error: Error,
    },
    /// The window's scale factor changed (it moved to a display with a different pixel density),
    /// so every `Widget` was invalidated to repaint at the new resolution.  Scales are whole
    /// percentages: `100` is 1x, `150` is 1.5x, `200` is 2x.
    ScaleFactorChanged {
        /// The scale before the change, in percent.
        old_percent: u32,
        /// The scale now, in percent.
        new_percent: u32,
    },
    /// The root layout's minimum size changed, and the engine gave it to the backend as the
    /// window's minimum size.
    MinimumWindowSizeChanged {
        /// The new minimum size, in logical pixels.
        size: Size,
    },
    /// An input method began composing text for a widget.
    CompositionStarted {
        /// The widget the composition is for.
        id: WidgetId,
    },
    /// The composition text of a widget changed.  Sent after [`EngineEvent::CompositionStarted`],
    /// once for each change.
    CompositionUpdated {
        /// The widget the composition is for.
        id: WidgetId,
        /// The composition text so far.
        text: String,
        /// The input method's cursor or selection inside `text` as `(start, length)` in
        /// characters, if it reported one.
        cursor: Option<(usize, usize)>,
    },
    /// A composition ended: it was committed as typed text, or it was cancelled (emptied, or the
    /// widget lost the keyboard focus).
    CompositionEnded {
        /// The widget the composition was for.
        id: WidgetId,
        /// `true` if the text was committed, `false` if it was cancelled.
        committed: bool,
    },
    /// A mnemonic key (Alt plus the underlined letter) activated a `Widget`: a button was
    /// clicked, a check box toggled, or, for a label, focus moved to the next focusable `Widget`.
    MnemonicActivated {
        /// The `Widget` whose label declared the mnemonic.
        id: WidgetId,
        /// The mnemonic character, lowercased.
        key: char,
    },
    /// Two or more `Widget`s in the same form (the open modal dialog, or the window) declare the
    /// same mnemonic.  Only sent by debug builds, when the key is pressed; the lowest ID wins.
    MnemonicConflict {
        /// The shared mnemonic character, lowercased.
        key: char,
        /// The `Widget`s that declare it, lowest ID first.
        ids: Vec<WidgetId>,
    },
    /// Assistive technology (a screen reader) started or stopped using the window.  While it is
    /// active the `Engine` publishes the accessibility tree; while it is not, it builds none.
    AccessibilityChanged {
        /// `true` once the accessibility tree is being published.
        active: bool,
    },
    /// An accessibility action from assistive technology was performed on a `Widget`: the same
    /// events a click, focus change, or edit produces follow it.
    AccessActionPerformed {
        /// The `Widget` the action was for.
        id: WidgetId,
        /// What was asked of it.
        action: crate::accessibility::AccessActionKind,
    },
    /// A form was loaded from a form file with `Engine::load_form`.  Sent after the
    /// [`EngineEvent::WidgetAdded`] events of the form's widgets.
    FormLoaded {
        /// The form's name.
        form: String,
        /// The widget made from the form's root object.
        root: WidgetId,
        /// How many widgets the form created.
        widgets: usize,
    },
    /// Resource sets were given to the `Engine` with `Engine::set_resources`.
    ResourcesLoaded {
        /// How many sets were loaded.
        sets: usize,
    },
    /// The `Engine`'s resource sets were freed, replaced or cleared.
    ResourcesFreed {
        /// How many sets were freed.
        sets: usize,
    },
    /// An [`Action`](crate::action::Action) was registered with `Engine::add_action`.
    ActionAdded {
        /// The new action.
        action: ActionId,
    },
    /// An action's enabled state, checked state, or label changed, and every control bound to it
    /// was updated.
    ActionChanged {
        /// The action that changed.
        action: ActionId,
    },
    /// An action was triggered by a bound control or its shortcut (or `trigger_action`).  This is
    /// the action's `Triggered` notification; the `on_action` callback runs with it.
    ActionInvoked {
        /// The action that was triggered.
        action: ActionId,
    },
    /// Loading a form bound a `Widget`'s `action` name to a registered action.  Sent after
    /// [`EngineEvent::FormLoaded`].
    FormActionBound {
        /// The form's name.
        form: String,
        /// The `Widget` that was bound.
        widget: WidgetId,
        /// The action it was bound to.
        action: ActionId,
    },
    /// Loading a form found an `action` name no registered action has.  Sent once per name,
    /// however many widgets carry it.
    FormActionUnbound {
        /// The form's name.
        form: String,
        /// The unknown action name.
        name: String,
    },
    /// A drag began: the pointer moved past the threshold from a press on a drag source.
    DragStarted {
        /// The `Widget` registered as the drag source.
        source: WidgetId,
    },
    /// The pointer moved during a drag.  The other `Widget`s receive no pointer events while a
    /// drag lasts, so an application that draws where the payload would land (a form designer's
    /// outline) follows the pointer with this.
    DragMoved {
        /// The `Widget` registered as the drag source.
        source: WidgetId,
        /// The pointer, in window coordinates.
        position: Point,
        /// The accepting target under the pointer, if any.
        target: Option<WidgetId>,
    },
    /// A drag ended, by a drop, a release elsewhere, or Escape.
    DragEnded {
        /// The `Widget` registered as the drag source.
        source: WidgetId,
        /// The accepting target under the pointer, if any, when the drag ended by a drop.
        target: Option<WidgetId>,
        /// `true` if the payload was dropped on a target; `false` if the drag was cancelled.
        dropped: bool,
    },
    /// Files were dropped on the window from the operating system.
    FilesDropped {
        /// The accepting target that received them, or `None` if none accepted.
        target: Option<WidgetId>,
        /// How many files were dropped.
        count: usize,
    },
    /// Files dragged from the operating system moved over another drop target, or off every one.
    /// Use it to show where a drop would land.  Only the `SDL3` backend reports such a drag
    /// before it is dropped.
    FilesHovered {
        /// The target that would receive the files, or `None` if there is none, the drag left the
        /// window, or the files were dropped.
        target: Option<WidgetId>,
    },
    /// The undo stack changed: a command was pushed, merged, undone, redone, or forgotten.
    UndoStackChanged {
        /// Whether there is a command to undo.
        can_undo: bool,
        /// Whether there is a command to redo.
        can_redo: bool,
    },
    /// A command was undone.
    CommandUndone {
        /// The command's description.
        description: String,
    },
    /// A command was redone.
    CommandRedone {
        /// The command's description.
        description: String,
    },
    /// The GPU lost what the backend had drawn, and every `Widget` was invalidated to repaint
    /// on the next frame.
    ///
    /// With `device: false` only the contents of render targets were lost
    /// ([`InputEvent::RenderTargetsReset`](crate::input::InputEvent::RenderTargetsReset)); the
    /// textures are still valid.  With `device: true` the GPU device was reset
    /// ([`InputEvent::RenderDeviceReset`](crate::input::InputEvent::RenderDeviceReset)), and every
    /// texture is gone: the backend has already rebuilt its own, and an application that keeps
    /// textures of its own must forget them (without destroying them) and create them again.
    RenderReset {
        /// `true` when the whole device was reset and every texture was lost.
        device: bool,
    },
    /// A visible `Widget` moved from one texture to another: it now paints into an ancestor's
    /// texture, or it got a texture of its own back (see
    /// [`CacheHint`](crate::cache::CacheHint)).  Emitted once per frame in which that happened,
    /// after the frame's textures are painted.
    LayersChanged {
        /// The visible `Widget`s with a texture of their own.
        own: usize,
        /// The visible `Widget`s painted into an ancestor's texture.
        merged: usize,
    },
    /// A `Widget`'s texture was freed to keep within the texture memory budget (see
    /// [`WidgetCache::set_texture_budget`](crate::cache::WidgetCache::set_texture_budget)).  The
    /// `Widget` was not drawn on that frame; it is repainted when it is next shown.
    TextureEvicted {
        /// The `Widget` whose texture was freed.
        id: WidgetId,
        /// The size of the freed texture, in bytes.
        bytes: u64,
    },
    /// A frame was redrawn only where it changed (see
    /// [`WidgetCache::draw_loop`](crate::cache::WidgetCache::draw_loop)): the backend kept the
    /// rest of the last frame, and only the cached textures that intersect `area` were copied.
    /// Emitted once per such frame, after it is drawn.  A full redraw emits nothing.
    PartialRedraw {
        /// The part of the window redrawn, in logical window coordinates.
        area: Rect,
    },
    /// A `Widget` and its descendants were rendered to an [`Image`](crate::image::Image) with
    /// [`Engine::render_to_image`](crate::engine::Engine::render_to_image).
    WidgetRendered {
        /// The `Widget` that was rendered.
        id: WidgetId,
    },
    /// The `on_start` callbacks ran, once, before the first frame.
    Started {
        /// How many `on_start` callbacks ran.
        callbacks: usize,
    },
    /// An `on_close_request` callback answered [`CloseDecision::Stay`](crate::engine::CloseDecision::Stay),
    /// so the window stays open.
    CloseVetoed,
    /// This engine's window opened in an application that owns its windows, such as
    /// `pushrod_sdl2::Application`.  Emitted once, after [`EngineEvent::Started`] and before the
    /// first frame.  [`Ui::window`](crate::engine::Ui::window) tells which window.  See the
    /// [`window`](crate::window) module.
    WindowOpened,
    /// This engine's window closed in an application that owns its windows.  It is the last event
    /// the engine delivers: the window is destroyed after it.
    WindowClosed,
    /// The pointer's shape changed: it moved over a region that wants another shape, a drag
    /// moved over a target that accepts or refuses, or the application became busy or idle.
    /// See the [`pointer`](crate::pointer) module.
    PointerShapeChanged {
        /// The shape the pointer shows now.
        shape: PointerShape,
    },
    /// The pointer was hidden because text was typed into a text field, or shown again because
    /// the mouse moved.  See [`Engine::set_hide_pointer_while_typing`](crate::engine::Engine::set_hide_pointer_while_typing).
    PointerVisibilityChanged {
        /// `true` once the pointer shows again.
        visible: bool,
    },
    /// The way pointer shapes are shown changed with
    /// [`Engine::set_pointer_style`](crate::engine::Engine::set_pointer_style).
    PointerStyleChanged {
        /// The style now in use.
        style: PointerStyle,
    },
    /// The application became busy or idle, for the whole window or for one `Widget` subtree,
    /// with [`Ui::set_busy`](crate::engine::Ui::set_busy) or
    /// [`Ui::set_busy_subtree`](crate::engine::Ui::set_busy_subtree).
    BusyChanged {
        /// The root of the busy subtree, or `None` for the whole window.
        scope: Option<WidgetId>,
        /// The new state.
        busy: Busy,
    },
    /// A field of a validated form became valid or invalid, or its message changed (see
    /// [`crate::form::validation`]).
    ValidationChanged {
        /// The field.
        id: WidgetId,
        /// Whether the field is now valid.
        valid: bool,
        /// The message the field shows; empty when it is valid.
        message: String,
    },
    /// Submitting a form (pressing its default button, or `WidgetCache::validate_form`) found
    /// invalid fields; the form stays open and its errors are shown.
    ValidationFailed {
        /// How many fields are invalid.
        count: usize,
    },
    /// The user interface's locale changed: detected from the operating system as the run loop
    /// started, or set with [`Engine::set_locale`](crate::engine::Engine::set_locale).  Numbers,
    /// dates and Pushrod's own text were redrawn in the new locale.  See the
    /// [`locale`](crate::locale) module.
    LocaleChanged {
        /// The tag of the locale before the change, such as `en-US`.
        old: String,
        /// The tag of the locale now, such as `de-DE`.
        new: String,
    },
    /// The application replaced one of Pushrod's own strings, or restored it, with
    /// [`Engine::set_string`](crate::engine::Engine::set_string) or a resource set.  The text
    /// shown was redrawn.
    StringChanged {
        /// The string's key, such as `pushrod.cancel`.
        key: String,
    },
    /// A `Widget` and the descendants that follow it turned around, between left to right and
    /// right to left: the application set the engine's direction
    /// ([`Engine::set_layout_direction`](crate::engine::Engine::set_layout_direction)) or a
    /// subtree's ([`WidgetCache::set_widget_direction`](crate::cache::WidgetCache::set_widget_direction)),
    /// or the locale changed under a [`LayoutDirection::FromLocale`](crate::layout::LayoutDirection::FromLocale)
    /// direction.  They were laid out again, mirrored, and repainted.  Emitted once for the top
    /// of each subtree that turned around; the root (`0`) when the whole window did.  See the
    /// [`direction`](crate::layout::direction) module.
    LayoutDirectionChanged {
        /// The top `Widget` of the subtree that turned around.
        widget: WidgetId,
        /// `true` when it is now right to left.
        rtl: bool,
    },
    /// The reduced-motion setting changed
    /// ([`Engine::set_reduced_motion`](crate::engine::Engine::set_reduced_motion)).  While it is
    /// on, scrolling never coasts after a flick.
    ReducedMotionChanged {
        /// `true` when motion is now reduced.
        reduced: bool,
    },
    /// The engine decided what a finger on a touch screen is doing, once per touch: a tap
    /// (delivered as a click too), a one-finger drag (delivered as touches only, so the `Widget`
    /// under it scrolls instead of selecting), or a gesture of two or more fingers.  See the
    /// [`gestures`](crate::input::gestures) module.
    TouchRecognized {
        /// The `Widget` the touches go to.
        target: WidgetId,
        /// What the touch turned out to be.
        gesture: TouchGesture,
    },
    /// A property binding was made with [`Engine::bind`](crate::engine::Engine::bind).  Each
    /// value it copies is reported as [`EngineEvent::PropertyChanged`].  See the
    /// [`binding`](crate::binding) module.
    BindingAdded {
        /// The new binding.
        binding: BindingId,
        /// The `Widget` whose property is followed.
        source: WidgetId,
        /// The `Widget` whose property follows.
        target: WidgetId,
    },
    /// A property binding was taken out, with
    /// [`Engine::unbind`](crate::engine::Engine::unbind) (or
    /// [`Ui::unbind`](crate::engine::Ui::unbind)), or because one of its `Widget`s was removed.
    BindingRemoved {
        /// The binding.
        binding: BindingId,
    },
    /// A callback was removed, with
    /// [`Engine::disconnect`](crate::engine::Engine::disconnect) or
    /// [`Ui::disconnect`](crate::engine::Ui::disconnect).
    CallbackDisconnected {
        /// The callback's handle.
        callback: CallbackId,
    },
    /// A callback was silenced with [`Ui::block`](crate::engine::Ui::block).  Only a change of
    /// state is reported: blocking a callback that is already blocked emits nothing.
    CallbackBlocked {
        /// The callback's handle.
        callback: CallbackId,
    },
    /// A blocked callback was let run again, with
    /// [`Ui::unblock`](crate::engine::Ui::unblock) or when
    /// [`Ui::blocked`](crate::engine::Ui::blocked) finished.
    CallbackUnblocked {
        /// The callback's handle.
        callback: CallbackId,
    },
    /// An event filter was installed with
    /// [`Engine::add_event_filter`](crate::engine::Engine::add_event_filter).
    EventFilterAdded {
        /// The new filter.
        filter: FilterId,
        /// What it watches.
        target: FilterTarget,
    },
    /// An event filter was taken out, with
    /// [`Engine::remove_event_filter`](crate::engine::Engine::remove_event_filter) or because
    /// the `Widget` it watched was removed.
    EventFilterRemoved {
        /// The filter.
        filter: FilterId,
    },
    /// An event filter swallowed an input event: no `Widget` received it.  See the
    /// [`filter`](crate::filter) module.
    EventFiltered {
        /// The filter that answered [`Propagation::Stop`].
        filter: FilterId,
        /// The `Widget` the event was for.
        target: WidgetId,
        /// The kind of event swallowed.
        kind: EventKind,
    },
    /// The drawing mode changed: the application called
    /// [`Engine::set_drawing_mode`](crate::engine::Engine::set_drawing_mode) (or
    /// [`Ui::set_drawing_mode`](crate::engine::Ui::set_drawing_mode)), or
    /// [`DrawingMode::Auto`] switched between live and outline because of the frame time.  See
    /// the [`drawing_mode`](crate::drawing_mode) module.
    ///
    /// For [`DrawingModeReason::Application`], `old` and `new` are the settings (either may be
    /// `Auto`).  For [`DrawingModeReason::Auto`], they are the modes Auto switched between
    /// (`Live` and `Outline`).
    DrawingModeChanged {
        /// The mode before the change.
        old: DrawingMode,
        /// The mode now.
        new: DrawingMode,
        /// Who changed it.
        reason: DrawingModeReason,
    },
    /// A tooltip appeared: the pointer rested on a `Widget` with tooltip text for the tooltip
    /// delay.  See [`Engine::set_tooltip_box`](crate::engine::Engine::set_tooltip_box).
    TooltipShown {
        /// The `Widget` whose tooltip text is shown.
        id: WidgetId,
    },
    /// The tooltip on screen was hidden: the pointer moved, a button or key was pressed, or the
    /// `Widget` it described changed or went away.
    TooltipHidden {
        /// The `Widget` whose tooltip was shown.
        id: WidgetId,
    },
    /// Design mode was turned on, moved to another form, given other settings, or turned off,
    /// with [`Engine::set_design_mode`](crate::engine::Engine::set_design_mode).  See the
    /// [`design`](crate::design) module.
    DesignModeChanged {
        /// The root of the form being designed now, or `None` back in run mode.
        root: Option<WidgetId>,
    },
    /// The design mode selection changed: the user pressed a `Widget` of the designed form, or
    /// the application called
    /// [`WidgetCache::set_design_selection`](crate::cache::WidgetCache::set_design_selection).
    DesignSelectionChanged {
        /// The selected `Widget`s, in the order selected; empty when nothing is selected.
        selection: Vec<WidgetId>,
    },
    /// A [`DesignEdit`](crate::design::DesignEdit) was applied to a `Widget`: by the pointer in
    /// design mode, by the application, or by an undo or redo.
    DesignChanged {
        /// The `Widget` that changed.
        id: WidgetId,
        /// What changed.
        kind: DesignChangeKind,
    },
    /// The user double-clicked a `Widget` of the designed form in design mode, without dragging
    /// it.  A designer opens the `Widget`'s code, or its editor, in answer.  The first click has
    /// already selected it.
    DesignActivated {
        /// The `Widget` double-clicked: the composite for a press on one of its parts, and the
        /// form's root for a press on its background.
        id: WidgetId,
    },
    /// The operating system's display preferences changed (high contrast, reduced motion, text
    /// size, or dark appearance), as the backend reported them or the application set them with
    /// [`Engine::set_system_preferences`](crate::engine::Engine::set_system_preferences).
    /// Sent for every change, whether or not the application follows that preference; the
    /// followed ones are already applied.  See the [`preferences`](crate::preferences) module.
    PreferencesChanged {
        /// The preferences that changed.
        changed: crate::preferences::Preferences,
        /// The whole new reading.
        preferences: crate::preferences::SystemPreferences,
    },
    /// A file chooser opened, whether Pushrod's own or the operating system's (see
    /// [`FileChooserStyle`](crate::file_dialog::FileChooserStyle)).
    FileChooserOpened {
        /// The root `Widget` of Pushrod's chooser.  It stays hidden while the operating
        /// system's dialog is shown.
        id: WidgetId,
    },
    /// A file chooser closed, because a file was chosen or the user cancelled.  The callback that
    /// receives the path has already run.
    FileChooserClosed {
        /// The root `Widget` of Pushrod's chooser, as in [`EngineEvent::FileChooserOpened`].  It
        /// may have been removed from the window since.
        id: WidgetId,
    },
    /// The run loop gave the tray icon ([`Tray`](crate::desktop::Tray)) to the backend: when the
    /// tray was set with [`Engine::set_tray`](crate::engine::Engine::set_tray), and after each
    /// change to its icon, tooltip, or menu.
    TrayUpdated {
        /// Whether the icon is showing; `false` on a backend or desktop without a tray (see
        /// [`Tray::is_supported`](crate::desktop::Tray::is_supported)).
        shown: bool,
    },
    /// The tray icon was taken out of the system tray with
    /// [`Engine::remove_tray`](crate::engine::Engine::remove_tray).
    TrayRemoved,
    /// The tray icon was clicked, on a backend that reports clicks on it.  A chosen menu item
    /// arrives afterwards as the item's action's own `Triggered`.
    TrayClicked {
        /// The button.
        button: MouseButton,
    },
    /// The tray icon was double-clicked, on a backend that reports clicks on it.
    TrayDoubleClicked,
    /// The window was hidden or shown with
    /// [`Engine::set_window_visible`](crate::engine::Engine::set_window_visible); a hidden
    /// window's application keeps running, reached through its tray icon.
    WindowVisibilityChanged {
        /// `true` if the window is now shown.
        visible: bool,
    },
    /// A notification from [`Ui::notify`](crate::engine::Ui::notify) went to the operating
    /// system, which draws it outside the window.  A notification shown as a toast emits the
    /// toast's own events instead.  See the [`notify`](crate::desktop::notify) module.
    NotificationSent {
        /// The notification.
        id: NotificationId,
    },
    /// The user clicked a system notification, or one of its buttons.  The window has been
    /// raised, and the button's action, if any, has been triggered.
    NotificationActivated {
        /// The notification.
        id: NotificationId,
        /// The action of the button clicked, or `None` for the notification itself.
        action: Option<ActionId>,
    },
}

/// What a touch on a touch screen turned out to be; see [`EngineEvent::TouchRecognized`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TouchGesture {
    /// One finger lifted without moving: also delivered as a left-button click.
    Tap,
    /// One finger moved past the tap distance: a drag, which scrolls a scrollable `Widget`.
    Drag,
    /// A second finger touched down: a pinch, rotation, or two-finger pan.
    MultiFinger,
    /// One finger was held still for the long-press delay: also a request for a context menu
    /// ([`Event::ContextMenuRequested`]).
    LongPress,
}

impl EngineEvent {
    /// Returns the kind of this engine event, for filtering.
    ///
    /// # Returns
    ///
    /// The [`EngineEventKind`] matching the variant.
    pub fn kind(&self) -> EngineEventKind {
        match self {
            EngineEvent::EventMaskChanged { .. } => EngineEventKind::EventMaskChanged,
            EngineEvent::WidgetAdded { .. } => EngineEventKind::WidgetAdded,
            EngineEvent::WidgetRemoved { .. } => EngineEventKind::WidgetRemoved,
            EngineEvent::WidgetReparented { .. } => EngineEventKind::WidgetReparented,
            EngineEvent::WidgetRestacked { .. } => EngineEventKind::WidgetRestacked,
            EngineEvent::PartsArranged { .. } => EngineEventKind::PartsArranged,
            EngineEvent::LayoutChanged { .. } => EngineEventKind::LayoutChanged,
            EngineEvent::AnchorsApplied { .. } => EngineEventKind::AnchorsApplied,
            EngineEvent::PageChanged { .. } => EngineEventKind::PageChanged,
            EngineEvent::EventBroadcast { .. } => EngineEventKind::EventBroadcast,
            EngineEvent::CustomEventDropped { .. } => EngineEventKind::CustomEventDropped,
            EngineEvent::FontLoaded { .. } => EngineEventKind::FontLoaded,
            EngineEvent::GlyphAtlasPageAdded { .. } => EngineEventKind::GlyphAtlasPageAdded,
            EngineEvent::FocusChanged { .. } => EngineEventKind::FocusChanged,
            EngineEvent::FocusRingVisibilityChanged { .. } => {
                EngineEventKind::FocusRingVisibilityChanged
            }
            EngineEvent::StateSaved { .. } => EngineEventKind::StateSaved,
            EngineEvent::StateRestored { .. } => EngineEventKind::StateRestored,
            EngineEvent::ActionTriggered { .. } => EngineEventKind::ActionTriggered,
            EngineEvent::DialogDismissRequested { .. } => EngineEventKind::DialogDismissRequested,
            EngineEvent::ModalOpened { .. } => EngineEventKind::ModalOpened,
            EngineEvent::ModalClosed { .. } => EngineEventKind::ModalClosed,
            EngineEvent::MenuOpened { .. } => EngineEventKind::MenuOpened,
            EngineEvent::MenuClosed { .. } => EngineEventKind::MenuClosed,
            EngineEvent::PropertyChanged { .. } => EngineEventKind::PropertyChanged,
            EngineEvent::TimerFired { .. } => EngineEventKind::TimerFired,
            EngineEvent::TimerCancelled { .. } => EngineEventKind::TimerCancelled,
            EngineEvent::IdleRan { .. } => EngineEventKind::IdleRan,
            EngineEvent::AnimationTicked { .. } => EngineEventKind::AnimationTicked,
            EngineEvent::AnimationStarted { .. } => EngineEventKind::AnimationStarted,
            EngineEvent::AnimationFinished { .. } => EngineEventKind::AnimationFinished,
            EngineEvent::Error { .. } => EngineEventKind::Error,
            EngineEvent::ScaleFactorChanged { .. } => EngineEventKind::ScaleFactorChanged,
            EngineEvent::MinimumWindowSizeChanged { .. } => {
                EngineEventKind::MinimumWindowSizeChanged
            }
            EngineEvent::CompositionStarted { .. } => EngineEventKind::CompositionStarted,
            EngineEvent::CompositionUpdated { .. } => EngineEventKind::CompositionUpdated,
            EngineEvent::CompositionEnded { .. } => EngineEventKind::CompositionEnded,
            EngineEvent::MnemonicActivated { .. } => EngineEventKind::MnemonicActivated,
            EngineEvent::MnemonicConflict { .. } => EngineEventKind::MnemonicConflict,
            EngineEvent::AccessibilityChanged { .. } => EngineEventKind::AccessibilityChanged,
            EngineEvent::AccessActionPerformed { .. } => EngineEventKind::AccessActionPerformed,
            EngineEvent::FormLoaded { .. } => EngineEventKind::FormLoaded,
            EngineEvent::ResourcesLoaded { .. } => EngineEventKind::ResourcesLoaded,
            EngineEvent::ResourcesFreed { .. } => EngineEventKind::ResourcesFreed,
            EngineEvent::ActionAdded { .. } => EngineEventKind::ActionAdded,
            EngineEvent::ActionChanged { .. } => EngineEventKind::ActionChanged,
            EngineEvent::ActionInvoked { .. } => EngineEventKind::ActionInvoked,
            EngineEvent::FormActionBound { .. } => EngineEventKind::FormActionBound,
            EngineEvent::FormActionUnbound { .. } => EngineEventKind::FormActionUnbound,
            EngineEvent::DragStarted { .. } => EngineEventKind::DragStarted,
            EngineEvent::DragMoved { .. } => EngineEventKind::DragMoved,
            EngineEvent::DragEnded { .. } => EngineEventKind::DragEnded,
            EngineEvent::FilesDropped { .. } => EngineEventKind::FilesDropped,
            EngineEvent::FilesHovered { .. } => EngineEventKind::FilesHovered,
            EngineEvent::UndoStackChanged { .. } => EngineEventKind::UndoStackChanged,
            EngineEvent::CommandUndone { .. } => EngineEventKind::CommandUndone,
            EngineEvent::CommandRedone { .. } => EngineEventKind::CommandRedone,
            EngineEvent::RenderReset { .. } => EngineEventKind::RenderReset,
            EngineEvent::LayersChanged { .. } => EngineEventKind::LayersChanged,
            EngineEvent::TextureEvicted { .. } => EngineEventKind::TextureEvicted,
            EngineEvent::PartialRedraw { .. } => EngineEventKind::PartialRedraw,
            EngineEvent::WidgetRendered { .. } => EngineEventKind::WidgetRendered,
            EngineEvent::Started { .. } => EngineEventKind::Started,
            EngineEvent::CloseVetoed => EngineEventKind::CloseVetoed,
            EngineEvent::WindowOpened => EngineEventKind::WindowOpened,
            EngineEvent::WindowClosed => EngineEventKind::WindowClosed,
            EngineEvent::PointerShapeChanged { .. } => EngineEventKind::PointerShapeChanged,
            EngineEvent::PointerVisibilityChanged { .. } => {
                EngineEventKind::PointerVisibilityChanged
            }
            EngineEvent::PointerStyleChanged { .. } => EngineEventKind::PointerStyleChanged,
            EngineEvent::BusyChanged { .. } => EngineEventKind::BusyChanged,
            EngineEvent::ValidationChanged { .. } => EngineEventKind::ValidationChanged,
            EngineEvent::ValidationFailed { .. } => EngineEventKind::ValidationFailed,
            EngineEvent::LocaleChanged { .. } => EngineEventKind::LocaleChanged,
            EngineEvent::StringChanged { .. } => EngineEventKind::StringChanged,
            EngineEvent::LayoutDirectionChanged { .. } => EngineEventKind::LayoutDirectionChanged,
            EngineEvent::ReducedMotionChanged { .. } => EngineEventKind::ReducedMotionChanged,
            EngineEvent::TouchRecognized { .. } => EngineEventKind::TouchRecognized,
            EngineEvent::BindingAdded { .. } => EngineEventKind::BindingAdded,
            EngineEvent::BindingRemoved { .. } => EngineEventKind::BindingRemoved,
            EngineEvent::CallbackDisconnected { .. } => EngineEventKind::CallbackDisconnected,
            EngineEvent::CallbackBlocked { .. } => EngineEventKind::CallbackBlocked,
            EngineEvent::CallbackUnblocked { .. } => EngineEventKind::CallbackUnblocked,
            EngineEvent::EventFilterAdded { .. } => EngineEventKind::EventFilterAdded,
            EngineEvent::EventFilterRemoved { .. } => EngineEventKind::EventFilterRemoved,
            EngineEvent::EventFiltered { .. } => EngineEventKind::EventFiltered,
            EngineEvent::DesignActivated { .. } => EngineEventKind::DesignActivated,
            EngineEvent::DrawingModeChanged { .. } => EngineEventKind::DrawingModeChanged,
            EngineEvent::TooltipShown { .. } => EngineEventKind::TooltipShown,
            EngineEvent::TooltipHidden { .. } => EngineEventKind::TooltipHidden,
            EngineEvent::DesignModeChanged { .. } => EngineEventKind::DesignModeChanged,
            EngineEvent::DesignSelectionChanged { .. } => EngineEventKind::DesignSelectionChanged,
            EngineEvent::DesignChanged { .. } => EngineEventKind::DesignChanged,
            EngineEvent::PreferencesChanged { .. } => EngineEventKind::PreferencesChanged,
            EngineEvent::FileChooserOpened { .. } => EngineEventKind::FileChooserOpened,
            EngineEvent::FileChooserClosed { .. } => EngineEventKind::FileChooserClosed,
            EngineEvent::TrayUpdated { .. } => EngineEventKind::TrayUpdated,
            EngineEvent::TrayRemoved => EngineEventKind::TrayRemoved,
            EngineEvent::TrayClicked { .. } => EngineEventKind::TrayClicked,
            EngineEvent::TrayDoubleClicked => EngineEventKind::TrayDoubleClicked,
            EngineEvent::WindowVisibilityChanged { .. } => EngineEventKind::WindowVisibilityChanged,
            EngineEvent::NotificationSent { .. } => EngineEventKind::NotificationSent,
            EngineEvent::NotificationActivated { .. } => EngineEventKind::NotificationActivated,
        }
    }
}

/// Returns whether an engine event passes an optional kind filter.
///
/// # Arguments
///
/// * `filter` - The accepted kinds, or `None` to accept every kind.
/// * `event` - The engine event.
///
/// # Returns
///
/// `true` if there is no filter or the filter lists the event's kind.
pub fn engine_filter_accepts(filter: Option<&[EngineEventKind]>, event: &EngineEvent) -> bool {
    filter.is_none_or(|kinds| kinds.contains(&event.kind()))
}

/// The kind of an [`Event`], without its data.  Used by masks and the callback registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EventKind {
    /// See [`Event::PointerEntered`].
    PointerEntered,
    /// See [`Event::PointerExited`].
    PointerExited,
    /// See [`Event::PointerMoved`].
    PointerMoved,
    /// See [`Event::PointerPressed`].
    PointerPressed,
    /// See [`Event::PointerReleased`].
    PointerReleased,
    /// See [`Event::Clicked`].
    Clicked,
    /// See [`Event::Scrolled`].
    Scrolled,
    /// See [`Event::Touch`].
    Touch,
    /// See [`Event::KeyPressed`].
    KeyPressed,
    /// See [`Event::KeyReleased`].
    KeyReleased,
    /// See [`Event::TextEntered`].
    TextEntered,
    /// See [`Event::TextComposing`].
    TextComposing,
    /// See [`Event::PasteText`].
    PasteText,
    /// See [`Event::PasteImage`].
    PasteImage,
    /// See [`Event::FocusGained`].
    FocusGained,
    /// See [`Event::FocusLost`].
    FocusLost,
    /// See [`Event::Activated`].
    Activated,
    /// See [`Event::Toggled`].
    Toggled,
    /// See [`Event::ValueChanged`].
    ValueChanged,
    /// See [`Event::SelectionChanged`].
    SelectionChanged,
    /// See [`Event::TextChanged`].
    TextChanged,
    /// See [`Event::EditingFinished`].
    EditingFinished,
    /// See [`Event::UndoStepEnded`].
    UndoStepEnded,
    /// See [`Event::AccessoryClicked`].
    AccessoryClicked,
    /// See [`Event::Dropped`].
    Dropped,
    /// See [`Event::Triggered`].
    Triggered,
    /// See [`Event::ContextMenuRequested`].
    ContextMenuRequested,
    /// See [`Event::PropertyChanged`].
    PropertyChanged,
    /// See [`Event::ViewportChanged`].
    ViewportChanged,
    /// See [`Event::Shown`].
    Shown,
    /// See [`Event::Hidden`].
    Hidden,
    /// See [`Event::Resized`].
    Resized,
    /// See [`Event::Moved`].
    Moved,
    /// See [`Event::Removed`].
    Removed,
    /// See [`Event::WindowResized`].
    WindowResized,
    /// See [`Event::WindowFocusChanged`].
    WindowFocusChanged,
    /// See [`Event::CloseRequested`].
    CloseRequested,
    /// See [`Event::Tick`].
    Tick,
    /// See [`Event::Engine`].
    Engine,
    /// See [`Event::Custom`].
    Custom,
}

impl EventKind {
    /// Returns the mask class this kind of event is filtered by.
    ///
    /// # Returns
    ///
    /// The class, or `None` when the event is never filtered: close requests, engine events, and
    /// the events `Widget`s generate for the application (`Clicked`, `Activated`, ...).
    pub fn mask_class(self) -> Option<EventMask> {
        use EventKind as K;

        match self {
            K::PointerPressed | K::PointerReleased => Some(EventMask::POINTER_BUTTONS),
            K::PointerMoved => Some(EventMask::POINTER_MOTION),
            K::PointerEntered | K::PointerExited => Some(EventMask::HOVER),
            K::Scrolled => Some(EventMask::SCROLL),
            K::Touch => Some(EventMask::TOUCH),
            K::KeyPressed | K::KeyReleased => Some(EventMask::KEYBOARD),
            K::TextEntered | K::TextComposing => Some(EventMask::TEXT),
            K::FocusGained | K::FocusLost => Some(EventMask::FOCUS),
            K::WindowResized | K::WindowFocusChanged => Some(EventMask::WINDOW),
            K::PropertyChanged
            | K::ViewportChanged
            | K::Shown
            | K::Hidden
            | K::Resized
            | K::Moved
            | K::Removed => Some(EventMask::LIFECYCLE),
            K::Tick => Some(EventMask::TIMER),
            K::Custom => Some(EventMask::CUSTOM),
            K::PasteText
            | K::PasteImage
            | K::Clicked
            | K::Activated
            | K::Toggled
            | K::ValueChanged
            | K::SelectionChanged
            | K::TextChanged
            | K::EditingFinished
            | K::UndoStepEnded
            | K::AccessoryClicked
            | K::Dropped
            | K::Triggered
            | K::ContextMenuRequested
            | K::CloseRequested
            | K::Engine => None,
        }
    }
}

impl EventKind {
    /// Returns `true` if events of this kind travel through the capture, target, and bubble
    /// phases.
    ///
    /// Pointer presses, releases, motion, scrolls, key presses and releases, and text input
    /// propagate.  Hover (`PointerEntered`, `PointerExited`) belongs to one `Widget`, and semantic
    /// events (`Clicked`, `ValueChanged`, ...) go to callbacks, so neither propagates.
    ///
    /// # Returns
    ///
    /// `true` if the event propagates.
    pub fn propagates(self) -> bool {
        matches!(
            self,
            EventKind::PointerPressed
                | EventKind::PointerReleased
                | EventKind::PointerMoved
                | EventKind::Scrolled
                | EventKind::Touch
                | EventKind::KeyPressed
                | EventKind::KeyReleased
                | EventKind::TextEntered
                | EventKind::TextComposing
        )
    }
}

/// An event generated by Pushrod or by a `Widget`.
///
/// `Widget`s receive these in [`Widget::handle_event`](crate::widget::Widget::handle_event), and
/// applications receive the ones `Widget`s emit through callbacks or
/// [`Engine::next_event`](crate::engine::Engine::next_event).  Positions are in window
/// coordinates.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Event {
    // ---- Pointer ----
    /// The pointer moved onto widget `id`.
    PointerEntered {
        /// The widget the pointer entered.
        id: WidgetId,
    },
    /// The pointer moved off widget `id`.
    PointerExited {
        /// The widget the pointer left.
        id: WidgetId,
    },
    /// The pointer moved.  Sent to the capturing widget, or the one under the pointer.
    PointerMoved {
        /// The widget receiving the motion.
        id: WidgetId,
        /// The pointer position.
        position: Point,
    },
    /// A mouse button went down over widget `id`.
    PointerPressed {
        /// The widget under the pointer.
        id: WidgetId,
        /// The button that went down.
        button: MouseButton,
        /// The pointer position.
        position: Point,
        /// The click count (1 single, 2 double).
        count: u8,
    },
    /// A mouse button went up.  Sent to the widget that captured the press.
    PointerReleased {
        /// The widget receiving the release.
        id: WidgetId,
        /// The button that went up.
        button: MouseButton,
        /// The pointer position.
        position: Point,
        /// The click count (1 single, 2 double).
        count: u8,
    },
    /// Widget `id` was clicked.
    Clicked {
        /// The widget that was clicked.
        id: WidgetId,
        /// The button used.
        button: MouseButton,
        /// The click count (1 single, 2 double).
        count: u8,
    },
    /// The wheel or trackpad scrolled over widget `id`.
    Scrolled {
        /// The widget under the pointer.
        id: WidgetId,
        /// How far it scrolled, horizontally (`x`) and vertically (`y`), in whole wheel steps.
        delta: Point,
        /// The same distance with fractions kept, for smooth trackpad scrolling; equal to
        /// `delta` for a wheel that turns in whole steps.
        precise: Vector,
    },
    /// A finger touched, moved on, or lifted from a touch screen or trackpad over widget `id`.
    ///
    /// Every finger of one touch goes to the `Widget` under the first finger, until the last
    /// finger lifts.  It bubbles, so a scrolling container sees touches over its children.
    /// Recognize gestures with a [`GestureController`](crate::input::gestures::GestureController).
    Touch {
        /// The widget under the first finger.
        id: WidgetId,
        /// The finger, as the backend numbers it.
        finger: u64,
        /// Down, moved, up, or cancelled.
        phase: TouchPhase,
        /// Where the finger is, in window coordinates.
        position: Point,
        /// A touch screen or a trackpad.
        device: TouchDevice,
    },

    // ---- Keyboard ----
    /// A key went down (or repeated) while widget `id` had the keyboard.
    KeyPressed {
        /// The widget with the keyboard.
        id: WidgetId,
        /// The key.
        key: Key,
        /// The modifier keys held.
        modifiers: Modifiers,
        /// `true` if this is an auto-repeat.
        repeat: bool,
    },
    /// A key went up while widget `id` had the keyboard.
    KeyReleased {
        /// The widget with the keyboard.
        id: WidgetId,
        /// The key.
        key: Key,
        /// The modifier keys held.
        modifiers: Modifiers,
    },
    /// Text was typed into widget `id`.
    TextEntered {
        /// The widget with the keyboard.
        id: WidgetId,
        /// The text typed.
        text: String,
    },
    /// The input method changed the composition (pre-edit) text of widget `id`.
    ///
    /// The composition is shown, usually underlined, but it is not the widget's content until it
    /// is committed, which arrives as [`Event::TextEntered`].  Empty `text` means the composition
    /// ended or was cancelled.
    TextComposing {
        /// The widget with the keyboard.
        id: WidgetId,
        /// The composition text so far.
        text: String,
        /// The input method's cursor or selection inside `text` as `(start, length)` in
        /// characters, if it reported one.
        cursor: Option<(usize, usize)>,
    },
    /// The clipboard text widget `id` asked for with [`EventCtx::request_paste`].
    ///
    /// The engine reads the clipboard once, after the handler that asked returns and in the same
    /// pass, and sends this event to that widget only.  Nothing is sent when the clipboard holds no
    /// text.  It is never filtered by a mask and does not propagate.
    PasteText {
        /// The widget that asked to paste.
        id: WidgetId,
        /// The clipboard text.
        text: String,
    },
    /// The clipboard picture widget `id` asked for with [`EventCtx::request_image_paste`].
    ///
    /// It is delivered as [`Event::PasteText`] is: to that widget only, never filtered by a mask,
    /// and it does not propagate.
    PasteImage {
        /// The widget that asked to paste.
        id: WidgetId,
        /// The picture, as the bytes of an image file (PNG, BMP, or JPEG).
        data: Arc<[u8]>,
    },

    // ---- Focus ----
    /// Widget `id` became the keyboard focus.
    FocusGained {
        /// The widget that gained focus.
        id: WidgetId,
    },
    /// Widget `id` stopped being the keyboard focus.
    FocusLost {
        /// The widget that lost focus.
        id: WidgetId,
    },

    // ---- Semantic (emitted by widgets) ----
    /// Widget `id` was activated.
    Activated {
        /// The widget activated.
        id: WidgetId,
    },
    /// Widget `id` was toggled.
    Toggled {
        /// The widget toggled.
        id: WidgetId,
        /// The new state.
        checked: bool,
    },
    /// The value of widget `id` changed.
    ValueChanged {
        /// The widget whose value changed.
        id: WidgetId,
    },
    /// The selection of widget `id` changed.
    SelectionChanged {
        /// The widget whose selection changed.
        id: WidgetId,
    },
    /// The text of widget `id` changed.
    TextChanged {
        /// The widget whose text changed.
        id: WidgetId,
    },
    /// Editing in widget `id` finished.
    EditingFinished {
        /// The widget that was edited.
        id: WidgetId,
    },
    /// Widget `id` ended the current undo step: the next edit recorded is never merged into the
    /// last one.  Queued with [`EventCtx::end_undo_step`]; a text field sends one before and after
    /// a paste, so the paste is exactly one undo step.
    UndoStepEnded {
        /// The widget that ended the step.
        id: WidgetId,
    },
    /// An accessory button inside widget `id` was clicked.  Built-in accessories that act on
    /// their own (clear, reveal password) do not send it.
    AccessoryClicked {
        /// The widget that holds the accessory.
        id: WidgetId,
        /// Which accessory was clicked.
        which: AccessorySide,
    },
    /// A drag payload was dropped on widget `id`, which accepts its type.  Files dropped from the
    /// operating system arrive the same way, with a `Vec<PathBuf>` payload.
    Dropped {
        /// The drop target.
        id: WidgetId,
        /// What was dropped.
        payload: DragPayload,
    },
    /// A named action was triggered by widget `id`.
    Triggered {
        /// The widget that triggered it.
        id: WidgetId,
        /// The action name.
        action: String,
    },
    /// A context menu was requested at `position` over widget `id`.
    ContextMenuRequested {
        /// The widget under the pointer.
        id: WidgetId,
        /// Where the menu was requested.
        position: Point,
    },
    /// A property of widget `id` changed.
    PropertyChanged {
        /// The widget whose property changed.
        id: WidgetId,
        /// The property name.
        name: String,
    },
    /// The visible area of scrolling widget `id` moved.
    ViewportChanged {
        /// The scrolling widget.
        id: WidgetId,
        /// The new scroll offset.
        offset: Point,
    },

    // ---- Lifecycle ----
    /// Widget `id` became visible.
    Shown {
        /// The widget shown.
        id: WidgetId,
    },
    /// Widget `id` became hidden.
    Hidden {
        /// The widget hidden.
        id: WidgetId,
    },
    /// Widget `id` changed size.
    Resized {
        /// The widget resized.
        id: WidgetId,
        /// Its new size.
        size: Size,
    },
    /// Widget `id` changed origin.
    Moved {
        /// The widget moved.
        id: WidgetId,
        /// Its new origin.
        origin: Point,
    },
    /// Widget `id` was removed from the tree.
    Removed {
        /// The widget removed.
        id: WidgetId,
    },

    // ---- Window ----
    /// The window changed size.
    WindowResized {
        /// The new window size.
        size: Size,
    },
    /// The window gained or lost focus.
    WindowFocusChanged {
        /// `true` if the window now has focus.
        focused: bool,
    },
    /// The user asked to close the window.
    CloseRequested,

    // ---- Time ----
    /// A frame passed while a widget animates.
    Tick {
        /// The time since the previous tick.
        elapsed: Duration,
    },

    // ---- Engine / extension ----
    /// An action Pushrod performed internally.
    Engine(EngineEvent),
    /// An application- or library-defined event.
    Custom(CustomEvent),
}

impl Event {
    /// Reads the payload of a custom event as a `T`.
    ///
    /// # Returns
    ///
    /// The payload, or `None` if this is not [`Event::Custom`] or the payload is not a `T`.
    pub fn payload<T: Any>(&self) -> Option<&T> {
        match self {
            Event::Custom(custom) => custom.payload::<T>(),
            _ => None,
        }
    }

    /// The widget a widget-addressed event is for.
    ///
    /// # Returns
    ///
    /// The `WidgetId`, or `None` for window-level, engine, custom and raw events.
    pub fn widget_id(&self) -> Option<WidgetId> {
        match self {
            Event::PointerEntered { id }
            | Event::PointerExited { id }
            | Event::PointerMoved { id, .. }
            | Event::PointerPressed { id, .. }
            | Event::PointerReleased { id, .. }
            | Event::Clicked { id, .. }
            | Event::KeyPressed { id, .. }
            | Event::FocusGained { id }
            | Event::FocusLost { id }
            | Event::Activated { id }
            | Event::Toggled { id, .. }
            | Event::ValueChanged { id }
            | Event::SelectionChanged { id }
            | Event::TextChanged { id }
            | Event::EditingFinished { id }
            | Event::UndoStepEnded { id }
            | Event::AccessoryClicked { id, .. }
            | Event::Dropped { id, .. }
            | Event::ContextMenuRequested { id, .. }
            | Event::ViewportChanged { id, .. } => Some(*id),
            _ => None,
        }
    }

    /// Returns the kind of this event, without its data.
    ///
    /// # Returns
    ///
    /// The matching [`EventKind`].
    pub fn kind(&self) -> EventKind {
        match self {
            Event::PointerEntered { .. } => EventKind::PointerEntered,
            Event::PointerExited { .. } => EventKind::PointerExited,
            Event::PointerMoved { .. } => EventKind::PointerMoved,
            Event::PointerPressed { .. } => EventKind::PointerPressed,
            Event::PointerReleased { .. } => EventKind::PointerReleased,
            Event::Clicked { .. } => EventKind::Clicked,
            Event::Scrolled { .. } => EventKind::Scrolled,
            Event::Touch { .. } => EventKind::Touch,
            Event::KeyPressed { .. } => EventKind::KeyPressed,
            Event::KeyReleased { .. } => EventKind::KeyReleased,
            Event::TextEntered { .. } => EventKind::TextEntered,
            Event::TextComposing { .. } => EventKind::TextComposing,
            Event::PasteText { .. } => EventKind::PasteText,
            Event::PasteImage { .. } => EventKind::PasteImage,
            Event::FocusGained { .. } => EventKind::FocusGained,
            Event::FocusLost { .. } => EventKind::FocusLost,
            Event::Activated { .. } => EventKind::Activated,
            Event::Toggled { .. } => EventKind::Toggled,
            Event::ValueChanged { .. } => EventKind::ValueChanged,
            Event::SelectionChanged { .. } => EventKind::SelectionChanged,
            Event::TextChanged { .. } => EventKind::TextChanged,
            Event::EditingFinished { .. } => EventKind::EditingFinished,
            Event::UndoStepEnded { .. } => EventKind::UndoStepEnded,
            Event::AccessoryClicked { .. } => EventKind::AccessoryClicked,
            Event::Dropped { .. } => EventKind::Dropped,
            Event::Triggered { .. } => EventKind::Triggered,
            Event::ContextMenuRequested { .. } => EventKind::ContextMenuRequested,
            Event::PropertyChanged { .. } => EventKind::PropertyChanged,
            Event::ViewportChanged { .. } => EventKind::ViewportChanged,
            Event::Shown { .. } => EventKind::Shown,
            Event::Hidden { .. } => EventKind::Hidden,
            Event::Resized { .. } => EventKind::Resized,
            Event::Moved { .. } => EventKind::Moved,
            Event::Removed { .. } => EventKind::Removed,
            Event::WindowResized { .. } => EventKind::WindowResized,
            Event::WindowFocusChanged { .. } => EventKind::WindowFocusChanged,
            Event::CloseRequested => EventKind::CloseRequested,
            Event::Tick { .. } => EventKind::Tick,
            Event::Engine(_) => EventKind::Engine,
            Event::Custom(_) => EventKind::Custom,
        }
    }

    /// Returns the widget this event concerns, if any.
    ///
    /// Window, time, engine, custom, and raw events concern no single widget.
    ///
    /// # Returns
    ///
    /// The `WidgetId`, or `None`.
    pub fn widget(&self) -> Option<WidgetId> {
        match self {
            Event::PointerEntered { id }
            | Event::PointerExited { id }
            | Event::PointerMoved { id, .. }
            | Event::PointerPressed { id, .. }
            | Event::PointerReleased { id, .. }
            | Event::Clicked { id, .. }
            | Event::Scrolled { id, .. }
            | Event::Touch { id, .. }
            | Event::KeyPressed { id, .. }
            | Event::KeyReleased { id, .. }
            | Event::TextEntered { id, .. }
            | Event::TextComposing { id, .. }
            | Event::PasteText { id, .. }
            | Event::PasteImage { id, .. }
            | Event::FocusGained { id }
            | Event::FocusLost { id }
            | Event::Activated { id }
            | Event::Toggled { id, .. }
            | Event::ValueChanged { id }
            | Event::SelectionChanged { id }
            | Event::TextChanged { id }
            | Event::EditingFinished { id }
            | Event::UndoStepEnded { id }
            | Event::AccessoryClicked { id, .. }
            | Event::Dropped { id, .. }
            | Event::Triggered { id, .. }
            | Event::ContextMenuRequested { id, .. }
            | Event::PropertyChanged { id, .. }
            | Event::ViewportChanged { id, .. }
            | Event::Shown { id }
            | Event::Hidden { id }
            | Event::Resized { id, .. }
            | Event::Moved { id, .. }
            | Event::Removed { id } => Some(*id),
            Event::WindowResized { .. }
            | Event::WindowFocusChanged { .. }
            | Event::CloseRequested
            | Event::Tick { .. }
            | Event::Engine(_)
            | Event::Custom(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::point;

    fn sample_custom() -> CustomEvent {
        CustomEvent {
            source: None,
            target: EventTarget::ApplicationOnly,
            payload: Rc::new(7_u32),
        }
    }

    #[test]
    fn kind_matches_variant() {
        assert_eq!(
            Event::PointerEntered { id: 1 }.kind(),
            EventKind::PointerEntered
        );
        assert_eq!(Event::CloseRequested.kind(), EventKind::CloseRequested);
        assert_eq!(Event::Custom(sample_custom()).kind(), EventKind::Custom);
        assert_eq!(
            Event::Tick {
                elapsed: Duration::from_millis(16)
            }
            .kind(),
            EventKind::Tick
        );
    }

    #[test]
    fn widget_returns_the_target_or_none() {
        let clicked = Event::Clicked {
            id: 7,
            button: MouseButton::Left,
            count: 2,
        };
        let moved = Event::PointerMoved {
            id: 3,
            position: point(1, 2),
        };

        assert_eq!(clicked.widget(), Some(7));
        assert_eq!(moved.widget(), Some(3));
        assert_eq!(Event::CloseRequested.widget(), None);
        assert_eq!(Event::WindowFocusChanged { focused: true }.widget(), None);
        assert_eq!(Event::Custom(sample_custom()).widget(), None);
    }

    #[test]
    fn ctx_returns_events_in_order() {
        let mut ctx = EventCtx::default();

        ctx.emit(Event::FocusLost { id: 1 });
        ctx.emit(Event::FocusGained { id: 2 });

        let kinds: Vec<_> = ctx.into_events().iter().map(Event::kind).collect();

        assert_eq!(kinds, vec![EventKind::FocusLost, EventKind::FocusGained]);
    }
}

/// What a `Widget` tells the `WidgetCache` after handling an input event: keep delivering it, or
/// stop.
///
/// Returned by [`Widget::handle_event`](crate::widget::Widget::handle_event).  Input events
/// (pointer presses, releases, motion, scrolls, keys, and text) travel through three phases, see
/// [`EventPhase`]; returning `Stop` ends delivery, so no later `Widget` sees the event.  Events that
/// do not propagate ignore the value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Propagation {
    /// The event was not consumed; deliver it to the next `Widget` in the path.
    #[default]
    Continue,
    /// The event was consumed; end delivery.
    Stop,
}

/// The phase of delivery an input event is in when a `Widget` receives it.
///
/// Delivery runs **capture** from the root down to the target's parent (only `Widget`s whose
/// [`handles_capture`](crate::widget::Widget::handles_capture) is `true`), then **target**, then
/// **bubble** from the target's parent up to the root.  Read it with [`EventCtx::phase`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum EventPhase {
    /// The root-to-parent pass, before the target sees the event.
    Capture,
    /// The `Widget` the event is for: under the pointer, capturing the mouse, or focused.
    #[default]
    Target,
    /// The parent-to-root pass, after the target ignored the event.
    Bubble,
}

/// The edge of an editor an accessory button sits at; see [`Event::AccessoryClicked`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccessorySide {
    /// The leading (left) edge.
    Leading,
    /// The trailing (right) edge.
    Trailing,
}

/// The context passed to [`Widget::handle_event`](crate::widget::Widget::handle_event).
///
/// `Widget`s use it to queue the events they generate.  Queueing, instead of calling application
/// code from inside the `Widget`, lets callbacks later receive mutable access to both the
/// application state and every `Widget`.
#[derive(Default, Debug)]
pub struct EventCtx {
    events: Vec<Event>,
    source: Option<WidgetId>,
    origin: Point,
    phase: EventPhase,
    animating: Vec<WidgetId>,
    animations: Vec<AnimationRequest>,
    paste_requests: Vec<WidgetId>,
    image_paste_requests: Vec<WidgetId>,
    primary_requests: Vec<WidgetId>,
    clipboard_check: bool,
    clipboard_write: Option<String>,
    open_url: Option<String>,
    primary_write: Option<String>,
    modifiers: Modifiers,
    caps_lock: bool,
    reduced_motion: bool,
    drawing_mode: DrawingModeState,
    drag_outline: Option<Option<Rect>>,
    primary_selection: bool,
    key_bindings: Rc<KeyBindings>,
    history_requests: Vec<EditCommand>,
    focus_request: Option<WidgetId>,
    sent_input: Vec<crate::input::InputEvent>,
    text_input_wanted: bool,
}

impl EventCtx {
    /// Returns the application's text editing key bindings, as set with
    /// [`Engine::set_key_bindings`](crate::engine::Engine::set_key_bindings).  A text widget looks
    /// key presses up here unless it has bindings of its own.
    ///
    /// # Returns
    ///
    /// The bindings; [`KeyBindings::platform`] unless the application changed them.
    pub fn key_bindings(&self) -> &KeyBindings {
        &self.key_bindings
    }

    /// Records the application's key bindings, for [`EventCtx::key_bindings`].
    ///
    /// # Arguments
    ///
    /// * `bindings` - The shared bindings.
    pub(crate) fn set_key_bindings(&mut self, bindings: Rc<KeyBindings>) {
        self.key_bindings = bindings;
    }

    /// Asks the engine to undo the last edit, for a text widget whose key bindings ran
    /// [`EditCommand::Undo`].  After the handler returns, the engine triggers its Undo action
    /// (see [`Engine::add_undo_actions`](crate::engine::Engine::add_undo_actions)), or undoes
    /// directly when none is bound, so every edit stays on the one undo stack.  Does nothing
    /// outside event handling.
    pub fn request_undo(&mut self) {
        if self.source.is_some() {
            self.history_requests.push(EditCommand::Undo);
        }
    }

    /// Asks the engine to redo the last undone edit; see [`EventCtx::request_undo`].
    pub fn request_redo(&mut self) {
        if self.source.is_some() {
            self.history_requests.push(EditCommand::Redo);
        }
    }

    /// Takes the undo and redo requests the `Widget`s made, in order.
    ///
    /// # Returns
    ///
    /// [`EditCommand::Undo`] or [`EditCommand::Redo`] for each request.
    pub(crate) fn take_history_requests(&mut self) -> Vec<EditCommand> {
        std::mem::take(&mut self.history_requests)
    }

    /// Returns the modifier keys held while the event happened, for a `Widget` that reacts to
    /// Shift-click or Ctrl-click (pointer events carry no modifiers of their own).
    ///
    /// # Returns
    ///
    /// The modifiers last reported by the backend or by a key event.
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// Records the modifier keys held, for [`EventCtx::modifiers`].
    ///
    /// # Arguments
    ///
    /// * `modifiers` - The modifiers held.
    pub(crate) fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
    }

    /// Returns whether Caps Lock is on, as the backend last reported it.  Unlike
    /// [`EventCtx::modifiers`] it does not wait for a key press, so a `Widget` that gains the
    /// focus knows the state at once.
    ///
    /// # Returns
    ///
    /// `true` while Caps Lock is on.
    pub fn caps_lock(&self) -> bool {
        self.caps_lock
    }

    /// Records the Caps Lock state, for [`EventCtx::caps_lock`].
    ///
    /// # Arguments
    ///
    /// * `on` - Whether Caps Lock is on.
    pub(crate) fn set_caps_lock(&mut self, on: bool) {
        self.caps_lock = on;
    }

    /// Returns whether motion is reduced, as set with
    /// [`Engine::set_reduced_motion`](crate::engine::Engine::set_reduced_motion).  A `Widget`
    /// that animates on its own, such as one that coasts after a flick, jumps to the end instead.
    ///
    /// # Returns
    ///
    /// `true` while motion is reduced.
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Records the reduced-motion setting, for [`EventCtx::reduced_motion`].
    ///
    /// # Arguments
    ///
    /// * `on` - Whether motion is reduced.
    pub(crate) fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
    }

    /// Returns the drawing mode in effect for the whole window, as set with
    /// [`Engine::set_drawing_mode`](crate::engine::Engine::set_drawing_mode), with
    /// [`DrawingMode::Auto`] resolved by the measured frame time.  A `Widget` with a mode of its
    /// own uses [`EventCtx::drawing_mode_for`] instead (or
    /// [`Widget::effective_drawing_mode`](crate::widget::Widget::effective_drawing_mode)).
    ///
    /// # Returns
    ///
    /// [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    pub fn drawing_mode(&self) -> DrawingMode {
        self.drawing_mode.effective()
    }

    /// Returns the drawing mode in effect for a `Widget` with an optional mode of its own.
    ///
    /// # Arguments
    ///
    /// * `own` - The `Widget`'s own mode, or `None` to follow the engine.
    ///
    /// # Returns
    ///
    /// [`DrawingMode::Live`] or [`DrawingMode::Outline`].
    pub fn drawing_mode_for(&self, own: Option<DrawingMode>) -> DrawingMode {
        self.drawing_mode.effective_for(own)
    }

    /// Returns the engine's drawing mode setting and whether frames are slow.
    ///
    /// # Returns
    ///
    /// The state.
    pub fn drawing_mode_state(&self) -> DrawingModeState {
        self.drawing_mode
    }

    /// Records the engine's drawing mode, for [`EventCtx::drawing_mode`].
    ///
    /// # Arguments
    ///
    /// * `state` - The setting and whether frames are slow.
    pub(crate) fn set_drawing_mode_state(&mut self, state: DrawingModeState) {
        self.drawing_mode = state;
    }

    /// Shows the dotted drag outline at a rectangle, while dragging in outline mode.  The engine
    /// draws it over every layer when the frame is composed, so nothing is repainted; it is
    /// hidden again when the mouse button is released (or with
    /// [`EventCtx::hide_drag_outline`]).  Does nothing outside event handling.
    ///
    /// # Arguments
    ///
    /// * `bounds` - Where the content would go, in window coordinates.
    pub fn show_drag_outline(&mut self, bounds: Rect) {
        if self.source.is_some() {
            self.drag_outline = Some(Some(bounds));
        }
    }

    /// Hides the drag outline shown with [`EventCtx::show_drag_outline`].
    pub fn hide_drag_outline(&mut self) {
        if self.source.is_some() {
            self.drag_outline = Some(None);
        }
    }

    /// Takes the last drag outline request: `Some(Some(bounds))` to show it, `Some(None)` to
    /// hide it, `None` when nothing was asked.
    ///
    /// # Returns
    ///
    /// The request.
    pub(crate) fn take_drag_outline(&mut self) -> Option<Option<Rect>> {
        self.drag_outline.take()
    }

    /// Returns whether the primary selection is in use, as set with
    /// [`Engine::set_primary_selection`](crate::engine::Engine::set_primary_selection).  A
    /// `Widget` that answers a middle click checks it, so the click passes through untouched when
    /// the setting is off.
    ///
    /// # Returns
    ///
    /// `true` while the primary selection is in use.
    pub fn primary_selection(&self) -> bool {
        self.primary_selection
    }

    /// Records whether the primary selection is in use, for [`EventCtx::primary_selection`].
    ///
    /// # Arguments
    ///
    /// * `on` - Whether the primary selection is in use.
    pub(crate) fn set_primary_selection(&mut self, on: bool) {
        self.primary_selection = on;
    }

    /// Asks to move the keyboard focus to another `Widget`, such as the field an error summary
    /// entry names.  After the handler returns, the engine focuses it as `WidgetCache::set_focus`
    /// does (a `Widget` that cannot take the focus is ignored).  The last request wins.  Does
    /// nothing outside event handling.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` to focus.
    pub fn request_focus(&mut self, id: WidgetId) {
        if self.source.is_some() {
            self.focus_request = Some(id);
        }
    }

    /// Takes the focus request a `Widget` made.
    ///
    /// # Returns
    ///
    /// The `Widget` to focus, if one was asked for.
    pub(crate) fn take_focus_request(&mut self) -> Option<WidgetId> {
        self.focus_request.take()
    }

    /// Types a key or text, as if it came from the keyboard, for an on-screen keyboard or a
    /// button that types.
    ///
    /// After the handler returns, the engine routes the input exactly as it routes the backend's:
    /// to the top pop-up or the focused `Widget`, through the event filters, action shortcuts, and
    /// the Tab, arrow, Return, and Escape rules, and the events the `Widget`s generate reach the
    /// callbacks.  Requests are routed in the order made.  Only
    /// [`InputEvent::KeyDown`](crate::input::InputEvent::KeyDown),
    /// [`InputEvent::KeyUp`](crate::input::InputEvent::KeyUp), and
    /// [`InputEvent::Text`](crate::input::InputEvent::Text) are taken; anything else is ignored, as is a
    /// call outside event handling.  A physical key sends `KeyDown`, then `Text` for a printable
    /// key, then `KeyUp`: send the same, so a `Widget` that reads either sees the key.
    ///
    /// # Arguments
    ///
    /// * `event` - The key press, key release, or text.
    pub fn send_input(&mut self, event: crate::input::InputEvent) {
        use crate::input::InputEvent;

        let keyboard = matches!(
            event,
            InputEvent::KeyDown { .. } | InputEvent::KeyUp { .. } | InputEvent::Text(_)
        );

        if keyboard && self.source.is_some() {
            self.sent_input.push(event);
        }
    }

    /// Takes the input `Widget`s sent with [`EventCtx::send_input`].
    ///
    /// # Returns
    ///
    /// The key presses, releases, and text, in the order sent.
    pub(crate) fn take_sent_input(&mut self) -> Vec<crate::input::InputEvent> {
        std::mem::take(&mut self.sent_input)
    }

    /// Returns whether the focused `Widget` takes typed text (a text field or area), for an
    /// on-screen keyboard that shows itself only then.  Read it when
    /// [`EngineEvent::FocusChanged`] arrives: it already describes the new focus.
    ///
    /// # Returns
    ///
    /// `true` while a `Widget` that accepts text input has the focus.
    pub fn text_input_wanted(&self) -> bool {
        self.text_input_wanted
    }

    /// Records whether the focused `Widget` takes typed text, for [`EventCtx::text_input_wanted`].
    ///
    /// # Arguments
    ///
    /// * `wanted` - Whether it does.
    pub(crate) fn set_text_input_wanted(&mut self, wanted: bool) {
        self.text_input_wanted = wanted;
    }

    /// Asks to paste, for the `Widget` currently handling an event.
    ///
    /// The clipboard is read only in answer to this call, never in the background.  After the
    /// handler returns, the engine reads the system clipboard once, before it routes the next
    /// input event, and sends the `Widget` [`Event::PasteText`] with the text.  Nothing is sent
    /// when the clipboard holds no text.  Does nothing outside event handling.
    pub fn request_paste(&mut self) {
        if let Some(id) = self.source {
            self.paste_requests.push(id);
        }
    }

    /// Takes the paste requests the `Widget`s made, in order.
    ///
    /// # Returns
    ///
    /// The `Widget`s that asked to paste, one entry per request.
    pub(crate) fn take_paste_requests(&mut self) -> Vec<WidgetId> {
        std::mem::take(&mut self.paste_requests)
    }

    /// Asks to paste a picture, or else text, for the `Widget` currently handling an event.
    ///
    /// Like [`EventCtx::request_paste`], but the engine first reads a picture with
    /// `Backend::clipboard_image` and sends [`Event::PasteImage`].  When the clipboard holds no
    /// picture, or the backend cannot read one (SDL2), the answer is the [`Event::PasteText`] of
    /// `request_paste`, so a `Widget` can take a file's path instead.  Does nothing outside event
    /// handling.
    pub fn request_image_paste(&mut self) {
        if let Some(id) = self.source {
            self.image_paste_requests.push(id);
        }
    }

    /// Takes the picture paste requests the `Widget`s made, in order.
    ///
    /// # Returns
    ///
    /// The `Widget`s that asked, one entry per request.
    pub(crate) fn take_image_paste_requests(&mut self) -> Vec<WidgetId> {
        std::mem::take(&mut self.image_paste_requests)
    }

    /// Asks the engine to find out whether the clipboard holds text, for a `Widget` that shows a
    /// Paste command enabled or disabled (a context menu).
    ///
    /// The engine asks the backend with `Backend::has_clipboard_text`, which never reads the
    /// text, so no pasteboard privacy prompt can appear.  The answer is
    /// [`WidgetCache::clipboard_has_text`](crate::cache::WidgetCache::clipboard_has_text), up to
    /// date by the next time the `Widget`'s parts are synced.
    pub fn request_clipboard_check(&mut self) {
        self.clipboard_check = true;
    }

    /// Takes the clipboard check request.
    ///
    /// # Returns
    ///
    /// `true` if a `Widget` asked since the last call.
    pub(crate) fn take_clipboard_check(&mut self) -> bool {
        std::mem::take(&mut self.clipboard_check)
    }

    /// Asks to paste the primary selection, for the `Widget` currently handling an event (a
    /// middle click).
    ///
    /// Like [`EventCtx::request_paste`], but the engine reads the primary selection, and only when
    /// [`Engine::set_primary_selection`](crate::engine::Engine::set_primary_selection) is on.  The
    /// answer is an [`Event::PasteText`].  Does nothing outside event handling.
    pub fn request_primary_paste(&mut self) {
        if let Some(id) = self.source {
            self.primary_requests.push(id);
        }
    }

    /// Takes the primary selection paste requests the `Widget`s made, in order.
    ///
    /// # Returns
    ///
    /// The `Widget`s that asked, one entry per request.
    pub(crate) fn take_primary_requests(&mut self) -> Vec<WidgetId> {
        std::mem::take(&mut self.primary_requests)
    }

    /// Offers text as the primary selection, for a `Widget` whose selection is finished.
    ///
    /// The engine writes it to the backend after the event, when
    /// [`Engine::set_primary_selection`](crate::engine::Engine::set_primary_selection) is on.
    ///
    /// # Arguments
    ///
    /// * `text` - The selected text.
    pub fn set_primary_selection_text(&mut self, text: impl Into<String>) {
        self.primary_write = Some(text.into());
    }

    /// Takes the text a `Widget` offered as the primary selection.
    ///
    /// # Returns
    ///
    /// The text, or `None` if none was offered.
    pub(crate) fn take_primary_write(&mut self) -> Option<String> {
        self.primary_write.take()
    }

    /// Replaces the text on the system clipboard, for a `Widget` that copies or cuts.
    ///
    /// The engine writes it to the backend before the next frame.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to place on the clipboard.
    pub fn set_clipboard_text(&mut self, text: impl Into<String>) {
        self.clipboard_write = Some(text.into());
    }

    /// Takes the text a `Widget` asked to place on the clipboard.
    ///
    /// # Returns
    ///
    /// The text, or `None` if no `Widget` wrote the clipboard.
    pub(crate) fn take_clipboard_write(&mut self) -> Option<String> {
        self.clipboard_write.take()
    }

    /// Asks the engine to open a URL in the system browser, for a link.
    ///
    /// The URL is held until the callbacks for the events the `Widget` emitted have run, so a
    /// callback can call [`Ui::cancel_open_url`](crate::engine::Ui::cancel_open_url) to stop it.
    /// Only the last request before the callbacks run is kept.
    ///
    /// # Arguments
    ///
    /// * `url` - The URL to open.
    pub fn request_open_url(&mut self, url: impl Into<String>) {
        self.open_url = Some(url.into());
    }

    /// Takes the URL a `Widget` asked to open.
    ///
    /// # Returns
    ///
    /// The URL, or `None` if no `Widget` asked.
    pub(crate) fn take_open_url(&mut self) -> Option<String> {
        self.open_url.take()
    }

    /// Queues an event generated by a `Widget`.
    ///
    /// Queued events are delivered to the application in the order in which they were emitted.
    ///
    /// # Arguments
    ///
    /// * `event` - The event to queue, such as `Event::Clicked { id, button, count }`.
    pub fn emit(&mut self, event: Event) {
        self.events.push(event);
    }

    /// Ends the current undo step, for an editor that wants its next edit to be a step of its
    /// own (a paste, for example) instead of merging into the typing before it.
    ///
    /// Queues [`Event::UndoStepEnded`] for the `Widget` currently handling an event, so the step
    /// ends in order with the events around it: call it before and after emitting a
    /// `TextChanged` to make that change exactly one undo step.  Does nothing outside event
    /// handling.
    pub fn end_undo_step(&mut self) {
        if let Some(id) = self.source {
            self.events.push(Event::UndoStepEnded { id });
        }
    }

    /// Posts a custom event, with the `Widget` currently handling an event as its source.
    ///
    /// The event is queued behind the events already waiting and delivered later, in order, never
    /// from inside this call.  See [`CustomEvent`].
    ///
    /// # Arguments
    ///
    /// * `target` - Which `Widget`s receive the event.
    /// * `payload` - The application's data; receivers read it with [`Event::payload`].
    pub fn post<T: Any>(&mut self, target: EventTarget, payload: T) {
        self.events.push(Event::Custom(CustomEvent {
            source: self.source,
            target,
            payload: Rc::new(payload),
        }));
    }

    /// Asks for an [`Event::Tick`] on the next frame, for the `Widget` currently handling an event.
    ///
    /// The request is for one frame, like a browser's `requestAnimationFrame`: a `Widget` that
    /// keeps animating calls this again each time it handles a `Tick`, and stops by not calling
    /// it.  Only `Widget`s with [`EventMask::TIMER`] in their mask receive the tick.  Does nothing
    /// outside event handling.
    pub fn request_animation(&mut self) {
        if let Some(id) = self.source {
            self.animating.push(id);
        }
    }

    /// Asks the engine to animate a property of a `Widget`, usually the one handling the event:
    /// to move or resize it smoothly to `to` over `duration`.  The animation starts when the
    /// event handling ends, from the property's value then, and replaces any running animation
    /// of the same property of that `Widget`.  With reduced motion on, the property jumps to
    /// `to` instead.  See [`animation`](crate::animation).
    ///
    /// A request that cannot be honoured (no such `Widget`, or the property is not a number) is
    /// logged and dropped.  Outside an engine the request is never started, so a `Widget` that
    /// is tested alone should not depend on it.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` to animate.
    /// * `property` - The `Int` or `Float` property to change, such as `height`.
    /// * `to` - The value to arrive at.
    /// * `duration` - How long it takes; usually
    ///   [`DEFAULT_DURATION`](crate::animation::DEFAULT_DURATION).
    /// * `easing` - The curve it follows.
    pub fn animate(
        &mut self,
        id: WidgetId,
        property: &str,
        to: f64,
        duration: Duration,
        easing: Easing,
    ) {
        self.animations.push(AnimationRequest {
            widget: id,
            property: property.to_string(),
            to,
            duration,
            easing,
        });
    }

    /// Takes the animations requested through [`EventCtx::animate`].
    ///
    /// # Returns
    ///
    /// The requests, in the order they were made.
    pub(crate) fn take_animation_starts(&mut self) -> Vec<AnimationRequest> {
        std::mem::take(&mut self.animations)
    }

    /// Takes the animation requests made through [`EventCtx::request_animation`].
    ///
    /// # Returns
    ///
    /// The requesting `Widget`s, in the order they asked.
    pub(crate) fn take_animation_requests(&mut self) -> Vec<WidgetId> {
        std::mem::take(&mut self.animating)
    }

    /// Returns the phase of delivery the current event is in.
    ///
    /// # Returns
    ///
    /// [`EventPhase::Target`] unless the event is being captured or bubbled.
    pub fn phase(&self) -> EventPhase {
        self.phase
    }

    /// Records the phase of delivery for the event about to be handled.
    ///
    /// # Arguments
    ///
    /// * `phase` - The phase.
    pub(crate) fn set_phase(&mut self, phase: EventPhase) {
        self.phase = phase;
    }

    /// Records which `Widget` is handling an event, so [`EventCtx::post`] can name it as the source.
    ///
    /// # Arguments
    ///
    /// * `source` - The `Widget` about to receive an event.
    pub(crate) fn set_source(&mut self, source: Option<WidgetId>) {
        self.source = source;
        self.origin = Point::new(0, 0);
    }

    /// Records the window position of the `Widget` about to receive a pointer event.
    ///
    /// # Arguments
    ///
    /// * `origin` - The `Widget`'s upper left-hand corner in window coordinates.
    pub(crate) fn set_origin(&mut self, origin: Point) {
        self.origin = origin;
    }

    /// Returns the window position of the upper left-hand corner of the `Widget` currently
    /// handling an event, so a `Widget` can turn the window coordinates of a pointer event into
    /// its own coordinates (`position.x - ctx.origin().x`).
    ///
    /// # Returns
    ///
    /// The origin in window coordinates for events delivered through input propagation (pointer
    /// and key events); `(0, 0)` for events broadcast to every `Widget`, such as ticks.
    pub fn origin(&self) -> Point {
        self.origin
    }

    /// Consumes the context and returns the queued events.
    ///
    /// # Returns
    ///
    /// The queued events, in the order emitted.
    pub fn into_events(self) -> Vec<Event> {
        self.events
    }
}

#[cfg(test)]
mod mask_tests {
    use super::*;

    #[test]
    fn masks_combine_and_compare() {
        let mask = EventMask::HOVER | EventMask::SCROLL;

        assert!(mask.contains(EventMask::HOVER));
        assert!(!mask.contains(EventMask::HOVER | EventMask::KEYBOARD));
        assert!(mask.intersects(EventMask::HOVER | EventMask::KEYBOARD));
        assert!((mask & EventMask::HOVER) == EventMask::HOVER);
        assert!(EventMask::NONE.is_empty());
        assert_eq!(!EventMask::NONE, EventMask::ALL);
        assert_eq!(!EventMask::ALL, EventMask::NONE);
        assert_eq!(EventMask::default(), EventMask::NONE);
    }

    #[test]
    fn input_kinds_have_a_class_and_outputs_and_close_have_none() {
        assert_eq!(
            EventKind::PointerMoved.mask_class(),
            Some(EventMask::POINTER_MOTION)
        );
        assert_eq!(EventKind::Tick.mask_class(), Some(EventMask::TIMER));
        assert_eq!(EventKind::Custom.mask_class(), Some(EventMask::CUSTOM));
        assert_eq!(EventKind::CloseRequested.mask_class(), None);
        assert_eq!(EventKind::Engine.mask_class(), None);
        assert_eq!(EventKind::Clicked.mask_class(), None);
    }

    #[test]
    fn only_input_kinds_propagate() {
        assert!(EventKind::PointerPressed.propagates());
        assert!(EventKind::KeyPressed.propagates());
        assert!(EventKind::TextEntered.propagates());
        assert!(!EventKind::PointerEntered.propagates());
        assert!(!EventKind::Clicked.propagates());
        assert!(!EventKind::ValueChanged.propagates());
    }

    #[test]
    fn engine_class_is_part_of_all() {
        assert!(EventMask::ALL.contains(EventMask::ENGINE));
        assert!(!(EventMask::ALL & !EventMask::ENGINE).intersects(EventMask::ENGINE));
    }

    #[test]
    fn error_engine_events_have_their_own_kind() {
        let failed = EngineEvent::Error {
            error: Error::font("missing.ttf", "No such file"),
        };

        assert_eq!(failed.kind(), EngineEventKind::Error);
        assert!(engine_filter_accepts(
            Some(&[EngineEventKind::Error]),
            &failed
        ));
        assert!(!engine_filter_accepts(
            Some(&[EngineEventKind::FontLoaded]),
            &failed
        ));
    }

    #[test]
    fn dismiss_requests_have_their_own_engine_kind() {
        let dismiss = EngineEvent::DialogDismissRequested { id: 3 };

        assert_eq!(dismiss.kind(), EngineEventKind::DialogDismissRequested);
        assert!(engine_filter_accepts(
            Some(&[EngineEventKind::DialogDismissRequested]),
            &dismiss
        ));
        assert!(!engine_filter_accepts(
            Some(&[EngineEventKind::ActionTriggered]),
            &dismiss
        ));
    }

    #[test]
    fn modal_events_have_their_own_engine_kinds() {
        let opened = EngineEvent::ModalOpened { root: 4 };
        let closed = EngineEvent::ModalClosed {
            root: 4,
            dismissed_by: 6,
        };

        assert_eq!(opened.kind(), EngineEventKind::ModalOpened);
        assert_eq!(closed.kind(), EngineEventKind::ModalClosed);
        assert!(engine_filter_accepts(
            Some(&[EngineEventKind::ModalClosed]),
            &closed
        ));
        assert!(!engine_filter_accepts(
            Some(&[EngineEventKind::ModalClosed]),
            &opened
        ));
    }

    #[test]
    fn composition_events_have_their_own_kinds_and_the_text_class() {
        let started = EngineEvent::CompositionStarted { id: 3 };
        let updated = EngineEvent::CompositionUpdated {
            id: 3,
            text: "に".to_string(),
            cursor: Some((1, 0)),
        };
        let ended = EngineEvent::CompositionEnded {
            id: 3,
            committed: false,
        };
        let composing = Event::TextComposing {
            id: 3,
            text: "に".to_string(),
            cursor: None,
        };

        assert_eq!(started.kind(), EngineEventKind::CompositionStarted);
        assert_eq!(updated.kind(), EngineEventKind::CompositionUpdated);
        assert_eq!(ended.kind(), EngineEventKind::CompositionEnded);
        assert!(engine_filter_accepts(
            Some(&[EngineEventKind::CompositionEnded]),
            &ended
        ));
        assert!(!engine_filter_accepts(
            Some(&[EngineEventKind::CompositionEnded]),
            &started
        ));
        assert_eq!(composing.kind(), EventKind::TextComposing);
        assert_eq!(composing.widget(), Some(3));
        assert_eq!(EventKind::TextComposing.mask_class(), Some(EventMask::TEXT));
        assert!(EventKind::TextComposing.propagates());
    }

    #[test]
    fn engine_events_report_kind_and_filter() {
        let added = EngineEvent::WidgetAdded { id: 1, parent: 0 };

        assert_eq!(added.kind(), EngineEventKind::WidgetAdded);
        assert!(engine_filter_accepts(None, &added));
        assert!(engine_filter_accepts(
            Some(&[EngineEventKind::WidgetAdded]),
            &added
        ));
        assert!(!engine_filter_accepts(
            Some(&[EngineEventKind::EventMaskChanged]),
            &added
        ));

        let reparented = EngineEvent::WidgetReparented {
            id: 2,
            old_parent: 1,
            new_parent: 0,
        };
        let restacked = EngineEvent::WidgetRestacked {
            id: 2,
            parent: 0,
            old_index: 0,
            new_index: 1,
        };

        assert_eq!(reparented.kind(), EngineEventKind::WidgetReparented);
        assert_eq!(restacked.kind(), EngineEventKind::WidgetRestacked);
    }
}

#[cfg(test)]
mod clipboard_tests {
    use super::*;

    #[test]
    fn the_context_carries_a_clipboard_check_request() {
        let mut ctx = EventCtx::default();

        assert!(!ctx.take_clipboard_check());
        ctx.request_clipboard_check();
        ctx.request_clipboard_check();
        assert!(ctx.take_clipboard_check());
        assert!(!ctx.take_clipboard_check());
    }

    #[test]
    fn the_context_carries_paste_requests_and_a_write_out() {
        let mut ctx = EventCtx::default();

        // Outside event handling there is no widget to answer, so nothing is recorded.
        ctx.request_paste();
        assert!(ctx.take_paste_requests().is_empty());

        ctx.set_source(Some(4));
        ctx.request_paste();
        ctx.request_paste();
        assert_eq!(ctx.take_paste_requests(), vec![4, 4]);
        assert!(ctx.take_paste_requests().is_empty());

        assert_eq!(ctx.take_clipboard_write(), None);
        ctx.set_clipboard_text("out");
        assert_eq!(ctx.take_clipboard_write().as_deref(), Some("out"));
        assert_eq!(ctx.take_clipboard_write(), None);
    }

    #[test]
    fn paste_text_belongs_to_its_widget_and_is_never_filtered() {
        let event = Event::PasteText {
            id: 6,
            text: "Anytown".to_string(),
        };

        assert_eq!(event.kind(), EventKind::PasteText);
        assert_eq!(event.widget(), Some(6));
        assert_eq!(EventKind::PasteText.mask_class(), None);
        assert!(!EventKind::PasteText.propagates());
    }

    #[test]
    fn accessory_clicked_belongs_to_its_widget_and_is_never_filtered() {
        let event = Event::AccessoryClicked {
            id: 4,
            which: AccessorySide::Trailing,
        };

        assert_eq!(event.kind(), EventKind::AccessoryClicked);
        assert_eq!(event.widget(), Some(4));
        assert_eq!(event.widget_id(), Some(4));
        assert_eq!(EventKind::AccessoryClicked.mask_class(), None);
        assert!(!EventKind::AccessoryClicked.propagates());
    }
}
