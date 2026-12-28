// Record navigator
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

//! # Record navigator
//!
//! A [`RecordNavigator`] is the bar of buttons a form bound to data shows to move between its
//! records and to save or cancel an edit: First, Previous, Next, and Last, then Add, Delete, Save,
//! and Cancel.  Each button is a glyph with a tooltip that names it.
//!
//! ```text
//!   ┌──┬──┬──┬──┐  ┌──┬──┬──┬──┐
//!   │|◄│ ◄│ ►│►|│  │ +│ −│ ✓│ ✗│
//!   └──┴──┴──┴──┘  └──┴──┴──┴──┘
//! ```
//!
//! The bar holds no records.  It shows a [`RecordSource`], a small trait that any data model
//! implements: the bar asks the source which commands it allows ([`RecordSource::allows`]) and
//! enables or disables each button from the answer, and a click, or Space or Return on the
//! outlined button, runs the command on the source ([`RecordSource::run`]).  A button the source
//! does not allow is dimmed and does nothing.
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Click a button | runs its command |
//! | Rest the pointer on a button | shows its name as a tooltip |
//! | Left, Right | moves the outline to the previous or next enabled button (swapped right to left) |
//! | Home, End | moves the outline to the first or last enabled button |
//! | Space, Return | runs the command of the outlined button |
//!
//! # Keeping the buttons current
//!
//! The bar reads the source whenever it handles an event and after it runs a command.  When the
//! source changes some other way, such as a field edited in the form or a record loaded by a
//! worker, call [`RecordNavigator::refresh`] and the buttons follow.
//!
//! # Events
//!
//! Running a command posts [`RecordCommanded`].  Register a callback with
//! [`RecordNavigatorCallbacks::on_record_command`], or use
//! `Engine::on_custom::<RecordCommanded, _>`.  The command has already run on the source when
//! the event arrives.  Changing the bar from code emits nothing.
//!
//! # Examples
//!
//! ```rust
//! use std::cell::RefCell;
//! use std::rc::Rc;
//!
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::record_navigator::{
//!     RecordCommand, RecordNavigator, RecordNavigatorCallbacks, RecordSource,
//! };
//!
//! /// Three records, and the one being shown.
//! struct Records {
//!     at: usize,
//! }
//!
//! impl RecordSource for Records {
//!     fn allows(&self, command: RecordCommand) -> bool {
//!         match command {
//!             RecordCommand::First | RecordCommand::Previous => self.at > 0,
//!             RecordCommand::Next | RecordCommand::Last => self.at < 2,
//!             _ => false,
//!         }
//!     }
//!
//!     fn run(&mut self, command: RecordCommand) {
//!         match command {
//!             RecordCommand::First => self.at = 0,
//!             RecordCommand::Previous => self.at -= 1,
//!             RecordCommand::Next => self.at += 1,
//!             RecordCommand::Last => self.at = 2,
//!             _ => {}
//!         }
//!     }
//! }
//!
//! let mut engine: Engine<usize> = Engine::new(size(320, 80), 30);
//! let records = Rc::new(RefCell::new(Records { at: 0 }));
//! let bar = engine.add_widget(RecordNavigator::new(records.clone()).at(20, 20));
//!
//! engine.on_record_command(bar, |moves, _ui, _id, _command| *moves += 1);
//!
//! let navigator = engine.widgets().get_as::<RecordNavigator>(bar).unwrap();
//! assert!(!navigator.is_command_enabled(RecordCommand::First));
//! assert!(navigator.is_command_enabled(RecordCommand::Next));
//! ```

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::SizeHint;
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};

/// The width of a button, as in the mockup.
const BUTTON_WIDTH: u32 = 30;

/// The height of the bar, as in the mockup.
const HEIGHT: u32 = 26;

/// The space between the moving buttons and the editing buttons, as in the mockup.
const GROUP_GAP: u32 = 12;

/// How many buttons each of the two groups holds.
const GROUP_SIZE: usize = 4;

/// The width and height of a glyph, centered in its button.
const GLYPH: i32 = 10;

