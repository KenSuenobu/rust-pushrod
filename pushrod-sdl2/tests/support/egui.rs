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

//! The egui scene the golden tests of `pushrod-sdl2` and `pushrod-sdl3` draw: an egui panel with
//! a window over it.  It uses no SDL, so it compiles for either.

use pushrod::geometry::{Size, point};
use pushrod_egui::{EguiWidget, egui};

/// The scene's size in logical pixels.
pub const SIZE: Size = Size { w: 360, h: 240 };

/// Creates the scene.
///
/// # Returns
///
/// The panel, not run yet.
pub fn panel() -> EguiWidget {
    let mut name = String::from("Pushrod");
    let mut wide = true;
    let mut choice = 1;
    let mut level = 6.0_f32;

    EguiWidget::new(point(0, 0), SIZE, move |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("egui panel");
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut name).desired_width(100.0));
            });
            ui.checkbox(&mut wide, "Wide");
            ui.horizontal(|ui| {
                ui.radio_value(&mut choice, 0, "One");
                ui.radio_value(&mut choice, 1, "Two");
            });
            ui.add(egui::Slider::new(&mut level, 0.0..=10.0).text("Level"));
            ui.separator();
            ui.add_enabled(false, egui::Button::new("Off"));
        });

        egui::Window::new("Window")
            .fixed_pos((190.0, 130.0))
            .fixed_size((130.0, 70.0))
            .show(ui.ctx(), |ui| {
                ui.label("Over the panel");

                if ui.button("Button").clicked() {
                    choice = 0;
                }
            });
    })
}
