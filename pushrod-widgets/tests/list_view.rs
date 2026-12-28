// Pushrod Widgets
// ListView tests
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

//! Tests for the `ListView`: a virtualized list of rows from a `ListModel`.

use pushrod::appearance::StateStyle;
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_widgets::list_view::{
    ICON_SIZE, ListModel, ListRow, ListView, ModelChange, RowStyle, SelectionMode, VecModel,
};
use std::time::Duration;

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// A window with one 200 by 102 list (five 20-pixel rows) at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
}

impl Fixture {
    /// Builds the window around a list and draws the first frame.
    fn new(list: ListView) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 400), 60);
        let id = engine.add_widget(list);

        engine.on_selection_change(id, |log, _| log.push("selection".into()));
        engine.on_activate(id, |log, _| log.push("activate".into()));
        engine.on_viewport_change(id, |log, _, o| log.push(format!("top {}", o.y)));

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 400)),
            log: Log::new(),
            id,
        };

        fixture.frame();
        fixture.log.clear();
        fixture
    }

    /// A list of `rows` numbered rows.
    fn numbered(rows: usize, mode: SelectionMode) -> Self {
        let model = VecModel::new((0..rows).map(|n| format!("Row {n}")));

        Self::new(
            ListView::new(model)
                .at(10, 10)
                .size(200, 102)
                .selection_mode(mode),
        )
    }

    /// Draws a frame and delivers the events it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.run_idle(&mut self.log);
    }

    /// Sends an input event, then draws a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Clicks the visible slot `slot` (0 is the top row) with modifiers held.
    fn click(&mut self, slot: i32, modifiers: Modifiers, count: u8) {
        let at = point(30, 10 + slot * 20 + 5);

        self.send(InputEvent::ModifiersChanged(modifiers));
        self.send(InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: count,
        });
        self.send(InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: count,
        });
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Presses a key with modifiers.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// The list.
    fn list(&mut self) -> &mut ListView {
        self.engine
            .widgets()
            .get_as_mut::<ListView>(self.id)
            .unwrap()
    }

    /// The text and selection of each pooled row that is showing a model row.
    fn shown(&mut self) -> Vec<(usize, String, bool)> {
        let rows = self.list().typed_parts().rows;

        rows.into_iter()
            .filter_map(|id| {
                let row = self.engine.widgets().get_as::<ListRow>(id)?;

                Some((row.index()?, row.text().to_string(), row.is_selected()))
            })
            .collect()
    }

    /// The selected rows.
    fn selected(&mut self) -> Vec<usize> {
        self.list().selected_rows()
    }
}

fn shift() -> Modifiers {
    Modifiers::SHIFT
}

fn ctrl() -> Modifiers {
    Modifiers::CTRL
}

#[test]
fn only_the_visible_rows_exist_for_ten_thousand_rows() {
    let mut f = Fixture::numbered(10_000, SelectionMode::Single);
    let rows = f.list().typed_parts().rows;

    assert_eq!(rows.len(), 5);
    assert_eq!(f.list().row_count(), 10_000);
    assert_eq!(
        f.shown().iter().map(|r| r.1.clone()).collect::<Vec<_>>(),
        ["Row 0", "Row 1", "Row 2", "Row 3", "Row 4"]
    );
}

#[test]
fn scrolling_recycles_the_same_row_widgets() {
    let mut f = Fixture::numbered(10_000, SelectionMode::Single);
    let before = f.list().typed_parts().rows;

    f.send(InputEvent::MouseMove {
        position: point(30, 30),
    });
    f.send(InputEvent::wheel(point(0, -10)));

    assert_eq!(f.list().top_row(), 30);
    assert_eq!(f.list().typed_parts().rows, before);
    assert_eq!(f.shown()[0], (30, "Row 30".to_string(), false));
    assert_eq!(f.log, vec!["top 30"]);
}

