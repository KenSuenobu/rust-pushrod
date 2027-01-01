// Devtools agent test: a client connects the way Chassis does (the connection file, then the
// socket) and inspects an application that runs headless on the test's main thread.
//
// The agent exists only with the `devtools` feature, in builds with debug assertions:
// `cargo test -p pushrod --features devtools --test devtools`.
#![cfg(all(feature = "devtools", debug_assertions))]

use interprocess::local_socket::traits::Stream as _;
use interprocess::local_socket::{GenericFilePath, GenericNamespaced, Stream, ToFsName, ToNsName};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::engine::{Engine, Sender};
use pushrod::event::{Event, EventCtx, EventMask, EventTarget, Propagation};
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::paint::Painter;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod::window::headless::HeadlessWindows;
use pushrod::window::{WindowOptions, WindowSet};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// A widget that emits `Clicked` when the mouse is released on it.
struct Probe {
    core: WidgetCore,
}

impl Widget for Probe {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let id = self.get_id();

        if let Event::PointerReleased {
            id: target,
            button,
            count,
            ..
        } = event
            && *target == id
        {
            ctx.emit(Event::Clicked {
                id,
                button: *button,
                count: *count,
            });
        }

        Propagation::Continue
    }
}

/// What the client asks the application's thread to do.
enum Step {
    /// Press and release the button on the probe, as a user would.
    Click,
    /// Stop the application.
    Done,
}

/// Stops the application when the client is done, also when one of its assertions fails.
struct Finish(Sender);

impl Drop for Finish {
    fn drop(&mut self) {
        self.0.post(EventTarget::ApplicationOnly, Step::Done);
    }
}

/// A connection to the agent, which a test may hand to another thread.
trait Channel: Read + Write + Send {}

impl Channel for Stream {}
impl Channel for TcpStream {}

/// A client of the agent.
struct Client {
    lines: BufReader<Box<dyn Channel>>,
    next_id: u64,
}

impl Client {
    /// Connects to the agent the connection file describes.
    fn connect(file: &Value) -> Self {
        let channel: Box<dyn Channel> = match file["transport"].as_str().unwrap() {
            "local_socket" => {
                let name = file["name"].as_str().unwrap();
                let name = if file["namespaced"].as_bool().unwrap() {
                    name.to_ns_name::<GenericNamespaced>().unwrap()
                } else {
                    name.to_fs_name::<GenericFilePath>().unwrap()
                };

                Box::new(Stream::connect(name).unwrap())
            }
            "tcp" => Box::new(TcpStream::connect(file["address"].as_str().unwrap()).unwrap()),
            other => panic!("unknown transport {other}"),
        };

        Self {
            lines: BufReader::new(channel),
            next_id: 1,
        }
    }

    /// Reads the next line, as JSON; `None` once the agent closed the connection.
    fn read(&mut self) -> Option<Value> {
        let mut line = String::new();

        match self.lines.read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(serde_json::from_str(&line).unwrap()),
        }
    }

    /// Sends a request and returns its reply, skipping the events that arrive before it.
    fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        let request = json!({ "id": id, "method": method, "params": params });

        self.next_id += 1;
        self.lines
            .get_mut()
            .write_all(format!("{request}\n").as_bytes())
            .unwrap();

        loop {
            let line = self.read().expect("the agent answers");

            if line["id"] == json!(id) {
                return line;
            }
        }
    }

    /// Sends a request that must succeed, and returns its result.
    fn result(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);

        assert_eq!(reply["ok"], json!(true), "{method}: {reply}");
        reply["result"].clone()
    }

    /// Sends a request that must be refused, and returns the error's code.
    fn refusal(&mut self, method: &str, params: Value) -> String {
        let reply = self.ask(method, params);

        assert_eq!(reply["ok"], json!(false), "{method}: {reply}");
        reply["error"]["code"].as_str().unwrap().to_string()
    }
}

