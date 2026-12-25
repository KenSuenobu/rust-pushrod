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

//! Tests for packaging a project as a Flatpak (issue #490): its settings, the files generated,
//! the permissions and their reasons, the command line, and the window's commands.

use std::fs;
use std::path::Path;

use chassis::app;
use chassis::cli;
use chassis::package::flatpak::{self, MARKER, NO_FILES_WARNING};
use chassis::project::io::manifest_text;
use chassis::project::settings::FilesystemAccess;
use chassis::project::{Package, Project, Template, new_project_from, open_project};
use tempfile::TempDir;

/// The home folder's standard reason.
const HOME_REASON: &str = "The file chooser opens and saves files in the home folder";

/// Creates an empty project in a new folder named `tip-calculator`.
fn project() -> (TempDir, Project) {
    let dir = TempDir::new().unwrap();
    let project = new_project_from(
        dir.path().join("tip-calculator"),
        &app::registry(),
        Template::Empty,
    )
    .unwrap();

    (dir, project)
}

/// Adds lines to the project's `[package]` and to its Flatpak settings, and opens it again.
fn change(project: &Project, package: &str, settings: &str) -> Project {
    let path = project.root().join("Cargo.toml");
    let text = fs::read_to_string(&path).unwrap().replacen(
        "[package]\n",
        &format!("[package]\n{package}"),
        1,
    );

    fs::write(
        &path,
        format!("{text}\n[package.metadata.chassis.flatpak]\n{settings}"),
    )
    .unwrap();
    open_project(project.root()).unwrap()
}

/// Adds a handler that opens a file.
fn open_a_file(project: &Project) {
    fs::write(
        project.root().join("src/files.rs"),
        "fn open(ui: &mut Ui<AppState>) {\n    \
         ui.file_chooser(FileChooserMode::Open, \".\", \"*\", |_, _, _| {});\n}\n",
    )
    .unwrap();
}

/// Writes the project's packaging files, and returns those ending in an extension.
fn written(project: &Project, extension: &str) -> String {
    flatpak::prepare(project).unwrap().write(project).unwrap();

    let id = flatpak::prepare(project).unwrap().app_id;

    fs::read_to_string(
        project
            .root()
            .join(flatpak::FOLDER)
            .join(format!("{id}.{extension}")),
    )
    .unwrap()
}

/// Returns the permissions as Flatpak writes them.
fn arguments(project: &Project) -> Vec<String> {
    flatpak::prepare(project)
        .unwrap()
        .permissions
        .into_iter()
        .filter_map(|permission| permission.argument)
        .collect()
}

