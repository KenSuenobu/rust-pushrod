// Devtools Form Reload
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

//! Answers `reload_form`: reads the changed form file a client sends, and has the engine swap
//! its forms into the window (`Engine::reload_form`).  Unlike the other requests, this one needs
//! the whole engine, so the engine answers it itself, in its turn among the others.

use super::Client;
use super::protocol::{self, Failure};
use super::snapshot;
use crate::engine::Engine;
use crate::form::FormFile;
use crate::form::reload::{FormReload, ReloadedWidget};
use serde_json::{Value, json};
use std::sync::Arc;

/// A request that needs the whole engine (`reload_form`, `snapshot`, or `restore`), waiting for
/// the engine of its window.
pub(crate) struct Reload {
    /// Who asked, and gets the reply.
    client: Arc<Client>,
    /// The request's ID.
    id: Value,
    /// The request's method.
    method: String,
    /// The request's parameters.
    params: Value,
}

impl Reload {
    /// Creates a waiting request.
    ///
    /// # Arguments
    ///
    /// * `client` - Who asked.
    /// * `id` - The request's ID.
    /// * `method` - The request's method.
    /// * `params` - The request's parameters.
    ///
    /// # Returns
    ///
    /// The request.
    pub(super) fn new(client: Arc<Client>, id: Value, method: String, params: Value) -> Self {
        Self {
            client,
            id,
            method,
            params,
        }
    }

    /// Reloads the forms and sends the client the reply.
    ///
    /// # Arguments
    ///
    /// * `engine` - The engine of the request's window.
    pub(crate) fn answer<S>(self, engine: &mut Engine<S>) {
        let outcome = match self.method.as_str() {
            "snapshot" => snapshot::snapshot(engine),
            "restore" => snapshot::restore(engine, &self.params),
            _ => reload(engine, &self.params),
        };

        self.client.send(protocol::reply(&self.id, outcome));
    }
}

/// Answers `reload_form`.
///
/// # Arguments
///
/// * `engine` - The engine of the request's window.
/// * `params` - The request's parameters: the form file as `bytes` (base64) or as `path` (a
///   file to read), and optionally `form`, the name of the one form to reload.  Without `form`,
///   every form loaded in the window that the file has is reloaded.
///
/// # Returns
///
/// `{"forms":[{"form":…,"kept":[…],"added":[…],"removed":[…],"unbound_events":[…]}]}`.
///
/// # Errors
///
/// [`INVALID_REQUEST`](protocol::INVALID_REQUEST) if the parameters are missing or of the wrong
/// kind, and [`RELOAD_FAILED`](protocol::RELOAD_FAILED) if the file cannot be read or loaded, or
/// it has none of the window's forms.  The window is unchanged on error.
fn reload<S>(engine: &mut Engine<S>, params: &Value) -> Result<Value, Failure> {
    let invalid = |message: &str| Failure::new(protocol::INVALID_REQUEST, message);
    let failed = |message: String| Failure::new(protocol::RELOAD_FAILED, message);
    let text = |name: &str| match params.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_str()
            .map(Some)
            .ok_or_else(|| invalid(&format!("{name} is a string"))),
    };
    let bytes = match (text("bytes")?, text("path")?) {
        (Some(encoded), None) => {
            decode_base64(encoded).ok_or_else(|| invalid("bytes is the form file in base64"))?
        }
        (None, Some(path)) => {
            std::fs::read(path).map_err(|error| failed(format!("cannot read {path}: {error}")))?
        }
        _ => {
            return Err(invalid(
                "give the form file as bytes (base64) or as path, not both",
            ));
        }
    };
    let file = FormFile::from_bytes(&bytes).map_err(|error| failed(error.to_string()))?;
    let loaded = engine.loaded_forms();
    let mut forms: Vec<&str> = Vec::new();

    match text("form")? {
        Some(form) => forms.push(form),
        None => {
            for name in &loaded {
                if file.form(name).is_some() && !forms.contains(&name.as_str()) {
                    forms.push(name);
                }
            }
        }
    }

    if forms.is_empty() {
        return Err(failed(
            "the file has none of the forms loaded in this window".to_string(),
        ));
    }

    let reloads = engine
        .reload_forms(&forms, &file)
        .map_err(|error| failed(error.to_string()))?;

    Ok(json!({ "forms": reloads.iter().map(report).collect::<Vec<Value>>() }))
}