#[test]
fn a_click_selects_and_emits_once() {
    let mut f = Fixture::numbered(20, SelectionMode::Single);

    f.click(2, Modifiers::empty(), 1);

    assert_eq!(f.selected(), vec![2]);
    assert_eq!(f.log, vec!["selection"]);
    assert_eq!(f.shown()[2], (2, "Row 2".to_string(), true));

    // Clicking the selected row again changes nothing.
    f.log.clear();
    f.click(2, Modifiers::empty(), 1);

    assert!(f.log.is_empty());
}

#[test]
fn a_double_click_activates() {
    let mut f = Fixture::numbered(20, SelectionMode::Single);

    f.click(1, Modifiers::empty(), 2);

    assert_eq!(f.selected(), vec![1]);
    assert_eq!(f.log, vec!["selection", "activate"]);
}

#[test]
fn single_mode_ignores_shift_and_ctrl() {
    let mut f = Fixture::numbered(20, SelectionMode::Single);

    f.click(0, Modifiers::empty(), 1);
    f.click(3, shift(), 1);
    assert_eq!(f.selected(), vec![3]);

    f.click(1, ctrl(), 1);
    assert_eq!(f.selected(), vec![1]);
}

#[test]
fn shift_click_extends_a_range_from_the_anchor() {
    let mut f = Fixture::numbered(20, SelectionMode::Range);

    f.click(1, Modifiers::empty(), 1);
    f.click(3, shift(), 1);
    assert_eq!(f.selected(), vec![1, 2, 3]);

    // A range follows the anchor, so shrinking back works.
    f.click(2, shift(), 1);
    assert_eq!(f.selected(), vec![1, 2]);

    // Ctrl does not make a second range in range mode.
    f.click(4, ctrl(), 1);
    assert_eq!(f.selected(), vec![4]);
}

#[test]
fn ctrl_click_toggles_in_multiple_mode() {
    let mut f = Fixture::numbered(20, SelectionMode::Multiple);

    f.click(0, Modifiers::empty(), 1);
    f.click(2, ctrl(), 1);
    f.click(4, ctrl(), 1);
    assert_eq!(f.selected(), vec![0, 2, 4]);

    f.click(2, ctrl(), 1);
    assert_eq!(f.selected(), vec![0, 4]);

    // Shift extends from the last row clicked (the anchor), row 2.
    f.click(3, shift(), 1);
    assert_eq!(f.selected(), vec![2, 3]);
}

#[test]
fn arrows_move_the_selection_and_scroll_it_into_view() {
    let mut f = Fixture::numbered(20, SelectionMode::Single);

    f.click(0, Modifiers::empty(), 1);
    f.log.clear();

    for _ in 0..6 {
        f.key(Key::Down, Modifiers::empty());
    }

    assert_eq!(f.selected(), vec![6]);
    assert_eq!(f.list().top_row(), 2);

    f.key(Key::Up, Modifiers::empty());
    assert_eq!(f.selected(), vec![5]);

    f.key(Key::Home, Modifiers::empty());
    assert_eq!((f.selected(), f.list().top_row()), (vec![0], 0));

    f.key(Key::End, Modifiers::empty());
    assert_eq!((f.selected(), f.list().top_row()), (vec![19], 15));

    f.key(Key::PageUp, Modifiers::empty());
    assert_eq!(f.selected(), vec![15]);

    f.key(Key::PageDown, Modifiers::empty());
    assert_eq!(f.selected(), vec![19]);
}

#[test]
fn shift_arrows_extend_and_ctrl_a_selects_all() {
    let mut f = Fixture::numbered(20, SelectionMode::Multiple);

    f.click(1, Modifiers::empty(), 1);
    f.key(Key::Down, shift());
    f.key(Key::Down, shift());
    assert_eq!(f.selected(), vec![1, 2, 3]);

    f.key(Key::Char('a'), ctrl());
    assert_eq!(f.selected().len(), 20);
}

#[test]
fn return_activates_the_cursor_row() {
    let mut f = Fixture::numbered(20, SelectionMode::Single);

    f.key(Key::Return, Modifiers::empty());
    assert!(f.log.is_empty(), "no row has the cursor yet");

    f.click(1, Modifiers::empty(), 1);
    f.log.clear();
    f.key(Key::Return, Modifiers::empty());

    assert_eq!(f.log, vec!["activate"]);
}

