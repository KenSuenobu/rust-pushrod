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

//! # The Performance panel
//!
//! What the running application spends on its frames, which of its widgets repaint, and how much
//! texture memory it holds, over the pane below the editor while **Run ▸ Performance** is on.
//!
//! ```text
//!   PERFORMANCE                                   [x] Flash Repaints [Close]
//!   frame ms  avg 2.1  max 14.8     textures 214 (38.2 MB / 64.0 MB)
//!   last frame: 1 invalidated, 3 repainted
//!   ▁▁▂▁▁▇▁▁▁▂   the longest frame of each tenth of a second, over 10 s
//!   most repainted
//!   clock_label (Text) · 60/s
//!   progress (ProgressBar) · 12/s
//! ```
//!
//! **Flash Repaints** outlines, in the application, every widget that asks to be repainted.  A
//! row of the hot list selects its widget in the [live inspector](super::inspector).
//!
//! ```mermaid
//! flowchart LR
//!     agent[Devtools agent] -->|stats| worker[Worker thread] -->|LiveEvent::Stats| panel[Performance panel]
//!     panel -->|Request::Overlay| worker -->|repaint_overlay| agent
//!     panel -->|a row of the hot list| live[Live tab and inspector]
//! ```

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, size};
use pushrod::layout::{ChildInfo, Layout, LayoutParams, SizeHint};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::sparkline::Sparkline;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

use super::client::Request;
use super::protocol::{Target, WindowStats};
use super::{LiveState, select, show_tab};
use crate::app::ChassisState;
use crate::commands::CommandHost;
use crate::designer::checks_panel;
use crate::editors::table::set_hidden;
use crate::output_panel::{self, OVERLAY};
use crate::workspace;

/// How far back the chart and the hot list look.
pub const HISTORY: Duration = Duration::from_secs(10);

/// The bars of the chart: one for each tenth of a second of [`HISTORY`].
pub const BARS: usize = 100;

/// The most widgets the hot list shows.
pub const HOT_ROWS: usize = 10;

/// The panel's caption.
const CAPTION: &str = "PERFORMANCE";

/// The label of the check box that turns the repaint overlay on.
const FLASH: &str = "Flash Repaints";

/// The height of the row with the caption, the check box, and **Close**, in pixels.
const HEADER_H: u32 = 32;

/// The height of the check box and **Close**, in pixels.
const CONTROL_H: u32 = 24;

/// The width of the check box, in pixels.
const FLASH_W: u32 = 130;

/// The width of **Close**, in pixels.
const CLOSE_W: u32 = 64;

/// The height of each line of figures, in pixels.
const LINE_H: u32 = 18;

/// The height of the chart, in pixels.
const CHART_H: u32 = 32;

/// The space between the panel's parts and its edges, in pixels.
const GAP: u32 = 4;

/// One frame the application drew.
#[derive(Debug, Clone, PartialEq)]
struct Sample {
    /// When it was drawn.
    at: Instant,
    /// The window that drew it.
    window: u64,
    /// How long it took, in microseconds.
    time_us: u64,
    /// The widgets it painted because they asked to be.
    invalidated: Vec<u32>,
    /// How many widgets it painted.
    repainted: u64,
}

/// What the Performance panel shows.
#[derive(Debug, Clone, Default)]
pub struct Performance {
    /// The panel shows.
    showing: bool,
    /// The repaint overlay is on.
    flashing: bool,
    /// The pane was collapsed when the panel opened, so closing it collapses it again.
    collapse_on_close: bool,
    /// When the panel started to measure.
    since: Option<Instant>,
    /// The frames of the last [`HISTORY`], oldest first.
    samples: VecDeque<Sample>,
    /// Each window's textures: how many, their bytes, and the budget.
    textures: BTreeMap<u64, (u64, u64, Option<u64>)>,
    /// The application's Pushrod reports totals only, without its frames.
    totals_only: bool,
    /// The widgets of the hot list's rows.
    rows: Vec<Target>,
}

impl Performance {
    /// Returns whether the panel shows.
    ///
    /// # Returns
    ///
    /// `true` from **Performance** until it is closed or the application ends.
    pub fn is_showing(&self) -> bool {
        self.showing
    }

