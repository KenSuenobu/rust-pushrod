// ImageButton tests.  Painting goes to a RecordingPainter and input is dispatched through an
// Engine, so no window is opened.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, Widget};
use pushrod_widgets::image_button::{GAP, ImageButton, ImageButtonParts, ImagePosition, layout};
use pushrod_widgets::image_widget::ImageWidget;
use pushrod_widgets::prelude::ImageButton as PreludeImageButton;
use pushrod_widgets::text::Text;

/// Paints the widget with every named picture registered as a 16 by 16 image.
fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    for name in ["icon.png", "down.png", "hover.png", "off.png"] {
        p.images.insert(name.to_string(), size(16, 16));
    }

    widget.paint(&mut p);
    p.calls
}

fn inverted_at(calls: &[PaintCall]) -> Option<String> {
    calls.iter().find_map(|c| match c {
        PaintCall::ImageInverted(path, _) => Some(path.clone()),
        _ => None,
    })
}

fn image_at(calls: &[PaintCall]) -> Option<(String, Rect)> {
    calls.iter().find_map(|c| match c {
        PaintCall::Image(path, bounds) => Some((path.clone(), *bounds)),
        _ => None,
    })
}

fn text_at(calls: &[PaintCall]) -> Option<Rect> {
    calls.iter().find_map(|c| match c {
        PaintCall::Text(bounds, ..) => Some(*bounds),
        _ => None,
    })
}

