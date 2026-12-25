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

//! Tests for importing Visual Basic forms: five real forms, and small ones for each part of the
//! format.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chassis::app;
use chassis::import::matching::{Imported, Kind, convert};
use chassis::import::model::{
    ImportedEvent, ImportedForm, ImportedProperty, ImportedValue, ImportedWidget,
};
use chassis::import::report::Outcome;
use chassis::import::vb::{TABLE, VisualBasic};
use chassis::import::{ImportError, MAX_DEPTH, MAX_WIDGETS, Reader, import_file, read_file};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, MenuItem, MenuKind, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use tempfile::TempDir;

/// The sample forms.
const SAMPLES: [&str; 5] = [
    "Form_About.frm",
    "Gradient.frm",
    "MC.frm",
    "Main Editor.frm",
    "frmHMM.frm",
];

/// A 2 by 1 pixel picture, red and blue, as a 24-bit BMP file.
const BMP: &[u8] = &[
    b'B', b'M', 62, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0,
    0, // The file's size, and where pixels start.
    40, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 1, 0, 24, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, // The size, planes, and bits.
    0, 0, 255, 255, 0, 0, 0, 0, // Blue, green, and red for each pixel.
];

/// Returns where a sample form is.
fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/chassis/import/vb6")
        .join(name)
}

/// Imports a file into an empty resource file.
fn import_path(path: &Path) -> Imported {
    import_file(path, &FormFile::new(), &app::registry(), &|_, _| {
        Ok(String::new())
    })
    .unwrap()
}

/// Turns forms into resources.
fn import(forms: &[ImportedForm]) -> Imported {
    convert(
        &FormFile::new(),
        &app::registry(),
        &TABLE,
        forms,
        &|_, _| Ok(String::new()),
    )
    .unwrap()
}

/// The text of a 200 by 100 pixel form with some lines in it, and code after it.
fn frm(inside: &str, code: &str) -> String {
    format!(
        "VERSION 5.00\r\nBegin VB.Form Form1 \r\n   ClientHeight    =   1500\r\n   \
         ClientWidth     =   3000\r\n{inside}\r\nEnd\r\nAttribute VB_Name = \"Form1\"\r\n{code}"
    )
}

/// Reads and imports a form's text.
fn import_text(text: &str) -> Imported {
    import(&VisualBasic.read(text.as_bytes()).unwrap())
}

/// Returns why a file is refused.
fn refused(bytes: &[u8]) -> String {
    VisualBasic.read(bytes).unwrap_err().0
}

/// Returns a widget of a file by its ID.
fn object<'a>(file: &'a FormFile, id: &str) -> &'a ObjectRecord {
    let symbol = file
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == id)
        .unwrap_or_else(|| panic!("no widget {id}"));

    &file.objects[symbol.id as usize]
}

/// Returns a widget's left and top edges, width, and height.
fn bounds(file: &FormFile, id: &str) -> (i32, i32, u32, u32) {
    let record = object(file, id);

    (record.x, record.y, record.width, record.height)
}

/// Returns a named property of an object.
fn property<'a>(record: &'a ObjectRecord, name: &str) -> Option<&'a FormValue> {
    record.properties.iter().find_map(|p| match p {
        Property::Named { name: n, value, .. } if n == name => Some(value),
        _ => None,
    })
}

/// Returns a text property of a widget.
fn text<'a>(file: &'a FormFile, id: &str, name: &str) -> &'a str {
    match property(object(file, id), name) {
        Some(FormValue::Text(text)) => text,
        other => panic!("{id} has {name} {other:?}"),
    }
}

/// Returns whether the report has a line with an outcome that starts with some text.
fn reports(imported: &Imported, outcome: Outcome, start: &str) -> bool {
    imported
        .report
        .of(outcome)
        .any(|e| e.text.starts_with(start))
}

/// Returns the handler code, once it is checked that all of it is comments and calls.
fn code(imported: &Imported) -> &str {
    let code = imported.forms[0].code.as_deref().unwrap();

    syn::parse_file(code).unwrap_or_else(|e| panic!("{e}\n{code}"));
    code
}

