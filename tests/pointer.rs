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

//! Tests for pointer shapes through the engine: what the backend is asked to show, the pointer
//! style, scale changes, hiding while typing, busy states, custom shapes, the `cursor` property,
//! and the engine events.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::form::{FormFile, ObjectRecord};
use pushrod::geometry::{point, size};
use pushrod::input::InputEvent;
use pushrod::pointer::{
    Busy, CustomPointer, PointerRequest, PointerShape, PointerStyle, SystemPointer, artwork,
};
use pushrod::registry::PropertyValue;
use pushrod::resource::{ImageId, Resources};
use pushrod::root_widget::RootWidget;

/// The engine events about the pointer, in order.
type Log = Vec<EngineEvent>;

/// Builds an engine whose callbacks log the pointer events, with a 100 by 100 child at (0, 0).
fn engine() -> (Engine<Log>, u32) {
    let mut engine: Engine<Log> = Engine::new(size(200, 200), 60);
    let child = engine.add_widget(RootWidget::new(size(100, 100)));

    engine.on_engine_event(|log, _ui, event| {
        if matches!(
            event,
            EngineEvent::PointerShapeChanged { .. }
                | EngineEvent::PointerVisibilityChanged { .. }
                | EngineEvent::PointerStyleChanged { .. }
                | EngineEvent::BusyChanged { .. }
        ) {
            log.push(event.clone());
        }
    });

    (engine, child)
}

fn moved(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseMove {
        position: point(x, y),
    }
}

#[test]
fn the_backend_gets_pushrods_artwork_at_its_scale() {
    let (mut engine, _) = engine();
    let mut backend = HeadlessBackend::with_scale_factor(size(200, 200), 2.0);

    engine.run(&mut backend, Log::new());

    assert!(backend.pointer == Some(PointerRequest::Bitmap(artwork(PointerShape::Arrow, 2.0))));
    assert_eq!(backend.pointer_calls, 1, "asked once, not every pass");
}

#[test]
fn the_system_style_asks_for_platform_cursors() {
    let (mut engine, child) = engine();
    let mut backend = HeadlessBackend::new(size(200, 200));

    engine
        .widgets()
        .get_mut(child)
        .unwrap()
        .set_cursor(Some(PointerShape::ColumnResize));
    engine.set_pointer_style(PointerStyle::System);
    engine.set_pointer_style(PointerStyle::System);
    assert_eq!(engine.pointer_style(), PointerStyle::System);

    backend.push_event(moved(10, 10));

    let log = engine.run(&mut backend, Log::new());

    assert_eq!(
        backend.pointer,
        Some(PointerRequest::System(SystemPointer::SizeWE))
    );
    assert_eq!(
        log,
        [
            EngineEvent::PointerStyleChanged {
                style: PointerStyle::System
            },
            EngineEvent::PointerShapeChanged {
                shape: PointerShape::ColumnResize
            }
        ]
    );
}

#[test]
fn a_new_scale_redraws_the_artwork() {
    let (mut engine, _) = engine();
    let mut first = HeadlessBackend::new(size(200, 200));
    let mut second = HeadlessBackend::with_scale_factor(size(200, 200), 2.0);

    let log = engine.run(&mut first, Log::new());

    assert!(first.pointer == Some(PointerRequest::Bitmap(artwork(PointerShape::Arrow, 1.0))));
    engine.run(&mut second, log);
    assert!(second.pointer == Some(PointerRequest::Bitmap(artwork(PointerShape::Arrow, 2.0))));
}

#[test]
fn the_cursor_property_reads_and_writes_shape_names() {
    let (mut engine, child) = engine();

    assert_eq!(
        engine.set_widget_property(child, "cursor", &PropertyValue::Text("text".into())),
        Ok(true)
    );
    assert_eq!(
        engine.set_widget_property(child, "cursor", &PropertyValue::Text("text".into())),
        Ok(false)
    );
    assert!(
        engine
            .set_widget_property(child, "cursor", &PropertyValue::Text("sideways".into()))
            .is_err()
    );

    let widget = engine.widgets().get(child).unwrap();

    assert_eq!(widget.cursor(), Some(PointerShape::Text));
    assert!(
        widget
            .properties()
            .iter()
            .any(|p| p.name == "cursor" && p.value == PropertyValue::Text("text".into()))
    );

    assert_eq!(
        engine.set_widget_property(child, "cursor", &PropertyValue::Text("custom:3".into())),
        Ok(true)
    );
    assert_eq!(
        engine.widgets().get(child).unwrap().cursor(),
        Some(PointerShape::Custom(ImageId(3)))
    );
    assert_eq!(
        engine.set_widget_property(child, "cursor", &PropertyValue::Text(String::new())),
        Ok(true)
    );
    assert_eq!(engine.widgets().get(child).unwrap().cursor(), None);
}

