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

//! # Theme
//!
//! The colors and metrics the standard widgets draw with, in one place.  A [`Theme`] says which
//! color a control's face, its text, its border, a tooltip, a link, and so on are drawn in, how
//! wide a border is, and which font text uses when the application sets none.  Every widget in
//! this crate takes its default look from the current theme instead of a hard-coded value.
//!
//! [`Theme::classic`] is Pushrod's own look, and the default: white faces, black text and
//! one-pixel black borders.  It draws exactly what the widgets drew before themes existed.
//!
//! ```text
//!  set_theme(theme)  ──>  current theme (this thread)
//!                               │
//!          Widget::new ─────────┤  default colors, border width and font
//!          Widget::paint ───────┘  colors drawn without a widget color of their own
//! ```
//!
//! The theme belongs to this crate; the `pushrod` core stays neutral and knows nothing of it.  A
//! widget's own settings and [`Widget::set_style`](pushrod::widget::Widget::set_style) always win
//! over the theme.
//!
//! A theme can also carry a [`Skin`]: pictures that replace the fill and border of a button, a
//! check box, a field or a progress bar.  See the [`skin`](crate::skin) module.
//!
//! # When to set the theme
//!
//! Set it once, **before** the widgets are built: a widget copies its default colors and font from
//! the theme when it is created.  Widgets that already exist keep what they copied.  The theme is
//! kept per thread, on the thread that builds and paints the user interface.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::color::Color;
//! use pushrod_widgets::button::Button;
//! use pushrod_widgets::theme::{self, Theme};
//! use pushrod::widget::Widget;
//!
//! let mut sand = Theme::classic();
//!
//! sand.background = Color::RGB(250, 240, 220);
//! theme::set_theme(sand);
//!
//! // Built after the theme is set, so it takes the theme's face color.
//! let button = Button::new("OK");
//!
//! assert_eq!(button.get_color(), Color::RGB(250, 240, 220));
//!
//! theme::set_theme(Theme::classic());
//! ```

use crate::skin::Skin;
use pushrod::color::Color;
use pushrod::font::Font;
use std::cell::RefCell;
use std::rc::Rc;

/// The colors and metrics the standard widgets draw with.
///
/// Start from [`Theme::classic`] and change the fields you need, then make it current with
/// [`set_theme`].  New fields may be added in later releases, each with its classic value, so a
/// `Theme` is always built from `Theme::classic()` (or `Theme::default()`), never field by field.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Theme {
    /// The face of controls and the inside of fields, lists, menus and bars.  Classic: white.
    pub background: Color,

    /// The text of labels, controls and fields.  Classic: black.
    pub text: Color,

    /// Borders, outlines and the ink of marks such as a check or a radio dot.  Classic: black.
    pub border: Color,

    /// Text that stands in for a value: a field's placeholder, an empty list's message.
    /// Classic: gray (128, 128, 128).
    pub placeholder: Color,

    /// Text that is less important than the main text: an alert's message, a field's clear and
    /// reveal glyphs.  Classic: dark gray (96, 96, 96).
    pub secondary_text: Color,

    /// The text of a field's error message and of a validation summary.  Classic:
    /// [`Color::ERROR`].
    pub error: Color,

    /// The background of dialogs and grouped areas: alerts, the file chooser, an expander.
    /// Classic: light gray (236, 236, 236).
    pub surface: Color,

    /// The background of a tab view's page and of its selected tab.  Classic: light gray
    /// (235, 235, 235).
    pub page: Color,

    /// Quiet lines and handles: a split view's divider, a scroll bar's thumb, an unselected tab,
    /// an expander's border.  Classic: gray (200, 200, 200).
    pub divider: Color,

    /// The thin line between groups of tools on a toolbar or of items in a menu.  Classic: gray
    /// (150, 150, 150).
    pub separator: Color,

    /// The lines between a table's cells.  Classic: gray (210, 210, 210).
    pub grid: Color,

    /// The background of a tooltip.  Classic: pale yellow (255, 255, 225).
    pub tooltip: Color,

    /// The background of a message bar.  Classic: pale amber (255, 244, 200).
    pub notice: Color,

    /// A link that has not been visited.  Classic: blue (30, 80, 170).
    pub link: Color,

    /// A link that has been visited.  Classic: purple (110, 60, 150).
    pub visited_link: Color,

    /// The width of a control's border, in pixels, where its style sets none.  Classic: `1`.
    pub border_width: u8,

    /// The font text is drawn in, where the application sets none.  Classic: [`Font::default`],
    /// the registry's default family at its default size.
    pub font: Font,

    /// The pictures that replace what widgets paint: a button's face, a field's box, and so on,
    /// each stretched as a nine-slice image.  Classic: empty, so every widget is painted the
    /// classic way.  Like the colors, a widget copies the skin when it is created.
    pub skin: Skin,
}