    /// Returns whether the repaint overlay is on.
    ///
    /// # Returns
    ///
    /// `true` while the application flashes its repainted widgets.
    pub fn is_flashing(&self) -> bool {
        self.flashing
    }

    /// Notes that the application can't flash its repaints, so the check box clears.
    pub(super) fn refuse_overlay(&mut self) {
        self.flashing = false;
    }

    /// Takes the latest statistics, and forgets what is older than [`HISTORY`].
    ///
    /// # Arguments
    ///
    /// * `windows` - Each window's statistics, with the frames drawn since the last ones.
    /// * `now` - The current time.
    pub fn receive(&mut self, windows: &[WindowStats], now: Instant) {
        self.textures = windows
            .iter()
            .map(|w| (w.window, (w.textures, w.texture_bytes, w.texture_budget)))
            .collect();
        self.totals_only = windows.iter().any(|window| window.frames.is_none());

        for window in windows {
            for frame in window.frames.iter().flatten() {
                let age = Duration::from_millis(frame.age_ms);

                if let Some(at) = now.checked_sub(age).filter(|_| age < HISTORY) {
                    self.samples.push_back(Sample {
                        at,
                        window: window.window,
                        time_us: frame.time_us,
                        invalidated: frame.invalidated.clone(),
                        repainted: frame.repainted,
                    });
                }
            }
        }

        self.samples
            .make_contiguous()
            .sort_by_key(|sample| sample.at);

        while self
            .samples
            .front()
            .is_some_and(|sample| now.saturating_duration_since(sample.at) >= HISTORY)
        {
            self.samples.pop_front();
        }
    }

    /// Returns the chart's bars.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    ///
    /// # Returns
    ///
    /// [`BARS`] values, oldest first: the longest frame of each tenth of a second, in
    /// milliseconds, or zero where none was drawn.
    pub fn chart(&self, now: Instant) -> Vec<f64> {
        let mut bars = vec![0.0_f64; BARS];
        let width = HISTORY.as_millis() / BARS as u128;

        for sample in &self.samples {
            let ago = now.saturating_duration_since(sample.at).as_millis() / width;

            if let Ok(ago) = usize::try_from(ago)
                && ago < BARS
            {
                let bar = &mut bars[BARS - 1 - ago];

                *bar = bar.max(sample.time_us as f64 / 1000.0);
            }
        }

        bars
    }

    /// Returns the widgets that asked to be repainted most often.
    ///
    /// # Arguments
    ///
    /// * `now` - The current time.
    ///
    /// # Returns
    ///
    /// Each widget with its repaints a second, the busiest first, over the time measured: at
    /// least a second, and at most [`HISTORY`].
    pub fn hot(&self, now: Instant) -> Vec<(Target, f64)> {
        let mut counts: BTreeMap<Target, u32> = BTreeMap::new();

        for sample in &self.samples {
            for &widget in &sample.invalidated {
                let target = Target {
                    window: sample.window,
                    widget,
                };

                *counts.entry(target).or_default() += 1;
            }
        }

        // The application keeps frames from before the panel opened, which count too.
        let first = [self.since, self.samples.front().map(|sample| sample.at)]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(now);
        let span = now
            .saturating_duration_since(first)
            .clamp(Duration::from_secs(1), HISTORY)
            .as_secs_f64();
        let mut hot: Vec<(Target, f64)> = counts
            .into_iter()
            .map(|(target, count)| (target, f64::from(count) / span))
            .collect();

        hot.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        hot
    }

    /// Returns the line with the frame times and the textures.
    ///
    /// # Returns
    ///
    /// Such as `frame ms  avg 2.1  max 14.8     textures 214 (38.2 MB / 64.0 MB)`.
    pub fn figures(&self) -> String {
        let times = self.samples.iter().map(|sample| sample.time_us);
        let average = times.clone().sum::<u64>() as f64 / self.samples.len().max(1) as f64;
        let count: u64 = self.textures.values().map(|t| t.0).sum();
        let bytes: u64 = self.textures.values().map(|t| t.1).sum();
        // Each window has its own budget; without one in every window there is no total.
        let budget: Option<u64> = self.textures.values().map(|t| t.2).sum();
        let budget = budget
            .filter(|_| !self.textures.is_empty())
            .map(|budget| format!(" / {}", megabytes(budget)))
            .unwrap_or_default();

        format!(
            "frame ms  avg {:.1}  max {:.1}     textures {count} ({}{budget})",
            average / 1000.0,
            times.max().unwrap_or(0) as f64 / 1000.0,
            megabytes(bytes),
        )
    }

