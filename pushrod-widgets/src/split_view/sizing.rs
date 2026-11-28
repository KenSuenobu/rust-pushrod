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

//! How a split view sizes its panes: moving a divider, collapsing and restoring a pane, and
//! sharing out space when the split view grows or shrinks.  Nothing here touches a widget, so it
//! can be tested on its own.  Sizes are lengths along the split: widths when the panes sit side
//! by side, heights when they are stacked.

/// What an application asks of one pane: its starting size and the limits dragging respects.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::split_view::sizing::Pane;
///
/// // A sidebar that starts 140 pixels wide, never narrower than 80, and can be collapsed.
/// let sidebar = Pane::new(140).min(80).collapsible();
///
/// assert_eq!(sidebar.min_size(), 80);
/// assert!(sidebar.is_collapsible());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pane {
    size: u32,
    min: u32,
    max: Option<u32>,
    stretch: u32,
    collapsible: bool,
}

impl Pane {
    /// Creates a pane that starts at a size, with no minimum, no maximum, a stretch factor of
    /// `0`, and cannot be collapsed.
    ///
    /// # Arguments
    ///
    /// * `size` - The starting size, in pixels.
    ///
    /// # Returns
    ///
    /// The new `Pane`.
    pub fn new(size: u32) -> Self {
        Self {
            size,
            min: 0,
            max: None,
            stretch: 0,
            collapsible: false,
        }
    }

    /// Sets the smallest size dragging or resizing may give the pane.
    ///
    /// # Arguments
    ///
    /// * `min` - The minimum, in pixels.
    ///
    /// # Returns
    ///
    /// The pane, for chaining.
    #[must_use]
    pub fn min(mut self, min: u32) -> Self {
        self.min = min;
        self
    }

    /// Sets the largest size dragging or resizing may give the pane.  A maximum below the
    /// minimum is raised to the minimum.
    ///
    /// # Arguments
    ///
    /// * `max` - The maximum, in pixels.
    ///
    /// # Returns
    ///
    /// The pane, for chaining.
    #[must_use]
    pub fn max(mut self, max: u32) -> Self {
        self.max = Some(max);
        self
    }

    /// Sets the pane's share of the space gained or lost when the split view is resized.  A
    /// pane with `2` gets twice what a pane with `1` gets; `0` keeps its size while others can
    /// change.  When every pane has `0`, the last pane takes all of it.
    ///
    /// # Arguments
    ///
    /// * `stretch` - The stretch factor.
    ///
    /// # Returns
    ///
    /// The pane, for chaining.
    #[must_use]
    pub fn stretch(mut self, stretch: u32) -> Self {
        self.stretch = stretch;
        self
    }

    /// Lets a double-click on a divider next to the pane collapse it to nothing (when it is the
    /// smaller of the two neighbors), and a second double-click restore it.
    ///
    /// # Returns
    ///
    /// The pane, for chaining.
    #[must_use]
    pub fn collapsible(mut self) -> Self {
        self.collapsible = true;
        self
    }

    /// Returns the starting size.
    ///
    /// # Returns
    ///
    /// The size, in pixels.
    pub fn initial_size(&self) -> u32 {
        self.size
    }

    /// Returns the minimum size.
    ///
    /// # Returns
    ///
    /// The minimum, in pixels.
    pub fn min_size(&self) -> u32 {
        self.min
    }

    /// Returns the maximum size, never below the minimum.
    ///
    /// # Returns
    ///
    /// The maximum, or `None` for no limit.
    pub fn max_size(&self) -> Option<u32> {
        self.max.map(|max| max.max(self.min))
    }

    /// Returns the stretch factor.
    ///
    /// # Returns
    ///
    /// The factor.
    pub fn stretch_factor(&self) -> u32 {
        self.stretch
    }

    /// Returns whether a double-click can collapse the pane.
    ///
    /// # Returns
    ///
    /// `true` if it is collapsible.
    pub fn is_collapsible(&self) -> bool {
        self.collapsible
    }
}

/// A pane's current state: what was asked, its size now, and the size to restore if it is
/// collapsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneState {
    /// What the application asked for.
    pub pane: Pane,
    /// The size now, in pixels; `0` while collapsed.
    pub size: u32,
    /// The size before collapsing, while the pane is collapsed.
    pub collapsed: Option<u32>,
}

impl PaneState {
    /// Starts a pane at its initial size, within its limits.
    ///
    /// # Arguments
    ///
    /// * `pane` - What the application asked for.
    ///
    /// # Returns
    ///
    /// The pane's state.
    pub fn new(pane: Pane) -> Self {
        let mut state = Self {
            pane,
            size: 0,
            collapsed: None,
        };

        state.size = state.clamp(i64::from(pane.size));
        state
    }

