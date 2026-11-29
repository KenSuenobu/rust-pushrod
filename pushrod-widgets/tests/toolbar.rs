// Toolbar tests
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

//! Tests for the `Toolbar`: buttons made from actions, their state, the overflow menu, and the
//! parts.

use pushrod::action::{Action, ActionId};
use pushrod::appearance::StateStyle;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::Event;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_widgets::image_button::{ImageButton, ImagePosition};
use pushrod_widgets::toolbar::{ToolButtonStyle, Toolbar, ToolbarParts};

use pushrod::composite::TypedParts;

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// A window with a toolbar of four actions across the top.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    bar: WidgetId,
    new: ActionId,
    bold: ActionId,
    paste: ActionId,
    find: ActionId,
}

impl Fixture {
    /// Builds a toolbar `width` pixels wide with New, Bold (checkable), Paste (disabled), and
    /// Find, bound to their actions.
    fn new(width: u32, style: ToolButtonStyle) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
        let new = engine.add_action(Action::new("New").icon("new.png").tooltip("New document"));
        let bold = engine.add_action(Action::new("Bold").icon("bold.png").checkable(false));
        let paste = engine.add_action(Action::new("Paste").icon("paste.png").enabled(false));
        let find = engine.add_action(Action::new("Find").icon("find.png"));
        let mut toolbar = Toolbar::new().size(width, 36).button_style(style);

        for id in [new, bold, paste, find] {
            toolbar = toolbar.action(&engine.action(id).unwrap().clone());
        }

        let bar = engine.add_widget(toolbar);

        for (action, button) in engine.widgets().get_as::<Toolbar>(bar).unwrap().bindings() {
            engine.bind_widget(action, button);
        }

        for (name, id) in [
            ("new", new),
            ("bold", bold),
            ("paste", paste),
            ("find", find),
        ] {
            engine.on_action(id, move |log: &mut Log, _| {
                log.push(format!("action {name}"))
            });
        }

        engine.on_event(|log: &mut Log, _, event| match event {
            Event::Clicked { id, .. } => log.push(format!("clicked {id}")),
            Event::Toggled { id, checked } => log.push(format!("toggled {id} {checked}")),
            Event::Triggered { id, action } => log.push(format!("triggered {id} {action}")),
            _ => {}
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::new(),
            bar,
            new,
            bold,
            paste,
            find,
        };

        fixture.frame();
        fixture.log.clear();
        fixture
    }

    /// Draws frames and delivers the events they queue.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.log);
        }
    }

    /// Sends an input event, then draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// The tool buttons.
    fn items(&mut self) -> Vec<WidgetId> {
        self.engine
            .widgets()
            .get_as::<Toolbar>(self.bar)
            .unwrap()
            .items()
    }

    /// The parts by role.
    fn parts(&mut self) -> ToolbarParts {
        self.engine
            .widgets()
            .get_as::<Toolbar>(self.bar)
            .unwrap()
            .typed_parts()
    }

    /// The middle of a widget, in window coordinates.
    fn middle(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let size = self.engine.widgets().get(id).unwrap().get_size();

        point(origin.x + size.w as i32 / 2, origin.y + size.h as i32 / 2)
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let position = self.middle(id);

        self.send(InputEvent::MouseMove { position });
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

    /// Resizes the toolbar and draws.
    fn resize(&mut self, width: u32) {
        self.engine
            .widgets()
            .get_mut(self.bar)
            .unwrap()
            .set_size(size(width, 36));
        self.frame();
    }

    /// Where a widget is.
    fn left(&mut self, id: WidgetId) -> i32 {
        self.engine.widgets().get(id).unwrap().get_origin().x
    }

    /// Whether a widget is hidden.
    fn hidden(&mut self, id: WidgetId) -> bool {
        self.engine.widgets().get(id).unwrap().is_hidden()
    }
}

#[test]
fn builds_a_button_for_each_action() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let items = f.items();

    assert_eq!(items.len(), 4);

    for id in &items {
        assert!(f.engine.widgets().get_as::<ImageButton>(*id).is_some());
    }

    let first = f.engine.widgets().get_as::<ImageButton>(items[0]).unwrap();

    assert_eq!(first.image(), "new.png");
    assert_eq!(first.tooltip(), "New document");
    assert!(
        !f.engine
            .widgets()
            .get_as::<Toolbar>(f.bar)
            .unwrap()
            .is_overflowing()
    );
}

