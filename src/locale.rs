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

//! # Locale
//!
//! A [`Locale`] says how numbers and dates are written for a language and region, and which
//! language Pushrod's own text (button captions, dialog labels, accessibility descriptions) is
//! shown in:
//!
//! * **Numbers:** the decimal and grouping separators: `1,234.56` in `en-US`, `1.234,56` in
//!   `de-DE`, `1 234,56` in `fr-FR`.  [`Locale::format_number`] writes a number,
//!   [`Locale::parse_number`] reads one back.  The value itself never changes, only how it is
//!   written.
//! * **Dates:** the order of day, month and year, the separator, the month and weekday names,
//!   and the first day of the week (Sunday in the United States, Monday in Germany and France).
//! * **Language:** [`Locale::language`] picks the translation of Pushrod's own text.  The
//!   translations live in the widget library; an application replaces any of them with
//!   [`Engine::set_string`](crate::engine::Engine::set_string).
//!
//! The engine detects the user's locale from the operating system when its run loop starts, and
//! [`Engine::set_locale`](crate::engine::Engine::set_locale) overrides it.  Changing the locale
//! repaints every `Widget` and emits
//! [`EngineEvent::LocaleChanged`](crate::event::EngineEvent::LocaleChanged).  A `Widget` reads
//! the locale while painting with [`current`].
//!
//! Formats come from [ICU4X](https://github.com/unicode-org/icu4x) when the `locale` feature is
//! on, for every locale ICU4X knows.  Without the feature, every locale uses English (United
//! States) formats; the language, and so the translations, still follow the locale.
//!
//! ```
//! use pushrod::locale::Locale;
//!
//! let us = Locale::new("en-US").unwrap();
//!
//! assert_eq!(us.format_number(1234.56, 2), "1,234.56");
//! assert_eq!(us.parse_number("1,234.56"), Some(1234.56));
//! assert_eq!(us.format_date(2026, 11, 24), "11/24/2026");
//! assert_eq!(us.language(), "en");
//! ```

use crate::error::{Error, Result};
use crate::window::WindowId;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

/// The tag of the locale used until another is detected or set.
pub const DEFAULT_TAG: &str = "en-US";

/// The prefix of the keys of Pushrod's own strings, such as `pushrod.cancel`.  A string
/// resource with a name starting with it replaces the built-in text (see
/// [`Engine::set_resources`](crate::engine::Engine::set_resources)).
pub const STRING_PREFIX: &str = "pushrod.";

/// A day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weekday {
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
    /// Sunday.
    Sunday,
}

impl Weekday {
    /// Every day of the week, Monday first.
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    /// Returns the day's position in the week, counted from Monday.
    ///
    /// # Returns
    ///
    /// `0` for Monday up to `6` for Sunday.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// The order in which a date's day, month and year are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DateOrder {
    /// Month, day, year: `11/24/2026`.
    MonthDayYear,
    /// Day, month, year: `24.11.2026`.
    DayMonthYear,
    /// Year, month, day: `2026-11-24`.
    YearMonthDay,
}

/// How a locale writes numbers and dates.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Formats {
    /// The decimal separator.
    decimal: char,
    /// The grouping (thousands) separator, if numbers are grouped.
    grouping: Option<char>,
    /// The fewest digits before the decimal separator that are grouped: `4` groups `1,234`, `5`
    /// leaves `1234` alone but groups `12 345`.
    group_from: usize,
    /// The order of day, month and year.
    date_order: DateOrder,
    /// The text between the parts of a date.
    date_separator: String,
    /// Whether a day or month below 10 is written with a leading zero.
    date_padded: bool,
    /// The first day of the week.
    first_weekday: Weekday,
    /// The month names, January first.
    months: Vec<String>,
    /// The weekday names, Monday first.
    weekdays: Vec<String>,
}

impl Formats {
    /// Returns the English (United States) formats, used without the `locale` feature and for a
    /// locale ICU4X has no data for.
    ///
    /// # Returns
    ///
    /// The formats.
    fn english() -> Self {
        let names = |list: &[&str]| list.iter().map(|name| (*name).to_string()).collect();

        Formats {
            decimal: '.',
            grouping: Some(','),
            group_from: 4,
            date_order: DateOrder::MonthDayYear,
            date_separator: "/".to_string(),
            date_padded: false,
            first_weekday: Weekday::Sunday,
            months: names(&[
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ]),
            weekdays: names(&[
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ]),
        }
    }

    /// Returns the formats for a locale.
    ///
    /// # Arguments
    ///
    /// * `tag` - The canonical locale tag, such as `de-DE`.
    ///
    /// # Returns
    ///
    /// The locale's formats from ICU4X, or English (United States) formats when ICU4X has no
    /// data for it.
    #[cfg(feature = "locale")]
    fn for_tag(tag: &str) -> Self {
        icu::formats(tag).unwrap_or_else(Formats::english)
    }

    /// Returns the formats for a locale: always English (United States), since the `locale`
    /// feature is off.
    ///
    /// # Arguments
    ///
    /// * `_tag` - The canonical locale tag; unused.
    ///
    /// # Returns
    ///
    /// The English (United States) formats.
    #[cfg(not(feature = "locale"))]
    fn for_tag(_tag: &str) -> Self {
        Formats::english()
    }
}

