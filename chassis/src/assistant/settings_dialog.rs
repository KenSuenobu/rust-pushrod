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

//! # The settings dialog
//!
//! **Tools ▸ Assistant ▸ Settings…** opens Chassis's settings on their **Assistant** page: one
//! row for each of the [assistant settings](super::settings).  The other pages say where their
//! settings are, which is in the menus.  The dialog is built once, hidden, with the window, and
//! opened as a modal dialog:
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── pages     ListView       General, Designer, Code, Build, Assistant
//!    ├── heading   Text           the page's name
//!    ├── page      Panel          the Assistant page: a label, a mark, and a control on each row
//!    ├── elsewhere Text           what the other pages say
//!    ├── restore   Button         Restore Defaults
//!    ├── cancel    Button         Cancel  (Escape)
//!    └── ok        Button         OK      (Return)
//! ```
//!
//! The controls change a draft; **OK** keeps it and **Cancel** drops it.  A change that lowers a
//! [`Protection`] asks first and says what becomes possible, and its row is marked `!` for as
//! long as it is lower than the default.
//!
//! ```mermaid
//! flowchart LR
//!     control[A control changes] --> lower{Lowers a protection?}
//!     lower -->|no| draft[Draft]
//!     lower -->|yes| ask[Alert: what becomes possible]
//!     ask -->|go on| draft
//!     ask -->|Cancel| back[The control goes back]
//!     restore[Restore Defaults] --> draft
//!     draft -->|OK| save[Settings saved, server follows]
//! ```

use std::net::{IpAddr, SocketAddr};
use std::path::{Component, PathBuf};

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::{Engine, Ui};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point};
use pushrod::paint::TextJustify;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::separator::Separator;
use pushrod_widgets::spin_box::SpinBox;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use super::settings::{
    AssistantSettings, ConfirmDestructive, DEFAULT_ADDRESS, KeepLog, MAX_CALLS_RANGE,
    MAX_PICTURE_RANGE, Protection, ReviewChanges, ToolGroup, Validation,
};
use super::{allow_connections, ask_dialog, endpoint, panel, policy, request_connections};
use crate::app::{self, ChassisState, SHELL_COLOR};
use crate::name_prompt::{self, NamePromptIds, add_behavior};

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 760;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 590;

/// The pages, in the order the list shows them.
pub const PAGES: [&str; 5] = ["General", "Designer", "Code", "Build", "Assistant"];

/// The position of the **Assistant** page in [`PAGES`].
pub const ASSISTANT_PAGE: usize = 4;

/// What each page before the **Assistant** page says.
const ELSEWHERE: [&str; ASSISTANT_PAGE] = [
    "The language is in View ▸ Preview Language.",
    "The grid is in the View menu: Show Grid, Larger Grid, and Smaller Grid.",
    "The editor's colors are in View ▸ Editor Theme.",
    "The backend a build uses is in the Run menu.",
];

/// The note at the bottom of the page.
pub const NOTE: &str = "A project's own settings can tighten these, never loosen them.";

/// The note while a setting is marked.
pub const MARKED_NOTE: &str = "A project's own settings can tighten these, never loosen them.  ! protects less than the default.";

/// The mark beside a setting that protects less than its default.
pub const MARK: &str = "!";

/// The color of the note.
const NOTE_COLOR: Color = Color::RGB(90, 90, 90);

/// The color of the line above the note.
const LINE_COLOR: Color = Color::RGB(200, 200, 200);

/// The height of the title strip, in pixels.
const TITLE_H: u32 = 25;

/// Where the labels, and everything right of the page list, begin, in pixels.
const LABEL_X: i32 = 180;

/// Where the marks begin, in pixels.
const MARK_X: i32 = 456;

/// Where the controls begin, in pixels.
const CONTROL_X: i32 = 470;

/// Where the second column of check boxes and the second limit begin, in pixels.
const SECOND_X: i32 = 600;

/// The top of the first row, in pixels.
const ROWS_Y: i32 = 70;

/// The distance between rows, in pixels.
const ROW_H: i32 = 30;

/// The distance between rows of tool check boxes, in pixels.
const TOOL_ROW_H: i32 = 24;

/// The size of a choice, in pixels.
const CHOICE: (u32, u32) = (200, 24);

/// The first option of **Folders the tools can reach**.
pub const PROJECT_FOLDER: &str = "Project folder";

/// The first option of **Commands the build tool may run**.
pub const PROJECT_BUILD: &str = "The project's build";

/// The first option of **Listen on**.
pub const THIS_COMPUTER: &str = "This computer only";

