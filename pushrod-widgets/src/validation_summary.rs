// ValidationSummary Widget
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

//! # ValidationSummary
//!
//! A box that lists every error of a validated form (see `pushrod::form::validation`): a title
//! in the error color, such as "Fix these before saving:", then one bulleted line per invalid
//! field, with a one-pixel border in the error color.
//!
//! * **When it shows:** it is hidden while it has nothing to list.  The engine gives it the
//!   form's errors once the form has been submitted (its default button pressed), and keeps them
//!   up to date from then on; when the last error is fixed it hides again.
//! * **Size:** its height follows the list (20 pixels for the title and 18 for each line), and it
//!   asks its layout to make room.
//! * **Clicking a line** moves the keyboard focus to that line's field.
//! * **Accessibility:** a group named by its title, whose description lists the errors.
//!
//! It is optional: a form without one still marks each field and keeps its dialog open.  Put it
//! inside the form's root so it receives the errors.

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::{DEFAULT_SIZE, Font};
use pushrod::form::validation::ValidationError;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_color, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetCore};

/// The title shown above the errors unless another is set.
pub const DEFAULT_TITLE: &str = "Fix these before saving:";

/// The height of the title line, in pixels.
const TITLE_HEIGHT: u32 = 20;

/// The height of each error line, in pixels.
const ROW_HEIGHT: u32 = 18;

/// The space between the border and the title, in pixels.
const INSET: i32 = 8;

/// How far the error lines are indented from the title, in pixels.
const INDENT: i32 = 8;

/// The bullet before each error.
const BULLET: &str = "\u{2022} ";

/// A list of a form's errors.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::widget::Widget;
/// use pushrod_widgets::validation_summary::ValidationSummary;
///
/// let summary = ValidationSummary::new().at(10, 10).width(300);
///
/// assert!(summary.is_hidden());
/// assert!(summary.errors().is_empty());
/// ```
#[derive(Debug)]
pub struct ValidationSummary {
    core: WidgetCore,
    style: TextStyle,
    title: String,
    error_color: Color,
    errors: Vec<ValidationError>,
}

impl Widget for ValidationSummary {
    /// Returns the summary's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the summary's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("title", self.title.clone()));
        list.push(Property::color("error_color", self.error_color));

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
            "title" => {
                let t = expect_text(name, value)?.to_string();

                track(self, |w| w.set_title(t))
            }
            "error_color" => {
                let c = expect_color(name, value)?;

                track(self, |w| w.set_error_color(c))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the summary to a screen reader: a group named by its title, whose description
    /// lists the errors.
    ///
    /// # Returns
    ///
    /// The accessibility information.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Group).with_name(&self.title);

        info.description = self
            .errors
            .iter()
            .map(|e| e.summary.as_str())
            .collect::<Vec<_>>()
            .join(". ");
        info
    }

    /// Draws the white box, its border and title in the error color, and one bulleted line per
    /// error.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the summary.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let font = style.font.as_ref().unwrap_or(&self.style);
        let text_color = style.foreground.unwrap_or(self.style.font_color);
        let width = bounds.w.saturating_sub(2 * INSET as u32);

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::text(
            p,
            Rect::new(INSET, 0, width, TITLE_HEIGHT),
            font,
            self.error_color,
            &self.title,
            Truncate::End,
        );

        for (n, error) in self.errors.iter().enumerate() {
            let y = (TITLE_HEIGHT + n as u32 * ROW_HEIGHT) as i32;

            paint::text(
                p,
                Rect::new(
                    INSET + INDENT,
                    y,
                    width.saturating_sub(INDENT as u32),
                    ROW_HEIGHT,
                ),
                font,
                text_color,
                &format!("{BULLET}{}", error.summary),
                Truncate::End,
            );
        }

        paint::border(p, bounds, style.border_color.unwrap_or(self.error_color), 1);
    }

    /// Focuses the field of the line clicked.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the summary.
    /// * `ctx` - The context, which takes the focus request.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a click on a line, [`Propagation::Continue`] otherwise.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::PointerPressed {
            button: MouseButton::Left,
            position,
            ..
        } = event
            && let Some(error) = self.error_at(position.y - ctx.origin().y)
        {
            ctx.request_focus(error.id);
            return Propagation::Stop;
        }

        Propagation::Continue
    }

    /// Shows the form's errors, resizing to fit them, and hides while there are none.
    ///
    /// # Arguments
    ///
    /// * `errors` - The form's errors, in field order.
    fn set_validation_errors(&mut self, errors: &[ValidationError]) {
        if self.errors == errors {
            return;
        }

        self.errors = errors.to_vec();

        let width = self.get_size().w;

        self.set_size(size(width, Self::height_for(errors.len())));
        self.set_hidden(errors.is_empty());
        self.request_layout();
        self.set_invalidated(true);
    }
}

impl ValidationSummary {
    /// Creates an empty, hidden summary, 300 pixels wide at the upper left-hand corner of its
    /// parent, with the [`DEFAULT_TITLE`], a white fill, and the error color
    /// ([`Color::ERROR`]).
    ///
    /// # Returns
    ///
    /// The new `ValidationSummary`.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(300, Self::height_for(0)));

