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

//! egui inside a `Widget`, through a real engine on the headless backend: pointer, keys, text,
//! the clipboard both ways, the focus, the pointer shape, and the scale factor.

use pushrod::backend::Backend;
use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::Event;
use pushrod::geometry::{Vector, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::pointer::PointerShape;
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};
use pushrod_egui::{EguiWidget, egui};

/// The modifier of clipboard shortcuts on this platform.
const COMMAND: Modifiers = if cfg!(target_os = "macos") {
    Modifiers::GUI
} else {
    Modifiers::CTRL
};

/// What the test panel shows and changes.
#[derive(Debug, Default)]
struct Panel {
    clicks: u32,
    first: String,
    second: String,
    enter: u32,
    scroll: egui::Vec2,
    scale: f32,
}

/// Builds the panel: a button at the top, and two text fields under it.
fn build(ui: &mut egui::Ui, panel: &mut Panel) {
    let row = |y: f32| egui::Rect::from_min_size(egui::pos2(10.0, y), egui::vec2(120.0, 24.0));

    if ui.put(row(10.0), egui::Button::new("Click")).clicked() {
        panel.clicks += 1;
    }

    ui.put(row(40.0), egui::TextEdit::singleline(&mut panel.first));
    ui.put(row(70.0), egui::TextEdit::singleline(&mut panel.second));

    ui.input(|input| {
        panel.enter += u32::from(input.key_pressed(egui::Key::Enter));
        panel.scale = input.pixels_per_point();

        for event in &input.events {
            if let egui::Event::MouseWheel { delta, .. } = event {
                panel.scroll += *delta;
            }
        }
    });
}

/// A plain Pushrod widget that takes the focus.
#[derive(Debug)]
struct Stop(WidgetCore);

impl Widget for Stop {
    fn core(&self) -> &WidgetCore {
        &self.0
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.0
    }

    fn paint(&self, _p: &mut dyn pushrod::paint::Painter) {}
}

/// What a checkpoint saw.
#[derive(Debug, Clone, PartialEq)]
struct Seen {
    focused: Option<WidgetId>,
    shape: PointerShape,
    typing: bool,
    first: String,
    second: String,
}

/// What the callbacks keep: a view at every frame without input, and the changes reported.
#[derive(Debug, Default)]
struct Log {
    seen: Vec<Seen>,
    changed: Vec<WidgetId>,
}

/// An engine with a Pushrod widget, the panel at (20, 30), and another Pushrod widget.  The
/// script of input is queued first, and then run once.
struct Bench {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    before: WidgetId,
    panel: WidgetId,
    after: WidgetId,
}

