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

//! # AI assistant
//!
//! An AI assistant works on the open project by talking to the running Chassis, not to its files
//! behind its back.  It connects over MCP, the Model Context Protocol, to the [server] inside
//! Chassis, and each of its tool calls runs in the window, through the same undo history as the
//! menus.
//!
//! **Tools ▸ Assistant ▸ Allow Connections** turns the connection on and off.  It is off until
//! the person turns it on.  With the default [settings](AssistantSettings), Chassis listens on
//! `127.0.0.1` only, on a free port, and refuses every request without the random token.
//! Turning it off closes every connection at once.
//!
//! **Tools ▸ Assistant ▸ Connect…** opens the [Connect dialog](connect_dialog): the address, the
//! token, and the setup to copy for each kind of client.
//!
//! The settings are per user: they are kept with Chassis's own [settings](crate::settings),
//! never in the project, so opening someone else's project can't turn the connection on.
//!
//! The [read tools](tools_read) show the assistant the project: its forms and their widget trees,
//! the widget types and properties that exist, the selection, the resources, and the build
//! errors.  They change nothing.  The [write tools](tools_write) edit forms and resources:
//! each is made of [command catalog](Catalog) commands, and each call is one undo step, named
//! for its request, such as `Assistant: add a Cancel button`.  The catalog's commands are tools
//! too.
//!
//! `chassis --mcp-stdio <project>` opens the project and serves MCP on standard input and
//! output instead, for a client that launches Chassis itself.  Only that client can reach it,
//! so it needs neither the menu item nor the token.
//!
//! The [code tools](tools_code) work on the form's behavior: they list a widget's events, read
//! and write a handler's body, describe the application state, and build the project, answering
//! when the build is done with its errors.  The MCP resource `chassis://api` summarizes the
//! methods of Pushrod's `Ui` and of the common widgets, generated from their source.
//!
//! Two read-only tools, `view.render_form` and `view.render_widget`, return a picture of the form
//! as a PNG; see the `tools_view` module.  They change nothing and leave no undo step.
//!
//! The person always sees and can refuse what an assistant does.  The status bar says
//! `Assistant connected: <client>`, and clicking it opens the [Assistant panel](panel): each
//! turn's tool calls, each change with its own **Undo** ([activity]), **Review changes before applying** (on by
//! default: edits wait for **Apply** or **Discard**, see [review]), and **Stop**.  Deleting a
//! resource asks first, and nothing outside the open project is reachable ([safety]).
//!
//! ```mermaid
//! flowchart LR
//!     menu[Tools ▸ Assistant ▸ Allow Connections] -->|on| start[Server::start on 127.0.0.1]
//!     menu -->|off| stop[Server::stop: clients disconnected]
//!     client[MCP client] -->|HTTP, Bearer token| start
//!     stdio[chassis --mcp-stdio project] --> serve[serve_stdio]
//!     start --> call[Tool call posted to the UI thread]
//!     serve --> call
//!     call --> guard[Safety, Stop, and the activity log]
//!     guard --> read[Read tools: look, never change]
//!     guard --> code[Code tools: handlers and builds]
//!     guard --> write[Write tools: one undo step per call]
//!     write --> review[Review: held until Apply or Discard]
//!     write --> catalog
//!     guard --> catalog[Command catalog: runs through undo]
//! ```

pub mod activity;
pub mod connect_dialog;
#[cfg(test)]
mod flow_tests;
pub mod panel;
pub mod review;
pub mod safety;
pub mod server;
pub mod tools_code;
pub mod tools_read;
mod tools_view;
pub mod tools_write;

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};

use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Sender};
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{Menu, MenuItem};
use serde_json::{Value, json};

use crate::app::{self, ChassisState};
use crate::build::BuildEvent;
use crate::commands::CommandHost;
use crate::commands::catalog::Catalog;
use activity::Activity;
use review::Review;
use server::{ClientConnected, LaterReply, Server, ToolCall, ToolReply};

/// The title of the **Tools** menu's submenu that holds the assistant's commands.
pub const MENU_TITLE: &str = "Assistant";

/// The label of the submenu's item that turns connections on and off.
pub const ALLOW_CONNECTIONS: &str = "Allow Connections";

/// The label of the submenu's item that opens the [Connect dialog](connect_dialog).
pub const CONNECT: &str = "Connect…";

/// The address Chassis listens on by default: this computer only.
pub const DEFAULT_ADDRESS: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// How many random bytes a token has; it is written as twice as many hexadecimal digits.
const TOKEN_BYTES: usize = 32;

