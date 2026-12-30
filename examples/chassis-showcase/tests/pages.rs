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

//! What the pages do, without a window: each test opens a page of the Chassis Showcase through
//! its button in the page list, drives it with input events, and checks its widgets.  The
//! widgets are found by the ID constants Chassis generated from the project's forms.

use chassis_showcase::app::{self, AppState};
use chassis_showcase::generated::ids;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::focus::FocusRing;
use pushrod::form::FormIndex;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::Alert;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::message_bar::MessageBar;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Builds the application in a window tall enough to show any page whole.
fn start() -> (Engine<AppState>, AppState) {
    let mut engine: Engine<AppState> = Engine::new(size(1100, 2100), 30);
    let mut state = app::build(&mut engine, None).expect("the project's forms load");

    engine.run_idle(&mut state);
    settle(&mut engine);
    (engine, state)
}

/// Draws a few frames, so layouts run and animations finish.
fn settle(engine: &mut Engine<AppState>) {
    let mut backend = HeadlessBackend::new(size(1100, 2100));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }
}

/// Opens a page by clicking its button in the page list.
fn open(engine: &mut Engine<AppState>, state: &mut AppState, name: &str) {
    let (button, _) = state
        .buttons
        .iter()
        .copied()
        .find(|(_, index)| state.pages[*index].info.name == name)
        .unwrap_or_else(|| panic!("no page named {name}"));

    click_widget(engine, state, button);
    assert!(state.showing(name), "{name} is showing");
}

/// Returns the widget a form object became.
fn widget(state: &AppState, index: FormIndex) -> WidgetId {
    state.widget(index).expect("the form holds the widget")
}

