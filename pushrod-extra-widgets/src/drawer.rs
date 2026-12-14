// Drawer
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

//! # Drawer
//!
//! A collapsible side panel: the project or inspector drawer of an editor, or the sidebar of any
//! tool.  One side of the drawer is a pane with a title bar; the rest is the **work area**, a
//! white `Panel` the application fills.  A divider between them is dragged to resize the pane.
//!
//! `Drawer` is a [`Composite`]:
//!
//! ```text
//!   Drawer (composite)
//!    ├── "header"   DrawerHeader    the title bar; the strip while collapsed
//!    ├── "toggle"   GlyphButton     ← / → / ↓ / ↑, collapses and expands the drawer
//!    ├── "content"  any Widget      the drawer's content, given to Drawer::new
//!    ├── "divider"  SplitDivider    dragged to resize the drawer (the split view's divider)
//!    └── "work"     Panel           the work area; the application adds widgets to it
//! ```
//!
//! The drawer sits on the [left](DrawerSide::Left), [right](DrawerSide::Right), or
//! [bottom](DrawerSide::Bottom).  **Collapsed**, it becomes a narrow strip holding the toggle
//! button and the title, drawn letter by letter down the strip (along it for the bottom side),
//! and the work area takes the room.  A click on the toggle button or on the strip, or an
//! [action](pushrod::action) bound with [`DrawerCallbacks::toggle_on_action`], expands it again
//! to its previous width.  Opening and closing **slide** the pane over [`DEFAULT_DURATION`]
//! (180 ms) with ease-out, by animating its [`SHOWN_WIDTH`] property; the content stays shown
//! until a closing pane is down to the strip.  `is_collapsed` and the events report the new
//! state at once.  With reduced motion on (`Engine::set_reduced_motion`) the drawer opens and
//! closes at once.  [`Drawer::set_collapsed`] never animates.
//!
//! Its **width** (its height on the bottom side) is kept within [`Drawer::min_width`] and what
//! leaves the work area at least [`MIN_WORK_AREA`] pixels.  Read the width and collapsed state
//! with [`Drawer::get_width`] and [`Drawer::is_collapsed`] to save them, and give them back with
//! [`Drawer::set_width`] and [`Drawer::set_collapsed`] to restore them; the setters post no
//! event.
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`DrawerCollapsed`] `{ id }` | the toggle button, or an action, collapses it | `Engine::on_toggle` (with `true`) |
//! | [`DrawerExpanded`] `{ id }` | the toggle button, the strip, or an action expands it | `Engine::on_toggle` (with `false`) |
//! | [`DrawerResized`] `{ id, width }` | the divider is dragged | [`DrawerCallbacks::on_resize`] |
//!
//! With each collapse or expand the drawer also emits the standard `Toggled { id, checked }`,
//! where `checked` is the new *collapsed* state, so the core `Engine::on_toggle(drawer, ..)`
//! callback runs for both.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Open
//!     Open --> Open: drag the divider (DrawerResized)
//!     Open --> Closing: toggle button or action (DrawerCollapsed)
//!     Closing --> Collapsed: pane slid down to the strip (180 ms)
//!     Collapsed --> Opening: toggle button, strip, or action (DrawerExpanded)
//!     Opening --> Open: pane slid out to its width (180 ms)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::action::Action;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::drawer::{Drawer, DrawerCallbacks, DrawerSide};
//! use pushrod_widgets::panel::Panel;
//!
//! let mut engine: Engine<bool> = Engine::new(size(400, 200), 30);
//! let drawer = engine.add_widget(
//!     Drawer::new(DrawerSide::Left, "Project", Box::new(Panel::new()))
//!         .size(400, 200)
//!         .width(150),
//! );
//! let toggle = engine.add_action(Action::new("Toggle project drawer"));
//!
//! engine.toggle_on_action(drawer, toggle);
//! engine.on_toggle(drawer, |collapsed, _ui, now| *collapsed = now);
//!
//! let mut collapsed = false;
//!
//! engine.trigger_action(toggle);
//! engine.run_idle(&mut collapsed);
//! engine.run_idle(&mut collapsed);
//! assert!(collapsed);
//! assert!(engine.widgets().get_as::<Drawer>(drawer).unwrap().is_collapsed());
//! ```

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::action::ActionId;
use pushrod::animation::{DEFAULT_DURATION, Easing};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_u32, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::split_view::{DIVIDER_THICKNESS, SplitDirection, SplitDivider};

/// The name of the title bar (and, collapsed, the strip) part.
pub const HEADER_PART: &str = "header";

/// The name of the collapse and expand button part.
pub const TOGGLE_PART: &str = "toggle";

/// The name of the content part.
pub const CONTENT_PART: &str = "content";

/// The name of the divider part.
pub const DIVIDER_PART: &str = "divider";

/// The name of the work area part.
pub const WORK_PART: &str = "work";

/// The name of the property holding the pane's width as shown now: the strip's thickness while
/// collapsed, the drawer's width while open, and the values between while it slides.  Opening
/// and closing animate it; setting it to the settled value ends a slide.
pub const SHOWN_WIDTH: &str = "shown_width";

/// The height of the title bar, in pixels.
pub const HEADER_HEIGHT: u32 = 24;

/// The thickness of the strip a collapsed drawer becomes, in pixels.
pub const STRIP: u32 = 24;

/// The size of the square toggle button, in pixels.
pub const GLYPH_SIZE: u32 = 18;

/// The space between the drawer and the work area, in pixels.  The divider sits in it, next to
/// the drawer; collapsed, it is left empty.
pub const GUTTER: u32 = 16;

