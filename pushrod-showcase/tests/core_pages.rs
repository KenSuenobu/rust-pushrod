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

//! The core feature pages: appearance, focus, dialogs, form layout, right-to-left layout, and
//! resource forms.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::resource::{FormId, ImageId, StringId};
use pushrod::widget::WidgetId;
use pushrod_showcase::resources;
use pushrod_showcase::shell::{self, ShowcaseState};
use pushrod_widgets::alert::Alert;
use pushrod_widgets::button::Button;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// Builds the shell headlessly and runs the first idle pass.
fn start() -> (Engine<ShowcaseState>, ShowcaseState) {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(1100, 2000), 30);
    let mut state = shell::build(&mut engine, None);

    engine.run_idle(&mut state);
    settle(&mut engine);
    (engine, state)
}

/// Draws frames until the layout settles.
fn settle(engine: &mut Engine<ShowcaseState>) {
    let mut backend = HeadlessBackend::new(size(1100, 2000));

    for _ in 0..3 {
        engine.widgets().draw_loop(&mut backend);
    }
}

/// Opens a page by name.
fn open(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, name: &str) -> WidgetId {
    let (button, _) = state
        .buttons
        .iter()
        .copied()
        .find(|(_, index)| state.registry.get(*index).unwrap().name() == name)
        .unwrap_or_else(|| panic!("no page named {name}"));

    click_widget(engine, state, button);
    state.page_root.unwrap()
}

/// Returns the center of a widget, in window coordinates.
fn center(engine: &mut Engine<ShowcaseState>, id: WidgetId) -> Point {
    let origin = engine.widgets().absolute_origin(id);
    let extent = engine.widgets().get(id).unwrap().get_size();

    point(
        origin.x + extent.w as i32 / 2,
        origin.y + extent.h as i32 / 2,
    )
}

/// Clicks the center of a widget.
fn click_widget(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, id: WidgetId) {
    let position = center(engine, id);

    click_at(engine, state, position);
}

/// Clicks a point with the left mouse button.
fn click_at(engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState, position: Point) {
    for down in [true, false] {
        let event = if down {
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        } else {
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            }
        };

        engine.dispatch(event, state);
    }

    settle(engine);
}

/// Returns the children of a widget that are of one type.
fn children_of_type<T: pushrod::widget::Widget>(
    engine: &mut Engine<ShowcaseState>,
    parent: WidgetId,
) -> Vec<WidgetId> {
    let cache = engine.widgets();

    cache
        .children_of(parent)
        .iter()
        .copied()
        .filter(|id| cache.get_as::<T>(*id).is_some())
        .collect()
}

#[test]
fn the_resource_file_on_disk_matches_the_builder() {
    assert_eq!(resources::FILE, resources::build().as_slice());
}

#[test]
fn typed_ids_match_the_names_in_the_file() {
    let set = resources::load();

    assert_eq!(
        set.find::<StringId>("FORM_TITLE"),
        Some(resources::FORM_TITLE)
    );
    assert_eq!(set.find::<StringId>("GREETING"), Some(resources::GREETING));
    assert_eq!(set.find::<StringId>("GOODBYE"), Some(resources::GOODBYE));
    assert_eq!(set.find::<ImageId>("LOGO"), Some(resources::LOGO));
    assert_eq!(
        set.find::<FormId>(resources::CONTACT_FORM_NAME),
        Some(resources::CONTACT_FORM)
    );
    assert_eq!(set.string(resources::GREETING), Some("Hello, Jane Doe"));
}

#[test]
fn the_resource_form_page_shows_the_loaded_form_every_visit() {
    let (mut engine, mut state) = start();

    for _ in 0..2 {
        let root = open(&mut engine, &mut state, "Form from a Resource File");
        let forms = children_of_type::<Panel>(&mut engine, root);

        assert_eq!(forms.len(), 1, "the form is on the page");
        assert_eq!(
            children_of_type::<TextField>(&mut engine, forms[0]).len(),
            2
        );
        assert_eq!(children_of_type::<Button>(&mut engine, forms[0]).len(), 2);

        open(&mut engine, &mut state, "Text");
    }
}