#[test]
fn type_ahead_jumps_to_matching_rows() {
    let model = VecModel::new(["Apple", "Apricot", "Banana", "Blueberry", "Cherry", "Date"]);
    let mut f = Fixture::new(ListView::new(model).at(10, 10).size(200, 102));

    f.click(0, Modifiers::empty(), 1);
    f.key(Key::Char('b'), Modifiers::empty());
    assert_eq!(f.selected(), vec![2]);

    f.key(Key::Char('l'), Modifiers::empty());
    assert_eq!(f.selected(), vec![3], "'bl' finds Blueberry");

    f.key(Key::Char('z'), Modifiers::empty());
    assert_eq!(f.selected(), vec![3], "no match keeps the selection");
}

#[test]
fn type_ahead_restarts_after_a_pause() {
    let model = VecModel::new(["Apple", "Banana", "Blueberry", "Cherry"]);
    let mut f = Fixture::new(
        ListView::new(model)
            .at(10, 10)
            .size(200, 102)
            .type_ahead_timeout(Duration::ZERO),
    );

    f.click(0, Modifiers::empty(), 1);
    f.key(Key::Char('b'), Modifiers::empty());
    assert_eq!(f.selected(), vec![1]);

    std::thread::sleep(Duration::from_millis(2));
    f.key(Key::Char('c'), Modifiers::empty());
    assert_eq!(f.selected(), vec![3], "a new search, not 'bc'");
}

#[test]
fn inserting_rows_shifts_the_selection_and_updates_the_view() {
    let mut f = Fixture::numbered(10, SelectionMode::Multiple);

    f.click(2, Modifiers::empty(), 1);
    f.log.clear();

    f.list().model_mut::<VecModel>().unwrap().insert(0, "New");
    f.frame();

    assert_eq!(f.selected(), vec![3]);
    assert_eq!(f.list().row_count(), 11);
    assert_eq!(f.shown()[0].1, "New");
    assert_eq!(f.shown()[3], (3, "Row 2".to_string(), true));
    assert_eq!(f.log, vec!["selection"]);
}

#[test]
fn removing_rows_drops_their_selection() {
    let mut f = Fixture::numbered(10, SelectionMode::Multiple);

    f.click(1, Modifiers::empty(), 1);
    f.click(3, ctrl(), 1);
    f.log.clear();

    f.list().model_mut::<VecModel>().unwrap().remove(0..2);
    f.frame();

    assert_eq!(
        f.selected(),
        vec![1],
        "row 1 went with the removal; row 3 is now row 1"
    );
    assert_eq!(f.shown()[0].1, "Row 2");
    assert_eq!(f.log, vec!["selection"]);
}

#[test]
fn changing_a_row_updates_its_text_without_touching_the_selection() {
    let mut f = Fixture::numbered(10, SelectionMode::Single);

    f.click(1, Modifiers::empty(), 1);
    f.log.clear();

    f.list().model_mut::<VecModel>().unwrap().set(1, "Edited");
    f.frame();

    assert_eq!(f.shown()[1], (1, "Edited".to_string(), true));
    assert!(f.log.is_empty());
}

#[test]
fn a_reset_clears_the_selection_and_scrolls_to_the_top() {
    let mut f = Fixture::numbered(50, SelectionMode::Single);

    f.click(0, Modifiers::empty(), 1);
    f.key(Key::End, Modifiers::empty());
    f.log.clear();

    f.list().model_mut::<VecModel>().unwrap().reset(["a", "b"]);
    f.frame();

    assert!(f.selected().is_empty());
    assert_eq!(f.list().top_row(), 0);
    assert_eq!(f.shown().len(), 2);
    assert!(f.log.contains(&"selection".to_string()));
}

