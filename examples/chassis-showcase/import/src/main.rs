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

//! Makes `showcase.prsc` from the hand-written Showcase: the first version of every
//! form, before anyone opens the project in Chassis.
//!
//! ```sh
//! cargo run -p chassis-showcase-import
//! cargo run -p pushrod-chassis -- generate examples/chassis-showcase
//! ```
//!
//! It builds the hand-written main window and each of its pages without a window, then saves
//! each widget tree as a form with Pushrod's form writer:
//!
//! * `MainWindow`: the page list, the page area, the event log, and the property panel.
//! * One `<Name>Page` form per page of `pushrod-showcase`, in the page list's order.
//! * `ContactForm`, the strings, and the image of `pushrod-showcase/resources/showcase.prsc`.
//!
//! A widget a form file cannot hold (see `pushrod_widgets::registry::UNREGISTERED`) is saved as
//! a plain panel with the same place, size, and layout parameters, named `HOST_<n>` unless
//! [`symbols`] names it; the page's `setup` function replaces the panel with the real widget.
//! A layout a form file cannot hold is left out, and `setup` sets it.
//!
//! **Running it again starts over**: it rewrites the resource file, so changes made in Chassis
//! since are lost.  It never changes a handler file that exists; it only adds a starter file
//! for a form that has none, and rewrites `src/forms/mod.rs`.  Use `--report` to print what
//! would be written (each form, its host panels, and its unsaved layouts) and change nothing.

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::form::writer::FormWriter;
use pushrod::form::{FormFile, FormValue, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::layout::Row;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_showcase::property_panel::PageRoot;
use pushrod_showcase::registry::Registry;
use pushrod_showcase::shell::{self, ShowcaseState, WINDOW_H, WINDOW_W};
use pushrod_showcase::tour;
use pushrod_widgets::prelude::*;
use std::any::{Any, TypeId};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The names the handlers know widgets by: for a page, each widget's path from the page's root
/// (the index of each child among its parent's children) and its ID symbol.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// The paths and their symbols; empty for a form whose code needs no widget by name.
fn symbols(form: &str) -> &'static [(&'static [usize], &'static str)] {
    match form {
        "MainWindow" => &[
            (&[0, 0], "SEARCH"),
            (&[0, 1], "LIST_HOST"),
            (&[1, 0, 0], "TITLE"),
            (&[1, 0, 1], "COPY_HOST"),
            (&[1, 0, 2], "SOURCE"),
            (&[1, 1], "DESCRIPTION"),
            (&[1, 2], "PAGE_HOST"),
            (&[1, 3, 0, 1], "EVENT_COUNT"),
            (&[1, 3, 0, 2], "KIND"),
            (&[1, 3, 0, 3], "ENGINE_EVENTS"),
            (&[1, 3, 0, 4], "PAUSE"),
            (&[1, 3, 0, 5], "CLEAR"),
            (&[1, 3, 1], "LOG_HOST"),
            (&[2, 0], "PROPERTIES_TITLE"),
            (&[2, 1], "PROPERTIES_HOST"),
            (&[2, 2], "STATUS"),
            (&[2, 3], "RESET"),
        ],
        "TextPage" => &[
            (&[2], "JUSTIFY_CENTER"),
            (&[3], "JUSTIFY_RIGHT"),
            (&[5], "TRUNCATE_END"),
            (&[6], "TRUNCATE_START"),
            (&[7], "TRUNCATE_MIDDLE"),
            (&[9], "PARAGRAPH"),
            (&[11], "SELECTABLE"),
        ],
        "ChoiceButtonPage" => &[
            (&[2], "SIZE_HOST"),
            (&[5], "ALIGN_HOST"),
            (&[7], "DISABLED_HOST"),
        ],
        "ComboBoxPage" => &[
            (&[2], "FONT_HOST"),
            (&[5], "SIZE_HOST"),
            (&[7], "DISABLED_HOST"),
        ],
        "SdlCanvasPage" => &[
            (&[1], "WAVE_HOST"),
            (&[2], "CONTINUOUS"),
            (&[4], "KEYED_HOST"),
        ],
        "GpuCanvasPage" => &[(&[1], "CANVAS_HOST")],
        "GlCanvasPage" => &[(&[1], "CANVAS_HOST"), (&[2], "SPIN")],
        "MeshesPage" => &[(&[1], "MESH_HOST")],
        "EguiPage" => &[
            (&[1], "NAME"),
            (&[2], "SEND"),
            (&[3], "STATUS"),
            (&[4], "PANEL_HOST"),
        ],
        "TrayIconPage" => &[
            (&[1], "STATUS"),
            (&[2], "SHOW"),
            (&[3], "PAUSE"),
            (&[5], "CHOSEN"),
        ],
        "SpinnerPage" => &[(&[1], "BUSY"), (&[7], "OUTLINE")],
        "SpinBoxPage" => &[(&[6], "EXPRESSION"), (&[7], "WHOLE_NUMBER")],
        "MessageBarPage" => &[(&[1], "BAR_HOST"), (&[2], "SHOW"), (&[3], "HIDE")],
        "BadgesPage" => &[
            (&[3], "COUNT"),
            (&[4], "CAPPED"),
            (&[5], "TABS"),
            (&[6], "ROWS"),
        ],
        "ThemesPage" => &[(&[3], "SAND_HOST")],
        "SkinsPage" => &[(&[3], "PEBBLE_HOST")],
        "TextAreaPage" => &[(&[1], "NOTES_HOST"), (&[3], "LOG_HOST")],
        "StatusBarPage" => &[
            (&[1], "SAVED_HOST"),
            (&[3], "EDITOR_HOST"),
            (&[5], "EMPTY_HOST"),
        ],
        "ToolbarPage" => &[
            (&[1], "TEXT_HOST"),
            (&[3], "ICONS_HOST"),
            (&[5], "NARROW_HOST"),
        ],
        "MenuBarAndMenusPage" => &[(&[1], "MENU_BAR_HOST")],
        "ImageListAndIconsPage" => &[
            (&[1], "TOOLBAR_HOST"),
            (&[2], "MENU_BAR_HOST"),
            (&[8], "TREE"),
        ],
        "FlowLayoutPage" => &[(&[1], "WIDE"), (&[3], "NARROW"), (&[5], "WIDTH")],
        "GridLayoutPage" => &[(&[1], "NARROW"), (&[3], "WIDE"), (&[5], "WIDTH")],
        "TextFieldPage" => &[
            (&[1], "NAME"),
            (&[2], "CITY"),
            (&[3], "PASSWORD"),
            (&[4], "PIN"),
            (&[5], "SHORTCUTS"),
            (&[9], "SHIP_TO"),
            (&[10], "DATE"),
            (&[11], "ZIP"),
            (&[13], "CLUSTERS"),
        ],
        "StringsAndImagesByIdPage" => &[
            (&[1], "FORM_TITLE"),
            (&[2], "GREETING"),
            (&[3], "GOODBYE"),
            (&[5], "BY_NAME"),
            (&[7], "LOGO"),
        ],
        "PointerShapesPage" => &[
            (&[1], "GRID"),
            (&[3], "SPLIT_HOST"),
            (&[5], "SEARCH_HOST"),
            (&[8], "SOURCE"),
            (&[9], "TRASH"),
            (&[10], "READ_ONLY"),
            (&[11], "SYSTEM"),
            (&[12], "HIDE"),
            (&[13], "PROGRESS"),
            (&[14], "WAIT"),
            (&[15], "READOUT"),
        ],
        "GesturesPage" => &[
            (&[2], "FLICK_HEADING"),
            (&[3, 0], "PINCH_HOST"),
            (&[4, 0], "ZOOMED_HOST"),
            (&[5, 0], "LIST"),
            (&[5, 1], "MOTION_HOST"),
            (&[6], "PINCH_NOTE"),
            (&[8], "REDUCE"),
        ],
        "RightToLeftLayoutPage" => &[
            (&[2, 0], "LTR_MENU_HOST"),
            (&[3], "RTL_FORM"),
            (&[3, 0], "RTL_MENU_HOST"),
            (&[3, 1, 0, 0, 1], "RTL_NAME"),
            (&[5], "WHOLE_WINDOW"),
        ],
        "AppearancePage" => &[(&[10], "NAME"), (&[11], "LOCKED")],
        "FocusAndTabPage" => &[
            (&[1], "FIRST_NAME"),
            (&[2], "LAST_NAME"),
            (&[10], "ALWAYS"),
            (&[11], "READOUT"),
        ],
        "LayersPage" => &[
            (&[1, 0], "PARENT_LINE"),
            (&[1, 1], "AUTO_LINE"),
            (&[1, 2], "OWN_LINE"),
            (&[1, 3], "MOVING"),
            (&[2], "MOVE"),
            (&[3], "HIDE"),
            (&[4], "REFRESH"),
            (&[5], "READOUT"),
            (&[7], "REDRAWS"),
        ],
        "DialogsAndAlertsPage" => &[
            (&[1], "INFORMATION"),
            (&[2], "WARNING"),
            (&[3], "QUESTION"),
            (&[5], "RESULT"),
        ],
        "LocalizationPage" => &[
            (&[1, 2], "EN_AMOUNT"),
            (&[1, 11], "EN_OPEN"),
            (&[1, 12], "EN_CANCEL"),
            (&[2], "EN_NOTE"),
            (&[4, 2], "DE_AMOUNT"),
            (&[4, 11], "DE_OPEN"),
            (&[4, 12], "DE_CANCEL"),
            (&[5], "DE_NOTE"),
            (&[7, 2], "FR_AMOUNT"),
            (&[7, 11], "FR_OPEN"),
            (&[7, 12], "FR_CANCEL"),
            (&[8], "FR_NOTE"),
            (&[10], "AMOUNT_HOST"),
            (&[11], "SUMMARY"),
            (&[12], "ALERT"),
        ],
        "SystemPreferencesPage" => &[
            (&[2], "NOTE"),
            (&[5], "ASK_HIGH_CONTRAST"),
            (&[6], "FOLLOW_HIGH_CONTRAST"),
            (&[7], "ASK_REDUCED_MOTION"),
            (&[8], "FOLLOW_REDUCED_MOTION"),
            (&[9], "ASK_LARGER_TEXT"),
            (&[10], "FOLLOW_TEXT_SIZE"),
            (&[11], "ASK_DARK"),
            (&[12], "FOLLOW_DARK"),
            (&[13], "SLIDE"),
            (&[14], "SQUARE"),
        ],
        "ContextMenuPage" => &[(&[2], "MENU_HOST"), (&[3], "STATUS")],
        "ProgressBarPage" => &[(&[3], "BUSY")],
        "SliderPage" => &[(&[2], "STEPPED")],
        "ImagePage" => &[
            (&[1], "CENTER"),
            (&[2], "STRETCH"),
            (&[3], "FIT"),
            (&[4], "TILE"),
            (&[6], "CLICKABLE"),
        ],
        "IconPage" => &[(&[9], "IN_MEMORY")],
        "FormLayoutPage" => &[(&[1], "WIDTH"), (&[2], "FORM")],
        "FormFromResourceFilePage" => &[(&[0], "TITLE"), (&[1], "CONTACT_HOST")],
        "FormValidationPage" => &[
            (&[1], "FORM"),
            (&[1, 2], "NAME"),
            (&[1, 4], "EMAIL"),
            (&[1, 5, 0], "OK"),
            (&[2], "DISABLE_OK"),
            (&[3], "STATUS"),
        ],
        "DesignModePage" => &[
            (&[1], "DESIGN"),
            (&[2], "ARRANGE"),
            (&[3], "FORM"),
            (&[3, 3], "BOX"),
            (&[4], "READOUT"),
        ],
        "FileChooserPage" => &[(&[1], "OPEN"), (&[2], "SAVE"), (&[4], "RESULT")],
        "TableViewPage" => &[(&[1], "TABLE_HOST")],
        "ListViewPage" => &[(&[3], "SINGLE"), (&[4], "MULTIPLE"), (&[7], "LONG")],
        "TabViewPage" => &[(&[1], "TABS")],
        "ExpanderPage" => &[(&[1], "REDUCE"), (&[2, 0], "ADVANCED_HOST")],
        "ImageButtonPage" => &[
            (&[1], "ONLY"),
            (&[2], "LEFT"),
            (&[3], "RIGHT"),
            (&[4], "ABOVE"),
            (&[5], "BELOW"),
            (&[7], "TOGGLE"),
            (&[8], "PRESSED"),
            (&[12], "ON_PRESS"),
        ],
        "LinkLabelPage" => &[(&[6], "NOT_TRACKED")],
        "SplitViewPage" => &[
            (&[1], "MAIL_HOST"),
            (&[3], "STACKED_HOST"),
            (&[4], "OUTLINE"),
        ],
        _ => &[],
    }
}

