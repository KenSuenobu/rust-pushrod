//! The `SystemPreferencesPage` form: the system's high contrast, reduced motion, text size, and
//! dark mode, and which of them the application follows.
//!
//! The form holds the sample form, the eight check boxes, the Slide button, and the square.
//! Each check box has a handler; [`enter`] ticks the boxes as the system and the application
//! stand, and [`leave`] puts both back.

use crate::app::AppState;
use crate::event_log;
use crate::generated::ids::system_preferences_page as w;
use pushrod::animation::{DEFAULT_DURATION, Easing};
use pushrod::engine::Ui;
use pushrod::event::{EngineEvent, Event};
use pushrod::form::FormIndex;
use pushrod::preferences::Preferences;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;

/// The text scale the "Larger text" check box asks for, in percent.
const LARGER_TEXT: u16 = 150;

/// The square's left stop and right stop, in the page's coordinates.
const SQUARE_LEFT: i32 = 90;
const SQUARE_RIGHT: i32 = 260;

/// Each preference, its "the system asks for" check box, and its "the application follows"
/// check box.
const PREFERENCES: [(Preferences, FormIndex, FormIndex); 4] = [
    (
        Preferences::HIGH_CONTRAST,
        w::ASK_HIGH_CONTRAST,
        w::FOLLOW_HIGH_CONTRAST,
    ),
    (
        Preferences::REDUCED_MOTION,
        w::ASK_REDUCED_MOTION,
        w::FOLLOW_REDUCED_MOTION,
    ),
    (
        Preferences::TEXT_SCALE,
        w::ASK_LARGER_TEXT,
        w::FOLLOW_TEXT_SIZE,
    ),
    (Preferences::DARK, w::ASK_DARK, w::FOLLOW_DARK),
];

/// Pretends the system asks for a preference, or stops asking.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `flag` - The preference.
/// * `on` - Whether the system asks for it.
fn ask(ui: &mut Ui<AppState>, flag: Preferences, on: bool) {
    let reading = ui.system_preferences();
    let reading = match flag {
        Preferences::HIGH_CONTRAST => reading.with_high_contrast(on),
        Preferences::REDUCED_MOTION => reading.with_reduced_motion(on),
        Preferences::TEXT_SCALE => {
            reading.with_text_scale_percent(if on { LARGER_TEXT } else { 100 })
        }
        _ => reading.with_dark(on),
    };

    ui.set_system_preferences(reading);
}

/// Makes the application follow a preference, or ignore it.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `flag` - The preference.
/// * `on` - Whether the application follows it.
fn follow(ui: &mut Ui<AppState>, flag: Preferences, on: bool) {
    let mut followed = ui.followed_preferences();

    followed.set(flag, on);
    ui.follow_preferences(followed);
}

/// The system "asks for" high contrast, or stops.
pub fn on_ask_high_contrast_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ask(ui, Preferences::HIGH_CONTRAST, checked);
}

/// The system "asks for" reduced motion, or stops.
pub fn on_ask_reduced_motion_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ask(ui, Preferences::REDUCED_MOTION, checked);
}

/// The system "asks for" larger text, or stops.
pub fn on_ask_larger_text_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ask(ui, Preferences::TEXT_SCALE, checked);
}

/// The system "asks for" dark mode, or stops.
pub fn on_ask_dark_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    ask(ui, Preferences::DARK, checked);
}

/// The application follows the system's high contrast, or ignores it.
pub fn on_follow_high_contrast_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    follow(ui, Preferences::HIGH_CONTRAST, checked);
}

/// The application follows the system's reduced motion, or ignores it.
pub fn on_follow_reduced_motion_toggled(
    state: &mut AppState,
    ui: &mut Ui<AppState>,
    checked: bool,
) {
    follow(ui, Preferences::REDUCED_MOTION, checked);
}

/// The application follows the system's text size, or ignores it.
pub fn on_follow_text_size_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    follow(ui, Preferences::TEXT_SCALE, checked);
}

/// The application follows the system's dark mode, or ignores it.
pub fn on_follow_dark_toggled(state: &mut AppState, ui: &mut Ui<AppState>, checked: bool) {
    follow(ui, Preferences::DARK, checked);
}

/// Slide was clicked: the square slides to its other stop.  With reduced motion it jumps.
pub fn on_slide_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    let Some(square) = state.widget(w::SQUARE) else {
        return;
    };
    let x = ui
        .widgets()
        .get(square)
        .map_or(SQUARE_LEFT, |w| w.get_origin().x);
    let to = if x < SQUARE_RIGHT {
        SQUARE_RIGHT
    } else {
        SQUARE_LEFT
    };
    let _ = ui.animate(
        square,
        "x",
        f64::from(to),
        DEFAULT_DURATION,
        Easing::EaseOut,
    );
}

/// Shows the last `PreferencesChanged` under the sample form.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    if let Event::Engine(EngineEvent::PreferencesChanged { changed, .. }) = event
        && let Some(text) = state.widget(w::NOTE).and_then(|id| ui.get_mut::<Text>(id))
    {
        text.set_text(format!(
            "PreferencesChanged({})",
            event_log::preference_names(*changed)
        ));
    }
}

/// The page is showing: remembers what the system reports and what the application follows,
/// and ticks the check boxes to match.
pub fn enter(state: &mut AppState, ui: &mut Ui<AppState>) {
    let system = ui.system_preferences();
    let followed = ui.followed_preferences();

    state.page_data.saved_preferences = Some((system, followed));

    for (flag, asked, follows) in PREFERENCES {
        let on = match flag {
            Preferences::HIGH_CONTRAST => system.high_contrast,
            Preferences::REDUCED_MOTION => system.reduced_motion,
            Preferences::TEXT_SCALE => system.text_scale_percent != 100,
            _ => system.dark,
        };

        for (index, checked) in [(asked, on), (follows, followed.contains(flag))] {
            if let Some(check) = state
                .widget(index)
                .and_then(|id| ui.get_mut::<CheckBox>(id))
                && check.is_checked() != checked
            {
                check.set_checked(checked);
            }
        }
    }
}

/// The page is leaving: the other pages are drawn as the real system and the application ask.
pub fn leave(state: &mut AppState, ui: &mut Ui<AppState>) {
    if let Some((system, followed)) = state.page_data.saved_preferences.take() {
        ui.follow_preferences(followed);
        ui.set_system_preferences(system);
    }
}
