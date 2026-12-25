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

//! Tests for importing Delphi and Lazarus forms: five real forms, and small ones for each part of
//! the format.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chassis::app;
use chassis::import::delphi::{Delphi, TABLE};
use chassis::import::matching::{Imported, Kind, convert};
use chassis::import::model::{
    ImportedEvent, ImportedForm, ImportedMenu, ImportedProperty, ImportedValue, ImportedWidget,
};
use chassis::import::report::Outcome;
use chassis::import::{ImportError, MAX_DEPTH, MAX_WIDGETS, Reader, import_file, read_file};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, MenuItem, MenuKind, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::layout::Anchors;
use tempfile::TempDir;

/// The sample forms.
const SAMPLES: [&str; 5] = [
    "DesignerSetup.dfm",
    "JWTDemo.Form.Consumer.dfm",
    "TRegExprRoutinesMain.dfm",
    "frmSettings.dfm",
    "main.lfm",
];

/// Returns where a sample form is.
fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/chassis/import/delphi")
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

/// The text of a 200 by 100 pixel form with some lines in it.
fn dfm(inside: &str) -> String {
    format!(
        "object Form1: TForm1\r\n  ClientHeight = 100\r\n  ClientWidth = 200\r\n{inside}\r\nend\r\n"
    )
}

/// A component with its position and size, and more properties.
fn control(name: &str, class: &str, [x, y, w, h]: [i32; 4], more: &str) -> String {
    format!(
        "object {name}: {class}\nLeft = {x}\nTop = {y}\nWidth = {w}\nHeight = {h}\n{more}\nend\n"
    )
}

/// Reads and imports a form's text, with a unit beside it.
fn import_with(text: &str, unit: &str) -> Imported {
    let forms = Delphi
        .read_with(text.as_bytes(), &|name| match name {
            ".pas" => Ok(unit.as_bytes().to_vec()),
            _ => Err("it is not beside the form".to_string()),
        })
        .unwrap();

    import(&forms)
}

/// Reads and imports a form's text.
fn import_text(text: &str) -> Imported {
    import_with(text, "")
}

/// Returns why a file is refused.
fn refused(bytes: &[u8]) -> String {
    Delphi.read(bytes).unwrap_err().0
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

/// Returns a named property of a widget.
fn property<'a>(file: &'a FormFile, id: &str, name: &str) -> Option<&'a FormValue> {
    object(file, id).properties.iter().find_map(|p| match p {
        Property::Named { name: n, value, .. } if n == name => Some(value),
        _ => None,
    })
}

