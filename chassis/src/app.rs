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

//! # The main window
//!
//! Chassis's window, drawn entirely by Pushrod (no OS-native menus):
//!
//! ```text
//!   root (a column)
//!    ├── MenuBar     File  Edit  View  Form  Project  Run  Help
//!    ├── Toolbar     [New][Open][Save] | [Undo][Redo] | [Run ▶][SDL2][SDL3]
//!    ├── SplitView   the workspace: the project drawer, the editor, and the inspector
//!    │               (the drawer lists the resource file: see [`project_drawer`]; the editor
//!    │               holds the Designer and Code tabs: see [`editor_tabs`]; the Designer
//!    │               shows the open form on the design surface: see [`surface`]; below it is
//!    │               the [output panel](output_panel))
//!    └── StatusBar   contacts.prsc | ContactDialog · 9 widgets | OkButton (Button) … | Grid 8 px
//! ```
//!
//! Every menu item and tool button is bound to a Pushrod action, one per [`Command`] (see
//! [`commands`]), so a menu item, its tool button, its keyboard shortcut (shown
//! beside the menu item), and its entry in the command palette are the same command.
//! **Ctrl+Shift+P** opens the command palette, which lists every command with its menu and
//! shortcut.  **Toggle Inspector** (also **F4**) shows or hides the [workspace]'s inspector, and
//! **Switch Tab** (also **F12**) switches the editor between its Designer and Code tabs.
//! **Find in Project…** (**Ctrl+Shift+F**) opens the [search panel](search) below the editor.
//! **New**, **Open**, and **Save** work on projects (see [New, open, and save](#new-open-and-save)).
//! **Run** (**F5**) builds and launches the project, and **Stop** ends it (see [Build and run](mod@crate::build)).
//! Until later issues implement them, the other commands are stubs: running one records it in
//! [`ChassisState::last_command`] and says so in the status bar.
//!
//! Commands that do not apply are disabled, with their menu items, tool buttons, shortcuts, and
//! palette entries: Save needs a project, Cut needs a selection, and so on
//! ([`Command::applies`]).  The setters below update the status bar and the commands together.
//!
//! The status bar shows a [`StatusInfo`]: the resource file, the open form and its widget count,
//! the selection's name, type, position, and size, and the grid size.  Change it with
//! [`set_resource_file`], [`set_open_form`], [`set_selection`], and [`set_grid`]; tell the
//! commands about the undo history with [`set_history`].
//!
//! Double-clicking an entry in the [project drawer](project_drawer) opens it
//! ([`open_resource`]): a form opens in the Designer, and the drawer selects the open form;
//! a string opens the [string table editor](strings) in place of the Designer and Code tabs.
//!
//! ```mermaid
//! flowchart LR
//!     menu[Menu item] --> action[Action]
//!     tool[Tool button] --> action
//!     key[Shortcut] --> action
//!     palette[Command palette] --> action
//!     action --> stub[Command stub]
//!     stub --> status[Status bar message]
//!     selection[Selection changes] --> info[StatusInfo]
//!     info --> fields[Status bar fields]
//!     info --> enabled[Commands enabled or disabled]
//! ```
//!
//! # New, open, and save
//!
//! * **New** asks for a folder name with the file chooser (in Save mode) and creates the project
//!   there ([`crate::project::new_project`]).
//! * **New from Template** first asks for an empty application, a dialog application, or the
//!   contacts sample ([`Template`]), then for the folder ([`new_project_from`]).
//! * **Open** asks for a project's `Cargo.toml` with the file chooser ([`open_project`]).
//! * **Save** writes the resource file and regenerates `src/generated/` ([`save_project_with_code`]),
//!   and writes the handler code edited in the [Code tab](code_view).
//!
//! A change to the resource file ([`set_modified`]) shows as `*` after the file's name in the
//! window title (`Chassis — hello.prsc *`) and in the status bar.  Before New, Open, or closing
//! the window throws a change away, an alert asks whether to save it ([`confirm_discard`]):
//! **Save**, **Don't Save**, or **Cancel**.
//!
//! ```mermaid
//! flowchart TD
//!     ask[New, Open, or closing the window] --> modified{Unsaved changes?}
//!     modified -->|no| go[Go on]
//!     modified -->|yes| alert[Save changes?]
//!     alert -->|Save| save[Save the project] --> saved{Saved?}
//!     saved -->|yes| go
//!     saved -->|no| stay[Stay, showing the error]
//!     alert -->|Don't Save| go
//!     alert -->|Cancel| stay
//! ```

use std::path::{Path, PathBuf};

use pushrod::action::{Action, ActionId};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{CloseDecision, Engine, Ui};
use pushrod::event::{EngineEvent, EngineEventKind};
use pushrod::form::FormFile;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{Align, Alignment, ChildInfo, Column, Layout, LayoutParams, SizeHint};
use pushrod::registry::WidgetRegistry;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_extra_widgets::command_palette::{CommandPalette, CommandPaletteCallbacks};
use pushrod_widgets::alert::{AlertExt, AlertKind};
use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};
use pushrod_widgets::menu::{BAR_HEIGHT, Menu, MenuBar, MenuItem, shortcut_label};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::status_bar::{STATUS_BAR_HEIGHT, StatusBar};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::toolbar::{TOOLBAR_HEIGHT, ToolButtonStyle, Toolbar};
use pushrod_widgets::tooltip::TooltipExt;

use crate::assistant::ask_dialog::{self, AskDialogIds};
use crate::assistant::chat;
use crate::assistant::connect_dialog::{self, ConnectDialogIds};
use crate::assistant::panel::{self as assistant_panel, AssistantPanelIds};
use crate::assistant::settings::KeepLog;
use crate::assistant::settings_dialog::{self, SettingsDialogIds};
use crate::assistant::{self, AssistantState};
use crate::build::backend::Backend;
use crate::build::{self, BuildState};
use crate::code::handlers;
use crate::code::intelligence::{self, CodeIntelligence};
use crate::code::orphans::{self, OrphanDialogIds, OrphanDialogState};
use crate::code::recipe_dialog::{self, RecipeDialogIds, RecipeDialogState};
use crate::code::theme_menu;
use crate::code::view::{self as code_view, CodeState};
use crate::commands::{self, CommandContext, CommandHost};
pub use crate::commands::{Command, MENUS, MenuEntry, TOOLBAR};
use crate::debug::{Ide, open_in_ide};
use crate::debug_settings::{self, DebugSettingsIds, DebugSettingsState};
use crate::designer::breadcrumb;
use crate::designer::checks_panel::{self, ChecksPanelIds, ChecksState};
use crate::designer::context_menu;
use crate::designer::from_struct::StructInfo;
use crate::designer::from_struct_dialog::{self, FromStructIds};
use crate::designer::history::{self, Clipboard};
use crate::designer::language_menu;
use crate::designer::layouts::{self, LayoutState};
use crate::designer::palette::{self as widget_palette, WidgetPalette};
use crate::designer::placement::{self, PlacementState};
use crate::designer::preview;
use crate::designer::sample_data;
use crate::designer::selection::{self, InspectorIds};
use crate::designer::snap;
use crate::designer::structure::{self, TabOrderState};
use crate::designer::suggest_layout;
use crate::designer::surface::{self, DesignSurface, SurfaceIds};
use crate::editor_tabs::{self, EditorTabIds, EditorTabs};
use crate::editors::files::{self, FilesEditor, FilesEditorIds};
use crate::editors::icons::{self, IconsEditor, IconsEditorIds};
use crate::editors::images::{self, ImagesEditor, ImagesEditorIds};
use crate::editors::menus::{self, MenusEditor, MenusEditorIds};
use crate::editors::strings::{self, StringsEditor, StringsEditorIds};
use crate::editors::table;
use crate::import::dialog::{self as import_dialog, ImportIds};
use crate::inspector;
use crate::inspector::action_dialog::{self, ActionDialogIds, ActionDialogState};
use crate::inspector::bind_dialog::{self, BindDialogIds, BindDialogState};
use crate::inspector::icon_picker::{self, IconPicker, IconPickerIds};
use crate::live::hot_reload::{self, HotReload};
use crate::live::{self, LiveState};
use crate::name_prompt::{self, NamePromptIds};
use crate::output_panel::{self, OutputPanelIds};
use crate::project::{
    Project, Template, new_project_from, open_project, save_project_with_code,
    vcs::{self, VcsStatus},
};
use crate::project_drawer::{self, ProjectDrawerIds, ResourceKind};
use crate::project_settings::{self, ProjectSettingsIds, ProjectSettingsState};
use crate::resource_commands::{self, NameRequest};
use crate::search::{self, SearchPanelIds, SearchState};
use crate::settings::{self, ProjectSettings, Settings};
use crate::web;
use crate::workspace::{self, WorkspaceIds};

/// The window's title.
pub const TITLE: &str = "Chassis";

/// What Open's file chooser lists: a project is opened by its `Cargo.toml`.
pub const OPEN_FILTER: &str = "Cargo.toml";

/// The buttons of the alert that asks whether to save, left to right.
pub const SAVE_BUTTONS: [&str; 3] = ["Save", "Don't Save", "Cancel"];

/// What the template choice says: each template's name and what it makes.
static TEMPLATE_MESSAGE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    Template::ALL
        .iter()
        .map(|t| format!("{}: {}", t.label(), t.description()))
        .collect::<Vec<_>>()
        .join("\n")
});

/// The index of **Save** in [`SAVE_BUTTONS`].
pub const SAVE_CHOICE: usize = 0;

/// The index of **Don't Save** in [`SAVE_BUTTONS`].
pub const DISCARD_CHOICE: usize = 1;

/// The window's width when it opens, in pixels.
pub const WINDOW_W: u32 = 1200;

/// The window's height when it opens, in pixels.
pub const WINDOW_H: u32 = 800;

/// The grid size a new form starts with, in pixels.
pub const DEFAULT_GRID: u32 = 8;

/// The icon drawn to the right of **Run** on the toolbar: the image store key of
/// `chassis/assets/run.png`, embedded by [`assets`](crate::assets).
pub const RUN_ICON: &str = "chassis:assets/run.png";

/// The light gray behind the toolbar and the status bar.
pub const SHELL_COLOR: Color = Color::RGB(235, 235, 235);

