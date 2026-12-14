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

//! A minimal form designer built on design mode.
//!
//! - The gray panel is the form.  With **Design mode** unticked it runs: the button clicks and
//!   the check box toggles.
//! - Tick **Design mode**: now a click selects a widget (Shift adds to the selection), a drag
//!   moves it, and a drag on one of the eight black handles resizes it.  The widgets do not
//!   react.  A moved widget snaps to its neighbors, with a gray guide where it lines up.
//! - Drop a widget on the white box to move it into the box.
//! - Ctrl+Z undoes each edit and Ctrl+Shift+Z (or Ctrl+Y) redoes it.
//! - The status line names the selection and the last change.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example design_mode`.  Pass `--screenshot <file.png>`
//! to turn design mode on, select the OK button, draw one frame, save it, and exit; add `drag`
//! to show the button halfway through a move instead, with its outline and alignment guide.
//! This is how the documentation screenshots are made.  All sample data is fictional.

use pushrod::color::Color;
use pushrod::design::DesignMode;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The window size, in pixels.
const WINDOW_W: u32 = 480;
const WINDOW_H: u32 = 280;

/// Where the form is in the window.
const FORM_AT: Point = Point { x: 14, y: 44 };

/// Where the OK button is in the form.
const OK_AT: Point = Point { x: 20, y: 96 };

/// Builds the window: the Design mode check box, the form with its widgets and its box, and the
/// status line.
///
/// # Arguments
///
/// * `engine` - The application.
///
/// # Returns
///
/// The form's ID and the Design mode check box's ID.
fn build(engine: &mut Engine) -> (WidgetId, WidgetId) {
    let design = engine.add_widget(CheckBox::new("Design mode").at(14, 14).size(200, 20));
    let mut form = Panel::new().at(FORM_AT.x, FORM_AT.y).size(452, 190);

    form.set_color(Color::RGB(235, 235, 235));

    let form = engine.add_widget(form);

    engine.add_child_widget(form, Text::new("Name:").at(20, 20).size(60, 20));
    engine.add_child_widget(form, Text::new("Jane Doe").at(90, 20).size(120, 20));
    engine.add_child_widget(
        form,
        CheckBox::new("Send me product updates")
            .at(20, 56)
            .size(220, 20),
    );
    engine.add_child_widget(form, Button::new("OK").at(OK_AT.x, OK_AT.y).size(90, 26));
    engine.add_child_widget(form, Button::new("Cancel").at(124, 96).size(90, 26));

    let mut boxed = Panel::new().at(270, 20).size(160, 150);

    boxed.set_color(Color::WHITE);

    let boxed = engine.add_child_widget(form, boxed);
    let status = engine.add_widget(Text::new("Run mode").at(14, 246).size(452, 20));

    // An empty panel looks like any other widget, so the designer says it holds children.
    engine.widgets().set_design_container(boxed, true);

    // Ctrl+Z and Ctrl+Shift+Z undo and redo the edits the pointer makes.
    engine.add_undo_actions();

    engine.on_toggle(design, move |_state, ui, on| {
        // The form was added above, so it exists.
        let _ = ui.set_design_mode(on.then(|| DesignMode::new(form)));
    });
    engine.on_engine_event(move |_state, ui, event| {
        let line = match event {
            EngineEvent::DesignModeChanged { root: Some(_) } => "Design mode".to_string(),
            EngineEvent::DesignModeChanged { root: None } => "Run mode".to_string(),
            EngineEvent::DesignSelectionChanged { selection } => {
                format!("Selected: {} widget(s)", selection.len())
            }
            EngineEvent::DesignChanged { id, kind } => format!("Widget {id}: {kind:?}"),
            _ => return,
        };

        if let Some(text) = ui.get_mut::<Text>(status) {
            text.set_text(line);
        }
    });

    (form, design)
}

/// Sends a left-button event at a point.
///
/// # Arguments
///
/// * `engine` - The application.
/// * `position` - Where, in window coordinates.
/// * `down` - `true` to press, `false` to release.
fn button(engine: &mut Engine, position: Point, down: bool) {
    let event = if down {
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        }
    } else {
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        }
    };

    engine.dispatch(event, &mut ());
}

/// Turns design mode on, selects the OK button, draws one frame, and saves it.  With `drag`,
/// the frame is drawn halfway through moving the button.
///
/// # Arguments
///
/// * `engine` - The application, built.
/// * `form` - The form's ID.
/// * `design` - The Design mode check box's ID.
/// * `settings` - The window to draw into.
/// * `path` - Where to save the PNG.
/// * `drag` - `true` to save the outline mid-drag.
///
/// # Returns
///
/// Nothing on success.
///
/// # Errors
///
/// Returns the backend's error if the window cannot be created or the image cannot be saved.
fn save_screenshot(
    mut engine: Engine,
    form: WidgetId,
    design: WidgetId,
    settings: &WindowSettings,
    path: &str,
    drag: bool,
) -> Result<(), pushrod::error::Error> {
    let mut backend = Sdl2Backend::new(settings)?;

    engine.widgets().draw_loop(&mut backend);
    engine.set_design_mode(Some(DesignMode::new(form)))?;

    if let Some(check_box) = engine.widgets().get_as_mut::<CheckBox>(design) {
        check_box.set_checked(true);
    }

    // Inside the OK button.
    let start = point(FORM_AT.x + OK_AT.x + 30, FORM_AT.y + OK_AT.y + 10);

    button(&mut engine, start, true);

    if drag {
        // Down and a little left: the button's left edge snaps to the check box above it.
        let end = point(start.x + 2, start.y + 44);

        engine.dispatch(InputEvent::MouseMove { position: end }, &mut ());
    } else {
        button(&mut engine, start, false);
    }

    for _ in 0..2 {
        engine.widgets().draw_loop(&mut backend);
        engine.run_idle(&mut ());
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(&mut backend);
    backend.save_screenshot(path)
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let settings = WindowSettings::new("pushrod: design mode", size(WINDOW_W, WINDOW_H));
    let mut engine: Engine = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let (form, design) = build(&mut engine);
    let args: Vec<String> = std::env::args().collect();

    if let Some(index) = args.iter().position(|a| a == "--screenshot")
        && let Some(path) = args.get(index + 1)
    {
        let drag = args.get(index + 2).map(String::as_str) == Some("drag");

        return save_screenshot(engine, form, design, &settings, path, drag);
    }

    pushrod_sdl2::run(engine, settings, ())?;
    Ok(())
}
