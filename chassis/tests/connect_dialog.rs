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

//! Tests for the Connect dialog (**Tools ▸ Assistant ▸ Connect…**): that it opens from the menu,
//! shows the address, the token, and the setup of each tab, copies them, regenerates the token,
//! and that **Test** tells whether a client has connected, driven headless.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use chassis::app::{self, ChassisState, MENUS, WINDOW_H, WINDOW_W};
use chassis::assistant::CONNECT;
use chassis::assistant::connect_dialog::{
    CONNECTED, NO_CLIENT, OFF, PRIVACY, STATUS_OFF, TABS, WAITING, masked, setup_text,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::TextArea;

/// The window and its state.
struct Fixture {
    engine: Engine<ChassisState>,
    state: ChassisState,
}

impl Fixture {
    /// Builds the window.
    fn new() -> Self {
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let state = app::build(&mut engine);
        let mut fixture = Self { engine, state };

        fixture.settle();
        fixture
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let extent = self.engine.widgets().get(id).unwrap().get_size();
        let origin = self.engine.widgets().absolute_origin(id);
        let position = point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        );
        let (button, clicks) = (MouseButton::Left, 1);

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Opens the dialog through the menus: Tools, Assistant, Connect….
    fn open(&mut self) {
        let bar = self.state.ids.menu_bar;
        let tools = MENUS.len() - 2;
        let title = self
            .engine
            .widgets()
            .get_as::<MenuBar>(bar)
            .unwrap()
            .titles()[tools];
        let menu = self
            .engine
            .widgets()
            .get_as::<MenuBar>(bar)
            .unwrap()
            .menus()[tools];
        let assistant = self.engine.widgets().get_as::<Menu>(menu).unwrap().items()[0];

        self.click(title);
        self.click(assistant);

        let connect = self.state.assistant.connect_item.expect("the item exists");

        assert_eq!(
            self.engine
                .widgets()
                .get_as::<MenuItem>(connect)
                .unwrap()
                .get_text(),
            CONNECT
        );
        self.click(connect);
    }

    /// The text of a box or a line.
    fn text(&mut self, id: WidgetId) -> String {
        let cache = self.engine.widgets();

        match cache.get_as::<TextArea>(id) {
            Some(area) => area.text(),
            None => cache.get_as::<Text>(id).unwrap().get_text(),
        }
    }

    /// Whether a button is enabled.
    fn enabled(&mut self, id: WidgetId) -> bool {
        self.engine.widgets().get(id).unwrap().is_enabled()
    }

    /// Takes the text the dialog put on the clipboard.
    fn clipboard(&mut self) -> Option<String> {
        self.engine.widgets().take_clipboard_write()
    }

    /// Turns the check box on, as a click does.
    fn allow(&mut self) {
        let ids = self.state.ids.connect_dialog;

        self.click(ids.allow);
    }

    /// The address the server listens at.
    fn address(&self) -> SocketAddr {
        self.state.assistant.server().unwrap().address()
    }
}

/// Sends an MCP request with a token and reads the response head, as a client's first call does.
fn knock(address: SocketAddr, token: &str) {
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test-client","version":"1.0"}}}"#;
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\nAuthorization: Bearer {token}\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(address).unwrap();
    let mut head = [0u8; 64];

    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    assert!(stream.read(&mut head).unwrap() > 0);
}

#[test]
fn connect_is_in_the_assistant_submenu_and_opens_the_dialog() {
    let mut f = Fixture::new();
    let ids = f.state.ids.connect_dialog;

    assert!(f.state.assistant.connect_item.is_some());
    assert_eq!(f.engine.widgets().top_modal(), None);
    f.open();
    assert_eq!(f.engine.widgets().top_modal(), Some(ids.root));
}

#[test]
fn while_connections_are_off_the_dialog_says_so() {
    let mut f = Fixture::new();
    let ids = f.state.ids.connect_dialog;

    f.open();
    assert!(
        !f.engine
            .widgets()
            .get_as::<CheckBox>(ids.allow)
            .unwrap()
            .is_checked()
    );
    assert_eq!(f.text(ids.address), "Off");
    assert_eq!(f.text(ids.setup), OFF);
    assert_eq!(f.text(ids.status), STATUS_OFF);
    assert!(!f.enabled(ids.copy_address) && !f.enabled(ids.copy_setup) && !f.enabled(ids.test));
}

#[test]
fn the_check_box_turns_connections_on_and_shows_the_address_and_token() {
    let mut f = Fixture::new();
    let ids = f.state.ids.connect_dialog;

    f.open();
    f.allow();
    assert!(f.state.assistant.is_listening());
    assert!(
        f.engine
            .widgets()
            .get_as::<CheckBox>(ids.allow)
            .unwrap()
            .is_checked()
    );

    let url = f.state.assistant.server().unwrap().url();
    let token = f.state.settings.assistant.token.clone().unwrap();

    assert_eq!(f.text(ids.address), url);
    assert_eq!(f.text(ids.token), masked(&token));
    assert!(!f.text(ids.token).contains(&token));
    assert_eq!(f.text(ids.status), WAITING);
    assert!(f.enabled(ids.copy_address) && f.enabled(ids.copy_token) && f.enabled(ids.test));

    // Unchecking turns them off again.
    f.allow();
    assert!(!f.state.assistant.is_listening());
    assert_eq!(f.text(ids.status), STATUS_OFF);
}

#[test]
fn each_tab_shows_its_setup_and_copy_copies_it() {
    let mut f = Fixture::new();
    let ids = f.state.ids.connect_dialog;

    f.open();
    f.allow();

    let url = f.state.assistant.server().unwrap().url();
    let token = f.state.settings.assistant.token.clone().unwrap();

    for (tab, title) in TABS.iter().enumerate() {
        let tabs = f
            .engine
            .widgets()
            .get_as::<TabView>(ids.tabs)
            .unwrap()
            .tabs();

        f.click(tabs[tab]);

        let setup = setup_text(tab, &url, Some(&token));

        assert_eq!(f.text(ids.setup), setup, "{title}");
        assert!(setup.contains(&url) && setup.contains(&token), "{title}");
        f.click(ids.copy_setup);
        assert_eq!(f.clipboard(), Some(setup), "{title}");
    }

    f.click(ids.copy_address);
    assert_eq!(f.clipboard(), Some(url));
    f.click(ids.copy_token);
    assert_eq!(f.clipboard(), Some(token));
    assert!(f.text(ids.status).contains("copied"));
}

#[test]
fn the_first_tab_is_the_claude_code_command() {
    let mut f = Fixture::new();
    let ids = f.state.ids.connect_dialog;

    f.open();
    f.allow();

    let setup = f.text(ids.setup);

    assert!(setup.starts_with("claude mcp add --transport http chassis http://127.0.0.1:"));
    assert!(setup.contains("--header \"Authorization: Bearer "));
}

#[test]
fn regenerate_makes_a_new_token_and_restarts_the_server() {
    let mut f = Fixture::new();
    let ids = f.state.ids.connect_dialog;

    f.open();
    f.allow();

    let old = f.state.settings.assistant.token.clone().unwrap();

    f.click(ids.regenerate);

    let new = f.state.settings.assistant.token.clone().unwrap();

    assert_ne!(old, new);
    assert_eq!(new.len(), 64);
    assert!(f.state.assistant.is_listening());
    assert!(f.text(ids.setup).contains(&new));
    assert!(!f.text(ids.setup).contains(&old));
    assert!(f.text(ids.status).contains("new token"));
}

#[test]
fn test_tells_whether_a_client_has_connected() {
    let mut f = Fixture::new();
    let ids = f.state.ids.connect_dialog;

    f.open();
    f.allow();
    f.click(ids.test);
    assert_eq!(f.text(ids.status), NO_CLIENT);

    // A request without the token is not a client.
    let address = f.address();

    knock(address, "wrong");
    f.click(ids.test);
    assert_eq!(f.text(ids.status), NO_CLIENT);

    let token = f.state.settings.assistant.token.clone().unwrap();

    knock(address, &token);
    f.click(ids.test);
    assert_eq!(f.text(ids.status), CONNECTED);
}

#[test]
fn the_dialog_states_what_leaves_the_computer() {
    let mut f = Fixture::new();
    let ids = f.state.ids.connect_dialog;

    f.open();

    assert_eq!(f.text(ids.privacy), PRIVACY);
    assert!(chassis::assistant::connect_dialog::PRIVACY.contains("sends nothing anywhere"));
    assert!(chassis::assistant::connect_dialog::PRIVACY.contains("your own client"));
}
