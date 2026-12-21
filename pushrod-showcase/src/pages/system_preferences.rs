// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! The System Preferences page: the mockup's form, drawn as the operating system's display
//! preferences ask.  Check boxes pretend the system changed (high contrast, reduced motion,
//! larger text, dark appearance) and choose which preferences the application follows; a
//! sliding square shows reduced motion, and a note shows the last `PreferencesChanged`.

use super::{label, page_root};
use crate::event_log;
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::animation::{DEFAULT_DURATION, Easing};
use pushrod::color::Color;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::size;
use pushrod::preferences::{Preferences, SystemPreferences};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use std::cell::Cell;

/// The form's size and place, as in the mockup.
const FORM_X: i32 = 10;
const FORM_Y: i32 = 34;
const FORM_W: u32 = 270;
const FORM_H: u32 = 150;

/// The left edge of the check boxes: those that pretend the system changed, and below them
/// those that choose what the application follows.
const CONTROLS_X: i32 = 295;

/// The top edge of the check boxes that choose what the application follows.
const FOLLOW_Y: i32 = FORM_Y + 4 * ROW_H + 36;

/// The height of one check box row.
const ROW_H: i32 = 22;

/// The form's fill and frame, the gray of the headings, and the color of the note.
const FORM_FILL: Color = Color::RGB(236, 236, 236);
const FORM_FRAME: Color = Color::RGB(190, 190, 190);
const MUTED: Color = Color::RGB(100, 100, 100);
const NOTE_COLOR: Color = Color::RGB(40, 90, 160);

/// The text size, in percent, the "Larger text" check box pretends the system asks for.
const LARGER_TEXT: u16 = 150;

/// The note before any preference changed.
const NO_CHANGE: &str = "PreferencesChanged: none yet";

/// The label of the button that slides the square.
const SLIDE: &str = "Slide";

/// Where the sliding square starts and ends.
const SQUARE_LEFT: i32 = FORM_X + 80;
const SQUARE_RIGHT: i32 = FORM_X + FORM_W as i32 - 20;

/// The preferences, with the labels of the check boxes that pretend the system asks for them
/// and that follow them.
const PREFERENCES: [(Preferences, &str, &str); 4] = [
    (
        Preferences::HIGH_CONTRAST,
        "High contrast",
        "Its high contrast",
    ),
    (
        Preferences::REDUCED_MOTION,
        "Reduced motion",
        "Its reduced motion",
    ),
    (
        Preferences::TEXT_SCALE,
        "Larger text (150%)",
        "Its text size",
    ),
    (Preferences::DARK, "Dark mode", "Its dark mode"),
];

/// System preferences: one form, and the check boxes that change how it is drawn.
#[derive(Default)]
pub struct SystemPreferencesPage {
    /// The real reading and the followed set when the page opened, restored when it closes.
    saved: Cell<Option<(SystemPreferences, Preferences)>>,
}

impl Page for SystemPreferencesPage {
    fn name(&self) -> &'static str {
        "System Preferences"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "The system's high contrast, reduced motion, text size, and dark mode; each can be ignored."
    }

    fn browser_note(&self) -> Option<&'static str> {
        Some(crate::web::PREFERENCES)
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(
            ui,
            size(
                CONTROLS_X as u32 + 230,
                FOLLOW_Y as u32 + 4 * ROW_H as u32 + 10,
            ),
        );
        let system = ui.system_preferences();
        let followed = ui.followed_preferences();

        self.saved.set(Some((system, followed)));

        heading(ui, root, FORM_X, 10, "Your form, as the system asks");
        form(ui, root);

        ui.widgets().add_child(
            root,
            Box::new(
                Text::new(NO_CHANGE)
                    .font_color(NOTE_COLOR)
                    .at(FORM_X + 10, FORM_Y + FORM_H as i32 + 6)
                    .size(FORM_W, 18),
            ),
        );

        heading(ui, root, CONTROLS_X, 10, "Pretend the system asks for:");
        heading(
            ui,
            root,
            CONTROLS_X,
            FOLLOW_Y - 24,
            "This application follows:",
        );

        for (n, (flag, pretend, follow)) in PREFERENCES.iter().enumerate() {
            let y = FORM_Y + n as i32 * ROW_H;
            let on = match *flag {
                Preferences::HIGH_CONTRAST => system.high_contrast,
                Preferences::REDUCED_MOTION => system.reduced_motion,
                Preferences::TEXT_SCALE => system.text_scale_percent != 100,
                _ => system.dark,
            };

            check_box(ui, root, CONTROLS_X, y, pretend, on);
            check_box(
                ui,
                root,
                CONTROLS_X,
                FOLLOW_Y + n as i32 * ROW_H,
                follow,
                followed.contains(*flag),
            );
        }

        // Reduced motion: the square jumps instead of sliding.
        let slide_y = FORM_Y + FORM_H as i32 + 34;

        ui.widgets().add_child(
            root,
            Box::new(Button::new(SLIDE).at(FORM_X, slide_y).size(70, 26)),
        );

        let mut square = Panel::new().at(SQUARE_LEFT, slide_y + 3).size(20, 20);

        square.set_color(Color::BLACK);
        ui.widgets().add_child(root, Box::new(square));

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        match event {
            Event::Toggled { id, checked } if ui.widgets().children_of(root).contains(id) => {
                let Some(text) = ui.get::<CheckBox>(*id).map(CheckBox::get_text) else {
                    return;
                };

                toggle(ui, &text, *checked);
            }
            Event::Clicked { id, .. }
                if ui.get::<Button>(*id).is_some_and(|b| b.get_text() == SLIDE) =>
            {
                slide(ui, root);
            }
            Event::Engine(EngineEvent::PreferencesChanged { changed, .. }) => {
                let note = find_text(ui, root, "PreferencesChanged");

                if let Some(text) = note.and_then(|note| ui.get_mut::<Text>(note)) {
                    text.set_text(format!(
                        "PreferencesChanged({})",
                        event_log::preference_names(*changed)
                    ));
                }
            }
            _ => {}
        }
    }

    fn leave(&self, ui: &mut ShowcaseUi<'_>, _root: WidgetId) {
        // The other pages are drawn as the real system and the application ask.
        if let Some((system, followed)) = self.saved.take() {
            ui.follow_preferences(followed);
            ui.set_system_preferences(system);
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("system_preferences.rs")
    }
}