/// Runs the command line, returning the exit code, output, and errors.
fn run(args: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = cli::run(args, &app::registry(), &mut out, &mut err);

    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn a_new_project_sees_the_home_folder_and_no_network() {
    let (_dir, project) = project();

    assert_eq!(
        arguments(&project),
        [
            "--socket=wayland",
            "--socket=fallback-x11",
            "--share=ipc",
            "--device=dri",
            "--filesystem=home",
        ]
    );

    for permission in flatpak::prepare(&project).unwrap().permissions {
        assert!(!permission.reason.is_empty(), "{permission}");
    }
}

#[test]
fn the_choice_and_its_reason_are_in_the_manifest_and_the_description() {
    let (_dir, mut project) = project();
    let folders = vec!["xdg-documents".to_string(), "xdg-pictures:ro".to_string()];

    for (access, reason, wanted, described) in [
        (
            FilesystemAccess::Home,
            "",
            vec!["--filesystem=home"],
            "the home folder",
        ),
        (
            FilesystemAccess::Host,
            "Edits system files",
            vec!["--filesystem=host"],
            "the whole system",
        ),
        (
            FilesystemAccess::Folders(folders),
            "Puts <photos> in reports",
            vec!["--filesystem=xdg-documents", "--filesystem=xdg-pictures:ro"],
            "xdg-documents, xdg-pictures:ro",
        ),
        (FilesystemAccess::None, "", vec![], "none of your files"),
    ] {
        project.set_filesystem(access.clone(), reason).unwrap();

        // Read again, so the saved setting is what is checked.
        let project = open_project(project.root()).unwrap();
        let reason = project.package().flatpak.justification();
        let manifest = written(&project, "yml");
        let metainfo = written(&project, "metainfo.xml");

        assert_eq!(project.package().flatpak.filesystem, access);
        assert!(!reason.is_empty());
        assert_eq!(
            manifest.matches("--filesystem=").count(),
            wanted.len(),
            "{manifest}"
        );

        for argument in &wanted {
            assert!(
                manifest.contains(&format!("  # {reason}\n  - \"{argument}\"\n")),
                "{manifest}"
            );
        }

        assert!(manifest.contains(&reason), "{manifest}");

        let escaped = reason.replace('<', "&lt;").replace('>', "&gt;");

        assert!(
            metainfo.contains(&format!(
                "<p>Filesystem access: {described}. {escaped}.</p>"
            )),
            "{metainfo}"
        );
    }
}

#[test]
fn the_default_choice_leaves_the_manifest_as_it_was() {
    let (_dir, mut project) = project();
    let path = project.root().join("Cargo.toml");
    let before = fs::read_to_string(&path).unwrap();

    project
        .set_filesystem(FilesystemAccess::Host, "Edits system files")
        .unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains(
        "[package.metadata.chassis.flatpak]\nfilesystem = \"host\"\n\
         reason = \"Edits system files\"\n"
    ));

    project
        .set_filesystem(FilesystemAccess::Home, HOME_REASON)
        .unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn broad_and_unusual_choices_need_a_reason() {
    let (_dir, mut project) = project();
    let documents = || FilesystemAccess::Folders(vec!["xdg-documents".to_string()]);

    for (access, reason, wanted) in [
        (FilesystemAccess::Host, " ", "Say why"),
        (documents(), "", "Say why"),
        (
            documents(),
            "See https://example.com/",
            "can't hold a web address",
        ),
        (
            FilesystemAccess::Folders(Vec::new()),
            "Reports",
            "Name the folders",
        ),
    ] {
        let error = project.set_filesystem(access, reason).unwrap_err();

        assert!(error.to_string().contains(wanted), "{error}");
    }

    for folder in [
        "/etc",
        "documents",
        "xdg-documents/../..",
        "xdg-documents:rw;home",
    ] {
        let access = FilesystemAccess::Folders(vec![folder.to_string()]);
        let error = project.set_filesystem(access, "Reports").unwrap_err();

        assert!(error.to_string().contains("is not a folder"), "{error}");
    }

    // Edited by hand, the project still opens; it is packaging that is refused.
    let project = change(&project, "", "filesystem = \"host\"\n");
    let error = flatpak::prepare(&project).unwrap_err();

    assert!(error.to_string().contains("Say why"), "{error}");
}

#[test]
fn settings_of_the_wrong_kind_are_refused() {
    let start = manifest_text("demo");

    for (setting, wanted) in [
        ("filesystem = \"all\"", "filesystem must be"),
        ("filesystem = [1]", "filesystem must be"),
        ("reason = 1", "reason must be text"),
        ("network = \"yes\"", "network must be true or false"),
    ] {
        let text = format!("{start}\n[package.metadata.chassis.flatpak]\n{setting}\n");
        let error = Package::parse(&text).unwrap_err();

        assert!(error.to_string().contains(wanted), "{error}");
    }

    let error = Package::parse(&format!("{start}flatpak = true\n")).unwrap_err();

    assert!(error.to_string().contains("must be a table"), "{error}");
}

#[test]
fn no_access_warns_only_when_the_project_opens_files() {
    let (_dir, mut project) = project();
    let warned = |project: &Project| {
        flatpak::prepare(project)
            .unwrap()
            .warnings
            .contains(&NO_FILES_WARNING.to_string())
    };

    project.set_filesystem(FilesystemAccess::None, "").unwrap();

    // A comment or a string does not open a file.
    fs::write(
        project.root().join("src/notes.rs"),
        "// ui.file_chooser(..)\nconst A: &str = \"file_chooser\";\n",
    )
    .unwrap();
    assert!(!flatpak::opens_files(&project));
    assert!(!warned(&project));

    open_a_file(&project);
    assert!(flatpak::opens_files(&project));
    assert!(warned(&project));

    project.set_filesystem(FilesystemAccess::Home, "").unwrap();
    assert!(!warned(&project));
}

#[test]
fn the_network_is_shared_only_when_the_project_uses_it() {
    let network = "--share=network".to_string();
    let (_dir, by_code) = project();

    assert!(!arguments(&by_code).contains(&network));
    fs::write(
        by_code.root().join("src/net.rs"),
        "use std::net::TcpStream;\n",
    )
    .unwrap();
    assert!(arguments(&by_code).contains(&network));

    // The setting decides over what the code says.
    let off = change(&by_code, "", "network = false\n");

    assert!(!arguments(&off).contains(&network));

    let (_dir, by_crate) = project();
    let path = by_crate.root().join("Cargo.toml");
    let text = fs::read_to_string(&path).unwrap().replace(
        "[dependencies]\n",
        "[dependencies]\nhttp = { package = \"ureq\", version = \"3\" }\n",
    );

    fs::write(&path, text).unwrap();

    let report = flatpak::prepare(&open_project(by_crate.root()).unwrap())
        .unwrap()
        .report();

    assert!(
        report
            .iter()
            .any(|(line, _)| line
                == "--share=network: The application uses the network through ureq"),
        "{report:?}"
    );

    let (_dir, by_setting) = project();

    assert!(arguments(&change(&by_setting, "", "network = true\n")).contains(&network));
}

#[test]
fn single_instance_sockets_need_no_permission() {
    let (_dir, project) = project();
    let before = arguments(&project);

    fs::write(
        project.root().join("src/instance.rs"),
        "use std::os::unix::net::UnixListener;\n",
    )
    .unwrap();

    let flatpak = flatpak::prepare(&project).unwrap();

    assert_eq!(arguments(&project), before);
    assert!(flatpak.permissions.iter().any(|permission| {
        permission.argument.is_none()
            && permission
                .reason
                .contains("$XDG_RUNTIME_DIR/app/com.example.tip_calculator")
    }));
}

#[test]
fn the_files_come_from_the_projects_metadata() {
    let (_dir, project) = project();
    let project = change(
        &project,
        "description = \"Splits a bill & adds a tip. Works offline.\"\n\
         license = \"MIT/Apache-2.0\"\n\
         authors = [\"Jane Doe <jane.doe@example.com>\"]\n\
         repository = \"https://github.com/janedoe/tips\"\n",
        "",
    );
    let id = "io.github.janedoe.tip_calculator";
    let manifest = written(&project, "yml");
    let desktop = written(&project, "desktop");
    let metainfo = written(&project, "metainfo.xml");

    for line in [
        format!("id: {id}\n"),
        "runtime: org.freedesktop.Platform\n".to_string(),
        "command: \"tip-calculator\"\n".to_string(),
        "      - cargo-sources.json\n".to_string(),
        "name: sdl2-ttf\n".to_string(),
        "'/app/bin/tip-calculator'".to_string(),
        format!("/app/share/icons/hicolor/scalable/apps/{id}.svg"),
    ] {
        assert!(manifest.contains(&line), "{line}: {manifest}");
    }

    for line in [
        "[Desktop Entry]\n".to_string(),
        "Name=Tip Calculator\n".to_string(),
        "Comment=Splits a bill & adds a tip\n".to_string(),
        "Exec=tip-calculator\n".to_string(),
        format!("Icon={id}\n"),
    ] {
        assert!(desktop.contains(&line), "{line}: {desktop}");
    }

    for line in [
        format!("<id>{id}</id>"),
        "<name>Tip Calculator</name>".to_string(),
        "<summary>Splits a bill &amp; adds a tip</summary>".to_string(),
        "<project_license>MIT OR Apache-2.0</project_license>".to_string(),
        "<developer id=\"io.github.janedoe\">\n    <name>Jane Doe</name>".to_string(),
        "<p>Splits a bill &amp; adds a tip. Works offline.</p>".to_string(),
        format!("<launchable type=\"desktop-id\">{id}.desktop</launchable>"),
        "<url type=\"homepage\">https://github.com/janedoe/tips</url>".to_string(),
        "<release version=\"0.1.0\" date=\"".to_string(),
    ] {
        assert!(metainfo.contains(&line), "{line}: {metainfo}");
    }

    assert!(!metainfo.contains("jane.doe@"), "no e-mail address");
}

#[test]
fn what_was_made_up_is_reported() {
    let (_dir, project) = project();
    let warnings = flatpak::prepare(&project).unwrap().warnings.join("\n");

    for text in [
        "com.example.tip_calculator",
        "description",
        "license",
        "homepage",
        "icon",
    ] {
        assert!(warnings.contains(text), "{text}: {warnings}");
    }
}

#[test]
fn the_sdl3_backend_needs_no_extra_libraries() {
    let (_dir, mut project) = project();

    assert!(written(&project, "yml").contains("SDL2_ttf-"));
    project
        .set_backend(chassis::build::backend::Backend::Sdl3)
        .unwrap();
    assert!(!written(&project, "yml").contains("SDL2_ttf-"));
}

#[test]
fn settings_choose_the_id_the_name_and_the_icon() {
    let (_dir, project) = project();
    let project = change(
        &project,
        "",
        "app_id = \"com.example.Tips\"\nname = \"Tips\"\nicon = \"logo.png\"\n",
    );
    let error = flatpak::prepare(&project).unwrap_err();

    assert!(error.to_string().contains("logo.png"), "{error}");

    // The start of a PNG, with its sides.
    let png = |width: u32, height: u32| {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();

        bytes.extend(width.to_be_bytes());
        bytes.extend(height.to_be_bytes());
        bytes
    };

    for wrong in [png(128, 64), png(100, 100), b"GIF89a".to_vec()] {
        fs::write(project.root().join("logo.png"), wrong).unwrap();
        assert!(flatpak::prepare(&project).is_err());
    }

    fs::write(project.root().join("logo.png"), png(128, 128)).unwrap();

    assert!(written(&project, "desktop").contains("Name=Tips\n"));
    assert!(
        written(&project, "yml")
            .contains("/app/share/icons/hicolor/128x128/apps/com.example.Tips.png")
    );
    assert_eq!(
        fs::read(
            project
                .root()
                .join("packaging/flatpak/com.example.Tips.png")
        )
        .unwrap(),
        png(128, 128)
    );
}

#[test]
fn a_project_that_cannot_be_packaged_says_why() {
    for (package, dependency, settings, wanted) in [
        ("", "", "app_id = \"tips\"\n", "is not an application ID"),
        (
            "description = \"See https://example.com/\"\n",
            "",
            "",
            "description holds a web address",
        ),
        (
            "",
            "shared = { path = \"../shared\" }\n",
            "",
            "`shared` comes from outside",
        ),
        (
            "",
            "shared = { workspace = true }\n",
            "",
            "`shared` comes from outside",
        ),
    ] {
        let (_dir, project) = project();
        let path = project.root().join("Cargo.toml");
        let text = fs::read_to_string(&path)
            .unwrap()
            .replace("[dependencies]\n", &format!("[dependencies]\n{dependency}"));

        fs::write(&path, text).unwrap();

        let project = change(&project, package, settings);
        let error = flatpak::prepare(&project).unwrap_err();

        assert!(error.to_string().contains(wanted), "{error}");
    }
}

#[test]
fn a_file_the_developer_wrote_is_never_replaced() {
    let (_dir, project) = project();
    let first = written(&project, "yml");
    let manifest = project
        .root()
        .join("packaging/flatpak/com.example.tip_calculator.yml");

    assert!(first.contains(MARKER));

    // Packaging again changes nothing.
    assert_eq!(written(&project, "yml"), first);

    fs::write(&manifest, "id: mine\n").unwrap();

    let error = flatpak::prepare(&project)
        .unwrap()
        .write(&project)
        .unwrap_err();

    assert!(error.to_string().contains("refused to write"), "{error}");
    assert_eq!(fs::read_to_string(&manifest).unwrap(), "id: mine\n");
}

#[test]
fn an_icon_the_developer_drew_is_never_replaced_by_the_plain_one() {
    let (_dir, project) = project();
    let rel = "packaging/flatpak/com.example.tip_calculator.svg";
    let icon = project.root().join(rel);
    let plain = written(&project, "svg");

    // The plain icon is written again, also after Git changed its line endings.
    fs::write(&icon, plain.replace('\n', "\r\n")).unwrap();
    assert_eq!(written(&project, "svg"), plain);

    let drawn = plain.replace("#3b6ea5", "#a53b3b");

    fs::write(&icon, &drawn).unwrap();

    let error = flatpak::prepare(&project)
        .unwrap()
        .write(&project)
        .unwrap_err();

    assert!(error.to_string().contains("set icon in"), "{error}");
    assert_eq!(fs::read_to_string(&icon).unwrap(), drawn);

    // Doing what the message says keeps the drawing.
    let project = change(&project, "", &format!("icon = \"{rel}\"\n"));

    assert_eq!(written(&project, "svg"), drawn);

    // The copy of an icon kept elsewhere follows it.
    let path = project.root().join("Cargo.toml");
    let text = fs::read_to_string(&path).unwrap().replace(rel, "logo.svg");

    fs::write(&path, text).unwrap();

    for logo in ["<svg/>\n", "<svg></svg>\n"] {
        fs::write(project.root().join("logo.svg"), logo).unwrap();
        assert_eq!(written(&project, "svg"), logo);
    }
}

#[test]
fn settings_edited_while_the_project_is_open_are_used() {
    let (_dir, project) = project();

    assert!(written(&project, "metainfo.xml").contains("version=\"0.1.0\""));

    let path = project.root().join("Cargo.toml");
    let text = fs::read_to_string(&path).unwrap().replacen(
        "version = \"0.1.0\"",
        "version = \"0.2.0\"",
        1,
    );

    fs::write(
        &path,
        format!(
            "{text}\n[package.metadata.chassis.flatpak]\napp_id = \"com.example.Tips\"\n\
             name = \"Tips\"\nicon = \"logo.svg\"\nnetwork = true\nfilesystem = \"none\"\n"
        ),
    )
    .unwrap();
    fs::write(project.root().join("logo.svg"), "<svg/>\n").unwrap();

    // The project is the one opened before the edit.
    let metainfo = written(&project, "metainfo.xml");
    let arguments = arguments(&project);

    for text in [
        "<id>com.example.Tips</id>",
        "<name>Tips</name>",
        "<release version=\"0.2.0\"",
        "none of your files",
    ] {
        assert!(metainfo.contains(text), "{text}: {metainfo}");
    }

    assert_eq!(written(&project, "svg"), "<svg/>\n");
    assert!(arguments.contains(&"--share=network".to_string()));
    assert!(!arguments.iter().any(|a| a.starts_with("--filesystem")));
}

#[test]
fn the_steps_build_the_bundle_from_the_files() {
    let (_dir, project) = project();
    let flatpak = flatpak::prepare(&project).unwrap();
    let steps: Vec<String> = flatpak.steps().iter().map(ToString::to_string).collect();

    assert_eq!(steps[0], "cargo fetch");
    assert_eq!(
        steps[1],
        "flatpak-cargo-generator.py Cargo.lock -o packaging/flatpak/cargo-sources.json"
    );
    assert!(steps[3].ends_with(" packaging/flatpak/com.example.tip_calculator.yml"));
    assert!(steps[4].ends_with(
        " target/flatpak/repo target/flatpak/com.example.tip_calculator.flatpak \
         com.example.tip_calculator"
    ));
    assert_eq!(
        flatpak.bundle(),
        Path::new("target/flatpak/com.example.tip_calculator.flatpak")
    );
}

#[test]
fn doctor_lists_the_permissions_and_writes_nothing() {
    let (_dir, project) = project();
    let path = project.root().to_str().unwrap();
    let (code, out, err) = run(&["chassis", "doctor", path]);

    assert_eq!(code, 0);
    assert!(
        out.contains(&format!("--filesystem=home: {HOME_REASON}\n")),
        "{out}"
    );
    assert!(err.contains("warning: "), "{err}");
    assert!(!project.root().join("packaging").exists());

    change(&project, "", "filesystem = \"host\"\n");

    let (code, _, err) = run(&["chassis", "doctor", path]);

    assert_eq!(code, 1);
    assert!(err.contains("Say why"), "{err}");
}

#[test]
fn the_command_line_writes_the_files() {
    let (_dir, project) = project();
    let path = project.root().to_str().unwrap();
    let (code, out, _) = run(&["chassis", "package", "flatpak", path, "--files-only"]);

    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("com.example.tip_calculator.metainfo.xml"),
        "{out}"
    );
    assert!(project.root().join("packaging/flatpak").is_dir());
    assert_eq!(run(&["chassis", "package", "snap", path]).0, 2);

    change(&project, "", "filesystem = \"host\"\n");
    assert_eq!(
        run(&["chassis", "package", "flatpak", path, "--files-only"]).0,
        2
    );
}

