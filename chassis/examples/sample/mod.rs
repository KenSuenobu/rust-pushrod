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

//! The fictional sample project of the mockups: `contacts.prsc` with `MainForm` and
//! `ContactDialog`, and the dialog's handler file.  The `screenshot` example draws it for the
//! documentation site, and `chassis/tests/golden.rs` compares it with the golden images, so both
//! show the same project.

use std::path::Path;

use chassis::project::io::manifest_text;
use chassis::project::{HANDLERS_DIR, Project};
use pushrod::form::format::ObjectRecord;
use pushrod::form::resources::{AlertKind, AlertResource, IconResource, MenuKind, MenuResource};
use pushrod::form::{FormFile, FormValue, Property};
use pushrod::widget::Behavior;

/// The fictional strings of the sample project, with their text: twelve, as in the mockup.
const SAMPLE_STRINGS: [(&str, &str); 12] = [
    ("APP_TITLE", "Contacts"),
    ("NAME_LABEL", "Name"),
    ("EMAIL_LABEL", "Email"),
    ("PHONE_LABEL", "Phone"),
    ("UPDATES_LABEL", "Send me updates"),
    ("OK_LABEL", "OK"),
    ("CANCEL_LABEL", "Cancel"),
    ("SAVE_TOOLTIP", "Save the contact"),
    ("SAVE_FAILED", "The contact could not be saved."),
    ("DELETE_TITLE", "Delete contact"),
    (
        "DELETE_MESSAGE",
        "Delete this contact? This cannot be undone.",
    ),
    ("ABOUT_TEXT", "Contacts 1.0, a sample application"),
];

/// The widgets on the sample `ContactDialog`, as in the mockup: type, text, and rectangle
/// (x, y, width, height) on the form.  The text fields hold fictional sample data.
pub const SAMPLE_DIALOG: [(&str, &str, [i32; 4]); 10] = [
    ("pushrod.text", "Name:", [22, 48, 70, 20]),
    ("pushrod.text_field", "Jane Doe", [96, 46, 290, 22]),
    ("pushrod.text", "E-mail:", [22, 82, 70, 20]),
    (
        "pushrod.text_field",
        "jane.doe@example.com",
        [96, 80, 290, 22],
    ),
    ("pushrod.text", "Phone:", [22, 117, 70, 20]),
    ("pushrod.text_field", "555-0100", [96, 115, 290, 22]),
    (
        "pushrod.check_box",
        "Send me product updates",
        [96, 154, 220, 20],
    ),
    ("pushrod.separator", "", [15, 192, 395, 1]),
    ("pushrod.button", "Cancel", [221, 220, 86, 28]),
    ("pushrod.button", "OK", [320, 220, 90, 28]),
];

/// The size of the sample `ContactDialog`, in pixels.
const SAMPLE_DIALOG_SIZE: (u32, u32) = (424, 288);

/// The object number of the sample `ContactDialog`'s OK button: the last of its widgets, after
/// `MainForm` and the dialog itself.
pub const SAMPLE_OK_BUTTON: u32 = SAMPLE_DIALOG.len() as u32 + 1;

/// The sample handler file of `ContactDialog`, after the mockup: the OK button's `Clicked` handler.
/// Chassis adds the second one.
const SAMPLE_CODE: &str = "\
// ContactDialog event handlers. Chassis generates the signatures;
// write code inside the function bodies.
use crate::AppState;
use pushrod::engine::Ui;

pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    state.save(ui.text(ids::NAME_FIELD));
    ui.close_form();
}
";

/// Writes the sample project to a folder, with [`SAMPLE_CODE`] as the handler file of
/// `ContactDialog`, and loads it.
///
/// # Arguments
///
/// * `dir` - An empty folder.
/// * `resources` - The sample resource file.
///
/// # Returns
///
/// The project.
///
/// # Errors
///
/// A message if a file cannot be written or the project does not load.
pub fn sample_project(dir: &Path, resources: &FormFile) -> Result<Project, String> {
    let forms = dir.join(HANDLERS_DIR);
    let bytes = resources.to_bytes().map_err(|e| e.to_string())?;

    std::fs::create_dir_all(&forms).map_err(|e| e.to_string())?;

    for (path, contents) in [
        (dir.join("Cargo.toml"), manifest_text("contacts").as_bytes()),
        (dir.join("contacts.prsc"), bytes.as_slice()),
        (forms.join("contact_dialog.rs"), SAMPLE_CODE.as_bytes()),
    ] {
        std::fs::write(path, contents).map_err(|e| e.to_string())?;
    }

    Project::load(dir).map_err(|e| e.to_string())
}

/// Builds the mockup's fictional resource file, `contacts.prsc`: the forms `MainForm` and
/// `ContactDialog` (the mockup's dialog, [`SAMPLE_DIALOG`]), a menu, twelve strings, `logo.png`,
/// and four icons.
///
/// # Returns
///
/// The resource file.
pub fn sample_resources() -> FormFile {
    let mut file = FormFile::new();
    let main = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("MainForm", main);

    let mut dialog = ObjectRecord::new("pushrod.panel");

    (dialog.width, dialog.height) = SAMPLE_DIALOG_SIZE;

    let dialog = file.add_object(None, dialog);

    for (type_name, text, [x, y, width, height]) in SAMPLE_DIALOG {
        let mut widget = ObjectRecord::new(type_name);

        (widget.x, widget.y) = (x, y);
        (widget.width, widget.height) = (width as u32, height as u32);

        if !text.is_empty() {
            widget
                .properties
                .push(Property::named("text", FormValue::Text(text.to_string())));
        }

        if type_name == "pushrod.check_box" {
            widget
                .properties
                .push(Property::named("checked", FormValue::Bool(true)));
        }

        if text == "OK" {
            widget.behavior = u32::from(Behavior::DEFAULT_ACTION.bits());
        }

        file.add_object(Some(dialog), widget);
    }

    file.add_form("ContactDialog", dialog);

    let res = &mut file.resources;
    let _ = res
        .menus
        .add("MAIN_MENU", MenuResource::new(MenuKind::Bar, Vec::new()));

    for (name, text) in SAMPLE_STRINGS {
        let _ = res.strings.add(name, text.to_string());
    }

    // An alert that uses SAVE_FAILED, so the string cannot be deleted.
    let string = |name: &str| {
        res.strings
            .iter()
            .find(|e| e.name == name)
            .map_or(0, |e| e.id)
    };
    let save_error = AlertResource::new(
        AlertKind::Error,
        string("APP_TITLE"),
        string("SAVE_FAILED"),
        vec![string("OK_LABEL")],
    );
    let _ = res.alerts.add("SAVE_ERROR", save_error);

    let logo = res.images.add("logo.png", Vec::new()).unwrap_or(1);

    for name in ["APP_ICON", "CONTACT_ICON", "SAVE_ICON", "DELETE_ICON"] {
        let _ = res.icons.add(
            name,
            IconResource::new(logo, None, None, "Sample".to_string()),
        );
    }

    file
}