/// Returns the value of one property from a `get_properties` result.
fn property(result: &Value, name: &str) -> Value {
    result["properties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|property| property["name"] == name)
        .unwrap_or_else(|| panic!("no property {name}"))["value"]
        .clone()
}

/// What the client does, on a thread of its own: everything a devtools client can.
fn inspect(file: &Path, window: u64, probe: WidgetId, steps: &Sender) {
    let file: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let token = file["token"].as_str().unwrap();

    assert_eq!(file["protocol"], json!(1));
    assert_eq!(file["pid"], json!(std::process::id()));

    // Without the token, every request is refused, and a wrong token ends the connection.
    let mut stranger = Client::connect(&file);
    let window_params = json!({ "window": window });

    assert_eq!(
        stranger.refusal("tree", window_params.clone()),
        "unauthorized"
    );
    assert_eq!(
        stranger.refusal(
            "set_property",
            json!({ "window": window, "widget": probe, "name": "width", "value": 1 })
        ),
        "unauthorized"
    );
    assert_eq!(
        stranger.refusal("hello", json!({ "token": "not the token" })),
        "unauthorized"
    );
    assert_eq!(stranger.read(), None, "the connection is closed");

    // With the token: the greeting lists the window.
    let mut client = Client::connect(&file);
    let greeting = client.result("hello", json!({ "token": token, "protocol": 1 }));

    assert_eq!(greeting["protocol"], json!(1));
    assert!(
        greeting["windows"]
            .as_array()
            .unwrap()
            .contains(&json!(window))
    );

    // The widget tree: IDs, types, names, bounds, flags.
    let tree = client.result("tree", window_params.clone());
    let widgets = tree["widgets"].as_array().unwrap();
    let listed = widgets
        .iter()
        .find(|widget| widget["id"] == json!(probe))
        .expect("the probe is in the tree");

    assert_eq!(widgets.len(), 2);
    assert_eq!(listed["name"], json!("save_button"));
    assert!(listed["type"].as_str().unwrap().ends_with("Probe"));
    assert_eq!(listed["parent"], json!(0));
    assert_eq!(
        listed["bounds"],
        json!({ "x": 10, "y": 10, "w": 60, "h": 20 })
    );
    assert_eq!(listed["flags"]["hidden"], json!(false));

    // Read a property, set it, and read it again.
    let params = json!({ "window": window, "widget": probe });

    assert_eq!(
        property(&client.result("get_properties", params.clone()), "width"),
        json!(60)
    );

    let changed = client.result(
        "set_property",
        json!({ "window": window, "widget": probe, "name": "width", "value": 80 }),
    );

    assert_eq!(changed["changed"], json!(true));
    assert_eq!(
        property(&client.result("get_properties", params.clone()), "width"),
        json!(80)
    );
    assert_eq!(
        client.refusal(
            "set_property",
            json!({ "window": window, "widget": probe, "name": "width", "value": "wide" })
        ),
        "invalid_property"
    );

    // Subscribe, have the application clicked, and receive the click.
    let subscribed = client.result(
        "subscribe_events",
        json!({ "window": window, "kinds": ["Clicked"] }),
    );

    assert_eq!(subscribed["subscribed"], json!(true));
    steps.post(EventTarget::ApplicationOnly, Step::Click);

    let click = client.read().expect("the click arrives");

    assert_eq!(click["event"], json!("Clicked"));
    assert_eq!(click["window"], json!(window));
    assert_eq!(click["widget"], json!(probe));

    // Pick the probe: the same press now selects it, and the application does not see it.
    assert_eq!(
        client.result("pick", window_params.clone())["picking"],
        json!(true)
    );
    steps.post(EventTarget::ApplicationOnly, Step::Click);
    assert_eq!(
        client.read().expect("the pick arrives"),
        json!({ "picked": probe, "window": window })
    );

    // The repaint overlay, and what each frame painted.
    assert_eq!(
        client.result("repaint_overlay", window_params.clone())["enabled"],
        json!(true)
    );
    client.result(
        "set_property",
        json!({ "window": window, "widget": probe, "name": "width", "value": 90 }),
    );
    client.result(
        "set_property",
        json!({ "window": window, "widget": probe, "name": "width", "value": 80 }),
    );

    let recent = client.result("stats", window_params.clone())["recent"].clone();

    assert!(
        recent.as_array().unwrap().iter().any(|frame| {
            frame["invalidated"]
                .as_array()
                .unwrap()
                .contains(&json!(probe))
        }),
        "{recent}"
    );
    assert_eq!(
        client.result(
            "repaint_overlay",
            json!({ "window": window, "enabled": false })
        )["enabled"],
        json!(false)
    );

    // Frame statistics.
    let stats = client.result("stats", window_params.clone());

    assert_eq!(stats["widgets"], json!(2));
    assert!(stats["frames"].as_u64().unwrap() >= 1, "{stats}");
    assert!(stats["invalidations"].as_u64().unwrap() >= 1, "{stats}");

    for name in [
        "frame_time_us",
        "average_frame_time_us",
        "longest_frame_time_us",
        "texture_count",
        "texture_bytes",
    ] {
        assert!(stats[name].is_u64(), "{name}: {stats}");
    }

    // The outline, and what is refused.
    assert_eq!(
        client.result("highlight", params)["highlighted"],
        json!(probe)
    );
    assert_eq!(
        client.refusal("reload_form", window_params.clone()),
        "invalid_request",
        "a reload needs the form file"
    );
    assert_eq!(
        client.refusal("no_such_method", window_params),
        "unknown_method"
    );
    assert_eq!(
        client.refusal("tree", json!({ "window": window + 1000 })),
        "unknown_window"
    );
}

/// Returns the connection file: in Cargo's target directory, the parent of the tests' temporary
/// folder.
fn connection_file() -> std::path::PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .parent()
        .unwrap()
        .join("chassis/devtools.json")
}

