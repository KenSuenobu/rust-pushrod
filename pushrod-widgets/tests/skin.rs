// Skin tests: a theme's skin replaces what widgets paint with nine-slice pictures, per part and
// state, and falls back to classic painting (8.2, #75).  Painting goes to a RecordingPainter, so
// no window is opened and no file is read: the painter is told which pictures exist.

use pushrod::appearance::StateStyle;
use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::geometry::{Rect, Size};
use pushrod::paint::NineSlice;
use pushrod::preferences::SystemPreferences;
use pushrod::widget::{VisualState, Widget};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::{BOX_SIZE, CheckBox};
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::skin::{SkinPart, SkinState};
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::theme::{self, Theme};

/// Every picture the sample skin names; each is 12 by 12 pixels.
const PICTURES: [&str; 8] = [
    "button.png",
    "button-pressed.png",
    "button-checked.png",
    "box.png",
    "field.png",
    "field-focused.png",
    "track.png",
    "fill.png",
];

/// Makes a theme with a picture for every part the current one, and returns it.
fn set_skinned_theme() -> Theme {
    let mut theme = Theme::classic();
    let skin = &mut theme.skin;

    skin.set(
        SkinPart::Button,
        SkinState::Normal,
        NineSlice::new("button.png", 4),
    );
    skin.set(
        SkinPart::Button,
        SkinState::Pressed,
        NineSlice::new("button-pressed.png", 4),
    );
    skin.set(
        SkinPart::Button,
        SkinState::Checked,
        NineSlice::new("button-checked.png", 4),
    );
    skin.set(
        SkinPart::CheckBox,
        SkinState::Normal,
        NineSlice::new("box.png", 3),
    );
    skin.set(
        SkinPart::TextField,
        SkinState::Normal,
        NineSlice::new("field.png", 3),
    );
    skin.set(
        SkinPart::TextField,
        SkinState::Focused,
        NineSlice::new("field-focused.png", 3),
    );
    skin.set(
        SkinPart::ProgressTrack,
        SkinState::Normal,
        NineSlice::new("track.png", 4),
    );
    skin.set(
        SkinPart::ProgressFill,
        SkinState::Normal,
        NineSlice::new("fill.png", 2),
    );
    theme::set_theme(theme.clone());
    theme
}

/// Paints a widget into a recording painter that has every picture of the sample skin.
fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    painted_with(widget, &PICTURES)
}

/// Paints a widget into a recording painter that has only the pictures listed.
fn painted_with(widget: &dyn Widget, pictures: &[&str]) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    for picture in pictures {
        p.images.insert((*picture).to_string(), Size::new(12, 12));
    }

    widget.paint(&mut p);
    p.calls
}

/// The rectangles the parts of one picture were drawn into, in order.
fn parts_of(calls: &[PaintCall], picture: &str) -> Vec<Rect> {
    calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::ImagePart(path, _, bounds) if path == picture => Some(*bounds),
            _ => None,
        })
        .collect()
}

/// The smallest rectangle holding every rectangle given.
fn union(rects: &[Rect]) -> Rect {
    let left = rects.iter().map(|r| r.x).min().unwrap();
    let top = rects.iter().map(|r| r.y).min().unwrap();
    let right = rects.iter().map(|r| r.x + r.w as i32).max().unwrap();
    let bottom = rects.iter().map(|r| r.y + r.h as i32).max().unwrap();

    Rect::new(left, top, (right - left) as u32, (bottom - top) as u32)
}

/// Whether any call drew a picture.
fn draws_a_picture(calls: &[PaintCall]) -> bool {
    calls
        .iter()
        .any(|call| matches!(call, PaintCall::ImagePart(..) | PaintCall::Image(..)))
}

/// The color the text `msg` was drawn in.
fn text_color(calls: &[PaintCall], msg: &str) -> Option<Color> {
    calls.iter().find_map(|call| match call {
        PaintCall::Text(_, text, color) if text == msg => Some(*color),
        _ => None,
    })
}