/// The events a record navigator emits, for the registry.
pub(crate) const RECORD_NAVIGATOR_EVENTS: &[EventInfo] = &[EventInfo::new(
    "RecordCommanded",
    "A button ran its command on the record source.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("command", "RecordCommand"),
    ],
)
.default_event()
.with_callback("on_record_command")];

/// What a button of a [`RecordNavigator`] asks of its [`RecordSource`], in the order the buttons
/// are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordCommand {
    /// Go to the first record.
    First,
    /// Go to the record before the current one.
    Previous,
    /// Go to the record after the current one.
    Next,
    /// Go to the last record.
    Last,
    /// Start a new record.
    Add,
    /// Delete the current record.
    Delete,
    /// Keep the edits made to the current record.
    Save,
    /// Throw away the edits made to the current record.
    Cancel,
}

impl RecordCommand {
    /// Every command, in the order of the buttons from the left.
    const ALL: [RecordCommand; 8] = [
        Self::First,
        Self::Previous,
        Self::Next,
        Self::Last,
        Self::Add,
        Self::Delete,
        Self::Save,
        Self::Cancel,
    ];

    /// Returns the name the button shows as its tooltip and a screen reader speaks.
    ///
    /// # Returns
    ///
    /// The name, such as `Next record`.
    pub fn label(self) -> &'static str {
        match self {
            Self::First => "First record",
            Self::Previous => "Previous record",
            Self::Next => "Next record",
            Self::Last => "Last record",
            Self::Add => "Add a record",
            Self::Delete => "Delete the record",
            Self::Save => "Save changes",
            Self::Cancel => "Cancel changes",
        }
    }

    /// Returns the button's position, from the left.
    ///
    /// # Returns
    ///
    /// A position from 0 to 7.
    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|&c| c == self)
            .unwrap_or_default()
    }
}

/// The data a [`RecordNavigator`] moves through: any form's data source or table model.  See the
/// [module documentation](self).
pub trait RecordSource {
    /// Tells whether a command can run now, which enables or disables its button.  A source
    /// returns `false` for First and Previous at the first record, for Next and Last at the last,
    /// and for Save and Cancel while no edit is pending, for example.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    ///
    /// # Returns
    ///
    /// `true` if [`run`](Self::run) may be called with it.
    fn allows(&self, command: RecordCommand) -> bool;

    /// Runs a command, called when the user presses its enabled button.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    fn run(&mut self, command: RecordCommand);
}

/// Payload of the custom event posted after a button ran its command.  Receive it with
/// [`RecordNavigatorCallbacks::on_record_command`], or with
/// `Engine::on_custom::<RecordCommanded, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordCommanded {
    /// The bar.
    pub id: WidgetId,
    /// The command that ran on the source.
    pub command: RecordCommand,
}

/// Registers record navigator callbacks on an [`Engine`].
pub trait RecordNavigatorCallbacks<S> {
    /// Registers a callback that runs each time a button has run its command on the source.
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the bar's ID, and the
    ///   command.
    fn on_record_command<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, RecordCommand) + 'static;
}

impl<S: 'static> RecordNavigatorCallbacks<S> for Engine<S> {
    /// See [`RecordNavigatorCallbacks::on_record_command`].
    ///
    /// # Arguments
    ///
    /// * `id` - The bar.
    /// * `callback` - The callback.
    fn on_record_command<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, RecordCommand) + 'static,
    {
        self.on_custom::<RecordCommanded, _>(move |state, ui, _source, commanded| {
            if commanded.id == id {
                callback(state, ui, id, commanded.command);
            }
        });
    }
}

/// The source of a bar made by a form: it allows nothing.
struct Detached;

impl RecordSource for Detached {
    /// Allows nothing.
    ///
    /// # Arguments
    ///
    /// * `_command` - Unused.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn allows(&self, _command: RecordCommand) -> bool {
        false
    }

    /// Does nothing.
    ///
    /// # Arguments
    ///
    /// * `_command` - Unused.
    fn run(&mut self, _command: RecordCommand) {}
}

