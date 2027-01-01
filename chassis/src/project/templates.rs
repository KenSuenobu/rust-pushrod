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

//! # Project templates
//!
//! A [`Template`] is a starting point for a new project, so a project need not begin from an
//! empty form.  [`new_project_from`](super::io::new_project_from) writes one:
//!
//! | Template | What it makes |
//! |---|---|
//! | [`Template::Empty`] | one empty `MainWindow`: the project [`new_project`](super::new_project) makes |
//! | [`Template::Dialog`] | a `MainWindow` with a button that opens a modal `DialogWindow` |
//! | [`Template::Contacts`] | the contacts sample: a `MainWindow` and a modal `ContactDialog` that adds a contact |
//! | [`Template::Windows`] | a `MainWindow` with a button that opens a `Palette`, each a separate window (see [`windows`](super::windows)) |
//!
//! Every template builds and runs unchanged, and every widget is drawn by Pushrod's own flat
//! widgets: nothing here sets a bevel, gradient, shadow, or rounded corner.
//!
//! ```mermaid
//! flowchart LR
//!     pick[Template] --> files[resources, forms, main.rs]
//!     files --> write[new_project_from]
//!     write --> generate[cli::generate]
//! ```

use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::widget::Behavior;

use super::form_module;
use super::io::{main_text, starter_resources};

/// The type name of a label.
const TEXT: &str = "pushrod.text";
/// The type name of a button.
const BUTTON: &str = "pushrod.button";
/// The type name of a text field.
const TEXT_FIELD: &str = "pushrod.text_field";
/// The type name of a form's root.
const PANEL: &str = "pushrod.panel";

/// The starting points of **New Project**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Template {
    /// One empty form.
    Empty,
    /// A main window and a modal dialog.
    Dialog,
    /// The contacts sample: a main window and a modal dialog that adds a contact.
    Contacts,
    /// Two windows: a main window and a palette, each a separate operating-system window.
    Windows,
}

impl Template {
    /// Every template, in the order the New Project choice lists them.
    pub const ALL: [Template; 4] = [
        Template::Empty,
        Template::Dialog,
        Template::Contacts,
        Template::Windows,
    ];