#[test]
fn buttons_are_placed_left_to_right_inside_the_border() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let items = f.items();
    let rects: Vec<_> = items
        .iter()
        .map(|&id| {
            let w = f.engine.widgets().get(id).unwrap();

            (w.get_origin(), w.get_size())
        })
        .collect();

    assert_eq!(rects[0].0, point(6, 5));
    assert_eq!(rects[0].1.h, 26);

    for pair in rects.windows(2) {
        assert_eq!(pair[1].0.x, pair[0].0.x + pair[0].1.w as i32 + 6);
    }
}

#[test]
fn a_disabled_action_grays_out_its_button() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let items = f.items();

    assert!(!f.engine.widgets().get(items[2]).unwrap().is_enabled());
    assert!(f.engine.widgets().get(items[0]).unwrap().is_enabled());

    f.engine.set_action_enabled(f.paste, true);
    f.frame();
    assert!(f.engine.widgets().get(items[2]).unwrap().is_enabled());

    f.engine.set_action_enabled(f.new, false);
    f.frame();
    assert!(!f.engine.widgets().get(items[0]).unwrap().is_enabled());
}

#[test]
fn a_toggle_action_stays_pressed() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let bold = f.items()[1];

    assert!(
        !f.engine
            .widgets()
            .get_as::<ImageButton>(bold)
            .unwrap()
            .is_checked()
    );

    f.click(bold);
    assert!(
        f.engine
            .widgets()
            .get_as::<ImageButton>(bold)
            .unwrap()
            .is_checked()
    );
    assert!(f.engine.action(f.bold).unwrap().checked);

    f.engine.set_action_checked(f.bold, false);
    f.frame();
    assert!(
        !f.engine
            .widgets()
            .get_as::<ImageButton>(bold)
            .unwrap()
            .is_checked()
    );
}

#[test]
fn a_checked_action_starts_pressed() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let bold = engine.add_action(Action::new("Bold").checkable(true));
    let bar = engine.add_widget(Toolbar::new().action(&engine.action(bold).unwrap().clone()));
    let button = engine.widgets().get_as::<Toolbar>(bar).unwrap().items()[0];

    assert!(
        engine
            .widgets()
            .get_as::<ImageButton>(button)
            .unwrap()
            .is_checked()
    );
}

#[test]
fn clicking_a_button_emits_the_click_the_action_and_triggered() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let new = f.items()[0];

    f.click(new);

    assert_eq!(
        f.log,
        vec![
            format!("clicked {new}"),
            format!("triggered {new} New"),
            "action new".to_string()
        ]
    );
}

#[test]
fn clicking_a_toggle_button_emits_toggled_and_triggered() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let bold = f.items()[1];

    f.click(bold);

    assert_eq!(
        f.log,
        vec![
            format!("toggled {bold} true"),
            format!("triggered {bold} Bold"),
            "action bold".to_string()
        ]
    );
}

#[test]
fn a_disabled_button_does_not_trigger() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let paste = f.items()[2];

    f.click(paste);
    assert!(f.log.is_empty());
}

#[test]
fn triggering_an_action_by_code_leaves_the_toolbar_quiet() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);

    f.engine.trigger_action(f.find);
    f.frame();

    assert_eq!(f.log, vec!["action find".to_string()]);
}

#[test]
fn styles_choose_what_a_button_shows() {
    let mut icon = Fixture::new(400, ToolButtonStyle::IconOnly);
    let mut text = Fixture::new(400, ToolButtonStyle::TextOnly);
    let mut both = Fixture::new(400, ToolButtonStyle::IconAndText);
    let button = |f: &mut Fixture| {
        let id = f.items()[0];
        let b = f.engine.widgets().get_as::<ImageButton>(id).unwrap();

        (b.image().to_string(), b.get_position(), b.get_text())
    };

    assert_eq!(
        button(&mut icon),
        (
            "new.png".to_string(),
            ImagePosition::Only,
            "New".to_string()
        )
    );
    assert_eq!(
        button(&mut text),
        (String::new(), ImagePosition::Left, "New".to_string())
    );
    assert_eq!(
        button(&mut both),
        (
            "new.png".to_string(),
            ImagePosition::Left,
            "New".to_string()
        )
    );
}

#[test]
fn text_and_icon_puts_the_icon_after_the_text() {
    let mut after = Fixture::new(400, ToolButtonStyle::TextAndIcon);
    let id = after.items()[0];
    let button = after.engine.widgets().get_as::<ImageButton>(id).unwrap();

    assert_eq!(button.image(), "new.png");
    assert_eq!(button.get_position(), ImagePosition::Right);
    assert_eq!(button.get_text(), "New");

    // Restyling on the next frame keeps the icon on the right.
    after.frame();

    let button = after.engine.widgets().get_as::<ImageButton>(id).unwrap();

    assert_eq!(button.get_position(), ImagePosition::Right);
}

