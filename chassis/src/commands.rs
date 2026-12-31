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

//! # Commands
//!
//! Every command Chassis offers, in one place: its label, its menu, its toolbar button (where
//! shown), its keyboard shortcut, and when it applies.  The [main window](crate::app) turns each
//! [`Command`] into one Pushrod action, so the menu item, the tool button, the shortcut, and the
//! command palette (**Ctrl+Shift+P**) all run the same command.
//!
//! | Command | Shortcut | Applies when |
//! |---|---|---|
//! | New, Open | Ctrl+N, Ctrl+O | always |
//! | Save | Ctrl+S | a project is open |
//! | Quit | Ctrl+Q | always |
//! | Undo, Redo | Ctrl+Z, Ctrl+Y | there is something to undo or redo |
//! | Cut, Copy, Delete | Ctrl+X, Ctrl+C, Del | a widget is selected, in the Designer |
//! | Paste | Ctrl+V | a form is open |
//! | Duplicate | Ctrl+D | a widget is selected |
//! | Select All | Ctrl+A | the open form has widgets |
//! | Find in Project… | Ctrl+Shift+F | a project is open |
//! | Toggle Inspector, Toggle Output | F4 (Toggle Inspector) | always |
//! | Switch Tab | F12 | a form is open |
//! | Show Grid, Larger Grid, Smaller Grid | | a form is open |
//! | Bring to Front, Send to Back | | a widget is selected |
//! | Tab Order, Orphaned Handlers… | | a form is open |
//! | Column Layout, Row Layout, Form Layout, No Layout, Suggest a Layout | | a form is open |
//! | New Form from Struct…, Import Form… | | a project is open |
//! | Preview | Ctrl+R | a form is open |
//! | Check Accessibility | | a project is open |
//! | Align Left, Right, Top, Bottom, Centers, Middles; Make Same Width, Height | | two or more widgets are selected ([`snap::arrangeable`](crate::designer::snap::arrangeable)) |
//! | Distribute Horizontally, Vertically | | three or more widgets are selected |
//! | Add Form…, Add Menu…, Add String…, Add Image…, Add Icon…, Add File… | | a project is open |
//! | Rename…, Duplicate, Delete Resource…, Copy ID Constant | F2 (Rename…) | a resource is selected in the project drawer |
//! | Generate Code, Check Project | | a project is open |
//! | Run | F5 | a project is open, and no build or application is running |
//! | Stop | Shift+F5 | a build or the application is running |
//! | Pick Widget | Ctrl+Shift+C | the running application can be [inspected](crate::live) |
//! | Performance | | the running application can be [inspected](crate::live) |
//! | SDL2, SDL3 | | a project is open, and no build or application is running |
//! | Debug Settings… | | a project is open, and no build or application is running |
//! | Open in IDE | Ctrl+Alt+O | the Code tab is active, and there is a preferred IDE |
//! | Debug in IDE | | a project is open, and there is a preferred IDE |
//! | About Chassis | | always |
//!
//! **SDL2** and **SDL3** choose the project's backend ([`backend`](crate::build::backend)).  They
//! sit next to **Run** on the toolbar and in the **Run** menu, and the project's backend is the
//! one checked ([`Command::checked`]).
//!
//! **View ▸ Preview Language** is a submenu, not a command: it lists the project's languages
//! ([`language_menu`](crate::designer::language_menu)).  **View ▸ Editor Theme** is one too: it
//! lists the Code tab's editor themes ([`theme_menu`](crate::code::theme_menu)).
//!
//! In the Code tab, Undo and Redo work on the code, and the form's Cut, Copy, Paste, Delete,
//! Duplicate, and Select All do not apply, so their keys reach the code editor, which has its own.
//!
//! The command modifier follows the platform ([`StandardShortcut`]): Ctrl on Windows and Linux,
//! Cmd on macOS, where Redo is Cmd+Shift+Z.
//!
//! Every command is also in the [command catalog](catalog), by a name such as `edit.undo`, with
//! the commands that take arguments (`form.add_widget`, `widget.set_property`, `form.create`),
//! so an assistant, a script, or a test can run them with data.
//!
//! [`Command::applies`] decides from a [`CommandContext`]; [`update_enabled`] enables and
//! disables every command's action to match, which also enables and disables the menu items and
//! tool buttons bound to it.  A disabled action's shortcut does nothing.
//!
//! In a browser, **Run** is **Try It**, **Open** takes a zip, **Download Project** gives one, and
//! the commands [`web::blocked`] names never apply.  The browser keeps some keys, so **New** is
//! Alt+Shift+N there, **Try It** Alt+Shift+R, **Switch Tab** Alt+Shift+S, and the command palette
//! Alt+Shift+P ([`web`]).
//!
//! ```mermaid
//! flowchart LR
//!     change[Project, form, selection, or history changes] --> context[CommandContext]
//!     context --> applies[Command::applies]
//!     applies --> enabled[Action enabled or disabled]
//!     enabled --> menu[Menu item]
//!     enabled --> tool[Tool button]
//!     enabled --> key[Shortcut]
//!     enabled --> palette[Command palette entry]
//! ```