#[test]
fn removing_rows_above_the_view_keeps_the_view_in_place() {
    let mut f = Fixture::numbered(50, SelectionMode::Single);

    f.list().scroll_to_row(20);
    f.frame();
    f.list().model_mut::<VecModel>().unwrap().remove(0..5);
    f.frame();

    assert_eq!(f.list().top_row(), 15);
    assert_eq!(f.shown()[0].1, "Row 20");
}

#[test]
fn the_scroll_bar_scrolls_the_list_only_when_rows_overflow() {
    let mut f = Fixture::numbered(3, SelectionMode::Single);
    let scroll = f.list().typed_parts().scroll;

    assert!(f.engine.widgets().get(scroll).unwrap().is_hidden());

    let mut f = Fixture::numbered(50, SelectionMode::Single);
    let scroll = f.list().typed_parts().scroll;

    assert!(!f.engine.widgets().get(scroll).unwrap().is_hidden());
}

#[test]
fn unused_pool_rows_are_hidden() {
    let mut f = Fixture::numbered(2, SelectionMode::Single);
    let rows = f.list().typed_parts().rows;
    let hidden: Vec<bool> = rows
        .iter()
        .map(|&id| f.engine.widgets().get(id).unwrap().is_hidden())
        .collect();

    assert_eq!(hidden, [false, false, true, true, true]);
}

#[test]
fn parts_can_be_retrieved_and_restyled() {
    let mut f = Fixture::numbered(10, SelectionMode::Single);
    let rows = f.list().typed_parts().rows;
    let first = rows[0];

    f.engine
        .widgets()
        .get_mut(first)
        .unwrap()
        .set_color(Color::RGB(255, 0, 0));

    assert_eq!(
        f.engine.widgets().get(first).unwrap().get_color(),
        Color::RGB(255, 0, 0)
    );
    assert_eq!(f.engine.widgets().part(f.id, "row:0"), Some(first));
}

#[test]
fn row_style_callback_styles_model_rows() {
    let model = VecModel::new(["a", "b", "c"]);
    let mut f = Fixture::new(
        ListView::new(model)
            .at(10, 10)
            .size(200, 102)
            .row_style(|row| {
                let mut style = RowStyle::default();
                style.color = (row % 2 == 1).then_some(Color::RGB(200, 0, 0));
                style
            }),
    );

    f.list().scroll_to_row(0);
    f.frame();

    // The callback ran for each shown row; the engine repaints the odd one.
    assert_eq!(f.shown().len(), 3);
}

/// Paints the pooled row widget showing model row `index`.
fn paint_row(f: &mut Fixture, index: usize) -> Vec<PaintCall> {
    let rows = f.list().typed_parts().rows;
    let row = rows
        .into_iter()
        .find_map(|id| {
            let row = f.engine.widgets().get_as::<ListRow>(id)?;

            (row.index() == Some(index)).then_some(id)
        })
        .unwrap();
    let mut p = RecordingPainter::default();

    p.images
        .insert("form.png".into(), size(ICON_SIZE, ICON_SIZE));
    f.engine.widgets().get(row).unwrap().paint(&mut p);
    p.calls
}

#[test]
fn row_style_icon_is_drawn_before_the_text_and_inverted_when_selected() {
    let model = VecModel::new(["MainForm", "ContactDialog"]);
    let mut f = Fixture::new(
        ListView::new(model)
            .at(10, 10)
            .size(200, 102)
            .row_style(|row| {
                let mut style = RowStyle::default().with_indent(18);
                style.icon = (row == 0).then(|| "form.png".to_string());
                style
            }),
    );

    f.list().select(0);
    f.frame();

    let selected = paint_row(&mut f, 0);
    let icon = Rect::new(18, 2, ICON_SIZE, ICON_SIZE);

    assert!(selected.contains(&PaintCall::ImageInverted("form.png".into(), icon)));
    assert!(selected.iter().any(|c| matches!(
        c,
        PaintCall::Text(r, t, Color::WHITE) if t == "MainForm" && r.x == 18 + ICON_SIZE as i32 + 6
    )));

    f.list().clear_selection();
    f.frame();

    assert!(paint_row(&mut f, 0).contains(&PaintCall::Image("form.png".into(), icon)));

    // Without an icon, the text starts at the indent.
    let plain = paint_row(&mut f, 1);

    assert!(
        !plain
            .iter()
            .any(|c| matches!(c, PaintCall::Image(..) | PaintCall::ImageInverted(..)))
    );
    assert!(plain.iter().any(|c| matches!(
        c,
        PaintCall::Text(r, t, _) if t == "ContactDialog" && r.x == 18
    )));
}