/// The smallest the work area is made by dragging the divider, in pixels.
pub const MIN_WORK_AREA: u32 = 40;

/// The width a drawer starts at.
pub const DEFAULT_WIDTH: u32 = 160;

/// The smallest width dragging gives a drawer, unless changed with [`Drawer::min_width`].
pub const DEFAULT_MIN_WIDTH: u32 = 60;

/// The drawer's background around the pane and the work area: a light gray.
pub const BACKGROUND: Color = Color::RGBA(236, 236, 236, 255);

/// The title bar's fill.
pub const HEADER_COLOR: Color = Color::RGBA(200, 200, 200, 255);

/// The fill of the pane, the strip, and the work area.
pub const PANE_COLOR: Color = Color::WHITE;

/// The one-pixel borders around the pane, the title bar, the strip, and the work area.
pub const BORDER: Color = Color::BLACK;

/// The divider's color: a darker gray than a split view's, as in the mockup.
pub const DIVIDER_COLOR: Color = Color::RGBA(128, 128, 128, 255);

/// The gap between the drawer's edge and the divider, in pixels.
const DIVIDER_GAP: u32 = 2;

/// The space between the toggle button and the edges of the title bar or strip, in pixels.
const GLYPH_INSET: u32 = 3;

/// The space before the title in the title bar, in pixels.
const TITLE_INSET: u32 = 8;

/// The height given to each letter of a title drawn down the strip, in pixels.
const LETTER_STEP: u32 = 16;

/// The size of a drawer made by [`Drawer::new`] before the application sizes it.
const DEFAULT_SIZE: Size = Size { w: 400, h: 240 };

/// The events a drawer emits, for the registry.
pub const DRAWER_EVENTS: &[EventInfo] = &[
    EventInfo {
        name: "DrawerCollapsed",
        description: "The drawer collapsed to a strip, by its toggle button or an action.",
        kind: EventKind::Custom,
        payload: &[PayloadField {
            name: "id",
            type_name: "WidgetId",
        }],
        is_default: true,
        callback: Some("on_toggle"),
    },
    EventInfo {
        name: "DrawerExpanded",
        description: "The drawer expanded to its previous width, by its toggle button, its strip, or an action.",
        kind: EventKind::Custom,
        payload: &[PayloadField {
            name: "id",
            type_name: "WidgetId",
        }],
        is_default: false,
        callback: Some("on_toggle"),
    },
    EventInfo {
        name: "DrawerResized",
        description: "The divider was dragged to a new drawer width.",
        kind: EventKind::Custom,
        payload: &[
            PayloadField {
                name: "id",
                type_name: "WidgetId",
            },
            PayloadField {
                name: "width",
                type_name: "u32",
            },
        ],
        is_default: false,
        callback: Some("on_resize"),
    },
];

/// The side of the drawer the pane is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawerSide {
    /// On the left; the work area is to its right.
    #[default]
    Left,
    /// On the right; the work area is to its left.
    Right,
    /// Along the bottom; the work area is above it.  Its "width" is its height.
    Bottom,
}

impl DrawerSide {
    /// Reads a side from its form-file name.
    ///
    /// # Arguments
    ///
    /// * `name` - `"left"`, `"right"`, or `"bottom"` (any case).
    ///
    /// # Returns
    ///
    /// The side, or `None` for any other name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "bottom" => Some(Self::Bottom),
            _ => None,
        }
    }

    /// Returns the arrow the toggle button shows: pointing the way the drawer will move.
    ///
    /// # Arguments
    ///
    /// * `collapsed` - Whether the drawer is collapsed now.
    ///
    /// # Returns
    ///
    /// One of `←` `→` `↓` `↑`, which a `GlyphButton` draws as a flat triangle.
    pub fn glyph(self, collapsed: bool) -> char {
        match (self, collapsed) {
            (Self::Left, false) | (Self::Right, true) => '\u{2190}',
            (Self::Left, true) | (Self::Right, false) => '\u{2192}',
            (Self::Bottom, false) => '\u{2193}',
            (Self::Bottom, true) => '\u{2191}',
        }
    }

    /// Returns how the drawer and the work area are arranged, for the divider.
    ///
    /// # Returns
    ///
    /// Side by side for the left and right, stacked for the bottom.
    fn direction(self) -> SplitDirection {
        match self {
            Self::Left | Self::Right => SplitDirection::Horizontal,
            Self::Bottom => SplitDirection::Vertical,
        }
    }
}

/// Payload of the custom event posted when a drawer collapses.  Receive it with
/// `Engine::on_toggle` (which gets `true`), or with `Engine::on_custom::<DrawerCollapsed, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerCollapsed {
    /// The drawer.
    pub id: WidgetId,
}

/// Payload of the custom event posted when a drawer expands.  Receive it with
/// `Engine::on_toggle` (which gets `false`), or with `Engine::on_custom::<DrawerExpanded, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerExpanded {
    /// The drawer.
    pub id: WidgetId,
}

/// Payload of the custom event posted while a drawer's divider is dragged.  Receive it with
/// [`DrawerCallbacks::on_resize`], or with `Engine::on_custom::<DrawerResized, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerResized {
    /// The drawer.
    pub id: WidgetId,
    /// The drawer's new width (its height on the bottom side), in pixels.
    pub width: u32,
}

/// The private request [`request_toggle`], [`post_toggle`], and
/// [`DrawerCallbacks::toggle_on_action`] post to a drawer.
#[derive(Debug, Clone, Copy)]
struct ToggleRequest;

