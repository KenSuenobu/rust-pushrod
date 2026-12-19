// Errors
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

//! # Errors
//!
//! Library code reports failures as [`Error`] values instead of panicking, so an application can
//! recover or report the problem.  Fallible public functions return [`Result`].  A failure that
//! happens inside the run loop (a font that will not load while text is drawn, a texture the
//! driver cannot create) has no caller to return to, so the engine delivers it as
//! [`EngineEvent::Error`](crate::event::EngineEvent::Error) and keeps running.
//!
//! ```
//! use pushrod::error::Error;
//!
//! let error = Error::font("missing.ttf", "No such file");
//!
//! assert_eq!(error.to_string(), "font \"missing.ttf\": No such file");
//! ```

use crate::widget::WidgetId;
use crate::window::WindowId;
use std::fmt;

/// A failure reported by Pushrod or a backend.
///
/// Every variant carries text, not a library-specific error type, so the value is `Clone` and
/// `Eq` and can travel in an [`EngineEvent`](crate::event::EngineEvent).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A backend could not start or lost a resource it needs (window, renderer, text library).
    Backend {
        /// What went wrong, as the backend reported it.
        message: String,
    },
    /// A font file could not be loaded or used.
    Font {
        /// The path of the font file.
        path: String,
        /// What went wrong.
        message: String,
    },
    /// An image could not be read, decoded or written.
    Image {
        /// The path of the image file.
        path: String,
        /// What went wrong.
        message: String,
    },
    /// An image is larger than the limit allowed, so it was refused.  The limit is a pixel count
    /// when the image is over the decode limit, and a side length in pixels when the image does
    /// not fit the renderer's maximum texture size.
    ImageTooLarge {
        /// The path of the image file.
        path: String,
        /// The image's width in pixels.
        width: u32,
        /// The image's height in pixels.
        height: u32,
        /// The limit the image went over.
        limit: u64,
    },
    /// A texture could not be created, updated or drawn.
    Texture {
        /// What went wrong.
        message: String,
    },
    /// A `Widget` ID does not exist in the widget tree.
    UnknownWidget {
        /// The ID that was not found.
        id: WidgetId,
    },
    /// A window is not open in the application.  See the [`window`](crate::window) module.
    UnknownWindow {
        /// The ID that was not found.
        id: WindowId,
    },
    /// A composite `Widget` operation failed: the `Widget` is not a composite, or a part name
    /// is unknown or already used.
    Composite {
        /// The ID of the composite `Widget`.
        id: WidgetId,
        /// What went wrong.
        message: String,
    },
    /// A form file could not be read or is not valid.
    FormFile {
        /// The path of the form file.
        path: String,
        /// What went wrong.
        message: String,
    },
    /// A change to the widget tree is not allowed: removing or moving the root, moving a
    /// `Widget` into its own subtree, or moving a composite's part out of its composite.
    Tree {
        /// The ID of the `Widget` being changed.
        id: WidgetId,
        /// What went wrong.
        message: String,
    },
    /// A widget type name is not registered in the
    /// [`WidgetRegistry`](crate::registry::WidgetRegistry).
    UnknownWidgetType {
        /// The type name that was not found.
        name: String,
    },
    /// A property a widget constructor needs is missing or has the wrong kind.
    Property {
        /// The property name.
        name: String,
        /// What went wrong.
        message: String,
    },
    /// The window and layout state file could not be read or written.  See the
    /// [`state`](crate::state) module.
    StateFile {
        /// The path of the state file.
        path: String,
        /// What went wrong.
        message: String,
    },
    /// A locale tag is malformed.  See [`Locale::new`](crate::locale::Locale::new).
    Locale {
        /// The tag as it was given.
        tag: String,
        /// What is wrong with it.
        message: String,
    },
    /// A gesture recording could not be read.  See
    /// [`GestureRecording::parse`](crate::input::gestures::GestureRecording::parse).
    Recording {
        /// The line that could not be read, counting from 1.
        line: usize,
        /// What is wrong with it.
        message: String,
    },
}