#[test]
fn the_resources_page_reads_strings_by_id() {
    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Strings and Images by ID");
    let texts: Vec<String> = children_of_type::<Text>(&mut engine, root)
        .into_iter()
        .map(|id| engine.widgets().get_as::<Text>(id).unwrap().get_text())
        .collect();

    assert!(
        texts
            .iter()
            .any(|t| t.ends_with("GREETING: Hello, Jane Doe"))
    );
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("ImageId(1) LOGO: 67 bytes"))
    );
}

#[test]
fn the_form_layout_reflows_when_the_form_is_narrowed() {
    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Form Layout");
    let slider = children_of_type::<Slider>(&mut engine, root)[0];
    let form = children_of_type::<Panel>(&mut engine, root)[0];
    let field = children_of_type::<TextField>(&mut engine, form)[0];
    let wide_x = engine.widgets().get(field).unwrap().get_origin().x;

    // Press the far left of the slider's track: the knob jumps to the narrowest width.
    let origin = engine.widgets().absolute_origin(slider);
    let target = point(origin.x + 1, origin.y + 12);

    click_at(&mut engine, &mut state, target);
    settle(&mut engine);

    assert!(engine.widgets().get(form).unwrap().get_size().w < 440);
    assert!(
        engine.widgets().get(field).unwrap().get_origin().x < wide_x,
        "the field moves under its label when the form is narrow"
    );
}

#[test]
fn the_flow_layout_wraps_its_tags_and_reflows_when_narrowed() {
    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Flow Layout");
    let slider = children_of_type::<Slider>(&mut engine, root)[0];
    let wide = children_of_type::<Panel>(&mut engine, root)[0];
    let tags = engine.widgets().children_of(wide).to_vec();
    let rows = |engine: &mut Engine<ShowcaseState>| {
        let mut tops: Vec<i32> = tags
            .iter()
            .map(|id| engine.widgets().get(*id).unwrap().get_origin().y)
            .collect();

        tops.dedup();
        tops.len()
    };

    assert_eq!(rows(&mut engine), 2, "as in the mockup's wide panel");

    // Press the far left of the slider's track: the knob jumps to the narrowest width.
    let origin = engine.widgets().absolute_origin(slider);

    click_at(&mut engine, &mut state, point(origin.x + 1, origin.y + 12));
    settle(&mut engine);

    assert_eq!(rows(&mut engine), 3, "a narrow panel wraps onto more rows");
}

#[test]
fn the_grid_layout_spans_the_zero_key_and_stretches_when_widened() {
    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Grid Layout");
    let slider = children_of_type::<Slider>(&mut engine, root)[0];
    let panels = children_of_type::<Panel>(&mut engine, root);
    let keys = |engine: &mut Engine<ShowcaseState>, panel| {
        let keys = children_of_type::<Button>(engine, panel);

        keys.iter()
            .map(|id| engine.widgets().get(*id).unwrap().get_size().w)
            .collect::<Vec<u32>>()
    };
    let narrow = keys(&mut engine, panels[0]);
    let wide = keys(&mut engine, panels[1]);

    // Key 12 is the 0 key: two columns and the gap between them.
    assert_eq!(narrow[12], narrow[0] + narrow[1] + 6, "as in the mockup");
    assert!(wide[0] > narrow[0], "the wide keypad's columns stretch");

    // Press the far left of the slider's track: the wide keypad narrows to 220 pixels.
    let origin = engine.widgets().absolute_origin(slider);

    click_at(&mut engine, &mut state, point(origin.x + 1, origin.y + 12));
    settle(&mut engine);

    assert_eq!(keys(&mut engine, panels[1]), narrow);
}

#[test]
fn a_dialog_page_button_opens_a_modal_alert_and_reports_the_choice() {
    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Dialogs and Alerts");
    let buttons = children_of_type::<Button>(&mut engine, root);

    click_widget(&mut engine, &mut state, buttons[1]);

    let modal = engine.widgets().top_modal().expect("the alert is open");
    let cancel = *alert_parts(&mut engine, modal).last().unwrap();

    assert!(
        engine
            .widgets()
            .get_as::<Alert>(modal)
            .unwrap()
            .button_index(cancel)
            .is_some()
    );

    click_widget(&mut engine, &mut state, cancel);

    assert!(engine.widgets().top_modal().is_none());

    let result = children_of_type::<Text>(&mut engine, root)
        .into_iter()
        .map(|id| engine.widgets().get_as::<Text>(id).unwrap().get_text())
        .collect::<Vec<_>>();

    assert!(
        result.iter().any(|t| t == "Cancel (button 1)"),
        "{result:?}"
    );
}

