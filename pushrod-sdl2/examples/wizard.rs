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

//! A three step wizard built with the `Stack` layout: the steps share one area, and only one
//! shows at a time.
//!
//! - **Next** and **Back** switch steps.  The button that cannot go further is disabled.
//! - **Type a name**, move on, and come back: the text is still there.
//! - The line at the bottom shows the `PageChanged` event.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example wizard`.  All sample data is fictional.

use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::geometry::size;
use pushrod::layout::{Column, Margin, Row, Stack};
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use pushrod_sdl2::WindowSettings;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Adds one step of the wizard to the stack, with its heading.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
/// * `stack` - The container with the `Stack` layout.
/// * `heading` - What the step asks for.
///
/// # Returns
///
/// The step's ID.
fn add_step(engine: &mut Engine<()>, stack: WidgetId, heading: &str) -> WidgetId {
    let step = engine.add_child_widget(stack, Panel::new().size(360, 120));

    engine.add_child_widget(step, Text::new(heading).at(12, 12).size(330, 20));

    step
}

/// Disables the button that would pass the first or the last step.
///
/// # Arguments
///
/// * `widgets` - The widget tree.
/// * `stack` - The container with the `Stack` layout.
/// * `back` - The **Back** button.
/// * `next` - The **Next** button.
fn update_buttons(
    widgets: &mut pushrod::cache::WidgetCache,
    stack: WidgetId,
    back: WidgetId,
    next: WidgetId,
) {
    let step = widgets.current(stack).unwrap_or(0);
    let last = widgets.children_of(stack).len().saturating_sub(1);

    for (button, enabled) in [(back, step > 0), (next, step < last)] {
        if let Some(widget) = widgets.get_mut(button) {
            widget.set_enabled(enabled);
        }
    }
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let mut engine: Engine<()> = Engine::new(size(400, 240), 30);
    let stack = engine.add_widget(Panel::new());
    let buttons = engine.add_widget(Panel::new().size(360, 30));
    let status = engine.add_widget(Text::new("PageChanged events appear here.").size(360, 20));
    let name = add_step(&mut engine, stack, "Step 1 of 3: your name");

    engine.add_child_widget(
        name,
        TextField::new()
            .at(12, 44)
            .size(260, 26)
            .with_text("Jane Doe"),
    );

    let updates = add_step(&mut engine, stack, "Step 2 of 3: updates");

    engine.add_child_widget(
        updates,
        CheckBox::new("Send me updates").at(12, 44).size(260, 20),
    );
    add_step(&mut engine, stack, "Step 3 of 3: ready to finish");

    let back = engine.add_child_widget(buttons, Button::new("Back").size(100, 26));
    let next = engine.add_child_widget(buttons, Button::new("Next").size(100, 26));

    for (container, layout) in [
        (
            stack,
            Box::new(Stack::new()) as Box<dyn pushrod::layout::Layout>,
        ),
        (buttons, Box::new(Row::new().spacing(8))),
        (
            ROOT_WIDGET_ID,
            Box::new(Column::new().spacing(8).margins(Margin::all(20))),
        ),
    ] {
        if let Some(widget) = engine.widgets().get_mut(container) {
            widget.set_layout(layout);
        }
    }

    update_buttons(engine.widgets(), stack, back, next);

    for (button, forward) in [(back, false), (next, true)] {
        engine.on_click(button, move |_state, ui| {
            let step = ui.widgets().current(stack).unwrap_or(0);
            let to = if forward {
                step + 1
            } else {
                step.saturating_sub(1)
            };

            // The button is disabled at the end it cannot pass, so the step is there.
            let _ = ui.widgets().set_current(stack, to);
            update_buttons(ui.widgets(), stack, back, next);
        });
    }

    engine.on_engine_event(move |_state, ui, event| {
        if let EngineEvent::PageChanged { container, index } = event
            && let Some(text) = ui.get_mut::<Text>(status)
        {
            text.set_text(format!(
                "PageChanged {{ container: {container}, index: {index} }}"
            ));
        }
    });

    pushrod_sdl2::run(
        engine,
        WindowSettings::new("pushrod: wizard", size(400, 240)),
        (),
    )?;

    Ok(())
}
