// Settings Dialog Tests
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

//! Tests that drive settings dialogs through a headless engine with real input.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::{Properties, WidgetRegistry};
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use pushrod_extra_widgets::settings_dialog::{
    Applied, DefaultsRestored, SettingsDialog, SettingsDialogCallbacks, SettingsLayout,
    SettingsOutcome, SettingsPage,
};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The application's settings the dialog edits.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Settings {
    open_last: bool,
    tab_width: String,
    line_numbers: bool,
    wrap: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            open_last: false,
            tab_width: "4".to_string(),
            line_numbers: true,
            wrap: false,
        }
    }
}

/// The settings, shared by the pages' closures and the test.
type Shared = Rc<RefCell<Settings>>;

/// What the dialog reported.
#[derive(Debug, Default)]
struct Reports {
    outcomes: Vec<SettingsOutcome>,
    applied: usize,
    restored: Vec<usize>,
}

/// Returns the `n`th control on a page.
fn control(cache: &WidgetCache, page: WidgetId, n: usize) -> WidgetId {
    cache.children_of(page)[n]
}

/// Sets a check box on a page.
fn check(cache: &mut WidgetCache, page: WidgetId, n: usize, on: bool) {
    let id = control(cache, page, n);

    cache.get_as_mut::<CheckBox>(id).unwrap().set_checked(on);
}

/// Reads a check box on a page.
fn checked(cache: &WidgetCache, page: WidgetId, n: usize) -> bool {
    cache
        .get_as::<CheckBox>(control(cache, page, n))
        .unwrap()
        .is_checked()
}

/// The General page: one check box, no defaults.
fn general(settings: &Shared) -> SettingsPage {
    let (load, apply) = (Rc::clone(settings), Rc::clone(settings));

    SettingsPage::new("General")
        .controls(|cache, page| {
            cache.add_child(
                page,
                Box::new(CheckBox::new("Open the last file").size(200, 20)),
            );
        })
        .load(move |cache, page| check(cache, page, 0, load.borrow().open_last))
        .apply(move |cache, page| apply.borrow_mut().open_last = checked(cache, page, 0))
}

/// The mockup's Editor page: a tab width, and two check boxes, with defaults.
fn editor(settings: &Shared) -> SettingsPage {
    let (load, apply) = (Rc::clone(settings), Rc::clone(settings));

    SettingsPage::new("Editor")
        .keywords(["indent"])
        .controls(|cache, page| {
            cache.add_child(page, Box::new(Text::new("Tab width:").size(90, 20)));
            cache.add_child(page, Box::new(TextField::new().at(98, 0).size(50, 24)));
            cache.add_child(
                page,
                Box::new(CheckBox::new("Show line numbers").at(0, 30).size(200, 20)),
            );
            cache.add_child(
                page,
                Box::new(CheckBox::new("Wrap long lines").at(0, 56).size(200, 20)),
            );
        })
        .load(move |cache, page| {
            let settings = load.borrow();
            let field = control(cache, page, 1);

            cache
                .get_as_mut::<TextField>(field)
                .unwrap()
                .set_text(&settings.tab_width);
            check(cache, page, 2, settings.line_numbers);
            check(cache, page, 3, settings.wrap);
        })
        .apply(move |cache, page| {
            let mut settings = apply.borrow_mut();

            settings.tab_width = cache
                .get_as::<TextField>(control(cache, page, 1))
                .unwrap()
                .text();
            settings.line_numbers = checked(cache, page, 2);
            settings.wrap = checked(cache, page, 3);
        })
        .defaults(|cache, page| {
            let field = control(cache, page, 1);

            cache.get_as_mut::<TextField>(field).unwrap().set_text("4");
            check(cache, page, 2, true);
            check(cache, page, 3, false);
        })
}

/// The mockup's dialog: General, Editor, Fonts, and Shortcuts.
fn mockup(settings: &Shared) -> SettingsDialog {
    SettingsDialog::new(vec![
        general(settings),
        editor(settings),
        SettingsPage::new("Fonts"),
        SettingsPage::new("Shortcuts"),
    ])
}

