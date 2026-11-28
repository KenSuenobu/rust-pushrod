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

//! A list-and-detail window built on a split view.
//!
//! - The list of mail folders sits in the left pane, a message in the right.  Drag the gray
//!   divider to resize them; the list is never narrower than 80 pixels and the message pane
//!   never narrower than 160.
//! - Double-click the divider to collapse the list, and again to bring it back.
//! - Tick **Outline mode** to drag only a line, resizing the panes once on release.
//! - Resize the window: the message pane takes the extra space.
//! - The status line shows the divider position after each change.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example split_view`.  Pass `--screenshot <file.png>`
//! to draw one frame with the divider at 220 pixels, save it, and exit; add `drag` to show the
//! outline halfway through a drag instead.  This is how the documentation screenshots are made.
//! All sample data is fictional.

use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::layout::Anchors;
use pushrod::widget::{Widget, WidgetId};
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::split_view::sizing::Pane;
use pushrod_widgets::split_view::{SplitDirection, SplitView};
use pushrod_widgets::text::Text;

/// The window size, in pixels.
const WINDOW_W: u32 = 480;
const WINDOW_H: u32 = 240;

/// The fictional message the detail pane shows.
const MESSAGE: [(&str, i32, Color); 2] = [
    ("Subject: Weekly report", 6, Color::BLACK),
    ("From: reports@example.com", 28, Color::RGB(90, 90, 90)),
];

/// Builds the window: the split view with its list and message, the outline-mode check box,
/// and the status line.
///
/// # Arguments
///
/// * `engine` - The application.
///
/// # Returns
///
/// The split view's ID and the outline-mode check box's ID.
fn build(engine: &mut Engine) -> (WidgetId, WidgetId) {
    let split = engine.add_widget(
        SplitView::new(SplitDirection::Horizontal)
            .at(14, 14)
            .size(452, 160)
            .pane(Pane::new(140).min(80).collapsible())
            .pane(Pane::new(300).min(160)),
    );
    let panes = engine
        .widgets()
        .get_as::<SplitView>(split)
        .map(SplitView::panes)
        .unwrap_or_default();
    let (Some(&list_pane), Some(&detail_pane)) = (panes.first(), panes.get(1)) else {
        return (split, split);
    };

    // The list fills its pane and follows it as the divider moves.
    let mut list =
        ListView::new(VecModel::new(["Inbox", "Drafts", "Sent", "Archive"])).size(140, 82);

    list.select(0);
    list.set_anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP);
    engine.add_child_widget(list_pane, list);

    for (line, y, color) in MESSAGE {
        let mut text = Text::new(line).at(14, y).size(272, 20).font_color(color);

        text.set_anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::TOP);
        engine.add_child_widget(detail_pane, text);
    }

    let outline = engine.add_widget(CheckBox::new("Outline mode").at(14, 186).size(200, 20));
    let status = engine.add_widget(Text::new("Divider at 140 px").at(14, 212).size(452, 20));

    engine.on_toggle(outline, move |_state, ui, on| {
        if let Some(view) = ui.get_mut::<SplitView>(split) {
            view.set_outline_mode(on);
        }
    });
    engine.on_value_change(split, move |_state, ui| {
        let line = ui.get::<SplitView>(split).map(|view| {
            if view.is_collapsed(0) {
                "List collapsed".to_string()
            } else {
                format!("Divider at {} px", view.positions()[0])
            }
        });

        if let (Some(line), Some(text)) = (line, ui.get_mut::<Text>(status)) {
            text.set_text(line);
        }
    });

    (split, outline)
}

/// Sends a left-button event at a point.
///
/// # Arguments
///
/// * `engine` - The application.
/// * `position` - Where, in window coordinates.
/// * `down` - `true` to press, `false` to release.
fn button(engine: &mut Engine, position: Point, down: bool) {
    let event = if down {
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        }
    } else {
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        }
    };

    engine.dispatch(event, &mut ());
}

/// Moves the divider from 140 to 220 pixels by dragging it, then draws one frame and saves it.
/// With `drag`, outline mode is on and the frame is drawn before the release.
///
/// # Arguments
///
/// * `engine` - The application, built.
/// * `split` - The split view's ID.
/// * `outline` - The outline-mode check box's ID.
/// * `settings` - The window to draw into.
/// * `path` - Where to save the PNG.
/// * `drag` - `true` to save the outline mid-drag.
///
/// # Returns
///
/// Nothing on success.
///
/// # Errors
///
/// Returns the backend's error if the window cannot be created or the image cannot be saved.
fn save_screenshot(
    mut engine: Engine,
    split: WidgetId,
    outline: WidgetId,
    settings: &WindowSettings,
    path: &str,
    drag: bool,
) -> Result<(), pushrod::error::Error> {
    let mut backend = Sdl2Backend::new(settings)?;

    if let Some(view) = engine.widgets().get_as_mut::<SplitView>(split) {
        view.set_outline_mode(drag);
    }

    if let Some(check_box) = engine.widgets().get_as_mut::<CheckBox>(outline) {
        check_box.set_checked(drag);
    }

    engine.widgets().draw_loop(&mut backend);

    // The divider's middle: inside the border (1), past the 140-pixel list, half its width.
    let start = Point {
        x: 14 + 1 + 140 + 3,
        y: 90,
    };
    let end = Point {
        x: start.x + 80,
        y: start.y,
    };

    engine.dispatch(InputEvent::MouseMove { position: start }, &mut ());
    button(&mut engine, start, true);
    engine.dispatch(InputEvent::MouseMove { position: end }, &mut ());

    if !drag {
        button(&mut engine, end, false);
    }

    for _ in 0..2 {
        engine.widgets().draw_loop(&mut backend);
        engine.run_idle(&mut ());
    }

    engine.widgets().invalidate_all();
    engine.widgets().draw_loop(&mut backend);
    backend.save_screenshot(path)
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let settings = WindowSettings::new("pushrod: split view", size(WINDOW_W, WINDOW_H));
    let mut engine: Engine = Engine::new(size(WINDOW_W, WINDOW_H), 30);
    let (split, outline) = build(&mut engine);
    let args: Vec<String> = std::env::args().collect();

    if let Some(index) = args.iter().position(|a| a == "--screenshot")
        && let Some(path) = args.get(index + 1)
    {
        let drag = args.get(index + 2).map(String::as_str) == Some("drag");

        return save_screenshot(engine, split, outline, &settings, path, drag);
    }

    pushrod_sdl2::run(engine, settings, ())?;
    Ok(())
}
