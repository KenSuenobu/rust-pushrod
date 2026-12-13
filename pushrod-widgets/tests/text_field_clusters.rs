// TextField grapheme cluster tests: the caret moves, deletes and selects by user-perceived
// character (extended grapheme cluster), never by code point.  Input goes through the WidgetCache
// and painting to a RecordingPainter, so no window is opened.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::text::boundaries::{cluster_count, is_boundary};
use pushrod::text::{BackspaceUnit, KeyBindings};
use pushrod::widget::Widget;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// `é` written as `e` + combining acute accent.
const ACCENT: &str = "e\u{301}";

/// A family emoji: man, ZWJ, woman, ZWJ, girl.
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

/// A flag: two regional indicators.
const FLAG: &str = "\u{1F1EF}\u{1F1F5}";

/// A Hangul syllable written as separate jamo (leading consonant, vowel, trailing consonant).
const JAMO: &str = "\u{1100}\u{1161}\u{11A8}";

/// The issue's table, one cluster per row.
const ROWS: [&str; 4] = [ACCENT, FAMILY, FLAG, JAMO];

fn painted(widget: &dyn Widget) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    widget.paint(&mut p);
    p.calls
}

/// A cache with the field at window position (10, 10) under a root panel, painted once (so the
/// mouse can be mapped to characters), focused by a click, with the caret at the end.
fn focused(field: TextField) -> (WidgetCache, u32) {
    let mut cache = WidgetCache::new();

    cache.set_key_bindings(KeyBindings::pc());
    cache.add(Box::new(Panel::new().at(0, 0).size(400, 200)));

    let id = cache.add_child(0, Box::new(field.at(10, 10)));

    repaint(&mut cache, id);
    cache.handle_event(down(12, 20));
    cache.handle_event(up(12, 20));
    cache.handle_event(key(Key::End));
    (cache, id)
}

fn repaint(cache: &mut WidgetCache, id: u32) {
    painted(get(cache, id));
}

fn get(cache: &WidgetCache, id: u32) -> &TextField {
    cache.get_as::<TextField>(id).unwrap()
}

