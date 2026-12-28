// Wizard Tests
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

//! Tests that drive wizards through a headless engine with real input.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::{Properties, WidgetRegistry};
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use pushrod_extra_widgets::wizard::{
    PageChanged, Wizard, WizardCallbacks, WizardOutcome, WizardPage,
};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

/// What the wizard reported: each outcome, and each page shown by Back or Next.
#[derive(Debug, Default)]
struct Reports {
    outcomes: Vec<WizardOutcome>,
    pages: Vec<usize>,
}

/// A window with a wizard opened in it.
struct Fixture {
    engine: Engine<Reports>,
    backend: HeadlessBackend,
    reports: Reports,
    now: Instant,
    wizard: WidgetId,
}

impl Fixture {
    fn open(wizard: Wizard) -> Self {
        let mut engine: Engine<Reports> = Engine::new(size(640, 480), 30);
        let mut wizard = Some(wizard);

        engine.on_idle(move |_, ui| {
            if let Some(wizard) = wizard.take() {
                wizard.open(ui, |reports: &mut Reports, _, outcome| {
                    reports.outcomes.push(outcome);
                });
            }
        });
        engine.on_custom::<PageChanged, _>(|reports, _, _, changed| {
            reports.pages.push(changed.index);
        });

        let mut reports = Reports::default();

        engine.run_idle(&mut reports);

        let wizard = engine.widgets().top_modal().expect("the wizard opened");
        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 480)),
            reports,
            now: Instant::now(),
            wizard,
        };

        fixture.frame();
        fixture
    }

    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(self.now, &mut self.reports);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.reports);
        self.frame();
    }

    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    fn part(&mut self, name: &str) -> WidgetId {
        self.engine
            .widgets()
            .part(self.wizard, name)
            .expect("the part")
    }

    /// Clicks the middle of a part.
    fn click(&mut self, name: &str) {
        let id = self.part(name);
        let widgets = self.engine.widgets();
        let size = widgets.get(id).unwrap().get_size();
        let mut at = point(size.w as i32 / 2, size.h as i32 / 2);
        let mut next = id;

        while next != ROOT_WIDGET_ID {
            let widget = widgets.get(next).unwrap();
            let origin = widget.get_origin();

            at = point(at.x + origin.x, at.y + origin.y);
            next = widget.get_parent();
        }

        self.send(InputEvent::MouseMove { position: at });
        self.send(InputEvent::MouseDown {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position: at,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn is_enabled(&mut self, name: &str) -> bool {
        let id = self.part(name);

        self.engine.widgets().get(id).unwrap().is_enabled()
    }

    fn is_hidden(&mut self, name: &str) -> bool {
        let id = self.part(name);

        self.engine.widgets().get(id).unwrap().is_hidden()
    }

    fn current(&mut self) -> usize {
        self.engine
            .widgets()
            .get_as::<Wizard>(self.wizard)
            .unwrap()
            .current_page()
    }

    /// Returns whether a page's widget shows.
    fn shows(&mut self, index: usize) -> bool {
        let page = self
            .engine
            .widgets()
            .get_as::<Wizard>(self.wizard)
            .unwrap()
            .page(index)
            .expect("the page was added");

        !self.engine.widgets().get(page).unwrap().is_hidden()
    }

    fn is_gone(&mut self) -> bool {
        let widgets = self.engine.widgets();

        widgets.top_modal().is_none() && widgets.get(self.wizard).is_none()
    }
}

/// A plain page that is always complete.
fn page(step: &str) -> WizardPage {
    WizardPage::new(step, format!("{step} title"), Box::new(Panel::new()))
}

/// The mockup's import: a file page that needs a name, then Map fields, Review, and Finish.
fn import() -> Wizard {
    let file = WizardPage::new(
        "Choose file",
        "Choose a file",
        Box::new(TextField::new().size(240, 24)),
    )
    .is_complete(|cache, page| {
        cache
            .get_as::<TextField>(page)
            .is_some_and(|field| !field.text().is_empty())
    });

    Wizard::new(vec![
        file,
        page("Map fields"),
        page("Review"),
        page("Finish"),
    ])
    .title("Import Contacts")
}

/// Types a file name into the first page of [`import`].
fn choose_file(fixture: &mut Fixture, name: &str) {
    let field = fixture
        .engine
        .widgets()
        .get_as::<Wizard>(fixture.wizard)
        .unwrap()
        .page(0)
        .unwrap();

    fixture
        .engine
        .widgets()
        .get_as_mut::<TextField>(field)
        .unwrap()
        .set_text(name);
    fixture.frame();
}

#[test]
fn next_is_disabled_until_the_page_is_complete() {
    let mut fixture = Fixture::open(import());

    assert_eq!(fixture.current(), 0);
    assert!(fixture.shows(0));
    assert!(!fixture.shows(1));
    assert!(!fixture.is_enabled("back"));
    assert!(!fixture.is_enabled("next"));

    fixture.click("next");
    fixture.key(Key::Return);
    assert_eq!(fixture.current(), 0);
    assert!(fixture.reports.pages.is_empty());

    choose_file(&mut fixture, "contacts.csv");
    assert!(fixture.is_enabled("next"));

    fixture.click("next");
    assert_eq!(fixture.current(), 1);
    assert!(fixture.shows(1));
    assert!(!fixture.shows(0));
    assert!(fixture.is_enabled("back"));
    assert_eq!(fixture.reports.pages, vec![1]);
}

#[test]
fn back_returns_to_the_page_with_what_was_typed() {
    let mut fixture = Fixture::open(import());

    choose_file(&mut fixture, "contacts.csv");
    fixture.click("next");
    fixture.click("back");

    assert_eq!(fixture.current(), 0);
    assert!(fixture.shows(0));
    assert!(!fixture.is_enabled("back"));
    assert!(fixture.is_enabled("next"));
    assert_eq!(fixture.reports.pages, vec![1, 0]);
}

#[test]
fn the_page_title_follows_the_page() {
    let mut fixture = Fixture::open(import());
    let heading = fixture.part("heading");
    let title = |fixture: &mut Fixture| {
        fixture
            .engine
            .widgets()
            .get_as::<pushrod_widgets::text::Text>(heading)
            .unwrap()
            .get_text()
    };

    assert_eq!(title(&mut fixture), "Choose a file");
    choose_file(&mut fixture, "contacts.csv");
    fixture.click("next");
    assert_eq!(title(&mut fixture), "Map fields title");
}

#[test]
fn finish_takes_the_place_of_next_on_the_last_page() {
    let mut fixture = Fixture::open(import());

    assert!(fixture.is_hidden("finish"));
    choose_file(&mut fixture, "contacts.csv");

    for _ in 0..3 {
        fixture.click("next");
    }

    assert_eq!(fixture.current(), 3);
    assert!(fixture.is_hidden("next"));
    assert!(!fixture.is_hidden("finish"));
    assert!(fixture.reports.outcomes.is_empty());

    fixture.click("finish");
    assert_eq!(fixture.reports.outcomes, vec![WizardOutcome::Finished]);
    assert!(fixture.is_gone());
}

#[test]
fn return_presses_next_and_then_finish() {
    let mut fixture = Fixture::open(Wizard::new(vec![page("One"), page("Two")]));

    fixture.key(Key::Return);
    assert_eq!(fixture.current(), 1);

    fixture.key(Key::Return);
    assert_eq!(fixture.reports.outcomes, vec![WizardOutcome::Finished]);
    assert!(fixture.is_gone());
}

#[test]
fn cancel_closes_the_wizard_on_any_page() {
    let mut fixture = Fixture::open(import());

    fixture.click("cancel");
    assert_eq!(fixture.reports.outcomes, vec![WizardOutcome::Cancelled]);
    assert!(fixture.is_gone());
}

#[test]
fn escape_cancels() {
    let mut fixture = Fixture::open(Wizard::new(vec![page("One"), page("Two")]));

    fixture.key(Key::Return);
    fixture.key(Key::Escape);
    assert_eq!(fixture.reports.outcomes, vec![WizardOutcome::Cancelled]);
    assert!(fixture.is_gone());
}

#[test]
fn a_page_can_skip_the_next_page_and_back_skips_it_too() {
    let skip = Rc::new(Cell::new(true));
    let rule = Rc::clone(&skip);
    let first = page("One").next_page(move |_, _| if rule.get() { Some(2) } else { None });
    let mut fixture = Fixture::open(Wizard::new(vec![first, page("Two"), page("Three")]));

    fixture.click("next");
    assert_eq!(fixture.current(), 2);
    assert!(!fixture.is_hidden("finish"));

    fixture.click("back");
    assert_eq!(fixture.current(), 0);

    skip.set(false);
    fixture.click("next");
    assert_eq!(fixture.current(), 1);
    assert_eq!(fixture.reports.pages, vec![2, 0, 1]);
}

#[test]
fn a_skip_rule_that_points_backwards_or_past_the_end_goes_to_the_next_page() {
    for target in [0, 9] {
        let first = page("One").next_page(move |_, _| Some(target));
        let mut fixture = Fixture::open(Wizard::new(vec![first, page("Two"), page("Three")]));

        fixture.click("next");
        assert_eq!(fixture.current(), 1, "target {target}");
    }
}

#[test]
fn without_a_summary_the_last_question_has_finish_and_its_check() {
    let done = Rc::new(Cell::new(false));
    let check = Rc::clone(&done);
    let last = page("Name").is_complete(move |_, _| check.get());
    let mut fixture = Fixture::open(Wizard::new(vec![page("Start"), last]));

    fixture.click("next");
    assert!(!fixture.is_hidden("finish"));
    assert!(!fixture.is_enabled("finish"));

    fixture.key(Key::Return);
    assert!(fixture.reports.outcomes.is_empty());

    done.set(true);
    // Something on the page changes, so the wizard checks again.
    let page = fixture
        .engine
        .widgets()
        .get_as::<Wizard>(fixture.wizard)
        .unwrap()
        .page(1)
        .unwrap();

    fixture
        .engine
        .widgets()
        .get_mut(page)
        .unwrap()
        .set_invalidated(true);
    fixture.frame();
    assert!(fixture.is_enabled("finish"));

    fixture.click("finish");
    assert_eq!(fixture.reports.outcomes, vec![WizardOutcome::Finished]);
}

#[test]
fn the_step_list_follows_the_page() {
    let mut fixture = Fixture::open(import());
    let steps = fixture.part("steps");
    let description = |fixture: &mut Fixture| {
        fixture
            .engine
            .widgets()
            .get(steps)
            .unwrap()
            .accessibility()
            .description
    };

    assert_eq!(description(&mut fixture), "Step 1 of 4: Choose file");

    choose_file(&mut fixture, "contacts.csv");
    fixture.click("next");
    assert_eq!(description(&mut fixture), "Step 2 of 4: Map fields");

    fixture.click("back");
    assert_eq!(description(&mut fixture), "Step 1 of 4: Choose file");
}

#[test]
fn a_wizard_without_a_step_list_has_no_steps_part() {
    let mut fixture = Fixture::open(Wizard::new(vec![page("One")]).step_list(false));

    assert_eq!(fixture.engine.widgets().part(fixture.wizard, "steps"), None);
    assert!(!fixture.is_hidden("finish"));
    assert!(fixture.is_hidden("next"));
}

#[test]
fn the_wizard_is_centered_in_the_window() {
    let mut fixture = Fixture::open(import());
    let wizard = fixture.engine.widgets().get(fixture.wizard).unwrap();

    assert_eq!(wizard.get_size(), size(500, 230));
    assert_eq!(wizard.get_origin(), point(70, 125));
}

#[test]
fn on_page_change_runs_for_its_wizard() {
    let mut fixture = Fixture::open(Wizard::new(vec![page("One"), page("Two")]));
    let wizard = fixture.wizard;

    fixture
        .engine
        .on_page_change(wizard, move |reports, _ui, id, index| {
            assert_eq!(id, wizard);
            reports.pages.push(index + 100);
        });
    fixture.click("next");
    assert_eq!(fixture.reports.pages, vec![1, 101]);
}

#[test]
fn a_form_builds_a_wizard_that_reports_its_outcome() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.wizard",
            &Properties::new()
                .with_text("title", "Import Contacts")
                .with_text("pages", "Choose file\tChoose a file\nFinish")
                .with_bool("step_list", false),
        )
        .expect("a wizard");
    let mut engine: Engine<()> = Engine::new(size(640, 480), 30);
    let id = engine.widgets().add_child(ROOT_WIDGET_ID, widget);
    let finish = engine.widgets().part(id, "finish").unwrap();
    let cancel = engine.widgets().part(id, "cancel").unwrap();
    let back = engine.widgets().part(id, "back").unwrap();
    let widgets = engine.widgets();

    assert_eq!(widgets.part(id, "steps"), None);

    let wizard = widgets.get_as::<Wizard>(id).unwrap();

    assert!(wizard.page(1).is_some());
    assert_eq!(wizard.page(2), None);
    assert_eq!(wizard.outcome(finish), Some(WizardOutcome::Finished));
    assert_eq!(wizard.outcome(cancel), Some(WizardOutcome::Cancelled));
    assert_eq!(wizard.outcome(back), None);
    assert_eq!(
        registry.default_event("extra.wizard").map(|e| e.name),
        Some("PageChanged")
    );
}
