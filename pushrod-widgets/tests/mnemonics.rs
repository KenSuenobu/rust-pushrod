// Keyboard mnemonic tests: Alt+letter clicks buttons, toggles check boxes, and moves focus from a
// label to the next focusable widget; scoped to the top modal dialog; duplicates are reported.
// Sample text is fictional.

use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::cache::WidgetCache;
use pushrod::event::{EngineEvent, Event};
use pushrod::input::{InputEvent, Key, Modifiers};
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

fn form() -> WidgetCache {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(Panel::new().at(0, 0).size(400, 300)));
    cache
}

fn press(cache: &mut WidgetCache, c: char, modifiers: Modifiers) -> Vec<Event> {
    cache.handle_event(InputEvent::KeyDown {
        key: Key::Char(c),
        modifiers,
        repeat: false,
    })
}

fn engine(cache: &mut WidgetCache, events: Vec<Event>) -> Vec<EngineEvent> {
    events
        .into_iter()
        .chain(cache.take_pending_events())
        .filter_map(|event| match event {
            Event::Engine(engine) => Some(engine),
            _ => None,
        })
        .collect()
}

fn clicked(events: &[Event], id: u32) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::Clicked { id: i, .. } if *i == id))
}

#[test]
fn alt_letter_clicks_a_button() {
    let mut cache = form();
    let save = cache.add_child(0, Box::new(Button::new("_Save").at(10, 10).size(80, 24)));

    let events = press(&mut cache, 's', Modifiers::ALT);

    assert!(clicked(&events, save));
    assert!(
        engine(&mut cache, events)
            .iter()
            .any(|e| matches!(e, EngineEvent::MnemonicActivated { id, key: 's' } if *id == save))
    );
}

#[test]
fn the_letter_is_matched_without_regard_to_case() {
    let mut cache = form();
    let save = cache.add_child(0, Box::new(Button::new("_Save").at(10, 10).size(80, 24)));

    assert!(clicked(
        &press(&mut cache, 's', Modifiers::ALT | Modifiers::SHIFT),
        save
    ));
}

#[test]
fn alt_letter_toggles_a_check_box() {
    let mut cache = form();
    let id = cache.add_child(0, Box::new(CheckBox::new("_Remember me").at(10, 50)));

    let events = press(&mut cache, 'r', Modifiers::ALT);

    assert!(cache.get_as::<CheckBox>(id).unwrap().is_checked());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Toggled { checked: true, .. }))
    );

    press(&mut cache, 'r', Modifiers::ALT);

    assert!(!cache.get_as::<CheckBox>(id).unwrap().is_checked());
}

#[test]
fn a_label_moves_focus_to_the_next_focusable_widget() {
    let mut cache = form();

    cache.add_child(0, Box::new(CheckBox::new("Other").at(10, 100)));
    cache.add_child(0, Box::new(Text::new("_Name").with_mnemonic().at(10, 10)));

    let target = cache.add_child(0, Box::new(CheckBox::new("Field").at(100, 10)));

    let events = press(&mut cache, 'n', Modifiers::ALT);

    assert_eq!(cache.focused(), Some(target));
    assert!(
        engine(&mut cache, events)
            .iter()
            .any(|e| matches!(e, EngineEvent::MnemonicActivated { key: 'n', .. }))
    );
}

#[test]
fn the_bare_letter_works_when_no_text_editor_has_focus() {
    let mut cache = form();
    let save = cache.add_child(0, Box::new(Button::new("_Save").at(10, 10).size(80, 24)));

    assert!(clicked(&press(&mut cache, 's', Modifiers::empty()), save));
}

#[test]
fn control_and_command_do_not_activate_mnemonics() {
    let mut cache = form();
    let save = cache.add_child(0, Box::new(Button::new("_Save").at(10, 10).size(80, 24)));

    assert!(!clicked(&press(&mut cache, 's', Modifiers::CTRL), save));
    assert!(!clicked(&press(&mut cache, 's', Modifiers::GUI), save));
}

#[test]
fn disabled_and_hidden_widgets_are_skipped() {
    let mut cache = form();
    let save = cache.add_child(0, Box::new(Button::new("_Save").at(10, 10).size(80, 24)));

    cache.get_mut(save).unwrap().set_enabled(false);
    assert!(!clicked(&press(&mut cache, 's', Modifiers::ALT), save));

    cache.get_mut(save).unwrap().set_enabled(true);
    cache.get_mut(save).unwrap().set_hidden(true);
    assert!(!clicked(&press(&mut cache, 's', Modifiers::ALT), save));
}

#[test]
fn a_literal_underscore_is_not_a_mnemonic() {
    let mut cache = form();
    let id = cache.add_child(0, Box::new(Button::new("a__b").at(10, 10).size(80, 24)));

    assert!(!clicked(&press(&mut cache, 'b', Modifiers::ALT), id));
}

