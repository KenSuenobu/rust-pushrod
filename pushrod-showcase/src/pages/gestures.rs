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

//! The Gestures page: pinch a picture to zoom around the pinch center, and flick a list so it
//! coasts and slows down.  A check box turns on reduced motion, which stops the coasting.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::controllers::ControllerEvent;
use pushrod::event::{Event, EventCtx, Propagation};
use pushrod::geometry::{Point, Rect, Vector, point, size, vector};
use pushrod::input::gestures::GestureController;
use pushrod::paint::{self, Painter, Wrap};
use pushrod::widget::{Invalidation, Widget, WidgetCore, WidgetId};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::text::Text;

/// The size of each panel, in pixels.
const PANEL_W: u32 = 190;
const PANEL_H: u32 = 150;

/// The gap between panels.
const GAP: i32 = 10;

/// Where the panels start, below their headings.
const PANEL_Y: i32 = 54;

/// The height of one line of a heading.
const LINE_H: i32 = 20;

/// The inset of a panel's content from its edge.
const INSET: i32 = 8;

/// The panels' fill and frame, the gray of the headings, and the color of the notes.
const PANEL_FILL: Color = Color::RGB(236, 236, 236);
const PANEL_FRAME: Color = Color::RGB(190, 190, 190);
const MUTED: Color = Color::RGB(100, 100, 100);
const NOTE_COLOR: Color = Color::RGB(40, 90, 160);

/// The picture: a light square with a darker disc in the middle, black outlines.
const SQUARE_FILL: Color = Color::RGB(200, 200, 200);
const DISC_FILL: Color = Color::RGB(150, 150, 150);

/// The picture's square side and disc radius at a zoom of 1.
const SQUARE_SIDE: f32 = 32.0;
const DISC_RADIUS: f32 = 8.0;

/// How far the picture may zoom out and in.
const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 8.0;

/// The text under the pinch panel before anything was pinched.
const PINCH_NOTE: &str = "Pinch(scale)";

/// Pinch and flick: a zoomable picture and a list that coasts.
pub struct GesturesPage;

impl Page for GesturesPage {
    fn name(&self) -> &'static str {
        "Gestures"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Pinch to zoom around the pinch center; flick a list and it coasts, then slows."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(3 * PANEL_W + 2 * GAP as u32 + 20, 270));
        let x = |n: i32| 10 + n * (PANEL_W as i32 + GAP);

        heading(ui, root, x(0), 1, "Pinch with two fingers");
        heading(ui, root, x(1), 1, "Zoomed in");
        // Too long for one line over a panel: it wraps, and the others line up with its end.
        heading(
            ui,
            root,
            x(2),
            2,
            "Flick: the list keeps scrolling, then slows",
        );

        for n in 0..3 {
            panel(ui, root, x(n));
        }

        let canvas = |zoom, hint| {
            ZoomCanvas::new(
                Rect::new(
                    INSET,
                    INSET,
                    PANEL_W - 2 * INSET as u32,
                    PANEL_H - 2 * INSET as u32,
                ),
                zoom,
                hint,
            )
        };
        let pinch_panel = ui.widgets().children_of(root)[3];
        let zoomed_panel = ui.widgets().children_of(root)[4];
        let list_panel = ui.widgets().children_of(root)[5];

        ui.widgets()
            .add_child(pinch_panel, Box::new(canvas(1.0, true)));
        ui.widgets()
            .add_child(zoomed_panel, Box::new(canvas(2.0, false)));

        let mut list = ListView::new(VecModel::new((1..=100).map(|n| format!("Row {n}"))))
            .at(INSET, INSET)
            .size(PANEL_W - 2 * INSET as u32 - 16, PANEL_H - 2 * INSET as u32);

        list.scroll_to_row(30);
        ui.widgets().add_child(list_panel, Box::new(list));
        ui.widgets()
            .add_child(list_panel, Box::new(MotionLines::new()));