/// Returns the middle of a widget, in window coordinates.
fn center(engine: &mut Engine<AppState>, id: WidgetId) -> Point {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// Clicks the middle of a widget.
fn click_widget(engine: &mut Engine<AppState>, state: &mut AppState, id: WidgetId) {
    let position = center(engine, id);

    click_at(engine, state, position);
}

/// Clicks the middle of the widget a form object became.
fn click(engine: &mut Engine<AppState>, state: &mut AppState, index: FormIndex) {
    let id = widget(state, index);

    click_widget(engine, state, id);
}

/// Clicks a point with the left mouse button.
fn click_at(engine: &mut Engine<AppState>, state: &mut AppState, position: Point) {
    engine.dispatch(
        InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    engine.dispatch(
        InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        },
        state,
    );
    settle(engine);
}

/// Reads a text widget.
fn text_of(engine: &mut Engine<AppState>, id: WidgetId) -> String {
    engine.widgets().get_as::<Text>(id).unwrap().get_text()
}

#[test]
fn the_focus_page_labels_its_fields_and_switches_the_focus_ring() {
    use ids::focus_and_tab_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Focus and Tab");

    let always = widget(&state, w::ALWAYS);

    assert_eq!(engine.widgets().focus_ring(), FocusRing::Keyboard);

    click_widget(&mut engine, &mut state, always);
    assert_eq!(engine.widgets().focus_ring(), FocusRing::Always);

    // Leaving the page gives the other pages the keyboard-only ring back.
    open(&mut engine, &mut state, "Text");
    assert_eq!(engine.widgets().focus_ring(), FocusRing::Keyboard);
}

#[test]
fn a_dialog_page_button_opens_a_modal_alert_and_reports_the_choice() {
    use ids::dialogs_and_alerts_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Dialogs and Alerts");
    click(&mut engine, &mut state, w::WARNING);

    let modal = engine.widgets().top_modal().expect("the alert is open");
    let cancel = *engine
        .widgets()
        .get_as::<Alert>(modal)
        .unwrap()
        .typed_parts()
        .buttons
        .last()
        .unwrap();

    click_widget(&mut engine, &mut state, cancel);

    assert!(engine.widgets().top_modal().is_none());
    assert_eq!(
        text_of(&mut engine, widget(&state, w::RESULT)),
        "Cancel (button 1)"
    );
}

#[test]
fn the_flow_layout_wraps_its_tags_and_reflows_when_narrowed() {
    use ids::flow_layout_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Flow Layout");

    let wide = widget(&state, w::WIDE);
    let tags = engine.widgets().children_of(wide).to_vec();
    let rows = |engine: &mut Engine<AppState>| {
        let mut tops: Vec<i32> = tags
            .iter()
            .map(|id| engine.widgets().get(*id).unwrap().get_origin().y)
            .collect();

        tops.dedup();
        tops.len()
    };

    assert_eq!(rows(&mut engine), 2, "as in the mockup's wide panel");

    // Press the far left of the slider's track: the knob jumps to the narrowest width.
    let origin = engine.widgets().absolute_origin(widget(&state, w::WIDTH));

    click_at(&mut engine, &mut state, point(origin.x + 1, origin.y + 12));
    settle(&mut engine);

    assert_eq!(rows(&mut engine), 3, "a narrow panel wraps onto more rows");
}

#[test]
fn the_grid_layout_spans_the_zero_key_and_stretches_when_widened() {
    use ids::grid_layout_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Grid Layout");

    let widths = |engine: &mut Engine<AppState>, panel| {
        let keys = engine.widgets().children_of(panel).to_vec();

        keys.iter()
            .map(|id| engine.widgets().get(*id).unwrap().get_size().w)
            .collect::<Vec<u32>>()
    };
    let narrow = widths(&mut engine, widget(&state, w::NARROW));
    let wide = widths(&mut engine, widget(&state, w::WIDE));

    // The display spans the four columns; child 13 is the 0 key, two columns wide.
    assert_eq!(narrow[0], 196, "a 220 pixel keypad less its margins");
    assert_eq!(narrow[13], narrow[1] + narrow[2] + 6, "as in the mockup");
    assert!(wide[1] > narrow[1], "the wide keypad's columns stretch");

    // Press the far left of the slider's track: the wide keypad narrows to 220 pixels.
    let origin = engine.widgets().absolute_origin(widget(&state, w::WIDTH));

    click_at(&mut engine, &mut state, point(origin.x + 1, origin.y + 12));
    settle(&mut engine);

    assert_eq!(widths(&mut engine, widget(&state, w::WIDE)), narrow);
}

#[test]
fn the_form_layout_reflows_when_the_form_is_narrowed() {
    use ids::form_layout_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Form Layout");

    let form = widget(&state, w::FORM);
    let origin = engine.widgets().absolute_origin(widget(&state, w::WIDTH));

    click_at(&mut engine, &mut state, point(origin.x + 1, origin.y + 12));
    settle(&mut engine);

    assert!(engine.widgets().get(form).unwrap().get_size().w < 440);
}

#[test]
fn the_form_validation_page_marks_a_left_field_and_refuses_ok_until_fixed() {
    use ids::form_validation_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Form Validation");

    let (name, email, ok) = (
        widget(&state, w::NAME),
        widget(&state, w::EMAIL),
        widget(&state, w::OK),
    );
    let message = |engine: &mut Engine<AppState>, id| {
        engine
            .widgets()
            .get_as::<TextField>(id)
            .unwrap()
            .validation_message()
            .map(str::to_string)
    };

    // The rules come from the form file: typing marks nothing; leaving the field marks it and
    // turns OK off.
    click_widget(&mut engine, &mut state, email);
    engine.dispatch(InputEvent::Text("jo@".into()), &mut state);
    assert_eq!(message(&mut engine, email), None);

    click_widget(&mut engine, &mut state, name);
    assert_eq!(
        message(&mut engine, email).as_deref(),
        Some("Enter a whole address, like jo@example.com")
    );
    assert!(!engine.widgets().get(ok).unwrap().is_enabled());

    // Fixing both turns OK on, and OK saves.
    engine.dispatch(InputEvent::Text("Jo Example".into()), &mut state);
    click_widget(&mut engine, &mut state, email);
    engine.dispatch(InputEvent::Text("example.com".into()), &mut state);
    settle(&mut engine);
    assert_eq!(message(&mut engine, email), None);
    assert!(engine.widgets().get(ok).unwrap().is_enabled());

    click_widget(&mut engine, &mut state, ok);
    assert_eq!(
        text_of(&mut engine, widget(&state, w::STATUS)),
        "Saved Jo Example <jo@example.com>"
    );
}

#[test]
fn the_form_validation_page_can_leave_ok_on_while_the_form_shows_an_error() {
    use ids::form_validation_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Form Validation");
    click(&mut engine, &mut state, w::DISABLE_OK);

    // Leave the email field with half an address: it is marked, and OK stays on.
    click(&mut engine, &mut state, w::EMAIL);
    engine.dispatch(InputEvent::Text("jo@".into()), &mut state);
    click(&mut engine, &mut state, w::NAME);

    let ok = widget(&state, w::OK);

    assert!(engine.widgets().get(ok).unwrap().is_enabled());

    click(&mut engine, &mut state, w::OK);
    assert_eq!(
        text_of(&mut engine, widget(&state, w::STATUS)),
        "Not saved: 2 fields need fixing"
    );
}

#[test]
fn the_localization_page_switches_the_application_locale() {
    use ids::localization_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Localization");
    click(&mut engine, &mut state, w::DE_OPEN);

    assert_eq!(engine.locale().tag(), "de-DE");

    // The LocaleChanged note shows under the German panel only.
    let shown: Vec<bool> = [w::EN_NOTE, w::DE_NOTE, w::FR_NOTE]
        .into_iter()
        .map(|note| {
            !engine
                .widgets()
                .get(widget(&state, note))
                .unwrap()
                .is_hidden()
        })
        .collect();

    assert_eq!(shown, [false, true, false]);
    assert_eq!(
        text_of(&mut engine, widget(&state, w::SUMMARY)),
        "de-DE: due 24.11.2026, weeks start on Montag"
    );
}

#[test]
fn the_layers_page_moves_and_hides_the_box_and_shows_the_textures() {
    use ids::layers_page as w;
    use pushrod::cache::CacheHint;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Layers");

    let moving = widget(&state, w::MOVING);
    let hints: Vec<CacheHint> = [w::PARENT_LINE, w::AUTO_LINE, w::OWN_LINE, w::MOVING]
        .into_iter()
        .map(|line| {
            engine
                .widgets()
                .get(widget(&state, line))
                .unwrap()
                .cache_hint()
        })
        .collect();

    assert_eq!(
        hints,
        vec![
            CacheHint::Parent,
            CacheHint::Auto,
            CacheHint::Own,
            CacheHint::Own
        ]
    );

    click(&mut engine, &mut state, w::MOVE);
    assert_eq!(
        engine.widgets().get(moving).unwrap().get_origin(),
        point(70, 78)
    );

    click(&mut engine, &mut state, w::HIDE);
    assert!(engine.widgets().get(moving).unwrap().is_hidden());

    click(&mut engine, &mut state, w::REFRESH);

    let readout = text_of(&mut engine, widget(&state, w::READOUT));

    assert!(readout.starts_with("Textures: "), "{readout}");
    assert!(readout.contains("KiB"), "{readout}");
}

#[test]
fn the_system_preferences_page_pretends_and_puts_the_system_back_on_leaving() {
    use ids::system_preferences_page as w;

    let (mut engine, mut state) = start();
    let before = engine.system_preferences();

    open(&mut engine, &mut state, "System Preferences");
    click(&mut engine, &mut state, w::ASK_DARK);

    assert!(engine.system_preferences().dark != before.dark);
    assert!(
        text_of(&mut engine, widget(&state, w::NOTE)).starts_with("PreferencesChanged("),
        "the note names what changed"
    );

    open(&mut engine, &mut state, "Text");
    assert_eq!(engine.system_preferences(), before);

    // Coming back, the check box shows the system as it is again.
    open(&mut engine, &mut state, "System Preferences");

    let ask_dark = widget(&state, w::ASK_DARK);

    assert_eq!(
        engine
            .widgets()
            .get_as::<CheckBox>(ask_dark)
            .unwrap()
            .is_checked(),
        before.dark
    );
}

#[test]
fn the_design_mode_page_designs_its_form_and_runs_again_after() {
    use ids::design_mode_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Design Mode");
    click(&mut engine, &mut state, w::DESIGN);
    assert!(engine.design_mode().is_some());

    open(&mut engine, &mut state, "Text");
    assert!(engine.design_mode().is_none());
}

#[test]
fn the_resource_form_page_shows_the_contact_form_inside_its_host() {
    use ids::form_from_resource_file_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Form from a Resource File");

    assert_eq!(
        text_of(&mut engine, widget(&state, w::TITLE)),
        "Contact form: FormId(1), loaded from showcase.prsc"
    );

    let host = widget(&state, w::CONTACT_HOST);
    let forms = engine.widgets().children_of(host).to_vec();

    assert_eq!(forms.len(), 1, "the contact form is loaded into the host");
    assert!(!engine.widgets().children_of(forms[0]).is_empty());
}

#[test]
fn the_message_bar_page_hides_and_shows_its_bar() {
    use ids::message_bar_page as w;

    let (mut engine, mut state) = start();

    engine.set_reduced_motion(true);
    open(&mut engine, &mut state, "Message Bar");

    let bar = state.built("message_bar.bar").expect("setup built the bar");

    let is_open = |engine: &mut Engine<AppState>| {
        engine
            .widgets()
            .get_as::<MessageBar>(bar)
            .unwrap()
            .is_open()
    };

    assert!(is_open(&mut engine));

    click(&mut engine, &mut state, w::HIDE);
    assert!(!is_open(&mut engine));

    click(&mut engine, &mut state, w::SHOW);
    assert!(is_open(&mut engine));
}

#[test]
fn the_egui_page_sends_the_fields_text_to_the_panel() {
    use ids::egui_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "egui");

    let field = widget(&state, w::NAME);
    let status = widget(&state, w::STATUS);

    engine
        .widgets()
        .get_as_mut::<TextField>(field)
        .unwrap()
        .set_text("Grace");
    click(&mut engine, &mut state, w::SEND);

    assert_eq!(text_of(&mut engine, status), "egui says: Grace, 6.0");
}

#[test]
fn the_tray_page_shows_pauses_and_puts_everything_back_on_leaving() {
    use ids::tray_icon_page as w;

    let (mut engine, mut state) = start();

    open(&mut engine, &mut state, "Tray Icon");

    let (show, pause) = (widget(&state, w::SHOW), widget(&state, w::PAUSE));
    let label = |engine: &mut Engine<AppState>, id| {
        engine.widgets().get_as::<Button>(id).unwrap().get_text()
    };

    click(&mut engine, &mut state, w::SHOW);
    click(&mut engine, &mut state, w::PAUSE);

    assert!(state.page_data.tray.is_some());
    assert_eq!(label(&mut engine, show), "Remove tray icon");
    assert_eq!(label(&mut engine, pause), "Resume syncing");

    open(&mut engine, &mut state, "Text");

    assert!(state.page_data.tray.is_none());
    assert!(!state.page_data.tray_paused);
    assert_eq!(label(&mut engine, show), "Show tray icon");
    assert_eq!(label(&mut engine, pause), "Pause syncing");
}
