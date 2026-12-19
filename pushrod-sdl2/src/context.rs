// SdlContext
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

//! What `SDL2` has one of per process, shared by the backends of every window: the event pump,
//! the waker, which event types are enabled, the system preferences watch, and the live-resize
//! watch.

use crate::input::{InputContext, Wake, to_input_events, touch_device_type, types_to_disable};
use pushrod::backend::Waker;
use pushrod::event::EventMask;
use pushrod::geometry::{Size, point};
use pushrod::input::InputEvent;
use pushrod::preferences::SystemPreferences;
use pushrod::preferences::system::{PreferenceWatch, WATCH_INTERVAL, read_system_preferences};
use sdl2::event::{Event, EventWatch, EventWatchCallback, WindowEvent};
use sdl2::{EventPump, Sdl, VideoSubsystem};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

/// Receives the resize events of the window with an `SDL2` window ID, mid-drag.
pub(crate) type LiveFn<'a> = dyn FnMut(u32, Vec<InputEvent>) + 'a;

/// Where the live-resize watch finds the caller's closure while events are being gathered.  The
/// pointer is set only for the duration of one [`SdlContext::gather`] call.
#[derive(Default)]
struct LiveSlot {
    /// The caller's closure.
    live: Cell<Option<*mut LiveFn<'static>>>,
    /// `true` while the closure runs, so it is not re-entered.
    busy: Cell<bool>,
    /// The panic the closure raised inside the watch.  Unwinding out of the watch would cross
    /// `SDL2`'s C frames, which aborts the process, so the watch catches the panic and
    /// [`SdlContext::gather`] resumes it once control is back in Rust.
    panic: RefCell<Option<Box<dyn Any + Send>>>,
}

impl LiveSlot {
    /// Continues unwinding with the panic the live-resize watch caught, if there is one.  Call
    /// it only from Rust frames: never from inside a watch or any other `SDL2` callback.
    fn resume_panic(&self) {
        let panic = self.panic.borrow_mut().take();

        if let Some(payload) = panic {
            resume_unwind(payload);
        }
    }
}

/// An `SDL2` event watch that redraws a window while it is being resized.  `SDL2` calls watches
/// from inside platform resize loops, where the normal event pump is blocked.
struct LiveResize {
    /// Shared with the context.
    slot: Rc<LiveSlot>,
    /// Watches may be called from any thread that pushes events; only this one may draw.
    thread: ThreadId,
}

impl EventWatchCallback for LiveResize {
    fn callback(&mut self, event: Event) {
        let Event::Window {
            window_id,
            win_event: WindowEvent::SizeChanged(..),
            ..
        } = event
        else {
            return;
        };

        if thread::current().id() != self.thread
            || self.slot.busy.get()
            || self.slot.panic.borrow().is_some()
        {
            return;
        }

        let Some(live) = self.slot.live.get() else {
            return;
        };

        let context = InputContext {
            pointer: point(0, 0),
            window: Size::default(),
            touch: false,
            device: &touch_device_type,
        };
        let events = to_input_events(vec![event], &context, &mut Vec::new());

        self.slot.busy.set(true);
        // SAFETY: the pointer was taken from a live borrow by `gather`, which is blocked in
        // `SDL2` (the caller of this watch) and clears it before it returns; this runs on the
        // same thread, and `busy` prevents re-entry.
        let result = catch_unwind(AssertUnwindSafe(|| unsafe { (*live)(window_id, events) }));

        self.slot.busy.set(false);

        // The watch is called from C: a panic must not unwind out of it.  It is kept and resumed
        // by `gather`.
        if let Err(payload) = result {
            *self.slot.panic.borrow_mut() = Some(payload);
        }
    }
}

/// The parts of `SDL2` that every window of the process shares.
pub(crate) struct SdlContext {
    // Declared first so the watch is removed before `SDL2` shuts down.
    /// Keeps the live-resize watch registered.
    _live_watch: EventWatch<'static, LiveResize>,
    /// Shared with the live-resize watch.
    live_slot: Rc<LiveSlot>,
    /// The event queue; `SDL2` allows one.
    pub(crate) pump: RefCell<EventPump>,
    /// Wakes a waiting [`SdlContext::gather`] from another thread.
    pub(crate) waker: Option<Waker>,
    /// The event mask of each open window, by `SDL2` window ID.
    masks: RefCell<HashMap<u32, EventMask>>,
    /// Whether a second window was ever opened, so that the cursor and text input, which `SDL2`
    /// has one of, must follow the window in use.
    several: Cell<bool>,
    /// The thread reading the system preferences again, once an engine asked for them.
    preferences: RefCell<Option<PreferenceWatch>>,
    pub(crate) video: VideoSubsystem,
    pub(crate) sdl: Sdl,
}

