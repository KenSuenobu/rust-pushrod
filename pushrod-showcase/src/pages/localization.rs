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

//! The Localization page: the same amount, date, week and buttons in three locales, as in the
//! design mockup, and a row that follows the application's locale.
//!
//! Each of the three panels is written with its own `Locale`, so all three show at once; its
//! Amount field accepts numbers typed in that locale's form.  Clicking a panel's button makes its
//! locale the application's (`Ui::set_locale`): `LocaleChanged` is shown under that panel, the
//! row below is written again, and Pushrod's own dialogs (try the alert, or the File Chooser
//! page) appear in that language.  The real number and date formats need the `locale` feature,
//! which the Showcase turns on.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::{FLOATING, ShowcaseUi};
use pushrod::color::Color;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::size;
use pushrod::layout::LayoutParams;
use pushrod::locale::Locale;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::alert::{AlertExt, AlertKind};
use pushrod_widgets::button::Button;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::strings;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::validate::{Validator, Validity};
use pushrod_widgets::text_field::{NumberField, TextField};

/// The three locales of the mockup: tag and heading.
const LOCALES: [(&str, &str); 3] = [
    ("en-US", "English (United States)"),
    ("de-DE", "German (Germany)"),
    ("fr-FR", "French (France)"),
];

/// The amount every panel shows.
const AMOUNT: f64 = 1234.56;

/// The due date every panel shows: year, month, day.
const DUE: (i32, u8, u8) = (2026, 11, 24);

/// The digits after the decimal separator of the amount.
const DECIMALS: usize = 2;

/// A panel's width and height, and the space between two panels.
const PANEL_W: u32 = 190;
const PANEL_H: u32 = 146;
const PANEL_GAP: i32 = 10;

/// Where the panels start, below their headings.
const PANEL_Y: i32 = 34;

/// The panels' fill and frame, and the gray of the headings and weekday initials.
const PANEL_FILL: Color = Color::RGB(236, 236, 236);
const PANEL_FRAME: Color = Color::RGB(190, 190, 190);
const MUTED: Color = Color::RGB(100, 100, 100);

/// The color of the `LocaleChanged` note.
const EVENT_COLOR: Color = Color::RGB(40, 90, 160);

/// The width of a weekday initial's column.
const DAY_W: i32 = 24;

/// Where the row that follows the application's locale starts.
const LIVE_Y: i32 = 220;

/// Accepts decimal numbers written in one locale's form, whatever the application's locale is,
/// so each panel takes what is typed the way its own locale writes it.
#[derive(Debug)]
struct PanelNumber {
    /// The panel's locale.
    locale: Locale,
}

impl Validator for PanelNumber {
    /// Judges the text as a number in the panel's locale.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// `Valid` for a number, `Intermediate` while one is being typed, `Invalid` otherwise.
    fn validate(&self, text: &str) -> Validity {
        match self.locale.normalize_number(text) {
            None => Validity::Invalid,
            Some(plain) if plain.split('.').nth(1).is_some_and(|f| f.len() > DECIMALS) => {
                Validity::Invalid
            }
            Some(_) if self.locale.parse_number(text).is_some() => Validity::Valid,
            Some(_) => Validity::Intermediate,
        }
    }
}

/// Localization: numbers, dates, the week and Pushrod's own text in three locales.
pub struct LocalizationPage;

impl Page for LocalizationPage {
    fn name(&self) -> &'static str {
        "Localization"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "Numbers, dates, the first day of the week, and Pushrod's own text follow the locale."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let width = LOCALES.len() as u32 * (PANEL_W + PANEL_GAP as u32) + 10;
        let root = page_root(ui, size(width, 350));
        let current = ui.locale();

        for (index, (tag, heading)) in LOCALES.iter().enumerate() {
            let x = 10 + index as i32 * (PANEL_W as i32 + PANEL_GAP);
            let locale = Locale::new(tag).unwrap_or_default();

            ui.widgets().add_child(
                root,
                Box::new(
                    Text::new(*heading)
                        .font_color(MUTED)
                        .at(x, 10)
                        .size(PANEL_W, 18),
                ),
            );
            build_panel(ui, root, x, &locale);

            let note = Text::new("LocaleChanged")
                .font_color(EVENT_COLOR)
                .at(x + 12, PANEL_Y + PANEL_H as i32 + 8)
                .size(PANEL_W, 18);
            let note = ui.widgets().add_child(root, Box::new(note));

            if let Some(note) = ui.widgets().get_mut(note) {
                note.set_hidden(locale.tag() != current.tag());
            }
        }

        label(
            ui,
            root,
            10,
            LIVE_Y,
            width - 20,
            "In the application's locale (click a panel's button to switch):",
        );

        let mut amount = NumberField::range(0.0, 1_000_000.0, DECIMALS)
            .with_label("Amount:")
            .at(10, LIVE_Y + 24)
            .size(260, 26);