/// A setting whose value is typed in the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typed {
    /// The folders the tools can reach besides the project's.
    Folders,
    /// The commands the `build` tool may run besides the project's build.
    Commands,
    /// The address and port to listen on.
    Address,
}

impl Typed {
    /// Returns the options the setting's choice shows.
    ///
    /// # Arguments
    ///
    /// * `settings` - The settings shown.
    ///
    /// # Returns
    ///
    /// The options, and the position of the selected one.  The default is first and the one that
    /// opens the prompt last; a value typed earlier is between them.
    fn options(self, settings: &AssistantSettings) -> (Vec<String>, usize) {
        let more = |what: &str, count: usize| (count > 0).then(|| format!("{what} + {count} more"));
        let (default, typed, choose) = match self {
            Typed::Folders => (
                PROJECT_FOLDER,
                more(PROJECT_FOLDER, settings.folders.len()),
                "Choose folders…",
            ),
            Typed::Commands => (
                PROJECT_BUILD,
                more(PROJECT_BUILD, settings.commands.len()),
                "Choose commands…",
            ),
            Typed::Address => (
                THIS_COMPUTER,
                (settings.address != DEFAULT_ADDRESS || settings.port != 0)
                    .then(|| address_text(settings)),
                "Choose an address…",
            ),
        };
        let selected = usize::from(typed.is_some());
        let options = std::iter::once(default.to_string())
            .chain(typed)
            .chain([choose.to_string()])
            .collect();

        (options, selected)
    }

    /// Returns the prompt's title.
    ///
    /// # Returns
    ///
    /// The title, which says how to type the value.
    fn title(self) -> &'static str {
        match self {
            Typed::Folders => "More folders to read, separated by ;",
            Typed::Commands => "More commands to run, separated by ;",
            Typed::Address => "Address and port, such as 127.0.0.1:47821",
        }
    }

    /// Returns the value as the prompt shows it.
    ///
    /// # Arguments
    ///
    /// * `settings` - The settings shown.
    ///
    /// # Returns
    ///
    /// The text.
    fn text(self, settings: &AssistantSettings) -> String {
        match self {
            Typed::Folders => settings
                .folders
                .iter()
                .map(|folder| folder.display().to_string())
                .collect::<Vec<_>>()
                .join("; "),
            Typed::Commands => settings.commands.join("; "),
            Typed::Address => address_text(settings),
        }
    }

    /// Returns the settings with the value back at its default.
    ///
    /// # Arguments
    ///
    /// * `settings` - The settings shown.
    ///
    /// # Returns
    ///
    /// The settings.
    fn cleared(self, settings: &AssistantSettings) -> AssistantSettings {
        let mut settings = settings.clone();

        match self {
            Typed::Folders => settings.folders.clear(),
            Typed::Commands => settings.commands.clear(),
            Typed::Address => (settings.address, settings.port) = (DEFAULT_ADDRESS, 0),
        }

        settings
    }

    /// Returns the settings with the value typed.
    ///
    /// # Arguments
    ///
    /// * `settings` - The settings shown.
    /// * `text` - What was typed.
    ///
    /// # Returns
    ///
    /// The settings.
    ///
    /// # Errors
    ///
    /// Why the text can't be used.
    fn typed(self, settings: &AssistantSettings, text: &str) -> Result<AssistantSettings, String> {
        let mut settings = self.cleared(settings);
        let parts = text.split(';').map(str::trim).filter(|p| !p.is_empty());

        match self {
            Typed::Folders => {
                for part in parts {
                    let folder = PathBuf::from(part);

                    if !folder.is_absolute() {
                        return Err(format!("{part} is not a whole path"));
                    }

                    if folder.components().any(|c| c == Component::ParentDir) {
                        return Err(format!("{part} can't have .. in it"));
                    }

                    if !settings.folders.contains(&folder) {
                        settings.folders.push(folder);
                    }
                }
            }
            Typed::Commands => {
                for part in parts {
                    if !settings.commands.iter().any(|command| command == part) {
                        settings.commands.push(part.to_string());
                    }
                }
            }
            Typed::Address => {
                (settings.address, settings.port) = parse_address(text)
                    .ok_or("Type an address and a port, such as 127.0.0.1:47821")?;
            }
        }

        Ok(settings)
    }
}

/// Writes the address and port to listen on.
///
/// # Arguments
///
/// * `settings` - The settings.
///
/// # Returns
///
/// The address, with the port unless a free one is taken.
fn address_text(settings: &AssistantSettings) -> String {
    match settings.port {
        0 => settings.address.to_string(),
        port => SocketAddr::new(settings.address, port).to_string(),
    }
}

