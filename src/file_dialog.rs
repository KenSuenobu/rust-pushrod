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

//! Choosing between Pushrod's own file chooser and the operating system's Open and Save dialogs.
//!
//! Pushrod draws its own file chooser (`pushrod_widgets::file_chooser`), and that is what every
//! application shows by default.  An application may opt in to the system's dialogs, on the
//! systems that have one, with [`Engine::set_file_chooser_style`]:
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::file_dialog::FileChooserStyle;
//! use pushrod::geometry::size;
//!
//! let mut engine: Engine = Engine::new(size(640, 480), 30);
//!
//! assert_eq!(engine.file_chooser_style(), FileChooserStyle::Pushrod);
//! engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);
//! ```
//!
//! The code that opens a chooser stays the same.  A widget library opens one with
//! [`Ui::open_file_dialog`], which decides which of the two is shown:
//!
//! ```mermaid
//! flowchart TD
//!     O[Ui::open_file_dialog] --> S{NativeWhereAvailable, and the backend has a dialog?}
//!     S -->|no| P[Pushrod's chooser, a modal dialog in the window]
//!     S -->|yes| N[Backend::show_file_dialog]
//!     N -->|a path, or cancelled| A[The callback gets the answer]
//!     N -->|could not open| W[A warning is logged] --> P
//!     P -->|dismissed| A
//! ```
//!
//! [`Engine::set_file_chooser_style`]: crate::engine::Engine::set_file_chooser_style
//! [`Ui::open_file_dialog`]: crate::engine::Ui::open_file_dialog

use crate::engine::Ui;
use crate::widget::WidgetId;
use std::collections::VecDeque;
use std::path::PathBuf;

/// Which file chooser an application shows; see
/// [`Engine::set_file_chooser_style`](crate::engine::Engine::set_file_chooser_style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FileChooserStyle {
    /// Pushrod's own chooser, the same on every platform.
    #[default]
    Pushrod,
    /// The operating system's dialog where the backend has one (`pushrod-sdl2` does on Windows
    /// and macOS), and Pushrod's own chooser everywhere else.
    NativeWhereAvailable,
}

/// What an operating system's Open or Save dialog should show, given to
/// [`Backend::show_file_dialog`](crate::backend::Backend::show_file_dialog).
///
/// # Examples
///
/// ```rust
/// use pushrod::file_dialog::FileDialog;
///
/// let mut dialog = FileDialog::new(true, "/home/user");
///
/// dialog.name = "report.txt".to_string();
/// dialog.patterns = vec!["*.txt".to_string()];
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FileDialog {
    /// `true` to ask for a name to save under, `false` to ask for an existing file.
    pub save: bool,
    /// The folder to show first.
    pub folder: PathBuf,
    /// The file name to start with; empty for none.
    pub name: String,
    /// The patterns files must match any of, where `*` stands for any run of characters and `?`
    /// for one, ignoring case: `*.png`.  Empty when every file may be chosen.
    pub patterns: Vec<String>,
    /// `true` to ask for a folder.  The system has no dialog for that here, so
    /// [`Ui::open_file_dialog`](crate::engine::Ui::open_file_dialog) shows Pushrod's own chooser
    /// and no backend is asked.
    pub pick_folder: bool,
}

impl FileDialog {
    /// Describes a dialog that starts in a folder, with no name and every file allowed.  Set the
    /// other fields afterward.
    ///
    /// # Arguments
    ///
    /// * `save` - `true` to ask for a name to save under, `false` to ask for an existing file.
    /// * `folder` - The folder to show first.
    ///
    /// # Returns
    ///
    /// The description.
    pub fn new(save: bool, folder: impl Into<PathBuf>) -> Self {
        Self {
            save,
            folder: folder.into(),
            name: String::new(),
            patterns: Vec::new(),
            pick_folder: false,
        }
    }
}

/// How a file dialog opened with
/// [`Ui::open_file_dialog`](crate::engine::Ui::open_file_dialog) ended.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileDialogAnswer {
    /// The operating system's dialog closed, with the chosen path, or `None` if the user
    /// cancelled.
    Native(Option<PathBuf>),
    /// Pushrod's own chooser was dismissed by this `Widget`; the chooser knows the path.
    Dismissed(WidgetId),
}

/// The boxed callback that receives a dialog's answer.
pub(crate) type AnswerCallback<S> = Box<dyn FnOnce(&mut S, &mut Ui<S>, FileDialogAnswer)>;

/// A native dialog a callback asked for, shown once the callback has returned.
pub(crate) struct PendingDialog<S> {
    /// The hidden root of Pushrod's own chooser, shown if the native dialog can't open.
    pub(crate) root: WidgetId,
    /// What the dialog shows.
    pub(crate) dialog: FileDialog,
    /// Receives the answer.
    pub(crate) callback: AnswerCallback<S>,
}

/// One engine's file dialog setting and the native dialogs waiting to be shown.
pub(crate) struct FileDialogs<S> {
    /// The style chosen through this engine; `None` until the application chooses one.
    pub(crate) style: Option<FileChooserStyle>,
    /// Whether the backend has dialogs of the system's own, as it said when the loop started.
    pub(crate) available: bool,
    /// The dialogs to show, in the order they were asked for.
    pub(crate) pending: VecDeque<PendingDialog<S>>,
}

impl<S> Default for FileDialogs<S> {
    /// Starts with no style chosen, no native dialogs, and nothing waiting.
    ///
    /// # Returns
    ///
    /// The state.
    fn default() -> Self {
        Self {
            style: None,
            available: false,
            pending: VecDeque::new(),
        }
    }
}
