// Waveform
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

//! # Waveform
//!
//! A [`Waveform`] shows audio as a waveform, for audio editors, sound libraries, and media
//! applications: a time ruler with markers and the playhead, a lane for each channel, a scroll
//! bar, and a transport bar with Play and Pause, Stop, Loop, and the time.
//!
//! ```text
//!   0:00       0:05  [1]      0:10       0:15  [2]      0:20     ▼
//!   L  .-/\/\-.___  |███▓▓▓▓▓██|____.-/\/\/\-.__|   .-/\-._   |
//!   R  .-/\/\-.___  |███▓▓▓▓▓██|____.-/\/\/\-.__|   .-/\-._   |
//!   [◄═══════════════════════════════════════════════════════════►]
//!   [▶][■][⟲]  0:07.250 / 0:30.000              Selection 0:06.000 to 0:09.000
//! ```
//!
//! # The audio
//!
//! Give the samples with [`Waveform::audio`] or [`Waveform::set_audio`]: the sample rate, and
//! one list of samples from -1 to 1 for each channel (one for mono, two for stereo, left
//! first).  The waveform keeps them and measures them once, into a cache of the smallest and
//! largest sample of every block of 64 frames, of every 128, and so on up to the whole
//! recording.  Drawing a column then costs the same for an hour of audio as for a second, so a
//! long recording zooms from the whole of it down to its single samples without a pause.
//!
//! Zoomed out, each column of pixels is a line from the smallest to the largest sample under
//! it; zoomed in past one sample a pixel, the samples are joined by lines, with a dot on each
//! once they are six pixels apart.  The closest zoom is 32 pixels a sample.
//!
//! The waveform does not play sound: an application plays the audio and tells the waveform.
//! [`Waveform::play`] moves the playhead in real time, through the
//! [selection](Waveform::get_selection) or to the end, and around again when
//! [looping](Waveform::looping), so it keeps pace with the application's own playback.
//!
//! # Times
//!
//! Times are seconds from the start of the audio, as `f64`, and are kept to the frame: a
//! selection, a marker, or the playhead given between two frames moves to the nearer one.
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Drag across the lanes | selects the time dragged over; the playhead goes to its start |
//! | Shift+click in the lanes | selects from the selection's other end, or the playhead, to there |
//! | Click in the lanes | moves the playhead there and clears the selection |
//! | Click or drag in the ruler | moves the playhead |
//! | Drag a marker's flag | moves the marker |
//! | Click ▶ or ❚❚, Space | plays from the playhead, or pauses |
//! | Click ■ | stops: the playhead goes back to the selection's start, or the start |
//! | Click ⟲, `L` | turns looping on or off |
//! | `M` | adds a marker at the playhead |
//! | Home, End | moves the playhead to the start or the end |
//! | Escape | clears the selection |
//! | Wheel, Left, Right | scrolls |
//! | Ctrl+wheel, `+`, `-` | zooms in or out, keeping the time under the pointer in place |
//! | `0` | zooms out to the whole recording |
//!
//! The scroll bar is a part: `"time"`.
//!
//! # Events
//!
//! What the user selects, marks, or seeks posts [`WaveformChanged`], with the times in
//! seconds; the transport's buttons and keys, and the playhead reaching the end without
//! looping, post [`TransportChanged`].  Register for them with [`WaveformCallbacks`].  Changing
//! the waveform from code posts nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::waveform::{
//!     TransportAction, Waveform, WaveformCallbacks, WaveformChange,
//! };
//!
//! // One second of a 440 Hz tone, at 8,000 frames a second.
//! let tone: Vec<f32> = (0..8_000)
//!     .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 8_000.0).sin() * 0.8)
//!     .collect();
//! let mut engine: Engine<Vec<String>> = Engine::new(size(640, 260), 30);
//! let waveform = engine.add_widget(Waveform::new().audio(8_000, vec![tone]).at(10, 10));
//!
//! engine.on_waveform_change(waveform, |log, _ui, _id, change| match change {
//!     WaveformChange::Selected { start, end } => log.push(format!("{start} to {end}")),
//!     _ => {}
//! });
//! engine.on_transport(waveform, |log, _ui, _id, action, at| {
//!     if action == TransportAction::Play {
//!         log.push(format!("play from {at}"));
//!     }
//! });
//!
//! let waveform = engine.widgets().get_as::<Waveform>(waveform).unwrap();
//!
//! assert_eq!(waveform.duration(), 1.0);
//! ```

mod peaks;

use std::ops::Range;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_bool, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

use peaks::Peaks;

/// The width of a new waveform, as in the mockup.
const WIDTH: u32 = 600;

/// The height of a new waveform, as in the mockup.
const HEIGHT: u32 = 240;

/// The height of the time ruler at the top.
const RULER: i32 = 20;

/// The height of the transport bar at the bottom.
const TRANSPORT: i32 = 30;

/// The width of a transport button; neighbours share a border.
const BUTTON: i32 = 30;

/// The height of a transport button.
const BUTTON_HEIGHT: i32 = 22;

/// The left edge of the first transport button.
const BUTTONS_X: i32 = 6;

/// The space between the last button and the time.
const TIME_GAP: i32 = 12;

/// The fewest frames a pixel shows: 32 pixels a sample.
const MIN_FRAMES_PER_PIXEL: f64 = 1.0 / 32.0;

/// How much one step of the wheel or of `+` and `-` zooms.
const ZOOM_STEP: f64 = 1.5;

/// The fewest pixels between two labels of the ruler.
const LABEL_SPACING: f64 = 80.0;

/// The pixels between samples from which each sample gets a dot.
const DOTS_FROM: f64 = 6.0;

/// How far the pointer moves, in pixels, before a press becomes a drag.
const SLACK: i32 = 3;

/// The pixels the wheel scrolls a step.
const WHEEL_PIXELS: f32 = 40.0;

/// The height of a marker's flag.
const FLAG_HEIGHT: i32 = 12;

/// The size of the text, in points.
const FONT_SIZE: u16 = 12;

/// The color of the lanes' middle lines and the gaps between them.
const RULE: Color = Color::RGBA(200, 200, 200, 255);

/// The color of the ruler's labels, the markers' lines, and the selection's times.
const SOFT: Color = Color::RGBA(90, 90, 90, 255);

/// The seconds between the ruler's labels it may choose from, the closest first.
const LABEL_STEPS: [f64; 22] = [
    0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0,
    120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0,
];

/// The properties a form file can give a waveform.
pub(crate) const PROPERTY_NAMES: [&str; 1] = ["looping"];

/// The events a waveform emits, for the registry.
pub(crate) const WAVEFORM_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "WaveformChanged",
        "The user selected or cleared a time, added or moved a marker, or moved the playhead.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("change", "WaveformChange"),
        ],
    )
    .default_event()
    .with_callback("on_waveform_change"),
    EventInfo::new(
        "TransportChanged",
        "The user played, paused, stopped, or turned looping on or off, or playing reached the \
         end.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("action", "TransportAction"),
            PayloadField::new("at", "f64"),
        ],
    )
    .with_callback("on_transport"),
];

/// What the user did to a [`Waveform`]'s selection, markers, or playhead.  Times are seconds
/// from the start of the audio.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum WaveformChange {
    /// Selected the time from `start` to `end`; the playhead is now at `start`.
    Selected {
        /// Where the selection starts.
        start: f64,
        /// Where it ends, after `start`.
        end: f64,
    },
    /// Cleared the selection.
    SelectionCleared,
    /// Added a marker at the playhead, numbered `index` from 0.
    MarkerAdded {
        /// The marker's number: its place in [`Waveform::get_markers`].
        index: usize,
        /// Where it is.
        at: f64,
    },
    /// Dragged a marker to another time.
    MarkerMoved {
        /// The marker's number: its place in [`Waveform::get_markers`].
        index: usize,
        /// Where it is now.
        at: f64,
    },
    /// Moved the playhead, by clicking in the lanes or the ruler, or with Home or End.
    PlayheadMoved {
        /// Where it is now.
        at: f64,
    },
}