/// Reads an address, with or without a port.
///
/// # Arguments
///
/// * `text` - The text, such as `127.0.0.1:47821` or `::1`.
///
/// # Returns
///
/// The address and the port, 0 when there is none; `None` for anything else.
fn parse_address(text: &str) -> Option<(IpAddr, u16)> {
    let text = text.trim();

    text.parse::<SocketAddr>()
        .map(|address| (address.ip(), address.port()))
        .or_else(|_| text.parse::<IpAddr>().map(|address| (address, 0)))
        .ok()
}

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsDialogIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The list of pages.
    pub pages: WidgetId,
    /// The shown page's name.
    pub heading: WidgetId,
    /// The **Assistant** page.
    pub page: WidgetId,
    /// What the other pages say.
    pub elsewhere: WidgetId,
    /// **Allow assistants to connect**.
    pub allow: WidgetId,
    /// **Review changes before applying**.
    pub review: WidgetId,
    /// **Confirm destructive actions**.
    pub confirm: WidgetId,
    /// **Group each turn as one undo step**.
    pub group: WidgetId,
    /// **Validate against the widget registry**.
    pub validation: WidgetId,
    /// **Folders the tools can reach**.
    pub folders: WidgetId,
    /// **Commands the build tool may run**.
    pub commands: WidgetId,
    /// **Listen on**.
    pub address: WidgetId,
    /// **Require the token**.
    pub token: WidgetId,
    /// **Show the connected indicator**.
    pub indicator: WidgetId,
    /// **Keep the activity log**.
    pub log: WidgetId,
    /// **Tools offered**: a check box for each of [`ToolGroup::ALL`].
    pub tools: [WidgetId; ToolGroup::ALL.len()],
    /// The most calls a turn makes.
    pub max_calls: WidgetId,
    /// The longest side of a picture.
    pub max_picture: WidgetId,
    /// The mark of each of [`Protection::ALL`].
    pub marks: [WidgetId; Protection::ALL.len()],
    /// The note at the bottom of the page.
    pub note: WidgetId,
    /// The **Restore Defaults** button.
    pub restore: WidgetId,
    /// The **Cancel** button.
    pub cancel: WidgetId,
    /// The **OK** button.
    pub ok: WidgetId,
    /// The prompt that folders, commands, and an address are typed in.
    pub prompt: NamePromptIds,
}

/// Returns the top of a row of the **Assistant** page, inside the page.
///
/// # Arguments
///
/// * `row` - The row's number.
///
/// # Returns
///
/// Its top, in pixels.
const fn row_y(row: i32) -> i32 {
    row * ROW_H
}

/// Returns the row a protection's setting is on.
///
/// # Arguments
///
/// * `protection` - The protection.
///
/// # Returns
///
/// The row's number.
fn row_of(protection: Protection) -> i32 {
    match protection {
        Protection::Review => 1,
        Protection::Confirm => 2,
        Protection::Folders => 5,
        Protection::Commands => 6,
        Protection::Address => 7,
        Protection::Token => 8,
        Protection::Indicator => 9,
    }
}

/// Adds a line of text in the dialog's color.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `parent` - The widget it goes in.
/// * `text` - The text, styled.
/// * `bounds` - Where it goes.
///
/// # Returns
///
/// Its ID.
fn add_text<S: 'static>(
    engine: &mut Engine<S>,
    parent: WidgetId,
    text: Text,
    bounds: Rect,
) -> WidgetId {
    let mut text = text.at(bounds.x, bounds.y).size(bounds.w, bounds.h);

    text.set_color(SHELL_COLOR);
    engine.add_child_widget(parent, text)
}

/// Adds a check box without a border around it.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `parent` - The widget it goes in.
/// * `label` - Its label; empty when the row has one.
/// * `bounds` - Where it goes.
///
/// # Returns
///
/// Its ID.
fn add_check<S: 'static>(
    engine: &mut Engine<S>,
    parent: WidgetId,
    label: &str,
    bounds: Rect,
) -> WidgetId {
    let mut check = CheckBox::new(label)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    check.set_color(SHELL_COLOR);
    engine.add_child_widget(parent, check)
}

/// Adds a choice to a row of the page.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `page` - The page.
/// * `row` - The row's number.
/// * `options` - Its options.
///
/// # Returns
///
/// Its ID.
fn add_choice<S: 'static>(
    engine: &mut Engine<S>,
    page: WidgetId,
    row: i32,
    options: Vec<String>,
) -> WidgetId {
    let choice = ChoiceButton::new(options)
        .at(CONTROL_X - LABEL_X, row_y(row))
        .size(CHOICE.0, CHOICE.1)
        .select(0);

    engine.add_child_widget(page, choice)
}