/// Builds the mockup's form: "Name:" and a field holding a fictional name, a checked
/// "Subscribe" box, and a default OK button.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
fn form(ui: &mut ShowcaseUi<'_>, root: WidgetId) {
    let mut frame = Frame::new()
        .at(FORM_X, FORM_Y)
        .size(FORM_W, FORM_H)
        .border_color(FORM_FRAME);

    frame.set_color(FORM_FILL);

    let frame = ui.widgets().add_child(root, Box::new(frame));

    ui.widgets()
        .add_child(frame, Box::new(Text::new("Name:").at(20, 22).size(60, 18)));
    ui.widgets().add_child(
        frame,
        Box::new(
            TextField::new()
                .with_text("Jane Doe")
                .at(90, 16)
                .size(160, 28),
        ),
    );
    ui.widgets().add_child(
        frame,
        Box::new(
            CheckBox::new("Subscribe")
                .checked(true)
                .at(20, 62)
                .size(150, 22),
        ),
    );
    ui.widgets().add_child(
        frame,
        Box::new(
            Button::new("OK")
                .default_action()
                .at(150, 100)
                .size(100, 36),
        ),
    );
}

/// Adds a gray heading.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - The heading's left edge.
/// * `y` - The heading's top edge.
/// * `text` - The heading.
fn heading(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32, y: i32, text: &str) {
    let id = label(ui, root, x, y, 230, text);

    if let Some(heading) = ui.get_mut::<Text>(id) {
        heading.set_font_color(MUTED);
    }
}

/// Adds one check box to the right of the form.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - The check box's left edge.
/// * `y` - The check box's top edge.
/// * `text` - Its label.
/// * `checked` - Whether it starts checked.
fn check_box(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32, y: i32, text: &str, checked: bool) {
    ui.widgets().add_child(
        root,
        Box::new(CheckBox::new(text).checked(checked).at(x, y).size(200, 20)),
    );
}

/// Applies a toggled check box: pretends the system changed one preference, or follows or
/// ignores one.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `label` - The check box's label.
/// * `on` - Whether it is checked now.
fn toggle(ui: &mut ShowcaseUi<'_>, label: &str, on: bool) {
    for (flag, pretend, follow) in PREFERENCES {
        if label == pretend {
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
        } else if label == follow {
            let mut followed = ui.followed_preferences();

            followed.set(flag, on);
            ui.follow_preferences(followed);
        }
    }
}

/// Slides the square to the other end of its track: over about 180 ms, or at once with reduced
/// motion.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
fn slide(ui: &mut ShowcaseUi<'_>, root: WidgetId) {
    let children = ui.widgets().children_of(root).to_vec();
    let square = children
        .into_iter()
        .find(|id| ui.get::<Panel>(*id).is_some());

    let Some(square) = square else {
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

/// Finds a text on the page that starts with a prefix.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `prefix` - The start of the text.
///
/// # Returns
///
/// The text's ID, or `None` if no text starts with `prefix`.
fn find_text(ui: &mut ShowcaseUi<'_>, root: WidgetId, prefix: &str) -> Option<WidgetId> {
    let children = ui.widgets().children_of(root).to_vec();

    children.into_iter().find(|child| {
        ui.get::<Text>(*child)
            .is_some_and(|text| text.get_text().starts_with(prefix))
    })
}