/// A drawer's parts, by role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerParts {
    /// The title bar, or the strip while collapsed.
    pub header: Option<WidgetId>,
    /// The collapse and expand button.
    pub toggle: Option<WidgetId>,
    /// The drawer's content.
    pub content: Option<WidgetId>,
    /// The divider dragged to resize the drawer.
    pub divider: Option<WidgetId>,
    /// The work area, a `Panel` to add widgets to.
    pub work: Option<WidgetId>,
}

/// Where each part of a drawer goes: computed by [`arrange`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawerLayout {
    /// The drawer's pane (the strip while collapsed), border included.
    pub pane: Rect,
    /// The title bar (the whole strip while collapsed).
    pub header: Rect,
    /// The toggle button.
    pub toggle: Rect,
    /// The content, inside the pane's border; empty while collapsed.
    pub content: Rect,
    /// The divider; `None` while collapsed.
    pub divider: Option<Rect>,
    /// The work area, border included.
    pub work: Rect,
}

/// Works out where a drawer's parts go.
///
/// # Arguments
///
/// * `side` - The side the pane is on.
/// * `bounds` - The drawer's size.
/// * `width` - The pane's width (height on the bottom side), already within its limits.
/// * `collapsed` - Whether the drawer is collapsed to a strip.
///
/// # Returns
///
/// The rectangles, relative to the drawer.
pub fn arrange(side: DrawerSide, bounds: Size, width: u32, collapsed: bool) -> DrawerLayout {
    let across = if collapsed { STRIP } else { width };
    let length = match side {
        DrawerSide::Left | DrawerSide::Right => bounds.w,
        DrawerSide::Bottom => bounds.h,
    };
    let rest = length.saturating_sub(across + GUTTER);
    let (w, h) = (bounds.w, bounds.h);
    let glyph_at = |x: u32, y: u32| Rect::new(x as i32, y as i32, GLYPH_SIZE, GLYPH_SIZE);
    let header_glyph_y = (HEADER_HEIGHT - GLYPH_SIZE) / 2;

    let (pane, work, divider) = match side {
        DrawerSide::Left => (
            Rect::new(0, 0, across, h),
            Rect::new((across + GUTTER) as i32, 0, rest, h),
            Rect::new((across + DIVIDER_GAP) as i32, 0, DIVIDER_THICKNESS, h),
        ),
        DrawerSide::Right => {
            let x = w.saturating_sub(across) as i32;

            (
                Rect::new(x, 0, across, h),
                Rect::new(0, 0, rest, h),
                Rect::new(
                    x - (DIVIDER_GAP + DIVIDER_THICKNESS) as i32,
                    0,
                    DIVIDER_THICKNESS,
                    h,
                ),
            )
        }
        DrawerSide::Bottom => {
            let y = h.saturating_sub(across) as i32;

            (
                Rect::new(0, y, w, across),
                Rect::new(0, 0, w, rest),
                Rect::new(
                    0,
                    y - (DIVIDER_GAP + DIVIDER_THICKNESS) as i32,
                    w,
                    DIVIDER_THICKNESS,
                ),
            )
        }
    };
    let (px, py) = (pane.x as u32, pane.y as u32);

    if collapsed {
        let toggle = match side {
            // The button at the top of a standing strip, at the left of a lying one.
            DrawerSide::Left | DrawerSide::Right => {
                glyph_at(px + (STRIP - GLYPH_SIZE) / 2, py + GLYPH_INSET)
            }
            DrawerSide::Bottom => glyph_at(px + GLYPH_INSET, py + (STRIP - GLYPH_SIZE) / 2),
        };

        return DrawerLayout {
            pane,
            header: pane,
            toggle,
            content: Rect::new(pane.x + 1, pane.y + 1, 0, 0),
            divider: None,
            work,
        };
    }

    let header = Rect::new(pane.x, pane.y, pane.w, HEADER_HEIGHT.min(pane.h));
    let toggle = glyph_at(
        (px + pane.w).saturating_sub(GLYPH_INSET + GLYPH_SIZE),
        py + header_glyph_y,
    );
    let content = Rect::new(
        pane.x + 1,
        pane.y + HEADER_HEIGHT as i32,
        pane.w.saturating_sub(2),
        pane.h.saturating_sub(HEADER_HEIGHT + 1),
    );

    DrawerLayout {
        pane,
        header,
        toggle,
        content,
        divider: Some(divider),
        work,
    }
}

/// A drawer's title bar: a gray bar with the title, or, while the drawer is collapsed, the white
/// strip with the title drawn down it (along it on the bottom side).  It is a part of a
/// [`Drawer`]; a click on the strip expands the drawer.
#[derive(Debug)]
pub struct DrawerHeader {
    core: WidgetCore,
    style: TextStyle,
    title: String,
    side: DrawerSide,
    collapsed: bool,
}

