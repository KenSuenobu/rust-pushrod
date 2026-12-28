// Timeline Axis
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

//! The timeline's time arithmetic: moments counted as minutes, so that bars can be placed and
//! dragged by adding and subtracting them, and the calendar units the axis is divided into.

use pushrod::locale::{self, Weekday};

use crate::calendar::Date;
use crate::scheduler::layout::{date_of, day_number, weekday_of};
use crate::time_field::Time;

/// The minutes in a day.
pub(crate) const DAY: i64 = 1440;

/// A calendar unit the axis is divided into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    /// An hour.
    Hour,
    /// A day.
    Day,
    /// A week, from the locale's first day of the week.
    Week,
    /// A month.
    Month,
    /// A year.
    Year,
    /// Ten years, from a year that ends in 0.
    Decade,
}

/// Returns a date and a time as minutes, so that moments can be added and subtracted.
///
/// # Arguments
///
/// * `date` - The day.
/// * `time` - The time of day; its seconds are dropped.
///
/// # Returns
///
/// The minutes since 1970-01-01 00:00, negative before it.
pub(crate) fn minute_of(date: Date, time: Time) -> i64 {
    i64::from(day_number(date)) * DAY + i64::from(time.hour()) * 60 + i64::from(time.minute())
}

/// Returns the date and time of a minute, the reverse of [`minute_of`].
///
/// # Arguments
///
/// * `minute` - The minutes since 1970-01-01 00:00.
///
/// # Returns
///
/// The day and the time of day.
pub(crate) fn moment_of(minute: i64) -> (Date, Time) {
    let rest = minute.rem_euclid(DAY);
    let time = Time::new((rest / 60) as u8, (rest % 60) as u8, 0).unwrap_or_default();

    (date_of(day_of(minute)), time)
}

