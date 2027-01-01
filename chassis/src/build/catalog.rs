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

//! # The target catalog: the platforms SDL supports, per backend
//!
//! Offering every target Rust knows would invite targets where Pushrod can't run.  Pushrod draws
//! through SDL, so the catalog lists the platforms SDL builds for, and that list differs between
//! SDL2 and SDL3.  It is a data file, `chassis/data/targets.toml`, embedded in Chassis and read
//! by [`catalog`].
//!
//! ```mermaid
//! flowchart LR
//!     file["chassis/data/targets.toml"] --> load[catalog]
//!     load --> sdl2["targets(Sdl2)"]
//!     load --> sdl3["targets(Sdl3)"]
//!     file --> check["scripts/check_targets.py"]
//!     ci[".github/workflows/ci.yml"] --> check
//! ```
//!
//! Each [`Target`] has a [`Level`] (Supported, Community, or Experimental), the effective minimum
//! OS (the stricter of SDL's and Rust's, both recorded), how it is built ([`Build`]) and how it
//! can be run ([`Run`]).  Game consoles, the platforms SDL dropped in SDL3, and vintage machines
//! such as the Atari ST are not in the file, so they are never offered.  `check_targets.py` fails
//! when a Supported target names a runner the CI matrix doesn't have.

use std::fmt;
use std::sync::OnceLock;

use toml_edit::{DocumentMut, Item, Table};

use super::backend::Backend;

/// The catalog file's text.
const SOURCE: &str = include_str!("../../data/targets.toml");

/// How much Pushrod stands behind a target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Level {
    /// Tested in Pushrod's CI.
    Supported,
    /// Builds, but isn't tested in CI.
    Community,
    /// Pushrod may need work before it runs.
    Experimental,
}

impl Level {
    /// The level's name as shown to the person.
    ///
    /// # Returns
    ///
    /// `Supported`, `Community`, or `Experimental`.
    pub fn label(self) -> &'static str {
        match self {
            Level::Supported => "Supported",
            Level::Community => "Community",
            Level::Experimental => "Experimental",
        }
    }
}

/// How a target is built from the computer Chassis runs on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Build {
    /// With plain `cargo build`.
    Native,
    /// With `cargo-zigbuild`.
    Zigbuild,
    /// With `cargo-xwin`.
    Xwin,
    /// With `cross`.
    Cross,
    /// Only on a Mac.
    MacOnly,
}

impl Build {
    /// The tool's name as shown to the person.
    ///
    /// # Returns
    ///
    /// `native`, `cargo-zigbuild`, `cargo-xwin`, `cross`, or `Mac only`.
    pub fn label(self) -> &'static str {
        match self {
            Build::Native => "native",
            Build::Zigbuild => "cargo-zigbuild",
            Build::Xwin => "cargo-xwin",
            Build::Cross => "cross",
            Build::MacOnly => "Mac only",
        }
    }
}

/// A way to run a built application from the computer Chassis runs on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Run {
    /// Directly, on a computer of the same kind.
    Native,
    /// Through Wine.
    Wine,
    /// Through QEMU's emulation.
    Qemu,
    /// On a device or another computer.
    Device,
    /// Not from here.
    None,
}

impl Run {
    /// The way's name as shown to the person.
    ///
    /// # Returns
    ///
    /// `native`, `Wine`, `QEMU`, `device`, or `not from here`.
    pub fn label(self) -> &'static str {
        match self {
            Run::Native => "native",
            Run::Wine => "Wine",
            Run::Qemu => "QEMU",
            Run::Device => "device",
            Run::None => "not from here",
        }
    }
}

/// One entry of the catalog: a platform Pushrod can be built for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Target {
    /// The Rust target triple, such as `aarch64-unknown-linux-gnu`.
    pub triple: String,
    /// The name shown to the person, such as `Linux ARM64`.
    pub name: String,
    /// How much Pushrod stands behind the target.
    pub level: Level,
    /// The effective minimum OS: the stricter of [`sdl_min_os`](Target::sdl_min_os) and
    /// [`rust_min_os`](Target::rust_min_os).
    pub min_os: String,
    /// The minimum OS SDL documents for the target.
    pub sdl_min_os: String,
    /// The minimum OS Rust documents for the target.
    pub rust_min_os: String,
    /// How the target is built.
    pub build: Build,
    /// The ways the application can be run from here.
    pub run: Vec<Run>,
    /// The runner of `.github/workflows/ci.yml` that tests the target; set on Supported
    /// targets only.
    pub ci: Option<String>,
}

/// Why the catalog file could not be read.  The file is embedded, so this is a fault in Chassis
/// itself, which its tests catch.
#[derive(Debug, Eq, PartialEq)]
pub struct CatalogError(String);

