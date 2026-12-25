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

//! Tests for the backend choice (issue #224): reading and writing the backend feature of a
//! project's `Cargo.toml`, the code a new project gets, and when SDL3 is unavailable.  Building
//! with the other backend from the window is in `build_run.rs`.

use std::fs;

use chassis::app;
use chassis::build::backend::{self, Backend};
use chassis::commands::{Command, CommandContext, MENUS, MenuEntry, TOOLBAR};
use chassis::project::io::{PUSHROD_VERSION, manifest_text};
use chassis::project::{Package, Template, new_project, new_project_from, open_project};
use tempfile::TempDir;

/// A manifest that can choose its backend, with a comment and another default feature to keep.
const CHOOSING: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n\n\
                        # Pick the backend here.\n[features]\n\
                        default = [\"sdl2\", \"logging\"] # the defaults\n\
                        logging = []\nsdl2 = [\"dep:pushrod-sdl2\"]\nsdl3 = [\"dep:pushrod-sdl3\"]\n";

/// A manifest made before the backend choice: SDL2 only.
const FIXED: &str = "[package]\nname = \"old\"\nversion = \"0.1.0\"\n\n\
                     [dependencies]\npushrod-sdl2 = \"1.0.0\"\n";

#[test]
fn every_backend_has_its_name_feature_and_crate() {
    assert_eq!(Backend::ALL, [Backend::Sdl2, Backend::Sdl3]);
    assert_eq!(Backend::default(), Backend::Sdl2);

    let names: Vec<_> = Backend::ALL
        .iter()
        .map(|b| (b.label(), b.feature(), b.package()))
        .collect();

    assert_eq!(
        names,
        [
            ("SDL2", "sdl2", "pushrod-sdl2"),
            ("SDL3", "sdl3", "pushrod-sdl3"),
        ]
    );
}

#[test]
fn the_manifest_says_which_backend_is_chosen() {
    assert_eq!(
        Package::parse(CHOOSING).unwrap().backend,
        Some(Backend::Sdl2)
    );
    assert_eq!(
        Package::parse(&CHOOSING.replace("\"sdl2\", \"logging\"", "\"sdl3\""))
            .unwrap()
            .backend,
        Some(Backend::Sdl3)
    );
    // Without a default, the code's fallback is SDL2.
    assert_eq!(
        Package::parse(&CHOOSING.replace("default = [\"sdl2\", \"logging\"]", ""))
            .unwrap()
            .backend,
        Some(Backend::Sdl2)
    );
    assert_eq!(Package::parse(FIXED).unwrap().backend, None);
    // Both features are needed to choose.
    assert_eq!(
        Package::parse(&CHOOSING.replace("sdl3 = [\"dep:pushrod-sdl3\"]\n", ""))
            .unwrap()
            .backend,
        None
    );
}

#[test]
fn setting_the_backend_changes_only_the_default_feature() {
    let sdl3 = backend::set_feature(CHOOSING, Backend::Sdl3).unwrap();

    assert_eq!(
        sdl3,
        CHOOSING.replace(
            "default = [\"sdl2\", \"logging\"]",
            "default = [\"sdl3\", \"logging\"]"
        )
    );
    assert_eq!(Package::parse(&sdl3).unwrap().backend, Some(Backend::Sdl3));

    let back = backend::set_feature(&sdl3, Backend::Sdl2).unwrap();

    assert_eq!(Package::parse(&back).unwrap().backend, Some(Backend::Sdl2));
    assert!(back.contains("default = [\"sdl2\", \"logging\"]"), "{back}");
    assert!(back.contains("# Pick the backend here."), "{back}");
}

#[test]
fn setting_the_backend_adds_a_missing_default() {
    let text = CHOOSING.replace("default = [\"sdl2\", \"logging\"] # the defaults\n", "");
    let sdl3 = backend::set_feature(&text, Backend::Sdl3).unwrap();

    assert!(sdl3.contains("default = [\"sdl3\"]"), "{sdl3}");
}

#[test]
fn a_manifest_without_the_features_cannot_be_set() {
    let error = backend::set_feature(FIXED, Backend::Sdl3).unwrap_err();

    assert!(
        error.to_string().contains("no sdl2 and sdl3 features"),
        "{error}"
    );
    assert!(backend::set_feature("not = [toml", Backend::Sdl2).is_err());
}

#[test]
fn sdl3_is_unavailable_only_without_the_features() {
    let fixed = Package::parse(FIXED).unwrap();
    let choosing = Package::parse(CHOOSING).unwrap();
    let reason = backend::unavailable(&fixed, Backend::Sdl3).expect("a reason");

    assert!(reason.starts_with("old cannot run on SDL3"), "{reason}");
    assert!(reason.contains("pushrod_sdl2"), "{reason}");
    assert_eq!(backend::unavailable(&fixed, Backend::Sdl2), None);

    for b in Backend::ALL {
        assert_eq!(backend::unavailable(&choosing, b), None, "{b:?}");
    }
}

#[test]
fn a_new_project_can_choose_and_starts_on_sdl2() {
    let manifest = manifest_text("demo");

    for line in [
        format!("pushrod-sdl2 = {{ version = \"{PUSHROD_VERSION}\", optional = true }}"),
        format!("pushrod-sdl3 = {{ version = \"{PUSHROD_VERSION}\", optional = true }}"),
        "default = [\"sdl2\"]".to_string(),
        "sdl2 = [\"dep:pushrod-sdl2\"]".to_string(),
        "sdl3 = [\"dep:pushrod-sdl3\"]".to_string(),
    ] {
        assert!(manifest.contains(&line), "{line}\n{manifest}");
    }

    let package = Package::parse(&manifest).unwrap();

    assert_eq!(package.backend, Some(Backend::Sdl2));
    assert_eq!(package.resources.as_deref(), Some("demo.prsc"));
}

#[test]
fn every_template_picks_the_backend_by_the_feature() {
    for template in Template::ALL {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("demo");

        new_project_from(&root, &app::registry(), template).unwrap();

        let main = fs::read_to_string(root.join("src/main.rs")).unwrap();
        let code = if template == Template::Windows {
            fs::read_to_string(root.join("src/generated/windows.rs")).unwrap()
        } else {
            main.clone()
        };

        assert!(!main.contains("pushrod_sdl2::"), "{template:?}:\n{main}");
        assert!(
            code.contains(backend::SELECT_SOURCE),
            "{template:?}:\n{code}"
        );
    }
}

#[test]
fn generated_windows_of_a_project_without_the_features_stay_on_sdl2() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("demo");

    new_project_from(&root, &app::registry(), Template::Windows).unwrap();

    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let manifest: String = manifest
        .lines()
        .filter(|line| {
            !["pushrod-sdl3", "sdl2 =", "sdl3 =", "default ="]
                .iter()
                .any(|start| line.starts_with(start))
        })
        .map(|line| format!("{line}\n"))
        .collect();

    fs::write(root.join("Cargo.toml"), manifest).unwrap();

    let project = open_project(&root).unwrap();
    let source = chassis::project::windows::windows_source(&project)
        .unwrap()
        .unwrap();

    assert_eq!(project.package().backend, None);
    assert!(source.contains(backend::SDL2_SOURCE), "{source}");
    assert!(!source.contains("feature = \"sdl3\""), "{source}");
}