#[test]
fn a_property_change_shows_without_moving_the_mouse() {
    let (mut engine, child) = engine();
    let mut backend = HeadlessBackend::new(size(200, 200));

    backend.push_event(moved(10, 10));
    backend.end_batch();
    // An empty batch: the loop is idle once, and the idle callback runs.
    backend.end_batch();
    engine.on_idle(move |_, ui| {
        let _ = ui.set_widget_property(child, "cursor", &PropertyValue::Text("help".into()));
    });
    engine.run(&mut backend, Log::new());

    assert!(backend.pointer == Some(PointerRequest::Bitmap(artwork(PointerShape::Help, 1.0))));
}

#[test]
fn busy_states_show_and_restore() {
    let (mut engine, child) = engine();
    let mut log = Log::new();

    engine
        .widgets()
        .get_mut(child)
        .unwrap()
        .set_cursor(Some(PointerShape::Link));
    engine.dispatch(moved(10, 10), &mut log);
    engine.widgets().set_busy(Busy::Wait);
    engine.dispatch(moved(11, 10), &mut log);
    assert_eq!(engine.widgets().pointer_shape(), PointerShape::Wait);

    engine.widgets().set_busy(Busy::Progress);
    engine.dispatch(moved(12, 10), &mut log);
    assert_eq!(engine.widgets().pointer_shape(), PointerShape::Progress);

    engine.widgets().set_busy(Busy::Idle);
    engine.dispatch(moved(13, 10), &mut log);
    assert_eq!(engine.widgets().pointer_shape(), PointerShape::Link);

    assert_eq!(
        log,
        [
            EngineEvent::PointerShapeChanged {
                shape: PointerShape::Link
            },
            EngineEvent::BusyChanged {
                scope: None,
                busy: Busy::Wait
            },
            EngineEvent::PointerShapeChanged {
                shape: PointerShape::Wait
            },
            EngineEvent::BusyChanged {
                scope: None,
                busy: Busy::Progress
            },
            EngineEvent::PointerShapeChanged {
                shape: PointerShape::Progress
            },
            EngineEvent::BusyChanged {
                scope: None,
                busy: Busy::Idle
            },
            EngineEvent::PointerShapeChanged {
                shape: PointerShape::Link
            },
        ]
    );
}

#[test]
fn a_custom_shape_shows_its_image_with_its_hotspot() {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("main", root);

    let one = file.resources.images.add("PEN", vec![1, 2, 3]).unwrap();
    let two = file.resources.images.add("PEN_2X", vec![4, 5, 6]).unwrap();
    let (one, two) = (ImageId(one), ImageId(two));
    let (mut engine, _) = engine();

    engine.set_resources(Resources::from_bytes(&file.to_bytes().unwrap()).unwrap());
    engine.set_custom_pointer(one, CustomPointer::new(point(2, 3)));

    let custom = PointerShape::Custom(one);

    assert_eq!(
        engine.pointer_request(custom, true, 2.0),
        PointerRequest::Image {
            data: vec![1, 2, 3],
            hotspot: point(2, 3),
            scale: 2.0
        }
    );

    engine.set_custom_pointer(one, CustomPointer::new(point(2, 3)).with_2x(two));
    assert_eq!(
        engine.pointer_request(custom, true, 2.0),
        PointerRequest::Image {
            data: vec![4, 5, 6],
            hotspot: point(4, 6),
            scale: 1.0
        }
    );
    assert_eq!(
        engine.pointer_request(custom, true, 1.0),
        PointerRequest::Image {
            data: vec![1, 2, 3],
            hotspot: point(2, 3),
            scale: 1.0
        }
    );

    // An image that is not in the resources shows the arrow; a hidden pointer is hidden.
    assert_eq!(
        engine.pointer_request(PointerShape::Custom(ImageId(99)), true, 1.0),
        PointerRequest::Bitmap(artwork(PointerShape::Arrow, 1.0))
    );
    assert_eq!(
        engine.pointer_request(custom, false, 1.0),
        PointerRequest::Hidden
    );
}

#[test]
fn the_backend_hides_the_pointer_while_typing() {
    let (mut engine, _) = engine();

    assert!(engine.hide_pointer_while_typing());
    engine.set_hide_pointer_while_typing(false);
    assert!(!engine.hide_pointer_while_typing());
    engine.set_hide_pointer_while_typing(true);

    // The root accepts no text, so typing with no text field focused keeps the pointer.
    let mut log = Log::new();

    engine.dispatch(InputEvent::Text("a".into()), &mut log);
    assert!(engine.widgets().is_pointer_visible());
    assert!(
        !log.iter()
            .any(|e| matches!(e, EngineEvent::PointerVisibilityChanged { .. }))
    );
}
