// Pushrod Widgets
// Badge tests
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

//! Tests for the count badge on image buttons, buttons (tabs), and list rows.

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::paint::Badge;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::list_view::{ListRow, ListView, RowStyle, VecModel};
use pushrod_widgets::tab_view::TabView;

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();
    widget.paint(&mut p);
    p.calls
}

fn texts(calls: &[PaintCall]) -> Vec<String> {
    calls
        .iter()
        .filter_map(|c| match c {
            PaintCall::Text(_, t, _) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// The badge box: the filled rectangle in the given color.
fn box_of(calls: &[PaintCall], color: Color) -> Option<pushrod::geometry::Rect> {
    calls.iter().find_map(|c| match c {
        PaintCall::FillRect(r, ink) if *ink == color && r.h <= 16 && r.w > 4 => Some(*r),
        _ => None,
    })
}

#[test]
fn an_image_button_carries_count_dot_and_text_badges() {
    let mut b = ImageButton::new("missing.png", "Mail").size(60, 40);

    assert!(b.get_badge().is_none());
    assert!(!texts(&painted(&b)).contains(&"3".to_string()));

    b.set_badge(Some(Badge::Count(3)));
    assert_eq!(b.get_badge(), Some(&Badge::Count(3)));

    let calls = painted(&b);
    let at = box_of(&calls, Color::BLACK).unwrap();

    assert_eq!((at.y, at.x + at.w as i32), (0, 60));
    assert!(texts(&calls).contains(&"3".to_string()));

    b.set_badge(Some(Badge::Text("New".into())));
    assert!(texts(&painted(&b)).contains(&"New".to_string()));

    b.set_badge(Some(Badge::Dot));
    let dot = box_of(&painted(&b), Color::BLACK).unwrap();

    assert_eq!((dot.w, dot.h), (7, 7));
}

#[test]
fn zero_hides_the_badge_and_large_counts_are_capped() {
    let mut b = ImageButton::new("missing.png", "")
        .size(60, 40)
        .badge(Badge::Count(0));

    assert!(
        !texts(&painted(&b))
            .iter()
            .any(|t| t.chars().all(|c| c.is_ascii_digit()) && !t.is_empty())
    );

    b.set_badge(Some(Badge::Count(100)));
    assert!(texts(&painted(&b)).contains(&"99+".to_string()));

    b.set_badge(Some(Badge::Count(99)));
    assert!(texts(&painted(&b)).contains(&"99".to_string()));
}

#[test]
fn setting_a_badge_invalidates_only_when_it_changes() {
    let mut b = Button::new("Inbox");

    b.set_invalidated(false);
    b.set_badge(None);
    assert!(!b.is_invalidated());

    b.set_badge(Some(Badge::Dot));
    assert!(b.is_invalidated());
}

#[test]
fn a_tab_carries_a_badge_set_through_the_view() {
    let mut engine: Engine<()> = Engine::new(size(400, 300), 60);
    let id = engine.add_widget(
        TabView::new()
            .size(300, 200)
            .with_page("Inbox")
            .with_page("Drafts"),
    );
    let mut backend = HeadlessBackend::new(size(400, 300));

    engine.widgets().draw_loop(&mut backend);

    TabView::set_page_badge(engine.widgets(), id, 1, Some(Badge::Count(5))).unwrap();
    assert!(TabView::set_page_badge(engine.widgets(), id, 9, None).is_err());

    let tabs = engine.widgets().get_as::<TabView>(id).unwrap().tabs();
    let drafts = engine.widgets().get_as::<Button>(tabs[1]).unwrap();

    assert_eq!(drafts.get_badge(), Some(&Badge::Count(5)));
    assert!(texts(&painted(drafts)).contains(&"5".to_string()));

    let inbox = engine.widgets().get_as::<Button>(tabs[0]).unwrap();

    assert!(inbox.get_badge().is_none());
}

#[test]
fn a_list_row_shows_a_badge_at_the_right_inverted_when_selected() {
    let mut engine: Engine<()> = Engine::new(size(400, 400), 60);
    let id = engine.add_widget(
        ListView::new(VecModel::new(["Inbox", "Updates"]))
            .at(10, 10)
            .size(200, 102)
            .row_style(|row| {
                if row == 0 {
                    RowStyle::default().with_badge(Badge::Count(12))
                } else {
                    RowStyle::default()
                }
            }),
    );
    let mut backend = HeadlessBackend::new(size(400, 400));

    engine.widgets().draw_loop(&mut backend);

    let rows = engine
        .widgets()
        .get_as::<ListView>(id)
        .unwrap()
        .typed_parts()
        .rows;
    let row = engine.widgets().get_as::<ListRow>(rows[0]).unwrap();
    let calls = painted(row);
    let at = box_of(&calls, Color::BLACK).unwrap();

    assert_eq!(row.badge(), Some(&Badge::Count(12)));
    assert!(texts(&calls).contains(&"12".to_string()));
    assert!(at.x > 100);
    // The text stops short of the badge.
    assert!(calls.iter().any(|c| matches!(
        c, PaintCall::Text(r, t, _) if t == "Inbox" && r.x + r.w as i32 <= at.x
    )));

    engine
        .widgets()
        .get_as_mut::<ListView>(id)
        .unwrap()
        .select(0);
    engine.widgets().draw_loop(&mut backend);

    let row = engine.widgets().get_as::<ListRow>(rows[0]).unwrap();

    assert!(box_of(&painted(row), Color::WHITE).is_some());

    let plain = engine.widgets().get_as::<ListRow>(rows[1]).unwrap();

    assert!(plain.badge().is_none());
}
