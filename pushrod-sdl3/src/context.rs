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

//! What `SDL3` has one of per process, shared by the backends of every window: the event pump,
//! the waker, which event types are enabled, the system preferences watch, and the live-resize
//! watch.

use crate::input::{
    DROP_POSITION, InputContext, Wake, hovered_event, to_input_events, touch_device_type,
    types_to_disable,
};
use crate::preferences::{PreferenceWatch, WATCH_INTERVAL, read_system_preferences};
use crate::units::Unit;
use pushrod::backend::Waker;
use pushrod::event::EventMask;
use pushrod::geometry::{Size, point};
use pushrod::input::InputEvent;
use pushrod::preferences::SystemPreferences;
use sdl3::event::{Event, EventWatch, EventWatchCallback, WindowEvent};
use sdl3::gpu::{Device, ShaderFormat};
use sdl3::sys::events::{SDL_Event, SDL_PollEvent, SDL_WaitEventTimeout};
use sdl3::video::SystemTheme;
use sdl3::{EventPump, EventSubsystem, Sdl, VideoSubsystem};
use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::mem::MaybeUninit;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

/// Receives the resize events of the window with an `SDL3` window ID, mid-drag.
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
    /// `SDL3`'s C frames, which aborts the process, so the watch catches the panic and
    /// [`SdlContext::gather`] resumes it once control is back in Rust.
    panic: RefCell<Option<Box<dyn Any + Send>>>,
}

impl LiveSlot {
    /// Continues unwinding with the panic the live-resize watch caught, if there is one.  Call
    /// it only from Rust frames: never from inside a watch or any other `SDL3` callback.
    fn resume_panic(&self) {
        let panic = self.panic.borrow_mut().take();

        if let Some(payload) = panic {
            resume_unwind(payload);
        }
    }
}

/// An `SDL3` event watch that redraws a window while it is being resized.  `SDL3` calls watches
/// from inside platform resize loops, where the normal event pump is blocked.
struct LiveResize {
    /// Shared with the context.
    slot: Rc<LiveSlot>,
    /// Watches may be called from any thread that pushes events; only this one may draw.
    thread: ThreadId,
}

// SAFETY: the `sdl3` crate requires `Send` because a watch may be called from any thread.  The
// callback reads the slot only after checking that it runs on the thread that made the watch, and
// the context, which that thread owns, drops it there.
unsafe impl Send for LiveResize {}

