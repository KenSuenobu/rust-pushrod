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

//! Tests for the MCP server inside Chassis, driven headless over a real socket: off by default,
//! on this computer only, behind the token, tool calls run on the UI thread, and turning it off
//! disconnects clients at once.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use chassis::app::{self, ChassisState, MENUS, MenuEntry, WINDOW_H, WINDOW_W};
use chassis::assistant::policy::ProjectRules;
use chassis::assistant::server::PATH;
use chassis::assistant::settings::{ToolGroup, ToolGroups};
use chassis::assistant::{self, ALLOW_CONNECTIONS, AssistantSettings, MENU_TITLE};
use chassis::settings::Settings;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use serde_json::Value;

/// How long a test waits for the server before it fails.
const PATIENCE: Duration = Duration::from_secs(20);

/// The protocol version the tests' client asks for.
const PROTOCOL: &str = "2025-06-18";

/// Builds the window.
fn start() -> (Engine<ChassisState>, ChassisState) {
    let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = app::build(&mut engine);

    frame(&mut engine, &mut state);
    (engine, state)
}

/// Draws and runs one frame, which runs any tool call posted to the UI thread.
fn frame(engine: &mut Engine<ChassisState>, state: &mut ChassisState) {
    let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

    engine.widgets().draw_loop(&mut backend);
    engine.advance(Instant::now(), state);
}

/// Turns connections on and returns the address they are at.
fn listen(engine: &mut Engine<ChassisState>, state: &mut ChassisState) -> SocketAddr {
    assistant::allow_connections(state, engine, true);

    state
        .assistant
        .server()
        .expect("the server listens")
        .address()
}

/// An HTTP response, as the tests read it.
#[derive(Debug)]
struct Reply {
    /// The status code.
    status: u16,
    /// The header lines, as sent.
    head: String,
    /// The body, as sent (an event stream's chunks included).
    body: String,
}

impl Reply {
    /// Returns a header's value.
    fn header(&self, name: &str) -> Option<String> {
        self.head.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;

            key.eq_ignore_ascii_case(name)
                .then(|| value.trim().to_string())
        })
    }

    /// Returns the JSON-RPC message with an id, from a JSON body or an event stream.
    fn message(&self, id: u64) -> Value {
        self.body
            .lines()
            .map(|line| line.strip_prefix("data:").unwrap_or(line).trim())
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|message| message["id"] == id)
            .unwrap_or_else(|| panic!("no message {id} in {}", self.body))
    }
}

/// Sends one request to the server and reads the response: to its end, or, for a JSON-RPC
/// request, until its answer has come.
///
/// # Arguments
///
/// * `address` - The server.
/// * `path` - The path, such as `/mcp`.
/// * `headers` - Headers besides `Host`, `Content-Type`, `Accept`, and `Content-Length`.
/// * `body` - The JSON body.
fn post(address: SocketAddr, path: &str, headers: &[(&str, &str)], body: &str) -> Reply {
    let mut stream = TcpStream::connect(address).unwrap();
    let mut request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\nContent-Length: {}\r\n\
         Connection: close\r\n",
        body.len()
    );

    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }

    request.push_str("\r\n");
    request.push_str(body);
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    stream.write_all(request.as_bytes()).unwrap();

    let id = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|message| message["id"].as_u64());
    let mut received = Vec::new();
    let mut buffer = [0u8; 4096];

    loop {
        let read = stream.read(&mut buffer).unwrap_or(0);

        if read == 0 {
            break;
        }

        received.extend_from_slice(&buffer[..read]);

        let text = String::from_utf8_lossy(&received);

        if let Some(id) = id
            && let Some((_, body)) = text.split_once("\r\n\r\n")
            && body.contains(&format!("\"id\":{id}"))
            && body.contains("}\n")
        {
            break;
        }
    }

    let text = String::from_utf8_lossy(&received).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);

    Reply {
        status,
        head: head.to_string(),
        body: body.to_string(),
    }
}