/// Returns an alert's button IDs, left to right.
fn alert_parts(engine: &mut Engine<ShowcaseState>, alert: WidgetId) -> Vec<WidgetId> {
    engine
        .widgets()
        .get_as::<Alert>(alert)
        .unwrap()
        .typed_parts()
        .buttons
}

#[test]
fn the_text_field_page_shows_the_input_method_off_and_kept_on_for_passwords() {
    use pushrod::input::TextInputPurpose;
    use pushrod::widget::Widget;
    use pushrod_widgets::text_field::MaskedInputMethod;

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Text Field");
    let fields = children_of_type::<TextField>(&mut engine, root);
    let purposes: Vec<_> = fields
        .iter()
        .map(|id| {
            let field = engine.widgets().get_as::<TextField>(*id).unwrap();

            (field.text_input_purpose(), field.get_masked_input_method())
        })
        .collect();

    // Name and City are normal fields; Password turns the input method off; PIN keeps it on.
    assert_eq!(
        purposes,
        vec![
            (TextInputPurpose::Text, MaskedInputMethod::Off),
            (TextInputPurpose::Text, MaskedInputMethod::Off),
            (TextInputPurpose::PasswordHidden, MaskedInputMethod::Off),
            (TextInputPurpose::Text, MaskedInputMethod::On),
            // Shortcuts, the three fields to paste into, then Clusters.
            (TextInputPurpose::Text, MaskedInputMethod::Off),
            (TextInputPurpose::Text, MaskedInputMethod::Off),
            (TextInputPurpose::Text, MaskedInputMethod::Off),
            (TextInputPurpose::Text, MaskedInputMethod::Off),
            (TextInputPurpose::Text, MaskedInputMethod::Off),
        ]
    );
}

#[test]
fn the_text_field_page_has_a_field_of_multi_code_point_characters() {
    use pushrod::text::boundaries::cluster_count;

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Text Field");
    let fields = children_of_type::<TextField>(&mut engine, root);
    let clusters = engine
        .widgets()
        .get_as::<TextField>(*fields.last().unwrap())
        .unwrap();
    let text: Vec<char> = clusters.text().chars().collect();

    // An accent, a family emoji, a flag and a Hangul syllable: more code points than characters.
    assert_eq!(cluster_count(&text), 10);
    assert!(text.len() > 10);
}

#[test]
fn the_text_field_page_binds_f2_to_select_all_in_one_field_only() {
    use pushrod::input::{InputEvent, Key, Modifiers};

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Text Field");
    let fields = children_of_type::<TextField>(&mut engine, root);
    let f2 = InputEvent::KeyDown {
        key: Key::F(2),
        modifiers: Modifiers::empty(),
        repeat: false,
    };
    let selected = |engine: &mut pushrod::engine::Engine<_>, id| {
        engine
            .widgets()
            .get_as::<TextField>(id)
            .unwrap()
            .selected_text()
    };

    // Name ignores F2; Shortcuts selects all with it.
    engine.widgets().set_focus(fields[0]);
    engine.dispatch(f2.clone(), &mut state);
    assert_eq!(selected(&mut engine, fields[0]), "");

    engine.widgets().set_focus(fields[4]);
    engine.dispatch(f2, &mut state);
    assert_eq!(selected(&mut engine, fields[4]), "Press F2 to select all");
}

#[test]
fn the_layers_page_moves_and_hides_the_box_and_shows_the_textures() {
    use pushrod::cache::CacheHint;

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Layers");
    let children = engine.widgets().children_of(root).to_vec();
    let tray = children[1];
    let lines = engine.widgets().children_of(tray).to_vec();
    let moving = *lines.last().unwrap();
    let buttons = children_of_type::<Button>(&mut engine, root);
    let hints: Vec<CacheHint> = lines
        .iter()
        .map(|id| engine.widgets().get(*id).unwrap().cache_hint())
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
    assert!(!engine.widgets().has_own_texture(lines[0]));
    assert!(engine.widgets().has_own_texture(moving));

    click_widget(&mut engine, &mut state, buttons[0]);
    assert_eq!(
        engine.widgets().get(moving).unwrap().get_origin(),
        point(70, 78)
    );

    click_widget(&mut engine, &mut state, buttons[1]);
    assert!(engine.widgets().get(moving).unwrap().is_hidden());

    click_widget(&mut engine, &mut state, buttons[2]);

    let readout = engine
        .widgets()
        .get_as::<Text>(children[5])
        .unwrap()
        .get_text();

    assert!(readout.starts_with("Textures: "), "{readout}");
    assert!(readout.contains("KiB"), "{readout}");
}