/// Payload of the custom event posted when the user changed a [`Waveform`]'s selection,
/// markers, or playhead.  Receive it with [`WaveformCallbacks::on_waveform_change`], or with
/// `Engine::on_custom::<WaveformChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformChanged {
    /// The waveform.
    pub id: WidgetId,
    /// What changed, with its times.
    pub change: WaveformChange,
}

/// What a [`Waveform`]'s transport did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransportAction {
    /// The user started playing: play the audio from the playhead.
    Play,
    /// The user paused: the playhead stays where it is.
    Pause,
    /// The user stopped: the playhead went back to the selection's start, or the start.
    Stop,
    /// The user turned looping on.
    LoopOn,
    /// The user turned looping off.
    LoopOff,
    /// Playing reached the end of the selection, or of the audio, without looping, and
    /// stopped there.  No button was pressed.
    Ended,
}

/// Payload of the custom event posted when a [`Waveform`]'s transport did something.  Receive
/// it with [`WaveformCallbacks::on_transport`], or with
/// `Engine::on_custom::<TransportChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportChanged {
    /// The waveform.
    pub id: WidgetId,
    /// What the transport did.
    pub action: TransportAction,
    /// Where the playhead is afterwards, in seconds.
    pub at: f64,
}

/// Registers waveform callbacks on an [`Engine`].
pub trait WaveformCallbacks<S> {
    /// Registers a callback that runs each time the user selects or clears a time, adds or
    /// moves a marker, or moves the playhead.  The waveform already holds the change.
    ///
    /// # Arguments
    ///
    /// * `id` - The waveform.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the waveform's ID,
    ///   and what changed.
    fn on_waveform_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, WaveformChange) + 'static;

    /// Registers a callback that runs each time the transport plays, pauses, stops, or turns
    /// looping on or off, and when playing reaches the end.  This is where an application
    /// starts and stops its sound.
    ///
    /// # Arguments
    ///
    /// * `id` - The waveform.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the waveform's ID,
    ///   what the transport did, and where the playhead is, in seconds.
    fn on_transport<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, TransportAction, f64) + 'static;
}

impl<S: 'static> WaveformCallbacks<S> for Engine<S> {
    /// See [`WaveformCallbacks::on_waveform_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The waveform.
    /// * `callback` - The callback.
    fn on_waveform_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, WaveformChange) + 'static,
    {
        self.on_custom::<WaveformChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.change);
            }
        });
    }

    /// See [`WaveformCallbacks::on_transport`].
    ///
    /// # Arguments
    ///
    /// * `id` - The waveform.
    /// * `callback` - The callback.
    fn on_transport<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, TransportAction, f64) + 'static,
    {
        self.on_custom::<TransportChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.action, changed.at);
            }
        });
    }
}

/// One channel: its samples and their peaks.
#[derive(Debug, Clone, Default)]
struct Channel {
    /// The samples, from -1 to 1.
    samples: Vec<f32>,
    /// The smallest and largest sample of each block.
    peaks: Peaks,
}

/// A transport button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    /// Play, or Pause while playing.
    Play,
    /// Stop.
    Stop,
    /// Loop, on or off.
    Loop,
}

impl Button {
    /// The buttons, left to right.
    const ALL: [Button; 3] = [Button::Play, Button::Stop, Button::Loop];
}

/// What a press holds until the button goes up.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hold {
    /// A press in the lanes: a click, or a selection from `anchor` once the pointer moves.
    Select {
        /// The frame the selection runs from.
        anchor: usize,
        /// Where the button went down.
        pressed: Point,
        /// Whether it became a selection.
        moved: bool,
        /// Whether a selection was there before the press.
        had: bool,
    },
    /// A press in the ruler: the playhead follows the pointer.
    Seek,
    /// A press on a marker's flag, which a drag moves.
    Marker {
        /// The marker.
        index: usize,
        /// Where the button went down.
        pressed: Point,
        /// Where the marker was.
        was: usize,
        /// Whether the pointer moved far enough to drag.
        moved: bool,
    },
    /// A press on a transport button.
    Button(Button),
}

/// Audio drawn as a waveform, with a ruler, markers, a playhead, and a transport bar.  See the
/// [module documentation](self).
pub struct Waveform {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The scroll bar.
    parts: PartList,
    /// The frames a second.
    rate: u32,
    /// The channels, all the same length.
    channels: Vec<Channel>,
    /// The frames a pixel shows; `None` to show the whole recording.  Kept within range when
    /// read.
    zoom: Option<f64>,
    /// The frame at the lanes' left edge; kept within range when read.
    left: f64,
    /// The selected frames, the first and the one after the last.
    selection: Option<(usize, usize)>,
    /// The markers' frames, in the order they were added.
    markers: Vec<usize>,
    /// The playhead, in frames; a fraction while playing.
    playhead: f64,
    /// Whether the playhead is moving.
    playing: bool,
    /// Whether playing goes around again at the end.
    looping: bool,
    /// Whether the first tick since playing started has come: the time before it is not
    /// played.
    primed: bool,
    /// What the press in progress holds.
    hold: Option<Hold>,
    /// Whether the pointer is over the button pressed.
    hold_inside: bool,
    /// Whether the user moved the scroll bar since the parts were last synchronized.
    bar_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
    /// Where the pointer last was over the waveform, for zooming around it.
    pointer: Option<Point>,
}

impl std::fmt::Debug for Waveform {
    /// Writes the waveform's state, without its samples.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// Whether writing succeeded.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Waveform")
            .field("rate", &self.rate)
            .field("channels", &self.channels.len())
            .field("frames", &self.frames())
            .field("selection", &self.selection)
            .field("markers", &self.markers)
            .field("playhead", &self.playhead)
            .field("playing", &self.playing)
            .field("looping", &self.looping)
            .finish_non_exhaustive()
    }
}

impl Default for Waveform {
    /// Creates a waveform with no audio; see [`Waveform::new`].
    ///
    /// # Returns
    ///
    /// The new waveform.
    fn default() -> Self {
        Self::new()
    }
}

/// Writes a time as a clock: `M:SS` and its decimals, or `H:MM:SS` and its decimals.
///
/// # Arguments
///
/// * `seconds` - The time.
/// * `decimals` - The digits after the seconds, from 0 to 3.
/// * `hours` - Whether to write the hours, even when there are none.
///
/// # Returns
///
/// Such as `1:05.250` or `0:01:05`.
fn clock(seconds: f64, decimals: usize, hours: bool) -> String {
    let decimals = decimals.min(3);
    let scale = 10_u64.pow(decimals as u32);
    let ticks = (seconds.max(0.0) * scale as f64).round() as u64;
    let (whole, part) = (ticks / scale, ticks % scale);
    let (h, m, s) = (whole / 3600, whole / 60 % 60, whole % 60);
    let mut text = if hours || h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    };

    if decimals > 0 {
        text.push_str(&format!(".{part:0decimals$}"));
    }

    text
}

