//! The widgets and states the golden-image tests draw, shared by `pushrod-sdl2` and
//! `pushrod-sdl3`: both must give the same images.

use pushrod::geometry::{Rect, point, size};
use pushrod::widget::{VisualState, Widget};
use pushrod_widgets::prelude::*;

/// Goldens that are allowed to look like an earlier one.
pub const SAME_LOOK: [&str; 2] = [
    // Hover has no look of its own.
    "button-hovered",
    // A checked toggle button inverts, as a pressed button does.
    "button-toggled",
];

/// One widget in one state.
pub struct Case {
    /// The golden's name.
    pub name: &'static str,
    /// The widget, already sized and in its state.
    pub widget: Box<dyn Widget>,
    /// Whether the widget has parts, which only the cache draws.
    pub composite: bool,
    /// A child drawn inside the widget by the cache, for a widget that shows what is behind it.
    pub child: Option<Box<dyn Widget>>,
    /// Whether the child has the focus while Caps Lock is on.
    pub caps_lock: bool,
}

/// Builds a case with a widget in a visual state.
///
/// # Arguments
///
/// * `name` - The golden's name.
/// * `widget` - The widget.
/// * `state` - The visual state flags to add to the widget's own.
///
/// # Returns
///
/// The case.
fn case(name: &'static str, mut widget: impl Widget + 'static, state: VisualState) -> Case {
    widget.set_state(widget.state() | state);

    Case {
        name,
        widget: Box::new(widget),
        composite: false,
        child: None,
        caps_lock: false,
    }
}

/// Builds a case for a widget that shows what is behind it, so the cache draws it on a panel of
/// the mockups' gray.
///
/// # Arguments
///
/// * `name` - The golden's name.
/// * `widget` - The widget.
/// * `state` - The visual state flags to add to the widget's own.
///
/// # Returns
///
/// The case.
fn on_panel(name: &'static str, widget: impl Widget + 'static, state: VisualState) -> Case {
    let child = case(name, widget, state);
    let mut panel = Panel::new().size(child.widget.get_size().w, child.widget.get_size().h);

    panel.set_color(pushrod::color::Color::RGB(236, 236, 236));

    Case {
        composite: true,
        child: Some(child.widget),
        ..case(name, panel, VisualState::empty())
    }
}

/// Builds a case for a default button, whose transparent gap shows what is behind it.
///
/// # Arguments
///
/// * `name` - The golden's name.
/// * `state` - The visual state flags to add to the button's own.
///
/// # Returns
///
/// The case.
fn default_button(name: &'static str, state: VisualState) -> Case {
    // The face is 100 x 28; the ring and gap add 3 px on each side.
    on_panel(
        name,
        Button::new("OK").default_action().size(106, 34),
        state,
    )
}

/// Builds a case for a composite widget at rest.
///
/// # Arguments
///
/// * `name` - The golden's name.
/// * `widget` - The widget, whose parts are drawn too.
///
/// # Returns
///
/// The case.
fn composite(name: &'static str, widget: impl Widget + 'static) -> Case {
    Case {
        composite: true,
        ..case(name, widget, VisualState::empty())
    }
}

