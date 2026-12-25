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

//! # The Connect dialog
//!
//! **Tools ▸ Assistant ▸ Connect…** puts everything needed to connect an MCP client in one place:
//! whether connections are on, the address, the token, and the exact setup for Claude Code, the
//! Claude desktop app, and any other MCP client.  It is built once, hidden, with the window, and
//! opened as a modal dialog:
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title        Text       "Connect an Assistant"
//!    ├── allow        CheckBox   Allow assistants on this computer to connect to Chassis
//!    ├── policy       Text       what the assistant may do, in one line
//!    ├── address      TextArea   http://127.0.0.1:47821/mcp            [Copy]
//!    ├── token        TextArea   ••••••••••••••••••••     [Copy] [Regenerate]
//!    ├── tabs         TabView    Claude Code | Claude desktop app | Other MCP client
//!    ├── setup        TextArea   the setup text of the shown tab       [Copy]
//!    ├── privacy      Text       what the assistant can see, and what leaves the computer
//!    ├── status       Text       Status: waiting for a client
//!    ├── test         Button     Test
//!    └── done         Button     Done  (Return or Escape)
//! ```
//!
//! **Test** says whether a client has connected: the server counts every request that reached
//! it with the right token.  The setup texts are made by [`claude_code_command`],
//! [`claude_desktop_config`], and [`generic_config`].  What the assistant may do, the policy, is
//! chosen in the [settings](super::settings_dialog).
//!
//! ```mermaid
//! flowchart LR
//!     menu[Tools ▸ Assistant ▸ Connect…] --> open[open]
//!     open --> show[Address, token, and setup of the shown tab]
//!     show -->|Copy| clip[Clipboard]
//!     show -->|Regenerate| token[New token: the server restarts, clients must be set up again]
//!     show -->|Test| count[Has a client made a request?]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::geometry::{Rect, point};
use pushrod::paint::Wrap;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::TextArea;
use serde_json::json;

use super::{allow_connections, new_token, policy, request_connections};
use crate::app::{self, ChassisState};
use crate::name_prompt::add_behavior;

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 620;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 504;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The size of each button, in pixels.
const BUTTON: (u32, u32) = (96, 28);

/// What the dialog says about privacy: what the assistant can see, and what leaves the computer.
pub const PRIVACY: &str = "The assistant can read and change this project only. What is sent to a model is decided by your own client; Chassis sends nothing anywhere.";

/// What the dialog says about privacy instead when the person lets the tools reach more than the
/// project.
pub const PRIVACY_EXTRA: &str = "The assistant can also read the folders and run the commands you listed in its settings. What is sent to a model is decided by your own client; Chassis sends nothing anywhere.";

/// The title of each tab, in order.
pub const TABS: [&str; 3] = ["Claude Code", "Claude desktop app", "Other MCP client"];

/// The check box's label while only this computer can connect.
const ALLOW: &str = "Allow assistants on this computer to connect to Chassis";

/// The check box's label while the person listens beyond this computer.
const ALLOW_NETWORK: &str = "Allow assistants on your network to connect to Chassis";

/// What the setup box says while connections are off.
pub const OFF: &str = "Connections are off. Check the box above, and the setup appears here.";

/// The name a client gives Chassis's server.
const SERVER: &str = "chassis";

/// What the status line says while no client has connected.
pub const WAITING: &str = "Status: waiting for a client";

/// What the status line says while connections are off.
pub const STATUS_OFF: &str = "Status: connections are off";

/// What the status line says once a client has connected.
pub const CONNECTED: &str = "Status: a client has connected";