/// The person's assistant settings.  They are kept with Chassis's own
/// [settings](crate::settings::Settings), never in a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistantSettings {
    /// Chassis listens for MCP clients: **Tools ▸ Assistant ▸ Allow Connections** is checked.
    /// Off by default.
    pub allow_connections: bool,
    /// The address to listen on; [`DEFAULT_ADDRESS`] (this computer only) by default.
    pub address: IpAddr,
    /// The port to listen on; 0, the default, takes a free one.
    pub port: u16,
    /// Requests must carry the token.  On by default.
    pub require_token: bool,
    /// The token requests carry, as `Authorization: Bearer <token>`; made the first time it is
    /// needed and kept, so a client's setup goes on working.
    pub token: Option<String>,
    /// The free port taken last time, tried first next time so the address stays the same;
    /// used only when [`port`](AssistantSettings::port) is 0.
    pub last_port: Option<u16>,
    /// An assistant's edits wait for the person to apply or discard them
    /// ([review mode](review)): **Review changes before applying** in the Assistant panel.  On
    /// by default.
    pub review_changes: bool,
}

impl Default for AssistantSettings {
    /// Returns the safe defaults: off, on this computer only, on a free port, with a token,
    /// and with changes reviewed before they apply.
    ///
    /// # Returns
    ///
    /// The defaults.
    fn default() -> Self {
        Self {
            allow_connections: false,
            address: DEFAULT_ADDRESS,
            port: 0,
            require_token: true,
            token: None,
            last_port: None,
            review_changes: true,
        }
    }
}

impl AssistantSettings {
    /// Reads the settings from the `assistant` object of the settings file.
    ///
    /// # Arguments
    ///
    /// * `value` - The `assistant` object; `None` when the file has none.
    ///
    /// # Returns
    ///
    /// The settings.  A field that is missing or of the wrong type gets its default.
    pub fn from_json(value: Option<&Value>) -> Self {
        let defaults = Self::default();
        let Some(value) = value else {
            return defaults;
        };
        let port = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_u64)
                .and_then(|n| u16::try_from(n).ok())
        };

        Self {
            allow_connections: value
                .get("allow_connections")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.allow_connections),
            address: value
                .get("address")
                .and_then(Value::as_str)
                .and_then(|text| text.parse().ok())
                .unwrap_or(defaults.address),
            port: port("port").unwrap_or(defaults.port),
            require_token: value
                .get("require_token")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.require_token),
            token: value
                .get("token")
                .and_then(Value::as_str)
                .filter(|token| !token.is_empty())
                .map(str::to_string),
            last_port: port("last_port").filter(|&port| port != 0),
            review_changes: value
                .get("review_changes")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.review_changes),
        }
    }

    /// Writes the settings as the `assistant` object of the settings file.
    ///
    /// # Returns
    ///
    /// The JSON object.
    pub fn to_json(&self) -> Value {
        let mut value = json!({
            "allow_connections": self.allow_connections,
            "address": self.address.to_string(),
            "port": self.port,
            "require_token": self.require_token,
            "review_changes": self.review_changes,
        });

        if let Some(token) = &self.token {
            value["token"] = json!(token);
        }

        if let Some(port) = self.last_port {
            value["last_port"] = json!(port);
        }

        value
    }

    /// Returns the ports to try, in order: the chosen port, or the one taken last time and then
    /// any free one.
    ///
    /// # Returns
    ///
    /// The ports; 0 stands for any free port.
    fn ports(&self) -> Vec<u16> {
        match (self.port, self.last_port) {
            (0, Some(last)) => vec![last, 0],
            (port, _) => vec![port],
        }
    }
}

