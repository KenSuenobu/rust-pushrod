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

//! Property bindings: widgets that follow each other without callbacks that copy values.
//!
//! - Dragging the slider shows its value in the label (one-way, with a transform).
//! - The slider and the text field follow each other (two-way): type a number from 0 to 100.
//! - The check box enables the text field (one-way, the value as it is).
//! - **Unbind label** takes out the label's binding: it no longer follows the slider.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example bindings`.

use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::registry::PropertyValue;
use pushrod_sdl2::WindowSettings;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The window size, in pixels.
const WINDOW_W: u32 = 360;
const WINDOW_H: u32 = 180;

/// Writes a slider's value as text.
///
/// # Arguments
///
/// * `value` - The slider's `value` property.
///
/// # Returns
///
/// The value as whole-number text.
fn to_text(value: &PropertyValue) -> PropertyValue {
    match value {
        PropertyValue::Float(number) => PropertyValue::Text(format!("{number:.0}")),
        other => other.clone(),
    }
}

/// Reads a slider's value from text.
///
/// # Arguments
///
/// * `value` - The text field's `text` property.
///
/// # Returns
///
/// The number, or `None` (which leaves the slider alone) if the text is not one.
fn to_number(value: &PropertyValue) -> Option<PropertyValue> {
    match value {
        PropertyValue::Text(text) => text.parse().ok().map(PropertyValue::Float),
        _ => None,
    }
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let mut engine: Engine = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    let slider = engine.add_widget(Slider::new(0.0, 100.0).value(40.0).at(20, 20).size(220, 24));
    let label = engine.add_widget(Text::new("").at(260, 22).size(80, 20));
    let field = engine.add_widget(TextField::new().at(20, 60).size(100, 24));
    let editable = engine.add_widget(
        CheckBox::new("Allow typing")
            .checked(true)
            .at(140, 62)
            .size(160, 20),
    );
    let unbind = engine.add_widget(Button::new("Unbind label").at(20, 120).size(140, 24));

    let follows = engine
        .bind(slider, "value", label, "text")
        .transform(to_text)
        .build();

    engine
        .bind(slider, "value", field, "text")
        .transform(to_text)
        .two_way()
        .transform_back(to_number)
        .build();
    engine.bind(editable, "checked", field, "enabled").build();

    engine.on_click(unbind, move |_state, ui| {
        ui.unbind(follows);
    });

    let settings = WindowSettings::new("pushrod: property bindings", size(WINDOW_W, WINDOW_H));

    pushrod_sdl2::run(engine, settings, ())?;

    Ok(())
}
