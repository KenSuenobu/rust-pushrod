//! The pressed look follows `VisualState::PRESSED` (issue #423): setting only the visual state,
//! with no pointer events, draws a widget pressed.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::widget::{VisualState, Widget};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::radio_button::RadioButton;

/// Paints a widget in a visual state.
///
/// # Arguments
///
/// * `widget` - The widget to paint.
/// * `state` - The visual state to give it.
///
/// # Returns
///
/// The calls its `paint` made.
fn paint_in(widget: &mut dyn Widget, state: VisualState) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    widget.set_state(state);
    widget.paint(&mut painter);

    painter.calls
}

#[test]
fn a_button_with_only_the_pressed_state_is_filled_black() {
    let mut button = Button::new("OK").size(100, 28);
    let mut glyph = GlyphButton::new('+').size(28, 28);

    for widget in [&mut button as &mut dyn Widget, &mut glyph] {
        let normal = paint_in(widget, VisualState::empty());
        let pressed = paint_in(widget, VisualState::PRESSED);

        assert_eq!(pressed[0], PaintCall::Fill(Color::BLACK));
        assert_ne!(normal[0], pressed[0]);
    }
}

#[test]
fn a_check_box_and_a_radio_button_with_only_the_pressed_state_look_pressed() {
    let mut check = CheckBox::new("Remember me").size(140, 24);
    let mut radio = RadioButton::new("Small").size(120, 24);

    for widget in [&mut check as &mut dyn Widget, &mut radio] {
        let normal = paint_in(widget, VisualState::empty());

        assert_ne!(paint_in(widget, VisualState::PRESSED), normal);
        assert_eq!(paint_in(widget, VisualState::empty()), normal);
    }

    check.set_state(VisualState::PRESSED);
    radio.set_state(VisualState::PRESSED);
    assert!(check.is_pressed() && radio.is_pressed());
}

#[test]
fn a_checked_toggle_button_stays_inverted_without_the_pressed_state() {
    let mut button = Button::new("OK").toggle().size(100, 28);

    button.set_checked(true);

    let state = button.state();

    assert!(!state.contains(VisualState::PRESSED));
    assert_eq!(
        paint_in(&mut button, state)[0],
        PaintCall::Fill(Color::BLACK)
    );
}