/// Returns a text property of a widget.
fn text<'a>(file: &'a FormFile, id: &str, name: &str) -> &'a str {
    match property(file, id, name) {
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

/// Returns the handler code, once it is checked that it parses.
fn code(imported: &Imported) -> &str {
    let code = imported.forms[0].code.as_deref().unwrap();

    syn::parse_file(code).unwrap_or_else(|e| panic!("{e}\n{code}"));
    code
}

/// Builds the imported form with real widgets, and makes it larger or smaller.
///
/// Returns where some widgets then are on the form: their left, top, right, and bottom edges.
fn resized(imported: &Imported, by: (i32, i32), ids: &[&str]) -> Vec<[i32; 4]> {
    let bytes = imported.file.to_bytes().unwrap();
    let file = FormFile::from_bytes(&bytes).unwrap();
    let mut engine: Engine = Engine::new(size(640, 480), 30);

    pushrod_widgets::register(engine.widget_registry());

    let handle = engine.load_form(&file, &imported.forms[0].name).unwrap();
    let mut backend = HeadlessBackend::new(size(640, 480));
    let widgets = engine.widgets();

    widgets.draw_loop(&mut backend);

    let form = widgets.get_mut(handle.root()).unwrap();
    let now = form.get_size();

    form.set_size(size(
        now.w.checked_add_signed(by.0).unwrap(),
        now.h.checked_add_signed(by.1).unwrap(),
    ));
    widgets.draw_loop(&mut backend);

    ids.iter()
        .map(|id| {
            let mut at = handle.named(id).unwrap_or_else(|| panic!("no {id}"));
            let extent = widgets.get(at).unwrap().get_size();
            let (mut x, mut y) = (0, 0);

            while at != handle.root() {
                let widget = widgets.get(at).unwrap();
                let origin = widget.get_origin();

                x += origin.x;
                y += origin.y;
                at = widget.get_parent();
            }

            [x, y, x + extent.w as i32, y + extent.h as i32]
        })
        .collect()
}

/// Builds the imported form with real widgets.
fn build(imported: &Imported) {
    resized(imported, (0, 0), &[]);
}

/// Acceptance: five freely licensed forms import, and are where they were.
#[test]
fn the_sample_forms_import_where_they_were() {
    for name in SAMPLES {
        build(&import_path(&sample(name)));
    }

    let settings = import_path(&sample("frmSettings.dfm"));

    assert_eq!(settings.forms[0].name, "SettingsForm");
    assert_eq!(bounds(&settings.file, "OkButton"), (280, 444, 75, 25));
    assert_eq!(
        text(&settings.file, "PageControl1", "pages"),
        "General\nAndroid"
    );
    assert_eq!(bounds(&settings.file, "TabSheet1"), (4, 24, 421, 398));
    // The arrows beside the field are part of it now.
    assert_eq!(
        object(&settings.file, "CompDelayEdit").type_name,
        "pushrod.spin_box"
    );
    assert_eq!(object(&settings.file, "CompDelayEdit").width, 57);

    let consumer = import_path(&sample("JWTDemo.Form.Consumer.dfm"));

    // Its caption is the action's.
    assert_eq!(text(&consumer.file, "btnCustomJWS", "text"), "Build JWS");
    assert_eq!(
        text(&consumer.file, "btnCustomJWS", "action"),
        "actBuildJWS"
    );
    assert_eq!(text(&consumer.file, "edtIssuer_Label", "text"), "Issuer");
    assert_eq!(
        text(&consumer.file, "edtIssuedAtDate", "text"),
        "2015-07-22"
    );

    let setup = import_path(&sample("DesignerSetup.dfm"));

    assert_eq!(setup.file.resources.images.iter().count(), 1);
    assert_eq!(
        object(&setup.file, "LanguageButton").type_name,
        "pushrod.image_button"
    );
    assert_eq!(object(&setup.file, "Bevel1").type_name, "pushrod.separator");

    let tracker = import_path(&sample("main.lfm"));
    let bar = &tracker
        .file
        .resources
        .menus
        .by_name("FormTrackerModifyMenu")
        .unwrap()
        .value;

    assert_eq!(bar.items.len(), 6);
    assert!(
        text(&tracker.file, "StringGridTorrentData", "columns")
            .starts_with("Torrent File,Info Filename,Torrent Version")
    );

    let search = import_path(&sample("TRegExprRoutinesMain.dfm"));

    assert_eq!(text(&search.file, "edPhone", "text"), "555-1234");
}

/// Acceptance: every handler of the samples is one function with its Pascal above it.
#[test]
fn every_handler_has_a_function_with_its_pascal() {
    let mut count = 0;

    for name in SAMPLES {
        let (_, forms) = read_file(&sample(name)).unwrap();
        let imported = import_path(&sample(name));
        let mut widgets = forms[0].widgets.iter().collect::<Vec<_>>();
        let mut menus = forms[0].menus.iter().collect::<Vec<_>>();
        let mut events = forms[0].events.iter().collect::<Vec<_>>();

        while let Some(widget) = widgets.pop() {
            widgets.extend(&widget.children);
            events.extend(&widget.events);
        }

        while let Some(menu) = menus.pop() {
            menus.extend(&menu.items);
            events.extend(&menu.events);
        }

        // A heading may go over two lines.
        let pascal: String = code(&imported)
            .to_lowercase()
            .replace("\n//", "")
            .split_whitespace()
            .collect();
        let handlers: HashSet<&str> = events.iter().map(|e| e.handler.as_str()).collect();

        for handler in &handlers {
            let heading = format!("proceduret{}.{handler}(", forms[0].name).to_lowercase();

            assert_eq!(pascal.matches(&heading).count(), 1, "{name}: {handler}");
        }

        count += handlers.len();
    }

    assert!(count > 60, "{count}");
}

/// Acceptance: a text and a binary file give the same form.
#[test]
fn a_binary_file_gives_the_same_form_as_text() {
    let text = fs::read(sample("frmSettings.dfm")).unwrap();
    let binary = fs::read(sample("binary/frmSettings.dfm")).unwrap();

    assert!(binary.starts_with(b"TPF0"));
    assert_eq!(Delphi.read(&binary), Delphi.read(&text));
}

/// Acceptance: aligned panels resize as in the original, when the form grows and when it shrinks.
#[test]
fn aligned_panels_resize_as_in_the_original() {
    let imported = import_text(&dfm(&format!(
        "{}{}{}{}{}",
        control("Bar", "TPanel", [0, 0, 200, 20], "Align = alTop"),
        control("Status", "TStatusBar", [0, 80, 200, 20], ""),
        control("Tree", "TTreeView", [0, 20, 50, 60], "Align = alLeft"),
        control("Tools", "TPanel", [170, 20, 30, 60], "Align = alRight"),
        control(
            "Body",
            "TPanel",
            [50, 20, 120, 60],
            &format!(
                "Align = alClient\nBevelOuter = bvNone\n{}{}",
                control("Head", "TPanel", [0, 0, 120, 10], "Align = alTop"),
                control("Page", "TMemo", [0, 10, 120, 50], "Align = alClient")
            )
        ),
    )));
    let ids = ["Bar", "Status", "Tree", "Tools", "Body", "Head", "Page"];

    // Layouts do it.
    assert!(reports(
        &imported,
        Outcome::Brought,
        "Form1: a column layout arranges what is in it"
    ));
    assert!(reports(
        &imported,
        Outcome::Brought,
        "Body: a column layout arranges what is in it"
    ));

    for (dx, dy) in [(0, 0), (100, 40), (-60, -30)] {
        assert_eq!(
            resized(&imported, (dx, dy), &ids),
            [
                [0, 0, 200 + dx, 20],
                [0, 80 + dy, 200 + dx, 100 + dy],
                [0, 20, 50, 80 + dy],
                [170 + dx, 20, 200 + dx, 80 + dy],
                [50, 20, 170 + dx, 80 + dy],
                [50, 20, 170 + dx, 30],
                [50, 30, 170 + dx, 80 + dy],
            ],
            "{dx}, {dy}"
        );
    }
}

/// Acceptance: the aligned panels of a sample do so too.
#[test]
fn a_samples_panels_resize_as_in_the_original() {
    let imported = import_path(&sample("main.lfm"));
    let ids = ["GroupBoxNewTracker", "Splitter1", "GroupBoxPresentTracker"];

    for (dx, dy) in [(0, 0), (150, 90), (-300, -200)] {
        assert_eq!(
            resized(&imported, (dx, dy), &ids),
            [
                [5, 25, 1174 + dx, 226],
                [5, 226, 1174 + dx, 231],
                [5, 231, 1174 + dx, 604 + dy],
            ],
            "{dx}, {dy}"
        );
    }
}

/// Controls that are lower than their text needs do not keep their container from a layout.
#[test]
fn aligned_lines_of_text_get_a_layout() {
    for (class, height) in [
        ("TCheckBox", 17),
        ("TRadioButton", 17),
        ("TEdit", 21),
        ("TSpinEdit", 22),
    ] {
        let imported = import_text(&dfm(&format!(
            "{}{}{}",
            control("First", class, [0, 0, 200, height], "Align = alTop"),
            control("Second", class, [0, height, 200, height], "Align = alTop"),
            control(
                "Body",
                "TPanel",
                [0, 2 * height, 200, 100 - 2 * height],
                "Align = alClient"
            ),
        )));

        assert!(
            reports(
                &imported,
                Outcome::Brought,
                "Form1: a column layout arranges what is in it"
            ),
            "{class}"
        );
        assert_eq!(
            resized(&imported, (40, 30), &["First", "Second", "Body"]),
            [
                [0, 0, 240, height],
                [0, height, 240, 2 * height],
                [0, 2 * height, 240, 130],
            ],
            "{class}"
        );
    }
}

/// What is in a widget that holds none in Pushrod keeps its size, whatever is around it.
#[test]
fn aligned_controls_in_a_status_bar_keep_their_size() {
    let status = control(
        "Status",
        "TStatusBar",
        [0, 80, 200, 20],
        &control("Done", "TProgressBar", [150, 0, 50, 20], "Align = alRight"),
    );

    for beside in [
        control("Loose", "TButton", [10, 10, 50, 25], ""),
        control("Body", "TPanel", [0, 0, 200, 80], "Align = alClient"),
    ] {
        let imported = import_text(&dfm(&format!("{beside}{status}")));

        assert_eq!(bounds(&imported.file, "Done"), (150, 80, 50, 20));
        assert!(
            !imported
                .file
                .symbols
                .iter()
                .any(|s| s.name == "Status_Space")
        );
        assert_eq!(
            resized(&imported, (40, 30), &["Status", "Done"]),
            [[0, 110, 240, 130], [150, 80, 200, 100]]
        );
    }
}

/// Anchored controls, and aligned ones beside controls that are not, follow the edges they did.
#[test]
fn anchored_controls_follow_their_edges() {
    let imported = import_text(&dfm(&format!(
        "{}{}{}{}",
        control("Bar", "TPanel", [0, 0, 200, 20], "Align = alTop"),
        control(
            "Ok",
            "TButton",
            [150, 70, 40, 20],
            "Anchors = [akRight, akBottom]"
        ),
        control(
            "Body",
            "TMemo",
            [10, 30, 180, 30],
            "Anchors = [akLeft, akTop, akRight, akBottom]"
        ),
        control("Loose", "TButton", [10, 70, 40, 20], ""),
    )));
    let ids = ["Bar", "Ok", "Body", "Loose"];

    assert_eq!(
        object(&imported.file, "Ok").anchors,
        u32::from((Anchors::RIGHT | Anchors::BOTTOM).bits())
    );
    assert!(reports(
        &imported,
        Outcome::Brought,
        "Ok: anchored to: right, bottom"
    ));

    for (dx, dy) in [(0, 0), (100, 40), (-60, -20)] {
        assert_eq!(
            resized(&imported, (dx, dy), &ids),
            [
                [0, 0, 200 + dx, 20],
                [150 + dx, 70 + dy, 190 + dx, 90 + dy],
                [10, 30, 190 + dx, 60 + dy],
                [10, 70, 50, 90],
            ],
            "{dx}, {dy}"
        );
    }
}

#[test]
fn anchors_with_no_match_are_reported() {
    let imported = import_text(&dfm(&control(
        "Middle",
        "TButton",
        [80, 40, 40, 20],
        "Anchors = [akTop]",
    )));

    assert_eq!(object(&imported.file, "Middle").anchors, 0);
    assert!(reports(
        &imported,
        Outcome::Changed,
        "Form1: Middle: it is anchored to no edge of its width"
    ));
}

/// Lazarus can anchor a control to another one.
#[test]
fn controls_anchored_to_each_other_move_together() {
    let imported = import_text(&dfm(&format!(
        "LCLVersion = '3.6.0.0'\n{}{}{}",
        control(
            "Last",
            "TButton",
            [150, 70, 50, 20],
            "AnchorSideRight.Control = Owner\nAnchorSideRight.Side = asrBottom\n\
             Anchors = [akTop, akRight]"
        ),
        control(
            "Next",
            "TButton",
            [100, 70, 50, 20],
            "AnchorSideRight.Control = Last\nAnchors = [akTop, akRight]"
        ),
        control(
            "Wide",
            "TEdit",
            [0, 66, 100, 24],
            "AnchorSideRight.Control = Next\nAnchors = [akTop, akLeft, akRight]"
        ),
    )));

    assert_eq!(
        resized(&imported, (30, 0), &["Last", "Next", "Wide"]),
        [[180, 70, 230, 90], [130, 70, 180, 90], [0, 66, 130, 90]]
    );
}

/// The unit beside the form of the next tests.
const UNIT: &str = "unit Unit1;\r\ninterface\r\nimplementation\r\n\
    procedure TForm1.SaveClick(Sender: TObject);\r\nbegin\r\n  Save;\r\nend;\r\n\
    procedure TForm1.Unused;\r\nbegin\r\nend;\r\nend.\r\n";

#[test]
fn a_handler_is_one_function_with_its_pascal_above() {
    let imported = import_with(
        &dfm(&format!(
            "OnCreate = FormCreate\n{}{}",
            control(
                "Save1",
                "TButton",
                [0, 0, 50, 25],
                "Caption = '&Save && go'\nOnClick = SaveClick"
            ),
            control(
                "Save2",
                "TEdit",
                [0, 30, 50, 25],
                "OnExit = SaveClick\nOnMouseMove = SaveClick"
            ),
        )),
        UNIT,
    );
    let code = code(&imported);

    assert_eq!(text(&imported.file, "Save1", "text"), "_Save & go");
    assert!(
        code.contains(
            "// Imported from SaveClick\n//     procedure TForm1.SaveClick(Sender: TObject);\n\
             //     begin\n//       Save;\n//     end;\npub fn save_click("
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "pub fn on_save1_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {\n    \
             save_click(state, ui);\n}"
        ),
        "{code}"
    );
    assert!(code.contains("    if !focused {\n        save_click(state, ui);\n    }\n"));
    assert_eq!(code.matches("fn save_click").count(), 1);
    // Nothing in Pushrod calls it, and its code is not in the unit.
    assert!(code.contains("#[allow(dead_code)]\npub fn form_create("));
    // The rest stays in the unit.
    assert!(!code.contains("Unused"));
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Save2: event OnMouseMove: SaveClick is a function in the handler file"
    ));
}