#[test]
fn a_window_set_answers_a_request_before_its_next_frame_is_due() {
    pushrod::devtools::start();

    // One frame a second: after the first frame, the next one isn't due for the rest of the test.
    let frame_time = Duration::from_secs(1);
    let mut windows = WindowSet::new(HeadlessWindows::new(), ());
    let mut engine = Engine::new(size(200, 100), 1);

    // Without timer events the window is idle once drawn: the loop waits for input, and does
    // not sleep until the next frame.
    engine.set_event_mask(EventMask::ALL & !EventMask::TIMER);

    let id = windows
        .open_window(engine, WindowOptions::new("Inspected", size(200, 100)))
        .unwrap();
    let window: u64 = id.to_string().parse().unwrap();
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(connection_file()).unwrap()).unwrap();
    let mut client = Client::connect(&file);

    // The socket thread answers `hello` itself, so the loop need not run for it.
    client.result("hello", json!({ "token": file["token"], "protocol": 1 }));

    // The window's first frame is always due, so this pass draws it.
    let before_frame = Instant::now();

    assert!(windows.step());

    // The request arrives right after that frame; its reply comes back on this channel.
    let (replies, reply) = mpsc::channel();

    std::thread::spawn(move || {
        let _ = replies.send(client.result("tree", json!({ "window": window })));
    });

    // Every pass before `frame_time` has gone by skips the drawing, so only the start of a pass
    // can answer.  The socket thread needs a moment to queue the request, hence more than one.
    let tree = loop {
        assert!(
            before_frame.elapsed() < frame_time,
            "no answer before the window's next frame was due"
        );
        assert!(windows.step());

        if let Ok(tree) = reply.recv_timeout(Duration::from_millis(10)) {
            break tree;
        }
    };

    assert_eq!(tree["window"], json!(window));
    assert_eq!(tree["widgets"].as_array().unwrap().len(), 1, "the root");
}

