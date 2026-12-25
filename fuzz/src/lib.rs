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

//! # Pushrod fuzzing helpers
//!
//! Shared by the `cargo-fuzz` targets in `fuzz_targets/` and the `seed_corpus` example:
//!
//! * [`sample_form`] and [`sample_resources`] build the same kind of files the form and resource
//!   tests build, so the seed corpus starts from valid files;
//! * [`MaskCase`] splits fuzz bytes into a mask template, validator ranges, and typed input;
//! * [`seeds`] lists every seed file, by target.
//!
//! Sample data is fictional.

use pushrod::color::Color;
use pushrod::form::{
    AlertKind, AlertResource, ChildLayout, FileResource, FormFile, FormValue, IconResource,
    LayoutSpec, MenuItem, MenuKind, MenuResource, ObjectRecord, Property, SymbolKind,
};

/// The fuzz targets, by name, as `cargo fuzz list` prints them.
pub const TARGETS: [&str; 8] = [
    "form_load",
    "form_roundtrip",
    "resource_set",
    "mask_and_validate",
    "import_outline",
    "import_vb",
    "import_delphi",
    "import_gem",
];

/// What divides a form from the file beside it in the input of `import_delphi` and `import_gem`.  A binary form can hold
/// any byte, so a single one would not do.
pub const UNIT: &[u8] = b"\0unit";

/// Builds a small form file like the form tests' fixture: a panel holding a label, a text
/// field, and a button, with a layout, child layouts, symbols, and an image.
///
/// # Returns
///
/// The form file, with one form named `main`.
pub fn sample_form() -> FormFile {
    let mut file = FormFile::new();
    let image = file.add_image("logo", vec![1, 2, 3, 4]);
    let mut panel = ObjectRecord::new("pushrod.panel");

    panel.width = 320;
    panel.height = 200;
    panel
        .properties
        .push(Property::Layout(LayoutSpec::new(1, vec![8, 4])));
    let root = file.add_object(None, panel);

    let mut label = ObjectRecord::new("pushrod.text");

    label.x = 10;
    label.y = 10;
    label.width = 100;
    label.height = 20;
    label
        .properties
        .push(Property::named("text", FormValue::Text("Name".into())));
    label.properties.push(Property::named(
        "color",
        FormValue::Color(Color::RGBA(1, 2, 3, 4)),
    ));
    let mut child = ChildLayout::default();
    child.stretch = 1;
    child.horizontal = 2;
    child.vertical = 3;
    child.margins = [1, 2, 3, 4];
    child.cell = [0, 1, 2, 3];
    label.properties.push(Property::ChildLayout(child));
    file.add_object(Some(root), label);

    let mut field = ObjectRecord::new("pushrod.text_field");

    field.width = 160;
    field.height = 26;
    field
        .properties
        .push(Property::named("text", FormValue::Text("Jane Doe".into())));
    field
        .properties
        .push(Property::named("max_length", FormValue::Int(20)));
    file.add_object(Some(root), field);

    let mut button = ObjectRecord::new("pushrod.button");

    button.width = 60;
    button.height = 24;
    button
        .properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    button
        .properties
        .push(Property::named("image", FormValue::Image(image)));
    button
        .properties
        .push(Property::named("enabled", FormValue::Bool(true)));
    button
        .properties
        .push(Property::named("scale", FormValue::Float(1.5)));
    file.add_object(Some(root), button);

    file.add_form("main", root);
    file.add_symbol(SymbolKind::Id, 3, "OK_BUTTON");
    file.add_symbol(SymbolKind::Action, 7, "confirm");
    file
}

