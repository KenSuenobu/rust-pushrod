// Pointer shapes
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

//! # Pointer shapes
//!
//! The pointer's shape tells the user what will happen: text can be selected, a divider can be
//! dragged, a link can be followed, a drop will be refused.  Pushrod draws its own pointer set,
//! so the pointer looks the same on every system.
//!
//! * [`PointerShape`] names a shape.  A `Widget` picks one per region with
//!   [`Widget::pointer_shape`](crate::widget::Widget::pointer_shape), or one for the whole
//!   `Widget` with its `cursor` property ([`Widget::set_cursor`](crate::widget::Widget::set_cursor)).
//!   A `Widget` that has neither shows its parent's shape; the root shows [`PointerShape::Arrow`].
//!   Disabled `Widget`s always show the arrow.
//! * While a `Widget` holds the pointer (a button pressed on it and not yet released), the
//!   shape it had at the press stays, even outside the `Widget`.
//! * During a drag ([`dnd`](crate::dnd)) the pointer shows [`PointerShape::Copy`] or
//!   [`PointerShape::Move`] over a target that accepts the payload, and
//!   [`PointerShape::NoDrop`] everywhere else.
//! * [`Busy::Wait`] blocks input and shows [`PointerShape::Wait`]; [`Busy::Progress`] keeps
//!   input and shows [`PointerShape::Progress`].  Either applies to the whole window or to one
//!   `Widget` subtree; see [`WidgetCache::set_busy`](crate::cache::WidgetCache::set_busy).
//! * The pointer hides when text is typed into a text field, and comes back when the mouse
//!   moves.  [`Engine::set_hide_pointer_while_typing`](crate::engine::Engine::set_hide_pointer_while_typing)
//!   turns this off.
//! * [`PointerStyle::Pushrod`] (the default) draws each shape with [`artwork`]: black with a
//!   one-pixel white outline, at the display's scale factor.  [`PointerStyle::System`] asks the
//!   backend for the platform's closest cursor instead.
//! * [`PointerShape::Custom`] shows an image resource, with a hotspot registered with
//!   [`Engine::set_custom_pointer`](crate::engine::Engine::set_custom_pointer).
//!
//! Every change of shape emits
//! [`EngineEvent::PointerShapeChanged`](crate::event::EngineEvent::PointerShapeChanged).
//!
//! # Examples
//!
//! ```rust
//! use pushrod::pointer::{PointerShape, artwork};
//!
//! let arrow = artwork(PointerShape::Arrow, 1.0);
//!
//! assert_eq!((arrow.width, arrow.height), (24, 24));
//! assert_eq!(PointerShape::from_name("col_resize"), Some(PointerShape::ColumnResize));
//! assert_eq!(PointerShape::ColumnResize.name(), "col_resize");
//! ```

use crate::geometry::Point;
use crate::resource::ImageId;

/// The size of the pointer artwork at 1x, in logical pixels.  Every shape is drawn inside a
/// square this size.
pub const POINTER_SIZE: u32 = 24;

/// A pointer shape.
///
/// Every shape except [`PointerShape::Custom`] is drawn by Pushrod (see [`artwork`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum PointerShape {
    /// The normal arrow.
    #[default]
    Arrow,
    /// An I-beam: text can be selected or typed.
    Text,
    /// A pointing hand: a link can be followed.
    Link,
    /// An hourglass: busy, input is blocked.
    Wait,
    /// An arrow with an hourglass: busy, but input still works.
    Progress,
    /// A thin cross, for precise selection.
    Crosshair,
    /// Four arrows: the item can be moved.
    Move,
    /// Left and right arrows: resize horizontally.
    ResizeEW,
    /// Up and down arrows: resize vertically.
    ResizeNS,
    /// A diagonal arrow from upper left to lower right.
    ResizeNWSE,
    /// A diagonal arrow from upper right to lower left.
    ResizeNESW,
    /// Two bars with arrows left and right: resize a column, or move a vertical divider.
    ColumnResize,
    /// Two bars with arrows up and down: resize a row, or move a horizontal divider.
    RowResize,
    /// A circle with a slash: the action is not allowed.
    NotAllowed,
    /// An arrow with a circle and slash: the dragged item cannot be dropped here.
    NoDrop,
    /// An arrow with a plus in a box: dropping copies the dragged item.
    Copy,
    /// An open hand: the content can be grabbed.
    Grab,
    /// A closed hand: the content is being dragged.
    Grabbing,
    /// A magnifier with a plus.
    ZoomIn,
    /// A magnifier with a minus.
    ZoomOut,
    /// An arrow with a question mark.
    Help,
    /// A thick cross, for selecting cells.
    Cell,
    /// An image resource, with a hotspot registered with
    /// [`Engine::set_custom_pointer`](crate::engine::Engine::set_custom_pointer).
    Custom(ImageId),
}