    /// Returns the template's name, as the New Project choice shows it.
    ///
    /// # Returns
    ///
    /// The label.
    pub fn label(self) -> &'static str {
        match self {
            Template::Empty => "Empty application",
            Template::Dialog => "Dialog application",
            Template::Contacts => "Contacts sample",
            Template::Windows => "Two windows",
        }
    }

    /// Returns what the template makes, in one sentence.
    ///
    /// # Returns
    ///
    /// The description.
    pub fn description(self) -> &'static str {
        match self {
            Template::Empty => "One empty main window.",
            Template::Dialog => "A main window with a button that opens a modal dialog.",
            Template::Contacts => "A main window and a modal dialog that adds a contact.",
            Template::Windows => "A main window with a button that opens a palette window.",
        }
    }

    /// Returns the names of the template's forms, the main window first.
    ///
    /// # Returns
    ///
    /// The form names.
    pub fn forms(self) -> Vec<&'static str> {
        match self {
            Template::Empty => vec![super::io::FIRST_FORM],
            Template::Dialog => vec![super::io::FIRST_FORM, DIALOG_FORM],
            Template::Contacts => vec![super::io::FIRST_FORM, CONTACT_FORM],
            Template::Windows => vec![super::io::FIRST_FORM, PALETTE_FORM],
        }
    }

    /// Returns the template's resource file.
    ///
    /// # Returns
    ///
    /// The forms, with a symbol for every widget a handler uses.
    pub fn resources(self) -> FormFile {
        match self {
            Template::Empty => starter_resources(),
            Template::Dialog => dialog_resources(),
            Template::Contacts => contacts_resources(),
            Template::Windows => windows_resources(),
        }
    }

    /// Returns the template's `src/main.rs`.
    ///
    /// # Arguments
    ///
    /// * `name` - The package name.
    ///
    /// # Returns
    ///
    /// Source that loads the forms, wires their handlers, and runs the window.
    pub fn main_text(self, name: &str) -> String {
        match self {
            Template::Empty => main_text(name),
            Template::Dialog => dialog_main_text(name, &DIALOG_APP),
            Template::Contacts => dialog_main_text(name, &CONTACTS_APP),
            Template::Windows => windows_main_text(name),
        }
    }

    /// Returns the template's lines of `[package.metadata.chassis]`, after `resources`.
    ///
    /// # Returns
    ///
    /// The `windows` and `startup` settings of [`Template::Windows`] (see
    /// [`windows`](super::windows)); empty for the templates with one window.
    pub fn settings(self) -> String {
        match self {
            Template::Windows => format!(
                "windows = [\"{}\", \"{PALETTE_FORM}\"]\nstartup = \"{}\"\n",
                super::io::FIRST_FORM,
                super::io::FIRST_FORM
            ),
            _ => String::new(),
        }
    }

    /// Returns the handler file of one of the template's forms.
    ///
    /// # Arguments
    ///
    /// * `form` - The form's name, one of [`Template::forms`].
    ///
    /// # Returns
    ///
    /// The handler module's source, or `None` for a form that starts with no handlers.
    pub fn handlers(self, form: &str) -> Option<&'static str> {
        match (self, form) {
            (Template::Dialog, super::io::FIRST_FORM) => Some(DIALOG_MAIN_HANDLERS),
            (Template::Dialog, DIALOG_FORM) => Some(DIALOG_HANDLERS),
            (Template::Contacts, super::io::FIRST_FORM) => Some(CONTACTS_MAIN_HANDLERS),
            (Template::Contacts, CONTACT_FORM) => Some(CONTACTS_HANDLERS),
            (Template::Windows, super::io::FIRST_FORM) => Some(WINDOWS_MAIN_HANDLERS),
            (Template::Windows, PALETTE_FORM) => Some(PALETTE_HANDLERS),
            _ => None,
        }
    }
}

/// The name of the dialog form of [`Template::Dialog`].
const DIALOG_FORM: &str = "DialogWindow";
/// The name of the dialog form of [`Template::Contacts`].
const CONTACT_FORM: &str = "ContactDialog";
/// The name of the second window of [`Template::Windows`].
const PALETTE_FORM: &str = "Palette";

/// The width of the main window of the dialog templates, in pixels.
const MAIN_WIDTH: u32 = 460;
/// The height of the main window of the dialog templates, in pixels.
const MAIN_HEIGHT: u32 = 240;

/// Returns the form of the sample that Try Chassis opens on in the browser: the empty
/// `MainWindow` with a label that says what to do first.
///
/// # Returns
///
/// The resource file.
pub(crate) fn sample_resources() -> FormFile {
    let mut file = starter_resources();
    let root = file.forms[0].root;

    add_widget(
        &mut file,
        root,
        TEXT,
        "Drag a Button from the palette onto this form.",
        [16, 16, 360, 22],
    );
    file
}

/// Adds a widget to a form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `parent` - The widget's parent.
/// * `type_name` - The widget's type.
/// * `text` - The widget's text.
/// * `rect` - The widget's x, y, width, and height.
///
/// # Returns
///
/// The widget's object number.
fn add_widget(
    file: &mut FormFile,
    parent: u32,
    type_name: &str,
    text: &str,
    rect: [u32; 4],
) -> u32 {
    let mut widget = ObjectRecord::new(type_name);

    widget.x = rect[0] as i32;
    widget.y = rect[1] as i32;
    widget.width = rect[2];
    widget.height = rect[3];

    if !text.is_empty() {
        widget
            .properties
            .push(Property::named("text", FormValue::Text(text.to_string())));
    }

    file.add_object(Some(parent), widget)
}