    /// Returns the sizes the pane may have now: `0` to `0` while collapsed.
    ///
    /// # Returns
    ///
    /// The smallest and largest size.
    pub fn limits(&self) -> (u32, u32) {
        if self.collapsed.is_some() {
            (0, 0)
        } else {
            (self.pane.min, self.pane.max_size().unwrap_or(u32::MAX))
        }
    }

    /// Clamps a wanted size to the pane's limits.
    ///
    /// # Arguments
    ///
    /// * `wanted` - The wanted size; may be negative or too large.
    ///
    /// # Returns
    ///
    /// The nearest allowed size.
    fn clamp(&self, wanted: i64) -> u32 {
        let (min, max) = self.limits();

        wanted.clamp(i64::from(min), i64::from(max)) as u32
    }
}

/// Shares a change in space among the panes by stretch factor, keeping each within its limits.
///
/// Panes with a stretch factor share the change in proportion to their factors; when none has
/// one, the last pane that is not collapsed takes it.  A pane that reaches a limit drops out and
/// the rest is shared again among the others.  When the stretching panes cannot take all of it,
/// the other panes take what is left, last pane first.
///
/// # Arguments
///
/// * `panes` - The panes, changed in place.
/// * `delta` - The space gained (positive) or lost (negative), in pixels.
///
/// # Returns
///
/// The part of `delta` no pane could take (`0` when it all fit).
pub fn distribute(panes: &mut [PaneState], delta: i64) -> i64 {
    let mut left = share(panes, delta, &weights(panes));

    // The others take what the stretching panes could not, the last pane first.
    for pane in panes.iter_mut().rev() {
        if left == 0 {
            break;
        }

        let before = pane.size;

        pane.size = pane.clamp(i64::from(pane.size) + left);
        left -= i64::from(pane.size) - i64::from(before);
    }

    left
}

/// Returns each pane's stretch weight: its factor, or `1` for the last open pane when no pane
/// has a factor; `0` for a collapsed pane.
///
/// # Arguments
///
/// * `panes` - The panes.
///
/// # Returns
///
/// One weight per pane.
fn weights(panes: &[PaneState]) -> Vec<u32> {
    let open = |p: &PaneState| p.collapsed.is_none();
    let mut weights: Vec<u32> = panes
        .iter()
        .map(|p| if open(p) { p.pane.stretch } else { 0 })
        .collect();

    if weights.iter().all(|w| *w == 0)
        && let Some(last) = panes.iter().rposition(open)
    {
        weights[last] = 1;
    }

    weights
}

/// Shares `delta` in proportion to `weights`, repeating while some pane can still change.
///
/// # Arguments
///
/// * `panes` - The panes, changed in place.
/// * `delta` - The space to share, in pixels.
/// * `weights` - Each pane's weight; `0` takes nothing.
///
/// # Returns
///
/// What could not be shared.
fn share(panes: &mut [PaneState], mut delta: i64, weights: &[u32]) -> i64 {
    while delta != 0 {
        let growing = delta > 0;
        let takers: Vec<usize> = (0..panes.len())
            .filter(|&i| {
                let (min, max) = panes[i].limits();

                weights[i] > 0
                    && if growing {
                        panes[i].size < max
                    } else {
                        panes[i].size > min
                    }
            })
            .collect();
        let total: i64 = takers.iter().map(|&i| i64::from(weights[i])).sum();

        if total == 0 {
            break;
        }

        let (mut offered, mut moved) = (0, 0);

        for (n, &i) in takers.iter().enumerate() {
            // The last taker gets the remainder, so integer division loses nothing.
            let part = if n + 1 == takers.len() {
                delta - offered
            } else {
                delta * i64::from(weights[i]) / total
            };
            let before = panes[i].size;

            offered += part;
            panes[i].size = panes[i].clamp(i64::from(before) + part);
            moved += i64::from(panes[i].size) - i64::from(before);
        }

        // What a pane at its limit could not take is shared again among the others.
        delta -= moved;

        if moved == 0 {
            break;
        }
    }

    delta
}

