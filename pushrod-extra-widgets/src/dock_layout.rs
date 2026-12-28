// Dock Layout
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

//! # Dock layout
//!
//! Tabbed panes around a central area that the user can move to any side, group, or float.
//!
//! A `DockLayout` has five areas: left, right, top, bottom, and the center.  Each area that has
//! panes shows them as one group of tabs, drawn like [document tabs](crate::document_tabs):
//!
//! ```text
//!   ┌─────────┬─────────┐ ┌───────────┬──────────────────┐
//!   │ Project │ Outline │ │ main.rs × │                  │
//!   ├─────────┘         │ ├───────────┘                  │
//!   │                   │ │            center            │
//!   │       left        │ └──────────────────────────────┘
//!   │                   │ ┌────────┬─────────────────────┐
//!   │                   │ │ Output │       bottom        │
//!   └───────────────────┘ └────────┴─────────────────────┘
//! ```
//!
//! - **Click a tab** to show its pane.  A pane made with [`Pane::closable`] has a × that closes
//!   it.
//! - **Drag a tab** and five drop guides appear in the center area: left, right, top, bottom, and
//!   center.  Over a guide, a dithered preview shows where the pane will land and
//!   [`DockPreview`] is posted; releasing there moves the pane ([`PaneMoved`]).  Releasing on
//!   another group's strip of tabs adds the pane to that group.
//! - **Release outside the layout** and the pane floats ([`PaneFloated`]): it is shown in a frame
//!   with a title bar, above the window's other widgets.  Drag the title bar to move the frame or
//!   to dock the pane again on a guide; double-click it to send the pane back to its area.  An
//!   application with several windows can show the pane in a window of its own instead: see
//!   [`DockLayoutCallbacks::on_pane_float`].
//! - **Drag the gap** between two areas to resize the side area.
//! - **Context menu** (right-click a tab, or the Menu key): Dock Left, Right, Top, Bottom, or in
//!   Center; Float; Hide; Close; and one Show item for each hidden pane.
//! - **Keyboard:** Ctrl+Tab and Ctrl+Shift+Tab go to the next and previous pane, from the layout
//!   or from anything in a pane.  While the layout has the focus, Left and Right move between
//!   the tabs of a group, Return or Down moves the focus into the pane, Ctrl+Shift+arrow docks
//!   the pane on that side, and Ctrl+Shift+Home docks it in the center.
//!
//! A hidden pane ([`PanePlace::Hidden`]) is listed in the menu and comes back with Show; a closed
//! one ([`PanePlace::Closed`]) comes back only when the application calls
//! [`DockLayout::show_pane`].
//!
//! **Panes are named.**  A [`Pane`] has a name, which never changes, and a title, which is shown.
//! The layout implements [`Persist`]: give it a name with `Widget::set_name` and the engine saves
//! where every pane is, by pane name, and restores it at the next launch.
//!
//! The layout is a [`Composite`].  Each pane has a `"pane:N"` part, an empty `Panel` the
//! application fills ([`DockLayout::content`]); the other parts are the floating frames, the drag
//! marks, and the `"menu"`.
//!
//! Only what the user does is reported: [`DockLayout::dock_pane`] and the other methods change
//! the layout without posting an event.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Docked
//!     Docked --> Docked: drop on a guide or a strip (PaneMoved)
//!     Docked --> Floating: drop outside the layout (PaneFloated)
//!     Floating --> Docked: drop on a guide, or double-click the title (PaneMoved)
//!     Docked --> Hidden: Hide (PaneHidden)
//!     Floating --> Hidden: Hide (PaneHidden)
//!     Hidden --> Docked: Show (PaneRestored)
//!     Docked --> Closed: × or Close (PaneClosed)
//!     Floating --> Closed: Close (PaneClosed)
//!     Closed --> Docked: show_pane
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod::widget::Widget;
//! use pushrod_extra_widgets::dock_layout::{
//!     DockArea, DockLayout, DockLayoutCallbacks, Pane, PanePlace,
//! };
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(480, 280), 30);
//! let mut dock = DockLayout::new()
//!     .size(460, 260)
//!     .pane(Pane::new("project", "Project").area(DockArea::Left))
//!     .pane(Pane::new("outline", "Outline").area(DockArea::Left))
//!     .pane(Pane::new("editor", "main.rs").closable(true))
//!     .pane(Pane::new("output", "Output").area(DockArea::Bottom));
//!
//! // Named, so the engine remembers where the panes are.
//! dock.set_name(Some("workbench"));
//!
//! let id = engine.add_widget(dock);
//!
//! engine.on_pane_move(id, |moves, _ui, _id, pane, to| {
//!     moves.push(format!("pane {pane} moved to {to:?}"));
//! });
//!
//! let dock = engine.widgets().get_as_mut::<DockLayout>(id).unwrap();
//!
//! assert_eq!(dock.place(3), Some(PanePlace::Docked(DockArea::Bottom)));
//! assert!(dock.dock_pane(3, DockArea::Left));
//! assert_eq!(dock.active(DockArea::Left), Some(3));
//! ```

mod chrome;
mod plan;

use std::cell::RefCell;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::state::{Persist, WidgetState};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::menu::Menu;
use pushrod_widgets::panel::Panel;

use crate::accordion::is_inside;
use crate::document_tabs::{chosen_item, fill_menu};
use chrome::{FloatFrame, Mark, MarkKind, frame_body};
use plan::{MIN_EXTENT, STRIP};

/// The name of the menu part.
const MENU_PART: &str = "menu";

/// The kind of the parts that hold the panes' content: `"pane:0"`, `"pane:1"`, and so on.
const PANE_PARTS: &str = "pane";

/// The kind of the parts that frame the floating panes.
const FRAME_PARTS: &str = "frame";

/// The kind of the parts that are the drop guides.
const GUIDE_PARTS: &str = "guide";

/// The name of the part that previews a drop.
const PREVIEW_PART: &str = "preview";

/// The name of the part that follows the pointer while a tab is dragged.
const GHOST_PART: &str = "ghost";

/// The space before a tab's title, in pixels.
const LEAD: u32 = 6;

/// The space after the title of a tab without a close glyph, in pixels.
const TAIL: u32 = 19;

/// The space between a closable tab's title and its close glyph, in pixels.
const CLOSE_GAP: u32 = 2;

/// The width and height of the space for a tab's close glyph, in pixels.
const GLYPH: u32 = 16;

/// How far each arm of the close glyph reaches from its middle, in pixels.
const CROSS_ARM: i32 = 3;

/// The space after a tab's close glyph, in pixels.
const CLOSE_TAIL: u32 = 24;

/// How far the pointer moves with a tab held down before the pane is dragged, in pixels.
const DRAG_DISTANCE: i32 = 4;

/// The font size of the titles.
const FONT_SIZE: u16 = 13;

/// The outlines, the active titles, and the glyphs.
const INK: Color = Color::BLACK;

/// The titles of the tabs that are not active.
const IDLE_INK: Color = Color::RGB(110, 110, 110);

/// The layout's background, the active tabs, and the floating frames.
const PAGE_COLOR: Color = Color::RGB(235, 235, 235);

/// The layout's own outline.
const EDGE: Color = Color::RGB(150, 150, 150);

/// The size of a layout made by [`DockLayout::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 460, h: 260 };

/// The width of the left and right areas and the height of the top and bottom ones, until the
/// application or the user changes them.
const DEFAULT_EXTENT: [u32; 4] = [130, 130, 72, 72];

/// The size of a floating pane's frame until it is given another.
const FLOAT_SIZE: Size = Size { w: 190, h: 110 };

/// The smallest width or height of a floating frame read from saved state.
const MIN_FLOAT: i64 = 60;

/// The largest size or position read from saved state.
const MAX_SAVED: i64 = 100_000;

/// Where the dragged tab is drawn, from the pointer: its right edge is this far right of the
/// pointer, and its top this far above.
const GHOST_OFFSET: (i32, i32) = (17, 24);

/// Where a pane dropped outside the layout floats, from the pointer: this far left and above.
const FLOAT_GRIP: (i32, i32) = (20, 10);

/// The events a dock layout emits, for the registry.
pub(crate) const DOCK_LAYOUT_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "PaneMoved",
        "The user docked a pane in another area: dropped it on a guide or a strip of tabs, or \
         chose the area from the menu or with the keyboard.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("pane", "usize"),
            PayloadField::new("to", "DockArea"),
        ],
    )
    .default_event()
    .with_callback("on_pane_move"),
    EventInfo::new(
        "PaneFloated",
        "The user pulled a pane out of the layout, or chose Float.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("pane", "usize"),
        ],
    )
    .with_callback("on_pane_float"),
    EventInfo::new(
        "PaneClosed",
        "The user closed a pane: its close glyph, or Close in the menu.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("pane", "usize"),
        ],
    )
    .with_callback("on_pane_close"),
    EventInfo::new(
        "DockPreview",
        "A dragged pane came over a drop guide, and the preview of the drop is shown.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("target", "DockArea"),
        ],
    ),
    EventInfo::new(
        "PaneActivated",
        "The user chose a pane: clicked its tab, or reached it with the keyboard.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("pane", "usize"),
        ],
    ),
    EventInfo::new(
        "PaneHidden",
        "The user hid a pane with Hide in the menu.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("pane", "usize"),
        ],
    ),
    EventInfo::new(
        "PaneRestored",
        "The user brought a hidden pane back with Show in the menu.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("pane", "usize"),
        ],
    ),
];

/// One of the five places a pane can be docked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockArea {
    /// Down the left edge, the whole height of the layout.
    Left,
    /// Down the right edge, the whole height of the layout.
    Right,
    /// Above the center, between the left and right areas.
    Top,
    /// Below the center, between the left and right areas.
    Bottom,
    /// The middle, which takes the room the sides leave.
    Center,
}

impl DockArea {
    /// Every area, in the order of [`DockArea::index`].
    const ALL: [DockArea; 5] = [
        DockArea::Left,
        DockArea::Right,
        DockArea::Top,
        DockArea::Bottom,
        DockArea::Center,
    ];

    /// The order Ctrl+Tab visits the areas in: as they are read on screen.
    const READING: [DockArea; 5] = [
        DockArea::Left,
        DockArea::Top,
        DockArea::Center,
        DockArea::Bottom,
        DockArea::Right,
    ];

