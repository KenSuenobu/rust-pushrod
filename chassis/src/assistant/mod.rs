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
//! **Tools ▸ Assistant ▸ Settings…** opens the [settings](settings_dialog): what waits for
//! review, what asks first, which tools are offered, and how far they reach.  They are per user:
//! they are kept with Chassis's own [settings](crate::settings), never in the project, so opening
//! someone else's project can't turn the connection on.  A project's `assistant.toml` can only
//! tighten them.  One [policy] combines the two, and everything here consults it.
//!
//! The [read tools](tools_read) show the assistant the project: its forms and their widget trees,
//! the widget types and properties that exist, the selection, the resources, and the build
//! errors.  They change nothing.  The [write tools](tools_write) edit forms and resources:
//! each is made of [command catalog](Catalog) commands, and the calls made for one request are one
//! undo step, named for it, such as `Assistant: add a Cancel button`.  The catalog's commands are
//! tools too.
//!
//! A person without an MCP client can use the [chat] in the inspector instead: Chassis calls a
//! model's API itself, through a [provider], with the person's own key from the system's
//! [keychain].  Its calls are the same tool calls, and everything below holds for them too.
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
//! turn's tool calls and its **Undo** ([activity]), **Review changes before applying** (on by
//! default: edits wait for **Apply** or **Discard**, see [review]), and **Stop**.  Deleting a
//! form, a widget tree, or another resource asks first, and nothing outside the open project is
//! reachable ([safety]), unless the person's settings say otherwise.
//!
//! ```mermaid
//! flowchart LR
//!     menu[Tools ▸ Assistant ▸ Allow Connections] -->|on| start[Server::start on 127.0.0.1]
//!     menu -->|off| stop[Server::stop: clients disconnected]
//!     client[MCP client] -->|HTTP, Bearer token| start
//!     stdio[chassis --mcp-stdio project] --> serve[serve_stdio]
//!     start --> call[Tool call posted to the UI thread]
//!     serve --> call
//!     chat[The chat, with the person's API key] -->|Provider, on a worker thread| call
//!     settings[The person's settings] --> policy[AssistantPolicy]
//!     rules[The project's assistant.toml, tightening] --> policy
//!     policy --> guard
//!     call --> guard[Policy, Stop, and the activity log]
//!     guard --> read[Read tools: look, never change]
//!     guard --> code[Code tools: handlers and builds]
//!     guard --> write[Write tools: one undo step per turn]
//!     write --> review[Review: held until Apply or Discard]
//!     write --> catalog
//!     guard --> catalog[Command catalog: runs through undo]
//! ```

pub mod activity;
pub mod ask_dialog;
pub mod chat;
pub mod connect_dialog;
#[cfg(test)]
mod flow_tests;
pub mod keychain;
pub mod panel;
pub mod policy;
pub mod provider;
pub mod review;
pub mod safety;
pub mod server;
pub mod settings;
pub mod settings_dialog;
pub mod tools_code;
pub mod tools_read;
mod tools_view;
pub mod tools_write;

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, OnceLock};

use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Sender, Ui};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::menu::{Menu, MenuItem};
use serde_json::Value;

use crate::app::{self, ChassisState};
use crate::build::BuildEvent;
use crate::commands::CommandHost;
use crate::commands::catalog::Catalog;
use crate::web;
use activity::Activity;
use chat::ChatState;
use policy::{AssistantPolicy, ProjectRules};
use review::Review;
use server::{ClientConnected, LIST_TOOLS, LaterReply, Server, ToolCall, ToolReply};
pub use settings::{AssistantSettings, DEFAULT_ADDRESS};
use settings::{EXPOSED, KeepLog};

/// The title of the **Tools** menu's submenu that holds the assistant's commands.
pub const MENU_TITLE: &str = "Assistant";

/// The label of the submenu's item that turns connections on and off.
pub const ALLOW_CONNECTIONS: &str = "Allow Connections";

