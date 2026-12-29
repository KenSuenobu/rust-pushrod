// Empty-state placeholder shared by ListView and TableView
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

//! The placeholder a `ListView` or `TableView` shows while its model has no rows: centered,
//! gray, wrapped text, or a widget the application supplies.  The view keeps it as a part named
//! `placeholder`, hidden while there are rows.

use crate::theme::theme;
use pushrod::cache::WidgetCache;
use pushrod::geometry::{point, size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Wrap};
use pushrod::widget::{Widget, WidgetCore, WidgetId};

/// The name of the placeholder part in a view's part list.
pub(crate) const PART: &str = "placeholder";

/// The space left around the text, in pixels.
const MARGIN: u32 = 8;

/// Centered, gray, wrapped text: the default placeholder.
#[derive(Debug)]
pub(crate) struct EmptyText {
    core: WidgetCore,
    text: String,
}

impl EmptyText {
    /// Creates a placeholder with no text.
    ///
    /// # Returns
    ///
    /// The new widget.
    pub(crate) fn new() -> Self {
        Self {
            core: WidgetCore::new(point(0, 0), size(100, 20)),
            text: String::new(),
        }
    }
}

impl Widget for EmptyText {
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

    /// Draws the text in gray, wrapped at the word and centered in the widget, on the
    /// view's own background (the widget fills nothing).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = pushrod::geometry::Rect::new(0, 0, self.get_size().w, self.get_size().h);
        let inner = pushrod::geometry::Rect::new(
            MARGIN as i32,
            0,
            bounds.w.saturating_sub(2 * MARGIN),
            bounds.h,
        );
        let style = TextStyle::new(
            theme().font.clone(),
            theme().placeholder,
            TextJustify::Center,
        );

        paint::fill(p, self.style().background.unwrap_or(theme().background));
        paint::paragraph(
            p,
            inner,
            &style,
            theme().placeholder,
            &self.text,
            Wrap::Word,
            None,
        );
    }
}

/// Shows or hides the placeholder part, and gives the default one its text.
///
/// # Arguments
///
/// * `cache` - The cache holding the view's parts.
/// * `id` - The placeholder part, if the view has one.
/// * `empty` - Whether the model has no rows.
/// * `text` - The placeholder text, if any.
pub(crate) fn sync(cache: &mut WidgetCache, id: Option<WidgetId>, empty: bool, text: Option<&str>) {
    let Some(id) = id else {
        return;
    };
    let text = text.unwrap_or("");

    if let Some(own) = cache.get_as_mut::<EmptyText>(id)
        && own.text != text
    {
        own.text = text.to_string();
        own.set_invalidated(true);
    }

    let default = cache.get_as::<EmptyText>(id).is_some();
    let show = empty && (!default || !text.is_empty());

    if let Some(widget) = cache.get_mut(id)
        && widget.is_hidden() == show
    {
        widget.set_hidden(!show);
    }
}