impl PointerShape {
    /// Every shape Pushrod draws, in the order of the pointer set mockup.
    pub const ALL: [PointerShape; 22] = [
        PointerShape::Arrow,
        PointerShape::Text,
        PointerShape::Link,
        PointerShape::Wait,
        PointerShape::Progress,
        PointerShape::Crosshair,
        PointerShape::Move,
        PointerShape::ResizeEW,
        PointerShape::ResizeNS,
        PointerShape::ResizeNWSE,
        PointerShape::ResizeNESW,
        PointerShape::ColumnResize,
        PointerShape::RowResize,
        PointerShape::NotAllowed,
        PointerShape::NoDrop,
        PointerShape::Copy,
        PointerShape::Grab,
        PointerShape::Grabbing,
        PointerShape::ZoomIn,
        PointerShape::ZoomOut,
        PointerShape::Help,
        PointerShape::Cell,
    ];

    /// Returns the shape's name, as the `cursor` property stores it.
    ///
    /// The names follow CSS `cursor` values where one exists (`default` is `arrow` here).
    ///
    /// # Returns
    ///
    /// The name, such as `"text"` or `"col_resize"`.  A custom shape is `"custom"`; use
    /// [`PointerShape::to_property`] to keep its image ID.
    pub fn name(self) -> &'static str {
        match self {
            PointerShape::Arrow => "arrow",
            PointerShape::Text => "text",
            PointerShape::Link => "link",
            PointerShape::Wait => "wait",
            PointerShape::Progress => "progress",
            PointerShape::Crosshair => "crosshair",
            PointerShape::Move => "move",
            PointerShape::ResizeEW => "ew_resize",
            PointerShape::ResizeNS => "ns_resize",
            PointerShape::ResizeNWSE => "nwse_resize",
            PointerShape::ResizeNESW => "nesw_resize",
            PointerShape::ColumnResize => "col_resize",
            PointerShape::RowResize => "row_resize",
            PointerShape::NotAllowed => "not_allowed",
            PointerShape::NoDrop => "no_drop",
            PointerShape::Copy => "copy",
            PointerShape::Grab => "grab",
            PointerShape::Grabbing => "grabbing",
            PointerShape::ZoomIn => "zoom_in",
            PointerShape::ZoomOut => "zoom_out",
            PointerShape::Help => "help",
            PointerShape::Cell => "cell",
            PointerShape::Custom(_) => "custom",
        }
    }

    /// Finds a built-in shape by its [`name`](PointerShape::name).
    ///
    /// # Arguments
    ///
    /// * `name` - The name, such as `"text"`.
    ///
    /// # Returns
    ///
    /// The shape, or `None` if no built-in shape has that name.
    pub fn from_name(name: &str) -> Option<PointerShape> {
        PointerShape::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Returns the text the `cursor` property stores for the shape.
    ///
    /// # Returns
    ///
    /// The [`name`](PointerShape::name), or `"custom:<image id>"` for a custom shape.
    pub fn to_property(self) -> String {
        match self {
            PointerShape::Custom(id) => format!("custom:{}", id.get()),
            other => other.name().to_string(),
        }
    }

    /// Reads a shape from the text the `cursor` property stores.
    ///
    /// # Arguments
    ///
    /// * `text` - A [`name`](PointerShape::name), or `"custom:<image id>"`.
    ///
    /// # Returns
    ///
    /// The shape, or `None` if the text names none.
    pub fn from_property(text: &str) -> Option<PointerShape> {
        match text.strip_prefix("custom:") {
            Some(number) => number
                .parse()
                .ok()
                .map(|n| PointerShape::Custom(ImageId(n))),
            None => PointerShape::from_name(text),
        }
    }

    /// Returns the closest of the twelve system cursors every platform has, for
    /// [`PointerStyle::System`].
    ///
    /// # Returns
    ///
    /// The system cursor; a custom shape returns [`SystemPointer::Arrow`].
    pub fn closest_system(self) -> SystemPointer {
        match self {
            PointerShape::Text => SystemPointer::IBeam,
            PointerShape::Link | PointerShape::Grab | PointerShape::Grabbing => SystemPointer::Hand,
            PointerShape::Wait => SystemPointer::Wait,
            PointerShape::Progress => SystemPointer::WaitArrow,
            PointerShape::Crosshair | PointerShape::Cell => SystemPointer::Crosshair,
            PointerShape::Move => SystemPointer::SizeAll,
            PointerShape::ResizeEW | PointerShape::ColumnResize => SystemPointer::SizeWE,
            PointerShape::ResizeNS | PointerShape::RowResize => SystemPointer::SizeNS,
            PointerShape::ResizeNWSE => SystemPointer::SizeNWSE,
            PointerShape::ResizeNESW => SystemPointer::SizeNESW,
            PointerShape::NotAllowed | PointerShape::NoDrop => SystemPointer::No,
            PointerShape::Arrow
            | PointerShape::Copy
            | PointerShape::ZoomIn
            | PointerShape::ZoomOut
            | PointerShape::Help
            | PointerShape::Custom(_) => SystemPointer::Arrow,
        }
    }
}

