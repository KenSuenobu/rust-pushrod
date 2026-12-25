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

//! # What a package says about the application
//!
//! The application's ID, name, summary, license, and links, read from the project's `Cargo.toml`,
//! with a usable value for each one that is missing, so a new project can be packaged at once.
//! What was made up is reported, so the developer can replace it before publishing.

use std::path::Path;

use toml_edit::{DocumentMut, Item, TableLike};

use crate::project::{Package, Project, ProjectError};

/// The link used when `Cargo.toml` has neither a `homepage` nor a `repository`.
pub(crate) const PLACEHOLDER_HOMEPAGE: &str = "https://example.com/";

/// The start of the application ID used when `Cargo.toml` names no repository.
const PLACEHOLDER_DOMAIN: &str = "com.example";

/// Crates that talk to the network.
const NETWORK_CRATES: [&str; 34] = [
    "actix-web",
    "anthropic",
    "async-tungstenite",
    "attohttpc",
    "axum",
    "curl",
    "hyper",
    "isahc",
    "lettre",
    "minreq",
    "mongodb",
    "mysql",
    "mysql_async",
    "paho-mqtt",
    "postgres",
    "quinn",
    "redis",
    "reqwest",
    "rocket",
    "rumqttc",
    "russh",
    "sqlx",
    "ssh2",
    "suppaftp",
    "surf",
    "tiny_http",
    "tokio-postgres",
    "tokio-tungstenite",
    "tonic",
    "tungstenite",
    "ureq",
    "warp",
    "websocket",
    "zmq",
];

/// What a package says about the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Metadata {
    /// The application's ID, such as `io.github.janedoe.tip_calculator`.
    pub(crate) app_id: String,
    /// The program's file name.
    pub(crate) program: String,
    /// The name people see.
    pub(crate) name: String,
    /// What it is, in one line without a full stop.
    pub(crate) summary: String,
    /// What it is, in full, on one line.
    pub(crate) description: String,
    /// Its license, as an SPDX expression.
    pub(crate) license: String,
    /// Who makes it.
    pub(crate) developer: String,
    /// Its web page.
    pub(crate) homepage: String,
    /// Its version.
    pub(crate) version: String,
    /// The first dependency that talks to the network.
    pub(crate) network_crate: Option<String>,
    /// What was made up, and should be replaced before publishing.
    pub(crate) made_up: Vec<String>,
}

/// Makes a manifest error.
///
/// # Arguments
///
/// * `message` - What is wrong.
///
/// # Returns
///
/// The error.
pub(crate) fn manifest_error(message: impl Into<String>) -> ProjectError {
    ProjectError::Manifest {
        message: message.into(),
    }
}

/// Puts a text on one line, with single spaces.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The line, without control characters.
pub(crate) fn one_line(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Turns a package name into a name for people, such as `tip-calculator` into `Tip Calculator`.
///
/// # Arguments
///
/// * `package` - The package's name.
///
/// # Returns
///
/// The words, each with a capital.
fn title(package: &str) -> String {
    package
        .split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();

            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Turns a name into one part of an application ID.
///
/// # Arguments
///
/// * `name` - Such as a user's or a package's name.
///
/// # Returns
///
/// Lowercase letters, digits, and underscores, not starting with a digit.
fn id_part(name: &str) -> String {
    let mut part: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();

    if part.is_empty() || part.starts_with(|c: char| c.is_ascii_digit()) {
        part.insert(0, '_');
    }

    part
}

/// Makes an application ID for a project that does not name one.
///
/// # Arguments
///
/// * `package` - The package's name.
/// * `repository` - The project's repository, if `Cargo.toml` names one.
///
/// # Returns
///
/// The ID, and whether it starts with the owner of a GitHub or GitLab repository; otherwise it
/// starts with `com.example`, which nobody may publish under.
fn default_app_id(package: &str, repository: Option<&str>) -> (String, bool) {
    let owner = repository.and_then(|url| {
        let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
        let domain = match host {
            "github.com" => "io.github",
            "gitlab.com" => "io.gitlab",
            _ => return None,
        };
        let owner = path.split('/').next().filter(|owner| !owner.is_empty())?;

        Some(format!("{domain}.{}", id_part(owner)))
    });
    let known = owner.is_some();
    let owner = owner.unwrap_or_else(|| PLACEHOLDER_DOMAIN.to_string());

    (format!("{owner}.{}", id_part(package)), known)
}

/// Checks an application ID against the rules of Flatpak and AppStream.
///
/// # Arguments
///
/// * `id` - The ID.
///
/// # Returns
///
/// `true` for three or more parts of letters, digits, and underscores, none starting with a
/// digit, the first two in lower case; the last may also have dashes.
fn is_app_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();

    id.len() <= 255
        && parts.len() >= 3
        && parts.iter().enumerate().all(|(index, part)| {
            let last = index + 1 == parts.len();

            !part.is_empty()
                && !part.starts_with(|c: char| c.is_ascii_digit() || c == '-')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || (last && c == '-'))
                && (index > 1 || !part.contains(|c: char| c.is_ascii_uppercase()))
        })
}

