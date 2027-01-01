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

//! Renders the Chassis window to a PNG, with the mockup's sample project in the project drawer
//! and the status bar, for the documentation site.  Pass `--menu <index>` to show a menu open (0 is File),
//! `--no-inspector` to hide the inspector, as F4 does, `--code` to show the Code tab with
//! a handler just added for the OK button, and `--palette` to show the command
//! palette open, as Ctrl+Shift+P does.  `--new` shows New's file chooser naming a new project,
//! and `--unsaved` shows the alert that asks to save
//! when the window is closed with unsaved changes (the title and status bar show `*`).
//! `--rename` shows the name prompt renaming `ContactDialog` to `PersonDialog`.  `--strings`
//! shows the string table editor editing `SAVE_FAILED`'s text in place, and `--string-in-use`
//! shows the warning that `SAVE_FAILED` cannot be deleted because an alert uses it.
//! `--languages` shows the string table with French and German columns, French previewed, and
//! `SAVE_FAILED`'s French text being edited in place, and `--preview-language` the designer
//! showing the contact dialog in French.  `--images`
//! shows the image editor previewing an image at 1x and 2x, and `--icons` the icon editor
//! showing an icon with a selected image; both add the repository's sample PNG files to the
//! project first.  `--files` shows the file editor previewing a fictional license.
//! The OK button is selected on the design surface, as by a click.  `--name` gives it the Cancel
//! button's name in the inspector, which is refused.  `--delete` deletes the OK button, which asks whether to keep its handler, and `--orphans` keeps it and shows it
//! in the Orphaned Handlers dialog.  `--output` shows the output panel with a failed build and its error list (its
//! text is fictional; nothing is built).  `--dragging` shows a text field being dragged from the
//! palette, `--layout` the dialog built with layouts, and `--inserting` a text field being dragged
//! into its Form layout.  `--recipes` shows the Code tab with the Recipes dialog open on a
//! search for `label`.  `--tutorial` shows the window after a step of the documentation's
//! tutorial (`create`, `design`, or `code`), or the application it builds (`run`).
//!
//! `--assistant` shows the assistant's settings, the alert that asks before review is turned off,
//! the Connect dialog, or the chat, with a conversation or before a key is entered.
//! `--from-struct` shows the New Form from Struct dialog on a fictional model.
//! `--project-settings` shows the Project Settings dialog of a new project.
//! `--flatpak` shows the permissions of a new project's Flatpak, in the output panel.
//! `--debug-settings` shows the Debug Settings dialog of a new project with run arguments and an
//! environment variable.
//! `--hot-reload` shows the status bar asking for a rebuild after a handler was added while the
//! application runs, with its **Rebuild** field; a stand-in answers for the application.
//! `--open-in-ide` shows a handler of a new project in the Code tab, with the **Debug in VS Code**
//! and **Open in VS Code** buttons.
//! `--import` shows the Import Form dialog on the sample outline, or on another file of
//! `examples/chassis/import`.
//!
//! `--search` shows the search panel below the editor, as **Ctrl+Shift+F** opens it, with the
//! results of a search for `contact`.
//!
//! `--sample-data` shows a table on the design surface filled from a generated sample-data
//! file, with its settings in the inspector.
//!
//! `--kept` shows a project kept in the browser: the File menu (`menu`), or the alert that offers
//! a download (`reminder`), or the sample a first visit opens (`sample`).  It needs the `web` feature.
//!
//! ```text
//! cargo run -p pushrod-chassis --example screenshot -- chassis-window.png
//! cargo run -p pushrod-chassis --example screenshot -- chassis-edit-menu.png --menu 1
//! cargo run -p pushrod-chassis --example screenshot -- chassis-no-inspector.png --no-inspector
//! cargo run -p pushrod-chassis --example screenshot -- chassis-command-palette.png --palette
//! cargo run -p pushrod-chassis --example screenshot -- chassis-code-tab.png --code
//! cargo run -p pushrod-chassis --example screenshot -- chassis-new-project.png --new
//! cargo run -p pushrod-chassis --example screenshot -- chassis-unsaved-changes.png --unsaved
//! cargo run -p pushrod-chassis --example screenshot -- chassis-project-menu.png --menu 4
//! cargo run -p pushrod-chassis --example screenshot -- chassis-rename-prompt.png --rename
//! cargo run -p pushrod-chassis --example screenshot -- chassis-strings-editor.png --strings
//! cargo run -p pushrod-chassis --example screenshot -- chassis-string-in-use.png --string-in-use
//! cargo run -p pushrod-chassis --example screenshot -- chassis-strings-languages.png --languages
//! cargo run -p pushrod-chassis --example screenshot -- chassis-preview-language.png --preview-language
//! cargo run -p pushrod-chassis --example screenshot -- chassis-images-editor.png --images
//! cargo run -p pushrod-chassis --example screenshot -- chassis-icons-editor.png --icons
//! cargo run -p pushrod-chassis --example screenshot -- chassis-files-editor.png --files
//! cargo run -p pushrod-chassis --example screenshot -- chassis-name-refused.png --name
//! cargo run -p pushrod-chassis --example screenshot -- chassis-keep-handlers.png --delete
//! cargo run -p pushrod-chassis --example screenshot -- chassis-orphaned-handlers.png --orphans
//! cargo run -p pushrod-chassis --example screenshot -- chassis-output.png --code --output
//! cargo run -p pushrod-chassis --example screenshot -- chassis-recipes.png --recipes
//! cargo run -p pushrod-chassis --example screenshot -- chassis-find-in-project.png --search
//! cargo run -p pushrod-chassis --example screenshot -- chassis-dragging.png --dragging
//! cargo run -p pushrod-chassis --example screenshot -- chassis-layout.png --layout
//! cargo run -p pushrod-chassis --example screenshot -- chassis-layout-insert.png --inserting
//! cargo run -p pushrod-chassis --example screenshot -- chassis-sample-data.png --sample-data
//! cargo run -p pushrod-chassis --example screenshot -- chassis-from-struct.png --from-struct
//! cargo run -p pushrod-chassis --example screenshot -- chassis-project-file-chooser.png --project-settings
//! cargo run -p pushrod-chassis --example screenshot -- chassis-package-flatpak.png --flatpak
//! cargo run -p pushrod-chassis --example screenshot -- chassis-debug-settings.png --debug-settings
//! cargo run -p pushrod-chassis --example screenshot -- chassis-hot-reload-status.png --hot-reload
//! cargo run -p pushrod-chassis --example screenshot -- chassis-open-in-ide.png --open-in-ide
//! cargo run -p pushrod-chassis --example screenshot -- chassis-debug-event-breakpoint.png --event-breakpoint
//! cargo run -p pushrod-chassis --example screenshot -- chassis-import-form.png --import
//! cargo run -p pushrod-chassis --example screenshot -- chassis-import-vb.png --import vb6/MC.frm
//! cargo run -p pushrod-chassis --example screenshot -- chassis-import-delphi.png --import delphi/frmSettings.dfm
//! cargo run -p pushrod-chassis --example screenshot -- chassis-import-gem.png --import gem/PREFS.RSC
//! cargo run -p pushrod-chassis --example screenshot -- chassis-assistant-settings.png --assistant settings
//! cargo run -p pushrod-chassis --example screenshot -- chassis-assistant-lower.png --assistant review
//! cargo run -p pushrod-chassis --example screenshot -- chassis-assistant-connect.png --assistant connect
//! cargo run -p pushrod-chassis --example screenshot -- chassis-assistant-chat.png --assistant chat
//! cargo run -p pushrod-chassis --example screenshot -- chassis-assistant-key.png --assistant key
//! cargo run -p pushrod-chassis --example screenshot -- chassis-tutorial-create.png --tutorial create
//! cargo run -p pushrod-chassis --example screenshot -- chassis-tutorial-design.png --tutorial design
//! cargo run -p pushrod-chassis --example screenshot -- chassis-tutorial-code.png --tutorial code
//! cargo run -p pushrod-chassis --example screenshot -- chassis-tutorial-run.png --tutorial run
//! cargo run -p pushrod-chassis --example screenshot -- chassis-live-inspector.png --live-inspector
//! cargo run -p pushrod-chassis --example screenshot -- chassis-performance.png --performance
//! cargo run -p pushrod-chassis --features web --example screenshot -- chassis-web-kept.png --kept menu
//! cargo run -p pushrod-chassis --features web --example screenshot -- chassis-web-reminder.png --kept reminder
//! cargo run -p pushrod-chassis --features web --example screenshot -- chassis-web-sample.png --kept sample
//! ```