/// The result of a fallible Pushrod function.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Creates a [`Error::Backend`].
    ///
    /// # Arguments
    ///
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn backend(message: impl Into<String>) -> Self {
        Error::Backend {
            message: message.into(),
        }
    }

    /// Creates a [`Error::Font`].
    ///
    /// # Arguments
    ///
    /// * `path` - The font file's path.
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn font(path: impl Into<String>, message: impl Into<String>) -> Self {
        Error::Font {
            path: path.into(),
            message: message.into(),
        }
    }

    /// Creates a [`Error::Image`].
    ///
    /// # Arguments
    ///
    /// * `path` - The image file's path.
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn image(path: impl Into<String>, message: impl Into<String>) -> Self {
        Error::Image {
            path: path.into(),
            message: message.into(),
        }
    }

    /// Creates a [`Error::Texture`].
    ///
    /// # Arguments
    ///
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn texture(message: impl Into<String>) -> Self {
        Error::Texture {
            message: message.into(),
        }
    }

    /// Creates a [`Error::Composite`].
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the composite `Widget`.
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn composite(id: WidgetId, message: impl Into<String>) -> Self {
        Error::Composite {
            id,
            message: message.into(),
        }
    }

    /// Creates a [`Error::FormFile`].
    ///
    /// # Arguments
    ///
    /// * `path` - The form file's path.
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn form_file(path: impl Into<String>, message: impl Into<String>) -> Self {
        Error::FormFile {
            path: path.into(),
            message: message.into(),
        }
    }

    /// Creates a [`Error::Tree`].
    ///
    /// # Arguments
    ///
    /// * `id` - The ID of the `Widget` being changed.
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn tree(id: WidgetId, message: impl Into<String>) -> Self {
        Error::Tree {
            id,
            message: message.into(),
        }
    }

    /// Creates a [`Error::UnknownWidgetType`].
    ///
    /// # Arguments
    ///
    /// * `name` - The type name that is not registered.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn unknown_widget_type(name: impl Into<String>) -> Self {
        Error::UnknownWidgetType { name: name.into() }
    }

    /// Creates a [`Error::Property`].
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn property(name: impl Into<String>, message: impl Into<String>) -> Self {
        Error::Property {
            name: name.into(),
            message: message.into(),
        }
    }

    /// Creates a [`Error::StateFile`].
    ///
    /// # Arguments
    ///
    /// * `path` - The state file's path.
    /// * `message` - What went wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn state_file(path: impl Into<String>, message: impl Into<String>) -> Self {
        Error::StateFile {
            path: path.into(),
            message: message.into(),
        }
    }

    /// Creates a [`Error::Locale`].
    ///
    /// # Arguments
    ///
    /// * `tag` - The locale tag as it was given.
    /// * `message` - What is wrong with it.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn locale(tag: impl Into<String>, message: impl Into<String>) -> Self {
        Error::Locale {
            tag: tag.into(),
            message: message.into(),
        }
    }

    /// Creates a [`Error::Recording`].
    ///
    /// # Arguments
    ///
    /// * `line` - The line that could not be read, counting from 1.
    /// * `message` - What is wrong with it.
    ///
    /// # Returns
    ///
    /// The error.
    pub fn recording(line: usize, message: impl Into<String>) -> Self {
        Error::Recording {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    /// Writes a one-line description, without a trailing period.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Backend { message } => write!(f, "backend: {message}"),
            Error::Font { path, message } => write!(f, "font \"{path}\": {message}"),
            Error::Image { path, message } => write!(f, "image \"{path}\": {message}"),
            Error::ImageTooLarge {
                path,
                width,
                height,
                limit,
            } => write!(
                f,
                "image \"{path}\": {width} x {height} is too large (limit {limit})"
            ),
            Error::Texture { message } => write!(f, "texture: {message}"),
            Error::UnknownWidget { id } => write!(f, "widget {id} does not exist"),
            Error::UnknownWindow { id } => write!(f, "window {id} is not open"),
            Error::Composite { id, message } => write!(f, "composite {id}: {message}"),
            Error::FormFile { path, message } => write!(f, "form file \"{path}\": {message}"),
            Error::Tree { id, message } => write!(f, "widget {id}: {message}"),
            Error::UnknownWidgetType { name } => {
                write!(f, "widget type \"{name}\" is not registered")
            }
            Error::Property { name, message } => write!(f, "property \"{name}\": {message}"),
            Error::StateFile { path, message } => write!(f, "state file \"{path}\": {message}"),
            Error::Locale { tag, message } => write!(f, "locale \"{tag}\": {message}"),
            Error::Recording { line, message } => {
                write!(f, "gesture recording, line {line}: {message}")
            }
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names_the_failing_thing() {
        assert_eq!(
            Error::backend("no driver").to_string(),
            "backend: no driver"
        );
        assert_eq!(
            Error::font("a.ttf", "missing").to_string(),
            "font \"a.ttf\": missing"
        );
        assert_eq!(
            Error::image("a.png", "bad").to_string(),
            "image \"a.png\": bad"
        );
        assert_eq!(Error::texture("full").to_string(), "texture: full");
        assert_eq!(
            Error::UnknownWidget { id: 7 }.to_string(),
            "widget 7 does not exist"
        );
        assert_eq!(
            Error::composite(3, "no part named \"x\"").to_string(),
            "composite 3: no part named \"x\""
        );
        assert_eq!(
            Error::form_file("f.form", "syntax").to_string(),
            "form file \"f.form\": syntax"
        );
        assert_eq!(
            Error::tree(0, "the root cannot be removed").to_string(),
            "widget 0: the root cannot be removed"
        );
        assert_eq!(
            Error::locale("x", "malformed").to_string(),
            "locale \"x\": malformed"
        );
    }

    #[test]
    fn is_a_std_error() {
        let boxed: Box<dyn std::error::Error> = Box::new(Error::texture("x"));

        assert_eq!(boxed.to_string(), "texture: x");
    }
}
