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

//! # Image lists
//!
//! An [`ImageList`] is a named, ordered set of icons at one logical size, each with a 1x image
//! and an optional 2x image for high-DPI displays, as the image list component of Visual Basic
//! and Delphi was.  A list comes from a resource file
//! ([`Resources::image_list`](super::Resources::image_list)) or is built in code (as the
//! `pushrod-icons` crate builds its icon set).
//!
//! [`ImageList::install`] makes a list's icons available by name to every widget that takes an
//! image path: [`icon`] turns a name into an **icon reference** (`icon("save")` is
//! `"icon:save"`), which buttons, menu items, toolbar actions and list rows accept wherever they
//! accept an image file.  When the widget paints, [`draw`] resolves the reference: it picks the
//! 1x or 2x image for the display, and draws a **monochrome** list's icon in the widget's text
//! color, so one icon suits light and dark themes, a selected row and the disabled look.
//!
//! ```
//! use pushrod::color::Color;
//! use pushrod::image::Image;
//! use pushrod::resource::image_list::{self, ImageList, icon};
//!
//! // A 1 by 1 white pixel stands in for a real icon.
//! let png = Image::new(1, 1, vec![255, 255, 255, 255]).unwrap().encode_png().unwrap();
//! let mut list = ImageList::new("doc-example", 1, true);
//!
//! list.push("doc-example-dot", png, None).unwrap();
//! list.install();
//!
//! assert_eq!(icon("doc-example-dot"), "icon:doc-example-dot");
//! assert_eq!(list.index_of("doc-example-dot"), Some(0));
//!
//! // Drawn in red text, the icon is a red copy of the white mask.
//! let red = image_list::resolve("icon:doc-example-dot", Color::RGB(255, 0, 0), 1.0).unwrap();
//! assert_eq!(red.size, 1);
//! assert_ne!(red.key, list.get(0).unwrap().image());
//! ```
//!
//! Installed icons live for the life of the process, like the images of
//! [`image_data`]; installing a list again, or another list with an icon of
//! the same name, replaces that name.  Installing a list is not an engine action, so it emits no
//! engine event.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::color::Color;
use crate::error::{Error, Result};
use crate::geometry::{Rect, Size};
use crate::image::Image;
use crate::image_data;
use crate::paint::Painter;

/// The prefix that marks an image path as an icon reference, such as `icon:save`.
pub const ICON_PREFIX: &str = "icon:";

/// One icon of an [`ImageList`]: its name and the [`image_data`] keys of its images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListIcon {
    name: String,
    image: String,
    image_2x: Option<String>,
}

impl ListIcon {
    /// Returns the icon's name.
    ///
    /// # Returns
    ///
    /// The name, such as `save`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the key of the 1x image, for a standard display.
    ///
    /// # Returns
    ///
    /// An [`image_data`] key; a painter given it draws the image.
    pub fn image(&self) -> &str {
        &self.image
    }

    /// Returns the key of the 2x image, for a high-DPI display.
    ///
    /// # Returns
    ///
    /// An [`image_data`] key, or `None` if the icon has only a 1x image.
    pub fn image_2x(&self) -> Option<&str> {
        self.image_2x.as_deref()
    }

    /// Returns the key of the image that suits a display.
    ///
    /// # Arguments
    ///
    /// * `scale` - Physical pixels per logical pixel ([`Painter::scale_factor`]).
    ///
    /// # Returns
    ///
    /// The 2x image's key above a scale of 1 when the icon has one, otherwise the 1x image's.
    pub fn image_for_scale(&self, scale: f32) -> &str {
        match &self.image_2x {
            Some(sharp) if scale > 1.0 => sharp,
            _ => &self.image,
        }
    }
}

/// A named, ordered set of icons at one logical size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageList {
    name: String,
    size: u32,
    monochrome: bool,
    icons: Vec<ListIcon>,
}

impl ImageList {
    /// Creates an empty image list.
    ///
    /// # Arguments
    ///
    /// * `name` - The list's name, such as `toolbar`.
    /// * `size` - The width and height of every icon, in logical pixels; `0` is taken as `1`.
    /// * `monochrome` - Whether the icons are masks drawn in the text color of the widget showing
    ///   them (their own colors are ignored, their transparency kept).
    ///
    /// # Returns
    ///
    /// The empty list.
    pub fn new(name: impl Into<String>, size: u32, monochrome: bool) -> Self {
        Self {
            name: name.into(),
            size: size.max(1),
            monochrome,
            icons: Vec::new(),
        }
    }

