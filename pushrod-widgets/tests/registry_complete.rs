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

//! The registry completeness test: every public type in `pushrod-widgets` that implements
//! `Widget` is registered, or is listed in `UNREGISTERED` with a reason.

use pushrod::registry::WidgetRegistry;
use pushrod_widgets::registry::UNREGISTERED;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Collects the `.rs` files under a directory.
fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();

        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(fs::read_to_string(&path).unwrap());
        }
    }
}

/// Returns the name of every public type in `src` that implements `Widget`.
fn public_widget_types() -> BTreeSet<String> {
    let mut files = Vec::new();

    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );

    let all = files.join("\n");
    let mut types = BTreeSet::new();

    for line in all.lines() {
        let Some(rest) = line
            .strip_prefix("impl Widget for ")
            .or_else(|| line.strip_prefix("impl<S> Widget for "))
        else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();

        if all.contains(&format!("pub struct {name}")) {
            types.insert(name);
        }
    }

    types
}

/// Turns a registered type name into its struct name: `pushrod.list_view` is `ListView`.
fn struct_name(registered: &str) -> String {
    match registered {
        "pushrod.image" => "ImageWidget".to_string(),
        "pushrod.icon" => "IconWidget".to_string(),
        other => other
            .trim_start_matches("pushrod.")
            .split('_')
            .map(|word| {
                let mut chars = word.chars();

                chars
                    .next()
                    .map(|c| c.to_ascii_uppercase().to_string() + chars.as_str())
                    .unwrap_or_default()
            })
            .collect(),
    }
}

/// Returns the struct names of the registered widgets.
fn registered() -> BTreeSet<String> {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    registry.names().into_iter().map(struct_name).collect()
}

#[test]
fn every_public_widget_is_registered_or_excluded() {
    let registered = registered();
    let excluded: BTreeSet<&str> = UNREGISTERED.iter().map(|(name, _)| *name).collect();
    let missing: Vec<String> = public_widget_types()
        .into_iter()
        .filter(|name| !registered.contains(name) && !excluded.contains(name.as_str()))
        .collect();

    assert!(
        missing.is_empty(),
        "register these widget types, or add them to UNREGISTERED with a reason: {missing:?}"
    );
}

#[test]
fn every_exclusion_has_a_reason_and_names_a_real_unregistered_widget() {
    let registered = registered();
    let types = public_widget_types();

    for (name, reason) in UNREGISTERED {
        assert!(!reason.trim().is_empty(), "{name} has no reason");
        assert!(types.contains(*name), "{name} is not a public widget type");
        assert!(!registered.contains(*name), "{name} is registered");
    }
}

#[test]
fn the_three_list_widgets_are_registered() {
    let registered = registered();

    for name in ["ListView", "TabView", "ScrollBar"] {
        assert!(registered.contains(name), "{name}");
    }
}