mod assistant_view;
mod designing;
mod hot_reload_view;
#[cfg(feature = "web")]
mod kept_view;
mod live_view;
mod sample;
mod sample_data_view;
mod tutorial;

use std::path::Path;
use std::process::ExitCode;

use chassis::app::{self, Command, OpenForm, Selection};
use chassis::build::OutputLine;
use chassis::build::errors::{self, CompileError};
use chassis::code::{handlers, sync};
use chassis::designer::context_menu::BREAK_TITLE;
use chassis::editor_tabs::EditorTab;
use chassis::editors::{files, images, strings};
use chassis::inspector::InspectorTab;
use chassis::inspector::grid::NAME;
use chassis::output_panel;
use chassis::project::languages;
use chassis::project::run::RunSettings;
use chassis::project_drawer::{self, ResourceKind};
use chassis::resource_commands;
use chassis::search;
use chassis::workspace;
use pushrod::backend::Backend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::command_palette::CommandPalette;
use pushrod_extra_widgets::log_view::LogLevel;
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::alert::Alert;
use pushrod_widgets::expander::Expander;
use pushrod_widgets::file_chooser::FileChooser;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text_field::TextField;
use sample::{SAMPLE_DIALOG, SAMPLE_OK_BUTTON, sample_project, sample_resources};
use tutorial::{Step, Tutorial};

/// The fictional folder New's file chooser shows in the screenshot.  It does not exist, so
/// nothing from the machine taking the screenshot is listed.
const SAMPLE_FOLDER: &str = "/home/user/Projects";

/// The fictional project name typed into New's file chooser in the screenshot.
const SAMPLE_PROJECT: &str = "tip-calculator";

/// The sample PNG files the image and icon screenshots import, with the names they are given.
const SAMPLE_PNGS: [(&str, &str); 3] = [
    (
        "DISK",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/icon-disk.png"),
    ),
    (
        "BELL",
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/image-button-icon.png"
        ),
    ),
    (
        "BELL_PRESSED",
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/image-button-icon-pressed.png"
        ),
    ),
];

/// What the search panel searches for in the screenshot.
const SAMPLE_SEARCH: &str = "contact";

/// The fictional failed build the output panel shows in the screenshot.
const SAMPLE_OUTPUT: [(&str, LogLevel); 5] = [
    ("Building contacts…", LogLevel::Info),
    (
        "   Compiling contacts v0.1.0 (/home/user/Projects/contacts)",
        LogLevel::Plain,
    ),
    (
        "error[E0433]: cannot find module or crate `ids` in this scope\n --> src/forms/contact_dialog.rs:7:24",
        LogLevel::Error,
    ),
    (
        "error: could not compile `contacts` (bin \"contacts\") due to 1 previous error",
        LogLevel::Error,
    ),
    (SAMPLE_FAILURE, LogLevel::Error),
];