/// The unit is the one with the form's own name, whatever the form says.
#[test]
fn the_unit_is_found_beside_the_form() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("Unit.One.dfm");
    let form = dfm(&control(
        "Save1",
        "TButton",
        [0, 0, 50, 25],
        "OnClick = SaveClick",
    ));

    fs::write(&path, &form).unwrap();

    let imported = import_path(&path);

    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Form1: the code of its events is in its .pas file: it is not beside the form"
    ));
    assert!(code(&imported).contains("pub fn save_click("));

    // Windows does not mind the case of a name.
    fs::write(dir.path().join("UNIT.ONE.PAS"), UNIT).unwrap();
    assert!(code(&import_path(&path)).contains("//       Save;\n"));

    fs::remove_file(dir.path().join("UNIT.ONE.PAS")).unwrap();
    fs::write(dir.path().join("Unit.One.pp"), UNIT).unwrap();
    assert!(code(&import_path(&path)).contains("//       Save;\n"));
}

#[test]
fn actions_give_their_captions_and_names() {
    let imported = import_with(
        &dfm(&format!(
            "Menu = MainMenu1\n{}{}\
             object MainMenu1: TMainMenu\nobject File1: TMenuItem\nCaption = '&File'\n\
             object Save2: TMenuItem\nAction = ActSave\nend\n\
             object N1: TMenuItem\nCaption = '-'\nend\n\
             object Exit1: TMenuItem\nCaption = 'E&xit'\nShortCut = 32856\nend\nend\nend\n\
             object PopupMenu1: TPopupMenu\nobject Copy1: TMenuItem\nCaption = 'Copy'\nend\nend\n\
             object ActionList1: TActionList\nobject ActSave: TAction\nCaption = '&Save'\n\
             Hint = 'Saves it'\nShortCut = 16467\nEnabled = False\nOnExecute = SaveClick\nend\nend\n",
            control("Save1", "TButton", [0, 0, 50, 25], "Action = ActSave"),
            control(
                "Save3",
                "TButton",
                [0, 30, 50, 25],
                "Action = ActSave\nCaption = 'Now'"
            ),
        )),
        UNIT,
    );
    let file = &imported.file;
    let bar = &file.resources.menus.by_name("Form1Menu").unwrap().value;
    let popup = &file.resources.menus.by_name("PopupMenu1").unwrap().value;

    assert_eq!(text(file, "Save1", "text"), "_Save");
    assert_eq!(text(file, "Save1", "tooltip"), "Saves it");
    assert_eq!(text(file, "Save1", "action"), "ActSave");
    assert_eq!(
        property(file, "Save1", "enabled"),
        Some(&FormValue::Bool(false))
    );
    assert_eq!(text(file, "Save3", "text"), "Now");
    assert_eq!(bar.kind, MenuKind::Bar);
    assert_eq!(
        bar.items,
        [MenuItem::submenu(
            "_File",
            vec![
                MenuItem::command("_Save", "ActSave")
                    .with_shortcut("Ctrl+S")
                    .with_enabled(false),
                MenuItem::Separator,
                MenuItem::command("E_xit", "Exit1").with_shortcut("Alt+X"),
            ]
        )]
    );
    assert_eq!(popup.kind, MenuKind::Context);
    assert_eq!(popup.items, [MenuItem::command("Copy", "Copy1")]);
    assert!(code(&imported).contains("//       Save;\n"));
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Form1: event OnExecute of the action ActSave: SaveClick is a function"
    ));
    build(&imported);
}