        amount.set_number(AMOUNT);
        ui.widgets().add_child(root, Box::new(amount));
        ui.widgets().add_child(
            root,
            Box::new(
                Text::new(live_summary(&current))
                    .at(10, LIVE_Y + 58)
                    .size(width - 20, 18),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                Button::new("Show an alert")
                    .at(10, LIVE_Y + 86)
                    .size(140, 24),
            ),
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        match event {
            Event::Clicked { id, .. } => self.clicked(ui, root, *id),
            Event::Engine(EngineEvent::LocaleChanged { .. }) => follow_locale(ui, root),
            _ => {}
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("localization.rs")
    }
}

impl LocalizationPage {
    /// Answers a click: a panel's button makes its locale the application's, and the alert
    /// button opens an alert with Pushrod's own `OK` button.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `id` - The clicked widget.
    fn clicked(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, id: WidgetId) {
        let children = ui.widgets().children_of(root).to_vec();
        let frames: Vec<WidgetId> = children
            .into_iter()
            .filter(|child| ui.get::<Frame>(*child).is_some())
            .collect();

        if let Some(panel) = frames
            .iter()
            .position(|frame| ui.widgets().children_of(*frame).contains(&id))
        {
            if let Err(error) = ui.set_locale(LOCALES[panel].0) {
                log::warn!("cannot switch the locale: {error}");
            }

            return;
        }

        if ui.get::<Button>(id).is_some() {
            let alert = ui.alert(
                AlertKind::Info,
                "Report saved",
                "The button below is Pushrod's own, in the application's language.",
                &[],
                0,
                |_, _, _| {},
            );

            // The alert centers itself; keep the window's row from placing it.
            if let Some(widget) = ui.widgets().get_mut(alert.id()) {
                widget.set_layout_params(LayoutParams {
                    stretch: FLOATING,
                    ..LayoutParams::default()
                });
            }
        }
    }
}

/// Adds one panel of the mockup: the amount, the due date, the week's initials, and the Open
/// and Cancel buttons, all written in the panel's locale.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - The panel's left edge.
/// * `locale` - The panel's locale.
fn build_panel(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32, locale: &Locale) {
    let mut frame = Frame::new()
        .at(x, PANEL_Y)
        .size(PANEL_W, PANEL_H)
        .border_color(PANEL_FRAME)
        .border_width(1);

    frame.set_color(PANEL_FILL);

    let panel = ui.widgets().add_child(root, Box::new(frame));
    let (year, month, day) = DUE;
    let language = locale.language();
    let amount = TextField::new()
        .with_validator(PanelNumber {
            locale: locale.clone(),
        })
        .with_text(&locale.format_number(AMOUNT, DECIMALS))
        .at(72, 8)
        .size(108, 26);
    let due = TextField::new()
        .with_text(&locale.format_date(year, month, day))
        .at(72, 40)
        .size(108, 26);

    for (y, text) in [(12, "Amount:"), (44, "Due:")] {
        ui.widgets()
            .add_child(panel, Box::new(Text::new(text).at(12, y).size(60, 18)));
    }

    ui.widgets().add_child(panel, Box::new(amount));
    ui.widgets().add_child(panel, Box::new(due));

    for (column, weekday) in locale.week().into_iter().enumerate() {
        let initial = Text::new(locale.weekday_initial(weekday))
            .font_color(MUTED)
            .at(16 + column as i32 * DAY_W, 76)
            .size(DAY_W as u32, 18);

        ui.widgets().add_child(panel, Box::new(initial));
    }

    for (column, key) in [strings::OPEN, strings::CANCEL].into_iter().enumerate() {
        let button = Button::new(strings::text_in(language, key))
            .at(12 + column as i32 * 86, 108)
            .size(80, 24);

        ui.widgets().add_child(panel, Box::new(button));
    }
}

/// Writes the date and the first day of the week in a locale, for the live row.
///
/// # Arguments
///
/// * `locale` - The application's locale.
///
/// # Returns
///
/// Such as `de-DE: due 24.11.2026, weeks start on Montag`.
fn live_summary(locale: &Locale) -> String {
    let (year, month, day) = DUE;

    format!(
        "{}: due {}, weeks start on {}",
        locale.tag(),
        locale.format_date(year, month, day),
        locale.weekday_name(locale.first_weekday())
    )
}

/// Moves the `LocaleChanged` note under the panel of the new locale and writes the live row's
/// summary again.  The live Amount field rewrites itself.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
fn follow_locale(ui: &mut ShowcaseUi<'_>, root: WidgetId) {
    let current = ui.locale();
    let children = ui.widgets().children_of(root).to_vec();
    let mut panel = 0;

    for child in children {
        let Some(text) = ui.get_mut::<Text>(child) else {
            continue;
        };

        if text.get_text() == "LocaleChanged" {
            let shown = LOCALES
                .get(panel)
                .is_some_and(|(tag, _)| *tag == current.tag());

            text.set_hidden(!shown);
            panel += 1;
        } else if text.get_text().contains(": due ") {
            text.set_text(live_summary(&current));
        }
    }
}
