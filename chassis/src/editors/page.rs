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

//! # The page shared by the picture editors
//!
//! The [image](super::images) and [icon](super::icons) editors share one page shape: a row of
//! buttons at the top, a table of resources on the left, and a side pane on the right
//! ([`PageLayout`]).  The side pane holds a [`Preview`]: the picture at 1x and at 2x, and a line
//! of text under them.
//!
//! ```text
//!   [Add] [Replace] [Rename] [Delete]
//!   +----------------------+-------------------------+
//!   | Name       ID  Size  |  1x        2x           |
//!   | APP_LOGO    1  32x32 |  [##]      [####]       |
//!   |                      |  APP_LOGO  32 × 32      |
//!   +----------------------+-------------------------+
//! ```
//!
//! Everything is drawn flat (`DESIGN_PHILOSOPHY.md`): no bevels, gradients, or shadows.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::paint::TextJustify;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::image_widget::{FitMode, ImageWidget};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

use super::table;
use crate::app::FLOATING;

/// The page's background: white, as the Code page and the string table.
pub const PAGE_COLOR: Color = Color::WHITE;

/// The flat backdrop behind a previewed picture, so white and transparent pixels show.
pub const BACKDROP_COLOR: Color = Color::RGB(224, 224, 224);

/// The space around the page's contents and between its parts, in pixels.
pub const INSET: i32 = 8;

/// The height of the button row, in pixels.
pub const BAR_H: u32 = 26;

/// The width of each button, in pixels.
pub const BUTTON_W: u32 = 76;

/// The height of a table row, in pixels.
pub const ROW_H: u32 = 22;

/// The height of a table's header, in pixels.
pub const HEADER_H: u32 = 24;

/// The most rows a table keeps widgets for; the rest scroll into them.
pub const MAX_VISIBLE_ROWS: usize = 120;

/// The width of the side pane, in pixels: wide enough for the 1x and 2x boxes side by side.
pub const SIDE_W: u32 = BOX_1X + INSET as u32 + BOX_2X;

/// The largest picture the 1x box shows at its own size, in pixels; a larger one is scaled
/// down, and the 2x box shows it at twice that.
pub const BOX_1X: u32 = 96;

/// The 2x box's side, in pixels.
pub const BOX_2X: u32 = 2 * BOX_1X;

/// The height of a preview's labels, in pixels.
pub const LABEL_H: u32 = 18;

/// The height of a preview: labels, the 2x box, and the line under it.
pub const PREVIEW_H: u32 = LABEL_H + INSET as u32 + BOX_2X + INSET as u32 + LABEL_H;

/// The page's layout: `buttons` buttons in a row at the top, then the table on the left and the
/// side pane on the right, both filling the rest of the height.  Floating children (an edit
/// field, for example) keep the place they are given.
#[derive(Debug)]
pub struct PageLayout {
    /// How many of the first children are buttons.
    pub buttons: usize,
}

impl Layout for PageLayout {
    /// Measures the page: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The page's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places the buttons, the table, and the side pane.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children: the buttons, the table, and the side pane.
    /// * `bounds` - The page's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child that is not floating.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let top = bounds.y + INSET;
        let body_y = top + BAR_H as i32 + INSET;
        let body_h = (bounds.y + bounds.h as i32 - INSET - body_y).max(0) as u32;
        let side_x = bounds.x + bounds.w as i32 - INSET - SIDE_W as i32;
        let table_w = (side_x - INSET - (bounds.x + INSET)).max(0) as u32;

        children
            .iter()
            .filter(|child| child.params.stretch != FLOATING)
            .enumerate()
            .map(|(i, _)| {
                if i < self.buttons {
                    Rect::new(
                        bounds.x + INSET + i as i32 * (BUTTON_W as i32 + INSET),
                        top,
                        BUTTON_W,
                        BAR_H,
                    )
                } else if i == self.buttons {
                    Rect::new(bounds.x + INSET, body_y, table_w, body_h)
                } else {
                    Rect::new(side_x, body_y, SIDE_W, body_h)
                }
            })
            .collect()
    }
}

/// Adds a hidden page, with its layout, to the editor pane.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The editor pane.
/// * `buttons` - The buttons' labels, left to right.
///
/// # Returns
///
/// The page and its buttons' IDs, in order.
pub fn build_page<S: 'static>(
    engine: &mut Engine<S>,
    pane: WidgetId,
    buttons: &[&str],
) -> (WidgetId, Vec<WidgetId>) {
    let mut page = Panel::new().size(SIDE_W * 2, PREVIEW_H);

    page.set_color(PAGE_COLOR);
    page.set_hidden(true);
    page.set_layout(Box::new(PageLayout {
        buttons: buttons.len(),
    }));

    let root = engine.add_child_widget(pane, page);
    let ids = buttons
        .iter()
        .map(|label| engine.add_child_widget(root, Button::new(*label).size(BUTTON_W, BAR_H)))
        .collect();

    (root, ids)
}