/// A language and region, and how it writes numbers and dates.  See the
/// [module documentation](self).
///
/// Cloning is cheap: the formats are shared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locale {
    /// The canonical tag, such as `de-DE`.
    tag: Arc<str>,
    /// The formats, shared between clones.
    formats: Arc<Formats>,
}

impl Default for Locale {
    /// Returns English (United States), the locale used until another is detected or set.
    ///
    /// # Returns
    ///
    /// The `en-US` locale.
    fn default() -> Self {
        Locale {
            tag: Arc::from(DEFAULT_TAG),
            formats: Arc::new(Formats::english()),
        }
    }
}

impl Locale {
    /// Creates a locale from a tag.
    ///
    /// The tag is a language, optionally followed by a script and a region, separated by `-` or
    /// `_`: `de`, `de-DE`, `fr_FR`, `zh-Hant-TW`.  An operating-system form such as
    /// `de_DE.UTF-8` or `fr_FR@euro` is accepted too; the encoding and modifier are dropped.
    /// `C` and `POSIX` mean `en-US`.  The tag is written canonically: a lowercase language, a
    /// titlecase script, an uppercase region.
    ///
    /// # Arguments
    ///
    /// * `tag` - The locale tag.
    ///
    /// # Returns
    ///
    /// The locale.
    ///
    /// # Errors
    ///
    /// [`Error::Locale`] when the tag is empty or its language, script or region is malformed.
    ///
    /// # Examples
    ///
    /// ```
    /// use pushrod::locale::Locale;
    ///
    /// assert_eq!(Locale::new("de_de.UTF-8").unwrap().tag(), "de-DE");
    /// assert!(Locale::new("not a locale").is_err());
    /// ```
    pub fn new(tag: &str) -> Result<Self> {
        let canonical = canonical_tag(tag)?;
        let formats = Formats::for_tag(&canonical);

        Ok(Locale {
            tag: Arc::from(canonical),
            formats: Arc::new(formats),
        })
    }

    /// Returns the canonical tag.
    ///
    /// # Returns
    ///
    /// The tag, such as `de-DE`.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Returns the language, which picks the translation of Pushrod's own text.
    ///
    /// # Returns
    ///
    /// The lowercase language code, such as `de`.
    pub fn language(&self) -> &str {
        self.tag.split('-').next().unwrap_or(&self.tag)
    }

    /// Returns the region, if the tag has one.
    ///
    /// # Returns
    ///
    /// The uppercase region code, such as `DE`, or `None`.
    pub fn region(&self) -> Option<&str> {
        self.tag
            .split('-')
            .skip(1)
            .find(|part| part.len() == 2 || part.chars().all(|c| c.is_ascii_digit()))
    }

    /// Returns whether the locale's language is written right to left, which a
    /// [`LayoutDirection::FromLocale`](crate::layout::LayoutDirection::FromLocale) layout follows.
    ///
    /// Right-to-left languages are Arabic (`ar`), Hebrew (`he`, and the older `iw`), Persian
    /// (`fa`), Urdu (`ur`), Yiddish (`yi`), Pashto (`ps`), Sindhi (`sd`), Uyghur (`ug`), Dhivehi
    /// (`dv`), and Central Kurdish (`ckb`).  A script in the tag decides when there is one:
    /// `Arab` and `Hebr` are right to left, any other script is left to right, so `az-Arab` is
    /// right to left and `sd-Deva` is not.
    ///
    /// # Returns
    ///
    /// `true` for a right-to-left language or script.
    ///
    /// # Examples
    ///
    /// ```
    /// use pushrod::locale::Locale;
    ///
    /// assert!(Locale::new("ar-EG").unwrap().is_rtl());
    /// assert!(Locale::new("he").unwrap().is_rtl());
    /// assert!(!Locale::new("en-US").unwrap().is_rtl());
    /// ```
    pub fn is_rtl(&self) -> bool {
        /// Languages written right to left in their usual script.
        const RTL_LANGUAGES: [&str; 11] = [
            "ar", "he", "iw", "fa", "ur", "yi", "ps", "sd", "ug", "dv", "ckb",
        ];
        /// Scripts written right to left.
        const RTL_SCRIPTS: [&str; 2] = ["Arab", "Hebr"];

        let script = self
            .tag
            .split('-')
            .skip(1)
            .find(|part| part.len() == 4 && part.chars().all(|c| c.is_ascii_alphabetic()));

        match script {
            Some(script) => RTL_SCRIPTS.contains(&script),
            None => RTL_LANGUAGES.contains(&self.language()),
        }
    }

    /// Returns the decimal separator.
    ///
    /// # Returns
    ///
    /// The separator: `.` in `en-US`, `,` in `de-DE`.
    pub fn decimal_separator(&self) -> char {
        self.formats.decimal
    }

    /// Returns the grouping (thousands) separator.
    ///
    /// # Returns
    ///
    /// The separator (`,` in `en-US`, `.` in `de-DE`, a narrow no-break space in `fr-FR`), or
    /// `None` when the locale does not group digits.
    pub fn grouping_separator(&self) -> Option<char> {
        self.formats.grouping
    }