/// What the status line says when **Test** finds no client.
pub const NO_CLIENT: &str = "Status: no client has connected yet; run the setup, then press Test";

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectDialogIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The **Allow assistants…** check box.
    pub allow: WidgetId,
    /// The line that says what the assistant may do.
    pub policy: WidgetId,
    /// The address field.
    pub address: WidgetId,
    /// The address's **Copy** button.
    pub copy_address: WidgetId,
    /// The token field, with its characters hidden.
    pub token: WidgetId,
    /// The token's **Copy** button.
    pub copy_token: WidgetId,
    /// The **Regenerate** button.
    pub regenerate: WidgetId,
    /// The tab view that chooses the client.
    pub tabs: WidgetId,
    /// The line above the setup text, which says what to do with it.
    pub instruction: WidgetId,
    /// The setup text of the shown tab.
    pub setup: WidgetId,
    /// The setup's **Copy** button.
    pub copy_setup: WidgetId,
    /// The privacy statement.
    pub privacy: WidgetId,
    /// The status line.
    pub status: WidgetId,
    /// The **Test** button.
    pub test: WidgetId,
    /// The **Done** button.
    pub done: WidgetId,
}

/// Returns the token written as the dots the dialog shows in its place.
///
/// # Arguments
///
/// * `token` - The token.
///
/// # Returns
///
/// One dot for each character of the token.
pub fn masked(token: &str) -> String {
    "•".repeat(token.chars().count())
}

/// Returns the Claude Code command that adds Chassis as an MCP server, to run once in the
/// project's folder.
///
/// # Arguments
///
/// * `url` - The address, such as `http://127.0.0.1:47821/mcp`.
/// * `token` - The token; `None` when requests need none.
///
/// # Returns
///
/// The command, on one line.
pub fn claude_code_command(url: &str, token: Option<&str>) -> String {
    match token {
        Some(token) => format!(
            "claude mcp add --transport http {SERVER} {url} --header \"Authorization: Bearer {token}\""
        ),
        None => format!("claude mcp add --transport http {SERVER} {url}"),
    }
}

/// Returns the entry to add to `claude_desktop_config.json` for the Claude desktop app.  The app
/// starts local servers itself, so the entry runs `mcp-remote`, which passes its requests on to
/// Chassis's address.
///
/// # Arguments
///
/// * `url` - The address.
/// * `token` - The token; `None` when requests need none.
///
/// # Returns
///
/// The JSON, indented.
pub fn claude_desktop_config(url: &str, token: Option<&str>) -> String {
    let mut args = vec![json!("-y"), json!("mcp-remote"), json!(url)];

    if token.is_some() {
        args.extend([json!("--header"), json!("Authorization:${AUTH}")]);
    }

    let mut server = json!({ "command": "npx", "args": args });

    if let Some(token) = token {
        server["env"] = json!({ "AUTH": format!("Bearer {token}") });
    }

    pretty(&json!({ "mcpServers": { SERVER: server } }))
}

/// Returns the configuration for any other MCP client that speaks Streamable HTTP.
///
/// # Arguments
///
/// * `url` - The address.
/// * `token` - The token; `None` when requests need none.
///
/// # Returns
///
/// The JSON, indented.
pub fn generic_config(url: &str, token: Option<&str>) -> String {
    let mut server = json!({ "type": "http", "url": url });

    if let Some(token) = token {
        server["headers"] = json!({ "Authorization": format!("Bearer {token}") });
    }

    pretty(&json!({ "mcpServers": { SERVER: server } }))
}

/// Writes JSON indented.
///
/// # Arguments
///
/// * `value` - The JSON.
///
/// # Returns
///
/// The text.
fn pretty(value: &serde_json::Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// Returns the setup text of a tab.
///
/// # Arguments
///
/// * `tab` - The tab's number, an index of [`TABS`].
/// * `url` - The address.
/// * `token` - The token; `None` when requests need none.
///
/// # Returns
///
/// The text to copy.
pub fn setup_text(tab: usize, url: &str, token: Option<&str>) -> String {
    match tab {
        0 => claude_code_command(url, token),
        1 => claude_desktop_config(url, token),
        _ => generic_config(url, token),
    }
}

/// Returns the line above the setup text for a tab.
///
/// # Arguments
///
/// * `tab` - The tab's number, an index of [`TABS`].
///
/// # Returns
///
/// What to do with the text.
fn instruction(tab: usize) -> &'static str {
    match tab {
        0 => "Run this once in your project folder:",
        1 => "Add this to the mcpServers of claude_desktop_config.json, then restart the app:",
        _ => "Add this to your client's MCP servers; it needs Streamable HTTP:",
    }
}

