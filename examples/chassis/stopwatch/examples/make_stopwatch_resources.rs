//! Makes `stopwatch.prsc`, the first version of the Stopwatch project's resource file: the `MAIN`
//! form and the strings of the button captions.
//!
//! ```sh
//! cargo run -p chassis-stopwatch --example make_stopwatch_resources
//! cargo run -p chassis -- generate examples/chassis/stopwatch
//! ```
//!
//! It saves the same widget tree a person builds in Chassis by dropping a label, a progress bar,
//! three buttons, and five more labels on a new form and typing their properties in the
//! inspector, with Pushrod's form writer.  After this first run the project is maintained in
//! Chassis; do not run it again, because it starts over.  The handler file `src/forms/main.rs`
//! is never touched.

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
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::text::Text;

/// The form's width.
const WIDTH: u32 = 340;
/// The form's height.
const HEIGHT: u32 = 260;
/// The light gray Chassis designs forms on.
const BACKGROUND: Color = Color::RGB(235, 235, 235);
/// The gray of the lap labels.
const LAP_GRAY: Color = Color::RGB(96, 96, 96);

/// Writes the resource file next to the project's `Cargo.toml`.
fn main() {
    let mut cache = WidgetCache::new();
    let mut root = Panel::new();

    root.set_size(size(WIDTH, HEIGHT));
    root.set_color(BACKGROUND);

    let root = cache.add(Box::new(root));

    let time = cache.add_child(
        root,
        Box::new(
            Text::new("00:00.00")
                .at(20, 14)
                .size(300, 50)
                .font(Font::new("", 40, FontStyle::NORMAL))
                .justify(TextJustify::Center),
        ),
    );
    let progress = cache.add_child(
        root,
        Box::new(ProgressBar::new(60.0).at(30, 72).size(280, 16)),
    );
    let start_stop = cache.add_child(
        root,
        Box::new(Button::new("Start").at(30, 100).size(88, 28)),
    );
    let lap = cache.add_child(root, Box::new(Button::new("Lap").at(126, 100).size(88, 28)));
    let reset = cache.add_child(
        root,
        Box::new(Button::new("Reset").at(222, 100).size(88, 28)),
    );

    let mut laps = Vec::new();

    for row in 0..5 {
        laps.push(
            cache.add_child(
                root,
                Box::new(
                    Text::new("")
                        .at(30, 142 + row * 22)
                        .size(280, 20)
                        .font_color(LAP_GRAY)
                        .justify(TextJustify::Left),
                ),
            ),
        );
    }

    let mut out = FormWriter::new();

    pushrod_widgets::register_form_types(&mut out);

    let numbers = out
        .add_form("Main", &cache, root)
        .expect("the form is valid");

    out.add_symbol(SymbolKind::Id, numbers[&time], "TIME_LABEL");
    out.add_symbol(SymbolKind::Id, numbers[&progress], "MINUTE_PROGRESS");
    out.add_symbol(SymbolKind::Id, numbers[&start_stop], "START_STOP");
    out.add_symbol(SymbolKind::Id, numbers[&lap], "LAP");
    out.add_symbol(SymbolKind::Id, numbers[&reset], "RESET");

    for (index, id) in laps.iter().enumerate() {
        out.add_symbol(SymbolKind::Id, numbers[id], &format!("LAP_{}", index + 1));
    }

    let mut file = out.file().clone();

    // The captions of the three buttons are string resources, used by ID.
    for (button, name, caption) in [
        (start_stop, "START", "Start"),
        (lap, "LAP", "Lap"),
        (reset, "RESET", "Reset"),
    ] {
        let text = file
            .resources
            .strings
            .add(name, caption.to_string())
            .expect("the string is new");
        let record = &mut file.objects[numbers[&button] as usize];

        for property in &mut record.properties {
            if let Property::Named { name, value } = property
                && name == "text"
            {
                *value = FormValue::String(text);
            }
        }
    }

    // The caption of Start/Stop while the stopwatch runs.
    file.resources
        .strings
        .add("STOP", "Stop".to_string())
        .expect("the string is new");

    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/stopwatch.prsc"),
        file.to_bytes().expect("the resource file is valid"),
    )
    .expect("the resource file can be written");
}
