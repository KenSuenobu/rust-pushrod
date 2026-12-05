//! Where each widget's focus outline goes, and what color it is (issue #424).

use pushrod::appearance::StateStyle;
use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::geometry::Rect;
use pushrod::paint;
use pushrod::widget::{VisualState, Widget};
use pushrod_widgets::prelude::*;

/// Gives a widget focus (and any other state) and returns the outline the overlay draws: the
/// rectangle spanned by its four dotted edges and their color.
///
/// # Arguments
///
/// * `widget` - The widget.
/// * `state` - State flags to add besides `FOCUSED`.
///
/// # Returns
///
/// The outline and its color, or `None` if nothing was drawn.
fn outline(widget: &mut dyn Widget, state: VisualState) -> Option<(Rect, Color)> {
    widget.set_state(widget.state() | state | VisualState::FOCUSED);

    let mut p = RecordingPainter::default();

    paint::state_overlay(&mut p, widget);

    let edges: Vec<(Rect, Color)> = p
        .calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::DitherOverlay(r, color) => Some((*r, *color)),
            _ => None,
        })
        .collect();
    let (top, color) = *edges.first()?;
    let (left, _) = edges[2];

    assert_eq!(edges.len(), 4);

    Some((Rect::new(top.x, top.y, top.w, left.h), color))
}

/// A 100 x 28 button.
fn button() -> Button {
    Button::new("OK").size(100, 28)
}

#[test]
fn a_button_outlines_two_pixels_inside_in_black() {
    assert_eq!(
        outline(&mut button(), VisualState::empty()),
        Some((Rect::new(2, 2, 96, 24), Color::BLACK))
    );
}

#[test]
fn a_pressed_or_toggled_button_outlines_in_white() {
    let white = Some((Rect::new(2, 2, 96, 24), Color::WHITE));
    let mut toggled = button().toggle();

    toggled.set_checked(true);

    assert_eq!(outline(&mut button(), VisualState::PRESSED), white);
    assert_eq!(outline(&mut toggled, VisualState::empty()), white);
}

#[test]
fn a_default_button_outlines_inside_its_face() {
    // The face starts 3 px in; the outline is 2 px inside the face.
    assert_eq!(
        outline(&mut button().default_action(), VisualState::empty()),
        Some((Rect::new(5, 5, 90, 18), Color::BLACK))
    );
}

#[test]
fn an_image_button_follows_the_button_rules() {
    let mut plain = ImageButton::new("open.png", "Open").size(100, 28);
    let mut default = ImageButton::new("open.png", "Open")
        .size(100, 28)
        .default_action();

    assert_eq!(
        outline(&mut plain, VisualState::empty()),
        Some((Rect::new(2, 2, 96, 24), Color::BLACK))
    );
    assert_eq!(
        outline(&mut default, VisualState::empty()),
        Some((Rect::new(3, 3, 94, 22), Color::BLACK))
    );
}

#[test]
fn a_checked_button_with_a_styled_background_keeps_a_black_outline() {
    let mut tab = button().toggle();

    // A tab view styles its shown tab white instead of inverting it.
    tab.set_style(
        VisualState::CHECKED,
        StateStyle {
            background: Some(Color::WHITE),
            ..StateStyle::default()
        },
    );
    tab.set_checked(true);

    assert_eq!(
        outline(&mut tab, VisualState::empty()).map(|(_, c)| c),
        Some(Color::BLACK)
    );
}

#[test]
fn widgets_that_do_not_invert_keep_a_black_outline_while_pressed() {
    let state = VisualState::PRESSED | VisualState::CHECKED;
    let widgets: [Box<dyn Widget>; 3] = [
        Box::new(CheckBox::new("A").size(100, 28)),
        Box::new(RadioButton::new("B").size(100, 28)),
        Box::new(Slider::new(0.0, 1.0).size(100, 28)),
    ];

    for mut widget in widgets {
        assert_eq!(
            outline(widget.as_mut(), state).map(|(_, c)| c),
            Some(Color::BLACK)
        );
    }
}

#[test]
fn a_text_field_has_no_dotted_outline() {
    // It draws a solid ring of its own (issue #426).
    assert_eq!(
        outline(&mut TextField::new().size(100, 28), VisualState::empty()),
        None
    );
}

/// Paints a focused widget at 24 px high and returns the outline its overlay then draws.
///
/// # Arguments
///
/// * `widget` - The widget.
///
/// # Returns
///
/// The outline.
fn painted_outline(widget: &mut dyn Widget) -> Option<Rect> {
    widget.paint(&mut RecordingPainter::default());

    outline(widget, VisualState::empty()).map(|(r, _)| r)
}

// The recording painter makes each character 7 px wide at the default 14 pt font.

#[test]
fn check_boxes_and_radio_buttons_outline_their_label() {
    // "Send" is 28 px; the outline starts 3 px before it and ends 3 px after it.
    assert_eq!(
        painted_outline(&mut CheckBox::new("Send").size(150, 24)),
        Some(Rect::new(18, 1, 34, 21))
    );
    assert_eq!(
        painted_outline(&mut RadioButton::new("Send").size(150, 24)),
        Some(Rect::new(19, 1, 34, 21))
    );
}

#[test]
fn a_mnemonic_marker_does_not_widen_the_outline() {
    assert_eq!(
        painted_outline(&mut CheckBox::new("_Send").size(150, 24)),
        Some(Rect::new(18, 1, 34, 21))
    );
}

#[test]
fn a_truncated_label_outlines_only_the_visible_text() {
    // 60 px leaves 39 px (check box) or 38 px (radio button) for text: four characters and the
    // ellipsis, 35 px.
    let long = "A very long label indeed";

    assert_eq!(
        painted_outline(&mut CheckBox::new(long).size(60, 24)),
        Some(Rect::new(18, 1, 41, 21))
    );
    assert_eq!(
        painted_outline(&mut RadioButton::new(long).size(60, 24)),
        Some(Rect::new(19, 1, 41, 21))
    );
}

#[test]
fn without_a_label_the_box_or_circle_is_outlined() {
    assert_eq!(
        painted_outline(&mut CheckBox::new("").size(150, 24)),
        Some(Rect::new(0, 3, 17, 18))
    );
    assert_eq!(
        painted_outline(&mut RadioButton::new("").size(150, 24)),
        Some(Rect::new(0, 2, 18, 19))
    );
}

#[test]
fn the_outline_follows_a_changed_label() {
    let mut check_box = CheckBox::new("Send").size(150, 24);

    painted_outline(&mut check_box);
    check_box.set_text("");

    assert_eq!(
        painted_outline(&mut check_box),
        Some(Rect::new(0, 3, 17, 18))
    );
}