/// A window with a settings dialog opened in it.
struct Fixture {
    engine: Engine<Reports>,
    backend: HeadlessBackend,
    reports: Reports,
    now: Instant,
    dialog: WidgetId,
}

impl Fixture {
    fn open(dialog: SettingsDialog) -> Self {
        let mut engine: Engine<Reports> = Engine::new(size(640, 480), 30);
        let mut dialog = Some(dialog);

        engine.on_idle(move |_, ui| {
            if let Some(dialog) = dialog.take() {
                dialog.open(ui, |reports: &mut Reports, _, outcome| {
                    reports.outcomes.push(outcome);
                });
            }
        });
        engine.on_custom::<Applied, _>(|reports, _, _, _| reports.applied += 1);
        engine.on_custom::<DefaultsRestored, _>(|reports, _, _, restored| {
            reports.restored.push(restored.page);
        });

        let mut reports = Reports::default();

        engine.run_idle(&mut reports);

        let dialog = engine.widgets().top_modal().expect("the dialog opened");
        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(640, 480)),
            reports,
            now: Instant::now(),
            dialog,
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
            .part(self.dialog, name)
            .expect("the part")
    }

    /// Clicks a widget at a point relative to its upper left-hand corner.
    fn click_at(&mut self, id: WidgetId, x: i32, y: i32) {
        let origin = self.engine.widgets().absolute_origin(id);
        let at = point(origin.x + x, origin.y + y);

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

    /// Clicks the middle of a part.
    fn click(&mut self, name: &str) {
        let id = self.part(name);
        let size = self.engine.widgets().get(id).unwrap().get_size();

        self.click_at(id, size.w as i32 / 2, size.h as i32 / 2);
    }

    fn is_enabled(&mut self, name: &str) -> bool {
        let id = self.part(name);

        self.engine.widgets().get(id).unwrap().is_enabled()
    }

    fn dialog(&mut self) -> &SettingsDialog {
        self.engine
            .widgets()
            .get_as::<SettingsDialog>(self.dialog)
            .unwrap()
    }

    fn current(&mut self) -> usize {
        self.dialog().current_page()
    }

    fn page(&mut self, index: usize) -> WidgetId {
        self.dialog().page(index).expect("the page was added")
    }

    /// Returns whether a page's widget shows.
    fn shows(&mut self, index: usize) -> bool {
        let page = self.page(index);
        let widgets = self.engine.widgets();
        let mut id = page;

        while id != ROOT_WIDGET_ID {
            let widget = widgets.get(id).unwrap();

            if widget.is_hidden() {
                return false;
            }

            id = widget.get_parent();
        }

        true
    }

    /// Changes a check box on a page from code, as a click would, and lets a frame pass.
    fn set_check(&mut self, page: usize, n: usize, on: bool) {
        let page = self.page(page);

        check(self.engine.widgets(), page, n, on);
        self.frame();
    }

    /// Types into the search field from code, and lets a frame pass.
    fn search(&mut self, text: &str) {
        let field = self.part("search");

        self.engine
            .widgets()
            .get_as_mut::<TextField>(field)
            .unwrap()
            .set_text(text);
        self.frame();
    }

    fn heading(&mut self) -> String {
        let heading = self.part("heading");

        self.engine
            .widgets()
            .get_as::<Text>(heading)
            .unwrap()
            .get_text()
    }

    fn is_gone(&mut self) -> bool {
        let widgets = self.engine.widgets();

        widgets.top_modal().is_none() && widgets.get(self.dialog).is_none()
    }
}

fn settings() -> Shared {
    Rc::new(RefCell::new(Settings::default()))
}

#[test]
fn load_puts_the_settings_in_the_controls() {
    let settings = settings();

    settings.borrow_mut().wrap = true;
    settings.borrow_mut().tab_width = "8".to_string();

    let mut fixture = Fixture::open(mockup(&settings));
    let editor = fixture.page(1);
    let widgets = fixture.engine.widgets();

    assert_eq!(
        widgets
            .get_as::<TextField>(control(widgets, editor, 1))
            .unwrap()
            .text(),
        "8"
    );
    assert!(checked(widgets, editor, 3));
    assert!(!fixture.is_enabled("apply"));
}