#[test]
fn a_page_control_is_tabs_and_a_panel_for_each_page() {
    let page = |name: &str, more: &str| {
        format!("object {name}: TTabSheet\nCaption = '&{name} tab'\n{more}end\n")
    };
    let imported = import_with(
        &dfm(&control(
            "Pages1",
            "TPageControl",
            [0, 0, 200, 100],
            &format!(
                "ActivePage = Two\nAlign = alClient\nOnChange = SaveClick\n{}{}",
                page("One", &control("Go", "TButton", [5, 6, 50, 25], "")),
                page("Two", "")
            ),
        )),
        UNIT,
    );
    let file = &imported.file;

    assert_eq!(object(file, "Pages1").type_name, "pushrod.tab_view");
    assert_eq!(text(file, "Pages1", "pages"), "One tab\nTwo tab");
    assert_eq!(property(file, "One", "hidden"), None);
    assert_eq!(
        property(file, "Two", "hidden"),
        Some(&FormValue::Bool(true))
    );
    assert_eq!(bounds(file, "Go"), (5, 6, 50, 25));
    assert!(code(&imported).contains("pub fn on_pages1_selection_changed("));
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Form1: Pages1: its page Two was shown first"
    ));
    assert_eq!(
        resized(&imported, (20, 10), &["Pages1", "One", "Go"]),
        [[0, 0, 220, 24], [4, 24, 216, 106], [9, 30, 59, 55]]
    );
}