impl Bench {
    fn new(panel: Panel) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(300, 200), 1000);
        let stop = |x| {
            let mut stop = Stop(WidgetCore::new(point(x, 160), size(20, 20)));

            stop.set_behavior(Behavior::FOCUSABLE);
            stop
        };
        let before = engine.add_widget(stop(0));
        let widget = EguiWidget::with_data(point(20, 30), size(200, 120), panel, build);
        let panel = engine.add_widget(widget);
        let after = engine.add_widget(stop(50));

        engine.on_event(|log, _, event| {
            if let Event::ValueChanged { id } = event {
                log.changed.push(*id);
            }
        });
        engine.on_idle(move |log, ui| {
            let widgets = ui.widgets();
            let egui = widgets.get_as::<EguiWidget<Panel>>(panel).unwrap();
            let data = egui.data();

            log.seen.push(Seen {
                focused: widgets.focused(),
                shape: widgets.pointer_shape(),
                typing: egui.text_input_rect().is_some(),
                first: data.first.clone(),
                second: data.second.clone(),
            });
        });

        Self {
            engine,
            backend: HeadlessBackend::new(size(300, 200)),
            before,
            panel,
            after,
        }
    }

    /// Queues one frame with some input.
    fn frame(&mut self, events: impl IntoIterator<Item = InputEvent>) -> &mut Self {
        for event in events {
            self.backend.push_event(event);
        }

        self.backend.end_batch();
        self
    }

    /// Queues a checkpoint: two frames with no input, the second of which counts.
    fn check(&mut self) -> &mut Self {
        self.frame([]).frame([])
    }

    /// Queues a click at a point of the window.
    fn click(&mut self, x: i32, y: i32) -> &mut Self {
        let (button, position, clicks) = (MouseButton::Left, point(x, y), 1);

        self.frame([InputEvent::MouseMove { position }])
            .frame([InputEvent::MouseDown {
                button,
                position,
                clicks,
            }])
            .frame([InputEvent::MouseUp {
                button,
                position,
                clicks,
            }])
    }

    /// Queues a key press and release.
    fn key(&mut self, key: Key, modifiers: Modifiers) -> &mut Self {
        self.frame([InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        }])
        .frame([InputEvent::KeyUp { key, modifiers }])
    }

    /// Queues typed text.
    fn text(&mut self, text: &str) -> &mut Self {
        self.frame([InputEvent::Text(text.to_string())])
    }

    /// Runs everything queued, and one checkpoint more.
    ///
    /// # Returns
    ///
    /// What each checkpoint saw, and the changes reported.
    fn run(&mut self) -> Log {
        self.check();

        let mut log = self.engine.run(&mut self.backend, Log::default());

        log.seen = log.seen.into_iter().skip(1).step_by(2).collect();
        log
    }

    /// Returns how often the panel was painted.
    fn paints(&self) -> usize {
        let panel = self.panel;

        self.backend.painted.iter().filter(|p| p.0 == panel).count()
    }

    fn widget(&mut self) -> &mut EguiWidget<Panel> {
        self.engine
            .widgets()
            .get_as_mut::<EguiWidget<Panel>>(self.panel)
            .unwrap()
    }
}

/// The middle of the button, the first field, and the second, in the window.
const BUTTON: (i32, i32) = (70, 50);
const FIRST: (i32, i32) = (70, 80);
const SECOND: (i32, i32) = (70, 110);

#[test]
fn it_draws_meshes_over_the_widget_color() {
    let mut bench = Bench::new(Panel::default());

    bench.run();

    let id = bench.panel;
    let (_, calls) = bench.backend.painted.iter().rfind(|p| p.0 == id).unwrap();
    let fill = calls
        .iter()
        .position(|c| *c == PaintCall::Fill(Color::WHITE));
    let mesh = calls.iter().position(|c| matches!(c, PaintCall::Mesh(..)));

    assert!(fill.is_some() && fill < mesh, "{calls:?}");
}

#[test]
fn a_click_reaches_egui_and_is_reported() {
    let mut bench = Bench::new(Panel::default());
    let log = bench.click(BUTTON.0, BUTTON.1).run();

    assert_eq!(bench.widget().data().clicks, 1);
    assert_eq!(log.changed, [bench.panel]);
}

#[test]
fn text_goes_to_the_clicked_field_and_turns_text_input_on() {
    let mut bench = Bench::new(Panel::default());
    let log = bench
        .click(FIRST.0, FIRST.1)
        .text("h\u{e9}")
        .text("!")
        .run();

    assert_eq!(log.seen[0].first, "h\u{e9}!");
    assert!(log.seen[0].typing);
    assert!(bench.backend.text_input_calls.iter().any(|call| call.0));

    let caret = bench.backend.text_input_rect.unwrap();

    assert!(
        (30..150).contains(&caret.x) && (70..95).contains(&caret.y),
        "{caret:?}"
    );
}