    /// Adds an icon from encoded image bytes (for example PNG files) at the end of the list.
    ///
    /// The bytes are stored in [`image_data`] for the life of the process.
    ///
    /// # Arguments
    ///
    /// * `name` - The icon's name, unique in the list, such as `save`.
    /// * `image` - The 1x image: the list's size in pixels.
    /// * `image_2x` - The 2x image: twice the list's size in pixels, if there is one.
    ///
    /// # Returns
    ///
    /// The icon's index in the list.
    ///
    /// # Errors
    ///
    /// [`Error::Image`] if the name is empty or already in the list.
    pub fn push(
        &mut self,
        name: &str,
        image: impl Into<Arc<[u8]>>,
        image_2x: Option<Vec<u8>>,
    ) -> Result<usize> {
        let image = image_data::register(image);
        let image_2x = image_2x.map(image_data::register);

        self.push_keys(name, image, image_2x)
    }

    /// Adds an icon whose images are already stored in [`image_data`], such as image resources.
    ///
    /// # Arguments
    ///
    /// * `name` - The icon's name, unique in the list.
    /// * `image` - The key of the 1x image.
    /// * `image_2x` - The key of the 2x image, if there is one.
    ///
    /// # Returns
    ///
    /// The icon's index in the list.
    ///
    /// # Errors
    ///
    /// [`Error::Image`] if the name is empty or already in the list.
    pub fn push_keys(
        &mut self,
        name: &str,
        image: String,
        image_2x: Option<String>,
    ) -> Result<usize> {
        if name.is_empty() || self.index_of(name).is_some() {
            return Err(Error::image(
                name,
                format!("image list \"{}\" already has this icon name", self.name),
            ));
        }

        self.icons.push(ListIcon {
            name: name.to_string(),
            image,
            image_2x,
        });
        Ok(self.icons.len() - 1)
    }

    /// Returns the list's name.
    ///
    /// # Returns
    ///
    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the logical width and height of every icon.
    ///
    /// # Returns
    ///
    /// The size in logical pixels.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// Returns whether the icons are drawn in the widget's text color.
    ///
    /// # Returns
    ///
    /// `true` for a monochrome list.
    pub fn is_monochrome(&self) -> bool {
        self.monochrome
    }

    /// Returns how many icons the list has.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn len(&self) -> usize {
        self.icons.len()
    }

    /// Returns whether the list has no icons.
    ///
    /// # Returns
    ///
    /// `true` when empty.
    pub fn is_empty(&self) -> bool {
        self.icons.is_empty()
    }

    /// Returns the icons in order.
    ///
    /// # Returns
    ///
    /// An iterator over the icons.
    pub fn iter(&self) -> std::slice::Iter<'_, ListIcon> {
        self.icons.iter()
    }

    /// Returns the icon at an index, as Visual Basic's `ListImages(index)` did.
    ///
    /// # Arguments
    ///
    /// * `index` - The position in the list, from 0.
    ///
    /// # Returns
    ///
    /// The icon, or `None` past the end.
    pub fn get(&self, index: usize) -> Option<&ListIcon> {
        self.icons.get(index)
    }

    /// Returns an icon by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The icon's name.
    ///
    /// # Returns
    ///
    /// The icon, or `None` if the list has no icon of that name.
    pub fn by_name(&self, name: &str) -> Option<&ListIcon> {
        self.icons.iter().find(|icon| icon.name == name)
    }

    /// Returns an icon's index.
    ///
    /// # Arguments
    ///
    /// * `name` - The icon's name.
    ///
    /// # Returns
    ///
    /// The index, or `None` if the list has no icon of that name.
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.icons.iter().position(|icon| icon.name == name)
    }

    /// Makes every icon of the list available by name to [`icon`] references, replacing any
    /// installed icon of the same name.
    pub fn install(&self) {
        let mut installed = lock(installed());

        for icon in &self.icons {
            installed.insert(
                icon.name.clone(),
                Installed {
                    size: self.size,
                    monochrome: self.monochrome,
                    icon: icon.clone(),
                },
            );
        }
    }
}

/// An icon made available to [`icon`] references by [`ImageList::install`].
#[derive(Debug, Clone)]
struct Installed {
    /// The logical size of its list.
    size: u32,
    /// Whether its list is monochrome.
    monochrome: bool,
    /// The icon.
    icon: ListIcon,
}