impl Waveform {
    /// Creates a waveform with no audio, 600 by 240 pixels at the upper left-hand corner of its
    /// parent, as in the mockup.  It takes keyboard focus and does not loop.
    ///
    /// # Returns
    ///
    /// The new waveform.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::SCROLL
                | EventMask::TIMER,
        );

        let mut waveform = Self {
            core,
            parts: PartList::new(),
            rate: 1,
            channels: Vec::new(),
            zoom: None,
            left: 0.0,
            selection: None,
            markers: Vec::new(),
            playhead: 0.0,
            playing: false,
            looping: false,
            primed: false,
            hold: None,
            hold_inside: false,
            bar_moved: false,
            wheel: 0.0,
            pointer: None,
        };

        waveform.set_color(Color::WHITE);
        waveform.set_behavior(Behavior::FOCUSABLE);
        waveform
    }

    /// Sets the upper left-hand corner, relative to the parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The waveform, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The ruler, the scroll bar, and the transport bar keep their
    /// heights; the lanes take the rest.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The waveform, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Gives the audio to show; see [`Waveform::set_audio`].
    ///
    /// # Arguments
    ///
    /// * `rate` - The frames a second, such as 44,100.
    /// * `channels` - The samples of each channel, from -1 to 1.
    ///
    /// # Returns
    ///
    /// The waveform, for chaining.
    #[must_use]
    pub fn audio(mut self, rate: u32, channels: Vec<Vec<f32>>) -> Self {
        self.set_audio(rate, channels);
        self
    }

    /// Sets whether playing goes around again at the end; see [`Waveform::set_looping`].
    ///
    /// # Arguments
    ///
    /// * `looping` - `true` to loop.
    ///
    /// # Returns
    ///
    /// The waveform, for chaining.
    #[must_use]
    pub fn looping(mut self, looping: bool) -> Self {
        self.set_looping(looping);
        self
    }

    /// Replaces the audio, measuring it into the peak cache: one pass over every sample, so an
    /// hour of audio takes a moment here and none when drawn.  The selection and markers are
    /// cleared, the playhead goes to the start, playing stops, and the whole recording is
    /// shown.
    ///
    /// Channels of different lengths are cut to the shortest; a sample that is not a number is
    /// taken as 0, and one beyond -1 or 1 is drawn at the edge of its lane.  No channels, or
    /// empty ones, leave the waveform empty.
    ///
    /// # Arguments
    ///
    /// * `rate` - The frames a second, such as 44,100; 0 is taken as 1.
    /// * `channels` - The samples of each channel: one list for mono, two for stereo, left
    ///   first.
    pub fn set_audio(&mut self, rate: u32, channels: Vec<Vec<f32>>) {
        let frames = channels.iter().map(Vec::len).min().unwrap_or(0);

        self.rate = rate.max(1);
        self.channels = if frames == 0 {
            Vec::new()
        } else {
            channels
                .into_iter()
                .map(|mut samples| {
                    samples.truncate(frames);

                    for sample in &mut samples {
                        if !sample.is_finite() {
                            *sample = 0.0;
                        }
                    }

                    let peaks = Peaks::new(&samples);

                    Channel { samples, peaks }
                })
                .collect()
        };
        self.zoom = None;
        self.left = 0.0;
        self.selection = None;
        self.markers.clear();
        self.playhead = 0.0;
        self.playing = false;
        self.hold = None;
        self.changed();
    }

    /// Returns the sample rate.
    ///
    /// # Returns
    ///
    /// The frames a second.
    pub fn get_rate(&self) -> u32 {
        self.rate
    }

    /// Returns how many channels the audio has.
    ///
    /// # Returns
    ///
    /// The number of lanes: 0 with no audio, 1 for mono, 2 for stereo.
    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    /// Returns the samples of a channel, such as for an application to play the selection.
    ///
    /// # Arguments
    ///
    /// * `index` - The channel, from 0; for stereo, 0 is the left.
    ///
    /// # Returns
    ///
    /// The samples, or `None` when there is no such channel.
    pub fn get_channel(&self, index: usize) -> Option<&[f32]> {
        self.channels.get(index).map(|c| c.samples.as_slice())
    }

    /// Returns how long the audio is, in frames.
    ///
    /// # Returns
    ///
    /// The frames of each channel.
    pub fn frames(&self) -> usize {
        self.channels.first().map_or(0, |c| c.samples.len())
    }

    /// Returns how long the audio is.
    ///
    /// # Returns
    ///
    /// The seconds.
    pub fn duration(&self) -> f64 {
        self.frames() as f64 / f64::from(self.rate)
    }

    /// Returns the selection.
    ///
    /// # Returns
    ///
    /// Its start and end in seconds, or `None` when nothing is selected.
    pub fn get_selection(&self) -> Option<(f64, f64)> {
        self.selection
            .map(|(start, end)| (self.seconds(start as f64), self.seconds(end as f64)))
    }

    /// Returns the selected frames, such as for an application to play or copy them.
    ///
    /// # Returns
    ///
    /// The first frame and the one after the last, or `None` when nothing is selected.
    pub fn selected_frames(&self) -> Option<Range<usize>> {
        self.selection.map(|(start, end)| start..end)
    }

    /// Selects a time, or clears the selection.  The ends may come in either order, and are cut
    /// to the audio; a selection with no frames in it clears the selection.  The playhead
    /// stays where it is.
    ///
    /// # Arguments
    ///
    /// * `selection` - The start and end in seconds, or `None`.
    pub fn set_selection(&mut self, selection: Option<(f64, f64)>) {
        self.selection = selection.and_then(|(a, b)| {
            let (a, b) = (self.frame_of(a), self.frame_of(b));

            (a != b).then(|| (a.min(b), a.max(b)))
        });
        self.set_invalidated(true);
    }

    /// Returns the markers.
    ///
    /// # Returns
    ///
    /// Each marker's time in seconds, in the order they were added; a marker's place is the
    /// number on its flag, less one.
    pub fn get_markers(&self) -> Vec<f64> {
        self.markers
            .iter()
            .map(|&frame| self.seconds(frame as f64))
            .collect()
    }

    /// Replaces the markers.
    ///
    /// # Arguments
    ///
    /// * `markers` - Each marker's time in seconds, cut to the audio, numbered in this order.
    pub fn set_markers(&mut self, markers: impl IntoIterator<Item = f64>) {
        self.markers = markers.into_iter().map(|at| self.frame_of(at)).collect();
        self.set_invalidated(true);
    }

    /// Adds a marker after the others.
    ///
    /// # Arguments
    ///
    /// * `at` - Its time in seconds, cut to the audio.
    ///
    /// # Returns
    ///
    /// Its place in [`Waveform::get_markers`].
    pub fn add_marker(&mut self, at: f64) -> usize {
        self.markers.push(self.frame_of(at));
        self.set_invalidated(true);
        self.markers.len() - 1
    }

    /// Returns where the playhead is.
    ///
    /// # Returns
    ///
    /// The seconds from the start.
    pub fn get_playhead(&self) -> f64 {
        self.seconds(self.playhead)
    }

    /// Moves the playhead, while playing too: an application that plays the audio can call this
    /// now and then with where its sound really is.  The lanes do not scroll to it.
    ///
    /// # Arguments
    ///
    /// * `at` - The seconds from the start, cut to the audio.
    pub fn set_playhead(&mut self, at: f64) {
        self.playhead = self.frame_of(at) as f64;
        self.set_invalidated(true);
    }

    /// Returns whether the playhead is moving.
    ///
    /// # Returns
    ///
    /// `true` while playing.
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Starts the playhead moving in real time, as if the audio were playing; the Play button
    /// becomes Pause.  With a selection, a playhead outside it goes to its start first; without
    /// one, a playhead at the end goes to the start.  Playing stops at the selection's end, or
    /// the audio's, unless [looping](Waveform::set_looping).  Does nothing with no audio.
    pub fn play(&mut self) {
        if self.frames() == 0 {
            return;
        }

        let (start, end) = self.play_range();

        if self.playhead < start as f64 || self.playhead >= end as f64 {
            self.playhead = start as f64;
        }

        self.playing = true;
        self.primed = false;
        self.changed();
    }

    /// Stops the playhead where it is; Pause becomes Play.
    pub fn pause(&mut self) {
        self.playing = false;
        self.set_invalidated(true);
    }

    /// Stops the playhead and takes it back to the selection's start, or the start.
    pub fn stop(&mut self) {
        self.playing = false;
        self.playhead = self.play_range().0 as f64;
        self.changed();
    }

    /// Returns whether playing goes around again at the end.
    ///
    /// # Returns
    ///
    /// `true` when looping.
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// Sets whether playing goes around again, from the selection's end to its start, or from
    /// the audio's end to its start; the Loop button shows it pressed.
    ///
    /// # Arguments
    ///
    /// * `looping` - `true` to loop.
    pub fn set_looping(&mut self, looping: bool) {
        self.looping = looping;
        self.set_invalidated(true);
    }

    /// Returns how far the lanes are zoomed.
    ///
    /// # Returns
    ///
    /// The frames each pixel shows: below 1 when zoomed in past the samples.
    pub fn get_frames_per_pixel(&self) -> f64 {
        self.frames_per_pixel()
    }

    /// Zooms the lanes, keeping the time in their middle in place.  It goes no closer than 32
    /// pixels a sample, and no farther than the whole recording.
    ///
    /// # Arguments
    ///
    /// * `frames` - The frames each pixel shows.
    pub fn set_frames_per_pixel(&mut self, frames: f64) {
        if frames.is_finite() && frames > 0.0 {
            let middle = self.lanes().w as i32 / 2;

            self.zoom_around(frames, middle);
        }
    }

    /// Zooms out to show the whole recording, and keeps showing all of it as the waveform is
    /// resized.
    pub fn zoom_to_fit(&mut self) {
        self.zoom = None;
        self.left = 0.0;
        self.changed();
    }

    /// Returns the time the lanes show.
    ///
    /// # Returns
    ///
    /// The seconds at their left and right edges.
    pub fn visible_time(&self) -> (f64, f64) {
        let left = self.left();

        (
            self.seconds(left),
            self.seconds(left + self.shown()).min(self.duration()),
        )
    }

    /// Scrolls the lanes so that a time is at their left edge, or as near as the audio lets it.
    ///
    /// # Arguments
    ///
    /// * `at` - The seconds from the start.
    pub fn scroll_to(&mut self, at: f64) {
        if at.is_finite() {
            self.left = at * f64::from(self.rate);
            self.left = self.left();
            self.changed();
        }
    }

    /// Repaints, and brings the scroll bar up to date before the next frame.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the seconds of a frame.
    fn seconds(&self, frame: f64) -> f64 {
        frame / f64::from(self.rate)
    }

    /// Returns the frame nearest a time, within the audio.
    fn frame_of(&self, seconds: f64) -> usize {
        let frame = (seconds * f64::from(self.rate)).round();

        if frame.is_nan() {
            0
        } else {
            frame.clamp(0.0, self.frames() as f64) as usize
        }
    }

    /// Returns the frames playing goes through: the selection, or the whole audio.
    fn play_range(&self) -> (usize, usize) {
        self.selection.unwrap_or((0, self.frames()))
    }

    /// Returns the width and height as signed numbers.
    fn extent(&self) -> (i32, i32) {
        let extent = self.get_size();
        let most = i32::from(u16::MAX) as u32;

        (extent.w.min(most) as i32, extent.h.min(most) as i32)
    }

    /// Returns the top of the scroll bar, under the lanes.
    fn bar_top(&self) -> i32 {
        let (_, height) = self.extent();

        (height - TRANSPORT - DEFAULT_THICKNESS as i32).max(RULER + 1)
    }

    /// Returns the lanes: under the ruler, over the scroll bar, inside the border.
    fn lanes(&self) -> Rect {
        let (width, _) = self.extent();
        let top = RULER + 1;

        Rect::new(
            1,
            top,
            (width - 2).max(0) as u32,
            (self.bar_top() - top).max(0) as u32,
        )
    }

    /// Returns the lane of a channel.
    fn lane(&self, channel: usize) -> Rect {
        let lanes = self.lanes();
        let count = self.channels.len().max(1) as u32;
        let height = lanes.h / count;

        Rect::new(
            lanes.x,
            lanes.y + (channel as u32 * height) as i32,
            lanes.w,
            height,
        )
    }

    /// Returns the frames a pixel shows when the whole recording fits.
    fn fit(&self) -> f64 {
        let width = f64::from(self.lanes().w.max(1));

        (self.frames() as f64 / width).max(MIN_FRAMES_PER_PIXEL)
    }

    /// Returns the frames a pixel shows, within range.
    fn frames_per_pixel(&self) -> f64 {
        let fit = self.fit();

        self.zoom.unwrap_or(fit).clamp(MIN_FRAMES_PER_PIXEL, fit)
    }

    /// Returns the frames the lanes show across.
    fn shown(&self) -> f64 {
        f64::from(self.lanes().w) * self.frames_per_pixel()
    }

    /// Returns the frame at the lanes' left edge, within range.
    fn left(&self) -> f64 {
        let most = (self.frames() as f64 - self.shown()).max(0.0);

        self.left.clamp(0.0, most)
    }

    /// Returns the x of a frame, in the waveform's coordinates.
    fn x_of(&self, frame: f64) -> i32 {
        let pixels = ((frame - self.left()) / self.frames_per_pixel()).floor();

        self.lanes().x + pixels.clamp(-1_000_000.0, 1_000_000.0) as i32
    }

    /// Returns the frame under an x, within the audio.
    fn frame_at(&self, x: i32) -> usize {
        let frame = self.left() + f64::from(x - self.lanes().x) * self.frames_per_pixel();

        frame.round().clamp(0.0, self.frames() as f64) as usize
    }

    /// Zooms, keeping the frame some pixels from the lanes' left edge in place.
    fn zoom_around(&mut self, frames: f64, pixels: i32) {
        let anchor = self.left() + f64::from(pixels) * self.frames_per_pixel();

        self.zoom = Some(frames.clamp(MIN_FRAMES_PER_PIXEL, self.fit()));
        self.left = anchor - f64::from(pixels) * self.frames_per_pixel();
        self.left = self.left();
        self.changed();
    }

    /// Scrolls by some pixels.  Returns whether the lanes moved.
    fn scroll_across(&mut self, pixels: f64) -> bool {
        let before = self.left();

        self.left = before + pixels * self.frames_per_pixel();
        self.left = self.left();

        if self.left == before {
            return false;
        }

        self.changed();
        true
    }

    /// Scrolls so that the playhead is in view, a page at a time, as it plays.
    fn follow_playhead(&mut self) {
        let shown = self.shown();
        let left = self.left();

        if self.playhead < left || self.playhead >= left + shown {
            self.left = self.playhead;
            self.left = self.left();
            self.request_arrange_parts();
        }
    }

    /// Returns where each transport button is.
    fn button_rects(&self) -> [Rect; 3] {
        let (_, height) = self.extent();
        let top = height - TRANSPORT + (TRANSPORT - BUTTON_HEIGHT) / 2;

        std::array::from_fn(|n| {
            Rect::new(
                BUTTONS_X + n as i32 * (BUTTON - 1),
                top,
                BUTTON as u32,
                BUTTON_HEIGHT as u32,
            )
        })
    }

    /// Returns the transport button under a point.
    fn button_at(&self, at: Point) -> Option<Button> {
        self.button_rects()
            .iter()
            .position(|r| contains(*r, at))
            .map(|n| Button::ALL[n])
    }

    /// Returns where a marker's flag is drawn in the ruler.
    fn flag(&self, index: usize) -> Rect {
        let digits = (index + 1).to_string().len() as u32;

        Rect::new(
            self.x_of(self.markers[index] as f64),
            2,
            7 * digits + 6,
            FLAG_HEIGHT as u32,
        )
    }

    /// Returns the marker whose flag is under a point; the last drawn wins.
    fn marker_at(&self, at: Point) -> Option<usize> {
        (0..self.markers.len())
            .rev()
            .find(|&index| contains(self.flag(index), at))
    }

    /// Posts what the user changed.
    fn report(&self, change: WaveformChange, ctx: &mut EventCtx) {
        ctx.post(
            EventTarget::ApplicationOnly,
            WaveformChanged {
                id: self.get_id(),
                change,
            },
        );
    }

    /// Posts what the transport did.
    fn announce(&self, action: TransportAction, ctx: &mut EventCtx) {
        ctx.post(
            EventTarget::ApplicationOnly,
            TransportChanged {
                id: self.get_id(),
                action,
                at: self.get_playhead(),
            },
        );
    }

    /// Runs a transport button for the user, and announces it.
    fn press_button(&mut self, button: Button, ctx: &mut EventCtx) {
        if self.frames() == 0 {
            return;
        }

        let action = match button {
            Button::Play if self.playing => {
                self.pause();
                TransportAction::Pause
            }
            Button::Play => {
                self.play();
                TransportAction::Play
            }
            Button::Stop => {
                self.stop();
                TransportAction::Stop
            }
            Button::Loop => {
                self.set_looping(!self.looping);

                if self.looping {
                    TransportAction::LoopOn
                } else {
                    TransportAction::LoopOff
                }
            }
        };

        self.announce(action, ctx);
    }

    /// Moves the playhead for the user, and reports it.
    fn seek(&mut self, frame: usize, ctx: &mut EventCtx) {
        self.playhead = frame as f64;
        self.set_invalidated(true);
        self.report(
            WaveformChange::PlayheadMoved {
                at: self.get_playhead(),
            },
            ctx,
        );
    }

    /// Clears the selection for the user and reports it.  Returns whether there was one.
    fn clear_selection(&mut self, ctx: &mut EventCtx) -> bool {
        if self.selection.take().is_none() {
            return false;
        }

        self.set_invalidated(true);
        self.report(WaveformChange::SelectionCleared, ctx);
        true
    }

    /// Handles the left button going down.
    fn press(&mut self, at: Point, shift: bool) -> Propagation {
        if let Some(button) = self.button_at(at) {
            if self.frames() > 0 {
                self.hold = Some(Hold::Button(button));
                self.hold_inside = true;
                self.set_invalidated(true);
            }

            return Propagation::Stop;
        }

        if self.frames() == 0 {
            return Propagation::Continue;
        }

        let lanes = self.lanes();
        let across = at.x >= lanes.x && at.x < lanes.x + lanes.w as i32;

        if !across {
            return Propagation::Continue;
        }

        if at.y >= 0 && at.y < RULER {
            self.hold = Some(match self.marker_at(at) {
                Some(index) => Hold::Marker {
                    index,
                    pressed: at,
                    was: self.markers[index],
                    moved: false,
                },
                None => {
                    self.playhead = self.frame_at(at.x) as f64;
                    self.set_invalidated(true);
                    Hold::Seek
                }
            });

            return Propagation::Stop;
        }

        if at.y < lanes.y || at.y >= lanes.y + lanes.h as i32 {
            return Propagation::Continue;
        }

        let frame = self.frame_at(at.x);
        // Shift extends the selection from its far end, or from the playhead.
        let anchor = match (shift, self.selection) {
            (true, Some((start, end))) => {
                if frame.abs_diff(start) > frame.abs_diff(end) {
                    start
                } else {
                    end
                }
            }
            (true, None) => self.playhead as usize,
            _ => frame,
        };

        self.hold = Some(Hold::Select {
            anchor,
            pressed: at,
            moved: shift,
            had: self.selection.is_some(),
        });

        if shift {
            self.follow(at);
        }

        Propagation::Stop
    }

    /// Follows the pointer while the button is down.
    fn follow(&mut self, at: Point) {
        let Some(hold) = self.hold else {
            return;
        };
        let far =
            |pressed: Point| (at.x - pressed.x).abs() >= SLACK || (at.y - pressed.y).abs() >= SLACK;

        match hold {
            Hold::Select {
                anchor,
                pressed,
                moved,
                had,
            } => {
                let moved = moved || far(pressed);

                if moved {
                    let frame = self.frame_at(at.x);

                    self.selection =
                        (frame != anchor).then(|| (anchor.min(frame), anchor.max(frame)));
                    self.set_invalidated(true);
                }

                self.hold = Some(Hold::Select {
                    anchor,
                    pressed,
                    moved,
                    had,
                });
            }
            Hold::Seek => {
                let frame = self.frame_at(at.x) as f64;

                if frame != self.playhead {
                    self.playhead = frame;
                    self.set_invalidated(true);
                }
            }
            Hold::Marker {
                index,
                pressed,
                was,
                moved,
            } => {
                let moved = moved || far(pressed);

                if moved {
                    // The flag keeps its place under the pointer.
                    let shift = f64::from(at.x - pressed.x) * self.frames_per_pixel();
                    let frame = (was as f64 + shift).round();

                    self.markers[index] = frame.clamp(0.0, self.frames() as f64) as usize;
                    self.set_invalidated(true);
                }

                self.hold = Some(Hold::Marker {
                    index,
                    pressed,
                    was,
                    moved,
                });
            }
            Hold::Button(button) => {
                let inside = self.button_at(at) == Some(button);

                if inside != self.hold_inside {
                    self.hold_inside = inside;
                    self.set_invalidated(true);
                }
            }
        }
    }

    /// Ends a press: keeps what it did and reports it.
    fn release(&mut self, at: Point, ctx: &mut EventCtx) {
        self.follow(at);

        let Some(hold) = self.hold.take() else {
            return;
        };

        self.set_invalidated(true);

        match hold {
            Hold::Select { moved: true, .. } => match self.selection {
                Some((start, end)) => {
                    self.playhead = start as f64;
                    self.report(
                        WaveformChange::Selected {
                            start: self.seconds(start as f64),
                            end: self.seconds(end as f64),
                        },
                        ctx,
                    );
                }
                None => {
                    // Dragged back to where it started: nothing is selected.
                    self.report(WaveformChange::SelectionCleared, ctx);
                }
            },
            Hold::Select { anchor, had, .. } => {
                if had {
                    self.clear_selection(ctx);
                }

                self.seek(anchor, ctx);
            }
            Hold::Seek => self.report(
                WaveformChange::PlayheadMoved {
                    at: self.get_playhead(),
                },
                ctx,
            ),
            Hold::Marker {
                index,
                was,
                moved: true,
                ..
            } if self.markers[index] != was => self.report(
                WaveformChange::MarkerMoved {
                    index,
                    at: self.seconds(self.markers[index] as f64),
                },
                ctx,
            ),
            Hold::Marker { .. } => {}
            Hold::Button(button) => {
                if std::mem::take(&mut self.hold_inside) && self.button_at(at) == Some(button) {
                    self.press_button(button, ctx);
                }
            }
        }
    }

    /// Handles a wheel step: zooms with Ctrl, and otherwise scrolls.  Returns whether anything
    /// moved.
    fn on_wheel(&mut self, across: f32, down: f32, modifiers: Modifiers) -> bool {
        if self.frames() == 0 {
            return false;
        }

        if modifiers.contains(Modifiers::CTRL) {
            if down == 0.0 {
                return false;
            }

            let lanes = self.lanes();
            let pixels = self
                .pointer
                .map(|at| at.x - lanes.x)
                .filter(|&x| x >= 0 && x < lanes.w as i32)
                .unwrap_or(lanes.w as i32 / 2);
            let before = self.frames_per_pixel();
            let factor = ZOOM_STEP.powf(f64::from(down.abs()));
            let frames = if down > 0.0 {
                before / factor
            } else {
                before * factor
            };

            self.zoom_around(frames, pixels);
            return self.frames_per_pixel() != before;
        }

        let steps = if across == 0.0 { -down } else { across };

        self.wheel += steps * WHEEL_PIXELS;

        let whole = self.wheel.trunc();

        self.wheel -= whole;
        whole != 0.0 && self.scroll_across(f64::from(whole))
    }

    /// Handles a key press.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI)
            || self.frames() == 0
        {
            return Propagation::Continue;
        }

        let middle = self.lanes().w as i32 / 2;
        let page = f64::from((self.lanes().w / 4).max(1));

        match key {
            Key::Char(' ') => self.press_button(Button::Play, ctx),
            Key::Char('l' | 'L') => self.press_button(Button::Loop, ctx),
            Key::Char('m' | 'M') => {
                let index = self.add_marker(self.get_playhead());

                self.report(
                    WaveformChange::MarkerAdded {
                        index,
                        at: self.seconds(self.markers[index] as f64),
                    },
                    ctx,
                );
            }
            Key::Home => {
                self.seek(0, ctx);
                self.follow_playhead();
            }
            Key::End => {
                self.seek(self.frames(), ctx);
                self.follow_playhead();
            }
            Key::Escape if self.hold.is_none() => {
                if !self.clear_selection(ctx) {
                    return Propagation::Continue;
                }
            }
            Key::Left => {
                self.scroll_across(-page);
            }
            Key::Right => {
                self.scroll_across(page);
            }
            Key::Char('+' | '=') => {
                self.zoom_around(self.frames_per_pixel() / ZOOM_STEP, middle);
            }
            Key::Char('-') => {
                self.zoom_around(self.frames_per_pixel() * ZOOM_STEP, middle);
            }
            Key::Char('0') => self.zoom_to_fit(),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Moves the playhead by the time since the last tick while playing, around again or to a
    /// stop at the end.
    fn on_tick(&mut self, elapsed: f64, ctx: &mut EventCtx) {
        if !self.playing {
            return;
        }

        // The time before the first tick was spent starting, not playing.
        if std::mem::replace(&mut self.primed, true) {
            let (start, end) = self.play_range();
            let (start, end) = (start as f64, end as f64);

            self.playhead += elapsed * f64::from(self.rate);

            if self.playhead >= end {
                if self.looping && end > start {
                    self.playhead = start + (self.playhead - end) % (end - start);
                } else {
                    self.playhead = end;
                    self.playing = false;
                    self.announce(TransportAction::Ended, ctx);
                }
            }

            self.follow_playhead();
            self.set_invalidated(true);
        }

        if self.playing {
            ctx.request_animation();
        }
    }

    /// Returns the font the text is drawn in.
    fn font(&self) -> Font {
        self.style().font.as_ref().map_or_else(
            || Font::default().with_size(FONT_SIZE),
            |style| style.font.clone(),
        )
    }

    /// Draws one line of text, cut with an ellipsis where it doesn't fit.
    #[allow(clippy::too_many_arguments)]
    fn text(
        &self,
        p: &mut dyn Painter,
        area: Rect,
        smaller: u16,
        bold: bool,
        color: Color,
        justify: TextJustify,
        text: &str,
    ) {
        if area.w == 0 || area.h == 0 || text.is_empty() {
            return;
        }

        let font = self.font();
        let font = font.with_size(font.size().saturating_sub(smaller).max(1));
        let font = if bold {
            font.with_style(FontStyle::BOLD)
        } else {
            font
        };

        paint::text(
            p,
            area,
            &TextStyle::new(font, color, justify),
            color,
            text,
            Truncate::End,
        );
    }

    /// Returns the pixels the selection covers in the lanes, the first and the one after the
    /// last.
    fn selection_pixels(&self) -> Option<(i32, i32)> {
        let (start, end) = self.selection?;
        let from = self.x_of(start as f64);

        Some((from, self.x_of(end as f64).max(from + 1)))
    }

    /// Draws the ruler: the times, the markers' flags, and the playhead's mark.
    fn paint_ruler(&self, p: &mut dyn Painter, ink: Color, paper: Color) {
        let lanes = self.lanes();
        let right = lanes.x + lanes.w as i32;
        let seconds_per_pixel = self.frames_per_pixel() / f64::from(self.rate);
        let step = LABEL_STEPS
            .into_iter()
            .find(|step| step / seconds_per_pixel >= LABEL_SPACING)
            .unwrap_or(3600.0);
        let decimals = match step {
            s if s >= 1.0 => 0,
            s if s >= 0.1 => 1,
            s if s >= 0.01 => 2,
            _ => 3,
        };
        let hours = self.duration() >= 3600.0;
        let (from, to) = self.visible_time();
        let first = (from / step).floor() as i64;
        let last = (to / step).ceil() as i64;

        p.clip(Some(Rect::new(lanes.x, 0, lanes.w, RULER as u32)));

        for n in first..=last {
            let at = n as f64 * step;
            let x = self.x_of(at * f64::from(self.rate));

            if x < lanes.x || x >= right {
                continue;
            }

            p.fill_rect(Rect::new(x, RULER - 5, 1, 5), ink);
            self.text(
                p,
                Rect::new(x + 3, 2, LABEL_SPACING as u32 - 6, (RULER - 5) as u32),
                2,
                false,
                SOFT,
                TextJustify::Left,
                &clock(at, decimals, hours),
            );
        }

        for index in 0..self.markers.len() {
            let flag = self.flag(index);

            p.fill_rect(flag, ink);
            p.fill_rect(Rect::new(flag.x, flag.y, 1, (RULER - flag.y) as u32), ink);
            self.text(
                p,
                flag,
                2,
                true,
                paper,
                TextJustify::Center,
                &(index + 1).to_string(),
            );
        }

        if self.frames() > 0 {
            let x = self.x_of(self.playhead);

            for row in 0..5 {
                p.fill_rect(
                    Rect::new(x - 4 + row, RULER - 5 + row, (9 - 2 * row) as u32, 1),
                    ink,
                );
            }
        }

        p.clip(None);
        p.fill_rect(Rect::new(0, RULER, self.get_size().w, 1), ink);
    }

    /// Draws the lanes: the selection, each channel's middle line and waveform, the markers'
    /// lines, and the playhead.
    fn paint_lanes(&self, p: &mut dyn Painter, ink: Color, paper: Color) {
        let lanes = self.lanes();
        let selected = self.selection_pixels();
        let inside = |x: i32| selected.is_some_and(|(from, to)| x >= from && x < to);
        let tone = |x: i32| if inside(x) { paper } else { ink };

        p.clip(Some(lanes));

        for channel in 0..self.channels.len() {
            let lane = self.lane(channel);

            p.fill_rect(
                Rect::new(lane.x, lane.y + lane.h as i32 / 2, lane.w, 1),
                RULE,
            );

            if channel > 0 {
                p.fill_rect(Rect::new(lane.x, lane.y, lane.w, 1), ink);
            }
        }

        if let Some((from, to)) = selected {
            p.fill_rect(Rect::new(from, lanes.y, (to - from) as u32, lanes.h), ink);
        }

        for channel in 0..self.channels.len() {
            if self.frames_per_pixel() >= 1.0 {
                self.paint_columns(p, channel, &tone);
            } else {
                self.paint_samples(p, channel, &tone);
            }
        }

        for &frame in &self.markers {
            let x = self.x_of(frame as f64);
            let color = if inside(x) { RULE } else { SOFT };

            // Dotted, every other pixel, so the waveform shows through.
            for y in (lanes.y..lanes.y + lanes.h as i32).step_by(2) {
                p.fill_rect(Rect::new(x, y, 1, 1), color);
            }
        }

        if self.frames() > 0 {
            let x = self.x_of(self.playhead);

            p.fill_rect(Rect::new(x, lanes.y, 1, lanes.h), tone(x));
        }

        if self.channels.len() > 1 {
            for channel in 0..self.channels.len() {
                let lane = self.lane(channel);
                let name = match (self.channels.len(), channel) {
                    (2, 0) => "L".to_string(),
                    (2, _) => "R".to_string(),
                    _ => (channel + 1).to_string(),
                };

                self.text(
                    p,
                    Rect::new(lane.x + 4, lane.y + 2, 20, 14),
                    2,
                    true,
                    SOFT,
                    TextJustify::Left,
                    &name,
                );
            }
        }

        p.clip(None);
    }

    /// Returns the y of a sample in a lane.
    fn y_of(lane: Rect, sample: f32) -> i32 {
        let middle = lane.y + lane.h as i32 / 2;
        let half = (lane.h as i32 / 2 - 2).max(0);

        middle - (f64::from(sample.clamp(-1.0, 1.0)) * f64::from(half)).round() as i32
    }

    /// Draws a channel zoomed out: for each column, a line from its smallest to its largest
    /// sample, read from the peak cache.
    fn paint_columns(&self, p: &mut dyn Painter, channel: usize, tone: &dyn Fn(i32) -> Color) {
        let lane = self.lane(channel);
        let held = &self.channels[channel];
        let per = self.frames_per_pixel();
        let left = self.left();

        for column in 0..lane.w {
            let from = (left + f64::from(column) * per).floor() as usize;
            let to = ((left + f64::from(column + 1) * per).floor() as usize).max(from + 1);
            let Some((low, high)) = held.peaks.range(&held.samples, from, to) else {
                break;
            };
            let (top, bottom) = (Self::y_of(lane, high), Self::y_of(lane, low));
            let x = lane.x + column as i32;

            p.fill_rect(Rect::new(x, top, 1, (bottom - top + 1) as u32), tone(x));
        }
    }

    /// Draws a channel zoomed in past one sample a pixel: the samples joined by lines, with a
    /// dot on each once they are far enough apart.
    fn paint_samples(&self, p: &mut dyn Painter, channel: usize, tone: &dyn Fn(i32) -> Color) {
        let lane = self.lane(channel);
        let samples = &self.channels[channel].samples;
        let spacing = 1.0 / self.frames_per_pixel();
        let first = self.left().floor() as usize;
        let last = ((self.left() + self.shown()).ceil() as usize + 1).min(samples.len());
        let at = |frame: usize| {
            point(
                self.x_of(frame as f64) + (spacing / 2.0) as i32,
                Self::y_of(lane, samples[frame]),
            )
        };

        for frame in first..last {
            let here = at(frame);

            if frame + 1 < last {
                let next = at(frame + 1);

                p.line(here, next, tone((here.x + next.x) / 2));
            }

            if spacing >= DOTS_FROM {
                p.fill_rect(Rect::new(here.x - 1, here.y - 1, 3, 3), tone(here.x));
            }
        }
    }

    /// Draws the transport bar: the buttons, the playhead's time and the length, and the
    /// selection's times.
    fn paint_transport(&self, p: &mut dyn Painter, ink: Color, paper: Color) {
        let (width, height) = self.extent();
        let top = height - TRANSPORT;
        let rects = self.button_rects();

        p.fill_rect(Rect::new(0, top, width.max(0) as u32, 1), ink);

        for (n, rect) in rects.into_iter().enumerate() {
            let button = Button::ALL[n];
            let held = self.hold == Some(Hold::Button(button)) && self.hold_inside;
            let on = held || (button == Button::Loop && self.looping);
            let (fill, glyph) = paint::pressed_colors(on, paper, ink);

            p.fill_rect(rect, fill);
            paint_glyph(p, button, self.playing, rect, glyph);
            paint::border_rect(p, rect, ink, 1);

            if self.frames() == 0 {
                p.wash(rect, paper);
            }
        }

        let hours = self.duration() >= 3600.0;
        let time_x = rects[2].x + BUTTON + TIME_GAP;
        let row = Rect::new(
            time_x,
            top + 1,
            (width - time_x - 8).max(0) as u32,
            (TRANSPORT - 1) as u32,
        );
        let time = format!(
            "{} / {}",
            clock(self.get_playhead(), 3, hours),
            clock(self.duration(), 3, hours)
        );

        self.text(p, row, 0, true, ink, TextJustify::Left, &time);

        if let Some((start, end)) = self.get_selection() {
            let text = format!(
                "Selection {} to {}",
                clock(start, 3, hours),
                clock(end, 3, hours)
            );

            self.text(p, row, 1, false, SOFT, TextJustify::Right, &text);
        }
    }

    /// Returns what a screen reader says of the playhead and the selection.
    fn summary(&self) -> String {
        if self.frames() == 0 {
            return "no audio".to_string();
        }

        let hours = self.duration() >= 3600.0;
        let state = if self.playing { "playing" } else { "stopped" };
        let mut text = format!(
            "{state} at {} of {}",
            clock(self.get_playhead(), 3, hours),
            clock(self.duration(), 3, hours)
        );

        if let Some((start, end)) = self.get_selection() {
            text.push_str(&format!(
                ", selection {} to {}",
                clock(start, 3, hours),
                clock(end, 3, hours)
            ));
        }

        text
    }
}

