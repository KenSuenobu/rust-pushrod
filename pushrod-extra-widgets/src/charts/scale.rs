// Charts: scale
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

//! The arithmetic of a chart's value axis: tick values in steps of 1, 2, or 5, and the reduction
//! of a long series to one entry per pixel column.

/// The largest value an axis reaches, in either direction.
const LARGEST: f64 = 1e300;

/// A value axis: its ends, which are ticks, and the distance between ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ticks {
    /// The value at the bottom of the axis.
    pub(super) low: f64,
    /// The value at the top of the axis.
    pub(super) high: f64,
    /// The distance between two ticks: 1, 2, or 5 times a power of ten.
    pub(super) step: f64,
}

impl Ticks {
    /// Makes an axis that holds a range of values, with ends on ticks.
    ///
    /// # Arguments
    ///
    /// * `low` - The smallest value to hold.
    /// * `high` - The largest value to hold.
    /// * `most` - The most steps wanted; fewer are made when a readable step needs it.
    ///
    /// # Returns
    ///
    /// The axis.  A range that is empty or not finite gives an axis one unit high.
    pub(super) fn fit(low: f64, high: f64, most: u32) -> Self {
        let (low, high) = if low.is_finite() && high.is_finite() && high > low {
            (low, high)
        } else if low.is_finite() {
            (low, low + 1.0)
        } else {
            (0.0, 1.0)
        };
        // Held back, so that the distance between the largest numbers there are stays finite.
        let (low, high) = (low.clamp(-LARGEST, LARGEST), high.clamp(-LARGEST, LARGEST));
        let raw = (high - low) / f64::from(most.max(1));
        let magnitude = 10f64.powf(raw.log10().floor());
        let step = match raw / magnitude {
            n if n <= 1.0 => magnitude,
            n if n <= 2.0 => magnitude * 2.0,
            n if n <= 5.0 => magnitude * 5.0,
            _ => magnitude * 10.0,
        };

        // A hair is taken off, so that 0.3 / 0.1 does not round up to a fourth step.
        Self {
            low: (low / step + 1e-9).floor() * step,
            high: (high / step - 1e-9).ceil() * step,
            step,
        }
    }

    /// Returns the value of every tick.
    ///
    /// # Returns
    ///
    /// The values, from the bottom of the axis up.
    pub(super) fn values(&self) -> Vec<f64> {
        let steps = ((self.high - self.low) / self.step).round().max(1.0) as usize;

        // More ticks than this could not be told apart, whatever the height.
        (0..=steps.min(1000))
            .map(|i| self.low + self.step * i as f64)
            .collect()
    }

    /// Writes a tick's value.
    ///
    /// # Arguments
    ///
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// The value as text, with the decimals the step needs and no more.
    pub(super) fn label(&self, value: f64) -> String {
        // A hair is added, so that a step of 0.1 whose logarithm falls just short of -1 has one
        // decimal and not two.
        let decimals = (-(self.step.log10() + 1e-9).floor()).clamp(0.0, 9.0) as usize;

        // Adding zero turns a negative zero into zero.
        format!("{:.decimals$}", value + 0.0)
    }

    /// Returns how far up the axis a value is.
    ///
    /// # Arguments
    ///
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// From 0 at the bottom to 1 at the top.  A value outside the axis is brought to its nearer
    /// end.
    pub(super) fn fraction(&self, value: f64) -> f64 {
        ((value - self.low) / (self.high - self.low)).clamp(0.0, 1.0)
    }
}

/// What one pixel column shows of a series that has more values than columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Column {
    /// The first value in the column.
    pub(super) first: f64,
    /// The last value in the column.
    pub(super) last: f64,
    /// The smallest value in the column.
    pub(super) min: f64,
    /// The largest value in the column.
    pub(super) max: f64,
}