#[test]
fn the_classic_theme_has_no_skin_and_draws_no_pictures() {
    assert!(Theme::classic().skin.is_empty());

    let button = Button::new("OK").size(80, 24);
    let calls = painted(&button);

    assert!(!draws_a_picture(&calls));
    assert!(calls.contains(&PaintCall::Fill(Color::WHITE)));
}

#[test]
fn a_skinned_button_is_nine_parts_of_its_picture_with_no_fill_or_border() {
    set_skinned_theme();

    let button = Button::new("OK").size(80, 24);
    let calls = painted(&button);
    let parts = parts_of(&calls, "button.png");

    assert_eq!(parts.len(), 9);
    assert_eq!(union(&parts), Rect::new(0, 0, 80, 24));
    // The corners keep the picture's size.
    assert_eq!(parts[0], Rect::new(0, 0, 4, 4));
    assert_eq!(parts[8], Rect::new(76, 20, 4, 4));
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, PaintCall::Fill(_) | PaintCall::Rect(..)))
    );
    // The label is still drawn, on top of the picture.
    assert_eq!(text_color(&calls, "OK"), Some(Color::BLACK));
    assert!(
        calls
            .iter()
            .position(|c| matches!(c, PaintCall::Text(..)))
            .unwrap()
            > calls
                .iter()
                .rposition(|c| matches!(c, PaintCall::ImagePart(..)))
                .unwrap()
    );
}

#[test]
fn a_pressed_button_uses_the_pressed_picture_and_does_not_invert_its_text() {
    set_skinned_theme();

    let mut button = Button::new("OK").size(80, 24);

    button.set_state(VisualState::PRESSED);

    let calls = painted(&button);

    assert_eq!(parts_of(&calls, "button-pressed.png").len(), 9);
    assert!(parts_of(&calls, "button.png").is_empty());
    assert_eq!(text_color(&calls, "OK"), Some(Color::BLACK));
    assert!(!calls.contains(&PaintCall::Fill(Color::BLACK)));
}

#[test]
fn a_checked_toggle_button_uses_the_checked_picture() {
    set_skinned_theme();

    let mut button = Button::new("Bold").size(80, 24).toggle();

    button.set_checked(true);

    assert_eq!(parts_of(&painted(&button), "button-checked.png").len(), 9);
}

#[test]
fn a_state_without_a_picture_uses_the_normal_one() {
    set_skinned_theme();

    let mut button = Button::new("OK").size(80, 24);

    button.set_state(VisualState::FOCUSED);

    assert_eq!(parts_of(&painted(&button), "button.png").len(), 9);
}

#[test]
fn glyph_and_image_buttons_share_the_button_picture() {
    set_skinned_theme();

    let glyph = GlyphButton::new('+').size(24, 24);
    let image = ImageButton::new("icon.png", "Save").size(40, 40);

    assert_eq!(parts_of(&painted(&glyph), "button.png").len(), 9);
    assert_eq!(parts_of(&painted(&image), "button.png").len(), 9);
    assert!(
        !painted(&glyph)
            .iter()
            .any(|call| matches!(call, PaintCall::Fill(_) | PaintCall::Rect(..)))
    );
}

#[test]
fn a_skinned_check_box_draws_its_box_as_a_picture_and_keeps_its_mark() {
    set_skinned_theme();

    let check_box = CheckBox::new("Subscribe").size(150, 20).checked(true);
    let calls = painted(&check_box);
    let parts = parts_of(&calls, "box.png");

    assert_eq!(parts.len(), 9);
    assert_eq!(union(&parts), Rect::new(1, 3, BOX_SIZE, BOX_SIZE));
    assert!(!calls.iter().any(|call| matches!(call, PaintCall::Rect(..))));
    // The check mark is drawn by the widget, in the theme's ink.
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, PaintCall::Line(_, _, c) if *c == Color::BLACK))
    );
    assert_eq!(text_color(&calls, "Subscribe"), Some(Color::BLACK));
}

