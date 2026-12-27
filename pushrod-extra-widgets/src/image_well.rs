// Image Well Widget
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

//! # Image well
//!
//! A framed slot that shows a picture and takes a new one by drop, paste, or the file chooser.
//!
//! ```text
//!   ┌────────────┐      ┌────────────┐
//!   │            │      │ ┌──────┐   │
//!   │  No image  │      │ │ crop │   │
//!   │            │      │ └──────┘   │
//!   └────────────┘      └────────────┘
//! ```
//!
//! [`ImageWell`] draws its picture scaled to fit inside the frame, placed as an image widget with
//! [`FitMode::Fit`] places it.  With [`ImageWell::square_crop`], a square over the picture marks
//! the part the user wants; [`ImageWell::selection`] returns it in the picture's own pixels.  The
//! well never changes the picture: the application does the cropping.
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Drop a `PathBuf` or `Vec<PathBuf>` | takes the first image file; a dotted outline shows while the drag is over the well (for files from the operating system, on SDL3 only) |
//! | Double-click, Return, or Space | opens Pushrod's file chooser |
//! | Ctrl+V (Cmd+V) | takes the clipboard's picture (SDL3), or else the image file whose path is on the clipboard |
//! | Delete or Backspace | clears the well |
//! | Drag inside the crop square | moves it |
//! | Drag elsewhere on the picture | draws a new square |
//! | Arrow keys, with Shift for steps of 10 | move the crop square |
//!
//! An **image file** is one whose name ends in `.png`, `.jpg`, `.jpeg`, `.bmp`, `.gif`, `.tif`,
//! `.tiff`, or `.webp`.  Other dropped or pasted files are ignored.
//!
//! # Events
//!
//! When the user drops, pastes, chooses, or clears a picture, the well posts [`ImageChanged`],
//! whose callback is [`ImageWellCallbacks::on_image_change`].  Changing it from code, and moving
//! the crop square, emit nothing.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Empty
//!     Empty --> Shown: drop, paste, choose (ImageChanged)
//!     Shown --> Shown: drop, paste, choose (ImageChanged)
//!     Shown --> Empty: Delete (ImageChanged)
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::image_well::{ImageWell, ImageWellCallbacks};
//!
//! let mut engine: Engine<Option<String>> = Engine::new(size(320, 160), 30);
//! let well = engine.add_widget(ImageWell::new().square_crop(true));
//!
//! engine.on_image_change(well, |picture, ui, id| {
//!     *picture = ui
//!         .get::<ImageWell>(id)
//!         .and_then(|well| well.get_image())
//!         .map(str::to_string);
//! });
//! ```

use std::cell::Cell;
use std::path::{Path, PathBuf};

use pushrod::accessibility::{AccessActionKind, AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::dnd::DropTarget;
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::image_data;
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::text::EditCommand;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::file_chooser::{FileChooser, FileChooserMode};
use pushrod_widgets::image_widget::{FitMode, layout};

/// The size of a well made by [`ImageWell::new`]: the mockup's frame and the room around it.
const WELL_SIZE: Size = Size { w: 118, h: 118 };

/// The room around the frame, where the outline of a drag shows.
const OUTLINE_GAP: u32 = 4;

/// The room between the frame's outer edge and the picture: the border and a line of white.
const PICTURE_GAP: u32 = 2;

/// The size of the empty well's text.
const TEXT_SIZE: u16 = 12;

/// The color of the empty well's text.
const MID: Color = Color::RGBA(150, 150, 150, 255);

/// The text of an empty well.
const NO_IMAGE: &str = "No image";

/// The extensions of the files the well takes.
const EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp"];

/// The name of the part that takes drops.
const DROP_PART: &str = "drop";

/// The widget's own properties, in the order a form sets them.
pub(crate) const PROPERTY_NAMES: [&str; 2] = ["image", "square_crop"];

/// The events an image well emits, for the registry.
pub(crate) const IMAGE_WELL_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ImageChanged",
    "The user dropped, pasted, chose, or cleared the picture.",
    EventKind::Custom,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_image_change")];

/// Payload of the custom event posted when the user changes an image well's picture.  Receive it
/// with [`ImageWellCallbacks::on_image_change`], or with `Engine::on_custom::<ImageChanged, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageChanged {
    /// The image well.
    pub id: WidgetId,
}