impl std::fmt::Display for PointerShape {
    /// Writes the shape as the `cursor` property stores it.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_property())
    }
}

/// The system cursors every platform provides (`SDL2` has exactly these twelve).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SystemPointer {
    /// The arrow.
    Arrow,
    /// The I-beam.
    IBeam,
    /// The busy cursor.
    Wait,
    /// The crosshair.
    Crosshair,
    /// The arrow with a busy indicator.
    WaitArrow,
    /// The double arrow from upper left to lower right.
    SizeNWSE,
    /// The double arrow from upper right to lower left.
    SizeNESW,
    /// The horizontal double arrow.
    SizeWE,
    /// The vertical double arrow.
    SizeNS,
    /// The four-way arrow.
    SizeAll,
    /// The slashed circle.
    No,
    /// The pointing hand.
    Hand,
}

/// How pointer shapes are shown.  Set it with
/// [`Engine::set_pointer_style`](crate::engine::Engine::set_pointer_style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum PointerStyle {
    /// Pushrod draws every shape itself ([`artwork`]), so the pointer looks the same on every
    /// system.  The default.
    #[default]
    Pushrod,
    /// The backend shows the platform's closest cursor ([`PointerShape::closest_system`]), for
    /// applications that prefer native pointers.  Custom shapes still show their image.
    System,
}

/// Whether the application is busy.  Set it with [`Ui::set_busy`](crate::engine::Ui::set_busy).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Busy {
    /// Not busy: the pointer shows the shape of what is under it.
    #[default]
    Idle,
    /// Busy, and input is blocked: the pointer shows [`PointerShape::Wait`], and pointer and key
    /// input is dropped (a button already held can still be released).
    Wait,
    /// Busy, but input still works: the pointer shows [`PointerShape::Progress`].
    Progress,
}

/// An image registered for [`PointerShape::Custom`], with its hotspot.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::point;
/// use pushrod::pointer::CustomPointer;
/// use pushrod::resource::ImageId;
///
/// let pointer = CustomPointer::new(point(3, 3)).with_2x(ImageId(8));
///
/// assert_eq!(pointer.image_2x, Some(ImageId(8)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct CustomPointer {
    /// The point of the 1x image that is the pointer's position, in logical pixels.
    pub hotspot: Point,
    /// An image drawn at twice the size, used at scale factors of 1.5 and above; without one,
    /// the 1x image is scaled.
    pub image_2x: Option<ImageId>,
}

impl CustomPointer {
    /// Creates a custom pointer description with a hotspot and no 2x image.
    ///
    /// # Arguments
    ///
    /// * `hotspot` - The point of the 1x image that is the pointer's position.
    ///
    /// # Returns
    ///
    /// The description.
    pub fn new(hotspot: Point) -> Self {
        Self {
            hotspot,
            image_2x: None,
        }
    }

    /// Adds an image drawn at twice the size.
    ///
    /// # Arguments
    ///
    /// * `image` - The 2x image resource.
    ///
    /// # Returns
    ///
    /// The description with the 2x image set.
    pub fn with_2x(mut self, image: ImageId) -> Self {
        self.image_2x = Some(image);
        self
    }
}

/// A pointer image in physical pixels: tightly packed RGBA bytes and the hotspot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointerBitmap {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// The pixel that is the pointer's position.
    pub hotspot: Point,
    /// `width * height * 4` bytes, in R, G, B, A order, row by row.
    pub rgba: Vec<u8>,
}