#[test]
fn copy_and_cut_write_the_system_clipboard() {
    for (key, left) in [('c', "alpha"), ('x', "")] {
        let mut bench = Bench::new(Panel {
            first: "alpha".into(),
            ..Panel::default()
        });
        let log = bench
            .click(FIRST.0, FIRST.1)
            .key(Key::Char('a'), COMMAND)
            .key(Key::Char(key), COMMAND)
            .run();

        assert_eq!(bench.backend.clipboard.as_deref(), Some("alpha"));
        assert_eq!(log.seen[0].first, left);
    }
}

#[test]
fn paste_reads_the_system_clipboard() {
    let mut bench = Bench::new(Panel::default());

    bench.backend.clipboard = Some("from outside".into());

    let log = bench
        .click(SECOND.0, SECOND.1)
        .key(Key::Char('v'), COMMAND)
        .run();

    assert_eq!(log.seen[0].second, "from outside");
}

#[test]
fn composed_text_is_committed_once() {
    let mut bench = Bench::new(Panel::default());
    let log = bench
        .click(FIRST.0, FIRST.1)
        .frame([InputEvent::Composition {
            text: "\u{306b}".into(),
            start: 0,
            length: 1,
        }])
        .text("\u{65e5}")
        .run();

    assert_eq!(log.seen[0].first, "\u{65e5}");
}

#[test]
fn tab_enters_the_panel_walks_through_it_and_leaves() {
    let mut bench = Bench::new(Panel::default());
    let none = Modifiers::empty();

    // Before the panel, the button, the first field, the second, and after the panel.
    bench.key(Key::Tab, none).check();
    bench.key(Key::Tab, none).check();
    bench.key(Key::Tab, none).text("one").check();
    bench.key(Key::Tab, none).text("two").check();
    bench.key(Key::Tab, none).check();

    let log = bench.text("lost").run();
    let focused: Vec<_> = log.seen.iter().map(|seen| seen.focused).collect();
    let typing: Vec<_> = log.seen.iter().map(|seen| seen.typing).collect();
    let (before, panel, after) = (Some(bench.before), Some(bench.panel), Some(bench.after));

    assert_eq!(focused, [before, panel, panel, panel, after, after]);
    assert_eq!(typing, [false, false, true, true, false, false]);
    assert_eq!(log.seen[5].first, "one");
    assert_eq!(log.seen[5].second, "two");
}

#[test]
fn shift_tab_walks_back_and_leaves() {
    let mut bench = Bench::new(Panel::default());
    let shift = Modifiers::SHIFT;

    // After the panel, the second field, the first, the button, and before the panel.
    bench.key(Key::Tab, shift).check();
    bench.key(Key::Tab, shift).text("two").check();
    bench.key(Key::Tab, shift).text("one").check();
    bench.key(Key::Tab, shift).check();

    let log = bench.key(Key::Tab, shift).run();
    let focused: Vec<_> = log.seen.iter().map(|seen| seen.focused).collect();
    let (before, panel, after) = (Some(bench.before), Some(bench.panel), Some(bench.after));

    assert_eq!(focused, [after, panel, panel, panel, before]);
    assert_eq!(log.seen[4].first, "one");
    assert_eq!(log.seen[4].second, "two");
    assert!(!log.seen[4].typing);
}

#[test]
fn losing_the_focus_ends_text_editing() {
    let mut bench = Bench::new(Panel::default());
    let log = bench
        .click(FIRST.0, FIRST.1)
        .check()
        .click(55, 165)
        .text("lost")
        .run();

    assert!(log.seen[0].typing);
    assert_eq!(log.seen[1].focused, Some(bench.after));
    assert_eq!(log.seen[1].first, "");
    assert!(!log.seen[1].typing);
}

#[test]
fn the_pointer_shape_follows_egui() {
    let mut bench = Bench::new(Panel::default());
    let over = |x, y| InputEvent::MouseMove {
        position: point(x, y),
    };
    let log = bench
        .frame([over(FIRST.0, FIRST.1)])
        .check()
        .frame([over(200, 140)])
        .run();

    assert_eq!(log.seen[0].shape, PointerShape::Text);
    assert_eq!(log.seen[1].shape, PointerShape::Arrow);
}