/// Registers image well callbacks on an [`Engine`].
pub trait ImageWellCallbacks<S> {
    /// Registers a callback that runs each time the user drops, pastes, chooses, or clears the
    /// picture.  Read the new one with [`ImageWell::get_image`].
    ///
    /// # Arguments
    ///
    /// * `id` - The image well.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the well's ID.
    fn on_image_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;
}

impl<S: 'static> ImageWellCallbacks<S> for Engine<S> {
    /// See [`ImageWellCallbacks::on_image_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The image well.
    /// * `callback` - The callback.
    fn on_image_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<ImageChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id);
            }
        });
    }
}

/// What an image well has to do the next time it can reach the widget cache.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Request {
    /// Open the file chooser.
    Browse,
    /// Show another picture, or none, and announce it.
    Take(String),
}

/// What a press on the crop square or the picture drags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    /// Moves the square; the value is from its corner to the pointer, in picture pixels.
    Move(Point),
    /// Draws a new square from this corner, in picture pixels.
    Draw(Point),
}

/// The picture as last painted.
#[derive(Debug, Clone, Copy)]
struct Shown {
    /// The picture's size in its own pixels.
    image: Size,
    /// Where it was drawn, in the well's coordinates.
    area: Rect,
}

impl Shown {
    /// Returns the picture pixel under a point of the well, kept within the picture.
    fn pixel(&self, at: Point) -> Point {
        let scale = |offset: i32, image: u32, area: u32| {
            let pixel = i64::from(offset) * i64::from(image) / i64::from(area.max(1));

            pixel.clamp(0, i64::from(image)) as i32
        };

        point(
            scale(at.x - self.area.x, self.image.w, self.area.w),
            scale(at.y - self.area.y, self.image.h, self.area.h),
        )
    }

    /// Returns where a rectangle of picture pixels is in the well.
    fn on_screen(&self, pixels: Rect) -> Rect {
        let scale = |value: i64, area: u32, image: u32| value * i64::from(area) / i64::from(image);

        Rect::new(
            self.area.x + scale(pixels.x.into(), self.area.w, self.image.w) as i32,
            self.area.y + scale(pixels.y.into(), self.area.h, self.image.h) as i32,
            scale(pixels.w.into(), self.area.w, self.image.w) as u32,
            scale(pixels.h.into(), self.area.h, self.image.h) as u32,
        )
    }
}

/// The part that covers the well and takes drops: the core hands a composite the drops on its
/// parts, not those on the composite itself.  It draws nothing.
#[derive(Debug)]
struct DropArea(WidgetCore);

impl Widget for DropArea {
    /// Returns the part's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.0
    }

    /// Returns the part's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.0
    }

    /// Leaves the part clear, so the well shows through.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the part.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
    }
}

/// A framed slot for a picture.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::image_well::ImageWell;
///
/// let avatar = ImageWell::new().image("assets/avatar.png").square_crop(true);
/// ```
#[derive(Debug)]
pub struct ImageWell {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The part that takes drops.
    parts: PartList,
    /// The picture: a file path or an [`image_data`] key, empty for none.
    image: String,
    /// Whether the crop square shows.
    square_crop: bool,
    /// The crop square the user set, in picture pixels.
    selection: Option<Rect>,
    /// The picture as last painted.
    shown: Cell<Option<Shown>>,
    /// The drag in progress.
    drag: Option<Drag>,
    /// The open file chooser.
    chooser: Option<WidgetId>,
    /// What to do at the next sync.
    requests: Vec<Request>,
    /// Whether the part has been registered for drops.
    registered: bool,
    /// Whether a drag the well accepts is over it.
    drag_over: bool,
}