pub mod catalog;

use pushrod::action::{Action, ActionId, Shortcut, StandardShortcut};
use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};
use pushrod::input::{Key, Modifiers};

use crate::build::backend::Backend;
use crate::designer::preview::PREVIEW_KEY;
use crate::designer::snap::Arrange;
use crate::web;
use crate::workspace;

/// The key that switches between the Designer and Code tabs, as in Delphi.
pub const SWITCH_TAB_KEY: Key = Key::F(12);

/// The key that builds and runs the project, and with Shift stops it.
pub const RUN_KEY: Key = Key::F(5);

/// The key that, with the command modifier (Ctrl, or Cmd on macOS) and Alt, opens the code at
/// the caret in the preferred IDE ([`open_in_ide`](crate::debug::open_in_ide)).
pub const OPEN_IN_IDE_KEY: Key = Key::Char('o');

/// The key that deletes the selection.
pub const DELETE_KEY: Key = Key::Delete;

/// The key that renames the resource selected in the project drawer.
pub const RENAME_KEY: Key = Key::F(2);

/// The key that, with the command modifier (Ctrl, or Cmd on macOS), duplicates the selected
/// widgets.
pub const DUPLICATE_KEY: Key = Key::Char('d');

/// The key that, with the command modifier (Ctrl, or Cmd on macOS) and Shift, opens the
/// [search panel](crate::search).
pub const FIND_KEY: Key = Key::Char('f');

/// The key that, with the command modifier (Ctrl, or Cmd on macOS) and Shift, picks a widget in
/// the running application, as in a browser's developer tools ([`live`](crate::live)).
pub const PICK_KEY: Key = Key::Char('c');

/// Every command in Chassis's menus and toolbar.
///
/// Each one is a Pushrod action.  New, Open, and Save work on projects ([`crate::app`]), and
/// Run and Stop on the build ([`crate::build`]); Generate Code, Check Project, and About are
/// stubs until the issues that implement them replace the stub with the real work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    /// Creates a project.
    New,
    /// Opens a project.
    Open,
    /// Saves the project.
    Save,
    /// Saves the project and downloads it as a zip ([`web::projects::download`]); in a browser
    /// only.
    #[cfg(feature = "web")]
    DownloadProject,
    /// Ends Chassis, asking to save first when the project has changes.
    Quit,
    /// Undoes the last change.
    Undo,
    /// Redoes the last undone change.
    Redo,
    /// Cuts the selection.
    Cut,
    /// Copies the selection.
    Copy,
    /// Pastes onto the form.
    Paste,
    /// Deletes the selection.
    Delete,
    /// Copies the selected widgets and pastes the copy at once.
    Duplicate,
    /// Selects every widget on the form.
    SelectAll,
    /// Opens the search panel, to find text in the forms, the resources, and the code.
    FindInProject,
    /// Checks every form for accessibility and usability problems, and lists them in the
    /// [checks panel](crate::designer::checks_panel).
    CheckAccessibility,
    /// Shows or hides the inspector.
    ToggleInspector,
    /// Opens or collapses the output panel.
    ToggleOutput,
    /// Switches between the Designer and Code tabs.
    SwitchTab,
    /// Shows or hides the design surface's grid.
    ToggleGrid,
    /// Makes the design surface's grid the next size up.
    LargerGrid,
    /// Makes the design surface's grid the next size down.
    SmallerGrid,
    /// Brings the selection in front of the other widgets.
    BringToFront,
    /// Sends the selection behind the other widgets.
    SendToBack,
    /// Turns Tab Order mode on or off: numbers on the widgets that take the keyboard, which
    /// clicks put in order.
    TabOrder,
    /// Opens the form in a preview window with live widgets, without running its handlers.
    Preview,
    /// Takes the layout away from the selected container, or the form.
    LayoutNone,
    /// Gives the selected container, or the form, a Column layout.
    LayoutColumn,
    /// Gives the selected container, or the form, a Row layout.
    LayoutRow,
    /// Gives the selected container, or the form, a Form layout.
    LayoutForm,
    /// Puts the widgets of the selected container, or the form, in rows and columns where they
    /// already line up.
    SuggestLayout,
    /// Lines the selected widgets' left edges up.
    AlignLeft,
    /// Lines the selected widgets' right edges up.
    AlignRight,
    /// Lines the selected widgets' top edges up.
    AlignTop,
    /// Lines the selected widgets' bottom edges up.
    AlignBottom,
    /// Lines the selected widgets' centers up on one vertical line.
    AlignCenters,
    /// Lines the selected widgets' centers up on one horizontal line.
    AlignMiddles,
    /// Gives the selected widgets the width of the first selected.
    SameWidth,
    /// Gives the selected widgets the height of the first selected.
    SameHeight,
    /// Spaces the selected widgets evenly from left to right.
    DistributeHorizontally,
    /// Spaces the selected widgets evenly from top to bottom.
    DistributeVertically,
    /// Lists the form's handlers that no widget has, to reattach or delete them.
    OrphanedHandlers,
    /// Opens the searchable list of handler recipes, to insert one at the caret in the Code tab.
    Recipes,
    /// Makes a form from one of the project's structs, chosen in a dialog.
    NewFormFromStruct,
    /// Imports forms another tool saved, showing what comes across first.
    ImportForm,
    /// Creates a project from a template: an empty application, a dialog application, or the
    /// contacts sample.
    NewFromTemplate,
    /// Adds a form, asking for its name.
    AddForm,
    /// Adds a form derived from the open form, asking for its name
    /// ([`inheritance`](crate::designer::inheritance)).
    AddDerivedForm,
    /// Adds a menu, asking for its name.
    AddMenu,
    /// Adds a string, asking for its name.
    AddString,
    /// Adds an image, asking for its name.
    AddImage,
    /// Adds an icon, asking for its name.
    AddIcon,
    /// Adds a file, asking for its name.
    AddFile,
    /// Renames the resource selected in the project drawer, asking for the new name.
    RenameResource,
    /// Copies the resource selected in the project drawer.
    DuplicateResource,
    /// Deletes the resource selected in the project drawer, after asking.
    DeleteResource,
    /// Copies the generated ID constant of the resource selected in the project drawer.
    CopyIdConstant,
    /// Regenerates the project's generated code.
    GenerateCode,
    /// Checks the project for missing or orphaned handlers.
    CheckProject,
    /// Saves, builds, and runs the project.
    Run,
    /// Ends the build or the running application.
    Stop,
    /// Selects the widget clicked next in the running application, in the project drawer's Live
    /// tab.
    PickWidget,
    /// Opens or closes the Performance panel: the running application's frame times, repaints,
    /// and texture memory ([`performance`](crate::live::performance)).
    Performance,
    /// Chooses SDL2 as the project's backend.
    BackendSdl2,
    /// Chooses SDL3 as the project's backend.
    BackendSdl3,
    /// Opens the run and debugging settings: the application's arguments, environment, and
    /// working directory, and the debug configurations Chassis writes for the developer's IDE
    /// ([`debug_settings`](crate::debug_settings)).
    DebugSettings,
    /// Opens the Code tab's file, line, and column in the preferred IDE
    /// ([`open_in_ide`](crate::debug::open_in_ide)).
    OpenInIde,
    /// Opens the project in the preferred IDE, with Chassis's debug configuration selected.
    DebugInIde,
    /// Opens the project's settings, such as which file chooser its application shows
    /// ([`project_settings`](crate::project_settings)).
    ProjectSettings,
    /// Packages the project as a Flatpak ([`flatpak`](crate::package::flatpak)).
    PackageFlatpak,
    /// Lists the permissions of the project's Flatpak, and why each is there.
    FlatpakPermissions,
    /// Shows what Chassis is.
    About,
}