/// The color of the panel shown in place of a widget whose type Chassis does not have.
pub const UNKNOWN_COLOR: Color = Color::RGB(200, 200, 200);

/// How many status bar fields describe the project: the resource file, the form, the
/// selection, and the grid.  One more field after them fills the rest of the bar and shows
/// command messages.
pub const STATUS_FIELDS: usize = 4;

/// The `stretch` value that marks a child of the window as floating, such as the command
/// palette: it places itself, and the window's column leaves it out.
pub const FLOATING: u32 = u32::MAX;

/// The estimated width of one character of status bar text, in pixels.
const CHAR_WIDTH: u32 = 8;

/// The space a status bar field adds around its text: the padding on each side and the divider.
const FIELD_CHROME: u32 = 24;

/// The form open in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenForm {
    /// The form's name, such as `ContactDialog`.
    pub name: String,
    /// How many widgets the form has.
    pub widgets: usize,
}

/// The selected widget, or, for several, the rectangle around them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// The widget's name, such as `OkButton`; for several widgets, `3 widgets`.
    pub name: String,
    /// The widget's type, such as `Button`; empty for several widgets.
    pub type_name: String,
    /// Its horizontal position on the form, in pixels.
    pub x: i32,
    /// Its vertical position on the form, in pixels.
    pub y: i32,
    /// Its width, in pixels.
    pub width: u32,
    /// Its height, in pixels.
    pub height: u32,
}

/// What the status bar describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusInfo {
    /// The resource file's name, such as `contacts.prsc`; `None` when no project is open.
    pub resource_file: Option<String>,
    /// The resource file has changes that are not saved; shown as `*` after its name.
    pub modified: bool,
    /// The open form; `None` when no form is open.
    pub form: Option<OpenForm>,
    /// The selected widget, or the rectangle around several; `None` when nothing is selected.
    pub selection: Option<Selection>,
    /// The grid size, in pixels.
    pub grid: u32,
    /// The Git branch the project is on; `None` outside a Git repository.
    pub branch: Option<String>,
}

impl Default for StatusInfo {
    /// Nothing open, nothing selected, and the default grid.
    ///
    /// # Returns
    ///
    /// The empty status.
    fn default() -> Self {
        Self {
            resource_file: None,
            modified: false,
            form: None,
            selection: None,
            grid: DEFAULT_GRID,
            branch: None,
        }
    }
}

impl StatusInfo {
    /// Returns the text of the status bar's four fields, left to right.
    ///
    /// # Returns
    ///
    /// The resource file (`contacts.prsc`, or `contacts.prsc *` with unsaved changes), the form
    /// (`ContactDialog · 9 widgets`), the selection (`OkButton (Button)  x 320  y 230  90 × 28`),
    /// and the grid (`Grid 8 px`).
    pub fn fields(&self) -> [String; STATUS_FIELDS] {
        let resource = self
            .resource_label()
            .unwrap_or_else(|| "No project".to_string());
        let resource = match &self.branch {
            Some(branch) => format!("{resource} · {branch}"),
            None => resource,
        };
        let form = self.form.as_ref().map_or_else(
            || "No form open".to_string(),
            |form| {
                let noun = if form.widgets == 1 {
                    "widget"
                } else {
                    "widgets"
                };

                format!("{} · {} {noun}", form.name, form.widgets)
            },
        );
        let selection = self.selection.as_ref().map_or_else(
            || "No selection".to_string(),
            |s| {
                let name = if s.type_name.is_empty() {
                    s.name.clone()
                } else {
                    format!("{} ({})", s.name, s.type_name)
                };

                format!("{name}  x {}  y {}  {} × {}", s.x, s.y, s.width, s.height)
            },
        );

        [resource, form, selection, format!("Grid {} px", self.grid)]
    }

    /// Returns the resource file's name, with ` *` after it when it has unsaved changes.
    ///
    /// # Returns
    ///
    /// `contacts.prsc` or `contacts.prsc *`; `None` when no project is open.
    pub fn resource_label(&self) -> Option<String> {
        self.resource_file.as_ref().map(|name| {
            if self.modified {
                format!("{name} *")
            } else {
                name.clone()
            }
        })
    }

    /// Returns the window's title.
    ///
    /// # Returns
    ///
    /// `Chassis`, or `Chassis — contacts.prsc` with a project open, ending in ` *` when it has
    /// unsaved changes.
    pub fn window_title(&self) -> String {
        match self.resource_label() {
            Some(label) => format!("{TITLE} — {label}"),
            None => TITLE.to_string(),
        }
    }
}

/// The IDs of the window's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowIds {
    /// The menu bar.
    pub menu_bar: WidgetId,
    /// The toolbar.
    pub toolbar: WidgetId,
    /// The workspace: the project drawer, the editor, and the inspector.
    pub workspace: WorkspaceIds,
    /// The project drawer's file name and resource sections, in the workspace's Project pane.
    pub project_drawer: ProjectDrawerIds,
    /// The Designer and Code tabs above the editor.
    pub editor_tabs: EditorTabIds,
    /// The code editor on the Code page, which shows the open form's handler file.
    pub code: WidgetId,
    /// The design surface on the Designer page, which shows the open form.
    pub surface: SurfaceIds,
    /// The hidden widget on the design surface that placed widgets wait in after an undo.
    pub placement: WidgetId,
    /// The top of the inspector, which follows the designer's selection.
    pub inspector: InspectorIds,
    /// The string table editor, shown in the editor pane in place of the tabs while open.
    pub strings: StringsEditorIds,
    /// The image editor, shown in the editor pane in place of the tabs while open.
    pub images: ImagesEditorIds,
    /// The icon editor, shown in the editor pane in place of the tabs while open.
    pub icons: IconsEditorIds,
    /// The file editor, shown in the editor pane in place of the tabs while open.
    pub files: FilesEditorIds,
    /// The menu editor, shown in the editor pane in place of the tabs while open.
    pub menus: MenusEditorIds,
    /// The output panel below the editor: what Cargo and the application print.
    pub output: OutputPanelIds,
    /// The Performance panel, over the output panel.
    pub performance: live::performance::PerformanceIds,
    /// The search panel, over the output panel while **Find in Project…** shows it.
    pub search: SearchPanelIds,
    /// The checks panel, over the output panel while **Check Accessibility** shows it.
    pub checks: ChecksPanelIds,
    /// The status bar.
    pub status_bar: WidgetId,
    /// The command palette, hidden until **Ctrl+Shift+P** opens it.
    pub palette: WidgetId,
    /// The name prompt that Add and Rename open, hidden until then.
    pub name_prompt: NamePromptIds,
    /// The dialog **Orphaned Handlers…** opens, hidden until then.
    pub orphans: OrphanDialogIds,
    /// The dialog **Recipes…** opens, hidden until then.
    pub recipes: RecipeDialogIds,
    /// The dialog **Project Settings…** opens, hidden until then.
    pub project_settings: ProjectSettingsIds,
    /// The dialog **Run ▸ Debug Settings…** opens, hidden until then.
    pub debug_settings: DebugSettingsIds,
    /// The dialog **New Form from Struct…** opens, hidden until then.
    pub from_struct: FromStructIds,
    /// The Import Form dialog.
    pub import: ImportIds,
    /// The icon picker the inspector opens, hidden until then.
    pub icon_picker: IconPickerIds,
    /// The dialog the inspector's bind buttons open, hidden until then.
    pub bind_dialog: BindDialogIds,
    /// The dialog a row of the Events tab opens to choose a common action, hidden until then.
    pub action_dialog: ActionDialogIds,
    /// The dialog **Tools ▸ Assistant ▸ Connect…** opens, hidden until then.
    pub connect_dialog: ConnectDialogIds,
    /// The Settings dialog, with its **Assistant** page.
    pub assistant_settings: SettingsDialogIds,
    /// The question asked before one of the person's protections is lowered.
    pub assistant_ask: AskDialogIds,
    /// The Assistant panel and the review banner, hidden until opened or needed.
    pub assistant: AssistantPanelIds,
}