/// Builds the imported form with real widgets.
fn build(imported: &Imported) {
    let bytes = imported.file.to_bytes().unwrap();
    let file = FormFile::from_bytes(&bytes).unwrap();
    let mut engine: Engine = Engine::new(size(640, 480), 30);

    pushrod_widgets::register(engine.widget_registry());
    engine.load_form(&file, &imported.forms[0].name).unwrap();
}

/// Acceptance: five freely licensed forms import.  The numbers are the original's twips, 15 to a
/// pixel.
#[test]
fn the_sample_forms_import_where_they_were() {
    for name in SAMPLES {
        build(&import_path(&sample(name)));
    }

    let editor = import_path(&sample("Main Editor.frm"));

    assert_eq!(editor.forms[0].name, "Main");
    assert_eq!(bounds(&editor.file, "MainPic"), (8, 104, 809, 449));
    assert_eq!(bounds(&editor.file, "VSMain"), (824, 104, 17, 449));
    // Inside a picture box: its border comes first.
    assert_eq!(bounds(&editor.file, "Pic2"), (25, 225, 66, 66));

    let chains = import_path(&sample("MC.frm"));
    let boxes = chains
        .file
        .objects
        .iter()
        .filter(|o| o.type_name == "pushrod.text_field")
        .count();

    assert!(boxes > 20, "{boxes}");
    assert!(
        !chains
            .report
            .entries
            .iter()
            .any(|e| e.text.contains("no match"))
    );

    let hmm = import_path(&sample("frmHMM.frm"));

    assert!(hmm.file.objects.iter().any(|o| matches!(
        property(o, "text"),
        Some(FormValue::Text(t)) if t.trim() == "Your HMM analyses output will appear in this text box"
    )));

    let gradient = import_path(&sample("Gradient.frm"));

    assert!(text(&gradient.file, "lblExplanation", "text").ends_with("form for added effect."));

    let about = import_path(&sample("Form_About.frm"));

    assert_eq!(about.file.resources.images.iter().count(), 1);
}

/// Acceptance: every event procedure of the samples is a function with its Basic above it.
#[test]
fn every_event_procedure_has_a_function() {
    let mut events = 0;

    for name in SAMPLES {
        let (_, forms) = read_file(&sample(name)).unwrap();
        let imported = import_path(&sample(name));
        let code = code(&imported);
        let mut inside = forms[0].widgets.iter().collect::<Vec<_>>();
        let mut menus = forms[0].menus.iter().collect::<Vec<_>>();
        let mut handled = forms[0].events.iter().collect::<Vec<_>>();

        while let Some(widget) = inside.pop() {
            inside.extend(&widget.children);
            handled.extend(&widget.events);
        }

        while let Some(menu) = menus.pop() {
            menus.extend(&menu.items);
            handled.extend(&menu.events);
        }

        let procedures: HashSet<&str> = handled.iter().map(|e| e.handler.as_str()).collect();

        for procedure in &procedures {
            let above = code
                .split("\n// Imported from ")
                .find(|part| part.contains(&format!("Sub {procedure}(")))
                .unwrap_or_else(|| panic!("{name}: no code of {procedure}"));

            assert!(above.contains("End Sub"), "{procedure}");
        }

        // What follows the first comment of the rest is no event's.
        let rest = code
            .split("// Imported from the rest of")
            .nth(1)
            .unwrap_or_default();

        for procedure in &procedures {
            assert!(!rest.contains(&format!("Sub {procedure}(")), "{procedure}");
        }

        events += procedures.len();
    }

    assert!(events > 30, "{events}");
}

/// Acceptance: a missing `.frx` file is in the report, and the rest of the form is imported.
#[test]
fn a_missing_frx_file_is_reported() {
    let imported = import_path(&sample("Main Editor.frm"));

    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Main: PicTilesBuffer: its Picture is in Main Editor.frx: it is not beside the form"
    ));
    assert_eq!(object(&imported.file, "PicTilesBuffer").width, 1026);
}