/// What the commands depend on: whether they apply right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommandContext {
    /// A project is open.
    pub project_open: bool,
    /// A form is open in the editor.
    pub form_open: bool,
    /// The Code tab is active, so the keyboard edits code, not the form.
    pub code: bool,
    /// How many widgets the open form has.
    pub widgets: usize,
    /// A widget is selected.
    pub selected: bool,
    /// How many selected widgets the align and distribute commands would arrange (see
    /// [`snap::arrangeable`](crate::designer::snap::arrangeable)).
    pub arrangeable: usize,
    /// There is a change to undo.
    pub can_undo: bool,
    /// There is an undone change to redo.
    pub can_redo: bool,
    /// A resource is selected in the project drawer.
    pub resource_selected: bool,
    /// A build or the application is running.
    pub running: bool,
    /// The open project's backend; `None` when no project is open.
    pub backend: Option<Backend>,
    /// There is a preferred IDE ([`DebugSettings`](crate::debug::DebugSettings)).
    pub ide: bool,
    /// The running application can be inspected ([`live`](crate::live)).
    pub live: bool,
}

impl Command {
    /// Every command, in menu order.
    pub const ALL: [Command; 70 + web::BROWSER as usize] = [
        Command::New,
        Command::NewFromTemplate,
        Command::Open,
        Command::NewFormFromStruct,
        Command::ImportForm,
        Command::Save,
        #[cfg(feature = "web")]
        Command::DownloadProject,
        Command::Quit,
        Command::Undo,
        Command::Redo,
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::Delete,
        Command::Duplicate,
        Command::SelectAll,
        Command::FindInProject,
        Command::ToggleInspector,
        Command::ToggleOutput,
        Command::SwitchTab,
        Command::ToggleGrid,
        Command::LargerGrid,
        Command::SmallerGrid,
        Command::BringToFront,
        Command::SendToBack,
        Command::TabOrder,
        Command::Preview,
        Command::CheckAccessibility,
        Command::LayoutNone,
        Command::LayoutColumn,
        Command::LayoutRow,
        Command::LayoutForm,
        Command::SuggestLayout,
        Command::AlignLeft,
        Command::AlignRight,
        Command::AlignTop,
        Command::AlignBottom,
        Command::AlignCenters,
        Command::AlignMiddles,
        Command::SameWidth,
        Command::SameHeight,
        Command::DistributeHorizontally,
        Command::DistributeVertically,
        Command::OrphanedHandlers,
        Command::Recipes,
        Command::AddForm,
        Command::AddDerivedForm,
        Command::AddMenu,
        Command::AddString,
        Command::AddImage,
        Command::AddIcon,
        Command::AddFile,
        Command::RenameResource,
        Command::DuplicateResource,
        Command::DeleteResource,
        Command::CopyIdConstant,
        Command::GenerateCode,
        Command::CheckProject,
        Command::Run,
        Command::Stop,
        Command::PickWidget,
        Command::Performance,
        Command::BackendSdl2,
        Command::BackendSdl3,
        Command::DebugSettings,
        Command::OpenInIde,
        Command::DebugInIde,
        Command::ProjectSettings,
        Command::PackageFlatpak,
        Command::FlatpakPermissions,
        Command::About,
    ];