/// Chassis's application state.
#[derive(Debug, Clone)]
pub struct ChassisState {
    /// The window's widgets.
    pub ids: WindowIds,
    /// The action behind each command, in [`Command::ALL`] order.
    pub actions: Vec<(Command, ActionId)>,
    /// The action that opens the command palette (**Ctrl+Shift+P**).
    pub palette_action: ActionId,
    /// What the status bar describes.
    pub status: StatusInfo,
    /// There is a change to undo.
    pub can_undo: bool,
    /// There is an undone change to redo.
    pub can_redo: bool,
    /// The editor's tabs: the active one, and each form's place in both.
    pub editor: EditorTabs,
    /// The Code tab: each form's handler code, with its unsaved edits.
    pub code: CodeState,
    /// The design surface: its grid, and the form built on it.
    pub designer: DesignSurface,
    /// The widget palette in the drawer's Palette section: its sections and its search.
    pub widget_palette: WidgetPalette,
    /// The palette type being dragged onto the form, or armed for a click on it.
    pub placement: PlacementState,
    /// The last command run, from a menu, the toolbar, or a shortcut.
    pub last_command: Option<Command>,
    /// The message in the status bar's last field; empty for none.
    pub message: String,
    /// The open project; `None` until New or Open.
    pub project: Option<Project>,
    /// What Git says about the project; `None` outside a Git repository.
    pub vcs: Option<VcsStatus>,
    /// The resource file as edited, which Save writes; `None` when no project is open.
    pub resources: Option<FormFile>,
    /// The folder the file choosers start in: the folder of the last project, or the working
    /// folder.
    pub folder: PathBuf,
    /// An alert is asking whether to save, so another New, Open, or close waits for it.
    pub confirming: bool,
    /// What the open name prompt is asking for; `None` while it is closed.
    pub name_request: Option<NameRequest>,
    /// The entry selected in the project drawer, which Rename, Duplicate, Delete Resource, and
    /// Copy ID Constant work on; `None` when nothing is selected.
    pub drawer_selection: Option<(ResourceKind, String)>,
    /// The string table editor: whether it is open, its search, and the cell being edited.
    pub strings: StringsEditor,
    /// The image editor: whether it is open.
    pub images: ImagesEditor,
    /// The icon editor: whether it is open.
    pub icons: IconsEditor,
    /// The file editor: whether it is open.
    pub files: FilesEditor,
    /// The menu editor: whether it is open, the menu it shows, and the selected item.
    pub menus: MenusEditor,
    /// How many selected widgets the **Form** menu's align and distribute commands would
    /// arrange (see [`snap::arrangeable`]).
    pub arrangeable: usize,
    /// The widgets Copy or Cut last put on the clipboard, which Paste adds; `None` until then.
    pub clipboard: Option<Clipboard>,
    /// The resource file as form inheritance last brought it up to date, so the next edit can
    /// tell a changed inherited widget (an override) from a changed base
    /// ([`inheritance::sync`](crate::designer::inheritance::sync)); `None` with no project.
    pub inherited: Option<crate::designer::inheritance::Snapshot>,
    /// What Tab Order mode remembers between clicks.
    pub tab_order: TabOrderState,
    /// The insertion bar shown over a layout, and whether the form's own layout is selected.
    pub layouts: LayoutState,
    /// What the inspector's property grid shows.
    pub properties: inspector::grid::PropertyTarget,
    /// The widget (object number) the open context menu was asked for.
    pub context_object: Option<u32>,
    /// The breakpoint marks of the Events tab's rows, which its list draws.
    pub event_marks: inspector::events::Marks,
    /// What the Orphaned Handlers dialog lists.
    pub orphans: OrphanDialogState,
    /// What the Recipes dialog lists.
    pub recipe_dialog: RecipeDialogState,
    /// The structs the New Form from Struct dialog lists.
    pub structs: Vec<StructInfo>,
    /// What the Import Form dialog shows; `None` while it is closed.
    pub import: Option<import_dialog::Pending>,
    /// What the Project Settings dialog knows about the project while it is open.
    pub project_settings: ProjectSettingsState,
    /// What the Debug Settings dialog knows while it is open.
    pub debug_settings: DebugSettingsState,
    /// What starts the preferred IDE ([`open_in_ide`]).
    pub launcher: open_in_ide::Launcher,
    /// The property the Bind dialog binds, and what it offers.
    pub bind_dialog: BindDialogState,
    /// The event the Action dialog writes the handler of, and what it offers.
    pub action_dialog: ActionDialogState,
    /// Run: whether a build or the application is running.
    pub build: BuildState,
    /// The running application's widgets, as the Live tab and the live inspector show them.
    pub live: LiveState,
    /// What hot reload knows of the running application: what it was built with, and whether a
    /// change needs a rebuild.
    pub hot_reload: HotReload,
    /// What the open icon picker shows.
    pub icon_picker: IconPicker,
    /// What Chassis remembers between sessions.  It saves nothing until [`Settings::path`] is
    /// set, as the `chassis` command does at start.
    pub settings: Settings,
    /// The entries of **File ▸ Open Recent**, first to last.
    pub recent_items: Vec<WidgetId>,
    /// The entries of **View ▸ Preview Language**, first to last: **Default Text**, then one
    /// per language.
    pub language_items: Vec<WidgetId>,
    /// The entries of **View ▸ Editor Theme**, first to last, one per built-in theme.
    pub theme_items: Vec<WidgetId>,
    /// The search panel's query and results.
    pub search: SearchState,
    /// The problems the checks panel lists.
    pub checks: ChecksState,
    /// The Code tab's link to rust-analyzer: completion, hover, and inline errors.
    pub intelligence: CodeIntelligence,
    /// The AI assistant's MCP server, and **Tools ▸ Assistant ▸ Allow Connections**.
    pub assistant: AssistantState,
    /// Keeping projects in the browser; off on the desktop.
    pub keep: web::projects::KeepState,
}

impl ChassisState {
    /// Returns the action behind a command.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    ///
    /// # Returns
    ///
    /// Its action, or `None` if the window was built without it.
    pub fn action(&self, command: Command) -> Option<ActionId> {
        self.actions
            .iter()
            .find(|(c, _)| *c == command)
            .map(|(_, id)| *id)
    }

    /// Returns what the commands depend on, from the status and the undo history.
    ///
    /// # Returns
    ///
    /// The context [`Command::applies`] decides from.
    pub fn context(&self) -> CommandContext {
        let code = code_view::is_active(self);
        let (can_undo, can_redo) = if code {
            self.code.history()
        } else {
            (self.can_undo, self.can_redo)
        };

        CommandContext {
            code,
            project_open: self.status.resource_file.is_some(),
            form_open: self.status.form.is_some(),
            widgets: self.status.form.as_ref().map_or(0, |form| form.widgets),
            selected: self.status.selection.is_some(),
            arrangeable: self.arrangeable,
            resource_selected: self.drawer_selection.is_some(),
            ide: self.settings.debugging.preferred != Ide::None,
            running: self.build.is_active(),
            live: self.live.app().is_some(),
            backend: self
                .project
                .as_ref()
                .map(|project| project.package().backend.unwrap_or_default()),
            can_undo,
            can_redo,
        }
    }
}

/// The window's layout: a column for the bars and the workspace that leaves out the
/// [`FLOATING`] children, such as the command palette, which places itself when it opens.
#[derive(Debug)]
pub struct WindowLayout {
    /// The column that places everything else.
    column: Column,
}

impl WindowLayout {
    /// Returns the children the column places.
    ///
    /// # Arguments
    ///
    /// * `children` - Every visible child.
    ///
    /// # Returns
    ///
    /// The children that are not floating.
    fn placed(children: &[ChildInfo]) -> Vec<ChildInfo> {
        children
            .iter()
            .copied()
            .filter(|child| child.params.stretch != FLOATING)
            .collect()
    }
}

impl Layout for WindowLayout {
    /// Measures the children the column places.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children.
    /// * `available` - The window's size.
    ///
    /// # Returns
    ///
    /// The column's size hint.
    fn measure(&self, children: &[ChildInfo], available: Size) -> SizeHint {
        self.column.measure(&Self::placed(children), available)
    }

    /// Places the children the column places; a floating child keeps its position.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children, floating ones last (they are added last).
    /// * `bounds` - The window's area.
    ///
    /// # Returns
    ///
    /// One rectangle per placed child; floating children get none.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        self.column.arrange(&Self::placed(children), bounds)
    }
}

/// Lets a bar fill the window's width, whatever it is, at its own height: fill alignment, and
/// a size hint that lets the width shrink and grow.
///
/// # Arguments
///
/// * `bar` - The menu bar, toolbar, or status bar.
fn fill_width(bar: &mut dyn Widget) {
    let extent = bar.get_size();

    bar.set_size_hint(SizeHint::new(
        size(0, extent.h),
        extent,
        size(u32::MAX, extent.h),
    ));
    bar.set_layout_params(LayoutParams {
        alignment: Alignment::new(Align::Fill, Align::Start),
        ..LayoutParams::default()
    });
}