    /// Returns the area's position in the layout's tables.
    ///
    /// # Returns
    ///
    /// 0 for left, 1 for right, 2 for top, 3 for bottom, and 4 for the center.
    fn index(self) -> usize {
        match self {
            DockArea::Left => 0,
            DockArea::Right => 1,
            DockArea::Top => 2,
            DockArea::Bottom => 3,
            DockArea::Center => 4,
        }
    }

    /// Returns the area's name in saved state and in the registry's `panes` property.
    ///
    /// # Returns
    ///
    /// `left`, `right`, `top`, `bottom`, or `center`.
    fn word(self) -> &'static str {
        match self {
            DockArea::Left => "left",
            DockArea::Right => "right",
            DockArea::Top => "top",
            DockArea::Bottom => "bottom",
            DockArea::Center => "center",
        }
    }

    /// Finds an area by the name [`DockArea::word`] gives it.
    ///
    /// # Arguments
    ///
    /// * `word` - The name.
    ///
    /// # Returns
    ///
    /// The area, or `None` for any other text.
    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|area| area.word() == word)
    }
}

/// Where a pane is now; see [`DockLayout::place`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanePlace {
    /// A tab in the group of an area.
    Docked(DockArea),
    /// Pulled out of the layout, in a frame of its own.
    Floating,
    /// Out of sight, and listed in the menu so the user can show it again.
    Hidden,
    /// Closed: out of sight until the application calls [`DockLayout::show_pane`].
    Closed,
}

/// Payload of the custom event posted when the user has docked a pane in another area.  The
/// layout has already moved it.  Receive it with [`DockLayoutCallbacks::on_pane_move`], or with
/// `Engine::on_custom::<PaneMoved, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneMoved {
    /// The dock layout.
    pub id: WidgetId,
    /// The pane, by the order the panes were added in, the first being 0.
    pub pane: usize,
    /// The area the pane is docked in now.
    pub to: DockArea,
}

/// Payload of the custom event posted when the user has pulled a pane out of the layout.  The
/// pane is floating already.  Receive it with [`DockLayoutCallbacks::on_pane_float`], or with
/// `Engine::on_custom::<PaneFloated, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneFloated {
    /// The dock layout.
    pub id: WidgetId,
    /// The pane, by the order the panes were added in.
    pub pane: usize,
}

/// Payload of the custom event posted when the user has closed a pane.  The pane is closed
/// already; [`DockLayout::show_pane`] opens it again.  Receive it with
/// [`DockLayoutCallbacks::on_pane_close`], or with `Engine::on_custom::<PaneClosed, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneClosed {
    /// The dock layout.
    pub id: WidgetId,
    /// The pane, by the order the panes were added in.
    pub pane: usize,
}

/// Payload of the custom event posted when a dragged pane comes over a drop guide, so the
/// application can explain the drop, for example in a status bar.  Receive it with
/// `Engine::on_custom::<DockPreview, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockPreview {
    /// The dock layout.
    pub id: WidgetId,
    /// The area the pane would be docked in.
    pub target: DockArea,
}

/// Payload of the custom event posted when the user chooses a pane: clicks its tab, or reaches
/// it with Ctrl+Tab or the arrow keys.  Receive it with `Engine::on_custom::<PaneActivated, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneActivated {
    /// The dock layout.
    pub id: WidgetId,
    /// The pane, by the order the panes were added in.
    pub pane: usize,
}

/// Payload of the custom event posted when the user hides a pane with the menu.  Receive it with
/// `Engine::on_custom::<PaneHidden, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneHidden {
    /// The dock layout.
    pub id: WidgetId,
    /// The pane, by the order the panes were added in.
    pub pane: usize,
}

/// Payload of the custom event posted when the user shows a hidden pane again with the menu.
/// Receive it with `Engine::on_custom::<PaneRestored, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneRestored {
    /// The dock layout.
    pub id: WidgetId,
    /// The pane, by the order the panes were added in.
    pub pane: usize,
}

/// A pane to add to a [`DockLayout`]: its name, its title, and where it starts.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::dock_layout::{DockArea, Pane};
///
/// // Docked at the bottom, with a close glyph on its tab.
/// let output = Pane::new("output", "Output")
///     .area(DockArea::Bottom)
///     .closable(true);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pane {
    name: String,
    title: String,
    area: DockArea,
    closable: bool,
}

impl Pane {
    /// Creates a pane docked in the center, without a close glyph.
    ///
    /// # Arguments
    ///
    /// * `name` - What the pane is saved under: unique in its layout, and the same at every
    ///   launch.  It is never shown.
    /// * `title` - The text on the pane's tab.
    ///
    /// # Returns
    ///
    /// The pane.
    pub fn new(name: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            title: title.into(),
            area: DockArea::Center,
            closable: false,
        }
    }

    /// Sets the area the pane starts in.
    ///
    /// # Arguments
    ///
    /// * `area` - The area.
    ///
    /// # Returns
    ///
    /// The pane, for chaining.
    #[must_use]
    pub fn area(mut self, area: DockArea) -> Self {
        self.area = area;
        self
    }

    /// Gives the pane's tab a × the user can close it with.  Any pane can be closed from the
    /// menu's Hide; only a closable one offers Close.
    ///
    /// # Arguments
    ///
    /// * `closable` - `true` to show the ×.
    ///
    /// # Returns
    ///
    /// The pane, for chaining.
    #[must_use]
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }
}

/// Where a pane is, without its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// A tab in its area's group.
    Docked,
    /// In a frame of its own.
    Floating,
    /// Out of sight, listed in the menu.
    Hidden,
    /// Out of sight until the application shows it.
    Closed,
}

impl State {
    /// Returns the state's name in saved state.
    ///
    /// # Returns
    ///
    /// `docked`, `floating`, `hidden`, or `closed`.
    fn word(self) -> &'static str {
        match self {
            State::Docked => "docked",
            State::Floating => "floating",
            State::Hidden => "hidden",
            State::Closed => "closed",
        }
    }

    /// Finds a state by the name [`State::word`] gives it.
    ///
    /// # Arguments
    ///
    /// * `word` - The name.
    ///
    /// # Returns
    ///
    /// The state, or `None` for any other text.
    fn from_word(word: &str) -> Option<Self> {
        [State::Docked, State::Floating, State::Hidden, State::Closed]
            .into_iter()
            .find(|state| state.word() == word)
    }
}

/// One pane of the layout.
#[derive(Debug, Clone)]
struct Slot {
    /// The name the pane is saved under.
    name: String,
    /// The text on its tab.
    title: String,
    /// Whether its tab has a close glyph.
    closable: bool,
    /// The area it is docked in, or the one it goes back to.
    area: DockArea,
    /// Where it is.
    state: State,
    /// Its floating frame, relative to the layout; `None` until it first floats.
    frame: Option<Rect>,
}

/// Something in the layout that can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    /// A pane's tab, away from its close glyph.
    Tab(usize),
    /// A pane's close glyph.
    Close(usize),
    /// A group's strip, beside its tabs.
    Strip(DockArea),
    /// The gap between a side area and the middle.
    Divider(DockArea),
}

/// What the left mouse button, held down, is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    /// On a pane's close glyph: the pane closes on release.
    Close(usize),
    /// On a pane's tab or its floating frame's title bar.
    Pane {
        /// The pane.
        pane: usize,
        /// Where the button went down, relative to the layout.
        start: Point,
        /// Where the pointer is, relative to the layout.
        at: Point,
        /// Whether the pointer has moved far enough to drag the pane.
        dragging: bool,
        /// For a floating frame, where in the frame it was pressed.
        grip: Option<Point>,
        /// The drop guide under the pointer.
        hot: Option<DockArea>,
    },
    /// On a divider: the side area is resized.
    Divider {
        /// The side area.
        area: DockArea,
        /// Where the button went down, relative to the layout.
        start: Point,
        /// The area's size when the button went down.
        extent: u32,
    },
}

/// What a row of the menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    /// Docks a pane in an area.
    Dock(usize, DockArea),
    /// Floats a pane.
    Float(usize),
    /// Hides a pane.
    Hide(usize),
    /// Closes a pane.
    Close(usize),
    /// Shows a hidden pane again.
    Show(usize),
}

/// A change to the menu, made the next time the parts are synced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// Open the menu for a pane (or for the hidden panes alone), at a point relative to the
    /// layout.
    Open(Option<usize>, Point),
    /// Close the menu without choosing.
    Close,
}

/// Tabbed panes around a central area.  See the [module documentation](self).
#[derive(Debug)]
pub struct DockLayout {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts: the panes, their frames, the drag marks, and the menu.
    parts: PartList,
    /// The panes, in the order they were added.
    panes: Vec<Slot>,
    /// The docked panes of each area, in tab order, by [`DockArea::index`].
    tabs: [Vec<usize>; 5],
    /// The pane shown in each area.
    active: [Option<usize>; 5],
    /// The width of left and right and the height of top and bottom.
    extent: [u32; 4],
    /// The pane the keyboard acts on.
    current: Option<usize>,
    /// The title font.
    font: Font,
    /// The title widths measured by the last painting; empty until then.
    widths: RefCell<Vec<u32>>,
    /// What the left button, held down, is doing.
    press: Option<Press>,
    /// What each row of the open menu does.
    open: Option<Vec<Action>>,
    /// The change to the menu waiting to be made.
    request: Option<Request>,
    /// The pane whose content is to get the keyboard focus.
    focus_content: Option<usize>,
}

impl Default for DockLayout {
    /// Creates an empty layout, like [`DockLayout::new`].
    ///
    /// # Returns
    ///
    /// The layout.
    fn default() -> Self {
        Self::new()
    }
}