#[test]
fn a_skinned_text_field_draws_its_edit_box_as_a_picture() {
    set_skinned_theme();

    let mut field = TextField::new().placeholder("Name").size(120, 24);
    let calls = painted(&field);
    let parts = parts_of(&calls, "field.png");

    assert_eq!(parts.len(), 9);
    assert!(text_color(&calls, "Name").is_some());

    // The classic field frames the same rectangle the picture covers.
    theme::set_theme(Theme::classic());

    let classic = TextField::new().placeholder("Name").size(120, 24);
    let edit = union(&parts);

    assert!(painted(&classic).contains(&PaintCall::Rect(edit, Color::BLACK)));
    assert!(!calls.contains(&PaintCall::Rect(edit, Color::BLACK)));

    // With the focus, the field uses its focused picture.
    field.set_state(VisualState::FOCUSED);

    assert_eq!(parts_of(&painted(&field), "field-focused.png").len(), 9);
}

#[test]
fn a_skinned_progress_bar_draws_its_track_and_its_bar_as_pictures() {
    set_skinned_theme();

    let bar = ProgressBar::new(100.0).value(50.0).size(104, 16);
    let calls = painted(&bar);
    let track = parts_of(&calls, "track.png");
    let fill = parts_of(&calls, "fill.png");

    assert_eq!(union(&track), Rect::new(0, 0, 104, 16));
    assert_eq!(fill.len(), 9);
    // The bar covers half of the inside of the track.
    assert_eq!(union(&fill).w, 50);
    // Nothing is filled with a color: the only fills erase what is behind a picture.
    assert!(!calls.iter().any(|call| match call {
        PaintCall::Fill(_) | PaintCall::Rect(..) => true,
        PaintCall::FillRect(_, color) => color.a != 0,
        _ => false,
    }));
}

#[test]
fn a_part_without_a_picture_is_painted_the_classic_way() {
    let mut theme = Theme::classic();

    theme.skin.set(
        SkinPart::Button,
        SkinState::Normal,
        NineSlice::new("button.png", 4),
    );
    theme::set_theme(theme);

    let skinned = CheckBox::new("Subscribe").size(150, 20);

    theme::set_theme(Theme::classic());

    let classic = CheckBox::new("Subscribe").size(150, 20);

    assert_eq!(painted(&skinned), painted(&classic));
}

#[test]
fn a_picture_that_cannot_be_loaded_falls_back_to_classic_painting() {
    set_skinned_theme();

    let skinned = Button::new("OK").size(80, 24);

    theme::set_theme(Theme::classic());

    let classic = Button::new("OK").size(80, 24);

    // The painter has none of the skin's pictures: the same calls as a classic button.
    assert_eq!(painted_with(&skinned, &[]), painted_with(&classic, &[]));
    assert!(painted_with(&skinned, &[]).contains(&PaintCall::Fill(Color::WHITE)));
}

#[test]
fn a_background_set_on_the_widget_wins_over_the_skin() {
    set_skinned_theme();

    let mut button = Button::new("OK").size(80, 24);

    button.set_style(
        VisualState::empty(),
        StateStyle::default().with_background(Color::RGB(200, 30, 30)),
    );

    let calls = painted(&button);

    assert!(!draws_a_picture(&calls));
    assert!(calls.contains(&PaintCall::Fill(Color::RGB(200, 30, 30))));
}

#[test]
fn high_contrast_paints_the_classic_way() {
    set_skinned_theme();

    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(300, 200)));
    cache.set_system_preferences(SystemPreferences::new().with_high_contrast(true));

    let id = cache.add_child(0, Box::new(Button::new("OK").size(80, 24)));
    let calls = painted(cache.get(id).unwrap());

    assert!(!draws_a_picture(&calls));
    assert!(calls.iter().any(|call| matches!(call, PaintCall::Rect(..))));
}

#[test]
fn a_widget_keeps_the_skin_of_the_theme_it_was_built_under() {
    let before = Button::new("Before").size(80, 24);

    set_skinned_theme();

    let during = Button::new("During").size(80, 24);

    theme::set_theme(Theme::classic());

    let after = Button::new("After").size(80, 24);

    assert!(!draws_a_picture(&painted(&before)));
    assert_eq!(parts_of(&painted(&during), "button.png").len(), 9);
    assert!(!draws_a_picture(&painted(&after)));
}