/// Builds the main window in an engine: the menu bar, the toolbar, the
/// [workspace], and the status bar, with one action per command.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree; its size is the window's.
///
/// # Returns
///
/// The application state to run the engine with.
pub fn build(engine: &mut Engine<ChassisState>) -> ChassisState {
    let width = engine
        .widgets()
        .get(ROOT_WIDGET_ID)
        .map_or(WINDOW_W, |root| root.get_size().w);

    // SDL2 and SDL3 are one choice: checking one unchecks the other.
    let backends = engine.add_action_group(true);
    let actions: Vec<(Command, ActionId)> = Command::ALL
        .iter()
        .map(|&command| {
            let mut action = Action::new(command.label());

            if let Some(shortcut) = command.shortcut() {
                action = action.shortcut(shortcut);
            }

            if let Some(backend) = command.backend() {
                action = action
                    .checkable(backend == Backend::default())
                    .tooltip(&format!(
                        "Build and run the project with {} ({})",
                        backend.label(),
                        backend.package()
                    ));
                action.group = Some(backends);
            }

            if web::BROWSER {
                if let Some(reason) = web::blocked(command) {
                    action = action.tooltip(reason);
                } else if command == Command::Run {
                    action = action.tooltip(web::TRY_IT_TOOLTIP);
                }
            }

            if command == Command::Run {
                crate::assets::install();
                action = action.icon(RUN_ICON);
            }

            (command, engine.add_action(action))
        })
        .collect();
    let action_of = |command: Command| {
        actions
            .iter()
            .find(|(c, _)| *c == command)
            .map(|(_, id)| *id)
    };

    if let Some(root) = engine.widgets().get_mut(ROOT_WIDGET_ID) {
        root.set_layout(Box::new(WindowLayout {
            column: Column::new(),
        }));
    }

    let (menu_bar, recent_items, language_items, theme_items, assistant_item) =
        add_menu_bar(engine, width, &action_of);
    let toolbar = add_toolbar(engine, width, &action_of);

    let workspace = workspace::build(engine);
    let project_drawer = project_drawer::build(engine, workspace.project);
    let widget_palette = widget_palette::build(engine, workspace.palette, &registry());
    let editor_tabs = editor_tabs::build(engine, workspace.editor);
    let code = code_view::build(engine, editor_tabs.code);
    let surface_ids = surface::build(engine, editor_tabs.designer);
    let placement_parking = placement::build(engine, surface_ids.content);
    let properties = inspector::grid::PropertyTarget::default();
    let event_marks = inspector::events::Marks::default();
    let inspector = selection::build_inspector(
        engine,
        workspace.inspector,
        &properties,
        event_marks.clone(),
    );
    let strings_editor = strings::build(engine, workspace.editor);
    let images_editor = images::build(engine, workspace.editor);
    let icons_editor = icons::build(engine, workspace.editor);
    let files_editor = files::build(engine, workspace.editor);
    let menus_editor = menus::build(engine, workspace.editor);
    let output = output_panel::build(engine, workspace.output);
    // After the output panel, so it is drawn over it.
    let search_panel = search::build(engine, workspace.output);
    let performance = live::performance::build(engine, workspace.output);
    let checks_panel = checks_panel::build(engine, workspace.output);

    if let Some(stop) = action_of(Command::Stop) {
        engine.bind_widget(stop, output.stop);
    }

    if let Some(pick) = action_of(Command::PickWidget) {
        engine.bind_widget(pick, project_drawer.live.pick);
    }

    if let Some(recipes) = action_of(Command::Recipes) {
        engine.bind_widget(recipes, editor_tabs.recipes);
    }

    let mut status = StatusBar::new().size(width, STATUS_BAR_HEIGHT);

    for _ in 0..=STATUS_FIELDS {
        status = status.field("", 0);
    }

    status.set_color(SHELL_COLOR);
    fill_width(&mut status);

    let status_bar = engine.add_widget(status);
    let (palette, palette_action) = add_palette(engine, &actions);
    let name_prompt = name_prompt::build(engine);
    let orphan_dialog = orphans::build(engine);
    let recipes = recipe_dialog::build(engine);
    let project_settings = project_settings::build(engine);
    let debug_settings = debug_settings::build(engine);
    let from_struct = from_struct_dialog::build(engine);
    let import = import_dialog::build(engine);

    let icon_picker = icon_picker::build(engine);
    let bind_dialog = bind_dialog::build(engine);
    let action_dialog = action_dialog::build(engine);
    let connect_dialog = connect_dialog::build(engine);
    let assistant_settings = settings_dialog::build(engine);
    let assistant_ask = ask_dialog::build(engine);
    // After the dialogs' panels, so it is drawn over the workspace; it floats on its own.
    let assistant_ids = assistant_panel::build(engine);
    // The icon picker names each icon in a tooltip.  Without one it is still usable.
    let _ = engine.enable_tooltips();

    // The dialogs are placed when they open, not by the window's column.
    for dialog in [
        name_prompt.root,
        orphan_dialog.root,
        recipes.root,
        project_settings.root,
        debug_settings.root,
        from_struct.root,
        import.root,
        icon_picker.root,
        bind_dialog.root,
        action_dialog.root,
        connect_dialog.root,
        assistant_settings.root,
        assistant_settings.prompt.root,
        assistant_ask.root,
    ] {
        if let Some(dialog) = engine.widgets().get_mut(dialog) {
            dialog.set_layout_params(LayoutParams {
                stretch: FLOATING,
                ..dialog.layout_params()
            });
        }
    }

    // The undo stack holds changes to the project only, not typing in the dialogs' fields.
    engine.set_text_undo(false);

    let mut state = ChassisState {
        ids: WindowIds {
            menu_bar,
            toolbar,
            workspace,
            project_drawer,
            editor_tabs,
            code,
            surface: surface_ids,
            placement: placement_parking,
            inspector,
            strings: strings_editor,
            images: images_editor,
            icons: icons_editor,
            files: files_editor,
            menus: menus_editor,
            output,
            performance,
            search: search_panel,
            checks: checks_panel,
            status_bar,
            palette,
            name_prompt,
            orphans: orphan_dialog,
            recipes,
            project_settings,
            debug_settings,
            from_struct,
            import,
            icon_picker,
            bind_dialog,
            action_dialog,
            connect_dialog,
            assistant_settings,
            assistant_ask,
            assistant: assistant_ids,
        },
        actions,
        palette_action,
        status: StatusInfo::default(),
        can_undo: false,
        can_redo: false,
        editor: EditorTabs::new(),
        code: CodeState::default(),
        designer: DesignSurface::new(),
        widget_palette,
        placement: PlacementState::default(),
        last_command: None,
        message: String::new(),
        project: None,
        vcs: None,
        resources: None,
        folder: std::env::current_dir().unwrap_or_default(),
        confirming: false,
        arrangeable: 0,
        clipboard: None,
        inherited: None,
        tab_order: TabOrderState::default(),
        layouts: LayoutState::default(),
        properties,
        context_object: None,
        event_marks,
        orphans: OrphanDialogState::default(),
        recipe_dialog: RecipeDialogState::default(),
        structs: Vec::new(),
        import: None,
        project_settings: ProjectSettingsState::default(),
        debug_settings: DebugSettingsState::default(),
        launcher: open_in_ide::Launcher::default(),
        bind_dialog: BindDialogState::default(),
        action_dialog: ActionDialogState::default(),
        build: BuildState::new(engine.sender()),
        live: LiveState::default(),
        hot_reload: HotReload::default(),
        name_request: None,
        drawer_selection: None,
        strings: StringsEditor::default(),
        images: ImagesEditor::default(),
        icons: IconsEditor::default(),
        files: FilesEditor::default(),
        menus: MenusEditor::default(),
        icon_picker: IconPicker::default(),
        settings: Settings::default(),
        recent_items,
        language_items,
        theme_items,
        search: SearchState::default(),
        checks: ChecksState::default(),
        intelligence: CodeIntelligence::new(engine.sender()),
        assistant: AssistantState::new(engine.sender()),
        keep: web::projects::KeepState::default(),
    };

    if let Some(item) = assistant_item {
        assistant::find_items(engine.widgets(), item, &mut state.assistant);
    }

    refresh(engine, &state);

    for (slot, &item) in state.recent_items.iter().enumerate() {
        engine.on_activate(item, move |state: &mut ChassisState, ui| {
            if let Some(path) = state.settings.recent.get(slot).cloned() {
                state.last_command = Some(Command::Open);
                confirm_discard(state, ui, move |state, ui| open_path(state, ui, &path));
            }
        });
    }

    for (slot, &item) in state.language_items.iter().enumerate() {
        engine.on_activate(item, move |state: &mut ChassisState, ui| {
            let languages = state
                .resources
                .as_ref()
                .map(crate::project::languages::languages)
                .unwrap_or_default();

            if let Some(language) = language_menu::language_of(slot, &languages) {
                set_preview_language(state, ui, language);
            }
        });
    }

    for (slot, &item) in state.theme_items.iter().enumerate() {
        engine.on_activate(item, move |state: &mut ChassisState, ui| {
            if let Some(theme) = theme_menu::theme_at(slot) {
                code_view::set_editor_theme(state, ui, theme);
            }
        });
    }

    selection::show_inspector(engine.widgets(), &state.ids.inspector, None);
    inspector::connect(
        engine,
        state.ids.inspector.close,
        state.ids.inspector.event_list,
    );
    inspector::grid::connect(engine, state.ids.inspector.grid);
    live::inspector::set_fonts(&state.live.values, engine.fonts().families());
    live::connect(engine, &state);
    icon_picker::connect(engine, state.ids.icon_picker);
    bind_dialog::connect(engine, state.ids.bind_dialog);
    action_dialog::connect(engine, state.ids.action_dialog);
    selection::connect(engine);
    structure::connect(engine);
    // After the selection's, so a change is in the resource file before the layouts read it.
    layouts::connect(engine);
    code_view::connect(engine, state.ids.code);
    intelligence::connect(engine, state.ids.code);
    assistant::connect(engine, &state.assistant);
    connect_dialog::connect(engine, state.ids.connect_dialog);
    settings_dialog::connect(engine, state.ids.assistant_settings);
    assistant_panel::connect(engine, state.ids.assistant);
    chat::connect(
        engine,
        state.ids.inspector.chat,
        state.ids.inspector.tabs,
        state.ids.workspace.inspector,
    );
    handlers::connect(engine);
    orphans::connect(engine, state.ids.orphans);
    recipe_dialog::connect(engine, state.ids.recipes);
    project_settings::connect(engine, state.ids.project_settings);
    debug_settings::connect(engine, state.ids.debug_settings);
    from_struct_dialog::connect(engine, state.ids.from_struct);
    import_dialog::connect(engine, state.ids.import);
    build::connect(engine);
    build::errors::connect(engine, state.ids.output.errors);
    open_in_ide::connect(engine, state.ids.output.errors);
    search::connect(engine, state.ids.search);
    checks_panel::connect(engine, state.ids.checks);
    context_menu::connect(engine, state.ids.surface.canvas);
    breadcrumb::connect(engine, state.ids.surface.breadcrumb);
    placement::connect(engine, state.ids.surface.canvas);
    strings::connect(engine, state.ids.strings);
    images::connect(
        engine,
        state.ids.images,
        state.ids.project_drawer.section(ResourceKind::Images),
    );
    icons::connect(engine, state.ids.icons);
    menus::connect(engine, state.ids.menus);
    connect_widget_palette(engine, &state.widget_palette);
    files::connect(
        engine,
        state.ids.files,
        state.ids.project_drawer.section(ResourceKind::Files),
    );

    for &(command, action) in &state.actions {
        engine.on_action(action, move |state: &mut ChassisState, ui| {
            run_command(state, ui, command);
        });
    }

    // In the project drawer, one entry is selected at a time, and a double-click (or Return)
    // opens the entry in its editor.
    for section in state.ids.project_drawer.sections {
        engine.on_selection_change(section.list, move |state: &mut ChassisState, ui| {
            // A list also reports the selection a new project's entries cleared; only a list
            // that now has a selection takes it from the others.
            let drawer = state.ids.project_drawer;

            if project_drawer::selected_entry(ui.widgets(), &drawer, section.list).is_some() {
                project_drawer::select_only(ui.widgets(), &drawer, section.list);
            }

            resource_commands::sync_selection(state, ui);
        });
        engine.on_activate(section.list, move |state: &mut ChassisState, ui| {
            let drawer = state.ids.project_drawer;

            if let Some((kind, name)) =
                project_drawer::selected_entry(ui.widgets(), &drawer, section.list)
            {
                open_resource(state, ui, kind, &name);
            }
        });
    }

    // The name prompt checks the name as it is typed.
    engine.on_text_change(
        state.ids.name_prompt.field,
        |state: &mut ChassisState, ui| resource_commands::name_changed(state, ui),
    );

    // Closing the window asks to save first, like New and Open.
    engine.on_close_request(|state: &mut ChassisState, ui| {
        if !state.confirming && !state.status.modified {
            save_settings(state, ui.widgets());
            return CloseDecision::Close;
        }

        // The alert's answer closes the window with `quit`, so the close request stays for now.
        confirm_discard(state, ui, quit);
        CloseDecision::Stay
    });

    // Clicking a tab makes it the active one; the model follows the tab view.
    engine.on_selection_change(
        state.ids.editor_tabs.tabs,
        |state: &mut ChassisState, ui| {
            if let Some(tab) = editor_tabs::shown_tab(ui.widgets(), &state.ids.editor_tabs)
                && state.editor.select(tab)
            {
                code_view::switched(state, ui);
            }
        },
    );

    // The last field fills the bar, so it follows the bar's width each time the window's column
    // is laid out again (when the window is resized).
    engine.on_engine_event_filtered(
        &[EngineEventKind::LayoutChanged],
        |state: &mut ChassisState, ui, event| {
            if let EngineEvent::LayoutChanged { container } = event
                && *container == ROOT_WIDGET_ID
            {
                if !status_fits(ui.widgets(), state) {
                    refresh_status(ui.widgets(), state);
                }

                // The Assistant panel and the review banner follow the workspace's size.
                assistant_panel::show(ui.widgets(), state);
            }
        },
    );

    state
}