impl PointerBitmap {
    /// Returns one pixel.
    ///
    /// # Arguments
    ///
    /// * `x` - The column.
    /// * `y` - The row.
    ///
    /// # Returns
    ///
    /// The pixel's `[r, g, b, a]`, or `None` outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }

        let at = ((y * self.width + x) * 4) as usize;

        self.rgba.get(at..at + 4).and_then(|p| p.try_into().ok())
    }
}

/// What the engine asks the backend to show as the pointer.  See
/// [`Backend::set_pointer`](crate::backend::Backend::set_pointer).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PointerRequest {
    /// Hide the pointer (while typing).
    Hidden,
    /// Show the platform's cursor ([`PointerStyle::System`]).
    System(SystemPointer),
    /// Show Pushrod's artwork, already drawn at the backend's pointer scale.
    Bitmap(PointerBitmap),
    /// Show an encoded image (a PNG resource) for a custom shape.
    Image {
        /// The encoded image.
        data: Vec<u8>,
        /// The pixel of the image that is the pointer's position.
        hotspot: Point,
        /// How much to scale the image before showing it (`2.0` doubles it).
        scale: f32,
    },
}

/// The ink of one drawing step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ink {
    Black,
    White,
}

/// One drawing step of a shape, in logical units of a [`POINTER_SIZE`] square.
#[derive(Debug, Clone)]
enum Prim {
    /// A filled polygon (even-odd rule).
    Poly(Vec<(f32, f32)>, Ink),
    /// A line with round ends: from, to, width.
    Line((f32, f32), (f32, f32), f32, Ink),
    /// A circle outline: center, radius, width.
    Ring((f32, f32), f32, f32, Ink),
    /// A filled circle: center, radius.
    Disc((f32, f32), f32, Ink),
}

impl Prim {
    /// Returns the step's ink.
    fn ink(&self) -> Ink {
        match self {
            Prim::Poly(_, ink)
            | Prim::Line(_, _, _, ink)
            | Prim::Ring(_, _, _, ink)
            | Prim::Disc(_, _, ink) => *ink,
        }
    }

    /// Returns whether the step covers a point.
    fn covers(&self, x: f32, y: f32) -> bool {
        match self {
            Prim::Poly(points, _) => inside_polygon(points, x, y),
            Prim::Line(a, b, width, _) => segment_distance(*a, *b, x, y) <= width / 2.0,
            Prim::Ring(c, r, width, _) => (distance(*c, x, y) - r).abs() <= width / 2.0,
            Prim::Disc(c, r, _) => distance(*c, x, y) <= *r,
        }
    }

    /// Returns the step turned around the center of the square.
    fn rotated(&self, degrees: f32) -> Prim {
        let turn = |p: (f32, f32)| rotate(p, degrees);

        match self {
            Prim::Poly(points, ink) => Prim::Poly(points.iter().map(|&p| turn(p)).collect(), *ink),
            Prim::Line(a, b, w, ink) => Prim::Line(turn(*a), turn(*b), *w, *ink),
            Prim::Ring(c, r, w, ink) => Prim::Ring(turn(*c), *r, *w, *ink),
            Prim::Disc(c, r, ink) => Prim::Disc(turn(*c), *r, *ink),
        }
    }
}

/// Turns a point around the center of the square.
fn rotate((x, y): (f32, f32), degrees: f32) -> (f32, f32) {
    let c = POINTER_SIZE as f32 / 2.0;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (dx, dy) = (x - c, y - c);

    (c + dx * cos - dy * sin, c + dx * sin + dy * cos)
}

/// Returns the distance between two points.
fn distance((cx, cy): (f32, f32), x: f32, y: f32) -> f32 {
    ((x - cx).powi(2) + (y - cy).powi(2)).sqrt()
}

/// Returns the distance from a point to a line segment.
fn segment_distance((ax, ay): (f32, f32), (bx, by): (f32, f32), x: f32, y: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 {
        0.0
    } else {
        (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0)
    };

    distance((ax + t * dx, ay + t * dy), x, y)
}

/// Returns whether a point is inside a polygon (even-odd rule).
fn inside_polygon(points: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = points.len().wrapping_sub(1);

    for i in 0..points.len() {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];

        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }

        j = i;
    }

    inside
}

/// A black polygon.
fn poly(points: &[(f32, f32)]) -> Prim {
    Prim::Poly(points.to_vec(), Ink::Black)
}

