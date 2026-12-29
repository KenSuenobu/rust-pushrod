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

//! # Skin
//!
//! Pictures that replace what the standard widgets paint.  A [`Skin`] maps a part of a widget (a
//! button's face, a check box's box, a field's edit box, a progress bar's track and bar) and a
//! state (normal, focused, checked, pressed, disabled) to a [`NineSlice`] image, which is stretched to the
//! part's size with its corners kept.  A skin is part of the [`Theme`](crate::theme::Theme): set
//! its `skin` field and make the theme current **before** the widgets are built.  Like its
//! colors, a widget copies the skin from the theme when it is created, and keeps it.
//!
//! ```text
//!  part + state ──> image for that state? ──yes──> nine-slice image
//!                        │ no
//!                        v
//!                   image for Normal? ─────yes──> nine-slice image
//!                        │ no (or the image cannot be loaded)
//!                        v
//!                   classic painting
//! ```
//!
//! A skin never has to be complete: whatever it has no picture for, and any picture that cannot
//! be loaded, is painted the classic way.  The empty skin, which
//! [`Theme::classic`](crate::theme::Theme::classic) has, changes nothing.
//!
//! A skin replaces only the fill and the border of a part.  The widget still draws its text,
//! check mark, caret and focus outline on top, in the theme's colors, and does not invert them
//! while pressed: the pressed picture shows the press.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::paint::NineSlice;
//! use pushrod_widgets::skin::{SkinPart, SkinState};
//! use pushrod_widgets::theme::{self, Theme};
//!
//! let mut theme = Theme::classic();
//!
//! theme.skin.set(
//!     SkinPart::Button,
//!     SkinState::Normal,
//!     NineSlice::new("assets/skin/button.png", 4),
//! );
//! theme.skin.set(
//!     SkinPart::Button,
//!     SkinState::Pressed,
//!     NineSlice::new("assets/skin/button-pressed.png", 4),
//! );
//!
//! // A focused button has no picture of its own, so it uses the normal one.
//! assert_eq!(
//!     theme.skin.get(SkinPart::Button, SkinState::Focused).unwrap().image,
//!     "assets/skin/button.png"
//! );
//! // Nothing is set for check boxes: they are painted the classic way.
//! assert!(theme.skin.get(SkinPart::CheckBox, SkinState::Normal).is_none());
//!
//! theme::set_theme(theme);
//! # theme::set_theme(Theme::classic());
//! ```

use pushrod::geometry::Rect;
use pushrod::paint::{self, NineSlice, Painter};
use pushrod::widget::{VisualState, Widget};
use std::collections::HashMap;
use std::sync::Arc;

/// A part of a standard widget that a [`Skin`] can draw with a picture.
///
/// More parts may be added in later releases; a part a skin has no picture for is painted the
/// classic way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SkinPart {
    /// The face of a [`Button`](crate::button::Button), a
    /// [`GlyphButton`](crate::glyph_button::GlyphButton) (so also a scroll bar's arrows) and an
    /// [`ImageButton`](crate::image_button::ImageButton).
    Button,
    /// The square box of a [`CheckBox`](crate::check_box::CheckBox); the mark is drawn on top.
    CheckBox,
    /// The edit box of a [`TextField`](crate::text_field::TextField).
    TextField,
    /// The whole of a [`ProgressBar`](crate::progress_bar::ProgressBar), behind its bar.
    ProgressTrack,
    /// The filled part of a [`ProgressBar`](crate::progress_bar::ProgressBar), and its moving
    /// block while indeterminate.
    ProgressFill,
}