/// Adds a limit: a number box and what it counts.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `page` - The page.
/// * `x` - Its left edge, in pixels.
/// * `y` - Its top, in pixels.
/// * `range` - The least and the most.
/// * `unit` - What it counts.
///
/// # Returns
///
/// The number box's ID.
fn add_limit<S: 'static>(
    engine: &mut Engine<S>,
    page: WidgetId,
    x: i32,
    y: i32,
    range: (u32, u32),
    unit: &str,
) -> WidgetId {
    let spin = SpinBox::new(f64::from(range.0), f64::from(range.1))
        .at(x, y)
        .size(70, 24)
        .step(1.0)
        .decimals(0);
    let id = engine.add_child_widget(page, spin);

    add_text(
        engine,
        page,
        Text::new(unit),
        Rect::new(x + 76, y + 2, 80, 20),
    );
    id
}

/// Builds the dialog and its prompt, hidden, as children of the window's root.  The caller marks
/// both floating so the window's layout leaves them where [`open`] puts them.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The dialog's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> SettingsDialogIds {
    let mut dialog = Panel::new().size(DIALOG_W, DIALOG_H);

    dialog.set_color(SHELL_COLOR);
    dialog.set_hidden(true);

    let root = engine.add_widget(dialog);
    let mut title = Text::new("Settings")
        .justify(TextJustify::Center)
        .at(1, 1)
        .size(DIALOG_W - 2, TITLE_H - 1);

    title.set_color(Color::WHITE);
    engine.add_child_widget(root, title);
    engine.add_child_widget(
        root,
        Separator::horizontal(DIALOG_W)
            .at(0, TITLE_H as i32)
            .line_color(Color::BLACK),
    );

    let mut pages = ListView::new(VecModel::new(PAGES))
        .at(10, 36)
        .size(150, 102)
        .row_height(20);

    pages.select(ASSISTANT_PAGE);

    let pages = engine.add_child_widget(root, pages);
    let line = (DIALOG_W as i32 - LABEL_X - 20) as u32;
    let heading = add_text(
        engine,
        root,
        Text::new(PAGES[ASSISTANT_PAGE]).font(Font::default().with_size(18)),
        Rect::new(LABEL_X, 34, line, 26),
    );
    let mut elsewhere = Text::new("");

    elsewhere.set_hidden(true);

    let elsewhere = add_text(
        engine,
        root,
        elsewhere,
        Rect::new(LABEL_X, ROWS_Y + 2, line, 20),
    );
    let buttons_y = DIALOG_H as i32 - 42;
    let mut page = Panel::new()
        .at(LABEL_X, ROWS_Y)
        .size(line, (buttons_y - ROWS_Y - 6) as u32);

    page.set_color(SHELL_COLOR);

    let page = engine.add_child_widget(root, page);

    for (row, label) in [
        "Allow assistants to connect",
        "Review changes before applying",
        "Confirm destructive actions",
        "Group each turn as one undo step",
        "Validate against the widget registry",
        "Folders the tools can reach",
        "Commands the build tool may run",
        "Listen on",
        "Require the token",
        "Show the connected indicator",
        "Keep the activity log",
        "Tools offered",
    ]
    .into_iter()
    .enumerate()
    {
        add_text(
            engine,
            page,
            Text::new(label),
            Rect::new(0, row_y(row as i32) + 2, 270, 20),
        );
    }

    let labels = |all: Vec<&'static str>| all.into_iter().map(str::to_string).collect::<Vec<_>>();
    let x = CONTROL_X - LABEL_X;
    let check = |engine: &mut Engine<S>, row: i32| {
        add_check(engine, page, "", Rect::new(x, row_y(row), 24, 24))
    };
    let defaults = AssistantSettings::default();
    let allow = check(engine, 0);
    let review = add_choice(
        engine,
        page,
        1,
        labels(ReviewChanges::ALL.iter().map(|c| c.label()).collect()),
    );
    let confirm = add_choice(
        engine,
        page,
        2,
        labels(ConfirmDestructive::ALL.iter().map(|c| c.label()).collect()),
    );
    let group = check(engine, 3);
    let validation = add_choice(
        engine,
        page,
        4,
        labels(Validation::ALL.iter().map(|c| c.label()).collect()),
    );
    let folders = add_choice(engine, page, 5, Typed::Folders.options(&defaults).0);
    let commands = add_choice(engine, page, 6, Typed::Commands.options(&defaults).0);
    let address = add_choice(engine, page, 7, Typed::Address.options(&defaults).0);
    let token = check(engine, 8);
    let indicator = check(engine, 9);
    let log = add_choice(
        engine,
        page,
        10,
        labels(KeepLog::ALL.iter().map(|c| c.label()).collect()),
    );
    let tools_y = row_y(11);
    let tools = std::array::from_fn(|index| {
        let (column, row) = (index as i32 % 2, index as i32 / 2);
        let left = if column == 0 { x } else { SECOND_X - LABEL_X };

        add_check(
            engine,
            page,
            ToolGroup::ALL[index].label(),
            Rect::new(left, tools_y + row * TOOL_ROW_H, 126, 24),
        )
    });
    let limits_y = tools_y + 3 * TOOL_ROW_H + 6;

    add_text(
        engine,
        page,
        Text::new("Limits: calls a turn, picture size"),
        Rect::new(0, limits_y + 2, 270, 20),
    );

    let max_calls = add_limit(engine, page, x, limits_y, MAX_CALLS_RANGE, "calls");
    let max_picture = add_limit(
        engine,
        page,
        SECOND_X - LABEL_X,
        limits_y,
        MAX_PICTURE_RANGE,
        "px",
    );
    let marks = Protection::ALL.map(|protection| {
        let bounds = Rect::new(MARK_X - LABEL_X, row_y(row_of(protection)) + 2, 10, 20);

        add_text(engine, page, Text::new(""), bounds)
    });
    let line_y = limits_y + ROW_H;

    engine.add_child_widget(
        page,
        Separator::horizontal(line)
            .at(0, line_y)
            .line_color(LINE_COLOR),
    );

    let note = add_text(
        engine,
        page,
        Text::new(NOTE)
            .font(Font::default().with_size(12))
            .font_color(NOTE_COLOR),
        Rect::new(0, line_y + 6, line, 20),
    );
    let button = |engine: &mut Engine<S>, label: &str, bounds: Rect| {
        let button = Button::new(label)
            .at(bounds.x, bounds.y)
            .size(bounds.w, bounds.h);

        engine.add_child_widget(root, button)
    };
    let restore = button(
        engine,
        "Restore Defaults",
        Rect::new(LABEL_X, buttons_y, 140, 26),
    );
    let cancel = button(engine, "Cancel", Rect::new(570, buttons_y, 80, 26));
    // OK is the default button: its ring reaches outside its face.
    let ok = button(
        engine,
        "OK",
        default_button_bounds(Rect::new(660, buttons_y, 80, 26)),
    );

    add_behavior(
        engine.widgets(),
        ok,
        Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    SettingsDialogIds {
        root,
        pages,
        heading,
        page,
        elsewhere,
        allow,
        review,
        confirm,
        group,
        validation,
        folders,
        commands,
        address,
        token,
        indicator,
        log,
        tools,
        max_calls,
        max_picture,
        marks,
        note,
        restore,
        cancel,
        ok,
        // After the dialog, so it is drawn over it.
        prompt: name_prompt::build(engine),
    }
}

