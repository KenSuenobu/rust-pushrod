//! The user interface's locale (issue #468), on the headless backend: the operating system's
//! locale is taken as the run loop starts unless the application chose one, a change tells and
//! repaints every `Widget` and emits `LocaleChanged`, and replacing one of Pushrod's own strings
//! (directly or from a resource set) emits `StringChanged`.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::EngineEvent;
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod::locale::{self, Locale, string_override};
use pushrod::paint::Painter;
use pushrod::resource::Resources;
use pushrod::widget::{Widget, WidgetCore};
use std::cell::RefCell;
use std::rc::Rc;

/// A `Widget` that records the locale tags it was told about.
#[derive(Debug)]
struct Listener {
    core: WidgetCore,
    /// The old and new tags of every change, shared with the test.
    heard: Heard,
}

impl Widget for Listener {
    /// Returns the shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Paints nothing.
    ///
    /// # Arguments
    ///
    /// * `_p` - Unused.
    fn paint(&self, _p: &mut dyn Painter) {}

    /// Records the change.
    ///
    /// # Arguments
    ///
    /// * `old` - The locale before the change.
    fn locale_changed(&mut self, old: &Locale) {
        self.heard
            .borrow_mut()
            .push((old.tag().to_string(), locale::current().tag().to_string()));
    }
}

/// The old and new tags of every locale change a `Listener` heard, shared with the test.
type Heard = Rc<RefCell<Vec<(String, String)>>>;

/// Builds an engine that records its engine events, with one `Listener`.
///
/// # Returns
///
/// The engine and what the listener heard.
fn listening() -> (Engine<Vec<EngineEvent>>, Heard) {
    let mut engine: Engine<Vec<EngineEvent>> = Engine::new(size(200, 100), 30);
    let heard = Rc::new(RefCell::new(Vec::new()));

    engine.add_widget(Listener {
        core: WidgetCore::new(pushrod::geometry::point(0, 0), size(10, 10)),
        heard: heard.clone(),
    });
    engine.on_engine_event(|log, _ui, event| log.push(event.clone()));

    (engine, heard)
}