/// Adds the side pane: a panel without a layout, whose children keep the places they are given.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `page` - The page.
///
/// # Returns
///
/// The side pane's ID.
pub fn build_side<S: 'static>(engine: &mut Engine<S>, page: WidgetId) -> WidgetId {
    let mut side = Panel::new().size(SIDE_W, PREVIEW_H);

    side.set_color(PAGE_COLOR);
    engine.add_child_widget(page, side)
}

/// Returns the sizes a picture is shown at in the 1x and 2x boxes: its own size and twice it,
/// both scaled down (keeping the aspect ratio) when the picture is larger than the 1x box.
///
/// # Arguments
///
/// * `image` - The picture's size in pixels.
///
/// # Returns
///
/// The 1x and 2x sizes; each side is at least one pixel.
pub fn preview_sizes(image: Size) -> (Size, Size) {
    let (w, h) = (u64::from(image.w.max(1)), u64::from(image.h.max(1)));
    let side = u64::from(BOX_1X);
    let (w1, h1) = if w <= side && h <= side {
        (w, h)
    } else if w >= h {
        (side, (h * side / w).max(1))
    } else {
        ((w * side / h).max(1), side)
    };
    let one = Size::new(w1 as u32, h1 as u32);

    (one, Size::new(one.w * 2, one.h * 2))
}

/// The IDs of one preview's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preview {
    /// The `1x` label.
    pub label_1x: WidgetId,
    /// The picture at its own size.
    pub image_1x: WidgetId,
    /// The `2x` label.
    pub label_2x: WidgetId,
    /// The picture at twice its size.
    pub image_2x: WidgetId,
    /// The line under the pictures: the name and size, or why there is no picture.
    pub caption: WidgetId,
}

/// Adds a preview to a side pane.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `side` - The side pane.
/// * `top` - Where the preview starts, from the top of the side pane, in pixels.
///
/// # Returns
///
/// The preview's widget IDs.
pub fn build_preview<S: 'static>(engine: &mut Engine<S>, side: WidgetId, top: i32) -> Preview {
    let image_top = top + LABEL_H as i32 + INSET;
    let right = BOX_1X as i32 + INSET;
    let label = |text: &str, x: i32| Text::new(text).size(BOX_1X, LABEL_H).at(x, top);
    let image = |x: i32| {
        let mut widget = ImageWidget::new("").fit(FitMode::Stretch).at(x, image_top);

        widget.set_color(BACKDROP_COLOR);
        widget.set_hidden(true);
        widget
    };
    let label_1x = engine.add_child_widget(side, label("1x", 0));
    let image_1x = engine.add_child_widget(side, image(0));
    let label_2x = engine.add_child_widget(side, label("2x", right));
    let image_2x = engine.add_child_widget(side, image(right));
    let caption = Text::new("")
        .size(SIDE_W, LABEL_H)
        .at(0, image_top + BOX_2X as i32 + INSET)
        .justify(TextJustify::Left);
    let caption = engine.add_child_widget(side, caption);

    Preview {
        label_1x,
        image_1x,
        label_2x,
        image_2x,
        caption,
    }
}

/// Shows a picture in a preview, or hides the pictures when there is none.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `preview` - The preview.
/// * `picture` - The picture's [`image_data`](pushrod::image_data) key and size; `None` for no
///   picture.
/// * `caption` - The line under the pictures.
pub fn show_preview(
    cache: &mut WidgetCache,
    preview: &Preview,
    picture: Option<(&str, Size)>,
    caption: &str,
) {
    let sizes = picture.map(|(_, image)| preview_sizes(image));

    for (id, pick) in [(preview.image_1x, 0), (preview.image_2x, 1)] {
        table::set_hidden(cache, id, picture.is_none());

        let (Some((key, _)), Some((one, two))) = (picture, sizes) else {
            continue;
        };
        let wanted = if pick == 0 { one } else { two };

        if let Some(image) = cache.get_as_mut::<ImageWidget>(id) {
            if image.path() != key {
                image.set_path(key);
            }

            if image.get_size() != wanted {
                image.set_size(wanted);
            }
        }
    }

    if let Some(text) = cache.get_as_mut::<Text>(preview.caption)
        && text.get_text() != caption
    {
        text.set_text(caption.to_string());
    }
}