#[test]
fn apply_is_enabled_only_while_something_changed() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));

    assert!(!fixture.is_enabled("apply"));

    fixture.set_check(1, 3, true);
    assert!(fixture.is_enabled("apply"));

    fixture.set_check(1, 3, false);
    assert!(!fixture.is_enabled("apply"));
}

#[test]
fn clicking_a_check_box_enables_apply() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));
    let general = fixture.page(0);
    let open_last = control(fixture.engine.widgets(), general, 0);

    fixture.click_at(open_last, 6, 10);
    assert!(checked(fixture.engine.widgets(), general, 0));
    assert!(fixture.is_enabled("apply"));
}

#[test]
fn apply_writes_the_changes_and_keeps_the_dialog_open() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));

    fixture.set_check(1, 3, true);
    fixture.click("apply");

    assert!(settings.borrow().wrap);
    assert_eq!(fixture.reports.applied, 1);
    assert!(fixture.reports.outcomes.is_empty());
    assert!(!fixture.is_enabled("apply"));
    assert!(!fixture.is_gone());

    // What Apply wrote counts as unchanged now: changing it back is a change.
    fixture.set_check(1, 3, false);
    assert!(fixture.is_enabled("apply"));
}

#[test]
fn ok_applies_and_closes() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));
    let editor = fixture.page(1);
    let field = control(fixture.engine.widgets(), editor, 1);

    fixture
        .engine
        .widgets()
        .get_as_mut::<TextField>(field)
        .unwrap()
        .set_text("2");
    fixture.frame();
    fixture.click("ok");

    assert_eq!(settings.borrow().tab_width, "2");
    assert_eq!(fixture.reports.applied, 1);
    assert_eq!(fixture.reports.outcomes, vec![SettingsOutcome::Accepted]);
    assert!(fixture.is_gone());
}

#[test]
fn return_presses_ok() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));

    fixture.set_check(0, 0, true);
    fixture.key(Key::Return);

    assert!(settings.borrow().open_last);
    assert_eq!(fixture.reports.outcomes, vec![SettingsOutcome::Accepted]);
    assert!(fixture.is_gone());
}

#[test]
fn ok_without_changes_applies_nothing() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));

    fixture.click("ok");

    assert_eq!(fixture.reports.applied, 0);
    assert_eq!(fixture.reports.outcomes, vec![SettingsOutcome::Accepted]);
    assert_eq!(*settings.borrow(), Settings::default());
}

#[test]
fn cancel_and_escape_drop_the_changes() {
    for cancel in [true, false] {
        let settings = settings();
        let mut fixture = Fixture::open(mockup(&settings));

        fixture.set_check(1, 3, true);

        if cancel {
            fixture.click("cancel");
        } else {
            fixture.key(Key::Escape);
        }

        assert_eq!(*settings.borrow(), Settings::default());
        assert_eq!(fixture.reports.applied, 0);
        assert_eq!(fixture.reports.outcomes, vec![SettingsOutcome::Cancelled]);
        assert!(fixture.is_gone());
    }
}

#[test]
fn choosing_a_category_shows_its_page() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));

    assert_eq!(fixture.current(), 0);
    assert!(fixture.shows(0));
    assert!(!fixture.shows(1));
    assert_eq!(fixture.heading(), "General");

    // The second row of the sidebar: under its two-pixel inset and the first 22-pixel row.
    let sidebar = fixture.part("sidebar");

    fixture.click_at(sidebar, 40, 2 + 22 + 11);
    assert_eq!(fixture.current(), 1);
    assert!(fixture.shows(1));
    assert!(!fixture.shows(0));
    assert_eq!(fixture.heading(), "Editor");
}