#[test]
fn an_event_becomes_a_handler_with_its_basic_above() {
    let imported = import_text(&frm(
        "Begin VB.CommandButton Command1\r\nCaption = \"&OK && go\"\r\nLeft = 150\r\nTop = 300\r\n\
         Width = 1500\r\nHeight = 450\r\nEnabled = 0 'False\r\nEnd",
        "Option Explicit\r\n\r\n'Greets.\r\nPrivate Sub command1_Click()\r\n  MsgBox \"Hi\"\r\nEnd Sub\r\n\
         Private Sub Form_Load()\r\nEnd Sub\r\nSub Command9_Click()\r\nEnd Sub\r\n",
    ));
    let file = &imported.file;

    assert_eq!(bounds(file, "Command1"), (10, 20, 100, 30));
    assert_eq!(text(file, "Command1", "text"), "_OK & go");
    assert_eq!(
        property(object(file, "Command1"), "enabled"),
        Some(&FormValue::Bool(false))
    );

    let code = code(&imported);

    assert!(
        code.contains(
            "// Imported from command1_Click\n//     'Greets.\n//     Private Sub command1_Click()\n\
             //       MsgBox \"Hi\"\n//     End Sub\npub fn on_command1_clicked("
        ),
        "{code}"
    );
    assert!(
        code.contains("//     End Sub\n#[allow(dead_code)]\npub fn form_load("),
        "{code}"
    );
    // A procedure of a control that is gone is no event.
    assert!(code.contains("rest of Form1, which has no handler\n//     Option Explicit\n"));
    assert!(!code.contains("fn command9"));
}

#[test]
fn a_control_array_shares_one_handler() {
    let digit = |index: u32| {
        format!(
            "Begin VB.CommandButton Digit\r\nCaption = \"{index}\"\r\nIndex = {index}\r\n\
             Width = 300\r\nHeight = 300\r\nEnd\r\n"
        )
    };
    let field = "Begin VB.TextBox Field\r\nIndex = 3\r\nWidth = 900\r\nHeight = 300\r\nEnd";
    let imported = import_text(&frm(
        &format!("{}{}{field}", digit(0), digit(1)),
        "Private Sub Digit_Click(Index As Integer)\r\n  Add Index\r\nEnd Sub\r\n\
         Private Sub Field_GotFocus(Index As Integer)\r\nEnd Sub\r\n\
         Private Sub Field_LostFocus(Index As Integer)\r\nEnd Sub\r\n\
         Private Sub Digit_MouseMove(Index As Integer)\r\nEnd Sub\r\n",
    ));
    let code = code(&imported);

    object(&imported.file, "Digit_0");
    object(&imported.file, "Digit_1");
    assert_eq!(code.matches("Add Index").count(), 1);
    assert_eq!(code.matches("pub fn digit_click(").count(), 1);
    assert!(code.contains("ui: &mut Ui<'_, AppState>, index: usize) {"));

    for index in 0..2 {
        assert!(
            code.contains(&format!(
                "pub fn on_digit_{index}_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) \
                 {{\n    digit_click(state, ui, {index});\n}}"
            )),
            "{code}"
        );
    }

    // Getting and losing the focus are one handler in Pushrod.
    assert!(code.contains("    if focused {\n        field_got_focus(state, ui, 3);\n    }\n"));
    assert!(code.contains("    if !focused {\n        field_lost_focus(state, ui, 3);\n    }\n"));
    // Nothing calls the function of an event with no match.
    assert_eq!(code.matches("#[allow(dead_code)]").count(), 1, "{code}");
}

#[test]
fn functions_get_names_of_their_own() {
    let imported = import_text(&frm(
        "Begin VB.Label DigitA\r\nEnd\r\nBegin VB.Label Digit_A\r\nEnd\r\n\
         Begin VB.Label Bind\r\nEnd\r\nBegin VB.Label On_Go\r\nEnd\r\n\
         Begin VB.CommandButton Go\r\nEnd",
        "Sub DigitA_Click()\r\nEnd Sub\r\nSub Digit_A_Click()\r\nEnd Sub\r\n\
         Sub Bind_Properties()\r\nEnd Sub\r\nSub On_Go_Clicked()\r\nEnd Sub\r\n",
    ));
    let code = code(&imported);

    for name in [
        "digit_a_click",
        "digit_a_click_2",
        "bind_properties_2",
        "on_go_clicked_2",
    ] {
        assert_eq!(
            code.matches(&format!("pub fn {name}(")).count(),
            1,
            "{code}"
        );
    }

    assert!(!code.contains("fn bind_properties("));
    assert!(!code.contains("fn on_go_clicked("));
}