impl Widget for DrawerHeader {
    /// Returns the header's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the header's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the header to a screen reader: a label holding the title.
    ///
    /// # Returns
    ///
    /// The role and the title.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Label).with_value(self.title.clone())
    }

    /// Draws the title bar (gray, one-pixel border, title on the left) or the strip (white,
    /// one-pixel border, the title past the toggle button).  Colors set with
    /// [`Widget::set_style`] override the fill (background) and the title (foreground).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the header.
    fn paint(&self, p: &mut dyn Painter) {
        let area = self.get_size();
        let style = self.style();
        let ink = style.foreground.unwrap_or(self.style.font_color);
        let font = style.font.as_ref().unwrap_or(&self.style);
        let fill = style.background.unwrap_or(self.get_color());
        // Past the toggle button: where the title starts along a strip.
        let after_glyph = GLYPH_INSET + GLYPH_SIZE + GLYPH_INSET * 2;

        paint::fill(p, fill);
        paint::border(p, area, BORDER, 1);

        match (self.collapsed, self.side) {
            (false, _) => {
                let room = area
                    .w
                    .saturating_sub(TITLE_INSET + GLYPH_SIZE + GLYPH_INSET * 2);

                paint::text(
                    p,
                    Rect::new(TITLE_INSET as i32, 0, room, area.h),
                    font,
                    ink,
                    &self.title,
                    Truncate::End,
                );
            }
            (true, DrawerSide::Bottom) => {
                paint::text(
                    p,
                    Rect::new(
                        after_glyph as i32,
                        0,
                        area.w.saturating_sub(after_glyph + TITLE_INSET),
                        area.h,
                    ),
                    font,
                    ink,
                    &self.title,
                    Truncate::End,
                );
            }
            (true, _) => {
                let centered = TextStyle::new(font.font.clone(), ink, TextJustify::Center);
                let mut y = after_glyph;

                // One letter per line, upright, as long as it fits in the strip.
                for letter in self.title.chars().filter(|c| !c.is_whitespace()) {
                    if y + LETTER_STEP > area.h {
                        break;
                    }

                    paint::text(
                        p,
                        Rect::new(0, y as i32, area.w, LETTER_STEP),
                        &centered,
                        ink,
                        &letter.to_string(),
                        Truncate::None,
                    );
                    y += LETTER_STEP;
                }
            }
        }
    }

    /// Feeds the click controller, so a click on the strip can expand the drawer.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - The context used to emit `Clicked`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        self.feed_controllers(event, ctx);
        Propagation::Continue
    }

    /// Emits `Clicked` when the header is clicked; the drawer expands if it is collapsed.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - The context used to emit `Clicked`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        if let ControllerEvent::Clicked { button, count } = event {
            ctx.emit(Event::Clicked {
                id: self.get_id(),
                button: *button,
                count: *count,
            });
        }

        Propagation::Continue
    }
}

impl DrawerHeader {
    /// Creates an open title bar.
    ///
    /// # Arguments
    ///
    /// * `title` - The title.
    /// * `side` - The side of the drawer, which sets how the strip is drawn.
    ///
    /// # Returns
    ///
    /// The new `DrawerHeader`, gray, in the default font.
    pub fn new(title: impl Into<String>, side: DrawerSide) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(DEFAULT_WIDTH, HEADER_HEIGHT));

        core.add_controller(ClickController::new());

        let mut header = Self {
            core,
            style: TextStyle::new(Font::default(), Color::BLACK, TextJustify::Left),
            title: title.into(),
            side,
            collapsed: false,
        };

        header.set_color(HEADER_COLOR);
        header
    }

    /// Returns the title.
    ///
    /// # Returns
    ///
    /// The title.
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Returns whether the header is drawn as the collapsed strip.
    ///
    /// # Returns
    ///
    /// `true` while the drawer is collapsed.
    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// Brings the header in line with its drawer, redrawing it if anything changed.
    ///
    /// # Arguments
    ///
    /// * `title` - The drawer's title.
    /// * `collapsed` - Whether the drawer is collapsed.
    fn update(&mut self, title: &str, collapsed: bool) {
        if self.title == title && self.collapsed == collapsed {
            return;
        }

        self.title = title.to_string();
        self.collapsed = collapsed;
        self.set_color(if collapsed { PANE_COLOR } else { HEADER_COLOR });
        self.set_invalidated(true);
    }
}

/// A divider being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    /// The pointer's position across the divider when the button went down.
    start: i32,
    /// The drawer's width when the button went down.
    start_width: u32,
}

/// A collapsible side panel.  See the [module documentation](self).
pub struct Drawer {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The parts.
    parts: PartList,
    /// The content, until the cache builds the parts.
    content: Option<Box<dyn Widget>>,
    /// The side the pane is on.
    side: DrawerSide,
    /// The title in the title bar.
    title: String,
    /// `true` while collapsed to a strip.
    collapsed: bool,
    /// The width asked for; it is kept within the limits when the drawer is laid out.
    width: u32,
    /// The smallest width dragging gives the drawer.
    min_width: u32,
    /// The divider drag in progress, if any.
    drag: Option<Drag>,
    /// The pane's width as shown while it slides open or closed; `None` once settled.
    sliding: Option<u32>,
}

impl std::fmt::Debug for Drawer {
    /// Formats the drawer's state; the content, a `dyn Widget`, is shown by its part ID.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Drawer")
            .field("id", &self.get_id())
            .field("side", &self.side)
            .field("title", &self.title)
            .field("collapsed", &self.collapsed)
            .field("width", &self.get_width())
            .field("content", &self.content())
            .finish_non_exhaustive()
    }
}