/// The fictional build's error, as the error list shows it.
///
/// # Returns
///
/// The error of [`SAMPLE_OUTPUT`].
fn sample_error() -> CompileError {
    CompileError {
        file: "src/forms/contact_dialog.rs".into(),
        line: 7,
        column: 24,
        code: Some("E0433".to_string()),
        message: "cannot find module or crate `ids` in this scope".to_string(),
    }
}

/// The last line of the fictional failed build, which the status bar shows too.
const SAMPLE_FAILURE: &str = "Build failed: the errors are listed above";

/// Adds the sample PNG files as images, and makes `CONTACT_ICON` show `BELL`, with
/// `BELL_PRESSED` while selected, captioned `Contacts`.
///
/// # Arguments
///
/// * `file` - The sample resource file.
///
/// # Returns
///
/// `Ok` once added.
///
/// # Errors
///
/// A message if a sample file cannot be read.
fn add_sample_pngs(file: &mut FormFile) -> Result<(), String> {
    for (name, path) in SAMPLE_PNGS {
        let data = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;

        images::import_bytes(file, name, data).map_err(|e| e.to_string())?;
    }

    let id = |file: &FormFile, name: &str| file.resources.images.by_name(name).map(|e| e.id);
    let (bell, pressed) = (id(file, "BELL"), id(file, "BELL_PRESSED"));
    let contact = file.resources.icons.by_name("CONTACT_ICON").map(|e| e.id);

    if let (Some(bell), Some(contact)) = (bell, contact)
        && let Some(icon) = file.resources.icons.get_mut(contact)
    {
        icon.image = bell;
        icon.selected = pressed;
        icon.caption = "Contacts".to_string();
    }

    Ok(())
}

/// The fictional files the file editor screenshot adds: name, MIME type, and contents.
const SAMPLE_FILES: [(&str, &str, &str); 3] = [
    (
        "LICENSE",
        "text/plain",
        "Contacts\nCopyright (c) Example Co.\n\nPermission is hereby granted, free of charge, to \
         any person obtaining a copy of this software, to use, copy, modify, and distribute it.\n\n\
         The software is provided \"as is\", without warranty of any kind.",
    ),
    ("RATES", "text/csv", "plan,price\nbasic,5\nplus,9\n"),
    ("CHIME", "audio/wav", "RIFF"),
];

/// What the screenshot shows on top of the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Extras {
    /// The menu to open, counting from File; `None` for none.
    menu: Option<usize>,
    /// Hide the inspector first, as F4 does.
    hide_inspector: bool,
    /// Show the Code tab, as F12 does.
    code: bool,
    /// Open the command palette, as Ctrl+Shift+P does.
    palette: bool,
    /// Open New's file chooser with a project name typed in.
    new_project: bool,
    /// Mark the project modified and ask to close, which opens the save alert.
    unsaved: bool,
    /// Open the name prompt renaming the open form.
    rename: bool,
    /// Open the string table editor, editing a string's text in place.
    strings: bool,
    /// Open the string table editor and try to delete a string an alert uses.
    string_in_use: bool,
    /// Add French and German, preview French, and edit a string's French text in place.
    languages: bool,
    /// Add French and German, and show the form in French on the design surface.
    preview_language: bool,
    /// Open the image editor on the sample `DISK` image.
    images: bool,
    /// Open the icon editor on `CONTACT_ICON`.
    icons: bool,
    /// Open the file editor on the sample `LICENSE`.
    files: bool,
    /// Name the OK button like the Cancel button, which the inspector refuses.
    name: bool,
    /// Delete the OK button, which asks whether to keep its handler.
    delete: bool,
    /// Delete the OK button, keep its handler, and open the Orphaned Handlers dialog.
    orphans: bool,
    /// Open the output panel with a failed build.
    output: bool,
    /// Show the Code tab with the Recipes dialog open on a search.
    recipes: bool,
    /// Open the search panel with the results of a search.
    search: bool,
}