    /// Returns the command's label, as the menu, the toolbar, and the command palette show it.
    ///
    /// # Returns
    ///
    /// The label.
    pub fn label(self) -> &'static str {
        match self {
            Command::New => "New",
            Command::Open => "Open",
            Command::NewFormFromStruct => "New Form from Struct…",
            Command::ImportForm => "Import Form…",
            Command::SuggestLayout => "Suggest a Layout",
            Command::NewFromTemplate => "New from Template…",
            Command::Save => "Save",
            #[cfg(feature = "web")]
            Command::DownloadProject => "Download Project",
            Command::Quit => "Quit",
            Command::Undo => "Undo",
            Command::Redo => "Redo",
            Command::Cut => "Cut",
            Command::Copy => "Copy",
            Command::Paste => "Paste",
            Command::Delete => "Delete",
            Command::Duplicate => "Duplicate",
            Command::SelectAll => "Select All",
            Command::FindInProject => "Find in Project…",
            Command::ToggleInspector => "Toggle Inspector",
            Command::ToggleOutput => "Toggle Output",
            Command::SwitchTab => "Switch Tab",
            Command::ToggleGrid => "Show Grid",
            Command::LargerGrid => "Larger Grid",
            Command::SmallerGrid => "Smaller Grid",
            Command::BringToFront => "Bring to Front",
            Command::SendToBack => "Send to Back",
            Command::TabOrder => "Tab Order",
            Command::Preview => "Preview",
            Command::CheckAccessibility => "Check Accessibility",
            Command::LayoutNone => "No Layout",
            Command::LayoutColumn => "Column Layout",
            Command::LayoutRow => "Row Layout",
            Command::LayoutForm => "Form Layout",
            Command::AlignLeft => "Align Left",
            Command::AlignRight => "Align Right",
            Command::AlignTop => "Align Top",
            Command::AlignBottom => "Align Bottom",
            Command::AlignCenters => "Align Centers",
            Command::AlignMiddles => "Align Middles",
            Command::SameWidth => "Make Same Width",
            Command::SameHeight => "Make Same Height",
            Command::DistributeHorizontally => "Distribute Horizontally",
            Command::DistributeVertically => "Distribute Vertically",
            Command::OrphanedHandlers => "Orphaned Handlers…",
            Command::Recipes => "Recipes…",
            Command::AddForm => "Add Form…",
            Command::AddDerivedForm => "Add Derived Form…",
            Command::AddMenu => "Add Menu…",
            Command::AddString => "Add String…",
            Command::AddImage => "Add Image…",
            Command::AddIcon => "Add Icon…",
            Command::AddFile => "Add File…",
            Command::RenameResource => "Rename…",
            Command::DuplicateResource => "Duplicate",
            Command::DeleteResource => "Delete Resource…",
            Command::CopyIdConstant => "Copy ID Constant",
            Command::GenerateCode => "Generate Code",
            Command::CheckProject => "Check Project",
            Command::Run if web::BROWSER => web::TRY_IT,
            Command::Run => "Run",
            Command::Stop => "Stop",
            Command::PickWidget => "Pick Widget",
            Command::Performance => "Performance",
            Command::BackendSdl2 => Backend::Sdl2.label(),
            Command::BackendSdl3 => Backend::Sdl3.label(),
            Command::DebugSettings => "Debug Settings…",
            Command::OpenInIde => "Open in IDE",
            Command::DebugInIde => "Debug in IDE",
            Command::ProjectSettings => "Project Settings…",
            Command::PackageFlatpak => "Package as Flatpak",
            Command::FlatpakPermissions => "Check Flatpak Permissions",
            Command::About => "About Chassis",
        }
    }

    /// Returns the command's keyboard shortcut.
    ///
    /// # Returns
    ///
    /// The shortcut for the platform the program runs on (Ctrl, or Cmd on macOS), or `None`
    /// for a command reached only from its menu, the toolbar, and the command palette.  In a
    /// browser, **New**, **Try It**, and **Switch Tab** have other keys ([`web`]).
    pub fn shortcut(self) -> Option<Shortcut> {
        // A browser keeps some keys for itself.
        if web::BROWSER
            && let Some(shortcut) = web::shortcut(self)
        {
            return Some(shortcut);
        }

        let standard = match self {
            Command::New => StandardShortcut::New,
            Command::Open => StandardShortcut::Open,
            Command::Save => StandardShortcut::Save,
            Command::Quit => StandardShortcut::Quit,
            Command::Undo => StandardShortcut::Undo,
            Command::Redo => StandardShortcut::Redo,
            Command::Cut => StandardShortcut::Cut,
            Command::Copy => StandardShortcut::Copy,
            Command::Paste => StandardShortcut::Paste,
            Command::SelectAll => StandardShortcut::SelectAll,
            Command::Delete => return Some(Shortcut::new(DELETE_KEY, Modifiers::empty())),
            Command::Duplicate => {
                return Some(Shortcut::new(DUPLICATE_KEY, command_modifier()));
            }
            Command::FindInProject => {
                return Some(Shortcut::new(
                    FIND_KEY,
                    command_modifier() | Modifiers::SHIFT,
                ));
            }
            Command::OpenInIde => {
                return Some(Shortcut::new(
                    OPEN_IN_IDE_KEY,
                    command_modifier() | Modifiers::ALT,
                ));
            }
            Command::Preview => {
                return Some(Shortcut::new(PREVIEW_KEY, command_modifier()));
            }
            Command::ToggleInspector => {
                return Some(Shortcut::new(
                    workspace::INSPECTOR_KEY,
                    workspace::INSPECTOR_MODIFIERS,
                ));
            }
            Command::SwitchTab => {
                return Some(Shortcut::new(SWITCH_TAB_KEY, Modifiers::empty()));
            }
            Command::Run => return Some(Shortcut::new(RUN_KEY, Modifiers::empty())),
            Command::Stop => return Some(Shortcut::new(RUN_KEY, Modifiers::SHIFT)),
            Command::PickWidget => {
                return Some(Shortcut::new(
                    PICK_KEY,
                    command_modifier() | Modifiers::SHIFT,
                ));
            }
            Command::RenameResource => {
                return Some(Shortcut::new(RENAME_KEY, Modifiers::empty()));
            }
            #[cfg(feature = "web")]
            Command::DownloadProject => return None,
            Command::NewFormFromStruct
            | Command::ImportForm
            | Command::SuggestLayout
            | Command::NewFromTemplate
            | Command::AddForm
            | Command::AddDerivedForm
            | Command::AddMenu
            | Command::AddString
            | Command::AddImage
            | Command::AddIcon
            | Command::AddFile
            | Command::DuplicateResource
            | Command::DeleteResource
            | Command::CopyIdConstant
            | Command::ToggleOutput
            | Command::ToggleGrid
            | Command::LargerGrid
            | Command::SmallerGrid
            | Command::BringToFront
            | Command::SendToBack
            | Command::TabOrder
            | Command::CheckAccessibility
            | Command::LayoutNone
            | Command::LayoutColumn
            | Command::LayoutRow
            | Command::LayoutForm
            | Command::AlignLeft
            | Command::AlignRight
            | Command::AlignTop
            | Command::AlignBottom
            | Command::AlignCenters
            | Command::AlignMiddles
            | Command::SameWidth
            | Command::SameHeight
            | Command::DistributeHorizontally
            | Command::DistributeVertically
            | Command::OrphanedHandlers
            | Command::Recipes
            | Command::GenerateCode
            | Command::CheckProject
            | Command::BackendSdl2
            | Command::BackendSdl3
            | Command::DebugSettings
            | Command::DebugInIde
            | Command::ProjectSettings
            | Command::PackageFlatpak
            | Command::FlatpakPermissions
            | Command::Performance
            | Command::About => return None,
        };

        Some(standard.shortcut())
    }

    /// Returns the title of the menu the command is in, which the command palette shows as its
    /// category.
    ///
    /// # Returns
    ///
    /// The menu's title, such as `Edit`; empty if no menu has the command.
    pub fn category(self) -> &'static str {
        MENUS
            .iter()
            .find(|(_, entries)| entries.contains(&MenuEntry::Item(self)))
            .map_or("", |(title, _)| title)
    }

    /// Returns how the command arranges the selection, for the **Form** menu's align, size, and
    /// distribute commands.
    ///
    /// # Returns
    ///
    /// The arrangement; `None` for every other command.
    pub fn arrange(self) -> Option<Arrange> {
        match self {
            Command::AlignLeft => Some(Arrange::AlignLeft),
            Command::AlignRight => Some(Arrange::AlignRight),
            Command::AlignTop => Some(Arrange::AlignTop),
            Command::AlignBottom => Some(Arrange::AlignBottom),
            Command::AlignCenters => Some(Arrange::AlignCenters),
            Command::AlignMiddles => Some(Arrange::AlignMiddles),
            Command::SameWidth => Some(Arrange::SameWidth),
            Command::SameHeight => Some(Arrange::SameHeight),
            Command::DistributeHorizontally => Some(Arrange::DistributeHorizontally),
            Command::DistributeVertically => Some(Arrange::DistributeVertically),
            _ => None,
        }
    }

    /// Returns the backend the command chooses.
    ///
    /// # Returns
    ///
    /// The backend of **SDL2** or **SDL3**; `None` for every other command.
    pub fn backend(self) -> Option<Backend> {
        match self {
            Command::BackendSdl2 => Some(Backend::Sdl2),
            Command::BackendSdl3 => Some(Backend::Sdl3),
            _ => None,
        }
    }

    /// Returns whether the command's action is checked: **SDL2** or **SDL3**, whichever is the
    /// open project's backend.
    ///
    /// # Arguments
    ///
    /// * `context` - What is open, with the project's backend.
    ///
    /// # Returns
    ///
    /// `Some(checked)` for **SDL2** and **SDL3** while a project is open; `None` for every other
    /// command, and while no project is open, when the check is left as it is.
    pub fn checked(self, context: &CommandContext) -> Option<bool> {
        let backend = self.backend()?;

        context.backend.map(|chosen| chosen == backend)
    }

    /// Returns whether the command applies, so its action should be enabled.
    ///
    /// # Arguments
    ///
    /// * `context` - What is open and selected, and the undo history.
    ///
    /// # Returns
    ///
    /// `true` if the command can run now.
    pub fn applies(self, context: &CommandContext) -> bool {
        if web::BROWSER && web::blocked(self).is_some() {
            return false;
        }

        if let Some(arrange) = self.arrange() {
            return context.selected && context.arrangeable >= arrange.minimum();
        }

        // Their shortcuts would otherwise be taken from the code editor.
        if context.code
            && matches!(
                self,
                Command::Cut
                    | Command::Copy
                    | Command::Paste
                    | Command::Delete
                    | Command::Duplicate
                    | Command::SelectAll
            )
        {
            return false;
        }

        match self {
            Command::New
            | Command::NewFromTemplate
            | Command::Open
            | Command::ToggleInspector
            | Command::ToggleOutput
            | Command::Quit
            | Command::About => true,
            // In a browser it tries the open form ([`web::TRY_IT`]).
            Command::Run if web::BROWSER => context.form_open,
            Command::Run => context.project_open && !context.running,
            Command::Stop => context.running,
            Command::PickWidget | Command::Performance => context.live,
            Command::BackendSdl2
            | Command::BackendSdl3
            | Command::DebugSettings
            | Command::ProjectSettings
            | Command::PackageFlatpak
            | Command::FlatpakPermissions => context.project_open && !context.running,
            Command::OpenInIde => context.project_open && context.code && context.ide,
            Command::DebugInIde => context.project_open && context.ide,
            #[cfg(feature = "web")]
            Command::DownloadProject => context.project_open,
            Command::Save
            | Command::FindInProject
            | Command::CheckAccessibility
            | Command::GenerateCode
            | Command::CheckProject
            | Command::NewFormFromStruct
            | Command::ImportForm
            | Command::AddForm
            | Command::AddMenu
            | Command::AddString
            | Command::AddImage
            | Command::AddIcon
            | Command::AddFile => context.project_open,
            Command::RenameResource
            | Command::DuplicateResource
            | Command::DeleteResource
            | Command::CopyIdConstant => context.project_open && context.resource_selected,
            Command::Undo => context.can_undo,
            Command::Redo => context.can_redo,
            Command::Paste
            | Command::SwitchTab
            | Command::ToggleGrid
            | Command::LargerGrid
            | Command::SmallerGrid
            | Command::TabOrder
            | Command::Preview
            | Command::OrphanedHandlers
            | Command::Recipes
            | Command::AddDerivedForm
            | Command::LayoutNone
            | Command::LayoutColumn
            | Command::LayoutRow
            | Command::LayoutForm
            | Command::SuggestLayout => context.form_open,
            Command::SelectAll => context.form_open && context.widgets > 0,
            Command::Cut
            | Command::Copy
            | Command::Delete
            | Command::Duplicate
            | Command::BringToFront
            | Command::SendToBack => context.selected,
            Command::AlignLeft
            | Command::AlignRight
            | Command::AlignTop
            | Command::AlignBottom
            | Command::AlignCenters
            | Command::AlignMiddles
            | Command::SameWidth
            | Command::SameHeight
            | Command::DistributeHorizontally
            // Decided above, from how many widgets would be arranged.
            | Command::DistributeVertically => false,
        }
    }
}