impl EventWatchCallback for LiveResize {
    fn callback(&mut self, event: Event) {
        let Event::Window {
            window_id,
            win_event: WindowEvent::Resized(..),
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
            unit: Unit::of_id(window_id),
            touch: false,
            device: &touch_device_type,
        };
        let events = to_input_events(vec![event], &context, &mut Vec::new());

        self.slot.busy.set(true);
        // SAFETY: the pointer was taken from a live borrow by `gather`, which is blocked in
        // `SDL3` (the caller of this watch) and clears it before it returns; this runs on the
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

/// Takes the next event from `SDL3`'s queue.  The `sdl3` crate's own polling loses where a drag
/// of files is, so that event is read here.
///
/// # Returns
///
/// The event, or `None` if the queue is empty.
fn next_event() -> Option<Event> {
    let mut raw = MaybeUninit::<SDL_Event>::uninit();

    // SAFETY: `SDL_PollEvent` fills the event when it returns `true`; `r#type` says which member
    // of the union was written.  Called only by `SdlContext::poll`, which holds the event pump.
    unsafe {
        if !SDL_PollEvent(raw.as_mut_ptr()) {
            return None;
        }

        let raw = raw.assume_init();

        Some(if raw.r#type == DROP_POSITION {
            hovered_event(raw.drop.windowID.0, raw.drop.x, raw.drop.y)
        } else {
            Event::from_ll(raw)
        })
    }
}

/// The parts of `SDL3` that every window of the process shares.
pub(crate) struct SdlContext {
    // Declared first so the watch is removed before `SDL3` shuts down.
    /// Keeps the live-resize watch registered.
    _live_watch: EventWatch<LiveResize>,
    /// Shared with the live-resize watch.
    live_slot: Rc<LiveSlot>,
    /// The event queue; `SDL3` allows one.
    pub(crate) pump: RefCell<EventPump>,
    /// Wakes a waiting [`SdlContext::gather`] from another thread.
    pub(crate) waker: Option<Waker>,
    /// The event mask of each open window, by `SDL3` window ID.
    masks: RefCell<HashMap<u32, EventMask>>,
    /// Whether a second window was ever opened, so that the cursor, which `SDL3` has one of, must
    /// follow the window under the mouse.
    several: Cell<bool>,
    /// The thread reading the system preferences again, once an engine asked for them.
    preferences: RefCell<Option<PreferenceWatch>>,
    /// The preferences as the platform's tool last gave them, before `SDL3`'s theme is applied.
    read: Cell<SystemPreferences>,
    /// The preferences last handed to the engine.
    reported: Cell<SystemPreferences>,
    /// The GPU device every window's renderer is created on, once an application asked for one
    /// ([`use_gpu_device`](crate::gpu_canvas::use_gpu_device)); `None` inside if it could not be
    /// created.  Declared before `video` so it is destroyed while `SDL3` is running.
    gpu: OnceCell<Option<Device>>,
    pub(crate) video: VideoSubsystem,
    pub(crate) sdl: Sdl,
}

impl SdlContext {
    /// Initializes `SDL3`.
    ///
    /// # Returns
    ///
    /// The context.
    ///
    /// # Errors
    ///
    /// Returns the `SDL3` message if `SDL3`, its video subsystem, or the event pump cannot be
    /// created.
    pub(crate) fn new() -> Result<Rc<Self>, String> {
        // Each window's close button closes that window; the application decides when it ends.
        sdl3::hint::set("SDL_QUIT_ON_LAST_WINDOW_CLOSE", "0");

        // `SDL3` names a key by what the keyboard layout prints on it, with these adjustments;
        // its third default, `hide_numpad`, is left out so the keypad's Enter key stays apart
        // from Return.
        if std::env::var_os("SDL_KEYCODE_OPTIONS").is_none() {
            sdl3::hint::set("SDL_KEYCODE_OPTIONS", "french_numbers,latin_letters");
        }

        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let video = sdl.video().map_err(|e| e.to_string())?;
        let events = sdl.event().map_err(|e| e.to_string())?;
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
            pump: RefCell::new(sdl.event_pump().map_err(|e| e.to_string())?),
            waker,
            masks: RefCell::new(HashMap::new()),
            several: Cell::new(false),
            preferences: RefCell::new(None),
            read: Cell::default(),
            reported: Cell::default(),
            gpu: OnceCell::new(),
            video,
            sdl,
        }))
    }

    /// Returns the GPU device the process's windows share, creating it the first time.
    ///
    /// # Arguments
    ///
    /// * `formats` - The shader formats the application can supply.
    ///
    /// # Returns
    ///
    /// The device, or `None` if `SDL3` could not create one; the failure is logged once.
    pub(crate) fn gpu_device(&self, formats: ShaderFormat) -> Option<Device> {
        self.gpu
            .get_or_init(|| match Device::new(&self.video, formats, false) {
                Ok(device) => Some(device),
                Err(error) => {
                    log::warn!(
                        target: crate::LOG_TARGET,
                        "[context::gpu_device] Could not create a GPU device: {error}"
                    );
                    None
                }
            })
            .clone()
    }

    /// Takes the events waiting in `SDL3`'s queue.
    ///
    /// # Arguments
    ///
    /// * `wait` - How long to block for the first event; `None` returns at once.
    ///
    /// # Returns
    ///
    /// The events of every window, in order.
    pub(crate) fn poll(&self, wait: Option<Duration>) -> Vec<Event> {
        // Held so nothing else reads the queue meanwhile.
        let _pump = self.pump.borrow_mut();

        if let Some(wait) = wait {
            let timeout = i32::try_from(wait.as_millis()).unwrap_or(i32::MAX);

            // SAFETY: the event pump exists, on this thread; with no event to fill, `SDL3` only
            // waits and leaves the event in the queue.
            unsafe { SDL_WaitEventTimeout(std::ptr::null_mut(), timeout) };
        }

        std::iter::from_fn(next_event).collect()
    }

    /// Runs `gather`, which takes events from `SDL3`, and hands the resize events that arrive
    /// while the user is still dragging a window's edge to `live`.
    ///
    /// # Arguments
    ///
    /// * `live` - Called with the `SDL3` window ID and its events, from inside `gather`.  It must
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
    /// * `window` - The `SDL3` window ID.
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
    /// * `window` - The `SDL3` window ID.
    pub(crate) fn remove_window(&self, window: u32) {
        self.change_masks(|masks| {
            masks.remove(&window);
        });
    }

    /// Sets a window's event mask.  An event type is turned off in `SDL3` only when no window
    /// wants it.
    ///
    /// # Arguments
    ///
    /// * `window` - The `SDL3` window ID.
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

        for event_type in before.iter().filter(|t| !after.contains(t)) {
            EventSubsystem::set_event_enabled(*event_type, true);
        }

        for event_type in after.iter().filter(|t| !before.contains(t)) {
            EventSubsystem::set_event_enabled(*event_type, false);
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
        let read = read_system_preferences();
        let now = with_theme(read, VideoSubsystem::get_system_theme());
        let mut watch = self.preferences.borrow_mut();

        if watch.is_none() {
            *watch = PreferenceWatch::start(
                read,
                WATCH_INTERVAL,
                read_system_preferences,
                self.waker.clone(),
            );
        }

        self.read.set(read);
        self.reported.set(now);
        now
    }

    /// Takes the latest change to the system preferences.  The dark appearance comes from `SDL3`,
    /// which hears of a change at once; the rest comes from the watch.
    ///
    /// # Returns
    ///
    /// The newest reading, or `None` if nothing changed or nothing is watched.
    pub(crate) fn take_preferences(&self) -> Option<SystemPreferences> {
        if let Some(read) = self.preferences.borrow().as_ref()?.take_change() {
            self.read.set(read);
        }

        let now = with_theme(self.read.get(), VideoSubsystem::get_system_theme());

        (self.reported.replace(now) != now).then_some(now)
    }
}