/// Adds the menu bar and binds every item to its command's action.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `width` - The window's width.
/// * `action_of` - Finds a command's action.
///
/// # Returns
///
/// The menu bar's ID, the entries of **File ▸ Open Recent**, the entries of **View ▸
/// Preview Language**, the entries of **View ▸ Editor Theme**, and **Tools ▸ Assistant ▸ Allow
/// Connections**.
fn add_menu_bar(
    engine: &mut Engine<ChassisState>,
    width: u32,
    action_of: &dyn Fn(Command) -> Option<ActionId>,
) -> (
    WidgetId,
    Vec<WidgetId>,
    Vec<WidgetId>,
    Vec<WidgetId>,
    Option<WidgetId>,
) {
    let mut bar = MenuBar::new().size(width, BAR_HEIGHT);

    for (title, entries) in MENUS {
        let mut menu = Menu::new(title);

        for entry in entries {
            menu = match entry {
                MenuEntry::Item(command) => {
                    let mut item = MenuItem::new(command.label());

                    if let Some(shortcut) = command.shortcut() {
                        item = item.shortcut_text(shortcut_label(&shortcut));
                    }

                    menu.item(item)
                }
                MenuEntry::Recent => menu.item(settings::recent_item()),
                MenuEntry::Languages => menu.item(language_menu::item()),
                MenuEntry::EditorThemes => menu.item(theme_menu::item()),
                MenuEntry::Assistant => menu.item(assistant::menu_item()),
                MenuEntry::Separator => menu.separator(),
            };
        }

        bar = bar.menu(menu);
    }

    fill_width(&mut bar);

    let bar = engine.add_widget(bar);
    let menus = engine
        .widgets()
        .get_as::<MenuBar>(bar)
        .map(MenuBar::menus)
        .unwrap_or_default();

    let mut recent = Vec::new();
    let mut languages = Vec::new();
    let mut themes = Vec::new();
    let mut allow = None;

    for ((_, entries), menu) in MENUS.iter().zip(menus) {
        let items = engine
            .widgets()
            .get_as::<Menu>(menu)
            .map(Menu::items)
            .unwrap_or_default();

        for (entry, item) in entries.iter().zip(items) {
            match entry {
                MenuEntry::Item(command) => {
                    if let Some(action) = action_of(*command) {
                        engine.bind_widget(action, item);
                    }
                }
                MenuEntry::Recent => {
                    recent = settings::recent_entries(engine.widgets(), item);
                    settings::show_recent(engine.widgets(), &recent, &[]);
                }
                MenuEntry::Languages => {
                    languages = language_menu::entries(engine.widgets(), item);
                    language_menu::show(engine.widgets(), &languages, &[], None);
                }
                MenuEntry::EditorThemes => {
                    // The same lookup as Preview Language's: the entries of an item's submenu.
                    themes = language_menu::entries(engine.widgets(), item);
                }
                MenuEntry::Assistant => {
                    allow = Some(item);
                }
                MenuEntry::Separator => {}
            }
        }
    }

    (bar, recent, languages, themes, allow)
}

/// Adds the toolbar and binds every button to its command's action.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `width` - The window's width.
/// * `action_of` - Finds a command's action.
///
/// # Returns
///
/// The toolbar's ID.
fn add_toolbar(
    engine: &mut Engine<ChassisState>,
    width: u32,
    action_of: &dyn Fn(Command) -> Option<ActionId>,
) -> WidgetId {
    let mut toolbar = Toolbar::new()
        .size(width, TOOLBAR_HEIGHT)
        .button_style(ToolButtonStyle::TextAndIcon);

    for (group, commands) in TOOLBAR.iter().enumerate() {
        for (i, &command) in commands.iter().enumerate() {
            if group > 0 && i == 0 {
                toolbar = toolbar.separator();
            }

            if let Some(action) = action_of(command).and_then(|id| engine.action(id)) {
                toolbar = toolbar.action(&action.clone());
            }
        }
    }

    toolbar.set_color(SHELL_COLOR);
    fill_width(&mut toolbar);

    let toolbar = engine.add_widget(toolbar);
    let bindings = engine
        .widgets()
        .get_as::<Toolbar>(toolbar)
        .map(Toolbar::bindings)
        .unwrap_or_default();

    for (action, button) in bindings {
        engine.bind_widget(action, button);
    }

    toolbar
}

/// Adds the command palette: every command, with its menu as its category and its shortcut,
/// opened by **Ctrl+Shift+P** (Alt+Shift+P in a browser) just below the menu bar.  It floats, so the window's column leaves
/// it out.
///
/// # Arguments
///
/// * `engine` - The engine, with every command's action already added.
/// * `actions` - Each command's action.
///
/// # Returns
///
/// The palette's ID and the ID of the action that opens it.
fn add_palette(
    engine: &mut Engine<ChassisState>,
    actions: &[(Command, ActionId)],
) -> (WidgetId, ActionId) {
    let mut palette = CommandPalette::new(engine.actions()).top(BAR_HEIGHT as i32);

    if web::BROWSER {
        palette = palette.shortcut(web::palette_shortcut());
    }

    for &(command, action) in actions {
        let category = if web::BROWSER && web::blocked(command).is_some() {
            web::UNAVAILABLE
        } else {
            command.category()
        };

        palette.set_category(action, category);
    }

    palette.set_layout_params(LayoutParams {
        stretch: FLOATING,
        ..LayoutParams::default()
    });

    let palette = engine.add_widget(palette);
    let open = engine.install_command_palette(palette);

    (palette, open)
}

/// Runs a command that is not implemented yet: remembers it and says so in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `command` - The command that ran.
pub fn run_stub(state: &mut ChassisState, cache: &mut WidgetCache, command: Command) {
    state.last_command = Some(command);
    state.message = format!("{}: not available yet", command.label());
    refresh_status(cache, state);
}

/// Shows a resource file in the status bar, and enables or disables the commands that need a
/// project.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `name` - The resource file's name; `None` when no project is open.
pub fn set_resource_file(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    name: Option<&str>,
) {
    state.status.resource_file = name.map(str::to_string);
    refresh(host, state);
}

/// Shows the open form in the status bar and on the right of the editor's tab strip, and
/// enables or disables the commands that need a form.  The editor keeps its active tab, and a
/// form opened before comes back with both tabs where they were.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `form` - The open form; `None` when no form is open.
pub fn set_open_form(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    form: Option<OpenForm>,
) {
    state
        .editor
        .open_form(form.as_ref().map(|form| form.name.as_str()));
    project_drawer::follow_form(
        host.widgets(),
        &state.ids.project_drawer,
        form.as_ref().map(|form| form.name.as_str()),
    );
    state.drawer_selection = form
        .as_ref()
        .map(|form| (ResourceKind::Forms, form.name.clone()));
    state.status.form = form;
    show_designed_form(state, host);
    code_view::load(state, host);
    inspector::refresh(host.widgets(), state, None);
    refresh(host, state);
}

/// Builds the open form on the design surface, in design mode, or empties the surface when no
/// form is open, and shows its layouts and the breadcrumb.  A form that cannot be built leaves
/// the surface empty, and the status bar says why.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
fn show_designed_form(state: &mut ChassisState, host: &mut impl CommandHost) {
    let name = state.status.form.as_ref().map(|form| form.name.clone());

    state.designer.set_project_root(
        state
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf()),
    );
    state.designer.keep_language(
        &state
            .resources
            .as_ref()
            .map(crate::project::languages::languages)
            .unwrap_or_default(),
    );

    if let Err(error) = surface::open(
        host.widgets(),
        &state.ids.surface,
        &mut state.designer,
        state.resources.as_ref(),
        name.as_deref(),
    ) {
        state.message = format!("{}: {error}", name.unwrap_or_default());
    } else if let Some(problem) = state.designer.sample_problems().first() {
        state.message = problem.clone();
    }

    state.layouts = LayoutState::default();
    layouts::show_marks(host.widgets(), state);
    crate::designer::overlay::show(host.widgets(), state);
    crate::assistant::review::show_outlines(host.widgets(), state);
    breadcrumb::show_path(host.widgets(), state);
}

/// Runs an entry of **View ▸ Preview Language**: shows the open form in a language, or in the
/// string table's default text, and says so in the status bar.  The Strings editor then edits
/// that language's column.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `language` - The language's tag; `None` for the default text.
pub fn set_preview_language(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    language: Option<String>,
) {
    state.message = match &language {
        Some(tag) => format!("Previewing {tag}"),
        None => format!(
            "Previewing the {}",
            language_menu::DEFAULT_TEXT.to_lowercase()
        ),
    };
    state.designer.set_language(language);
    show_designed_form(state, host);
    refresh(host, state);
}

/// Runs **Show Grid**, **Larger Grid**, or **Smaller Grid**: changes the design surface's grid,
/// redraws it, and shows the new size, or that the grid is hidden, in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `command` - The grid command.
pub fn change_grid(state: &mut ChassisState, cache: &mut WidgetCache, command: Command) {
    match command {
        Command::ToggleGrid => {
            state.designer.toggle_grid();
        }
        Command::LargerGrid => {
            state.designer.larger_grid();
        }
        Command::SmallerGrid => {
            state.designer.smaller_grid();
        }
        _ => return,
    }

    surface::show(cache, &state.ids.surface, &state.designer);
    state.message = if state.designer.grid_visible() {
        String::new()
    } else {
        "Grid hidden".to_string()
    };
    set_grid(state, cache, state.designer.grid());
}