impl fmt::Display for CatalogError {
    /// Writes the fault, starting with `target catalog:`.
    ///
    /// # Arguments
    ///
    /// * `f` - Where the message is written.
    ///
    /// # Returns
    ///
    /// Whether writing worked.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "target catalog: {}", self.0)
    }
}

impl std::error::Error for CatalogError {}

/// The catalog: every backend's targets, in the file's order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Catalog {
    sdl2: Vec<Target>,
    sdl3: Vec<Target>,
}

impl Catalog {
    /// Reads a catalog from the text of a `targets.toml` file.
    ///
    /// # Arguments
    ///
    /// * `text` - The file's text.
    ///
    /// # Returns
    ///
    /// The catalog.
    ///
    /// # Errors
    ///
    /// A [`CatalogError`] naming the entry and the field when the text isn't TOML, a field is
    /// missing or has an unknown value, or a Supported target has no `ci` runner.
    pub fn parse(text: &str) -> Result<Catalog, CatalogError> {
        let doc: DocumentMut = text.parse().map_err(|e| CatalogError(format!("{e}")))?;
        Ok(Catalog {
            sdl2: read_backend(&doc, "sdl2")?,
            sdl3: read_backend(&doc, "sdl3")?,
        })
    }

    /// The targets the backend offers, in the file's order.
    ///
    /// # Arguments
    ///
    /// * `backend` - SDL2 or SDL3.
    ///
    /// # Returns
    ///
    /// The backend's entries; different for SDL2 and SDL3.
    pub fn targets(&self, backend: Backend) -> &[Target] {
        match backend {
            Backend::Sdl2 => &self.sdl2,
            Backend::Sdl3 => &self.sdl3,
        }
    }

    /// The backend's targets of one level, in the file's order.
    ///
    /// # Arguments
    ///
    /// * `backend` - SDL2 or SDL3.
    /// * `level` - The support level to keep.
    ///
    /// # Returns
    ///
    /// The entries of that level.
    pub fn at_level(&self, backend: Backend, level: Level) -> Vec<&Target> {
        self.targets(backend)
            .iter()
            .filter(|t| t.level == level)
            .collect()
    }

    /// The backend's target with this Rust triple, when it offers one.
    ///
    /// # Arguments
    ///
    /// * `backend` - SDL2 or SDL3.
    /// * `triple` - A Rust target triple, such as `aarch64-unknown-linux-gnu`.
    ///
    /// # Returns
    ///
    /// The entry, or `None` when the backend doesn't offer the triple.
    pub fn find(&self, backend: Backend, triple: &str) -> Option<&Target> {
        self.targets(backend).iter().find(|t| t.triple == triple)
    }
}

/// The catalog built into Chassis, read once.
///
/// # Returns
///
/// The catalog of `chassis/data/targets.toml`.
///
/// # Panics
///
/// Never in a released Chassis: a unit test reads the same file.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::parse(SOURCE).expect("the embedded target catalog is valid"))
}

fn read_backend(doc: &DocumentMut, key: &str) -> Result<Vec<Target>, CatalogError> {
    let Some(item) = doc.get(key) else {
        return Err(CatalogError(format!("no [[{key}]] entries")));
    };
    let tables = item
        .as_array_of_tables()
        .ok_or_else(|| CatalogError(format!("[[{key}]] is not a list of tables")))?;
    tables.iter().map(|t| read_target(key, t)).collect()
}

fn text(key: &str, table: &Table, field: &str) -> Result<String, CatalogError> {
    let who = table.get("triple").and_then(Item::as_str).unwrap_or("?");
    table
        .get(field)
        .and_then(Item::as_str)
        .map(str::to_string)
        .ok_or_else(|| CatalogError(format!("[[{key}]] {who}: `{field}` is missing")))
}

