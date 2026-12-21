// Image list icons in widgets (issue #622): buttons, menu items, toolbar actions, and list rows
// take an icon by name, and a monochrome icon is drawn in the widget's text color.  Painting goes
// to a RecordingPainter, so no window is opened.  Sample data is fictional.

use pushrod::action::Action;
use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::image::Image;
use pushrod::resource::icon;
use pushrod::resource::image_list::{ImageList, resolve};
use pushrod::widget::Widget;
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::menu::{MENU_ICON_SIZE, MenuItem};

/// Installs a monochrome 16-pixel list with the icons `w622-save` and `w622-open`, each with a
/// 2x image.
fn install() {
    let mask = |side: u32| {
        Image::new(side, side, vec![255; (side * side * 4) as usize])
            .unwrap()
            .encode_png()
            .unwrap()
    };
    let mut list = ImageList::new("w622", 16, true);

    for name in ["w622-save", "w622-open"] {
        list.push(name, mask(16), Some(mask(32))).unwrap();
    }
    list.install();
}

/// Returns the key of an icon tinted for a color, as a widget should draw it.
fn tinted(name: &str, color: Color, scale: f32) -> String {
    resolve(&icon(name), color, scale).unwrap().key
}

/// Paints a widget at a scale factor and returns the images it drew.
fn images(widget: &dyn Widget, scale: f32) -> Vec<(String, pushrod::geometry::Rect)> {
    let mut p = RecordingPainter::default();

    p.scale = scale;

    widget.paint(&mut p);
    p.calls
        .into_iter()
        .filter_map(|c| match c {
            PaintCall::Image(key, bounds) => Some((key, bounds)),
            PaintCall::ImageInverted(key, _) => panic!("monochrome icon {key} was inverted"),
            _ => None,
        })
        .collect()
}

#[test]
fn a_button_draws_its_icon_in_its_text_color() {
    install();

    let button = ImageButton::new(icon("w622-save"), "Save").size(80, 24);
    let drawn = images(&button, 1.0);

    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].0, tinted("w622-save", Color::BLACK, 1.0));
    assert_eq!((drawn[0].1.w, drawn[0].1.h), (16, 16));

    // A dark theme's light text color, and a 2x display.
    let light = Color::RGB(230, 230, 230);
    let dark = ImageButton::new(icon("w622-save"), "Save")
        .size(80, 24)
        .font_color(light);

    assert_eq!(images(&dark, 2.0)[0].0, tinted("w622-save", light, 2.0));
}

#[test]
fn a_checked_button_draws_its_icon_in_the_inverted_text_color() {
    install();

    let mut button = ImageButton::new(icon("w622-open"), "Open").toggle();

    button.set_checked(true);

    // Pressed and checked buttons are inverted: black text becomes white, and so does the icon.
    assert_eq!(
        images(&button, 1.0)[0].0,
        tinted("w622-open", Color::WHITE, 1.0)
    );
}

#[test]
fn a_disabled_button_keeps_drawing_its_icon_for_the_core_to_wash() {
    install();

    let mut button = ImageButton::new(icon("w622-save"), "Save");

    button.set_enabled(false);
    assert_eq!(
        images(&button, 1.0)[0].0,
        tinted("w622-save", Color::BLACK, 1.0)
    );
}

#[test]
fn a_menu_item_draws_its_icon_in_the_gutter() {
    install();

    let item = MenuItem::new("_Save").icon(icon("w622-save"));
    let drawn = images(&item, 1.0);

    assert_eq!(item.get_icon(), "icon:w622-save");
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].0, tinted("w622-save", Color::BLACK, 1.0));
    assert_eq!(
        (drawn[0].1.w, drawn[0].1.h),
        (MENU_ICON_SIZE, MENU_ICON_SIZE)
    );
    assert!(drawn[0].1.x >= 0 && drawn[0].1.x + (MENU_ICON_SIZE as i32) <= 22);

    // A checked item shows its check mark instead.
    let checked = MenuItem::new("_Save")
        .icon(icon("w622-save"))
        .checkable(true);

    assert!(images(&checked, 1.0).is_empty());
}

#[test]
fn a_menu_item_and_toolbar_action_take_the_actions_icon() {
    install();

    let action = Action::new("_Open").icon(&icon("w622-open"));
    let mut item = MenuItem::from_action(&action);

    assert_eq!(item.get_icon(), "icon:w622-open");

    item.set_icon("");
    assert!(images(&item, 1.0).is_empty());
}

#[test]
fn an_unknown_icon_name_draws_nothing() {
    let button = ImageButton::new(icon("w622-no-such-icon"), "Save");

    assert!(images(&button, 1.0).is_empty());
}