#[test]
fn text_and_icon_without_an_icon_shows_the_text() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let quit = engine.add_action(Action::new("Quit"));
    let bar = engine.add_widget(
        Toolbar::new()
            .button_style(ToolButtonStyle::TextAndIcon)
            .action(&engine.action(quit).unwrap().clone()),
    );
    let button = engine.widgets().get_as::<Toolbar>(bar).unwrap().items()[0];
    let button = engine.widgets().get_as::<ImageButton>(button).unwrap();

    assert_eq!(button.image(), "");
    assert_eq!(button.get_position(), ImagePosition::Left);
}

#[test]
fn an_action_without_an_icon_shows_its_text() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let quit = engine.add_action(Action::new("Quit"));
    let bar = engine.add_widget(
        Toolbar::new()
            .button_style(ToolButtonStyle::IconOnly)
            .action(&engine.action(quit).unwrap().clone()),
    );
    let button = engine.widgets().get_as::<Toolbar>(bar).unwrap().items()[0];
    let button = engine.widgets().get_as::<ImageButton>(button).unwrap();

    assert_eq!(button.get_position(), ImagePosition::Left);
}

#[test]
fn changing_the_style_updates_the_buttons() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let first = f.items()[0];

    f.engine
        .widgets()
        .get_as_mut::<Toolbar>(f.bar)
        .unwrap()
        .set_button_style(ToolButtonStyle::TextOnly);
    f.frame();

    let button = f.engine.widgets().get_as::<ImageButton>(first).unwrap();

    assert_eq!(button.image(), "");
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<Toolbar>(f.bar)
            .unwrap()
            .get_button_style(),
        ToolButtonStyle::TextOnly
    );
}

#[test]
fn a_narrow_toolbar_moves_buttons_into_the_overflow() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let parts = f.parts();

    assert!(f.hidden(parts.overflow));

    f.resize(100);

    let toolbar = f.engine.widgets().get_as::<Toolbar>(f.bar).unwrap();
    let shown = toolbar.shown_count();

    assert!(toolbar.is_overflowing());
    assert!((1..4).contains(&shown));
    assert!(!f.hidden(parts.overflow));

    for (i, id) in parts.items.iter().enumerate() {
        assert_eq!(f.hidden(*id), i >= shown);
    }

    f.resize(400);
    assert!(f.hidden(parts.overflow));
    assert!(parts.items.iter().all(|&id| !f.hidden(id)));
}

#[test]
fn shown_buttons_never_reach_the_overflow_button() {
    let mut f = Fixture::new(100, ToolButtonStyle::Auto);
    let parts = f.parts();
    let shown = f
        .engine
        .widgets()
        .get_as::<Toolbar>(f.bar)
        .unwrap()
        .shown_count();
    let last = parts.items[shown - 1];
    let (at, wide) = {
        let w = f.engine.widgets().get(last).unwrap();

        (w.get_origin().x, w.get_size().w as i32)
    };
    let overflow = f.engine.widgets().get(parts.overflow).unwrap();

    assert!(at + wide <= overflow.get_origin().x);
    assert_eq!(overflow.get_origin().x + overflow.get_size().w as i32, 94);
}

#[test]
fn the_overflow_button_opens_a_menu_of_the_hidden_items() {
    let mut f = Fixture::new(100, ToolButtonStyle::Auto);
    let parts = f.parts();
    let shown = f
        .engine
        .widgets()
        .get_as::<Toolbar>(f.bar)
        .unwrap()
        .shown_count();

    assert!(f.hidden(parts.overflow_menu));

    f.click(parts.overflow);

    assert!(f.engine.widgets().is_popup_open(parts.overflow_menu));
    assert!(!f.hidden(parts.overflow_menu));

    let rows = f.engine.widgets().parts(parts.overflow_menu);

    assert_eq!(rows.len(), 4 - shown);

    // A second press closes it.
    f.click(parts.overflow);
    assert!(!f.engine.widgets().is_popup_open(parts.overflow_menu));
}

#[test]
fn choosing_an_overflow_item_does_what_clicking_its_button_does() {
    let mut f = Fixture::new(100, ToolButtonStyle::Auto);
    let parts = f.parts();
    let shown = f
        .engine
        .widgets()
        .get_as::<Toolbar>(f.bar)
        .unwrap()
        .shown_count();

    f.click(parts.overflow);

    // The last item is Find, a plain action.
    let rows = f.engine.widgets().parts(parts.overflow_menu);
    let row = rows.last().unwrap().1;

    f.log.clear();
    f.click(row);

    let find = parts.items[3];

    assert!(shown < 4);
    assert!(f.log.contains(&format!("clicked {find}")));
    assert!(f.log.contains(&"action find".to_string()));
    assert!(f.log.contains(&format!("triggered {find} Find")));
    assert!(!f.engine.widgets().is_popup_open(parts.overflow_menu));
}