#[test]
fn a_client_inspects_and_changes_a_running_application() {
    // A client that waits for an answer that never comes must not hang the test run.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(120));
        eprintln!("the devtools test did not finish in two minutes");
        std::process::exit(2);
    });

    pushrod::devtools::start();

    let mut engine: Engine<u32> = Engine::new(size(200, 100), 60);
    let mut probe = Probe {
        core: WidgetCore::new(point(10, 10), size(60, 20)),
    };

    probe.core.set_event_mask(EventMask::ALL);
    probe.set_name(Some("save_button"));

    let probe = engine.add_widget(probe);

    engine.on_click(probe, |clicks, _ui| *clicks += 1);

    let mut backend = HeadlessBackend::new(size(200, 100));

    backend.stay_open = true;

    let mut events = engine.event_loop(Box::new(backend));
    let window: u64 = engine.window_id().to_string().parse().unwrap();
    let steps = engine.sender();
    let file = connection_file();
    let client = std::thread::spawn(move || {
        let finish = Finish(steps.clone());

        inspect(&file, window, probe, &steps);
        drop(finish);
    });
    let mut clicks = 0;

    // The application: an ordinary event loop, which also does what the client asks of it.
    while let Some(event) = engine.next_event_with(&mut events, &mut clicks) {
        match event.payload::<Step>() {
            Some(Step::Click) => {
                for pressed in [true, false] {
                    let position = point(20, 15);
                    let button = MouseButton::Left;
                    let input = if pressed {
                        InputEvent::MouseDown {
                            position,
                            button,
                            clicks: 1,
                        }
                    } else {
                        InputEvent::MouseUp {
                            position,
                            button,
                            clicks: 1,
                        }
                    };

                    engine.dispatch(input, &mut clicks);
                }
            }
            Some(Step::Done) => break,
            None => {}
        }
    }

    client.join().expect("the client's checks pass");

    assert_eq!(
        clicks, 1,
        "the application's own callback still ran, and only for the click that did not pick"
    );
    assert_eq!(
        engine.widgets().get(probe).unwrap().get_size(),
        size(80, 20),
        "the client's change reached the widget"
    );
}

/// A form `Main`: a box named `PANEL` holding `fields` boxes named `FIELD_0`, `FIELD_1`, and so
/// on, each with the same tooltip.
fn form(fields: usize, tooltip: &str) -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("test.box"));

    file.add_symbol(SymbolKind::Id, root, "PANEL");

    for field in 0..fields {
        let mut record = ObjectRecord::new("test.box");

        record.properties.push(Property::named(
            "tooltip",
            FormValue::Text(tooltip.to_string()),
        ));

        let number = file.add_object(Some(root), record);

        file.add_symbol(SymbolKind::Id, number, &format!("FIELD_{field}"));
    }

    file.add_form("Main", root);
    file
}

/// Encodes bytes as standard base64, as `reload_form` takes a form file.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();

    for chunk in bytes.chunks(3) {
        let group = chunk
            .iter()
            .fold(0u32, |group, byte| (group << 8) | u32::from(*byte))
            << (8 * (3 - chunk.len()));

        for digit in 0..4 {
            if digit <= chunk.len() {
                text.push(ALPHABET[(group >> (18 - 6 * digit)) as usize & 63] as char);
            } else {
                text.push('=');
            }
        }
    }

    text
}

