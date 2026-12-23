//! Makes `tip-calculator.prsc`, the first version of the Tip calculator's resource file: the
//! `MAIN` form and its strings.
//!
//! ```sh
//! cargo run -p chassis-tip-calculator --example make_tip_resources
//! cargo run -p pushrod-chassis -- generate examples/chassis/tip-calculator
//! ```
//!
//! It saves the same widget tree a person builds in Chassis, with Pushrod's form writer: a
//! column holding a row (Bill), a row of two group boxes (Tip and Split), a divider, and a row of
//! results.  After this first run the project is maintained in Chassis; do not run it again,
//! because it starts over.  The handler file `src/forms/main.rs` is never touched.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::form::writer::FormWriter;
use pushrod::form::{FormFile, FormValue, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::layout::{Align, Column, Margin, Row, Spacer};
use pushrod::paint::TextJustify;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::group_box::GroupBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::radio_button::RadioGroup;
use pushrod_widgets::separator::Separator;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The form's width.
const WIDTH: u32 = 400;
/// The form's height.
const HEIGHT: u32 = 270;
/// The light gray Chassis designs forms on.
const BACKGROUND: Color = Color::RGB(235, 235, 235);
/// The gray of the result names.
const GRAY: Color = Color::RGB(96, 96, 96);
/// The width of the content, inside the form's margins.
const CONTENT_W: u32 = WIDTH - 40;

/// A symbol to save: the widget and its ID name.
struct Entry {
    /// The widget.
    id: WidgetId,
    /// The ID name, in capitals.
    name: &'static str,
}

/// Adds a text label.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `parent` - The container to add it to.
/// * `text` - The label's text.
/// * `width` - The label's width.
/// * `gray` - Whether to draw it in gray.
///
/// # Returns
///
/// The label's widget ID.
fn label(
    cache: &mut WidgetCache,
    parent: WidgetId,
    text: &str,
    width: u32,
    gray: bool,
) -> WidgetId {
    let mut text = Text::new(text).size(width, 20);

    if gray {
        text = text.font_color(GRAY);
    }

    cache.add_child(parent, Box::new(text))
}

/// Adds a row panel with the given layout and size.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `parent` - The container to add it to.
/// * `height` - The row's height.
/// * `spacing` - The space between its children.
///
/// # Returns
///
/// The row's widget ID.
fn row(cache: &mut WidgetCache, parent: WidgetId, height: u32, spacing: u32) -> WidgetId {
    let mut panel = Panel::new().size(CONTENT_W, height);

    panel.set_layout(Box::new(Row::new().spacing(spacing).align(Align::Center)));
    cache.add_child(parent, Box::new(panel))
}

/// Writes the resource file next to the project's `Cargo.toml`.
fn main() {
    let mut cache = WidgetCache::new();
    let mut root = Panel::new();

    root.set_size(size(WIDTH, HEIGHT));
    root.set_color(BACKGROUND);
    root.set_layout(Box::new(Column::new().spacing(14).margins(Margin::all(20))));

    let root = cache.add(Box::new(root));
    let mut symbols: Vec<Entry> = Vec::new();
    // Object text taken from a string resource: (widget, property, string name, value).
    let mut strings: Vec<(WidgetId, &'static str, &'static str, &'static str)> = Vec::new();

    // Bill: a label, a field, and a spacer that keeps them at the left.
    let bill_row = row(&mut cache, root, 24, 8);
    let bill_label = label(&mut cache, bill_row, "Bill:", 76, false);
    let bill_field = cache.add_child(
        bill_row,
        Box::new(TextField::new().with_text("48.60").size(120, 24)),
    );

    cache.add_child(bill_row, Box::new(Spacer::stretch()));
    strings.push((bill_label, "text", "BILL_LABEL", "Bill:"));
    symbols.push(Entry {
        id: bill_field,
        name: "BILL_FIELD",
    });

    // The group boxes: Tip (a radio group) and Split (the sliders).
    let groups_row = row(&mut cache, root, 128, 16);
    let tip_group = cache.add_child(groups_row, Box::new(GroupBox::new("Tip").size(172, 128)));
    let radios = RadioGroup::new(["10%", "15%", "20%", "Custom"])
        .at(8, 22)
        .item_size(150, 20)
        .gap(4)
        .selected(2)
        .add_to(&mut cache, tip_group);

    strings.push((tip_group, "title", "TIP_TITLE", "Tip"));
    for (radio, name) in radios
        .iter()
        .zip(["TIP_10", "TIP_15", "TIP_20", "TIP_CUSTOM"])
    {
        symbols.push(Entry { id: *radio, name });
    }

    let split_group = cache.add_child(groups_row, Box::new(GroupBox::new("Split").size(172, 128)));
    let people_label = cache.add_child(
        split_group,
        Box::new(Text::new("People: 3").at(14, 23).size(150, 20)),
    );
    let people = cache.add_child(
        split_group,
        Box::new(
            Slider::new(1.0, 10.0)
                .at(14, 48)
                .size(140, 24)
                .step(1.0)
                .value(3.0),
        ),
    );
    let custom_label = cache.add_child(
        split_group,
        Box::new(Text::new("Custom: 25%").at(14, 80).size(150, 20)),
    );
    let custom = cache.add_child(
        split_group,
        Box::new(
            Slider::new(0.0, 50.0)
                .at(14, 100)
                .size(140, 24)
                .step(1.0)
                .value(25.0),
        ),
    );

    strings.push((split_group, "title", "SPLIT_TITLE", "Split"));
    symbols.push(Entry {
        id: people_label,
        name: "PEOPLE_LABEL",
    });
    symbols.push(Entry {
        id: people,
        name: "PEOPLE_SLIDER",
    });
    symbols.push(Entry {
        id: custom_label,
        name: "CUSTOM_LABEL",
    });
    symbols.push(Entry {
        id: custom,
        name: "CUSTOM_SLIDER",
    });

    // A divider, then the results.
    cache.add_child(root, Box::new(Separator::horizontal(CONTENT_W)));

    let results = row(&mut cache, root, 24, 4);
    let mut result_label = |cache: &mut WidgetCache,
                            name: &'static str,
                            text: &'static str,
                            value: &'static str,
                            id: &'static str| {
        let title = label(cache, results, text, 46, true);
        let amount = cache.add_child(
            results,
            Box::new(Text::new(value).size(62, 20).justify(TextJustify::Left)),
        );

        strings.push((title, "text", name, text));
        symbols.push(Entry {
            id: amount,
            name: id,
        });
    };

    result_label(&mut cache, "TIP_NAME", "Tip:", "9.72", "TIP_VALUE");
    result_label(&mut cache, "TOTAL_NAME", "Total:", "58.32", "TOTAL_VALUE");
    result_label(&mut cache, "EACH_NAME", "Each:", "19.44", "EACH_VALUE");

    let mut out = FormWriter::new();

    pushrod_widgets::register_form_types(&mut out);

    let numbers = out
        .add_form("Main", &cache, root)
        .expect("the form is valid");

    for entry in &symbols {
        out.add_symbol(SymbolKind::Id, numbers[&entry.id], entry.name);
    }

    let mut file: FormFile = out.file().clone();

    // Text that comes from a string resource, by ID.
    for (widget, property, name, value) in strings {
        let text = file
            .resources
            .strings
            .add(name, value.to_string())
            .expect("the string is new");

        for found in &mut file.objects[numbers[&widget] as usize].properties {
            if let Property::Named { name, value } = found
                && name == property
            {
                *value = FormValue::String(text);
            }
        }
    }

    // Formats for the numbers the handlers show; `{}` stands for the number.
    for (name, value) in [
        ("CURRENCY_FORMAT", "{}"),
        ("PEOPLE_FORMAT", "People: {}"),
        ("CUSTOM_FORMAT", "Custom: {}%"),
    ] {
        file.resources
            .strings
            .add(name, value.to_string())
            .expect("the string is new");
    }

    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tip-calculator.prsc"),
        file.to_bytes().expect("the resource file is valid"),
    )
    .expect("the resource file can be written");
}