#[test]
fn menus_become_menu_resources() {
    let imported = import_text(&frm(
        "Begin VB.Menu mnuFile\r\nCaption = \"&File\"\r\n\
         Begin VB.Menu mnuOpen\r\nCaption = \"&Open...\"\r\nShortcut = ^O\r\nEnd\r\n\
         Begin VB.Menu mnuBar\r\nCaption = \"-\"\r\nEnd\r\n\
         Begin VB.Menu mnuRecent\r\nCaption = \"One\"\r\nIndex = 0\r\nChecked = -1 'True\r\n\
         Enabled = 0 'False\r\nEnd\r\nEnd\r\n\
         Begin VB.Menu mnuHelp\r\nCaption = \"Help\"\r\nWindowList = -1 'True\r\nEnd\r\n\
         Begin VB.Menu mnuPopup\r\nCaption = \"Popup\"\r\nVisible = 0 'False\r\n\
         Begin VB.Menu mnuCut\r\nCaption = \"Cu&t\"\r\nEnd\r\nEnd",
        "Private Sub mnuOpen_Click()\r\nEnd Sub\r\nPrivate Sub mnuRecent_Click(Index As Integer)\r\nEnd Sub",
    ));
    let menus = &imported.file.resources.menus;
    let bar = &menus.by_name("Form1Menu").unwrap().value;
    let popup = &menus.by_name("mnuPopup").unwrap().value;

    assert_eq!(bar.kind, MenuKind::Bar);
    assert_eq!(
        bar.items,
        [
            MenuItem::submenu(
                "_File",
                vec![
                    MenuItem::command("_Open...", "mnuOpen").with_shortcut("Ctrl+O"),
                    MenuItem::Separator,
                    MenuItem::command("One", "mnuRecent_0")
                        .with_enabled(false)
                        .with_check(true),
                ]
            ),
            // A menu bar shows only menus.
            MenuItem::submenu("Help", vec![MenuItem::command("Help", "mnuHelp")]),
        ]
    );
    assert_eq!(popup.kind, MenuKind::Context);
    assert_eq!(popup.items, [MenuItem::command("Cu_t", "mnuCut")]);
    assert!(code(&imported).contains("pub fn mnu_open_click("));
    assert!(code(&imported).contains("pub fn mnu_recent_click("));
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "mnuHelp: WindowList = true"
    ));
    build(&imported);
}

#[test]
fn what_is_in_front_stays_in_front() {
    let imported = import_text(&frm(
        "Begin VB.Label Text1\r\nEnd\r\nBegin VB.TextBox Front\r\nEnd\r\n\
         Begin VB.TextBox Back\r\nEnd\r\nBegin VB.Label Text2\r\nEnd",
        "",
    ));
    let order: Vec<&str> = imported
        .file
        .symbols
        .iter()
        .map(|s| s.name.as_str())
        .collect();

    // Labels are behind every control with a window.
    assert_eq!(order, ["Text2", "Text1", "Back", "Front"]);
}