/// Adds a line of text to the dialog.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `root` - The dialog's panel.
/// * `text` - The text.
/// * `bounds` - Where it goes.
/// * `wrap` - Whether it wraps.
///
/// # Returns
///
/// Its ID.
fn add_text<S: 'static>(
    engine: &mut Engine<S>,
    root: WidgetId,
    text: &str,
    bounds: Rect,
    wrap: Wrap,
) -> WidgetId {
    let mut text = Text::new(text)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    text.set_color(Color::WHITE);
    text.set_wrap(wrap);
    engine.add_child_widget(root, text)
}

/// Adds a read-only box of text to the dialog.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `root` - The dialog's panel.
/// * `bounds` - Where it goes.
///
/// # Returns
///
/// Its ID.
fn add_box<S: 'static>(engine: &mut Engine<S>, root: WidgetId, bounds: Rect) -> WidgetId {
    let area = TextArea::new()
        .read_only(true)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    engine.add_child_widget(root, area)
}

/// Adds a button to the dialog.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `root` - The dialog's panel.
/// * `label` - The button's label.
/// * `bounds` - Where it goes.
///
/// # Returns
///
/// Its ID.
fn add_button<S: 'static>(
    engine: &mut Engine<S>,
    root: WidgetId,
    label: &str,
    bounds: Rect,
) -> WidgetId {
    let button = Button::new(label)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    engine.add_child_widget(root, button)
}

/// Builds the dialog, hidden, as a child of the window's root.  The caller marks it floating so
/// the window's layout leaves it where [`open`] puts it.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The dialog's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> ConnectDialogIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let line = DIALOG_W - 2 * INSET as u32;
    let field = Rect::new(100, 0, 300, 28);
    let right = |x: i32, y: i32, w: u32| Rect::new(x, y, w, BUTTON.1);

    add_text(
        engine,
        root,
        "Connect an Assistant",
        Rect::new(INSET, 12, line, 20),
        Wrap::None,
    );

    let check = CheckBox::new(ALLOW).at(INSET, 44).size(line, 24);

    let allow = engine.add_child_widget(root, check);
    let policy = add_text(engine, root, "", Rect::new(INSET, 72, line, 20), Wrap::None);

    add_text(
        engine,
        root,
        "Address:",
        Rect::new(INSET, 110, 80, 20),
        Wrap::None,
    );
    add_text(
        engine,
        root,
        "Token:",
        Rect::new(INSET, 146, 80, 20),
        Wrap::None,
    );

    let address = add_box(engine, root, Rect { y: 106, ..field });
    let token = add_box(engine, root, Rect { y: 142, ..field });
    let copy_address = add_button(engine, root, "Copy", right(412, 106, 84));
    let copy_token = add_button(engine, root, "Copy", right(412, 142, 84));
    let regenerate = add_button(engine, root, "Regenerate", right(504, 142, 100));
    let mut view = TabView::new().at(INSET, 190).size(line, 210);

    for title in TABS {
        view = view.with_page(title);
    }

    let tabs = engine.add_child_widget(root, view);

    // The tabs share one instruction, one text, and one Copy button.
    let instruction = add_text(
        engine,
        root,
        instruction(0),
        Rect::new(32, 228, line - 32, 20),
        Wrap::None,
    );
    let setup = add_box(engine, root, Rect::new(32, 252, 440, 136));
    let copy_setup = add_button(engine, root, "Copy", right(484, 252, 104));

    let privacy = add_text(
        engine,
        root,
        PRIVACY,
        Rect::new(INSET, 410, line, 40),
        Wrap::Word,
    );

    let y = DIALOG_H as i32 - INSET - BUTTON.1 as i32;
    let status = add_text(
        engine,
        root,
        WAITING,
        Rect::new(INSET, y + 4, 380, 20),
        Wrap::None,
    );
    let test = add_button(
        engine,
        root,
        "Test",
        right(
            DIALOG_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8,
            y,
            BUTTON.0,
        ),
    );
    // Done is the default button: its ring reaches outside its face.
    let done = add_button(
        engine,
        root,
        "Done",
        default_button_bounds(right(
            DIALOG_W as i32 - INSET - BUTTON.0 as i32,
            y,
            BUTTON.0,
        )),
    );

    add_behavior(
        engine.widgets(),
        done,
        Behavior::DEFAULT_ACTION | Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    ConnectDialogIds {
        root,
        allow,
        policy,
        address,
        copy_address,
        token,
        copy_token,
        regenerate,
        tabs,
        instruction,
        setup,
        copy_setup,
        privacy,
        status,
        test,
        done,
    }
}