#[test]
fn scrolling_moves_the_content_the_way_egui_expects() {
    let mut bench = Bench::new(Panel::default());

    bench
        .frame([InputEvent::MouseMove {
            position: point(60, 60),
        }])
        .frame([InputEvent::precise_wheel(Vector::new(1.0, -2.5))])
        .run();

    assert_eq!(bench.widget().data().scroll, egui::vec2(-1.0, -2.5));
}

#[test]
fn egui_draws_at_the_display_scale() {
    let mut bench = Bench::new(Panel::default());

    bench.backend.set_scale_factor(2.0);
    bench.run();

    assert_eq!(bench.widget().data().scale, 2.0);
}

#[test]
fn a_disabled_panel_ignores_clicks() {
    let mut bench = Bench::new(Panel::default());

    bench.widget().set_enabled(false);
    bench.click(BUTTON.0, BUTTON.1).run();

    assert_eq!(bench.widget().data().clicks, 0);
}

#[test]
fn an_idle_panel_is_painted_once() {
    let mut bench = Bench::new(Panel::default());

    bench.check().check().check().run();

    assert_eq!(bench.paints(), 1);
}

#[test]
fn it_is_drawn_into_an_image_and_shows_changed_data() {
    let mut backend = HeadlessBackend::new(size(200, 120));
    let mut widget = EguiWidget::with_data(point(0, 0), size(200, 120), Panel::default(), build);
    let mut dark = |widget: &EguiWidget<Panel>| {
        let image = backend
            .render_to_image(size(200, 120), 1.0, &mut |p| widget.paint(p))
            .unwrap();

        image.pixels().chunks(4).filter(|p| p[0] < 60).count()
    };
    let empty = dark(&widget);

    // The borders of three controls, and the button's label.
    assert!(empty > 500, "{empty}");

    widget.data_mut().first = "MMMMM".into();
    assert!(dark(&widget) > empty + 50);
}

#[test]
fn an_egui_window_is_dragged_by_its_title() {
    let mut engine: Engine<Option<egui::Rect>> = Engine::new(size(300, 200), 1000);
    let panel = engine.add_widget(EguiWidget::with_data(
        point(0, 0),
        size(300, 200),
        None,
        |ui, area: &mut Option<egui::Rect>| {
            let window = egui::Window::new("Window")
                .default_pos((20.0, 20.0))
                .default_size((120.0, 60.0))
                .show(ui.ctx(), |ui| ui.label("Inside"));

            *area = window.map(|window| window.response.rect);
        },
    ));

    engine.on_idle(move |first, ui| {
        if first.is_none() {
            let widgets = ui.widgets();

            *first = *widgets
                .get_as::<EguiWidget<Option<egui::Rect>>>(panel)
                .unwrap()
                .data();
        }
    });

    let mut backend = HeadlessBackend::new(size(300, 200));
    let (button, clicks) = (MouseButton::Left, 1);
    let (from, to) = (point(90, 36), point(130, 66));

    for events in [
        vec![],
        vec![],
        vec![InputEvent::MouseMove { position: from }],
        vec![InputEvent::MouseDown {
            button,
            position: from,
            clicks,
        }],
        vec![InputEvent::MouseMove {
            position: point(110, 50),
        }],
        vec![InputEvent::MouseMove { position: to }],
        vec![InputEvent::MouseUp {
            button,
            position: to,
            clicks,
        }],
        vec![],
        vec![],
    ] {
        for event in events {
            backend.push_event(event);
        }

        backend.end_batch();
    }

    let first = engine.run(&mut backend, None).unwrap();
    let last = engine
        .widgets()
        .get_as::<EguiWidget<Option<egui::Rect>>>(panel)
        .unwrap()
        .data()
        .unwrap();

    assert_eq!(last.min - first.min, egui::vec2(40.0, 30.0));
}