/// Adds a widget that handlers use, with its ID symbol.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `parent` - The widget's parent.
/// * `type_name` - The widget's type.
/// * `text` - The widget's text.
/// * `rect` - The widget's x, y, width, and height.
/// * `symbol` - The ID constant's name.
///
/// # Returns
///
/// The widget's object number.
fn add_named(
    file: &mut FormFile,
    parent: u32,
    type_name: &str,
    text: &str,
    rect: [u32; 4],
    symbol: &str,
) -> u32 {
    let object = add_widget(file, parent, type_name, text, rect);

    file.add_symbol(SymbolKind::Id, object, symbol);
    object
}

/// Adds a form with a plain root.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The form's name.
/// * `width` - The form's width.
/// * `height` - The form's height.
///
/// # Returns
///
/// The root's object number.
fn add_form(file: &mut FormFile, name: &str, width: u32, height: u32) -> u32 {
    let mut root = ObjectRecord::new(PANEL);

    root.width = width;
    root.height = height;

    let root = file.add_object(None, root);

    file.add_form(name, root);
    root
}

/// Adds the OK and Cancel buttons of a dialog: OK is the default button and Cancel the cancel
/// button, so both close the dialog.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The dialog's root.
/// * `y` - The buttons' top edge.
/// * `width` - The dialog's width.
fn add_buttons(file: &mut FormFile, root: u32, y: u32, width: u32) {
    let cancel = add_named(
        file,
        root,
        BUTTON,
        "Cancel",
        [width - 190, y, 80, 28],
        "CANCEL_BUTTON",
    );
    let ok = add_named(
        file,
        root,
        BUTTON,
        "OK",
        [width - 100, y, 80, 28],
        "OK_BUTTON",
    );

    file.objects[cancel as usize].behavior = u32::from(Behavior::CANCEL_ACTION.bits());
    file.objects[ok as usize].behavior = u32::from(Behavior::DEFAULT_ACTION.bits());
}

/// Builds the resource file of [`Template::Dialog`].
fn dialog_resources() -> FormFile {
    let mut file = FormFile::new();
    let main = add_form(&mut file, super::io::FIRST_FORM, MAIN_WIDTH, MAIN_HEIGHT);

    add_widget(
        &mut file,
        main,
        TEXT,
        "Dialog application",
        [20, 20, 420, 24],
    );
    add_named(
        &mut file,
        main,
        TEXT,
        "The dialog has not been closed with OK.",
        [20, 60, 420, 24],
        "STATUS_LABEL",
    );
    add_named(
        &mut file,
        main,
        BUTTON,
        "Open dialog…",
        [20, 110, 140, 28],
        "OPEN_DIALOG_BUTTON",
    );

    let dialog = add_form(&mut file, DIALOG_FORM, 360, 140);

    add_widget(
        &mut file,
        dialog,
        TEXT,
        "Choose OK or Cancel.",
        [20, 24, 320, 24],
    );
    add_buttons(&mut file, dialog, 92, 360);
    file
}

/// Builds the resource file of [`Template::Contacts`].
fn contacts_resources() -> FormFile {
    let mut file = FormFile::new();
    let main = add_form(&mut file, super::io::FIRST_FORM, MAIN_WIDTH, MAIN_HEIGHT);

    add_widget(&mut file, main, TEXT, "Contacts", [20, 20, 420, 24]);
    add_named(
        &mut file,
        main,
        TEXT,
        "No contacts yet.",
        [20, 60, 420, 24],
        "SUMMARY_LABEL",
    );
    add_named(
        &mut file,
        main,
        BUTTON,
        "New contact…",
        [20, 110, 140, 28],
        "NEW_CONTACT_BUTTON",
    );

    let dialog = add_form(&mut file, CONTACT_FORM, 380, 180);

    add_widget(&mut file, dialog, TEXT, "Name:", [20, 26, 70, 20]);
    add_named(
        &mut file,
        dialog,
        TEXT_FIELD,
        "",
        [96, 24, 264, 24],
        "NAME_FIELD",
    );
    add_widget(&mut file, dialog, TEXT, "Email:", [20, 64, 70, 20]);
    add_named(
        &mut file,
        dialog,
        TEXT_FIELD,
        "",
        [96, 62, 264, 24],
        "EMAIL_FIELD",
    );
    add_buttons(&mut file, dialog, 132, 380);
    file
}

