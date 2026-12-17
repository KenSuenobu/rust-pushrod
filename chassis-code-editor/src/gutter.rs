//! The gutter: the column of line numbers at the editor's left edge.
//!
//! The [`Gutter`] is one part of the [`CodeEditor`](crate::CodeEditor), with a texture of its
//! own. It draws the numbers of the visible lines on a light gray background, the current line's
//! number in black and the others in gray, with a gray line between it and the text. It is
//! repainted only when the first visible line, the current line, the line height, or the number
//! of lines changes, so typing on a line repaints the line and not the gutter.

use crate::style::{
    GUTTER_COLOR, NUMBER_COLOR, NUMBER_FONT_SIZE, SEPARATOR_COLOR, TOP_PADDING, digits,
};
use pushrod::cache::CacheHint;
use pushrod::color::Color;
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle};
use pushrod::widget::{Widget, WidgetCore};

/// The narrowest the gutter gets, in pixels.
pub const MIN_GUTTER_WIDTH: u32 = 34;

/// The width given to each digit of the largest line number, in pixels.
pub const DIGIT_WIDTH: u32 = 7;

/// The space the gutter keeps around its numbers, in pixels: left of the widest number and
/// between the numbers and the separator.
pub const GUTTER_PADDING: u32 = 14;

/// The space between the right end of a line number and the separator, in pixels.
pub const NUMBER_RIGHT_GAP: i32 = 6;

/// Returns how wide the gutter is for a document of `line_count` lines: room for the largest
/// line number's digits and the padding, and never less than [`MIN_GUTTER_WIDTH`]. The width
/// only changes when the number of digits does, so the text does not shift while scrolling.
///
/// # Arguments
///
/// * `line_count` - The number of lines in the document.
///
/// # Returns
///
/// The width in pixels, separator included.
///
/// # Examples
///
/// ```
/// use chassis_code_editor::gutter::gutter_width;
///
/// assert_eq!(gutter_width(10), 34);
/// assert_eq!(gutter_width(5_000), 42);
/// ```
pub fn gutter_width(line_count: usize) -> u32 {
    (digits(line_count.max(1)) as u32 * DIGIT_WIDTH + GUTTER_PADDING).max(MIN_GUTTER_WIDTH)
}

/// The column of line numbers at the editor's left edge.
///
/// The editor creates it as its `"gutter"` part and keeps it up to date; an application reads
/// what it shows, or restyles it, through [`CodeEditor::gutter`](crate::CodeEditor::gutter).
#[derive(Debug)]
pub struct Gutter {
    core: WidgetCore,
    /// The first visible line, from zero.
    first: usize,
    /// How many line numbers are shown.
    count: usize,
    /// The line whose number is black, from zero.
    current: Option<usize>,
    /// The height of each line, in pixels.
    line_height: u32,
    font: Font,
}

impl Gutter {
    /// Creates an empty gutter.
    ///
    /// # Returns
    ///
    /// The gutter, showing no numbers until the editor binds it.
    pub(crate) fn new() -> Self {
        let mut gutter = Self {
            core: WidgetCore::new(point(0, 0), size(MIN_GUTTER_WIDTH, 1)),
            first: 0,
            count: 0,
            current: None,
            line_height: crate::style::DEFAULT_LINE_HEIGHT,
            font: Font::new(
                crate::style::MONOSPACE_FAMILY,
                NUMBER_FONT_SIZE,
                pushrod::color::FontStyle::NORMAL,
            ),
        };

        gutter.set_cache_hint(CacheHint::Own);
        gutter
    }

    /// Shows the numbers of a run of lines, repainting only if something it shows changed.
    ///
    /// # Arguments
    ///
    /// * `first` - The first visible line, from zero.
    /// * `count` - How many lines are visible.
    /// * `current` - The current line, from zero, or `None` for no black number.
    /// * `line_height` - The height of each line, in pixels.
    /// * `font` - The font of the numbers.
    pub(crate) fn bind(
        &mut self,
        first: usize,
        count: usize,
        current: Option<usize>,
        line_height: u32,
        font: Font,
    ) {
        let changed = self.first != first
            || self.count != count
            || self.current != current
            || self.line_height != line_height
            || self.font != font;

        self.first = first;
        self.count = count;
        self.current = current;
        self.line_height = line_height;
        self.font = font;

        if changed {
            self.set_invalidated(true);
        }
    }

    /// Returns the first line whose number is shown.
    ///
    /// # Returns
    ///
    /// The line, from zero.
    pub fn first_line(&self) -> usize {
        self.first
    }

    /// Returns how many line numbers are shown.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn line_count(&self) -> usize {
        self.count
    }

    /// Returns the line whose number is drawn in black.
    ///
    /// # Returns
    ///
    /// The line, from zero, or `None`.
    pub fn current_line(&self) -> Option<usize> {
        self.current
    }
}

impl Widget for Gutter {
    /// Returns the gutter's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the gutter's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the gray background, each visible line's number right-aligned (shown from one,
    /// the current line's in black), and the separator along the right edge. A style set with
    /// `set_style` replaces the background color.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the gutter.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let background = self.style().background.unwrap_or(GUTTER_COLOR);

        paint::fill(p, background);

        let style = TextStyle::new(self.font.clone(), Color::BLACK, TextJustify::Left);
        let right = bounds.w as i32 - NUMBER_RIGHT_GAP;

        for slot in 0..self.count {
            let line = self.first + slot;
            let number = (line + 1).to_string();
            let width = p.text_width(&style, &number).max(1);
            let y = (TOP_PADDING + slot as u32 * self.line_height) as i32;
            let color = if self.current == Some(line) {
                Color::BLACK
            } else {
                NUMBER_COLOR
            };

            p.text(
                Rect::new(right - width as i32, y, width, self.line_height),
                &style,
                color,
                &number,
            );
        }

        let x = bounds.w as i32 - 1;

        p.line(point(x, 0), point(x, bounds.h as i32 - 1), SEPARATOR_COLOR);
    }
}
