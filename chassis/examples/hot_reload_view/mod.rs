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

//! Hot reload's picture: the status bar after a save that needs a rebuild, with its **Rebuild**
//! field.  Nothing is built: a stand-in for the application's devtools agent answers as a running
//! application does.  A handler is added for the Save button, as the Events tab does, and the
//! project is saved.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, Instant};

use chassis::app;
use chassis::build::BuildEvent;
use chassis::codegen::insert_handler_stub;
use chassis::commands::Command;
use pushrod::event::EventTarget;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod_sdl2::Sdl2Backend;
use serde_json::{Value, json};

use crate::tutorial::Tutorial;
use crate::{open_window, save_window, settle};

/// The process ID the stand-in application has.
const PID: u32 = 4120;

/// The longest the stand-in may take to answer.
const PATIENCE: Duration = Duration::from_secs(20);

/// The handler added for the Save button.
const HANDLER: &str =
    "pub fn on_save_button_clicked(_state: &mut AppState, _ui: &mut Ui<'_, AppState>) {}\n";

/// Saves a change that needs a rebuild, a new handler, against a stand-in application, and saves
/// the window.
///
/// # Arguments
///
/// * `path` - The PNG file to write.
///
/// # Returns
///
/// `Ok(())` once the file is written.
///
/// # Errors
///
/// A message if the project, the window, the stand-in, or the file fails.
pub fn render(path: &str) -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = folder.path().join("contacts");
    let target = root.join("target");
    let mut project =
        chassis::project::new_project(&root, &app::registry()).map_err(|e| e.to_string())?;
    let mut file = project
        .resource_file()
        .ok_or("the new project has no resource file")?
        .clone();

    add_widgets(&mut file);
    chassis::project::save_project(&mut project, file, &app::registry())
        .map_err(|e| e.to_string())?;

    let project = chassis::project::open_project(&root).map_err(|e| e.to_string())?;
    let form = project
        .forms()
        .first()
        .map(|form| form.name.clone())
        .ok_or("the new project has no form")?;
    let mut window = open_window(folder.path())?;

    app::set_project(&mut window.state, &mut window.engine, project);
    settle(&mut window);
    start_agent(&target)?;

    // What Run's worker posts for a project built with the `devtools` feature.
    for event in [
        BuildEvent::Launched,
        BuildEvent::Started {
            program: target.join("debug/contacts"),
            pid: PID,
        },
    ] {
        window
            .engine
            .sender()
            .post(EventTarget::ApplicationOnly, event);
        settle(&mut window);
    }

    wait(&mut window, "the agent", |w| w.state.live.app().is_some())?;

    // A new handler: only a rebuild can wire it.
    let project = window.state.project.as_mut().ok_or("no project")?;

    insert_handler_stub(project, &form, HANDLER).map_err(|e| e.to_string())?;
    save(&mut window)?;

    if window.state.hot_reload.rebuild_reasons().is_empty() {
        return Err(format!("no rebuild asked for: {}", window.state.message));
    }

    save_window(&mut window, path)
}

/// Adds a name field and a Save button to the new project's form.
fn add_widgets(file: &mut FormFile) {
    for (type_name, name, text, top, width) in [
        ("pushrod.text", "NameLabel", "Name", 20, 120),
        ("pushrod.text_field", "NameField", "Jane Doe", 44, 200),
        ("pushrod.button", "SaveButton", "Save", 84, 90),
    ] {
        let mut object = ObjectRecord::new(type_name);

        (object.x, object.y, object.width, object.height) = (20, top, width, 26);
        object
            .properties
            .push(Property::named("text", FormValue::Text(text.to_string())));

        let object = file.add_object(Some(0), object);

        file.add_symbol(SymbolKind::Id, object, name);
    }
}

/// Runs **Save**, as its menu item does.
fn save(window: &mut Tutorial<Sdl2Backend>) -> Result<(), String> {
    let action = window.state.action(Command::Save).ok_or("no Save")?;

    window.engine.trigger_action(action);
    settle(window);
    Ok(())
}

/// Runs frames until a condition holds.
///
/// # Errors
///
/// A message when it does not in time.
fn wait(
    window: &mut Tutorial<Sdl2Backend>,
    what: &str,
    mut done: impl FnMut(&mut Tutorial<Sdl2Backend>) -> bool,
) -> Result<(), String> {
    let start = Instant::now();

    while !done(window) {
        if start.elapsed() > PATIENCE {
            return Err(format!("no {what}: {}", window.state.message));
        }

        std::thread::sleep(Duration::from_millis(20));
        settle(window);
    }

    Ok(())
}

/// Starts a stand-in for the application's devtools agent, which answers `hello` and
/// `reload_form` as a running application with one window does, and writes its connection file
/// into the target directory.
fn start_agent(target: &Path) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    let connection = json!({
        "protocol": 1, "pid": PID, "transport": "tcp",
        "address": address.to_string(), "token": "picture",
    });

    std::fs::create_dir_all(target.join("chassis")).map_err(|e| e.to_string())?;
    std::fs::write(target.join("CACHEDIR.TAG"), "").map_err(|e| e.to_string())?;
    std::fs::write(target.join("chassis/devtools.json"), connection.to_string())
        .map_err(|e| e.to_string())?;

    std::thread::spawn(move || {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        let Ok(mut output) = stream.try_clone() else {
            return;
        };

        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            let Ok(request) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let result = match request["method"].as_str() {
                Some("hello") => json!({ "protocol": 1, "pid": PID, "windows": [1] }),
                Some("reload_form") => reloaded(&request["params"]),
                _ => json!({}),
            };
            let reply = json!({ "id": request["id"], "ok": true, "result": result });

            if writeln!(output, "{reply}").is_err() {
                return;
            }
        }
    });

    Ok(())
}

/// Answers `reload_form`: the forms of the file it names.
fn reloaded(params: &Value) -> Value {
    let forms: Vec<Value> = params["path"]
        .as_str()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| FormFile::from_bytes(&bytes).ok())
        .map(|file| {
            file.forms
                .iter()
                .map(|form| json!({ "form": form.name, "kept": [], "added": [], "removed": [] }))
                .collect()
        })
        .unwrap_or_default();

    json!({ "forms": forms })
}