/// Builds a resource file like the resource tests' fixture: one entry in every resource table,
/// a form that refers to them, and a second, empty form.
///
/// # Returns
///
/// The form file.
///
/// # Panics
///
/// Never in practice: every name added is new, so no table rejects one.
pub fn sample_resources() -> FormFile {
    let mut file = sample_form();
    let res = &mut file.resources;
    let hello = res.strings.add("HELLO", "Hello".into()).unwrap();
    let ok = res.strings.add("OK", "OK".into()).unwrap();
    let logo = res
        .images
        .add("LOGO", vec![0x89, b'P', b'N', b'G'])
        .unwrap();

    res.icons
        .add(
            "DISK",
            IconResource::new(logo, None, Some(logo), "Save".into()),
        )
        .unwrap();
    res.files
        .add(
            "NOTES",
            FileResource::new("text/plain".into(), b"notes-app".to_vec()),
        )
        .unwrap();
    res.menus
        .add(
            "MAIN",
            MenuResource::new(
                MenuKind::Bar,
                vec![MenuItem::submenu(
                    "File",
                    vec![
                        MenuItem::command("Open", "open"),
                        MenuItem::Separator,
                        MenuItem::command("Save", "save")
                            .with_shortcut("Ctrl+S")
                            .with_enabled(false),
                    ],
                )],
            ),
        )
        .unwrap();
    res.alerts
        .add(
            "GREETING",
            AlertResource::new(AlertKind::Question, hello, hello, vec![ok]),
        )
        .unwrap();

    let mut label = ObjectRecord::new("pushrod.text");

    label
        .properties
        .push(Property::named("text", FormValue::String(hello)));
    let root = file.add_object(None, label);

    file.add_form("greeting", root);
    file
}

/// One input for the `mask_and_validate` target: a mask template, the ranges of an integer and a
/// decimal validator, and the text to type, all decoded from fuzz bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskCase {
    /// The mask template, such as `99/99/9999`.
    pub template: String,
    /// The integer validator's two bounds.
    pub integer: (i64, i64),
    /// The decimal validator's two bounds.
    pub number: (f64, f64),
    /// The decimal validator's most digits after the point (0 to 15).
    pub decimals: usize,
    /// The text typed or pasted into the fields.
    pub input: String,
}

/// The bytes before the template: two `i64`s, two `f64`s, and one byte of decimals.
const MASK_HEADER: usize = 8 * 4 + 1;

impl MaskCase {
    /// Decodes fuzz bytes: a 33-byte header (integer bounds, decimal bounds, decimals), then the
    /// template and the input separated by a zero byte.  Invalid UTF-8 is replaced, so every input
    /// decodes.
    ///
    /// # Arguments
    ///
    /// * `data` - The fuzz bytes.
    ///
    /// # Returns
    ///
    /// The case; a short header is padded with zeros.
    pub fn decode(data: &[u8]) -> Self {
        let mut header = [0u8; MASK_HEADER];
        let used = data.len().min(MASK_HEADER);

        header[..used].copy_from_slice(&data[..used]);

        let word = |i: usize| -> [u8; 8] { header[i * 8..i * 8 + 8].try_into().unwrap_or([0; 8]) };
        let rest = &data[used..];
        let (template, input) = match rest.iter().position(|&b| b == 0) {
            Some(at) => (&rest[..at], &rest[at + 1..]),
            None => (rest, &[][..]),
        };

        Self {
            template: String::from_utf8_lossy(template).into_owned(),
            integer: (i64::from_le_bytes(word(0)), i64::from_le_bytes(word(1))),
            number: (f64::from_le_bytes(word(2)), f64::from_le_bytes(word(3))),
            decimals: usize::from(header[MASK_HEADER - 1] % 16),
            input: String::from_utf8_lossy(input).into_owned(),
        }
    }

    /// Encodes the case as [`decode`](MaskCase::decode) reads it, for seed files.
    ///
    /// # Returns
    ///
    /// The bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();

        out.extend_from_slice(&self.integer.0.to_le_bytes());
        out.extend_from_slice(&self.integer.1.to_le_bytes());
        out.extend_from_slice(&self.number.0.to_le_bytes());
        out.extend_from_slice(&self.number.1.to_le_bytes());
        out.push(u8::try_from(self.decimals % 16).unwrap_or(0));
        out.extend_from_slice(self.template.as_bytes());
        out.push(0);
        out.extend_from_slice(self.input.as_bytes());
        out
    }
}

/// Builds a [`MaskCase`] for a seed file.
fn mask_seed(template: &str, input: &str) -> Vec<u8> {
    MaskCase {
        template: template.into(),
        integer: (-100, 100),
        number: (0.0, 999.99),
        decimals: 2,
        input: input.into(),
    }
    .encode()
}