impl Drawer {
    /// Creates an open drawer, 400 by 240 pixels, with a pane [`DEFAULT_WIDTH`] wide.
    ///
    /// # Arguments
    ///
    /// * `side` - The side the pane is on.
    /// * `title` - The title in the title bar, and down the strip while collapsed.
    /// * `content` - Any `Widget` tree; it fills the pane under the title bar.  To add controls
    ///   later, pass a `Panel` and add children to [`Drawer::content`].
    ///
    /// # Returns
    ///
    /// The new `Drawer`.
    pub fn new(side: DrawerSide, title: impl Into<String>, content: Box<dyn Widget>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), DEFAULT_SIZE);

        // Divider presses and moves bubble up from the divider; requests arrive as custom events.
        core.set_event_mask(
            EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION | EventMask::CUSTOM,
        );

        let mut drawer = Self {
            core,
            parts: PartList::new(),
            content: Some(content),
            side,
            title: title.into(),
            collapsed: false,
            width: DEFAULT_WIDTH,
            min_width: DEFAULT_MIN_WIDTH,
            drag: None,
            sliding: None,
        };

        drawer.set_color(BACKGROUND);
        drawer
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
    /// The drawer, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the size of the whole drawer: pane, gutter, and work area.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The drawer, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the pane's starting width (height on the bottom side).
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels; it is kept within the limits when laid out.
    ///
    /// # Returns
    ///
    /// The drawer, for chaining.
    #[must_use]
    pub fn width(mut self, width: u32) -> Self {
        self.width = width;
        self
    }

    /// Sets the smallest width dragging gives the pane.
    ///
    /// # Arguments
    ///
    /// * `min_width` - The minimum, in pixels.
    ///
    /// # Returns
    ///
    /// The drawer, for chaining.
    #[must_use]
    pub fn min_width(mut self, min_width: u32) -> Self {
        self.min_width = min_width;
        self
    }

    /// Starts the drawer collapsed or open.
    ///
    /// # Arguments
    ///
    /// * `collapsed` - `true` to start as a strip.
    ///
    /// # Returns
    ///
    /// The drawer, for chaining.
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Returns the side the pane is on.
    ///
    /// # Returns
    ///
    /// The side.
    pub fn side(&self) -> DrawerSide {
        self.side
    }

    /// Returns the title.
    ///
    /// # Returns
    ///
    /// The title.
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Changes the title.
    ///
    /// # Arguments
    ///
    /// * `title` - The new title.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
        self.request_arrange_parts();
    }

    /// Returns whether the drawer is collapsed to a strip.
    ///
    /// # Returns
    ///
    /// `true` while collapsed.
    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// Collapses or expands the drawer without posting an event, for example to restore a
    /// saved state.  Expanding brings back the width it had.
    ///
    /// # Arguments
    ///
    /// * `collapsed` - `true` to collapse it to a strip.
    pub fn set_collapsed(&mut self, collapsed: bool) {
        if self.collapsed != collapsed {
            self.collapsed = collapsed;
            self.drag = None;
            self.sliding = None;
            self.request_arrange_parts();
            self.set_invalidated(true);
        }
    }

    /// Returns the pane's width as shown now: the strip's thickness while collapsed, the width
    /// while open, and the values between while it slides.  See [`SHOWN_WIDTH`].
    ///
    /// # Returns
    ///
    /// The width in pixels (the height on the bottom side).
    pub fn shown_width(&self) -> u32 {
        self.sliding.unwrap_or_else(|| self.settled_width())
    }

    /// Shows the pane at a width between the strip and the open width, as the opening and
    /// closing animation does each frame.  The settled value (the strip's thickness while
    /// collapsed, the width while open) ends the slide.
    ///
    /// # Arguments
    ///
    /// * `width` - The width to show, in pixels.
    pub fn set_shown_width(&mut self, width: u32) {
        let sliding = (width != self.settled_width()).then_some(width);

        if self.sliding != sliding {
            self.sliding = sliding;
            self.request_arrange_parts();
            self.set_invalidated(true);
        }
    }

    /// Returns whether the drawer is a strip now: collapsed, and done sliding.
    ///
    /// # Returns
    ///
    /// `true` while the strip is shown.
    fn is_strip(&self) -> bool {
        self.collapsed && self.sliding.is_none()
    }

    /// Returns the width the pane settles at: the strip's thickness while collapsed, the width
    /// while open.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    fn settled_width(&self) -> u32 {
        if self.collapsed {
            STRIP
        } else {
            self.get_width()
        }
    }

    /// Returns the pane's width (height on the bottom side) when open, within its limits.  It
    /// is kept while the drawer is collapsed, so save it with [`Drawer::is_collapsed`].
    ///
    /// # Returns
    ///
    /// The width, in pixels.
    pub fn get_width(&self) -> u32 {
        self.clamp_width(self.width)
    }

    /// Sets the pane's width (height on the bottom side) without posting an event, for example
    /// to restore a saved width.  While collapsed, it is the width the drawer expands to.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels; it is kept within the limits.
    pub fn set_width(&mut self, width: u32) {
        self.width = width;
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the smallest width dragging gives the pane.
    ///
    /// # Returns
    ///
    /// The minimum, in pixels.
    pub fn get_min_width(&self) -> u32 {
        self.min_width
    }

    /// Returns the content part.
    ///
    /// # Returns
    ///
    /// Its ID; `None` before the drawer is added to a `WidgetCache`.
    pub fn content(&self) -> Option<WidgetId> {
        self.parts.get(CONTENT_PART)
    }

    /// Returns the work area: the `Panel` to add the application's widgets to.
    ///
    /// # Returns
    ///
    /// Its ID; `None` before the drawer is added to a `WidgetCache`.
    pub fn work_area(&self) -> Option<WidgetId> {
        self.parts.get(WORK_PART)
    }

    /// Returns the collapse and expand button.
    ///
    /// # Returns
    ///
    /// Its ID; `None` before the drawer is added to a `WidgetCache`.
    pub fn toggle_button(&self) -> Option<WidgetId> {
        self.parts.get(TOGGLE_PART)
    }

    /// Returns the divider dragged to resize the pane.
    ///
    /// # Returns
    ///
    /// Its ID; `None` before the drawer is added to a `WidgetCache`.
    pub fn divider(&self) -> Option<WidgetId> {
        self.parts.get(DIVIDER_PART)
    }

    /// Returns where the parts go now.  While the pane slides, it is laid out open at the
    /// width shown.
    ///
    /// # Returns
    ///
    /// The layout, relative to the drawer.
    pub fn layout(&self) -> DrawerLayout {
        match self.sliding {
            Some(width) => arrange(self.side, self.get_size(), width, false),
            None => arrange(self.side, self.get_size(), self.get_width(), self.collapsed),
        }
    }

    /// Collapses an open drawer or expands a collapsed one, as the toggle button does: emits
    /// `Toggled { id, checked }` (`checked` is the new collapsed state) and posts
    /// [`DrawerCollapsed`] or [`DrawerExpanded`].  The pane slides to its new width over
    /// [`DEFAULT_DURATION`] with ease-out (at once with reduced motion on); outside an engine
    /// it stays where it was until [`Drawer::set_shown_width`] or [`Drawer::set_collapsed`]
    /// is called.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context used to emit and post the events.
    pub fn toggle(&mut self, ctx: &mut EventCtx) {
        let id = self.get_id();
        let from = self.shown_width();

        self.set_collapsed(!self.collapsed);

        // Slide from where the pane is to where it settles.  Always asked for, so a toggle
        // made while an earlier one is still sliding replaces it.
        self.set_shown_width(from);
        ctx.animate(
            id,
            SHOWN_WIDTH,
            f64::from(self.settled_width()),
            DEFAULT_DURATION,
            Easing::EaseOut,
        );
        ctx.emit(Event::Toggled {
            id,
            checked: self.collapsed,
        });

        if self.collapsed {
            ctx.post(EventTarget::ApplicationOnly, DrawerCollapsed { id });
        } else {
            ctx.post(EventTarget::ApplicationOnly, DrawerExpanded { id });
        }
    }

    /// Keeps a width within the limits: at least [`Drawer::min_width`], and small enough to
    /// leave the work area [`MIN_WORK_AREA`] pixels.
    ///
    /// # Arguments
    ///
    /// * `width` - The width asked for.
    ///
    /// # Returns
    ///
    /// The width to use.
    fn clamp_width(&self, width: u32) -> u32 {
        let area = self.get_size();
        let length = match self.side {
            DrawerSide::Left | DrawerSide::Right => area.w,
            DrawerSide::Bottom => area.h,
        };
        let largest = length.saturating_sub(GUTTER + MIN_WORK_AREA);

        width.max(self.min_width).min(largest)
    }

    /// Returns a point's coordinate across the divider, signed so that a larger value means a
    /// wider drawer.
    ///
    /// # Arguments
    ///
    /// * `position` - A point.
    ///
    /// # Returns
    ///
    /// `x` on the left, `-x` on the right, `-y` on the bottom.
    fn outward(&self, position: Point) -> i32 {
        match self.side {
            DrawerSide::Left => position.x,
            DrawerSide::Right => -position.x,
            DrawerSide::Bottom => -position.y,
        }
    }
}

