//! Logs every key press with an event filter, without opening a window.
//!
//! An application-wide filter records each key, whatever has the focus.  A second filter watches
//! one field and swallows Return there, so the field never receives it and no default button
//! fires.
//!
//! Run it with `cargo run --example event_filters`.

use pushrod::engine::Engine;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::paint::Painter;
use pushrod::widget::{Behavior, Widget, WidgetCore};

/// A field that prints the keys it receives.
struct Field {
    core: WidgetCore,
}

impl Widget for Field {
    /// Returns the shared state.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws nothing.
    fn paint(&self, _p: &mut dyn Painter) {}

    /// Prints each key press.
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        if let Event::KeyPressed { key, .. } = event {
            println!("field received {key:?}");
        }

        Propagation::Continue
    }
}

/// Builds the field, installs the filters, and types at it.
fn main() {
    // The application state is the log of every key pressed.
    let mut engine: Engine<Vec<Key>> = Engine::new(size(200, 200), 30);
    let mut core = WidgetCore::new(point(10, 10), size(100, 30));

    core.set_event_mask(EventMask::KEYBOARD);

    let mut field = Field { core };

    field.set_behavior(Behavior::FOCUSABLE);

    let field = engine.add_widget(field);

    engine.widgets().set_focus(field);

    // Filters run in installation order, so the log sees Return before it is swallowed.
    let log = engine.add_event_filter(FilterTarget::Application, |keys, _ui, event| {
        if let Event::KeyPressed { key, .. } = event {
            println!("log: {key:?}");
            keys.push(*key);
        }

        Propagation::Continue
    });

    engine.add_event_filter(FilterTarget::Widget(field), |_keys, _ui, event| {
        if let Event::KeyPressed {
            key: Key::Return, ..
        } = event
        {
            println!("Return swallowed");
            return Propagation::Stop;
        }

        Propagation::Continue
    });

    let mut keys = Vec::new();

    for key in [Key::Char('h'), Key::Char('i'), Key::Return] {
        engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut keys,
        );
    }

    engine.remove_event_filter(log);

    println!("logged {} keys", keys.len());
}
