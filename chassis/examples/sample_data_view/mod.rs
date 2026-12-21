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

//! The `--sample-data` screenshot: a table filled from a generated file of fictional values.

use chassis::app::{self, OpenForm};
use chassis::designer::sample_data;
use chassis::project::io::new_project;
use chassis::project_drawer;
use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::input::InputEvent;
use pushrod::registry::WidgetRegistry;
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};

/// The table's object number.
const TABLE: u32 = 1;

/// Returns a form holding one table that reads `file`.
///
/// # Arguments
///
/// * `file` - The sample-data file, relative to the project folder.
///
/// # Returns
///
/// The resource file.
fn resources(file: &str) -> FormFile {
    let mut resources = FormFile::new();
    let mut dialog = ObjectRecord::new("pushrod.panel");

    dialog.width = 480;
    dialog.height = 280;

    let dialog = resources.add_object(None, dialog);
    let mut table = ObjectRecord::new("pushrod.table_view");

    table.x = 20;
    table.y = 20;
    table.width = 440;
    table.height = 240;

    for (name, value) in [("columns", "Name, City, Email"), ("sample_data", file)] {
        table
            .properties
            .push(Property::named(name, FormValue::Text(value.to_string())));
    }

    resources.add_object(Some(dialog), table);
    resources.add_symbol(SymbolKind::Id, TABLE, "PeopleTable");
    resources.add_form("Contacts", dialog);
    resources
}

/// Renders the window with the table selected and saves it.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the project, the window, or the file fails.
pub fn render(path: &str) -> Result<(), String> {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = folder.path().join("contacts");

    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;

    let project = new_project(&root, &registry).map_err(|e| e.to_string())?;
    let columns = resources("");
    let file =
        sample_data::write_generated(&root, "PeopleTable", &columns.objects[TABLE as usize])?;

    let window = app::window_size();
    let mut engine = Engine::new(window, 30);
    let mut state = app::build(&mut engine);
    let mut backend =
        Sdl2Backend::new(&WindowSettings::new(app::TITLE, window)).map_err(|e| e.to_string())?;

    backend.set_fonts(engine.fonts().clone());
    engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut state);
    app::set_project(&mut state, &mut engine, project);
    let shown = resources(&file);

    project_drawer::show(
        engine.widgets(),
        &state.ids.project_drawer,
        Some("contacts.prsc"),
        Some(&shown),
    );
    state.resources = Some(shown);
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: "Contacts".to_string(),
            widgets: 1,
        }),
    );

    if let Some(table) = state.designer.form().and_then(|form| form.id(TABLE)) {
        engine.widgets().set_design_selection(&[table]);
    }

    for _ in 0..3 {
        engine.run_idle(&mut state);
        engine.widgets().draw_loop(&mut backend);
    }

    // Close the sections above, so the sample-data rows are in view.
    if let Some(grid) = engine
        .widgets()
        .get_as_mut::<PropertyGrid>(state.ids.inspector.grid)
    {
        for section in ["Layout", "Behavior", "Appearance"] {
            grid.set_collapsed(section, true);
        }
    }

    for _ in 0..3 {
        engine.run_idle(&mut state);
        engine.widgets().draw_loop(&mut backend);
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(&mut backend);
    backend.save_screenshot(path).map_err(|e| e.to_string())
}