#[test]
fn row_style_arrow_is_drawn_at_the_right_edge_in_the_text_color() {
    let model = VecModel::new(["Users", "notes.txt"]);
    let mut f = Fixture::new(
        ListView::new(model)
            .at(10, 10)
            .size(200, 102)
            .row_style(|row| {
                if row == 0 {
                    RowStyle::default().with_arrow()
                } else {
                    RowStyle::default()
                }
            }),
    );
    // The row is 198 pixels wide inside the frame: the arrow's 8 columns end 5 pixels short.
    let is_arrow = |c: &PaintCall, color: Color| {
        matches!(
            c,
            PaintCall::FillRect(r, ink) if r.w == 1 && (185..193).contains(&r.x) && *ink == color
        )
    };

    let folder = paint_row(&mut f, 0);

    assert_eq!(
        folder.iter().filter(|c| is_arrow(c, Color::BLACK)).count(),
        8
    );
    assert!(folder.iter().any(|c| matches!(
        c,
        PaintCall::Text(r, t, _) if t == "Users" && r.x + r.w as i32 <= 185
    )));

    let row = f.list().typed_parts().rows[0];

    assert!(
        f.engine
            .widgets()
            .get_as::<ListRow>(row)
            .unwrap()
            .has_arrow()
    );

    f.list().select(0);
    f.frame();

    assert_eq!(
        paint_row(&mut f, 0)
            .iter()
            .filter(|c| is_arrow(c, Color::WHITE))
            .count(),
        8
    );
    assert!(
        !paint_row(&mut f, 1)
            .iter()
            .any(|c| is_arrow(c, Color::BLACK))
    );
}

#[test]
fn rows_without_a_style_start_their_text_at_the_padding() {
    let mut f = Fixture::numbered(3, SelectionMode::Single);

    assert!(paint_row(&mut f, 0).iter().any(|c| matches!(
        c,
        PaintCall::Text(r, t, _) if t == "Row 0" && r.x == 4
    )));
}

#[test]
fn programmatic_selection_emits_nothing_and_scrolls() {
    let mut f = Fixture::numbered(50, SelectionMode::Single);

    f.list().select(30);
    f.frame();

    assert!(f.log.iter().all(|e| e.starts_with("top")), "{:?}", f.log);
    assert_eq!(f.selected(), vec![30]);
    assert!(f.list().top_row() > 0);
    assert!(f.shown().iter().any(|r| r.0 == 30 && r.2));
}

#[test]
fn an_empty_model_is_harmless() {
    let mut f = Fixture::new(ListView::new(VecModel::default()).at(10, 10).size(200, 102));

    f.key(Key::Down, Modifiers::empty());
    f.key(Key::Return, Modifiers::empty());
    f.key(Key::Char('x'), Modifiers::empty());
    f.click(0, Modifiers::empty(), 1);

    assert!(f.selected().is_empty());
    assert!(f.log.is_empty());
}

#[test]
fn a_custom_model_reports_changes_by_range() {
    #[derive(Default)]
    struct Counting {
        len: usize,
        pending: Vec<ModelChange>,
    }

    impl ListModel for Counting {
        fn len(&self) -> usize {
            self.len
        }

        fn item(&self, index: usize) -> String {
            format!("#{index}")
        }

        fn take_changes(&mut self) -> Vec<ModelChange> {
            std::mem::take(&mut self.pending)
        }
    }

    let mut f = Fixture::new(
        ListView::new(Counting {
            len: 3,
            pending: Vec::new(),
        })
        .at(10, 10)
        .size(200, 102),
    );

    {
        let model = f.list().model_mut::<Counting>().unwrap();

        model.len = 4;
        model.pending.push(ModelChange::Inserted(3..4));
    }

    f.frame();

    assert_eq!(f.shown().len(), 4);
    assert_eq!(f.shown()[3].1, "#3");
}