impl Default for ImageWell {
    /// The same as [`ImageWell::new`].
    ///
    /// # Returns
    ///
    /// The new well.
    fn default() -> Self {
        Self::new()
    }
}

impl ImageWell {
    /// Creates an empty well, 118 by 118 pixels at the upper left-hand corner of its parent, with
    /// no crop square.
    ///
    /// # Returns
    ///
    /// The new well.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), WELL_SIZE);

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::ENGINE,
        );

        let mut well = Self {
            core,
            parts: PartList::new(),
            image: String::new(),
            square_crop: false,
            selection: None,
            shown: Cell::new(None),
            drag: None,
            chooser: None,
            requests: Vec::new(),
            registered: false,
            drag_over: false,
        };
        let mut behavior = well.behavior();

        behavior.set(Behavior::FOCUSABLE, true);
        well.set_behavior(behavior);
        well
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
    /// The well, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, with the 4 pixels around the frame where a drag's outline shows.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The well, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the picture to start with.
    ///
    /// # Arguments
    ///
    /// * `image` - An image file's path, or an [`image_data`] key.
    ///
    /// # Returns
    ///
    /// The well, for chaining.
    #[must_use]
    pub fn image(mut self, image: impl Into<String>) -> Self {
        self.set_image(image);
        self
    }

    /// Says whether to show a square over the picture that the user drags to mark a crop.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to show it.
    ///
    /// # Returns
    ///
    /// The well, for chaining.
    #[must_use]
    pub fn square_crop(mut self, on: bool) -> Self {
        self.set_square_crop(on);
        self
    }

    /// Returns the picture.
    ///
    /// # Returns
    ///
    /// The file's path, or for a pasted picture a key that
    /// [`pushrod::image_data::get`] returns the bytes of; `None` while the well is empty.
    pub fn get_image(&self) -> Option<&str> {
        (!self.image.is_empty()).then_some(self.image.as_str())
    }

    /// Shows another picture, and puts the crop square back in the middle.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `image` - An image file's path or an [`image_data`] key; empty to clear the well.
    pub fn set_image(&mut self, image: impl Into<String>) {
        self.image = image.into();
        self.selection = None;
        self.drag = None;
        self.shown.set(None);
        // What the user did before this no longer counts.
        self.requests.retain(|request| *request == Request::Browse);
        self.set_invalidated(true);
    }

    /// Returns the part of the picture inside the crop square.
    ///
    /// # Returns
    ///
    /// The square in the picture's own pixels.  `None` without [`ImageWell::square_crop`], with
    /// no picture, or before the picture has first been drawn, when its size is not yet known.
    pub fn selection(&self) -> Option<Rect> {
        let shown = self.shown.get().filter(|_| self.square_crop)?;

        Some(self.square(shown.image))
    }

    /// Shows or hides the crop square.
    fn set_square_crop(&mut self, on: bool) {
        self.square_crop = on;
        self.drag = None;
        self.set_invalidated(true);
    }

    /// Returns the crop square of a picture: the one the user set, or two thirds of the shorter
    /// side, in the middle.
    fn square(&self, image: Size) -> Rect {
        self.selection.unwrap_or_else(|| {
            let side = (u64::from(image.w.min(image.h)) * 2 / 3).max(1) as u32;

            Rect::new(
                (image.w.saturating_sub(side) / 2) as i32,
                (image.h.saturating_sub(side) / 2) as i32,
                side,
                side,
            )
        })
    }

    /// Returns the frame.
    fn frame(&self) -> Rect {
        let bounds = self.get_size();

        inset(Rect::new(0, 0, bounds.w, bounds.h), OUTLINE_GAP)
    }

    /// Moves the crop square, keeping it on the picture.
    fn place_square(&mut self, image: Size, corner: Point, side: u32) {
        let limit = |value: i32, length: u32| {
            value.clamp(0, i32::try_from(length.saturating_sub(side)).unwrap_or(0))
        };
        let square = Rect::new(
            limit(corner.x, image.w),
            limit(corner.y, image.h),
            side,
            side,
        );

        if self.selection != Some(square) {
            self.selection = Some(square);
            self.set_invalidated(true);
        }
    }

    /// Records a request and asks for a sync.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Starts a drag of the crop square at a point of the well.
    fn press(&mut self, at: Point) {
        let Some(shown) = self.shown.get().filter(|_| self.square_crop) else {
            return;
        };

        if !shown.area.contains(at.x, at.y) {
            return;
        }

        let pixel = shown.pixel(at);
        let square = self.square(shown.image);

        self.drag = Some(if square.contains(pixel.x, pixel.y) {
            Drag::Move(point(pixel.x - square.x, pixel.y - square.y))
        } else {
            Drag::Draw(pixel)
        });
    }

    /// Carries the drag to a point of the well.
    fn drag_to(&mut self, at: Point) {
        let (Some(drag), Some(shown)) = (self.drag, self.shown.get()) else {
            return;
        };
        let pixel = shown.pixel(at);

        match drag {
            Drag::Move(grab) => {
                let side = self.square(shown.image).w;

                self.place_square(shown.image, point(pixel.x - grab.x, pixel.y - grab.y), side);
            }
            Drag::Draw(from) => {
                // The room between the first corner and the picture's edge, toward the pointer.
                let room = |from: i32, to: i32, length: u32| {
                    if to < from {
                        from as u32
                    } else {
                        length.saturating_sub(from as u32)
                    }
                };
                let side = (pixel.x - from.x)
                    .unsigned_abs()
                    .max((pixel.y - from.y).unsigned_abs())
                    .min(room(from.x, pixel.x, shown.image.w))
                    .min(room(from.y, pixel.y, shown.image.h));

                // A click that never moved keeps the square there was.
                if side > 0 {
                    let edge = |from: i32, to: i32| {
                        if to < from { from - side as i32 } else { from }
                    };

                    self.place_square(
                        shown.image,
                        point(edge(from.x, pixel.x), edge(from.y, pixel.y)),
                        side,
                    );
                }
            }
        }
    }

    /// Handles a key.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if ctx.key_bindings().command(key, modifiers) == Some(EditCommand::Paste) {
            ctx.request_image_paste();
            return Propagation::Stop;
        }

        if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
            return Propagation::Continue;
        }

        let step = if modifiers.contains(Modifiers::SHIFT) {
            10
        } else {
            1
        };
        let (dx, dy) = match key {
            Key::Delete | Key::Backspace => {
                self.push(Request::Take(String::new()));
                return Propagation::Stop;
            }
            Key::Return | Key::KpEnter | Key::Char(' ') => {
                self.push(Request::Browse);
                return Propagation::Stop;
            }
            Key::Left => (-step, 0),
            Key::Right => (step, 0),
            Key::Up => (0, -step),
            Key::Down => (0, step),
            _ => return Propagation::Continue,
        };
        let Some(shown) = self.shown.get().filter(|_| self.square_crop) else {
            return Propagation::Continue;
        };
        let square = self.square(shown.image);

        self.place_square(shown.image, point(square.x + dx, square.y + dy), square.w);
        Propagation::Stop
    }

    /// Opens a file chooser for an image, as a modal dialog.
    fn browse(&mut self, cache: &mut WidgetCache) {
        if self.chooser.is_some() || !self.is_enabled() {
            return;
        }

        let folder = Path::new(&self.image)
            .parent()
            .filter(|folder| folder.is_dir())
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let filter = EXTENSIONS.map(|extension| format!("*.{extension}"));
        let chooser = FileChooser::new(FileChooserMode::Open, folder).filter(filter.join(", "));
        let id = cache.add_child(ROOT_WIDGET_ID, Box::new(chooser));

        if cache.open_modal(id).is_ok() {
            self.chooser = Some(id);
        } else {
            // A new child of the root can always be opened; don't leave it behind if not.
            let _ = cache.remove(id);
        }
    }

    /// Shows a picture the user picked, and announces it if it is another one.
    fn take(&mut self, image: String, ctx: &mut EventCtx) {
        if image == self.image {
            return;
        }

        self.set_image(image);
        ctx.post(
            EventTarget::ApplicationOnly,
            ImageChanged { id: self.get_id() },
        );
    }

    /// Takes the closed chooser's answer and removes it.
    fn take_choice(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(chooser) = self.chooser.take() else {
            return;
        };
        let chosen = cache
            .get_as::<FileChooser>(chooser)
            .and_then(|chooser| chooser.result())
            .map(|path| path.to_string_lossy().into_owned());

        // The chooser may have been removed already.
        let _ = cache.remove(chooser);

        if let Some(image) = chosen {
            self.take(image, ctx);
        }
    }

    /// Paints the picture and, over it, the crop square.
    fn paint_picture(&self, p: &mut dyn Painter, picture: Rect, ink: Color) {
        let placed = p.image_size(&self.image).ok().and_then(|image| {
            let (_, fitted) = *layout(FitMode::Fit, image, size(picture.w, picture.h)).first()?;
            let area = Rect::new(
                picture.x + fitted.x,
                picture.y + fitted.y,
                fitted.w,
                fitted.h,
            );

            Some(Shown { image, area })
        });
        let drawn = placed.filter(|shown| p.image_part(&self.image, None, shown.area).is_ok());

        self.shown.set(drawn);

        let Some(shown) = drawn else {
            // A picture that can't be loaded is a crossed box, as in an image widget.
            let (right, bottom) = (
                picture.x + picture.w as i32 - 1,
                picture.y + picture.h as i32 - 1,
            );

            p.line(point(picture.x, picture.y), point(right, bottom), ink);
            p.line(point(picture.x, bottom), point(right, picture.y), ink);
            return;
        };

        if self.square_crop {
            let square = shown.on_screen(self.square(shown.image));

            for edge in edges(square, 2) {
                p.fill_rect(edge, ink);
            }
        }
    }
}