impl DockLayout {
    /// Creates a layout without panes, 460 by 260 pixels.  Add the panes with
    /// [`DockLayout::pane`] before the layout is added to a window.
    ///
    /// # Returns
    ///
    /// The new layout.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD | EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION,
        );

        let mut dock = Self {
            core,
            parts: PartList::new(),
            panes: Vec::new(),
            tabs: Default::default(),
            active: [None; 5],
            extent: DEFAULT_EXTENT,
            current: None,
            font: Font::default().with_size(FONT_SIZE),
            widths: RefCell::new(Vec::new()),
            press: None,
            open: None,
            request: None,
            focus_content: None,
        };

        dock.set_behavior(Behavior::FOCUSABLE);
        dock.set_color(PAGE_COLOR);
        dock
    }

    /// Creates a layout from the registry's `panes` property: one pane per line, as an area, a
    /// name, a colon, and the title, such as `left project: Project`.
    ///
    /// # Arguments
    ///
    /// * `lines` - The panes.
    /// * `closable` - The names of the closable panes, separated by commas.
    ///
    /// # Returns
    ///
    /// The layout.
    ///
    /// # Errors
    ///
    /// [`Error::Property`] for a line that is not an area, a name, a colon, and a title, for a
    /// name used twice, and for a closable name that is not a pane.
    pub(crate) fn from_lines(lines: &str, closable: &str) -> Result<Self> {
        let mut dock = Self::new();

        for line in lines.lines().filter(|line| !line.trim().is_empty()) {
            let pane = line.split_once(':').and_then(|(place, title)| {
                let mut words = place.split_whitespace();
                let area = DockArea::from_word(words.next()?)?;
                let name = words.next()?;

                words
                    .next()
                    .is_none()
                    .then(|| Pane::new(name, title.trim()).area(area))
            });
            let Some(pane) = pane else {
                return Err(Error::property(
                    "panes",
                    "each line must be an area, a name, a colon, and a title",
                ));
            };

            if dock.pane_index(&pane.name).is_some() {
                return Err(Error::property("panes", "two panes have the same name"));
            }

            dock = dock.pane(pane);
        }

        for name in closable.split(',').map(str::trim) {
            if name.is_empty() {
                continue;
            }

            let Some(index) = dock.pane_index(name) else {
                return Err(Error::property("closable", "must list pane names"));
            };

            dock.panes[index].closable = true;
        }

        Ok(dock)
    }

    /// Sets the layout's position, relative to its parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Left edge.
    /// * `y` - Top edge.
    ///
    /// # Returns
    ///
    /// The layout, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the layout's size.
    ///
    /// # Arguments
    ///
    /// * `width` - The width, in pixels.
    /// * `height` - The height, in pixels.
    ///
    /// # Returns
    ///
    /// The layout, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Adds a pane, docked in its area as the last tab; the first pane of an area is the one
    /// shown.  A pane whose name another pane already has is not added.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane.
    ///
    /// # Returns
    ///
    /// The layout, for chaining.
    #[must_use]
    pub fn pane(mut self, pane: Pane) -> Self {
        if self.pane_index(&pane.name).is_some() {
            log::warn!(
                "dock layout: a second pane named {:?} is not added",
                pane.name
            );

            return self;
        }

        let index = self.panes.len();
        let area = pane.area.index();

        self.panes.push(Slot {
            name: pane.name,
            title: pane.title,
            closable: pane.closable,
            area: pane.area,
            state: State::Docked,
            frame: None,
        });
        self.tabs[area].push(index);
        self.active[area].get_or_insert(index);
        self.widths.borrow_mut().clear();
        self
    }

    /// Sets the width of the left or right area, or the height of the top or bottom one.
    ///
    /// # Arguments
    ///
    /// * `area` - The side area.
    /// * `pixels` - The width or height.
    ///
    /// # Returns
    ///
    /// The layout, for chaining.
    #[must_use]
    pub fn area_size(mut self, area: DockArea, pixels: u32) -> Self {
        self.set_area_size(area, pixels);
        self
    }

    /// Returns how many panes the layout has, wherever they are.
    ///
    /// # Returns
    ///
    /// The number of panes added.
    pub fn pane_count(&self) -> usize {
        self.panes.len()
    }

    /// Finds a pane by its name.
    ///
    /// # Arguments
    ///
    /// * `name` - The name given to [`Pane::new`].
    ///
    /// # Returns
    ///
    /// The pane's index, or `None` if no pane has this name.
    pub fn pane_index(&self, name: &str) -> Option<usize> {
        self.panes.iter().position(|slot| slot.name == name)
    }

    /// Returns a pane's name.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// The name, or `None` if there is no such pane.
    pub fn pane_name(&self, pane: usize) -> Option<&str> {
        self.panes.get(pane).map(|slot| slot.name.as_str())
    }

    /// Returns a pane's title.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// The title, or `None` if there is no such pane.
    pub fn pane_title(&self, pane: usize) -> Option<&str> {
        self.panes.get(pane).map(|slot| slot.title.as_str())
    }

    /// Changes a pane's title, for example to the name of the file it shows.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `title` - The new title.
    ///
    /// # Returns
    ///
    /// `true` if there is such a pane.
    pub fn set_pane_title(&mut self, pane: usize, title: impl Into<String>) -> bool {
        let Some(slot) = self.panes.get_mut(pane) else {
            return false;
        };

        slot.title = title.into();
        self.widths.borrow_mut().clear();
        self.changed();
        true
    }

    /// Returns where a pane is.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// The place, or `None` if there is no such pane.
    pub fn place(&self, pane: usize) -> Option<PanePlace> {
        self.panes.get(pane).map(|slot| match slot.state {
            State::Docked => PanePlace::Docked(slot.area),
            State::Floating => PanePlace::Floating,
            State::Hidden => PanePlace::Hidden,
            State::Closed => PanePlace::Closed,
        })
    }

    /// Returns the panel a pane's widgets go in: add them with
    /// `Engine::add_child_widget(content, ..)`.  The layout places and sizes the panel, and hides
    /// it while the pane is not shown.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// The `Panel`'s ID, or `None` for no such pane, and before the layout is added to a window.
    pub fn content(&self, pane: usize) -> Option<WidgetId> {
        self.parts.list(PANE_PARTS).get(pane).copied()
    }

    /// Returns the menu part: the menu of a pane, which also lists the hidden panes.
    ///
    /// # Returns
    ///
    /// The `Menu`'s ID, or `None` before the layout is added to a window.
    pub fn menu(&self) -> Option<WidgetId> {
        self.part(MENU_PART)
    }

    /// Returns the pane shown in an area.
    ///
    /// # Arguments
    ///
    /// * `area` - The area.
    ///
    /// # Returns
    ///
    /// The pane's index, or `None` while no pane is docked there.
    pub fn active(&self, area: DockArea) -> Option<usize> {
        self.active[area.index()]
    }

    /// Returns the panes docked in an area.
    ///
    /// # Arguments
    ///
    /// * `area` - The area.
    ///
    /// # Returns
    ///
    /// The panes' indexes, in the order of their tabs.
    pub fn docked(&self, area: DockArea) -> &[usize] {
        &self.tabs[area.index()]
    }

    /// Returns the hidden panes: the ones the menu offers to show.
    ///
    /// # Returns
    ///
    /// The panes' indexes.
    pub fn hidden_panes(&self) -> Vec<usize> {
        (0..self.panes.len())
            .filter(|&pane| self.panes[pane].state == State::Hidden)
            .collect()
    }

    /// Shows a pane and makes it the one the keyboard acts on: a docked pane's tab becomes the
    /// active one of its group.  A hidden or closed pane stays out of sight; use
    /// [`DockLayout::show_pane`] for those.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// `true` if the pane is docked or floating.
    pub fn activate(&mut self, pane: usize) -> bool {
        match self.panes.get(pane).map(|slot| (slot.state, slot.area)) {
            Some((State::Docked, area)) => self.active[area.index()] = Some(pane),
            Some((State::Floating, _)) => {}
            _ => return false,
        }

        self.current = Some(pane);
        self.changed();
        true
    }

    /// Docks a pane in an area, as the last and active tab of its group.  A floating, hidden, or
    /// closed pane is docked too.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `area` - The area.
    ///
    /// # Returns
    ///
    /// `true` if the pane moved; `false` for no such pane and for one already docked there.
    pub fn dock_pane(&mut self, pane: usize, area: DockArea) -> bool {
        if self.place(pane).is_none() || self.place(pane) == Some(PanePlace::Docked(area)) {
            return false;
        }

        self.detach(pane);
        self.attach(pane, area);
        self.changed();
        true
    }

    /// Floats a pane: takes it out of its group and shows it in a frame of its own, where it
    /// floated last or over the middle of the layout.  The pane remembers its area, which stays
    /// in the layout until the pane is docked elsewhere.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// `true` if the pane floats now; `false` for no such pane and for one already floating.
    pub fn float_pane(&mut self, pane: usize) -> bool {
        if matches!(self.place(pane), None | Some(PanePlace::Floating)) {
            return false;
        }

        let bounds = self.get_size();
        let middle = Rect::new(
            (bounds.w as i32 - FLOAT_SIZE.w as i32) / 2,
            (bounds.h as i32 - FLOAT_SIZE.h as i32) / 2,
            FLOAT_SIZE.w,
            FLOAT_SIZE.h,
        );

        self.detach(pane);

        let slot = &mut self.panes[pane];

        slot.state = State::Floating;
        slot.frame.get_or_insert(middle);
        self.changed();
        true
    }

    /// Hides a pane: takes it out of sight and lists it in the menu, where the user can show it
    /// again.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// `true` if the pane was docked or floating.
    pub fn hide_pane(&mut self, pane: usize) -> bool {
        self.put_away(pane, State::Hidden)
    }

    /// Closes a pane: takes it out of sight until [`DockLayout::show_pane`] is called.  The menu
    /// does not list it.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// `true` if the pane was not closed already.
    pub fn close_pane(&mut self, pane: usize) -> bool {
        self.put_away(pane, State::Closed)
    }

    /// Shows a hidden or closed pane again, docked in the area it was in last, as the active tab.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// `true` if the pane was hidden or closed.
    pub fn show_pane(&mut self, pane: usize) -> bool {
        if !matches!(
            self.place(pane),
            Some(PanePlace::Hidden | PanePlace::Closed)
        ) {
            return false;
        }

        let area = self.panes[pane].area;

        self.attach(pane, area);
        self.changed();
        true
    }

    /// Returns the width of the left or right area, or the height of the top or bottom one, as
    /// set: a layout too small for it shows the area smaller.
    ///
    /// # Arguments
    ///
    /// * `area` - The side area.
    ///
    /// # Returns
    ///
    /// The size in pixels; `None` for the center, which takes the room the sides leave.
    pub fn get_area_size(&self, area: DockArea) -> Option<u32> {
        self.extent.get(area.index()).copied()
    }

    /// Sets the width of the left or right area, or the height of the top or bottom one.  The
    /// user changes it by dragging the gap beside the area.
    ///
    /// # Arguments
    ///
    /// * `area` - The side area.
    /// * `pixels` - The width or height; at least 40 is used.
    ///
    /// # Returns
    ///
    /// `true` for a side area; `false` for the center, which has no size of its own.
    pub fn set_area_size(&mut self, area: DockArea, pixels: u32) -> bool {
        let Some(extent) = self.extent.get_mut(area.index()) else {
            return false;
        };

        *extent = pixels.max(MIN_EXTENT);
        self.changed();
        true
    }

    /// Returns where a floating pane's frame is.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// The frame, relative to the layout, or `None` if the pane is not floating.
    pub fn float_rect(&self, pane: usize) -> Option<Rect> {
        let slot = self.panes.get(pane)?;

        (slot.state == State::Floating)
            .then_some(slot.frame)
            .flatten()
    }

    /// Moves and sizes the frame a pane floats in, now or the next time it floats.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `frame` - The frame, relative to the layout; it may lie outside the layout.  It is made
    ///   at least 60 pixels wide and high, so its title bar and pane show.
    ///
    /// # Returns
    ///
    /// `true` if there is such a pane.
    pub fn set_float_rect(&mut self, pane: usize, frame: Rect) -> bool {
        let Some(slot) = self.panes.get_mut(pane) else {
            return false;
        };

        slot.frame = Some(Rect::new(
            frame.x,
            frame.y,
            frame.w.max(MIN_FLOAT as u32),
            frame.h.max(MIN_FLOAT as u32),
        ));
        self.changed();
        true
    }

    /// Returns where a docked pane's tab is drawn, for example to show a popover beside it.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// The tab, relative to the layout, or `None` if the pane is not docked.
    pub fn tab_rect(&self, pane: usize) -> Option<Rect> {
        let slot = self.panes.get(pane)?;
        let group = self.areas()[slot.area.index()]?;

        self.group_tabs(slot.area, group)
            .into_iter()
            .find(|(tab, _)| *tab == pane)
            .map(|(_, rect)| rect)
    }

    /// Asks for the parts to be arranged and the layout to be painted again.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Takes a docked pane out of its group; the tab after it, or the last one, becomes active.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    fn detach(&mut self, pane: usize) {
        let area = self.panes[pane].area.index();
        let tabs = &mut self.tabs[area];

        if let Some(position) = tabs.iter().position(|&tab| tab == pane) {
            tabs.remove(position);

            if self.active[area] == Some(pane) {
                self.active[area] = tabs.get(position).or(tabs.last()).copied();
            }
        }
    }

    /// Docks a pane that is in no group as the last and active tab of an area.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `area` - The area.
    fn attach(&mut self, pane: usize, area: DockArea) {
        let slot = &mut self.panes[pane];

        slot.area = area;
        slot.state = State::Docked;
        self.tabs[area.index()].push(pane);
        self.active[area.index()] = Some(pane);
    }

    /// Takes a pane out of sight.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `state` - [`State::Hidden`] or [`State::Closed`].
    ///
    /// # Returns
    ///
    /// `true` if the pane changed: it was docked or floating, or was hidden and is now closed.
    fn put_away(&mut self, pane: usize, state: State) -> bool {
        let Some(before) = self.panes.get(pane).map(|slot| slot.state) else {
            return false;
        };

        if before == state || before == State::Closed {
            return false;
        }

        self.detach(pane);
        self.panes[pane].state = state;

        if self.current == Some(pane) {
            self.current = None;
        }

        self.changed();
        true
    }

    /// Returns which areas the layout shows: the center, each area with a docked pane, and each
    /// area a floating pane was pulled out of, which keeps its place for the pane.
    ///
    /// # Returns
    ///
    /// A flag for each area, by [`DockArea::index`].
    fn present(&self) -> [bool; 5] {
        let mut present = [false, false, false, false, true];

        for slot in &self.panes {
            if matches!(slot.state, State::Docked | State::Floating) {
                present[slot.area.index()] = true;
            }
        }

        present
    }

    /// Returns where each area is now.
    ///
    /// # Returns
    ///
    /// The rectangles, relative to the layout, by [`DockArea::index`].
    fn areas(&self) -> [Option<Rect>; 5] {
        plan::areas(self.get_size(), self.present(), self.extent)
    }

    /// Returns how wide a pane's tab wants to be: from its title as last painted, or estimated
    /// before the first painting.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    fn tab_width(&self, pane: usize) -> u32 {
        let slot = &self.panes[pane];
        let measured = self.widths.borrow();
        let text = if measured.len() == self.panes.len() {
            measured[pane]
        } else {
            let per_character = (u32::from(self.font.size()) * 4).div_ceil(7);

            (slot.title.chars().count() as u32).saturating_mul(per_character)
        };
        let after = if slot.closable {
            CLOSE_GAP + GLYPH + CLOSE_TAIL
        } else {
            TAIL
        };

        text.saturating_add(LEAD + after)
    }

    /// Returns the tabs of an area's group.
    ///
    /// # Arguments
    ///
    /// * `area` - The area.
    /// * `group` - The area's rectangle.
    ///
    /// # Returns
    ///
    /// Each docked pane and its tab's rectangle, relative to the layout, in tab order.
    fn group_tabs(&self, area: DockArea, group: Rect) -> Vec<(usize, Rect)> {
        let panes = &self.tabs[area.index()];
        let widths: Vec<u32> = panes.iter().map(|&pane| self.tab_width(pane)).collect();

        panes
            .iter()
            .copied()
            .zip(plan::tabs(group, &widths))
            .collect()
    }

    /// Finds what is at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, relative to the layout.
    ///
    /// # Returns
    ///
    /// What is there, or `None` for the background and the groups' borders.
    fn hit(&self, at: Point) -> Option<Spot> {
        let areas = self.areas();

        for (divider, area) in plan::dividers(&areas).into_iter().zip(DockArea::ALL) {
            if divider.is_some_and(|rect| rect.contains(at.x, at.y)) {
                return Some(Spot::Divider(area));
            }
        }

        for area in DockArea::ALL {
            let Some(group) = areas[area.index()] else {
                continue;
            };
            let strip = Rect::new(group.x, group.y, group.w, STRIP.min(group.h));

            if self.tabs[area.index()].is_empty() || !strip.contains(at.x, at.y) {
                continue;
            }

            for (pane, tab) in self.group_tabs(area, group) {
                if !tab.contains(at.x, at.y) {
                    continue;
                }

                let on_glyph = close_glyph(tab).is_some_and(|glyph| glyph.contains(at.x, at.y));

                return Some(if self.panes[pane].closable && on_glyph {
                    Spot::Close(pane)
                } else {
                    Spot::Tab(pane)
                });
            }

            return Some(Spot::Strip(area));
        }

        None
    }

    /// Returns the panes Ctrl+Tab visits, in order: the docked ones as they are read on screen,
    /// then the floating ones.
    ///
    /// # Returns
    ///
    /// The panes' indexes.
    fn visit_order(&self) -> Vec<usize> {
        let floating = (0..self.panes.len()).filter(|&p| self.panes[p].state == State::Floating);

        DockArea::READING
            .into_iter()
            .flat_map(|area| self.tabs[area.index()].iter().copied())
            .chain(floating)
            .collect()
    }

    /// Chooses a pane for the user and posts [`PaneActivated`] if another pane was chosen
    /// before.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `ctx` - Posts the event.
    fn user_activate(&mut self, pane: usize, ctx: &mut EventCtx) {
        let id = self.get_id();
        let slot = &self.panes[pane];
        let shown = slot.state != State::Docked || self.active[slot.area.index()] == Some(pane);
        let chosen = self.current == Some(pane);

        if self.activate(pane) && !(shown && chosen) {
            ctx.post(EventTarget::ApplicationOnly, PaneActivated { id, pane });
        }
    }

    /// Docks a pane for the user and posts [`PaneMoved`] if it moved.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `to` - The area.
    /// * `ctx` - Posts the event.
    fn user_dock(&mut self, pane: usize, to: DockArea, ctx: &mut EventCtx) {
        let id = self.get_id();

        if self.dock_pane(pane, to) {
            self.current = Some(pane);
            ctx.post(EventTarget::ApplicationOnly, PaneMoved { id, pane, to });
        }
    }

    /// Floats a pane for the user and posts [`PaneFloated`] if it was not floating.
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `at` - Where the pane was dropped, relative to the layout, or `None` to float it where
    ///   it floated last.
    /// * `ctx` - Posts the event.
    fn user_float(&mut self, pane: usize, at: Option<Point>, ctx: &mut EventCtx) {
        let id = self.get_id();

        if !self.float_pane(pane) {
            return;
        }

        if let (Some(at), Some(frame)) = (at, self.panes[pane].frame.as_mut()) {
            frame.x = at.x - FLOAT_GRIP.0;
            frame.y = at.y - FLOAT_GRIP.1;
        }

        self.current = Some(pane);
        ctx.post(EventTarget::ApplicationOnly, PaneFloated { id, pane });
    }

    /// Does what a row of the menu stands for, and posts its event.
    ///
    /// # Arguments
    ///
    /// * `action` - The row's action.
    /// * `ctx` - Posts the event.
    fn act(&mut self, action: Action, ctx: &mut EventCtx) {
        let id = self.get_id();

        match action {
            Action::Dock(pane, area) => self.user_dock(pane, area, ctx),
            Action::Float(pane) => self.user_float(pane, None, ctx),
            Action::Hide(pane) => {
                if self.hide_pane(pane) {
                    ctx.post(EventTarget::ApplicationOnly, PaneHidden { id, pane });
                }
            }
            Action::Close(pane) => self.user_close(pane, ctx),
            Action::Show(pane) => {
                if self.show_pane(pane) {
                    self.current = Some(pane);
                    ctx.post(EventTarget::ApplicationOnly, PaneRestored { id, pane });
                }
            }
        }
    }

    /// Closes a pane for the user and posts [`PaneClosed`].
    ///
    /// # Arguments
    ///
    /// * `pane` - The pane's index.
    /// * `ctx` - Posts the event.
    fn user_close(&mut self, pane: usize, ctx: &mut EventCtx) {
        let id = self.get_id();

        if self.close_pane(pane) {
            ctx.post(EventTarget::ApplicationOnly, PaneClosed { id, pane });
        }
    }

    /// Records a change to the menu, made when the parts are next synced.
    ///
    /// # Arguments
    ///
    /// * `request` - The change.
    fn ask(&mut self, request: Request) {
        self.request = Some(request);
        self.changed();
    }

    /// Returns the pane being dragged, with where the pointer is and the guide under it.
    ///
    /// # Returns
    ///
    /// The pane, the pointer relative to the layout, the hot guide, and whether a floating frame
    /// (not a tab) is dragged; `None` while nothing is dragged.
    fn drag(&self) -> Option<(usize, Point, Option<DockArea>, bool)> {
        match self.press {
            Some(Press::Pane {
                pane,
                at,
                dragging: true,
                grip,
                hot,
                ..
            }) => Some((pane, at, hot, grip.is_some())),
            _ => None,
        }
    }

    /// Handles a press of the left button on the layout itself.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the layout.
    /// * `ctx` - Posts [`PaneActivated`].
    fn press(&mut self, at: Point, ctx: &mut EventCtx) {
        match self.hit(at) {
            Some(Spot::Close(pane)) => {
                self.press = Some(Press::Close(pane));
                self.set_invalidated(true);
            }
            Some(Spot::Tab(pane)) => {
                self.user_activate(pane, ctx);
                self.press = Some(Press::Pane {
                    pane,
                    start: at,
                    at,
                    dragging: false,
                    grip: None,
                    hot: None,
                });
            }
            Some(Spot::Divider(area)) => {
                self.press = Some(Press::Divider {
                    area,
                    start: at,
                    extent: self.shown_extent(area),
                });
            }
            Some(Spot::Strip(_)) | None => {}
        }
    }

    /// Returns the size a side area is shown at, which is smaller than the size asked for when
    /// the layout has no room.
    ///
    /// # Arguments
    ///
    /// * `area` - The side area.
    ///
    /// # Returns
    ///
    /// The width of left and right, or the height of top and bottom; 0 if it is not shown.
    fn shown_extent(&self, area: DockArea) -> u32 {
        self.areas()[area.index()].map_or(0, |rect| match area {
            DockArea::Left | DockArea::Right => rect.w,
            _ => rect.h,
        })
    }

    /// Follows the pointer while the left button is held: starts and continues the drag of a
    /// pane, or resizes a side area.
    ///
    /// # Arguments
    ///
    /// * `to` - Where the pointer is, relative to the layout.
    /// * `ctx` - Posts [`DockPreview`].
    fn pointer_moved(&mut self, to: Point, ctx: &mut EventCtx) {
        let id = self.get_id();
        let guides = self.areas()[DockArea::Center.index()].map(plan::guides);

        match &mut self.press {
            Some(Press::Pane {
                pane,
                start,
                at,
                dragging,
                grip,
                hot,
            }) => {
                if (to.x - start.x).abs() >= DRAG_DISTANCE
                    || (to.y - start.y).abs() >= DRAG_DISTANCE
                {
                    *dragging = true;
                }

                if !*dragging {
                    return;
                }

                let over = guides.and_then(|guides| {
                    DockArea::ALL
                        .into_iter()
                        .find(|area| guides[area.index()].contains(to.x, to.y))
                });

                if over != *hot
                    && let Some(target) = over
                {
                    ctx.post(EventTarget::ApplicationOnly, DockPreview { id, target });
                }

                *at = to;
                *hot = over;

                if let (Some(grip), Some(frame)) = (*grip, self.panes[*pane].frame.as_mut()) {
                    frame.x = to.x - grip.x;
                    frame.y = to.y - grip.y;
                }

                self.request_arrange_parts();
            }
            Some(Press::Divider {
                area,
                start,
                extent,
            }) => {
                let moved = match area {
                    DockArea::Left => to.x - start.x,
                    DockArea::Right => start.x - to.x,
                    DockArea::Top => to.y - start.y,
                    _ => start.y - to.y,
                };
                let wanted = (*extent as i32 + moved).max(MIN_EXTENT as i32) as u32;
                let area = *area;

                if self.extent[area.index()] != wanted {
                    self.set_area_size(area, wanted);
                }
            }
            _ => {}
        }
    }

    /// Handles the release of the left button: closes the pane whose glyph is still under the
    /// pointer, or drops the dragged pane.
    ///
    /// # Arguments
    ///
    /// * `at` - Where, relative to the layout.
    /// * `ctx` - Posts [`PaneClosed`], [`PaneMoved`], and [`PaneFloated`].
    fn release(&mut self, at: Point, ctx: &mut EventCtx) {
        let bounds = self.get_size();
        // The group whose strip of tabs is under the pointer.
        let over = match self.hit(at) {
            Some(Spot::Strip(area)) => Some(area),
            Some(Spot::Tab(other) | Spot::Close(other)) => Some(self.panes[other].area),
            _ => None,
        };

        match self.press.take() {
            Some(Press::Close(pane)) => {
                if self.hit(at) == Some(Spot::Close(pane)) {
                    self.user_close(pane, ctx);
                }
            }
            Some(Press::Pane {
                pane,
                dragging: true,
                grip,
                hot,
                ..
            }) => {
                if let Some(area) = hot {
                    self.user_dock(pane, area, ctx);
                } else if grip.is_some() {
                    // A floating frame stays where it was dragged to.
                } else if let Some(area) = over {
                    self.user_dock(pane, area, ctx);
                } else if !Rect::new(0, 0, bounds.w, bounds.h).contains(at.x, at.y) {
                    self.user_float(pane, Some(at), ctx);
                }
            }
            _ => {}
        }

        self.changed();
    }

    /// Handles a key pressed while the layout, or something in one of its panes, has the focus.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    /// * `own` - Whether the layout itself has the focus.
    /// * `ctx` - Posts the events and asks for the focus.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] if the layout used the key.
    fn key(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        own: bool,
        ctx: &mut EventCtx,
    ) -> Propagation {
        let ctrl = modifiers.contains(Modifiers::CTRL);
        let shift = modifiers.contains(Modifiers::SHIFT);
        let plain = !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI);

        if key == Key::Tab && ctrl {
            let order = self.visit_order();

            if order.is_empty() {
                return Propagation::Continue;
            }

            let count = order.len();
            let next = match self
                .current
                .and_then(|c| order.iter().position(|&p| p == c))
            {
                Some(position) if shift => (position + count - 1) % count,
                Some(position) => (position + 1) % count,
                None if shift => count - 1,
                None => 0,
            };

            self.user_activate(order[next], ctx);
            ctx.request_focus(self.get_id());

            return Propagation::Stop;
        }

        // The Menu key, or Shift+F10: the menu of the pane the keyboard acts on, at its tab.
        if own && (key == Key::Menu || (key == Key::F(10) && shift && plain)) {
            let at = self
                .current
                .and_then(|pane| self.tab_rect(pane).or(self.float_rect(pane)))
                .map_or(point(0, 0), |rect| {
                    point(rect.x + LEAD as i32, rect.y + rect.h.min(STRIP) as i32)
                });

            self.ask(Request::Open(self.current, at));

            return Propagation::Stop;
        }

        let Some(pane) = self.current.filter(|_| own) else {
            return Propagation::Continue;
        };
        let group = self.tabs[self.panes[pane].area.index()].clone();
        let position = group.iter().position(|&tab| tab == pane);

        match (key, position) {
            (Key::Left, Some(position)) if plain && position > 0 => {
                self.user_activate(group[position - 1], ctx);
            }
            (Key::Right, Some(position)) if plain && position + 1 < group.len() => {
                self.user_activate(group[position + 1], ctx);
            }
            (Key::Left | Key::Right, _) if plain => {}
            (Key::Return | Key::Down, _) if plain => {
                self.focus_content = Some(pane);
                self.changed();
            }
            (Key::Left, _) if ctrl && shift => self.user_dock(pane, DockArea::Left, ctx),
            (Key::Right, _) if ctrl && shift => self.user_dock(pane, DockArea::Right, ctx),
            (Key::Up, _) if ctrl && shift => self.user_dock(pane, DockArea::Top, ctx),
            (Key::Down, _) if ctrl && shift => self.user_dock(pane, DockArea::Bottom, ctx),
            (Key::Home, _) if ctrl && shift => self.user_dock(pane, DockArea::Center, ctx),
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Fills the menu for a pane, places it at a point, and opens it.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `menu` - The menu part.
    /// * `pane` - The pane the menu is for, or `None` to list only the hidden panes.
    /// * `at` - Where the menu was asked for, relative to the layout.
    ///
    /// # Returns
    ///
    /// What each row does, or `None` if there was nothing to list.
    ///
    /// # Errors
    ///
    /// The cache's error if the menu cannot be filled or opened.
    fn open_menu(
        &self,
        cache: &mut WidgetCache,
        menu: WidgetId,
        pane: Option<usize>,
        at: Point,
    ) -> Result<Option<Vec<Action>>> {
        let mut rows: Vec<(String, bool)> = Vec::new();
        let mut actions = Vec::new();

        if let Some(pane) = pane.filter(|&p| {
            matches!(
                self.place(p),
                Some(PanePlace::Docked(_) | PanePlace::Floating)
            )
        }) {
            let place = self.place(pane);
            let docks = [
                ("Dock _Left", DockArea::Left),
                ("Dock _Right", DockArea::Right),
                ("Dock _Top", DockArea::Top),
                ("Dock _Bottom", DockArea::Bottom),
                ("Dock in _Center", DockArea::Center),
            ];

            for (label, area) in docks {
                rows.push((label.to_string(), place != Some(PanePlace::Docked(area))));
                actions.push(Action::Dock(pane, area));
            }

            rows.push(("_Float".to_string(), place != Some(PanePlace::Floating)));
            actions.push(Action::Float(pane));
            rows.push(("_Hide".to_string(), true));
            actions.push(Action::Hide(pane));
            rows.push(("Cl_ose".to_string(), self.panes[pane].closable));
            actions.push(Action::Close(pane));
        }

        for hidden in self.hidden_panes() {
            // A title is data, so its underscores are not mnemonic markers.
            let title = self.panes[hidden].title.replace('_', "__");

            rows.push((format!("Show {title}"), true));
            actions.push(Action::Show(hidden));
        }

        if rows.is_empty() {
            return Ok(None);
        }

        fill_menu(cache, menu, &rows)?;

        let extent = cache.get(menu).map_or_else(Size::default, |m| m.get_size());
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(extent, |root| root.get_size());
        // While the layout is being synced only its parent's position can be asked for.
        let parent = self.get_parent();
        let base = if parent == ROOT_WIDGET_ID {
            point(0, 0)
        } else {
            cache.absolute_origin(parent)
        };
        let origin = point(base.x + self.get_origin().x, base.y + self.get_origin().y);
        // Kept inside the window.
        let x =
            at.x.min(window.w as i32 - extent.w as i32 - origin.x)
                .max(-origin.x);
        let y =
            at.y.min(window.h as i32 - extent.h as i32 - origin.y)
                .max(-origin.y);

        if let Some(menu) = cache.get_as_mut::<Menu>(menu) {
            menu.set_origin(point(x, y));
        }

        cache.open_popup(menu, self.get_id())?;

        Ok(Some(actions))
    }

    /// Paints one tab: the active one as a gray box with its title in black, the others as a
    /// gray title alone; a closable pane's tab has its ×.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `text` - The title style.
    /// * `pane` - The pane's index.
    /// * `tab` - The tab's rectangle.
    /// * `active` - Whether the pane is the one its group shows.
    fn paint_tab(
        &self,
        p: &mut dyn Painter,
        text: &TextStyle,
        pane: usize,
        tab: Rect,
        active: bool,
    ) {
        let slot = &self.panes[pane];
        let ink = self.style().foreground.unwrap_or(INK);
        let glyph = close_glyph(tab).filter(|_| slot.closable);
        let after = if glyph.is_some() {
            CLOSE_GAP + GLYPH + CLOSE_TAIL
        } else {
            LEAD
        };

        p.clip(Some(tab));

        if active {
            p.fill_rect(tab, PAGE_COLOR);
            p.rect(tab, INK);
        }

        paint::text(
            p,
            Rect::new(
                tab.x + LEAD as i32,
                tab.y,
                tab.w.saturating_sub(LEAD + after),
                tab.h,
            ),
            text,
            if active { ink } else { IDLE_INK },
            &slot.title,
            Truncate::End,
        );

        if let Some(glyph) = glyph {
            let held = self.press == Some(Press::Close(pane));
            let fill = if active { PAGE_COLOR } else { Color::WHITE };
            let (back, fore) = paint::pressed_colors(held, fill, ink);

            if held {
                p.fill_rect(glyph, back);
            }

            paint_cross(p, glyph, fore);
        }

        p.clip(None);
    }
}