/// Returns the process-wide table of installed icons, by name.
///
/// # Returns
///
/// The table.
fn installed() -> &'static Mutex<HashMap<String, Installed>> {
    static INSTALLED: OnceLock<Mutex<HashMap<String, Installed>>> = OnceLock::new();

    INSTALLED.get_or_init(Mutex::default)
}

/// Tinted copies: an image key and an RGBA color map to the copy's key, or `None` when the image
/// could not be tinted.
type TintCache = HashMap<(String, [u8; 4]), Option<String>>;

/// Returns the process-wide cache of tinted copies: an image key and a color map to the key of
/// the copy, or `None` when the image could not be tinted.
///
/// # Returns
///
/// The cache.
fn tinted() -> &'static Mutex<TintCache> {
    static TINTED: OnceLock<Mutex<TintCache>> = OnceLock::new();

    TINTED.get_or_init(Mutex::default)
}

/// Locks a table, recovering it if a thread panicked while holding it: each entry is written
/// whole, so the table is never half updated.
///
/// # Arguments
///
/// * `table` - The table.
///
/// # Returns
///
/// The guard.
fn lock<T>(table: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    table
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Makes an icon reference: an image path naming an installed icon.
///
/// # Arguments
///
/// * `name` - The icon's name, such as `save`.
///
/// # Returns
///
/// The reference, such as `icon:save`; give it to any widget that takes an image path.
pub fn icon(name: &str) -> String {
    format!("{ICON_PREFIX}{name}")
}

/// Returns the icon name in an icon reference.
///
/// # Arguments
///
/// * `path` - An image path.
///
/// # Returns
///
/// The name, or `None` if the path is not an icon reference (a file or an [`image_data`] key).
pub fn icon_name(path: &str) -> Option<&str> {
    path.strip_prefix(ICON_PREFIX)
}

/// An icon reference resolved for one display and one text color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedIcon {
    /// The [`image_data`] key of the image to draw.
    pub key: String,
    /// The icon's logical width and height, in pixels.
    pub size: u32,
    /// Whether the icon is monochrome (already drawn in the requested color).
    pub monochrome: bool,
}

/// Resolves an icon reference to the image to draw.
///
/// # Arguments
///
/// * `path` - An image path; only an icon reference ([`icon`]) resolves.
/// * `color` - The text color; a monochrome icon is drawn in it.
/// * `scale` - Physical pixels per logical pixel; above 1 the 2x image is used when there is one.
///
/// # Returns
///
/// The image to draw, or `None` if `path` is not an icon reference or names no installed icon.
pub fn resolve(path: &str, color: Color, scale: f32) -> Option<ResolvedIcon> {
    let name = icon_name(path)?;
    let found = lock(installed()).get(name).cloned()?;
    let image = found.icon.image_for_scale(scale);
    let key = if found.monochrome {
        tint(image, color)?
    } else {
        image.to_string()
    };

    Some(ResolvedIcon {
        key,
        size: found.size,
        monochrome: found.monochrome,
    })
}

/// Returns the logical size an image path draws at: an icon reference's list size, or the
/// painter's size for an image file.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `path` - An image path or icon reference.
///
/// # Returns
///
/// The size.
///
/// # Errors
///
/// [`Error::Image`] if the path is an icon reference to no installed icon, or an image the
/// painter cannot load.
pub fn image_size(p: &mut dyn Painter, path: &str) -> Result<Size> {
    match icon_name(path) {
        Some(name) => lock(installed())
            .get(name)
            .map(|found| Size::new(found.size, found.size))
            .ok_or_else(|| Error::image(path, "no installed icon has this name")),
        None => p.image_size(path),
    }
}