#[test]
fn controls_become_the_nearest_widget() {
    let bmp = "424D3E000000000000003600000028000000020000000100000001001800000000000800000000000000\
               000000000000000000000000FF00FF0000FF0000";
    let imported = import_text(&dfm(&[
        control(
            "Edit",
            "TSpinEdit",
            [0, 0, 60, 24],
            "MaxValue = 9\nMinValue = 1\nValue = 3",
        ),
        control(
            "Size",
            "TRadioGroup",
            [0, 30, 90, 60],
            "Caption = 'Size'\nItemIndex = 1\nItems.Strings = (\n'Small'\n'Large')",
        ),
        control(
            "Many",
            "TListBox",
            [100, 0, 50, 20],
            "MultiSelect = True\nItems.Strings = ('a'\n'b')",
        ),
        control("Say", "TPanel", [100, 30, 50, 20], "Caption = 'Hello'"),
        control(
            "Plain",
            "TPanel",
            [100, 60, 50, 20],
            "BevelOuter = bvNone\nColor = clRed",
        ),
        control("Ball", "TShape", [160, 0, 20, 20], "Shape = stCircle"),
        control("Side", "TBevel", [160, 30, 20, 40], "Shape = bsRightLine"),
        control("Roll", "TScrollBar", [185, 0, 15, 90], "Kind = sbVertical"),
        control(
            "Pick",
            "TBitBtn",
            [160, 75, 25, 25],
            &format!(
                "NumGlyphs = 2\nGlyph.Data = {{{:08X}{bmp}}}",
                62u32.swap_bytes()
            ),
        ),
        "object Timer1: TTimer\nInterval = 50\nOnTimer = Tick\nLeft = 5\nTop = 5\nend\n"
            .to_string(),
    ]
    .concat()));
    let file = &imported.file;

    assert_eq!(object(file, "Edit").type_name, "pushrod.spin_box");
    assert_eq!(text(file, "Size", "title"), "Size");
    assert_eq!(text(file, "Size_2", "text"), "Large");
    assert_eq!(
        property(file, "Size_2", "checked"),
        Some(&FormValue::Bool(true))
    );
    assert_eq!(text(file, "Many", "items"), "a\nb");
    assert_eq!(text(file, "Many", "selection_mode"), "range");
    assert_eq!(object(file, "Say").type_name, "pushrod.boxed_label");
    assert_eq!(object(file, "Plain").type_name, "pushrod.panel");
    assert_eq!(
        property(file, "Plain", "color"),
        Some(&FormValue::Color(Color::RGB(255, 0, 0)))
    );
    assert_eq!(text(file, "Ball", "title"), "TShape (stCircle): Ball");
    assert_eq!(bounds(file, "Side"), (179, 30, 1, 40));
    assert_eq!(
        property(file, "Roll", "vertical"),
        Some(&FormValue::Bool(true))
    );
    // Only the first of the glyph's two pictures.
    assert_eq!(object(file, "Pick").type_name, "pushrod.image_button");
    assert_eq!(
        pushrod::image_data::png_size(&file.resources.images.iter().next().unwrap().value),
        Some(size(1, 1))
    );
    assert!(!file.symbols.iter().any(|s| s.name == "Timer1"));
    assert!(reports(
        &imported,
        Outcome::NotSupported,
        "Form1: Timer1: a TTimer is nothing to see, so it is not on the form (Interval = 50)"
    ));
    assert!(code(&imported).contains("pub fn tick("));
    build(&imported);
}