fn read_target(key: &str, table: &Table) -> Result<Target, CatalogError> {
    let triple = text(key, table, "triple")?;
    let bad = |field: &str, value: &str| {
        CatalogError(format!(
            "[[{key}]] {triple}: `{field}` is \"{value}\", which is not known"
        ))
    };
    let level = match text(key, table, "level")?.as_str() {
        "supported" => Level::Supported,
        "community" => Level::Community,
        "experimental" => Level::Experimental,
        other => return Err(bad("level", other)),
    };
    let build = match text(key, table, "build")?.as_str() {
        "native" => Build::Native,
        "zigbuild" => Build::Zigbuild,
        "xwin" => Build::Xwin,
        "cross" => Build::Cross,
        "mac-only" => Build::MacOnly,
        other => return Err(bad("build", other)),
    };
    let mut run = Vec::new();
    let ways = table
        .get("run")
        .and_then(Item::as_array)
        .ok_or_else(|| CatalogError(format!("[[{key}]] {triple}: `run` is missing")))?;
    for way in ways.iter() {
        run.push(match way.as_str().unwrap_or("") {
            "native" => Run::Native,
            "wine" => Run::Wine,
            "qemu" => Run::Qemu,
            "device" => Run::Device,
            "none" => Run::None,
            other => return Err(bad("run", other)),
        });
    }
    let ci = table.get("ci").and_then(Item::as_str).map(str::to_string);
    if level == Level::Supported && ci.is_none() {
        return Err(CatalogError(format!(
            "[[{key}]] {triple}: a supported target needs `ci`"
        )));
    }
    Ok(Target {
        name: text(key, table, "name")?,
        min_os: text(key, table, "min_os")?,
        sdl_min_os: text(key, table, "sdl_min_os")?,
        rust_min_os: text(key, table, "rust_min_os")?,
        triple,
        level,
        build,
        run,
        ci,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triples(backend: Backend) -> Vec<&'static str> {
        catalog()
            .targets(backend)
            .iter()
            .map(|t| t.triple.as_str())
            .collect()
    }

    #[test]
    fn the_catalog_lists_different_targets_for_sdl2_and_sdl3() {
        assert_ne!(triples(Backend::Sdl2), triples(Backend::Sdl3));
        assert!(
            catalog()
                .find(Backend::Sdl2, "i686-pc-windows-msvc")
                .is_some()
        );
        assert!(
            catalog()
                .find(Backend::Sdl3, "i686-pc-windows-msvc")
                .is_none()
        );
    }

    #[test]
    fn every_target_has_its_level_minimum_os_build_and_run() {
        for backend in [Backend::Sdl2, Backend::Sdl3] {
            for t in catalog().targets(backend) {
                assert!(!t.name.is_empty() && !t.min_os.is_empty(), "{}", t.triple);
                assert!(
                    !t.sdl_min_os.is_empty() && !t.rust_min_os.is_empty(),
                    "{}",
                    t.triple
                );
                assert!(!t.run.is_empty(), "{}", t.triple);
                assert!(
                    t.min_os == t.sdl_min_os || t.min_os == t.rust_min_os,
                    "{}",
                    t.triple
                );
                assert_eq!(t.level == Level::Supported, t.ci.is_some(), "{}", t.triple);
            }
        }
    }

    #[test]
    fn the_levels_follow_the_ticket() {
        for backend in [Backend::Sdl2, Backend::Sdl3] {
            let supported: Vec<_> = catalog()
                .at_level(backend, Level::Supported)
                .iter()
                .map(|t| t.name.as_str())
                .collect();
            assert_eq!(
                supported,
                [
                    "Windows x64",
                    "Windows ARM64",
                    "macOS Apple Silicon",
                    "macOS Intel",
                    "Linux x64",
                    "Linux ARM64"
                ]
            );
            let community = catalog().at_level(backend, Level::Community);
            assert!(community.iter().any(|t| t.name == "Linux ARMv7"));
            assert!(community.iter().any(|t| t.name == "FreeBSD x64"));
            let experimental = catalog().at_level(backend, Level::Experimental);
            assert_eq!(experimental.len(), 3);
        }
    }

    #[test]
    fn consoles_and_the_atari_st_are_not_offered() {
        let banned = [
            "switch",
            "nintendo",
            "playstation",
            "psp",
            "vita",
            "xbox",
            "uwp",
            "os2",
            "atari",
            "m68k",
        ];
        for backend in [Backend::Sdl2, Backend::Sdl3] {
            for t in catalog().targets(backend) {
                let words = format!("{} {}", t.triple, t.name).to_lowercase();
                assert!(banned.iter().all(|b| !words.contains(b)), "{}", t.triple);
            }
        }
    }

    #[test]
    fn sdl3_drops_macos_before_10_14() {
        let intel = catalog()
            .find(Backend::Sdl3, "x86_64-apple-darwin")
            .unwrap();
        assert_eq!(intel.min_os, "macOS 10.14");
    }

    #[test]
    fn a_bad_file_names_the_entry_and_the_field() {
        let err = Catalog::parse("[[sdl2]]\ntriple = \"x\"\n").unwrap_err();
        assert!(err.to_string().contains("x"), "{err}");
        let text = SOURCE.replacen("level = \"community\"", "level = \"maybe\"", 1);
        assert!(
            Catalog::parse(&text)
                .unwrap_err()
                .to_string()
                .contains("`level`")
        );
        let text = SOURCE.replacen("\nci = \"windows-latest\"", "", 1);
        assert!(
            Catalog::parse(&text)
                .unwrap_err()
                .to_string()
                .contains("needs `ci`")
        );
        assert!(Catalog::parse("not toml =").is_err());
    }
}