/// Returns a rectangle made smaller by `by` pixels on every side.
fn inset(rect: Rect, by: u32) -> Rect {
    Rect::new(
        rect.x + by as i32,
        rect.y + by as i32,
        rect.w.saturating_sub(2 * by),
        rect.h.saturating_sub(2 * by),
    )
}

/// Returns the four edges of a rectangle, `thick` pixels wide, inside it.
fn edges(rect: Rect, thick: u32) -> [Rect; 4] {
    let Rect { x, y, w, h } = rect;
    let (tall, wide) = (thick.min(h), thick.min(w));

    [
        Rect::new(x, y, w, tall),
        Rect::new(x, y + (h - tall) as i32, w, tall),
        Rect::new(x, y, wide, h),
        Rect::new(x + (w - wide) as i32, y, wide, h),
    ]
}

/// Returns whether a path is named as an image file and there is a file there.
fn is_image_file(path: &Path) -> bool {
    let named = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        });

    named && path.is_file()
}

/// Returns the image file that pasted text names: its first line, without the quotes some file
/// managers put around a path.
fn pasted_path(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let path = line.trim_matches(['"', '\'']);

    is_image_file(Path::new(path)).then(|| path.to_string())
}

impl Widget for ImageWell {
    /// Returns the widget's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the widget's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the widget's properties: the core properties, `image`, and `square_crop`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.extend([
            Property::text("image", self.image.clone()),
            Property::bool("square_crop", self.square_crop),
        ]);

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
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property, it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "image" => {
                let image = expect_text(name, value)?.to_string();

                track(self, |w| w.set_image(image))
            }
            "square_crop" => {
                let on = expect_bool(name, value)?;

                track(self, |w| w.set_square_crop(on))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// An image, whose value is the file's name or "No image", that can be clicked to choose.
    fn accessibility(&self) -> AccessInfo {
        let value = match self.get_image() {
            None => NO_IMAGE.to_string(),
            Some(image) if image.starts_with(image_data::KEY_PREFIX) => "Pasted image".to_string(),
            Some(image) => Path::new(image)
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        };

        AccessInfo::of(self, Role::Image)
            .with_value(value)
            .with_actions(AccessActions::FOCUS | AccessActions::CLICK)
    }

    /// Returns where the focus outline goes: around the frame.
    ///
    /// # Returns
    ///
    /// The frame.
    fn focus_rect(&self) -> Option<Rect> {
        Some(self.frame())
    }

    /// The well is never drawn inverted, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Draws the frame with the picture or "No image", the crop square, and the dotted outline of
    /// a drag.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let ink = style.border_color.unwrap_or(Color::BLACK);
        let frame = self.frame();
        let picture = inset(frame, PICTURE_GAP);

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, self.get_color());
        }

        p.fill_rect(frame, style.background.unwrap_or(Color::WHITE));

        for edge in edges(frame, 1) {
            p.fill_rect(edge, ink);
        }

        if self.image.is_empty() {
            let font = style.font.as_ref().map_or_else(
                || Font::default().with_size(TEXT_SIZE),
                |style| style.font.clone(),
            );
            let color = style.foreground.unwrap_or(MID);

            self.shown.set(None);
            paint::text(
                p,
                picture,
                &TextStyle::new(font, color, TextJustify::Center),
                color,
                NO_IMAGE,
                Truncate::End,
            );
        } else if picture.w > 0 && picture.h > 0 {
            self.paint_picture(p, picture, ink);
        }

        if self.drag_over {
            for edge in edges(Rect::new(0, 0, bounds.w, bounds.h), 1) {
                p.dither_overlay(edge, ink);
            }
        }
    }

    /// Takes pasted pictures, handles the mouse and keys, and notices a drag over the
    /// well and the chooser closing.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Asks to paste, and gives the well's window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a press on the well and the keys it handles.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::Engine(
                EngineEvent::DragMoved { target, .. } | EngineEvent::FilesHovered { target },
            ) => {
                let over = target.is_some() && *target == self.parts.get(DROP_PART);

                if over != self.drag_over {
                    self.drag_over = over;
                    self.set_invalidated(true);
                }
                return Propagation::Continue;
            }
            Event::Engine(EngineEvent::DragEnded { .. }) => {
                if self.drag_over {
                    self.drag_over = false;
                    self.set_invalidated(true);
                }
                return Propagation::Continue;
            }
            Event::Engine(EngineEvent::ModalClosed { root, .. }) if Some(*root) == self.chooser => {
                self.request_arrange_parts();
                return Propagation::Continue;
            }
            _ => {}
        }

        if !self.is_enabled() {
            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PasteImage { data, .. } => {
                let key = image_data::register(data.clone());

                self.push(Request::Take(key));
                Propagation::Stop
            }
            Event::PasteText { text, .. } => {
                if let Some(path) = pasted_path(text) {
                    self.push(Request::Take(path));
                }
                Propagation::Stop
            }
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                self.press(local(*position));
                Propagation::Stop
            }
            Event::PointerMoved { position, .. } => {
                self.drag_to(local(*position));
                Propagation::Continue
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                count,
                ..
            } => {
                self.drag = None;

                let at = local(*position);

                if *count == 2 && self.frame().contains(at.x, at.y) {
                    self.push(Request::Browse);
                }
                Propagation::Stop
            }
            Event::KeyPressed { key, modifiers, .. } if ctx.phase() == EventPhase::Target => {
                self.key(*key, *modifiers, ctx)
            }
            Event::Engine(EngineEvent::AccessActionPerformed {
                id,
                action: AccessActionKind::Click,
            }) if *id == self.get_id() => {
                self.push(Request::Browse);
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the widget as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the widget as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for ImageWell {
    /// Creates the part that takes drops.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the part.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add(DROP_PART, DropArea(WidgetCore::new(point(0, 0), WELL_SIZE)));
    }

    /// Returns the widget's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the widget's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Lays the drop part over the whole well.
    ///
    /// # Returns
    ///
    /// The part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();

        self.parts
            .get(DROP_PART)
            .map(|id| (id, Rect::new(0, 0, bounds.w, bounds.h)))
            .into_iter()
            .collect()
    }

    /// Takes the first image file dropped on the well.
    ///
    /// # Arguments
    ///
    /// * `_part` - The only part.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the picture is announced when the parts are synced.
    fn handle_part_event(&mut self, _part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        let Event::Dropped { payload, .. } = event else {
            return;
        };

        if !self.is_enabled() {
            return;
        }

        let paths = payload
            .get::<Vec<PathBuf>>()
            .map(Vec::as_slice)
            .or_else(|| payload.get::<PathBuf>().map(std::slice::from_ref));

        if let Some(path) = paths.into_iter().flatten().find(|path| is_image_file(path)) {
            self.push(Request::Take(path.to_string_lossy().into_owned()));
        }
    }

    /// Registers the drop part, and does what was asked since the last time.
    ///
    /// # Arguments
    ///
    /// * `cache` - The widget cache.
    /// * `ctx` - Posts [`ImageChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        if !self.registered
            && let Some(part) = self.parts.get(DROP_PART)
        {
            self.registered = true;

            let target = DropTarget::new()
                .accepts::<Vec<PathBuf>>()
                .accepts::<PathBuf>();

            cache.set_drop_target(part, target);
        }

        // Looked for here rather than taken from `ModalClosed`, which a disabled widget misses.
        if let Some(chooser) = self.chooser
            && !cache.open_modals().contains(&chooser)
        {
            self.take_choice(cache, ctx);
        }

        for request in std::mem::take(&mut self.requests) {
            match request {
                Request::Browse => self.browse(cache),
                Request::Take(image) => self.take(image, ctx),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_text_names_only_image_files_that_are_there() {
        let folder = std::env::temp_dir().join(format!("pushrod-well-{}", std::process::id()));
        let picture = folder.join("a b.PNG");

        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&picture, b"x").unwrap();
        std::fs::write(folder.join("notes.txt"), b"x").unwrap();

        let path = picture.to_string_lossy().into_owned();

        assert_eq!(pasted_path(&format!("\n \"{path}\"\n")), Some(path));
        assert_eq!(
            pasted_path(&folder.join("notes.txt").to_string_lossy()),
            None
        );
        assert_eq!(
            pasted_path(&folder.join("none.png").to_string_lossy()),
            None
        );
        assert_eq!(pasted_path("  "), None);

        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_new_square_is_two_thirds_of_the_shorter_side_in_the_middle() {
        assert_eq!(
            ImageWell::new().square(size(120, 90)),
            Rect::new(30, 15, 60, 60)
        );
        assert_eq!(ImageWell::new().square(size(1, 1)), Rect::new(0, 0, 1, 1));
    }

    #[test]
    fn picture_pixels_and_screen_points_convert_both_ways() {
        let shown = Shown {
            image: size(200, 100),
            area: Rect::new(10, 20, 100, 50),
        };

        assert_eq!(shown.pixel(point(60, 45)), point(100, 50));
        assert_eq!(shown.pixel(point(-5, 500)), point(0, 100));
        assert_eq!(
            shown.on_screen(Rect::new(100, 50, 40, 40)),
            Rect::new(60, 45, 20, 20)
        );
    }
}