/// The label of the submenu's item that opens the [Connect dialog](connect_dialog).
pub const CONNECT: &str = "Connect…";

/// The label of the submenu's item that opens the [settings](settings_dialog).
pub const SETTINGS: &str = "Settings…";

/// The label of the submenu's item that opens the [Assistant panel](panel), so what an assistant
/// did, and **Stop**, are at hand even with the connected indicator hidden.
pub const ACTIVITY: &str = "Activity…";

/// The label of the submenu's item that opens the [chat].
pub const CHAT: &str = "Chat…";

/// The label of the submenu's item that starts another conversation in the [chat].
pub const NEW_CHAT: &str = "New Chat";

/// The label of the submenu's item that removes the [chat]'s API key from the keychain.
pub const REMOVE_KEY: &str = "Remove Chat Key";

/// How many random bytes a token has; it is written as twice as many hexadecimal digits.
const TOKEN_BYTES: usize = 32;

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

/// Where the server listens and what it asks for: the address, the port (0 for a free one), and
/// whether requests need the token.  A server that listens elsewhere is restarted.
type Endpoint = (IpAddr, u16, bool);

/// Returns the ports to try, in order: the chosen port, or the one taken last time and then any
/// free one.
///
/// # Arguments
///
/// * `port` - The port chosen; 0 for a free one.
/// * `last` - The free port taken last time.
///
/// # Returns
///
/// The ports; 0 stands for any free port.
fn ports(port: u16, last: Option<u16>) -> Vec<u16> {
    match (port, last) {
        (0, Some(last)) => vec![last, 0],
        (port, _) => vec![port],
    }
}

/// The assistant's part of the window: the submenu's items, and the server while it listens.
#[derive(Debug, Clone)]
pub struct AssistantState {
    /// Posts tool calls to the UI thread.
    sender: Sender,
    /// The **Allow Connections** item; `None` until the menu bar is built.
    pub item: Option<WidgetId>,
    /// The **Connect…** item; `None` until the menu bar is built.
    pub connect_item: Option<WidgetId>,
    /// The **Settings…** item; `None` until the menu bar is built.
    pub settings_item: Option<WidgetId>,
    /// The **Activity…** item; `None` until the menu bar is built.
    pub activity_item: Option<WidgetId>,
    /// The **Chat…** item; `None` until the menu bar is built.
    pub chat_item: Option<WidgetId>,
    /// The **New Chat** item; `None` until the menu bar is built.
    pub new_chat_item: Option<WidgetId>,
    /// The **Remove Chat Key** item; `None` until the menu bar is built.
    pub remove_key_item: Option<WidgetId>,
    /// The server while it listens.
    server: Option<Arc<Server>>,
    /// Where the server listens; `None` while it does not.
    endpoint: Option<Endpoint>,
    /// The open project's rules keep connections off that would be on otherwise.
    paused: bool,
    /// The open project's own rules, which tighten the person's settings.
    pub rules: ProjectRules,
    /// What is wrong with the open project's rules; `None` when nothing is.
    pub rules_problem: Option<String>,
    /// The settings as the open [settings dialog](settings_dialog) shows them, not saved yet.
    pub draft: AssistantSettings,
    /// The setting being typed in the settings dialog's prompt.
    pub typing: Option<settings_dialog::Typed>,
    /// The `build` calls waiting for the build to end.
    pub(crate) builds: Vec<LaterReply>,
    /// What the assistant has done: the client, and each turn's calls.
    pub activity: Activity,
    /// The changes waiting for review.
    pub review: Review,
    /// The [Assistant panel](panel) is open.
    pub panel_open: bool,
    /// The [chat].
    pub chat: ChatState,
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
            settings_item: None,
            activity_item: None,
            chat_item: None,
            new_chat_item: None,
            remove_key_item: None,
            server: None,
            endpoint: None,
            paused: false,
            rules: ProjectRules::default(),
            rules_problem: None,
            draft: AssistantSettings::default(),
            typing: None,
            builds: Vec::new(),
            activity: Activity::default(),
            review: Review::default(),
            panel_open: false,
            chat: ChatState::default(),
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
            self.endpoint = None;
            self.activity.set_client(None);
        }
    }

    /// Starts the server as the policy says, trying each [port](ports) in turn.  Makes the token
    /// first, if one is needed and there is none, and remembers a free port it took.
    ///
    /// # Arguments
    ///
    /// * `policy` - Where to listen, and whether requests need the token.
    /// * `settings` - The person's settings, which hold the token and the last port; both may be
    ///   filled in.
    ///
    /// # Returns
    ///
    /// The address a client connects to.
    ///
    /// # Errors
    ///
    /// The last error when no port could be listened on, or no token made.
    fn start(
        &mut self,
        policy: &AssistantPolicy,
        settings: &mut AssistantSettings,
    ) -> io::Result<String> {
        self.stop();

        let token = if policy.require_token {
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

        for port in ports(policy.port, settings.last_port) {
            let address = SocketAddr::new(policy.address, port);

            match Server::start(address, token.clone(), self.sender.clone()) {
                Ok(server) => {
                    if policy.port == 0 {
                        settings.last_port = Some(server.address().port());
                    }

                    let url = server.url();

                    self.server = Some(Arc::new(server));
                    self.endpoint = Some(endpoint(policy));
                    return Ok(url);
                }
                Err(e) => error = e,
            }
        }

        Err(error)
    }
}