/// Runs one of the **Form** menu's align, size, and distribute commands on the selection, as
/// one undo step.  Each move and resize is written back to the resource file as Pushrod
/// reports it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `arrange` - How to arrange the selection.
///
/// # Returns
///
/// `true` if anything moved or changed size.
pub fn arrange_selection(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    arrange: snap::Arrange,
) -> bool {
    let Some(edit) = snap::arrange_edit(ui.widgets(), arrange) else {
        return false;
    };

    ui.push_command(edit, state);
    resource_commands::sync_history(state, ui);
    true
}

/// Runs a command, as its menu item, tool button, shortcut, or command palette entry does, and
/// as the [command catalog](crate::commands::catalog) runs it by name.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `command` - The command.
pub(crate) fn run_command(state: &mut ChassisState, ui: &mut Ui<ChassisState>, command: Command) {
    match command {
        Command::ToggleInspector => {
            state.last_command = Some(command);
            workspace::toggle_inspector(ui.widgets(), &state.ids.workspace);
        }
        Command::ToggleOutput => {
            state.last_command = Some(command);
            // The output, not the search or the checks, shows when the pane opens again.
            search::hide(state, ui.widgets());
            checks_panel::hide(state, ui.widgets());
            live::performance::hide(state, ui.widgets());
            output_panel::toggle(ui.widgets(), &state.ids.workspace);
        }
        Command::FindInProject => {
            state.last_command = Some(command);
            checks_panel::hide(state, ui.widgets());
            search::open(state, ui);
        }
        Command::CheckAccessibility => {
            state.last_command = Some(command);
            checks_panel::open(state, ui);
        }
        // A page has no compiler and no second window, so both show the form in the page.
        Command::Run | Command::Preview if web::BROWSER => {
            state.last_command = Some(command);
            preview::open_in_page(state, ui);
        }
        Command::Run => {
            state.last_command = Some(command);
            build::run(state, ui);
        }
        Command::Stop => {
            state.last_command = Some(command);
            build::stop(state);
        }
        Command::PickWidget => {
            state.last_command = Some(command);
            live::pick(state, ui);
        }
        Command::Performance => {
            state.last_command = Some(command);
            live::performance::toggle(state, ui);
        }
        Command::BackendSdl2 | Command::BackendSdl3 => {
            state.last_command = Some(command);

            if let Some(backend) = command.backend() {
                build::backend::choose(state, ui, backend);
            }
        }
        Command::SwitchTab => {
            state.last_command = Some(command);
            state.editor.switch();
            code_view::switched(state, ui);
        }
        Command::ToggleGrid | Command::LargerGrid | Command::SmallerGrid => {
            state.last_command = Some(command);
            change_grid(state, ui.widgets(), command);
        }
        Command::OrphanedHandlers => {
            state.last_command = Some(command);
            orphans::open(state, ui);
        }
        Command::Recipes => {
            state.last_command = Some(command);
            recipe_dialog::open(state, ui);
        }
        Command::ProjectSettings => {
            state.last_command = Some(command);
            project_settings::open(state, ui);
        }
        Command::DebugSettings => {
            state.last_command = Some(command);
            debug_settings::open(state, ui);
        }
        Command::OpenInIde => {
            state.last_command = Some(command);
            open_in_ide::open_code(state, ui);
        }
        Command::DebugInIde => {
            state.last_command = Some(command);
            open_in_ide::debug(state, ui);
        }
        Command::PackageFlatpak => {
            state.last_command = Some(command);
            build::package_flatpak(state, ui);
        }
        Command::FlatpakPermissions => {
            state.last_command = Some(command);
            build::show_permissions(state, ui);
        }
        Command::Preview => {
            state.last_command = Some(command);
            preview::open(state, ui);
        }
        Command::NewFormFromStruct => {
            state.last_command = Some(command);
            from_struct_dialog::open(state, ui);
        }
        Command::ImportForm => {
            state.last_command = Some(command);
            import_dialog::choose(state, ui);
        }
        Command::SuggestLayout => {
            state.last_command = Some(command);
            suggest_layout::run(state, ui);
        }
        Command::New => {
            state.last_command = Some(command);
            confirm_discard(state, ui, choose_new_project);
        }
        // The computer's files are the page's to open; it asks about unsaved changes afterwards.
        Command::Open if web::BROWSER => {
            state.last_command = Some(command);
            web::projects::choose(state);
        }
        #[cfg(feature = "web")]
        Command::DownloadProject => {
            state.last_command = Some(command);
            web::projects::download(state, ui);
        }
        Command::NewFromTemplate => {
            state.last_command = Some(command);
            confirm_discard(state, ui, choose_template);
        }
        Command::Open => {
            state.last_command = Some(command);
            confirm_discard(state, ui, choose_project);
        }
        Command::Save => {
            state.last_command = Some(command);
            save(state, ui);
        }
        Command::Quit => {
            state.last_command = Some(command);
            // Like closing the window: ask to save unsaved changes, then end Chassis.
            confirm_discard(state, ui, quit);
        }
        Command::Undo => {
            state.last_command = Some(command);

            if !code_view::undo(state, ui, command) {
                ui.undo(state);
                resource_commands::sync_history(state, ui);
            }
        }
        Command::Redo => {
            state.last_command = Some(command);

            if !code_view::undo(state, ui, command) {
                ui.redo(state);
                resource_commands::sync_history(state, ui);
            }
        }
        command if command.arrange().is_some() => {
            state.last_command = Some(command);

            if let Some(arrange) = command.arrange() {
                arrange_selection(state, ui, arrange);
            }
        }
        command if history::handles(command) => {
            history::run(state, ui, command);
        }
        command if structure::handles(command) => {
            structure::run(state, ui, command);
        }
        command if layouts::handles(command) => {
            layouts::run(state, ui, command);
        }
        command if resource_commands::handles(command) => {
            resource_commands::run(state, ui, command);
        }
        _ => run_stub(state, ui.widgets(), command),
    }
}

/// Opens a resource in its editor, as a double-click in the project drawer does.  A form opens
/// in the Designer (keeping the editor's active tab, as [`set_open_form`] does) and is selected
/// in the drawer.  A menu opens the [menu editor](menus), a string the [string table
/// editor](strings), an image the [image editor](images), an icon the [icon editor](icons), and a
/// file the [file editor](files), each in place of the Designer and Code tabs; opening a form
/// brings the tabs back.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `kind` - The kind of resource.
/// * `name` - The resource's name in the resource file.
///
/// # Returns
///
/// `true` if a form or a resource editor was opened; `false` for another kind, or a form the
/// resource file does not hold.
pub fn open_resource(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    kind: ResourceKind,
    name: &str,
) -> bool {
    match kind {
        ResourceKind::Menus => {
            menus::open(state, host, Some(name));
            return true;
        }
        ResourceKind::Strings => {
            strings::open(state, host);
            return true;
        }
        ResourceKind::Images => {
            images::open(state, host, Some(name));
            return true;
        }
        ResourceKind::Icons => {
            icons::open(state, host, Some(name));
            return true;
        }
        ResourceKind::Files => {
            files::open(state, host, Some(name));
            return true;
        }
        _ => {}
    }

    if kind != ResourceKind::Forms {
        state.message = format!("{name}: the {} is not available yet", kind.editor());
        refresh(host, state);
        return false;
    }

    let form = state.resources.as_ref().and_then(|file| {
        file.forms
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| OpenForm {
                name: entry.name.clone(),
                widgets: count_widgets(file, entry.root),
            })
    });

    let Some(form) = form else {
        state.message = format!("{name}: no such form");
        refresh(host, state);
        return false;
    };

    state.message.clear();
    close_resource_editors(state);
    set_open_form(state, host, Some(form));
    true
}

/// Closes every resource editor (menus, strings, images, icons, and files), bringing the Designer and Code
/// tabs back on the next refresh.  An edit in progress in the string table is thrown away.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn close_resource_editors(state: &mut ChassisState) {
    strings::close(state);
    images::close(state);
    icons::close(state);
    files::close(state);
    menus::close(state);
}

/// Shows the selection in the status bar, remembers it as the open form's Designer selection,
/// and enables or disables the commands that need a selection.  The designer calls this whenever the selection changes, moves, or is resized.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `selection` - The selected widget; `None` when nothing is selected.
pub fn set_selection(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    selection: Option<Selection>,
) {
    if let Some(views) = state.editor.views_mut() {
        views.designer.selected = selection.as_ref().map(|s| s.name.clone());
    }

    state.status.selection = selection;
    refresh(host, state);
}

/// Tells the commands about the undo history: Undo and Redo are enabled only when there is
/// something to undo or redo.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `can_undo` - There is a change to undo.
/// * `can_redo` - There is an undone change to redo.
pub fn set_history(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    can_undo: bool,
    can_redo: bool,
) {
    state.can_undo = can_undo;
    state.can_redo = can_redo;
    refresh(host, state);
}

/// Writes the state into the window: the title, the status bar's fields, the editor's active tab
/// and its label, and each command's action
/// enabled when it applies ([`Command::applies`]) and disabled otherwise.
///
/// # Arguments
///
/// * `host` - The engine or a `Ui` handle.
/// * `state` - The application state.
pub fn refresh(host: &mut impl CommandHost, state: &ChassisState) {
    host.set_window_title(&state.status.window_title());
    refresh_status(host.widgets(), state);
    assistant_panel::show(host.widgets(), state);
    editor_tabs::show(host.widgets(), &state.ids.editor_tabs, &state.editor);

    let file = state.resources.as_ref();
    let editor_open = file.is_some()
        && (state.strings.open
            || state.images.open
            || state.icons.open
            || state.files.open
            || state.menus.open);

    table::set_hidden(host.widgets(), state.ids.editor_tabs.tabs, editor_open);
    table::set_hidden(host.widgets(), state.ids.editor_tabs.label, editor_open);
    // The Recipes button belongs to the Code tab.
    table::set_hidden(
        host.widgets(),
        state.ids.editor_tabs.recipes,
        !code_view::is_active(state),
    );
    strings::show(
        host.widgets(),
        &state.ids.strings,
        &state.strings,
        file,
        state.designer.language(),
    );
    language_menu::show(
        host.widgets(),
        &state.language_items,
        &file
            .map(crate::project::languages::languages)
            .unwrap_or_default(),
        state.designer.language(),
    );
    images::show(
        host.widgets(),
        &state.ids.images,
        &state.images,
        file,
        state.drawer_selection.as_ref(),
    );
    icons::show(
        host.widgets(),
        &state.ids.icons,
        &state.icons,
        file,
        state.drawer_selection.as_ref(),
    );
    files::show(
        host.widgets(),
        &state.ids.files,
        &state.files,
        file,
        state.drawer_selection.as_ref(),
    );
    menus::show(
        host.widgets(),
        &state.ids.menus,
        &state.menus,
        file,
        state.drawer_selection.as_ref(),
    );
    commands::update_enabled(host, &state.actions, &state.context());
    open_in_ide::show(host, state);
}