/// Draws the close glyph: a thin × in the middle of a square, as in the mockup.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `square` - The glyph's square.
/// * `color` - The glyph's color.
fn paint_cross(p: &mut dyn Painter, square: Rect, color: Color) {
    let (cx, cy) = (
        square.x + square.w as i32 / 2,
        square.y + square.h as i32 / 2,
    );

    p.line(
        point(cx - CROSS_ARM, cy - CROSS_ARM),
        point(cx + CROSS_ARM, cy + CROSS_ARM),
        color,
    );
    p.line(
        point(cx - CROSS_ARM, cy + CROSS_ARM),
        point(cx + CROSS_ARM, cy - CROSS_ARM),
        color,
    );
}

/// Returns where a closable tab's close glyph goes.
///
/// # Arguments
///
/// * `tab` - The tab's rectangle.
///
/// # Returns
///
/// The glyph's square, or `None` when the tab is too narrow to show it.
fn close_glyph(tab: Rect) -> Option<Rect> {
    (tab.w >= LEAD + GLYPH + CLOSE_TAIL && tab.h >= GLYPH).then(|| {
        Rect::new(
            tab.x + tab.w as i32 - (CLOSE_TAIL + GLYPH) as i32,
            tab.y + (tab.h - GLYPH) as i32 / 2,
            GLYPH,
            GLYPH,
        )
    })
}