        core.set_event_mask(EventMask::POINTER_BUTTONS);

        let mut summary = Self {
            core,
            style: TextStyle::new(
                Font::default().with_size(DEFAULT_SIZE - 1),
                Color::BLACK,
                TextJustify::Left,
            ),
            title: DEFAULT_TITLE.to_string(),
            error_color: Color::ERROR,
            errors: Vec::new(),
        };

        summary.set_color(Color::WHITE);
        summary.set_hidden(true);
        summary
    }

    /// Moves the summary.
    ///
    /// # Arguments
    ///
    /// * `x` - The left edge, relative to the parent.
    /// * `y` - The top edge, relative to the parent.
    ///
    /// # Returns
    ///
    /// The summary.
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width; the height follows the errors.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    ///
    /// # Returns
    ///
    /// The summary.
    pub fn width(mut self, width: u32) -> Self {
        let height = self.get_size().h;

        self.set_size(size(width, height));
        self
    }

    /// Sets the title shown above the errors.
    ///
    /// # Arguments
    ///
    /// * `title` - The title.
    ///
    /// # Returns
    ///
    /// The summary.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.set_title(title);
        self
    }

    /// Changes the title shown above the errors.
    ///
    /// # Arguments
    ///
    /// * `title` - The title.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
        self.set_invalidated(true);
    }

    /// Returns the title.
    ///
    /// # Returns
    ///
    /// The title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Changes the color of the border and title.
    ///
    /// # Arguments
    ///
    /// * `color` - The color; [`Color::ERROR`] by default.
    pub fn set_error_color(&mut self, color: Color) {
        self.error_color = color;
        self.set_invalidated(true);
    }

    /// Returns the errors listed.
    ///
    /// # Returns
    ///
    /// The errors, in field order.
    pub fn errors(&self) -> &[ValidationError] {
        &self.errors
    }

    /// Returns the error on the line at a height.
    ///
    /// # Arguments
    ///
    /// * `y` - The height, in the summary's own coordinates.
    ///
    /// # Returns
    ///
    /// The error, or `None` over the title or below the last line.
    pub fn error_at(&self, y: i32) -> Option<&ValidationError> {
        let below_title = y - TITLE_HEIGHT as i32;

        if below_title < 0 {
            return None;
        }

        self.errors.get((below_title / ROW_HEIGHT as i32) as usize)
    }

    /// Returns the height that fits a number of errors.
    ///
    /// # Arguments
    ///
    /// * `count` - The number of errors.
    ///
    /// # Returns
    ///
    /// The height in pixels: the title line and one line per error.
    fn height_for(count: usize) -> u32 {
        TITLE_HEIGHT + ROW_HEIGHT * count as u32
    }
}

impl Default for ValidationSummary {
    /// Creates an empty summary; the same as [`ValidationSummary::new`].
    ///
    /// # Returns
    ///
    /// The new `ValidationSummary`.
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(id: u32, summary: &str) -> ValidationError {
        ValidationError {
            id,
            message: format!("{summary} (long)"),
            summary: summary.to_string(),
        }
    }

    #[test]
    fn errors_show_and_resize_the_summary() {
        let mut summary = ValidationSummary::new().width(280);

        summary.set_validation_errors(&[error(3, "Name is required"), error(4, "Email")]);

        assert!(!summary.is_hidden());
        assert_eq!(summary.get_size(), size(280, 56));
        assert_eq!(summary.errors().len(), 2);

        summary.set_validation_errors(&[]);
        assert!(summary.is_hidden());
        assert_eq!(summary.get_size().h, TITLE_HEIGHT);
    }

    #[test]
    fn lines_map_to_fields() {
        let mut summary = ValidationSummary::new();

        summary.set_validation_errors(&[error(3, "a"), error(4, "b")]);

        assert_eq!(summary.error_at(5), None);
        assert_eq!(summary.error_at(21).map(|e| e.id), Some(3));
        assert_eq!(summary.error_at(40).map(|e| e.id), Some(4));
        assert_eq!(summary.error_at(80), None);
    }

    #[test]
    fn properties_round_trip() {
        let mut summary = ValidationSummary::new().with_title("Problems:");

        assert_eq!(summary.title(), "Problems:");
        assert!(
            summary
                .set_property("title", &PropertyValue::Text("Fix:".into()))
                .unwrap()
        );
        assert!(
            summary
                .set_property("error_color", &PropertyValue::Color(Color::RED))
                .unwrap()
        );
        assert!(
            summary
                .properties()
                .iter()
                .any(|p| p.name == "error_color" && p.value == PropertyValue::Color(Color::RED))
        );
        assert!(
            summary
                .set_property("nope", &PropertyValue::Bool(true))
                .is_err()
        );
    }

    #[test]
    fn accessibility_lists_the_errors() {
        let mut summary = ValidationSummary::new();

        summary.set_validation_errors(&[error(3, "Name is required"), error(4, "Bad email")]);

        let info = summary.accessibility();

        assert_eq!(info.role, Role::Group);
        assert_eq!(info.name, DEFAULT_TITLE);
        assert_eq!(info.description, "Name is required. Bad email");
    }
}
