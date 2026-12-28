// Image Viewer Tests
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

//! Drives an image viewer in an engine: fit, fill, and actual size, zoom around the pointer, pan
//! by dragging, double-click, the zoom bar, tiled drawing, and the events it posts.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::image_viewer::{ImageViewer, ImageViewerCallbacks, TILE_SIZE, ZoomMode};
use pushrod_widgets::choice_button::ChoiceButton;

/// The zoom factors reported.
type Log = Vec<f32>;

/// The viewer's position in the window.
const AT: (i32, i32) = (10, 10);

/// A window with a viewer at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    viewer: WidgetId,
}

impl Fixture {
    /// Builds the window around a viewer.
    fn new(viewer: ImageViewer) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(480, 360), 30);
        let viewer = engine.add_widget(viewer.at(AT.0, AT.1));

        engine.on_zoom_change(viewer, |log: &mut Log, _ui, _id, factor| log.push(factor));

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(480, 360)),
            log: Log::new(),
            viewer,
        };

        fixture.frame();
        fixture
    }

    /// A viewer of a picture of a size, 222 by 172 pixels, so its view is 220 by 170.
    fn of(width: u32, height: u32, mode: ZoomMode) -> Self {
        Self::new(
            ImageViewer::new(picture(width, height))
                .size(222, 172)
                .zoom_mode(mode),
        )
    }

    /// Draws frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..6 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Sends one input event, then runs frames.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Moves the pointer to a point of the view (its upper left-hand corner is 0, 0).
    fn hover(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseMove {
            position: point(AT.0 + 1 + x, AT.1 + 1 + y),
        });
    }

    /// Presses the left button at a point of the view.
    fn press(&mut self, x: i32, y: i32, clicks: u8) {
        self.send(InputEvent::MouseDown {
            position: point(AT.0 + 1 + x, AT.1 + 1 + y),
            button: MouseButton::Left,
            clicks,
        });
    }

    /// Releases the left button at a point of the view.
    fn release(&mut self, x: i32, y: i32) {
        self.send(InputEvent::MouseUp {
            position: point(AT.0 + 1 + x, AT.1 + 1 + y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Turns the wheel with Ctrl held, over a point of the view.
    fn ctrl_wheel(&mut self, x: i32, y: i32, steps: i32) {
        self.hover(x, y);
        self.send(InputEvent::ModifiersChanged(Modifiers::CTRL));
        self.send(InputEvent::wheel(point(0, steps)));
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Returns the viewer.
    fn viewer(&mut self) -> &mut ImageViewer {
        self.engine
            .widgets()
            .get_as_mut::<ImageViewer>(self.viewer)
            .unwrap()
    }

    /// Returns the picture parts of the viewer's latest paint: what was taken and where it went.
    fn parts(&self) -> Vec<(Rect, Rect)> {
        self.backend
            .painted
            .iter()
            .rev()
            .find(|(id, _)| *id == self.viewer)
            .map(|(_, calls)| {
                calls
                    .iter()
                    .filter_map(|call| match call {
                        PaintCall::ImagePart(_, Some(source), bounds) => Some((*source, *bounds)),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap()
    }

    /// Returns every call of the viewer's latest paint.
    fn calls(&self) -> Vec<PaintCall> {
        self.backend
            .painted
            .iter()
            .rev()
            .find(|(id, _)| *id == self.viewer)
            .map(|(_, calls)| calls.clone())
            .unwrap()
    }
}

/// Returns the header of a PNG file of a size, which is all the headless painter reads, held
/// under a key.
fn picture(width: u32, height: u32) -> String {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];

    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    pushrod::image_data::register(bytes)
}

/// Asserts that two factors are the same to within rounding.
fn near(left: f32, right: f32) {
    assert!(
        (left - right).abs() < 0.001 * left.abs().max(1.0),
        "{left} is not {right}"
    );
}

#[test]
fn fit_draws_the_whole_picture_inside_the_view_and_centers_it() {
    let mut fixture = Fixture::of(1000, 500, ZoomMode::Fit);

    near(fixture.viewer().get_zoom(), 0.22);
    assert_eq!(fixture.viewer().image_size(), Some(size(1000, 500)));
    assert_eq!(
        fixture.parts(),
        vec![(Rect::new(0, 0, 1000, 500), Rect::new(1, 1 + 30, 220, 110))]
    );
}

#[test]
fn fill_covers_the_view_and_scrolls_along_the_longer_side() {
    let mut fixture = Fixture::of(1000, 500, ZoomMode::Fill);

    near(fixture.viewer().get_zoom(), 0.34);
    assert!(fixture.viewer().viewport_size().w < 220 || fixture.viewer().viewport_size().h < 170);

    let (source, bounds) = fixture.parts()[0];

    // Only the visible part of the picture is taken, and it fills the view.
    assert!(source.w < 1000);
    assert_eq!(bounds.h, fixture.viewer().viewport_size().h);
}

#[test]
fn actual_size_shows_a_picture_pixel_as_a_screen_pixel() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);
    let view = fixture.viewer().viewport_size();

    near(fixture.viewer().get_zoom(), 1.0);
    assert_eq!(
        fixture.parts(),
        vec![(
            Rect::new(0, 0, view.w + 1, view.h + 1),
            Rect::new(1, 1, view.w + 1, view.h + 1)
        )]
    );
}

#[test]
fn a_small_picture_at_actual_size_is_centered() {
    let mut fixture = Fixture::of(100, 50, ZoomMode::Actual);

    assert_eq!(
        fixture.parts(),
        vec![(Rect::new(0, 0, 100, 50), Rect::new(1 + 60, 1 + 60, 100, 50))]
    );
    assert_eq!(fixture.viewer().offset(), point(0, 0));
}

#[test]
fn ctrl_wheel_zooms_around_the_pointer() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    fixture.viewer().scroll_to(point(300, 200));
    fixture.frame();

    // The picture point under the pointer before: (300 + 50, 200 + 40) at factor 1.
    fixture.ctrl_wheel(50, 40, 1);

    let factor = fixture.viewer().get_zoom();

    near(factor, 1.25);
    assert_eq!(fixture.viewer().get_zoom_mode(), ZoomMode::Factor(1.25));

    let offset = fixture.viewer().offset();

    // The picture point under the pointer stays there, to within a pixel of the zoomed picture.
    assert!(((50 + offset.x) as f32 / factor - 350.0).abs() <= 1.0 / factor);
    assert!(((40 + offset.y) as f32 / factor - 240.0).abs() <= 1.0 / factor);
    assert_eq!(fixture.log, vec![1.25]);
}

#[test]
fn ctrl_wheel_down_zooms_out_and_stays_in_range() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    for _ in 0..40 {
        fixture.ctrl_wheel(50, 40, -1);
    }

    near(fixture.viewer().get_zoom(), 0.05);
}

#[test]
fn the_plain_wheel_pans_and_does_not_zoom() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    fixture.hover(50, 40);
    fixture.send(InputEvent::wheel(point(0, -1)));

    assert_eq!(fixture.viewer().offset(), point(0, 60));
    near(fixture.viewer().get_zoom(), 1.0);
    assert!(fixture.log.is_empty());
}

#[test]
fn dragging_pans_the_picture_with_the_pointer() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    fixture.press(100, 100, 1);
    fixture.hover(70, 60);
    fixture.hover(40, 30);
    fixture.release(40, 30);

    assert_eq!(fixture.viewer().offset(), point(60, 70));

    // Dragging the other way stops at the picture's edge.
    fixture.press(10, 10, 1);
    fixture.hover(200, 160);
    fixture.release(200, 160);
    assert_eq!(fixture.viewer().offset(), point(0, 0));
}

#[test]
fn a_drag_shows_the_hand_pointer() {
    use pushrod::pointer::PointerShape;

    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    assert_eq!(
        fixture.viewer().pointer_shape(point(50, 50)),
        Some(PointerShape::Grab)
    );

    fixture.press(100, 100, 1);
    assert_eq!(
        fixture.viewer().pointer_shape(point(50, 50)),
        Some(PointerShape::Grabbing)
    );
    fixture.release(100, 100);

    // A picture that fits has nothing to grab.
    let mut fits = Fixture::of(100, 50, ZoomMode::Fit);

    assert_eq!(fits.viewer().pointer_shape(point(50, 50)), None);
}

#[test]
fn a_double_click_toggles_fit_and_one_hundred_percent() {
    let mut fixture = Fixture::of(1000, 500, ZoomMode::Fit);

    fixture.press(110, 85, 2);
    fixture.release(110, 85);
    assert_eq!(fixture.viewer().get_zoom_mode(), ZoomMode::Actual);
    near(fixture.viewer().get_zoom(), 1.0);

    fixture.press(110, 85, 2);
    fixture.release(110, 85);
    assert_eq!(fixture.viewer().get_zoom_mode(), ZoomMode::Fit);
    near(fixture.viewer().get_zoom(), 0.22);
    assert_eq!(fixture.log.len(), 2);
    near(fixture.log[0], 1.0);
}

#[test]
fn plus_and_minus_zoom_around_the_middle() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    fixture.press(5, 5, 1);
    fixture.release(5, 5);
    fixture.key(Key::Char('+'));
    near(fixture.viewer().get_zoom(), 1.25);

    fixture.key(Key::Char('-'));
    fixture.key(Key::Char('-'));
    near(fixture.viewer().get_zoom(), 0.8);
}