/// Finds the first widget under another that can take the keyboard focus.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `root` - The widget to look under.
///
/// # Returns
///
/// The first focusable, enabled, visible descendant, in tree order.
fn first_focusable(cache: &WidgetCache, root: WidgetId) -> Option<WidgetId> {
    for &child in cache.children_of(root) {
        let Some(widget) = cache.get(child) else {
            continue;
        };

        if widget.is_hidden() {
            continue;
        }

        if widget.is_focusable() {
            return Some(child);
        }

        if let Some(found) = first_focusable(cache, child) {
            return Some(found);
        }
    }

    None
}

impl Widget for DockLayout {
    /// Returns the layout's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the layout's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the layout to a screen reader.
    ///
    /// # Returns
    ///
    /// A group named "Dock" and the titles of the panes in sight; its value is the title of the
    /// pane the keyboard acts on.
    fn accessibility(&self) -> AccessInfo {
        let titles: Vec<&str> = self
            .visit_order()
            .into_iter()
            .map(|pane| self.panes[pane].title.as_str())
            .collect();
        let value = self
            .current
            .map_or_else(String::new, |pane| self.panes[pane].title.clone());

        AccessInfo::of(self, Role::Group)
            .with_literal_name(&format!("Dock {}", titles.join(", ")))
            .with_value(value)
    }