/// The keyboard goes through the controls in the original's order.
#[test]
fn controls_are_in_tab_order_and_labels_behind() {
    let imported = import_text(&dfm(&format!(
        "{}{}{}",
        control("Second", "TEdit", [0, 0, 50, 24], "TabOrder = 1"),
        control("First", "TEdit", [0, 30, 50, 24], "TabOrder = 0"),
        control("Name1", "TLabel", [100, 0, 50, 20], "Caption = 'Name'"),
    )));
    let order: Vec<&str> = imported
        .file
        .symbols
        .iter()
        .map(|s| s.name.as_str())
        .collect();

    assert_eq!(order, ["Name1", "First", "Second"]);
}

#[test]
fn a_form_drawn_for_more_dots_is_scaled() {
    let form = |scaled: &str| {
        format!(
            "object Form1: TForm1\nClientHeight = 300\nClientWidth = 600\nPixelsPerInch = 144\n\
             {scaled}\n{}end",
            control("Go", "TButton", [30, 60, 150, 45], "")
        )
    };

    assert_eq!(
        bounds(&import_text(&form("")).file, "Go"),
        (20, 40, 100, 30)
    );
    assert_eq!(
        bounds(&import_text(&form("Scaled = False")).file, "Go"),
        (30, 60, 150, 45)
    );
}

