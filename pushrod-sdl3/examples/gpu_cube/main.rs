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

//! A spinning textured cube, rendered with `SDL3`'s GPU API inside a Pushrod window.
//!
//! Run it with `cargo run -p pushrod-sdl3 --example gpu_cube`.
//!
//! * The cube is drawn by a [`GpuCanvas`] in continuous mode: its draw closure records a render
//!   pass of its own, with a depth buffer, on the GPU device the window is drawn with.
//! * **Spin** stops and starts the cube.  The check box is drawn over the canvas's corner, like
//!   any `Widget` over another.
//! * Resize the window: the canvas follows it, and the cube keeps its proportions.
//! * Press Tab to focus the canvas, then Left and Right turn the cube by hand.
//!
//! On a machine with no GPU driver `SDL3` can use, the canvas shows a placeholder instead.

mod scene;

use pushrod::engine::Engine;
use pushrod::event::{Event, Propagation};
use pushrod::geometry::{point, size};
use pushrod::input::Key;
use pushrod::layout::Anchors;
use pushrod::widget::Widget;
use pushrod_sdl3::gpu_canvas::{GpuCanvas, use_gpu_device};
use pushrod_sdl3::{WindowSettings, run};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use scene::Cube;

/// The window's size when it opens.
const WINDOW: (u32, u32) = (480, 400);

/// The space between the window's edges and the canvas.
const MARGIN: u32 = 12;

/// The height of the line of text above the canvas.
const CAPTION: u32 = 24;

/// How far the cube turns each second, in turns.
const TURNS_PER_SECOND: f32 = 0.25;

/// How far Left and Right turn the cube, in turns.
const KEY_STEP: f32 = 1.0 / 32.0;

/// What the canvas's closures share.
#[derive(Debug, Clone, Copy)]
struct Spin {
    /// How far the cube has turned, in turns.
    turn: f32,
    /// Whether the cube turns by itself.
    spinning: bool,
}

pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Before the window opens: draw it on a GPU device that takes the cube's shaders.
    use_gpu_device(scene::shader_formats());

    let mut engine: Engine<()> = Engine::new(size(WINDOW.0, WINDOW.1), 60);

    engine.add_widget(
        Text::new("A cube drawn with SDL3's GPU API.  Tab, then Left and Right, turn it.")
            .at(MARGIN as i32, MARGIN as i32)
            .size(WINDOW.0 - MARGIN * 2, CAPTION),
    );

    // The cube is created by the first frame, when the device exists, and kept.
    let mut cube: Option<Cube> = None;
    let top = MARGIN + CAPTION;
    let mut canvas = GpuCanvas::with_data(
        point(MARGIN as i32, top as i32),
        size(WINDOW.0 - MARGIN * 2, WINDOW.1 - top - MARGIN),
        Spin {
            turn: 0.0,
            spinning: true,
        },
        move |frame, spin: &Spin| {
            if cube.is_none() {
                cube = Some(Cube::new(frame.device())?);
            }

            if let Some(cube) = &cube {
                cube.draw(frame, spin.turn)?;
            }

            Ok(())
        },
    )
    .on_event(|spin, event, _| match event {
        Event::Tick { elapsed } if spin.spinning => {
            spin.turn = (spin.turn + elapsed.as_secs_f32() * TURNS_PER_SECOND).fract();
            Propagation::Continue
        }
        Event::KeyPressed { key: Key::Left, .. } => {
            spin.turn = (spin.turn - KEY_STEP).rem_euclid(1.0);
            Propagation::Stop
        }
        Event::KeyPressed {
            key: Key::Right, ..
        } => {
            spin.turn = (spin.turn + KEY_STEP).rem_euclid(1.0);
            Propagation::Stop
        }
        _ => Propagation::Continue,
    })
    .continuous();

    canvas.set_name(Some("Cube"));
    // The canvas grows and shrinks with the window.
    canvas.set_anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP | Anchors::BOTTOM);

    let canvas = engine.add_widget(canvas);

    engine.widgets().request_animation(canvas);

    // Drawn over the canvas's top left-hand corner.
    let spin = engine.add_widget(
        CheckBox::new("Spin")
            .checked(true)
            .at(MARGIN as i32 + 8, top as i32 + 8)
            .size(64, 20),
    );

    engine.on_toggle(spin, move |_, ui, checked| {
        if let Some(cube) = ui.widgets().get_as_mut::<GpuCanvas<Spin>>(canvas) {
            cube.data_mut().spinning = checked;
        }
    });

    let mut settings = WindowSettings::new("GPU cube", size(WINDOW.0, WINDOW.1));

    settings.resizable = true;

    run(engine, settings, ())?;

    Ok(())
}