/// A bar of glyph buttons that moves through the records of a [`RecordSource`] and saves or
/// cancels edits.  See the [module documentation](self).
pub struct RecordNavigator {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The data the buttons act on.
    source: Rc<RefCell<dyn RecordSource>>,
    /// Which buttons the source allowed when last read, indexed like [`RecordCommand::ALL`].
    enabled: Cell<[bool; 8]>,
    /// The button the keyboard outline was last put on.
    cursor: Option<usize>,
    /// The button the left button went down on, until it is released.
    pressed: Option<usize>,
    /// Whether the pointer is still over that button.
    pressed_inside: bool,
}

impl std::fmt::Debug for RecordNavigator {
    /// Writes the bar's state; the source is not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// Whether writing succeeded.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordNavigator")
            .field("enabled", &self.enabled.get())
            .field("cursor", &self.cursor)
            .field("pressed", &self.pressed)
            .finish_non_exhaustive()
    }
}

impl RecordNavigator {
    /// Creates a bar at the upper left-hand corner of its parent, 26 pixels high and wide enough
    /// for its eight buttons, as in the mockup.
    ///
    /// # Arguments
    ///
    /// * `source` - The data the buttons act on.  The application keeps its own clone of the
    ///   `Rc` to change the data, and calls [`refresh`](Self::refresh) when it does.
    ///
    /// # Returns
    ///
    /// The new bar.
    pub fn new<S: RecordSource + 'static>(source: Rc<RefCell<S>>) -> Self {
        Self::shared(source)
    }

    /// Creates a bar over a source nothing acts on: every button is disabled.  Forms build bars
    /// this way.
    ///
    /// # Returns
    ///
    /// The new bar.
    pub(crate) fn detached() -> Self {
        Self::shared(Rc::new(RefCell::new(Detached)))
    }

    /// Builds the bar over a shared source.
    ///
    /// # Arguments
    ///
    /// * `source` - The source.
    ///
    /// # Returns
    ///
    /// The new bar.
    fn shared(source: Rc<RefCell<dyn RecordSource>>) -> Self {
        let group = GROUP_SIZE as u32 * (BUTTON_WIDTH - 1) + 1;
        let mut core = WidgetCore::new(point(0, 0), size(2 * group + GROUP_GAP, HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION | EventMask::KEYBOARD,
        );

        let mut bar = Self {
            core,
            source,
            enabled: Cell::new([false; 8]),
            cursor: None,
            pressed: None,
            pressed_inside: false,
        };

        bar.set_color(Color::WHITE);
        bar.set_behavior(Behavior::FOCUSABLE);
        bar.enabled.set(bar.read());
        bar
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
    /// The bar, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Reads the source again and redraws the buttons if what it allows changed.  Call it when
    /// the source changed other than by this bar's buttons.
    pub fn refresh(&mut self) {
        let now = self.read();

        if now != self.enabled.get() {
            self.enabled.set(now);
            self.set_invalidated(true);
        }
    }

    /// Returns whether a command's button is enabled, as of the last time the source was read.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    ///
    /// # Returns
    ///
    /// `true` if the source allowed it.
    pub fn is_command_enabled(&self, command: RecordCommand) -> bool {
        self.enabled.get()[command.index()]
    }

    /// Asks the source what each command allows.
    ///
    /// # Returns
    ///
    /// The answers, in button order.
    fn read(&self) -> [bool; 8] {
        let source = self.source.borrow();

        RecordCommand::ALL.map(|c| source.allows(c))
    }

    /// Returns where each button goes, from the left, mirrored when right to left.
    ///
    /// # Returns
    ///
    /// The rectangles, in button order.
    fn rects(&self) -> [Rect; 8] {
        let bounds = self.get_size();
        let group = GROUP_SIZE as u32 * (BUTTON_WIDTH - 1) + 1;
        let height = bounds.h;

        std::array::from_fn(|n| {
            let (group_at, place) = (n / GROUP_SIZE, (n % GROUP_SIZE) as u32);
            let left = group_at as u32 * (group + GROUP_GAP) + place * (BUTTON_WIDTH - 1);
            let rect = Rect::new(left as i32, 0, BUTTON_WIDTH, height);

            if self.is_rtl() {
                mirror(rect, bounds.w)
            } else {
                rect
            }
        })
    }

    /// Returns the button under a point, enabled or not.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the bar.
    ///
    /// # Returns
    ///
    /// The button's position, or `None` if none is there.
    fn button_at(&self, at: Point) -> Option<usize> {
        self.rects().iter().position(|r| {
            at.x >= r.x && at.x < r.x + r.w as i32 && at.y >= r.y && at.y < r.y + r.h as i32
        })
    }

    /// Returns whether a button can be pressed.
    ///
    /// # Arguments
    ///
    /// * `index` - The button's position.
    ///
    /// # Returns
    ///
    /// `true` if the source allows its command.
    fn is_open(&self, index: usize) -> bool {
        self.enabled.get()[index]
    }

    /// Returns the button the keyboard outline is on, or the first enabled one.
    ///
    /// # Returns
    ///
    /// The button, or `None` when every button is disabled.
    fn cursor(&self) -> Option<usize> {
        self.cursor
            .filter(|&c| self.is_open(c))
            .or_else(|| (0..8).find(|&i| self.is_open(i)))
    }

    /// Moves the outline along the enabled buttons.
    ///
    /// # Arguments
    ///
    /// * `forward` - `true` for the next enabled button on the right (not wrapping).
    fn step(&mut self, forward: bool) {
        let Some(from) = self.cursor() else {
            return;
        };
        let next = if forward {
            (from + 1..8).find(|&i| self.is_open(i))
        } else {
            (0..from).rev().find(|&i| self.is_open(i))
        };

        self.cursor = Some(next.unwrap_or(from));
        self.set_invalidated(true);
    }

    /// Runs the command of a button on the source and reports it.
    ///
    /// # Arguments
    ///
    /// * `index` - The button.
    /// * `ctx` - Posts the event.
    fn run(&mut self, index: usize, ctx: &mut EventCtx) {
        if !self.is_open(index) {
            return;
        }

        let command = RecordCommand::ALL[index];

        self.cursor = Some(index);
        self.source.borrow_mut().run(command);
        ctx.post(
            EventTarget::ApplicationOnly,
            RecordCommanded {
                id: self.get_id(),
                command,
            },
        );
        self.refresh();
        self.set_invalidated(true);
    }

    /// Handles a key at the bar.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `ctx` - Posts the event.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the bar uses.
    fn key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        match key {
            Key::Left => self.step(self.is_rtl()),
            Key::Right => self.step(!self.is_rtl()),
            Key::Home => {
                self.cursor = (0..8).find(|&i| self.is_open(i));
                self.set_invalidated(true);
            }
            Key::End => {
                self.cursor = (0..8).rev().find(|&i| self.is_open(i));
                self.set_invalidated(true);
            }
            Key::Char(' ') | Key::Return => {
                if let Some(index) = self.cursor() {
                    self.run(index, ctx);
                }
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Draws one button: its face, its glyph, its border, and the wash if disabled.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `index` - The button.
    /// * `rect` - Where it goes.
    fn paint_button(&self, p: &mut dyn Painter, index: usize, rect: Rect) {
        let appearance = self.style();
        let held = self.pressed == Some(index) && self.pressed_inside;
        let (fill, ink) = paint::pressed_colors(
            held,
            appearance.background.unwrap_or(self.get_color()),
            appearance.foreground.unwrap_or(Color::BLACK),
        );
        let border = appearance.border_color.unwrap_or(Color::BLACK);

        p.fill_rect(rect, fill);
        paint_glyph(
            p,
            RecordCommand::ALL[index],
            point(
                rect.x + (rect.w as i32 - GLYPH) / 2,
                rect.y + (rect.h as i32 - GLYPH) / 2,
            ),
            ink,
        );
        paint::border_rect(p, rect, border, appearance.border_width.unwrap_or(1));

        if !self.is_open(index) {
            p.wash(rect, Color::WHITE);
        }
    }
}

/// Draws a button's pictogram: bars and triangles to move, a plus, a minus, a check, or a cross.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `command` - The command whose glyph to draw.
/// * `at` - The glyph's upper left-hand corner; it is ten pixels wide and high.
/// * `ink` - The color.
fn paint_glyph(p: &mut dyn Painter, command: RecordCommand, at: Point, ink: Color) {
    let bar = |p: &mut dyn Painter, x: i32, y: i32, w: u32, h: u32| {
        p.fill_rect(Rect::new(at.x + x, at.y + y, w, h), ink);
    };
    // A triangle ten pixels high, one column at a time: its tip is one pixel tall and the column
    // farthest from the tip is the full height.
    let triangle = |p: &mut dyn Painter, from: i32, columns: i32, left: bool| {
        for n in 0..columns {
            let rows = 1 + n * (GLYPH - 1) / (columns - 1);
            let x = if left {
                from + n
            } else {
                from + columns - 1 - n
            };

            p.fill_rect(
                Rect::new(at.x + x, at.y + (GLYPH - rows) / 2, 1, rows as u32),
                ink,
            );
        }
    };
    // A line one pixel wide and twice repeated, so it is two pixels thick.
    let stroke = |p: &mut dyn Painter, a: (i32, i32), b: (i32, i32)| {
        for dy in 0..2 {
            p.line(
                point(at.x + a.0, at.y + a.1 + dy),
                point(at.x + b.0, at.y + b.1 + dy),
                ink,
            );
        }
    };

    match command {
        RecordCommand::First => {
            bar(p, 0, 0, 2, 10);
            triangle(p, 3, 7, true);
        }
        RecordCommand::Previous => triangle(p, 2, 7, true),
        RecordCommand::Next => triangle(p, 2, 7, false),
        RecordCommand::Last => {
            triangle(p, 0, 7, false);
            bar(p, 8, 0, 2, 10);
        }
        RecordCommand::Add => {
            bar(p, 0, 4, 10, 2);
            bar(p, 4, 0, 2, 10);
        }
        RecordCommand::Delete => bar(p, 0, 4, 10, 2),
        RecordCommand::Save => {
            stroke(p, (0, 4), (3, 8));
            stroke(p, (3, 8), (9, 0));
        }
        RecordCommand::Cancel => {
            stroke(p, (1, 0), (8, 7));
            stroke(p, (8, 0), (1, 7));
        }
    }
}

impl Widget for RecordNavigator {
    /// Returns the bar's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the bar's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Reports the size the bar was asked for.
    ///
    /// # Arguments
    ///
    /// * `_p` - Unused: the buttons are glyphs of a fixed size.
    ///
    /// # Returns
    ///
    /// The size hint.
    fn size_hint(&self, _p: &mut dyn Painter) -> SizeHint {
        self.explicit_size_hint()
            .unwrap_or_else(|| SizeHint::fixed(self.requested_size()))
    }

    /// Describes the bar to a screen reader: a group whose value is, while focused, the button
    /// the outline is on.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let outlined = self
            .cursor()
            .filter(|_| self.state().contains(VisualState::FOCUSED));
        let value = outlined.map(|i| RecordCommand::ALL[i].label().to_string());
        let info = AccessInfo::of(self, Role::Group).with_actions(AccessActions::FOCUS);

        match value {
            Some(value) => info.with_value(value),
            None => info,
        }
    }

    /// Returns where the focus outline goes: inside the button the keyboard is on.
    ///
    /// # Returns
    ///
    /// The outline, or `None` when every button is disabled.
    fn focus_rect(&self) -> Option<Rect> {
        let rect = self.rects()[self.cursor()?];

        (rect.w > 4 && rect.h > 4)
            .then(|| Rect::new(rect.x + 2, rect.y + 2, rect.w - 4, rect.h - 4))
    }

    /// Draws the buttons flat, as in the mockup: two groups with shared one-pixel borders,
    /// the disabled ones washed out and the one held down inverted.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the bar.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        // The gap between the groups, and any width beyond the buttons.
        p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));

        for (index, rect) in self.rects().into_iter().enumerate() {
            self.paint_button(p, index, rect);
        }
    }

    /// Runs a command for a click, or for Space or Return on the outlined button; keeps the
    /// tooltip on the button under the pointer.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the bar's event and gives its window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the bar handled.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        // The source may have changed since the last event.
        self.refresh();

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } if self.is_enabled() => {
                let Some(index) = self
                    .button_at(local(*position))
                    .filter(|&i| self.is_open(i))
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
                let under = self.button_at(local(*position));

                if let Some(pressed) = self.pressed {
                    let inside = under == Some(pressed);

                    if inside != self.pressed_inside {
                        self.pressed_inside = inside;
                        self.set_invalidated(true);
                    }
                }

                let tip = under.map_or("", |i| RecordCommand::ALL[i].label());

                if self.tooltip() != tip {
                    self.set_tooltip(tip);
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

                if self.is_enabled() && self.button_at(local(*position)) == Some(pressed) {
                    self.run(pressed, ctx);
                }

                Propagation::Stop
            }
            Event::KeyPressed { key, modifiers, .. }
                if ctx.phase() == EventPhase::Target
                    && self.is_enabled()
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

    /// A source that allows what its flags say and remembers what ran.
    struct Fake {
        allowed: [bool; 8],
        ran: Vec<RecordCommand>,
    }

    impl RecordSource for Fake {
        /// Allows what the flags say.
        ///
        /// # Arguments
        ///
        /// * `command` - The command.
        ///
        /// # Returns
        ///
        /// Its flag.
        fn allows(&self, command: RecordCommand) -> bool {
            self.allowed[command.index()]
        }

        /// Remembers the command.
        ///
        /// # Arguments
        ///
        /// * `command` - The command.
        fn run(&mut self, command: RecordCommand) {
            self.ran.push(command);
        }
    }

    /// Returns a bar over a fake that allows the first four commands.
    fn bar() -> (RecordNavigator, Rc<RefCell<Fake>>) {
        let fake = Rc::new(RefCell::new(Fake {
            allowed: [true, true, true, true, false, false, false, false],
            ran: Vec::new(),
        }));

        (RecordNavigator::new(fake.clone()), fake)
    }

    #[test]
    fn buttons_follow_what_the_source_allows() {
        let (mut bar, fake) = bar();

        assert!(bar.is_command_enabled(RecordCommand::First));
        assert!(!bar.is_command_enabled(RecordCommand::Save));

        fake.borrow_mut().allowed[RecordCommand::Save.index()] = true;
        fake.borrow_mut().allowed[RecordCommand::First.index()] = false;

        assert!(bar.is_command_enabled(RecordCommand::First), "not read yet");

        bar.refresh();

        assert!(!bar.is_command_enabled(RecordCommand::First));
        assert!(bar.is_command_enabled(RecordCommand::Save));
    }

    #[test]
    fn the_groups_share_borders_and_sit_a_gap_apart_as_in_the_mockup() {
        let (bar, _) = bar();
        let rects = bar.rects();

        assert_eq!(rects[0], Rect::new(0, 0, 30, 26));
        assert_eq!(rects[1].x, 29);
        assert_eq!(rects[3].x + 30, 117);
        assert_eq!(rects[4].x, 117 + 12);
        assert_eq!(rects[7].x + 30, 246);
    }

    #[test]
    fn a_disabled_button_is_washed_and_an_enabled_one_is_not() {
        let (bar, _) = bar();
        let mut painter = RecordingPainter::default();

        bar.paint(&mut painter);

        let washed = painter
            .calls
            .iter()
            .filter(|c| matches!(c, PaintCall::DitherOverlay(..)))
            .count();

        assert_eq!(washed, 4);
    }

    #[test]
    fn the_outline_skips_disabled_buttons_and_stops_at_the_ends() {
        let (mut bar, _) = bar();

        assert_eq!(bar.cursor(), Some(0));
        bar.step(true);
        bar.step(true);
        bar.step(true);
        bar.step(true);
        assert_eq!(bar.cursor(), Some(3), "Add and the rest are disabled");
        bar.step(false);
        assert_eq!(bar.cursor(), Some(2));
    }

    #[test]
    fn every_command_has_a_distinct_label() {
        let mut labels: Vec<&str> = RecordCommand::ALL.iter().map(|c| c.label()).collect();

        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 8);
    }

    #[test]
    fn a_detached_bar_has_every_button_disabled() {
        let bar = RecordNavigator::detached();

        assert!(
            RecordCommand::ALL
                .iter()
                .all(|&c| !bar.is_command_enabled(c))
        );
        assert_eq!(bar.cursor(), None);
        assert_eq!(bar.focus_rect(), None);
    }
}