    /// Returns the line with the last frame's widgets.
    ///
    /// # Returns
    ///
    /// Such as `last frame: 1 invalidated, 3 repainted`, or why there are no frames.
    pub fn last_frame(&self) -> String {
        if self.totals_only {
            return "No frames: update pushrod in the application's Cargo.toml".to_string();
        }

        match self.samples.back() {
            Some(sample) => format!(
                "last frame: {} invalidated, {} repainted",
                sample.invalidated.len(),
                sample.repainted
            ),
            None => "No frame in the last 10 s".to_string(),
        }
    }
}

/// Returns a size in megabytes, such as `38.2 MB`.
fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / f64::from(1 << 20))
}

/// Returns a rate as the hot list writes it: whole from 10 a second, one decimal below.
fn rate(per_second: f64) -> String {
    if per_second >= 10.0 {
        format!("{per_second:.0}/s")
    } else {
        format!("{per_second:.1}/s")
    }
}

/// The IDs of the panel's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerformanceIds {
    /// The panel that holds the rest.
    pub root: WidgetId,
    /// The **Flash Repaints** check box.
    pub flash: WidgetId,
    /// The **Close** button.
    pub close: WidgetId,
    /// The frame times and textures.
    pub figures: WidgetId,
    /// The last frame's widgets.
    pub last: WidgetId,
    /// The chart of frame times.
    pub chart: WidgetId,
    /// The widgets that repaint most.
    pub hot: WidgetId,
}

/// The panel's layout: the caption, the check box, and **Close** in a row, then the two lines of
/// figures, the chart, and the hot list.
#[derive(Debug)]
struct PanelLayout;

impl Layout for PanelLayout {
    /// Measures the panel: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The panel's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Places the panel's parts.
    ///
    /// # Arguments
    ///
    /// * `children` - The caption, check box, **Close**, figures, last frame, chart, and list.
    /// * `bounds` - The panel's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let (inset_x, inset_y) = workspace::CAPTION_INSET;
        let x = bounds.x + inset_x;
        let inner = bounds.w.saturating_sub(2 * inset_x as u32);
        let close_x = bounds.w.saturating_sub(CLOSE_W + GAP);
        let flash_x = close_x.saturating_sub(FLASH_W + GAP);
        let top = bounds.y + HEADER_H as i32;
        let chart_y = top + 2 * LINE_H as i32;
        let list_y = chart_y + (CHART_H + GAP) as i32;
        let list_h = bounds.h.saturating_sub((list_y - bounds.y) as u32);

        [
            Rect::new(
                x,
                bounds.y + inset_y,
                flash_x.saturating_sub(2 * inset_x as u32),
                workspace::CAPTION_H,
            ),
            Rect::new(
                bounds.x + flash_x as i32,
                bounds.y + GAP as i32,
                FLASH_W,
                CONTROL_H,
            ),
            Rect::new(
                bounds.x + close_x as i32,
                bounds.y + GAP as i32,
                CLOSE_W,
                CONTROL_H,
            ),
            Rect::new(x, top, inner, LINE_H),
            Rect::new(x, top + LINE_H as i32, inner, LINE_H),
            Rect::new(x, chart_y, inner, CHART_H),
            Rect::new(bounds.x, list_y, bounds.w, list_h),
        ]
        .into_iter()
        .take(children.len())
        .collect()
    }
}