/// Writes what a reload did to one form.
///
/// # Arguments
///
/// * `reload` - The reload.
///
/// # Returns
///
/// `{"form":…,"kept":[…],"added":[…],"removed":[…],"unbound_events":[…]}`: each widget as
/// `{"id":…,"name":…}`, and each unbound event as `{"widget":…,"name":…,"event":…}`.
fn report(reload: &FormReload) -> Value {
    let widgets = |widgets: &[ReloadedWidget]| -> Vec<Value> {
        widgets
            .iter()
            .map(|widget| json!({ "id": widget.id, "name": widget.name }))
            .collect()
    };
    let unbound: Vec<Value> = reload
        .unbound_events()
        .iter()
        .map(|event| json!({ "widget": event.widget, "name": event.name, "event": event.event }))
        .collect();

    json!({
        "form": reload.handle().name(),
        "kept": widgets(reload.kept()),
        "added": widgets(reload.added()),
        "removed": widgets(reload.removed()),
        "unbound_events": unbound,
    })
}

/// Decodes standard base64 (RFC 4648, the alphabet with `+` and `/`).
///
/// # Arguments
///
/// * `text` - The encoded bytes, with or without `=` padding.
///
/// # Returns
///
/// The bytes, or `None` if a character is not in the alphabet or the length is not possible.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let digits = text.trim_end_matches('=').as_bytes();

    if text.len() - digits.len() > 2 || digits.len() % 4 == 1 {
        return None;
    }

    let mut bytes = Vec::with_capacity(digits.len() / 4 * 3 + 2);
    let mut buffer = 0u32;
    let mut bits = 0;

    for &digit in digits {
        let value = match digit {
            b'A'..=b'Z' => digit - b'A',
            b'a'..=b'z' => digit - b'a' + 26,
            b'0'..=b'9' => digit - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };

        buffer = (buffer << 6) | u32::from(value);
        bits += 6;

        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{FormValue, ObjectRecord, Property, SymbolKind};
    use crate::geometry::size;
    use crate::root_widget::RootWidget;

    /// Encodes bytes as standard base64, as a client does.
    fn encode_base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut text = String::new();

        for chunk in bytes.chunks(3) {
            let group = chunk
                .iter()
                .fold(0u32, |group, byte| (group << 8) | u32::from(*byte))
                << (8 * (3 - chunk.len()));

            for digit in 0..4 {
                if digit <= chunk.len() {
                    text.push(ALPHABET[(group >> (18 - 6 * digit)) as usize & 63] as char);
                } else {
                    text.push('=');
                }
            }
        }

        text
    }

    /// A form `Main`: a box named `PANEL` holding boxes named after `names`, each with a tooltip.
    fn form(names: &[&str], tooltip: &str) -> FormFile {
        let mut file = FormFile::new();
        let root = file.add_object(None, ObjectRecord::new("test.box"));

        file.add_symbol(SymbolKind::Id, root, "PANEL");

        for name in names {
            let mut record = ObjectRecord::new("test.box");

            record.properties.push(Property::named(
                "tooltip",
                FormValue::Text(tooltip.to_string()),
            ));

            let child = file.add_object(Some(root), record);

            file.add_symbol(SymbolKind::Id, child, name);
        }

        file.add_form("Main", root);
        file
    }

    /// An engine showing [`form`] with one box, `NAME`.
    fn engine() -> Engine {
        let mut engine: Engine = Engine::new(size(200, 100), 30);

        engine
            .widget_registry()
            .register("test.box", |_| Ok(Box::new(RootWidget::new(size(40, 20)))));
        engine
            .load_form(&form(&["NAME"], "Your name"), "Main")
            .unwrap();
        engine
    }

    #[test]
    fn base64_is_decoded_with_or_without_padding() {
        for bytes in [&b""[..], b"f", b"fo", b"foo", b"foob", b"\x00\xff\xfe"] {
            let encoded = encode_base64(bytes);

            assert_eq!(decode_base64(&encoded).as_deref(), Some(bytes), "{encoded}");
            assert_eq!(
                decode_base64(encoded.trim_end_matches('=')).as_deref(),
                Some(bytes)
            );
        }

        assert_eq!(decode_base64("Zm9v").as_deref(), Some(&b"foo"[..]));

        for wrong in ["Zm9v!", "Z", "Zm9v====", "Zm 9v"] {
            assert_eq!(decode_base64(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_changed_file_is_reloaded_and_the_reply_lists_what_happened() {
        let mut engine = engine();
        let bytes = form(&["NAME", "EMAIL"], "Your full name")
            .to_bytes()
            .unwrap();
        let result = reload(&mut engine, &json!({ "bytes": encode_base64(&bytes) })).unwrap();
        let main = &result["forms"][0];

        assert_eq!(main["form"], json!("Main"));
        assert_eq!(
            main["kept"],
            json!([{ "id": 1, "name": "PANEL" }, { "id": 2, "name": "NAME" }])
        );
        assert_eq!(main["added"], json!([{ "id": 3, "name": "EMAIL" }]));
        assert_eq!(main["removed"], json!([]));
        assert_eq!(
            main["unbound_events"][0],
            json!({ "widget": 3, "name": "EMAIL", "event": "PointerEntered" }),
            "nothing listens to the new widget yet"
        );
        assert_eq!(engine.widgets().get(2).unwrap().tooltip(), "Your full name");
    }

    #[test]
    fn a_file_on_disk_is_reloaded_by_its_path() {
        let mut engine = engine();
        let path = std::env::temp_dir().join(format!(
            "pushrod-devtools-reload-{}.prsc",
            std::process::id()
        ));

        std::fs::write(&path, form(&[], "").to_bytes().unwrap()).unwrap();

        let result = reload(&mut engine, &json!({ "path": path, "form": "Main" }));

        std::fs::remove_file(&path).unwrap();

        assert_eq!(
            result.unwrap()["forms"][0]["removed"],
            json!([{ "id": 2, "name": "NAME" }])
        );
        assert!(engine.widgets().get(2).is_none());
    }

    #[test]
    fn a_broken_file_is_refused_and_the_window_is_unchanged() {
        let mut engine = engine();
        let mut unknown = form(&["NAME"], "Your name");

        unknown.objects[1].type_name = "test.missing".to_string();

        for (params, code) in [
            (json!({}), protocol::INVALID_REQUEST),
            (json!({ "bytes": 5 }), protocol::INVALID_REQUEST),
            (json!({ "bytes": "not base64!" }), protocol::INVALID_REQUEST),
            (
                json!({ "bytes": "", "path": "/nowhere" }),
                protocol::INVALID_REQUEST,
            ),
            (
                json!({ "bytes": encode_base64(b"not a form file") }),
                protocol::RELOAD_FAILED,
            ),
            (
                json!({ "path": "/nowhere/missing.prsc" }),
                protocol::RELOAD_FAILED,
            ),
            (
                json!({ "bytes": encode_base64(&unknown.to_bytes().unwrap()) }),
                protocol::RELOAD_FAILED,
            ),
            (
                json!({
                    "bytes": encode_base64(&form(&[], "").to_bytes().unwrap()),
                    "form": "Other",
                }),
                protocol::RELOAD_FAILED,
            ),
            (
                json!({ "bytes": encode_base64(&FormFile::new().to_bytes().unwrap()) }),
                protocol::RELOAD_FAILED,
            ),
        ] {
            assert_eq!(
                reload(&mut engine, &params).unwrap_err().code,
                code,
                "{params}"
            );
        }

        assert_eq!(engine.widgets().len(), 3, "nothing was added");
        assert_eq!(engine.widgets().get(2).unwrap().tooltip(), "Your name");
    }
}