/// Shows the grid size in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `grid` - The grid size, in pixels.
pub fn set_grid(state: &mut ChassisState, cache: &mut WidgetCache, grid: u32) {
    state.status.grid = grid;
    refresh_status(cache, state);
}

/// Returns the width a status bar field needs for its text.
///
/// # Arguments
///
/// * `text` - The field's text.
///
/// # Returns
///
/// The width in pixels, the padding and divider included.
pub fn field_width(text: &str) -> u32 {
    text.chars().count() as u32 * CHAR_WIDTH + FIELD_CHROME
}

/// Writes the state's status into the status bar: each field's text and width, then the
/// message in a last field that takes the rest of the bar, so the fields sit on the left as in
/// the mockup.  While the Code tab is active, they describe the code
/// ([`code_view::status_fields`]).  While an assistant is connected, or its changes wait for
/// review, their fields ([`assistant::activity::status_fields`]) go before the last project
/// field, and the bar gains a field for each.  In a browser, the last field says whether the
/// project is kept there ([`web::projects`]).  While a change needs the running application
/// rebuilt, a **Rebuild** field goes right before the message ([`hot_reload`]).
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn refresh_status(cache: &mut WidgetCache, state: &ChassisState) {
    let bar = state.ids.status_bar;
    let Some(bar_width) = cache.get(bar).map(|b| b.get_size().w) else {
        return;
    };
    let code = code_view::status_fields(state);
    let message = if code.is_some() && state.message.is_empty() {
        code_view::READ_ONLY_HINT
    } else {
        &state.message
    };
    let mut fields: Vec<String> = code.unwrap_or_else(|| state.status.fields()).to_vec();
    let last = fields.pop();

    fields.extend(assistant::activity::status_fields(state));
    fields.extend(last);

    if !state.keep.label.is_empty() {
        fields.push(state.keep.label.to_string());
    }

    // Right before the message, which says why.
    fields.extend(hot_reload::status_field(state).map(str::to_string));

    fit_field_count(cache, bar, fields.len() + 1);

    let mut used = 0;

    for (index, text) in fields.iter().enumerate() {
        let width = field_width(text);

        used += width;
        let _ = StatusBar::set_field_width(cache, bar, index, width);
        let _ = StatusBar::set_field_text(cache, bar, index, text);
    }

    // The border takes a pixel on each side.
    let rest = bar_width.saturating_sub(used + 2);

    let _ = StatusBar::set_field_width(cache, bar, fields.len(), rest);
    let _ = StatusBar::set_field_text(cache, bar, fields.len(), message);

    let parts = cache
        .get_as::<StatusBar>(bar)
        .map(StatusBar::fields)
        .unwrap_or_default();

    for part in parts {
        if let Some(text) = cache.get_as_mut::<Text>(part)
            && text.get_color() != SHELL_COLOR
        {
            text.set_color(SHELL_COLOR);
        }
    }
}

/// Adds fields to the end of the status bar, or takes them off, until it has a number of them.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `bar` - The status bar.
/// * `count` - How many fields it should have, the message's included.
fn fit_field_count(cache: &mut WidgetCache, bar: WidgetId, count: usize) {
    let Some(mut have) = cache
        .get_as::<StatusBar>(bar)
        .map(|bar| bar.field_widths().len())
    else {
        return;
    };

    while have < count && StatusBar::add_field(cache, bar, "", 0).is_ok() {
        have += 1;
    }

    while have > count && StatusBar::remove_field(cache, bar, have - 1).is_ok() {
        have -= 1;
    }
}

/// Returns whether the status bar's fields fill it exactly, which they stop doing when the
/// bar is resized.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// `true` if the fields, plus the border, are as wide as the bar.
pub fn status_fits(cache: &WidgetCache, state: &ChassisState) -> bool {
    cache
        .get_as::<StatusBar>(state.ids.status_bar)
        .is_some_and(|bar| bar.field_widths().iter().sum::<u32>() + 2 == bar.get_size().w)
}

/// Filters the widget palette as its search field changes.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `palette` - The widget palette.
fn connect_widget_palette(engine: &mut Engine<ChassisState>, palette: &WidgetPalette) {
    engine.on_text_change(palette.search_field, |state: &mut ChassisState, ui| {
        let text = ui
            .widgets()
            .get_as::<TextField>(state.widget_palette.search_field)
            .map(TextField::text)
            .unwrap_or_default();

        widget_palette::search(ui.widgets(), &mut state.widget_palette, &text);
    });
}

/// Returns a widget registry with every Pushrod widget, as the command-line generator uses.
/// The widget palette lists its types.
///
/// # Returns
///
/// The registry that knows each widget type's events, for generating wiring.
pub fn registry() -> WidgetRegistry {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry
}

/// Returns the registry the design surface and the preview build a form's widgets with: the
/// designer's own, and a plain gray panel in place of each type it does not have, such as a
/// widget the application registers itself.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// The registry.
pub fn registry_for(file: &FormFile) -> WidgetRegistry {
    let mut registry = registry();

    for object in &file.objects {
        if !object.type_name.is_empty() && !registry.contains(&object.type_name) {
            registry.register(object.type_name.clone(), |_| {
                let mut panel = Panel::new();

                panel.set_color(UNKNOWN_COLOR);
                Ok(Box::new(panel))
            });
        }
    }

    registry
}

/// Makes a project the open one: the status bar names its resource file, its first form opens,
/// and the commands that need a project are enabled.  The project starts with nothing to save.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `project` - The project that was created or opened.
pub fn set_project(state: &mut ChassisState, host: &mut impl CommandHost, project: Project) {
    let name = project
        .resource_path()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned());
    let mut resources = project.resource_file().cloned();

    // Derived forms start up to date with their bases, even if a base was changed elsewhere.
    if let Some(file) = resources.as_mut() {
        crate::designer::inheritance::sync(file, None);
    }

    state.inherited = resources
        .as_ref()
        .map(crate::designer::inheritance::Snapshot::of);

    // The log of the project that was open goes with it.
    if assistant::policy::of(state).keep_log == KeepLog::Workspace {
        remember_project(state);
    }

    let form = resources.as_ref().and_then(|file| {
        file.forms.first().map(|entry| OpenForm {
            name: entry.name.clone(),
            widgets: count_widgets(file, entry.root),
        })
    });

    if let Some(parent) = project.root().parent() {
        state.folder = parent.to_path_buf();
    }

    state.vcs = read_vcs(&project, resources.as_ref());
    state.status.branch = state.vcs.as_ref().map(|vcs| vcs.branch.clone());
    project_drawer::show_with(
        host.widgets(),
        &state.ids.project_drawer,
        name.as_deref(),
        resources.as_ref(),
        state.vcs.as_ref(),
    );
    state.resources = resources;
    state.project = Some(project);
    // The IDE's debug configurations follow the project's binary and run settings.  Opening says
    // nothing about them: Debug Settings does.
    let _ = debug_settings::update_configurations(state);
    state.status.resource_file = name;
    state.status.modified = false;
    state.status.selection = None;
    close_resource_editors(state);
    code_view::clear(state);
    set_open_form(state, host, form);

    // The undo history belonged to the project that was open before.
    host.clear_undo();
    resource_commands::sync_history(state, host);

    if let Some(root) = state.project.as_ref().map(|p| p.root().to_path_buf()) {
        let remembered = state.settings.project(&root).cloned();

        state.settings.opened(&root);
        show_recent(host.widgets(), state);

        if let Some(remembered) = remembered {
            if let Some(form) = remembered.form
                && state.editor.form() != Some(form.as_str())
            {
                open_resource(state, host, ResourceKind::Forms, &form);
                state.message.clear();
            }

            if state.editor.select(remembered.tab) {
                code_view::switched(state, host);
            }
        }
    }

    assistant::project_opened(state, host);
}

/// Notes what Chassis remembers about the open project, before another opens or Chassis closes:
/// its open form, its active tab, and the assistant's activity log when the person keeps it with
/// the workspace.
///
/// # Arguments
///
/// * `state` - The application state.
fn remember_project(state: &mut ChassisState) {
    let Some(project) = &state.project else {
        return;
    };
    let keep_log = assistant::policy::of(state).keep_log == KeepLog::Workspace;
    let remembered = ProjectSettings {
        form: state.editor.form().map(str::to_string),
        tab: state.editor.active(),
        log: if keep_log {
            state.assistant.activity.saved()
        } else {
            Vec::new()
        },
    };

    state.settings.set_project(project.root(), remembered);
}

/// Reads a project's Git status.
///
/// # Arguments
///
/// * `project` - The project.
/// * `resources` - The resource file as open, with unsaved edits.
///
/// # Returns
///
/// The branch and the changed resources; `None` outside a Git repository.
pub(crate) fn read_vcs(project: &Project, resources: Option<&FormFile>) -> Option<VcsStatus> {
    vcs::read(project.root(), project.resource_path(), resources)
}

/// Reads the Git status again and redraws the drawer's marks and the status bar's branch, keeping
/// the drawer's selection.  Does nothing outside a Git repository.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn refresh_vcs(state: &mut ChassisState, host: &mut impl CommandHost) {
    let Some(project) = state.project.as_ref() else {
        return;
    };

    state.vcs = read_vcs(project, state.resources.as_ref());
    state.status.branch = state.vcs.as_ref().map(|vcs| vcs.branch.clone());

    if state.vcs.is_none() {
        refresh_status(host.widgets(), state);
        return;
    }

    let selected = project_drawer::selection(host.widgets(), &state.ids.project_drawer);

    project_drawer::show_with(
        host.widgets(),
        &state.ids.project_drawer,
        state.status.resource_file.as_deref(),
        state.resources.as_ref(),
        state.vcs.as_ref(),
    );

    if let Some((kind, name)) = selected {
        project_drawer::select_entry(host.widgets(), &state.ids.project_drawer, kind, &name);
    }

    refresh_status(host.widgets(), state);
}