/// The fruit the short lists of the List View page show.
const FRUIT: &str = "Apple\nBanana\nCherry\nDate\nElderberry";

/// The properties a form file can hold but the form writer does not write, because the widget
/// takes them only when it is made: a list's rows, a tab view's tabs.  In Chassis they are
/// typed into the property inspector.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// Each widget's path from the form's root (see [`symbols`]), the property's name, and its text.
fn extras(form: &str) -> Vec<(&'static [usize], &'static str, String)> {
    match form {
        "ListViewPage" => vec![
            (&[3], "items", FRUIT.to_string()),
            (&[4], "items", FRUIT.to_string()),
            (&[4], "selection_mode", "multiple".to_string()),
            (
                &[7],
                "items",
                (1..=60)
                    .map(|n| format!("Item {n:02}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        ],
        "GesturesPage" => vec![(
            &[5, 0],
            "items",
            (1..=100)
                .map(|n| format!("Row {n}"))
                .collect::<Vec<_>>()
                .join("\n"),
        )],
        "ContextMenuPage" => vec![(&[1], "items", FRUIT.to_string())],
        "BadgesPage" => vec![
            (&[5], "pages", "Inbox\nDrafts\nSent".to_string()),
            (&[6], "items", "Inbox\nUpdates\nArchive".to_string()),
        ],
        "TabViewPage" => vec![(&[1], "pages", "Profile\nReports\nAbout".to_string())],
        _ => Vec::new(),
    }
}

/// Adds the [`extras`] of every form to the file.
///
/// # Arguments
///
/// * `file` - The form file.
fn add_extras(file: &mut FormFile) {
    let forms: Vec<(String, u32)> = file
        .forms
        .iter()
        .map(|form| (form.name.clone(), form.root))
        .collect();

    for (form, root) in forms {
        for (path, name, text) in extras(&form) {
            let mut number = root;

            for &index in path {
                number = *file
                    .children(number)
                    .get(index)
                    .unwrap_or_else(|| panic!("{form}: no object at {path:?} for {name}"));
            }

            file.objects[number as usize]
                .properties
                .push(Property::named(name, FormValue::Text(text)));
        }
    }
}

/// Moves every picture a form names by a path inside this repository into the file's image
/// resources, and makes the property refer to the resource.  The program then needs no picture
/// file next to it, and the resource file holds no path of the computer it was made on.
///
/// A path that names no file stays as it is: the Image page shows what a missing picture
/// looks like.
///
/// # Arguments
///
/// * `file` - The form file.
fn embed_images(file: &mut FormFile) {
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/");
    let assets = Path::new(assets)
        .canonicalize()
        .expect("the assets directory exists");
    let mut ids: HashMap<std::path::PathBuf, u32> = HashMap::new();

    for number in 0..file.objects.len() {
        for index in 0..file.objects[number].properties.len() {
            let Property::Named {
                value: FormValue::Text(text),
                ..
            } = &file.objects[number].properties[index]
            else {
                continue;
            };
            let Ok(path) = Path::new(text).canonicalize() else {
                continue;
            };

            if !path.starts_with(&assets) || !path.is_file() {
                continue;
            }

            let id = *ids.entry(path.clone()).or_insert_with(|| {
                let name = path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .expect("the picture has a name")
                    .replace('-', "_")
                    .to_uppercase();
                let data = std::fs::read(&path).expect("the picture can be read");

                file.resources
                    .images
                    .add(&name, data)
                    .expect("the image is new")
            });

            if let Property::Named { value, .. } = &mut file.objects[number].properties[index] {
                *value = FormValue::ImageResource(id);
            }
        }
    }
}

/// Returns the widget types a form file can hold: the ones `pushrod_widgets::register` knows.
///
/// # Returns
///
/// The Rust type of each registered widget.
fn form_types() -> HashSet<TypeId> {
    [
        TypeId::of::<Button>(),
        TypeId::of::<CheckBox>(),
        TypeId::of::<Switch>(),
        TypeId::of::<RadioButton>(),
        TypeId::of::<Text>(),
        TypeId::of::<BoxedLabel>(),
        TypeId::of::<GroupBox>(),
        TypeId::of::<GlyphButton>(),
        TypeId::of::<ImageWidget>(),
        TypeId::of::<IconWidget>(),
        TypeId::of::<ImageButton>(),
        TypeId::of::<LinkLabel>(),
        TypeId::of::<ProgressBar>(),
        TypeId::of::<Spinner>(),
        TypeId::of::<Slider>(),
        TypeId::of::<SpinBox>(),
        TypeId::of::<Separator>(),
        TypeId::of::<TextField>(),
        TypeId::of::<Frame>(),
        TypeId::of::<Panel>(),
        TypeId::of::<pushrod::layout::Spacer>(),
        TypeId::of::<ListView>(),
        TypeId::of::<TabView>(),
        TypeId::of::<ScrollBar>(),
        TypeId::of::<ValidationSummary>(),
    ]
    .into_iter()
    .collect()
}

/// Creates a form writer that knows the standard widgets, and saves the hand-written
/// Showcase's page root and the window's root as panels.
///
/// # Returns
///
/// The writer, with an empty file.
fn writer() -> FormWriter {
    let mut writer = FormWriter::new();

    pushrod_widgets::register_form_types(&mut writer);
    writer.register_type::<PageRoot>("pushrod.panel");
    writer.register_type::<RootWidget>("pushrod.panel");
    writer
}

/// Turns a page's name into its form's name, such as `Focus and Tab` into `FocusAndTabPage`.
///
/// # Arguments
///
/// * `page` - The page's name, as the page list shows it.
///
/// # Returns
///
/// The words of the name, each starting with a capital letter, followed by `Page`.
fn form_name(page: &str) -> String {
    let mut out = String::new();

    // The article is left out, so `Form from a Resource File` is `FormFromResourceFilePage`.
    for word in page
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| *word != "a")
    {
        let mut chars = word.chars();

        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars.map(|c| c.to_ascii_lowercase()));
        }
    }

    out.push_str("Page");
    out
}

/// Lists the children of a widget that a form stores: not the parts of a composite, which the
/// composite builds again, and not the tooltip box.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `id` - The widget.
///
/// # Returns
///
/// The children's IDs, in order.
fn form_children(cache: &WidgetCache, id: WidgetId) -> Vec<WidgetId> {
    let parts: Vec<WidgetId> = cache.parts(id).into_iter().map(|(_, id)| id).collect();

    cache
        .children_of(id)
        .iter()
        .copied()
        .filter(|c| !parts.contains(c) && cache.tooltip_box() != Some(*c))
        .collect()
}

/// What [`prepare`] found and changed below one form's root.
#[derive(Default)]
struct Prepared {
    /// The host panels that stand in for widgets a form cannot hold, each with its path.
    hosts: Vec<(WidgetId, Vec<usize>)>,
    /// Every widget's path, so [`symbols`] can name widgets.
    paths: HashMap<Vec<usize>, WidgetId>,
    /// One line per host and per layout left out, for the report.
    report: Vec<String>,
}

/// Makes a widget tree storable: replaces each widget a form cannot hold with a host panel, and
/// removes each layout a form cannot hold.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `id` - The widget whose children to look at.
/// * `types` - The widget types a form can hold.
/// * `forced` - The paths [`symbols`] names `..._HOST`: widgets of a type a form can hold, whose
///   settings it cannot (a text field's label, a list's rows), so code builds them too.
/// * `path` - The path of `id` from the form's root.
/// * `out` - What was found.
fn prepare(
    cache: &mut WidgetCache,
    id: WidgetId,
    types: &HashSet<TypeId>,
    forced: &[&[usize]],
    path: &mut Vec<usize>,
    out: &mut Prepared,
) {
    for (i, child) in form_children(cache, id).into_iter().enumerate() {
        path.push(i);

        let Some(widget) = cache.get(child) else {
            path.pop();
            continue;
        };
        let any: &dyn Any = widget;

        if types.contains(&any.type_id()) && !forced.contains(&path.as_slice()) {
            out.paths.insert(path.clone(), child);
            prepare(cache, child, types, forced, path, out);
        } else {
            let origin = widget.get_origin();
            let extent = widget.get_size();
            let params = widget.layout_params();
            let hidden = widget.is_hidden();
            let index = cache.stacking_index(child).unwrap_or(usize::MAX);

            out.report.push(format!(
                "  host {path:?} at {},{} {}x{}",
                origin.x, origin.y, extent.w, extent.h
            ));

            let _ = cache.remove(child);

            let mut panel = Panel::new().at(origin.x, origin.y).size(extent.w, extent.h);

            panel.set_layout_params(params);
            panel.set_hidden(hidden);

            let host = cache.add_child(id, Box::new(panel));

            let _ = cache.set_stacking_index(host, index);

            out.hosts.push((host, path.clone()));
            out.paths.insert(path.clone(), host);
        }

        path.pop();
    }

    // The children are storable now, so a failure here is this widget's own layout.
    if cache.get(id).is_some_and(|w| w.has_layout())
        && let Err(error) = writer().add_form("probe", cache, id)
    {
        out.report
            .push(format!("  layout {path:?} left out: {error}"));

        if let Some(widget) = cache.get_mut(id) {
            widget.remove_layout();
        }
    }
}

/// Saves a widget tree as a form, with its ID symbols.
///
/// # Arguments
///
/// * `out` - The writer the form is added to.
/// * `form` - The form's name.
/// * `cache` - The widget tree.
/// * `root` - The widget that becomes the form's root.
/// * `types` - The widget types a form can hold.
///
/// # Returns
///
/// The lines to report.
fn save(
    out: &mut FormWriter,
    form: &str,
    cache: &mut WidgetCache,
    root: WidgetId,
    types: &HashSet<TypeId>,
) -> Vec<String> {
    let mut prepared = Prepared::default();
    let forced: Vec<&[usize]> = symbols(form)
        .iter()
        .filter(|(_, name)| name.ends_with("_HOST"))
        .map(|(path, _)| *path)
        .collect();

    prepare(cache, root, types, &forced, &mut Vec::new(), &mut prepared);

    let numbers = out
        .add_form(form, cache, root)
        .unwrap_or_else(|error| panic!("{form}: {error}"));
    let named = symbols(form);
    let mut host_number = 0;

    for (path, name) in named {
        let id = prepared
            .paths
            .get(*path)
            .unwrap_or_else(|| panic!("{form}: no widget at {path:?} for {name}"));

        out.add_symbol(SymbolKind::Id, numbers[id], name);
    }

    for (host, path) in &prepared.hosts {
        if named.iter().any(|(p, _)| p == path) {
            continue;
        }

        host_number += 1;
        out.add_symbol(
            SymbolKind::Id,
            numbers[host],
            &format!("HOST_{host_number}"),
        );
    }

    let mut report = vec![format!("{form}: {} objects", numbers.len())];

    report.extend(prepared.report);
    report
}

/// Saves the hand-written main window as the `MainWindow` form.
///
/// # Arguments
///
/// * `out` - The writer.
/// * `types` - The widget types a form can hold.
///
/// # Returns
///
/// The lines to report.
fn save_main_window(out: &mut FormWriter, types: &HashSet<TypeId>) -> Vec<String> {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let _state = shell::build_with(&mut engine, None, Registry::new());
    let cache = engine.widgets();

    // The shelves the hand-written window keeps its resource form on are not part of the form.
    for child in cache.children_of(ROOT_WIDGET_ID).to_vec() {
        if cache.get_as::<PageRoot>(child).is_some() {
            let _ = cache.remove(child);
        }
    }

    // The window's own layout skips floating dialogs; in a form it is the row it wraps.
    if let Some(root) = cache.get_mut(ROOT_WIDGET_ID) {
        root.set_layout(Box::new(Row::new().spacing(0)));
    }

    save(out, "MainWindow", cache, ROOT_WIDGET_ID, types)
}

/// One page of the hand-written Showcase, as the page table needs it.
struct PageEntry {
    /// The page's name.
    name: &'static str,
    /// The page's group, as the `Group` variant's name.
    group: String,
    /// The page's description.
    description: &'static str,
    /// The widget types the page demonstrates.
    widget_types: &'static [&'static str],
}

