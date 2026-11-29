// IconWidget tests.  The widget paints into a RecordingPainter, so no window is needed.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::{Rect, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, Widget};
use pushrod_widgets::icon_widget::{IconWidget, picture_bounds};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::prelude::IconWidget as PreludeIconWidget;

/// Paints the widget with `disk.png` registered as a 40 by 30 image.
fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();
    p.images.insert("disk.png".to_string(), size(40, 30));
    widget.paint(&mut p);
    p.calls
}

fn caption_color(calls: &[PaintCall]) -> Color {
    calls
        .iter()
        .find_map(|c| match c {
            PaintCall::Text(_, _, color) => Some(*color),
            _ => None,
        })
        .expect("a caption is drawn")
}

fn key(key: Key, repeat: bool) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers: Modifiers::empty(),
        repeat,
    }
}

/// A cache with a 96x80 icon at (10, 10) under a root panel.
fn with_icon() -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(300, 200)));

    let id = cache.add_child(
        0,
        Box::new(IconWidget::new("disk.png", "Disk A").at(10, 10)),
    );

    (cache, id)
}

/// Presses and releases the left button over the icon with the given click count.
fn click(cache: &mut WidgetCache, clicks: u8) -> Vec<Event> {
    let position = pushrod::geometry::point(30, 30);

    cache.handle_event(InputEvent::MouseMove { position });
    cache.handle_event(InputEvent::MouseDown {
        position,
        button: MouseButton::Left,
        clicks,
    });
    cache.handle_event(InputEvent::MouseUp {
        position,
        button: MouseButton::Left,
        clicks,
    })
}

#[test]
fn a_small_picture_keeps_its_size_and_centers() {
    assert_eq!(
        picture_bounds(size(40, 30), size(96, 60)),
        Some(Rect::new(28, 15, 40, 30))
    );
}

#[test]
fn a_large_picture_scales_down_keeping_its_aspect_ratio() {
    // 200x100 into 96x60: width limits, so 96x48, centered vertically.
    assert_eq!(
        picture_bounds(size(200, 100), size(96, 60)),
        Some(Rect::new(0, 6, 96, 48))
    );
    // 100x200 into 96x60: height limits, so 30x60.
    assert_eq!(
        picture_bounds(size(100, 200), size(96, 60)),
        Some(Rect::new(33, 0, 30, 60))
    );
}

#[test]
fn an_empty_picture_or_area_has_no_bounds() {
    assert_eq!(picture_bounds(size(0, 10), size(96, 60)), None);
    assert_eq!(picture_bounds(size(10, 10), size(96, 0)), None);
}

#[test]
fn an_idle_icon_draws_its_picture_and_a_black_caption_without_a_box() {
    let icon = IconWidget::new("disk.png", "Disk A");
    let calls = painted(&icon);

    assert!(
        calls
            .iter()
            .any(|c| matches!(c, PaintCall::Image(path, _) if path == "disk.png"))
    );
    assert_eq!(caption_color(&calls), Color::BLACK);
    assert!(!calls.iter().any(|c| matches!(c, PaintCall::FillRect(..))));
}

#[test]
fn a_selected_icon_inverts_its_caption() {
    let icon = IconWidget::new("disk.png", "Disk A").selected(true);
    let calls = painted(&icon);

    assert_eq!(caption_color(&calls), Color::WHITE);
    assert!(
        calls
            .iter()
            .any(|c| matches!(c, PaintCall::FillRect(_, Color::BLACK)))
    );
}

#[test]
fn the_selection_box_stays_inside_the_widget() {
    let icon = IconWidget::new("disk.png", "A very long caption indeed")
        .size(40, 60)
        .selected(true);

    for call in painted(&icon) {
        if let PaintCall::FillRect(bounds, Color::BLACK) = call {
            assert!(bounds.x >= 0 && bounds.x as u32 + bounds.w <= 40);
        }
    }
}

#[test]
fn a_missing_picture_draws_a_crossed_box() {
    let icon = IconWidget::new("nope.png", "Disk A");
    let mut p = RecordingPainter::default();

    icon.paint(&mut p);

    assert_eq!(
        p.calls
            .iter()
            .filter(|c| matches!(c, PaintCall::Line(..)))
            .count(),
        2
    );
    assert!(p.calls.iter().any(|c| matches!(c, PaintCall::Rect(..))));
}

#[test]
fn a_zero_size_icon_draws_only_the_background() {
    let icon = IconWidget::new("disk.png", "Disk A").size(0, 0);

    assert_eq!(painted(&icon).len(), 1);
}

#[test]
fn set_selected_invalidates_only_on_a_change() {
    let mut icon = IconWidget::new("disk.png", "Disk A");

    icon.set_invalidated(false);
    icon.set_selected(false);
    assert!(!icon.is_invalidated());

    icon.set_selected(true);
    assert!(icon.is_selected());
    assert!(icon.is_invalidated());
}