#[test]
fn the_arrow_keys_pan() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    fixture.press(5, 5, 1);
    fixture.release(5, 5);
    fixture.key(Key::Right);
    fixture.key(Key::Down);
    assert_eq!(fixture.viewer().offset(), point(40, 40));
}

#[test]
fn a_zoom_set_from_code_is_reported_once() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    assert!(
        fixture.log.is_empty(),
        "the first arrangement is not a change"
    );

    fixture.viewer().set_zoom(2.0);
    fixture.frame();
    assert_eq!(fixture.log, vec![2.0]);

    fixture.viewer().set_zoom_mode(ZoomMode::Fit);
    fixture.frame();
    assert_eq!(fixture.log.len(), 2);
    near(fixture.log[1], 0.2125);

    fixture.viewer().set_zoom_mode(ZoomMode::Fit);
    fixture.frame();
    assert_eq!(fixture.log.len(), 2);
}

#[test]
fn zoom_is_kept_in_range() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    fixture.viewer().set_zoom(1000.0);
    fixture.frame();
    near(fixture.viewer().get_zoom(), 16.0);

    fixture.viewer().set_zoom(f32::NAN);
    fixture.frame();
    near(fixture.viewer().get_zoom(), 1.0);
}

#[test]
fn a_large_picture_is_drawn_in_tiles() {
    let mut fixture = Fixture::of(5000, 3000, ZoomMode::Fit);
    let parts = fixture.parts();

    // 5000 by 3000 in tiles of at most 2048: three columns, two rows.
    assert_eq!(parts.len(), 6);
    assert!(
        parts
            .iter()
            .all(|(source, _)| source.w <= TILE_SIZE && source.h <= TILE_SIZE)
    );
    assert_eq!(
        parts
            .iter()
            .map(|(source, _)| i64::from(source.w * source.h))
            .sum::<i64>(),
        15_000_000
    );

    // Zoomed in, only the visible part is drawn, still in tiles.
    fixture.viewer().set_zoom(1.0);
    fixture.frame();

    let parts = fixture.parts();

    assert!(parts.len() <= 4);
    assert!(parts.iter().all(|(source, bounds)| {
        source.w <= TILE_SIZE
            && source.h <= TILE_SIZE
            && bounds.x >= 1
            && bounds.y >= 1
            && bounds.x + bounds.w as i32 <= 1 + 221
            && bounds.y + bounds.h as i32 <= 1 + 171
    }));
}