impl Widget for Drawer {
    /// Returns the drawer's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the drawer's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the drawer to a screen reader: a group named by its title, whose value says
    /// whether it is collapsed.
    ///
    /// # Returns
    ///
    /// The role and value.
    fn accessibility(&self) -> AccessInfo {
        let state = if self.collapsed {
            "collapsed"
        } else {
            "expanded"
        };

        AccessInfo::of(self, Role::Group).with_value(format!("{}: {state}", self.title))
    }

    /// Lists the drawer's properties: the core properties, then [`SHOWN_WIDTH`].
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::int(SHOWN_WIDTH, i64::from(self.shown_width())));

        list
    }

    /// Sets a property by name: [`SHOWN_WIDTH`], or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the drawer already had it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property, or the value is the wrong kind or out of range.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            SHOWN_WIDTH => {
                let width = expect_u32(name, value)?;

                track(self, |w| w.set_shown_width(width))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Fills the background and draws the one-pixel borders of the pane and the work area; the
    /// parts draw themselves inside them.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the drawer.
    fn paint(&self, p: &mut dyn Painter) {
        let layout = self.layout();
        let style = self.style();

        paint::fill(p, style.background.unwrap_or(self.get_color()));

        for area in [layout.pane, layout.work] {
            if area.w > 0 && area.h > 0 {
                p.fill_rect(area, PANE_COLOR);
                p.rect(area, style.border_color.unwrap_or(BORDER));
            }
        }
    }

    /// Follows a drag of the divider, which posts [`DrawerResized`] each time the width changes,
    /// and toggles the drawer on a [`request_toggle`].
    ///
    /// # Arguments
    ///
    /// * `event` - The event, bubbling up from the divider or sent to the drawer.
    /// * `ctx` - The context used to post events.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events of a divider drag and for a toggle request.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if Some(*id) == self.divider() && !self.collapsed && self.sliding.is_none() => {
                self.drag = Some(Drag {
                    start: self.outward(*position),
                    start_width: self.get_width(),
                });
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } => {
                let Some(drag) = self.drag else {
                    return Propagation::Continue;
                };
                let moved = i64::from(self.outward(*position) - drag.start);
                let wanted = (i64::from(drag.start_width) + moved).clamp(0, i64::from(u32::MAX));
                let width = self.clamp_width(wanted as u32);

                if width != self.get_width() {
                    self.width = width;
                    self.request_arrange_parts();
                    self.set_invalidated(true);
                    ctx.post(
                        EventTarget::ApplicationOnly,
                        DrawerResized {
                            id: self.get_id(),
                            width,
                        },
                    );
                }

                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => {
                self.drag = None;
                Propagation::Stop
            }
            Event::Custom(custom) if custom.payload::<ToggleRequest>().is_some() => {
                self.toggle(ctx);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the drawer as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the drawer as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Drawer {
    /// Creates the work area first (so it is drawn under the rest), then the content, the
    /// divider, the title bar, and the toggle button.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut work = Panel::new();
        let mut divider = SplitDivider::new(self.side.direction());

        work.set_color(PANE_COLOR);
        divider.set_color(DIVIDER_COLOR);

        parts.add(WORK_PART, work);

        if let Some(content) = self.content.take() {
            parts.add_boxed(CONTENT_PART, content);
        }

        parts.add(DIVIDER_PART, divider);
        parts.add(
            HEADER_PART,
            DrawerHeader::new(self.title.clone(), self.side),
        );
        parts.add(
            TOGGLE_PART,
            GlyphButton::new(self.side.glyph(self.collapsed)).size(GLYPH_SIZE, GLYPH_SIZE),
        );
    }

    /// Returns the drawer's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the drawer's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Hides the content and the divider while collapsed and done sliding (moving the focus
    /// out of hidden content), draws the header as the title bar or the strip, and points the toggle button
    /// the way the drawer will move.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Unused: the events are posted when the state changes.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let strip = self.is_strip();

        for part in [self.content(), self.divider()].into_iter().flatten() {
            if let Some(widget) = cache.get_mut(part)
                && widget.is_hidden() != strip
            {
                widget.set_hidden(strip);
            }
        }

        if let Some(header) = self.parts.get(HEADER_PART)
            && let Some(header) = cache.get_as_mut::<DrawerHeader>(header)
        {
            header.update(&self.title, strip);
        }

        let glyph = self.side.glyph(self.collapsed);

        if let Some(toggle) = self.toggle_button()
            && let Some(button) = cache.get_as_mut::<GlyphButton>(toggle)
            && button.get_glyph() != glyph
        {
            button.set_glyph(glyph);
        }

        if strip
            && let Some(content) = self.content()
            && cache
                .focused()
                .is_some_and(|focused| is_inside(cache, focused, content))
        {
            cache.clear_focus();
        }
    }

    /// Places every part from [`Drawer::layout`]; the work area goes inside its border.
    ///
    /// # Returns
    ///
    /// Each part's ID and rectangle, relative to the drawer.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let layout = self.layout();
        let work = Rect::new(
            layout.work.x + 1,
            layout.work.y + 1,
            layout.work.w.saturating_sub(2),
            layout.work.h.saturating_sub(2),
        );
        let placed = [
            (WORK_PART, Some(work)),
            (CONTENT_PART, Some(layout.content)),
            (DIVIDER_PART, layout.divider),
            (HEADER_PART, Some(layout.header)),
            (TOGGLE_PART, Some(layout.toggle)),
        ];

        placed
            .into_iter()
            .filter_map(|(name, rect)| Some((self.parts.get(name)?, rect?)))
            .collect()
    }

    /// Toggles the drawer when the toggle button is clicked, or when the strip is clicked while
    /// collapsed.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - The context used to post the toggle event.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if !matches!(event, Event::Clicked { .. }) {
            return;
        }

        let from_toggle = Some(part) == self.toggle_button();
        let from_strip = self.is_strip() && Some(part) == self.parts.get(HEADER_PART);

        if from_toggle || from_strip {
            self.toggle(ctx);
        }
    }
}