/// Applies the theme `SDL3` reports to a reading of the system preferences.
///
/// # Arguments
///
/// * `read` - The preferences, as the platform's settings tool gave them.
/// * `theme` - `SDL3`'s system theme.
///
/// # Returns
///
/// The preferences with the dark appearance of `theme`; unchanged if `SDL3` doesn't know it.
fn with_theme(mut read: SystemPreferences, theme: SystemTheme) -> SystemPreferences {
    match theme {
        SystemTheme::Dark => read.dark = true,
        SystemTheme::Light => read.dark = false,
        SystemTheme::Unknown => {}
    }

    read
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

    /// A window resize, as `SDL3` hands it to an event watch.
    fn resize_event() -> Event {
        Event::Window {
            timestamp: 0,
            window_id: 3,
            win_event: WindowEvent::Resized(10, 10),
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
    fn the_theme_sdl_knows_wins_over_the_tools_reading() {
        let mut dark = SystemPreferences::new().with_high_contrast(true);

        dark.dark = true;

        let light = with_theme(dark, SystemTheme::Light);

        assert!(!light.dark);
        assert!(light.high_contrast, "the other preferences stay");
        assert!(with_theme(light, SystemTheme::Dark).dark);
        assert!(with_theme(dark, SystemTheme::Unknown).dark);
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