/// Returns where a policy has the server listen.
///
/// # Arguments
///
/// * `policy` - The policy.
///
/// # Returns
///
/// The endpoint.
fn endpoint(policy: &AssistantPolicy) -> Endpoint {
    (policy.address, policy.port, policy.require_token)
}

/// Returns the **Tools** menu's **Assistant** item, with its submenu: **Allow Connections**,
/// unchecked, **Connect…**, **Settings…**, **Activity…**, **Chat…**, **New Chat**, and **Remove
/// Chat Key**.  In a browser the item is disabled, and its tooltip says why.
///
/// # Returns
///
/// The item.
pub fn menu_item() -> MenuItem {
    let mut assistant = MenuItem::new(MENU_TITLE).submenu(
        Menu::new(MENU_TITLE)
            .item(MenuItem::new(ALLOW_CONNECTIONS).checkable(false))
            .item(MenuItem::new(CONNECT))
            .item(MenuItem::new(SETTINGS))
            .item(MenuItem::new(ACTIVITY))
            .item(MenuItem::new(CHAT))
            .item(MenuItem::new(NEW_CHAT))
            .item(MenuItem::new(REMOVE_KEY)),
    );

    if web::BROWSER {
        assistant.set_enabled(false);
        assistant.set_tooltip(web::ASSISTANT);
    }

    assistant
}

/// Returns one of the items in the submenu of the item [`menu_item`] made.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `item` - The **Assistant** item, once it is in the menu.
/// * `index` - The item's place in the submenu.
///
/// # Returns
///
/// The item; `None` if `item` has no submenu.
fn submenu_item(cache: &WidgetCache, item: WidgetId, index: usize) -> Option<WidgetId> {
    cache
        .get_as::<MenuItem>(item)
        .and_then(MenuItem::submenu_id)
        .and_then(|id| cache.get_as::<Menu>(id))
        .and_then(|menu| menu.items().get(index).copied())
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
    submenu_item(cache, item, 0)
}

