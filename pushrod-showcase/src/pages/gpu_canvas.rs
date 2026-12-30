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

//! The GPU Canvas page: a spinning textured cube rendered with `SDL3`'s GPU API inside a widget,
//! with a check box drawn over it.
//!
//! The cube needs the `SDL3` backend and a GPU device, which the Showcase asks for when
//! [`GPU_VARIABLE`](crate::backend::GPU_VARIABLE) is set.  Everywhere else (on `SDL2`, in the
//! browser, in the tour) the page shows the placeholder a GPU canvas draws without a device.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::event::Event;
use pushrod::geometry::{point, size};
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;

/// The cube of the `gpu_cube` example: its shaders, pipeline, mesh, and render pass.
#[cfg(feature = "sdl3")]
#[allow(dead_code)] // The scene's own tests are not part of this crate.
#[path = "../../../pushrod-sdl3/examples/gpu_cube/scene.rs"]
mod scene;

/// Where the canvas is among the page's children, for the "Spin" check box.
const CANVAS: usize = 1;

/// How far the cube turns each second, in turns.
#[cfg(feature = "sdl3")]
const TURNS_PER_SECOND: f32 = 0.25;

/// What the canvas's closures share.
#[cfg(feature = "sdl3")]
#[derive(Debug, Clone, Copy)]
struct Spin {
    /// How far the cube has turned, in turns.
    turn: f32,
    /// Whether the cube turns by itself.
    spinning: bool,
}

/// GPU Canvas: 3D rendered with `SDL3`'s GPU API inside a widget.
pub struct GpuCanvasPage;

impl Page for GpuCanvasPage {
    fn name(&self) -> &'static str {
        "GPU Canvas"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Render 3D with SDL3's GPU API inside a widget, under and beside other widgets."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 330));

        label(
            ui,
            root,
            10,
            10,
            500,
            "A cube rendered with SDL3's GPU API, under a check box",
        );

        // On SDL3: a canvas whose closure creates the cube on the window's GPU device the first
        // time it runs, then records one render pass a frame.
        #[cfg(feature = "sdl3")]
        {
            use pushrod::event::Propagation;
            use pushrod::widget::Widget;
            use pushrod_sdl3::gpu_canvas::GpuCanvas;

            let mut cube: Option<scene::Cube> = None;
            let mut canvas = GpuCanvas::with_data(
                point(10, 34),
                size(320, 200),
                Spin {
                    turn: 0.1,
                    spinning: true,
                },
                move |frame, spin: &Spin| {
                    if cube.is_none() {
                        cube = Some(scene::Cube::new(frame.device())?);
                    }

                    if let Some(cube) = &cube {
                        cube.draw(frame, spin.turn)?;
                    }

                    Ok(())
                },
            )
            .on_event(|spin, event, _| {
                if let Event::Tick { elapsed } = event
                    && spin.spinning
                {
                    spin.turn = (spin.turn + elapsed.as_secs_f32() * TURNS_PER_SECOND).fract();
                }

                Propagation::Continue
            })
            .continuous();

            canvas.set_name(Some("GPU canvas"));

            let canvas = ui.widgets().add_child(root, Box::new(canvas));

            ui.widgets().request_animation(canvas);
        }

        // On SDL2 and in the browser there is no GPU canvas: the page shows its placeholder.
        #[cfg(not(feature = "sdl3"))]
        ui.widgets().add_child(
            root,
            Box::new(Placeholder::new(point(10, 34), size(320, 200))),
        );

        // Drawn over the canvas's top left-hand corner, like any widget over another.
        ui.widgets().add_child(
            root,
            Box::new(CheckBox::new("Spin").checked(true).at(18, 42).size(64, 20)),
        );

        label(
            ui,
            root,
            10,
            244,
            500,
            "It needs the SDL3 backend and a GPU device.  Start the Showcase with:",
        );
        label(
            ui,
            root,
            10,
            264,
            500,
            "PUSHROD_SHOWCASE_GPU=1 cargo run -p pushrod-showcase",
        );
        label(
            ui,
            root,
            10,
            284,
            500,
            "    --no-default-features --features sdl3",
        );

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

        let Some(&canvas) = children.get(CANVAS) else {
            return;
        };

        set_spinning(ui, canvas, *checked);
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("gpu_canvas.rs")
    }
}

/// Stops or starts the cube.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `canvas` - The GPU canvas.
/// * `spinning` - Whether the cube turns by itself.
#[cfg(feature = "sdl3")]
fn set_spinning(ui: &mut ShowcaseUi<'_>, canvas: WidgetId, spinning: bool) {
    use pushrod_sdl3::gpu_canvas::GpuCanvas;

    if let Some(canvas) = ui.widgets().get_as_mut::<GpuCanvas<Spin>>(canvas) {
        canvas.data_mut().spinning = spinning;
    }
}

/// Does nothing: without the `SDL3` backend there is no cube to stop.
///
/// # Arguments
///
/// * `_ui` - The callback handle.
/// * `_canvas` - The placeholder.
/// * `_spinning` - Whether the cube would turn by itself.
#[cfg(not(feature = "sdl3"))]
fn set_spinning(_ui: &mut ShowcaseUi<'_>, _canvas: WidgetId, _spinning: bool) {}

/// What a GPU canvas draws where there is no GPU device, for the backends that have no GPU
/// canvas at all: a white box with a one-pixel black border and "GPU canvas" in the middle.
#[cfg(not(feature = "sdl3"))]
#[derive(Debug)]
struct Placeholder {
    core: pushrod::widget::WidgetCore,
}

#[cfg(not(feature = "sdl3"))]
impl Placeholder {
    /// Creates the placeholder.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    ///
    /// # Returns
    ///
    /// The new `Placeholder`.
    fn new(origin: pushrod::geometry::Point, size: pushrod::geometry::Size) -> Self {
        Self {
            core: pushrod::widget::WidgetCore::new(origin, size),
        }
    }
}

#[cfg(not(feature = "sdl3"))]
impl pushrod::widget::Widget for Placeholder {
    fn core(&self) -> &pushrod::widget::WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut pushrod::widget::WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn pushrod::paint::Painter) {
        use pushrod::color::Color;
        use pushrod::geometry::Rect;
        use pushrod::paint::{self, TextJustify, TextStyle, Truncate};

        let size = self.get_size();
        let style = TextStyle::new(Default::default(), Color::BLACK, TextJustify::Center);
        let inside = Rect::new(4, 0, size.w.saturating_sub(8), size.h);

        p.fill(Color::WHITE);
        paint::text(p, inside, &style, Color::BLACK, "GPU canvas", Truncate::End);
        paint::border(p, size, Color::BLACK, 1);
    }
}