/// Moves the divider between pane `divider` and the pane after it so that the first pane gets
/// a wanted size, as near as both panes' limits allow.  The two panes share the space they had;
/// no other pane changes.  A collapsed neighbor keeps its size of `0`, so the divider stays put.
///
/// # Arguments
///
/// * `panes` - The panes, changed in place.
/// * `divider` - The divider's index: `0` sits between the first two panes.
/// * `wanted` - The size wanted for the pane before the divider; may be negative or too large.
///
/// # Returns
///
/// `true` if the divider moved.
pub fn move_divider(panes: &mut [PaneState], divider: usize, wanted: i64) -> bool {
    if divider + 1 >= panes.len() {
        return false;
    }

    let (a, b) = (panes[divider], panes[divider + 1]);
    let pair = i64::from(a.size) + i64::from(b.size);
    let (a_min, a_max) = a.limits();
    let (b_min, b_max) = b.limits();
    // The first pane's range, given that the second must keep within its own.
    let low = i64::from(a_min).max(pair - i64::from(b_max));
    let high = i64::from(a_max).min(pair - i64::from(b_min));

    if low > high {
        return false;
    }

    let size = wanted.clamp(low, high);

    if size == i64::from(a.size) {
        return false;
    }

    panes[divider].size = size as u32;
    panes[divider + 1].size = (pair - size) as u32;
    true
}

/// Collapses or restores a pane next to a divider, as a double-click on the divider does.
///
/// If either neighbor is collapsed, it is restored to its earlier size, taken from the other
/// neighbor as far as that one's minimum allows.  Otherwise the smaller neighbor (the first
/// when they are equal) is collapsed if it is collapsible, and the other neighbor takes its
/// space as far as its maximum allows; any space left over is shared with [`distribute`].
///
/// # Arguments
///
/// * `panes` - The panes, changed in place.
/// * `divider` - The divider's index.
///
/// # Returns
///
/// `true` if a pane was collapsed or restored.
pub fn toggle_collapse(panes: &mut [PaneState], divider: usize) -> bool {
    if divider + 1 >= panes.len() {
        return false;
    }

    let (first, second) = (divider, divider + 1);

    if let Some(index) = [first, second]
        .into_iter()
        .find(|&i| panes[i].collapsed.is_some())
    {
        let other = if index == first { second } else { first };
        let saved = panes[index].collapsed.take().unwrap_or(0);
        let wanted = panes[index].clamp(i64::from(saved));
        let spare = i64::from(panes[other].size) - i64::from(panes[other].limits().0);
        let given = i64::from(wanted).min(spare.max(0));

        panes[index].size = given as u32;
        panes[other].size -= given as u32;
        return true;
    }

    let smaller = if panes[second].size < panes[first].size {
        second
    } else {
        first
    };
    let other = if smaller == first { second } else { first };

    if !panes[smaller].pane.collapsible {
        return false;
    }

    let freed = panes[smaller].size;

    panes[smaller].collapsed = Some(freed);
    panes[smaller].size = 0;

    let before = panes[other].size;

    panes[other].size = panes[other].clamp(i64::from(before) + i64::from(freed));

    let left = i64::from(freed) - i64::from(panes[other].size - before);

    distribute(panes, left);
    true
}