/// Returns the command modifier of the platform the program runs on.
///
/// # Returns
///
/// Cmd ([`Modifiers::GUI`]) on macOS, Ctrl everywhere else.
fn command_modifier() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::GUI
    } else {
        Modifiers::CTRL
    }
}

/// One entry in a menu: a command, or a separator line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEntry {
    /// A command's item.
    Item(Command),
    /// The **Open Recent** submenu, which lists the recent projects
    /// ([`settings`](crate::settings)).
    Recent,
    /// The **Preview Language** submenu, which lists the project's languages
    /// ([`language_menu`](crate::designer::language_menu)).
    Languages,
    /// The **Editor Theme** submenu, which lists the Code tab's editor themes
    /// ([`theme_menu`](crate::code::theme_menu)).
    EditorThemes,
    /// The **Assistant** submenu, whose **Allow Connections** lets AI assistants connect
    /// ([`assistant`](crate::assistant)).
    Assistant,
    /// A separator line.
    Separator,
}

/// The menu bar: each menu's title and its entries, left to right.
pub const MENUS: [(&str, &[MenuEntry]); 8] = {
    use Command::*;
    use MenuEntry::{Assistant, EditorThemes, Item, Languages, Recent, Separator};

    [
        (
            "File",
            &[
                Item(New),
                Item(NewFromTemplate),
                Item(Open),
                Recent,
                Item(NewFormFromStruct),
                Item(ImportForm),
                Item(Save),
                #[cfg(feature = "web")]
                Item(DownloadProject),
                Separator,
                Item(Quit),
            ],
        ),
        (
            "Edit",
            &[
                Item(Undo),
                Item(Redo),
                Separator,
                Item(Cut),
                Item(Copy),
                Item(Paste),
                Item(Delete),
                Item(Duplicate),
                Separator,
                Item(SelectAll),
                Separator,
                Item(FindInProject),
            ],
        ),
        (
            "View",
            &[
                Item(ToggleInspector),
                Item(ToggleOutput),
                Item(SwitchTab),
                Separator,
                Item(ToggleGrid),
                Item(LargerGrid),
                Item(SmallerGrid),
                Separator,
                Languages,
                EditorThemes,
            ],
        ),
        (
            "Form",
            &[
                Item(BringToFront),
                Item(SendToBack),
                Item(TabOrder),
                Item(Preview),
                Item(CheckAccessibility),
                Separator,
                Item(LayoutColumn),
                Item(LayoutRow),
                Item(LayoutForm),
                Item(LayoutNone),
                Item(SuggestLayout),
                Separator,
                Item(AlignLeft),
                Item(AlignRight),
                Item(AlignTop),
                Item(AlignBottom),
                Item(AlignCenters),
                Item(AlignMiddles),
                Separator,
                Item(SameWidth),
                Item(SameHeight),
                Separator,
                Item(DistributeHorizontally),
                Item(DistributeVertically),
                Separator,
                Item(OrphanedHandlers),
                Item(Recipes),
            ],
        ),
        (
            "Project",
            &[
                Item(AddForm),
                Item(AddDerivedForm),
                Item(AddMenu),
                Item(AddString),
                Item(AddImage),
                Item(AddIcon),
                Item(AddFile),
                Separator,
                Item(RenameResource),
                Item(DuplicateResource),
                Item(DeleteResource),
                Separator,
                Item(CopyIdConstant),
                Separator,
                Item(GenerateCode),
                Item(CheckProject),
                Separator,
                Item(ProjectSettings),
                Item(PackageFlatpak),
                Item(FlatpakPermissions),
            ],
        ),
        (
            "Run",
            &[
                Item(Run),
                Item(Stop),
                Item(PickWidget),
                Item(Performance),
                Separator,
                Item(BackendSdl2),
                Item(BackendSdl3),
                Separator,
                Item(DebugInIde),
                Item(OpenInIde),
                Separator,
                Item(DebugSettings),
            ],
        ),
        ("Tools", &[Assistant]),
        ("Help", &[Item(About)]),
    ]
};

