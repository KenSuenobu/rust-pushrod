// The devtools feature of a Chassis project: a new project declares it and starts Pushrod's
// devtools agent in debug builds that have it, and Run, Build, and the IDE's debug
// configurations turn it on.  Release builds and packaging never ask for it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use chassis::app;
use chassis::build::cargo_build_args;
use chassis::debug::Debugger;
use chassis::debug::ide_config::{Target, launch_entry, run_configuration};
use chassis::project::devtools::{FEATURE, START_SOURCE, has_feature, with_feature};
use chassis::project::io::manifest_text;
use chassis::project::{Package, Template, new_project_from};
use serde_json::{Value, json};
use tempfile::TempDir;
use toml_edit::DocumentMut;

/// What only the agent's code has: the name of its threads and socket, the file it writes, and
/// its module's path in a symbol name (`pushrod::devtools`, mangled).
const AGENT_MARKERS: [&str; 3] = ["pushrod-devtools", "devtools.json", "7pushrod8devtools"];

/// The manifest of a project made before Chassis had the feature.
const OLD_MANIFEST: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n\n\
                            [dependencies]\npushrod = \"1.2.2\"\n\n\
                            [features]\ndefault = [\"sdl2\"]\nsdl2 = []\nsdl3 = []\n";

#[test]
fn a_new_project_has_the_feature_off_by_default() {
    let doc: DocumentMut = manifest_text("demo").parse().unwrap();
    let features = doc["features"].as_table().unwrap();
    let of = |name: &str| -> Vec<String> {
        features[name]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap().to_string())
            .collect()
    };

    assert_eq!(FEATURE, "devtools");
    assert!(
        of("devtools").is_empty(),
        "Pushrod's feature is named by the build"
    );
    assert_eq!(of("default"), ["sdl2"], "a plain build has no agent");
    assert!(has_feature(&doc));
    assert!(Package::parse(&manifest_text("demo")).unwrap().devtools);
}

#[test]
fn a_project_made_before_the_feature_runs_without_it() {
    let doc: DocumentMut = OLD_MANIFEST.parse().unwrap();
    let no_features: DocumentMut = "[package]\nname = \"demo\"\n".parse().unwrap();

    // Cargo refuses `pushrod/devtools` for a package that doesn't depend on `pushrod`.
    let no_pushrod: DocumentMut = "[package]\nname = \"demo\"\n\n[features]\ndevtools = []\n"
        .parse()
        .unwrap();

    assert!(!has_feature(&doc));
    assert!(!has_feature(&no_features));
    assert!(!has_feature(&no_pushrod));
    assert!(!Package::parse(OLD_MANIFEST).unwrap().devtools);
    assert!(!Target::from_manifest(OLD_MANIFEST).unwrap().devtools);
}

#[test]
fn every_template_starts_the_agent_only_in_debug_builds_with_the_feature() {
    for template in Template::ALL {
        let main = template.main_text("demo");
        let start = main.find("fn main() {").unwrap();
        let body = &main[start..];

        assert!(
            body.contains(
                "    #[cfg(all(debug_assertions, feature = \"devtools\"))]\n    \
                 pushrod::devtools::start();\n"
            ),
            "{template:?}:\n{main}"
        );
        assert!(
            body["fn main() {\n".len()..].starts_with(START_SOURCE),
            "{template:?}: the agent starts first"
        );
        assert_eq!(
            main.matches("pushrod::devtools::start()").count(),
            1,
            "{template:?}"
        );
    }
}

#[test]
fn run_and_build_turn_the_feature_on_when_the_project_has_it() {
    assert_eq!(
        cargo_build_args(true),
        [
            "build",
            "--message-format=json",
            "--color=never",
            "--features=devtools,pushrod/devtools"
        ]
    );
    assert_eq!(
        cargo_build_args(false),
        ["build", "--message-format=json", "--color=never"]
    );
    assert_eq!(with_feature(vec!["build".to_string()], false), ["build"]);
}