    /// Writes a number with the locale's separators.
    ///
    /// # Arguments
    ///
    /// * `value` - The number.
    /// * `decimals` - How many digits to write after the decimal separator; the value is rounded.
    ///
    /// # Returns
    ///
    /// The text, such as `1.234,56` in `de-DE`.  A value that is not finite is written as Rust
    /// writes it (`NaN`, `inf`).
    pub fn format_number(&self, value: f64, decimals: usize) -> String {
        if !value.is_finite() {
            return value.to_string();
        }

        let plain = format!("{:.*}", decimals, value.abs());
        let (whole, fraction) = plain.split_once('.').unwrap_or((&plain, ""));
        let negative = value < 0.0 && plain.chars().any(|c| c.is_ascii_digit() && c != '0');
        let mut text = String::new();

        if negative {
            text.push('-');
        }

        text.push_str(&self.group(whole));

        if !fraction.is_empty() {
            text.push(self.formats.decimal);
            text.push_str(fraction);
        }

        text
    }

    /// Writes a whole number with the locale's grouping separator.
    ///
    /// # Arguments
    ///
    /// * `value` - The number.
    ///
    /// # Returns
    ///
    /// The text, such as `1.234` in `de-DE`.
    pub fn format_integer(&self, value: i64) -> String {
        let digits = value.unsigned_abs().to_string();
        let grouped = self.group(&digits);

        if value < 0 {
            format!("-{grouped}")
        } else {
            grouped
        }
    }

    /// Inserts the grouping separator into a run of digits.
    ///
    /// # Arguments
    ///
    /// * `digits` - ASCII digits, without a sign.
    ///
    /// # Returns
    ///
    /// The digits, grouped by threes from the right when there are enough of them.
    fn group(&self, digits: &str) -> String {
        let Some(separator) = self.formats.grouping else {
            return digits.to_string();
        };

        if digits.len() < self.formats.group_from {
            return digits.to_string();
        }

        let mut text = String::with_capacity(digits.len() + digits.len() / 3);

        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                text.push(separator);
            }
            text.push(digit);
        }

        text
    }

    /// Returns whether a character is accepted as the grouping separator.  Where the separator
    /// is a kind of space, any space is, so the user can type a plain one.
    ///
    /// # Arguments
    ///
    /// * `c` - The character.
    ///
    /// # Returns
    ///
    /// `true` for the grouping separator.
    fn is_grouping(&self, c: char) -> bool {
        match self.formats.grouping {
            Some(separator) if separator.is_whitespace() => c.is_whitespace(),
            Some(separator) => c == separator,
            None => false,
        }
    }

    /// Rewrites a number typed in the locale's form as plain digits with `.` as the decimal
    /// point, the form Rust parses.  Grouping separators are dropped; a typed number does not
    /// need them.
    ///
    /// # Arguments
    ///
    /// * `text` - The text, such as `1.234,5` in `de-DE`.  Leading and trailing spaces are
    ///   ignored.
    ///
    /// # Returns
    ///
    /// The plain text (`1234.5`), or `None` when the text has anything but an optional leading
    /// `-`, digits, grouping separators before the decimal separator, and one decimal separator.
    /// Partial numbers such as `-`, `12,` and `,5` are kept, so a field can judge them while
    /// they are being typed.
    pub fn normalize_number(&self, text: &str) -> Option<String> {
        let text = text.trim();
        let (negative, body) = match text.strip_prefix(['-', '\u{2212}']) {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let mut plain = String::with_capacity(text.len());
        let mut seen_decimal = false;

        if negative {
            plain.push('-');
        }

        for c in body.chars() {
            if c.is_ascii_digit() {
                plain.push(c);
            } else if c == self.formats.decimal && !seen_decimal {
                seen_decimal = true;
                plain.push('.');
            } else if self.is_grouping(c) && !seen_decimal {
                continue;
            } else {
                return None;
            }
        }

        Some(plain)
    }

    /// Reads a number written in the locale's form.
    ///
    /// # Arguments
    ///
    /// * `text` - The text, such as `1.234,56` in `de-DE`.
    ///
    /// # Returns
    ///
    /// The number, or `None` when the text is not a complete number.
    pub fn parse_number(&self, text: &str) -> Option<f64> {
        let plain = self.normalize_number(text)?;

        if !plain.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }

        plain.parse().ok()
    }

    /// Returns the order in which dates are written.
    ///
    /// # Returns
    ///
    /// The order: [`DateOrder::MonthDayYear`] in `en-US`, [`DateOrder::DayMonthYear`] in
    /// `de-DE`.
    pub fn date_order(&self) -> DateOrder {
        self.formats.date_order
    }

    /// Returns the text between the parts of a date.
    ///
    /// # Returns
    ///
    /// The separator: `/` in `en-US`, `.` in `de-DE`.
    pub fn date_separator(&self) -> &str {
        &self.formats.date_separator
    }

    /// Writes a date in the locale's short numeric form, with the full year.
    ///
    /// # Arguments
    ///
    /// * `year` - The year.
    /// * `month` - The month, `1` to `12`.
    /// * `day` - The day of the month.
    ///
    /// # Returns
    ///
    /// The text: `11/24/2026` in `en-US`, `24.11.2026` in `de-DE`, `24/11/2026` in `fr-FR`.
    pub fn format_date(&self, year: i32, month: u8, day: u8) -> String {
        let part = |value: u8| {
            if self.formats.date_padded {
                format!("{value:02}")
            } else {
                value.to_string()
            }
        };
        let (month, day, year) = (part(month), part(day), year.to_string());
        let parts = match self.formats.date_order {
            DateOrder::MonthDayYear => [month, day, year],
            DateOrder::DayMonthYear => [day, month, year],
            DateOrder::YearMonthDay => [year, month, day],
        };

        parts.join(&self.formats.date_separator)
    }

    /// Reads a date written in the locale's order.  Any run of non-digits separates the parts,
    /// so `24.11.2026`, `24/11/2026` and `24 11 2026` all read in `de-DE`.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The year, month and day, or `None` when the text does not have three numbers or the
    /// date does not exist (`2/30/2026`).
    pub fn parse_date(&self, text: &str) -> Option<(i32, u8, u8)> {
        let numbers: Vec<&str> = text
            .split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .collect();

        let [first, second, third] = numbers.as_slice() else {
            return None;
        };
        let (year, month, day) = match self.formats.date_order {
            DateOrder::MonthDayYear => (third, first, second),
            DateOrder::DayMonthYear => (third, second, first),
            DateOrder::YearMonthDay => (first, second, third),
        };
        let year: i32 = year.parse().ok()?;
        let month: u8 = month.parse().ok()?;
        let day: u8 = day.parse().ok()?;

        (day >= 1 && day <= days_in_month(year, month)?).then_some((year, month, day))
    }

    /// Returns the first day of the week, where a calendar's rows start.
    ///
    /// # Returns
    ///
    /// The day: [`Weekday::Sunday`] in `en-US`, [`Weekday::Monday`] in `de-DE` and `fr-FR`.
    pub fn first_weekday(&self) -> Weekday {
        self.formats.first_weekday
    }

    /// Returns the days of the week in the order a calendar shows them.
    ///
    /// # Returns
    ///
    /// The seven days, starting with [`Locale::first_weekday`].
    pub fn week(&self) -> [Weekday; 7] {
        let first = self.formats.first_weekday.index();

        std::array::from_fn(|offset| Weekday::ALL[(first + offset) % 7])
    }

    /// Returns the name of a month.
    ///
    /// # Arguments
    ///
    /// * `month` - The month, `1` to `12`.
    ///
    /// # Returns
    ///
    /// The name as it stands alone (`November`, `novembre`), or `None` for a month outside
    /// `1` to `12`.
    pub fn month_name(&self, month: u8) -> Option<&str> {
        let index = usize::from(month).checked_sub(1)?;

        self.formats.months.get(index).map(String::as_str)
    }

    /// Returns the name of a day of the week.
    ///
    /// # Arguments
    ///
    /// * `day` - The day.
    ///
    /// # Returns
    ///
    /// The name as it stands alone (`Monday`, `Montag`, `lundi`).
    pub fn weekday_name(&self, day: Weekday) -> &str {
        self.formats
            .weekdays
            .get(day.index())
            .map_or("", String::as_str)
    }

    /// Returns the one-letter abbreviation of a day of the week, for a calendar's header.
    ///
    /// # Arguments
    ///
    /// * `day` - The day.
    ///
    /// # Returns
    ///
    /// The first letter of the day's name, in uppercase (`M` for Monday, `D` for Dienstag).
    pub fn weekday_initial(&self, day: Weekday) -> String {
        self.weekday_name(day)
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default()
    }
}