/// The toolbar: groups of commands, with a separator line between groups.
pub const TOOLBAR: [&[Command]; 3] = [
    &[
        Command::New,
        Command::Open,
        Command::Save,
        #[cfg(feature = "web")]
        Command::DownloadProject,
    ],
    &[Command::Undo, Command::Redo],
    &[Command::Run, Command::BackendSdl2, Command::BackendSdl3],
];

/// Something that holds the widgets, the actions, and the window title: the [`Engine`] while
/// setting up, or a [`Ui`] handle inside a callback.  The functions that change what the
/// commands depend on take one, so they can enable and disable the actions.
pub trait CommandHost {
    /// Returns the widget cache.
    ///
    /// # Returns
    ///
    /// The widgets.
    fn widgets(&mut self) -> &mut WidgetCache;

    /// Enables or disables an action and every control bound to it.
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    /// * `enabled` - The new state.
    ///
    /// # Returns
    ///
    /// `true` if the state changed.
    fn set_action_enabled(&mut self, id: ActionId, enabled: bool) -> bool;

    /// Checks or unchecks a checkable action and every control bound to it.
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    /// * `checked` - The new state.
    ///
    /// # Returns
    ///
    /// `true` if the state changed.
    fn set_action_checked(&mut self, id: ActionId, checked: bool) -> bool;

