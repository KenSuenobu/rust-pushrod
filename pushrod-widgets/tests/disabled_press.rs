//! A disabled widget does not look or act clickable.

use pushrod::cache::WidgetCache;
use pushrod::geometry::point;
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::{VisualState, Widget};
use pushrod_widgets::prelude::*;

#[test]
fn pressing_a_disabled_widget_does_nothing() {
    let widgets: [Box<dyn Widget>; 3] = [
        Box::new(Button::new("Disabled")),
        Box::new(CheckBox::new("Disabled")),
        Box::new(RadioButton::new("Disabled")),
    ];

    for mut widget in widgets {
        widget.set_enabled(false);

        let mut cache = WidgetCache::new();
        let id = cache.add(widget);
        let position = point(5, 5);
        let mut events = cache.handle_event(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        let state = cache.get(id).unwrap().state();

        assert!(!state.contains(VisualState::PRESSED), "{state:?}");

        // Dragging off and back on while the button is held must not press it either.
        events.extend(cache.handle_event(InputEvent::MouseMove {
            position: point(500, 500),
        }));
        events.extend(cache.handle_event(InputEvent::MouseMove { position }));
        assert!(
            !cache
                .get(id)
                .unwrap()
                .state()
                .contains(VisualState::PRESSED)
        );

        events.extend(cache.handle_event(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        }));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, pushrod::event::Event::Clicked { .. })),
            "{events:?}"
        );
    }
}