/// Saves one page of the hand-written Showcase as a form.
///
/// # Arguments
///
/// * `out` - The writer.
/// * `name` - The page's name.
/// * `types` - The widget types a form can hold.
///
/// # Returns
///
/// The page's entry for the page table, and the lines to report.
fn save_page(
    out: &mut FormWriter,
    name: &'static str,
    types: &HashSet<TypeId>,
) -> (PageEntry, Vec<String>) {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut state = shell::build(&mut engine, None);

    // The first idle pass builds the page, as it does in the window.
    state.start_page = Some(name.to_string());
    engine.run_idle(&mut state);

    let page = state
        .registry
        .find(name)
        .and_then(|index| state.registry.get(index))
        .unwrap_or_else(|| panic!("no page named {name}"));
    let entry = PageEntry {
        name,
        group: format!("{:?}", page.group()),
        description: page.description(),
        widget_types: page.widget_types(),
    };
    let root = state
        .page_root
        .unwrap_or_else(|| panic!("{name}: the page was not built"));

    (
        entry,
        save(out, &form_name(name), engine.widgets(), root, types),
    )
}

/// Saves the contact form of the hand-written Showcase's resource file as the `ContactForm` form.
///
/// # Arguments
///
/// * `out` - The writer.
/// * `types` - The widget types a form can hold.
///
/// # Returns
///
/// The lines to report.
fn save_contact_form(out: &mut FormWriter, types: &HashSet<TypeId>) -> Vec<String> {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    pushrod_widgets::register(engine.widget_registry());
    engine.set_resources(pushrod_showcase::resources::load());

    let form = engine
        .load_resource_form(pushrod_showcase::resources::CONTACT_FORM)
        .unwrap_or_else(|error| panic!("ContactForm: {error}"));

    save(
        out,
        pushrod_showcase::resources::CONTACT_FORM_NAME,
        engine.widgets(),
        form.root(),
        types,
    )
}