    /// Draws the layout flat: its gray background and outline, and each group as a white box
    /// with a black border and its tabs.  The panes' content, the floating frames, and the drag
    /// marks are parts and draw themselves.  A foreground or font set with [`Widget::set_style`]
    /// overrides the titles'.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the layout.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let font = style.font.as_ref().map_or(&self.font, |s| &s.font);
        let text = TextStyle::new(font.clone(), INK, TextJustify::Leading);
        let measured = self
            .panes
            .iter()
            .map(|slot| p.text_width(&text, &slot.title))
            .collect();

        *self.widths.borrow_mut() = measured;
        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::border(p, self.get_size(), EDGE, 1);

        let areas = self.areas();

        for area in DockArea::ALL {
            let Some(group) = areas[area.index()] else {
                continue;
            };

            if self.tabs[area.index()].is_empty() {
                continue;
            }

            p.fill_rect(group, Color::WHITE);
            p.rect(group, INK);

            for (pane, tab) in self.group_tabs(area, group) {
                let active = self.active[area.index()] == Some(pane);

                self.paint_tab(p, &text, pane, tab, active);
            }
        }
    }

    /// Returns the focus outline: inside the tab of the pane the keyboard acts on.  A floating
    /// pane shows the outline in its frame's title bar instead.
    ///
    /// # Returns
    ///
    /// The outline, or `None` when that pane has no tab.
    fn focus_rect(&self) -> Option<Rect> {
        let rect = self.tab_rect(self.current?)?;

        (rect.w > 6 && rect.h > 6)
            .then(|| Rect::new(rect.x + 3, rect.y + 3, rect.w - 6, rect.h - 6))
    }

    /// The tabs are never inverted, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Handles the pointer on the tabs, the dividers, and the floating frames' title bars, the
    /// context menu, and the keyboard.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the layout's events, and gives the layout's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the layout used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();
        let local = |at: &Point| point(at.x - origin.x, at.y - origin.y);
        let me = self.get_id();

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                count,
            } => {
                let at = local(position);
                let frame = self
                    .parts
                    .list(FRAME_PARTS)
                    .iter()
                    .position(|frame| frame == id);

                if self.open.is_some() {
                    self.ask(Request::Close);
                }

                if *id == me {
                    self.press(at, ctx);
                } else if let Some(pane) = frame
                    && let Some(rect) = self.float_rect(pane)
                {
                    if *count >= 2 {
                        let area = self.panes[pane].area;

                        self.user_dock(pane, area, ctx);
                    } else {
                        self.user_activate(pane, ctx);
                        self.press = Some(Press::Pane {
                            pane,
                            start: at,
                            at,
                            dragging: false,
                            grip: Some(point(at.x - rect.x, at.y - rect.y)),
                            hot: None,
                        });
                    }
                } else {
                    return Propagation::Continue;
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } if self.press.is_some() => {
                self.release(local(position), ctx);
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } if self.press.is_some() => {
                self.pointer_moved(local(position), ctx);
                Propagation::Continue
            }
            Event::ContextMenuRequested { id, position } if *id == me => {
                let at = local(position);
                let pane = match self.hit(at) {
                    Some(Spot::Tab(pane) | Spot::Close(pane)) => Some(pane),
                    _ => self.current,
                };

                self.ask(Request::Open(pane, at));
                Propagation::Stop
            }
            // Keys the open menu passes up must not move the panes behind it.
            Event::KeyPressed { .. } if self.open.is_some() => Propagation::Stop,
            Event::KeyPressed {
                id, key, modifiers, ..
            } => self.key(*key, *modifiers, *id == me, ctx),
            _ => Propagation::Continue,
        }
    }

    /// Returns the layout as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the layout as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }

    /// Returns the layout as something whose state is remembered.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_persist(&self) -> Option<&dyn Persist> {
        Some(self)
    }

    /// Returns the layout as something whose state is restored.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_persist_mut(&mut self) -> Option<&mut dyn Persist> {
        Some(self)
    }
}

impl Persist for DockLayout {
    /// Writes where every pane is, by pane name, and the side areas' sizes.
    ///
    /// `sizes` holds the width of left and right and the height of top and bottom.  `panes` has
    /// one line per pane, in tab order: its place, its area, whether it is its group's active
    /// tab, its floating frame, and its name.
    ///
    /// # Arguments
    ///
    /// * `state` - An empty state to fill.
    fn save_state(&self, state: &mut WidgetState) {
        let docked = DockArea::ALL
            .into_iter()
            .flat_map(|area| self.tabs[area.index()].iter().copied());
        let others = (0..self.panes.len()).filter(|&p| self.panes[p].state != State::Docked);
        let lines: Vec<String> = docked
            .chain(others)
            // A name with a line break could not be read back.
            .filter(|&pane| !self.panes[pane].name.contains(['\n', '\r']))
            .map(|pane| {
                let slot = &self.panes[pane];
                let active =
                    slot.state == State::Docked && self.active[slot.area.index()] == Some(pane);
                let frame = slot.frame.unwrap_or(Rect::new(0, 0, 0, 0));

                format!(
                    "{} {} {} {} {} {} {} {}",
                    slot.state.word(),
                    slot.area.word(),
                    u8::from(active),
                    frame.x,
                    frame.y,
                    frame.w,
                    frame.h,
                    slot.name
                )
            })
            .collect();

        state.set_ints("sizes", self.extent.iter().map(|&e| i64::from(e)).collect());
        state.set_text("panes", lines.join("\n"));
    }