/// A black line.
fn line(a: (f32, f32), b: (f32, f32), width: f32) -> Prim {
    Prim::Line(a, b, width, Ink::Black)
}

/// A white line.
fn gap(a: (f32, f32), b: (f32, f32), width: f32) -> Prim {
    Prim::Line(a, b, width, Ink::White)
}

/// The full-size arrow, tip at (1, 1).
fn arrow() -> Vec<Prim> {
    vec![poly(&[
        (1.0, 1.0),
        (1.0, 18.0),
        (5.0, 14.0),
        (8.0, 21.0),
        (10.5, 20.0),
        (7.5, 13.0),
        (13.0, 13.0),
    ])]
}

/// The small arrow the badged shapes (progress, no-drop, copy, help) start with, tip at (1, 1).
fn small_arrow() -> Vec<Prim> {
    vec![poly(&[
        (1.0, 1.0),
        (1.0, 14.0),
        (4.0, 11.0),
        (6.5, 16.0),
        (8.5, 15.0),
        (6.0, 10.0),
        (10.0, 10.0),
    ])]
}

/// An hourglass between two rows, `left` to `right` wide.
fn hourglass(left: f32, right: f32, top: f32, bottom: f32) -> Vec<Prim> {
    let middle = (left + right) / 2.0;
    let waist = (top + bottom) / 2.0;

    vec![
        line((left, top), (right, top), 1.0),
        line((left, bottom), (right, bottom), 1.0),
        poly(&[(left + 1.0, top), (right - 1.0, top), (middle, waist)]),
        poly(&[(middle, waist), (left + 1.0, bottom), (right - 1.0, bottom)]),
    ]
}

/// The left-and-right double arrow, centered.
fn double_arrow() -> Vec<Prim> {
    vec![
        line((6.0, 12.0), (18.0, 12.0), 2.0),
        poly(&[(2.0, 12.0), (7.0, 7.0), (7.0, 17.0)]),
        poly(&[(22.0, 12.0), (17.0, 7.0), (17.0, 17.0)]),
    ]
}

/// The two bars with arrows left and right.
fn column_resize() -> Vec<Prim> {
    let bar = |x: f32| poly(&[(x, 3.0), (x + 2.0, 3.0), (x + 2.0, 21.0), (x, 21.0)]);

    vec![
        bar(9.0),
        bar(13.0),
        poly(&[(2.0, 12.0), (8.0, 6.0), (8.0, 18.0)]),
        poly(&[(22.0, 12.0), (16.0, 6.0), (16.0, 18.0)]),
    ]
}

/// A magnifier, with a plus when `plus`, else a minus.
fn magnifier(plus: bool) -> Vec<Prim> {
    let mut prims = vec![
        Prim::Ring((10.0, 10.0), 6.5, 2.0, Ink::Black),
        line((15.0, 15.0), (21.0, 21.0), 3.0),
        line((7.5, 10.0), (12.5, 10.0), 1.5),
    ];

    if plus {
        prims.push(line((10.0, 7.5), (10.0, 12.5), 1.5));
    }

    prims
}

/// The palm and thumb of both hands.
fn palm(top: f32) -> Vec<Prim> {
    vec![
        poly(&[
            (6.0, top),
            (18.0, top),
            (18.0, 17.0),
            (15.5, 21.0),
            (8.5, 21.0),
            (6.0, 17.0),
        ]),
        line((3.5, 12.5), (6.5, 16.0), 2.5),
    ]
}

