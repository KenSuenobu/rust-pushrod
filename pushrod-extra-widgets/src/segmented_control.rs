// Segmented control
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

//! # Segmented control
//!
//! A [`SegmentedControl`] is a row of joined buttons that share their borders: pick one of them
//! ([`SegmentMode::One`], such as Day / Week / Month) or switch each on and off
//! ([`SegmentMode::Many`], such as Bold / Italic / Underline).  Selected segments are inverted.
//!
//! ```text
//!   ┌──────┬──────┬───────┐
//!   │ Day  │▓Week▓│ Month │
//!   └──────┴──────┴───────┘
//! ```
//!
//! A [`Segment`] shows text, an icon, or both, and can be disabled.  The segments share the
//! control's width equally, or are each sized to their own content
//! ([`SegmentedControl::fit_labels`]).
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Click a segment | selects it (`One`) or toggles it (`Many`) |
//! | Left, Up / Right, Down | moves to the previous / next enabled segment (Left and Right swap right to left) |
//! | Space | selects or toggles the segment the outline is on |
//!
//! # Events
//!
//! In `One` mode, choosing a segment posts [`SegmentSelected`] and emits the engine's
//! `SelectionChanged`.  In `Many` mode it posts [`SegmentToggled`] and emits `Toggled`.
//! Register callbacks with [`SegmentedControlCallbacks`] to get the segment's position, or with
//! `Engine::on_selection_change` and `Engine::on_toggle`.  Changing the control from code emits
//! nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::segmented_control::{
//!     Segment, SegmentMode, SegmentedControl, SegmentedControlCallbacks,
//! };
//!
//! let mut engine: Engine<usize> = Engine::new(size(320, 200), 30);
//! let days = [
//!     Segment::new("Day"),
//!     Segment::new("Week").selected(true),
//!     Segment::new("Month"),
//! ];
//! let view = engine.add_widget(SegmentedControl::new(SegmentMode::One, days).at(20, 20));
//!
//! engine.on_segment_selected(view, |shown, _ui, _id, index| *shown = index);
//!
//! let control = engine.widgets().get_as::<SegmentedControl>(view).unwrap();
//! assert_eq!(control.selected(), Some(1));
//! ```

use std::cell::RefCell;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::SizeHint;
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};

/// The width of each segment of a new control, as for Day / Week / Month in the mockup.
const SEGMENT_WIDTH: u32 = 70;

/// The height of a new control, as in the mockup.
const HEIGHT: u32 = 26;

/// The space around the content of a segment sized to it, both sides together.
const FIT_PADDING: u32 = 24;

/// The least space between a segment's content and each of its borders.
const INSET: u32 = 4;

/// The space between a segment's icon and its text.
const ICON_GAP: u32 = 4;

/// The size an icon is taken to be until it has been measured.
const ICON_SIZE: u32 = 16;

/// The font size of the labels.
const TEXT_SIZE: u16 = 13;

/// The events a segmented control emits, for the registry.
pub(crate) const SEGMENTED_CONTROL_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "SelectionChanged",
        "A segment was selected (One mode).",
        EventKind::SelectionChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .default_event()
    .with_callback("on_selection_change"),
    EventInfo::new(
        "Toggled",
        "A segment was toggled (Many mode).",
        EventKind::Toggled,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("checked", "bool"),
        ],
    )
    .with_callback("on_toggle"),
    EventInfo::new(
        "SegmentSelected",
        "A segment was selected (One mode), with its position.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
        ],
    )
    .with_callback("on_segment_selected"),
    EventInfo::new(
        "SegmentToggled",
        "A segment was toggled (Many mode), with its position.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("index", "usize"),
            PayloadField::new("on", "bool"),
        ],
    )
    .with_callback("on_segment_toggled"),
];

/// How many segments of a [`SegmentedControl`] can be on at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SegmentMode {
    /// At most one, like a group of radio buttons: choosing a segment turns the others off.
    #[default]
    One,
    /// Any number, like a row of check boxes: choosing a segment turns it on or off.
    Many,
}

impl SegmentMode {
    /// Reads a mode by name, for forms.
    ///
    /// # Arguments
    ///
    /// * `name` - `"one"` or `"many"`, in any case.
    ///
    /// # Returns
    ///
    /// The mode, or `None` for another name.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "one" => Some(Self::One),
            "many" => Some(Self::Many),
            _ => None,
        }
    }

    /// Returns the mode's name, as forms write it.
    ///
    /// # Returns
    ///
    /// `"one"` or `"many"`.
    fn name(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Many => "many",
        }
    }
}