/// Returns the number of days in a month of the Gregorian calendar.
///
/// # Arguments
///
/// * `year` - The year.
/// * `month` - The month, `1` to `12`.
///
/// # Returns
///
/// The number of days, or `None` for a month outside `1` to `12`.
fn days_in_month(year: i32, month: u8) -> Option<u8> {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;

    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 if leap => Some(29),
        2 => Some(28),
        _ => None,
    }
}

/// Writes a locale tag canonically.
///
/// # Arguments
///
/// * `tag` - The tag, in any accepted form (see [`Locale::new`]).
///
/// # Returns
///
/// The canonical tag: language, then script and region if present.
///
/// # Errors
///
/// [`Error::Locale`] when the tag is empty or malformed.
fn canonical_tag(tag: &str) -> Result<String> {
    let invalid = |message: &str| Error::locale(tag, message);
    let bare = tag
        .trim()
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .trim();

    if bare.is_empty() {
        return Err(invalid("the tag is empty"));
    }

    if bare == "C" || bare == "POSIX" {
        return Ok(DEFAULT_TAG.to_string());
    }

    let mut parts = bare.split(['-', '_']);
    let language = parts.next().unwrap_or_default();

    if !(2..=3).contains(&language.len()) || !language.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(invalid("the language must be two or three letters"));
    }

    let mut canonical = language.to_ascii_lowercase();
    let mut script = false;
    let mut region = false;

    for part in parts {
        let letters = part.chars().all(|c| c.is_ascii_alphabetic());
        let digits = part.chars().all(|c| c.is_ascii_digit());

        if part.len() == 4 && letters && !script && !region {
            script = true;
            canonical.push('-');
            canonical.push_str(&part[..1].to_ascii_uppercase());
            canonical.push_str(&part[1..].to_ascii_lowercase());
        } else if ((part.len() == 2 && letters) || (part.len() == 3 && digits)) && !region {
            region = true;
            canonical.push('-');
            canonical.push_str(&part.to_ascii_uppercase());
        } else {
            return Err(invalid("expected a script or a region after the language"));
        }
    }

    Ok(canonical)
}

