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

//! # Stack layout
//!
//! [`Stack`] puts its children in the same area and shows one of them at a time: the pages of a
//! wizard, a settings window, or anything else that switches what one space shows.  For pages
//! behind a strip of tabs, use the `TabView` widget of `pushrod-widgets`.
//!
//! Every child of the container is a page, numbered from `0` in the order it was added.  The first
//! one shows until [`WidgetCache::set_current`](crate::cache::WidgetCache::set_current) shows
//! another, and [`WidgetCache::current`](crate::cache::WidgetCache::current) says which shows.
//! The others are hidden, not removed, so their text, selection, and scroll position are still
//! there when they show again.  Each page fills the container, inside its
//! [`LayoutParams::margin`](super::LayoutParams::margin) and up to its maximum size.
//!
//! The stack decides which children are hidden: a page hidden or shown with
//! [`Widget::set_hidden`](crate::widget::Widget::set_hidden) is put back before the next frame.
//! Removing the layout leaves the pages as they are, hidden ones included.
//!
//! # Examples
//!
//! Two pages in the same space:
//!
//! ```rust
//! use pushrod::backend::headless::HeadlessBackend;
//! use pushrod::cache::WidgetCache;
//! use pushrod::geometry::size;
//! use pushrod::layout::Stack;
//! use pushrod::root_widget::RootWidget;
//!
//! let mut cache = WidgetCache::new();
//!
//! cache.add(Box::new(RootWidget::new(size(200, 100))));
//!
//! let first = cache.add_child(0, Box::new(RootWidget::new(size(80, 40))));
//! let second = cache.add_child(0, Box::new(RootWidget::new(size(120, 60))));
//!
//! cache.get_mut(0).unwrap().set_layout(Box::new(Stack::new()));
//! cache.draw_loop(&mut HeadlessBackend::new(size(200, 100)));
//!
//! assert!(cache.get(second).unwrap().is_hidden());
//! assert_eq!(cache.set_current(0, 1), Ok(true));
//! assert!(cache.get(first).unwrap().is_hidden());
//! assert_eq!(cache.current(0), Some(1));
//! ```

use super::{
    Align, Alignment, ChildInfo, Layout, LayoutParams, SizeHint, UNBOUNDED, place_in_slot,
};
use crate::geometry::{Rect, Size};
use crate::widget::WidgetId;
use std::cell::Cell;

/// Which pages a [`Stack`] makes room for, when it reports the size its container needs.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StackSize {
    /// The largest of all the pages, so switching pages never changes the size.
    #[default]
    Largest,
    /// The page that shows, so the size follows each switch.
    Current,
}

/// A layout that puts its children in the same area and shows one at a time.  Give it to a
/// container of its own with [`Widget::set_layout`](crate::widget::Widget::set_layout), and
/// switch pages with [`WidgetCache::set_current`](crate::cache::WidgetCache::set_current).  See
/// the [module documentation](self).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stack {
    /// Which pages the size hint covers.
    size_to: StackSize,
    /// The number of the page to show.
    current: Cell<usize>,
    /// The page that was last shown, so it stays shown when pages before it are removed.
    shown: Cell<Option<WidgetId>>,
}

impl Stack {
    /// Creates a stack that shows its first page and is as large as its largest one.
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn new() -> Self {
        Self::default()
    }

    /// Chooses which pages the stack makes room for.
    ///
    /// # Arguments
    ///
    /// * `size_to` - [`StackSize::Largest`] (the default) or [`StackSize::Current`].
    ///
    /// # Returns
    ///
    /// The layout.
    pub fn size_to(mut self, size_to: StackSize) -> Self {
        self.size_to = size_to;
        self
    }

    /// Works out which of the pages shows: the one shown before, wherever it is now, or, if it is
    /// gone or none was shown yet, the one at the current number, limited to the pages there are.
    ///
    /// # Arguments
    ///
    /// * `pages` - The pages, in order.
    ///
    /// # Returns
    ///
    /// The page's number, or `None` if there are no pages.
    pub(crate) fn index_in(&self, pages: &[WidgetId]) -> Option<usize> {
        let last = pages.len().checked_sub(1)?;

        pages
            .iter()
            .position(|&page| Some(page) == self.shown.get())
            .or(Some(self.current.get().min(last)))
    }

    /// Records the page that shows.
    ///
    /// # Arguments
    ///
    /// * `index` - The page's number.
    /// * `page` - The page's ID.
    pub(crate) fn record(&self, index: usize, page: WidgetId) {
        self.current.set(index);
        self.shown.set(Some(page));
    }

