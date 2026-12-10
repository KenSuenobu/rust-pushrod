// BoxedLabel tests.  The widget paints into a RecordingPainter, so no window is needed.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::event::EventMask;
use pushrod::geometry::{Rect, point};
use pushrod::widget::Widget;
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::prelude::BoxedLabel as PreludeBoxedLabel;

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();
    widget.paint(&mut p);
    p.calls
}

#[test]
fn paints_fill_then_text_then_border() {
    let mut label = BoxedLabel::new("Ready").size(80, 20);
    label.set_color(Color::WHITE);
    let calls = painted(&label);

    assert_eq!(calls.first(), Some(&PaintCall::Fill(Color::WHITE)));
    assert!(matches!(calls.get(1), Some(PaintCall::Text(..))));
    assert_eq!(
        calls.last(),
        Some(&PaintCall::Rect(Rect::new(0, 0, 80, 20), Color::BLACK))
    );
}

#[test]
fn text_is_centered_inside_the_border() {
    let label = BoxedLabel::new("Ready").size(80, 20).border_width(3);

    let calls = painted(&label);
    let text = calls.iter().find_map(|c| match c {
        PaintCall::Text(bounds, ..) => Some(*bounds),
        _ => None,
    });

    assert_eq!(text, Some(Rect::new(3, 3, 74, 14)));
}

#[test]
fn zero_border_draws_no_border() {
    let label = BoxedLabel::new("Ready").border_width(0);

    assert!(
        !painted(&label)
            .iter()
            .any(|c| matches!(c, PaintCall::Rect(..)))
    );
}

#[test]
fn is_display_only() {
    let label = BoxedLabel::new("Ready");

    assert_eq!(label.event_mask(), EventMask::NONE);
}

#[test]
fn setters_update_and_invalidate() {
    let mut label = BoxedLabel::new("a").at(5, 6).border_color(Color::BLUE);

    assert_eq!(label.get_origin(), point(5, 6));
    label.set_invalidated(false);
    label.set_text("b");
    assert_eq!(label.get_text(), "b");
    assert!(label.is_invalidated());

    label.set_invalidated(false);
    label.set_border_color(Color::RED);
    assert!(label.is_invalidated());
    label.set_invalidated(false);
    label.set_font_color(Color::RED);
    assert!(label.is_invalidated());
}

#[test]
fn tiny_widgets_do_not_underflow() {
    let label = BoxedLabel::new("x").size(1, 1).border_width(4);

    painted(&label);
}

#[test]
fn is_in_the_prelude() {
    let _ = PreludeBoxedLabel::new("ok");
}

/// The rectangles filled with `color`, in painting order.
fn filled(calls: &[PaintCall], color: Color) -> Vec<Rect> {
    calls
        .iter()
        .filter_map(|c| match c {
            PaintCall::FillRect(bounds, used) if *used == color => Some(*bounds),
            _ => None,
        })
        .collect()
}

#[test]
fn a_triangle_is_filled_outlined_and_centered() {
    let mut label = BoxedLabel::new("!").size(32, 32).triangle();
    label.set_color(Color::GREEN);
    let calls = painted(&label);
    let rows = filled(&calls, Color::GREEN);
    let outline = filled(&calls, Color::BLACK);

    // 32 by 29, the 24 by 22 proportions, with one pixel above and two below.
    assert_eq!(rows.len(), 29);
    assert_eq!(rows.first(), Some(&Rect::new(15, 1, 2, 1)));
    assert_eq!(rows.last(), Some(&Rect::new(0, 29, 32, 1)));
    // Both sides get a pixel on every row, and the base is one black run.
    assert_eq!(outline.len(), 28 * 2 + 1);
    assert_eq!(outline.last(), Some(&Rect::new(0, 29, 32, 1)));
    // Nothing paints the whole box, and there is no square border.
    assert!(
        !calls
            .iter()
            .any(|c| matches!(c, PaintCall::Fill(..) | PaintCall::Rect(..)))
    );
    assert!(matches!(calls.last(), Some(PaintCall::Text(..))));
}

#[test]
fn a_wide_triangle_has_an_unbroken_outline() {
    let mut label = BoxedLabel::new("").size(100, 22).triangle();
    label.set_color(Color::GREEN);
    label.set_border_color(Color::RED);
    let outline = filled(&painted(&label), Color::RED);

    // Each left run ends where the run above it began.
    let left: Vec<Rect> = outline[..outline.len() - 1]
        .iter()
        .step_by(2)
        .copied()
        .collect();

    for pair in left.windows(2) {
        assert!(pair[1].x + pair[1].w as i32 >= pair[0].x);
    }
}

#[test]
fn a_triangle_without_a_border_is_only_filled() {
    let mut label = BoxedLabel::new("!").size(32, 32).border_width(0).triangle();
    label.set_color(Color::GREEN);

    assert!(filled(&painted(&label), Color::BLACK).is_empty());
}

#[test]
fn tiny_triangles_do_not_underflow() {
    for side in 0..4 {
        painted(
            &BoxedLabel::new("!")
                .size(side, side)
                .border_width(4)
                .triangle(),
        );
    }
}