#[test]
fn choosing_an_overflow_toggle_flips_its_action() {
    let mut f = Fixture::new(60, ToolButtonStyle::Auto);
    let parts = f.parts();

    f.click(parts.overflow);

    // With room for one button, Bold is the first row.
    let rows = f.engine.widgets().parts(parts.overflow_menu);
    let shown = f
        .engine
        .widgets()
        .get_as::<Toolbar>(f.bar)
        .unwrap()
        .shown_count();
    let row = rows[1 - shown].1;

    f.log.clear();
    f.click(row);

    assert!(f.engine.action(f.bold).unwrap().checked);
    assert!(f.log.contains(&"action bold".to_string()));
}

#[test]
fn a_disabled_overflow_item_does_nothing() {
    let mut f = Fixture::new(60, ToolButtonStyle::Auto);
    let parts = f.parts();
    let shown = f
        .engine
        .widgets()
        .get_as::<Toolbar>(f.bar)
        .unwrap()
        .shown_count();

    f.click(parts.overflow);

    let rows = f.engine.widgets().parts(parts.overflow_menu);
    let row = rows[2 - shown].1;

    f.log.clear();
    f.click(row);
    assert!(f.log.iter().all(|line| !line.contains("paste")));
}

#[test]
fn widening_the_toolbar_closes_the_overflow_menu() {
    let mut f = Fixture::new(100, ToolButtonStyle::Auto);
    let parts = f.parts();

    f.click(parts.overflow);
    f.resize(400);
    assert!(!f.engine.widgets().is_popup_open(parts.overflow_menu));
}

#[test]
fn actions_can_be_added_inserted_and_removed() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let save = Action::new("Save").icon("save.png");
    let first = f.items()[0];

    let added = Toolbar::add_action(f.engine.widgets(), f.bar, &save).unwrap();
    let inserted = Toolbar::insert_action(f.engine.widgets(), f.bar, 0, &save).unwrap();

    f.frame();

    let items = f.items();

    assert_eq!(items.len(), 6);
    assert_eq!(items[0], inserted);
    assert_eq!(items[1], first);
    assert_eq!(items[5], added);

    let removed = Toolbar::remove_item(f.engine.widgets(), f.bar, 0).unwrap();

    assert_eq!(removed, inserted);
    assert_eq!(f.items().len(), 5);
}

#[test]
fn added_buttons_know_their_actions() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let mut extra = Action::new("Save");

    extra.id = ActionId(77);

    let id = Toolbar::add_action(f.engine.widgets(), f.bar, &extra).unwrap();
    let toolbar = f.engine.widgets().get_as::<Toolbar>(f.bar).unwrap();

    assert_eq!(toolbar.action_of(id), Some(ActionId(77)));
    assert_eq!(toolbar.action_of(f.bar), None);
    assert_eq!(toolbar.bindings().len(), 5);
    assert_eq!(toolbar.bindings()[0], (f.new, toolbar.items()[0]));
}

#[test]
fn removing_a_button_does_not_trigger_anything() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);

    Toolbar::remove_item(f.engine.widgets(), f.bar, 3).unwrap();
    f.frame();
    assert!(f.log.is_empty());
    assert_eq!(f.items().len(), 3);
}

#[test]
fn bad_arguments_are_errors() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let save = Action::new("Save");

    assert!(matches!(
        Toolbar::remove_item(f.engine.widgets(), f.bar, 9),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        Toolbar::add_action(f.engine.widgets(), 999, &save),
        Err(Error::UnknownWidget { .. })
    ));

    let button = f.items()[0];

    assert!(matches!(
        Toolbar::add_action(f.engine.widgets(), button, &save),
        Err(Error::Composite { .. })
    ));
}

#[test]
fn inserting_past_the_end_appends() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let id = Toolbar::insert_action(f.engine.widgets(), f.bar, 99, &Action::new("Save")).unwrap();

    assert_eq!(*f.items().last().unwrap(), id);
}

#[test]
fn parts_can_be_retrieved_and_restyled() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let first = f.items()[0];

    {
        let button = f.engine.widgets().get_as_mut::<ImageButton>(first).unwrap();

        button.set_text("Make new".to_string());
        button.set_style(
            VisualState::empty(),
            StateStyle {
                foreground: Some(Color::RED),
                ..StateStyle::default()
            },
        );
    }

    f.frame();

    let button = f.engine.widgets().get_as::<ImageButton>(first).unwrap();

    assert_eq!(button.get_text(), "Make new");
    assert_eq!(button.style().foreground, Some(Color::RED));
}