#[test]
fn tiles_stay_inside_the_view_when_zoomed_far_in() {
    let mut fixture = Fixture::of(5000, 3000, ZoomMode::Factor(16.0));

    fixture.viewer().scroll_to(point(40_000, 20_000));
    fixture.frame();

    let parts = fixture.parts();

    assert!(!parts.is_empty());
    assert!(
        parts
            .iter()
            .all(|(source, bounds)| source.w < 40 && bounds.w <= 221 + 16)
    );
}

#[test]
fn a_picture_that_cannot_be_loaded_is_a_crossed_box() {
    let mut fixture = Fixture::new(ImageViewer::new("missing.png").size(222, 172));
    let calls = fixture.calls();

    assert!(fixture.parts().is_empty());
    assert!(calls.iter().any(|call| matches!(call, PaintCall::Line(..))));
    assert_eq!(fixture.viewer().image_size(), None);
}

#[test]
fn another_picture_starts_at_its_corner_and_reports_its_zoom() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);

    fixture.viewer().scroll_to(point(100, 100));
    fixture.frame();
    fixture.viewer().set_image(picture(300, 300));
    fixture.frame();

    assert_eq!(fixture.viewer().offset(), point(0, 0));
    assert_eq!(fixture.viewer().image_size(), Some(size(300, 300)));
}