/// Returns the values a pixel column stands for.
///
/// # Arguments
///
/// * `column` - The column, from 0.
/// * `count` - How many values there are.
/// * `width` - How many columns there are.
///
/// # Returns
///
/// The index of the first value, and of the one after the last.
pub(super) fn column_range(column: usize, count: usize, width: usize) -> (usize, usize) {
    let at = |c: usize| ((c as u128 * count as u128) / width.max(1) as u128) as usize;

    (at(column).min(count), at(column + 1).min(count))
}

/// Reduces a series to one entry per pixel column, keeping each column's smallest and largest
/// values, so that a peak one value wide is still drawn.
///
/// # Arguments
///
/// * `values` - The series' values.
/// * `slots` - How many values the plot's width is divided among: at least as many as there
///   are columns, and as there are values.
/// * `width` - How many columns there are.
///
/// # Returns
///
/// One entry per column that holds a value, with the column's number.
pub(super) fn columns(values: &[f64], slots: usize, width: usize) -> Vec<(usize, Column)> {
    (0..width)
        .filter_map(|c| {
            let (start, end) = column_range(c, slots, width);
            let chunk = values.get(start.min(values.len())..end.min(values.len()))?;
            let (&first, &last) = (chunk.first()?, chunk.last()?);
            let (min, max) = chunk
                .iter()
                .fold((first, first), |(low, high), &v| (low.min(v), high.max(v)));

            Some((
                c,
                Column {
                    first,
                    last,
                    min,
                    max,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_one_two_or_five_times_a_power_of_ten() {
        assert_eq!(Ticks::fit(0.0, 30.0, 3).values(), [0.0, 10.0, 20.0, 30.0]);
        assert_eq!(Ticks::fit(0.0, 27.0, 3).values(), [0.0, 10.0, 20.0, 30.0]);
        assert_eq!(Ticks::fit(0.0, 7.0, 4).step, 2.0);
        assert_eq!(Ticks::fit(0.0, 180.0, 4).step, 50.0);
        assert_eq!(
            Ticks::fit(-3.0, 12.0, 3).values(),
            [-5.0, 0.0, 5.0, 10.0, 15.0]
        );

        let small = Ticks::fit(0.0, 0.3, 3);

        assert_eq!(small.values().len(), 4);
        assert_eq!(small.label(small.values()[3]), "0.3");
    }

    #[test]
    fn labels_have_the_decimals_of_the_step() {
        assert_eq!(Ticks::fit(0.0, 30.0, 3).label(20.0), "20");
        assert_eq!(Ticks::fit(0.0, 1.0, 4).label(0.5), "0.5");
        assert_eq!(Ticks::fit(0.0, 0.1, 4).label(0.05), "0.05");
        assert_eq!(Ticks::fit(-1.0, 1.0, 2).label(-0.0), "0");
    }

    #[test]
    fn an_empty_or_endless_range_is_one_unit_high() {
        let flat = Ticks::fit(4.0, 4.0, 3);

        assert!(flat.low <= 4.0 && flat.high >= 5.0);
        assert_eq!(Ticks::fit(f64::NAN, f64::INFINITY, 3).values().len(), 3);

        let widest = Ticks::fit(f64::MIN, f64::MAX, 3);

        assert!(widest.values().iter().all(|value| value.is_finite()));
        assert_eq!(widest.fraction(0.0), 0.5);
    }

    #[test]
    fn a_column_keeps_its_smallest_and_largest_values() {
        let mut values = vec![1.0; 1000];

        values[503] = 9.0;
        values[504] = -4.0;

        let reduced = columns(&values, 1000, 100);

        assert_eq!(reduced.len(), 100);
        // A series half as long as the longest fills half the columns.
        assert_eq!(columns(&values[..500], 1000, 100).len(), 50);
        assert_eq!((reduced[50].1.min, reduced[50].1.max), (-4.0, 9.0));
        assert_eq!((reduced[50].1.first, reduced[50].1.last), (1.0, 1.0));
        assert_eq!(column_range(50, 1000, 100), (500, 510));
    }
}