impl SdlContext {
    /// Initializes `SDL2`.
    ///
    /// # Returns
    ///
    /// The context.
    ///
    /// # Errors
    ///
    /// Returns the `SDL2` message if `SDL2`, its video subsystem, or the event pump cannot be
    /// created.
    pub(crate) fn new() -> Result<Rc<Self>, String> {
        #[cfg(target_os = "windows")]
        if std::env::var_os("SDL_WINDOWS_DPI_SCALING").is_none() {
            sdl2::hint::set("SDL_WINDOWS_DPI_SCALING", "1");
        }

        // Let the platform show its own input-method candidate window next to the caret.
        if std::env::var_os("SDL_IME_SHOW_UI").is_none() {
            sdl2::hint::set("SDL_IME_SHOW_UI", "1");
        }

        let sdl = sdl2::init()?;
        let video = sdl.video()?;
        let events = sdl.event()?;
        let waker = if events.register_custom_event::<Wake>().is_ok() {
            let sender = Mutex::new(events.event_sender());
            let waker: Waker = Arc::new(move || {
                if let Ok(sender) = sender.lock()
                    && let Err(error) = sender.push_custom_event(Wake)
                {
                    log::warn!(
                        target: crate::LOG_TARGET,
                        "[context::waker] Could not wake the event loop: {error}"
                    );
                }
            });

            Some(waker)
        } else {
            None
        };
        let live_slot = Rc::new(LiveSlot::default());
        let live_watch = events.add_event_watch(LiveResize {
            slot: Rc::clone(&live_slot),
            thread: thread::current().id(),
        });

        Ok(Rc::new(Self {
            _live_watch: live_watch,
            live_slot,
            pump: RefCell::new(sdl.event_pump()?),
            waker,
            masks: RefCell::new(HashMap::new()),
            several: Cell::new(false),
            preferences: RefCell::new(None),
            video,
            sdl,
        }))
    }

    /// Takes the events waiting in `SDL2`'s queue.
    ///
    /// # Arguments
    ///
    /// * `wait` - How long to block for the first event; `None` returns at once.
    ///
    /// # Returns
    ///
    /// The events of every window, in order.
    pub(crate) fn poll(&self, wait: Option<Duration>) -> Vec<Event> {
        let mut pump = self.pump.borrow_mut();
        let mut raw = Vec::new();

        if let Some(wait) = wait {
            let ms = wait.as_millis().min(u32::MAX as u128) as u32;

            raw.extend(pump.wait_event_timeout(ms));
        }

        raw.extend(pump.poll_iter());
        raw
    }

    /// Runs `gather`, which takes events from `SDL2`, and hands the resize events that arrive
    /// while the user is still dragging a window's edge to `live`.
    ///
    /// # Arguments
    ///
    /// * `live` - Called with the `SDL2` window ID and its events, from inside `gather`.  It must
    ///   not use the event pump.
    /// * `gather` - Takes the events.
    ///
    /// # Returns
    ///
    /// What `gather` returned.
    pub(crate) fn gather<R>(&self, live: &mut LiveFn<'_>, gather: impl FnOnce() -> R) -> R {
        // SAFETY: the lifetime is erased only while this call runs; the pointer is cleared
        // before it returns, so the watch never sees it afterward.
        let live: *mut LiveFn<'static> = unsafe { std::mem::transmute(live as *mut LiveFn<'_>) };

        self.live_slot.live.set(Some(live));

        let gathered = gather();

        self.live_slot.live.set(None);

        // Back in Rust: the application's panic from the live-resize watch continues unwinding.
        self.live_slot.resume_panic();

        gathered
    }

    /// Notes a window that opened.  Its mask is every event until it sets another.
    ///
    /// # Arguments
    ///
    /// * `window` - The `SDL2` window ID.
    pub(crate) fn add_window(&self, window: u32) {
        self.change_masks(|masks| {
            masks.insert(window, EventMask::ALL);
        });

        if self.masks.borrow().len() > 1 {
            self.several.set(true);
        }
    }

    /// Forgets a window that closes.
    ///
    /// # Arguments
    ///
    /// * `window` - The `SDL2` window ID.
    pub(crate) fn remove_window(&self, window: u32) {
        self.change_masks(|masks| {
            masks.remove(&window);
        });
    }

    /// Sets a window's event mask.  An event type is turned off in `SDL2` only when no window
    /// wants it.
    ///
    /// # Arguments
    ///
    /// * `window` - The `SDL2` window ID.
    /// * `mask` - The classes of events its engine handles.
    pub(crate) fn set_mask(&self, window: u32, mask: EventMask) {
        self.change_masks(|masks| {
            masks.insert(window, mask);
        });
    }

    /// Changes the windows' masks and turns event types on and off to match.
    ///
    /// # Arguments
    ///
    /// * `change` - Changes the masks.
    fn change_masks(&self, change: impl FnOnce(&mut HashMap<u32, EventMask>)) {
        let mut masks = self.masks.borrow_mut();
        let before = types_to_disable(wanted(&masks));

        change(&mut masks);

        let after = types_to_disable(wanted(&masks));

        if before == after {
            return;
        }

        let mut pump = self.pump.borrow_mut();

        for event_type in before.iter().filter(|t| !after.contains(t)) {
            pump.enable_event(*event_type);
        }

        for event_type in after.iter().filter(|t| !before.contains(t)) {
            pump.disable_event(*event_type);
        }
    }

    /// Returns whether more than one window was ever open.
    ///
    /// # Returns
    ///
    /// `true` from the moment a second window opens.
    pub(crate) fn has_several(&self) -> bool {
        self.several.get()
    }

    /// Reads the system preferences and starts watching them; a second call only reads them.
    ///
    /// # Returns
    ///
    /// The preferences now.
    pub(crate) fn watch_preferences(&self) -> SystemPreferences {
        let now = read_system_preferences();
        let mut watch = self.preferences.borrow_mut();

        if watch.is_none() {
            *watch = PreferenceWatch::start(
                now,
                WATCH_INTERVAL,
                read_system_preferences,
                self.waker.clone(),
            );
        }

        now
    }

    /// Takes the latest change to the system preferences.
    ///
    /// # Returns
    ///
    /// The newest reading, or `None` if nothing changed or nothing is watched.
    pub(crate) fn take_preferences(&self) -> Option<SystemPreferences> {
        self.preferences
            .borrow()
            .as_ref()
            .and_then(PreferenceWatch::take_change)
    }
}