        note(ui, root, x(0), PINCH_NOTE);
        note(ui, root, x(2), "Scrolled (kinetic)");

        ui.widgets().add_child(
            root,
            Box::new(
                CheckBox::new("Reduce motion: a flick stops at once")
                    .at(10, PANEL_Y + PANEL_H as i32 + 40)
                    .size(320, 20),
            ),
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        match event {
            Event::Toggled { id, checked } if ui.widgets().children_of(root).contains(id) => {
                ui.set_reduced_motion(*checked);
            }
            Event::ValueChanged { id } => {
                let Some(zoom) = ui.get::<ZoomCanvas>(*id).map(|c| c.zoom()) else {
                    return;
                };

                let children = ui.widgets().children_of(root).to_vec();
                let note = children.into_iter().find(|child| {
                    ui.get::<Text>(*child)
                        .is_some_and(|text| text.get_text().starts_with(PINCH_NOTE))
                });

                if let Some(text) = note.and_then(|note| ui.get_mut::<Text>(note)) {
                    text.set_text(format!("{PINCH_NOTE}: zoom {zoom:.1}x"));
                }
            }
            _ => {}
        }
    }

    fn leave(&self, ui: &mut ShowcaseUi<'_>, _root: WidgetId) {
        // The other pages animate as the application chose.
        ui.set_reduced_motion(false);
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("gestures.rs")
    }
}

/// Adds a gray heading above a panel, its last line just above the panel.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - The heading's left edge.
/// * `lines` - How many lines it takes; more than one wraps it at words.
/// * `text` - The heading.
fn heading(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32, lines: i32, text: &str) {
    let y = PANEL_Y - 6 - lines * LINE_H;
    let id = label(ui, root, x, y, PANEL_W, text);

    if let Some(heading) = ui.get_mut::<Text>(id) {
        heading.set_font_color(MUTED);

        if lines > 1 {
            heading.set_wrap(Wrap::Word);
            heading.set_size(size(PANEL_W, (lines * LINE_H) as u32));
        }
    }
}

/// Adds a gray panel with a light frame.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - The panel's left edge.
fn panel(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32) {
    let mut frame = Frame::new()
        .at(x, PANEL_Y)
        .size(PANEL_W, PANEL_H)
        .border_color(PANEL_FRAME);

    frame.set_color(PANEL_FILL);
    ui.widgets().add_child(root, Box::new(frame));
}

/// Adds a blue note under a panel.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - The panel's left edge.
/// * `text` - The note.
fn note(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32, text: &str) {
    ui.widgets().add_child(
        root,
        Box::new(
            Text::new(text)
                .font_color(NOTE_COLOR)
                .at(x + 10, PANEL_Y + PANEL_H as i32 + 6)
                .size(PANEL_W - 10, 18),
        ),
    );
}

/// Fills a disc, one row of pixels at a time.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `center` - The disc's center.
/// * `radius` - Its radius, in pixels.
/// * `color` - Its color.
fn disc(p: &mut dyn Painter, center: Vector, radius: f32, color: Color) {
    let rows = radius.max(0.0).round() as i32;

    for dy in -rows..=rows {
        let half = (radius * radius - (dy * dy) as f32).max(0.0).sqrt();
        let left = (center.x - half).round() as i32;
        let width = ((center.x + half).round() as i32 - left + 1).max(1) as u32;

        p.fill_rect(
            Rect::new(left, center.y.round() as i32 + dy, width, 1),
            color,
        );
    }
}

/// A picture that zooms around the pinch center and pans with two fingers: what an image viewer
/// or canvas view does with a [`GestureController`].
struct ZoomCanvas {
    core: WidgetCore,
    /// How much the picture is magnified.
    zoom: f32,
    /// Where the picture's center is, in the canvas's own coordinates.
    center: Vector,
    /// Whether to draw two fingers about to pinch, until the first pinch.
    hint: bool,
}

