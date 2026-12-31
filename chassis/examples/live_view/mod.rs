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

//! The live inspector's picture, taken of a real application: a contacts project is built and run
//! with **F5**, as the person would, and Chassis inspects the application through Pushrod's
//! devtools agent.  As nobody is there to use the application, its `main` gets a timer that gives
//! and takes the focus, so the event log has something to show, and the Performance panel frames
//! to measure.  The first build compiles Pushrod and takes a few minutes; it is kept in the
//! workspace's `target/live-view`.

use std::path::Path;
use std::time::{Duration, Instant};

use chassis::app;
use chassis::commands::Command;
use chassis::live::protocol::Target;
use chassis::output_panel;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::registry::PropertyValue;
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_extra_widgets::tree_view::TreeView;
use pushrod_sdl2::Sdl2Backend;
use pushrod_widgets::split_view::SplitView;
use toml_edit::{DocumentMut, Item, value};

use crate::tutorial::Tutorial;
use crate::{click_at, open_window, save_window, settle};

/// The longest the first build may take.
const BUILD_PATIENCE: Duration = Duration::from_secs(1200);

/// The longest the running application may take to answer.
const PATIENCE: Duration = Duration::from_secs(20);

/// Where the divider under the Project pane goes, from the top of the drawer, in pixels.
const TREE_BOTTOM: i32 = 340;

/// Where the divider over the Performance panel goes, from the top of the editor, in pixels.
const PANEL_TOP: i32 = 360;

/// The line of the generated `main` the timer goes before.
const RUNS: &str = "    if let Err(error) = backend::run(";

/// The timer that gives the name field the focus, or takes it.
const TIMER: &str =
    "    engine.on_timer(std::time::Duration::from_millis(300), true, |_state, ui| {
        if ui.widgets().focused().is_some() {
            ui.widgets().clear_focus();
        } else {
            ui.widgets().focus_next(false);
        }
    });

";

/// The widget the picture inspects.
const WIDGET: &str = "NameField";

/// Builds and runs a project, inspects the name field of the running application and changes its
/// text, or opens the Performance panel, and saves the window.
///
/// # Arguments
///
/// * `path` - The PNG file to write.
/// * `performance` - `true` for the Performance panel instead of the live inspector.
///
/// # Returns
///
/// `Ok(())` once the file is written and the application has ended.
///
/// # Errors
///
/// A message if the project does not build or run, or the window or the file fails.
pub fn render(path: &str, performance: bool) -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = folder.path().join("contacts");
    let mut project =
        chassis::project::new_project(&root, &app::registry()).map_err(|e| e.to_string())?;
    let mut file = project
        .resource_file()
        .ok_or("the new project has no resource file")?
        .clone();

    add_widgets(&mut file);
    chassis::project::save_project(&mut project, file, &app::registry())
        .map_err(|e| e.to_string())?;
    use_workspace(&root)?;
    move_the_focus(&root)?;

    let project = chassis::project::open_project(&root).map_err(|e| e.to_string())?;
    let mut window = open_window(folder.path())?;

    app::set_project(&mut window.state, &mut window.engine, project);
    settle(&mut window);
    run(&mut window, Command::Run)?;

    let shown = if performance {
        measure(&mut window)
    } else {
        inspect(&mut window)
    }
    .and_then(|()| save_window(&mut window, path));

    // The application goes with the picture, whether or not there is one.
    window.state.build.shutdown();
    shown
}

