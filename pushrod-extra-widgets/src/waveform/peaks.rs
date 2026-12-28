// Waveform peak cache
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

//! The peak cache: the smallest and largest sample of every block of a channel, at every block
//! size from [`BASE`] frames up to the whole channel, so that any stretch of a long recording
//! is measured in a handful of steps, however far the waveform is zoomed out.

/// The frames in a block of the first level.  Shorter stretches are read sample by sample.
pub(crate) const BASE: usize = 64;

/// The smallest and largest sample of a stretch, in that order.
pub(crate) type Peak = (f32, f32);

/// The peaks of one channel: level 0 holds a peak for each [`BASE`] frames, and each level
/// after it one for each two of the level before, up to a single peak.
#[derive(Debug, Clone, Default)]
pub(crate) struct Peaks {
    /// The levels, smallest blocks first.
    levels: Vec<Vec<Peak>>,
}

/// Returns the smallest and largest of two peaks together.
fn join(a: Peak, b: Peak) -> Peak {
    (a.0.min(b.0), a.1.max(b.1))
}

/// Returns the peak of some samples, or `None` for none.
fn scan(samples: &[f32]) -> Option<Peak> {
    samples.iter().map(|&s| (s, s)).reduce(join)
}

impl Peaks {
    /// Measures a channel: one pass over its samples, then one over each level.
    ///
    /// # Arguments
    ///
    /// * `samples` - The channel's samples.
    ///
    /// # Returns
    ///
    /// The cache; it has no levels for fewer than [`BASE`] samples.
    pub(crate) fn new(samples: &[f32]) -> Self {
        let mut levels = Vec::new();
        let mut level: Vec<Peak> = samples.chunks(BASE).filter_map(scan).collect();

        while level.len() > 1 {
            let next = level
                .chunks(2)
                .map(|pair| pair.iter().copied().reduce(join).unwrap_or_default())
                .collect();

            levels.push(std::mem::replace(&mut level, next));
        }

        levels.push(level);
        Self { levels }
    }

    /// Returns the smallest and largest sample of a stretch of the channel.
    ///
    /// Reads at most [`BASE`] samples at each end, then at most two blocks of each level, from
    /// the smallest up: a stretch of an hour costs about as much as one of a second.
    ///
    /// # Arguments
    ///
    /// * `samples` - The channel's samples, as given to [`Peaks::new`].
    /// * `from` - The first frame.
    /// * `to` - The frame after the last; cut to the end of the channel.
    ///
    /// # Returns
    ///
    /// The peak, or `None` when the stretch is empty.
    pub(crate) fn range(&self, samples: &[f32], from: usize, to: usize) -> Option<Peak> {
        let to = to.min(samples.len());

        if from >= to {
            return None;
        }

        // Whole blocks of the first level, and the samples outside them.
        let mut first = from.div_ceil(BASE);
        let mut last = to / BASE;

        if first >= last {
            return scan(&samples[from..to]);
        }

        let mut peak = [
            scan(&samples[from..first * BASE]),
            scan(&samples[last * BASE..to]),
        ]
        .into_iter()
        .flatten()
        .reduce(join);

        // Climb the levels, taking the odd block at either end of each.
        for level in &self.levels {
            if first >= last {
                break;
            }

            if first % 2 == 1 {
                peak = Some(peak.map_or(level[first], |p| join(p, level[first])));
                first += 1;
            }

            if last % 2 == 1 {
                last -= 1;
                peak = Some(peak.map_or(level[last], |p| join(p, level[last])));
            }

            first /= 2;
            last /= 2;
        }

        peak
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A channel whose samples are all different: a slow ramp with a fast wobble.
    fn channel(length: usize) -> Vec<f32> {
        (0..length)
            .map(|i| ((i as f32) * 0.37).sin() * 0.5 + (i as f32 / length as f32) - 0.5)
            .collect()
    }

    #[test]
    fn every_stretch_has_the_peak_of_its_samples() {
        let samples = channel(5_000);
        let peaks = Peaks::new(&samples);

        for (from, to) in [
            (0, 5_000),
            (0, 1),
            (63, 65),
            (64, 128),
            (1, 4_999),
            (100, 3_333),
            (4_990, 6_000),
            (127, 2_049),
        ] {
            let end = to.min(samples.len());

            assert_eq!(
                peaks.range(&samples, from, to),
                scan(&samples[from..end]),
                "{from}..{to}"
            );
        }
    }

    #[test]
    fn an_empty_stretch_has_no_peak() {
        let samples = channel(200);
        let peaks = Peaks::new(&samples);

        assert_eq!(peaks.range(&samples, 50, 50), None);
        assert_eq!(peaks.range(&samples, 300, 400), None);
        assert_eq!(Peaks::new(&[]).range(&[], 0, 10), None);
    }

    #[test]
    fn each_level_has_half_the_blocks_of_the_one_before() {
        let peaks = Peaks::new(&channel(BASE * 10));
        let lengths: Vec<usize> = peaks.levels.iter().map(Vec::len).collect();

        assert_eq!(lengths, [10, 5, 3, 2, 1]);
    }
}