#[test]
fn controls_are_in_twips_and_lines_in_the_forms_units() {
    let imported = import_text(&frm(
        "ScaleMode = 3  'Pixel\r\nScaleWidth = 200\r\nScaleHeight = 100\r\n\
         Begin VB.Line Level\r\nX1 = 90\r\nX2 = 10\r\nY1 = 20\r\nY2 = 20\r\nBorderColor = &H000000FF&\r\nEnd\r\n\
         Begin VB.Line Upright\r\nX1 = 5\r\nX2 = 5\r\nY1 = 0\r\nY2 = 50\r\nEnd\r\n\
         Begin VB.Line Slanted\r\nX1 = 0\r\nX2 = 5\r\nY1 = 0\r\nY2 = 5\r\nEnd\r\n\
         Begin VB.Shape Box\r\nLeft = 150\r\nTop = 150\r\nWidth = 300\r\nHeight = 300\r\nEnd\r\n\
         Begin VB.Shape Ball\r\nShape = 3  'Circle\r\nEnd\r\n\
         Begin VB.Frame Frame1\r\nCaption = \"A&B_C\"\r\nLeft = 1500\r\nTop = 150\r\nWidth = 1500\r\nHeight = 1200\r\n\
         Begin VB.VScrollBar Roll\r\nLeft = 150\r\nTop = 300\r\nWidth = 255\r\nHeight = 750\r\nEnd\r\nEnd",
        "",
    ));
    let file = &imported.file;

    assert_eq!(bounds(file, "Level"), (10, 20, 80, 1));
    assert_eq!(
        property(object(file, "Level"), "line_color"),
        Some(&FormValue::Color(Color::RGB(255, 0, 0)))
    );
    assert_eq!(bounds(file, "Upright"), (5, 0, 1, 50));
    assert_eq!(object(file, "Upright").type_name, "pushrod.separator");
    assert_eq!(text(file, "Slanted", "title"), "Line (diagonal): Slanted");
    assert_eq!(bounds(file, "Box"), (10, 10, 20, 20));
    assert_eq!(text(file, "Ball", "title"), "Shape (circle): Ball");
    assert_eq!(text(file, "Frame1", "title"), "AB_C");
    assert_eq!(bounds(file, "Roll"), (10, 20, 17, 50));
    assert_eq!(
        property(object(file, "Roll"), "max"),
        Some(&FormValue::Float(32_767.0))
    );
    build(&imported);
}

#[test]
fn a_line_of_text_gets_the_room_it_needs() {
    let imported = import_text(&frm(
        "Begin VB.Label Name1\r\nTop = 300\r\nWidth = 900\r\nHeight = 195\r\nEnd\r\n\
         Begin VB.Label Name2\r\nTop = 600\r\nWidth = 900\r\nHeight = 600\r\nEnd",
        "",
    ));

    assert_eq!(bounds(&imported.file, "Name1"), (0, 17, 60, 20));
    assert_eq!(bounds(&imported.file, "Name2"), (0, 40, 60, 40));
    assert!(reports(
        &imported,
        Outcome::Changed,
        "Form1: Name1: its height of 13 is now 20"
    ));
}

#[test]
fn controls_with_no_match_are_placeholders_or_noted() {
    let imported = import_text(&frm(
        "Begin MSComctlLib.Slider Slider1\r\nWidth = 1500\r\nHeight = 450\r\nMax = 9\r\n\
         BeginProperty Font {0BE35203-8F91-11CE-9DE3-00AA004BB851}\r\nSize = 9.75\r\nEndProperty\r\nEnd\r\n\
         Begin MSComDlg.CommonDialog Dialog1\r\n_ExtentX = 847\r\n_ExtentY = 847\r\nEnd\r\n\
         Begin VB.Timer Timer1\r\nInterval = 500\r\nLeft = 0\r\nTop = 0\r\nEnd",
        "Private Sub Timer1_Timer()\r\nEnd Sub\r\nPrivate Sub Slider1_Scroll()\r\nEnd Sub",
    ));
    let file = &imported.file;

    assert_eq!(
        text(file, "Slider1", "title"),
        "MSComctlLib.Slider: Slider1"
    );
    assert_eq!(bounds(file, "Dialog1"), (0, 0, 32, 32));
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Slider1: Font.Size = 9.75"
    ));
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Form1: Timer1: a Timer is nothing to see, so it is not on the form (Interval = 500)"
    ));
    assert!(!file.symbols.iter().any(|s| s.name == "Timer1"));
    assert!(code(&imported).contains("pub fn timer1_timer("));
    assert!(code(&imported).contains("pub fn slider1_scroll("));
}

/// A `.frx` file with a picture at 0, a list, and a long text, and where the last two start.
fn frx() -> (Vec<u8>, usize, usize) {
    let length = BMP.len() as u32;
    let mut file = [
        &(length + 8).to_le_bytes()[..],
        b"lt\0\0",
        &length.to_le_bytes(),
        BMP,
    ]
    .concat();
    let list = file.len();

    file.extend(b"\x02\0\x05\0\x03\0one\x03\0tw\xF6");

    let long = file.len();

    file.extend([&[0xFF, 0x2C, 0x01][..], &[b'x'; 300]].concat());
    (file, list, long)
}

