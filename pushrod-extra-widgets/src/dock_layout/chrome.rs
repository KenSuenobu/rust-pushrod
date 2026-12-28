// Dock Layout: frames and drag marks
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

//! The parts a dock layout draws above everything else: the frame of a floating pane, and the
//! marks shown while a pane is dragged (the drop guides, the dithered preview, and the tab that
//! follows the pointer).  All are overlays, so they are not clipped to the layout.

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::event::EventMask;
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::widget::{Behavior, Widget, WidgetCore};

use super::plan::STRIP;
use super::{FONT_SIZE, INK, LEAD, PAGE_COLOR};

/// The space between a floating frame's edge and its pane, in pixels.
pub(super) const FRAME_INSET: u32 = 6;

/// The gray of a preview's dither.
const SHADE: Color = Color::RGB(150, 150, 150);

/// Returns where a floating frame's pane goes: under the title bar, inside the frame's well.
///
/// # Arguments
///
/// * `frame` - The frame's rectangle.
///
/// # Returns
///
/// The rectangle, or `None` when the frame is too small to show a pane.
pub(super) fn frame_body(frame: Rect) -> Option<Rect> {
    let side = 2 * (FRAME_INSET + 1);
    let top = STRIP + FRAME_INSET + 1;

    (frame.w > side && frame.h > top + FRAME_INSET + 1).then(|| {
        Rect::new(
            frame.x + (FRAME_INSET + 1) as i32,
            frame.y + top as i32,
            frame.w - side,
            frame.h - top - FRAME_INSET - 1,
        )
    })
}

/// The frame of a floating pane: a title bar over a bordered well that holds the pane.  It takes
/// no input of its own: presses on it bubble to the dock layout, which moves it.
#[derive(Debug)]
pub(super) struct FloatFrame {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The pane's title.
    title: String,
    /// Whether the pane is the one the keyboard acts on, which shows a dotted outline.
    current: bool,
    /// The title font.
    font: Font,
}

impl FloatFrame {
    /// Creates a hidden frame.
    ///
    /// # Arguments
    ///
    /// * `title` - The pane's title.
    ///
    /// # Returns
    ///
    /// The frame.
    pub(super) fn new(title: &str) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, 0));

        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION);

        let mut frame = Self {
            core,
            title: title.to_string(),
            current: false,
            font: Font::default().with_size(FONT_SIZE),
        };

        frame.set_color(PAGE_COLOR);
        frame.set_behavior(Behavior::OVERLAY | Behavior::HIDDEN);
        frame
    }

    /// Brings the frame up to date with its pane.
    ///
    /// # Arguments
    ///
    /// * `title` - The pane's title.
    /// * `current` - Whether the pane is the one the keyboard acts on.
    pub(super) fn update(&mut self, title: &str, current: bool) {
        if self.title != title || self.current != current {
            self.title = title.to_string();
            self.current = current;
            self.set_invalidated(true);
        }
    }
}

impl Widget for FloatFrame {
    /// Returns the shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the frame to a screen reader: a group named after its pane.
    ///
    /// # Returns
    ///
    /// The role and name.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_literal_name(&self.title)
    }

    /// Draws the white title bar, the gray frame, and the well's border.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the frame.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let bar = Rect::new(0, 0, bounds.w, STRIP.min(bounds.h));
        let text = TextStyle::new(self.font.clone(), INK, TextJustify::Leading);

        paint::fill(p, self.get_color());
        paint::border(p, bounds, INK, 1);
        p.fill_rect(bar, Color::WHITE);
        p.rect(bar, INK);
        paint::text(
            p,
            Rect::new(LEAD as i32, 0, bounds.w.saturating_sub(2 * LEAD), bar.h),
            &text,
            INK,
            &self.title,
            Truncate::End,
        );

        if self.current && bar.w > 6 && bar.h > 6 {
            let (w, h) = (bar.w - 6, bar.h - 6);

            p.dither_overlay(Rect::new(3, 3, w, 1), INK);
            p.dither_overlay(Rect::new(3, 2 + h as i32, w, 1), INK);
            p.dither_overlay(Rect::new(3, 3, 1, h), INK);
            p.dither_overlay(Rect::new(2 + w as i32, 3, 1, h), INK);
        }

        if let Some(body) = frame_body(Rect::new(0, 0, bounds.w, bounds.h)) {
            p.rect(
                Rect::new(body.x - 1, body.y - 1, body.w + 2, body.h + 2),
                INK,
            );
        }
    }

    /// The title bar is never inverted, so no focus outline is drawn for the frame itself.
    ///
    /// # Returns
    ///
    /// `None`.
    fn focus_rect(&self) -> Option<Rect> {
        None
    }
}

/// What a drag mark shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MarkKind {
    /// A drop guide: a white square.
    Guide,
    /// The preview of a drop: a dithered rectangle with a heavy border.
    Preview,
    /// The dragged pane's tab, which follows the pointer.
    Ghost,
}

/// One mark shown while a pane is dragged.  It takes no input.
#[derive(Debug)]
pub(super) struct Mark {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// What it shows.
    kind: MarkKind,
    /// The dragged pane's title, for the ghost.
    title: String,
    /// The title font.
    font: Font,
}

impl Mark {
    /// Creates a hidden mark.
    ///
    /// # Arguments
    ///
    /// * `kind` - What it shows.
    ///
    /// # Returns
    ///
    /// The mark.
    pub(super) fn new(kind: MarkKind) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, 0));

        core.set_event_mask(EventMask::NONE);

        let mut mark = Self {
            core,
            kind,
            title: String::new(),
            font: Font::default().with_size(FONT_SIZE),
        };

        mark.set_color(Color::WHITE);
        mark.set_behavior(Behavior::OVERLAY | Behavior::HIDDEN);
        mark
    }

    /// Sets the title a ghost shows.
    ///
    /// # Arguments
    ///
    /// * `title` - The dragged pane's title.
    pub(super) fn set_title(&mut self, title: &str) {
        if self.title != title {
            self.title = title.to_string();
            self.set_invalidated(true);
        }
    }
}

impl Widget for Mark {
    /// Returns the shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the mark: a white square, a dithered rectangle with a two-pixel border, or a tab.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the mark.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let all = Rect::new(0, 0, bounds.w, bounds.h);

        match self.kind {
            MarkKind::Guide => {
                paint::fill(p, Color::WHITE);
                paint::border(p, bounds, INK, 1);
            }
            MarkKind::Preview => {
                p.dither(all, Color::WHITE, SHADE);
                paint::border(p, bounds, INK, 2);
            }
            MarkKind::Ghost => {
                let text = TextStyle::new(self.font.clone(), INK, TextJustify::Leading);

                paint::fill(p, PAGE_COLOR);
                paint::border(p, bounds, INK, 1);
                paint::text(
                    p,
                    Rect::new(LEAD as i32, 0, bounds.w.saturating_sub(2 * LEAD), bounds.h),
                    &text,
                    INK,
                    &self.title,
                    Truncate::End,
                );
            }
        }
    }

    /// A mark never has the focus.
    ///
    /// # Returns
    ///
    /// `None`.
    fn focus_rect(&self) -> Option<Rect> {
        None
    }
}