#[test]
fn the_layers_page_counts_partial_redraws() {
    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Layers");
    let children = engine.widgets().children_of(root).to_vec();
    let buttons = children_of_type::<Button>(&mut engine, root);
    let mut backend = HeadlessBackend::new(size(1100, 2000));

    // A window that keeps its last frame, as the SDL backends do; its first frame is whole.
    backend.partial_redraw = true;

    // Draw until the newly opened page has settled.
    for _ in 0..10 {
        if !engine.widgets().draw_loop(&mut backend) {
            break;
        }
    }

    backend.partial_frames.clear();

    // Moving the box redraws only where it was and where it is.
    let tray = children[1];
    let moving = *engine.widgets().children_of(tray).last().unwrap();
    let before = engine.widgets().visible_rect(moving).unwrap();

    engine
        .widgets()
        .get_mut(moving)
        .unwrap()
        .set_origin(point(70, 78));

    let after = engine.widgets().visible_rect(moving).unwrap();

    assert!(engine.widgets().draw_loop(&mut backend));
    assert_eq!(
        backend.partial_frames,
        vec![Rect::new(
            before.x,
            before.y,
            (after.x + after.w as i32 - before.x) as u32,
            before.h
        )]
    );

    click_widget(&mut engine, &mut state, buttons[2]);

    let readout = engine
        .widgets()
        .get_as::<Text>(children[7])
        .unwrap()
        .get_text();

    assert!(readout.starts_with("Partial redraws: "), "{readout}");
    assert!(readout.contains("Last: "), "{readout}");
}

#[test]
fn the_pointer_shapes_page_shows_each_shape_and_switches_styles_and_busy_states() {
    use pushrod::pointer::{Busy, PointerShape, PointerStyle};
    use pushrod_widgets::check_box::CheckBox;
    use pushrod_widgets::split_view::SplitView;

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Pointer Shapes");
    let children = engine.widgets().children_of(root).to_vec();
    let cells = engine.widgets().children_of(children[1]).to_vec();

    assert_eq!(cells.len(), PointerShape::ALL.len());

    for (cell, shape) in cells.iter().zip(PointerShape::ALL) {
        let at = center(&mut engine, *cell);

        engine.dispatch(InputEvent::MouseMove { position: at }, &mut state);
        assert_eq!(engine.widgets().pointer_shape(), shape);
    }

    settle(&mut engine);

    let readout = engine
        .widgets()
        .get_as::<Text>(children[15])
        .unwrap()
        .get_text();

    assert_eq!(readout, "PointerShapeChanged(cell)");

    let divider = engine
        .widgets()
        .get_as::<SplitView>(children[3])
        .unwrap()
        .dividers()[0];
    let on_divider = center(&mut engine, divider);

    engine.dispatch(
        InputEvent::MouseMove {
            position: on_divider,
        },
        &mut state,
    );
    assert_eq!(engine.widgets().pointer_shape(), PointerShape::ColumnResize);

    let boxes = children_of_type::<CheckBox>(&mut engine, root);

    click_widget(&mut engine, &mut state, boxes[0]);
    assert_eq!(engine.pointer_style(), PointerStyle::System);
    click_widget(&mut engine, &mut state, boxes[1]);
    assert!(!engine.hide_pointer_while_typing());
    click_widget(&mut engine, &mut state, boxes[3]);
    assert_eq!(engine.widgets().busy_for(children[3]), Busy::Wait);

    engine.dispatch(
        InputEvent::MouseMove {
            position: on_divider,
        },
        &mut state,
    );
    assert_eq!(engine.widgets().pointer_shape(), PointerShape::Wait);

    // Leaving the page puts everything back.
    open(&mut engine, &mut state, "Layers");
    assert_eq!(engine.pointer_style(), PointerStyle::Pushrod);
    assert!(engine.hide_pointer_while_typing());
    assert_eq!(engine.widgets().busy(), Busy::Idle);
}