/// One button of a [`SegmentedControl`]: its text, its icon, and whether it is on or disabled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Segment {
    /// The text; empty for an icon alone.
    text: String,
    /// The icon's image path.
    icon: Option<String>,
    /// Whether it is selected.
    selected: bool,
    /// Whether it cannot be chosen.
    disabled: bool,
}

impl Segment {
    /// Creates a segment that is off and enabled.
    ///
    /// # Arguments
    ///
    /// * `text` - The text; empty for a segment that shows only an icon.
    ///
    /// # Returns
    ///
    /// The segment.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// Adds an icon, drawn before the text, and inverted while the segment is.
    ///
    /// # Arguments
    ///
    /// * `path` - The image file, or an [`image_data`](pushrod::image_data) key.  A small black
    ///   image on a transparent background suits the flat look.
    ///
    /// # Returns
    ///
    /// The segment, for chaining.
    #[must_use]
    pub fn icon(mut self, path: impl Into<String>) -> Self {
        self.icon = Some(path.into());
        self
    }

    /// Sets whether the segment starts out selected.  In [`SegmentMode::One`] the last selected
    /// segment of a control wins.
    ///
    /// # Arguments
    ///
    /// * `selected` - Whether it is on.
    ///
    /// # Returns
    ///
    /// The segment, for chaining.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets whether the segment is disabled: washed out, skipped by the keyboard, and not
    /// chosen by a click.
    ///
    /// # Arguments
    ///
    /// * `disabled` - Whether it is disabled.
    ///
    /// # Returns
    ///
    /// The segment, for chaining.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Returns the segment's text.
    ///
    /// # Returns
    ///
    /// The text; empty for an icon alone.
    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// Returns the segment's icon.
    ///
    /// # Returns
    ///
    /// The image path, or `None` for text alone.
    pub fn get_icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    /// Returns whether the segment is disabled.
    ///
    /// # Returns
    ///
    /// `true` if it cannot be chosen.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// Payload of the custom event posted when the user selects a segment in [`SegmentMode::One`].
/// Receive it with [`SegmentedControlCallbacks::on_segment_selected`], or with
/// `Engine::on_custom::<SegmentSelected, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentSelected {
    /// The control.
    pub id: WidgetId,
    /// The position of the segment selected, from 0.
    pub index: usize,
}

/// Payload of the custom event posted when the user toggles a segment in [`SegmentMode::Many`].
/// Receive it with [`SegmentedControlCallbacks::on_segment_toggled`], or with
/// `Engine::on_custom::<SegmentToggled, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentToggled {
    /// The control.
    pub id: WidgetId,
    /// The position of the segment toggled, from 0.
    pub index: usize,
    /// Whether it is now on.
    pub on: bool,
}

/// Registers segmented control callbacks, which get the segment's position, on an [`Engine`].
pub trait SegmentedControlCallbacks<S> {
    /// Registers a callback that runs each time the user selects a segment in
    /// [`SegmentMode::One`].
    ///
    /// # Arguments
    ///
    /// * `id` - The control.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the control's ID, and
    ///   the segment's position.
    fn on_segment_selected<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;

    /// Registers a callback that runs each time the user toggles a segment in
    /// [`SegmentMode::Many`].
    ///
    /// # Arguments
    ///
    /// * `id` - The control.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the control's ID, the
    ///   segment's position, and whether it is now on.
    fn on_segment_toggled<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, bool) + 'static;
}

impl<S: 'static> SegmentedControlCallbacks<S> for Engine<S> {
    /// See [`SegmentedControlCallbacks::on_segment_selected`].
    ///
    /// # Arguments
    ///
    /// * `id` - The control.
    /// * `callback` - The callback.
    fn on_segment_selected<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<SegmentSelected, _>(move |state, ui, _source, selected| {
            if selected.id == id {
                callback(state, ui, id, selected.index);
            }
        });
    }

    /// See [`SegmentedControlCallbacks::on_segment_toggled`].
    ///
    /// # Arguments
    ///
    /// * `id` - The control.
    /// * `callback` - The callback.
    fn on_segment_toggled<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, bool) + 'static,
    {
        self.on_custom::<SegmentToggled, _>(move |state, ui, _source, toggled| {
            if toggled.id == id {
                callback(state, ui, id, toggled.index, toggled.on);
            }
        });
    }
}