/// The window's commands, with programs that stand in for Flatpak's.
#[cfg(unix)]
mod window {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    use chassis::app::{ChassisState, Command, WINDOW_H, WINDOW_W};
    use chassis::build::Phase;
    use pushrod::backend::headless::HeadlessBackend;
    use pushrod::engine::Engine;
    use pushrod::geometry::size;
    use pushrod_extra_widgets::log_view::LogView;

    use super::*;

    /// The window with a project open.
    struct Window {
        engine: Engine<ChassisState>,
        state: ChassisState,
        dir: TempDir,
    }

    impl Window {
        /// Opens a new project.
        fn open() -> Self {
            let (dir, project) = project();
            let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
            let mut state = app::build(&mut engine);

            app::set_project(&mut state, &mut engine, project);

            let mut window = Self { engine, state, dir };

            window.settle();
            window
        }

        /// Makes programs that print their arguments, and fail when named in `failing`.
        fn stand_ins(&mut self, failing: &str) {
            let tools = self.dir.path().join("tools");

            fs::create_dir_all(&tools).unwrap();

            for name in [
                "cargo",
                "flatpak-cargo-generator.py",
                "flatpak",
                "flatpak-builder",
            ] {
                let path = tools.join(name);
                let code = i32::from(name == failing);

                fs::write(
                    &path,
                    format!("#!/bin/sh\necho \"ran {name} $1\"\nexit {code}\n"),
                )
                .unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }

            self.state.build.cargo = tools.join("cargo");
            self.state.build.package_tools = Some(tools);
        }