/// Makes a new random token: 32 random bytes from the operating system, as 64 hexadecimal
/// digits.
///
/// # Returns
///
/// The token.
///
/// # Errors
///
/// The error when the operating system has no random bytes to give.
pub fn new_token() -> io::Result<String> {
    let mut bytes = [0u8; TOKEN_BYTES];

    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The assistant's part of the window: the submenu's item, and the server while it listens.
#[derive(Debug, Clone)]
pub struct AssistantState {
    /// Posts tool calls to the UI thread.
    sender: Sender,
    /// The **Allow Connections** item; `None` until the menu bar is built.
    pub item: Option<WidgetId>,
    /// The **Connect…** item; `None` until the menu bar is built.
    pub connect_item: Option<WidgetId>,
    /// The server while it listens.
    server: Option<Arc<Server>>,
    /// The `build` calls waiting for the build to end.
    pub(crate) builds: Vec<LaterReply>,
    /// What the assistant has done: the client, and each turn's calls.
    pub activity: Activity,
    /// The changes waiting for review.
    pub review: Review,
    /// The [Assistant panel](panel) is open.
    pub panel_open: bool,
}

impl AssistantState {
    /// Makes the state, not listening.
    ///
    /// # Arguments
    ///
    /// * `sender` - Posts tool calls to the window, from [`Engine::sender`].
    ///
    /// # Returns
    ///
    /// The state.
    pub fn new(sender: Sender) -> Self {
        Self {
            sender,
            item: None,
            connect_item: None,
            server: None,
            builds: Vec::new(),
            activity: Activity::default(),
            review: Review::default(),
            panel_open: false,
        }
    }

    /// Returns the server while it listens.
    ///
    /// # Returns
    ///
    /// The server; `None` while connections are off.
    pub fn server(&self) -> Option<&Server> {
        self.server.as_deref()
    }

    /// Returns whether Chassis is listening for clients.
    ///
    /// # Returns
    ///
    /// `true` while the server runs.
    pub fn is_listening(&self) -> bool {
        self.server.is_some()
    }

    /// Stops the server, if it runs, and closes every connection at once: no client is
    /// connected any more.
    pub fn stop(&mut self) {
        if let Some(server) = self.server.take() {
            server.stop();
            self.activity.set_client(None);
        }
    }

    /// Starts the server with the settings, trying each of their [ports](AssistantSettings) in
    /// turn.  Makes the token first, if one is needed and there is none, and remembers a free
    /// port it took.
    ///
    /// # Arguments
    ///
    /// * `settings` - The assistant settings; the token and the last port may be filled in.
    ///
    /// # Returns
    ///
    /// The address a client connects to.
    ///
    /// # Errors
    ///
    /// The last error when no port could be listened on, or no token made.
    fn start(&mut self, settings: &mut AssistantSettings) -> io::Result<String> {
        self.stop();

        let token = if settings.require_token {
            match &settings.token {
                Some(token) => Some(token.clone()),
                None => {
                    let token = new_token()?;

                    settings.token = Some(token.clone());
                    Some(token)
                }
            }
        } else {
            None
        };
        let mut error = io::Error::other("no port to listen on");

        for port in settings.ports() {
            let address = SocketAddr::new(settings.address, port);

            match Server::start(address, token.clone(), self.sender.clone()) {
                Ok(server) => {
                    if settings.port == 0 {
                        settings.last_port = Some(server.address().port());
                    }

                    let url = server.url();

                    self.server = Some(Arc::new(server));
                    return Ok(url);
                }
                Err(e) => error = e,
            }
        }

        Err(error)
    }
}

/// Returns the **Tools** menu's **Assistant** item, with its submenu: **Allow Connections**,
/// unchecked, and **Connect…**.
///
/// # Returns
///
/// The item.
pub fn menu_item() -> MenuItem {
    MenuItem::new(MENU_TITLE).submenu(
        Menu::new(MENU_TITLE)
            .item(MenuItem::new(ALLOW_CONNECTIONS).checkable(false))
            .item(MenuItem::new(CONNECT)),
    )
}

/// Returns the **Allow Connections** item of the item [`menu_item`] made.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `item` - The **Assistant** item, once it is in the menu.
///
/// # Returns
///
/// The item; `None` if `item` has no submenu.
pub fn allow_item(cache: &WidgetCache, item: WidgetId) -> Option<WidgetId> {
    cache
        .get_as::<MenuItem>(item)
        .and_then(MenuItem::submenu_id)
        .and_then(|id| cache.get_as::<Menu>(id))
        .and_then(|menu| menu.items().first().copied())
}

/// Returns the **Connect…** item of the item [`menu_item`] made.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `item` - The **Assistant** item, once it is in the menu.
///
/// # Returns
///
/// The item; `None` if `item` has no submenu.
pub fn connect_item(cache: &WidgetCache, item: WidgetId) -> Option<WidgetId> {
    cache
        .get_as::<MenuItem>(item)
        .and_then(MenuItem::submenu_id)
        .and_then(|id| cache.get_as::<Menu>(id))
        .and_then(|menu| menu.items().get(1).copied())
}

/// Checks **Allow Connections** while Chassis listens, and unchecks it otherwise.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show(cache: &mut WidgetCache, state: &ChassisState) {
    let listening = state.assistant.is_listening();

    if let Some(item) = state
        .assistant
        .item
        .and_then(|id| cache.get_as_mut::<MenuItem>(id))
    {
        item.set_checked(listening);
    }
}