/// A form saved with only the size of its window.
#[test]
fn the_size_inside_the_borders_is_found() {
    let form =
        |inside: &str| format!("object Form1: TForm1\nWidth = 216\nHeight = 139\n{inside}\nend");
    let inner = |text: String| {
        let form = Delphi.read(text.as_bytes()).unwrap().remove(0);

        (form.width, form.height)
    };

    assert_eq!(inner(form("")), (200, 100));
    assert_eq!(inner(form("DesignSize = (\n208\n112)")), (208, 112));
    assert_eq!(
        inner(form(&control(
            "All",
            "TPanel",
            [0, 0, 208, 105],
            "Align = alClient"
        ))),
        (208, 105)
    );
}

#[test]
fn other_files_are_refused_with_a_reason() {
    for (bytes, message) in [
        (&b""[..], "it is not a Delphi or Lazarus form"),
        (b"unit Unit1;", "it is not a Delphi or Lazarus form"),
        (b"\0\x01\x02", "it is not a Delphi or Lazarus form"),
        (b"TPF0", "it is damaged: it ends too early"),
        (
            b"object Form1: TForm1\nLeft = 1",
            "it is damaged: line 2 is where TForm1 should end",
        ),
    ] {
        let error = refused(bytes);

        assert!(error.starts_with(message), "{error}");
    }
}

#[test]
fn forms_that_are_too_large_are_refused() {
    let nested = |depth: usize| {
        dfm(&format!(
            "{}{}",
            "object P: TPanel\nWidth = 9\nHeight = 9\n".repeat(depth),
            "end\n".repeat(depth)
        ))
    };

    import_text(&nested(MAX_DEPTH));
    assert!(refused(nested(MAX_DEPTH + 1).as_bytes()).contains("32 deep"));
    assert!(refused(nested(100_000).as_bytes()).contains("32 deep"));

    let label = "object L: TLabel\nend\n";

    import_text(&dfm(&label.repeat(MAX_WIDGETS - 1)));
    assert!(refused(dfm(&label.repeat(MAX_WIDGETS)).as_bytes()).contains("5000 components"));
    assert!(refused(dfm(&"OnA = B\n".repeat(20_001)).as_bytes()).contains("20000 events"));
    assert!(refused(dfm(&format!("A = ({})", "1 ".repeat(500_000))).as_bytes()).contains("values"));
}

/// The choices of all groups count as widgets, and their events as events, before they are made.
#[test]
fn groups_with_too_many_choices_are_refused() {
    let group = |choices: usize, more: &str| {
        control(
            "Size",
            "TRadioGroup",
            [0, 0, 90, 60],
            &format!("{more}Items.Strings = ({})", "'a' ".repeat(choices)),
        )
    };
    let half = MAX_WIDGETS / 2;

    Delphi
        .read(dfm(&group(half, "").repeat(2)).as_bytes())
        .unwrap();
    assert!(refused(dfm(&group(MAX_WIDGETS + 1, "")).as_bytes()).contains("5000 widgets"));
    assert!(refused(dfm(&group(half + 1, "").repeat(2)).as_bytes()).contains("5000 widgets"));
    assert!(refused(dfm(&group(half, &"OnClick = B\n".repeat(9))).as_bytes()).contains("events"));
}