/// A form that uses every record of [`frx`], and one that is not there.
fn frx_form() -> String {
    let (_, list, long) = frx();

    frm(
        &format!(
            "BackColor = &H00FF0000&\r\n\
             Begin VB.PictureBox Pic1\r\nPicture = \"Form1.frx\":0000\r\nWidth = 900\r\nHeight = 900\r\nEnd\r\n\
             Begin VB.Image Image1\r\nPicture = \"Form1.frx\":0000\r\nEnd\r\n\
             Begin VB.CommandButton Go\r\nPicture = \"Form1.frx\":0000\r\nWidth = 900\r\nHeight = 900\r\nEnd\r\n\
             Begin VB.ListBox List1\r\nList = \"Form1.frx\":{list:04X}\r\nMultiSelect = 2 'Extended\r\nEnd\r\n\
             Begin VB.TextBox Text1\r\nText = \"Form1.frx\":{long:04X}\r\nEnd\r\n\
             Begin VB.TextBox Text2\r\nText = \"Form1.frx\":FFFF\r\nEnd"
        ),
        "",
    )
}

#[test]
fn pictures_lists_and_texts_come_from_the_frx_file() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("Form1.frm");

    fs::write(&path, frx_form()).unwrap();
    // Windows does not mind the case of a name.
    fs::write(dir.path().join("FORM1.FRX"), frx().0).unwrap();

    let imported = import_path(&path);
    let file = &imported.file;
    let images: Vec<_> = file.resources.images.iter().collect();
    let shown = |id: &str, name: &str| property(object(file, id), name).cloned();
    let picture = Some(FormValue::ImageResource(images[0].id));

    // One picture, though three widgets show it.
    assert_eq!(images.len(), 1);
    assert_eq!(
        pushrod::image_data::png_size(&images[0].value),
        Some(size(2, 1))
    );
    assert_eq!(shown("Pic1_Picture", "path"), picture);
    assert_eq!(bounds(file, "Pic1_Picture"), (1, 1, 2, 1));
    assert_eq!(shown("Image1", "path"), picture);
    assert_eq!(bounds(file, "Image1"), (0, 0, 2, 1));
    assert_eq!(object(file, "Go").type_name, "pushrod.image_button");
    assert_eq!(text(file, "List1", "items"), "one\ntwö");
    assert_eq!(text(file, "List1", "selection_mode"), "range");
    assert_eq!(text(file, "Text1", "text").len(), 300);
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Form1: Text2: its Text is in Form1.frx: there is no such text at FFFF"
    ));

    let root = file.form("Form1").unwrap().root;

    assert_eq!(
        property(&file.objects[root as usize], "color"),
        Some(&FormValue::Color(Color::RGB(0, 0, 255)))
    );
    build(&imported);
}

/// The name of a `.frx` file comes from the form, which is untrusted: only a `.frx` file in the
/// form's own folder is read.
#[test]
fn nothing_outside_the_forms_folder_is_read() {
    let dir = TempDir::new().unwrap();
    let inside = dir.path().join("forms");
    let path = inside.join("Form1.frm");

    fs::create_dir(&inside).unwrap();
    fs::write(dir.path().join("a.frx"), frx().0).unwrap();
    fs::write(inside.join("a.txt"), frx().0).unwrap();

    for name in ["../a.frx", "..\\a.frx", "a.txt", "..", ""] {
        fs::write(
            &path,
            frm(
                &format!("Begin VB.Image Image1\r\nPicture = \"{name}\":0000\r\nEnd"),
                "",
            ),
        )
        .unwrap();

        let imported = import_path(&path);

        assert_eq!(imported.file.resources.images.iter().count(), 0, "{name}");
        assert!(reports(
            &imported,
            Outcome::NotSupported,
            "Form1: Image1: its Picture is in "
        ));
    }
}