fn down(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseDown {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

fn up(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseUp {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

fn motion(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseMove {
        position: point(x, y),
    }
}

/// An engine with one 40x40 button at (10, 10) that counts clicks and toggles in the state.
fn engine_with(button: ImageButton) -> (Engine<(u32, u32)>, u32) {
    let mut engine: Engine<(u32, u32)> = Engine::new(size(200, 100), 60);
    let id = engine.add_widget(button);

    engine.on_click(id, |state, _ui| state.0 += 1);
    engine.on_toggle(id, |state, _ui, _checked| state.1 += 1);

    (engine, id)
}

fn plain() -> ImageButton {
    ImageButton::new("icon.png", "Save").at(10, 10).size(40, 40)
}

#[test]
fn layout_image_only_centers_the_picture() {
    let (image, label) = layout(
        ImagePosition::Only,
        size(40, 40),
        size(16, 16),
        size(30, 10),
    );

    assert_eq!(image, Rect::new(12, 12, 16, 16));
    assert_eq!(label.w, 0);
}

#[test]
fn layout_left_and_right_put_the_picture_beside_the_label() {
    let (image, label) = layout(
        ImagePosition::Left,
        size(100, 24),
        size(16, 16),
        size(30, 10),
    );

    assert!(image.x + 16 + GAP as i32 <= label.x);
    assert_eq!(image.y, 4);

    let (image, label) = layout(
        ImagePosition::Right,
        size(100, 24),
        size(16, 16),
        size(30, 10),
    );

    assert!(label.x + 30 + GAP as i32 <= image.x);
}

#[test]
fn layout_above_and_below_stack_the_picture_and_label() {
    let (image, label) = layout(
        ImagePosition::Above,
        size(60, 60),
        size(16, 16),
        size(30, 10),
    );

    assert_eq!(image.y + 16 + GAP as i32, label.y);

    let (image, label) = layout(
        ImagePosition::Below,
        size(60, 60),
        size(16, 16),
        size(30, 10),
    );

    assert_eq!(label.y + 10 + GAP as i32, image.y);
}

#[test]
fn layout_narrows_a_label_that_does_not_fit() {
    let (_, label) = layout(
        ImagePosition::Left,
        size(50, 24),
        size(16, 16),
        size(80, 10),
    );

    assert!(label.w <= 50 - 8 - 16 - GAP);
}

#[test]
fn layout_with_no_label_centers_the_picture() {
    let (image, label) = layout(ImagePosition::Left, size(40, 40), size(16, 16), size(0, 0));

    assert_eq!(image, Rect::new(12, 12, 16, 16));
    assert_eq!(label.w, 0);
}

#[test]
fn paints_fill_picture_label_then_border() {
    let calls = painted(&plain());

    assert!(matches!(calls.first(), Some(PaintCall::Fill(_))));
    assert_eq!(
        image_at(&calls).map(|(path, _)| path).as_deref(),
        Some("icon.png")
    );
    assert!(text_at(&calls).is_some());
    assert_eq!(
        calls.last(),
        Some(&PaintCall::Rect(Rect::new(0, 0, 40, 40), Color::BLACK))
    );
}

#[test]
fn image_only_does_not_draw_the_label() {
    let calls = painted(&plain().position(ImagePosition::Only));

    assert!(image_at(&calls).is_some());
    assert!(text_at(&calls).is_none());
}

#[test]
fn every_position_draws_both_picture_and_label() {
    for position in [
        ImagePosition::Left,
        ImagePosition::Right,
        ImagePosition::Above,
        ImagePosition::Below,
    ] {
        let calls = painted(&plain().size(100, 60).position(position));

        assert!(image_at(&calls).is_some(), "{position:?}");
        assert!(text_at(&calls).is_some(), "{position:?}");
    }
}

#[test]
fn a_missing_picture_still_draws_the_label() {
    let mut p = RecordingPainter::default();

    ImageButton::new("nope.png", "Save").paint(&mut p);

    assert!(image_at(&p.calls).is_none());
    assert!(text_at(&p.calls).is_some());
}

#[test]
fn pressed_state_inverts_and_uses_the_pressed_picture() {
    let (mut engine, id) = engine_with(plain().pressed_image("down.png"));
    let mut state = (0, 0);

    engine.dispatch(motion(20, 20), &mut state);
    engine.dispatch(down(20, 20), &mut state);

    let button = engine.widgets().get_as::<ImageButton>(id).unwrap();
    let calls = painted(button);

    assert!(button.is_selected());
    assert_eq!(calls.first(), Some(&PaintCall::Fill(Color::BLACK)));
    assert_eq!(
        image_at(&calls).map(|(path, _)| path).as_deref(),
        Some("down.png")
    );

    engine.dispatch(up(20, 20), &mut state);
    assert!(
        !engine
            .widgets()
            .get_as::<ImageButton>(id)
            .unwrap()
            .is_selected()
    );
}

#[test]
fn without_a_pressed_picture_the_normal_one_is_drawn_inverted() {
    let (mut engine, id) = engine_with(plain());
    let mut state = (0, 0);

    engine.dispatch(motion(20, 20), &mut state);

    let calls = painted(engine.widgets().get_as::<ImageButton>(id).unwrap());

    assert_eq!(inverted_at(&calls), None);

    engine.dispatch(down(20, 20), &mut state);

    let calls = painted(engine.widgets().get_as::<ImageButton>(id).unwrap());

    assert_eq!(inverted_at(&calls).as_deref(), Some("icon.png"));
    assert!(image_at(&calls).is_none());

    engine.dispatch(up(20, 20), &mut state);

    let calls = painted(engine.widgets().get_as::<ImageButton>(id).unwrap());

    assert_eq!(inverted_at(&calls), None);
}

#[test]
fn a_checked_toggle_draws_its_picture_inverted() {
    let mut button = plain().toggle();

    button.set_checked(true);

    assert_eq!(inverted_at(&painted(&button)).as_deref(), Some("icon.png"));
}

#[test]
fn hovered_and_disabled_pictures_replace_the_normal_one() {
    let (mut engine, id) =
        engine_with(plain().hovered_image("hover.png").disabled_image("off.png"));
    let mut state = (0, 0);

    engine.dispatch(motion(20, 20), &mut state);

    let calls = painted(engine.widgets().get_as::<ImageButton>(id).unwrap());

    assert_eq!(
        image_at(&calls).map(|(path, _)| path).as_deref(),
        Some("hover.png")
    );

    engine.widgets().get_mut(id).unwrap().set_enabled(false);

    let calls = painted(engine.widgets().get_as::<ImageButton>(id).unwrap());

    assert_eq!(
        image_at(&calls).map(|(path, _)| path).as_deref(),
        Some("off.png")
    );
}

#[test]
fn clicks_on_release_only() {
    let (mut engine, _) = engine_with(plain());
    let mut state = (0, 0);

    engine.dispatch(motion(20, 20), &mut state);
    engine.dispatch(down(20, 20), &mut state);
    assert_eq!(state.0, 0);
    engine.dispatch(up(20, 20), &mut state);
    assert_eq!(state.0, 1);
}

#[test]
fn releasing_outside_does_not_click() {
    let (mut engine, _) = engine_with(plain());
    let mut state = (0, 0);

    engine.dispatch(motion(20, 20), &mut state);
    engine.dispatch(down(20, 20), &mut state);
    engine.dispatch(motion(150, 80), &mut state);
    engine.dispatch(up(150, 80), &mut state);

    assert_eq!(state.0, 0);
}

#[test]
fn activate_on_press_clicks_once_on_press() {
    let (mut engine, _) = engine_with(plain().activate_on_press());
    let mut state = (0, 0);

    engine.dispatch(motion(20, 20), &mut state);
    engine.dispatch(down(20, 20), &mut state);
    assert_eq!(state.0, 1);
    engine.dispatch(up(20, 20), &mut state);
    assert_eq!(state.0, 1);
}

#[test]
fn a_toggle_button_flips_and_emits_toggled() {
    let (mut engine, id) = engine_with(plain().toggle());
    let mut state = (0, 0);

    for expected in [true, false] {
        engine.dispatch(motion(20, 20), &mut state);
        engine.dispatch(down(20, 20), &mut state);
        engine.dispatch(up(20, 20), &mut state);

        assert_eq!(
            engine
                .widgets()
                .get_as::<ImageButton>(id)
                .unwrap()
                .is_checked(),
            expected
        );
    }

    assert_eq!(state, (0, 2));
}

#[test]
fn a_checked_button_is_drawn_inverted() {
    let mut button = plain().toggle();

    button.set_checked(true);

    assert_eq!(
        painted(&button).first(),
        Some(&PaintCall::Fill(Color::BLACK))
    );
}

#[test]
fn behavior_flags_are_set_by_the_builders() {
    let button = plain().default_action().cancel_action().dismisses_dialog();

    assert!(
        button.behavior().contains(
            Behavior::DEFAULT_ACTION | Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG
        )
    );
}

#[test]
fn a_default_button_has_a_two_pixel_ring() {
    let calls = painted(&plain().default_action());

    assert!(calls.contains(&PaintCall::Rect(Rect::new(1, 1, 38, 38), Color::BLACK)));
}

#[test]
fn a_dismissing_button_asks_to_close_the_dialog() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(200, 100))));

    let id = cache.add_child(0, Box::new(plain().dismisses_dialog()));
    let mut events = cache.handle_event(motion(20, 20));

    events.extend(cache.handle_event(down(20, 20)));
    events.extend(cache.handle_event(up(20, 20)));
    events.extend(cache.take_pending_events());

    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Clicked { id: i, .. } if *i == id))
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Engine(EngineEvent::DialogDismissRequested { id: i }) if *i == id
    )));
}