/// Prints the page table: one `page!` line per page, for `src/pages.rs`.
///
/// # Arguments
///
/// * `entries` - The pages, in the page list's order.
fn print_table(entries: &[PageEntry]) {
    println!("--- page table (src/pages.rs) ---");

    for entry in entries {
        let form = form_name(entry.name);
        let module = chassis::project::form_module(&form);

        println!(
            "    page!({module}, {module}_wiring, {}, {:?}, {}, {:?}, {:?}),",
            module.to_ascii_uppercase(),
            entry.name,
            entry.group,
            entry.widget_types,
            entry.description
        );
    }
}

/// Writes the resource file, and a starter handler file for each form that has none.
///
/// # Arguments
///
/// * `project` - The project's folder.
/// * `file` - The resource file.
fn write_project(project: &Path, file: &FormFile) {
    let bytes = file.to_bytes().expect("the resource file is valid");

    std::fs::write(project.join("showcase.prsc"), bytes).expect("the resource file can be written");

    let forms: Vec<&str> = file.forms.iter().map(|f| f.name.as_str()).collect();
    let folder = project.join("src/forms");

    std::fs::create_dir_all(&folder).expect("src/forms can be created");

    for form in &forms {
        let path = folder.join(format!("{}.rs", chassis::project::form_module(form)));

        // A handler file that exists is the developer's: it is never overwritten.
        if !path.exists() {
            std::fs::write(&path, chassis::project::io::handler_stub_text(form))
                .expect("a handler file can be written");
        }
    }

    // In the order rustfmt keeps module declarations, so `cargo fmt --check` passes.
    let mut sorted = forms.clone();

    sorted.sort_by_key(|form| chassis::project::form_module(form));

    std::fs::write(
        folder.join("mod.rs"),
        chassis::project::io::forms_mod_text(&sorted),
    )
    .expect("src/forms/mod.rs can be written");
}