/// The state a [`Skin`] picture is for.  A widget in several states at once uses the first that
/// applies, in the order of [`SkinState::of`].
///
/// There is no hovered state: the core repaints a widget the pointer enters only when its style
/// for [`VisualState::HOVERED`] differs ([`Widget::set_style`]), so a picture for it would not
/// appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SkinState {
    /// None of the other states; also the picture used for a state that has none of its own.
    Normal,
    /// The widget has the keyboard focus.
    Focused,
    /// The widget is checked or selected.
    Checked,
    /// The mouse button is held down on the widget.
    Pressed,
    /// The widget is disabled.  The core still washes a disabled widget out on top.
    Disabled,
}

impl SkinState {
    /// Returns the skin state of a widget's visual state.  When several flags are set the first
    /// of these wins: disabled, pressed, checked, focused.
    ///
    /// # Arguments
    ///
    /// * `state` - The widget's visual state.
    ///
    /// # Returns
    ///
    /// The state whose picture the widget is drawn with.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use pushrod::widget::VisualState;
    /// use pushrod_widgets::skin::SkinState;
    ///
    /// assert_eq!(SkinState::of(VisualState::empty()), SkinState::Normal);
    /// assert_eq!(
    ///     SkinState::of(VisualState::FOCUSED | VisualState::PRESSED),
    ///     SkinState::Pressed
    /// );
    /// ```
    pub fn of(state: VisualState) -> Self {
        if state.contains(VisualState::DISABLED) {
            Self::Disabled
        } else if state.contains(VisualState::PRESSED) {
            Self::Pressed
        } else if state.contains(VisualState::CHECKED) {
            Self::Checked
        } else if state.contains(VisualState::FOCUSED) {
            Self::Focused
        } else {
            Self::Normal
        }
    }
}

/// The pictures the standard widgets are drawn with, by part and state.
///
/// An empty skin ([`Skin::new`], and the classic theme's) has no pictures: every widget is
/// painted the classic way.  See the [module documentation](self) for how a picture is chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Skin {
    /// The picture of each part in each state that has one.  Shared, so that every widget can
    /// keep the skin it was built under without copying the table.
    images: Arc<HashMap<(SkinPart, SkinState), NineSlice>>,
}

impl Skin {
    /// Creates an empty skin, which paints every widget the classic way.
    ///
    /// # Returns
    ///
    /// The new `Skin`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the picture of a part in a state, replacing the one it had.  The picture set for
    /// [`SkinState::Normal`] is also used for every state of the part that has none.
    ///
    /// # Arguments
    ///
    /// * `part` - The part of a widget the picture draws.
    /// * `state` - The state the picture is for.
    /// * `image` - The picture and its margins.
    pub fn set(&mut self, part: SkinPart, state: SkinState, image: NineSlice) {
        Arc::make_mut(&mut self.images).insert((part, state), image);
    }

    /// Returns the picture a part is drawn with in a state: the one set for that state, or
    /// else the one set for [`SkinState::Normal`].
    ///
    /// # Arguments
    ///
    /// * `part` - The part of a widget.
    /// * `state` - The state the part is in.
    ///
    /// # Returns
    ///
    /// The picture, or `None` when the part is painted the classic way.
    pub fn get(&self, part: SkinPart, state: SkinState) -> Option<&NineSlice> {
        self.images
            .get(&(part, state))
            .or_else(|| self.images.get(&(part, SkinState::Normal)))
    }

    /// Returns whether the skin has no pictures at all, as the classic theme's has.
    ///
    /// # Returns
    ///
    /// `true` if every widget is painted the classic way.
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }
}