#[test]
fn the_label_marks_a_mnemonic() {
    let mut button = ImageButton::new("icon.png", "_Save");

    assert_eq!(button.mnemonic(), Some('s'));
    button.set_text("Open".to_string());
    assert_eq!(button.mnemonic(), None);
}

#[test]
fn the_accessible_name_drops_the_mnemonic_mark() {
    assert_eq!(
        ImageButton::new("icon.png", "_Save").accessibility().name,
        "Save"
    );
}

#[test]
fn a_picture_only_button_is_named_by_its_tooltip() {
    let mut button = ImageButton::new("icon.png", "").position(ImagePosition::Only);

    button.set_tooltip("Save the file");

    assert_eq!(button.accessibility().name, "Save the file");
}

#[test]
fn parts_are_an_image_and_a_label() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(200, 100))));

    let id = cache.add_child(0, Box::new(ImageButton::new("icon.png", "Save")));
    let parts: ImageButtonParts = cache.get_as::<ImageButton>(id).unwrap().typed_parts();

    assert_eq!(cache.part(id, "image"), Some(parts.image));
    assert_eq!(cache.part(id, "label"), Some(parts.label));
    assert_eq!(
        cache.get_as::<ImageWidget>(parts.image).unwrap().path(),
        "icon.png"
    );
    assert_eq!(
        cache.get_as::<Text>(parts.label).unwrap().get_text(),
        "Save"
    );
    assert!(cache.get(parts.image).unwrap().is_hidden());
}

#[test]
fn a_part_changed_through_the_cache_is_adopted_by_the_button() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(200, 100))));

    let id = cache.add_child(0, Box::new(ImageButton::new("icon.png", "Save")));
    let parts = cache.get_as::<ImageButton>(id).unwrap().typed_parts();

    cache
        .get_as_mut::<Text>(parts.label)
        .unwrap()
        .set_text("Open".to_string());
    cache
        .get_as_mut::<ImageWidget>(parts.image)
        .unwrap()
        .set_path("down.png");
    cache.arrange_parts(id).unwrap();

    let button = cache.get_as::<ImageButton>(id).unwrap();

    assert_eq!(button.get_text(), "Open");
    assert_eq!(button.image(), "down.png");
}

#[test]
fn a_button_setter_reaches_the_parts() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(200, 100))));

    let id = cache.add_child(0, Box::new(ImageButton::new("icon.png", "Save")));
    let parts = cache.get_as::<ImageButton>(id).unwrap().typed_parts();

    cache
        .get_as_mut::<ImageButton>(id)
        .unwrap()
        .set_text("Open".to_string());
    cache.arrange_parts(id).unwrap();

    assert_eq!(
        cache.get_as::<Text>(parts.label).unwrap().get_text(),
        "Open"
    );
    assert_eq!(cache.get_as::<ImageButton>(id).unwrap().get_text(), "Open");
}

#[test]
fn the_prelude_exports_the_button() {
    let _ = PreludeImageButton::new("icon.png", "Save");
}
