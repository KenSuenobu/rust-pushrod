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

//! An edit form made with one `#[derive(Form)]`.
//!
//! - **Edit person...** opens the form in a modal dialog, showing the person's current values.
//! - Each member's type picked its field: text, whole and decimal numbers, a check box, a choice
//!   button for the enum, and empty states for the `Option` members.
//! - Type an age under 18, or clear the height, and leave the field: it shows its error and
//!   **OK** turns off until the field is fixed.
//! - **OK** (or Return) writes the edits to the person and the summary line shows them;
//!   **Cancel** (or Escape) leaves the person as it was.
//!
//! Run it with `cargo run -p pushrod-derive --example derive_form`.  With
//! `--screenshot <path>` it saves a picture of the open form instead of running.

use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod_derive::{Form, FormChoice};
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The window's width.
const WINDOW_W: u32 = 480;

/// The window's height.
const WINDOW_H: u32 = 520;

/// Where the dialog sits in the window.
const DIALOG_AT: Point = Point { x: 60, y: 100 };

/// The center of the Edit person... button, for the screenshot's click.
const EDIT_BUTTON: Point = Point { x: 80, y: 68 };

/// The person's role: a choice button with one option per variant.
#[derive(FormChoice, Debug, Clone, Copy, PartialEq)]
enum Role {
    /// Can read only.
    Viewer,
    /// Can change and publish pages.
    Editor,
    /// Can do everything.
    #[form(label = "Site admin")]
    Admin,
}

/// The value the form edits.  Every name is a fictional placeholder.
#[derive(Form, Debug, Clone, PartialEq)]
struct Person {
    /// A text field.
    #[form(help = "As it appears on badges")]
    name: String,
    /// A whole number field from 18 to 120.
    #[form(min = 18, max = 120)]
    age: u32,
    /// A decimal number field.
    #[form(label = "Height (m)", min = 0.5, max = 2.5)]
    height: f64,
    /// A choice button.
    role: Role,
    /// A text field that may be left empty.
    nickname: Option<String>,
    /// A check box.
    #[form(label = "Send the newsletter")]
    newsletter: bool,
    /// Not on the form.
    #[form(skip)]
    visits: u32,
}

impl Default for Person {
    /// The person the example starts with.
    fn default() -> Self {
        Self {
            name: "Sample Person".to_string(),
            age: 34,
            height: 1.72,
            role: Role::Editor,
            nickname: None,
            newsletter: true,
            visits: 12,
        }
    }
}

/// Describes a person in one line.
///
/// # Arguments
///
/// * `person` - The person.
///
/// # Returns
///
/// The summary.
fn summary(person: &Person) -> String {
    format!(
        "{} ({}), {} m, {:?}, {} visits{}",
        person.name,
        person.age,
        person.height,
        person.role,
        person.visits,
        person
            .nickname
            .as_ref()
            .map(|nickname| format!(", \"{nickname}\""))
            .unwrap_or_default(),
    )
}

/// Clicks a point of the window.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `state` - The application state.
/// * `position` - Where to click.
fn click(engine: &mut Engine<Person>, state: &mut Person, position: Point) {
    for event in [
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        engine.dispatch(event, state);
    }
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let settings = WindowSettings::new("pushrod: #[derive(Form)]", size(WINDOW_W, WINDOW_H));
    let mut engine: Engine<Person> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let mut person = Person::default();

    let current = engine.add_widget(Text::new(summary(&person)).at(20, 20).size(440, 20));
    let edit = engine.add_widget(
        Button::new("Edit person...")
            .at(17, 53)
            .size(126, 30)
            .default_action(),
    );

    // The dialog: a hidden panel holding the derived form.
    let dialog = engine.add_widget(Panel::new().at(DIALOG_AT.x, DIALOG_AT.y).size(360, 400));
    let widgets = Person::form(&mut person).build(engine.widgets(), dialog);

    if let Some(form_size) = engine.widgets().get(widgets.root).map(|w| w.get_size())
        && let Some(panel) = engine.widgets().get_mut(dialog)
    {
        panel.set_size(form_size);
        panel.set_color(Color::WHITE);
        panel.set_hidden(true);
    }

    // Edit person...: show the current values, then run the dialog until OK or Cancel.
    engine.on_click(edit, move |person, ui| {
        Person::form(person).attach(&widgets).refresh(ui.widgets());

        let ok = widgets.ok;
        let form = widgets.clone();
        let opened = ui.open_modal(dialog, move |person, ui, dismissed_by| {
            if dismissed_by != ok {
                return;
            }

            Person::form(person).attach(&form).update(ui.widgets());

            if let Some(text) = ui.get_mut::<Text>(current) {
                text.set_text(summary(person));
            }
        });

        if let Err(error) = opened {
            eprintln!("could not open the form: {error}");
        }
    });

    let args: Vec<String> = std::env::args().collect();

    if let Some(index) = args.iter().position(|a| a == "--screenshot")
        && let Some(path) = args.get(index + 1)
    {
        let mut backend = Sdl2Backend::new(&settings)?;

        engine.widgets().draw_loop(&mut backend);
        click(&mut engine, &mut person, EDIT_BUTTON);
        engine.widgets().invalidate_all();
        engine.widgets().draw_loop(&mut backend);

        return backend.save_screenshot(path);
    }

    let person = pushrod_sdl2::run(engine, settings, person)?;

    println!("{person:?}");
    Ok(())
}