/// A row of joined buttons: pick one, or toggle several.  See the
/// [module documentation](self).
#[derive(Debug)]
pub struct SegmentedControl {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The buttons, from the left (from the right when right to left).
    segments: Vec<Segment>,
    /// How many can be on.
    mode: SegmentMode,
    /// Whether each segment is sized to its content.
    fit: bool,
    /// The segment the keyboard outline was last put on.
    cursor: Option<usize>,
    /// The segment the left button went down on, until it is released.
    pressed: Option<usize>,
    /// Whether the pointer is still over that segment.
    pressed_inside: bool,
    /// The content widths measured by the last painting; empty until then.
    widths: RefCell<Vec<u32>>,
}

impl SegmentedControl {
    /// Creates a control at the upper left-hand corner of its parent, 26 pixels high and wide enough for segments of 70 pixels each.
    ///
    /// # Arguments
    ///
    /// * `mode` - How many segments can be on.  In [`SegmentMode::One`] only the last segment
    ///   made [`selected`](Segment::selected) stays on.
    /// * `segments` - The segments, in order.
    ///
    /// # Returns
    ///
    /// The new control.
    pub fn new(mode: SegmentMode, segments: impl IntoIterator<Item = Segment>) -> Self {
        let segments: Vec<Segment> = segments.into_iter().collect();
        let count = u32::try_from(segments.len()).unwrap_or(u32::MAX).max(1);
        // Neighbors share a one-pixel border.
        let width = count.saturating_mul(SEGMENT_WIDTH - 1).saturating_add(1);
        let mut core = WidgetCore::new(point(0, 0), size(width, HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION | EventMask::KEYBOARD,
        );

        let mut control = Self {
            core,
            segments,
            mode,
            fit: false,
            cursor: None,
            pressed: None,
            pressed_inside: false,
            widths: RefCell::new(Vec::new()),
        };

        control.set_color(Color::WHITE);
        control.set_behavior(Behavior::FOCUSABLE);
        control.keep_one();
        control
    }

    /// Sets whether each segment is as wide as its own content, instead of all sharing the
    /// control's width equally.  A layout then gives the control the width they need; a
    /// control with less width than that shrinks them together.
    ///
    /// # Arguments
    ///
    /// * `fit` - `true` to size segments to their content.
    ///
    /// # Returns
    ///
    /// The control, for chaining.
    #[must_use]
    pub fn fit_labels(mut self, fit: bool) -> Self {
        self.set_fit(fit);
        self
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The control, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The control, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns how many segments can be on.
    ///
    /// # Returns
    ///
    /// The mode.
    pub fn get_mode(&self) -> SegmentMode {
        self.mode
    }

    /// Returns a segment.
    ///
    /// # Arguments
    ///
    /// * `index` - Its position, from 0.
    ///
    /// # Returns
    ///
    /// The segment, or `None` past the end.
    pub fn get_segment(&self, index: usize) -> Option<&Segment> {
        self.segments.get(index)
    }

    /// Returns the first selected segment: in [`SegmentMode::One`], the selection.
    ///
    /// # Returns
    ///
    /// Its position, or `None` when nothing is on.
    pub fn selected(&self) -> Option<usize> {
        self.segments.iter().position(|s| s.selected)
    }

    /// Returns whether a segment is on.
    ///
    /// # Arguments
    ///
    /// * `index` - Its position.
    ///
    /// # Returns
    ///
    /// `true` if selected; `false` past the end.
    pub fn is_selected(&self, index: usize) -> bool {
        self.segments.get(index).is_some_and(|s| s.selected)
    }

    /// Turns a segment on or off, a disabled one too.  In [`SegmentMode::One`], turning one on
    /// turns the others off.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `index` - Its position.
    /// * `selected` - Whether it is on.
    ///
    /// # Returns
    ///
    /// `true` if anything changed.
    pub fn set_selected(&mut self, index: usize, selected: bool) -> bool {
        if index >= self.segments.len() || self.is_selected(index) == selected {
            return false;
        }

        if selected && self.mode == SegmentMode::One {
            for segment in &mut self.segments {
                segment.selected = false;
            }
        }

        self.segments[index].selected = selected;
        self.set_invalidated(true);
        true
    }

    /// Disables or enables a segment.
    ///
    /// # Arguments
    ///
    /// * `index` - Its position.
    /// * `disabled` - Whether it is disabled.
    ///
    /// # Returns
    ///
    /// `true` if it changed.
    pub fn set_disabled(&mut self, index: usize, disabled: bool) -> bool {
        match self.segments.get_mut(index) {
            Some(segment) if segment.disabled != disabled => {
                segment.disabled = disabled;
                self.set_invalidated(true);
                true
            }
            _ => false,
        }
    }

    /// Sets the mode, keeping the selection legal for it.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode.
    fn set_mode(&mut self, mode: SegmentMode) {
        self.mode = mode;
        self.keep_one();
        self.set_invalidated(true);
    }

    /// Sets how segments are sized.
    ///
    /// # Arguments
    ///
    /// * `fit` - `true` to size them to their content.
    fn set_fit(&mut self, fit: bool) {
        self.fit = fit;
        self.request_layout();
        self.set_invalidated(true);
    }

    /// Replaces the segments with one per line of text.
    ///
    /// # Arguments
    ///
    /// * `lines` - The labels.
    fn set_labels(&mut self, lines: &str) {
        self.segments = lines.lines().map(Segment::new).collect();
        self.cursor = None;
        self.pressed = None;
        self.widths.borrow_mut().clear();
        self.request_layout();
        self.set_invalidated(true);
    }

    /// In `One` mode, turns off every selected segment but the last.
    fn keep_one(&mut self) {
        if self.mode != SegmentMode::One {
            return;
        }

        for segment in self
            .segments
            .iter_mut()
            .rev()
            .filter(|s| s.selected)
            .skip(1)
        {
            segment.selected = false;
        }
    }

    /// Returns whether a segment exists and can be chosen.
    ///
    /// # Arguments
    ///
    /// * `index` - Its position.
    ///
    /// # Returns
    ///
    /// `true` if it is enabled.
    fn is_choosable(&self, index: usize) -> bool {
        self.segments.get(index).is_some_and(|s| !s.disabled)
    }

    /// Returns the segment the keyboard is on: where it was last put, else the first selected
    /// one, else the first; always an enabled one.
    ///
    /// # Returns
    ///
    /// Its position, or `None` when no segment is enabled.
    fn cursor(&self) -> Option<usize> {
        let count = self.segments.len();

        self.cursor
            .filter(|&c| self.is_choosable(c))
            .or_else(|| (0..count).find(|&i| self.is_selected(i) && self.is_choosable(i)))
            .or_else(|| (0..count).find(|&i| self.is_choosable(i)))
    }

    /// Returns where each segment is: neighbors overlap by the one-pixel border they share.
    /// Uses the content as last painted (estimated before the first painting).
    ///
    /// # Returns
    ///
    /// The rectangles, in segment order, relative to the control.
    fn rects(&self) -> Vec<Rect> {
        let bounds = self.get_size();
        let room = u64::from(bounds.w.saturating_sub(1));
        // Each span is a segment's width less the border it shares with the next one.
        let spans: Vec<u64> = if self.fit {
            self.content_widths()
                .into_iter()
                .map(|w| u64::from(w) + u64::from(FIT_PADDING) - 1)
                .collect()
        } else {
            vec![1; self.segments.len()]
        };
        let total: u64 = spans.iter().sum();
        // Equal segments fill the width; fitted ones only shrink to it.
        let scale = if self.fit { total.min(room) } else { room };
        let edge = |sum: u64| (sum * scale).checked_div(total).unwrap_or(0) as i32;
        let mut sum = 0;

        spans
            .iter()
            .map(|span| {
                let left = edge(sum);

                sum += span;

                let rect = Rect::new(left, 0, (edge(sum) - left) as u32 + 1, bounds.h);

                if self.is_rtl() {
                    mirror(rect, bounds.w)
                } else {
                    rect
                }
            })
            .collect()
    }

    /// Returns the width of each segment's icon and text: as last painted, or an estimate.
    ///
    /// # Returns
    ///
    /// The widths, in segment order.
    fn content_widths(&self) -> Vec<u32> {
        let measured = self.widths.borrow();

        if measured.len() == self.segments.len() {
            return measured.clone();
        }

        let per_character = (u32::from(TEXT_SIZE) * 4).div_ceil(7);

        self.segments
            .iter()
            .map(|s| {
                let text = (s.text.chars().count() as u32).saturating_mul(per_character);

                content_width(s.icon.as_ref().map(|_| ICON_SIZE), text)
            })
            .collect()
    }

    /// Returns the style labels are drawn and measured with.
    ///
    /// # Returns
    ///
    /// The appearance's font, or the default at 13 points.
    fn text_style(&self) -> TextStyle {
        let font = self
            .style()
            .font
            .as_ref()
            .map_or_else(|| Font::default().with_size(TEXT_SIZE), |s| s.font.clone());

        TextStyle::new(font, Color::BLACK, TextJustify::Left)
    }

    /// Measures every segment's icon and text, and keeps the result for hit testing.
    ///
    /// # Arguments
    ///
    /// * `p` - Measures.
    ///
    /// # Returns
    ///
    /// Each segment's icon size, if it has one that loads, and its text width.
    fn measure(&self, p: &mut dyn Painter) -> Vec<(Option<Size>, u32)> {
        let style = self.text_style();
        let measured: Vec<(Option<Size>, u32)> = self
            .segments
            .iter()
            .map(|s| {
                let icon = s.icon.as_deref().and_then(|path| p.image_size(path).ok());

                (icon, p.text_width(&style, &s.text))
            })
            .collect();

        *self.widths.borrow_mut() = measured
            .iter()
            .map(|&(icon, text)| content_width(icon.map(|i| i.w), text))
            .collect();
        measured
    }

    /// Returns the segment under a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the control.
    ///
    /// # Returns
    ///
    /// Its position, or `None` outside every segment.
    fn segment_at(&self, at: Point) -> Option<usize> {
        self.rects().iter().position(|r| {
            at.x >= r.x && at.x < r.x + r.w as i32 && at.y >= r.y && at.y < r.y + r.h as i32
        })
    }

    /// Returns whether a segment is drawn inverted: selected, or held down.
    ///
    /// # Arguments
    ///
    /// * `index` - Its position.
    ///
    /// # Returns
    ///
    /// `true` if inverted.
    fn is_inverted(&self, index: usize) -> bool {
        self.is_selected(index) || (self.pressed == Some(index) && self.pressed_inside)
    }

    /// Moves the keyboard outline to the next enabled segment in a direction, wrapping around.
    ///
    /// # Arguments
    ///
    /// * `forward` - `true` for the next segment, `false` for the previous one.
    fn step(&mut self, forward: bool) {
        let count = self.segments.len();
        let Some(from) = self.cursor() else {
            return;
        };
        let by = if forward { 1 } else { count - 1 };

        self.cursor = (1..=count)
            .map(|n| (from + n * by) % count)
            .find(|&i| self.is_choosable(i));
        self.set_invalidated(true);
    }

    /// Selects or toggles a segment for the user, and reports it.
    ///
    /// # Arguments
    ///
    /// * `index` - The segment.
    /// * `ctx` - Posts and emits the events.
    fn choose(&mut self, index: usize, ctx: &mut EventCtx) {
        if !self.is_choosable(index) {
            return;
        }

        let id = self.get_id();

        match self.mode {
            SegmentMode::One => {
                if self.set_selected(index, true) {
                    ctx.post(EventTarget::ApplicationOnly, SegmentSelected { id, index });
                    ctx.emit(Event::SelectionChanged { id });
                }
            }
            SegmentMode::Many => {
                let on = !self.is_selected(index);

                self.set_selected(index, on);
                ctx.post(
                    EventTarget::ApplicationOnly,
                    SegmentToggled { id, index, on },
                );
                ctx.emit(Event::Toggled { id, checked: on });
            }
        }
    }

    /// Handles a key at the control.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `ctx` - Posts the events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the arrow keys and Space.
    fn key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        match key {
            Key::Left => self.step(self.is_rtl()),
            Key::Right => self.step(!self.is_rtl()),
            Key::Up => self.step(false),
            Key::Down => self.step(true),
            Key::Char(' ') => {
                if let Some(index) = self.cursor() {
                    self.cursor = Some(index);
                    self.choose(index, ctx);
                }
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Draws one segment: its face, icon and text, border, and wash if disabled.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `index` - The segment.
    /// * `rect` - Where it goes.
    /// * `measured` - Its icon size and text width.
    fn paint_segment(
        &self,
        p: &mut dyn Painter,
        index: usize,
        rect: Rect,
        (icon, text_width): (Option<Size>, u32),
    ) {
        let segment = &self.segments[index];
        let appearance = self.style();
        let inverted = self.is_inverted(index);
        let (fill, ink) = paint::pressed_colors(
            inverted,
            appearance.background.unwrap_or(self.get_color()),
            appearance.foreground.unwrap_or(Color::BLACK),
        );
        let border = appearance.border_color.unwrap_or(Color::BLACK);

        p.fill_rect(rect, fill);

        let room = rect.w.saturating_sub(2 * INSET);
        let icon = icon.map(|i| size(i.w.min(room), i.h.min(rect.h.saturating_sub(2 * INSET))));
        let icon_width = icon.map(|i| i.w);
        let width = content_width(icon_width, text_width).min(room);
        let left = rect.x + ((rect.w - width) / 2) as i32;
        let mut text_left = left;
        let mut text_room = width;

        if let (Some(extent), Some(path)) = (icon, segment.icon.as_deref()) {
            let used = content_width(icon_width, text_width) - text_width;
            // Right to left, the icon follows the text.
            let x = if self.is_rtl() {
                left + width.saturating_sub(extent.w) as i32
            } else {
                text_left += used as i32;
                left
            };
            let bounds = Rect::new(
                x,
                rect.y + (rect.h.saturating_sub(extent.h) / 2) as i32,
                extent.w,
                extent.h,
            );

            text_room = width.saturating_sub(used);
            // An image that cannot be drawn leaves its space empty.
            let _ = if inverted {
                p.image_inverted(path, bounds)
            } else {
                p.image(path, bounds)
            };
        }

        paint::text(
            p,
            Rect::new(text_left, rect.y, text_room, rect.h),
            &self.text_style(),
            ink,
            &segment.text,
            Truncate::End,
        );
        paint::border_rect(p, rect, border, appearance.border_width.unwrap_or(1));

        if segment.disabled {
            p.wash(rect, Color::WHITE);
        }
    }
}

/// Returns the width of a segment's content.
///
/// # Arguments
///
/// * `icon` - The icon's width, if there is one.
/// * `text` - The text's width; `0` for none.
///
/// # Returns
///
/// Their widths, and the gap between them when there are both.
fn content_width(icon: Option<u32>, text: u32) -> u32 {
    let gap = if icon.is_some() && text > 0 {
        ICON_GAP
    } else {
        0
    };

    icon.unwrap_or(0).saturating_add(gap).saturating_add(text)
}

impl Widget for SegmentedControl {
    /// Returns the control's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the control's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the core properties, `segments`, `mode`, and `fit_labels`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let labels: Vec<&str> = self.segments.iter().map(|s| s.text.as_str()).collect();

        list.push(Property::text("segments", labels.join("\n")));
        list.push(Property::text("mode", self.mode.name()));
        list.push(Property::bool("fit_labels", self.fit));
        list
    }

    /// Sets a property by name.  Setting `segments` replaces the segments with text ones.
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
    /// Returns [`Error::Property`] if there is no such property, the value is the wrong kind,
    /// or `mode` is not `one` or `many`.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "segments" => {
                let lines = expect_text(name, value)?.to_string();

                track(self, |w| w.set_labels(&lines))
            }
            "mode" => {
                let mode = SegmentMode::from_name(expect_text(name, value)?)
                    .ok_or_else(|| Error::property("mode", "must be one or many"))?;

                track(self, |w| w.set_mode(mode))
            }
            "fit_labels" => {
                let PropertyValue::Bool(fit) = *value else {
                    return Err(Error::property("fit_labels", "must be true or false"));
                };

                track(self, |w| w.set_fit(fit))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Reports the width fitted segments need; otherwise the size asked for.
    ///
    /// # Arguments
    ///
    /// * `p` - Measures the content.
    ///
    /// # Returns
    ///
    /// The size hint.
    fn size_hint(&self, p: &mut dyn Painter) -> SizeHint {
        if let Some(hint) = self.explicit_size_hint() {
            return hint;
        }

        let asked = self.requested_size();

        if !self.fit || self.segments.is_empty() {
            return SizeHint::fixed(asked);
        }

        let width = self.measure(p).iter().fold(1u32, |sum, &(icon, text)| {
            sum.saturating_add(content_width(icon.map(|i| i.w), text))
                .saturating_add(FIT_PADDING - 1)
        });

        SizeHint::fixed(size(width, asked.h))
    }

    /// Describes the control to a screen reader: a group whose value is, while focused, the
    /// segment the keyboard is on and whether it is on, else the selected segments.  A segment
    /// without text is named by its position.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let name = |index: usize| match self.segments[index].text.as_str() {
            "" => format!("segment {}", index + 1),
            text => text.to_string(),
        };
        let outlined = self
            .cursor()
            .filter(|_| self.state().contains(VisualState::FOCUSED));
        let value = match outlined {
            Some(index) => {
                let state = if self.is_selected(index) { "on" } else { "off" };

                format!("{}, {state}", name(index))
            }
            None => (0..self.segments.len())
                .filter(|&i| self.is_selected(i))
                .map(name)
                .collect::<Vec<_>>()
                .join(", "),
        };

        AccessInfo::of(self, Role::Group)
            .with_value(value)
            .with_actions(AccessActions::FOCUS)
    }

    /// Returns where the focus outline goes: inside the segment the keyboard is on.
    ///
    /// # Returns
    ///
    /// The outline, or `None` when no segment can take it.
    fn focus_rect(&self) -> Option<Rect> {
        let rect = *self.rects().get(self.cursor()?)?;

        (rect.w > 4 && rect.h > 4)
            .then(|| Rect::new(rect.x + 2, rect.y + 2, rect.w - 4, rect.h - 4))
    }

    /// Returns whether the focus outline is on an inverted segment, so it must be white.
    ///
    /// # Returns
    ///
    /// `true` if the segment under the outline is drawn inverted.
    fn focus_on_dark(&self) -> bool {
        self.cursor().is_some_and(|c| self.is_inverted(c))
    }

    /// Draws the segments flat, with shared one-pixel borders, the selected ones inverted and
    /// the disabled ones washed out.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the control.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let measured = self.measure(p);

        // Fitted segments may not fill the width.
        p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));

        for (index, (rect, content)) in self.rects().into_iter().zip(measured).enumerate() {
            self.paint_segment(p, index, rect, content);
        }
    }

    /// Selects or toggles a segment clicked, and moves and chooses with the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the control's events and gives its window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the control handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } if self.is_enabled() => {
                let Some(index) = self
                    .segment_at(local(*position))
                    .filter(|&i| self.is_choosable(i))
                else {
                    return Propagation::Continue;
                };

                self.cursor = Some(index);
                self.pressed = Some(index);
                self.pressed_inside = true;
                self.set_invalidated(true);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } => {
                if let Some(pressed) = self.pressed {
                    let inside = self.segment_at(local(*position)) == Some(pressed);

                    if inside != self.pressed_inside {
                        self.pressed_inside = inside;
                        self.set_invalidated(true);
                    }
                }

                Propagation::Continue
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let Some(pressed) = self.pressed.take() else {
                    return Propagation::Continue;
                };

                self.pressed_inside = false;
                self.set_invalidated(true);

                if self.is_enabled() && self.segment_at(local(*position)) == Some(pressed) {
                    self.choose(pressed, ctx);
                }

                Propagation::Stop
            }
            Event::KeyPressed { key, modifiers, .. }
                if ctx.phase() == EventPhase::Target
                    && self.is_enabled()
                    && !self.state().contains(VisualState::DISABLED)
                    && !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) =>
            {
                self.key(*key, ctx)
            }
            _ => Propagation::Continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pushrod::backend::headless::{PaintCall, RecordingPainter};

    /// The mockup's Day / Week / Month switch, Week selected.
    fn days() -> SegmentedControl {
        SegmentedControl::new(
            SegmentMode::One,
            [
                Segment::new("Day"),
                Segment::new("Week").selected(true),
                Segment::new("Month"),
            ],
        )
    }

    /// Returns each segment's left edge and width.
    fn spans(control: &SegmentedControl) -> Vec<(i32, u32)> {
        control.rects().iter().map(|r| (r.x, r.w)).collect()
    }

    /// Paints a control and returns what was drawn.
    fn paint_calls(control: &SegmentedControl) -> Vec<PaintCall> {
        let mut painter = RecordingPainter::default();

        control.paint(&mut painter);
        painter.calls
    }

    #[test]
    fn equal_segments_share_their_borders_as_in_the_mockup() {
        assert_eq!(days().get_size(), size(208, 26));
        assert_eq!(spans(&days()), [(0, 70), (69, 70), (138, 70)]);

        let styles =
            SegmentedControl::new(SegmentMode::Many, ["B", "I", "U", "S"].map(Segment::new))
                .size(157, 26);

        assert_eq!(spans(&styles), [(0, 40), (39, 40), (78, 40), (117, 40)]);
    }

    #[test]
    fn fitted_segments_take_their_own_width_and_shrink_to_fit() {
        let control = days().fit_labels(true).size(400, 26);
        let mut painter = RecordingPainter::default();

        // The recording painter is 6 pixels a character.
        control.paint(&mut painter);
        assert_eq!(spans(&control), [(0, 42), (41, 48), (88, 54)]);
        assert_eq!(control.size_hint(&mut painter).preferred, size(142, 26));

        let narrow = control.size(72, 26);
        let last = narrow.rects()[2];

        assert_eq!(last.x + last.w as i32, 72);
    }

    #[test]
    fn selected_segments_are_inverted_and_disabled_ones_washed() {
        let mut control = days();

        control.set_disabled(2, true);

        let calls = paint_calls(&control);
        let rects = control.rects();

        assert!(calls.contains(&PaintCall::FillRect(rects[0], Color::WHITE)));
        assert!(calls.contains(&PaintCall::FillRect(rects[1], Color::BLACK)));
        assert!(calls.contains(&PaintCall::DitherOverlay(rects[2], Color::WHITE)));
        assert!(!calls.contains(&PaintCall::DitherOverlay(rects[0], Color::WHITE)));
    }

    #[test]
    fn a_segment_draws_its_icon_before_its_text_and_inverts_it() {
        let control = SegmentedControl::new(
            SegmentMode::One,
            [
                Segment::new("List").icon("list.png"),
                Segment::new("").icon("grid.png").selected(true),
            ],
        );
        let mut painter = RecordingPainter::default();

        painter.images.insert("list.png".into(), size(16, 16));
        painter.images.insert("grid.png".into(), size(16, 16));
        control.paint(&mut painter);

        // 16 of icon, 4 of gap and 24 of text, centered in 70.
        assert!(painter.calls.contains(&PaintCall::Image(
            "list.png".into(),
            Rect::new(13, 5, 16, 16)
        )));
        assert!(painter.calls.iter().any(|c| matches!(
            c,
            PaintCall::Text(r, t, _) if t == "List" && r.x == 33
        )));
        assert!(painter.calls.contains(&PaintCall::ImageInverted(
            "grid.png".into(),
            Rect::new(96, 5, 16, 16)
        )));
    }

    #[test]
    fn only_one_segment_stays_selected_in_one_mode() {
        let both = [
            Segment::new("A").selected(true),
            Segment::new("B").selected(true),
        ];
        let one = SegmentedControl::new(SegmentMode::One, both.clone());

        assert_eq!(one.selected(), Some(1));
        assert!(!one.is_selected(0));

        let mut many = SegmentedControl::new(SegmentMode::Many, both);

        assert_eq!(many.get_mode(), SegmentMode::Many);
        assert!(many.is_selected(0) && many.is_selected(1));
        assert!(many.set_selected(0, false));
        assert!(many.set_selected(0, true));
        assert!(many.is_selected(1));

        many.set_property("mode", &PropertyValue::Text("one".into()))
            .unwrap();
        assert_eq!(many.selected(), Some(1));

        let mut one = many;

        assert!(one.set_selected(0, true));
        assert!(!one.is_selected(1));
        assert!(!one.set_selected(0, true));
        assert!(!one.set_selected(9, true));
        assert!(!one.set_disabled(9, true));
    }

    #[test]
    fn the_keyboard_outline_skips_disabled_segments_and_wraps() {
        let mut control = days();

        assert_eq!(control.cursor(), Some(1));
        control.set_disabled(2, true);
        control.step(true);
        assert_eq!(control.cursor(), Some(0));
        control.step(false);
        assert_eq!(control.cursor(), Some(1));
        assert!(control.focus_on_dark());

        control.set_disabled(0, true);
        control.set_disabled(1, true);
        control.step(true);
        assert_eq!(control.cursor(), None);
        assert_eq!(control.focus_rect(), None);
    }

    #[test]
    fn empty_controls_are_harmless() {
        let mut control = SegmentedControl::new(SegmentMode::One, []).fit_labels(true);

        assert!(paint_calls(&control).len() <= 1);
        assert_eq!(control.selected(), None);
        control.step(true);
        assert_eq!(control.cursor(), None);
    }

    #[test]
    fn forms_read_and_write_its_properties() {
        let mut control = days();

        for (name, value) in [
            ("segments", PropertyValue::Text("B\nI\nU".into())),
            ("mode", PropertyValue::Text("Many".into())),
            ("fit_labels", PropertyValue::Bool(true)),
        ] {
            assert!(control.set_property(name, &value).unwrap(), "{name}");
        }

        assert_eq!(control.get_segment(2).map(Segment::get_text), Some("U"));
        assert_eq!(control.get_mode(), SegmentMode::Many);
        assert!(
            control
                .set_property("mode", &PropertyValue::Text("some".into()))
                .is_err()
        );
        assert!(
            control
                .set_property("fit_labels", &PropertyValue::Int(1))
                .is_err()
        );
    }
}
