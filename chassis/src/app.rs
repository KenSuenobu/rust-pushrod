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
//!    ├── Toolbar     [New][Open][Save] | [Undo][Redo] | [Run ▶]
//!    ├── SplitView   the workspace: the project drawer, the editor, and the inspector
//!    └── StatusBar   contacts.prsc | ContactDialog · 9 widgets | OkButton (Button) … | Grid 8 px
//! ```
//!
//! Every menu item and tool button is bound to a Pushrod action, one per [`Command`], so a menu
//! item and its tool button are the same command.  **Toggle Inspector** (also **F4**) shows or
//! hides the [workspace](crate::workspace)'s inspector.  Until later issues implement them, the
//! other commands are stubs: running one records it in [`ChassisState::last_command`] and says
//! so in the status bar.
//!
//! The status bar shows a [`StatusInfo`]: the resource file, the open form and its widget count,
//! the selection's name, type, position, and size, and the grid size.  Change it with
//! [`set_resource_file`], [`set_open_form`], [`set_selection`], and [`set_grid`].
//!
//! ```mermaid
//! flowchart LR
//!     menu[Menu item] --> action[Action]
//!     tool[Tool button] --> action
//!     action --> stub[Command stub]
//!     stub --> status[Status bar message]
//!     selection[Selection changes] --> info[StatusInfo]
//!     info --> fields[Status bar fields]
//! ```

use pushrod::action::{Action, ActionId, Shortcut};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EngineEventKind};
use pushrod::geometry::size;
use pushrod::layout::{Align, Alignment, Column, LayoutParams, SizeHint};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::menu::{BAR_HEIGHT, Menu, MenuBar, MenuItem};
use pushrod_widgets::status_bar::{STATUS_BAR_HEIGHT, StatusBar};
use pushrod_widgets::text::Text;
use pushrod_widgets::toolbar::{TOOLBAR_HEIGHT, ToolButtonStyle, Toolbar};

use crate::workspace::{self, WorkspaceIds};

/// The window's title.
pub const TITLE: &str = "Chassis";

/// The window's width when it opens, in pixels.
pub const WINDOW_W: u32 = 1200;

/// The window's height when it opens, in pixels.
pub const WINDOW_H: u32 = 800;

/// The grid size a new form starts with, in pixels.
pub const DEFAULT_GRID: u32 = 8;

/// The icon drawn to the right of **Run** on the toolbar.
pub const RUN_ICON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/run.png");

/// The light gray behind the toolbar and the status bar.
pub const SHELL_COLOR: Color = Color::RGB(235, 235, 235);

/// How many status bar fields describe the project: the resource file, the form, the
/// selection, and the grid.  One more field after them fills the rest of the bar and shows
/// command messages.
pub const STATUS_FIELDS: usize = 4;

/// The estimated width of one character of status bar text, in pixels.
const CHAR_WIDTH: u32 = 8;

/// The space a status bar field adds around its text: the padding on each side and the divider.
const FIELD_CHROME: u32 = 24;

/// Every command in Chassis's menus and toolbar.
///
/// Each one is a Pushrod action.  For now every command is a stub; the issues that implement
/// them (for example 1.4, 2.2, and 6.x) replace the stub with the real work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    /// Creates a project.
    New,
    /// Opens a project.
    Open,
    /// Saves the project.
    Save,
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
    /// Selects every widget on the form.
    SelectAll,
    /// Shows or hides the inspector.
    ToggleInspector,
    /// Switches between the Designer and Code tabs.
    SwitchTab,
    /// Brings the selection in front of the other widgets.
    BringToFront,
    /// Sends the selection behind the other widgets.
    SendToBack,
    /// Aligns the selected widgets.
    Align,
    /// Regenerates the project's generated code.
    GenerateCode,
    /// Checks the project for missing or orphaned handlers.
    CheckProject,
    /// Builds and runs the project.
    Run,
    /// Shows what Chassis is.
    About,
}

impl Command {
    /// Every command, in menu order.
    pub const ALL: [Command; 19] = [
        Command::New,
        Command::Open,
        Command::Save,
        Command::Undo,
        Command::Redo,
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::Delete,
        Command::SelectAll,
        Command::ToggleInspector,
        Command::SwitchTab,
        Command::BringToFront,
        Command::SendToBack,
        Command::Align,
        Command::GenerateCode,
        Command::CheckProject,
        Command::Run,
        Command::About,
    ];