/// Renders the window and saves it.
///
/// # Returns
///
/// Success, or failure with the error printed.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!(
            "usage: screenshot <file.png> [--menu <index>] [--no-inspector] [--code] [--palette] \
             [--new] [--unsaved] [--rename] [--strings] [--string-in-use] [--languages] [--preview-language] [--images] [--icons] [--files] \
             [--name] [--delete] [--orphans] [--output] [--recipes] [--search] \
             [--dragging] [--layout] [--inserting] [--sample-data] [--from-struct] [--import [file]] [--project-settings] [--flatpak] [--debug-settings] [--hot-reload] [--open-in-ide] [--event-breakpoint] [--live-inspector] [--performance] \
             [--assistant settings|review|connect|chat|key] [--tutorial create|design|code|run] \
             [--kept menu|reminder]"
        );
        return ExitCode::FAILURE;
    };
    let menu = args
        .iter()
        .position(|a| a == "--menu")
        .and_then(|i| args.get(i + 1))
        .and_then(|i| i.parse::<usize>().ok());

    let extras = Extras {
        menu,
        hide_inspector: args.iter().any(|a| a == "--no-inspector"),
        code: args.iter().any(|a| a == "--code"),
        palette: args.iter().any(|a| a == "--palette"),
        new_project: args.iter().any(|a| a == "--new"),
        unsaved: args.iter().any(|a| a == "--unsaved"),
        rename: args.iter().any(|a| a == "--rename"),
        strings: args.iter().any(|a| a == "--strings"),
        string_in_use: args.iter().any(|a| a == "--string-in-use"),
        languages: args.iter().any(|a| a == "--languages"),
        preview_language: args.iter().any(|a| a == "--preview-language"),
        images: args.iter().any(|a| a == "--images"),
        icons: args.iter().any(|a| a == "--icons"),
        files: args.iter().any(|a| a == "--files"),
        name: args.iter().any(|a| a == "--name"),
        delete: args.iter().any(|a| a == "--delete"),
        orphans: args.iter().any(|a| a == "--orphans"),
        output: args.iter().any(|a| a == "--output"),
        recipes: args.iter().any(|a| a == "--recipes"),
        search: args.iter().any(|a| a == "--search"),
    };

    let tutorial = args
        .iter()
        .position(|a| a == "--tutorial")
        .map(|i| args.get(i + 1).map_or("", String::as_str));
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let assistant = args
        .iter()
        .position(|a| a == "--assistant")
        .map(|i| args.get(i + 1).map_or("", String::as_str));
    let import = args.iter().position(|a| a == "--import").map(|i| {
        args.get(i + 1)
            .filter(|a| !a.starts_with("--"))
            .map_or("login.form.json", String::as_str)
    });
    let kept = args
        .iter()
        .position(|a| a == "--kept")
        .map(|i| args.get(i + 1).map_or("", String::as_str));
    let result = if let Some(show) = kept {
        render_kept(path, show)
    } else if let Some(step) = tutorial {
        render_tutorial(path, step)
    } else if let Some(dialog) = assistant {
        use_software_drivers();
        assistant_view::render(path, dialog)
    } else if has("--sample-data") {
        use_software_drivers();
        sample_data_view::render(path)
    } else if has("--from-struct") {
        use_software_drivers();
        render_from_struct(path)
    } else if has("--project-settings") {
        use_software_drivers();
        render_command(path, Command::ProjectSettings)
    } else if has("--flatpak") {
        use_software_drivers();
        render_command(path, Command::FlatpakPermissions)
    } else if has("--debug-settings") {
        use_software_drivers();
        render_debug_settings(path)
    } else if has("--hot-reload") {
        use_software_drivers();
        hot_reload_view::render(path)
    } else if has("--open-in-ide") {
        use_software_drivers();
        render_open_in_ide(path)
    } else if has("--event-breakpoint") {
        use_software_drivers();
        render_event_breakpoint(path)
    } else if has("--performance") {
        use_software_drivers();
        live_view::render(path, true)
    } else if has("--live-inspector") {
        use_software_drivers();
        live_view::render(path, false)
    } else if let Some(file) = import {
        use_software_drivers();
        render_import(path, file)
    } else if has("--dragging") {
        render_designing(path, designing::dragging)
    } else if has("--layout") {
        render_designing(path, designing::layout)
    } else if has("--inserting") {
        render_designing(path, designing::inserting)
    } else {
        render(path, extras)
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Shows a project kept in the browser, and saves the window.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `show` - What to show; see [`kept_view::render`].
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the picture can't be made.
#[cfg(feature = "web")]
fn render_kept(path: &str, show: &str) -> Result<(), String> {
    use_software_drivers();
    kept_view::render(path, show)
}

/// Refuses `--kept`, which shows the window a browser has.
///
/// # Arguments
///
/// * `_path` - Not used.
/// * `_show` - Not used.
///
/// # Returns
///
/// Never `Ok`.
///
/// # Errors
///
/// Always, naming the feature that is missing.
#[cfg(not(feature = "web"))]
fn render_kept(_path: &str, _show: &str) -> Result<(), String> {
    Err("--kept needs --features web".to_string())
}

/// Makes the sample dialog's labels, check box, and buttons show the sample strings instead of
/// holding their text, so they follow the language previewed.
///
/// # Arguments
///
/// * `file` - The sample resource file.
fn use_sample_strings(file: &mut FormFile) {
    let names = [
        ("Name:", "NAME_LABEL"),
        ("E-mail:", "EMAIL_LABEL"),
        ("Phone:", "PHONE_LABEL"),
        ("Send me product updates", "UPDATES_LABEL"),
        ("Cancel", "CANCEL_LABEL"),
        ("OK", "OK_LABEL"),
    ];
    let objects: Vec<(u32, &str)> = file
        .objects
        .iter()
        .enumerate()
        .filter_map(|(number, object)| {
            object
                .properties
                .iter()
                .find_map(|property| match property {
                    Property::Named {
                        name,
                        value: FormValue::Text(text),
                    } if name == "text" => names
                        .iter()
                        .find(|(shown, _)| shown == text)
                        .map(|&(_, string)| (number as u32, string)),
                    _ => None,
                })
        })
        .collect();

    for (object, string) in objects {
        let _ = strings::set_string_ref(file, object, "text", string);
    }
}

/// Renders the window, with a menu, the command palette, New's file chooser, or the save alert
/// open, the inspector hidden, or the Code tab shown if asked, to a PNG.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `extras` - What to show on top of the window.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the window or the file fails.
fn render(path: &str, extras: Extras) -> Result<(), String> {
    let Extras {
        menu,
        hide_inspector,
        code,
        palette,
        new_project,
        unsaved,
        rename,
        strings: show_strings,
        string_in_use,
        languages: show_languages,
        preview_language,
        images: show_images,
        icons: show_icons,
        files: show_files,
        name,
        delete,
        orphans,
        output,
        recipes,
        search: show_search,
    } = extras;
    let delete = delete || orphans;
    let code = code || recipes;

    use_software_drivers();

    let window = app::window_size();
    let mut engine = Engine::new(window, 30);
    let mut state = app::build(&mut engine);
    let mut backend =
        Sdl2Backend::new(&WindowSettings::new(app::TITLE, window)).map_err(|e| e.to_string())?;

    // `Engine::run` does this; the code editor's font is registered with the engine.
    backend.set_fonts(engine.fonts().clone());
    engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut state);

    // The mockup's sample project (fictional), with Forms and Images expanded in the drawer.
    let mut resources = sample_resources();

    if show_images || show_icons {
        add_sample_pngs(&mut resources)?;
    }

    if show_files {
        for (name, mime, contents) in SAMPLE_FILES {
            files::import_bytes(&mut resources, name, mime, contents.as_bytes().to_vec())
                .map_err(|e| e.to_string())?;
        }
    }

    // The Code tab reads the handler file from a project on disk.
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;

    resources.add_symbol(SymbolKind::Id, SAMPLE_OK_BUTTON, "OkButton");
    resources.add_symbol(SymbolKind::Id, SAMPLE_OK_BUTTON - 1, "CancelButton");

    if code || delete {
        state.project = Some(sample_project(folder.path(), &resources)?);
    }

    project_drawer::show(
        engine.widgets(),
        &state.ids.project_drawer,
        Some("contacts.prsc"),
        Some(&resources),
    );

    if let Some(images) = engine.widgets().get_as_mut::<Expander>(
        state
            .ids
            .project_drawer
            .section(ResourceKind::Images)
            .expander,
    ) {
        images.set_expanded(true);
    }

    state.resources = Some(resources);
    app::set_resource_file(&mut state, &mut engine, Some("contacts.prsc"));
    app::set_open_form(
        &mut state,
        &mut engine,
        Some(OpenForm {
            name: "ContactDialog".to_string(),
            widgets: SAMPLE_DIALOG.len(),
        }),
    );
    app::set_selection(
        &mut state,
        &mut engine,
        Some(Selection {
            name: "OkButton".to_string(),
            type_name: "Button".to_string(),
            x: 320,
            y: 220,
            width: 90,
            height: 28,
        }),
    );

    if let Some(ok) = state
        .designer
        .form()
        .and_then(|form| form.id(SAMPLE_OK_BUTTON))
    {
        engine.widgets().set_design_selection(&[ok]);
    }

    engine.run_idle(&mut state);

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }

    if name {
        engine.run_idle(&mut state);

        if let Some(grid) = engine
            .widgets()
            .get_as_mut::<PropertyGrid>(state.ids.inspector.grid)
        {
            grid.set_value(NAME, PropertyValue::Text("CancelButton".to_string()));
        }

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
            engine.run_idle(&mut state);
        }
    }

    if hide_inspector {
        workspace::toggle_inspector(engine.widgets(), &state.ids.workspace);
    }

    if code {
        // Adds the second handler and puts the caret in its empty body, as in the mockup.
        handlers::open(&mut state, &mut engine, SAMPLE_OK_BUTTON, "FocusGained");
        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
            engine.run_idle(&mut state);
        }
    }

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }

    if recipes {
        // The Recipes dialog, searching for recipes that change a label.
        if let Some(action) = state.action(Command::Recipes) {
            engine.trigger_action(action);
        }

        engine.run_idle(&mut state);
        engine.dispatch(InputEvent::Text("label".to_string()), &mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
            engine.run_idle(&mut state);
        }
    }

    if let Some(index) = menu {
        MenuBar::show_menu(engine.widgets(), state.ids.menu_bar, index)
            .map_err(|e| e.to_string())?;

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    if palette {
        let actions: Vec<_> = engine.actions().iter().cloned().collect();

        CommandPalette::open(engine.widgets(), state.ids.palette, &actions)
            .map_err(|e| e.to_string())?;
        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    if new_project {
        state.folder = SAMPLE_FOLDER.into();

        if let Some(action) = state.action(Command::New) {
            engine.trigger_action(action);
        }

        engine.run_idle(&mut state);

        let parts = engine
            .widgets()
            .top_modal()
            .and_then(|id| engine.widgets().get_as::<FileChooser>(id))
            .map(|chooser| chooser.typed_parts())
            .ok_or("New did not open the file chooser")?;

        if let Some(name) = engine.widgets().get_as_mut::<TextField>(parts.name) {
            name.set_text(SAMPLE_PROJECT);
        }

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    if rename {
        // The open form, ContactDialog, is selected in the drawer; Rename asks for its new name.
        if let Some(action) = state.action(Command::RenameResource) {
            engine.trigger_action(action);
        }

        engine.run_idle(&mut state);

        if let Some(field) = engine
            .widgets()
            .get_as_mut::<TextField>(state.ids.name_prompt.field)
        {
            field.set_text("PersonDialog");
        }

        resource_commands::name_changed(&mut state, &mut engine);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    if delete {
        if let Some(action) = state.action(Command::Delete) {
            engine.trigger_action(action);
        }

        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    if orphans {
        let keep = engine
            .widgets()
            .top_modal()
            .and_then(|id| engine.widgets().get_as::<Alert>(id))
            .and_then(|alert| alert.typed_parts().buttons.get(sync::KEEP_CHOICE).copied())
            .ok_or("Delete did not ask about the handler")?;

        click(&mut engine, &mut state, keep);
        engine.run_idle(&mut state);

        if let Some(action) = state.action(Command::OrphanedHandlers) {
            engine.trigger_action(action);
        }

        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }

        // The first event that fits: CancelButton's Clicked.
        let list = engine.widgets().absolute_origin(state.ids.orphans.targets);

        click_at(&mut engine, &mut state, point(list.x + 20, list.y + 10));

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
            engine.run_idle(&mut state);
        }
    }

    if (show_languages || preview_language)
        && let Some(mut file) = state.resources.clone()
    {
        // French, partly translated, and German, not translated yet; French is previewed.
        for (language, translations) in [
            (
                "fr",
                [
                    ("APP_TITLE", "Contacts"),
                    ("NAME_LABEL", "Nom"),
                    ("EMAIL_LABEL", "Courriel"),
                    ("PHONE_LABEL", "Téléphone"),
                    ("UPDATES_LABEL", "M'envoyer les nouveautés du produit"),
                    ("OK_LABEL", "OK"),
                    ("CANCEL_LABEL", "Annuler"),
                ]
                .as_slice(),
            ),
            ("de", [("NAME_LABEL", "Name")].as_slice()),
        ] {
            let _ = languages::add_language(&mut file, language);

            for (name, text) in translations {
                let _ = languages::set_translation(&mut file, language, name, text);
            }
        }

        if preview_language {
            use_sample_strings(&mut file);
        }

        resource_commands::install(&mut state, &mut engine, file, None);
        app::set_preview_language(&mut state, &mut engine, Some("fr".to_string()));
    }

    if show_strings || string_in_use || show_languages {
        // The string table editor, with SAVE_FAILED selected.
        app::open_resource(
            &mut state,
            &mut engine,
            ResourceKind::Strings,
            "SAVE_FAILED",
        );
        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }

        strings::select(engine.widgets(), &state.ids.strings, "SAVE_FAILED");
        engine.widgets().set_focus(state.ids.strings.table);
        app::refresh(&mut engine, &state);

        if show_strings || show_languages {
            // Return edits the text (or, while French is previewed, the French text) in place.
            engine.dispatch(
                InputEvent::KeyDown {
                    key: Key::Return,
                    modifiers: Modifiers::empty(),
                    repeat: false,
                },
                &mut state,
            );

            if show_languages
                && let Some(field) = engine
                    .widgets()
                    .get_as_mut::<TextField>(state.ids.strings.field)
            {
                field.set_text("Le contact n'a pas pu être enregistré.");
            }
        } else {
            let delete = state.ids.strings.delete;

            click(&mut engine, &mut state, delete);
        }

        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    if show_images || show_icons || show_files {
        // The image editor previewing DISK, the icon editor showing CONTACT_ICON, or the file
        // editor previewing LICENSE.
        let (kind, name) = if show_images {
            (ResourceKind::Images, "DISK")
        } else if show_icons {
            (ResourceKind::Icons, "CONTACT_ICON")
        } else {
            (ResourceKind::Files, "LICENSE")
        };

        app::open_resource(&mut state, &mut engine, kind, name);
        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    if output {
        let lines = SAMPLE_OUTPUT.map(|(text, level)| OutputLine::new(text, level));

        output_panel::append(engine.widgets(), &state.ids.output, &lines);
        errors::receive(&mut state, &mut engine, &[sample_error()]);
        output_panel::show(engine.widgets(), &state.ids.workspace, true);
        state.message = SAMPLE_FAILURE.to_string();
        app::refresh(&mut engine, &state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
            engine.run_idle(&mut state);
        }
    }

    if show_search {
        // The search panel, as Ctrl+Shift+F opens it, with a query typed.
        search::open(&mut state, &mut engine);
        engine.dispatch(InputEvent::Text(SAMPLE_SEARCH.to_string()), &mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
            engine.run_idle(&mut state);
        }
    }

    if unsaved {
        // The sample project is not on disk, so mark it modified directly, as an edit would.
        state.status.modified = true;
        app::refresh(&mut engine, &state);
        engine.dispatch(InputEvent::Quit, &mut state);
        engine.run_idle(&mut state);

        for _ in 0..3 {
            engine.widgets().draw_loop(&mut backend);
        }
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(&mut backend);
    backend.save_screenshot(path).map_err(|e| e.to_string())
}

/// The fictional model the New Form from Struct screenshot lists.
const SAMPLE_MODEL: &str = "pub struct Member {\n    pub name: String,\n    pub age: u8,\n    \
    pub fee: Option<f64>,\n    pub newsletter: bool,\n    pub tags: Vec<String>,\n}\n\n\
    pub struct Order {\n    pub total: u32,\n}\n";

/// Creates a project in a temporary folder with [`SAMPLE_MODEL`], opens the New Form from Struct
/// dialog on it, and saves the window.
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
fn render_from_struct(path: &str) -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = folder.path().join("club");

    chassis::project::new_project(&root, &app::registry()).map_err(|e| e.to_string())?;
    std::fs::write(root.join("src/model.rs"), SAMPLE_MODEL).map_err(|e| e.to_string())?;

    let project = chassis::project::open_project(&root).map_err(|e| e.to_string())?;
    let mut window = open_window(folder.path())?;

    app::set_project(&mut window.state, &mut window.engine, project);

    if let Some(action) = window.state.action(Command::NewFormFromStruct) {
        window.engine.trigger_action(action);
    }

    for _ in 0..3 {
        window.engine.widgets().draw_loop(&mut window.backend);
        window.engine.run_idle(&mut window.state);
    }

    save_window(&mut window, path)
}

/// Runs a command on a new project, and saves the window.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `command` - The command, such as the one that opens the Project Settings dialog.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the project, the window, or the file fails.
fn render_command(path: &str, command: Command) -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = folder.path().join("club");

    chassis::project::new_project(&root, &app::registry()).map_err(|e| e.to_string())?;

    let project = chassis::project::open_project(&root).map_err(|e| e.to_string())?;
    let mut window = open_window(folder.path())?;

    app::set_project(&mut window.state, &mut window.engine, project);

    if let Some(action) = window.state.action(command) {
        window.engine.trigger_action(action);
    }

    settle(&mut window);
    save_window(&mut window, path)
}

/// Renders the Debug Settings dialog of a new project whose application starts with arguments and
/// an environment variable.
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
/// A message if the project, the window, or the file fails.
fn render_debug_settings(path: &str) -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = folder.path().join("club");

    chassis::project::new_project(&root, &app::registry()).map_err(|e| e.to_string())?;

    let mut project = chassis::project::open_project(&root).map_err(|e| e.to_string())?;

    project
        .set_run_settings(RunSettings {
            arguments: vec!["--members".into(), "Club Members.csv".into()],
            environment: vec![("RUST_LOG".into(), "debug".into())],
            working_directory: None,
        })
        .map_err(|e| e.to_string())?;

    let mut window = open_window(folder.path())?;

    app::set_project(&mut window.state, &mut window.engine, project);

    if let Some(action) = window.state.action(Command::DebugSettings) {
        window.engine.trigger_action(action);
    }

    settle(&mut window);
    save_window(&mut window, path)
}

/// Renders the Code tab on the handler of a new project's OK button, with the buttons that open
/// it in the preferred IDE.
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
/// A message if the project, the window, or the file fails.
fn render_open_in_ide(path: &str) -> Result<(), String> {
    let (_folder, mut window, _ok) = open_handler_window(None)?;

    save_window(&mut window, path)
}

/// Renders a new project's OK button with an event breakpoint: the red dot on the design surface
/// and in the Events tab, and the widget menu's **Break on Event** submenu.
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
/// A message if the project, the window, or the file fails.
fn render_event_breakpoint(path: &str) -> Result<(), String> {
    let (_folder, mut window, ok) = open_handler_window(Some("on_ok_button_clicked"))?;

    // Back to the design surface, as a click on its tab does.
    if window.state.editor.select(EditorTab::Designer) {
        chassis::code::view::switched(&mut window.state, &mut window.engine);
    }

    settle(&mut window);

    let button = window
        .state
        .designer
        .form()
        .and_then(|form| form.id(ok))
        .ok_or("the OK button is not on the design surface")?;
    let at = middle(&mut window, button);

    press(&mut window, at, MouseButton::Left);

    let tabs = window
        .engine
        .widgets()
        .get_as::<TabView>(window.state.ids.inspector.tabs)
        .map(TabView::tabs)
        .ok_or("the inspector has no tabs")?;
    let at = middle(&mut window, tabs[InspectorTab::Events.index()]);

    press(&mut window, at, MouseButton::Left);

    let at = middle(&mut window, button);

    press(&mut window, at, MouseButton::Right);

    let widgets = window.engine.widgets();
    let entry = widgets
        .open_popups()
        .first()
        .and_then(|&popup| widgets.get_as::<Menu>(popup))
        .map(Menu::items)
        .unwrap_or_default()
        .into_iter()
        .find(|&id| {
            widgets
                .get_as::<MenuItem>(id)
                .is_some_and(|item| item.get_text() == BREAK_TITLE)
        })
        .ok_or("the menu has no breakpoint item")?;
    let at = middle(&mut window, entry);

    press(&mut window, at, MouseButton::Left);
    window.state.message.clear();
    app::refresh(&mut window.engine, &window.state);
    settle(&mut window);
    save_window(&mut window, path)
}

/// Opens a window on a new project whose OK button has a click handler, shown in the Code tab.
///
/// # Arguments
///
/// * `breakpoint` - A handler with an event breakpoint.
///
/// # Returns
///
/// The project's folder, which lasts as long as it is kept, the window, and the OK button's
/// object number.
///
/// # Errors
///
/// A message if the project or the window fails.
fn open_handler_window(
    breakpoint: Option<&str>,
) -> Result<(tempfile::TempDir, Tutorial<Sdl2Backend>, u32), String> {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = folder.path().join("club");
    let mut project =
        chassis::project::new_project(&root, &app::registry()).map_err(|e| e.to_string())?;
    let mut file = project
        .resource_file()
        .ok_or("the new project has no resource file")?
        .clone();
    let mut button = ObjectRecord::new("pushrod.button");

    (button.x, button.y, button.width, button.height) = (20, 44, 120, 36);
    button
        .properties
        .push(Property::named("text", FormValue::Text("OK".to_string())));

    let ok = file.add_object(Some(0), button);

    file.add_symbol(SymbolKind::Id, ok, "OkButton");
    chassis::project::save_project(&mut project, file, &app::registry())
        .map_err(|e| e.to_string())?;

    let project = chassis::project::open_project(&root).map_err(|e| e.to_string())?;
    let mut window = open_window(folder.path())?;

    if let Some(handler) = breakpoint {
        window
            .state
            .settings
            .set_breakpoints(project.root(), [handler.to_string()].into());
    }

    app::set_project(&mut window.state, &mut window.engine, project);
    settle(&mut window);
    handlers::open(&mut window.state, &mut window.engine, ok, "Clicked")
        .ok_or_else(|| window.state.message.clone())?;
    window.state.message.clear();
    app::refresh(&mut window.engine, &window.state);
    settle(&mut window);
    Ok((folder, window, ok))
}

/// Returns the middle of a widget, in window coordinates.
///
/// # Arguments
///
/// * `window` - The window.
/// * `id` - The widget.
///
/// # Returns
///
/// The point.
fn middle(window: &mut Tutorial<Sdl2Backend>, id: WidgetId) -> Point {
    let origin = window.engine.widgets().absolute_origin(id);
    let extent = window
        .engine
        .widgets()
        .get(id)
        .map_or_else(|| size(0, 0), |widget| widget.get_size());

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// Moves to a point, presses and releases a mouse button there, and draws.
///
/// # Arguments
///
/// * `window` - The window.
/// * `position` - The point.
/// * `button` - The mouse button.
fn press(window: &mut Tutorial<Sdl2Backend>, position: Point, button: MouseButton) {
    for event in [
        InputEvent::MouseMove { position },
        InputEvent::MouseDown {
            position,
            button,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position,
            button,
            clicks: 1,
        },
    ] {
        window.engine.dispatch(event, &mut window.state);
    }

    settle(window);
}

/// Draws and runs a few frames.
///
/// # Arguments
///
/// * `window` - The window.
fn settle(window: &mut Tutorial<Sdl2Backend>) {
    for _ in 0..3 {
        window.engine.widgets().draw_loop(&mut window.backend);
        window.engine.run_idle(&mut window.state);
    }
}

/// Shows the Import Form dialog on a sample form, chosen in the file chooser, and saves it.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `file` - The form, in `examples/chassis/import`.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the project, the window, or the file fails.
fn render_import(path: &str, file: &str) -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let root = folder.path().join("club");

    chassis::project::new_project(&root, &app::registry()).map_err(|e| e.to_string())?;

    let project = chassis::project::open_project(&root).map_err(|e| e.to_string())?;
    let mut window = open_window(folder.path())?;

    app::set_project(&mut window.state, &mut window.engine, project);

    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/chassis/import")
        .join(file);

    if let Some(folder) = source.parent() {
        window.state.folder = folder.to_path_buf();
    }

    if let Some(action) = window.state.action(Command::ImportForm) {
        window.engine.trigger_action(action);
    }

    settle(&mut window);

    // The file's name goes in the Name field, and Return chooses it.
    let widgets = window.engine.widgets();
    let parts = widgets
        .top_modal()
        .and_then(|id| widgets.get_as::<FileChooser>(id))
        .map(|chooser| chooser.typed_parts())
        .ok_or("Import Form did not open the file chooser")?;

    if let Some(name) = widgets.get_as_mut::<TextField>(parts.name) {
        name.set_text(&source.file_name().unwrap_or_default().to_string_lossy());
    }

    window.engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Return,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut window.state,
    );
    settle(&mut window);

    if window.engine.widgets().top_modal() != Some(window.state.ids.import.root) {
        return Err(format!("not imported: {}", window.state.message));
    }

    save_window(&mut window, path)
}