/// Reads locale formats from ICU4X's compiled data.
#[cfg(feature = "locale")]
mod icu {
    use super::{DateOrder, Formats, Weekday};
    use icu_calendar::Gregorian;
    use icu_calendar::types::Weekday as IcuWeekday;
    use icu_calendar::week::WeekInformation;
    use icu_datetime::FixedCalendarDateTimeFormatter;
    use icu_datetime::fieldsets::{E, M, YMD};
    use icu_datetime::input::Date;
    use icu_datetime::options::YearStyle;
    use icu_decimal::DecimalFormatter;
    use icu_decimal::input::Decimal;
    use icu_locale_core::Locale as IcuLocale;

    /// Reads the formats of a locale.
    ///
    /// # Arguments
    ///
    /// * `tag` - The canonical tag.
    ///
    /// # Returns
    ///
    /// The formats, or `None` when ICU4X cannot parse the tag or load its data.
    pub(super) fn formats(tag: &str) -> Option<Formats> {
        let locale: IcuLocale = tag.parse().ok()?;
        let (decimal, grouping, group_from) = numbers(&locale)?;
        let (date_order, date_separator, date_padded) = dates(&locale)?;
        let first_weekday = WeekInformation::try_new(locale.clone().into())
            .map(|info| from_icu_weekday(info.first_weekday))
            .unwrap_or(Weekday::Monday);
        let months = month_names(&locale)?;
        let weekdays = weekday_names(&locale)?;

        Some(Formats {
            decimal,
            grouping,
            group_from,
            date_order,
            date_separator,
            date_padded,
            first_weekday,
            months,
            weekdays,
        })
    }

    /// Finds the number separators by formatting sample numbers.
    ///
    /// # Arguments
    ///
    /// * `locale` - The locale.
    ///
    /// # Returns
    ///
    /// The decimal separator, the grouping separator, and the fewest whole digits grouped.
    fn numbers(locale: &IcuLocale) -> Option<(char, Option<char>, usize)> {
        let formatter =
            DecimalFormatter::try_new(locale.clone().into(), Default::default()).ok()?;
        let mut sample = Decimal::from(12_345_675);

        sample.multiply_pow10(-1);

        // 1234567.5: the last separator is the decimal one, the first the grouping one.
        let text = formatter.format(&sample).to_string();
        let separators: Vec<char> = text.chars().filter(|c| !c.is_numeric()).collect();
        let decimal = *separators.last()?;
        let grouping = separators.first().copied().filter(|_| separators.len() > 1);
        let short = formatter.format(&Decimal::from(1234)).to_string();
        let group_from = if short.chars().all(char::is_numeric) {
            5
        } else {
            4
        };

        Some((decimal, grouping, group_from))
    }

    /// Finds the date order and separator by formatting sample dates.
    ///
    /// # Arguments
    ///
    /// * `locale` - The locale.
    ///
    /// # Returns
    ///
    /// The order, the separator, and whether days and months are written with two digits.
    fn dates(locale: &IcuLocale) -> Option<(DateOrder, String, bool)> {
        let formatter = FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(
            locale.clone().into(),
            YMD::short().with_year_style(YearStyle::Full),
        )
        .ok()?;
        let format = |year, month, day| {
            Date::try_new_gregorian(year, month, day)
                .ok()
                .map(|date| formatter.format(&date).to_string())
        };

        // 2026-11-24: every part has different digits, so each can be found.
        let text = format(2026, 11, 24)?;
        let year = text.find("2026")?;
        let month = text.find("11")?;
        let day = text.find("24")?;
        let order = if year < month && month < day {
            DateOrder::YearMonthDay
        } else if day < month {
            DateOrder::DayMonthYear
        } else {
            DateOrder::MonthDayYear
        };
        let first = year.min(month).min(day);
        let first_end = first + if first == year { 4 } else { 2 };
        let separator: String = text[first_end..]
            .chars()
            .take_while(|c| !c.is_ascii_digit())
            .collect();
        let padded = format(2026, 1, 5)?.contains("01");

        Some((order, separator, padded))
    }

    /// Reads the month names.
    ///
    /// # Arguments
    ///
    /// * `locale` - The locale.
    ///
    /// # Returns
    ///
    /// The twelve names, January first.
    fn month_names(locale: &IcuLocale) -> Option<Vec<String>> {
        let formatter = FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(
            locale.clone().into(),
            M::long(),
        )
        .ok()?;

        (1..=12)
            .map(|month| {
                Date::try_new_gregorian(2026, month, 1)
                    .ok()
                    .map(|date| formatter.format(&date).to_string())
            })
            .collect()
    }

    /// Reads the weekday names.
    ///
    /// # Arguments
    ///
    /// * `locale` - The locale.
    ///
    /// # Returns
    ///
    /// The seven names, Monday first.
    fn weekday_names(locale: &IcuLocale) -> Option<Vec<String>> {
        let formatter = FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new(
            locale.clone().into(),
            E::long(),
        )
        .ok()?;

        Some(
            Weekday::ALL
                .iter()
                .map(|&day| formatter.format(&to_icu_weekday(day)).to_string())
                .collect(),
        )
    }

    /// Converts an ICU4X weekday.
    ///
    /// # Arguments
    ///
    /// * `day` - The ICU4X weekday.
    ///
    /// # Returns
    ///
    /// The same day.
    fn from_icu_weekday(day: IcuWeekday) -> Weekday {
        match day {
            IcuWeekday::Monday => Weekday::Monday,
            IcuWeekday::Tuesday => Weekday::Tuesday,
            IcuWeekday::Wednesday => Weekday::Wednesday,
            IcuWeekday::Thursday => Weekday::Thursday,
            IcuWeekday::Friday => Weekday::Friday,
            IcuWeekday::Saturday => Weekday::Saturday,
            IcuWeekday::Sunday => Weekday::Sunday,
        }
    }

