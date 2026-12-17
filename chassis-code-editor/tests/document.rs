//! Tests for `Document`, `Transaction`, and `Selection`: lines, positions, graphemes, edits,
//! and inverses, with multi-byte text.

use std::ops::Range;

use chassis_code_editor::{Document, EditError, Position, Selection, Transaction};

#[test]
fn empty_document_has_one_line() {
    let document = Document::new();
    assert!(document.is_empty());
    assert_eq!(document.line_count(), 1);
    assert_eq!(document.line(0), "");
    assert_eq!(document.line_end(0), 0);
}

#[test]
fn lines_exclude_their_endings() {
    let document = Document::from_text("one\r\ntwo\nthree\n");
    assert_eq!(document.line_count(), 4);
    assert_eq!(document.line(0), "one");
    assert_eq!(document.line(1), "two");
    assert_eq!(document.line(2), "three");
    assert_eq!(document.line(3), "");
    assert_eq!(document.line_start(1), 5);
    assert_eq!(document.line_end(0), 3);
    assert_eq!(
        document.line_of(4),
        0,
        "the \\n belongs to the line it ends"
    );
    // A line past the end reads as the last line.
    assert_eq!(document.line(99), "");
}

#[test]
fn only_line_feed_starts_a_line() {
    // A lone carriage return or a Unicode line separator does not split the line.
    let document = Document::from_text("a\rb\u{2028}c");
    assert_eq!(document.line_count(), 1);
}

#[test]
fn positions_and_offsets_round_trip_with_multibyte_text() {
    let document = Document::from_text("añb\n日本語\n🦀x");
    // "日" starts line 1 at byte 5; "本" is 3 bytes later.
    assert_eq!(document.position(8), Position::new(1, 3));
    assert_eq!(document.offset(Position::new(1, 3)), 8);
    // A column inside a character snaps back to its start.
    assert_eq!(document.offset(Position::new(1, 4)), 8);
    // A column past the end of the line is its end.
    assert_eq!(document.offset(Position::new(0, 99)), 4);
    // A line past the end is the last line.
    assert_eq!(document.offset(Position::new(9, 0)), 15);
    for offset in 0..=document.len() {
        if document.is_char_boundary(offset) {
            assert_eq!(document.offset(document.position(offset)), offset);
        }
    }
}

#[test]
fn snap_and_char_boundaries() {
    let document = Document::from_text("é!");
    assert!(document.is_char_boundary(0));
    assert!(!document.is_char_boundary(1));
    assert!(document.is_char_boundary(2));
    assert!(document.is_char_boundary(3));
    assert!(!document.is_char_boundary(4));
    assert_eq!(document.snap(1), 0);
    assert_eq!(document.snap(100), 3);
}

#[test]
fn graphemes_step_over_clusters_and_line_endings() {
    // "e" + combining acute accent is one grapheme of three bytes; the flag is one of eight.
    let document = Document::from_text("e\u{301}🇯🇵\r\nz");
    assert_eq!(document.next_grapheme(0), 3);
    assert_eq!(document.next_grapheme(3), 11);
    assert_eq!(
        document.next_grapheme(11),
        13,
        "\\r\\n is stepped over as one"
    );
    assert_eq!(document.next_grapheme(13), 14);
    assert_eq!(document.next_grapheme(14), 14);
    assert_eq!(document.prev_grapheme(14), 13);
    assert_eq!(document.prev_grapheme(13), 11);
    assert_eq!(document.prev_grapheme(11), 3);
    assert_eq!(document.prev_grapheme(3), 0);
    assert_eq!(document.prev_grapheme(0), 0);
    assert_eq!(document.grapheme_column(11), 2);
    assert_eq!(document.offset_at_grapheme_column(0, 1), 3);
    assert_eq!(document.offset_at_grapheme_column(0, 9), 11);
}

#[test]
fn apply_replaces_ranges_against_the_original_text() {
    let mut document = Document::from_text("let a = b;");
    let transaction = Transaction::new()
        .replace(8..9, "größe")
        .replace(4..5, "ä")
        .insert(10, "\n");
    document.apply(&transaction).unwrap();
    assert_eq!(document.text(), "let ä = größe;\n");
    assert_eq!(document.line_count(), 2);
}