#[test]
fn setters_update_and_invalidate() {
    let mut icon = IconWidget::new("disk.png", "Disk A");

    icon.set_invalidated(false);
    icon.set_caption("Disk B");
    assert_eq!(icon.caption(), "Disk B");
    assert!(icon.is_invalidated());

    icon.set_invalidated(false);
    icon.set_path("other.png");
    assert_eq!(icon.path(), "other.png");
    assert!(icon.is_invalidated());
}

#[test]
fn a_click_selects_and_emits_clicked_only() {
    let (mut cache, id) = with_icon();
    let events = click(&mut cache, 1);

    assert!(events.iter().any(|e| matches!(
        e,
        Event::Clicked { id: i, button: MouseButton::Left, count: 1 } if *i == id
    )));
    assert!(!events.iter().any(|e| matches!(e, Event::Activated { .. })));
    assert!(
        cache
            .get(id)
            .unwrap()
            .properties()
            .iter()
            .any(|p| p.name == "selected" && p.value == PropertyValue::Bool(true))
    );
}

#[test]
fn a_double_click_emits_clicked_then_activated() {
    let (mut cache, id) = with_icon();
    let events = click(&mut cache, 2);

    assert!(events.iter().any(|e| matches!(
        e,
        Event::Clicked { id: i, count: 2, .. } if *i == id
    )));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Activated { id: i } if *i == id))
    );
}

#[test]
fn return_activates_a_focused_icon_but_not_when_repeating() {
    let (mut cache, id) = with_icon();

    cache.set_focus(id);

    let activations = |events: &[Event]| {
        events
            .iter()
            .filter(|e| matches!(e, Event::Activated { id: i } if *i == id))
            .count()
    };

    assert_eq!(activations(&cache.handle_event(key(Key::Return, false))), 1);
    assert_eq!(
        activations(&cache.handle_event(key(Key::KpEnter, false))),
        1
    );
    assert_eq!(activations(&cache.handle_event(key(Key::Return, true))), 0);
    assert_eq!(
        activations(&cache.handle_event(key(Key::Char('a'), false))),
        0
    );
}

#[test]
fn return_does_nothing_without_focus() {
    let (mut cache, _) = with_icon();

    assert!(
        cache
            .handle_event(key(Key::Return, false))
            .iter()
            .all(|e| !matches!(e, Event::Activated { .. }))
    );
}

#[test]
fn the_icon_is_focusable_and_in_the_prelude() {
    let icon = PreludeIconWidget::new("disk.png", "Disk A");

    assert!(icon.behavior().contains(Behavior::FOCUSABLE));
}

#[test]
fn properties_read_and_write() {
    let mut icon = IconWidget::new("disk.png", "Disk A");

    assert!(
        icon.set_property("text", &PropertyValue::Text("Disk B".into()))
            .unwrap()
    );
    assert!(
        icon.set_property("selected", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        icon.set_property("path", &PropertyValue::Text("b.png".into()))
            .unwrap()
    );
    assert!(
        !icon
            .set_property("selected", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        icon.set_property("selected", &PropertyValue::Text("x".into()))
            .is_err()
    );
    assert_eq!(
        (icon.caption(), icon.path(), icon.is_selected()),
        ("Disk B", "b.png", true)
    );
}

/// Paints the widget with `disk.png` and `disk-open.png` registered as images.
fn painted_with_selected(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();
    p.images.insert("disk.png".to_string(), size(40, 30));
    p.images.insert("disk-open.png".to_string(), size(40, 30));
    widget.paint(&mut p);
    p.calls
}

/// The image paths a paint drew.
fn drawn(calls: &[PaintCall]) -> Vec<String> {
    calls
        .iter()
        .filter_map(|c| match c {
            PaintCall::Image(path, _) => Some(path.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_selected_icon_draws_its_selected_image() {
    let mut icon = IconWidget::new("disk.png", "Disk A").selected_image("disk-open.png");

    assert_eq!(drawn(&painted_with_selected(&icon)), ["disk.png"]);

    icon.set_selected(true);
    assert_eq!(drawn(&painted_with_selected(&icon)), ["disk-open.png"]);
    assert_eq!(icon.selected_image_path(), Some("disk-open.png"));
}

#[test]
fn the_selected_image_is_a_property() {
    let mut icon = IconWidget::new("disk.png", "Disk A");

    assert!(
        icon.set_property(
            "selected_image",
            &PropertyValue::Text("disk-open.png".into())
        )
        .unwrap()
    );
    assert_eq!(icon.selected_image_path(), Some("disk-open.png"));

    icon.set_property("selected_image", &PropertyValue::Text(String::new()))
        .unwrap();
    assert_eq!(icon.selected_image_path(), None);
}

#[test]
fn a_headless_painter_sizes_an_image_held_in_memory() {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&40u32.to_be_bytes());
    bytes.extend_from_slice(&30u32.to_be_bytes());

    let key = pushrod::image_data::register(bytes);
    let icon = IconWidget::new(key.clone(), "Memory");
    let mut p = RecordingPainter::default();

    icon.paint(&mut p);
    assert_eq!(drawn(&p.calls), [key]);
}