#[test]
fn visual_basic_3_forms_are_read() {
    let imported = import_text(
        "VERSION 2.00\r\nBegin Form Form1 \r\n   ClientHeight = 1500\r\n   ClientWidth = 3000\r\n   \
         Icon = FORM1.FRX:0000\r\n   Begin CommandButton Command1 \r\n      Caption = \"Go\"\r\n      \
         Width = 1500\r\n      Height = 450\r\n   End\r\nEnd\r\n\r\nSub Command1_Click ()\r\n  Beep\r\nEnd Sub\r\n",
    );

    assert_eq!(text(&imported.file, "Command1", "text"), "Go");
    assert!(code(&imported).contains("pub fn on_command1_clicked("));
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Form1: the form: its Icon is binary data in FORM1.FRX"
    ));
}

#[test]
fn other_files_are_refused_with_a_reason() {
    for (bytes, message) in [
        (
            &b"\xFF\xCC\x31\0\x05"[..],
            "it is in the binary format of early versions; open it in Visual Basic, save it with Save As Text",
        ),
        (b"", "it is not a Visual Basic form"),
        (b"hello", "it is not a Visual Basic form"),
        (
            b"VERSION 5.00\nBegin VB.UserControl A\nEnd",
            "it holds a \"UserControl\", not a form",
        ),
        (
            b"VERSION 5.00\nBegin {C62A69F0-16DC-11CE-9E98-00AA00574A4F} A\nEnd",
            "it is an Office form",
        ),
        (
            b"VERSION 5.00\nBegin VB.Form A\nCaption = \"x\"",
            "it is damaged: A has no End",
        ),
    ] {
        let error = refused(bytes);

        assert!(error.starts_with(message), "{error}");
    }
}

#[test]
fn forms_that_are_too_large_are_refused() {
    let nested = |depth: usize| {
        frm(
            &format!(
                "{}{}",
                "Begin VB.Frame F\r\n".repeat(depth),
                "End\r\n".repeat(depth)
            ),
            "",
        )
    };

    import_text(&nested(MAX_DEPTH));
    assert!(refused(nested(MAX_DEPTH + 1).as_bytes()).contains("32 deep"));
    assert!(refused(nested(1_000_000 / 8).as_bytes()).contains("32 deep"));

    let many = frm(
        &"Begin VB.Label L\r\nIndex = 1\r\nEnd\r\n".repeat(MAX_WIDGETS - 1),
        "",
    );
    let handlers: String = (0..10)
        .map(|n| format!("Sub L_E{n}()\r\nEnd Sub\r\n"))
        .collect();

    import_text(&many);
    assert!(refused(format!("{many}{handlers}").as_bytes()).contains("20000 events"));
    assert!(
        refused(frm(&"Begin VB.Label L\r\nEnd\r\n".repeat(MAX_WIDGETS), "").as_bytes())
            .contains("5000 controls")
    );
    assert!(refused(frm(&"BeginProperty A\r\n".repeat(9), "").as_bytes()).contains("8 deep"));
}

/// Every place a form or its `.frx` file could be cut off, and every byte damaged.
#[test]
fn damaged_files_never_crash() {
    let form = frx_form().replace(
        "\r\nEnd\r\nAttribute",
        "\r\nBegin VB.Menu M\r\nCaption = \"&M\"\r\nShortcut = +{F1}\r\nEnd\r\nEnd\r\nAttribute",
    ) + "Sub Go_Click()\r\nEnd Sub\r\n";
    let (records, ..) = frx();
    let read = |form: &[u8], records: &[u8]| -> Result<(), ImportError> {
        let forms = VisualBasic.read_with(form, &|_| Ok(records.to_vec()))?;

        import(&forms);
        Ok(())
    };

    read(form.as_bytes(), &records).unwrap();

    for at in 0..form.len() {
        let _ = read(&form.as_bytes()[..at], &records);
        let mut damaged = form.clone().into_bytes();

        damaged[at] ^= 0x15;
        let _ = read(&damaged, &records);
    }

    for at in 0..records.len() {
        let mut damaged = records.clone();

        damaged[at] ^= 0xFF;
        read(form.as_bytes(), &records[..at]).unwrap();
        read(form.as_bytes(), &damaged).unwrap();
    }
}