impl TypedParts for Drawer {
    type Parts = DrawerParts;

    /// Returns the parts by role.
    ///
    /// # Returns
    ///
    /// The [`DrawerParts`]; every ID is `None` before the drawer is added to a `WidgetCache`.
    fn typed_parts(&self) -> DrawerParts {
        DrawerParts {
            header: self.parts.get(HEADER_PART),
            toggle: self.toggle_button(),
            content: self.content(),
            divider: self.divider(),
            work: self.work_area(),
        }
    }
}

/// Asks a drawer to collapse or expand, from a `Widget` that has no access to the cache (for
/// example inside the content).  The drawer toggles, and posts [`DrawerCollapsed`] or
/// [`DrawerExpanded`], when the request is delivered.
///
/// # Arguments
///
/// * `ctx` - The event context of the `Widget` asking.
/// * `drawer` - The drawer's ID.
pub fn request_toggle(ctx: &mut EventCtx, drawer: WidgetId) {
    ctx.post(EventTarget::Widget(drawer), ToggleRequest);
}

/// Asks a drawer to collapse or expand, from an application callback (for example an action's
/// or a menu item's).  The drawer toggles, emits `Toggled`, and posts [`DrawerCollapsed`] or
/// [`DrawerExpanded`] when the request is delivered.
///
/// # Arguments
///
/// * `ui` - The callback's `Ui` handle.
/// * `drawer` - The drawer's ID.
pub fn post_toggle<S>(ui: &mut Ui<S>, drawer: WidgetId) {
    ui.post(EventTarget::Widget(drawer), ToggleRequest);
}

/// Returns whether a `Widget` is a drawer's part or inside one.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `id` - The `Widget`.
/// * `root` - The part.
///
/// # Returns
///
/// `true` if `id` is `root` or one of its descendants.
fn is_inside(cache: &WidgetCache, mut id: WidgetId, root: WidgetId) -> bool {
    // Bounded, so a broken parent chain cannot loop forever.
    for _ in 0..=cache.len() {
        if id == root {
            return true;
        }

        if id == ROOT_WIDGET_ID {
            return false;
        }

        let Some(widget) = cache.get(id) else {
            return false;
        };

        id = widget.get_parent();
    }

    false
}