#[test]
fn the_toolbar_is_a_composite_with_named_parts() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let parts = f.parts();
    let names: Vec<_> = f
        .engine
        .widgets()
        .parts(f.bar)
        .into_iter()
        .map(|(name, _)| name.to_string())
        .collect();

    assert_eq!(
        names,
        vec![
            "item:0",
            "item:1",
            "item:2",
            "item:3",
            "overflow",
            "overflow_menu"
        ]
    );
    assert_eq!(
        f.engine.widgets().part(f.bar, "item:1"),
        Some(parts.items[1])
    );
}

#[test]
fn an_empty_toolbar_is_fine() {
    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let bar = engine.add_widget(Toolbar::default());
    let mut backend = HeadlessBackend::new(size(400, 300));

    engine.widgets().draw_loop(&mut backend);

    let toolbar = engine.widgets().get_as::<Toolbar>(bar).unwrap();

    assert!(toolbar.items().is_empty());
    assert!(!toolbar.is_overflowing());
}

#[test]
fn it_paints_a_background_and_border() {
    use pushrod::backend::headless::{PaintCall, RecordingPainter};

    let toolbar = Toolbar::new().size(200, 36);
    let mut painter = RecordingPainter::default();

    toolbar.paint(&mut painter);
    assert!(
        painter
            .calls
            .iter()
            .any(|c| matches!(c, PaintCall::Fill { .. }))
    );
}

#[test]
fn is_registered_in_the_prelude() {
    let _ = pushrod_widgets::prelude::Toolbar::new();
}

#[test]
fn a_separator_adds_room_and_draws_a_gray_line() {
    use pushrod::backend::headless::{PaintCall, RecordingPainter};

    let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
    let a = engine.add_action(Action::new("New"));
    let b = engine.add_action(Action::new("Bold"));
    let c = engine.add_action(Action::new("Paste"));
    let bar = engine.add_widget(
        Toolbar::new()
            .action(&engine.action(a).unwrap().clone())
            .separator()
            .action(&engine.action(b).unwrap().clone())
            .action(&engine.action(c).unwrap().clone()),
    );
    let mut backend = HeadlessBackend::new(size(400, 300));

    engine.widgets().draw_loop(&mut backend);

    let items = engine.widgets().get_as::<Toolbar>(bar).unwrap().items();
    let (first, second, third) = {
        let mut w = |id| {
            let w = engine.widgets().get(id).unwrap();

            (w.get_origin().x, w.get_size().w as i32)
        };

        (w(items[0]), w(items[1]), w(items[2]))
    };

    // A gap of 6 between buttons, and 8 more where the separator is.
    assert_eq!(second.0, first.0 + first.1 + 6 + 8);
    assert_eq!(third.0, second.0 + second.1 + 6);

    let mut painter = RecordingPainter::default();

    engine.widgets().get(bar).unwrap().paint(&mut painter);

    let lines: Vec<_> = painter
        .calls
        .iter()
        .filter(|call| matches!(call, PaintCall::Line(..)))
        .collect();

    assert_eq!(lines.len(), 1);
}

#[test]
fn a_separator_can_be_added_and_removed_later() {
    let mut f = Fixture::new(400, ToolButtonStyle::Auto);
    let second = f.items()[1];
    let before = f.left(second);

    Toolbar::set_separator(f.engine.widgets(), f.bar, 1, true).unwrap();
    f.frame();
    assert_eq!(f.left(second), before + 8);

    Toolbar::set_separator(f.engine.widgets(), f.bar, 1, false).unwrap();
    f.frame();
    assert_eq!(f.left(second), before);
    assert!(Toolbar::set_separator(f.engine.widgets(), f.bar, 9, true).is_err());
}

#[test]
fn the_default_toolbar_matches_the_mockup() {
    // A 36 pixel bar with 26 pixel buttons, 5 pixels in from the top and 6 from the left.
    let mut f = Fixture::new(400, ToolButtonStyle::TextOnly);
    let first = f.items()[0];
    let first = f.engine.widgets().get(first).unwrap();

    assert_eq!(Toolbar::new().get_size().h, 36);
    assert_eq!((first.get_origin(), first.get_size().h), (point(6, 5), 26));
    // "New" is its text plus 18 pixels.
    assert_eq!(first.get_size().w, 3 * 9 + 18);
}
