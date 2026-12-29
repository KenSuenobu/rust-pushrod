// Theme tests: widgets built under a theme take their default colors, border width and font from
// it.  Painting goes to a RecordingPainter, so no window is opened.  Each test runs on a thread of
// its own, and the theme is kept per thread, so the tests do not see each other's themes.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::link_label::LinkLabel;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::theme::{self, Theme};
use pushrod_widgets::tooltip::Tooltip;

/// A theme in which every color differs from the classic one.
fn sand() -> Theme {
    let mut sand = Theme::classic();

    sand.background = Color::RGB(250, 240, 220);
    sand.text = Color::RGB(60, 40, 20);
    sand.border = Color::RGB(120, 80, 40);
    sand.placeholder = Color::RGB(170, 150, 120);
    sand.tooltip = Color::RGB(255, 250, 200);
    sand.link = Color::RGB(0, 100, 120);
    sand.border_width = 3;
    sand
}

/// Paints a widget into a recording painter.
fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    widget.paint(&mut p);
    p.calls
}

/// Whether any recorded call drew in a color.
fn draws_in(calls: &[PaintCall], color: Color) -> bool {
    calls.iter().any(|call| match call {
        PaintCall::Fill(c)
        | PaintCall::FillRect(_, c)
        | PaintCall::Rect(_, c)
        | PaintCall::Line(_, _, c)
        | PaintCall::Text(_, _, c) => *c == color,
        _ => false,
    })
}

#[test]
fn the_classic_theme_is_current_until_another_is_set() {
    assert_eq!(*theme::theme(), Theme::classic());

    let button = Button::new("OK").size(80, 24);

    assert_eq!(button.get_color(), Color::WHITE);
    assert!(draws_in(&painted(&button), Color::BLACK));
}

#[test]
fn a_button_takes_its_face_text_and_border_from_the_theme() {
    theme::set_theme(sand());

    let button = Button::new("OK").size(80, 24);
    let calls = painted(&button);

    assert_eq!(button.get_color(), sand().background);
    assert!(draws_in(&calls, sand().background));
    assert!(draws_in(&calls, sand().border));
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, PaintCall::Text(_, t, c) if t == "OK" && *c == sand().text))
    );
    assert!(!draws_in(&calls, Color::BLACK));
}

#[test]
fn a_frame_takes_its_border_width_from_the_theme() {
    theme::set_theme(sand());

    let frame = Frame::new().size(40, 40);
    let outlines = painted(&frame)
        .iter()
        .filter(|call| matches!(call, PaintCall::Rect(_, c) if *c == sand().border))
        .count();

    assert_eq!(outlines, 3);
}

#[test]
fn placeholders_links_and_tooltips_follow_the_theme() {
    theme::set_theme(sand());

    let field = TextField::new().placeholder("Name").size(120, 24);
    let link = LinkLabel::new("Docs").size(80, 20);
    let tooltip = Tooltip::new();

    assert!(painted(&field).iter().any(
        |call| matches!(call, PaintCall::Text(_, t, c) if t == "Name" && *c == sand().placeholder)
    ));
    assert!(draws_in(&painted(&link), sand().link));
    assert_eq!(tooltip.get_color(), sand().tooltip);
}

#[test]
fn widgets_built_before_a_theme_change_keep_their_colors() {
    let before = Button::new("Before").size(80, 24);

    theme::set_theme(sand());

    let after = Button::new("After").size(80, 24);

    assert_eq!(before.get_color(), Color::WHITE);
    assert_eq!(after.get_color(), sand().background);

    theme::set_theme(Theme::classic());

    assert_eq!(Button::new("Again").get_color(), Color::WHITE);
}