/// Returns the drawing steps of a shape and its hotspot, in logical units.
fn steps(shape: PointerShape) -> (Vec<Prim>, (f32, f32)) {
    let center = (12.0, 12.0);

    match shape {
        PointerShape::Arrow | PointerShape::Custom(_) => (arrow(), (1.0, 1.0)),
        PointerShape::Text => (
            vec![
                line((11.5, 5.0), (11.5, 19.0), 1.0),
                line((8.5, 4.5), (14.5, 4.5), 1.0),
                line((8.5, 19.5), (14.5, 19.5), 1.0),
            ],
            (11.0, 12.0),
        ),
        PointerShape::Link => (
            vec![
                poly(&[
                    (8.0, 3.0),
                    (9.0, 2.0),
                    (10.0, 2.0),
                    (11.0, 3.0),
                    (11.0, 9.0),
                    (17.0, 10.0),
                    (18.0, 12.0),
                    (18.0, 18.0),
                    (16.0, 21.0),
                    (9.0, 21.0),
                    (8.0, 19.0),
                    (4.0, 14.0),
                    (4.0, 13.0),
                    (5.0, 12.0),
                    (6.0, 12.0),
                    (8.0, 14.0),
                ]),
                gap((13.5, 11.5), (13.5, 15.0), 1.0),
                gap((15.5, 12.0), (15.5, 15.0), 1.0),
            ],
            (9.0, 2.0),
        ),
        PointerShape::Wait => (hourglass(6.0, 18.0, 3.5, 20.5), center),
        PointerShape::Progress => {
            let mut prims = small_arrow();

            prims.extend(hourglass(12.0, 21.0, 11.5, 21.5));
            (prims, (1.0, 1.0))
        }
        PointerShape::Crosshair => (
            vec![
                line((11.5, 2.0), (11.5, 21.0), 1.0),
                line((2.0, 11.5), (21.0, 11.5), 1.0),
            ],
            (11.0, 11.0),
        ),
        PointerShape::Move => {
            let mut prims = double_arrow();

            prims.extend(double_arrow().iter().map(|p| p.rotated(90.0)));
            (prims, center)
        }
        PointerShape::ResizeEW => (double_arrow(), center),
        PointerShape::ResizeNS => (rotated(double_arrow(), 90.0), center),
        PointerShape::ResizeNWSE => (rotated(double_arrow(), 45.0), center),
        PointerShape::ResizeNESW => (rotated(double_arrow(), -45.0), center),
        PointerShape::ColumnResize => (column_resize(), center),
        PointerShape::RowResize => (rotated(column_resize(), 90.0), center),
        PointerShape::NotAllowed => (
            vec![
                Prim::Ring(center, 8.0, 2.5, Ink::Black),
                line((6.5, 17.5), (17.5, 6.5), 2.5),
            ],
            center,
        ),
        PointerShape::NoDrop => {
            let mut prims = small_arrow();

            prims.push(Prim::Ring((16.5, 16.5), 4.5, 2.0, Ink::Black));
            prims.push(line((13.5, 19.5), (19.5, 13.5), 2.0));
            (prims, (1.0, 1.0))
        }
        PointerShape::Copy => {
            let mut prims = small_arrow();

            prims.push(Prim::Poly(
                vec![(13.0, 13.0), (22.0, 13.0), (22.0, 22.0), (13.0, 22.0)],
                Ink::White,
            ));
            prims.push(line((13.5, 13.5), (21.5, 13.5), 1.0));
            prims.push(line((21.5, 13.5), (21.5, 21.5), 1.0));
            prims.push(line((21.5, 21.5), (13.5, 21.5), 1.0));
            prims.push(line((13.5, 21.5), (13.5, 13.5), 1.0));
            prims.push(line((17.5, 15.5), (17.5, 19.5), 1.0));
            prims.push(line((15.5, 17.5), (19.5, 17.5), 1.0));
            (prims, (1.0, 1.0))
        }
        PointerShape::Grab => {
            let mut prims = palm(11.0);

            for (x, top) in [(7.5, 6.0), (10.5, 4.0), (13.5, 4.0), (16.5, 6.0)] {
                prims.push(line((x, top), (x, 13.0), 2.0));
            }

            prims.push(gap((9.0, 7.0), (9.0, 13.0), 1.0));
            prims.push(gap((12.0, 6.0), (12.0, 13.0), 1.0));
            prims.push(gap((15.0, 7.0), (15.0, 13.0), 1.0));
            (prims, center)
        }
        PointerShape::Grabbing => {
            let mut prims = palm(10.0);

            prims.push(poly(&[(6.5, 8.0), (17.5, 8.0), (17.5, 11.0), (6.5, 11.0)]));
            prims.push(gap((9.0, 8.5), (9.0, 11.0), 1.0));
            prims.push(gap((12.0, 8.5), (12.0, 11.0), 1.0));
            prims.push(gap((15.0, 8.5), (15.0, 11.0), 1.0));
            (prims, center)
        }
        PointerShape::ZoomIn => (magnifier(true), (10.0, 10.0)),
        PointerShape::ZoomOut => (magnifier(false), (10.0, 10.0)),
        PointerShape::Help => {
            let mut prims = small_arrow();

            for (a, b) in [
                ((13.5, 13.0), (14.5, 11.0)),
                ((14.5, 11.0), (18.0, 11.0)),
                ((18.0, 11.0), (19.0, 12.5)),
                ((19.0, 12.5), (19.0, 14.0)),
                ((19.0, 14.0), (16.5, 16.0)),
                ((16.5, 16.0), (16.5, 18.0)),
            ] {
                prims.push(line(a, b, 1.5));
            }

            prims.push(Prim::Disc((16.5, 20.5), 1.2, Ink::Black));
            (prims, (1.0, 1.0))
        }
        PointerShape::Cell => (
            vec![
                poly(&[
                    (9.0, 3.0),
                    (15.0, 3.0),
                    (15.0, 9.0),
                    (21.0, 9.0),
                    (21.0, 15.0),
                    (15.0, 15.0),
                    (15.0, 21.0),
                    (9.0, 21.0),
                    (9.0, 15.0),
                    (3.0, 15.0),
                    (3.0, 9.0),
                    (9.0, 9.0),
                ]),
                Prim::Poly(
                    vec![
                        (10.5, 4.5),
                        (13.5, 4.5),
                        (13.5, 10.5),
                        (19.5, 10.5),
                        (19.5, 13.5),
                        (13.5, 13.5),
                        (13.5, 19.5),
                        (10.5, 19.5),
                        (10.5, 13.5),
                        (4.5, 13.5),
                        (4.5, 10.5),
                        (10.5, 10.5),
                    ],
                    Ink::White,
                ),
            ],
            center,
        ),
    }
}

