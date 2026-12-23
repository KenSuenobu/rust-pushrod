//! Makes `hello.prsc`, the first version of the Hello project's resource file: the `MAIN` form
//! and the `GREETING` string.
//!
//! ```sh
//! cargo run -p chassis-hello --example make_resources
//! cargo run -p pushrod-chassis -- generate examples/chassis/hello
//! ```
//!
//! It saves the same widget tree a person builds in Chassis by dropping a label, a second label,
//! and a button on a new form and typing their properties in the inspector, with Pushrod's form
//! writer.  After this first run the project is maintained in Chassis; do not run it again,
//! because it starts over.  The handler file `src/forms/main.rs` is never touched.

use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::font::Font;
use pushrod::form::writer::FormWriter;
use pushrod::form::{FormValue, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::paint::TextJustify;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The form's width.
const WIDTH: u32 = 360;
/// The form's height.
const HEIGHT: u32 = 200;
/// The light gray Chassis designs forms on.
const BACKGROUND: Color = Color::RGB(235, 235, 235);

/// Writes the resource file next to the project's `Cargo.toml`.
fn main() {
    let mut cache = WidgetCache::new();
    let mut root = Panel::new();

    root.set_size(size(WIDTH, HEIGHT));
    root.set_color(BACKGROUND);

    let root = cache.add(Box::new(root));

    let greeting = cache.add_child(
        root,
        Box::new(
            Text::new("Hello from Chassis!")
                .at(20, 28)
                .size(320, 32)
                .font(Font::new("", 24, FontStyle::NORMAL))
                .justify(TextJustify::Center),
        ),
    );
    let count = cache.add_child(
        root,
        Box::new(
            Text::new("Clicked 0 times")
                .at(20, 70)
                .size(320, 24)
                .font_color(Color::RGB(96, 96, 96))
                .justify(TextJustify::Center),
        ),
    );
    let button = cache.add_child(
        root,
        Box::new(Button::new("Click Me").at(120, 120).size(120, 40)),
    );

    let mut out = FormWriter::new();

    pushrod_widgets::register_form_types(&mut out);

    let numbers = out
        .add_form("Main", &cache, root)
        .expect("the form is valid");

    out.add_symbol(SymbolKind::Id, numbers[&greeting], "GREETING_LABEL");
    out.add_symbol(SymbolKind::Id, numbers[&count], "COUNT_LABEL");
    out.add_symbol(SymbolKind::Id, numbers[&button], "CLICK_ME");

    let mut file = out.file().clone();
    let text = file
        .resources
        .strings
        .add("GREETING", "Hello from Chassis!".to_string())
        .expect("the string is new");

    // The greeting label takes its text from the string resource, by ID.
    let record = &mut file.objects[numbers[&greeting] as usize];

    for property in &mut record.properties {
        if let Property::Named { name, value } = property
            && name == "text"
        {
            *value = FormValue::String(text);
        }
    }

    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/hello.prsc"),
        file.to_bytes().expect("the resource file is valid"),
    )
    .expect("the resource file can be written");
}