#[test]
fn restore_defaults_changes_only_the_shown_page() {
    let settings = settings();

    settings.borrow_mut().wrap = true;
    settings.borrow_mut().line_numbers = false;
    settings.borrow_mut().open_last = true;

    let mut fixture = Fixture::open(mockup(&settings));

    // General has no defaults.
    assert!(!fixture.is_enabled("restore"));

    let sidebar = fixture.part("sidebar");

    fixture.click_at(sidebar, 40, 2 + 22 + 11);
    assert!(fixture.is_enabled("restore"));
    fixture.click("restore");

    let (general, editor) = (fixture.page(0), fixture.page(1));
    let widgets = fixture.engine.widgets();

    assert!(checked(widgets, editor, 2));
    assert!(!checked(widgets, editor, 3));
    assert!(checked(widgets, general, 0));
    assert_eq!(fixture.reports.restored, vec![1]);

    // Only the controls changed: OK or Apply writes them.
    assert!(settings.borrow().wrap);
    assert!(fixture.is_enabled("apply"));
    fixture.click("apply");
    assert!(!settings.borrow().wrap);
    assert!(settings.borrow().line_numbers);
    assert!(settings.borrow().open_last);
}

#[test]
fn search_shows_the_page_of_an_option() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));

    // The text of a check box on the Editor page.
    fixture.search("WRAP");
    assert_eq!(fixture.current(), 1);
    assert_eq!(fixture.heading(), "Editor");
    assert!(fixture.shows(1));

    // A page's name.
    fixture.search("fonts");
    assert_eq!(fixture.current(), 2);

    // A keyword.
    fixture.search("indent");
    assert_eq!(fixture.current(), 1);

    // The shown page stays while it matches, and nothing matching changes nothing.
    fixture.search("e");
    assert_eq!(fixture.current(), 1);
    fixture.search("nothing like this");
    assert_eq!(fixture.current(), 1);
    fixture.search("");
    assert_eq!(fixture.current(), 1);
}

#[test]
fn search_does_not_match_what_was_typed_in_a_field() {
    let settings = settings();

    settings.borrow_mut().tab_width = "shortcuts".to_string();

    let mut fixture = Fixture::open(mockup(&settings));

    fixture.search("shortcuts");
    assert_eq!(fixture.current(), 3);
}

#[test]
fn a_dialog_without_search_has_no_search_part() {
    let settings = settings();
    let fixture = Fixture::open(mockup(&settings).search(false));
    let mut fixture = fixture;

    assert_eq!(
        fixture.engine.widgets().part(fixture.dialog, "search"),
        None
    );
}

#[test]
fn tabs_show_the_pages_and_apply_works_the_same() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings).layout(SettingsLayout::Tabs));
    let tabs = fixture.part("tabs");

    assert_eq!(
        fixture.engine.widgets().part(fixture.dialog, "sidebar"),
        None
    );
    assert_eq!(
        fixture.engine.widgets().part(fixture.dialog, "heading"),
        None
    );
    assert!(fixture.shows(0));
    assert!(!fixture.shows(1));

    let second = fixture
        .engine
        .widgets()
        .get_as::<TabView>(tabs)
        .unwrap()
        .tabs()[1];

    fixture.click_at(second, 10, 10);
    assert_eq!(fixture.current(), 1);
    assert!(fixture.shows(1));
    assert!(!fixture.shows(0));

    // The page fills the tab.
    let page = fixture.page(1);
    let page_size = fixture.engine.widgets().get(page).unwrap().get_size();

    assert!(page_size.w > 400 && page_size.h > 50, "{page_size:?}");

    fixture.search("open the last");
    assert_eq!(fixture.current(), 0);

    fixture.set_check(1, 3, true);
    fixture.click("ok");
    assert!(settings.borrow().wrap);
    assert_eq!(fixture.reports.outcomes, vec![SettingsOutcome::Accepted]);
}

#[test]
fn the_dialog_is_centered_in_the_window() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));
    let dialog = fixture.engine.widgets().get(fixture.dialog).unwrap();

    assert_eq!(dialog.get_size(), size(520, 260));
    assert_eq!(dialog.get_origin(), point(60, 110));
}

