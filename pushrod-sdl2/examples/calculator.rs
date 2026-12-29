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

//! A calculator keypad built with `Grid`: a display across the four columns, sixteen keys, and
//! a `0` key two columns wide.
//!
//! - **Click the keys** to calculate: digits, `.`, then `+`, `-`, `*`, or `/`, and another
//!   number.  An operator shows the running total.
//! - **Wider / Narrower** resizes the keypad between the two widths of the design mockup; every
//!   column stretches, and the `0` key stays two columns wide.
//! - The status line shows each `LayoutChanged` engine event.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example calculator`.

use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::geometry::size;
use pushrod::layout::{Align, Alignment, Grid, Margin};
use pushrod::widget::Widget;
use pushrod_sdl2::WindowSettings;
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The keypad's two widths, from the design mockup, in pixels.
const NARROW: u32 = 220;
const WIDE: u32 = 320;

/// The keypad's height, in pixels.
const KEYPAD_H: u32 = 230;

/// The keys below the display, row by row, as `(label, column span)`.
const KEYS: [&[(char, usize)]; 4] = [
    &[('7', 1), ('8', 1), ('9', 1), ('/', 1)],
    &[('4', 1), ('5', 1), ('6', 1), ('*', 1)],
    &[('1', 1), ('2', 1), ('3', 1), ('-', 1)],
    &[('0', 2), ('.', 1), ('+', 1)],
];

/// Application state: the calculation and the keypad's width.
#[derive(Default)]
struct AppState {
    /// The number being typed; empty before the first digit.
    entry: String,
    /// The running total.
    total: f64,
    /// The operator waiting for its second number.
    pending: Option<char>,
    /// Whether the keypad is at its wide width.
    wide: bool,
}

impl AppState {
    /// Handles a key, and returns what the display shows after it.
    ///
    /// # Arguments
    ///
    /// * `key` - The key's label.
    ///
    /// # Returns
    ///
    /// The display's text.
    fn press(&mut self, key: char) -> String {
        match key {
            '0'..='9' => self.entry.push(key),
            '.' if !self.entry.contains('.') => {
                if self.entry.is_empty() {
                    self.entry.push('0');
                }

                self.entry.push('.');
            }
            '.' => {}
            operator => {
                let value = self.entry.parse::<f64>().unwrap_or(self.total);

                self.total = match self.pending {
                    Some('+') => self.total + value,
                    Some('-') => self.total - value,
                    Some('*') => self.total * value,
                    Some('/') if value != 0.0 => self.total / value,
                    Some('/') => f64::NAN,
                    _ => value,
                };
                self.pending = Some(operator);
                self.entry.clear();

                return format_number(self.total);
            }
        }

        self.entry.clone()
    }
}

/// Formats a number for the display: without a fraction when it is whole.
///
/// # Arguments
///
/// * `value` - The number.
///
/// # Returns
///
/// The text, or `Error` for a division by zero.
fn format_number(value: f64) -> String {
    if value.is_nan() {
        "Error".to_string()
    } else if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let mut engine: Engine<AppState> = Engine::new(size(360, 340), 30);
    let toggle = engine.add_widget(Button::new("Wider").at(20, 20).size(120, 24));
    let status = engine.add_widget(
        Text::new("LayoutChanged events appear here.")
            .at(20, 312)
            .size(320, 20),
    );
    let mut panel = Panel::new().at(20, 60).size(NARROW, KEYPAD_H);

    panel.set_color(Color::RGBA(236, 236, 236, 255));

    let keypad = engine.add_widget(panel);
    let display = engine.add_child_widget(keypad, BoxedLabel::new("0").size(100, 28));
    let mut grid = Grid::new()
        .spacing(6)
        .margins(Margin::all(12))
        .align(Alignment::new(Align::Fill, Align::Fill));

    for column in 0..4 {
        grid = grid.column_stretch(column, 1);
    }

    grid.place(display, 0, 0, 1, 4);

    for (row, line) in KEYS.iter().enumerate() {
        let mut column = 0;

        for &(label, span) in line.iter() {
            let key = engine.add_child_widget(keypad, Button::new(label).size(40, 35));

            grid.place(key, row + 1, column, 1, span);
            column += span;

            engine.on_click(key, move |state, ui| {
                let text = state.press(label);

                if let Some(display) = ui.get_mut::<BoxedLabel>(display) {
                    display.set_text(text);
                }
            });
        }
    }

    if let Some(widget) = engine.widgets().get_mut(keypad) {
        widget.set_layout(Box::new(grid));
    }

    engine.on_click(toggle, move |state, ui| {
        state.wide = !state.wide;

        let width = if state.wide { WIDE } else { NARROW };

        if let Some(widget) = ui.widgets().get_mut(keypad) {
            widget.set_size(size(width, KEYPAD_H));
        }

        if let Some(button) = ui.get_mut::<Button>(toggle) {
            button.set_text(if state.wide { "Narrower" } else { "Wider" }.to_string());
        }
    });

    engine.on_engine_event(move |_state, ui, event| {
        if let EngineEvent::LayoutChanged { container } = event
            && let Some(text) = ui.get_mut::<Text>(status)
        {
            text.set_text(format!("LayoutChanged {{ container: {container} }}"));
        }
    });

    pushrod_sdl2::run(
        engine,
        WindowSettings::new("pushrod: calculator", size(360, 340)),
        AppState::default(),
    )?;

    Ok(())
}