/// Changes a line of text.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The text.
/// * `text` - What it says.
fn set_line(cache: &mut WidgetCache, id: WidgetId, text: &str) {
    if let Some(label) = cache.get_as_mut::<Text>(id) {
        label.set_text(text.to_string());
    }
}

/// Selects one of a choice's options.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `choice` - The choice.
/// * `index` - The option.
fn select(cache: &mut WidgetCache, choice: WidgetId, index: usize) {
    if let Some(button) = cache.get_as_mut::<ChoiceButton>(choice) {
        button.set_selected(Some(index));
    }
}

/// Returns a choice's selected option.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `choice` - The choice.
///
/// # Returns
///
/// Its position; the first when none is selected.
fn selected(cache: &WidgetCache, choice: WidgetId) -> usize {
    cache
        .get_as::<ChoiceButton>(choice)
        .and_then(ChoiceButton::selected)
        .unwrap_or(0)
}

/// Shows a setting typed in the prompt: its choice gets the options that go with its value.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `choice` - The setting's choice.
/// * `typed` - The setting.
/// * `settings` - The settings shown.
fn show_typed(
    cache: &mut WidgetCache,
    choice: WidgetId,
    typed: Typed,
    settings: &AssistantSettings,
) {
    let (options, index) = typed.options(settings);
    let shown = cache
        .get_as::<ChoiceButton>(choice)
        .map(|button| button.texts().to_vec())
        .unwrap_or_default();

    if shown != options {
        for _ in &shown {
            let _ = ChoiceButton::remove_item(cache, choice, 0);
        }

        for option in options {
            let _ = ChoiceButton::add_item(cache, choice, option);
        }
    }

    select(cache, choice, index);
}