/// Adds the panel to the pane below the editor, hidden.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The output pane.
///
/// # Returns
///
/// The panel's widgets.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> PerformanceIds {
    let mut panel = Panel::new().size(workspace::EDITOR_MIN, workspace::OUTPUT_MIN);

    panel.set_color(workspace::PANE_COLOR);
    panel.set_hidden(true);
    panel.set_layout(Box::new(PanelLayout));
    panel.set_layout_params(LayoutParams {
        stretch: OVERLAY,
        ..LayoutParams::default()
    });

    let root = engine.add_child_widget(pane, panel);
    let text = |content: &str, caption: bool| {
        let mut text = Text::new(content).size(workspace::EDITOR_MIN, LINE_H);

        if caption {
            text = text
                .font(Font::default().with_size(workspace::CAPTION_SIZE))
                .font_color(workspace::CAPTION_COLOR);
        }

        text.set_color(workspace::PANE_COLOR);
        text
    };

    engine.add_child_widget(root, text(CAPTION, true));

    let mut flash = CheckBox::new(FLASH).size(FLASH_W, CONTROL_H);

    flash.set_color(workspace::PANE_COLOR);

    PerformanceIds {
        root,
        flash: engine.add_child_widget(root, flash),
        close: engine.add_child_widget(root, Button::new("Close").size(CLOSE_W, CONTROL_H)),
        figures: engine.add_child_widget(root, text("", false)),
        last: engine.add_child_widget(root, text("", false)),
        chart: engine.add_child_widget(
            root,
            Sparkline::new([])
                .bars(true)
                .size(workspace::EDITOR_MIN, CHART_H),
        ),
        hot: engine.add_child_widget(
            root,
            ListView::new(VecModel::default()).size(workspace::EDITOR_MIN, workspace::OUTPUT_MIN),
        ),
    }
}

/// Runs **Performance**: opens the panel over the pane below the editor and starts to measure,
/// or closes it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn toggle(state: &mut ChassisState, host: &mut impl CommandHost) {
    if state.live.performance.showing {
        close(state, host);
    } else if state.live.app().is_some() {
        // The pane's other panels give way; one that opened the pane collapses it first.
        crate::search::close(state, host);
        checks_panel::close(state, host);

        let pane_was_open = output_panel::visible(host.widgets(), &state.ids.workspace);

        output_panel::show(host.widgets(), &state.ids.workspace, true);
        state.live.performance = Performance {
            showing: true,
            collapse_on_close: !pane_was_open,
            since: Some(Instant::now()),
            ..Performance::default()
        };
        state.live.ask(Request::Measure(true));
        show(host.widgets(), &state.ids.performance, &state.live);
    }
}

/// Closes the panel, if it shows, and collapses the pane again if it was collapsed when the
/// panel opened.  It stops measuring, and the repaint overlay goes off.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn close(state: &mut ChassisState, host: &mut impl CommandHost) {
    let collapse = state.live.performance.collapse_on_close;

    hide(state, host.widgets());

    if collapse {
        output_panel::show(host.widgets(), &state.ids.workspace, false);
    }
}

/// Closes the panel so that the output shows, as **Toggle Output** does; the pane itself is left
/// as it is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub fn hide(state: &mut ChassisState, cache: &mut WidgetCache) {
    if !state.live.performance.showing {
        return;
    }

    if state.live.performance.flashing {
        state.live.ask(Request::Overlay(false));
    }

    state.live.ask(Request::Measure(false));
    state.live.performance = Performance::default();
    show(cache, &state.ids.performance, &state.live);
}

/// Brings the panel up to date with the state.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The panel's widgets.
/// * `live` - The running application.
pub fn show(cache: &mut WidgetCache, ids: &PerformanceIds, live: &LiveState) {
    let performance = &live.performance;

    set_hidden(cache, ids.root, !performance.showing);

    if let Some(flash) = cache.get_as_mut::<CheckBox>(ids.flash)
        && flash.is_checked() != performance.flashing
    {
        flash.set_checked(performance.flashing);
    }

    if !performance.showing {
        return;
    }

    for (id, line) in [
        (ids.figures, performance.figures()),
        (ids.last, performance.last_frame()),
    ] {
        if let Some(text) = cache.get_as_mut::<Text>(id)
            && text.get_text() != line
        {
            text.set_text(line);
        }
    }

    let bars = performance.chart(Instant::now());

    if let Some(chart) = cache.get_as_mut::<Sparkline>(ids.chart)
        && chart.get_values() != bars
    {
        let longest = bars.iter().copied().fold(1.0, f64::max);

        chart.set_range(Some((0.0, longest)));
        chart.set_values(bars);
    }
}

