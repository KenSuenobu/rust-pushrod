//! Makes `settings.prsc`, the first version of the Settings dialog project's resource file: the
//! `MAIN` and `SETTINGS` forms and a string for every label.
//!
//! ```sh
//! cargo run -p chassis-settings-dialog --example make_resources
//! cargo run -p pushrod-chassis -- generate examples/chassis/settings-dialog
//! ```
//!
//! It saves the same widget trees a person builds in Chassis by dropping widgets on two new forms
//! and typing their properties in the inspector, with Pushrod's form writer.  After this first
//! run the project is maintained in Chassis; do not run it again, because it starts over.  The
//! handler files in `src/forms/` are never touched.

use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::font::Font;
use pushrod::form::writer::FormWriter;
use pushrod::form::{FormFile, FormValue, Property, SymbolKind};
use pushrod::geometry::{point, size};
use pushrod::paint::TextJustify;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::group_box::GroupBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;
use std::collections::HashMap;

/// The light gray Chassis designs forms on.
const BACKGROUND: Color = Color::RGB(235, 235, 235);
/// The window's width.
const MAIN_W: u32 = 460;
/// The window's height.
const MAIN_H: u32 = 340;
/// The dialog's width.
const DIALOG_W: u32 = 420;
/// The dialog's height.
const DIALOG_H: u32 = 300;

/// A widget whose text is a string resource: the widget, its property, and the string.
struct Bound {
    /// The widget in the cache.
    widget: WidgetId,
    /// The property that holds the text: `text` or `title`.
    property: &'static str,
    /// The string's name.
    name: &'static str,
    /// The string's value.
    value: &'static str,
}

/// Makes a panel for a form's root.
fn root_panel(width: u32, height: u32) -> Panel {
    let mut root = Panel::new();

    root.set_size(size(width, height));
    root.set_color(BACKGROUND);
    root
}

