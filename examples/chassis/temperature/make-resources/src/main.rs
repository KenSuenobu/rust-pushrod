//! Makes `temperature.prsc`, the first version of the `MAIN` form.
//!
//! ```sh
//! cargo run -p chassis-example-temperature-make-resources
//! cargo run -p pushrod-chassis -- generate examples/chassis/temperature
//! ```
//!
//! The form is a Form layout of two "Label: field" rows (Celsius and Fahrenheit), a slider from
//! -40 to 100 degrees with its two end labels, and a note label.  After this first version, the
//! form is edited in Chassis: running this again starts over and loses those changes.  It also
//! writes the strings the handlers and labels use.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::form::SymbolKind;
use pushrod::form::writer::FormWriter;
use pushrod::layout::{Align, FormLayout, Margin};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use std::path::Path;

/// The form's width, in pixels.
const WIDTH: u32 = 380;
/// The form's height, in pixels.
const HEIGHT: u32 = 196;
/// The width of a field, and of the slider.
const FIELD_WIDTH: u32 = 250;

/// Adds a label and returns its ID.
fn label(cache: &mut WidgetCache, parent: WidgetId, text: &str) -> WidgetId {
    cache.add_child(parent, Box::new(Text::new(text).size(90, 24)))
}

/// Makes a field that already shows `text`.
fn field(text: &str) -> TextField {
    let mut field = TextField::new().size(FIELD_WIDTH, 26);

    field.set_text(text);
    field
}

fn main() {
    let mut cache = WidgetCache::new();
    let mut root = Panel::new().size(WIDTH, HEIGHT);

    root.set_color(Color::RGB(236, 236, 236));

    let root = cache.add_child(pushrod::widget::ROOT_WIDGET_ID, Box::new(root));
    let mut layout = FormLayout::new()
        .spacing(14)
        .column_spacing(10)
        .label_align(Align::Start)
        .margins(Margin::all(20));

    let celsius_label = label(&mut cache, root, "Celsius:");
    let celsius = cache.add_child(root, Box::new(field("21.5")));
    let fahrenheit_label = label(&mut cache, root, "Fahrenheit:");
    let fahrenheit = cache.add_child(root, Box::new(field("70.7")));
    let slider = cache.add_child(
        root,
        Box::new(Slider::new(-40.0, 100.0).value(21.5).size(FIELD_WIDTH, 24)),
    );

    // The two ends of the slider's range, side by side under it.
    let scale = cache.add_child(root, Box::new(Panel::new().size(FIELD_WIDTH, 18)));

    // A form file does not store a label's justification, so "100" is placed where its last
    // digit meets the slider's right end.
    for (text, x) in [("-40", 0), ("100", FIELD_WIDTH as i32 - 26)] {
        let mut end = Text::new(text).at(x, 0).size(30, 18);

        end.set_font_color(Color::RGB(130, 130, 130));
        cache.add_child(scale, Box::new(end));
    }

    let note = cache.add_child(root, Box::new(Text::new("").size(340, 18)));

    layout.add_row(celsius_label, celsius);
    layout.add_row(fahrenheit_label, fahrenheit);
    layout.add_field_row(slider);
    layout.add_field_row(scale);
    layout.add_full_row(note);

    if let Some(panel) = cache.get_mut(root) {
        panel.set_layout(Box::new(layout));
    }

    let mut writer = FormWriter::new();

    pushrod_widgets::register_form_types(&mut writer);

    let numbers = writer
        .add_form("MAIN", &cache, root)
        .expect("the form can be saved");

    for (id, name) in [
        (celsius, "CELSIUS"),
        (fahrenheit, "FAHRENHEIT"),
        (slider, "SLIDER"),
        (note, "NOTE"),
    ] {
        writer.add_symbol(SymbolKind::Id, numbers[&id], name);
    }

    let bytes = writer.to_bytes().expect("the form is valid");
    let mut file = pushrod::form::FormFile::from_bytes(&bytes).expect("the form reads back");

    for (name, text) in [
        ("CELSIUS_LABEL", "Celsius:"),
        ("FAHRENHEIT_LABEL", "Fahrenheit:"),
        ("INVALID_NUMBER", "Enter a number, like 21.5"),
    ] {
        file.resources
            .strings
            .add(name, text.to_string())
            .expect("the string is new");
    }

    let out = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("temperature.prsc");

    std::fs::write(&out, file.to_bytes().expect("the file is valid")).expect("the file is written");
    println!("wrote {}", out.display());
}