/// Turns every step around the center of the square.
fn rotated(prims: Vec<Prim>, degrees: f32) -> Vec<Prim> {
    prims.iter().map(|p| p.rotated(degrees)).collect()
}

/// Draws one of Pushrod's pointer shapes at a scale factor.
///
/// Every shape is drawn in the flat style: black, with a one-pixel white outline so it shows on
/// any background, inside a [`POINTER_SIZE`] square of logical pixels.  The outline is one
/// physical pixel at every scale.  The same shape and scale always give the same pixels, on
/// every system.  A [`PointerShape::Custom`] shape has no artwork of its own and is drawn as the
/// arrow.
///
/// # Arguments
///
/// * `shape` - The shape.
/// * `scale` - Physical pixels per logical pixel (`1.0`, `2.0`, ...); an unusable value reads as
///   `1.0`.
///
/// # Returns
///
/// The image, `POINTER_SIZE * scale` pixels square (rounded up), with its hotspot.
pub fn artwork(shape: PointerShape, scale: f32) -> PointerBitmap {
    let scale = crate::geometry::sanitize_scale(scale);
    let side = (POINTER_SIZE as f32 * scale).ceil() as u32;
    let (prims, (hx, hy)) = steps(shape);
    let mut ink = vec![None; (side * side) as usize];

    for y in 0..side {
        for x in 0..side {
            let (lx, ly) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);

            for prim in &prims {
                if prim.covers(lx, ly) {
                    ink[(y * side + x) as usize] = Some(prim.ink());
                }
            }
        }
    }

    let black = |x: i64, y: i64| {
        x >= 0
            && y >= 0
            && x < i64::from(side)
            && y < i64::from(side)
            && ink[(y as u32 * side + x as u32) as usize] == Some(Ink::Black)
    };
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);

    for y in 0..side {
        for x in 0..side {
            let pixel = match ink[(y * side + x) as usize] {
                Some(Ink::Black) => [0, 0, 0, 255],
                Some(Ink::White) => [255, 255, 255, 255],
                None => {
                    let (x, y) = (i64::from(x), i64::from(y));
                    let touches = (-1..=1).any(|dy| (-1..=1).any(|dx| black(x + dx, y + dy)));

                    if touches {
                        [255, 255, 255, 255]
                    } else {
                        [0, 0, 0, 0]
                    }
                }
            };

            rgba.extend_from_slice(&pixel);
        }
    }

    PointerBitmap {
        width: side,
        height: side,
        hotspot: Point::new((hx * scale) as i32, (hy * scale) as i32),
        rgba,
    }
}