/// Callbacks and action bindings for drawers, registered by drawer ID.  For collapsing and
/// expanding, use the core `Engine::on_toggle(drawer, ..)`: the drawer emits `Toggled`.
pub trait DrawerCallbacks<S> {
    /// Registers a callback that runs each time dragging the divider changes a drawer's width.
    ///
    /// # Arguments
    ///
    /// * `id` - The drawer.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the drawer's ID, and
    ///   its new width (height on the bottom side) in pixels.
    fn on_resize<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u32) + 'static;

    /// Makes an action toggle a drawer: its shortcut, a menu item, or a toolbar button bound to
    /// it collapses or expands the drawer.  Do not also bind the drawer's own toggle button to
    /// the action, or a click would toggle it twice.
    ///
    /// # Arguments
    ///
    /// * `id` - The drawer.
    /// * `action` - The action, registered with `Engine::add_action`.
    fn toggle_on_action(&mut self, id: WidgetId, action: ActionId);
}

impl<S: 'static> DrawerCallbacks<S> for Engine<S> {
    /// See [`DrawerCallbacks::on_resize`].
    ///
    /// # Arguments
    ///
    /// * `id` - The drawer.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the drawer's ID, and
    ///   its new width in pixels.
    fn on_resize<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, u32) + 'static,
    {
        self.on_custom::<DrawerResized, _>(move |state, ui, _source, resized| {
            if resized.id == id {
                callback(state, ui, id, resized.width);
            }
        });
    }

    /// See [`DrawerCallbacks::toggle_on_action`].
    ///
    /// # Arguments
    ///
    /// * `id` - The drawer.
    /// * `action` - The action.
    fn toggle_on_action(&mut self, id: WidgetId, action: ActionId) {
        self.on_action(action, move |_state, ui| post_toggle(ui, id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 400 by 200 drawer.
    const BOUNDS: Size = Size { w: 400, h: 200 };

    #[test]
    fn left_pane_divider_and_work_area_line_up() {
        let layout = arrange(DrawerSide::Left, BOUNDS, 150, false);

        assert_eq!(layout.pane, Rect::new(0, 0, 150, 200));
        assert_eq!(layout.header, Rect::new(0, 0, 150, HEADER_HEIGHT));
        assert_eq!(
            layout.divider,
            Some(Rect::new(152, 0, DIVIDER_THICKNESS, 200))
        );
        assert_eq!(layout.work, Rect::new(166, 0, 234, 200));
        assert_eq!(layout.content, Rect::new(1, 24, 148, 175));
        // The toggle button sits at the right of the title bar.
        assert_eq!(
            layout.toggle.x + GLYPH_SIZE as i32,
            150 - GLYPH_INSET as i32
        );
    }

    #[test]
    fn collapsed_left_drawer_is_a_strip_without_a_divider() {
        let layout = arrange(DrawerSide::Left, BOUNDS, 150, true);

        assert_eq!(layout.pane, Rect::new(0, 0, STRIP, 200));
        assert_eq!(layout.header, layout.pane);
        assert_eq!(layout.divider, None);
        assert_eq!(layout.work, Rect::new((STRIP + GUTTER) as i32, 0, 360, 200));
        assert_eq!(layout.toggle.y, GLYPH_INSET as i32);
    }

    #[test]
    fn right_drawer_mirrors_the_left() {
        let layout = arrange(DrawerSide::Right, BOUNDS, 150, false);

        assert_eq!(layout.pane, Rect::new(250, 0, 150, 200));
        assert_eq!(
            layout.divider,
            Some(Rect::new(242, 0, DIVIDER_THICKNESS, 200))
        );
        assert_eq!(layout.work, Rect::new(0, 0, 234, 200));
    }

    #[test]
    fn bottom_drawer_stacks_under_the_work_area() {
        let open = arrange(DrawerSide::Bottom, BOUNDS, 80, false);

        assert_eq!(open.pane, Rect::new(0, 120, 400, 80));
        assert_eq!(
            open.divider,
            Some(Rect::new(0, 112, 400, DIVIDER_THICKNESS))
        );
        assert_eq!(open.work, Rect::new(0, 0, 400, 104));

        let collapsed = arrange(DrawerSide::Bottom, BOUNDS, 80, true);

        assert_eq!(collapsed.pane, Rect::new(0, 176, 400, STRIP));
        assert_eq!(collapsed.toggle.x, GLYPH_INSET as i32);
    }

    #[test]
    fn glyphs_point_the_way_the_drawer_moves() {
        assert_eq!(DrawerSide::Left.glyph(false), '\u{2190}');
        assert_eq!(DrawerSide::Left.glyph(true), '\u{2192}');
        assert_eq!(DrawerSide::Right.glyph(false), '\u{2192}');
        assert_eq!(DrawerSide::Right.glyph(true), '\u{2190}');
        assert_eq!(DrawerSide::Bottom.glyph(false), '\u{2193}');
        assert_eq!(DrawerSide::Bottom.glyph(true), '\u{2191}');
    }

    #[test]
    fn side_names_are_read_in_any_case() {
        assert_eq!(DrawerSide::from_name("Left"), Some(DrawerSide::Left));
        assert_eq!(DrawerSide::from_name("RIGHT"), Some(DrawerSide::Right));
        assert_eq!(DrawerSide::from_name("bottom"), Some(DrawerSide::Bottom));
        assert_eq!(DrawerSide::from_name("top"), None);
    }

    #[test]
    fn width_is_kept_within_its_limits() {
        let drawer = Drawer::new(DrawerSide::Left, "Project", Box::new(Panel::new()))
            .size(400, 200)
            .min_width(80);

        assert_eq!(drawer.clamp_width(10), 80);
        assert_eq!(drawer.clamp_width(150), 150);
        // 400 - gutter - smallest work area.
        assert_eq!(drawer.clamp_width(1000), 400 - GUTTER - MIN_WORK_AREA);
    }
}