/// What the client does, on a thread of its own: sends the application a changed form file.
fn reload(file: &Path, window: u64, field: WidgetId) {
    let file: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut client = Client::connect(&file);

    client.result("hello", json!({ "token": file["token"] }));

    // The form gets a second field, and the first one a new tooltip.
    let changed = form(2, "Your full name").to_bytes().unwrap();
    let result = client.result(
        "reload_form",
        json!({ "window": window, "bytes": base64(&changed) }),
    );
    let main = &result["forms"][0];

    assert_eq!(main["form"], json!("Main"));
    assert_eq!(main["kept"][1], json!({ "id": field, "name": "FIELD_0" }));
    assert_eq!(main["added"][0]["name"], json!("FIELD_1"));
    assert_eq!(main["removed"], json!([]));
    assert_eq!(
        main["unbound_events"][0]["name"],
        json!("FIELD_1"),
        "nothing listens to the new field"
    );

    // The request that follows sees the reloaded form.
    let window_params = json!({ "window": window });
    let tree = client.result("tree", window_params.clone());

    assert_eq!(tree["widgets"].as_array().unwrap().len(), 4);
    assert_eq!(
        property(
            &client.result(
                "get_properties",
                json!({ "window": window, "widget": field })
            ),
            "tooltip"
        ),
        json!("Your full name")
    );

    // A file that cannot be loaded is refused, and changes nothing.
    assert_eq!(
        client.refusal(
            "reload_form",
            json!({ "window": window, "bytes": base64(b"not a form file") })
        ),
        "reload_failed"
    );
    assert_eq!(
        client.result("tree", window_params)["widgets"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

#[test]
fn a_client_reloads_a_form_of_a_running_application() {
    // A client that waits for an answer that never comes must not hang the test run.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(120));
        eprintln!("the devtools reload test did not finish in two minutes");
        std::process::exit(2);
    });

    pushrod::devtools::start();

    let mut engine: Engine<u32> = Engine::new(size(200, 100), 60);

    engine
        .widget_registry()
        .register("test.box", |_| Ok(Box::new(RootWidget::new(size(40, 20)))));

    let handle = engine.load_form(&form(1, "Your name"), "Main").unwrap();
    let field = handle.named("FIELD_0").unwrap();

    // What the running application did to the field, which the form file knows nothing of.
    engine
        .widgets()
        .get_mut(field)
        .unwrap()
        .set_color(Color::RGB(1, 2, 3));

    let mut backend = HeadlessBackend::new(size(200, 100));

    backend.stay_open = true;

    let mut events = engine.event_loop(Box::new(backend));
    let window: u64 = engine.window_id().to_string().parse().unwrap();
    let steps = engine.sender();
    let file = connection_file();
    let client = std::thread::spawn(move || {
        let finish = Finish(steps);

        reload(&file, window, field);
        drop(finish);
    });
    let mut clicks = 0;

    while let Some(event) = engine.next_event_with(&mut events, &mut clicks) {
        if let Some(Step::Done) = event.payload::<Step>() {
            break;
        }
    }

    client.join().expect("the client's checks pass");

    let widget = engine.widgets().get(field).expect("the field was kept");

    assert_eq!(widget.tooltip(), "Your full name");
    assert_eq!(widget.get_color(), Color::RGB(1, 2, 3), "its state stayed");
    assert_eq!(engine.widgets().len(), 4);
}

/// A widget that holds text, as a field does, and can take the keyboard focus.
struct Field {
    core: WidgetCore,
    text: String,
}

impl Widget for Field {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn properties(&self) -> Vec<pushrod::properties::Property> {
        let mut list = pushrod::properties::core_properties(self);

        list.push(pushrod::properties::Property::text(
            "text",
            self.text.clone(),
        ));
        list
    }

    fn set_property(
        &mut self,
        name: &str,
        value: &pushrod::registry::PropertyValue,
    ) -> pushrod::error::Result<bool> {
        match (name, value) {
            ("text", pushrod::registry::PropertyValue::Text(text)) => {
                let changed = self.text != *text;

                self.text = text.clone();
                Ok(changed)
            }
            _ => pushrod::properties::set_core_property(self, name, value),
        }
    }
}

/// A form `Main` of two fields, `NAME_FIELD` and `EMAIL_FIELD`.
fn fields_form() -> FormFile {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("test.box"));

    file.add_symbol(SymbolKind::Id, root, "PANEL");

    for name in ["NAME_FIELD", "EMAIL_FIELD"] {
        let number = file.add_object(Some(root), ObjectRecord::new("test.field"));

        file.add_symbol(SymbolKind::Id, number, name);
    }

    file.add_form("Main", root);
    file
}

/// Registers the test widgets on an engine and loads the fields form.
fn fields_engine() -> (Engine<u32>, pushrod::form::FormHandle) {
    let mut engine: Engine<u32> = Engine::new(size(200, 100), 60);

    engine
        .widget_registry()
        .register("test.box", |_| Ok(Box::new(RootWidget::new(size(40, 20)))));
    engine.widget_registry().register("test.field", |_| {
        let mut field = Field {
            core: WidgetCore::new(point(0, 0), size(80, 20)),
            text: String::new(),
        };

        field.set_behavior(pushrod::widget::Behavior::FOCUSABLE);
        Ok(Box::new(field))
    });

    let handle = engine.load_form(&fields_form(), "Main").unwrap();

    (engine, handle)
}

/// What the client does: asks for a snapshot, then gives one back to another application.
fn snapshot_of(file: &Path, window: u64, answer: std::sync::mpsc::Sender<Value>) {
    let file: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut client = Client::connect(&file);

    client.result("hello", json!({ "token": file["token"] }));
    answer
        .send(client.result("snapshot", json!({ "window": window })))
        .unwrap();
}

