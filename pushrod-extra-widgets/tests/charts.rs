// Charts tests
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

//! Drives a chart and a donut chart in an engine with the pointer, and checks what they draw,
//! their tooltips and events, how fast a long series draws, the PNG export, and what a screen
//! reader is told.

use std::time::{Duration, Instant};

use pushrod::accessibility::Role;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::image::Image;
use pushrod::input::{InputEvent, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::charts::{
    AreaSeries, BarSeries, Chart, ChartCallbacks, DonutChart, Fill, LineSeries, Marker, Series,
};
use pushrod_widgets::tooltip::{Tooltip, TooltipExt};

/// The mockup's months.
const MONTHS: [&str; 6] = ["Jun", "Jul", "Aug", "Sep", "Oct", "Nov"];

/// The mockup's first series.
const ORDERS: [f64; 6] = [12.0, 18.0, 15.0, 24.0, 30.0, 27.0];

/// The mockup's second series.
const RETURNS: [f64; 6] = [8.0, 10.0, 14.0, 13.0, 19.0, 22.0];

/// The mockup's dark gray.
const DARK: [u8; 4] = [90, 90, 90, 255];

/// The mockup's light gray.
const LIGHT: [u8; 4] = [200, 200, 200, 255];

/// Black, as a pixel.
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// White, as a pixel.
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// What the callbacks reported.
#[derive(Default)]
struct Log {
    /// From `on_point_click`: the series and index.
    clicks: Vec<(usize, usize)>,
    /// From `on_point_hover`: the series and index.
    hovers: Vec<(usize, usize)>,
    /// From `on_slice_click`: the slice.
    slices: Vec<usize>,
}

/// A window with tooltips on and one widget at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
    tip: WidgetId,
    now: Instant,
}

impl Fixture {
    /// Builds the window around a chart or a donut chart, and hears all three callbacks.
    fn new(mut widget: impl Widget + 'static) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 30);
        let tip = engine.enable_tooltips().unwrap();

        widget.set_origin(point(10, 10));

        let id = engine.add_widget(widget);

        engine.on_point_click(id, |log: &mut Log, _ui, _id, series, index| {
            log.clicks.push((series, index));
        });
        engine.on_point_hover(id, |log: &mut Log, _ui, _id, series, index| {
            log.hovers.push((series, index));
        });
        engine.on_slice_click(id, |log: &mut Log, _ui, _id, index| log.slices.push(index));

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::default(),
            id,
            tip,
            now: Instant::now(),
        };

