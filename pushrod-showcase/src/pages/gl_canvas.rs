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

//! The GL Canvas page: a spinning textured cube rendered with OpenGL offscreen on `SDL2` and
//! copied into a widget each frame, with a check box drawn over it.
//!
//! The cube needs the `SDL2` backend and OpenGL 3.2, and is drawn when
//! [`GPU_VARIABLE`](crate::backend::GPU_VARIABLE) is set.  Everywhere else (on `SDL3`, in the
//! browser, in the tour) the page shows the placeholder a GL canvas draws without OpenGL.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::event::Event;
use pushrod::geometry::{point, size};
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;

/// The cube of the `gl_cube` example: its shaders, mesh, texture, and draw call.
#[cfg(all(feature = "sdl2", not(feature = "sdl3")))]
#[allow(dead_code)] // The scene's own tests are not part of this crate.
#[path = "../../../pushrod-sdl2/examples/gl_cube/scene.rs"]
mod scene;

/// Where the canvas is among the page's children, for the "Spin" check box.
const CANVAS: usize = 1;

/// How far the cube turns each second, in turns.
#[cfg(all(feature = "sdl2", not(feature = "sdl3")))]
const TURNS_PER_SECOND: f32 = 0.25;

/// What the canvas's closures share.
#[cfg(all(feature = "sdl2", not(feature = "sdl3")))]
#[derive(Debug, Clone, Copy)]
struct Spin {
    /// How far the cube has turned, in turns.
    turn: f32,
    /// Whether the cube turns by itself.
    spinning: bool,
}

/// GL Canvas: 3D rendered with OpenGL offscreen on `SDL2`, copied into a widget.
pub struct GlCanvasPage;

impl Page for GlCanvasPage {
    fn name(&self) -> &'static str {
        "GL Canvas"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Render 3D with OpenGL offscreen on SDL2, copied into a widget under and beside others."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 330));

        label(
            ui,
            root,
            10,
            10,
            500,
            "A cube rendered with OpenGL offscreen, under a check box",
        );

        add_canvas(ui, root);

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
            "It needs the SDL2 backend and OpenGL 3.2.  Start the Showcase with:",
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
            "Each frame is copied through memory: slower than SDL3's GPU canvas.",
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
        crate::source_view::build_source("gl_canvas.rs")
    }
}

/// Adds the canvas: on `SDL2`, when the Showcase was asked for 3D, a GL canvas whose closure
/// creates the cube in the canvas's OpenGL context the first time it runs, then draws it once a
/// frame; everywhere else, the placeholder.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
#[cfg(all(feature = "sdl2", not(feature = "sdl3")))]
fn add_canvas(ui: &mut ShowcaseUi<'_>, root: WidgetId) {
    use pushrod::event::Propagation;
    use pushrod::widget::Widget;
    use pushrod_sdl2::gl_canvas::GlCanvas;

    if !crate::backend::gpu_asked() {
        add_placeholder(ui, root);
        return;
    }

    let mut cube: Option<scene::Cube> = None;
    let mut canvas = GlCanvas::with_data(
        point(10, 34),
        size(320, 200),
        Spin {
            turn: 0.1,
            spinning: true,
        },
        move |frame, spin: &Spin| {
            if cube.is_none() {
                cube = Some(scene::Cube::new(frame)?);
            }

            if let Some(cube) = &cube {
                cube.draw(frame, spin.turn);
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

    canvas.set_name(Some("GL canvas"));

    let canvas = ui.widgets().add_child(root, Box::new(canvas));

    ui.widgets().request_animation(canvas);
}

/// Adds the placeholder: on `SDL3` and in the browser there is no GL canvas.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
#[cfg(not(all(feature = "sdl2", not(feature = "sdl3"))))]
fn add_canvas(ui: &mut ShowcaseUi<'_>, root: WidgetId) {
    add_placeholder(ui, root);
}

/// Adds what a GL canvas draws without OpenGL, where the canvas goes.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
fn add_placeholder(ui: &mut ShowcaseUi<'_>, root: WidgetId) {
    ui.widgets().add_child(
        root,
        Box::new(super::CanvasPlaceholder::new(
            point(10, 34),
            size(320, 200),
            "GL canvas",
        )),
    );
}

/// Stops or starts the cube; does nothing to the placeholder.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `canvas` - The GL canvas, or the placeholder.
/// * `spinning` - Whether the cube turns by itself.
#[cfg(all(feature = "sdl2", not(feature = "sdl3")))]
fn set_spinning(ui: &mut ShowcaseUi<'_>, canvas: WidgetId, spinning: bool) {
    use pushrod_sdl2::gl_canvas::GlCanvas;

    if let Some(canvas) = ui.widgets().get_as_mut::<GlCanvas<Spin>>(canvas) {
        canvas.data_mut().spinning = spinning;
    }
}

/// Does nothing: without the `SDL2` backend there is no cube to stop.
///
/// # Arguments
///
/// * `_ui` - The callback handle.
/// * `_canvas` - The placeholder.
/// * `_spinning` - Whether the cube would turn by itself.
#[cfg(not(all(feature = "sdl2", not(feature = "sdl3"))))]
fn set_spinning(_ui: &mut ShowcaseUi<'_>, _canvas: WidgetId, _spinning: bool) {}