/// Replaces the text of a read-only box.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The box.
/// * `text` - What it says.
fn set_box(cache: &mut WidgetCache, id: WidgetId, text: &str) {
    if let Some(area) = cache.get_as_mut::<TextArea>(id) {
        area.set_text(text);
    }
}

/// Changes a line of the dialog's text.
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

/// Returns the token a client must send: the person's token while the policy needs one.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The token; `None` when requests need none, or none is made yet.
fn token_of(state: &ChassisState) -> Option<&str> {
    let token = state.settings.assistant.token.as_deref();

    token.filter(|_| policy::of(state).require_token)
}

/// Returns the tab the dialog shows.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `tabs` - The tab view.
///
/// # Returns
///
/// The tab's number, an index of [`TABS`]; the first when none is selected.
fn shown_tab(cache: &WidgetCache, tabs: WidgetId) -> usize {
    cache
        .get_as::<TabView>(tabs)
        .and_then(TabView::selected_page)
        .unwrap_or(0)
}

/// Fills the dialog from the current state: the check box, the policy, the address, the token, the shown
/// tab's setup, and the status line.  Call it after anything the dialog shows has changed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub fn show(state: &ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.connect_dialog;
    let settings = &state.settings.assistant;
    let policy = policy::of(state);
    let server = state.assistant.server();
    let url = server.map(|server| server.url());
    let tab = shown_tab(cache, ids.tabs);

    if let Some(check) = cache.get_as_mut::<CheckBox>(ids.allow) {
        check.set_checked(server.is_some());
        check.set_text(if policy.is_local() {
            ALLOW
        } else {
            ALLOW_NETWORK
        });
    }

    set_line(cache, ids.policy, &policy.summary());
    set_line(
        cache,
        ids.privacy,
        if policy.folders.is_empty() && policy.commands.is_empty() {
            PRIVACY
        } else {
            PRIVACY_EXTRA
        },
    );
    set_box(cache, ids.address, url.as_deref().unwrap_or("Off"));

    let token = match (&settings.token, policy.require_token) {
        (_, false) => "No token required".to_string(),
        (Some(token), true) => masked(token),
        (None, true) => "Made when connections are turned on".to_string(),
    };

    set_box(cache, ids.token, &token);
    set_line(cache, ids.instruction, instruction(tab));

    let setup = match &url {
        Some(url) => setup_text(tab, url, token_of(state)),
        None => OFF.to_string(),
    };

    set_box(cache, ids.setup, &setup);

    let status = match server {
        None => STATUS_OFF,
        Some(server) if server.requests() > 0 => CONNECTED,
        Some(_) => WAITING,
    };

    set_line(cache, ids.status, status);

    let listening = server.is_some();
    let has_token = listening && token_of(state).is_some();

    for (button, enabled) in [
        (ids.copy_address, listening),
        (ids.copy_token, has_token),
        (ids.regenerate, policy.require_token),
        (ids.copy_setup, listening),
        (ids.test, listening),
    ] {
        if let Some(button) = cache.get_mut(button) {
            button.set_enabled(enabled);
        }
    }
}

/// Opens the dialog, in the middle of the window.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let ids = state.ids.connect_dialog;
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

    show(state, ui.widgets());

    let _ = ui.open_modal(ids.root, |_: &mut ChassisState, _, _| {});
}

/// Puts text on the clipboard and says so on the status line.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `text` - What to copy.
/// * `what` - What it is, for the status line.
fn copy(state: &ChassisState, cache: &mut WidgetCache, text: String, what: &str) {
    cache.set_clipboard_text(text);
    set_line(
        cache,
        state.ids.connect_dialog.status,
        &format!("Status: {what} copied"),
    );
}