/// Draws an image path or icon reference into a rectangle.
///
/// A monochrome icon is drawn in `color`; any other picture is drawn as it is, or with its colors
/// inverted when `inverted` is set (as a selected row or pressed button does to black line art).
///
/// # Arguments
///
/// * `p` - The painter.
/// * `path` - An image file, an [`image_data`] key, or an icon reference ([`icon`]).
/// * `bounds` - The rectangle to draw into.
/// * `color` - The widget's text color in its current state.
/// * `inverted` - Whether a picture that is not monochrome is drawn inverted.
///
/// # Returns
///
/// `Ok(())` once the picture is drawn.
///
/// # Errors
///
/// [`Error::Image`] if the path names no installed icon or an image that cannot be drawn.
pub fn draw(
    p: &mut dyn Painter,
    path: &str,
    bounds: Rect,
    color: Color,
    inverted: bool,
) -> Result<()> {
    let resolved;
    let (key, invert) = if icon_name(path).is_some() {
        resolved = resolve(path, color, p.scale_factor())
            .ok_or_else(|| Error::image(path, "no installed icon has this name"))?;
        (resolved.key.as_str(), inverted && !resolved.monochrome)
    } else {
        (path, inverted)
    };

    if invert {
        p.image_inverted(key, bounds)
    } else {
        p.image(key, bounds)
    }
}

/// Returns the key of a copy of an image drawn in one color, making it the first time: every
/// pixel takes the color, and its transparency is the image's times the color's.
///
/// # Arguments
///
/// * `key` - The [`image_data`] key of a PNG image.
/// * `color` - The color.
///
/// # Returns
///
/// The copy's key, or `None` if the image is not a PNG held in [`image_data`].
fn tint(key: &str, color: Color) -> Option<String> {
    let wanted = (key.to_string(), [color.r, color.g, color.b, color.a]);

    if let Some(done) = lock(tinted()).get(&wanted) {
        return done.clone();
    }

    let made = image_data::get(key)
        .and_then(|bytes| alpha_mask(&bytes))
        .and_then(|(width, height, alpha)| {
            let pixels = alpha
                .iter()
                .flat_map(|a| {
                    let a = (u16::from(*a) * u16::from(color.a) / 255) as u8;

                    [color.r, color.g, color.b, a]
                })
                .collect();

            Image::new(width, height, pixels)?.encode_png().ok()
        })
        .map(image_data::register);

    lock(tinted()).insert(wanted, made.clone());
    made
}