    /// Returns an action.
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    ///
    /// # Returns
    ///
    /// The action; `None` if there is none.
    fn action(&self, id: ActionId) -> Option<&Action>;

    /// Changes the window's title.
    ///
    /// # Arguments
    ///
    /// * `title` - The new title.
    fn set_window_title(&mut self, title: &str);

    /// Returns whether there is a change to undo and an undone change to redo.
    ///
    /// # Returns
    ///
    /// `(can undo, can redo)`.
    fn history(&self) -> (bool, bool);

    /// Forgets the undo and redo history, as when another project is opened.
    fn clear_undo(&mut self);
}

impl<S> CommandHost for Engine<S> {
    /// See [`CommandHost::widgets`].
    ///
    /// # Returns
    ///
    /// The engine's widgets.
    fn widgets(&mut self) -> &mut WidgetCache {
        Engine::widgets(self)
    }

    /// See [`CommandHost::set_action_enabled`].
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    /// * `enabled` - The new state.
    ///
    /// # Returns
    ///
    /// `true` if the state changed.
    fn set_action_enabled(&mut self, id: ActionId, enabled: bool) -> bool {
        Engine::set_action_enabled(self, id, enabled)
    }

    /// See [`CommandHost::set_action_checked`].
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    /// * `checked` - The new state.
    ///
    /// # Returns
    ///
    /// `true` if the state changed.
    fn set_action_checked(&mut self, id: ActionId, checked: bool) -> bool {
        Engine::set_action_checked(self, id, checked)
    }