impl ZoomCanvas {
    /// Creates a canvas showing the picture in its middle.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The canvas's place in its panel, and its size.
    /// * `zoom` - The starting zoom.
    /// * `hint` - Whether to draw two fingers about to pinch.
    ///
    /// # Returns
    ///
    /// The canvas.
    fn new(bounds: Rect, zoom: f32, hint: bool) -> Self {
        let mut core = WidgetCore::new(point(bounds.x, bounds.y), size(bounds.w, bounds.h));

        core.add_controller(GestureController::new());

        Self {
            core,
            zoom,
            center: vector(bounds.w as f32 / 2.0, bounds.h as f32 / 2.0),
            hint,
        }
    }

    /// Returns how much the picture is magnified.
    ///
    /// # Returns
    ///
    /// The zoom.
    fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Zooms around a point, so the part of the picture under it stays still.
    ///
    /// # Arguments
    ///
    /// * `scale` - How much to zoom by.
    /// * `around` - The point, in the canvas's own coordinates.
    fn pinch(&mut self, scale: f32, around: Vector) {
        let zoom = (self.zoom * scale).clamp(MIN_ZOOM, MAX_ZOOM);
        let applied = zoom / self.zoom;

        self.center = around + (self.center - around) * applied;
        self.zoom = zoom;
        self.hint = false;
    }
}

impl Widget for ZoomCanvas {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the white canvas, the picture at its zoom, and the pinch hint.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the canvas.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        paint::fill(p, Color::WHITE);

        let side = SQUARE_SIDE * self.zoom;
        let corner = self.center - vector(side / 2.0, side / 2.0);
        let square = Rect::new(
            corner.x.round() as i32,
            corner.y.round() as i32,
            side.round() as u32,
            side.round() as u32,
        );
        let radius = DISC_RADIUS * self.zoom;

        p.fill_rect(square, SQUARE_FILL);
        p.rect(square, Color::BLACK);
        disc(p, self.center, radius, Color::BLACK);
        disc(p, self.center, radius - 1.0, DISC_FILL);

        if self.hint {
            // Two fingertips on a diagonal, each with the line it moves along.
            for (tip, end) in [
                (vector(-27.0, -7.0), vector(-40.0, -20.0)),
                (vector(29.0, 17.0), vector(40.0, 28.0)),
            ] {
                p.line(
                    (self.center + tip).round(),
                    (self.center + end).round(),
                    Color::BLACK,
                );
                disc(p, self.center + tip, 4.0, Color::BLACK);
            }
        }

        paint::border(p, bounds, Color::BLACK, 1);
    }

    /// Zooms for a pinch and pans for two fingers moving together, then tells the page.
    ///
    /// # Arguments
    ///
    /// * `event` - What the gesture controller recognized.
    /// * `ctx` - The context, for the canvas's position and to emit `ValueChanged`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a pinch or pan.
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();

        match event {
            ControllerEvent::Pinch { scale, center } => {
                let around = Point::new(center.x - origin.x, center.y - origin.y);

                self.pinch(*scale, Vector::from(around));
            }
            ControllerEvent::Pan { delta } => self.center += *delta,
            _ => return Propagation::Continue,
        }

        self.invalidate(Invalidation::Paint);
        ctx.emit(Event::ValueChanged { id: self.get_id() });
        Propagation::Stop
    }
}

/// Three short gray lines beside the list: it is still moving.
struct MotionLines {
    core: WidgetCore,
}

impl MotionLines {
    /// Creates the lines, beside the list in its panel.
    ///
    /// # Returns
    ///
    /// The widget.
    fn new() -> Self {
        let x = PANEL_W as i32 - INSET - 6;

        Self {
            core: WidgetCore::new(point(x, 30), size(3, 90)),
        }
    }
}

impl Widget for MotionLines {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the lines on the panel's gray.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the lines.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, PANEL_FILL);

        for top in [0, 36, 72] {
            p.line(point(1, top), point(1, top + 16), PANEL_FRAME);
        }
    }
}