/// What the client does: restores a snapshot.
fn restore_of(file: &Path, window: u64, snapshot: Value, answer: std::sync::mpsc::Sender<Value>) {
    let file: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut client = Client::connect(&file);

    client.result("hello", json!({ "token": file["token"] }));
    assert_eq!(
        client.refusal("restore", json!({ "window": window })),
        "invalid_request",
        "a restore needs a snapshot"
    );
    answer
        .send(client.result("restore", json!({ "window": window, "snapshot": snapshot })))
        .unwrap();
}

/// Runs an application until the client is done.
fn serve(engine: &mut Engine<u32>, client: impl FnOnce(Sender) + Send + 'static) {
    let mut backend = HeadlessBackend::new(size(200, 100));

    backend.stay_open = true;

    let mut events = engine.event_loop(Box::new(backend));
    let steps = engine.sender();
    let thread = std::thread::spawn(move || {
        let finish = Finish(steps.clone());

        client(steps);
        drop(finish);
    });
    let mut clicks = 0;

    while let Some(event) = engine.next_event_with(&mut events, &mut clicks) {
        if let Some(Step::Done) = event.payload::<Step>() {
            break;
        }
    }

    thread.join().expect("the client's checks pass");
}

#[test]
fn a_snapshot_of_one_application_is_restored_in_the_next() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(120));
        eprintln!("the devtools snapshot test did not finish in two minutes");
        std::process::exit(2);
    });

    pushrod::devtools::start();

    // The first run: the person typed a name and moved to the e-mail field.
    let (mut engine, handle) = fields_engine();
    let name = handle.named("NAME_FIELD").unwrap();
    let email = handle.named("EMAIL_FIELD").unwrap();

    engine
        .widgets()
        .set_property(
            name,
            "text",
            &pushrod::registry::PropertyValue::Text("Jane Doe".into()),
        )
        .unwrap();
    assert!(engine.widgets().set_focus(email));

    let window: u64 = engine.window_id().to_string().parse().unwrap();
    let (sender, receiver) = mpsc::channel();

    serve(&mut engine, move |_| {
        snapshot_of(&connection_file(), window, sender)
    });

    let snapshot = receiver.recv().unwrap();

    assert_eq!(snapshot["forms"], json!(["Main"]));
    assert_eq!(
        snapshot["focus"],
        json!({ "form": "Main", "name": "EMAIL_FIELD" })
    );
    assert_eq!(
        snapshot["values"],
        json!([
            { "form": "Main", "name": "EMAIL_FIELD", "property": "text", "value": "" },
            { "form": "Main", "name": "NAME_FIELD", "property": "text", "value": "Jane Doe" },
        ]),
        "a value the form file does not give is kept, as typed"
    );

    // The second run starts clean, and gets the snapshot, with a widget the snapshot lacks and
    // a name the new form no longer has.
    let (mut engine, handle) = fields_engine();
    let name = handle.named("NAME_FIELD").unwrap();
    let email = handle.named("EMAIL_FIELD").unwrap();
    let window: u64 = engine.window_id().to_string().parse().unwrap();
    let mut given = snapshot.clone();

    given["values"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "form": "Main", "name": "GONE_FIELD", "property": "text", "value": "x" }));
    given["window"] =
        json!({ "x": 120, "y": 80, "w": 640, "h": 480, "maximized": false, "display": 0 });

    let (sender, receiver) = mpsc::channel();

    serve(&mut engine, move |_| {
        restore_of(&connection_file(), window, given, sender)
    });

    let restored = receiver.recv().unwrap();

    assert_eq!(restored["forms"], json!(["Main"]));
    assert_eq!(restored["values"], json!(2), "the gone field is left out");
    assert_eq!(restored["focus"], json!(true));
    assert_eq!(restored["window"], json!(true));
    assert_eq!(engine.widgets().focused(), Some(email));

    let text = engine.widgets().get(name).unwrap().properties();

    assert!(text.iter().any(|property| property.name == "text"
        && property.value == pushrod::registry::PropertyValue::Text("Jane Doe".into())));
}