    /// Converts a weekday to ICU4X's.
    ///
    /// # Arguments
    ///
    /// * `day` - The weekday.
    ///
    /// # Returns
    ///
    /// The same day.
    fn to_icu_weekday(day: Weekday) -> IcuWeekday {
        match day {
            Weekday::Monday => IcuWeekday::Monday,
            Weekday::Tuesday => IcuWeekday::Tuesday,
            Weekday::Wednesday => IcuWeekday::Wednesday,
            Weekday::Thursday => IcuWeekday::Thursday,
            Weekday::Friday => IcuWeekday::Friday,
            Weekday::Saturday => IcuWeekday::Saturday,
            Weekday::Sunday => IcuWeekday::Sunday,
        }
    }
}

thread_local! {
    /// The locale of the user interface on this thread, as the engine last set it.
    static CURRENT: RefCell<Locale> = RefCell::new(Locale::default());

    /// The application's replacements for Pushrod's own text, by key.
    static STRINGS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());

    /// How many applications with several windows share the locale on this thread now.
    static SHARERS: Cell<usize> = const { Cell::new(0) };

    /// Whether the last such application ended and no engine was created since.
    static LEFT_OVER: Cell<bool> = const { Cell::new(false) };

    /// The changes one window made that the application's other windows have not been told of.
    static CHANGES: RefCell<Vec<(WindowId, SharedChange)>> = const { RefCell::new(Vec::new()) };
}

/// A change to the locale or to Pushrod's own strings, which every window of an application
/// must be told of.
#[derive(Debug, Clone)]
pub(crate) enum SharedChange {
    /// The locale changed.
    Locale {
        /// The locale before the change.
        old: Locale,
        /// The tag of the new locale.
        new: String,
    },
    /// One of Pushrod's own strings was replaced or restored.
    Text {
        /// The string's key.
        key: String,
    },
}

/// Marks this thread's locale and replaced strings as shared by the windows of one application.
/// While it lives, creating an engine leaves them as they are, and changes are noted for the
/// other windows.
#[derive(Debug)]
pub(crate) struct LocaleShare(());

impl LocaleShare {
    /// Starts sharing.  What an earlier application on this thread left behind is put back
    /// first, unless an engine was created since (which did so itself, and may have chosen a
    /// locale already).
    ///
    /// # Returns
    ///
    /// The mark; sharing ends when it is dropped.
    pub(crate) fn new() -> Self {
        if LEFT_OVER.get() {
            reset();
        }

        SHARERS.set(SHARERS.get() + 1);

        Self(())
    }
}

impl Drop for LocaleShare {
    /// Ends sharing.  The locale stays, so the application can still format text on its way out.
    fn drop(&mut self) {
        SHARERS.set(SHARERS.get().saturating_sub(1));

        if SHARERS.get() == 0 {
            LEFT_OVER.set(true);
            CHANGES.with(|changes| changes.borrow_mut().clear());
        }
    }
}

/// Notes a change for the application's other windows; does nothing when no application with
/// several windows runs on this thread.
///
/// # Arguments
///
/// * `by` - The window that made the change, and has already been told.
/// * `change` - The change.
pub(crate) fn note_change(by: WindowId, change: SharedChange) {
    if SHARERS.get() > 0 {
        CHANGES.with(|changes| changes.borrow_mut().push((by, change)));
    }
}

/// Returns whether a window has yet to be told of a change.
///
/// # Returns
///
/// `true` if [`take_changes`] would return any.
pub(crate) fn has_changes() -> bool {
    CHANGES.with(|changes| !changes.borrow().is_empty())
}

/// Takes the changes noted since the last call.
///
/// # Returns
///
/// Each change and the window that made it, in order.
pub(crate) fn take_changes() -> Vec<(WindowId, SharedChange)> {
    CHANGES.with(|changes| std::mem::take(&mut *changes.borrow_mut()))
}

/// Returns the locale of the user interface: the one the engine detected or was given with
/// [`Engine::set_locale`](crate::engine::Engine::set_locale).  A `Widget` calls it while painting
/// or handling an event.  The locale belongs to the thread that runs the engine.
///
/// # Returns
///
/// The locale; `en-US` until the engine detects or is given another.
pub fn current() -> Locale {
    CURRENT.with(|current| current.borrow().clone())
}

/// Makes a locale the user interface's.  The engine calls it; an application calls
/// [`Engine::set_locale`](crate::engine::Engine::set_locale), which also repaints and emits
/// the change.
///
/// # Arguments
///
/// * `locale` - The new locale.
///
/// # Returns
///
/// The locale it replaced.
pub(crate) fn set_current(locale: Locale) -> Locale {
    CURRENT.with(|current| current.replace(locale))
}

/// Returns the application's replacement for one of Pushrod's own strings.
///
/// # Arguments
///
/// * `key` - The string's key, such as `pushrod.cancel`.
///
/// # Returns
///
/// The replacement, or `None` when the application has not replaced the string.
pub fn string_override(key: &str) -> Option<String> {
    STRINGS.with(|strings| strings.borrow().get(key).cloned())
}