/// Draws a bitmap as text, one character per pixel: `#` black, `-` white, `.` transparent, `+`
/// anything else.  Used for golden tests and debugging.
///
/// # Arguments
///
/// * `bitmap` - The image.
///
/// # Returns
///
/// One line per row, each ending in a newline.
pub fn to_text(bitmap: &PointerBitmap) -> String {
    let mut out = String::with_capacity(((bitmap.width + 1) * bitmap.height) as usize);

    for y in 0..bitmap.height {
        for x in 0..bitmap.width {
            out.push(match bitmap.pixel(x, y) {
                Some([0, 0, 0, 255]) => '#',
                Some([255, 255, 255, 255]) => '-',
                Some([_, _, _, 0]) => '.',
                _ => '+',
            });
        }

        out.push('\n');
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_reads_back() {
        for shape in PointerShape::ALL {
            assert_eq!(PointerShape::from_name(shape.name()), Some(shape));
            assert_eq!(
                PointerShape::from_property(&shape.to_property()),
                Some(shape)
            );
        }

        let custom = PointerShape::Custom(ImageId(4));

        assert_eq!(custom.to_property(), "custom:4");
        assert_eq!(custom.to_string(), "custom:4");
        assert_eq!(PointerShape::from_property("custom:4"), Some(custom));
        assert_eq!(PointerShape::from_property("custom:x"), None);
        assert_eq!(PointerShape::from_property("nope"), None);
    }

    #[test]
    fn every_shape_is_drawn_black_with_a_white_outline() {
        for shape in PointerShape::ALL {
            for scale in [1.0, 2.0] {
                let art = artwork(shape, scale);
                let side = (POINTER_SIZE as f32 * scale) as u32;

                assert_eq!((art.width, art.height), (side, side), "{shape:?}");
                assert_eq!(art.rgba.len(), (side * side * 4) as usize);

                let text = to_text(&art);

                assert!(text.contains('#'), "{shape:?} has black");
                assert!(text.contains('-'), "{shape:?} has an outline");
                assert!(!text.contains('+'), "{shape:?} has only flat colors");
                assert!(art.hotspot.x >= 0 && (art.hotspot.x as u32) < side);
                assert!(art.hotspot.y >= 0 && (art.hotspot.y as u32) < side);

                // Every black pixel at the edge would lose its outline.
                for i in 0..side {
                    for (x, y) in [(i, 0), (i, side - 1), (0, i), (side - 1, i)] {
                        assert_ne!(art.pixel(x, y), Some([0, 0, 0, 255]), "{shape:?} {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn shapes_differ_and_drawing_is_repeatable() {
        let drawn: Vec<String> = PointerShape::ALL
            .iter()
            .map(|&s| to_text(&artwork(s, 1.0)))
            .collect();

        for (i, a) in drawn.iter().enumerate() {
            for b in &drawn[i + 1..] {
                assert_ne!(a, b);
            }
        }

        assert_eq!(
            artwork(PointerShape::Text, 2.0),
            artwork(PointerShape::Text, 2.0)
        );
    }

    #[test]
    fn the_hotspot_follows_the_scale() {
        assert_eq!(artwork(PointerShape::Arrow, 1.0).hotspot, Point::new(1, 1));
        assert_eq!(artwork(PointerShape::Arrow, 2.0).hotspot, Point::new(2, 2));
        assert_eq!(
            artwork(PointerShape::Crosshair, 2.0).hotspot,
            Point::new(22, 22)
        );
        assert_eq!(artwork(PointerShape::Arrow, 1.5).width, 36);
        assert_eq!(
            artwork(PointerShape::Custom(ImageId(1)), 1.0),
            artwork(PointerShape::Arrow, 1.0)
        );
        assert_eq!(artwork(PointerShape::Arrow, f32::NAN).width, 24);
    }

    #[test]
    fn system_fallbacks_cover_every_shape() {
        assert_eq!(PointerShape::Text.closest_system(), SystemPointer::IBeam);
        assert_eq!(
            PointerShape::ColumnResize.closest_system(),
            SystemPointer::SizeWE
        );
        assert_eq!(
            PointerShape::RowResize.closest_system(),
            SystemPointer::SizeNS
        );
        assert_eq!(PointerShape::NoDrop.closest_system(), SystemPointer::No);
        assert_eq!(
            PointerShape::Progress.closest_system(),
            SystemPointer::WaitArrow
        );
        assert_eq!(PointerShape::Link.closest_system(), SystemPointer::Hand);
        assert_eq!(
            PointerShape::Custom(ImageId(2)).closest_system(),
            SystemPointer::Arrow
        );
    }

    #[test]
    fn pixel_is_none_outside() {
        let art = artwork(PointerShape::Arrow, 1.0);

        assert_eq!(art.pixel(24, 0), None);
        assert_eq!(art.pixel(0, 0), Some([0, 0, 0, 0]));
        assert_eq!(art.pixel(2, 4), Some([0, 0, 0, 255]));
    }
}