#[test]
fn the_form_validation_page_marks_a_left_field_and_refuses_ok_until_fixed() {
    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Form Validation");
    let form = children_of_type::<Panel>(&mut engine, root)[0];
    let fields = children_of_type::<TextField>(&mut engine, form);
    let (name, email) = (fields[0], fields[1]);
    let bar = children_of_type::<Panel>(&mut engine, form)[0];
    let ok = children_of_type::<Button>(&mut engine, bar)[0];
    let status = *children_of_type::<Text>(&mut engine, root).last().unwrap();
    let message = |engine: &mut Engine<ShowcaseState>, id| {
        engine
            .widgets()
            .get_as::<TextField>(id)
            .unwrap()
            .validation_message()
            .map(str::to_string)
    };

    // Typing marks nothing; leaving the field marks it and turns OK off.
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
        engine.widgets().get_as::<Text>(status).unwrap().get_text(),
        "Saved Jo Example <jo@example.com>"
    );
}

#[test]
fn the_localization_page_switches_the_application_locale() {
    use pushrod::widget::Widget;
    use pushrod_widgets::frame::Frame;

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Localization");
    let panels = children_of_type::<Frame>(&mut engine, root);
    let german = children_of_type::<Button>(&mut engine, panels[1]);
    let caption = engine
        .widgets()
        .get_as::<Button>(german[0])
        .unwrap()
        .get_text();

    assert_eq!(panels.len(), 3);
    assert_eq!(caption, "Öffnen");

    click_widget(&mut engine, &mut state, german[0]);

    assert_eq!(engine.locale().tag(), "de-DE");

    // The live Amount field is written again with the German separators.
    let amount = children_of_type::<TextField>(&mut engine, root)[0];

    assert_eq!(
        engine.widgets().get_as::<TextField>(amount).unwrap().text(),
        "1.234,56"
    );

    // The LocaleChanged note shows under the German panel only.
    let texts = children_of_type::<Text>(&mut engine, root);
    let cache = engine.widgets();
    let shown: Vec<bool> = texts
        .into_iter()
        .map(|id| cache.get_as::<Text>(id).unwrap())
        .filter(|text| text.get_text() == "LocaleChanged")
        .map(|text| !text.is_hidden())
        .collect();

    assert_eq!(shown, [false, true, false]);

    let summary = children_of_type::<Text>(&mut engine, root)
        .into_iter()
        .map(|id| engine.widgets().get_as::<Text>(id).unwrap().get_text())
        .find(|text| text.contains(": due "))
        .unwrap();

    assert_eq!(summary, "de-DE: due 24.11.2026, weeks start on Montag");
}

#[test]
fn the_right_to_left_page_mirrors_one_form_and_turns_the_window_around() {
    use pushrod::layout::LayoutDirection;
    use pushrod_widgets::check_box::CheckBox;
    use pushrod_widgets::frame::Frame;

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Right-to-left Layout");
    let forms = children_of_type::<Frame>(&mut engine, root);

    assert_eq!(forms.len(), 2);
    assert!(!engine.widgets().get(forms[0]).unwrap().is_rtl());
    assert!(engine.widgets().get(forms[1]).unwrap().is_rtl());
    assert!(!engine.widgets().get(root).unwrap().is_rtl());

    // The check box turns the whole window around; leaving the page turns it back.
    let check = children_of_type::<CheckBox>(&mut engine, root)[0];

    click_widget(&mut engine, &mut state, check);

    assert_eq!(engine.layout_direction(), LayoutDirection::Rtl);
    assert!(engine.widgets().get(0).unwrap().is_rtl());

    open(&mut engine, &mut state, "Form Layout");

    assert_eq!(engine.layout_direction(), LayoutDirection::FromLocale);
    assert!(!engine.widgets().get(0).unwrap().is_rtl());
}