/// Draws a part of a widget with the skin it was built under, if that has a picture for it.
///
/// The rectangle is erased first, so a picture with transparent corners shows what is behind
/// the widget.  Nothing is drawn, and the caller paints the classic way, when the skin has no
/// picture for the part, the picture cannot be loaded, the widget is drawn in high contrast, or
/// the widget has a background of its own for this state ([`Widget::set_style`]), which wins
/// over the theme.
///
/// # Arguments
///
/// * `p` - The painter, targeting the widget.
/// * `widget` - The widget being painted.
/// * `skin` - The skin the widget copied from the theme when it was built.
/// * `part` - The part to draw.
/// * `state` - The visual state to draw it in; usually `widget.state()`.
/// * `bounds` - The rectangle the part covers, in the widget's coordinates.
///
/// # Returns
///
/// `true` if the skin drew the part, so the caller must not fill or frame it.
pub(crate) fn paint_part(
    p: &mut dyn Painter,
    widget: &dyn Widget,
    skin: &Skin,
    part: SkinPart,
    state: VisualState,
    bounds: Rect,
) -> bool {
    if skin.is_empty() || widget.is_high_contrast() || widget.style().background.is_some() {
        return false;
    }

    let Some(image) = skin.get(part, SkinState::of(state)) else {
        return false;
    };

    // Look the picture up before erasing, so a missing one leaves the classic painting whole.
    if p.image_size(&image.image).is_err() {
        return false;
    }

    p.erase_rect(bounds);
    paint::nine_slice(p, image, bounds).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture named `name`, with a margin of 2.
    fn image(name: &str) -> NineSlice {
        NineSlice::new(name, 2)
    }

    /// An empty skin has no picture for anything.
    #[test]
    fn an_empty_skin_has_no_pictures() {
        let skin = Skin::new();

        assert!(skin.is_empty());
        assert!(skin.get(SkinPart::Button, SkinState::Normal).is_none());
        assert_eq!(skin, Skin::default());
    }

    /// A state without a picture uses the normal one; a part without any has none.
    #[test]
    fn a_state_without_a_picture_uses_the_normal_one() {
        let mut skin = Skin::new();

        skin.set(SkinPart::Button, SkinState::Normal, image("up.png"));
        skin.set(SkinPart::Button, SkinState::Pressed, image("down.png"));
        skin.set(SkinPart::CheckBox, SkinState::Checked, image("on.png"));

        assert!(!skin.is_empty());
        assert_eq!(
            skin.get(SkinPart::Button, SkinState::Pressed),
            Some(&image("down.png"))
        );
        assert_eq!(
            skin.get(SkinPart::Button, SkinState::Focused),
            Some(&image("up.png"))
        );
        assert_eq!(
            skin.get(SkinPart::CheckBox, SkinState::Checked),
            Some(&image("on.png"))
        );
        assert!(skin.get(SkinPart::CheckBox, SkinState::Normal).is_none());
        assert!(skin.get(SkinPart::TextField, SkinState::Normal).is_none());
    }

    /// Setting a picture again replaces it.
    #[test]
    fn setting_a_picture_again_replaces_it() {
        let mut skin = Skin::new();

        skin.set(SkinPart::Button, SkinState::Normal, image("old.png"));
        skin.set(SkinPart::Button, SkinState::Normal, image("new.png"));

        assert_eq!(
            skin.get(SkinPart::Button, SkinState::Normal),
            Some(&image("new.png"))
        );
    }

    /// The state with the highest priority wins: disabled, pressed, checked, focused.
    #[test]
    fn the_skin_state_follows_the_visual_state_in_priority_order() {
        assert_eq!(SkinState::of(VisualState::empty()), SkinState::Normal);
        assert_eq!(SkinState::of(VisualState::FOCUSED), SkinState::Focused);
        assert_eq!(
            SkinState::of(VisualState::FOCUSED | VisualState::HOVERED),
            SkinState::Focused
        );
        assert_eq!(
            SkinState::of(VisualState::FOCUSED | VisualState::CHECKED),
            SkinState::Checked
        );
        assert_eq!(
            SkinState::of(VisualState::CHECKED | VisualState::PRESSED),
            SkinState::Pressed
        );
        assert_eq!(
            SkinState::of(VisualState::PRESSED | VisualState::DISABLED),
            SkinState::Disabled
        );
        assert_eq!(
            SkinState::of(VisualState::HOVERED | VisualState::DRAG_OVER),
            SkinState::Normal
        );
    }
}