/// Builds the resource file of [`Template::Windows`].
fn windows_resources() -> FormFile {
    let mut file = FormFile::new();
    let main = add_form(&mut file, super::io::FIRST_FORM, MAIN_WIDTH, MAIN_HEIGHT);

    add_widget(&mut file, main, TEXT, "Two windows", [20, 20, 420, 24]);
    add_widget(
        &mut file,
        main,
        TEXT,
        "The palette is a window of its own.",
        [20, 60, 420, 24],
    );
    add_named(
        &mut file,
        main,
        BUTTON,
        "Show palette",
        [20, 110, 140, 28],
        "SHOW_PALETTE_BUTTON",
    );

    let palette = add_form(&mut file, PALETTE_FORM, 220, 140);

    add_widget(&mut file, palette, TEXT, "Palette", [20, 20, 180, 24]);
    add_named(
        &mut file,
        palette,
        BUTTON,
        "Close",
        [20, 90, 100, 28],
        "CLOSE_BUTTON",
    );
    file
}

/// Returns the `src/main.rs` of [`Template::Windows`].
///
/// # Arguments
///
/// * `name` - The package name.
///
/// # Returns
///
/// Source that opens the startup window through the generated `windows` module and runs until
/// the last window is closed.
fn windows_main_text(name: &str) -> String {
    format!(
        r#"//! `{name}`: a Pushrod application made with Chassis, with several windows.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
mod generated;

use pushrod::window::WindowId;

/// The application's state, shared by the handlers of every window.
#[derive(Debug, Default)]
pub struct AppState {{
    /// The palette window, once it has been opened.
    pub palette: Option<WindowId>,
}}

/// Opens the startup window named in `Cargo.toml`, and runs until the last window is closed.
fn main() {{
{devtools}    let mut app = match generated::windows::App::new(AppState::default()) {{
        Ok(app) => app,
        Err(error) => {{
            eprintln!("{{error}}");
            std::process::exit(1);
        }}
    }};

    if let Err(error) = app.open_window(generated::windows::STARTUP) {{
        eprintln!("{{error}}");
        std::process::exit(1);
    }}

    app.run();
}}
"#,
        devtools = super::devtools::START_SOURCE,
    )
}

/// The handlers of the `MainWindow` of [`Template::Windows`].
const WINDOWS_MAIN_HANDLERS: &str = r#"//! The handlers of the `MainWindow` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use crate::generated::{ids, windows};
use pushrod::engine::Ui;

/// Opens the palette in a window of its own, unless it is open already.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle to the widgets.
pub fn on_show_palette_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if state.palette.is_some_and(|id| ui.app().window(id).is_some()) {
        return;
    }

    match windows::open_window(ui, ids::forms::PALETTE) {
        Ok(id) => state.palette = Some(id),
        Err(error) => eprintln!("the palette did not open: {error}"),
    }
}
"#;

/// The handlers of the `Palette` of [`Template::Windows`].
const PALETTE_HANDLERS: &str = r#"//! The handlers of the `Palette` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;

/// Closes the palette's window; the main window keeps running.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle to the widgets.
pub fn on_close_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    ui.shutdown();
}
"#;

/// What differs between the two templates that have a modal dialog.
struct DialogApp {
    /// The dialog's form name.
    dialog: &'static str,
    /// The `AppState` fields that hold a widget: the field, its form, and its ID constant.
    widgets: &'static [(&'static str, &'static str, &'static str)],
    /// The `AppState` fields that hold data, as source lines.
    data: &'static str,
}