/// Adds a name field and a button to the new project's form.
fn add_widgets(file: &mut FormFile) {
    for (type_name, name, text, top, width) in [
        ("pushrod.text", "NameLabel", "Name", 20, 120),
        ("pushrod.text_field", WIDGET, "Jane Doe", 44, 200),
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

/// Points the project's Pushrod crates at this workspace, whose agent it is to run, and keeps
/// what it builds in the workspace's `target` folder.
fn use_workspace(root: &Path) -> Result<(), String> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("no workspace")?;
    let slash = |path: &Path| path.display().to_string().replace('\\', "/");
    let manifest = root.join("Cargo.toml");
    let mut doc: DocumentMut = std::fs::read_to_string(&manifest)
        .map_err(|e| e.to_string())?
        .parse()
        .map_err(|e: toml_edit::TomlError| e.to_string())?;
    let dependencies = doc["dependencies"]
        .as_table_mut()
        .ok_or("the project has no dependencies")?;

    for (name, dependency) in dependencies.iter_mut() {
        let folder = match name.get() {
            "pushrod" => workspace.to_path_buf(),
            name => workspace.join(name),
        };

        if !dependency.is_table_like() {
            *dependency = Item::Value(toml_edit::InlineTable::new().into());
        }

        if let Some(dependency) = dependency.as_table_like_mut() {
            dependency.remove("version");
            dependency.insert("path", value(slash(&folder)));
        }
    }

    std::fs::write(&manifest, format!("{doc}\n[workspace]\n")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(root.join(".cargo")).map_err(|e| e.to_string())?;
    std::fs::write(
        root.join(".cargo/config.toml"),
        format!(
            "[build]\ntarget-dir = \"{}\"\n",
            slash(&workspace.join("target/live-view"))
        ),
    )
    .map_err(|e| e.to_string())
}

/// Adds [`TIMER`] to the project's `main`.
fn move_the_focus(root: &Path) -> Result<(), String> {
    let main = root.join("src/main.rs");
    let source = std::fs::read_to_string(&main).map_err(|e| e.to_string())?;

    if !source.contains(RUNS) {
        return Err("the generated main has changed".to_string());
    }

    std::fs::write(&main, source.replacen(RUNS, &format!("{TIMER}{RUNS}"), 1))
        .map_err(|e| e.to_string())
}

/// Runs a command, as its menu item does.
fn run(window: &mut Tutorial<Sdl2Backend>, command: Command) -> Result<(), String> {
    let action = window.state.action(command).ok_or("no such command")?;

    window.engine.trigger_action(action);
    settle(window);
    Ok(())
}

/// Runs frames until a condition holds.
///
/// # Errors
///
/// A message when it does not in time, or the build or the application ended first.
fn wait(
    window: &mut Tutorial<Sdl2Backend>,
    what: &str,
    patience: Duration,
    mut done: impl FnMut(&mut Tutorial<Sdl2Backend>) -> bool,
) -> Result<(), String> {
    let start = Instant::now();

    while !done(window) {
        if !window.state.build.is_active() || start.elapsed() > patience {
            return Err(format!("no {what}: {}", window.state.message));
        }

        std::thread::sleep(Duration::from_millis(20));
        settle(window);
    }

    Ok(())
}

/// Selects the name field in the Live tab, and changes its text.
fn inspect(window: &mut Tutorial<Sdl2Backend>) -> Result<(), String> {
    let drawer = window.state.ids.project_drawer;
    let inspector = window.state.ids.inspector.live;

    wait(window, "agent", BUILD_PATIENCE, |w| {
        w.state.live.app().is_some()
    })?;

    // The Live segment is the right half of the switch.
    let tabs = window
        .engine
        .widgets()
        .visible_rect(drawer.tabs)
        .ok_or("the switch is hidden")?;
    let live = pushrod::geometry::point(tabs.x + tabs.w as i32 * 3 / 4, tabs.y + tabs.h as i32 / 2);

    click_at(&mut window.engine, &mut window.state, live);
    wait(window, "tree", PATIENCE, |w| {
        !w.state.live.windows().is_empty()
    })?;

    // Room for the whole tree, as a drag of the divider under it gives.
    let split = window.state.ids.workspace.drawer;

    if let Some(split) = window.engine.widgets().get_as_mut::<SplitView>(split) {
        split.set_position(0, TREE_BOTTOM);
    }

    settle(window);

    let target = window
        .state
        .live
        .windows()
        .iter()
        .find_map(|shown| {
            let node = shown
                .nodes
                .iter()
                .find(|node| node.name.as_deref() == Some(WIDGET))?;

            Some(Target {
                window: shown.id,
                widget: node.id,
            })
        })
        .ok_or("the running form has no name field")?;
    let origin = window.engine.widgets().absolute_origin(drawer.live.tree);
    let row = window
        .engine
        .widgets()
        .get_as::<TreeView>(drawer.live.tree)
        .and_then(|tree| tree.row_rect(target.item()))
        .ok_or("the field's row is out of view")?;
    let row = pushrod::geometry::point(
        origin.x + row.x + row.w as i32 / 2,
        origin.y + row.y + row.h as i32 / 2,
    );

    click_at(&mut window.engine, &mut window.state, row);
    wait(window, "values", PATIENCE, |w| {
        grid(w).is_some_and(|grid| !grid.properties().is_empty())
    })?;

    if let Some(grid) = grid(window) {
        grid.set_value("text", PropertyValue::Text("Jane Q. Doe".to_string()));
        grid.set_value("width", PropertyValue::Int(260));
    }

    wait(window, "change", PATIENCE, |w| {
        w.state.live.values.edits().len() == 2
    })?;
    wait(window, "event", PATIENCE, |w| {
        w.state.live.shown_events().count() >= 2
    })?;

    // The build's output has served its purpose.
    let ids = window.state.ids.workspace;

    output_panel::show(window.engine.widgets(), &ids, false);
    settle(window);

    if !window
        .engine
        .widgets()
        .get(inspector.apply)
        .is_some_and(|button| button.is_enabled())
    {
        return Err("the values can't be applied to the form".to_string());
    }

    Ok(())
}

/// Opens the Performance panel and lets it measure for a few seconds.
fn measure(window: &mut Tutorial<Sdl2Backend>) -> Result<(), String> {
    wait(window, "agent", BUILD_PATIENCE, |w| {
        w.state.live.app().is_some()
    })?;
    run(window, Command::Performance)?;

    // Room for the chart and the hot list, as a drag of the divider over the panel gives.
    let split = window.state.ids.workspace.editor_split;

    if let Some(split) = window.engine.widgets().get_as_mut::<SplitView>(split) {
        split.set_position(0, PANEL_TOP);
    }

    let start = Instant::now();

    wait(window, "frames", PATIENCE, |_| {
        start.elapsed() > Duration::from_secs(8)
    })
}

/// Returns the live inspector's property grid.
fn grid(window: &mut Tutorial<Sdl2Backend>) -> Option<&mut PropertyGrid> {
    let grid = window.state.ids.inspector.live.grid;

    window.engine.widgets().get_as_mut(grid)
}