/// Makes the `Main` form: a title, the saved values, and the Settings button.
fn main_form(
    cache: &mut WidgetCache,
    bound: &mut Vec<Bound>,
) -> (WidgetId, Vec<(WidgetId, &'static str)>) {
    let root = cache.add(Box::new(root_panel(MAIN_W, MAIN_H)));
    let mut names = Vec::new();
    let title = cache.add_child(
        root,
        Box::new(
            Text::new("Settings example")
                .at(20, 20)
                .size(420, 32)
                .font(Font::new("", 24, FontStyle::NORMAL))
                .justify(TextJustify::Center),
        ),
    );

    bound.push(Bound {
        widget: title,
        property: "text",
        name: "MAIN_TITLE",
        value: "Settings example",
    });

    for (row, name) in [
        "SUMMARY_STARTUP",
        "SUMMARY_UPDATES",
        "SUMMARY_SIZE",
        "SUMMARY_SPACING",
    ]
    .into_iter()
    .enumerate()
    {
        let label = cache.add_child(
            root,
            Box::new(
                Text::new("")
                    .at(60, 80 + row as i32 * 30)
                    .size(340, 24)
                    .font_color(Color::RGB(96, 96, 96)),
            ),
        );

        names.push((label, name));
    }

    let settings = cache.add_child(
        root,
        Box::new(Button::new("_Settings").at(170, 260).size(120, 40)),
    );

    bound.push(Bound {
        widget: settings,
        property: "text",
        name: "SETTINGS_BUTTON",
        value: "_Settings",
    });
    names.push((settings, "SETTINGS"));
    (root, names)
}

/// Makes the `Settings` form: the General and Appearance group boxes, and Apply, Cancel, OK.
fn settings_form(
    cache: &mut WidgetCache,
    bound: &mut Vec<Bound>,
) -> (WidgetId, Vec<(WidgetId, &'static str)>) {
    let mut root = root_panel(DIALOG_W, DIALOG_H);
    let mut names = Vec::new();

    // The dialog sits in the middle of the window.
    root.set_origin(point(20, 20));

    let root = cache.add(Box::new(root));
    let title = cache.add_child(
        root,
        Box::new(
            Text::new("Settings")
                .at(0, 0)
                .size(DIALOG_W, 24)
                .justify(TextJustify::Center),
        ),
    );
    let mut rule = Panel::new().at(0, 24).size(DIALOG_W, 1);

    rule.set_color(Color::BLACK);
    cache.add_child(root, Box::new(rule));
    bound.push(Bound {
        widget: title,
        property: "text",
        name: "SETTINGS_TITLE",
        value: "Settings",
    });

    // General
    let general = cache.add_child(
        root,
        Box::new(GroupBox::new("General").at(16, 47).size(388, 78)),
    );

    bound.push(Bound {
        widget: general,
        property: "title",
        name: "GENERAL_TITLE",
        value: "General",
    });

    let open_last = cache.add_child(
        general,
        Box::new(
            CheckBox::new("_Open the last file at startup")
                .at(12, 14)
                .size(340, 22)
                .checked(true),
        ),
    );
    let updates = cache.add_child(
        general,
        Box::new(
            CheckBox::new("Check for sample _updates")
                .at(12, 39)
                .size(340, 22)
                .indeterminate(),
        ),
    );

    bound.push(Bound {
        widget: open_last,
        property: "text",
        name: "OPEN_LAST_FILE_LABEL",
        value: "_Open the last file at startup",
    });
    bound.push(Bound {
        widget: updates,
        property: "text",
        name: "CHECK_UPDATES_LABEL",
        value: "Check for sample _updates",
    });
    names.push((open_last, "OPEN_LAST_FILE"));
    names.push((updates, "CHECK_UPDATES"));

    // Appearance
    let appearance = cache.add_child(
        root,
        Box::new(GroupBox::new("Appearance").at(16, 147).size(388, 100)),
    );

    bound.push(Bound {
        widget: appearance,
        property: "title",
        name: "APPEARANCE_TITLE",
        value: "Appearance",
    });

    for (row, (name, string, text, checked)) in [
        ("SIZE_SMALL", "SIZE_SMALL_LABEL", "_Small", false),
        ("SIZE_MEDIUM", "SIZE_MEDIUM_LABEL", "_Medium", true),
        ("SIZE_LARGE", "SIZE_LARGE_LABEL", "_Large", false),
    ]
    .into_iter()
    .enumerate()
    {
        let radio = cache.add_child(
            appearance,
            Box::new(
                RadioButton::new(text)
                    .at(12, 14 + row as i32 * 24)
                    .size(140, 22)
                    .checked(checked),
            ),
        );

        bound.push(Bound {
            widget: radio,
            property: "text",
            name: string,
            value: text,
        });
        names.push((radio, name));
    }

    let spacing_label = cache.add_child(
        appearance,
        Box::new(Text::new("Line spacing").at(183, 14).size(180, 20)),
    );
    let spacing = cache.add_child(
        appearance,
        Box::new(
            Slider::new(0.0, 10.0)
                .step(1.0)
                .value(4.0)
                .at(183, 41)
                .size(181, 24),
        ),
    );

    bound.push(Bound {
        widget: spacing_label,
        property: "text",
        name: "LINE_SPACING_LABEL",
        value: "Line spacing",
    });
    names.push((spacing, "LINE_SPACING"));

    // Buttons: Apply, Cancel, and OK, the default button, which closes the dialog.
    let apply = cache.add_child(
        root,
        Box::new(Button::new("_Apply").at(112, 264).size(90, 28)),
    );
    let cancel = cache.add_child(
        root,
        Box::new(
            Button::new("Cancel")
                .at(208, 264)
                .size(90, 28)
                .cancel_action()
                .dismisses_dialog(),
        ),
    );
    let ok = cache.add_child(
        root,
        Box::new(
            Button::new("OK")
                .at(304, 264)
                .size(90, 28)
                .default_action()
                .dismisses_dialog(),
        ),
    );

    for (widget, name, value) in [
        (apply, "APPLY_BUTTON", "_Apply"),
        (cancel, "CANCEL_BUTTON", "Cancel"),
        (ok, "OK_BUTTON", "OK"),
    ] {
        bound.push(Bound {
            widget,
            property: "text",
            name,
            value,
        });
    }

    names.push((apply, "APPLY"));
    names.push((cancel, "CANCEL"));
    names.push((ok, "OK"));
    (root, names)
}

/// Adds a form to the writer and names its widgets.
///
/// # Arguments
///
/// * `out` - The form writer.
/// * `name` - The form's name.
/// * `cache` - The cache the form was built in; each form has its own.
/// * `root` - The form's root widget.
/// * `names` - The widgets that get an ID symbol, with their names.
///
/// # Returns
///
/// The object number of each widget in the form.
fn add_form(
    out: &mut FormWriter,
    name: &str,
    cache: &WidgetCache,
    root: WidgetId,
    names: &[(WidgetId, &'static str)],
) -> HashMap<WidgetId, u32> {
    let numbers = out.add_form(name, cache, root).expect("the form is valid");

    for (widget, symbol) in names {
        out.add_symbol(SymbolKind::Id, numbers[widget], symbol);
    }

    numbers
}

/// Makes each label take its text from a string resource, by ID.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `numbers` - The object number of each widget of the form.
/// * `bound` - The labels and their strings.
fn bind_strings(file: &mut FormFile, numbers: &HashMap<WidgetId, u32>, bound: &[Bound]) {
    for entry in bound {
        let text = file
            .resources
            .strings
            .add(entry.name, entry.value.to_string())
            .expect("the string is new");
        let record = &mut file.objects[numbers[&entry.widget] as usize];

        for property in &mut record.properties {
            if let Property::Named { name, value } = property
                && name == entry.property
            {
                *value = FormValue::String(text);
            }
        }
    }
}

/// Writes the resource file next to the project's `Cargo.toml`.
fn main() {
    // Each form is built in its own cache, as each is its own tree.
    let mut main_cache = WidgetCache::new();
    let mut main_bound = Vec::new();
    let (main_root, main_names) = main_form(&mut main_cache, &mut main_bound);
    let mut settings_cache = WidgetCache::new();
    let mut settings_bound = Vec::new();
    let (settings_root, settings_names) = settings_form(&mut settings_cache, &mut settings_bound);
    let mut out = FormWriter::new();

    pushrod_widgets::register_form_types(&mut out);

    let main_numbers = add_form(&mut out, "Main", &main_cache, main_root, &main_names);
    let settings_numbers = add_form(
        &mut out,
        "Settings",
        &settings_cache,
        settings_root,
        &settings_names,
    );
    let mut file: FormFile = out.file().clone();

    bind_strings(&mut file, &main_numbers, &main_bound);
    bind_strings(&mut file, &settings_numbers, &settings_bound);

    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/settings.prsc"),
        file.to_bytes().expect("the resource file is valid"),
    )
    .expect("the resource file can be written");
}