/// The state of [`Template::Dialog`].
const DIALOG_APP: DialogApp = DialogApp {
    dialog: DIALOG_FORM,
    widgets: &[("status", super::io::FIRST_FORM, "STATUS_LABEL")],
    data: "    /// How many times OK has been chosen.\n    pub answers: u32,\n",
};

/// The state of [`Template::Contacts`].
const CONTACTS_APP: DialogApp = DialogApp {
    dialog: CONTACT_FORM,
    widgets: &[
        ("summary", super::io::FIRST_FORM, "SUMMARY_LABEL"),
        ("name_field", CONTACT_FORM, "NAME_FIELD"),
        ("email_field", CONTACT_FORM, "EMAIL_FIELD"),
    ],
    data: "    /// The contacts added so far, as `name <email>`.\n    pub contacts: Vec<String>,\n",
};

/// Returns the `src/main.rs` of a template with a main window and a modal dialog.
///
/// # Arguments
///
/// * `name` - The package name.
/// * `app` - What the template keeps in its state.
///
/// # Returns
///
/// Source that loads both forms, hides the dialog until a handler opens it, and runs the window.
fn dialog_main_text(name: &str, app: &DialogApp) -> String {
    let main = super::io::FIRST_FORM;
    let main_mod = form_module(main);
    let dialog_mod = form_module(app.dialog);
    let background = crate::designer::surface::FORM_BACKGROUND;
    let (red, green, blue) = (background.r, background.g, background.b);
    let mut fields = String::new();
    let mut inits = String::new();

    for (field, form, symbol) in app.widgets {
        let handle = if *form == main { "main" } else { "dialog" };

        fields.push_str(&format!(
            "    /// The `{symbol}` widget.\n    pub {field}: WidgetId,\n"
        ));
        inits.push_str(&format!(
            "        {field}: widget(&{handle}, generated::ids::{}::{symbol}),\n",
            form_module(form)
        ));
    }

    format!(
        r#"//! `{name}`: a Pushrod application made with Chassis.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
mod generated;

use pushrod::engine::Engine;
use pushrod::form::{{FormFile, FormHandle}};
use pushrod::geometry::size;
use pushrod::widget::WidgetId;

{select}

use backend::WindowSettings;

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {{
    /// The dialog's root, which `Ui::open_modal` shows.
    pub dialog: WidgetId,
{fields}{data}}}

/// The resource file, built into the program.
const RESOURCES: &[u8] = include_bytes!("../{name}.prsc");

{loader}
/// Loads the resource file and both forms, and runs until the window is closed.  The dialog is
/// hidden until a handler opens it.
fn main() {{
{devtools}    let file = match resource_file() {{
        Ok(file) => file,
        Err(error) => {{
            eprintln!("{name}.prsc: {{error}}");
            std::process::exit(1);
        }}
    }};
    let window = size({MAIN_WIDTH}, {MAIN_HEIGHT});
    let mut engine: Engine<AppState> = Engine::new(window, 30);

    pushrod_widgets::register(engine.widget_registry());

    let (main, dialog) = match (
        engine.load_form(&file, "{main}"),
        engine.load_form(&file, "{dialog}"),
    ) {{
        (Ok(main), Ok(dialog)) => (main, dialog),
        (Err(error), _) | (_, Err(error)) => {{
            eprintln!("{{error}}");
            std::process::exit(1);
        }}
    }};
    let widget = |form: &FormHandle, index| form.widget(index).unwrap_or_default();
    let state = AppState {{
        dialog: dialog.root(),
{inits}        ..AppState::default()
    }};

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    for root in [main.root(), dialog.root()] {{
        if let Some(widget) = engine.widgets().get_mut(root)
            && widget.get_color().a == 0
        {{
            widget.set_color(pushrod::color::Color::RGB({red}, {green}, {blue}));
        }}
    }}

    // The dialog starts closed.
    if let Some(widget) = engine.widgets().get_mut(dialog.root()) {{
        widget.set_hidden(true);
    }}

    generated::{main_mod}_wiring::wire(&mut engine, &main);
    generated::{dialog_mod}_wiring::wire(&mut engine, &dialog);

    if let Err(error) = backend::run(engine, WindowSettings::new("{name}", window), state) {{
        eprintln!("{{error}}");
        std::process::exit(1);
    }}
}}
"#,
        data = app.data,
        dialog = app.dialog,
        select = crate::build::backend::SELECT_SOURCE.trim_end(),
        devtools = super::devtools::START_SOURCE,
        loader = super::devtools::loader_source(&format!("{name}.prsc")),
    )
}