#[test]
fn every_match_in_the_table_is_a_real_one() {
    let mut png = Vec::new();

    image::RgbImage::new(2, 2)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();

    let png: std::sync::Arc<[u8]> = png.into();
    let value = |from: &str, kind: Kind| match kind {
        Kind::Text if from == "MultiSelect" => ImportedValue::Text("range".to_string()),
        Kind::Text => ImportedValue::Text("One\nTwo".to_string()),
        Kind::Whole | Kind::Number => ImportedValue::Number(1.0),
        Kind::Bool | Kind::Not => ImportedValue::Bool(true),
        Kind::Color => ImportedValue::Color(1, 2, 3),
        Kind::Image => ImportedValue::Picture(png.clone()),
    };
    let widgets = TABLE
        .widgets
        .iter()
        .enumerate()
        .map(|(n, row)| ImportedWidget {
            class: row.from.to_string(),
            name: format!("W{n}"),
            width: 100,
            height: 30,
            y: n as i64 * 40,
            properties: row
                .properties
                .iter()
                .chain(TABLE.properties)
                .map(|p| ImportedProperty {
                    name: p.from.to_string(),
                    value: value(p.from, p.kind),
                })
                .collect(),
            events: row
                .events
                .iter()
                .chain(TABLE.events)
                .map(|e| ImportedEvent {
                    name: e.from.to_string(),
                    handler: format!("W{n}_{}", e.from),
                    ..ImportedEvent::default()
                })
                .collect(),
            ..ImportedWidget::default()
        })
        .collect();
    let imported = import(&[ImportedForm {
        name: "All".to_string(),
        width: 200,
        height: 900,
        properties: TABLE
            .form
            .iter()
            .map(|p| ImportedProperty {
                name: p.from.to_string(),
                value: value(p.from, p.kind),
            })
            .collect(),
        widgets,
        ..ImportedForm::default()
    }]);
    let missed: Vec<&str> = imported
        .report
        .of(Outcome::NotSupported)
        .map(|e| e.text.as_str())
        .collect();

    assert!(missed.is_empty(), "{missed:?}");
    build(&imported);
}

#[test]
fn a_long_text_gets_the_free_space_beside_it() {
    let label = |name: &str, top: u32, width: u32| {
        format!(
            "   Begin VB.Label {name} \n      Caption = \"Predictions of the chain\"\n      \
             Height = 300\n      Left = 150\n      Top = {top}\n      Width = {width}\n   End\n"
        )
    };
    let button = "   Begin VB.CommandButton Go \n      Height = 300\n      Left = 1500\n      \
                  Top = 900\n      Width = 600\n   End\n";
    let inside = format!(
        "{}{}{}{button}",
        label("Free", 0, 600),
        label("Beside", 900, 600),
        label("Wide", 1800, 4000)
    );
    let imported = import_text(&frm(&inside, ""));

    assert!(bounds(&imported.file, "Free").2 > 150);
    // It stops at the button, and the report says that some of the text may be missing.
    assert_eq!(bounds(&imported.file, "Beside").2, 90);
    assert_eq!(bounds(&imported.file, "Wide").2, 267);
    assert!(reports(
        &imported,
        Outcome::Changed,
        "Form1: Free: its width of 40 is now"
    ));
    assert!(reports(
        &imported,
        Outcome::Changed,
        "Form1: Beside: its text may be cut off"
    ));
    assert!(!reports(
        &imported,
        Outcome::Changed,
        "Form1: Free: its text may be cut off"
    ));
}

#[test]
fn positions_far_off_the_form_are_brought_back() {
    let imported = import_text(&frm(
        "Begin VB.Label Far\r\nCaption = \"Far away\"\r\nLeft = 1E+300\r\nTop = -1E+300\r\n\
         Width = 1E+300\r\nHeight = 1E+300\r\nEnd\r\n\
         Begin VB.Label Near\r\nCaption = \"Near\"\r\nWidth = 150\r\nEnd",
        "",
    ));

    build(&imported);
    assert!(reports(&imported, Outcome::Changed, "Far: "));
}