/// An MCP session over HTTP.
#[derive(Debug, Clone)]
struct Session {
    /// The server.
    address: SocketAddr,
    /// The token requests carry.
    token: String,
    /// The session's id, from the answer to `initialize`.
    id: String,
}

/// Opens an MCP session: `initialize`, then `notifications/initialized`.
///
/// # Returns
///
/// The answer to `initialize`, and the session.
fn initialize(address: SocketAddr, token: &str) -> (Value, Session) {
    let bearer = format!("Bearer {token}");
    let reply = post(
        address,
        PATH,
        &[("Authorization", &bearer)],
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"{PROTOCOL}","capabilities":{{}},"clientInfo":{{"name":"test-client","version":"1.0"}}}}}}"#
        ),
    );

    assert_eq!(reply.status, 200, "{reply:?}");

    let session = reply.header("mcp-session-id").expect("a session id");
    let initialized = post(
        address,
        PATH,
        &[
            ("Authorization", &bearer),
            ("Mcp-Session-Id", &session),
            ("MCP-Protocol-Version", PROTOCOL),
        ],
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    );

    assert!(initialized.status < 300, "{initialized:?}");
    (
        reply.message(1),
        Session {
            address,
            token: token.to_string(),
            id: session,
        },
    )
}

/// Sends a JSON-RPC request in a session, from another thread, while the window runs frames
/// on this one, as Chassis's UI thread does.
///
/// # Returns
///
/// The answer.
fn request_while_running(
    engine: &mut Engine<ChassisState>,
    state: &mut ChassisState,
    session: &Session,
    id: u64,
    method: &str,
    params: &str,
) -> Value {
    let (sent, answer) = mpsc::channel();
    let bearer = format!("Bearer {}", session.token);
    let Session {
        address,
        id: session,
        ..
    } = session.clone();
    let body = format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{params}}}"#);

    std::thread::spawn(move || {
        let reply = post(
            address,
            PATH,
            &[
                ("Authorization", &bearer),
                ("Mcp-Session-Id", &session),
                ("MCP-Protocol-Version", PROTOCOL),
            ],
            &body,
        );
        let _ = sent.send(reply.message(id));
    });

    let deadline = Instant::now() + PATIENCE;

    loop {
        // The UI thread goes on drawing while the request is out.
        frame(engine, state);

        if let Ok(message) = answer.try_recv() {
            return message;
        }

        assert!(Instant::now() < deadline, "no answer to {method}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_tools_menu_has_allow_connections_unchecked() {
    let (mut engine, state) = start();
    let (title, entries) = MENUS[MENUS.len() - 2];

    assert_eq!(title, "Tools");
    assert_eq!(entries, &[MenuEntry::Assistant]);

    let menus = engine
        .widgets()
        .get_as::<MenuBar>(state.ids.menu_bar)
        .unwrap()
        .menus();
    let tools = engine
        .widgets()
        .get_as::<Menu>(menus[MENUS.len() - 2])
        .unwrap();

    assert_eq!(tools.title(), "Tools");

    let assistant_item = tools.items()[0];

    assert_eq!(
        engine
            .widgets()
            .get_as::<MenuItem>(assistant_item)
            .unwrap()
            .get_text(),
        MENU_TITLE
    );

    let item = state.assistant.item.expect("the item is in the menu");

    assert_eq!(
        assistant::allow_item(engine.widgets(), assistant_item),
        Some(item)
    );

    let allow = engine.widgets().get_as::<MenuItem>(item).unwrap();

    assert_eq!(allow.get_text(), ALLOW_CONNECTIONS);
    assert!(!allow.is_checked());
}

#[test]
fn connections_are_off_by_default() {
    let (mut engine, mut state) = start();

    assert_eq!(state.settings.assistant, AssistantSettings::default());
    assert!(!state.assistant.is_listening());

    // Restoring default settings at start listens for nothing.
    assistant::restore(&mut state, &mut engine);
    assert!(!state.assistant.is_listening());
}

#[test]
fn turning_connections_on_listens_on_this_computer_with_a_token() {
    let (mut engine, mut state) = start();
    let address = listen(&mut engine, &mut state);
    let server = state.assistant.server().unwrap();

    assert!(address.ip().is_loopback());
    assert_eq!(address.ip().to_string(), "127.0.0.1");
    assert_ne!(address.port(), 0);
    assert_eq!(server.url(), format!("http://{address}/mcp"));
    assert!(state.settings.assistant.allow_connections);
    assert_eq!(state.settings.assistant.last_port, Some(address.port()));
    assert_eq!(state.settings.assistant.token.as_ref().unwrap().len(), 64);
    assert!(state.message.contains(&server.url()), "{}", state.message);

    let item = state.assistant.item.unwrap();

    assert!(
        engine
            .widgets()
            .get_as::<MenuItem>(item)
            .unwrap()
            .is_checked()
    );
}

#[test]
fn requests_without_the_token_are_refused() {
    let (mut engine, mut state) = start();
    let address = listen(&mut engine, &mut state);
    let token = state.settings.assistant.token.clone().unwrap();
    let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;

    let none = post(address, PATH, &[], initialize);

    assert_eq!(none.status, 401, "{none:?}");
    assert_eq!(none.header("www-authenticate").as_deref(), Some("Bearer"));

    let wrong = post(
        address,
        PATH,
        &[("Authorization", "Bearer not-the-token")],
        initialize,
    );

    assert_eq!(wrong.status, 401);

    let basic = post(
        address,
        PATH,
        &[("Authorization", &format!("Basic {token}"))],
        initialize,
    );

    assert_eq!(basic.status, 401);

    // With the token, only the MCP path answers.
    let elsewhere = post(
        address,
        "/other",
        &[("Authorization", &format!("Bearer {token}"))],
        initialize,
    );

    assert_eq!(elsewhere.status, 404);
}

#[test]
fn without_the_token_setting_a_request_needs_none() {
    let (mut engine, mut state) = start();
    let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;

    state.settings.assistant.require_token = false;

    let address = listen(&mut engine, &mut state);

    assert_ne!(post(address, PATH, &[], initialize).status, 401);

    // A project that requires the token gets it back.
    state.assistant.rules = ProjectRules::parse("require_token = true").unwrap();

    let address = listen(&mut engine, &mut state);

    assert_eq!(post(address, PATH, &[], initialize).status, 401);
}

#[test]
fn chassis_listens_on_the_chosen_address_and_port() {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let chosen = free.local_addr().unwrap();
    let (mut engine, mut state) = start();

    drop(free);
    state.settings.assistant.address = chosen.ip();
    state.settings.assistant.port = chosen.port();
    assert_eq!(listen(&mut engine, &mut state), chosen);
}

#[test]
fn a_client_is_told_only_of_the_tools_offered() {
    let (mut engine, mut state) = start();

    state.settings.assistant.tool_groups = ToolGroups::of(&[ToolGroup::Read]);

    let address = listen(&mut engine, &mut state);
    let token = state.settings.assistant.token.clone().unwrap();
    let (_, session) = initialize(address, &token);
    let listed = request_while_running(&mut engine, &mut state, &session, 2, "tools/list", "{}");
    let tools = listed["result"]["tools"].as_array().unwrap();
    let has = |name: &str| tools.iter().any(|tool| tool["name"] == name);

    assert!(has("get_form") && has("read_file"));
    assert!(!has("add_widget") && !has("build") && !has("edit.undo"));
}

#[test]
fn a_client_with_the_token_sees_chassis_and_its_tools() {
    let (mut engine, mut state) = start();
    let address = listen(&mut engine, &mut state);
    let token = state.settings.assistant.token.clone().unwrap();
    let (initialized, session) = initialize(address, &token);
    let result = &initialized["result"];

    assert_eq!(result["serverInfo"]["name"], "chassis");
    assert!(result["capabilities"]["tools"].is_object());
    assert!(
        result["instructions"]
            .as_str()
            .unwrap()
            .contains("form designer for Pushrod")
    );

    let listed = request_while_running(&mut engine, &mut state, &session, 2, "tools/list", "{}");
    let tools = listed["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();

    for name in [
        "form.add_widget",
        "widget.set_property",
        "edit.undo",
        "help.about",
    ] {
        assert!(names.contains(&name), "{name} is a tool");
    }

    assert!(
        tools
            .iter()
            .all(|tool| tool["inputSchema"]["type"] == "object")
    );
}

#[test]
fn tool_calls_run_on_the_ui_thread() {
    let (mut engine, mut state) = start();
    let address = listen(&mut engine, &mut state);
    let token = state.settings.assistant.token.clone().unwrap();
    let (_, session) = initialize(address, &token);

    state.last_command = None;

    let called = request_while_running(
        &mut engine,
        &mut state,
        &session,
        3,
        "tools/call",
        r#"{"name":"help.about","arguments":{}}"#,
    );
    let result = &called["result"];

    assert_eq!(result["isError"], false, "{called}");

    let outcome: Value =
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();

    assert_eq!(outcome["command"], "help.about");
    // The command ran in the window's state, which only the UI thread holds.
    assert_eq!(state.last_command, Some(chassis::commands::Command::About));

    // A command the catalog refuses is a tool error, with the catalog's message.
    let refused = request_while_running(
        &mut engine,
        &mut state,
        &session,
        4,
        "tools/call",
        r#"{"name":"form.add_widgte","arguments":{}}"#,
    );

    assert_eq!(refused["result"]["isError"], true, "{refused}");
    assert!(
        refused["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("did you mean `form.add_widget`?")
    );
}

#[test]
fn turning_connections_off_disconnects_clients_at_once() {
    let (mut engine, mut state) = start();
    let address = listen(&mut engine, &mut state);
    let mut client = TcpStream::connect(address).unwrap();

    // Let the server take the connection.
    std::thread::sleep(Duration::from_millis(100));
    assistant::allow_connections(&mut state, &mut engine, false);

    assert!(!state.assistant.is_listening());
    assert!(!state.settings.assistant.allow_connections);
    assert!(
        !engine
            .widgets()
            .get_as::<MenuItem>(state.assistant.item.unwrap())
            .unwrap()
            .is_checked()
    );

    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();

    let mut buffer = [0u8; 16];

    match client.read(&mut buffer) {
        Ok(read) => assert_eq!(read, 0, "the connection is closed"),
        Err(error) => assert!(
            !matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ),
            "the connection is closed, not left waiting: {error}"
        ),
    }

    assert!(
        TcpStream::connect_timeout(&address, Duration::from_secs(2)).is_err(),
        "nobody listens any more"
    );
}

#[test]
fn the_token_and_port_are_kept_in_the_person_settings_only() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings.json");
    let (mut engine, mut state) = start();

    state.settings = Settings::load_from(file.clone());

    let address = listen(&mut engine, &mut state);
    let token = state.settings.assistant.token.clone().unwrap();
    let saved = Settings::load_from(file);

    assert!(saved.assistant.allow_connections);
    assert_eq!(saved.assistant.token.as_deref(), Some(token.as_str()));
    assert_eq!(saved.assistant.last_port, Some(address.port()));

    // Starting again with the saved settings listens again, with the same token.
    assistant::allow_connections(&mut state, &mut engine, false);

    let (mut engine, mut restarted) = start();

    restarted.settings = saved;
    assistant::restore(&mut restarted, &mut engine);
    assert!(restarted.assistant.is_listening());
    assert_eq!(
        restarted.settings.assistant.token.as_deref(),
        Some(token.as_str())
    );
}

#[test]
fn a_port_that_is_taken_leaves_connections_off_and_says_why() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (mut engine, mut state) = start();

    state.settings.assistant.port = taken.local_addr().unwrap().port();
    assistant::allow_connections(&mut state, &mut engine, true);

    assert!(!state.assistant.is_listening());
    assert!(!state.settings.assistant.allow_connections);
    assert!(
        state
            .message
            .starts_with("Assistant connections could not start"),
        "{}",
        state.message
    );
}