/// Lists the widgets that repaint most, by the names the application's tree gives them.  One the
/// application no longer has is left out.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show_hot(cache: &mut WidgetCache, state: &mut ChassisState) {
    let (rows, items): (Vec<Target>, Vec<String>) = state
        .live
        .performance
        .hot(Instant::now())
        .into_iter()
        .filter_map(|(target, per_second)| {
            let label = state.live.node(target)?.label();

            Some((target, format!("{label} · {}", rate(per_second))))
        })
        .take(HOT_ROWS)
        .unzip();

    state.live.performance.rows = rows;
    crate::inspector::events::set_items(cache, state.ids.performance.hot, items);
}

/// Connects the check box, **Close**, and the hot list.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The panel's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: PerformanceIds) {
    engine.on_toggle(ids.flash, |state: &mut ChassisState, _ui, on| {
        state.live.performance.flashing = on;
        state.live.ask(Request::Overlay(on));
    });
    engine.on_click(ids.close, |state: &mut ChassisState, ui| close(state, ui));
    engine.on_selection_change(ids.hot, move |state: &mut ChassisState, ui| {
        let row = ui
            .widgets()
            .get_as::<ListView>(ids.hot)
            .and_then(|list| list.selected_rows().first().copied());
        let Some(&target) = row.and_then(|row| state.live.performance.rows.get(row)) else {
            return;
        };

        // So the same row can be clicked again.
        if let Some(list) = ui.widgets().get_as_mut::<ListView>(ids.hot) {
            list.clear_selection();
        }

        show_tab(state, ui, true);
        select(state, ui, Some(target));
    });
}

#[cfg(test)]
mod tests {
    use super::super::protocol::Frame;
    use super::*;

    /// A frame drawn some time ago.
    fn frame(age_ms: u64, time_us: u64, invalidated: &[u32]) -> Frame {
        Frame {
            number: 1,
            age_ms,
            time_us,
            invalidated: invalidated.to_vec(),
            repainted: invalidated.len() as u64 + 1,
        }
    }

    /// The statistics of one window.
    fn stats(frames: Option<Vec<Frame>>) -> WindowStats {
        WindowStats {
            window: 1,
            textures: 214,
            texture_bytes: 40 << 20,
            texture_budget: Some(64 << 20),
            frames,
        }
    }

    #[test]
    fn frames_are_charted_counted_and_forgotten_after_ten_seconds() {
        let now = Instant::now() + HISTORY;
        let mut performance = Performance {
            since: now.checked_sub(Duration::from_secs(2)),
            ..Performance::default()
        };

        performance.receive(
            &[stats(Some(vec![
                frame(20_000, 90_000, &[9]),
                frame(1_050, 14_800, &[3, 4]),
                frame(20, 2_000, &[3]),
            ]))],
            now,
        );

        let chart = performance.chart(now);

        assert_eq!(chart.len(), BARS);
        assert_eq!(chart[BARS - 1], 2.0);
        assert_eq!(chart[BARS - 11], 14.8);
        assert_eq!(chart.iter().filter(|&&bar| bar > 0.0).count(), 2);
        assert_eq!(
            performance.figures(),
            "frame ms  avg 8.4  max 14.8     textures 214 (40.0 MB / 64.0 MB)"
        );
        assert_eq!(
            performance.last_frame(),
            "last frame: 1 invalidated, 2 repainted"
        );

        let target = |widget| Target { window: 1, widget };

        assert_eq!(performance.hot(now), [(target(3), 1.0), (target(4), 0.5)]);

        performance.receive(&[stats(Some(Vec::new()))], now + HISTORY);
        assert!(performance.hot(now + HISTORY).is_empty());
        assert_eq!(performance.last_frame(), "No frame in the last 10 s");
    }

    #[test]
    fn an_older_pushrod_and_an_unlimited_budget_are_said_so() {
        let mut performance = Performance::default();
        let mut old = stats(None);

        old.texture_budget = None;
        performance.receive(&[old], Instant::now());

        assert!(performance.last_frame().contains("update pushrod"));
        assert!(performance.figures().ends_with("textures 214 (40.0 MB)"));
    }

    #[test]
    fn rates_lose_their_decimal_from_ten_a_second() {
        assert_eq!(rate(60.0), "60/s");
        assert_eq!(rate(0.5), "0.5/s");
    }
}