#[test]
fn callbacks_run_for_their_dialog() {
    let settings = settings();
    let mut fixture = Fixture::open(mockup(&settings));
    let dialog = fixture.dialog;

    fixture.engine.on_apply(dialog, move |reports, _ui, id| {
        assert_eq!(id, dialog);
        reports.applied += 100;
    });
    fixture
        .engine
        .on_restore_defaults(dialog, move |reports, _ui, id, page| {
            assert_eq!(id, dialog);
            reports.restored.push(page + 100);
        });

    let sidebar = fixture.part("sidebar");

    fixture.click_at(sidebar, 40, 2 + 22 + 11);
    fixture.click("restore");
    fixture.set_check(1, 3, true);
    fixture.click("apply");

    assert_eq!(fixture.reports.restored, vec![1, 101]);
    assert_eq!(fixture.reports.applied, 101);
}

#[test]
fn a_form_builds_a_settings_dialog_that_reports_its_outcome() {
    let mut registry = WidgetRegistry::new();

    pushrod_extra_widgets::register(&mut registry);

    let widget = registry
        .create(
            "extra.settings_dialog",
            &Properties::new()
                .with_text("title", "Preferences")
                .with_text("pages", "General\nEditor\nFonts")
                .with_text("layout", "tabs")
                .with_bool("search", false),
        )
        .expect("a settings dialog");
    let mut engine: Engine<()> = Engine::new(size(640, 480), 30);
    let id = engine.widgets().add_child(ROOT_WIDGET_ID, widget);
    let widgets = engine.widgets();
    let ok = widgets.part(id, "ok").unwrap();
    let cancel = widgets.part(id, "cancel").unwrap();
    let apply = widgets.part(id, "apply").unwrap();

    assert_eq!(widgets.part(id, "search"), None);
    assert!(widgets.part(id, "tabs").is_some());
    assert_eq!(widgets.get(id).unwrap().accessibility().name, "Preferences");

    let dialog = widgets.get_as::<SettingsDialog>(id).unwrap();

    assert!(dialog.page(2).is_some());
    assert_eq!(dialog.page(3), None);
    assert_eq!(dialog.outcome(ok), Some(SettingsOutcome::Accepted));
    assert_eq!(dialog.outcome(cancel), Some(SettingsOutcome::Cancelled));
    assert_eq!(dialog.outcome(apply), None);
    assert_eq!(
        registry
            .default_event("extra.settings_dialog")
            .map(|e| e.name),
        Some("Applied")
    );
    assert!(
        registry
            .create(
                "extra.settings_dialog",
                &Properties::new().with_text("layout", "columns"),
            )
            .is_err()
    );
}

#[test]
fn apply_changes_applies_a_dialog_opened_by_the_application() {
    let settings = settings();
    let mut engine: Engine<Reports> = Engine::new(size(640, 480), 30);
    let mut dialog = Some(mockup(&settings));

    engine.on_idle(move |_, ui| {
        if let Some(dialog) = dialog.take() {
            let id = ui.widgets().add_child(ROOT_WIDGET_ID, Box::new(dialog));
            let page = ui
                .widgets()
                .get_as::<SettingsDialog>(id)
                .unwrap()
                .page(1)
                .unwrap();

            assert!(!SettingsDialog::apply_changes(ui, id));
            check(ui.widgets(), page, 3, true);
            assert!(SettingsDialog::apply_changes(ui, id));
            assert!(!SettingsDialog::apply_changes(ui, id));
            assert!(!SettingsDialog::apply_changes(ui, ROOT_WIDGET_ID));
        }
    });
    engine.on_custom::<Applied, _>(|reports, _, _, _| reports.applied += 1);

    let mut reports = Reports::default();

    engine.run_idle(&mut reports);
    engine.advance(Instant::now(), &mut reports);

    assert!(settings.borrow().wrap);
    assert_eq!(reports.applied, 1);
}