/// Every widget in every state that changes how it looks.
///
/// # Returns
///
/// The cases, in the order they are checked.
pub fn cases() -> Vec<Case> {
    let none = VisualState::empty();
    let sample = format!(
        "{}/../pushrod-sdl2/examples/assets/sample.png",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut field = TextField::new().size(160, 26);

    field.set_text("Hello Pushrod");

    let toggled = || {
        let mut button = Button::new("OK").toggle().size(100, 28);

        button.set_checked(true);

        button
    };
    let mut list = ListView::new(VecModel::new(["Apples", "Bananas", "Cherries"])).size(140, 90);

    list.select(1);

    let mut table = TableView::new(VecTable::new([
        ["Apples", "12"],
        ["Bananas", "7"],
        ["Cherries", "30"],
    ]))
    .column(TableColumn::new("Fruit", 110))
    .column(TableColumn::new("Count", 60))
    .size(200, 110);

    table.select(1);

    let mut password = TextField::new().password().size(160, 26);

    password.set_text("sample");

    vec![
        case("button-normal", Button::new("OK").size(100, 28), none),
        case(
            "button-hovered",
            Button::new("OK").size(100, 28),
            VisualState::HOVERED,
        ),
        case(
            "button-pressed",
            Button::new("OK").size(100, 28),
            VisualState::PRESSED,
        ),
        case(
            "button-focused",
            Button::new("OK").size(100, 28),
            VisualState::FOCUSED,
        ),
        case(
            "button-disabled",
            Button::new("OK").size(100, 28),
            VisualState::DISABLED,
        ),
        default_button("button-default", none),
        default_button("button-default-focused", VisualState::FOCUSED),
        case("button-toggled", toggled(), none),
        case("button-toggled-focused", toggled(), VisualState::FOCUSED),
        case(
            "check-box-unchecked",
            CheckBox::new("Remember me").size(140, 24),
            none,
        ),
        case(
            "check-box-checked",
            CheckBox::new("Remember me").checked(true).size(140, 24),
            VisualState::CHECKED,
        ),
        case(
            "check-box-indeterminate",
            CheckBox::new("Remember me").indeterminate().size(140, 24),
            none,
        ),
        case(
            "check-box-focused",
            CheckBox::new("Remember me").size(140, 24),
            VisualState::FOCUSED,
        ),
        case(
            "check-box-disabled",
            CheckBox::new("Remember me").size(140, 24),
            VisualState::DISABLED,
        ),
        case(
            "radio-button-off",
            RadioButton::new("Small").size(120, 24),
            none,
        ),
        case(
            "radio-button-on",
            RadioButton::new("Small").checked(true).size(120, 24),
            VisualState::CHECKED,
        ),
        case(
            "radio-button-focused",
            RadioButton::new("Small").size(120, 24),
            VisualState::FOCUSED,
        ),
        case(
            "radio-button-disabled",
            RadioButton::new("Small").size(120, 24),
            VisualState::DISABLED,
        ),
        case(
            "slider-horizontal",
            Slider::new(0.0, 100.0).value(40.0).size(160, 28),
            none,
        ),
        case(
            "slider-horizontal-ticks",
            Slider::new(0.0, 100.0)
                .value(40.0)
                .ticks(25.0)
                .show_value(true)
                .size(160, 40),
            none,
        ),
        case(
            "slider-vertical",
            Slider::new(0.0, 100.0).value(70.0).vertical().size(28, 120),
            none,
        ),
        case(
            "slider-disabled",
            Slider::new(0.0, 100.0).value(40.0).size(160, 28),
            VisualState::DISABLED,
        ),
        case(
            "progress-empty",
            ProgressBar::new(100.0).value(0.0).size(160, 18),
            none,
        ),
        case(
            "progress-half",
            ProgressBar::new(100.0).value(50.0).size(160, 18),
            none,
        ),
        case(
            "progress-full",
            ProgressBar::new(100.0).value(100.0).size(160, 18),
            none,
        ),
        case(
            "progress-indeterminate",
            ProgressBar::indeterminate().size(160, 18),
            none,
        ),
        composite("scroll-bar-vertical", ScrollBar::vertical().size(16, 120)),
        composite(
            "scroll-bar-horizontal",
            ScrollBar::horizontal().size(160, 16),
        ),
        case("separator-horizontal", Separator::horizontal(140), none),
        case(
            "separator-etched",
            Separator::horizontal(140).etched(),
            none,
        ),
        case("separator-vertical", Separator::vertical(80), none),
        case("frame", Frame::new().size(120, 60), none),
        case("panel", Panel::new().size(120, 60), none),
        case("group-box", GroupBox::new("Options").size(160, 80), none),
        case(
            "boxed-label",
            BoxedLabel::new("Total: 42").size(120, 28),
            none,
        ),
        case("text", Text::new("Hello Pushrod").size(140, 24), none),
        case("glyph-button", GlyphButton::new('+').size(28, 28), none),
        case(
            "glyph-button-pressed",
            GlyphButton::new('+').size(28, 28),
            VisualState::PRESSED,
        ),
        on_panel("text-field", field, none),
        on_panel(
            "text-field-empty",
            TextField::new().placeholder("Name").size(160, 26),
            none,
        ),
        on_panel(
            "text-field-focused",
            TextField::new().placeholder("Name").size(160, 26),
            VisualState::FOCUSED,
        ),
        on_panel(
            "text-field-disabled",
            TextField::new().placeholder("Name").size(160, 26),
            VisualState::DISABLED,
        ),
        Case {
            caps_lock: true,
            ..on_panel("text-field-password-caps-lock", password, none)
        },
        composite("list-view", list),
        composite("table-view", table),
        composite(
            "tab-view",
            TabView::new()
                .with_page("General")
                .with_page("Colors")
                .with_page("Fonts")
                .size(220, 100),
        ),
        case("image", ImageWidget::new(sample).size(96, 64), none),
        case(
            "custom-paint",
            CustomPaint::new(point(0, 0), size(80, 40), |p, s, _| {
                p.fill_rect(
                    Rect::new(0, 0, s.w, s.h),
                    pushrod::color::Color::RGB(30, 120, 200),
                );
            }),
            none,
        ),
    ]
}