        fixture.wait(0);
        fixture
    }

    /// Lets time pass, delivers what is queued, and draws a frame.
    fn wait(&mut self, millis: u64) {
        self.now += Duration::from_millis(millis);
        self.engine.advance(self.now, &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(self.now, &mut self.log);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.wait(0);
    }

    /// Moves the pointer to a point of the widget.
    fn hover(&mut self, at: Point) {
        self.send(InputEvent::MouseMove {
            position: point(at.x + 10, at.y + 10),
        });
    }

    /// Clicks the left button at a point of the widget.
    fn click(&mut self, at: Point) {
        let position = point(at.x + 10, at.y + 10);

        self.hover(at);
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Returns the widget's own tooltip text.
    fn tooltip(&mut self) -> String {
        let id = self.id;

        self.engine.widgets().get(id).unwrap().tooltip().to_string()
    }

    /// Returns the text in the tooltip box on screen, if one is.
    fn shown_tip(&mut self) -> Option<String> {
        let tip = self.tip;
        let cache = self.engine.widgets();

        cache.tooltip_owner()?;
        cache.get_as::<Tooltip>(tip).map(|t| t.text().to_string())
    }

    /// Renders the widget as the window shows it.
    fn render(&mut self) -> Image {
        let id = self.id;

        self.engine
            .render_to_image(&mut self.backend, id, 1.0)
            .unwrap()
    }
}

/// The mockup's line chart.
fn line_chart() -> Chart {
    Chart::new()
        .categories(MONTHS)
        .series(LineSeries::new("orders", ORDERS))
        .series(LineSeries::new("returns", RETURNS))
}

/// The mockup's bar chart.
fn bar_chart() -> Chart {
    Chart::new()
        .categories(MONTHS)
        .series(BarSeries::new("orders", ORDERS))
        .series(BarSeries::new("returns", RETURNS))
}

/// The mockup's donut chart.
fn donut() -> DonutChart {
    DonutChart::new()
        .slice("Hardware", 45.0)
        .slice("Software", 30.0)
        .slice("Support", 25.0)
}

/// Returns where the mockup draws a value: month `index` (from 0), `value` on the axis from 0
/// to 30.
fn spot(index: i32, value: i32) -> Point {
    point(62 + 45 * index, 170 - 5 * value)
}

/// Returns what a widget paints.
fn calls(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    widget.paint(&mut painter);
    painter.calls
}

/// Returns the texts a widget draws, in order.
fn texts(widget: &dyn Widget) -> Vec<String> {
    calls(widget)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn a_line_chart_has_the_mockups_axes_labels_and_gridlines() {
    let chart = line_chart();
    let drawn = calls(&chart);
    let grid: Vec<i32> = drawn
        .iter()
        .filter_map(|call| match call {
            PaintCall::FillRect(area, color) if *color == Color::RGB(200, 200, 200) => Some(area.y),
            _ => None,
        })
        .collect();

    assert_eq!(chart.get_size(), size(330, 210));
    assert_eq!(grid, [170, 120, 70, 20]);
    assert_eq!(
        texts(&chart),
        [
            "0", "10", "20", "30", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov"
        ]
    );
    // The value axis and the category axis.
    assert!(drawn.contains(&PaintCall::FillRect(
        pushrod::geometry::Rect::new(40, 20, 1, 151),
        Color::BLACK
    )));
    assert!(drawn.contains(&PaintCall::FillRect(
        pushrod::geometry::Rect::new(40, 170, 270, 1),
        Color::BLACK
    )));
}

#[test]
fn two_lines_of_one_color_are_told_apart_by_their_markers() {
    let chart = Chart::new()
        .categories(MONTHS)
        .series(LineSeries::new("orders", ORDERS).color(Color::BLACK))
        .series(LineSeries::new("returns", RETURNS).color(Color::BLACK));
    let mut fixture = Fixture::new(chart);
    let image = fixture.render();
    let pixel = |at: Point| image.pixel(at.x as u32, at.y as u32).unwrap();

    // June: a filled dot on 12 orders, a hollow square on 8 returns.
    assert_eq!(pixel(spot(0, 12)), BLACK);
    assert_eq!(pixel(spot(0, 8)), WHITE);
    assert_eq!(pixel(point(spot(0, 8).x - 3, spot(0, 8).y)), BLACK);
    // The corner of the square is drawn; the dot has none.
    assert_eq!(pixel(point(spot(0, 8).x - 3, spot(0, 8).y + 3)), BLACK);
    assert_eq!(pixel(point(spot(0, 12).x - 3, spot(0, 12).y - 3)), WHITE);
}

#[test]
fn bars_and_slices_are_told_apart_by_their_fills() {
    let mut bars = Fixture::new(bar_chart());
    let image = bars.render();

    // June: orders are dark with a black outline, returns hollow with one.
    assert_eq!(image.pixel(53, 140), Some(DARK));
    assert_eq!(image.pixel(45, 140), Some(BLACK));
    assert_eq!(image.pixel(70, 150), Some(WHITE));
    assert_eq!(image.pixel(62, 150), Some(BLACK));

    let mut slices = Fixture::new(donut());
    let image = slices.render();

    assert_eq!(image.pixel(150, 50), Some(BLACK));
    assert_eq!(image.pixel(90, 180), Some(DARK));
    assert_eq!(image.pixel(40, 80), Some(LIGHT));
    // The hole, the line between two slices, and the legend's first swatch.
    assert_eq!(image.pixel(105, 105), Some(WHITE));
    assert_eq!(image.pixel(105, 30), Some(WHITE));
    assert_eq!(image.pixel(212, 79), Some(BLACK));

    // A fourth slice is a checkerboard.
    let mut four = Fixture::new(donut().slice("Other", 25.0));
    let image = four.render();
    let (a, b) = (image.pixel(40, 80).unwrap(), image.pixel(41, 80).unwrap());

    assert!(
        [a, b].contains(&BLACK) && [a, b].contains(&WHITE),
        "{a:?} {b:?}"
    );
}

#[test]
fn a_chosen_marker_and_fill_replace_the_charts_own() {
    let plain = calls(&Chart::new().series(LineSeries::new("a", [1.0, 2.0])));
    let diamond =
        calls(&Chart::new().series(LineSeries::new("a", [1.0, 2.0]).marker(Marker::Diamond)));

    assert_ne!(plain, diamond);

    let dithered =
        calls(&Chart::new().series(BarSeries::new("a", [1.0, 2.0]).fill(Fill::Dithered)));

    assert!(
        dithered
            .iter()
            .any(|call| matches!(call, PaintCall::Dither(..)))
    );

    let red = Color::RGB(200, 0, 0);
    let colored = calls(&Chart::new().series(BarSeries::new("a", [1.0]).color(red)));

    assert!(
        colored
            .iter()
            .any(|call| matches!(call, PaintCall::Rect(_, color) if *color == red))
    );
}

#[test]
fn an_area_is_filled_down_to_zero_under_its_line() {
    let chart = Chart::new().series(AreaSeries::new("load", [10.0, 30.0]).fill(Fill::Solid));
    let mut fixture = Fixture::new(chart);
    let image = fixture.render();

    // Two slots of 135 pixels: the points are at x = 107 and 242.
    assert_eq!(image.pixel(107, 150), Some(BLACK));
    assert_eq!(image.pixel(107, 100), Some(WHITE));
    assert_eq!(image.pixel(240, 30), Some(BLACK));
    assert_eq!(image.pixel(100, 150), Some(WHITE));
}

#[test]
fn hovering_a_point_shows_its_value_in_a_tooltip_and_reports_it_once() {
    let mut fixture = Fixture::new(line_chart());

    fixture.hover(spot(4, 30));
    assert_eq!(fixture.tooltip(), "Oct: 30 orders");
    assert_eq!(fixture.log.hovers, [(0, 4)]);
    assert_eq!(fixture.shown_tip(), None);

    // The pointer rests: the engine's tooltip box shows the value.
    fixture.wait(700);
    assert_eq!(fixture.shown_tip().as_deref(), Some("Oct: 30 orders"));

    // A pixel further is still the same point.
    fixture.hover(point(spot(4, 30).x + 1, spot(4, 30).y + 1));
    assert_eq!(fixture.log.hovers, [(0, 4)]);

    fixture.hover(spot(4, 19));
    assert_eq!(fixture.tooltip(), "Oct: 19 returns");
    assert_eq!(fixture.log.hovers, [(0, 4), (1, 4)]);

    // Between the lines there is no value, and no tooltip.
    fixture.hover(point(spot(4, 0).x, 100));
    assert_eq!(fixture.tooltip(), "");
    fixture.wait(700);
    assert_eq!(fixture.shown_tip(), None);
    assert_eq!(fixture.log.hovers.len(), 2);
    assert!(fixture.log.clicks.is_empty());
}

#[test]
fn clicking_a_point_or_a_bar_reports_its_series_and_index() {
    let mut fixture = Fixture::new(line_chart());

    fixture.click(spot(1, 18));
    fixture.click(spot(5, 22));
    fixture.click(point(spot(2, 0).x, 40));
    assert_eq!(fixture.log.clicks, [(0, 1), (1, 5)]);

    let mut fixture = Fixture::new(bar_chart());

    // June's bars are 17 pixels wide: orders from x = 45, returns from x = 62.
    fixture.click(point(53, 150));
    fixture.click(point(70, 150));
    // Above the returns bar, and in the gap before July's bars.
    fixture.click(point(70, 100));
    fixture.click(point(87, 150));
    assert_eq!(fixture.log.clicks, [(0, 0), (1, 0)]);
    assert_eq!(fixture.tooltip(), "");

    fixture.hover(point(53, 150));
    assert_eq!(fixture.tooltip(), "Jun: 12 orders");
}

#[test]
fn a_line_is_found_before_the_bar_under_it() {
    let chart = Chart::new()
        .categories(MONTHS)
        .series(BarSeries::new("orders", ORDERS))
        .series(LineSeries::new("target", [6.0; 6]));
    let mut fixture = Fixture::new(chart);

    // One bar series: June's bar is 35 pixels wide, from x = 45; the target crosses it.
    fixture.click(spot(0, 6));
    fixture.click(point(47, 150));
    assert_eq!(fixture.log.clicks, [(1, 0), (0, 0)]);
}

#[test]
fn a_donut_reports_the_slice_clicked_and_shows_its_share() {
    let mut fixture = Fixture::new(donut());

    fixture.hover(point(150, 50));
    assert_eq!(fixture.tooltip(), "Hardware: 45 (45%)");
    fixture.wait(700);
    assert_eq!(fixture.shown_tip().as_deref(), Some("Hardware: 45 (45%)"));

    fixture.click(point(90, 180));
    fixture.click(point(40, 80));
    // The hole and the legend are no slice.
    fixture.click(point(105, 105));
    fixture.click(point(250, 100));
    assert_eq!(fixture.log.slices, [1, 2]);
    assert_eq!(fixture.tooltip(), "");
    assert!(fixture.log.clicks.is_empty() && fixture.log.hovers.is_empty());
    assert_eq!(
        texts(&donut()),
        ["Hardware 45%", "Software 30%", "Support 25%"]
    );
}

#[test]
fn a_disabled_chart_reports_nothing() {
    let mut fixture = Fixture::new(line_chart());
    let id = fixture.id;

    fixture.hover(spot(4, 30));
    fixture
        .engine
        .widgets()
        .get_mut(id)
        .unwrap()
        .set_enabled(false);
    assert_eq!(fixture.tooltip(), "");

    fixture.click(spot(1, 18));
    assert!(fixture.log.clicks.is_empty());
    assert_eq!(fixture.log.hovers, [(0, 4)]);

    let mut fixture = Fixture::new(donut());
    let id = fixture.id;

    fixture
        .engine
        .widgets()
        .get_mut(id)
        .unwrap()
        .set_enabled(false);
    fixture.click(point(150, 50));
    assert!(fixture.log.slices.is_empty());
}

#[test]
fn a_hundred_thousand_points_draw_in_under_sixteen_milliseconds() {
    let values = (0..100_000).map(|i| (f64::from(i) * 0.001).sin() * 50.0);
    let mut chart = Chart::new().series(LineSeries::new("signal", values));

    // One value far above the rest must still show.
    let mut spiked: Vec<f64> = chart.get_series()[0].values().to_vec();

    spiked[70_001] = 400.0;
    assert!(chart.set_values(0, spiked));
    assert!(!chart.set_values(3, [1.0]));

    // The best of a few runs, so that a busy machine does not fail the test.
    let fastest = (0..5)
        .map(|_| {
            let mut painter = RecordingPainter::default();
            let start = Instant::now();

            chart.paint(&mut painter);
            start.elapsed()
        })
        .min()
        .unwrap();
    let drawn = calls(&chart);
    let lines: Vec<&PaintCall> = drawn
        .iter()
        .filter(|call| matches!(call, PaintCall::Line(..)))
        .collect();

    assert!(fastest < Duration::from_millis(16), "{fastest:?}");
    // One point per pixel column: the plot is 270 wide, and each column has two lines.
    assert!(lines.len() <= 270 * 2, "{}", lines.len());
    // The spike's column reaches the top of the axis, which ends at 400.
    assert_eq!(texts(&chart).last().map(String::as_str), Some("400"));
    assert!(
        lines
            .iter()
            .any(|call| matches!(call, PaintCall::Line(from, to, _) if from.y.min(to.y) == 20))
    );
}

#[test]
fn a_chart_is_exported_to_a_png_file() {
    let mut fixture = Fixture::new(line_chart());
    let image = fixture.render();
    let path = std::env::temp_dir().join(format!("pushrod-chart-{}.png", std::process::id()));

    assert_eq!((image.width(), image.height()), (330, 210));
    assert_eq!(image.pixel(62, 110), Some(BLACK));

    image.save_png(&path).unwrap();

    let bytes = std::fs::read(&path).unwrap();

    std::fs::remove_file(&path).unwrap();
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    // Twice the resolution, for print.
    let id = fixture.id;
    let large = fixture
        .engine
        .render_to_image(&mut fixture.backend, id, 2.0)
        .unwrap();

    assert_eq!((large.width(), large.height()), (660, 420));
}

#[test]
fn a_screen_reader_is_told_every_series_and_value() {
    let chart = line_chart();
    let info = chart.accessibility();

    assert_eq!(info.role, Role::Image);
    assert_eq!(
        info.description,
        "Chart: orders, line: Jun 12, Jul 18, Aug 15, Sep 24, Oct 30, Nov 27; \
         returns, line: Jun 8, Jul 10, Aug 14, Sep 13, Oct 19, Nov 22"
    );
    assert_eq!(Chart::new().accessibility().description, "Chart: no values");

    let info = donut().accessibility();

    assert_eq!(info.role, Role::Image);
    assert_eq!(
        info.description,
        "Donut chart: Hardware 45 (45%), Software 30 (30%), Support 25 (25%)"
    );

    // A long series is cut short, with its smallest and largest values.
    let long = Chart::new().series(BarSeries::new("load", (0..1000).map(f64::from)));
    let description = long.accessibility().description;

    assert!(description.starts_with("Chart: load, bars: 1 0, 2 1, "));
    assert!(description.ends_with("50 49, and 950 more, minimum 0, maximum 999"));

    // The value under the pointer is the tooltip, not the description.
    let mut fixture = Fixture::new(line_chart());

    fixture.hover(spot(4, 30));

    let id = fixture.id;
    let hovered = fixture.engine.widgets().get(id).unwrap().accessibility();

    assert_eq!(hovered.description, info_of(&line_chart()));
}

/// Returns a chart's description for a screen reader.
fn info_of(chart: &Chart) -> String {
    chart.accessibility().description
}

#[test]
fn the_table_view_shows_the_values_instead_of_the_plot() {
    let mut chart = line_chart();

    assert!(!chart.is_table());
    chart.set_table(true);
    assert!(chart.is_table() && chart.is_invalidated());

    let drawn = calls(&chart);

    // The first column has no heading.
    assert_eq!(texts(&chart)[..5], ["orders", "returns", "Jun", "12", "8"]);
    assert_eq!(texts(&chart).len(), 2 + 6 * 3);
    assert!(!drawn.iter().any(|call| matches!(call, PaintCall::Line(..))));

    let table = donut().table(true);

    assert_eq!(
        texts(&table),
        [
            "Slice", "Value", "Share", "Hardware", "45", "45%", "Software", "30", "30%", "Support",
            "25", "25%"
        ]
    );

    // Rows that do not fit are counted.
    let long = Chart::new()
        .series(BarSeries::new("load", (0..40).map(f64::from)))
        .table(true);

    assert_eq!(texts(&long).last().map(String::as_str), Some("and 32 more"));

    // The table has no points to click.
    let mut fixture = Fixture::new(line_chart().table(true));

    fixture.click(spot(1, 18));
    assert!(fixture.log.clicks.is_empty());
}

#[test]
fn stacked_bars_reach_the_sum_and_the_legend_names_the_series() {
    let chart = bar_chart().stacked(true).legend(true);

    assert!(chart.is_stacked() && chart.has_legend());
    // 30 orders and 19 returns in October: the axis goes to 60, in steps of 20.
    assert_eq!(texts(&chart)[..4], ["0", "20", "40", "60"]);
    assert_eq!(
        texts(&chart)[texts(&chart).len() - 2..],
        ["orders", "returns"]
    );

    let mut fixture = Fixture::new(chart);

    // The legend takes 22 pixels, so the plot ends at y = 148.  June's orders reach y = 122,
    // and its returns, on top of them, y = 105.
    fixture.hover(point(58, 115));
    assert_eq!(fixture.tooltip(), "Jun: 8 returns");
    fixture.hover(point(58, 135));
    assert_eq!(fixture.tooltip(), "Jun: 12 orders");
}

#[test]
fn values_that_are_not_finite_are_left_out_and_series_are_read_back() {
    let mut chart = Chart::new().series(LineSeries::new("a", [1.0, f64::NAN, 3.0]));

    assert_eq!(chart.get_series()[0].values(), [1.0, 3.0]);
    assert_eq!(chart.add_series(AreaSeries::new("b", [f64::INFINITY])), 1);
    assert!(matches!(chart.get_series()[1], Series::Area(_)));
    assert_eq!(chart.get_series()[1].name(), "b");
    assert!(chart.get_series()[1].values().is_empty());

    chart.set_categories(["x", "y"]);
    assert_eq!(chart.get_categories(), ["x", "y"]);
    chart.clear_series();
    assert!(chart.get_series().is_empty());

    let mut slices = DonutChart::new().slice("a", -2.0).slice("b", 4.0);

    assert_eq!(
        slices.get_slices(),
        [("a".to_string(), 0.0), ("b".to_string(), 4.0)]
    );
    assert!(slices.has_legend() && !slices.is_table());
    slices.clear_slices();
    assert!(slices.get_slices().is_empty());
    assert!(texts(&slices).is_empty());
}

#[test]
fn charts_take_their_data_as_properties() {
    let mut chart = Chart::new();

    for (name, value) in [
        ("categories", PropertyValue::Text("Jun\nJul".into())),
        ("lines", PropertyValue::Text("orders: 12, 18".into())),
        (
            "bars",
            PropertyValue::Text("returns: 8 10\nlost: 1, 2".into()),
        ),
        ("areas", PropertyValue::Text("stock: 40, 35".into())),
        ("stacked", PropertyValue::Bool(true)),
        ("legend", PropertyValue::Bool(true)),
        ("table", PropertyValue::Bool(true)),
        ("range", PropertyValue::Text("0, 100".into())),
    ] {
        assert!(chart.set_property(name, &value).unwrap(), "{name}");
        assert!(!chart.set_property(name, &value).unwrap(), "{name}");
    }

    let names: Vec<&str> = chart.get_series().iter().map(Series::name).collect();

    assert_eq!(names, ["orders", "returns", "lost", "stock"]);
    assert_eq!(chart.get_categories(), ["Jun", "Jul"]);
    assert_eq!(chart.get_range(), Some((0.0, 100.0)));

    // A kind's series are replaced, the others kept.
    chart
        .set_property("bars", &PropertyValue::Text("kept: 5".into()))
        .unwrap();

    let names: Vec<&str> = chart.get_series().iter().map(Series::name).collect();

    assert_eq!(names, ["orders", "stock", "kept"]);
    assert!(
        chart
            .set_property("lines", &PropertyValue::Text("orders: many".into()))
            .is_err()
    );
    assert!(
        chart
            .set_property("range", &PropertyValue::Text("1, 2, 3".into()))
            .is_err()
    );
    assert!(
        chart
            .set_property("legend", &PropertyValue::Int(1))
            .is_err()
    );

    let mut slices = DonutChart::new();

    for (name, value) in [
        (
            "slices",
            PropertyValue::Text("Hardware: 45\nSoftware: 30".into()),
        ),
        ("legend", PropertyValue::Bool(false)),
        ("table", PropertyValue::Bool(true)),
    ] {
        assert!(slices.set_property(name, &value).unwrap(), "{name}");
        assert!(!slices.set_property(name, &value).unwrap(), "{name}");
    }

    assert_eq!(slices.get_slices().len(), 2);
    assert!(
        slices
            .set_property("slices", &PropertyValue::Text("Hardware".into()))
            .is_err()
    );
}