#[test]
fn row_height_is_a_property() {
    use pushrod::registry::PropertyValue;

    let mut f = Fixture::numbered(10, SelectionMode::Single);

    assert!(
        f.list()
            .set_property("row_height", &PropertyValue::Int(30))
            .unwrap()
    );
    assert_eq!(f.list().get_row_height(), 30);
    assert!(
        f.list()
            .set_property("row_height", &PropertyValue::Int(0))
            .is_err()
    );
}

/// Returns a part's rectangle in the list's own coordinates.
fn part_rect(f: &mut Fixture, id: WidgetId) -> Rect {
    let part = f.engine.widgets().get(id).unwrap();
    let (origin, area) = (part.get_origin(), part.get_size());

    Rect::new(origin.x, origin.y, area.w, area.h)
}

#[test]
fn rows_sit_inside_the_frame() {
    let mut f = Fixture::numbered(3, SelectionMode::Single);
    let parts = f.list().typed_parts();

    assert_eq!(part_rect(&mut f, parts.rows[0]), Rect::new(1, 1, 198, 20));
    assert_eq!(part_rect(&mut f, parts.rows[1]), Rect::new(1, 21, 198, 20));
    assert_eq!(f.list().row_origin(1), Some(point(1, 21)));
}

#[test]
fn rows_end_at_the_scroll_bar_which_shares_the_frame() {
    let mut f = Fixture::numbered(50, SelectionMode::Single);
    let parts = f.list().typed_parts();

    assert_eq!(part_rect(&mut f, parts.rows[0]), Rect::new(1, 1, 183, 20));
    assert_eq!(part_rect(&mut f, parts.scroll), Rect::new(184, 0, 16, 102));
}

#[test]
fn only_whole_rows_inside_the_frame_are_visible() {
    let list = ListView::new(VecModel::new(["a"])).size(200, 101);

    assert_eq!(list.visible_rows(), 4);

    let list = ListView::new(VecModel::new(["a"])).size(200, 102);

    assert_eq!(list.visible_rows(), 5);
}

#[test]
fn a_zero_border_width_removes_the_frame() {
    let mut list = ListView::new(VecModel::new(["a", "b"]))
        .at(10, 10)
        .size(200, 40);

    list.set_style(
        VisualState::empty(),
        StateStyle::default().with_border_width(0),
    );

    let mut f = Fixture::new(list);
    let rows = f.list().typed_parts().rows;

    assert_eq!(f.list().visible_rows(), 2);
    assert_eq!(part_rect(&mut f, rows[0]), Rect::new(0, 0, 200, 20));
    assert_eq!(f.list().row_origin(1), Some(point(0, 20)));
}

/// Replays a recording, then lets it coast for two seconds.
fn replay_and_coast(f: &mut Fixture, recording: &pushrod::input::gestures::GestureRecording) {
    let frame = Duration::from_millis(16);
    let end = recording.replay(&mut f.engine, &mut f.log, std::time::Instant::now());

    for n in 1..=125 {
        f.engine.advance(end + frame * n, &mut f.log);
    }

    f.frame();
}

/// A touch-screen finger event.
fn touch(phase: pushrod::input::TouchPhase, x: i32, y: i32) -> InputEvent {
    InputEvent::Touch {
        finger: 1,
        phase,
        position: point(x, y),
        device: pushrod::input::TouchDevice::Direct,
    }
}

