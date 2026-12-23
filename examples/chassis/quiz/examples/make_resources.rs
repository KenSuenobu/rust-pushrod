//! Makes `quiz.prsc`, the first version of the Quiz project's resource file: the `MAIN` form, the
//! `QUESTIONS` file resource, and the strings the interface shows.
//!
//! ```sh
//! cargo run -p chassis-quiz --example make_resources
//! cargo run -p pushrod-chassis -- generate examples/chassis/quiz
//! ```
//!
//! It saves the same widget tree a person builds in Chassis by dropping labels, a progress bar,
//! four radio buttons, and a button on a new form and typing their properties in the inspector,
//! with Pushrod's form writer.  After this first run the project is maintained in Chassis; do not
//! run it again, because it starts over.  The handler file `src/forms/main.rs` is never touched.

use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::font::Font;
use pushrod::form::writer::FormWriter;
use pushrod::form::{FileResource, FormValue, Property, SymbolKind};
use pushrod::geometry::size;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::text::Text;

/// The form's width.
const WIDTH: u32 = 420;
/// The form's height.
const HEIGHT: u32 = 236;
/// The light gray Chassis designs forms on.
const BACKGROUND: Color = Color::RGB(235, 235, 235);

/// The `QUESTIONS` file: `question|correct|answer 1|answer 2|answer 3|answer 4`, where `correct`
/// is the number of the right answer.  All of it is fictional trivia.
const QUESTIONS: &str = "\
# question|correct answer (1 to 4)|answer 1|answer 2|answer 3|answer 4
Which color is the sky on a clear day?|2|Green|Blue|Purple|Orange
How many legs does a spider have?|3|Six|Four|Eight|Ten
Which animal says moo?|1|Cow|Cat|Duck|Horse
Which planet has the most moons?|2|Mars|Saturn|Venus|Mercury
What do bees make?|4|Silk|Paper|Glass|Honey
Which shape has three sides?|1|Triangle|Square|Circle|Hexagon
How many days are in a week?|3|Five|Six|Seven|Eight
Which season comes after winter?|2|Autumn|Spring|Summer|Winter
What is frozen water called?|4|Steam|Fog|Rain|Ice
How many minutes are in an hour?|1|Sixty|Fifty|Ninety|One hundred
";

/// The strings the interface shows: name, then value.
const STRINGS: &[(&str, &str)] = &[
    ("NEXT", "Next"),
    ("FINISH", "Finish"),
    ("PROGRESS", "Question {n} of {total}"),
    ("SCORE_TITLE", "Quiz complete"),
    ("SCORE_MESSAGE", "You scored {score} of {total}."),
    ("PLAY_AGAIN", "Play again"),
];

/// Writes the resource file next to the project's `Cargo.toml`.
fn main() {
    let mut cache = WidgetCache::new();
    let mut root = Panel::new();

    root.set_size(size(WIDTH, HEIGHT));
    root.set_color(BACKGROUND);

    let root = cache.add(Box::new(root));

    let progress_label = cache.add_child(
        root,
        Box::new(
            Text::new("Question 4 of 10")
                .at(20, 16)
                .size(130, 24)
                .font_color(Color::RGB(96, 96, 96)),
        ),
    );
    let progress = cache.add_child(
        root,
        Box::new(ProgressBar::new(10.0).value(4.0).at(164, 20).size(236, 16)),
    );
    let question = cache.add_child(
        root,
        Box::new(
            Text::new("Which planet has the most moons?")
                .at(20, 52)
                .size(380, 28)
                .font(Font::new("", 18, FontStyle::NORMAL)),
        ),
    );

    let labels = ["Mars", "Saturn", "Venus", "Mercury"];
    let mut answers = Vec::new();

    for (i, label) in labels.iter().enumerate() {
        answers.push(
            cache.add_child(
                root,
                Box::new(
                    RadioButton::new(*label)
                        .at(28, 96 + 26 * i as i32)
                        .size(220, 22)
                        .checked(i == 1),
                ),
            ),
        );
    }

    let next = cache.add_child(
        root,
        Box::new(Button::new("Next").at(306, 190).size(96, 32)),
    );

    let mut out = FormWriter::new();

    pushrod_widgets::register_form_types(&mut out);

    let numbers = out
        .add_form("Main", &cache, root)
        .expect("the form is valid");

    out.add_symbol(SymbolKind::Id, numbers[&progress_label], "PROGRESS_LABEL");
    out.add_symbol(SymbolKind::Id, numbers[&progress], "PROGRESS");
    out.add_symbol(SymbolKind::Id, numbers[&question], "QUESTION");
    for (i, answer) in answers.iter().enumerate() {
        out.add_symbol(
            SymbolKind::Id,
            numbers[answer],
            &format!("ANSWER_{}", i + 1),
        );
    }
    out.add_symbol(SymbolKind::Id, numbers[&next], "NEXT");

    let mut file = out.file().clone();

    file.resources
        .files
        .add(
            "QUESTIONS",
            FileResource::new("text/plain".to_string(), QUESTIONS.as_bytes().to_vec()),
        )
        .expect("the file is new");

    let mut next_text = 0;

    for (name, value) in STRINGS {
        let id = file
            .resources
            .strings
            .add(name, (*value).to_string())
            .expect("the string is new");

        if *name == "NEXT" {
            next_text = id;
        }
    }

    // The Next button takes its text from the string resource, by ID.
    let record = &mut file.objects[numbers[&next] as usize];

    for property in &mut record.properties {
        if let Property::Named { name, value } = property
            && name == "text"
        {
            *value = FormValue::String(next_text);
        }
    }

    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/quiz.prsc"),
        file.to_bytes().expect("the resource file is valid"),
    )
    .expect("the resource file can be written");
}