/// Turns connections on or off, as **Allow Connections** does, saves the choice in the
/// person's settings, and says what happened in the status bar.  Turning them off closes every
/// connection at once.  When the server can't start, connections stay off and the status bar
/// says why.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `allow` - `true` to listen for clients.
pub fn allow_connections(state: &mut ChassisState, host: &mut impl CommandHost, allow: bool) {
    if allow {
        match state.assistant.start(&mut state.settings.assistant) {
            Ok(url) => {
                state.settings.assistant.allow_connections = true;
                state.message = format!("Assistants can connect at {url}");
            }
            Err(error) => {
                state.settings.assistant.allow_connections = false;
                state.message = format!("Assistant connections could not start: {error}");
            }
        }
    } else {
        state.assistant.stop();
        state.settings.assistant.allow_connections = false;
        state.message = "Assistant connections are off".into();
    }

    // Saving never stops Chassis; the choice still holds until Chassis closes.
    let _ = state.settings.save();
    show(host.widgets(), state);
    app::refresh_status(host.widgets(), state);
}

/// Starts listening at start, when the person left connections on.
///
/// # Arguments
///
/// * `state` - The application state, with the settings loaded.
/// * `host` - The engine or a `Ui` handle.
pub fn restore(state: &mut ChassisState, host: &mut impl CommandHost) {
    if state.settings.assistant.allow_connections {
        allow_connections(state, host, true);
    }
}

/// Runs a tool call in the window, as the server does for each call: a [read tool](tools_read),
/// a view tool, a [write tool](tools_write), or else a command of the
/// [command catalog](crate::commands::catalog).  Tests replay recorded tool calls through it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `name` - The tool's name, such as `form.add_widget`.
/// * `arguments` - Its arguments, as a JSON object; `null` for none.
///
/// # Returns
///
/// What the command changed, as JSON; or the catalog's message for a command it refused.
pub fn run_tool(
    state: &mut ChassisState,
    ui: &mut pushrod::engine::Ui<ChassisState>,
    name: &str,
    arguments: &Value,
) -> ToolReply {
    // A read tool only looks, so it runs before anything that could change the project.
    if let Some(reply) = tools_read::run(state, ui.widgets(), name, arguments) {
        return reply;
    }

    let result = if let Some(reply) = tools_code::run(state, ui, name, arguments) {
        reply
    } else if tools_view::is_view_tool(name) {
        tools_view::run(state, ui, name, arguments)
    } else if let Some(reply) = tools_write::run(state, ui, name, arguments) {
        reply
    } else {
        Catalog::new()
            .run(state, ui, name, arguments)
            .map_err(|error| error.to_string())
            .and_then(|outcome| serde_json::to_value(outcome).map_err(|error| error.to_string()))
    };

    app::refresh(ui, state);
    result
}

/// Returns whether a tool only looks: a read tool, a view tool, or a code tool that reads.
/// Such a tool changes nothing, so it is never held for review, and still answers after
/// **Stop**.
///
/// # Arguments
///
/// * `name` - The tool's name.
///
/// # Returns
///
/// `true` when it changes nothing.
pub fn changes_nothing(name: &str) -> bool {
    static READERS: OnceLock<Vec<&'static str>> = OnceLock::new();

    let readers = READERS.get_or_init(|| {
        let mut names: Vec<&'static str> =
            tools_read::tools().iter().map(|tool| tool.name).collect();

        names.extend(["list_events", "get_handler", "get_state_type"]);
        names
    });

    name.starts_with("resources/") || readers.contains(&name) || tools_view::is_view_tool(name)
}

/// Handles a client's tool call in the window, with the person's safeguards around it:
///
/// 1. A tool that reaches outside the project, runs anything but the build, or ends Chassis
///    is refused, and so is saving while changes wait for review ([`safety::refusal`]).
/// 2. The call is listed in its turn; after **Stop**, a call of the turn that changes something
///    is refused ([`Activity::begin`]).
/// 3. A destructive tool asks the person first, and answers once they choose
///    ([`safety::confirm`]).
/// 4. With review on, the call's edits wait for review instead of being recorded
///    ([review mode](review)).
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `call` - The tool call; answered now, or later for `build` and a destructive tool.
fn handle_call(
    state: &mut ChassisState,
    ui: &mut pushrod::engine::Ui<ChassisState>,
    call: &ToolCall,
) {
    if let Some(client) = &call.client
        && state.assistant.activity.client() != Some(client.as_str())
    {
        state.assistant.activity.set_client(Some(client.clone()));
    }

    if let Some(reason) = safety::refusal(&call.name, state.assistant.review.is_pending()) {
        call.answer(Err(reason));
        return;
    }

    let changes = !changes_nothing(&call.name);

    // The resource list and reads are how a client looks around; they are not listed.
    if !call.name.starts_with("resources/")
        && let Err(message) = state
            .assistant
            .activity
            .begin(&call.name, &call.arguments, changes)
    {
        call.answer(Err(message));
        return;
    }

    // `build` answers when the build ends, so it takes the call's answer with it.
    if call.name == tools_code::BUILD {
        tools_code::build(state, ui, &call.arguments, call.later());
        return;
    }

    if safety::is_destructive(&call.name) {
        safety::confirm(state, ui, call.later());
        return;
    }

    state.assistant.review.holding = changes && state.settings.assistant.review_changes;
    state.assistant.review.call = Some((call.name.clone(), call.arguments.clone()));

    let reply = run_tool(state, ui, &call.name, &call.arguments);

    state.assistant.review.holding = false;
    state.assistant.review.call = None;
    call.answer(reply);
}