/// Returns where each divider starts along the split, measured from the start of the first
/// pane.
///
/// # Arguments
///
/// * `panes` - The panes.
/// * `thickness` - Each divider's thickness, in pixels.
///
/// # Returns
///
/// One position per divider (one fewer than the panes).
pub fn positions(panes: &[PaneState], thickness: u32) -> Vec<i32> {
    let mut at = 0i64;

    panes
        .iter()
        .take(panes.len().saturating_sub(1))
        .map(|pane| {
            at += i64::from(pane.size);

            let position = at as i32;

            at += i64::from(thickness);
            position
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panes(list: &[Pane]) -> Vec<PaneState> {
        list.iter().copied().map(PaneState::new).collect()
    }

    fn sizes(panes: &[PaneState]) -> Vec<u32> {
        panes.iter().map(|p| p.size).collect()
    }

    #[test]
    fn the_last_pane_takes_extra_space_by_default() {
        let mut p = panes(&[Pane::new(100), Pane::new(200)]);

        assert_eq!(distribute(&mut p, 50), 0);
        assert_eq!(sizes(&p), [100, 250]);
        assert_eq!(distribute(&mut p, -100), 0);
        assert_eq!(sizes(&p), [100, 150]);
    }

    #[test]
    fn space_is_shared_by_stretch_factor() {
        let mut p = panes(&[
            Pane::new(100).stretch(1),
            Pane::new(100),
            Pane::new(100).stretch(2),
        ]);

        assert_eq!(distribute(&mut p, 90), 0);
        assert_eq!(sizes(&p), [130, 100, 160]);
    }

    #[test]
    fn a_pane_at_its_limit_passes_the_rest_on() {
        let mut p = panes(&[
            Pane::new(100).stretch(1).max(110),
            Pane::new(100).stretch(1),
        ]);

        assert_eq!(distribute(&mut p, 40), 0);
        assert_eq!(sizes(&p), [110, 130]);

        // Shrinking stops at the minimums; then the other panes give way, last first.
        let mut p = panes(&[Pane::new(100).min(90), Pane::new(100).min(60).stretch(1)]);

        assert_eq!(
            distribute(&mut p, -60),
            -10,
            "ten pixels below both minimums"
        );
        assert_eq!(sizes(&p), [90, 60]);
        assert_eq!(distribute(&mut p, -500), -500);
    }

    #[test]
    fn a_divider_moves_within_both_neighbors_limits() {
        let mut p = panes(&[Pane::new(140).min(80), Pane::new(300).min(100).max(320)]);

        assert!(move_divider(&mut p, 0, 220));
        assert_eq!(sizes(&p), [220, 220]);
        assert!(move_divider(&mut p, 0, 0));
        assert_eq!(sizes(&p), [120, 320], "the second pane's maximum stops it");
        assert!(move_divider(&mut p, 0, 9999));
        assert_eq!(sizes(&p), [340, 100]);
        assert!(!move_divider(&mut p, 0, 400), "already at the limit");
        assert!(!move_divider(&mut p, 1, 10), "no such divider");
    }

    #[test]
    fn only_the_two_neighbors_change() {
        let mut p = panes(&[Pane::new(100), Pane::new(100), Pane::new(100)]);

        assert!(move_divider(&mut p, 1, 40));
        assert_eq!(sizes(&p), [100, 40, 160]);
    }

    #[test]
    fn the_smaller_collapsible_neighbor_collapses_and_comes_back() {
        let mut p = panes(&[Pane::new(140).collapsible(), Pane::new(300)]);

        assert!(toggle_collapse(&mut p, 0));
        assert_eq!(sizes(&p), [0, 440]);
        assert_eq!(p[0].collapsed, Some(140));
        assert!(!move_divider(&mut p, 0, 100), "a collapsed pane stays shut");

        assert!(toggle_collapse(&mut p, 0));
        assert_eq!(sizes(&p), [140, 300]);
        assert_eq!(p[0].collapsed, None);
    }

    #[test]
    fn a_larger_or_fixed_pane_does_not_collapse() {
        let mut p = panes(&[Pane::new(300).collapsible(), Pane::new(140)]);

        assert!(
            !toggle_collapse(&mut p, 0),
            "the smaller pane is not collapsible"
        );
        assert_eq!(sizes(&p), [300, 140]);
    }

    #[test]
    fn collapsing_respects_the_other_neighbors_maximum() {
        let mut p = panes(&[
            Pane::new(100).collapsible(),
            Pane::new(200).max(250),
            Pane::new(100),
        ]);

        assert!(toggle_collapse(&mut p, 0));
        assert_eq!(sizes(&p), [0, 250, 150]);
    }

    #[test]
    fn restoring_takes_only_what_the_other_can_spare() {
        let mut p = panes(&[Pane::new(140).collapsible(), Pane::new(300).min(250)]);

        assert!(toggle_collapse(&mut p, 0));
        assert!(toggle_collapse(&mut p, 0));
        assert_eq!(sizes(&p), [140, 300]);

        p[0].collapsed = Some(140);
        p[0].size = 0;
        p[1].size = 300;
        assert!(toggle_collapse(&mut p, 0));
        assert_eq!(sizes(&p), [50, 250]);
    }

    #[test]
    fn a_collapsed_pane_takes_no_share_of_resizing() {
        let mut p = panes(&[Pane::new(100).collapsible().stretch(1), Pane::new(300)]);

        assert!(toggle_collapse(&mut p, 0));
        assert_eq!(distribute(&mut p, 40), 0);
        assert_eq!(sizes(&p), [0, 440]);
    }

    #[test]
    fn positions_count_the_dividers() {
        let p = panes(&[Pane::new(140), Pane::new(100), Pane::new(50)]);

        assert_eq!(positions(&p, 6), [140, 246]);
        assert!(positions(&[], 6).is_empty());
    }

    #[test]
    fn limits_and_starting_size() {
        let pane = Pane::new(10).min(50).max(20);

        assert_eq!(
            pane.max_size(),
            Some(50),
            "a maximum below the minimum is raised"
        );
        assert_eq!(PaneState::new(pane).size, 50);
        assert_eq!(pane.initial_size(), 10);
        assert_eq!(pane.stretch_factor(), 0);
        assert!(!pane.is_collapsible());
    }
}