    /// Returns the command's label, as the menu and the toolbar show it.
    ///
    /// # Returns
    ///
    /// The label.
    pub fn label(self) -> &'static str {
        match self {
            Command::New => "New",
            Command::Open => "Open",
            Command::Save => "Save",
            Command::Undo => "Undo",
            Command::Redo => "Redo",
            Command::Cut => "Cut",
            Command::Copy => "Copy",
            Command::Paste => "Paste",
            Command::Delete => "Delete",
            Command::SelectAll => "Select All",
            Command::ToggleInspector => "Toggle Inspector",
            Command::SwitchTab => "Switch Tab",
            Command::BringToFront => "Bring to Front",
            Command::SendToBack => "Send to Back",
            Command::Align => "Align",
            Command::GenerateCode => "Generate Code",
            Command::CheckProject => "Check Project",
            Command::Run => "Run",
            Command::About => "About Chassis",
        }
    }
}

/// One entry in a menu: a command, or a separator line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEntry {
    /// A command's item.
    Item(Command),
    /// A separator line.
    Separator,
}

/// The menu bar: each menu's title and its entries, left to right.
pub const MENUS: [(&str, &[MenuEntry]); 7] = {
    use Command::*;
    use MenuEntry::{Item, Separator};

    [
        ("File", &[Item(New), Item(Open), Item(Save)]),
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
                Separator,
                Item(SelectAll),
            ],
        ),
        ("View", &[Item(ToggleInspector), Item(SwitchTab)]),
        (
            "Form",
            &[Item(BringToFront), Item(SendToBack), Separator, Item(Align)],
        ),
        ("Project", &[Item(GenerateCode), Item(CheckProject)]),
        ("Run", &[Item(Run)]),
        ("Help", &[Item(About)]),
    ]
};

/// The toolbar: groups of commands, with a separator line between groups.
pub const TOOLBAR: [&[Command]; 3] = [
    &[Command::New, Command::Open, Command::Save],
    &[Command::Undo, Command::Redo],
    &[Command::Run],
];

/// The form open in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenForm {
    /// The form's name, such as `ContactDialog`.
    pub name: String,
    /// How many widgets the form has.
    pub widgets: usize,
}

/// The selected widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// The widget's name, such as `OkButton`.
    pub name: String,
    /// The widget's type, such as `Button`.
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
    /// The open form; `None` when no form is open.
    pub form: Option<OpenForm>,
    /// The selected widget; `None` when nothing is selected.
    pub selection: Option<Selection>,
    /// The grid size, in pixels.
    pub grid: u32,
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
            form: None,
            selection: None,
            grid: DEFAULT_GRID,
        }
    }
}

impl StatusInfo {
    /// Returns the text of the status bar's four fields, left to right.
    ///
    /// # Returns
    ///
    /// The resource file (`contacts.prsc`), the form (`ContactDialog · 9 widgets`), the
    /// selection (`OkButton (Button)  x 320  y 230  90 × 28`), and the grid (`Grid 8 px`).
    pub fn fields(&self) -> [String; STATUS_FIELDS] {
        let resource = self
            .resource_file
            .clone()
            .unwrap_or_else(|| "No project".to_string());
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
                format!(
                    "{} ({})  x {}  y {}  {} × {}",
                    s.name, s.type_name, s.x, s.y, s.width, s.height
                )
            },
        );

        [resource, form, selection, format!("Grid {} px", self.grid)]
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
    /// The status bar.
    pub status_bar: WidgetId,
}

/// Chassis's application state.
#[derive(Debug, Clone)]
pub struct ChassisState {
    /// The window's widgets.
    pub ids: WindowIds,
    /// The action behind each command, in [`Command::ALL`] order.
    pub actions: Vec<(Command, ActionId)>,
    /// What the status bar describes.
    pub status: StatusInfo,
    /// The last command run, from a menu, the toolbar, or a shortcut.
    pub last_command: Option<Command>,
    /// The message in the status bar's last field; empty for none.
    pub message: String,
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
/// [workspace](crate::workspace), and the status bar, with one action per command.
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