/// Returns the locale changes in an engine event log.
///
/// # Arguments
///
/// * `log` - The events.
///
/// # Returns
///
/// The old and new tag of each `LocaleChanged`.
fn changes(log: &[EngineEvent]) -> Vec<(String, String)> {
    log.iter()
        .filter_map(|event| match event {
            EngineEvent::LocaleChanged { old, new } => Some((old.clone(), new.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_system_locale_is_taken_as_the_loop_starts() {
    let (mut engine, heard) = listening();
    let mut backend = HeadlessBackend::new(size(200, 100));

    backend.system_locale = Some("fr_FR.UTF-8".to_string());

    let log = engine.run(&mut backend, Vec::new());

    assert_eq!(engine.locale().tag(), "fr-FR");
    assert_eq!(
        changes(&log),
        vec![("en-US".to_string(), "fr-FR".to_string())]
    );
    assert_eq!(
        *heard.borrow(),
        vec![("en-US".to_string(), "fr-FR".to_string())]
    );
}

#[test]
fn a_chosen_locale_wins_over_the_system_locale() {
    let (mut engine, _heard) = listening();
    let mut backend = HeadlessBackend::new(size(200, 100));

    backend.system_locale = Some("fr-FR".to_string());

    assert!(engine.set_locale("de-DE").unwrap());

    let log = engine.run(&mut backend, Vec::new());

    assert_eq!(engine.locale().tag(), "de-DE");
    assert_eq!(
        changes(&log),
        vec![("en-US".to_string(), "de-DE".to_string())]
    );
}

#[test]
fn a_malformed_system_locale_is_ignored() {
    let (mut engine, _heard) = listening();
    let mut backend = HeadlessBackend::new(size(200, 100));

    backend.system_locale = Some("???".to_string());

    let log = engine.run(&mut backend, Vec::new());

    assert_eq!(engine.locale().tag(), "en-US");
    assert!(changes(&log).is_empty());
}

#[test]
fn setting_the_same_locale_again_changes_nothing() {
    let (mut engine, heard) = listening();

    assert!(!engine.set_locale("en_US").unwrap());
    assert!(engine.set_locale("de-DE").unwrap());
    assert!(!engine.set_locale("de_DE").unwrap());
    assert_eq!(heard.borrow().len(), 1);
}

#[test]
fn a_malformed_tag_leaves_the_locale_alone() {
    let (mut engine, heard) = listening();

    assert!(matches!(
        engine.set_locale("German"),
        Err(Error::Locale { .. })
    ));
    assert_eq!(engine.locale().tag(), "en-US");
    assert!(heard.borrow().is_empty());
}

#[test]
fn a_change_repaints_every_widget() {
    let (mut engine, _heard) = listening();
    let mut backend = HeadlessBackend::new(size(200, 100));

    engine.widgets().draw_loop(&mut backend);

    let painted = backend.painted.len();

    engine.set_locale("de-DE").unwrap();
    engine.widgets().draw_loop(&mut backend);

    // The root and the listener.
    assert_eq!(backend.painted.len(), painted + 2);
}

#[test]
fn a_callback_changes_the_locale_at_run_time() {
    let mut engine: Engine<Vec<EngineEvent>> = Engine::new(size(200, 100), 30);
    let mut backend = HeadlessBackend::new(size(200, 100));

    engine.on_start(|_log, ui| {
        ui.set_locale("fr-FR").unwrap();
        assert_eq!(ui.locale().tag(), "fr-FR");
    });
    engine.on_engine_event(|log, _ui, event| log.push(event.clone()));
    backend.system_locale = Some("de-DE".to_string());

    let log = engine.run(&mut backend, Vec::new());

    assert_eq!(engine.locale().tag(), "fr-FR");
    assert_eq!(
        changes(&log).last(),
        Some(&("de-DE".to_string(), "fr-FR".to_string()))
    );
}

#[test]
fn replacing_a_string_tells_the_widgets() {
    let (mut engine, heard) = listening();
    let mut backend = HeadlessBackend::new(size(200, 100));

    assert!(engine.set_string("pushrod.cancel", Some("Dismiss")));
    assert!(!engine.set_string("pushrod.cancel", Some("Dismiss")));
    assert_eq!(
        string_override("pushrod.cancel").as_deref(),
        Some("Dismiss")
    );
    assert_eq!(heard.borrow().len(), 1);

    assert!(engine.set_string("pushrod.cancel", None));
    assert_eq!(string_override("pushrod.cancel"), None);

    let log = engine.run(&mut backend, Vec::new());
    let keys: Vec<_> = log
        .iter()
        .filter_map(|event| match event {
            EngineEvent::StringChanged { key } => Some(key.as_str()),
            _ => None,
        })
        .collect();

    assert_eq!(keys, ["pushrod.cancel", "pushrod.cancel"]);
}

#[test]
fn resource_strings_replace_pushrods_own_until_freed() {
    let mut engine: Engine = Engine::new(size(200, 100), 30);
    let mut file = FormFile::new();

    file.resources
        .strings
        .add("pushrod.cancel", "Dismiss".to_string())
        .unwrap();
    file.resources
        .strings
        .add("GREETING", "Hello".to_string())
        .unwrap();

    engine.set_resources(Resources::from_bytes(&file.to_bytes().unwrap()).unwrap());

    assert_eq!(
        string_override("pushrod.cancel").as_deref(),
        Some("Dismiss")
    );
    assert_eq!(string_override("GREETING"), None);

    engine.clear_resources();

    assert_eq!(string_override("pushrod.cancel"), None);
}

#[test]
fn a_new_engine_does_not_inherit_an_earlier_engines_locale_or_strings() {
    let mut first: Engine = Engine::new(size(200, 100), 30);

    first.set_locale("de-DE").unwrap();
    first.set_string("pushrod.cancel", Some("Dismiss"));
    drop(first);

    let mut second: Engine<Vec<EngineEvent>> = Engine::new(size(200, 100), 30);
    let mut backend = HeadlessBackend::new(size(200, 100));

    assert_eq!(second.locale().tag(), "en-US");
    assert_eq!(string_override("pushrod.cancel"), None);

    second.on_engine_event(|log, _ui, event| log.push(event.clone()));

    let log = second.run(&mut backend, Vec::new());

    assert_eq!(second.locale().tag(), "en-US");
    assert!(changes(&log).is_empty());
}
