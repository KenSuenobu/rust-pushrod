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

//! Several windows that share one state (issue #82).
//!
//! - **New item** in the main window adds to the inventory; the palette's count follows.
//! - **Palette** opens the palette window, or closes it if it is open.
//! - **Clear...** opens a dialog in a window of its own.  The main window is inert until it
//!   closes; the palette keeps working.
//! - Closing the main window while the palette is open keeps the application running: it ends
//!   with its last window.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example multiple_windows`.  Add `-- --loop` for the
//! event-loop style, which also prints each window's opening and closing.  All sample data is
//! fictional.

use pushrod::engine::{Engine, Ui};
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event, EventTarget};
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod::window::WindowId;
use pushrod_sdl2::{Application, WindowSettings};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The state every window shares.
#[derive(Debug, Default)]
struct Inventory {
    /// How many items there are.
    items: u32,
    /// The palette window, once it was opened; it may have been closed since.
    palette: Option<WindowId>,
}

/// Posted to every window when the number of items changed.
struct ItemsChanged;

/// Tells every window that the number of items changed.
///
/// # Arguments
///
/// * `ui` - The callback's `Ui`.
fn tell_windows(ui: &mut Ui<Inventory>) {
    for window in ui.app().windows() {
        window
            .sender()
            .post(EventTarget::ApplicationOnly, ItemsChanged);
    }
}

/// Keeps a label showing the number of items.
///
/// # Arguments
///
/// * `engine` - The label's window.
/// * `label` - The label.
fn show_items(engine: &mut Engine<Inventory>, label: WidgetId) {
    engine.on_custom::<ItemsChanged, _>(move |inventory, ui, _source, _change| {
        if let Some(text) = ui.get_mut::<Text>(label) {
            text.set_text(format!("Items: {}", inventory.items));
        }
    });
    engine.on_start(move |inventory, ui| {
        if let Some(text) = ui.get_mut::<Text>(label) {
            text.set_text(format!("Items: {}", inventory.items));
        }
    });
}

/// Builds the palette: the count, and a button that adds ten items.
///
/// # Returns
///
/// The palette window's engine.
fn palette() -> Engine<Inventory> {
    let mut engine = Engine::new(size(180, 110), 30);
    let label = engine.add_widget(Text::new("").at(20, 20).size(140, 20));
    let add = engine.add_widget(Button::new("Add ten").at(20, 60).size(140, 24));

    show_items(&mut engine, label);
    engine.on_click(add, |inventory: &mut Inventory, ui| {
        inventory.items += 10;
        tell_windows(ui);
    });
    engine
}

/// Builds the dialog that asks before clearing.
///
/// # Returns
///
/// The dialog window's engine.
fn clear_dialog() -> Engine<Inventory> {
    let mut engine = Engine::new(size(280, 110), 30);

    engine.add_widget(Text::new("Remove every item?").at(20, 20).size(240, 20));

    let clear = engine.add_widget(Button::new("Clear").at(20, 60).size(110, 24));
    let cancel = engine.add_widget(Button::new("Cancel").at(150, 60).size(110, 24));

    engine.on_click(clear, |inventory: &mut Inventory, ui| {
        inventory.items = 0;
        tell_windows(ui);
        ui.shutdown();
    });
    engine.on_click(cancel, |_, ui| ui.shutdown());
    engine
}

/// Builds the main window.
///
/// # Returns
///
/// The main window's engine.
fn main_window() -> Engine<Inventory> {
    let mut engine = Engine::new(size(400, 110), 30);
    let label = engine.add_widget(Text::new("").at(20, 20).size(360, 20));
    let add = engine.add_widget(Button::new("New item").at(20, 60).size(110, 24));
    let toggle = engine.add_widget(Button::new("Palette").at(145, 60).size(110, 24));
    let clear = engine.add_widget(Button::new("Clear...").at(270, 60).size(110, 24));

    show_items(&mut engine, label);
    engine.on_click(add, |inventory: &mut Inventory, ui| {
        inventory.items += 1;
        tell_windows(ui);
    });
    engine.on_click(toggle, |inventory: &mut Inventory, ui| {
        let open = inventory.palette.and_then(|id| ui.app().window(id));

        if let Some(window) = open {
            ui.app().close_window(window.id());
        } else {
            let settings = WindowSettings::new("Palette", size(180, 110));

            inventory.palette = Some(ui.app().open_window(palette(), settings));
        }
    });
    engine.on_click(clear, |_, ui| {
        let settings = WindowSettings::new("Clear", size(280, 110)).with_parent(ui.window());

        ui.app().open_window(clear_dialog(), settings);
    });
    engine
}

pub fn main() -> Result<(), Error> {
    let mut app = Application::new(Inventory::default())?;

    app.open_window(
        main_window(),
        WindowSettings::new("Inventory", size(400, 110)),
    )?;

    if !std::env::args().any(|arg| arg == "--loop") {
        app.run();

        return Ok(());
    }

    while let Some((window, event)) = app.next_event() {
        match event {
            Event::Engine(EngineEvent::WindowOpened) => println!("window {window} opened"),
            Event::Engine(EngineEvent::WindowClosed) => println!("window {window} closed"),
            _ => {}
        }
    }

    Ok(())
}