/// Lists every seed file: the fuzz target it seeds, a file name, and its bytes.
///
/// The form targets get the form and resource fixtures, the showcase's resource file, and a file
/// with no forms; `import_outline` gets the sample outline and a small one;
/// `import_vb` gets sample forms, one with its `.frx` file after a zero byte; `import_delphi` gets
/// a form as text and as binary, and one with its unit after [`UNIT`]; `import_gem` gets
/// a resource file in each byte order, one with its header after [`UNIT`]; `mask_and_validate` gets the
/// documented masks with fitting and unfitting input.
///
/// # Returns
///
/// The seeds, as `(target, file name, bytes)`.
///
/// # Panics
///
/// Panics if a fixture fails to encode, which would be a bug in the writer.
pub fn seeds() -> Vec<(&'static str, String, Vec<u8>)> {
    let form = sample_form().to_bytes().expect("the form fixture encodes");
    let resources = sample_resources()
        .to_bytes()
        .expect("the resource fixture encodes");
    let empty = FormFile::new().to_bytes().expect("an empty file encodes");
    let showcase = include_bytes!("../../pushrod-showcase/resources/showcase.prsc").to_vec();
    let files = [
        ("sample-form.prsc", form),
        ("sample-resources.prsc", resources),
        ("empty.prsc", empty),
        ("showcase.prsc", showcase),
    ];
    let mut out = Vec::new();

    for target in ["form_load", "form_roundtrip", "resource_set"] {
        for (name, bytes) in &files {
            out.push((target, (*name).to_string(), bytes.clone()));
        }
    }

    let outline = include_bytes!("../../examples/chassis/import/login.form.json").to_vec();
    let small = br#"{"forms":[{"widgets":[{"type":"group","children":[{"type":"slider"}]}]}]}"#;

    out.push(("import_outline", "login.form.json".to_string(), outline));
    out.push((
        "import_outline",
        "small.form.json".to_string(),
        small.to_vec(),
    ));

    let about = [
        &include_bytes!("../../examples/chassis/import/vb6/Form_About.frm")[..],
        &[0],
        include_bytes!("../../examples/chassis/import/vb6/Form_About.frx"),
    ]
    .concat();
    let chains = include_bytes!("../../examples/chassis/import/vb6/MC.frm").to_vec();
    let editor = include_bytes!("../../examples/chassis/import/vb6/Main Editor.frm").to_vec();

    out.push(("import_vb", "about.frm".to_string(), about));
    out.push(("import_vb", "chains.frm".to_string(), chains));
    out.push(("import_vb", "editor.frm".to_string(), editor));

    let text = include_bytes!("../../examples/chassis/import/delphi/frmSettings.dfm").to_vec();
    let binary =
        include_bytes!("../../examples/chassis/import/delphi/binary/frmSettings.dfm").to_vec();
    let setup = [
        &include_bytes!("../../examples/chassis/import/delphi/DesignerSetup.dfm")[..],
        UNIT,
        include_bytes!("../../examples/chassis/import/delphi/DesignerSetup.pas"),
    ]
    .concat();

    out.push(("import_delphi", "settings.dfm".to_string(), text));
    out.push(("import_delphi", "settings-binary.dfm".to_string(), binary));
    out.push(("import_delphi", "setup.dfm".to_string(), setup));

    let atari = include_bytes!("../../examples/chassis/import/gem/PREFS.RSC").to_vec();
    let pc = [
        &include_bytes!("../../examples/chassis/import/gem/prefs_pc.rsc")[..],
        UNIT,
        include_bytes!("../../examples/chassis/import/gem/prefs_pc.h"),
    ]
    .concat();

    out.push(("import_gem", "prefs.rsc".to_string(), atari));
    out.push(("import_gem", "prefs-pc.rsc".to_string(), pc));

    let masks = [
        ("date", "99/99/9999", "12/25/2026"),
        ("date-partial", "99/99/9999", "1225"),
        ("date-wrong", "99/99/9999", "1a/"),
        ("phone", "(999) 999-9999", "5550100"),
        ("letters", "AAA-999", "abc123"),
        ("any", "XXXX", "e\u{301}\u{1F1EF}\u{1F1F5}x"),
        ("number", "", "-12.50"),
    ];

    for (name, template, input) in masks {
        out.push((
            "mask_and_validate",
            format!("{name}.bin"),
            mask_seed(template, input),
        ));
    }

    out
}