    let actions: Vec<(Command, ActionId)> = Command::ALL
        .iter()
        .map(|&command| {
            let mut action = Action::new(command.label());

            match command {
                Command::Run => action = action.icon(RUN_ICON),
                Command::ToggleInspector => {
                    action = action.shortcut(Shortcut::new(
                        workspace::INSPECTOR_KEY,
                        workspace::INSPECTOR_MODIFIERS,
                    ));
                }
                _ => {}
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
        root.set_layout(Box::new(Column::new()));
    }

    let menu_bar = add_menu_bar(engine, width, &action_of);
    let toolbar = add_toolbar(engine, width, &action_of);

    let workspace = workspace::build(engine);

    let mut status = StatusBar::new().size(width, STATUS_BAR_HEIGHT);

    for _ in 0..=STATUS_FIELDS {
        status = status.field("", 0);
    }

    status.set_color(SHELL_COLOR);
    fill_width(&mut status);

    let status_bar = engine.add_widget(status);

    let state = ChassisState {
        ids: WindowIds {
            menu_bar,
            toolbar,
            workspace,
            status_bar,
        },
        actions,
        status: StatusInfo::default(),
        last_command: None,
        message: String::new(),
    };

    refresh_status(engine.widgets(), &state);

    for &(command, action) in &state.actions {
        engine.on_action(action, move |state: &mut ChassisState, ui| {
            if command == Command::ToggleInspector {
                state.last_command = Some(command);
                workspace::toggle_inspector(ui.widgets(), &state.ids.workspace);
            } else {
                run_stub(state, ui.widgets(), command);
            }
        });
    }

    // The last field fills the bar, so it follows the bar's width each time the window's column
    // is laid out again (when the window is resized).
    engine.on_engine_event_filtered(
        &[EngineEventKind::LayoutChanged],
        |state: &mut ChassisState, ui, event| {
            if let EngineEvent::LayoutChanged { container } = event
                && *container == ROOT_WIDGET_ID
                && !status_fits(ui.widgets(), state)
            {
                refresh_status(ui.widgets(), state);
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
/// The menu bar's ID.
fn add_menu_bar(
    engine: &mut Engine<ChassisState>,
    width: u32,
    action_of: &dyn Fn(Command) -> Option<ActionId>,
) -> WidgetId {
    let mut bar = MenuBar::new().size(width, BAR_HEIGHT);

    for (title, entries) in MENUS {
        let mut menu = Menu::new(title);

        for entry in entries {
            menu = match entry {
                MenuEntry::Item(command) => menu.item(MenuItem::new(command.label())),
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

    for ((_, entries), menu) in MENUS.iter().zip(menus) {
        let items = engine
            .widgets()
            .get_as::<Menu>(menu)
            .map(Menu::items)
            .unwrap_or_default();

        for (entry, item) in entries.iter().zip(items) {
            if let MenuEntry::Item(command) = entry
                && let Some(action) = action_of(*command)
            {
                engine.bind_widget(action, item);
            }
        }
    }

    bar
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

/// Shows a resource file in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `name` - The resource file's name; `None` when no project is open.
pub fn set_resource_file(state: &mut ChassisState, cache: &mut WidgetCache, name: Option<&str>) {
    state.status.resource_file = name.map(str::to_string);
    refresh_status(cache, state);
}

/// Shows the open form in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `form` - The open form; `None` when no form is open.
pub fn set_open_form(state: &mut ChassisState, cache: &mut WidgetCache, form: Option<OpenForm>) {
    state.status.form = form;
    refresh_status(cache, state);
}

/// Shows the selection in the status bar.  The designer calls this whenever the selection
/// changes, moves, or is resized.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `selection` - The selected widget; `None` when nothing is selected.
pub fn set_selection(
    state: &mut ChassisState,
    cache: &mut WidgetCache,
    selection: Option<Selection>,
) {
    state.status.selection = selection;
    refresh_status(cache, state);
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
/// the mockup.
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
    let fields = state.status.fields();
    let mut used = 0;

    for (index, text) in fields.iter().enumerate() {
        let width = field_width(text);

        used += width;
        let _ = StatusBar::set_field_width(cache, bar, index, width);
        let _ = StatusBar::set_field_text(cache, bar, index, text);
    }

    // The border takes a pixel on each side.
    let rest = bar_width.saturating_sub(used + 2);

    let _ = StatusBar::set_field_width(cache, bar, STATUS_FIELDS, rest);
    let _ = StatusBar::set_field_text(cache, bar, STATUS_FIELDS, &state.message);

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

/// Returns the size the window opens at.
///
/// # Returns
///
/// The size.
pub fn window_size() -> pushrod::geometry::Size {
    size(WINDOW_W, WINDOW_H)
}
