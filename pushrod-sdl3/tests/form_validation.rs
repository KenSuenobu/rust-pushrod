//! Golden images of form validation (issue #466), one per frame of mockup 6.14:
//!
//! 1. typing an incomplete address shows no error yet;
//! 2. leaving it marks the field, shows the message, and turns OK off;
//! 3. submitting shows the summary and marks every invalid field;
//! 4. with everything fixed, the marks are gone and OK is on.
//!
//! Like `visual.rs`, set `PUSHROD_GOLDEN=1` to compare and `UPDATE_GOLDEN=1` to rewrite.

#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::form::validation::{FormValidation, Validator};
use pushrod::geometry::size;
use pushrod::input::InputEvent;
use pushrod::layout::{Align, FormLayout, Margin};
use pushrod::widget::{Widget, WidgetId};
use pushrod_sdl3::{Sdl3Backend, WindowSettings};
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::validation_summary::ValidationSummary;
use support::golden::{check_golden, load_png};

/// The size of each frame.
const FRAME: (u32, u32) = (340, 260);

/// The form's widgets.
struct Form {
    root: WidgetId,
    name: WidgetId,
    email: WidgetId,
}

/// Builds the mockup's form: a summary, Name and Email rows, and a default OK, laid out by a
/// form layout on a gray panel.
fn build(cache: &mut WidgetCache) -> Form {
    let mut panel = Panel::new().size(FRAME.0, FRAME.1);

    panel.set_color(Color::RGB(236, 236, 236));

    let root = cache.add(Box::new(panel));
    let summary = cache.add_child(root, Box::new(ValidationSummary::new().width(320)));
    let name_label = cache.add_child(root, Box::new(Text::new("Name:").size(50, 26)));
    let name = cache.add_child(root, Box::new(TextField::new().size(230, 26)));
    let email_label = cache.add_child(root, Box::new(Text::new("Email:").size(50, 26)));
    let email = cache.add_child(root, Box::new(TextField::new().size(230, 26)));
    // A form layout's full rows fill the width, so OK sits at the right of a button bar.
    let mut bar = Panel::new().size(320, 32);

    bar.set_color(Color::RGB(236, 236, 236));

    let bar = cache.add_child(root, Box::new(bar));

    cache.add_child(
        bar,
        Box::new(Button::new("OK").default_action().at(224, 0).size(96, 32)),
    );
    let mut layout = FormLayout::new()
        .spacing(6)
        .column_spacing(6)
        .label_align(Align::Start)
        .margins(Margin::all(10));

    layout
        .add_full_row(summary)
        .add_row(name_label, name)
        .add_row(email_label, email)
        .add_full_row(bar);
    cache.get_mut(root).unwrap().set_layout(Box::new(layout));
    cache.set_validation(
        FormValidation::new(root)
            .field(name, vec![Validator::required("Name is required")])
            .field(
                email,
                vec![
                    Validator::pattern(
                        r"[^@\s]+@[^@\s]+\.[^@\s]+",
                        "Enter a whole address, like jo@example.com",
                    )
                    .unwrap()
                    .with_summary("Email is not a whole address"),
                ],
            ),
    );

    Form { root, name, email }
}

/// Focuses a field and types into it.
fn type_into(cache: &mut WidgetCache, id: WidgetId, text: &str) {
    cache.set_focus(id);
    cache.handle_event(InputEvent::Text(text.to_string()));
}

/// Builds the form and acts out one frame of the mockup.
///
/// # Arguments
///
/// * `frame` - The frame, from 1 to 4.
///
/// # Returns
///
/// The widget tree in that state.
fn act(frame: u8) -> WidgetCache {
    let mut cache = WidgetCache::new();
    let form = build(&mut cache);

    type_into(&mut cache, form.email, "jo@");

    match frame {
        1 => {}
        2 => cache.clear_focus(),
        3 => {
            cache.validate_form(form.root).unwrap();
        }
        _ => {
            type_into(&mut cache, form.name, "Jo Example");
            type_into(&mut cache, form.email, "example.com");
            cache.clear_focus();
        }
    }

    cache
}

#[test]
fn the_frames_act_out_the_mockup() {
    let errors = |frame| {
        let cache = act(frame);
        let root = cache.validations()[0].root();

        cache.validation_errors(root).len()
    };

    assert_eq!(errors(1), 0);
    assert_eq!(errors(2), 1);
    assert_eq!(errors(3), 2);
    assert_eq!(errors(4), 0);
}

#[test]
fn each_frame_matches_its_golden_image() {
    // Text antialiasing differs between platforms, so the comparison runs where the goldens
    // were made (the `golden` CI job) and wherever it is asked for, as in `visual.rs`.
    if std::env::var_os("PUSHROD_GOLDEN").is_none() && std::env::var_os("UPDATE_GOLDEN").is_none() {
        eprintln!("skipped: set PUSHROD_GOLDEN=1 to compare form validation with tests/golden");

        return;
    }

    // SAFETY: set before this test starts SDL; no other test in this binary reads them.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        // The software renderer is deterministic, like the one `visual.rs` uses.
        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }
    }

    let dir = std::env::temp_dir().join(format!("pushrod-validation-{}", std::process::id()));
    let mut failures = Vec::new();

    std::fs::create_dir_all(&dir).unwrap();

    for frame in 1..=4 {
        let name = format!("form-validation-{frame}");
        let path = dir.join(format!("{name}.png"));
        let mut cache = act(frame);
        let settings = WindowSettings::new("form validation", size(FRAME.0, FRAME.1));
        let mut backend = Sdl3Backend::new(&settings).unwrap();

        cache.draw_loop(&mut backend);
        backend.save_screenshot(path.to_str().unwrap()).unwrap();

        let pixels = load_png(&path).unwrap();

        failures.extend(check_golden(&name, &pixels));
    }

    let _ = std::fs::remove_dir_all(&dir);

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