/// Returns the day number a minute is in, as [`day_number`] counts days.
fn day_of(minute: i64) -> i32 {
    minute
        .div_euclid(DAY)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Returns the minute a unit that holds a moment starts at.
///
/// # Arguments
///
/// * `unit` - The unit.
/// * `minute` - The moment.
/// * `first` - The first day of the week, for [`Unit::Week`].
///
/// # Returns
///
/// The minute at or before `minute` where the unit starts.
pub(crate) fn start_of(unit: Unit, minute: i64, first: Weekday) -> i64 {
    let day = day_of(minute);
    let date = date_of(day);
    let whole = i64::from(day) * DAY;
    let at = |year: i32, month: u8| {
        Date::new(year, month, 1).map_or(whole, |date| i64::from(day_number(date)) * DAY)
    };

    match unit {
        Unit::Hour => minute.div_euclid(60) * 60,
        Unit::Day => whole,
        Unit::Week => {
            let back = (weekday_of(day) as i64 - first.index() as i64).rem_euclid(7);

            whole - back * DAY
        }
        Unit::Month => at(date.year(), date.month()),
        Unit::Year => at(date.year(), 1),
        Unit::Decade => at(date.year() - date.year().rem_euclid(10), 1),
    }
}

/// Returns the minute the unit after one starts.
///
/// # Arguments
///
/// * `unit` - The unit.
/// * `start` - Where a unit starts, as [`start_of`] returns it.
///
/// # Returns
///
/// Where the next unit starts.
pub(crate) fn next_start(unit: Unit, start: i64) -> i64 {
    let date = date_of(day_of(start));
    let at = |year: i32, month: u8| {
        Date::new(year, month, 1).map_or(start + 28 * DAY, |date| i64::from(day_number(date)) * DAY)
    };

    match unit {
        Unit::Hour => start + 60,
        Unit::Day => start + DAY,
        Unit::Week => start + 7 * DAY,
        Unit::Month if date.month() == 12 => at(date.year() + 1, 1),
        Unit::Month => at(date.year(), date.month() + 1),
        Unit::Year => at(date.year() + 1, 1),
        Unit::Decade => at(date.year() + 10, 1),
    }
}

/// Returns where the units that cover a span of time start.
///
/// # Arguments
///
/// * `unit` - The unit.
/// * `from` - The first minute of the span.
/// * `to` - The minute after the span.
/// * `first` - The first day of the week, for [`Unit::Week`].
///
/// # Returns
///
/// The start of the unit that holds `from`, then the start of each unit after it up to `to`;
/// never more than 2,000.
pub(crate) fn starts(unit: Unit, from: i64, to: i64, first: Weekday) -> Vec<i64> {
    let mut list = Vec::new();
    let mut at = start_of(unit, from, first);

    while at < to && list.len() < 2_000 {
        list.push(at);

        let next = next_start(unit, at);

        if next <= at {
            break;
        }

        at = next;
    }

    list
}

/// Writes the name of the unit that starts at a minute, as the axis shows it.
///
/// # Arguments
///
/// * `unit` - The unit.
/// * `start` - Where it starts.
/// * `long` - Whether it is the axis's upper band, which names units in full: `November
///   2026` instead of `Nov`, and the weekday and date of a day instead of its number.
///
/// # Returns
///
/// The label.
pub(crate) fn label(unit: Unit, start: i64, long: bool) -> String {
    let (date, time) = moment_of(start);
    let locale = locale::current();
    let month = locale.month_name(date.month()).unwrap_or_default();

    match unit {
        Unit::Hour => {
            let hour = time.hour();
            let shown = if hour % 12 == 0 { 12 } else { hour % 12 };

            format!("{shown} {}", if hour < 12 { "AM" } else { "PM" })
        }
        Unit::Day if long => {
            let weekday = Weekday::ALL[weekday_of(day_number(date))];
            let name: String = locale.weekday_name(weekday).chars().take(3).collect();

            format!(
                "{name} {}",
                locale.format_date(date.year(), date.month(), date.day())
            )
        }
        Unit::Day | Unit::Week => date.day().to_string(),
        Unit::Month if long => format!("{month} {}", date.year()),
        Unit::Month => month.chars().take(3).collect(),
        Unit::Year => date.year().to_string(),
        Unit::Decade => format!("{}s", date.year()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minute of a day of 2026.
    fn at(month: u8, day: u8, hour: u8, minute: u8) -> i64 {
        minute_of(
            Date::new(2026, month, day).unwrap(),
            Time::new(hour, minute, 0).unwrap(),
        )
    }

    #[test]
    fn a_moment_survives_the_round_trip_through_minutes() {
        let minute = at(11, 24, 9, 30);
        let (date, time) = moment_of(minute);

        assert_eq!(date.to_string(), "2026-11-24");
        assert_eq!(time.to_string(), "09:30");
        assert_eq!(minute_of(date, time), minute);
        assert_eq!(moment_of(-1).0.to_string(), "1969-12-31");
    }

    #[test]
    fn units_start_where_the_calendar_says() {
        let minute = at(11, 25, 10, 20);

        assert_eq!(
            start_of(Unit::Hour, minute, Weekday::Monday),
            at(11, 25, 10, 0)
        );
        assert_eq!(
            start_of(Unit::Day, minute, Weekday::Monday),
            at(11, 25, 0, 0)
        );
        // November 25, 2026 is a Wednesday.
        assert_eq!(
            start_of(Unit::Week, minute, Weekday::Monday),
            at(11, 23, 0, 0)
        );
        assert_eq!(
            start_of(Unit::Week, minute, Weekday::Sunday),
            at(11, 22, 0, 0)
        );
        assert_eq!(
            start_of(Unit::Month, minute, Weekday::Monday),
            at(11, 1, 0, 0)
        );
        assert_eq!(
            start_of(Unit::Year, minute, Weekday::Monday),
            at(1, 1, 0, 0)
        );
        assert_eq!(
            moment_of(start_of(Unit::Decade, minute, Weekday::Monday))
                .0
                .to_string(),
            "2020-01-01"
        );
    }

    #[test]
    fn the_next_unit_follows_the_calendar() {
        assert_eq!(next_start(Unit::Month, at(12, 1, 0, 0)), {
            minute_of(Date::new(2027, 1, 1).unwrap(), Time::default())
        });
        assert_eq!(next_start(Unit::Month, at(2, 1, 0, 0)), at(3, 1, 0, 0));
        assert_eq!(next_start(Unit::Week, at(11, 22, 0, 0)), at(11, 29, 0, 0));
        assert_eq!(next_start(Unit::Hour, at(11, 22, 23, 0)), at(11, 23, 0, 0));
    }

    #[test]
    fn the_starts_cover_a_span_from_the_unit_that_holds_its_beginning() {
        let days = starts(
            Unit::Day,
            at(11, 24, 12, 0),
            at(11, 27, 0, 0),
            Weekday::Monday,
        );

        assert_eq!(
            days,
            vec![at(11, 24, 0, 0), at(11, 25, 0, 0), at(11, 26, 0, 0)]
        );
        assert!(starts(Unit::Hour, 0, 1_000_000_000, Weekday::Monday).len() <= 2_000);
    }

    #[test]
    fn labels_name_each_unit_short_and_long() {
        assert_eq!(label(Unit::Hour, at(11, 24, 0, 0), false), "12 AM");
        assert_eq!(label(Unit::Hour, at(11, 24, 13, 0), false), "1 PM");
        assert_eq!(label(Unit::Day, at(11, 24, 0, 0), false), "24");
        assert_eq!(label(Unit::Month, at(11, 1, 0, 0), true), "November 2026");
        assert_eq!(label(Unit::Month, at(11, 1, 0, 0), false), "Nov");
        assert_eq!(label(Unit::Year, at(1, 1, 0, 0), false), "2026");
        assert!(label(Unit::Day, at(11, 24, 0, 0), true).starts_with("Tue "));
        assert_eq!(
            label(
                Unit::Decade,
                start_of(Unit::Decade, at(5, 5, 0, 0), Weekday::Monday),
                false
            ),
            "2020s"
        );
    }
}