    /// Returns the page that was last shown.
    ///
    /// # Returns
    ///
    /// The page's ID, or `None` if none was shown yet.
    pub(crate) fn shown(&self) -> Option<WidgetId> {
        self.shown.get()
    }
}

impl Layout for Stack {
    /// Reports the size of the largest page, or of the one that shows, with its margin.
    ///
    /// # Arguments
    ///
    /// * `children` - The pages, hidden ones included.
    /// * `_available` - Unused: a stack's size does not depend on its container's.
    ///
    /// # Returns
    ///
    /// The container's hint; zero with no pages.
    fn measure(&self, children: &[ChildInfo], _available: Size) -> SizeHint {
        let ids: Vec<WidgetId> = children.iter().map(|child| child.id).collect();
        let pages = match self.size_to {
            StackSize::Largest => children,
            StackSize::Current => match self.index_in(&ids) {
                Some(index) => &children[index..=index],
                None => children,
            },
        };
        let (mut min, mut preferred) = (Size::new(0, 0), Size::new(0, 0));

        for page in pages {
            let margin = page.params.margin.total();

            min.w = min.w.max(page.hint.min.w.saturating_add(margin.w));
            min.h = min.h.max(page.hint.min.h.saturating_add(margin.h));
            preferred.w = preferred
                .w
                .max(page.hint.preferred.w.saturating_add(margin.w));
            preferred.h = preferred
                .h
                .max(page.hint.preferred.h.saturating_add(margin.h));
        }

        SizeHint::new(min, preferred, Size::new(UNBOUNDED, UNBOUNDED))
    }

    /// Gives every page the whole area, hidden ones too, so a page is already in place when it
    /// shows.
    ///
    /// # Arguments
    ///
    /// * `children` - The pages.
    /// * `bounds` - The container's area.
    ///
    /// # Returns
    ///
    /// One rectangle per page.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        children
            .iter()
            .map(|child| {
                let filling = ChildInfo {
                    params: LayoutParams {
                        alignment: Alignment::new(Align::Fill, Align::Fill),
                        ..child.params
                    },
                    ..*child
                };

                place_in_slot(bounds, &filling)
            })
            .collect()
    }

    /// Identifies this layout as a stack.
    ///
    /// # Returns
    ///
    /// The stack.
    fn as_stack(&self) -> Option<&Stack> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::size;
    use crate::layout::Margin;

    /// Builds a page with one preferred size.
    ///
    /// # Arguments
    ///
    /// * `id` - The page's ID.
    /// * `w` - The width.
    /// * `h` - The height.
    ///
    /// # Returns
    ///
    /// The child info.
    fn page(id: WidgetId, w: u32, h: u32) -> ChildInfo {
        ChildInfo {
            id,
            hint: SizeHint::fixed(size(w, h)),
            params: LayoutParams::default(),
        }
    }

    #[test]
    fn measures_the_largest_width_and_height_with_margins() {
        let mut wide = page(1, 100, 10);

        wide.params.margin = Margin::all(2);

        let hint = Stack::new().measure(&[wide, page(2, 20, 80)], size(0, 0));

        assert_eq!(hint.min, size(104, 80));
        assert_eq!(hint.preferred, size(104, 80));
        assert_eq!(hint.max, size(UNBOUNDED, UNBOUNDED));
    }

    #[test]
    fn measures_only_the_page_that_shows_when_asked() {
        let stack = Stack::new().size_to(StackSize::Current);
        let pages = [page(1, 100, 10), page(2, 20, 80)];

        assert_eq!(stack.measure(&pages, size(0, 0)).preferred, size(100, 10));

        stack.record(1, 2);

        assert_eq!(stack.measure(&pages, size(0, 0)).preferred, size(20, 80));
    }

    #[test]
    fn every_page_fills_the_area_up_to_its_maximum() {
        let mut capped = page(2, 10, 10);

        capped.hint = SizeHint::new(size(10, 10), size(10, 10), size(30, 30));

        let rects = Stack::new().arrange(&[page(1, 10, 10), capped], Rect::new(0, 0, 90, 50));

        assert_eq!(rects, [Rect::new(0, 0, 90, 50), Rect::new(0, 0, 30, 30)]);
    }

    #[test]
    fn follows_the_shown_page_and_stays_within_the_pages() {
        let stack = Stack::new();

        assert_eq!(stack.index_in(&[]), None);
        assert_eq!(stack.index_in(&[4, 5, 6]), Some(0));

        stack.record(2, 6);

        assert_eq!(stack.index_in(&[5, 6]), Some(1));
        assert_eq!(stack.index_in(&[4, 5]), Some(1));
        assert_eq!(stack.measure(&[], size(0, 0)).preferred, size(0, 0));
    }
}