#[test]
fn a_project_saves_its_backend() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("demo");
    let mut project = new_project(&root, &app::registry()).unwrap();

    project.set_backend(Backend::Sdl3).unwrap();
    assert_eq!(project.package().backend, Some(Backend::Sdl3));

    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();

    assert!(manifest.contains("default = [\"sdl3\"]"), "{manifest}");
    assert_eq!(
        open_project(&root).unwrap().package().backend,
        Some(Backend::Sdl3)
    );
}

#[test]
fn the_choice_is_next_to_run_and_in_the_run_menu() {
    let run_group = TOOLBAR.last().unwrap();

    assert_eq!(
        *run_group,
        [Command::Run, Command::BackendSdl2, Command::BackendSdl3]
    );

    let run_menu = MENUS.iter().find(|(title, _)| *title == "Run").unwrap().1;

    assert!(run_menu.contains(&MenuEntry::Item(Command::BackendSdl2)));
    assert!(run_menu.contains(&MenuEntry::Item(Command::BackendSdl3)));
    assert_eq!(Command::BackendSdl3.label(), "SDL3");
    assert_eq!(Command::BackendSdl3.backend(), Some(Backend::Sdl3));
    assert_eq!(Command::Run.backend(), None);
}

#[test]
fn the_project_backend_is_the_checked_one() {
    let open = CommandContext {
        project_open: true,
        backend: Some(Backend::Sdl3),
        ..CommandContext::default()
    };

    assert_eq!(Command::BackendSdl3.checked(&open), Some(true));
    assert_eq!(Command::BackendSdl2.checked(&open), Some(false));
    assert_eq!(Command::Run.checked(&open), None);
    assert_eq!(
        Command::BackendSdl2.checked(&CommandContext::default()),
        None
    );
    assert!(Command::BackendSdl3.applies(&open));
    assert!(!Command::BackendSdl3.applies(&CommandContext {
        running: true,
        ..open
    }));
    assert!(!Command::BackendSdl3.applies(&CommandContext::default()));
}