#[test]
fn trackpad_fractions_scroll_whole_rows_once_they_add_up() {
    let mut f = Fixture::numbered(100, SelectionMode::Single);

    f.send(InputEvent::MouseMove {
        position: point(30, 30),
    });

    // A quarter notch is three quarters of a row.
    let tops: Vec<usize> = (0..4)
        .map(|_| {
            f.send(InputEvent::precise_wheel(pushrod::geometry::vector(
                0.0, -0.25,
            )));
            f.list().top_row()
        })
        .collect();

    assert_eq!(tops, vec![0, 1, 2, 3]);
}

#[test]
fn a_trackpad_flick_keeps_the_rows_moving_then_slows() {
    use pushrod::input::gestures::GestureRecording;

    let flick = GestureRecording::trackpad_flick(
        point(30, 30),
        pushrod::geometry::vector(0.0, -1.0),
        5,
        Duration::from_millis(16),
    );
    let mut coasting = Fixture::numbered(1_000, SelectionMode::Single);
    let mut reduced = Fixture::numbered(1_000, SelectionMode::Single);

    reduced.engine.set_reduced_motion(true);
    replay_and_coast(&mut coasting, &flick);
    replay_and_coast(&mut reduced, &flick);

    // Five notches are fifteen rows; only the list that may move coasts on.
    assert_eq!(reduced.list().top_row(), 15);
    assert!(coasting.list().top_row() > 15);

    // It came to rest: more frames move it no further.
    let rest = coasting.list().top_row();

    replay_and_coast(&mut coasting, &GestureRecording::new());
    assert_eq!(coasting.list().top_row(), rest);
}

#[test]
fn a_finger_dragged_on_the_list_scrolls_rather_than_selects() {
    use pushrod::input::TouchPhase;

    let mut f = Fixture::numbered(100, SelectionMode::Single);

    f.list()
        .set_kinetic(pushrod::input::gestures::KineticSettings::disabled());
    f.send(touch(TouchPhase::Down, 30, 95));
    f.send(touch(TouchPhase::Moved, 30, 75));
    f.send(touch(TouchPhase::Moved, 30, 35));
    f.send(touch(TouchPhase::Up, 30, 35));

    // Sixty pixels are three 20-pixel rows.
    assert_eq!(f.list().top_row(), 3);
    assert!(f.selected().is_empty());
}

#[test]
fn a_tap_on_a_row_selects_it() {
    use pushrod::input::TouchPhase;

    let mut f = Fixture::numbered(100, SelectionMode::Single);

    f.send(touch(TouchPhase::Down, 30, 35));
    f.send(touch(TouchPhase::Up, 31, 36));

    assert_eq!(f.selected(), vec![1]);
    assert_eq!(f.list().top_row(), 0);
}

#[test]
fn an_image_list_icon_takes_the_row_text_color_and_is_not_inverted() {
    use pushrod::image::Image;
    use pushrod::resource::icon;
    use pushrod::resource::image_list::{ImageList, resolve};

    let mask = Image::new(16, 16, vec![255; 16 * 16 * 4])
        .unwrap()
        .encode_png()
        .unwrap();
    let mut list = ImageList::new("rows-622", 16, true);

    list.push("rows622-folder", mask, None).unwrap();
    list.install();

    let model = VecModel::new(["Projects", "Notes"]);
    let mut f = Fixture::new(
        ListView::new(model)
            .at(10, 10)
            .size(200, 102)
            .row_style(|_| {
                RowStyle::default()
                    .with_indent(18)
                    .with_icon(icon("rows622-folder"))
            }),
    );
    let place = Rect::new(18, 2, ICON_SIZE, ICON_SIZE);
    let key = |color| resolve(&icon("rows622-folder"), color, 1.0).unwrap().key;

    f.frame();
    assert!(paint_row(&mut f, 0).contains(&PaintCall::Image(key(Color::BLACK), place)));

    // A selected row is white on black: the icon is drawn white, not inverted.
    f.list().select(0);
    f.frame();

    let selected = paint_row(&mut f, 0);

    assert!(selected.contains(&PaintCall::Image(key(Color::WHITE), place)));
    assert!(
        !selected
            .iter()
            .any(|c| matches!(c, PaintCall::ImageInverted(..)))
    );
}