    /// Puts every pane named in the state back where it was saved.  A line that cannot be read,
    /// or that names a pane the layout does not have, is skipped; a pane the state does not name
    /// stays where it is, after the restored tabs of its group.
    ///
    /// # Arguments
    ///
    /// * `state` - The state saved earlier.
    fn restore_state(&mut self, state: &WidgetState) {
        if let Some(sizes) = state.ints("sizes")
            && sizes.len() == self.extent.len()
            && sizes.iter().all(|size| (0..=MAX_SAVED).contains(size))
        {
            for (extent, &size) in self.extent.iter_mut().zip(sizes) {
                *extent = (size as u32).max(MIN_EXTENT);
            }
        }

        let mut saved: Vec<(usize, State, DockArea, bool, Option<Rect>)> = Vec::new();

        for line in state.text("panes").unwrap_or_default().lines() {
            let fields: Vec<&str> = line.splitn(8, ' ').collect();
            let [place, area, active, x, y, w, h, name] = fields[..] else {
                continue;
            };
            let number = |text: &str| {
                text.parse::<i64>()
                    .ok()
                    .filter(|n| (-MAX_SAVED..=MAX_SAVED).contains(n))
            };
            let (Some(place), Some(area), Some(pane)) = (
                State::from_word(place),
                DockArea::from_word(area),
                self.pane_index(name),
            ) else {
                continue;
            };
            let (Some(x), Some(y), Some(w), Some(h)) = (number(x), number(y), number(w), number(h))
            else {
                continue;
            };

            if saved.iter().any(|(seen, ..)| *seen == pane) {
                continue;
            }

            let frame = (w >= MIN_FLOAT && h >= MIN_FLOAT)
                .then(|| Rect::new(x as i32, y as i32, w as u32, h as u32));

            saved.push((pane, place, area, active == "1", frame));
        }

        for &(pane, ..) in &saved {
            self.detach(pane);
        }

        let rest = std::mem::take(&mut self.tabs);
        let mut active = [None; 5];

        for &(pane, place, area, shown, frame) in &saved {
            let slot = &mut self.panes[pane];

            slot.area = area;
            slot.state = place;
            slot.frame = frame.or(slot.frame);

            if place == State::Floating && slot.frame.is_none() {
                slot.state = State::Docked;
            }

            if slot.state == State::Docked {
                self.tabs[area.index()].push(pane);

                if shown {
                    active[area.index()] = Some(pane);
                }
            }
        }

        for (index, rest) in rest.into_iter().enumerate() {
            self.tabs[index].extend(rest);

            let tabs = &self.tabs[index];
            let kept = self.active[index].filter(|pane| tabs.contains(pane));

            self.active[index] = active[index].or(kept).or(tabs.first().copied());
        }

        self.current = self
            .current
            .filter(|&pane| matches!(self.panes[pane].state, State::Docked | State::Floating));
        self.press = None;
        self.changed();
    }
}

impl Composite for DockLayout {
    /// Creates, for each pane, its floating frame and then its content panel, so a floating
    /// pane's content is drawn over its frame; then the drag marks and the menu.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for (index, slot) in self.panes.iter().enumerate() {
            let mut content = Panel::new();

            content.set_color(Color::WHITE);
            content.set_hidden(true);
            parts.add(
                format!("{FRAME_PARTS}:{index}"),
                FloatFrame::new(&slot.title),
            );
            parts.add(format!("{PANE_PARTS}:{index}"), content);
        }

        parts.add(PREVIEW_PART, Mark::new(MarkKind::Preview));

        for index in 0..DockArea::ALL.len() {
            parts.add(format!("{GUIDE_PARTS}:{index}"), Mark::new(MarkKind::Guide));
        }

        parts.add(GHOST_PART, Mark::new(MarkKind::Ghost));
        parts.add(MENU_PART, Menu::new(""));
    }

    /// Returns the parts.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the parts, for changing.
    ///
    /// # Returns
    ///
    /// The part list.
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the content of each pane in sight (under its group's tabs, or in its floating
    /// frame), the floating frames, and, while a pane is dragged, the drag marks.
    ///
    /// # Returns
    ///
    /// The parts and their rectangles, relative to the layout.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let contents = self.parts.list(PANE_PARTS);
        let frames = self.parts.list(FRAME_PARTS);
        let areas = self.areas();
        let mut placed = Vec::new();

        for (pane, slot) in self.panes.iter().enumerate() {
            let (Some(&content), Some(&frame)) = (contents.get(pane), frames.get(pane)) else {
                continue;
            };

            match slot.state {
                State::Docked if self.active[slot.area.index()] == Some(pane) => {
                    if let Some(body) = areas[slot.area.index()].and_then(plan::body) {
                        placed.push((content, body));
                    }
                }
                State::Floating => {
                    if let Some(rect) = slot.frame {
                        placed.push((frame, rect));

                        if let Some(body) = frame_body(rect) {
                            placed.push((content, body));
                        }
                    }
                }
                _ => {}
            }
        }

        let center = areas[DockArea::Center.index()];

        if let (Some((pane, at, hot, framed)), Some(center)) = (self.drag(), center) {
            let guides = self.parts.list(GUIDE_PARTS);

            placed.extend(guides.into_iter().zip(plan::guides(center)));

            if let (Some(area), Some(preview)) = (hot, self.part(PREVIEW_PART)) {
                placed.push((preview, plan::preview(center, area)));
            }

            if let Some(ghost) = self.part(GHOST_PART).filter(|_| !framed) {
                let width = self.tab_width(pane);

                placed.push((
                    ghost,
                    Rect::new(
                        at.x + GHOST_OFFSET.0 - width as i32,
                        at.y - GHOST_OFFSET.1,
                        width,
                        STRIP,
                    ),
                ));
            }
        }

        placed
    }

    /// Acts on the choice made in a menu that has closed, opens or closes the menu as asked,
    /// shows and hides the panes' content, the floating frames, and the drag marks, and moves
    /// the keyboard focus out of a pane that went out of sight.
    ///
    /// # Arguments
    ///
    /// * `cache` - The window's widgets.
    /// * `ctx` - Posts the events of a choice made in the menu.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let id = self.get_id();

        if let Some(menu) = self.menu() {
            if self.open.is_some() && !cache.is_popup_open(menu) {
                let actions = self.open.take().unwrap_or_default();

                self.set_invalidated(true);

                // A choice from a menu that was asked to close means nothing.
                if self.request != Some(Request::Close)
                    && let Some(&action) = chosen_item(cache, menu).and_then(|row| actions.get(row))
                {
                    self.act(action, ctx);
                }
            }

            match self.request.take() {
                Some(Request::Open(pane, at)) => {
                    cache.close_popup(menu);

                    self.open = match self.open_menu(cache, menu, pane, at) {
                        Ok(actions) => actions.filter(|_| cache.is_popup_open(menu)),
                        Err(error) => {
                            log::warn!("dock layout {id}: cannot open the menu: {error}");
                            None
                        }
                    };
                    self.set_invalidated(true);
                }
                Some(Request::Close) => {
                    cache.close_popup(menu);
                    self.open = None;
                    self.set_invalidated(true);
                }
                None => {}
            }
        }

        let contents = self.parts.list(PANE_PARTS);
        let frames = self.parts.list(FRAME_PARTS);
        let areas = self.areas();
        let own_focus = cache.focused() == Some(id);

        for (pane, slot) in self.panes.iter().enumerate() {
            let (Some(&content), Some(&frame)) = (contents.get(pane), frames.get(pane)) else {
                continue;
            };
            let floating = slot.state == State::Floating && slot.frame.is_some();
            let shown = match slot.state {
                State::Docked => {
                    self.active[slot.area.index()] == Some(pane)
                        && areas[slot.area.index()].and_then(plan::body).is_some()
                }
                _ => floating,
            };

            if !shown
                && cache
                    .focused()
                    .is_some_and(|focused| is_inside(cache, focused, content))
            {
                cache.set_focus(id);
            }

            if let Some(widget) = cache.get_mut(content) {
                if widget.behavior().contains(Behavior::OVERLAY) != floating {
                    let mut behavior = widget.behavior();

                    behavior.set(Behavior::OVERLAY, floating);
                    widget.set_behavior(behavior);
                }

                if widget.is_hidden() == shown {
                    widget.set_hidden(!shown);
                }
            }

            if let Some(widget) = cache.get_as_mut::<FloatFrame>(frame) {
                widget.update(&slot.title, own_focus && self.current == Some(pane));

                if widget.is_hidden() == floating {
                    widget.set_hidden(!floating);
                }
            }
        }

        let drag = self.drag();
        let mut marks: Vec<(WidgetId, bool)> = self
            .parts
            .list(GUIDE_PARTS)
            .into_iter()
            .map(|guide| (guide, drag.is_some()))
            .collect();

        marks.extend(
            self.part(PREVIEW_PART)
                .map(|preview| (preview, drag.is_some_and(|(_, _, hot, _)| hot.is_some()))),
        );

        if let Some(ghost) = self.part(GHOST_PART) {
            marks.push((ghost, drag.is_some_and(|(.., framed)| !framed)));

            if let (Some((pane, ..)), Some(mark)) = (drag, cache.get_as_mut::<Mark>(ghost)) {
                mark.set_title(&self.panes[pane].title);
            }
        }

        let center = areas[DockArea::Center.index()].is_some();

        for (mark, shown) in marks {
            let shown = shown && center;

            if let Some(widget) = cache.get_mut(mark)
                && widget.is_hidden() == shown
            {
                widget.set_hidden(!shown);
            }
        }

        if let Some(pane) = self.focus_content.take()
            && let Some(&content) = contents.get(pane)
            && let Some(target) = first_focusable(cache, content)
        {
            cache.set_focus(target);
        }
    }
}

/// Callbacks for dock layout events, registered by layout ID.
pub trait DockLayoutCallbacks<S> {
    /// Registers a callback that runs each time the user docks a pane in another area.
    ///
    /// # Arguments
    ///
    /// * `id` - The layout.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the layout's ID, the
    ///   pane's index, and the area it is docked in now.
    fn on_pane_move<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, DockArea) + 'static;

    /// Registers a callback that runs each time the user pulls a pane out of the layout.
    ///
    /// The layout shows the pane in a frame it draws itself.  An application with several
    /// windows can show it in a window of its own instead: hide the pane here
    /// ([`DockLayout::hide_pane`]), open the window with `ui.app().open_window(..)`, and call
    /// [`DockLayout::dock_pane`] when that window closes.
    ///
    /// # Arguments
    ///
    /// * `id` - The layout.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the layout's ID, and
    ///   the pane's index.
    fn on_pane_float<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;

    /// Registers a callback that runs each time the user closes a pane, so the application can
    /// let go of what the pane showed, or offer to open it again.
    ///
    /// # Arguments
    ///
    /// * `id` - The layout.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the layout's ID, and
    ///   the pane's index.
    fn on_pane_close<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;
}