/// The choices of a group share a function, so its Pascal is kept once.
#[test]
fn only_the_first_choice_has_the_code() {
    let text = dfm(&control(
        "Size",
        "TRadioGroup",
        [0, 0, 90, 60],
        "OnClick = SaveClick\nItems.Strings = ('a' 'b' 'c')",
    ));
    let forms = Delphi
        .read_with(text.as_bytes(), &|_| Ok(UNIT.as_bytes().to_vec()))
        .unwrap();
    let with_code: Vec<bool> = forms[0].widgets[0]
        .children
        .iter()
        .map(|choice| !choice.events[0].code.is_empty())
        .collect();
    let imported = import(&forms);
    let code = code(&imported);

    assert_eq!(with_code, [true, false, false]);
    assert_eq!(code.matches("//       Save;\n").count(), 1);
    assert_eq!(code.matches("    save_click(state, ui);").count(), 3);
}

/// Every place a form or its unit could be cut off, and every byte damaged.
#[test]
fn damaged_files_never_crash() {
    let form = dfm(&format!(
        "{}{}{}",
        control(
            "Pages1",
            "TPageControl",
            [0, 0, 200, 60],
            "Align = alTop\nobject S: TTabSheet\nCaption = 'S'#233\nend"
        ),
        control(
            "Go",
            "TBitBtn",
            [0, 0, 9, 9],
            "Anchors = [akRight]\nGlyph.Data = {02000000424D}\nOnClick = SaveClick"
        ),
        "object L: TListView\nColumns = <item\nCaption = 'x'\nend>\nend"
    ));
    let binary = fs::read(sample("binary/frmSettings.dfm")).unwrap();
    let read = |form: &[u8], unit: &[u8]| -> Result<(), ImportError> {
        import(&Delphi.read_with(form, &|_| Ok(unit.to_vec()))?);
        Ok(())
    };

    read(form.as_bytes(), UNIT.as_bytes()).unwrap();

    for at in 0..form.len() {
        let mut damaged = form.clone().into_bytes();

        damaged[at] ^= 0x15;
        let _ = read(&damaged, UNIT.as_bytes());
        let _ = read(&form.as_bytes()[..at], UNIT.as_bytes());
    }

    for at in 0..binary.len() {
        let mut damaged = binary.clone();

        damaged[at] ^= 0x15;
        let _ = read(&damaged, b"");
        assert!(read(&binary[..at], b"").is_err());
    }

    for at in 0..UNIT.len() {
        read(form.as_bytes(), &UNIT.as_bytes()[..at]).unwrap();
    }
}

#[test]
fn positions_far_off_the_form_are_brought_back() {
    let imported = import_text(&dfm(
        "object Far: TButton\nLeft = 9223372036854775807\nTop = -9223372036854775808\n\
         Width = 1E300\nHeight = 9223372036854775807\nAlign = alClient\nend",
    ));

    build(&imported);
    assert!(reports(&imported, Outcome::Changed, "Far: "));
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
    // One widget for each match, since two properties may become the same one.
    let mut widgets = Vec::new();

    for row in TABLE.widgets {
        let mut add = |properties: Vec<ImportedProperty>, events: Vec<ImportedEvent>| {
            let n = widgets.len();

            widgets.push(ImportedWidget {
                class: row.from.to_string(),
                name: format!("W{n}"),
                width: 100,
                height: 30,
                y: n as i64 * 40,
                properties,
                events,
                ..ImportedWidget::default()
            });
        };

        for p in row.properties.iter().chain(TABLE.properties) {
            add(
                vec![ImportedProperty {
                    name: p.from.to_string(),
                    value: value(p.from, p.kind),
                }],
                Vec::new(),
            );
        }

        for e in row.events.iter().chain(TABLE.events) {
            add(
                Vec::new(),
                vec![ImportedEvent {
                    name: e.from.to_string(),
                    handler: "Handler".to_string(),
                    named: true,
                    ..ImportedEvent::default()
                }],
            );
        }
    }

    let imported = import(&[ImportedForm {
        name: "All".to_string(),
        width: 200,
        height: 900,
        widgets,
        menus: vec![ImportedMenu::default()],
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