/// Shows the draft in the dialog: every control, the marks, and the shown page.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub fn show(state: &ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.assistant_settings;
    let draft = &state.assistant.draft;

    for (id, checked) in [
        (ids.allow, draft.allow_connections),
        (ids.group, draft.group_turns),
        (ids.token, draft.require_token),
        (ids.indicator, draft.show_indicator),
    ]
    .into_iter()
    .chain(
        ids.tools
            .into_iter()
            .zip(ToolGroup::ALL.iter().map(|&g| draft.tool_groups.has(g))),
    ) {
        if let Some(check) = cache.get_as_mut::<CheckBox>(id) {
            check.set_checked(checked);
        }
    }

    // Each choice lists its enum's options in order.
    select(cache, ids.review, draft.review_changes as usize);
    select(cache, ids.confirm, draft.confirm_destructive as usize);
    select(cache, ids.validation, draft.validation as usize);
    select(cache, ids.log, draft.keep_log as usize);
    show_typed(cache, ids.folders, Typed::Folders, draft);
    show_typed(cache, ids.commands, Typed::Commands, draft);
    show_typed(cache, ids.address, Typed::Address, draft);

    for (id, value) in [
        (ids.max_calls, draft.max_calls),
        (ids.max_picture, draft.max_picture),
    ] {
        if let Some(spin) = cache.get_as_mut::<SpinBox>(id) {
            spin.set_value(f64::from(value));
        }
    }

    let defaults = AssistantSettings::default();
    let lowered = Protection::ALL.map(|protection| protection.lowered(&defaults, draft));

    for (id, lowered) in ids.marks.into_iter().zip(lowered) {
        set_line(cache, id, if lowered { MARK } else { "" });
    }

    set_line(
        cache,
        ids.note,
        if lowered.contains(&true) {
            MARKED_NOTE
        } else {
            NOTE
        },
    );
    show_page(state, cache);
}

/// Shows the page selected in the list.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn show_page(state: &ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.assistant_settings;
    let page = cache
        .get_as::<ListView>(ids.pages)
        .and_then(|list| list.selected_rows().first().copied())
        .unwrap_or(ASSISTANT_PAGE);

    set_line(cache, ids.heading, PAGES[page]);
    set_line(
        cache,
        ids.elsewhere,
        ELSEWHERE.get(page).copied().unwrap_or_default(),
    );

    for (id, hidden) in [
        (ids.page, page != ASSISTANT_PAGE),
        (ids.restore, page != ASSISTANT_PAGE),
        (ids.elsewhere, page == ASSISTANT_PAGE),
    ] {
        if let Some(widget) = cache.get_mut(id) {
            widget.set_hidden(hidden);
        }
    }
}

/// Opens the dialog on its **Assistant** page, in the middle of the window.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let ids = state.ids.assistant_settings;
    let window = ui
        .widgets()
        .get(ROOT_WIDGET_ID)
        .map_or_else(app::window_size, |root| root.get_size());

    if let Some(root) = ui.widgets().get_mut(ids.root) {
        root.set_origin(point(
            (window.w.saturating_sub(DIALOG_W) / 2) as i32,
            (window.h.saturating_sub(DIALOG_H) / 3) as i32,
        ));
    }

    if let Some(list) = ui.widgets().get_as_mut::<ListView>(ids.pages) {
        list.select(ASSISTANT_PAGE);
    }

    state.assistant.draft = AssistantSettings {
        // What Chassis does now: connections that could not start are off.
        allow_connections: state.assistant.is_listening() || state.assistant.paused,
        ..state.settings.assistant.clone()
    };
    show(state, ui.widgets());

    let _ = ui.open_modal(ids.root, move |state: &mut ChassisState, ui, by| {
        if by == ids.ok {
            // A limit still being typed when OK was clicked counts too.
            read_limits(state, ui.widgets());
            keep(state, ui);
        }
    });
}