impl<S: 'static> DockLayoutCallbacks<S> for Engine<S> {
    /// See [`DockLayoutCallbacks::on_pane_move`].
    ///
    /// # Arguments
    ///
    /// * `id` - The layout.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the layout's ID, the
    ///   pane's index, and the area it is docked in now.
    fn on_pane_move<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, DockArea) + 'static,
    {
        self.on_custom::<PaneMoved, _>(move |state, ui, _source, moved| {
            if moved.id == id {
                callback(state, ui, id, moved.pane, moved.to);
            }
        });
    }

    /// See [`DockLayoutCallbacks::on_pane_float`].
    ///
    /// # Arguments
    ///
    /// * `id` - The layout.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the layout's ID, and
    ///   the pane's index.
    fn on_pane_float<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<PaneFloated, _>(move |state, ui, _source, floated| {
            if floated.id == id {
                callback(state, ui, id, floated.pane);
            }
        });
    }

    /// See [`DockLayoutCallbacks::on_pane_close`].
    ///
    /// # Arguments
    ///
    /// * `id` - The layout.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the layout's ID, and
    ///   the pane's index.
    fn on_pane_close<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<PaneClosed, _>(move |state, ui, _source, closed| {
            if closed.id == id {
                callback(state, ui, id, closed.pane);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mockup's panes: Project and Outline on the left, main.rs in the center, Output below.
    fn mockup() -> DockLayout {
        DockLayout::new()
            .pane(Pane::new("project", "Project").area(DockArea::Left))
            .pane(Pane::new("outline", "Outline").area(DockArea::Left))
            .pane(Pane::new("editor", "main.rs").closable(true))
            .pane(Pane::new("output", "Output").area(DockArea::Bottom))
    }

    #[test]
    fn panes_start_docked_with_the_first_of_each_area_shown() {
        let dock = mockup();

        assert_eq!(dock.pane_count(), 4);
        assert_eq!(dock.docked(DockArea::Left), [0, 1]);
        assert_eq!(dock.active(DockArea::Left), Some(0));
        assert_eq!(dock.active(DockArea::Center), Some(2));
        assert_eq!(dock.place(3), Some(PanePlace::Docked(DockArea::Bottom)));
        assert_eq!(dock.place(9), None);
        assert_eq!(dock.pane_index("output"), Some(3));
        assert_eq!(dock.pane_name(2), Some("editor"));
        assert_eq!(dock.pane_title(2), Some("main.rs"));
        assert_eq!(dock.present(), [true, false, false, true, true]);
    }

    #[test]
    fn a_second_pane_with_a_name_in_use_is_not_added() {
        let dock = mockup().pane(Pane::new("output", "Other"));

        assert_eq!(dock.pane_count(), 4);
        assert_eq!(dock.pane_title(3), Some("Output"));
    }

    #[test]
    fn docking_moves_a_pane_to_the_end_of_another_group() {
        let mut dock = mockup();

        assert!(dock.dock_pane(0, DockArea::Center));
        assert_eq!(dock.docked(DockArea::Center), [2, 0]);
        assert_eq!(dock.active(DockArea::Center), Some(0));
        // The tab after the one that left is shown.
        assert_eq!(dock.active(DockArea::Left), Some(1));
        assert!(!dock.dock_pane(0, DockArea::Center));
        assert!(!dock.dock_pane(9, DockArea::Center));

        assert!(dock.dock_pane(1, DockArea::Right));
        assert_eq!(dock.active(DockArea::Left), None);
        assert_eq!(dock.present(), [false, true, false, true, true]);
    }

    #[test]
    fn a_floating_pane_keeps_its_area_in_the_layout() {
        let mut dock = mockup();

        assert!(dock.float_pane(3));
        assert!(!dock.float_pane(3));
        assert_eq!(dock.place(3), Some(PanePlace::Floating));
        assert_eq!(dock.float_rect(3), Some(Rect::new(135, 75, 190, 110)));
        assert_eq!(dock.docked(DockArea::Bottom), [] as [usize; 0]);
        assert!(dock.present()[DockArea::Bottom.index()]);
        assert_eq!(dock.tab_rect(3), None);

        assert!(dock.dock_pane(3, DockArea::Bottom));
        assert_eq!(dock.float_rect(3), None);
    }

    #[test]
    fn hidden_panes_are_listed_and_closed_ones_are_not() {
        let mut dock = mockup();

        assert!(dock.hide_pane(1));
        assert!(!dock.hide_pane(1));
        assert!(dock.close_pane(2));
        assert!(!dock.close_pane(2));
        assert!(!dock.hide_pane(2));
        assert_eq!(dock.hidden_panes(), [1]);
        assert_eq!(dock.place(2), Some(PanePlace::Closed));
        assert_eq!(dock.active(DockArea::Center), None);
        assert!(!dock.activate(1));

        assert!(dock.show_pane(1));
        assert!(dock.show_pane(2));
        assert!(!dock.show_pane(2));
        assert_eq!(dock.docked(DockArea::Left), [0, 1]);
        assert_eq!(dock.active(DockArea::Left), Some(1));
        assert!(dock.hidden_panes().is_empty());
    }

    #[test]
    fn tabs_and_spots_are_where_the_mockup_has_them() {
        let dock = mockup();
        // Two tabs of 81 pixels (7 characters of 8, and 25 around them) share the 130 of the group.
        let project = dock.tab_rect(0).unwrap();

        assert_eq!(project, Rect::new(6, 6, 65, STRIP));
        assert_eq!(dock.hit(point(10, 10)), Some(Spot::Tab(0)));
        assert_eq!(dock.hit(point(100, 10)), Some(Spot::Tab(1)));
        assert_eq!(
            dock.hit(point(138, 100)),
            Some(Spot::Divider(DockArea::Left))
        );
        assert_eq!(
            dock.hit(point(300, 178)),
            Some(Spot::Divider(DockArea::Bottom))
        );
        assert_eq!(
            dock.hit(point(440, 10)),
            Some(Spot::Strip(DockArea::Center))
        );
        assert_eq!(dock.hit(point(300, 100)), None);

        // main.rs is closable: its glyph is the 16 pixels before the last 24 of the tab.
        let editor = dock.tab_rect(2).unwrap();
        let glyph = close_glyph(editor).unwrap();

        assert_eq!(glyph.x, editor.x + editor.w as i32 - 40);
        assert_eq!(
            dock.hit(point(glyph.x + 8, glyph.y + 8)),
            Some(Spot::Close(2))
        );
    }

    #[test]
    fn state_round_trips_by_pane_name() {
        let mut dock = mockup();

        dock.dock_pane(0, DockArea::Right);
        dock.dock_pane(3, DockArea::Left);
        dock.activate(1);
        dock.float_pane(2);
        dock.set_float_rect(2, Rect::new(-30, 40, 200, 120));
        dock.set_area_size(DockArea::Left, 180);

        let mut state = WidgetState::new();

        dock.save_state(&mut state);

        // The same panes, added in another order: names, not indexes, carry the state.
        let mut other = DockLayout::new()
            .pane(Pane::new("output", "Output").area(DockArea::Bottom))
            .pane(Pane::new("editor", "main.rs").closable(true))
            .pane(Pane::new("outline", "Outline").area(DockArea::Left))
            .pane(Pane::new("project", "Project").area(DockArea::Left))
            .pane(Pane::new("search", "Search").area(DockArea::Left));

        other.restore_state(&state);

        assert_eq!(other.place(3), Some(PanePlace::Docked(DockArea::Right)));
        // Outline, then Output, as saved; Search, which the state does not name, comes after.
        assert_eq!(other.docked(DockArea::Left), [2, 0, 4]);
        assert_eq!(other.active(DockArea::Left), Some(2));
        assert_eq!(other.place(1), Some(PanePlace::Floating));
        assert_eq!(other.float_rect(1), Some(Rect::new(-30, 40, 200, 120)));
        assert_eq!(other.get_area_size(DockArea::Left), Some(180));
        assert_eq!(other.get_area_size(DockArea::Center), None);
    }

    #[test]
    fn state_that_does_not_fit_is_ignored() {
        let mut dock = mockup();
        let mut state = WidgetState::new();

        state.set_ints("sizes", vec![10, -5, 72, 72]);
        state.set_text(
            "panes",
            "docked nowhere 1 0 0 0 0 project\n\
             floating left 0 0 0 0 0 outline\n\
             hidden center 0 0 0 0 0 editor\n\
             docked left 1 0 0 0 0 missing\n\
             garbage",
        );
        dock.restore_state(&state);

        assert_eq!(dock.get_area_size(DockArea::Left), Some(130));
        assert_eq!(dock.place(0), Some(PanePlace::Docked(DockArea::Left)));
        // A floating pane without a frame to float in is docked.
        assert_eq!(dock.place(1), Some(PanePlace::Docked(DockArea::Left)));
        assert_eq!(dock.docked(DockArea::Left), [1, 0]);
        assert_eq!(dock.place(2), Some(PanePlace::Hidden));
        assert_eq!(dock.active(DockArea::Center), None);
    }

    #[test]
    fn panes_are_read_from_lines() {
        let dock = DockLayout::from_lines(
            "left project: Project\ncenter editor: main.rs\n\nbottom output: Build Output",
            "editor, output",
        )
        .unwrap();

        assert_eq!(dock.pane_count(), 3);
        assert_eq!(dock.place(2), Some(PanePlace::Docked(DockArea::Bottom)));
        assert_eq!(dock.pane_title(2), Some("Build Output"));
        assert!(dock.panes[1].closable && !dock.panes[0].closable);

        for (lines, closable) in [
            ("project: Project", ""),
            ("middle project: Project", ""),
            ("left project", ""),
            ("left a: A\nright a: B", ""),
            ("left a: A", "b"),
        ] {
            assert!(
                DockLayout::from_lines(lines, closable).is_err(),
                "{lines} {closable}"
            );
        }
    }
}