#[test]
fn the_debug_configurations_build_with_the_feature() {
    let target = Target::from_manifest(&manifest_text("demo")).unwrap();

    assert!(target.devtools);
    assert_eq!(
        launch_entry(&target, Debugger::CodeLldb)["cargo"]["args"],
        json!([
            "build",
            "--bin=demo",
            "--package=demo",
            "--features=devtools,pushrod/devtools"
        ])
    );
    assert!(
        run_configuration(&target).contains(
            "value=\"run --package demo --bin demo --features=devtools,pushrod/devtools\""
        ),
        "{}",
        run_configuration(&target)
    );

    let old = Target::from_manifest(OLD_MANIFEST).unwrap();

    assert_eq!(
        launch_entry(&old, Debugger::CodeLldb)["cargo"]["args"],
        json!(["build", "--bin=demo", "--package=demo"])
    );
    assert!(run_configuration(&old).contains("value=\"run --package demo --bin demo\""));
}

/// Returns whether a file holds some text, as bytes.
fn file_contains(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

/// Builds a project with `cargo`, with the `devtools` feature, and returns its program.
fn build(root: &Path, target_dir: &Path, release: bool) -> PathBuf {
    let mut args = vec!["build", "--features", "devtools,pushrod/devtools"];

    if release {
        args.push("--release");
    }

    let output = Command::new(env!("CARGO"))
        .args(&args)
        .current_dir(root)
        .env("CARGO_TARGET_DIR", target_dir)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "cargo {args:?} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    target_dir
        .join(if release { "release" } else { "debug" })
        .join(format!("agent-check{}", std::env::consts::EXE_SUFFIX))
}

/// Builds a new project with this workspace's Pushrod in place of the published release, with
/// the `devtools` feature, for debugging and for release.  The debug build has the agent's code
/// and starts the agent; the release build has none of it.  Slow: CI runs it with
/// `cargo test -p pushrod-chassis --test devtools -- --ignored`.
#[test]
#[ignore = "builds a whole crate twice; run by hand with --ignored"]
fn a_debug_build_starts_the_agent_and_a_release_build_has_none_of_it() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("agent-check");

    new_project_from(&root, &app::registry(), Template::Empty).unwrap();

    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .unwrap();
    let mut manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();

    manifest.push_str(&format!(
        "\n[patch.crates-io]\n\
         pushrod = {{ path = {:?} }}\n\
         pushrod-widgets = {{ path = {:?} }}\n\
         pushrod-sdl2 = {{ path = {:?} }}\n\
         pushrod-sdl3 = {{ path = {:?} }}\n\
         \n[workspace]\n",
        workspace,
        workspace.join("pushrod-widgets"),
        workspace.join("pushrod-sdl2"),
        workspace.join("pushrod-sdl3"),
    ));
    std::fs::write(root.join("Cargo.toml"), manifest).unwrap();

    let target_dir = workspace.join("target/chassis-devtools-check");
    let debug = build(&root, &target_dir, false);
    let release = build(&root, &target_dir, true);
    let debug_bytes = std::fs::read(&debug).unwrap();
    let release_bytes = std::fs::read(&release).unwrap();

    // The symbol search: it finds the agent in the debug build, so it would find it in the
    // release build too.
    for marker in AGENT_MARKERS {
        assert!(
            file_contains(&debug_bytes, marker),
            "the debug build has no {marker}: the search proves nothing"
        );
        assert!(
            !file_contains(&release_bytes, marker),
            "the release build has agent code: {marker}"
        );
    }

    // The debug build starts the agent first thing, before it opens its window: the connection
    // file appears, naming this process.  The dummy video driver needs no display.
    let file = target_dir.join("chassis/devtools.json");
    let _ = std::fs::remove_file(&file);
    let mut application = Command::new(&debug)
        .current_dir(&root)
        .env("SDL_VIDEODRIVER", "dummy")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let pid = application.id();
    let started = Instant::now();
    let connection = loop {
        let read = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());

        if read.is_some() || started.elapsed() > Duration::from_secs(30) {
            break read;
        }

        std::thread::sleep(Duration::from_millis(50));
    };

    let _ = application.kill();
    let _ = application.wait();

    let connection = connection.expect("the debug build wrote target/chassis/devtools.json");

    assert_eq!(connection["pid"], json!(pid));
    assert_eq!(connection["token"].as_str().unwrap().len(), 32);
}
