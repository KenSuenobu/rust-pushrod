// High contrast tests: the check box and text field draw the system high-contrast look (8.3,
// #470).  Painting goes to a RecordingPainter, so no window is opened.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::geometry::Rect;
use pushrod::preferences::SystemPreferences;
use pushrod::widget::Widget;
use pushrod_widgets::check_box::{BOX_SIZE, CheckBox};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    widget.paint(&mut p);
    p.calls
}

/// A cache with one widget under a root panel, in high contrast or not.
fn cache_with(widget: Box<dyn Widget>, high_contrast: bool) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(300, 200)));
    cache.set_system_preferences(SystemPreferences::new().with_high_contrast(high_contrast));

    let id = cache.add_child(0, widget);

    (cache, id)
}

/// The box of a 150x20 check box.
fn square() -> Rect {
    Rect::new(1, 3, BOX_SIZE, BOX_SIZE)
}

#[test]
fn a_checked_box_in_high_contrast_has_a_two_pixel_frame_and_a_solid_mark() {
    let check_box = CheckBox::new("Subscribe").size(150, 20).checked(true);
    let (cache, id) = cache_with(Box::new(check_box), true);
    let calls = painted(cache.get(id).unwrap());
    let s = square();

    assert!(calls.contains(&PaintCall::Rect(s, Color::BLACK)));
    assert!(calls.contains(&PaintCall::Rect(
        Rect::new(s.x + 1, s.y + 1, s.w - 2, s.h - 2),
        Color::BLACK
    )));
    assert!(calls.contains(&PaintCall::FillRect(
        Rect::new(s.x + 4, s.y + 4, s.w - 8, s.h - 8),
        Color::BLACK
    )));
    assert!(!calls.iter().any(|c| matches!(c, PaintCall::Line(..))));
}

#[test]
fn a_checked_box_without_high_contrast_keeps_its_check_mark_and_thin_frame() {
    let check_box = CheckBox::new("Subscribe").size(150, 20).checked(true);
    let (cache, id) = cache_with(Box::new(check_box), false);
    let calls = painted(cache.get(id).unwrap());
    let s = square();

    assert!(calls.contains(&PaintCall::Rect(s, Color::BLACK)));
    assert!(!calls.contains(&PaintCall::Rect(
        Rect::new(s.x + 1, s.y + 1, s.w - 2, s.h - 2),
        Color::BLACK
    )));
    assert!(calls.iter().any(|c| matches!(c, PaintCall::Line(..))));
}

#[test]
fn a_text_field_in_high_contrast_has_a_two_pixel_border() {
    let field = TextField::new().size(160, 24);
    let thin = {
        let (cache, id) = cache_with(Box::new(TextField::new().size(160, 24)), false);

        painted(cache.get(id).unwrap())
    };
    let (cache, id) = cache_with(Box::new(field), true);
    let thick = painted(cache.get(id).unwrap());
    let rings = |calls: &[PaintCall]| {
        calls
            .iter()
            .filter(|c| matches!(c, PaintCall::Rect(_, Color::BLACK)))
            .count()
    };

    assert_eq!(rings(&thick), rings(&thin) + 1);
}