impl Theme {
    /// Returns Pushrod's own look: white faces, black text, one-pixel black borders, and the
    /// light grays, pale yellow and blues the widgets have always used.  Widgets drawn with it
    /// look exactly as they did before themes existed.
    ///
    /// # Returns
    ///
    /// The classic `Theme`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::color::Color;
    /// use pushrod_widgets::theme::Theme;
    ///
    /// assert_eq!(Theme::classic().background, Color::WHITE);
    /// assert_eq!(Theme::classic().border_width, 1);
    /// ```
    pub fn classic() -> Self {
        Self {
            background: Color::WHITE,
            text: Color::BLACK,
            border: Color::BLACK,
            placeholder: Color::GRAY,
            secondary_text: Color::RGB(96, 96, 96),
            error: Color::ERROR,
            surface: Color::RGB(236, 236, 236),
            page: Color::RGB(235, 235, 235),
            divider: Color::RGB(200, 200, 200),
            separator: Color::RGB(150, 150, 150),
            grid: Color::RGB(210, 210, 210),
            tooltip: Color::RGB(255, 255, 225),
            notice: Color::RGB(255, 244, 200),
            link: Color::RGB(30, 80, 170),
            visited_link: Color::RGB(110, 60, 150),
            border_width: 1,
            font: Font::default(),
            skin: Skin::new(),
        }
    }
}

impl Default for Theme {
    /// Returns the classic theme; the same as [`Theme::classic`].
    ///
    /// # Returns
    ///
    /// The classic `Theme`.
    fn default() -> Self {
        Self::classic()
    }
}

thread_local! {
    /// The theme the widgets built and painted on this thread use; see [`theme`].
    static CURRENT: RefCell<Rc<Theme>> = RefCell::new(Rc::new(Theme::classic()));
}

/// Makes a theme the current one, for the widgets built and painted on this thread from now on.
///
/// Call it before building the user interface: widgets that already exist keep the colors and
/// font they copied when they were created.
///
/// # Arguments
///
/// * `theme` - The theme to use; [`Theme::classic`] goes back to Pushrod's own look.
pub fn set_theme(theme: Theme) {
    CURRENT.with(|current| *current.borrow_mut() = Rc::new(theme));
}

/// Returns the current theme: the one last given to [`set_theme`] on this thread, or
/// [`Theme::classic`] if none was.  A widget reads it when it is created and while it paints.
///
/// # Returns
///
/// A shared handle to the current `Theme`.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::theme::{self, Theme};
///
/// assert_eq!(*theme::theme(), Theme::classic());
/// ```
pub fn theme() -> Rc<Theme> {
    CURRENT.with(|current| Rc::clone(&current.borrow()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The classic theme keeps the values the widgets drew with before themes existed.
    #[test]
    fn classic_keeps_the_original_values() {
        let classic = Theme::classic();

        assert_eq!(classic.background, Color::WHITE);
        assert_eq!(classic.text, Color::BLACK);
        assert_eq!(classic.border, Color::BLACK);
        assert_eq!(classic.placeholder, Color::GRAY);
        assert_eq!(classic.error, Color::ERROR);
        assert_eq!(classic.surface, crate::alert::ALERT_COLOR);
        assert_eq!(classic.surface, crate::file_chooser::CHOOSER_COLOR);
        assert_eq!(classic.surface, crate::expander::BACKGROUND);
        assert_eq!(classic.secondary_text, crate::alert::MESSAGE_COLOR);
        assert_eq!(classic.divider, crate::split_view::DIVIDER_COLOR);
        assert_eq!(classic.divider, crate::scroll_bar::THUMB_COLOR);
        assert_eq!(classic.notice, crate::message_bar::BAR_COLOR);
        assert_eq!(classic.link, crate::link_label::LINK_COLOR);
        assert_eq!(classic.visited_link, crate::link_label::VISITED_COLOR);
        assert_eq!(classic.border_width, 1);
        assert_eq!(classic.font, Font::default());
        assert!(classic.skin.is_empty());
        assert_eq!(Theme::default(), classic);
    }

    /// With no theme set, the current theme is the classic one.
    #[test]
    fn current_theme_starts_classic() {
        assert_eq!(*theme(), Theme::classic());
    }

    /// `set_theme` replaces the current theme, and setting the classic one goes back.
    #[test]
    fn set_theme_replaces_the_current_theme() {
        let mut dark = Theme::classic();

        dark.background = Color::BLACK;
        dark.text = Color::WHITE;
        set_theme(dark.clone());

        assert_eq!(*theme(), dark);

        set_theme(Theme::classic());

        assert_eq!(*theme(), Theme::classic());
    }
}