/// Runs SDL without a display and with its software renderer, unless the environment names others.
fn use_software_drivers() {
    // SAFETY: called from the main thread before SDL starts, and nothing else reads these.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }
    }
}

/// Opens the Chassis window with no project.
///
/// # Arguments
///
/// * `folder` - The folder New creates projects in.
///
/// # Returns
///
/// The window.
///
/// # Errors
///
/// A message if the window cannot be opened.
fn open_window(folder: &Path) -> Result<Tutorial<Sdl2Backend>, String> {
    let settings = WindowSettings::new(app::TITLE, app::window_size());
    let backend = Sdl2Backend::new(&settings).map_err(|e| e.to_string())?;

    Ok(Tutorial::new(folder, backend))
}

/// Draws the whole window and saves it.
///
/// # Arguments
///
/// * `window` - The window.
/// * `path` - Where to save the PNG.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the file cannot be written.
fn save_window(window: &mut Tutorial<Sdl2Backend>, path: &str) -> Result<(), String> {
    let widgets = window.engine.widgets();

    widgets.invalidate_all();
    widgets.draw_loop(&mut window.backend);
    window
        .backend
        .save_screenshot(path)
        .map_err(|e| e.to_string())
}

/// Brings the window to the state of one picture of the "Designing forms" page and saves it.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `show` - Brings the window to the state.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the state cannot be reached, or the window or the file fails.
fn render_designing(
    path: &str,
    show: fn(&mut Tutorial<Sdl2Backend>) -> Result<(), String>,
) -> Result<(), String> {
    use_software_drivers();

    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut window = open_window(folder.path())?;

    show(&mut window)?;
    save_window(&mut window, path)
}