/// Makes a new token.  When connections are on, the server restarts with it, so every client
/// must be set up again; the dialog says so.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn regenerate(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let ids = state.ids.connect_dialog;

    match new_token() {
        Ok(token) => {
            state.settings.assistant.token = Some(token);
            // Saving never stops Chassis; the new token still holds until it closes.
            let _ = state.settings.save();

            if state.assistant.is_listening() {
                allow_connections(state, ui, true);
            }

            show(state, ui.widgets());
            set_line(
                ui.widgets(),
                ids.status,
                "Status: new token made; set up your clients again",
            );
        }
        Err(error) => set_line(
            ui.widgets(),
            ids.status,
            &format!("Status: no token made: {error}"),
        ),
    }
}

/// Connects the dialog's check box and buttons.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: ConnectDialogIds) {
    engine.on_toggle(ids.allow, |state: &mut ChassisState, ui, checked| {
        request_connections(state, ui, checked);
    });
    engine.on_selection_change(ids.tabs, |state: &mut ChassisState, ui| {
        show(state, ui.widgets());
    });
    engine.on_click(ids.copy_address, |state: &mut ChassisState, ui| {
        if let Some(server) = state.assistant.server() {
            let url = server.url();

            copy(state, ui.widgets(), url, "address");
        }
    });
    engine.on_click(ids.copy_token, |state: &mut ChassisState, ui| {
        if let Some(token) = token_of(state) {
            let token = token.to_string();

            copy(state, ui.widgets(), token, "token");
        }
    });
    engine.on_click(ids.regenerate, regenerate);
    engine.on_click(ids.copy_setup, |state: &mut ChassisState, ui| {
        let ids = state.ids.connect_dialog;
        let tab = shown_tab(ui.widgets(), ids.tabs);

        if let Some(server) = state.assistant.server() {
            let text = setup_text(tab, &server.url(), token_of(state));

            copy(state, ui.widgets(), text, "setup");
        }
    });
    engine.on_click(ids.test, |state: &mut ChassisState, ui| {
        let status = match state.assistant.server() {
            None => STATUS_OFF,
            Some(server) if server.requests() > 0 => CONNECTED,
            Some(_) => NO_CLIENT,
        };

        set_line(ui.widgets(), state.ids.connect_dialog.status, status);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "http://127.0.0.1:47821/mcp";

    #[test]
    fn the_token_is_hidden_as_dots() {
        assert_eq!(masked("abc"), "•••");
    }

    #[test]
    fn the_claude_code_command_carries_the_address_and_token() {
        assert_eq!(
            claude_code_command(URL, Some("t0k")),
            "claude mcp add --transport http chassis http://127.0.0.1:47821/mcp --header \"Authorization: Bearer t0k\""
        );
        assert_eq!(
            claude_code_command(URL, None),
            "claude mcp add --transport http chassis http://127.0.0.1:47821/mcp"
        );
    }

    #[test]
    fn the_json_setups_parse_and_name_the_server() {
        for text in [
            claude_desktop_config(URL, Some("t0k")),
            generic_config(URL, Some("t0k")),
            claude_desktop_config(URL, None),
            generic_config(URL, None),
        ] {
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();

            assert!(value["mcpServers"]["chassis"].is_object(), "{text}");
        }

        let generic: serde_json::Value =
            serde_json::from_str(&generic_config(URL, Some("t0k"))).unwrap();

        assert_eq!(generic["mcpServers"]["chassis"]["url"], URL);
        assert_eq!(
            generic["mcpServers"]["chassis"]["headers"]["Authorization"],
            "Bearer t0k"
        );
        assert!(
            serde_json::from_str::<serde_json::Value>(&generic_config(URL, None)).unwrap()
                ["mcpServers"]["chassis"]["headers"]
                .is_null()
        );
    }

    #[test]
    fn each_tab_has_its_own_setup() {
        let texts: Vec<String> = (0..TABS.len())
            .map(|tab| setup_text(tab, URL, Some("t0k")))
            .collect();

        assert!(texts.iter().all(|text| text.contains(URL)));
        assert_ne!(texts[0], texts[1]);
        assert_ne!(texts[1], texts[2]);
    }
}