        /// Draws and runs a few frames.
        fn settle(&mut self) {
            let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

            for _ in 0..3 {
                self.engine.widgets().draw_loop(&mut backend);
                self.engine.advance(Instant::now(), &mut self.state);
            }
        }

        /// Runs a command, and waits until nothing is running.
        fn run(&mut self, command: Command) {
            let action = self.state.action(command).unwrap();
            let start = Instant::now();

            assert!(self.engine.trigger_action(action), "{command:?}");
            self.settle();

            while self.state.build.phase != Phase::Idle {
                assert!(start.elapsed() < Duration::from_secs(60), "timed out");
                std::thread::sleep(Duration::from_millis(10));
                self.settle();
            }
        }

        /// Returns the output panel's lines.
        fn log(&mut self) -> String {
            let log = self
                .engine
                .widgets()
                .get_as::<LogView>(self.state.ids.output.log)
                .unwrap();
            let first = log.first_number();

            (first..first + log.len() as u64)
                .filter_map(|n| log.get_line(n))
                .map(|(text, _)| format!("{text}\n"))
                .collect()
        }
    }

    #[test]
    fn package_writes_the_files_and_runs_each_step() {
        let mut window = Window::open();

        window.stand_ins("");
        window.run(Command::PackageFlatpak);

        let log = window.log();

        for line in [
            "--filesystem=home: ",
            "ran cargo fetch",
            "ran flatpak-cargo-generator.py Cargo.lock",
            "ran flatpak remote-add",
            "ran flatpak-builder --user",
            "ran flatpak build-bundle",
        ] {
            assert!(log.contains(line), "{line}: {log}");
        }

        assert_eq!(
            window.state.message,
            "Packaged tip-calculator: target/flatpak/com.example.tip_calculator.flatpak"
        );
        assert!(
            window
                .dir
                .path()
                .join("tip-calculator/packaging/flatpak/com.example.tip_calculator.yml")
                .is_file()
        );
    }

    #[test]
    fn package_stops_at_the_first_failure_and_names_a_missing_program() {
        let mut window = Window::open();

        window.stand_ins("flatpak-builder");
        window.run(Command::PackageFlatpak);
        assert!(!window.log().contains("ran flatpak build-bundle"));
        assert!(
            window.state.message.contains("flatpak-builder failed"),
            "{}",
            window.state.message
        );

        let generator = window.dir.path().join("tools/flatpak-cargo-generator.py");

        fs::remove_file(generator).unwrap();
        window.run(Command::PackageFlatpak);
        assert!(
            window
                .state
                .message
                .contains("flatpak-cargo-generator.py was not found: download it"),
            "{}",
            window.state.message
        );
    }

    #[test]
    fn checking_the_permissions_lists_them_and_writes_nothing() {
        let mut window = Window::open();

        window.run(Command::FlatpakPermissions);

        let log = window.log();

        assert!(log.contains("--device=dri: "), "{log}");
        assert!(log.contains("warning: "), "{log}");
        assert!(window.state.message.contains("permissions are listed"));
        assert!(!window.dir.path().join("tip-calculator/packaging").exists());
    }
}