    /// See [`CommandHost::set_window_title`].
    ///
    /// # Arguments
    ///
    /// * `title` - The new title.
    fn set_window_title(&mut self, title: &str) {
        Engine::set_window_title(self, title);
    }

    /// See [`CommandHost::action`].
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    ///
    /// # Returns
    ///
    /// The action; `None` if there is none.
    fn action(&self, id: ActionId) -> Option<&Action> {
        Engine::action(self, id)
    }

    /// See [`CommandHost::history`].
    ///
    /// # Returns
    ///
    /// `(can undo, can redo)`.
    fn history(&self) -> (bool, bool) {
        let stack = self.undo_stack();

        (stack.can_undo(), stack.can_redo())
    }

    /// See [`CommandHost::clear_undo`].
    fn clear_undo(&mut self) {
        Engine::clear_undo(self);
    }
}

impl<S> CommandHost for Ui<'_, S> {
    /// See [`CommandHost::widgets`].
    ///
    /// # Returns
    ///
    /// The handle's widgets.
    fn widgets(&mut self) -> &mut WidgetCache {
        Ui::widgets(self)
    }

    /// See [`CommandHost::set_action_enabled`].
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    /// * `enabled` - The new state.
    ///
    /// # Returns
    ///
    /// `true` if the state changed.
    fn set_action_enabled(&mut self, id: ActionId, enabled: bool) -> bool {
        Ui::set_action_enabled(self, id, enabled)
    }

    /// See [`CommandHost::set_action_checked`].
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    /// * `checked` - The new state.
    ///
    /// # Returns
    ///
    /// `true` if the state changed.
    fn set_action_checked(&mut self, id: ActionId, checked: bool) -> bool {
        Ui::set_action_checked(self, id, checked)
    }

    /// See [`CommandHost::set_window_title`].
    ///
    /// # Arguments
    ///
    /// * `title` - The new title.
    fn set_window_title(&mut self, title: &str) {
        Ui::set_window_title(self, title);
    }

    /// See [`CommandHost::action`].
    ///
    /// # Arguments
    ///
    /// * `id` - The action.
    ///
    /// # Returns
    ///
    /// The action; `None` if there is none.
    fn action(&self, id: ActionId) -> Option<&Action> {
        Ui::action(self, id)
    }

    /// See [`CommandHost::history`].
    ///
    /// # Returns
    ///
    /// `(can undo, can redo)`.
    fn history(&self) -> (bool, bool) {
        let stack = self.undo_stack();

        (stack.can_undo(), stack.can_redo())
    }

    /// See [`CommandHost::clear_undo`].
    fn clear_undo(&mut self) {
        Ui::clear_undo(self);
    }
}

/// Enables the actions of the commands that apply and disables the rest, and checks the
/// project's backend ([`Command::checked`]).
///
/// # Arguments
///
/// * `host` - The engine or a `Ui` handle.
/// * `actions` - Each command's action.
/// * `context` - What is open and selected, and the undo history.
pub fn update_enabled(
    host: &mut impl CommandHost,
    actions: &[(Command, ActionId)],
    context: &CommandContext,
) {
    for &(command, action) in actions {
        host.set_action_enabled(action, command.applies(context));

        if let Some(checked) = command.checked(context) {
            host.set_action_checked(action, checked);
        }
    }
}