/// Takes the limits from the number boxes, which keep them within their range.
///
/// # Arguments
///
/// * `state` - The application state, whose draft gets them.
/// * `cache` - The widget cache.
fn read_limits(state: &mut ChassisState, cache: &WidgetCache) {
    let ids = state.ids.assistant_settings;
    let draft = &mut state.assistant.draft;

    for (id, limit) in [
        (ids.max_calls, &mut draft.max_calls),
        (ids.max_picture, &mut draft.max_picture),
    ] {
        if let Some(spin) = cache.get_as::<SpinBox>(id) {
            // The field holds what was typed before the number box takes it as its value.
            let typed = cache
                .get_as::<TextField>(spin.typed_parts().field)
                .and_then(|field| field.text().trim().parse().ok());

            *limit = spin.clamp(typed.unwrap_or(spin.get_value())).round() as u32;
        }
    }
}

/// Returns the draft with what is typed in the number boxes, ready to change.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The draft.
fn edited(state: &mut ChassisState, cache: &WidgetCache) -> AssistantSettings {
    read_limits(state, cache);
    state.assistant.draft.clone()
}

/// Keeps the draft: saves it, and has the server, the panel, and the log follow it.  Listening
/// beyond this computer without a token asks again, each time it is switched on.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn keep(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let draft = state.assistant.draft.clone();
    let before = std::mem::replace(&mut state.settings.assistant, draft);
    let allow = state.settings.assistant.allow_connections;
    let was_on = state.assistant.is_listening() || state.assistant.paused;

    if before.keep_log == KeepLog::Workspace
        && state.settings.assistant.keep_log != KeepLog::Workspace
    {
        for (_, project) in &mut state.settings.projects {
            project.log.clear();
        }
    }

    if state.settings.assistant.keep_log == KeepLog::Off {
        let reply = state.assistant.chat.turn();

        state.assistant.activity.forget_earlier(reply);
    }

    let policy = policy::of(state);
    let follows = state.assistant.endpoint == Some(endpoint(&policy));

    if allow && !(follows && state.assistant.is_listening()) {
        // Off until it listens where the settings now say; the person may still say no.
        state.assistant.stop();
        state.settings.assistant.allow_connections = false;
        let _ = state.settings.save();
        request_connections(state, ui, true);
    } else if !allow && was_on {
        allow_connections(state, ui, false);
    } else {
        // Saving never stops Chassis; the choice still holds until Chassis closes.
        let _ = state.settings.save();
    }

    panel::refresh(state, ui);
}

/// Takes a change of the draft, asking first when it lowers a protection.  **Cancel** puts the
/// control back.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `after` - The draft with the change.
fn change(state: &mut ChassisState, ui: &mut Ui<ChassisState>, after: AssistantSettings) {
    let lowered = Protection::ALL
        .into_iter()
        .find(|protection| protection.lowered(&state.assistant.draft, &after));

    match lowered {
        Some(protection) => ask_dialog::open(
            state,
            ui,
            protection.question(&after),
            |state, ui, go_on| {
                if go_on {
                    state.assistant.draft = after;
                }

                show(state, ui.widgets());
            },
        ),
        None => {
            state.assistant.draft = after;
            show(state, ui.widgets());
        }
    }
}

/// Opens the prompt a setting is typed in.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `typed` - The setting.
fn prompt(state: &mut ChassisState, ui: &mut Ui<ChassisState>, typed: Typed) {
    let ids = state.ids.assistant_settings.prompt;
    let window = ui
        .widgets()
        .get(ROOT_WIDGET_ID)
        .map_or_else(app::window_size, |root| root.get_size());
    let text = typed.text(&edited(state, ui.widgets()));

    name_prompt::show(ui.widgets(), &ids, window, typed.title(), &text);
    state.assistant.typing = Some(typed);

    let _ = ui.open_modal(ids.root, move |state: &mut ChassisState, ui, by| {
        state.assistant.typing = None;

        let text = name_prompt::text(ui.widgets(), &ids);

        match typed.typed(&state.assistant.draft, &text) {
            Ok(after) if by == ids.ok => change(state, ui, after),
            _ => show(state, ui.widgets()),
        }
    });
}