/// The handlers of the `MainWindow` of [`Template::Dialog`].
const DIALOG_MAIN_HANDLERS: &str = r#"//! The handlers of the `MainWindow` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;

/// Opens the dialog.  It closes itself when OK or Cancel is clicked.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle to the widgets.
pub fn on_open_dialog_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Err(error) = ui.open_modal(state.dialog, |_, _, _| {}) {
        eprintln!("the dialog did not open: {error}");
    }
}
"#;

/// The handlers of the `DialogWindow` of [`Template::Dialog`].
const DIALOG_HANDLERS: &str = r#"//! The handlers of the `DialogWindow` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.
//!
//! Cancel has no handler: it closes the dialog.

use crate::AppState;
use pushrod::engine::Ui;
use pushrod_widgets::text::Text;

/// Counts the click in the main window.  The button also closes the dialog, because it is the
/// dialog's default button.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle to the widgets.
pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.answers += 1;

    if let Some(label) = ui.widgets().get_as_mut::<Text>(state.status) {
        label.set_text(format!("OK was chosen {} time(s).", state.answers));
    }
}
"#;

/// The handlers of the `MainWindow` of [`Template::Contacts`].
const CONTACTS_MAIN_HANDLERS: &str = r#"//! The handlers of the `MainWindow` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;
use pushrod_widgets::text_field::TextField;

/// Opens the contact dialog with empty fields.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle to the widgets.
pub fn on_new_contact_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    for id in [state.name_field, state.email_field] {
        if let Some(field) = ui.widgets().get_as_mut::<TextField>(id) {
            field.set_text("");
        }
    }

    if let Err(error) = ui.open_modal(state.dialog, |_, _, _| {}) {
        eprintln!("the dialog did not open: {error}");
    }
}
"#;

/// The handlers of the `ContactDialog` of [`Template::Contacts`].
const CONTACTS_HANDLERS: &str = r#"//! The handlers of the `ContactDialog` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.
//!
//! Cancel has no handler: it closes the dialog.

use crate::AppState;
use pushrod::engine::Ui;
use pushrod::widget::WidgetId;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Returns what a text field holds.
///
/// # Arguments
///
/// * `ui` - The handle to the widgets.
/// * `id` - The text field.
///
/// # Returns
///
/// The field's text.
fn field_text(ui: &mut Ui<'_, AppState>, id: WidgetId) -> String {
    ui.widgets()
        .get_as::<TextField>(id)
        .map(|field| field.text())
        .unwrap_or_default()
}

/// Adds the contact and shows the count in the main window.  The button also closes the dialog,
/// because it is the dialog's default button.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle to the widgets.
pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let name = field_text(ui, state.name_field);
    let email = field_text(ui, state.email_field);
    let summary = if name.trim().is_empty() {
        "A contact needs a name.".to_string()
    } else {
        state.contacts.push(format!("{} <{}>", name.trim(), email.trim()));

        format!(
            "{} contact(s). Latest: {}",
            state.contacts.len(),
            state.contacts.last().map(String::as_str).unwrap_or_default()
        )
    };

    if let Some(label) = ui.widgets().get_as_mut::<Text>(state.summary) {
        label.set_text(summary);
    }
}
"#;