/// Lists the dependencies of a table of a manifest, and of its `target` tables.
///
/// # Arguments
///
/// * `doc` - The manifest.
///
/// # Returns
///
/// Each dependency's key and value.  Development dependencies are left out: they are not in the
/// application.
fn dependencies(doc: &DocumentMut) -> Vec<(String, &Item)> {
    let root: &dyn TableLike = doc.as_table();
    let targets = root
        .get("target")
        .and_then(Item::as_table_like)
        .into_iter()
        .flat_map(|targets| targets.iter())
        .filter_map(|(_, target)| target.as_table_like());

    std::iter::once(root)
        .chain(targets)
        .flat_map(|table| {
            ["dependencies", "build-dependencies"]
                .into_iter()
                .filter_map(|key| table.get(key).and_then(Item::as_table_like))
        })
        .flat_map(|table| table.iter())
        .map(|(name, item)| (name.to_string(), item))
        .collect()
}

/// Refuses a project that cannot be built from its folder alone, as a sandboxed build does.
///
/// # Arguments
///
/// * `doc` - The manifest.
///
/// # Returns
///
/// `Ok(())` if nothing the manifest names is outside the project's folder.
///
/// # Errors
///
/// [`ProjectError::Manifest`] naming the first dependency that is.
fn check_self_contained(doc: &DocumentMut) -> Result<(), ProjectError> {
    let patches = doc
        .get("patch")
        .and_then(Item::as_table_like)
        .into_iter()
        .flat_map(|patches| patches.iter())
        .filter_map(|(_, registry)| registry.as_table_like())
        .flat_map(|registry| registry.iter())
        .map(|(name, item)| (name.to_string(), item));

    for (name, item) in dependencies(doc).into_iter().chain(patches) {
        let Some(table) = item.as_table_like() else {
            continue;
        };
        let outside = table
            .get("path")
            .and_then(Item::as_str)
            .is_some_and(|path| crate::project::storage::contained(Path::new(path)).is_err());
        let inherited = doc.get("workspace").is_none()
            && table.get("workspace").and_then(Item::as_bool) == Some(true);

        if outside || inherited {
            return Err(manifest_error(format!(
                "`{name}` comes from outside the project's folder, and a Flatpak is built from \
                 the folder alone: use a published version or a Git repository"
            )));
        }
    }

    Ok(())
}