/// Connects the dialog's controls.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: SettingsDialogIds) {
    /// Has a check box change one field of the draft.
    fn check(
        engine: &mut Engine<ChassisState>,
        id: WidgetId,
        set: impl Fn(&mut AssistantSettings, bool) + 'static,
    ) {
        engine.on_toggle(id, move |state: &mut ChassisState, ui, checked| {
            let mut after = edited(state, ui.widgets());

            set(&mut after, checked);
            change(state, ui, after);
        });
    }

    /// Has a choice change one field of the draft.
    fn choice(
        engine: &mut Engine<ChassisState>,
        id: WidgetId,
        set: impl Fn(&mut AssistantSettings, usize) + 'static,
    ) {
        engine.on_selection_change(id, move |state: &mut ChassisState, ui| {
            let mut after = edited(state, ui.widgets());

            set(&mut after, selected(ui.widgets(), id));
            change(state, ui, after);
        });
    }

    check(engine, ids.allow, |s, on| s.allow_connections = on);
    check(engine, ids.group, |s, on| s.group_turns = on);
    check(engine, ids.token, |s, on| s.require_token = on);
    check(engine, ids.indicator, |s, on| s.show_indicator = on);

    for (id, &tool) in ids.tools.into_iter().zip(ToolGroup::ALL) {
        check(engine, id, move |s, on| s.tool_groups.set(tool, on));
    }

    choice(engine, ids.review, |s, i| {
        s.review_changes = ReviewChanges::ALL[i];
    });
    choice(engine, ids.confirm, |s, i| {
        s.confirm_destructive = ConfirmDestructive::ALL[i];
    });
    choice(engine, ids.validation, |s, i| {
        s.validation = Validation::ALL[i];
    });
    choice(engine, ids.log, |s, i| s.keep_log = KeepLog::ALL[i]);

    for (id, typed) in [
        (ids.folders, Typed::Folders),
        (ids.commands, Typed::Commands),
        (ids.address, Typed::Address),
    ] {
        engine.on_selection_change(id, move |state: &mut ChassisState, ui| {
            let (options, current) = typed.options(&state.assistant.draft);
            let index = selected(ui.widgets(), id);

            if index + 1 == options.len() {
                prompt(state, ui, typed);
            } else if index != current {
                let after = typed.cleared(&edited(state, ui.widgets()));

                change(state, ui, after);
            }
        });
    }

    engine.on_text_change(ids.prompt.field, move |state: &mut ChassisState, ui| {
        if let Some(typed) = state.assistant.typing {
            let text = name_prompt::text(ui.widgets(), &ids.prompt);
            let problem = typed.typed(&state.assistant.draft, &text).err();

            name_prompt::set_message(ui.widgets(), &ids.prompt, problem.as_deref());
        }
    });

    // The number boxes keep within their range, and aren't written back while they are typed in.
    engine.on_value_change(ids.max_calls, |state: &mut ChassisState, ui| {
        read_limits(state, ui.widgets());
    });
    engine.on_value_change(ids.max_picture, |state: &mut ChassisState, ui| {
        read_limits(state, ui.widgets());
    });
    engine.on_selection_change(ids.pages, |state: &mut ChassisState, ui| {
        show_page(state, ui.widgets());
    });
    engine.on_click(ids.restore, |state: &mut ChassisState, ui| {
        let restored = state.assistant.draft.restored();

        change(state, ui, restored);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_value_is_read_back() {
        let safe = AssistantSettings::default();
        let folder = std::env::temp_dir().join("shared");
        let text = format!(" {0} ; {0};", folder.display());
        let folders = Typed::Folders.typed(&safe, &text).unwrap();
        let commands = Typed::Commands
            .typed(&safe, "cargo test; cargo doc")
            .unwrap();
        let address = Typed::Address.typed(&safe, "127.0.0.1:47821").unwrap();

        assert_eq!(folders.folders, [folder]);
        assert_eq!(commands.commands, ["cargo test", "cargo doc"]);
        assert_eq!(address.port, 47821);

        for (typed, after) in [
            (Typed::Folders, folders),
            (Typed::Commands, commands),
            (Typed::Address, address),
        ] {
            assert_eq!(typed.typed(&safe, &typed.text(&after)).unwrap(), after);
            assert_eq!(typed.cleared(&after), safe);
            assert_eq!(typed.options(&after).0.len(), 3);
            assert_eq!(typed.options(&after).1, 1);
            assert_eq!(typed.options(&safe).1, 0);
        }
    }

    #[test]
    fn a_value_that_cannot_be_used_says_why() {
        let safe = AssistantSettings::default();
        let up = std::env::temp_dir().join("..");

        assert!(Typed::Folders.typed(&safe, "shared").is_err());
        assert!(
            Typed::Folders
                .typed(&safe, &up.display().to_string())
                .is_err()
        );
        assert!(Typed::Address.typed(&safe, "somewhere:80").is_err());
        assert!(Typed::Address.typed(&safe, "127.0.0.1:99999").is_err());
    }

    #[test]
    fn an_address_needs_no_port() {
        assert_eq!(parse_address("::1"), Some(("::1".parse().unwrap(), 0)));
        assert_eq!(
            parse_address("[::1]:80"),
            Some(("::1".parse().unwrap(), 80))
        );
    }
}
