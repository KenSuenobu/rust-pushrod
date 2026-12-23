//! Makes `dice.prsc`, the first version of the Dice project's resource file: the `MAIN` form, and
//! the icons `DIE_1` to `DIE_6`, one per die face.
//!
//! ```sh
//! cargo run -p chassis-dice --example make_resources
//! cargo run -p pushrod-chassis -- generate examples/chassis/dice
//! ```
//!
//! It saves the same widget tree a person builds in Chassis by dropping labels, a slider, a
//! button, a panel with a Row layout, and four icons on a new form, and importing the six die
//! pictures as icon resources, with Pushrod's form writer.  After this first run the project is
//! maintained in Chassis; do not run it again, because it starts over.  The handler file
//! `src/forms/main.rs` is never touched.

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::form::writer::FormWriter;
use pushrod::form::{FormValue, IconResource, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::layout::{Margin, Row};
use pushrod::paint::TextJustify;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::icon_widget::IconWidget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;

/// The form's width.
const WIDTH: u32 = 400;
/// The form's height.
const HEIGHT: u32 = 230;
/// The light gray Chassis designs forms on.
const BACKGROUND: Color = Color::RGB(235, 235, 235);
/// The width of a die face, and of its icon.
const FACE_W: u32 = 48;
/// The height of an icon: the picture, then the caption band under it (empty here).
const FACE_H: u32 = 72;
/// The most dice the slider allows, and the number of face icons on the form.
const MAX_DICE: usize = 4;

/// The six die pictures, in order.
const PICTURES: [&[u8]; 6] = [
    include_bytes!("../assets/die_1.png"),
    include_bytes!("../assets/die_2.png"),
    include_bytes!("../assets/die_3.png"),
    include_bytes!("../assets/die_4.png"),
    include_bytes!("../assets/die_5.png"),
    include_bytes!("../assets/die_6.png"),
];

/// Writes the resource file next to the project's `Cargo.toml`.
fn main() {
    let mut cache = WidgetCache::new();
    let mut root = Panel::new();

    root.set_size(size(WIDTH, HEIGHT));
    root.set_color(BACKGROUND);

    let root = cache.add(Box::new(root));

    let dice_label = cache.add_child(
        root,
        Box::new(
            Text::new("Dice: 3")
                .at(20, 24)
                .size(80, 28)
                .justify(TextJustify::Left),
        ),
    );
    let dice = cache.add_child(
        root,
        Box::new(
            Slider::new(1.0, MAX_DICE as f64)
                .value(3.0)
                .step(1.0)
                .at(110, 24)
                .size(170, 28),
        ),
    );
    let roll = cache.add_child(root, Box::new(Button::new("Roll").at(300, 20).size(80, 36)));

    let mut row = Panel::new();

    row.set_origin(pushrod::geometry::point(20, 76));
    row.set_size(size(360, FACE_H));
    row.set_color(BACKGROUND);
    row.set_layout(Box::new(Row::new().spacing(16).margins(Margin::default())));

    let row = cache.add_child(root, Box::new(row));
    // The slider starts at three dice, so the fourth face starts hidden.
    let faces: Vec<_> = (0..MAX_DICE)
        .map(|at| {
            let mut face = IconWidget::new("", "").size(FACE_W, FACE_H);

            face.set_hidden(at >= 3);
            cache.add_child(row, Box::new(face))
        })
        .collect();
    let total = cache.add_child(
        root,
        Box::new(
            Text::new("Total: 0")
                .at(20, 164)
                .size(240, 36)
                .justify(TextJustify::Left),
        ),
    );

    let mut out = FormWriter::new();

    pushrod_widgets::register_form_types(&mut out);

    let numbers = out
        .add_form("Main", &cache, root)
        .expect("the form is valid");

    out.add_symbol(SymbolKind::Id, numbers[&dice_label], "DICE_LABEL");
    out.add_symbol(SymbolKind::Id, numbers[&dice], "DICE");
    out.add_symbol(SymbolKind::Id, numbers[&roll], "ROLL");
    out.add_symbol(SymbolKind::Id, numbers[&row], "FACES");
    for (at, face) in faces.iter().enumerate() {
        out.add_symbol(SymbolKind::Id, numbers[face], &format!("FACE_{}", at + 1));
    }
    out.add_symbol(SymbolKind::Id, numbers[&total], "TOTAL");

    let mut file = out.file().clone();
    let mut icons = Vec::new();

    for (at, picture) in PICTURES.iter().enumerate() {
        let face = at + 1;
        let image = file
            .resources
            .images
            .add(&format!("DIE_{face}_IMAGE"), picture.to_vec())
            .expect("the image is new");
        let icon = file
            .resources
            .icons
            .add(
                &format!("DIE_{face}"),
                IconResource::new(image, None, None, String::new()),
            )
            .expect("the icon is new");

        icons.push(icon);
    }

    // Each face starts with the icon of the one face, by ID; the program changes it when it rolls.
    for face in &faces {
        let record = &mut file.objects[numbers[face] as usize];

        for property in &mut record.properties {
            if let Property::Named { name, value } = property
                && name == "path"
            {
                *value = FormValue::IconResource(icons[0]);
            }
        }
    }

    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/dice.prsc"),
        file.to_bytes().expect("the resource file is valid"),
    )
    .expect("the resource file can be written");
}