/// Reads what the package says about the application.
///
/// # Arguments
///
/// * `project` - The project.
/// * `manifest` - Its `Cargo.toml`, as it is now.
///
/// # Returns
///
/// The metadata.
///
/// # Errors
///
/// [`ProjectError`] if `Cargo.toml` cannot be read, a dependency is outside the project's folder,
/// the application ID is not one, or the description holds a web address, which AppStream refuses.
pub(crate) fn read(project: &Project, manifest: &Package) -> Result<Metadata, ProjectError> {
    let doc: DocumentMut = project
        .read_string("Cargo.toml")?
        .parse()
        .map_err(|e: toml_edit::TomlError| manifest_error(e.to_string()))?;

    check_self_contained(&doc)?;

    let settings = &manifest.flatpak;
    let package = &manifest.name;
    let table = doc.get("package").and_then(Item::as_table_like);
    let text = |key: &str| {
        table
            .and_then(|table| table.get(key))
            .and_then(Item::as_str)
            .map(one_line)
            .filter(|text| !text.is_empty())
    };
    let link = |key: &str| {
        text(key).filter(|url| url.starts_with("https://") || url.starts_with("http://"))
    };
    let mut made_up = Vec::new();

    let app_id = match &settings.app_id {
        Some(id) if is_app_id(id) => id.clone(),
        Some(id) => {
            return Err(manifest_error(format!(
                "[package.metadata.chassis.flatpak] app_id `{id}` is not an application ID such \
                 as com.example.TipCalculator"
            )));
        }
        None => {
            let (id, known) = default_app_id(package, link("repository").as_deref());

            if !known {
                made_up.push(format!("The ID {id} is a placeholder: set your own app_id"));
            }

            id
        }
    };
    let name = settings
        .name
        .as_deref()
        .map(one_line)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| title(package));
    let description = text("description").unwrap_or_else(|| {
        made_up.push("Cargo.toml has no description: stores show it to people".to_string());
        format!("{name}, an application made with Pushrod")
    });

    if description.contains("://") {
        return Err(manifest_error(
            "description holds a web address, which AppStream refuses: put it in homepage",
        ));
    }

    // The first sentence, without its full stop.
    let summary = description
        .split(". ")
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_string();
    let license = text("license").map_or_else(
        || {
            made_up.push(
                "Cargo.toml has no license: the Flatpak says it is not free to copy".to_string(),
            );
            "LicenseRef-proprietary".to_string()
        },
        // Cargo's old way to write a choice.
        |license| license.replace('/', " OR "),
    );
    let homepage = link("homepage")
        .or_else(|| link("repository"))
        .unwrap_or_else(|| {
            made_up.push(format!(
                "Cargo.toml has no homepage: {PLACEHOLDER_HOMEPAGE} stands in for it"
            ));
            PLACEHOLDER_HOMEPAGE.to_string()
        });
    let developer = table
        .and_then(|table| table.get("authors"))
        .and_then(Item::as_array)
        .and_then(|authors| authors.get(0))
        .and_then(|author| author.as_str())
        // Only the name: an e-mail address is not for a store.
        .map(|author| one_line(author.split('<').next().unwrap_or_default()))
        .filter(|author| !author.is_empty() && !author.contains('@'))
        .unwrap_or_else(|| format!("The {name} developers"));
    let program = doc
        .get("bin")
        .and_then(Item::as_array_of_tables)
        .and_then(|bins| bins.get(0))
        .and_then(|bin| bin.get("name"))
        .and_then(Item::as_str)
        .unwrap_or(package)
        .to_string();
    let network_crate = dependencies(&doc)
        .into_iter()
        .map(|(name, item)| {
            item.as_table_like()
                .and_then(|table| table.get("package"))
                .and_then(Item::as_str)
                .map_or(name, str::to_string)
        })
        .find(|name| NETWORK_CRATES.contains(&name.as_str()));

    Ok(Metadata {
        app_id,
        program,
        name,
        summary,
        description,
        license,
        developer,
        homepage,
        version: manifest.version.clone(),
        network_crate,
        made_up,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_for_people_come_from_the_package() {
        assert_eq!(title("tip-calculator"), "Tip Calculator");
        assert_eq!(title("demo"), "Demo");
    }

    #[test]
    fn application_ids_come_from_the_repository_or_are_placeholders() {
        assert_eq!(
            default_app_id("tip-calculator", Some("https://github.com/Jane-Doe/tools")),
            ("io.github.jane_doe.tip_calculator".to_string(), true)
        );
        assert_eq!(
            default_app_id("demo", Some("https://gitlab.com/42club/demo")),
            ("io.gitlab._42club.demo".to_string(), true)
        );

        for repository in [None, Some("https://code.example.com/demo"), Some("demo")] {
            assert_eq!(
                default_app_id("demo", repository),
                ("com.example.demo".to_string(), false)
            );
        }
    }

    #[test]
    fn application_ids_follow_the_rules() {
        for good in ["com.example.Demo", "io.github.jane_doe.tip-calculator"] {
            assert!(is_app_id(good), "{good}");
        }

        for bad in [
            "demo",
            "com.example",
            "com..demo",
            "Com.example.demo",
            "com.example.4demo",
            "com.jane-doe.demo",
            "com.example.demo/../x",
            "com.example.my demo",
        ] {
            assert!(!is_app_id(bad), "{bad}");
        }
    }
}