#[test]
fn the_gestures_page_zooms_on_a_pinch_and_coasts_after_a_flick() {
    use pushrod::geometry::vector;
    use pushrod::input::gestures::GestureRecording;
    use pushrod_widgets::check_box::CheckBox;
    use pushrod_widgets::frame::Frame;
    use pushrod_widgets::list_view::ListView;
    use std::time::{Duration, Instant};

    const FRAME: Duration = Duration::from_millis(16);

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Gestures");
    let panels = children_of_type::<Frame>(&mut engine, root);

    assert_eq!(panels.len(), 3);

    // Pinch the first picture from 20 to 80 pixels apart: four times larger.
    let canvas = engine.widgets().children_of(panels[0])[0];
    let at = center(&mut engine, canvas);
    let pinch = GestureRecording::pinch(at, 20, 80, 6, FRAME);

    pinch.replay(&mut engine, &mut state, Instant::now());
    settle(&mut engine);

    let notes: Vec<String> = children_of_type::<Text>(&mut engine, root)
        .into_iter()
        .map(|id| engine.widgets().get_as::<Text>(id).unwrap().get_text())
        .collect();

    assert!(
        notes.contains(&"Pinch(scale): zoom 4.0x".to_string()),
        "{notes:?}"
    );

    // A trackpad flick over the list scrolls five notches (fifteen rows), then coasts on.
    let list = children_of_type::<ListView>(&mut engine, panels[2])[0];
    let flick_over = |engine: &mut Engine<ShowcaseState>, state: &mut ShowcaseState| {
        let at = center(engine, list);
        let start_row = engine.widgets().get_as::<ListView>(list).unwrap().top_row();
        let flick = GestureRecording::trackpad_flick(at, vector(0.0, -1.0), 5, FRAME);
        let end = flick.replay(engine, state, Instant::now());

        for n in 1..=125 {
            engine.advance(end + FRAME * n, state);
        }

        engine.widgets().get_as::<ListView>(list).unwrap().top_row() - start_row
    };

    assert_eq!(
        engine.widgets().get_as::<ListView>(list).unwrap().top_row(),
        30
    );
    assert!(flick_over(&mut engine, &mut state) > 15);

    // With reduced motion on, the same flick stops where the fingers did.
    let check = children_of_type::<CheckBox>(&mut engine, root)[0];

    engine
        .widgets()
        .get_as_mut::<ListView>(list)
        .unwrap()
        .scroll_to_row(0);
    click_widget(&mut engine, &mut state, check);
    assert!(engine.reduced_motion());
    assert_eq!(flick_over(&mut engine, &mut state), 15);

    // Leaving the page turns reduced motion off again.
    open(&mut engine, &mut state, "Form Layout");
    assert!(!engine.reduced_motion());
}

#[test]
fn the_system_preferences_page_pretends_the_system_changed_and_can_ignore_it() {
    use pushrod_widgets::check_box::CheckBox;
    use pushrod_widgets::panel::Panel;

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "System Preferences");
    let boxes = children_of_type::<CheckBox>(&mut engine, root);
    let by_label = |engine: &mut Engine<ShowcaseState>, label: &str| {
        boxes
            .iter()
            .copied()
            .find(|id| engine.widgets().get_as::<CheckBox>(*id).unwrap().get_text() == label)
            .unwrap_or_else(|| panic!("no check box {label}"))
    };
    let note = |engine: &mut Engine<ShowcaseState>| {
        children_of_type::<Text>(engine, root)
            .into_iter()
            .map(|id| engine.widgets().get_as::<Text>(id).unwrap().get_text())
            .find(|text| text.starts_with("PreferencesChanged"))
            .unwrap()
    };

    assert_eq!(boxes.len(), 8);
    assert!(!engine.high_contrast());

    // The application stops following high contrast, then the system turns it on: the reading
    // changes and is reported, but the window keeps its normal look.
    let follow = by_label(&mut engine, "Its high contrast");
    let high_contrast = by_label(&mut engine, "High contrast");

    click_widget(&mut engine, &mut state, follow);
    click_widget(&mut engine, &mut state, high_contrast);
    assert!(!engine.high_contrast());
    assert!(engine.system_preferences().high_contrast);
    assert_eq!(note(&mut engine), "PreferencesChanged(high_contrast)");

    // Following it again draws the window in high contrast.
    click_widget(&mut engine, &mut state, follow);
    assert!(engine.high_contrast());

    // With reduced motion, the square jumps to the other end at once.
    let reduced = by_label(&mut engine, "Reduced motion");
    let slide = children_of_type::<Button>(&mut engine, root)[0];
    let square = children_of_type::<Panel>(&mut engine, root)[0];

    click_widget(&mut engine, &mut state, reduced);
    assert!(engine.reduced_motion());
    click_widget(&mut engine, &mut state, slide);
    assert_eq!(
        engine.widgets().get(square).unwrap().get_origin().x,
        260,
        "the square arrived without animating"
    );

    // Larger text.
    let larger = by_label(&mut engine, "Larger text (150%)");

    click_widget(&mut engine, &mut state, larger);
    assert_eq!(engine.text_scale_percent(), 150);

    // Leaving the page restores the real reading and following everything.
    open(&mut engine, &mut state, "Form Layout");
    assert_eq!(
        engine.system_preferences(),
        pushrod::preferences::SystemPreferences::new()
    );
    assert_eq!(
        engine.followed_preferences(),
        pushrod::preferences::Preferences::all()
    );
    assert_eq!(engine.text_scale_percent(), 100);
    assert!(!engine.reduced_motion());
}