#[test]
fn the_zoom_bar_shows_the_percentage_and_the_choice_changes_the_zoom() {
    let mut fixture = Fixture::new(
        ImageViewer::new(picture(1000, 800))
            .size(222, 200)
            .zoom_mode(ZoomMode::Actual)
            .zoom_bar(true),
    );
    let choice = fixture.viewer().part_list().get("zoom").unwrap();

    assert!(fixture.viewer().has_zoom_bar());
    assert_eq!(
        fixture
            .engine
            .widgets()
            .get_as::<ChoiceButton>(choice)
            .unwrap()
            .selected(),
        Some(4)
    );

    // The bar takes room from the view.
    assert!(fixture.viewer().viewport_size().h <= 173);

    // Choosing 200% in the bar zooms to 2.
    fixture
        .engine
        .widgets()
        .get_as_mut::<ChoiceButton>(choice)
        .unwrap()
        .set_selected(Some(5));
    fixture.frame();

    assert_eq!(fixture.viewer().get_zoom_mode(), ZoomMode::Factor(2.0));
    assert_eq!(fixture.log, vec![2.0]);

    // Choosing Fit goes back.
    fixture
        .engine
        .widgets()
        .get_as_mut::<ChoiceButton>(choice)
        .unwrap()
        .set_selected(Some(0));
    fixture.frame();

    assert_eq!(fixture.viewer().get_zoom_mode(), ZoomMode::Fit);
}

#[test]
fn the_choice_follows_a_zoom_set_from_code() {
    let mut fixture = Fixture::new(
        ImageViewer::new(picture(1000, 800))
            .size(222, 200)
            .zoom_bar(true),
    );
    let choice = fixture.viewer().part_list().get("zoom").unwrap();
    let selected = |fixture: &mut Fixture| {
        fixture
            .engine
            .widgets()
            .get_as::<ChoiceButton>(choice)
            .unwrap()
            .selected()
    };

    assert_eq!(selected(&mut fixture), Some(0));

    fixture.viewer().set_zoom(0.5);
    fixture.frame();
    assert_eq!(selected(&mut fixture), Some(3));

    // A factor the choice does not list leaves it empty.
    fixture.viewer().set_zoom(1.5);
    fixture.frame();
    assert_eq!(selected(&mut fixture), None);

    fixture.viewer().set_zoom_mode(ZoomMode::Fill);
    fixture.frame();
    assert_eq!(selected(&mut fixture), Some(1));
}

#[test]
fn the_zoom_bar_is_off_by_default_and_can_be_turned_on() {
    let mut fixture = Fixture::of(1000, 800, ZoomMode::Fit);
    let choice = fixture.viewer().part_list().get("zoom").unwrap();

    assert!(!fixture.viewer().has_zoom_bar());
    assert!(fixture.engine.widgets().get(choice).unwrap().is_hidden());

    fixture.viewer().set_zoom_bar(true);
    fixture.frame();
    assert!(!fixture.engine.widgets().get(choice).unwrap().is_hidden());
}

#[test]
fn it_is_an_image_to_a_screen_reader_and_reads_its_zoom() {
    use pushrod::accessibility::Role;

    let mut fixture = Fixture::of(1000, 800, ZoomMode::Actual);
    let info = fixture.viewer().accessibility();

    assert_eq!(info.role, Role::Image);
    assert_eq!(info.value.as_deref(), Some("100%"));
}

#[test]
fn zoom_modes_work_out_their_factors() {
    let fixture = Fixture::of(10, 10, ZoomMode::Fit);

    assert_eq!(
        ZoomMode::Fit.factor(Size::new(100, 50), size(200, 200)),
        2.0
    );
    assert_eq!(
        ZoomMode::Fill.factor(Size::new(100, 50), size(200, 200)),
        4.0
    );
    assert_eq!(ZoomMode::from_name("fill"), Some(ZoomMode::Fill));
    assert_eq!(ZoomMode::from_name("huge"), None);
    drop(fixture);
}