/// Follows the documentation's tutorial up to a step and saves the window.
///
/// # Arguments
///
/// * `path` - Where to save the PNG.
/// * `step` - `create`, `design`, or `code` for the Chassis window after that step, or `run` for
///   the finished application's window.
///
/// # Returns
///
/// `Ok` once the file is written.
///
/// # Errors
///
/// A message if the step does not exist or fails, or the window or the file fails.
fn render_tutorial(path: &str, step: &str) -> Result<(), String> {
    let last = match step {
        "create" => Step::Create,
        "design" => Step::Design,
        "code" | "run" => Step::Code,
        _ => return Err(format!("no such step: {step}")),
    };

    use_software_drivers();

    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut tutorial = open_window(folder.path())?;

    for step in Step::ALL {
        tutorial.take(step)?;

        if step == last {
            break;
        }
    }

    if last == Step::Create {
        // The real folder is a temporary one.
        tutorial.state.message = format!("Created {SAMPLE_FOLDER}/{}", tutorial::PROJECT);
        app::refresh(&mut tutorial.engine, &tutorial.state);
    }

    if step != "run" {
        return save_window(&mut tutorial, path);
    }

    let root = tutorial.root();

    // Closes the Chassis window before the application's opens.
    drop(tutorial);

    let (mut engine, _) = tutorial::application(&root)?;
    let settings = WindowSettings::new(tutorial::PROJECT, size(640, 480));
    let mut backend = Sdl2Backend::new(&settings).map_err(|e| e.to_string())?;

    engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut ());

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
        engine.run_idle(&mut ());
    }

    backend.save_screenshot(path).map_err(|e| e.to_string())
}

/// Clicks the middle of a widget, as the mouse would.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `state` - The application state.
/// * `id` - The widget.
fn click(engine: &mut Engine<app::ChassisState>, state: &mut app::ChassisState, id: WidgetId) {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine
        .widgets()
        .get(id)
        .map(|w| w.get_size())
        .unwrap_or_default();
    let position = point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    );

    click_at(engine, state, position);
}

/// Clicks a point of the window, as the mouse would.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `state` - The application state.
/// * `position` - The point, in window coordinates.
fn click_at(
    engine: &mut Engine<app::ChassisState>,
    state: &mut app::ChassisState,
    position: Point,
) {
    engine.dispatch(InputEvent::MouseMove { position }, state);
    engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
}