/// Returns the classes of events that at least one window wants.
///
/// # Arguments
///
/// * `masks` - Each window's mask.
///
/// # Returns
///
/// The union of the masks; every class while no window is open.
fn wanted(masks: &HashMap<u32, EventMask>) -> EventMask {
    masks
        .values()
        .copied()
        .reduce(|all, mask| all | mask)
        .unwrap_or(EventMask::ALL)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window resize, as `SDL2` hands it to an event watch.
    fn resize_event() -> Event {
        Event::Window {
            timestamp: 0,
            window_id: 3,
            win_event: WindowEvent::SizeChanged(10, 10),
        }
    }

    /// A watch that finds `live` in its slot.  The closure must outlive the watch's last call.
    fn watch(live: &mut LiveFn<'_>) -> LiveResize {
        // SAFETY: only the lifetime bound is erased, as `gather` does; each test's closure
        // outlives its watch.
        let live: *mut LiveFn<'static> = unsafe { std::mem::transmute(live as *mut LiveFn<'_>) };
        let slot = Rc::new(LiveSlot::default());

        slot.live.set(Some(live));

        LiveResize {
            slot,
            thread: thread::current().id(),
        }
    }

    #[test]
    fn the_watch_reports_which_window_is_resized() {
        let mut seen = Vec::new();
        let mut live = |window, events: Vec<InputEvent>| seen.push((window, events));

        watch(&mut live).callback(resize_event());

        assert_eq!(seen, [(3, vec![InputEvent::Resized(Size::new(10, 10))])]);
    }

    #[test]
    fn the_watch_keeps_the_applications_panic_instead_of_unwinding_into_sdl() {
        let mut live = |_, _| panic!("app panic");
        let mut watch = watch(&mut live);

        // The watch returns normally: this is the C frame, which must never see an unwind.
        watch.callback(resize_event());

        assert!(!watch.slot.busy.get(), "the watch can run again");
        assert!(watch.slot.panic.borrow().is_some(), "the panic is kept");

        // A second resize before the poll returns does not run the closure again.
        watch.callback(resize_event());

        let resumed = catch_unwind(AssertUnwindSafe(|| watch.slot.resume_panic()));
        let payload = resumed.expect_err("the panic resumes in Rust");

        assert_eq!(payload.downcast_ref::<&str>(), Some(&"app panic"));
        assert!(
            watch.slot.panic.borrow().is_none(),
            "the panic resumes once"
        );
    }

    #[test]
    fn resuming_without_a_panic_does_nothing() {
        LiveSlot::default().resume_panic();
    }

    #[test]
    fn an_event_class_is_wanted_while_any_window_wants_it() {
        let mut masks = HashMap::new();

        assert_eq!(wanted(&masks), EventMask::ALL);

        masks.insert(1, EventMask::KEYBOARD);
        assert_eq!(wanted(&masks), EventMask::KEYBOARD);

        masks.insert(2, EventMask::SCROLL);
        assert_eq!(wanted(&masks), EventMask::KEYBOARD | EventMask::SCROLL);
    }
}