/// Decodes a PNG and returns its transparency: one alpha value per pixel, `255` for a pixel of
/// an image with no alpha channel.
///
/// # Arguments
///
/// * `bytes` - The PNG file's bytes.
///
/// # Returns
///
/// The width, height and alpha values, or `None` if the bytes are not a PNG that decodes.
fn alpha_mask(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));

    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);

    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    let channels = info.color_type.samples();
    let pixels = (info.width as usize).checked_mul(info.height as usize)?;
    let has_alpha = matches!(
        info.color_type,
        png::ColorType::Rgba | png::ColorType::GrayscaleAlpha
    );
    let alpha = buffer[..info.buffer_size()]
        .chunks_exact(channels)
        .take(pixels)
        .map(|pixel| if has_alpha { pixel[channels - 1] } else { 255 })
        .collect();

    Some((info.width, info.height, alpha))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::headless::{PaintCall, RecordingPainter};

    /// Encodes a white, fully opaque square PNG.
    fn white(side: u32) -> Vec<u8> {
        Image::new(side, side, vec![255; (side * side * 4) as usize])
            .unwrap()
            .encode_png()
            .unwrap()
    }

    /// Decodes a PNG held in `image_data` to RGBA pixels.
    fn pixels(key: &str) -> Vec<u8> {
        let bytes = image_data::get(key).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buffer).unwrap();

        buffer.truncate(info.buffer_size());
        buffer
    }

    #[test]
    fn references_round_trip() {
        assert_eq!(icon("save"), "icon:save");
        assert_eq!(icon_name("icon:save"), Some("save"));
        assert_eq!(icon_name("save.png"), None);
    }

    #[test]
    fn push_refuses_empty_and_repeated_names() {
        let mut list = ImageList::new("t-push", 16, true);

        assert_eq!(list.push("a", white(16), None).unwrap(), 0);
        assert_eq!(list.push("b", white(16), Some(white(32))).unwrap(), 1);
        assert!(list.push("a", white(16), None).is_err());
        assert!(list.push("", white(16), None).is_err());
        assert_eq!(list.len(), 2);
        assert_eq!(list.index_of("b"), Some(1));
        assert_eq!(list.get(1).unwrap().name(), "b");
        assert!(list.by_name("c").is_none());
        assert_eq!(
            list.iter().map(ListIcon::name).collect::<Vec<_>>(),
            ["a", "b"]
        );
    }

    #[test]
    fn a_zero_size_becomes_one() {
        assert_eq!(ImageList::new("t-zero", 0, false).size(), 1);
    }

    #[test]
    fn scale_picks_the_sharper_image_when_there_is_one() {
        let mut list = ImageList::new("t-scale", 16, false);

        list.push("t-scale-both", white(16), Some(white(32)))
            .unwrap();
        list.push("t-scale-one", white(16), None).unwrap();

        let both = list.by_name("t-scale-both").unwrap();
        let one = list.by_name("t-scale-one").unwrap();

        assert_eq!(both.image_for_scale(1.0), both.image());
        assert_eq!(Some(both.image_for_scale(2.0)), both.image_2x());
        assert_eq!(one.image_for_scale(2.0), one.image());
    }

    #[test]
    fn monochrome_icons_take_the_text_color() {
        let mut list = ImageList::new("t-mono", 2, true);

        list.push("t-mono-dot", white(2), None).unwrap();
        list.install();

        let dark = resolve("icon:t-mono-dot", Color::RGB(10, 20, 30), 1.0).unwrap();
        let light = resolve("icon:t-mono-dot", Color::RGB(250, 240, 230), 1.0).unwrap();
        let faded = resolve("icon:t-mono-dot", Color::RGBA(0, 0, 0, 128), 1.0).unwrap();

        assert_eq!(&pixels(&dark.key)[..4], &[10, 20, 30, 255]);
        assert_eq!(&pixels(&light.key)[..4], &[250, 240, 230, 255]);
        assert_eq!(&pixels(&faded.key)[..4], &[0, 0, 0, 128]);
        assert!(dark.monochrome);
        assert_eq!(dark.size, 2);
        // The same color gives the same copy.
        assert_eq!(
            resolve("icon:t-mono-dot", Color::RGB(10, 20, 30), 1.0).unwrap(),
            dark
        );
    }

    #[test]
    fn color_icons_keep_their_colors() {
        let mut list = ImageList::new("t-color", 2, false);

        list.push("t-color-dot", white(2), None).unwrap();
        list.install();

        let resolved = resolve("icon:t-color-dot", Color::RGB(1, 2, 3), 1.0).unwrap();

        assert_eq!(resolved.key, list.get(0).unwrap().image());
        assert!(!resolved.monochrome);
    }

    #[test]
    fn unknown_references_and_plain_paths_do_not_resolve() {
        assert!(resolve("icon:t-nothing-installed", Color::BLACK, 1.0).is_none());
        assert!(resolve("save.png", Color::BLACK, 1.0).is_none());
    }

    #[test]
    fn a_mask_that_is_not_a_png_does_not_resolve() {
        let mut list = ImageList::new("t-bad", 2, true);

        list.push("t-bad-bytes", vec![1, 2, 3], None).unwrap();
        list.install();

        assert!(resolve("icon:t-bad-bytes", Color::BLACK, 1.0).is_none());
    }

    #[test]
    fn draw_resolves_references_and_passes_paths_through() {
        let mut list = ImageList::new("t-draw", 4, true);

        list.push("t-draw-dot", white(4), Some(white(8))).unwrap();
        list.install();

        let mut p = RecordingPainter::default();
        let place = Rect::new(1, 2, 4, 4);

        draw(&mut p, "icon:t-draw-dot", place, Color::BLACK, true).unwrap();
        draw(&mut p, "plain.png", place, Color::BLACK, false).unwrap();
        assert!(draw(&mut p, "icon:t-draw-none", place, Color::BLACK, false).is_err());

        let expected = resolve("icon:t-draw-dot", Color::BLACK, 1.0).unwrap().key;

        // A monochrome icon is never inverted: its color already shows the state.
        assert_eq!(
            p.calls,
            vec![
                PaintCall::Image(expected, place),
                PaintCall::Image("plain.png".to_string(), place),
            ]
        );
        assert_eq!(
            image_size(&mut p, "icon:t-draw-dot").unwrap(),
            Size::new(4, 4)
        );
        assert!(image_size(&mut p, "icon:t-draw-none").is_err());
    }

    #[test]
    fn installing_again_replaces_a_name() {
        let mut first = ImageList::new("t-first", 8, false);
        let mut second = ImageList::new("t-second", 12, false);

        first.push("t-replace", white(8), None).unwrap();
        second.push("t-replace", white(12), None).unwrap();
        first.install();
        second.install();

        assert_eq!(
            resolve("icon:t-replace", Color::BLACK, 1.0).unwrap().size,
            12
        );
    }
}
