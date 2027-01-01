// Chassis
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

//! # The devtools feature of a project
//!
//! Pushrod's devtools agent (`pushrod::devtools`) lets Chassis look into the application while
//! it runs.  It is for development only, so only the debug builds that Chassis or the IDE
//! starts have it:
//!
//! 1. The project's `Cargo.toml` has a feature of its own, off by default (see
//!    [`manifest_text`](super::io::manifest_text)):
//!
//!    ```toml
//!    [features]
//!    devtools = []
//!    ```
//!
//! 2. The project's `src/main.rs` starts the agent in debug builds with that feature
//!    ([`START_SOURCE`]).
//!
//! 3. **Run**, **Build**, and the debug configurations Chassis writes for the IDE
//!    ([`ide_config`](crate::debug::ide_config)) build with
//!    `--features=devtools,pushrod/devtools` when the manifest has the feature
//!    ([`has_feature`]): the project's feature, and Pushrod's, which holds the agent.
//!
//! `cargo build`, `cargo build --release`, and packaging build without either, so they have no
//! agent.  Pushrod also leaves the agent out of every build without debug assertions, so a
//! release build has none of its code even when both features are given.
//!
//! ```mermaid
//! flowchart LR
//!     run["Run, Build, IDE debug"] -->|"--features=devtools,pushrod/devtools"| debug["debug build: agent starts"]
//!     plain["cargo build, cargo build --release, packaging"] --> none["no agent"]
//! ```
//!
//! Pushrod's feature is named on the command line and not in the manifest, because Cargo
//! refuses a manifest that names a feature its dependency doesn't have, even one that is off:
//! the project would stop building with a Pushrod release from before the agent.  This way only
//! the builds that ask for the agent need a Pushrod that has it.
//!
//! A project made before Chassis had the feature has none of this, and runs as before.

use toml_edit::{DocumentMut, Item};

/// The name of the project's feature that starts Pushrod's devtools agent.
pub const FEATURE: &str = "devtools";

/// The feature of Pushrod that holds the agent, as a build names it.
pub const PUSHROD_FEATURE: &str = "pushrod/devtools";

/// The line of `[features]` in a new project's `Cargo.toml`, with its comment.
pub const FEATURE_SOURCE: &str = "# Development only: lets Chassis inspect the running application.  Run and the IDE's debug\n\
     # configurations build with `--features=devtools,pushrod/devtools`; other builds have no agent.\n\
     devtools = []\n";

/// The statement at the start of a new project's `main`, which starts the agent in debug builds
/// that have the feature.  Indented for the body of `main`, and ends with an empty line.
pub const START_SOURCE: &str = "    // Development only: lets Chassis inspect the running application.  Run and the IDE's debug\n    \
     // configurations build with the `devtools` feature; release builds never have the agent.\n    \
     #[cfg(all(debug_assertions, feature = \"devtools\"))]\n    \
     pushrod::devtools::start();\n\n";

/// Returns the generated `resource_file` function, which gives a project's code the resource
/// file: read from disk in debug builds, so an edit to a form reaches the application without a
/// rebuild, and the copy built into the program otherwise.  It calls
/// [`Resources::load_dev`](https://docs.rs/pushrod/latest/pushrod/resource/struct.Resources.html#method.load_dev),
/// which also honors `PUSHROD_RESOURCES`, logs a warning when the file is missing, and never
/// touches the disk in a release build.  The function needs the `RESOURCES` constant of the file
/// it is in.
///
/// # Arguments
///
/// * `file` - The resource file's path from the project's root, such as `demo.prsc`.
///
/// # Returns
///
/// The function's source, ending with an empty line.
pub fn loader_source(file: &str) -> String {
    format!(
        r#"/// The resource file's path from the project's directory.
const RESOURCE_FILE: &str = "{file}";

/// Returns the resource file.  A debug build reads it from the project directory, so an edit
/// reaches the running application without a rebuild (`PUSHROD_RESOURCES` names another file),
/// and uses the built-in copy when the file is missing.  A release build uses the built-in copy.
fn resource_file() -> Result<FormFile, String> {{
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(RESOURCE_FILE);
    let (resources, _) = pushrod::resource::Resources::load_dev(path, RESOURCES)
        .map_err(|error| error.to_string())?;

    resources
        .iter()
        .next()
        .map(|set| set.file().clone())
        .ok_or_else(|| "no resource set".to_string())
}}

"#
    )
}

/// Returns whether a manifest has the project's devtools feature, and the `pushrod` dependency
/// whose feature the build names with it.
///
/// # Arguments
///
/// * `doc` - The parsed `Cargo.toml`.
///
/// # Returns
///
/// `true` if `[features]` has [`FEATURE`] and `[dependencies]` has `pushrod`, so builds for
/// running and debugging turn the agent on.  Without the dependency Cargo would refuse
/// [`PUSHROD_FEATURE`], so such a project builds without the features.
pub fn has_feature(doc: &DocumentMut) -> bool {
    let has = |table: &str, key: &str| {
        doc.get(table)
            .and_then(Item::as_table_like)
            .is_some_and(|entries| entries.contains_key(key))
    };

    has("features", FEATURE) && has("dependencies", "pushrod")
}

/// Adds the features to the arguments of a `cargo build` for running or debugging.
///
/// # Arguments
///
/// * `args` - The arguments so far, such as `build --bin=demo`.
/// * `enabled` - Whether the project has the feature (see [`has_feature`]).
///
/// # Returns
///
/// The arguments, followed by `--features=devtools,pushrod/devtools` when the project has the
/// feature: [`FEATURE`] and [`PUSHROD_FEATURE`].
pub fn with_feature(mut args: Vec<String>, enabled: bool) -> Vec<String> {
    if enabled {
        args.push(format!("--features={FEATURE},{PUSHROD_FEATURE}"));
    }

    args
}