#[test]
fn only_the_top_modal_dialog_is_searched() {
    let mut cache = form();
    let behind = cache.add_child(0, Box::new(Button::new("_Save").at(10, 10).size(80, 24)));
    let dialog = cache.add_child(0, Box::new(Panel::new().at(100, 100).size(200, 100)));
    let inside = cache.add_child(
        dialog,
        Box::new(Button::new("_Save").at(10, 10).size(80, 24)),
    );

    cache.open_modal(dialog).unwrap();

    let events = press(&mut cache, 's', Modifiers::ALT);

    assert!(clicked(&events, inside));
    assert!(!clicked(&events, behind));
    assert!(cache.mnemonic_conflicts().is_empty());
}

#[test]
fn duplicates_are_reported_and_the_lowest_id_wins() {
    let mut cache = form();
    let first = cache.add_child(0, Box::new(Button::new("_Save").at(10, 10).size(80, 24)));
    let second = cache.add_child(0, Box::new(Button::new("Sa_ve").at(100, 10).size(80, 24)));

    assert_eq!(
        cache.mnemonic_conflicts(),
        vec![('s', vec![first]), ('v', vec![second])]
            .into_iter()
            .filter(|(_, ids)| ids.len() > 1)
            .collect::<Vec<_>>()
    );

    let third = cache.add_child(0, Box::new(Button::new("_Stop").at(200, 10).size(80, 24)));

    assert_eq!(cache.mnemonic_conflicts(), vec![('s', vec![first, third])]);

    let events = press(&mut cache, 's', Modifiers::ALT);

    assert!(clicked(&events, first));
    assert!(!clicked(&events, third));

    if cfg!(debug_assertions) {
        assert!(engine(&mut cache, events).iter().any(|e| matches!(
            e,
            EngineEvent::MnemonicConflict { key: 's', ids } if ids == &vec![first, third]
        )));
    }

    let _ = second;
}

/// The text a widget draws.
fn drawn_text(widget: &dyn Widget) -> Vec<String> {
    let mut p = RecordingPainter::default();

    widget.paint(&mut p);
    p.calls
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text),
            _ => None,
        })
        .collect()
}

/// Whether a widget draws a one-pixel-high line: a mnemonic's underline.
fn underlines(widget: &dyn Widget) -> bool {
    let mut p = RecordingPainter::default();

    widget.paint(&mut p);
    p.calls
        .iter()
        .any(|c| matches!(c, PaintCall::FillRect(r, _) if r.h == 1))
}

#[test]
fn text_draws_underscores_as_themselves_by_default() {
    let label = Text::new("SAVE_FAILED").size(200, 20);

    assert_eq!(drawn_text(&label), ["SAVE_FAILED"]);
    assert!(!underlines(&label));
    assert_eq!(label.mnemonic(), None);
    assert!(!label.has_mnemonic());
    assert_eq!(label.accessibility().name, "SAVE_FAILED");
}

#[test]
fn a_plain_label_is_not_a_mnemonic_target() {
    let mut cache = form();
    let other = cache.add_child(0, Box::new(CheckBox::new("Other").at(10, 100)));

    cache.add_child(0, Box::new(Text::new("_Name").at(10, 10)));
    cache.add_child(0, Box::new(CheckBox::new("Field").at(100, 10)));
    cache.set_focus(other);
    press(&mut cache, 'n', Modifiers::ALT);

    assert_eq!(cache.focused(), Some(other), "Alt+N does nothing");
}

#[test]
fn a_label_opts_in_to_a_mnemonic() {
    let mut label = Text::new("_Name").size(200, 20).with_mnemonic();

    assert_eq!(drawn_text(&label), ["Name"]);
    assert!(underlines(&label));
    assert_eq!(label.mnemonic(), Some('n'));
    assert_eq!(label.accessibility().name, "Name");

    label.set_mnemonic(false);
    assert_eq!(drawn_text(&label), ["_Name"]);
}

#[test]
fn interactive_widgets_keep_their_mnemonics() {
    let button = Button::new("_Save").size(80, 24);
    let check = CheckBox::new("_Remember me").size(200, 24);

    assert_eq!(drawn_text(&button), ["Save"]);
    assert!(underlines(&button));
    assert!(drawn_text(&check).contains(&"Remember me".to_string()));
    assert!(underlines(&check));
}

#[test]
fn a_text_field_shows_typed_underscores() {
    let mut field = TextField::new().size(200, 26);

    field.set_text("snake_case_name");
    assert!(drawn_text(&field).contains(&"snake_case_name".to_string()));
}

#[test]
fn a_button_without_a_mnemonic_draws_its_label_literally() {
    let button = Button::new("BELL_PRESSED").without_mnemonic().size(200, 24);

    assert_eq!(drawn_text(&button), ["BELL_PRESSED"]);
    assert!(!underlines(&button));
    assert_eq!(button.mnemonic(), None);

    let mut cache = form();
    let id = cache.add_child(
        0,
        Box::new(
            Button::new("_Save")
                .without_mnemonic()
                .at(10, 10)
                .size(80, 24),
        ),
    );

    assert!(!clicked(&press(&mut cache, 's', Modifiers::ALT), id));
}