fn main() {
    let report_only = std::env::args().any(|arg| arg == "--report");
    let types = form_types();
    let mut out = writer();
    // The contact form goes first, so its ID is 1, as the page that shows it says.
    let mut report = save_contact_form(&mut out, &types);
    let mut entries = Vec::new();

    report.extend(save_main_window(&mut out, &types));

    for name in tour::page_names() {
        let (entry, lines) = save_page(&mut out, name, &types);

        entries.push(entry);
        report.extend(lines);
    }

    // The writer's file, with the strings and the image of the hand-written resource file.
    let bytes = out.to_bytes().expect("the forms are valid");
    let mut file = FormFile::from_bytes(&bytes).expect("the forms read back");
    let old = FormFile::from_bytes(pushrod_showcase::resources::FILE)
        .expect("the hand-written resource file is valid");

    for entry in old.resources.strings.iter() {
        file.resources
            .strings
            .add(&entry.name, entry.value.clone())
            .expect("the string is new");
    }

    for entry in old.resources.images.iter() {
        file.resources
            .images
            .add(&entry.name, entry.value.clone())
            .expect("the image is new");
    }

    add_extras(&mut file);
    embed_images(&mut file);

    if report_only {
        for line in &report {
            println!("{line}");
        }

        print_table(&entries);
        println!("--report: nothing written");
        return;
    }

    write_project(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".."), &file);
    println!("wrote showcase.prsc: {} forms", file.forms.len());
}