/// Returns whether a rectangle holds a point.
fn contains(area: Rect, at: Point) -> bool {
    at.x >= area.x
        && at.x < area.x + area.w as i32
        && at.y >= area.y
        && at.y < area.y + area.h as i32
}

/// Draws a transport button's pictogram in the middle of the button: a triangle to play, two
/// bars to pause, a square to stop, or a loop with an arrowhead.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `button` - The button.
/// * `playing` - Whether the Play button shows Pause.
/// * `rect` - The button.
/// * `ink` - The color.
fn paint_glyph(p: &mut dyn Painter, button: Button, playing: bool, rect: Rect, ink: Color) {
    let x = rect.x + (rect.w as i32 - 10) / 2;
    let y = rect.y + (rect.h as i32 - 10) / 2;
    let mut fill = |dx: i32, dy: i32, w: u32, h: u32| {
        p.fill_rect(Rect::new(x + dx, y + dy, w, h), ink);
    };

    match button {
        Button::Play if playing => {
            fill(1, 0, 3, 10);
            fill(6, 0, 3, 10);
        }
        Button::Play => {
            // A triangle pointing right, ten pixels high, one column at a time.
            for column in 0..9 {
                let rows = 10 - column / 2 * 2;

                fill(1 + column, (10 - rows) / 2, 1, rows as u32);
            }
        }
        Button::Stop => fill(1, 1, 8, 8),
        Button::Loop => {
            // A loop: an open box, with an arrowhead on its top edge pointing right.
            fill(0, 2, 10, 1);
            fill(0, 2, 1, 7);
            fill(0, 8, 10, 1);
            fill(9, 5, 1, 4);

            for row in 0..3 {
                fill(5 + row, row, 1, (5 - 2 * row) as u32);
            }
        }
    }
}

