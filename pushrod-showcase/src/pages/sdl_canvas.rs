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

//! The SDL Canvas page: a wave drawn with plain SDL renderer calls inside a widget, redrawn on
//! every frame while "Continuous" is checked, and a canvas that takes the focus and answers keys.

use super::{label, page_root};
use crate::backend::SdlCanvas;
use crate::backend::sdl::pixels::Color;
use crate::backend::sdl::render::Canvas;
use crate::backend::sdl::video::Window;
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::event::{Event, Propagation};
use pushrod::geometry::{Size, point, size};
use pushrod::input::Key;
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;
use std::f32::consts::TAU;

/// Where the animated canvas is among the page's children, for the "Continuous" check box.
const WAVE: usize = 1;

/// How far the wave moves each second, in turns.
const TURNS_PER_SECOND: f32 = 0.5;

/// The wave the canvases draw.
#[derive(Debug, Clone, Copy)]
struct Wave {
    /// How many whole waves fit across the canvas.
    cycles: u32,
    /// Where the wave starts, in turns.
    phase: f32,
}

/// SDL Canvas: plain SDL drawing inside a widget.
pub struct SdlCanvasPage;

impl Page for SdlCanvasPage {
    fn name(&self) -> &'static str {
        "SDL Canvas"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Draw with the SDL renderer inside a widget, on demand or on every frame."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 330));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Redrawn on every frame while Continuous is checked",
        );

        let wave = SdlCanvas::with_data(
            point(10, 34),
            size(320, 110),
            Wave {
                cycles: 2,
                phase: 0.0,
            },
            draw_wave,
        )
        .on_event(|wave, event, _| {
            if let Event::Tick { elapsed } = event {
                wave.phase = (wave.phase + elapsed.as_secs_f32() * TURNS_PER_SECOND).fract();
            }

            Propagation::Continue
        })
        .continuous();
        let wave = ui.widgets().add_child(root, Box::new(wave));

        ui.widgets().request_animation(wave);

        ui.widgets().add_child(
            root,
            Box::new(
                CheckBox::new("Continuous")
                    .checked(true)
                    .at(350, 34)
                    .size(150, 20),
            ),
        );

        label(
            ui,
            root,
            10,
            164,
            500,
            "On demand: press Tab to focus it, then Up and Down change the count",
        );

        let keyed = SdlCanvas::with_data(
            point(10, 188),
            size(320, 110),
            Wave {
                cycles: 3,
                phase: 0.0,
            },
            draw_wave,
        )
        .on_event(|wave, event, _| match event {
            Event::KeyPressed { key: Key::Up, .. } => {
                wave.cycles = (wave.cycles + 1).min(8);
                Propagation::Stop
            }
            Event::KeyPressed { key: Key::Down, .. } => {
                wave.cycles = wave.cycles.saturating_sub(1).max(1);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        });
        ui.widgets().add_child(root, Box::new(keyed));

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Toggled { id, checked } = event else {
            return;
        };

        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        let Some(&wave) = children.get(WAVE) else {
            return;
        };

        if let Some(canvas) = ui.widgets().get_as_mut::<SdlCanvas<Wave>>(wave) {
            canvas.set_continuous(*checked);
        }

        if *checked {
            ui.widgets().request_animation(wave);
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("sdl_canvas.rs")
    }
}

/// Draws a wave across the canvas over a gray axis, inside a black border, in physical pixels.
///
/// # Arguments
///
/// * `canvas` - The SDL renderer, targeting the widget's texture.
/// * `size` - The widget's size in logical pixels.
/// * `scale` - Physical pixels per logical pixel.
/// * `wave` - The wave to draw.
fn draw_wave(canvas: &mut Canvas<Window>, size: Size, scale: f32, wave: &Wave) {
    let (w, h) = (size.w as f32 * scale, size.h as f32 * scale);
    let middle = h / 2.0;
    let height = middle - 8.0 * scale;
    let points: Vec<(f32, f32)> = (0..=w as u32)
        .map(|x| {
            let turn = x as f32 / w * wave.cycles as f32 + wave.phase;

            (x as f32, middle - (turn * TAU).sin() * height)
        })
        .collect();

    canvas.set_draw_color(Color::RGB(150, 150, 150));
    sdl_lines(canvas, &[(0.0, middle), (w, middle)]);
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    sdl_lines(canvas, &points);

    // Pushrod's one-pixel border, drawn with SDL too.
    let (right, bottom) = (w - 1.0, h - 1.0);

    sdl_lines(
        canvas,
        &[
            (0.0, 0.0),
            (right, 0.0),
            (right, bottom),
            (0.0, bottom),
            (0.0, 0.0),
        ],
    );
}

/// Draws connected lines with the `SDL2` renderer.
///
/// # Arguments
///
/// * `canvas` - The renderer.
/// * `points` - The points to join, in physical pixels.
#[cfg(not(feature = "sdl3"))]
fn sdl_lines(canvas: &mut Canvas<Window>, points: &[(f32, f32)]) {
    use crate::backend::sdl::rect::Point;

    let points: Vec<Point> = points
        .iter()
        .map(|&(x, y)| Point::new(x as i32, y as i32))
        .collect();
    let _ = canvas.draw_lines(&points[..]);
}

/// Draws connected lines with the `SDL3` renderer.
///
/// # Arguments
///
/// * `canvas` - The renderer.
/// * `points` - The points to join, in physical pixels.
#[cfg(feature = "sdl3")]
fn sdl_lines(canvas: &mut Canvas<Window>, points: &[(f32, f32)]) {
    use crate::backend::sdl::render::FPoint;

    let points: Vec<FPoint> = points.iter().map(|&(x, y)| FPoint::new(x, y)).collect();
    let _ = canvas.draw_lines(&points[..]);
}