#[test]
fn inverse_restores_the_text() {
    let original = "fn 日本() {\n    x\n}\n";
    let mut document = Document::from_text(original);
    let transaction = Transaction::new()
        .insert(0, "pub ")
        .replace(3..9, "main")
        .delete(15..17)
        .insert(22, "// end\n");
    let inverse = document.apply(&transaction).unwrap();
    assert_eq!(document.text(), "pub fn main() {\n  x\n}\n// end\n");
    let redo = document.apply(&inverse).unwrap();
    assert_eq!(document.text(), original);
    document.apply(&redo).unwrap();
    assert_eq!(document.text(), "pub fn main() {\n  x\n}\n// end\n");
}

#[test]
fn inserts_at_one_offset_keep_their_order() {
    let mut document = Document::from_text("[]");
    let transaction = Transaction::new().insert(1, "a").insert(1, "b");
    let inverse = document.apply(&transaction).unwrap();
    assert_eq!(document.text(), "[ab]");
    document.apply(&inverse).unwrap();
    assert_eq!(document.text(), "[]");
}

#[test]
fn invalid_transactions_change_nothing() {
    let mut document = Document::from_text("añb");
    let cases = [
        (
            Transaction::new().insert(0, "x").delete(2..3),
            EditError::NotCharBoundary { offset: 2 },
        ),
        (
            Transaction::new().delete(1..9),
            EditError::OutOfBounds { offset: 9, len: 4 },
        ),
        (
            Transaction::new().replace(0..3, "x").replace(1..4, "y"),
            EditError::Overlap {
                first: 0..3,
                second: 1..4,
            },
        ),
        (
            Transaction::new().replace(Range { start: 3, end: 1 }, "x"),
            EditError::Reversed {
                range: Range { start: 3, end: 1 },
            },
        ),
    ];
    for (transaction, error) in cases {
        assert_eq!(document.apply(&transaction), Err(error.clone()));
        assert!(!error.to_string().is_empty());
        assert_eq!(document.text(), "añb");
    }
}

#[test]
fn slice_checks_its_range() {
    let document = Document::from_text("añb");
    assert_eq!(document.slice(1..3).unwrap(), "ñ");
    assert_eq!(
        document.slice(0..2),
        Err(EditError::NotCharBoundary { offset: 2 })
    );
}

#[test]
fn map_offset_follows_the_text() {
    let transaction = Transaction::new().replace(2..4, "xyz").insert(6, "!!");
    assert_eq!(transaction.map_offset(1), 1, "before a change: unchanged");
    assert_eq!(
        transaction.map_offset(2),
        2,
        "at the start of a replacement: unchanged"
    );
    assert_eq!(transaction.map_offset(3), 5, "inside: end of the new text");
    assert_eq!(
        transaction.map_offset(4),
        5,
        "at the end: moved by the growth"
    );
    assert_eq!(transaction.map_offset(6), 9, "at an insertion: after it");
    assert_eq!(transaction.map_offset(8), 11);
}

#[test]
fn selection_ends_ranges_and_positions() {
    let document = Document::from_text("ab\nçd");
    let selection = Selection::new(5, 1);
    assert_eq!(selection.start(), 1);
    assert_eq!(selection.end(), 5);
    assert_eq!(selection.range(), 1..5);
    assert!(!selection.is_empty());
    assert_eq!(selection.anchor_position(&document), Position::new(1, 2));
    assert_eq!(selection.caret_position(&document), Position::new(0, 1));
    assert!(Selection::caret_at(3).is_empty());
}

#[test]
fn selection_clamps_and_maps() {
    let document = Document::from_text("ç");
    let clamped = Selection::new(1, 50)
        .with_preferred_column(Some(4))
        .clamp(&document);
    assert_eq!(clamped, Selection::new(0, 2).with_preferred_column(Some(4)));

    let transaction = Transaction::new().insert(0, "日");
    let mapped = Selection::new(0, 2)
        .with_preferred_column(Some(4))
        .map(&transaction);
    assert_eq!(mapped, Selection::new(3, 5));
    assert_eq!(mapped.preferred_column(), None);
}

#[test]
fn display_writes_the_text() {
    let document = Document::from("héllo\n");
    assert_eq!(document.to_string(), "héllo\n");
}