/// Replaces one of Pushrod's own strings, or restores it.  The engine calls it; an
/// application calls [`Engine::set_string`](crate::engine::Engine::set_string).
///
/// # Arguments
///
/// * `key` - The string's key.
/// * `text` - The replacement, or `None` to restore the built-in text.
///
/// # Returns
///
/// `true` if the replacement changed.
pub(crate) fn set_string_override(key: &str, text: Option<&str>) -> bool {
    STRINGS.with(|strings| {
        let mut strings = strings.borrow_mut();

        match text {
            Some(text) => {
                strings.insert(key.to_string(), text.to_string()).as_deref() != Some(text)
            }
            None => strings.remove(key).is_some(),
        }
    })
}

/// Puts this thread back to `en-US` with none of Pushrod's own strings replaced.  The engine
/// calls it when it is created, so a new engine never inherits the locale or the replaced text
/// of an earlier engine on the same thread.  It does nothing while an application's windows share
/// the locale ([`LocaleShare`]): opening a window must not change what the others show.
pub(crate) fn reset() {
    if SHARERS.get() > 0 {
        return;
    }

    LEFT_OVER.set(false);
    CURRENT.with(|current| current.replace(Locale::default()));
    STRINGS.with(|strings| strings.borrow_mut().clear());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A locale with chosen formats, so the formatting code is tested without ICU4X.
    fn with_formats(decimal: char, grouping: Option<char>, group_from: usize) -> Locale {
        let mut formats = Formats::english();

        formats.decimal = decimal;
        formats.grouping = grouping;
        formats.group_from = group_from;
        formats.date_order = DateOrder::DayMonthYear;
        formats.date_separator = ".".to_string();
        formats.date_padded = true;
        formats.first_weekday = Weekday::Monday;

        Locale {
            tag: Arc::from("de-DE"),
            formats: Arc::new(formats),
        }
    }

    #[test]
    fn tags_are_written_canonically() {
        assert_eq!(canonical_tag("de-DE").unwrap(), "de-DE");
        assert_eq!(canonical_tag("de_de.UTF-8").unwrap(), "de-DE");
        assert_eq!(canonical_tag("fr_FR@euro").unwrap(), "fr-FR");
        assert_eq!(canonical_tag("ZH-hant-tw").unwrap(), "zh-Hant-TW");
        assert_eq!(canonical_tag("es-419").unwrap(), "es-419");
        assert_eq!(canonical_tag("C").unwrap(), "en-US");
        assert_eq!(canonical_tag("POSIX").unwrap(), "en-US");
        assert_eq!(canonical_tag("ja").unwrap(), "ja");
    }

    #[test]
    fn arabic_and_hebrew_are_right_to_left() {
        for tag in [
            "ar", "ar-EG", "he-IL", "iw", "fa-IR", "ur", "ckb", "az-Arab",
        ] {
            assert!(Locale::new(tag).unwrap().is_rtl(), "{tag}");
        }

        for tag in ["en-US", "de-DE", "ja", "zh-Hant-TW", "sd-Deva", "C"] {
            assert!(!Locale::new(tag).unwrap().is_rtl(), "{tag}");
        }
    }

    #[test]
    fn malformed_tags_are_refused() {
        for tag in [
            "", "  ", "x", "toolong", "de-DE-DE", "d3-DE", "de-D", "de DE",
        ] {
            assert!(
                matches!(canonical_tag(tag), Err(Error::Locale { .. })),
                "{tag:?}"
            );
        }
    }

    #[test]
    fn language_and_region_come_from_the_tag() {
        let locale = Locale::new("zh-Hant-TW").unwrap();

        assert_eq!(locale.language(), "zh");
        assert_eq!(locale.region(), Some("TW"));
        assert_eq!(Locale::new("de").unwrap().region(), None);
    }

    #[test]
    fn english_formats_numbers() {
        let us = Locale::default();

        assert_eq!(us.format_number(1234.56, 2), "1,234.56");
        assert_eq!(us.format_number(-1234567.0, 0), "-1,234,567");
        assert_eq!(us.format_number(999.5, 0), "1,000");
        assert_eq!(us.format_number(-0.001, 2), "0.00");
        assert_eq!(us.format_number(f64::NAN, 2), "NaN");
        assert_eq!(us.format_integer(-1234), "-1,234");
        assert_eq!(us.format_integer(i64::MIN), "-9,223,372,036,854,775,808");
        assert_eq!(us.format_integer(123), "123");
    }

    #[test]
    fn numbers_use_the_locale_separators() {
        let de = with_formats(',', Some('.'), 4);
        let fr = with_formats(',', Some('\u{202f}'), 4);
        let es = with_formats(',', Some('.'), 5);
        let none = with_formats('.', None, 4);

        assert_eq!(de.format_number(1234.56, 2), "1.234,56");
        assert_eq!(fr.format_number(1234.56, 2), "1\u{202f}234,56");
        assert_eq!(es.format_number(1234.5, 1), "1234,5");
        assert_eq!(es.format_number(12345.5, 1), "12.345,5");
        assert_eq!(none.format_number(1234.5, 1), "1234.5");
    }

    #[test]
    fn numbers_read_back_in_the_locale_form() {
        let us = Locale::default();
        let de = with_formats(',', Some('.'), 4);
        let fr = with_formats(',', Some('\u{202f}'), 4);

        assert_eq!(us.parse_number("1,234.56"), Some(1234.56));
        assert_eq!(us.parse_number(" -12.5 "), Some(-12.5));
        assert_eq!(de.parse_number("1.234,56"), Some(1234.56));
        assert_eq!(de.parse_number("1234,56"), Some(1234.56));
        assert_eq!(fr.parse_number("1 234,56"), Some(1234.56));
        assert_eq!(fr.parse_number("1\u{a0}234,56"), Some(1234.56));
        assert_eq!(de.parse_number("1,2,3"), None);
        assert_eq!(de.parse_number("12,3.4"), None);
        assert_eq!(us.parse_number("12a"), None);
        assert_eq!(us.parse_number("-"), None);
        assert_eq!(us.parse_number(""), None);
    }

    #[test]
    fn partial_numbers_normalize() {
        let de = with_formats(',', Some('.'), 4);

        assert_eq!(de.normalize_number("-").as_deref(), Some("-"));
        assert_eq!(de.normalize_number("12,").as_deref(), Some("12."));
        assert_eq!(de.normalize_number(",5").as_deref(), Some(".5"));
        assert_eq!(
            de.normalize_number("\u{2212}1.000").as_deref(),
            Some("-1000")
        );
        assert_eq!(de.normalize_number("--1"), None);
    }

    #[test]
    fn dates_follow_the_locale_order() {
        let us = Locale::default();
        let de = with_formats(',', Some('.'), 4);

        assert_eq!(us.format_date(2026, 11, 24), "11/24/2026");
        assert_eq!(us.format_date(2026, 1, 5), "1/5/2026");
        assert_eq!(de.format_date(2026, 11, 24), "24.11.2026");
        assert_eq!(de.format_date(2026, 1, 5), "05.01.2026");
        assert_eq!(us.parse_date("11/24/2026"), Some((2026, 11, 24)));
        assert_eq!(de.parse_date("24.11.2026"), Some((2026, 11, 24)));
        assert_eq!(de.parse_date("29.2.2028"), Some((2028, 2, 29)));
        assert_eq!(de.parse_date("29.2.2026"), None);
        assert_eq!(us.parse_date("13/1/2026"), None);
        assert_eq!(us.parse_date("11/24"), None);
        assert_eq!(us.parse_date("0/24/2026"), None);
    }

    #[test]
    fn the_week_starts_on_the_first_weekday() {
        let us = Locale::default();
        let de = with_formats(',', Some('.'), 4);

        assert_eq!(us.week()[0], Weekday::Sunday);
        assert_eq!(us.week()[6], Weekday::Saturday);
        assert_eq!(de.week()[0], Weekday::Monday);
        assert_eq!(
            us.week().map(|day| us.weekday_initial(day)).concat(),
            "SMTWTFS"
        );
    }

    #[test]
    fn names_are_english_by_default() {
        let us = Locale::default();

        assert_eq!(us.month_name(11), Some("November"));
        assert_eq!(us.month_name(0), None);
        assert_eq!(us.month_name(13), None);
        assert_eq!(us.weekday_name(Weekday::Monday), "Monday");
    }

    #[test]
    fn the_current_locale_belongs_to_the_thread() {
        let de = with_formats(',', Some('.'), 4);
        let old = set_current(de.clone());

        assert_eq!(current(), de);
        assert_eq!(
            std::thread::spawn(current).join().unwrap(),
            Locale::default()
        );
        assert_eq!(set_current(old), de);
    }

    #[test]
    fn strings_are_replaced_and_restored() {
        assert!(set_string_override("pushrod.test", Some("Dismiss")));
        assert!(!set_string_override("pushrod.test", Some("Dismiss")));
        assert_eq!(string_override("pushrod.test").as_deref(), Some("Dismiss"));
        assert!(set_string_override("pushrod.test", None));
        assert!(!set_string_override("pushrod.test", None));
        assert_eq!(string_override("pushrod.test"), None);
    }

    #[cfg(not(feature = "locale"))]
    #[test]
    fn without_icu_every_locale_uses_english_formats() {
        let de = Locale::new("de-DE").unwrap();

        assert_eq!(de.language(), "de");
        assert_eq!(de.format_number(1234.56, 2), "1,234.56");
        assert_eq!(de.format_date(2026, 11, 24), "11/24/2026");
        assert_eq!(de.first_weekday(), Weekday::Sunday);
    }

    #[cfg(feature = "locale")]
    #[test]
    fn icu_formats_match_the_mockup() {
        let us = Locale::new("en-US").unwrap();
        let de = Locale::new("de-DE").unwrap();
        let fr = Locale::new("fr-FR").unwrap();

        assert_eq!(us.format_number(1234.56, 2), "1,234.56");
        assert_eq!(de.format_number(1234.56, 2), "1.234,56");
        assert_eq!(
            fr.parse_number(&fr.format_number(1234.56, 2)),
            Some(1234.56)
        );
        assert_eq!(fr.decimal_separator(), ',');
        assert!(fr.grouping_separator().is_some_and(char::is_whitespace));
        assert_eq!(us.format_date(2026, 11, 24), "11/24/2026");
        assert_eq!(de.format_date(2026, 11, 24), "24.11.2026");
        assert_eq!(fr.format_date(2026, 11, 24), "24/11/2026");
        assert_eq!(us.first_weekday(), Weekday::Sunday);
        assert_eq!(de.first_weekday(), Weekday::Monday);
        assert_eq!(fr.first_weekday(), Weekday::Monday);
        assert_eq!(de.weekday_name(Weekday::Monday), "Montag");
        assert_eq!(fr.month_name(11), Some("novembre"));
    }
}