#[test]
fn the_design_mode_page_selects_and_moves_without_clicking_and_runs_again_after() {
    use pushrod::design::DesignChangeKind;
    use pushrod::event::EngineEvent;
    use pushrod_widgets::check_box::CheckBox;

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Design Mode");
    let children = engine.widgets().children_of(root).to_vec();
    let (design, arrange, form, readout) = (children[1], children[2], children[3], children[4]);
    let fields = engine.widgets().children_of(form).to_vec();
    let (ok, updates, boxed) = (fields[1], fields[2], fields[3]);
    let text = |engine: &mut Engine<ShowcaseState>| {
        engine.widgets().get_as::<Text>(readout).unwrap().get_text()
    };
    let checked = |engine: &mut Engine<ShowcaseState>| {
        engine
            .widgets()
            .get_as::<CheckBox>(updates)
            .unwrap()
            .is_checked()
    };

    // In run mode the form's check box toggles.
    click_widget(&mut engine, &mut state, updates);
    assert!(checked(&mut engine));

    click_widget(&mut engine, &mut state, design);
    assert_eq!(engine.design_mode().map(|mode| mode.root()), Some(form));

    // In design mode a click selects instead.
    click_widget(&mut engine, &mut state, updates);
    assert!(checked(&mut engine));
    assert_eq!(engine.widgets().design_selection(), &[updates]);
    assert_eq!(text(&mut engine), format!("Selected: widget {updates}"));

    // Drag OK 30 pixels to the right and down; Undo puts it back.
    let from = center(&mut engine, ok);
    let before = engine.widgets().get(ok).unwrap().get_origin();

    engine.dispatch(
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );

    let to = point(from.x + 30, from.y + 30);

    engine.dispatch(InputEvent::MouseMove { position: to }, &mut state);
    engine.dispatch(
        InputEvent::MouseUp {
            position: to,
            button: MouseButton::Left,
            clicks: 1,
        },
        &mut state,
    );
    settle(&mut engine);

    let after = engine.widgets().get(ok).unwrap().get_origin();

    assert_ne!(after, before);
    assert_eq!(
        pushrod_showcase::event_log::describe_engine(&EngineEvent::DesignChanged {
            id: ok,
            kind: DesignChangeKind::Moved,
        })
        .map(|described| (described.kind, described.payload)),
        Some(("DesignChanged".to_string(), "kind: Moved".to_string()))
    );
    assert!(engine.undo(&mut state));
    assert_eq!(engine.widgets().get(ok).unwrap().get_origin(), before);

    // The Arrange button is outside the form, so it still works: the box gets a column.
    let places = |engine: &mut Engine<ShowcaseState>| {
        let widgets = engine.widgets();

        widgets
            .children_of(boxed)
            .to_vec()
            .into_iter()
            .map(|child| {
                let widget = widgets.get(child).unwrap();

                (widget.get_origin(), widget.get_size())
            })
            .collect::<Vec<_>>()
    };
    let placed = places(&mut engine);

    click_widget(&mut engine, &mut state, arrange);
    settle(&mut engine);
    assert!(engine.widgets().get(boxed).unwrap().has_layout());
    assert_ne!(places(&mut engine), placed);

    // Undo takes the column away and puts First and Second back where they were.
    assert!(engine.undo(&mut state));
    settle(&mut engine);
    assert!(!engine.widgets().get(boxed).unwrap().has_layout());
    assert_eq!(places(&mut engine), placed);

    // Leaving the page goes back to run mode.
    open(&mut engine, &mut state, "Layers");
    assert!(engine.design_mode().is_none());
}

