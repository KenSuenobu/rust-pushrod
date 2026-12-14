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

//! A tag list built with the `Flow` layout: tags wrap onto new rows when the window is too
//! narrow for them.
//!
//! - **Drag the window's edge** to make it narrower or wider: the tags reflow, and the list
//!   grows or shrinks by whole rows.
//! - **Add tag** and **Remove tag** change the list.
//! - The line under the list moves with the list's height; it shows the list's `LayoutChanged`
//!   event.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example tag_list`.  All sample data is fictional.

use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::geometry::size;
use pushrod::layout::{Align, Alignment, Column, Flow, LayoutParams, Margin, Row};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_sdl2::WindowSettings;
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The tags, with the width each box needs for its text, in pixels.
const TAGS: [(&str, u32); 8] = [
    ("rust", 45),
    ("gui", 39),
    ("sdl2", 46),
    ("atari", 49),
    ("retro", 52),
    ("widgets", 70),
    ("layout", 60),
    ("gpu", 44),
];

/// Layout parameters that make a child fill the column's width.
///
/// # Returns
///
/// Horizontal fill, top alignment, no stretch, and no margin.
fn fill_width() -> LayoutParams {
    LayoutParams {
        alignment: Alignment::new(Align::Fill, Align::Start),
        ..LayoutParams::default()
    }
}

/// Creates the box for the tag at a position in the list; positions past the end start over.
///
/// # Arguments
///
/// * `index` - The tag's position in the list.
///
/// # Returns
///
/// The tag's box.
fn tag(index: usize) -> BoxedLabel {
    let (name, width) = TAGS[index % TAGS.len()];

    BoxedLabel::new(name).size(width, 24)
}

/// Adds a container that fills the window's width to the window's column.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
///
/// # Returns
///
/// The container's ID.
fn add_panel(engine: &mut Engine<()>) -> WidgetId {
    let mut panel = Panel::new();

    panel.set_color(Color::RGBA(236, 236, 236, 255));
    panel.set_layout_params(fill_width());

    engine.add_widget(panel)
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let mut engine: Engine<()> = Engine::new(size(460, 240), 30);
    let tags = add_panel(&mut engine);
    let buttons = add_panel(&mut engine);
    let status = engine.add_widget(Text::new("LayoutChanged events appear here.").size(300, 20));
    let add = engine.add_child_widget(buttons, Button::new("Add tag").size(100, 24));
    let remove = engine.add_child_widget(buttons, Button::new("Remove tag").size(100, 24));

    for index in 0..TAGS.len() {
        engine.add_child_widget(tags, tag(index));
    }

    for (container, layout) in [
        (
            tags,
            Box::new(Flow::new().spacing(8).margins(Margin::all(12)))
                as Box<dyn pushrod::layout::Layout>,
        ),
        (buttons, Box::new(Row::new().spacing(8))),
        (
            ROOT_WIDGET_ID,
            Box::new(Column::new().spacing(8).margins(Margin::all(12))),
        ),
    ] {
        if let Some(widget) = engine.widgets().get_mut(container) {
            widget.set_layout(layout);
        }
    }

    engine.on_click(add, move |_state, ui| {
        let count = ui.widgets().children_of(tags).len();

        ui.widgets().add_child(tags, Box::new(tag(count)));
    });

    engine.on_click(remove, move |_state, ui| {
        if let Some(last) = ui.widgets().children_of(tags).last().copied() {
            // The ID came from the tree just now, so it is there to remove.
            let _ = ui.widgets().remove(last);
        }
    });

    engine.on_engine_event(move |_state, ui, event| {
        // Only the tag list's event: setting the text arranges the window's column again,
        // which reports its own event, and reacting to that would repeat on every frame.
        if let EngineEvent::LayoutChanged { container } = event
            && *container == tags
            && let Some(text) = ui.get_mut::<Text>(status)
        {
            text.set_text(format!("LayoutChanged {{ container: {container} }}"));
        }
    });

    let mut settings = WindowSettings::new("pushrod: tag list", size(460, 240));

    settings.resizable = true;

    pushrod_sdl2::run(engine, settings, ())?;

    Ok(())
}