/// Notes the submenu's items, once the menu bar is built.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `item` - The **Assistant** item, once it is in the menu.
/// * `assistant` - The assistant's state, which gets the items.
pub fn find_items(cache: &WidgetCache, item: WidgetId, assistant: &mut AssistantState) {
    assistant.item = allow_item(cache, item);
    assistant.connect_item = submenu_item(cache, item, 1);
    assistant.settings_item = submenu_item(cache, item, 2);
    assistant.activity_item = submenu_item(cache, item, 3);
    assistant.chat_item = submenu_item(cache, item, 4);
    assistant.new_chat_item = submenu_item(cache, item, 5);
    assistant.remove_key_item = submenu_item(cache, item, 6);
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
/// says why.  When the open project's rules keep them off, they come on with the next project
/// that allows them.
///
/// It does not ask about listening beyond this computer without a token:
/// [`request_connections`] does.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `allow` - `true` to listen for clients.
pub fn allow_connections(state: &mut ChassisState, host: &mut impl CommandHost, allow: bool) {
    state.settings.assistant.allow_connections = allow;
    state.assistant.paused = false;

    let policy = policy::of(state);

    if !allow {
        state.assistant.stop();
        state.message = "Assistant connections are off".into();
    } else if !policy.allow_connections {
        state.assistant.stop();
        state.assistant.paused = true;
        state.message = format!(
            "This project's {} keeps assistant connections off",
            policy::RULES_FILE
        );
    } else {
        match state
            .assistant
            .start(&policy, &mut state.settings.assistant)
        {
            Ok(url) => state.message = format!("Assistants can connect at {url}"),
            Err(error) => {
                state.settings.assistant.allow_connections = false;
                state.message = format!("Assistant connections could not start: {error}");
            }
        }
    }

    // Saving never stops Chassis; the choice still holds until Chassis closes.
    let _ = state.settings.save();
    show(host.widgets(), state);
    app::refresh_status(host.widgets(), state);
}

/// Turns connections on or off for the person, asking first, every time, when Chassis would
/// listen beyond this computer without a token.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `allow` - `true` to listen for clients.
pub fn request_connections(state: &mut ChassisState, ui: &mut Ui<ChassisState>, allow: bool) {
    // The policy as it is once connections are on.
    let exposed = allow && policy::of(state).is_exposed();

    if !exposed {
        allow_connections(state, ui, allow);
        connect_dialog::show(state, ui.widgets());
        return;
    }

    ask_dialog::open(state, ui, EXPOSED, |state, ui, go_on| {
        if go_on {
            allow_connections(state, ui, true);
        }

        show(ui.widgets(), state);
        connect_dialog::show(state, ui.widgets());
    });
    // The check marks stay off until the person says so.
    show(ui.widgets(), state);
    connect_dialog::show(state, ui.widgets());
}

/// Brings the server in line with the policy after the open project or its rules changed: a
/// project whose rules forbid connections pauses them, and one that needs another address or
/// the token restarts the server.  Connections the person never turned on stay off, and it never
/// starts listening beyond this computer without a token: only the person does.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
fn follow_project(state: &mut ChassisState, host: &mut impl CommandHost) {
    if !state.assistant.is_listening() && !state.assistant.paused {
        return;
    }

    let policy = policy::of(state);

    if state.assistant.endpoint == Some(endpoint(&policy)) && policy.allow_connections {
        return;
    }

    if policy.allow_connections && policy.is_exposed() {
        state.assistant.stop();
        state.assistant.paused = false;
        state.message = EXPOSED_OFF.into();
        show(host.widgets(), state);
        app::refresh_status(host.widgets(), state);
        return;
    }

    let message = std::mem::take(&mut state.message);

    allow_connections(state, host, true);

    // Opening a project keeps its own message, unless its rules turned connections off.
    if !message.is_empty() && !state.assistant.paused {
        state.message = message;
        app::refresh_status(host.widgets(), state);
    }
}

/// What the status bar says when connections were left on beyond this computer without a token,
/// so Chassis does not turn them on by itself.
const EXPOSED_OFF: &str = "Assistant connections are off: turn them on again to listen beyond this computer without a token";

/// Reads the open project's own rules, and its saved activity log, once the project is open.
/// The [chat] starts over: its conversation was about the project before.
///
/// # Arguments
///
/// * `state` - The application state, with the project.
/// * `host` - The engine or a `Ui` handle.
pub(crate) fn project_opened(state: &mut ChassisState, host: &mut impl CommandHost) {
    let Some(project) = &state.project else {
        return;
    };
    let (rules, problem) = ProjectRules::load(project.storage().as_ref());
    let log = state
        .settings
        .project(project.root())
        .map(|remembered| remembered.log.clone())
        .unwrap_or_default();

    state.assistant.rules = rules;
    state.assistant.rules_problem = problem.clone();

    if let Some(turn) = state.assistant.chat.turn() {
        state.assistant.activity.finish(turn);
    }

    state.assistant.chat.clear();

    if policy::of(state).keep_log == KeepLog::Workspace {
        state.assistant.activity.restore(&log);
    }

    follow_project(state, host);

    if let Some(problem) = problem {
        state.message = problem;
    }

    app::refresh_status(host.widgets(), state);
}

/// Starts listening at start, when the person left connections on.  Listening beyond this
/// computer without a token is not started: the person turns it on again, and is asked.
///
/// # Arguments
///
/// * `state` - The application state, with the settings loaded.
/// * `host` - The engine or a `Ui` handle.
pub fn restore(state: &mut ChassisState, host: &mut impl CommandHost) {
    if !state.settings.assistant.allow_connections {
        return;
    }

    let policy = policy::of(state);

    if policy.allow_connections && policy.is_exposed() {
        state.message = EXPOSED_OFF.into();
        app::refresh_status(host.widgets(), state);
        return;
    }

    allow_connections(state, host, true);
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
    ui: &mut Ui<ChassisState>,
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

/// Handles a client's tool call in the window, or the [chat]'s, with the person's safeguards
/// around it.  What they are comes from one [policy](policy::of); a call of a chat reply that was
/// stopped is refused before any of them:
///
/// 1. Every call is refused while the open project's rules forbid connections, also one that
///    comes over standard input and output.
/// 2. A tool whose group the person does not offer is refused, and so is one that reaches
///    outside the project, runs the application, or ends Chassis, and saving while changes wait
///    for review ([`AssistantPolicy::refusal`]).
/// 3. The call is listed in its turn; after **Stop**, a call of the turn that changes something
///    is refused, and so is one past the limit of a turn ([`Activity::begin`]).
/// 4. A call that deletes a form, a widget with others inside, or another resource asks the
///    person first, and answers once they choose ([`safety::confirm`]).
/// 5. With review on for this kind of change, the call's edits wait for review instead of being
///    recorded ([review mode](review)).
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `call` - The tool call; answered now, or later for `build` and a call that asks.
fn handle_call(state: &mut ChassisState, ui: &mut Ui<ChassisState>, call: &ToolCall) {
    if let Some(client) = &call.client
        && state.assistant.activity.client() != Some(client.as_str())
    {
        state.assistant.activity.set_client(Some(client.clone()));
    }

    if chat::refuse_stopped(state, call) {
        return;
    }

    // Standard input and output needs no server, so stopping the server doesn't keep it out.
    if state.assistant.rules.forbids_connections() {
        call.answer(Err(format!(
            "this project's {} keeps assistant connections off",
            policy::RULES_FILE
        )));
        return;
    }

    let policy = policy::of(state);

    // The server lists only the tools the person offers.
    if call.name == LIST_TOOLS {
        call.answer(Ok(server::offered(&policy)));
        return;
    }

    let selected = state.drawer_selection.as_ref().map(|(kind, _)| *kind);

    if let Some(reason) = policy.refusal(&call.name, state.assistant.review.is_pending(), selected)
    {
        call.answer(Err(reason));
        return;
    }

    let changes = !changes_nothing(&call.name);

    // The resource list and reads are how a client looks around; they are not listed.
    if !call.name.starts_with("resources/") {
        let (name, arguments, max_calls) = (&call.name, &call.arguments, policy.max_calls);
        let reply = state.assistant.chat.turn();
        let activity = &mut state.assistant.activity;
        // The turn listed last may be a client's while a reply is being written.
        let listed = match reply.filter(|_| call.chat.is_some()) {
            Some(turn) => activity.begin_in(turn, name, arguments, changes, max_calls),
            None => activity
                .begin(name, arguments, changes, max_calls)
                .map(|_| ()),
        };

        if let Err(message) = listed {
            call.answer(Err(message));
            return;
        }

        if policy.keep_log == KeepLog::Off {
            activity.forget_earlier(reply);
        }
    }

    if call.chat.is_some() {
        chat::call_started(state, call);
    }

    // `build` answers when the build ends, so it takes the call's answer with it.
    if call.name == tools_code::BUILD {
        tools_code::build(state, ui, &call.arguments, call.later());
        return;
    }

    let held = changes && policy.reviews(&call.name);
    let deletion = match safety::destroys(state, ui.widgets(), &call.name, &call.arguments) {
        Ok(deletion) => deletion,
        Err(message) => {
            call.answer(Err(message));
            return;
        }
    };

    let arguments = match deletion {
        // A deletion that can't wait for review is made at once, so it counts as outside review.
        Some(deletion) if policy.confirms(held && deletion.reviewable) => {
            safety::confirm(state, ui, call, deletion);
            return;
        }
        // Only these name the resource that goes.
        Some(deletion) => deletion.arguments,
        None => call.arguments.clone(),
    };

    call.answer(perform(state, ui, &call.name, &arguments, held));
}

/// Runs a client's call that nothing holds back any more, with its edits held for review or
/// recorded.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `name` - The tool's name.
/// * `arguments` - Its arguments.
/// * `held` - `true` to hold its edits for review.
///
/// # Returns
///
/// The tool's reply.
pub(crate) fn perform(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    name: &str,
    arguments: &Value,
    held: bool,
) -> ToolReply {
    state.assistant.review.holding = held;
    state.assistant.review.call = Some((name.to_string(), arguments.clone()));

    // The menu's Delete asks in an alert of its own; a client's is asked for already.
    let reply = if safety::is_destructive(name) {
        safety::delete(state, ui, arguments)
    } else {
        run_tool(state, ui, name, arguments)
    };

    state.assistant.review.holding = false;
    state.assistant.review.call = None;
    reply
}

/// A command of the [chat]'s menu items.
type ChatCommand = fn(&mut ChassisState, &mut Ui<ChassisState>);

/// Connects the assistant to the window: the submenu's items, and the tool calls, which run on
/// the UI thread as they arrive.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `assistant` - The assistant's state, with the submenu's items ([`find_items`]).
pub fn connect(engine: &mut Engine<ChassisState>, assistant: &AssistantState) {
    if let Some(item) = assistant.item {
        engine.on_activate(item, |state: &mut ChassisState, ui| {
            let allow = !state.assistant.is_listening();

            request_connections(state, ui, allow);
        });
    }

    if let Some(item) = assistant.connect_item {
        engine.on_click(item, |state: &mut ChassisState, ui| {
            connect_dialog::open(state, ui);
        });
    }

    if let Some(item) = assistant.settings_item {
        engine.on_click(item, |state: &mut ChassisState, ui| {
            settings_dialog::open(state, ui);
        });
    }

    if let Some(item) = assistant.activity_item {
        engine.on_click(item, |state: &mut ChassisState, ui| {
            panel::open(state, ui);
        });
    }

    for (item, command) in [
        (assistant.chat_item, chat::open as ChatCommand),
        (assistant.new_chat_item, chat::start_over),
        (assistant.remove_key_item, chat::remove_key),
    ] {
        if let Some(item) = item {
            engine.on_click(item, command);
        }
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
    fn a_free_port_tries_the_last_one_first() {
        assert_eq!(ports(0, None), [0]);
        assert_eq!(ports(0, Some(47821)), [47821, 0]);
        assert_eq!(ports(50000, Some(47821)), [50000]);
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