#[test]
fn the_themes_page_builds_one_column_classic_and_one_in_a_custom_theme() {
    use pushrod::color::Color;
    use pushrod_widgets::theme::{self, Theme};

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Themes");
    let columns = children_of_type::<Panel>(&mut engine, root);

    assert_eq!(columns.len(), 2);

    let face = |engine: &mut Engine<ShowcaseState>, column: WidgetId| {
        let button = children_of_type::<Button>(engine, column)[0];

        engine.widgets().get(button).unwrap().get_color()
    };

    assert_eq!(face(&mut engine, columns[0]), Color::WHITE);
    assert_eq!(face(&mut engine, columns[1]), Color::RGB(250, 240, 220));

    // The page goes back to the classic theme, so the rest of the Showcase is unchanged.
    assert_eq!(*theme::theme(), Theme::classic());
}

#[test]
fn the_skins_page_paints_one_column_classic_and_one_with_the_sample_skin() {
    use pushrod::backend::headless::{PaintCall, RecordingPainter};
    use pushrod_widgets::check_box::CheckBox;
    use pushrod_widgets::progress_bar::ProgressBar;
    use pushrod_widgets::theme::{self, Theme};

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Skins");
    let columns = children_of_type::<Panel>(&mut engine, root);

    assert_eq!(columns.len(), 2);

    // How many nine-slice parts, and how many fills and outlines, a widget paints.
    let painted = |engine: &mut Engine<ShowcaseState>, id: WidgetId| {
        let mut p = RecordingPainter::default();

        engine.widgets().get(id).unwrap().paint(&mut p);

        let parts = p
            .calls
            .iter()
            .filter(|call| matches!(call, PaintCall::ImagePart(..)))
            .count();
        let outlines = p
            .calls
            .iter()
            .filter(|call| matches!(call, PaintCall::Rect(..)))
            .count();

        (parts, outlines)
    };

    let classic_button = children_of_type::<Button>(&mut engine, columns[0])[0];
    let skinned_button = children_of_type::<Button>(&mut engine, columns[1])[0];

    // The classic button draws its own border and no picture; the skinned one is nine parts
    // of its picture and no border.
    assert_eq!(painted(&mut engine, classic_button), (0, 1));
    assert_eq!(painted(&mut engine, skinned_button), (9, 0));

    let skinned_box = children_of_type::<CheckBox>(&mut engine, columns[1])[0];
    let skinned_field = children_of_type::<TextField>(&mut engine, columns[1])[0];
    let skinned_bar = children_of_type::<ProgressBar>(&mut engine, columns[1])[0];
    let classic_bar = children_of_type::<ProgressBar>(&mut engine, columns[0])[0];

    assert_eq!(painted(&mut engine, skinned_box).0, 9);
    assert_eq!(painted(&mut engine, skinned_field).0, 9);
    // The track and the bar are a picture each.
    assert_eq!(painted(&mut engine, skinned_bar).0, 18);
    assert_eq!(painted(&mut engine, classic_bar).0, 0);

    // The page goes back to the classic theme, so the rest of the Showcase is unchanged.
    assert_eq!(*theme::theme(), Theme::classic());
}

#[test]
fn the_tray_icon_page_says_when_there_is_no_tray() {
    use pushrod::window::headless::HeadlessWindows;
    use pushrod::window::{WindowOptions, WindowSet};

    let (mut engine, mut state) = start();
    let root = open(&mut engine, &mut state, "Tray Icon");
    let show = children_of_type::<Button>(&mut engine, root)[0];
    let position = center(&mut engine, show);

    // The page asks its application for the tray, so the engine moves into one.
    let area = size(1100, 2000);
    let mut windows = WindowSet::new(HeadlessWindows::new(), state);
    let id = windows
        .open_window(engine, WindowOptions::new("Showcase", area))
        .unwrap();
    let button = MouseButton::Left;
    let backend = windows.backend(id).unwrap();

    backend.push_event(InputEvent::MouseDown {
        position,
        button,
        clicks: 1,
    });
    backend.push_event(InputEvent::MouseUp {
        position,
        button,
        clicks: 1,
    });

    for _ in 0..4 {
        assert!(windows.step());
    }

    let engine = windows.engine(id).unwrap();
    let line = children_of_type::<Text>(engine, root)
        .into_iter()
        .filter_map(|text| engine.widgets().get_as::<Text>(text).map(Text::get_text))
        .find(|text| text.starts_with("Tray: "))
        .unwrap();

    assert!(line.contains("no system tray"), "{line}");
}