impl Widget for Waveform {
    /// Returns the waveform's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the waveform's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the waveform and, before the next frame, its scroll bar.  A
    /// disabled waveform abandons a press in progress; playing goes on.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable the waveform, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.hold = None;
        self.request_arrange_parts();
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::bool("looping", self.looping));
        list
    }

    /// Sets a property by name; the widget's own, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the widget already had it.
    ///
    /// # Errors
    ///
    /// Returns [`pushrod::error::Error::Property`] if there is no such property, it is read
    /// only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "looping" => {
                let looping = expect_bool(name, value)?;

                track(self, |w| w.set_looping(looping))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value says whether it is playing, where the playhead is, the length, and
    /// the selection.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group)
            .with_value(self.summary())
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws the ruler, the lanes, and the transport bar; the scroll bar draws itself.  Colors
    /// set with [`Widget::set_style`] override the background, the waveform, text, borders, and
    /// what is inverted (`foreground`), and the font.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the waveform.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let paper = appearance.background.unwrap_or(self.get_color());

        paint::fill(p, paper);
        self.paint_lanes(p, ink, paper);
        self.paint_ruler(p, ink, paper);
        self.paint_transport(p, ink, paper);
        paint::border(p, self.get_size(), ink, 1);
    }

    /// Selects, seeks, moves markers, runs the transport, scrolls, zooms, and moves the
    /// playhead while playing.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the waveform.
    /// * `ctx` - Posts the events, asks for ticks, and gives the waveform's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the presses, drags, wheel steps, and keys it handles;
    /// otherwise [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::Tick { elapsed } = event {
            self.on_tick(elapsed.as_secs_f64(), ctx);
            return Propagation::Continue;
        }

        if !self.is_enabled() {
            self.hold = None;
            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let local = |at: &Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let at = local(position);

                self.pointer = Some(at);
                self.press(at, ctx.modifiers().contains(Modifiers::SHIFT))
            }
            Event::PointerMoved { position, .. } => {
                let at = local(position);
                let tip = match self.button_at(at) {
                    Some(Button::Play) if self.playing => "Pause",
                    Some(Button::Play) => "Play",
                    Some(Button::Stop) => "Stop",
                    Some(Button::Loop) => "Loop",
                    None => "",
                };

                if self.tooltip() != tip {
                    self.set_tooltip(tip);
                }

                self.pointer = Some(at);

                if self.hold.is_none() {
                    return Propagation::Continue;
                }

                self.follow(at);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } if self.hold.is_some() => {
                self.release(local(position), ctx);
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                if self.on_wheel(precise.x, precise.y, ctx.modifiers()) {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::KeyPressed { key, modifiers, .. } => self.on_key(*key, *modifiers, ctx),
            _ => Propagation::Continue,
        }
    }

    /// Returns the waveform as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the waveform as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Waveform {
    /// Creates the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add("time", ScrollBar::horizontal());
    }

    /// Returns the waveform's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the waveform's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Puts the scroll bar under the lanes, across the whole waveform.
    ///
    /// # Returns
    ///
    /// The part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let area = Rect::new(0, self.bar_top(), self.get_size().w, DEFAULT_THICKNESS + 1);

        self.parts
            .get("time")
            .map(|id| vec![(id, area)])
            .unwrap_or_default()
    }

    /// Notes that the user moved the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if self.is_enabled()
            && matches!(event, Event::ValueChanged { .. })
            && self.parts.name_of(part) == Some("time")
        {
            self.bar_moved = true;
            self.request_arrange_parts();
        }
    }

    /// Follows the scroll bar if the user moved it, brings it up to date with what the lanes
    /// show, and asks for ticks while playing.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Unused: changes are announced as soon as they happen.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        if self.playing {
            cache.request_animation(self.get_id());
        }

        let Some(id) = self.parts.get("time") else {
            return;
        };
        let frames = self.frames() as f64;
        let shown = self.shown();
        let most = (frames - shown).max(0.0);

        if std::mem::take(&mut self.bar_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            self.left = bar.get_value() * most;
            self.set_invalidated(true);
        }

        let left = self.left();
        let enabled = self.is_enabled() && most > 0.0;

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            if bar.is_enabled() != enabled {
                bar.set_enabled(enabled);
            }

            bar.set_proportion(shown, frames.max(shown));

            if most <= 0.0 {
                bar.set_step(0.0);
                bar.set_value(0.0);
            } else {
                bar.set_step((shown / 4.0 / most).min(1.0));

                if ((bar.get_value() * most) - left).abs() >= 1.0 {
                    bar.set_value(left / most);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A waveform with some seconds of a ramp at 1,000 frames a second, mono.
    fn ramp(seconds: usize) -> Waveform {
        let frames = seconds * 1_000;
        let samples = (0..frames).map(|i| i as f32 / frames as f32).collect();

        Waveform::new().audio(1_000, vec![samples])
    }

    #[test]
    fn a_clock_writes_minutes_or_hours_with_its_decimals() {
        assert_eq!(clock(65.25, 3, false), "1:05.250");
        assert_eq!(clock(65.0, 0, false), "1:05");
        assert_eq!(clock(3_725.5, 1, false), "1:02:05.5");
        assert_eq!(clock(5.0, 0, true), "0:00:05");
        assert_eq!(clock(-1.0, 2, false), "0:00.00");
    }

    #[test]
    fn times_are_kept_to_the_frame_and_within_the_audio() {
        let mut waveform = ramp(10);

        waveform.set_playhead(1.2344);
        assert_eq!(waveform.get_playhead(), 1.234);
        waveform.set_playhead(99.0);
        assert_eq!(waveform.get_playhead(), 10.0);
        waveform.set_playhead(f64::NAN);
        assert_eq!(waveform.get_playhead(), 0.0);
    }

    #[test]
    fn a_selection_is_ordered_and_one_with_no_frames_is_none() {
        let mut waveform = ramp(10);

        waveform.set_selection(Some((4.0, 2.5)));
        assert_eq!(waveform.get_selection(), Some((2.5, 4.0)));
        assert_eq!(waveform.selected_frames(), Some(2_500..4_000));
        waveform.set_selection(Some((3.0, 3.0001)));
        assert_eq!(waveform.get_selection(), None);
    }

    #[test]
    fn channels_are_cut_to_the_shortest_and_bad_samples_are_silence() {
        let waveform = Waveform::new().audio(10, vec![vec![0.5, f32::NAN, 0.25], vec![0.1, 0.2]]);

        assert_eq!(waveform.frames(), 2);
        assert_eq!(waveform.get_channel(0), Some(&[0.5, 0.0][..]));
        assert_eq!(waveform.get_channel(2), None);
    }

    #[test]
    fn the_zoom_stays_between_the_samples_and_the_whole_recording() {
        let mut waveform = ramp(3_600);
        let fit = waveform.get_frames_per_pixel();

        assert_eq!(fit, 3_600_000.0 / 598.0);
        waveform.set_frames_per_pixel(0.0001);
        assert_eq!(waveform.get_frames_per_pixel(), MIN_FRAMES_PER_PIXEL);
        waveform.set_frames_per_pixel(1.0e12);
        assert_eq!(waveform.get_frames_per_pixel(), fit);
    }

    #[test]
    fn playing_starts_in_the_selection_and_stop_goes_back_to_its_start() {
        let mut waveform = ramp(10);

        waveform.set_selection(Some((2.0, 3.0)));
        waveform.play();
        assert!(waveform.is_playing());
        assert_eq!(waveform.get_playhead(), 2.0);
        waveform.set_playhead(2.5);
        waveform.pause();
        assert_eq!(waveform.get_playhead(), 2.5);
        waveform.stop();
        assert!(!waveform.is_playing());
        assert_eq!(waveform.get_playhead(), 2.0);
    }

    #[test]
    fn with_no_audio_nothing_plays() {
        let mut waveform = Waveform::new();

        waveform.play();
        assert!(!waveform.is_playing());
        assert_eq!(waveform.duration(), 0.0);
    }
}