/// Connects the assistant to the window: **Allow Connections** turns connections on and off,
/// and tool calls run on the UI thread as they arrive.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `item` - The **Allow Connections** item; `None` to connect the tool calls only.
/// * `connect_item` - The **Connect…** item; `None` for none.
pub fn connect(
    engine: &mut Engine<ChassisState>,
    item: Option<WidgetId>,
    connect_item: Option<WidgetId>,
) {
    if let Some(item) = item {
        engine.on_activate(item, |state: &mut ChassisState, ui| {
            let allow = !state.assistant.is_listening();

            allow_connections(state, ui, allow);
        });
    }

    if let Some(item) = connect_item {
        engine.on_click(item, |state: &mut ChassisState, ui| {
            connect_dialog::open(state, ui);
        });
    }

    engine.on_custom::<ToolCall, _>(|state: &mut ChassisState, ui, _source, call| {
        handle_call(state, ui, call);
        panel::refresh(state, ui);
    });
    engine.on_custom::<ClientConnected, _>(|state: &mut ChassisState, ui, _source, client| {
        state.assistant.activity.set_client(client.name.clone());
        panel::refresh(state, ui);
    });
    engine.on_custom::<BuildEvent, _>(|state: &mut ChassisState, _ui, _source, event| {
        if let BuildEvent::Finished(outcome) = event {
            tools_code::build_finished(state, outcome);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_off_local_and_with_a_token() {
        let settings = AssistantSettings::default();

        assert!(!settings.allow_connections);
        assert_eq!(settings.address, IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));
        assert_eq!(settings.port, 0);
        assert!(settings.require_token);
        assert!(settings.review_changes);
        assert_eq!(AssistantSettings::from_json(None), settings);
        assert_eq!(AssistantSettings::from_json(Some(&json!({}))), settings);
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let settings = AssistantSettings {
            allow_connections: true,
            address: "::1".parse().unwrap(),
            port: 47821,
            require_token: false,
            token: Some("abc123".into()),
            last_port: Some(50000),
            review_changes: false,
        };

        assert_eq!(
            AssistantSettings::from_json(Some(&settings.to_json())),
            settings
        );
    }

    #[test]
    fn wrong_fields_get_their_defaults() {
        let settings = AssistantSettings::from_json(Some(&json!({
            "allow_connections": "yes",
            "address": "not an address",
            "port": 70000,
            "require_token": 1,
            "token": "",
            "last_port": 0,
            "review_changes": "no",
        })));

        assert_eq!(settings, AssistantSettings::default());
    }

    #[test]
    fn a_free_port_tries_the_last_one_first() {
        let mut settings = AssistantSettings::default();

        assert_eq!(settings.ports(), [0]);
        settings.last_port = Some(47821);
        assert_eq!(settings.ports(), [47821, 0]);
        settings.port = 50000;
        assert_eq!(settings.ports(), [50000]);
    }

    #[test]
    fn tokens_are_long_random_and_hexadecimal() {
        let first = new_token().unwrap();
        let second = new_token().unwrap();

        assert_eq!(first.len(), TOKEN_BYTES * 2);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn only_tools_that_look_change_nothing() {
        for tool in [
            "get_form",
            "list_events",
            "get_handler",
            "view.render_form",
            "resources/list",
        ] {
            assert!(changes_nothing(tool), "{tool}");
        }

        for tool in [
            "add_widget",
            "set_handler",
            "build",
            "form.add_widget",
            "edit.undo",
        ] {
            assert!(!changes_nothing(tool), "{tool}");
        }
    }
}