/// Counts the widgets placed on a form: every object under its root, not the root itself.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
///
/// # Returns
///
/// How many widgets the form has.
pub(crate) fn count_widgets(file: &FormFile, root: u32) -> usize {
    file.children(root)
        .into_iter()
        .map(|child| 1 + count_widgets(file, child))
        .sum()
}

/// Notes whether the resource file has unsaved changes, in the window title and the status bar.
/// The editors call it with `true` after each change, which also reads the Git status again
/// ([`refresh_vcs`]).
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `modified` - There are changes that are not saved.
pub fn set_modified(state: &mut ChassisState, host: &mut impl CommandHost, modified: bool) {
    // Forms derived from the one just changed follow it, and a change to an inherited widget
    // becomes an override.
    if modified {
        crate::designer::inheritance::sync_state(state, host.widgets());
    }

    state.status.modified = modified && state.project.is_some();
    refresh(host, state);

    // Every edit, undo and redo of the resource file passes here, so the Git marks follow it,
    // and so does the running application, when hot reload is Live.
    if state.status.modified {
        refresh_vcs(state, host);
        hot_reload::edited(state, host);
    }
}

/// Saves the open project: writes the resource file and the handler code edited in the Code tab,
/// and regenerates `src/generated/`.  Success
/// clears the unsaved mark; a failure is shown in an alert and the mark stays.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
///
/// # Returns
///
/// `true` if the project was saved.
pub fn save(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> bool {
    // Shipped sample rows follow their files.
    let unread = match (state.project.as_ref(), state.resources.as_mut()) {
        (Some(project), Some(file)) => sample_data::sync_shipped(file, project.root()),
        _ => Vec::new(),
    };
    let (Some(project), Some(file)) = (state.project.as_mut(), state.resources.clone()) else {
        state.message = "Save: no project is open".to_string();
        refresh_status(ui.widgets(), state);
        return false;
    };

    match save_project_with_code(project, file, &code_view::edits(&state.code), &registry()) {
        Ok(_) => {
            code_view::saved(state, ui);
            state.message = format!(
                "Saved {}",
                state.status.resource_file.clone().unwrap_or_default()
            );

            if let Some(problem) = unread.first() {
                state.message = format!("{}; old sample rows kept: {problem}", state.message);
            }

            set_modified(state, ui, false);
            refresh_vcs(state, ui);
            hot_reload::saved(state, ui);
            true
        }
        Err(error) => {
            show_error(state, ui, "The project could not be saved", &error);
            false
        }
    }
}

/// Shows an error in an alert and in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `title` - What failed.
/// * `error` - Why.
pub(crate) fn show_error(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    title: &str,
    error: &dyn std::fmt::Display,
) {
    state.message = format!("{title}: {error}");
    refresh_status(ui.widgets(), state);
    let alert = ui.alert(
        AlertKind::Error,
        title,
        &error.to_string(),
        &["OK"],
        0,
        |_, _, _| {},
    );

    float(ui, alert.id());
}

/// Marks a dialog [`FLOATING`], so the window's column leaves it where it was centered instead
/// of placing it below the status bar.
///
/// # Arguments
///
/// * `ui` - The callback's `Ui` handle.
/// * `dialog` - The dialog just opened: an alert or a file chooser.
pub fn float(ui: &mut Ui<ChassisState>, dialog: WidgetId) {
    if let Some(widget) = ui.widgets().get_mut(dialog) {
        widget.set_layout_params(LayoutParams {
            stretch: FLOATING,
            ..widget.layout_params()
        });
    }
}

/// Runs `next` once nothing unsaved would be lost.  With unsaved changes it first asks, in an
/// alert, whether to save them: **Save** saves and goes on only if the save worked, **Don't
/// Save** goes on, and **Cancel** (or Escape) stays.  While the alert is open, another call does
/// nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `next` - What to do once it is safe: create a project, open one, or close the window.
pub fn confirm_discard<F>(state: &mut ChassisState, ui: &mut Ui<ChassisState>, next: F)
where
    F: FnOnce(&mut ChassisState, &mut Ui<ChassisState>) + 'static,
{
    if state.confirming {
        return;
    }

    if !state.status.modified {
        next(state, ui);
        return;
    }

    let name = state.status.resource_file.clone().unwrap_or_default();

    state.confirming = true;

    let alert = ui.alert(
        AlertKind::Question,
        &format!("Save changes to {name}?"),
        "Your changes are lost if you don't save them.",
        &SAVE_BUTTONS,
        SAVE_CHOICE,
        move |state: &mut ChassisState, ui, choice| {
            state.confirming = false;

            let go_on = match choice {
                SAVE_CHOICE => save(state, ui),
                DISCARD_CHOICE => true,
                _ => false,
            };

            if go_on {
                next(state, ui);
            }
        },
    );

    float(ui, alert.id());
}

/// Asks for the new project's folder with the file chooser (in Save mode: the name typed is the
/// folder to create), then creates the project there and opens it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
pub fn choose_new_project(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    choose_new_project_from(state, ui, Template::Empty);
}

/// Asks which template the new project starts from, then asks for its folder (see
/// [`choose_new_project`]).
///
/// # Arguments
///
/// * `_state` - The application state; not used.
/// * `ui` - The callback's `Ui` handle.
pub fn choose_template(_state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let mut buttons: Vec<&str> = Template::ALL.iter().map(|t| t.label()).collect();

    buttons.push("Cancel");

    let alert = ui.alert(
        AlertKind::Question,
        "New project from a template",
        &TEMPLATE_MESSAGE,
        &buttons,
        0,
        |state: &mut ChassisState, ui, choice| {
            if let Some(template) = Template::ALL.get(choice) {
                choose_new_project_from(state, ui, *template);
            }
        },
    );

    float(ui, alert.id());
}

/// Asks for the new project's folder with the file chooser, then creates the project from a
/// template and opens it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `template` - The project's starting point.
pub fn choose_new_project_from(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    template: Template,
) {
    let chooser = ui.file_chooser(
        FileChooserMode::Save,
        state.folder.clone(),
        "",
        move |state: &mut ChassisState, ui, path| {
            if let Some(path) = path {
                match new_project_from(&path, &registry(), template) {
                    Ok(project) => {
                        state.message = format!("Created {}", path.display());
                        set_project(state, ui, project);
                    }
                    Err(error) => show_error(state, ui, "The project could not be created", &error),
                }
            }
        },
    );

    float(ui, chooser.id());
}

/// Asks for a project's `Cargo.toml` with the file chooser, then opens that project.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
pub fn choose_project(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let chooser = ui.file_chooser(
        FileChooserMode::Open,
        state.folder.clone(),
        OPEN_FILTER,
        |state: &mut ChassisState, ui, path| {
            if let Some(path) = path {
                open_path(state, ui, &path);
            }
        },
    );

    float(ui, chooser.id());
}

/// Opens a project by its folder or its `Cargo.toml`, with an alert if it cannot be opened.  A
/// project that is gone is forgotten, so **Open Recent** stops listing it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
/// * `path` - The project's folder or `Cargo.toml`.
pub fn open_path(state: &mut ChassisState, ui: &mut Ui<ChassisState>, path: &Path) {
    match open_project(path) {
        Ok(project) => {
            state.message = format!("Opened {}", project.root().display());
            set_project(state, ui, project);
        }
        Err(error) => {
            let root = crate::project::io::project_dir(path);

            state.settings.forget(&root);
            show_recent(ui.widgets(), state);
            show_error(state, ui, "The project could not be opened", &error);
        }
    }
}

/// Shows the recent projects in **File ▸ Open Recent**.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show_recent(cache: &mut WidgetCache, state: &ChassisState) {
    settings::show_recent(cache, &state.recent_items, &state.settings.recent);
}

/// Collects what Chassis remembers about the window, the workspace, and the open project, and
/// saves it.  A project that is open keeps its open form and active tab.  Failing to save is
/// not reported: it must not stop Chassis from closing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub fn save_settings(state: &mut ChassisState, cache: &WidgetCache) {
    remember_session(state, cache);

    let _ = state.settings.save();
}

/// Notes in the settings what Chassis remembers about the window, the workspace, and the open
/// project, without saving them.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub(crate) fn remember_session(state: &mut ChassisState, cache: &WidgetCache) {
    state.settings.window = settings::window_size(cache);
    state.settings.layout = Some(settings::capture_layout(cache, &state.ids.workspace));

    remember_project(state);
}

/// Ends Chassis after saving its settings.  It runs once nothing unsaved would be lost.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback's `Ui` handle.
fn quit(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    save_settings(state, ui.widgets());
    ui.quit();
}

/// Restores the last session: the workspace's panes, the Code tab's editor theme, and, if the
/// last project can still be opened, that project with its form and tab.  Run once after
/// [`build()`], with the settings loaded into `state`.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `engine` - The engine.
pub fn restore_session(state: &mut ChassisState, engine: &mut Engine<ChassisState>) {
    if let Some(layout) = state.settings.layout {
        settings::restore_layout(engine.widgets(), &state.ids.workspace, &layout);
    }

    show_recent(engine.widgets(), state);
    code_view::apply_editor_theme(state, engine.widgets());

    let Some(last) = state.settings.last_project.clone() else {
        return;
    };

    match open_project(&last) {
        Ok(project) => {
            set_project(state, engine, project);
            state.message = state.assistant.rules_problem.clone().unwrap_or_default();
            refresh_status(engine.widgets(), state);
        }
        Err(_) => {
            state.settings.forget(&last);
            show_recent(engine.widgets(), state);
        }
    }
}

/// Returns the size the window opens at.
///
/// # Returns
///
/// The size.
pub fn window_size() -> pushrod::geometry::Size {
    size(WINDOW_W, WINDOW_H)
}