fn down(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseDown {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

fn up(x: i32, y: i32) -> InputEvent {
    InputEvent::MouseUp {
        position: point(x, y),
        button: MouseButton::Left,
        clicks: 1,
    }
}

fn point(x: i32, y: i32) -> pushrod::geometry::Point {
    pushrod::geometry::point(x, y)
}

fn press(key: Key, modifiers: Modifiers) -> InputEvent {
    InputEvent::KeyDown {
        key,
        modifiers,
        repeat: false,
    }
}

fn key(key: Key) -> InputEvent {
    press(key, Modifiers::empty())
}

/// Sends a key and repaints, so the next click maps against the current text.
fn send(cache: &mut WidgetCache, id: u32, event: InputEvent) {
    cache.handle_event(event);
    repaint(cache, id);
}

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

#[test]
fn left_and_right_step_over_each_cluster_whole() {
    for row in ROWS {
        let len = row.chars().count();
        let (mut cache, id) = focused(TextField::new().with_text(&format!("a{row}b")));

        assert_eq!(get(&cache, id).caret(), len + 2);

        send(&mut cache, id, key(Key::Left));
        assert_eq!(get(&cache, id).caret(), len + 1, "{row:?}");
        send(&mut cache, id, key(Key::Left));
        assert_eq!(get(&cache, id).caret(), 1, "{row:?}");
        send(&mut cache, id, key(Key::Right));
        assert_eq!(get(&cache, id).caret(), len + 1, "{row:?}");
    }
}

#[test]
fn shift_selections_take_the_whole_cluster() {
    for row in ROWS {
        let (mut cache, id) = focused(TextField::new().with_text(&format!("a{row}b")));

        send(&mut cache, id, key(Key::Left));
        send(&mut cache, id, press(Key::Left, Modifiers::SHIFT));
        assert_eq!(get(&cache, id).selected_text(), row);

        send(&mut cache, id, key(Key::Home));
        send(&mut cache, id, key(Key::Right));
        send(&mut cache, id, press(Key::Right, Modifiers::SHIFT));
        assert_eq!(get(&cache, id).selected_text(), row);
    }
}

#[test]
fn backspace_and_delete_remove_the_whole_cluster() {
    for row in ROWS {
        let (mut cache, id) = focused(TextField::new().with_text(&format!("a{row}b")));

        send(&mut cache, id, key(Key::Left));
        send(&mut cache, id, key(Key::Backspace));
        assert_eq!(get(&cache, id).text(), "ab", "{row:?}");
        assert_eq!(get(&cache, id).caret(), 1);

        let (mut cache, id) = focused(TextField::new().with_text(&format!("a{row}b")));

        send(&mut cache, id, key(Key::Home));
        send(&mut cache, id, key(Key::Right));
        send(&mut cache, id, key(Key::Delete));
        assert_eq!(get(&cache, id).text(), "ab", "{row:?}");
        assert_eq!(get(&cache, id).caret(), 1);
    }
}

#[test]
fn a_click_never_lands_inside_a_cluster() {
    let text = format!("a{}b", ROWS.concat());
    let (mut cache, id) = focused(TextField::new().with_text(&text));
    let all = chars(&text);

    for x in 0..230 {
        cache.handle_event(down(x, 20));
        cache.handle_event(up(x, 20));

        let caret = get(&cache, id).caret();

        assert!(is_boundary(&all, caret), "x {x}: caret {caret}");
    }
}

#[test]
fn backspace_by_code_point_removes_only_the_last_code_point() {
    let field = TextField::new().backspace_by(BackspaceUnit::CodePoint);

    assert_eq!(field.get_backspace_by(), BackspaceUnit::CodePoint);

    let (mut cache, id) = focused(field.with_text(&format!("a{ACCENT}")));

    send(&mut cache, id, key(Key::Backspace));
    assert_eq!(get(&cache, id).text(), "ae");
    assert_eq!(get(&cache, id).caret(), 2);

    // Delete still removes a whole cluster.
    let (mut cache, id) = focused(
        TextField::new()
            .backspace_by(BackspaceUnit::CodePoint)
            .with_text(&format!("{FAMILY}b")),
    );

    send(&mut cache, id, key(Key::Home));
    send(&mut cache, id, key(Key::Delete));
    assert_eq!(get(&cache, id).text(), "b");
}

#[test]
fn backspace_by_is_a_property() {
    let mut field = TextField::new();

    assert_eq!(field.get_backspace_by(), BackspaceUnit::Cluster);
    assert_eq!(
        field.set_property("backspace_by", &PropertyValue::Text("code_point".into())),
        Ok(true)
    );
    assert_eq!(field.get_backspace_by(), BackspaceUnit::CodePoint);
    assert!(
        field
            .set_property("backspace_by", &PropertyValue::Text("word".into()))
            .is_err()
    );
    assert!(field.properties().iter().any(|p| p.name == "backspace_by"));
}

#[test]
fn max_length_counts_clusters() {
    let (mut cache, id) = focused(TextField::new().max_length(3));

    for emoji in [FAMILY, FLAG, FAMILY] {
        cache.handle_event(InputEvent::Text(emoji.to_string()));
    }

    assert_eq!(get(&cache, id).text(), format!("{FAMILY}{FLAG}{FAMILY}"));

    // A fourth is refused; a combining mark joins the last character, so it still fits.
    cache.handle_event(InputEvent::Text(FLAG.to_string()));
    assert_eq!(cluster_count(&chars(&get(&cache, id).text())), 3);
    cache.handle_event(InputEvent::Text("\u{301}".to_string()));
    assert!(get(&cache, id).text().ends_with("\u{301}"));
}

#[test]
fn set_text_and_paste_truncate_to_whole_clusters() {
    let field = TextField::new()
        .max_length(2)
        .with_text(&format!("{FAMILY}{FLAG}{JAMO}"));

    assert_eq!(field.text(), format!("{FAMILY}{FLAG}"));

    let (mut cache, id) = focused(TextField::new().max_length(2));

    cache.handle_event(InputEvent::Text(format!("{ACCENT}{FAMILY}{FLAG}")));
    assert_eq!(get(&cache, id).text(), format!("{ACCENT}{FAMILY}"));
}

#[test]
fn a_password_shows_one_bullet_per_cluster() {
    let text = ROWS.concat();
    let (cache, id) = focused(TextField::new().password().with_text(&text));
    let texts: Vec<String> = painted(get(&cache, id))
        .into_iter()
        .filter_map(|c| match c {
            PaintCall::Text(_, t, _) => Some(t),
            _ => None,
        })
        .collect();

    assert_eq!(texts, vec!["\u{2022}".repeat(ROWS.len())]);
    assert_eq!(
        get(&cache, id).accessibility().value,
        Some("*".repeat(ROWS.len()))
    );
}

#[test]
fn a_password_steps_and_clicks_by_cluster() {
    let text = ROWS.concat();
    let all = chars(&text);
    let (mut cache, id) = focused(TextField::new().password().with_text(&text));

    send(&mut cache, id, key(Key::Left));
    assert_eq!(get(&cache, id).caret(), all.len() - 3);

    for x in 0..230 {
        cache.handle_event(down(x, 20));
        cache.handle_event(up(x, 20));
        assert!(is_boundary(&all, get(&cache, id).caret()));
    }
}

#[test]
fn word_movement_uses_unicode_word_bounds() {
    let (mut cache, id) = focused(TextField::new().with_text("can't stop, 3.14"));

    send(&mut cache, id, press(Key::Left, Modifiers::CTRL));
    assert_eq!(get(&cache, id).caret(), 12);
    send(&mut cache, id, press(Key::Left, Modifiers::CTRL));
    assert_eq!(get(&cache, id).caret(), 6);
    send(&mut cache, id, press(Key::Left, Modifiers::CTRL));
    assert_eq!(get(&cache, id).caret(), 0);
    send(&mut cache, id, press(Key::Right, Modifiers::CTRL));
    assert_eq!(get(&cache, id).caret(), 5);
}

#[test]
fn a_masked_field_keeps_no_word_stops() {
    let (mut cache, id) = focused(TextField::new().password().with_text("can't stop"));

    send(&mut cache, id, press(Key::Left, Modifiers::CTRL));
    assert_eq!(get(&cache, id).caret(), 0);
}

/// A small, seeded pseudo-random generator (xorshift64), so the property test is repeatable
/// without a test-only crate.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The pieces random text is built from: ASCII, combining marks, ZWJ emoji and their parts,
/// flags and lone regional indicators, and Hangul jamo.
const PIECES: [&str; 16] = [
    "a",
    "Z",
    " ",
    ".",
    "7",
    "\u{301}",
    "\u{308}",
    "\u{200D}",
    "\u{1F468}",
    FAMILY,
    "\u{1F1EF}",
    FLAG,
    "\u{1100}",
    "\u{1161}",
    "\u{11A8}",
    JAMO,
];

fn random_text(rng: &mut Rng) -> String {
    (0..rng.below(12))
        .map(|_| PIECES[rng.below(PIECES.len())])
        .collect()
}

/// One random edit, chosen from the keys, typing, pasting and clicking.
fn random_edit(rng: &mut Rng) -> InputEvent {
    let keys = [
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::Backspace,
        Key::Delete,
    ];
    let modifiers = [
        Modifiers::empty(),
        Modifiers::SHIFT,
        Modifiers::CTRL,
        Modifiers::CTRL | Modifiers::SHIFT,
    ];

    match rng.below(4) {
        0 | 1 => press(
            keys[rng.below(keys.len())],
            modifiers[rng.below(modifiers.len())],
        ),
        2 => InputEvent::Text(PIECES[rng.below(PIECES.len())].to_string()),
        _ => down(rng.below(230) as i32, 20),
    }
}

#[test]
fn random_edits_never_leave_the_caret_or_selection_inside_a_cluster() {
    let mut rng = Rng(0x5eed_1234_abcd_0001);

    for round in 0..300 {
        let mut field = TextField::new();

        match round % 4 {
            1 => field = field.max_length(1 + rng.below(6)),
            2 => field = field.password(),
            3 => field = field.backspace_by(BackspaceUnit::CodePoint),
            _ => {}
        }

        let field = field.with_text(&random_text(&mut rng));
        let (mut cache, id) = focused(field);

        for _ in 0..40 {
            let event = random_edit(&mut rng);

            cache.handle_event(event);
            cache.handle_event(up(0, 20));
            repaint(&mut cache, id);

            let field = get(&cache, id);
            let all = chars(&field.text());
            let selection = field.accessibility().selection.unwrap();

            assert!(
                is_boundary(&all, field.caret()),
                "round {round}: caret {} in {all:?}",
                field.caret()
            );

            if round % 4 == 2 {
                // A hidden password reports the selection in clusters, as drawn.
                assert!(selection.anchor <= cluster_count(&all), "round {round}");
                assert!(selection.caret <= cluster_count(&all), "round {round}");
            } else {
                assert_eq!(selection.caret, field.caret());
                assert!(
                    is_boundary(&all, selection.anchor),
                    "round {round}: anchor {} in {all:?}",
                    selection.anchor
                );
            }

            if round % 4 == 1 {
                assert!(cluster_count(&all) <= 6, "round {round}: {all:?}");
            }
        }
    }
}
