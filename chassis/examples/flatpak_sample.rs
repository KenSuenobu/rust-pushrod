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

//! Makes the sample project that CI packages as a Flatpak: the dialog template, whose button opens
//! a text file from the home folder with Pushrod's file chooser.
//!
//! Run with `cargo run -p pushrod-chassis --example flatpak_sample -- <new folder>`, then package
//! it with `chassis package flatpak <folder>`.  `scripts/check_flatpak.sh` clicks through the
//! installed application, so it knows where the button and the chooser are in the window.

use std::path::Path;

use chassis::app;
use chassis::project::{Template, new_project_from};

/// The template's main-window handlers, with a file chooser before the dialog.
const HANDLERS: &str = r#"//! The handlers of the `MainWindow` form.

use crate::AppState;
use pushrod::engine::Ui;
use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};

/// Asks for a text file in the home folder, reports its size, then opens the dialog.
pub fn on_open_dialog_button_clicked(_state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let home = std::env::var("HOME").unwrap_or_default();

    ui.file_chooser(FileChooserMode::Open, home, "*.txt", |state, ui, path| {
        match path.map(std::fs::read_to_string) {
            Some(Ok(text)) => println!("opened {} bytes", text.len()),
            Some(Err(error)) => eprintln!("the file did not open: {error}"),
            None => {}
        }

        if let Err(error) = ui.open_modal(state.dialog, |_, _, _| {}) {
            eprintln!("the dialog did not open: {error}");
        }
    });
}
"#;

/// Makes the project in a new folder.
///
/// # Arguments
///
/// * `root` - The folder; its name becomes the package's.
///
/// # Returns
///
/// `Ok(())` once it is made.
///
/// # Errors
///
/// A message if a file cannot be written.
fn make(root: &Path) -> Result<(), String> {
    let project =
        new_project_from(root, &app::registry(), Template::Dialog).map_err(|e| e.to_string())?;
    let write =
        |rel: &str, text: &str| std::fs::write(root.join(rel), text).map_err(|e| e.to_string());
    let manifest = project
        .read_string("Cargo.toml")
        .map_err(|e| e.to_string())?;

    let program = project
        .read_string("src/main.rs")
        .map_err(|e| e.to_string())?;

    write("src/forms/main_window.rs", HANDLERS)?;
    // The template's window is smaller than the file chooser.
    write(
        "src/main.rs",
        &program.replacen("size(460, 240)", "size(640, 480)", 1),
    )?;
    write(
        "Cargo.toml",
        &manifest.replacen(
            "edition = ",
            "description = \"Opens a text file and says how large it is\"\n\
             authors = [\"Jane Doe <jane.doe@example.com>\"]\n\
             license = \"Apache-2.0\"\n\
             edition = ",
            1,
        ),
    )
}

/// Makes the project named on the command line.
fn main() {
    let Some(folder) = std::env::args().nth(1) else {
        eprintln!("usage: flatpak_sample <new folder>");
        std::process::exit(2);
    };

    if let Err(error) = make(Path::new(&folder)) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
