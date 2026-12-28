// Scheduler Layout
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

//! The scheduler's arithmetic: days counted as numbers, so that weeks and drags can add and
//! subtract them, and the packing that puts overlapping events side by side.

use crate::calendar::Date;

/// The day number of 0001-01-01, the first date a [`Date`] holds.
const FIRST_DAY: i32 = -719_162;

/// The day number of 9999-12-31, the last date a [`Date`] holds.
const LAST_DAY: i32 = 2_932_896;

/// Returns a date as a count of days, so that dates can be added and subtracted.
///
/// # Arguments
///
/// * `date` - The date.
///
/// # Returns
///
/// The days since 1970-01-01, negative before it.
pub(crate) fn day_number(date: Date) -> i32 {
    let month = i32::from(date.month());
    // March is the first month of the counting year, so a leap day is its last day.
    let year = date.year() - i32::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year =
        (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i32::from(date.day()) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;

    era * 146_097 + day_of_era - 719_468
}

/// Returns the date of a day number, the reverse of [`day_number`].
///
/// # Arguments
///
/// * `number` - The days since 1970-01-01; a number outside the supported dates counts as the
///   nearest one.
///
/// # Returns
///
/// The date.
pub(crate) fn date_of(number: i32) -> Date {
    let shifted = number.clamp(FIRST_DAY, LAST_DAY) + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i32::from(month <= 2);

    // Every clamped number is a day that exists.
    Date::new(year, month as u8, day as u8).unwrap_or_else(Date::today)
}

/// Returns a day number's day of the week.
///
/// # Arguments
///
/// * `number` - The days since 1970-01-01.
///
/// # Returns
///
/// `0` for Monday up to `6` for Sunday, the order of `Weekday::ALL`.
pub(crate) fn weekday_of(number: i32) -> usize {
    // 1970-01-01 was a Thursday.
    (number + 3).rem_euclid(7) as usize
}

/// Lays spans of time side by side where they overlap.
///
/// Spans that overlap, directly or through others, form a group.  Inside a group each span takes
/// the first column that is free when it starts, and every span of the group is as wide as one
/// of the group's columns.
///
/// # Arguments
///
/// * `spans` - The start and end of each span; a span that ends where another starts doesn't
///   overlap it.
///
/// # Returns
///
/// For each span, in the order given, its column from 0 and the number of columns in its group.
pub(crate) fn columns(spans: &[(i32, i32)]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    let mut placed = vec![(0, 1); spans.len()];
    // The spans of the group being built, the end of the last span in each of its columns, and
    // the latest end among them.
    let mut group: Vec<usize> = Vec::new();
    let mut ends: Vec<i32> = Vec::new();
    let mut reach = i32::MIN;

    // Earlier first; of two that start together, the longer one first.
    order.sort_by_key(|&index| (spans[index].0, -spans[index].1));

    for index in order {
        let (start, end) = spans[index];

        if start >= reach {
            for &member in &group {
                placed[member].1 = ends.len();
            }

            group.clear();
            ends.clear();
        }

        let column = ends
            .iter()
            .position(|&taken| taken <= start)
            .unwrap_or(ends.len());

        if column == ends.len() {
            ends.push(end);
        } else {
            ends[column] = end;
        }

        placed[index].0 = column;
        group.push(index);
        reach = if group.len() == 1 {
            end
        } else {
            reach.max(end)
        };
    }

    for member in group {
        placed[member].1 = ends.len();
    }

    placed
}

/// Stacks spans of days in rows, so that no two in a row share a day.
///
/// # Arguments
///
/// * `spans` - The first and last day of each span, both included.
///
/// # Returns
///
/// For each span, in the order given, its row from 0.
pub(crate) fn rows(spans: &[(i32, i32)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    let mut placed = vec![0; spans.len()];
    // For each row, the spans already in it.
    let mut filled: Vec<Vec<(i32, i32)>> = Vec::new();

    // Earlier first; of two that start together, the longer one first.
    order.sort_by_key(|&index| (spans[index].0, -spans[index].1));

    for index in order {
        let (first, last) = spans[index];
        let free = |row: usize, filled: &[Vec<(i32, i32)>]| {
            filled
                .get(row)
                .is_none_or(|row| row.iter().all(|&(a, b)| last < a || first > b))
        };
        let mut row = 0;

        while !free(row, &filled) {
            row += 1;
        }

        if filled.len() <= row {
            filled.resize(row + 1, Vec::new());
        }

        filled[row].push((first, last));
        placed[index] = row;
    }

    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a date that exists.
    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn day_numbers_count_from_1970_and_turn_back_into_dates() {
        assert_eq!(day_number(date("1970-01-01")), 0);
        assert_eq!(day_number(date("2026-11-24")), 20_781);
        assert_eq!(day_number(date("0001-01-01")), FIRST_DAY);
        assert_eq!(day_number(date("9999-12-31")), LAST_DAY);

        for text in ["1999-12-31", "2000-02-29", "2024-03-01", "2026-11-24"] {
            assert_eq!(date_of(day_number(date(text))), date(text), "{text}");
        }
    }

    #[test]
    fn every_day_number_is_the_day_after_the_one_before() {
        let mut number = day_number(date("1999-12-25"));
        let mut day = date_of(number);

        while day < date("2004-03-05") {
            let next = date_of(number + 1);

            assert!(next > day);
            assert_eq!(day_number(next), number + 1);
            assert_eq!(weekday_of(number + 1), (weekday_of(number) + 1) % 7);

            number += 1;
            day = next;
        }
    }

    #[test]
    fn day_numbers_stop_at_the_supported_dates() {
        assert_eq!(date_of(FIRST_DAY - 10), date("0001-01-01"));
        assert_eq!(date_of(LAST_DAY + 10), date("9999-12-31"));
    }

    #[test]
    fn weekdays_count_from_monday() {
        // 2026-11-24 is a Tuesday, and 2026-11-22 a Sunday.
        assert_eq!(weekday_of(day_number(date("2026-11-24"))), 1);
        assert_eq!(weekday_of(day_number(date("2026-11-22"))), 6);
        assert_eq!(weekday_of(day_number(date("1900-03-01"))), 3);
    }

    #[test]
    fn spans_apart_each_take_the_whole_width() {
        assert_eq!(columns(&[(540, 570), (600, 690)]), [(0, 1), (0, 1)]);
        // One that starts when another ends doesn't overlap it.
        assert_eq!(columns(&[(540, 600), (600, 660)]), [(0, 1), (0, 1)]);
        assert_eq!(columns(&[]), []);
    }

    #[test]
    fn overlapping_spans_go_side_by_side() {
        assert_eq!(columns(&[(540, 630), (570, 660)]), [(0, 2), (1, 2)]);
        // The order given doesn't matter: the earlier one is on the left.
        assert_eq!(columns(&[(570, 660), (540, 630)]), [(1, 2), (0, 2)]);
    }

    #[test]
    fn a_column_is_used_again_once_it_is_free() {
        // The third starts after the first ended, while the second still runs.
        assert_eq!(
            columns(&[(540, 600), (570, 720), (600, 660)]),
            [(0, 2), (1, 2), (0, 2)]
        );
    }

    #[test]
    fn three_at_once_take_three_columns_and_a_later_one_starts_again() {
        assert_eq!(
            columns(&[(540, 660), (540, 600), (570, 630), (700, 760)]),
            [(0, 3), (1, 3), (2, 3), (0, 1)]
        );
    }

    #[test]
    fn spans_of_days_share_a_row_when_they_are_apart() {
        assert_eq!(rows(&[(1, 2), (3, 4)]), [0, 0]);
        assert_eq!(rows(&[(1, 3), (3, 4)]), [0, 1]);
        assert_eq!(rows(&[(2, 2), (1, 5), (4, 6)]), [1, 0, 1]);
    }
}
