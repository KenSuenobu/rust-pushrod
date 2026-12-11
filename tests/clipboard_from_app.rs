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

//! The clipboard between the engine and the backend: application code (not a widget) places text
//! on it through the widget cache, and a widget reads it only by asking to paste.

use pushrod::backend::Backend;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn text_set_on_the_cache_reaches_the_clipboard_on_the_next_frame() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);
    let mut backend = HeadlessBackend::new(size(100, 100));

    engine.widgets().set_clipboard_text("ids::images::LOGO");
    // The empty script closes the window after one pass, which hands the text on.
    engine.run(&mut backend, ());

    assert_eq!(
        backend.clipboard_text().as_deref(),
        Some("ids::images::LOGO")
    );
}

/// Asks to paste when pressed, records the text it is given, and reports it as a text change.
struct Paster {
    core: WidgetCore,
    pasted: Rc<RefCell<Vec<String>>>,
}

impl Widget for Paster {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            Event::PointerPressed { .. } => {
                ctx.request_paste();
                Propagation::Stop
            }
            Event::PasteText { id, text } => {
                self.pasted.borrow_mut().push(text.clone());
                ctx.emit(Event::TextChanged { id: *id });
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

/// An engine with a [`Paster`] filling the window, its record of pastes, and a headless backend
/// whose clipboard holds `clipboard`.
fn paster(clipboard: Option<&str>) -> (Engine<u32>, Rc<RefCell<Vec<String>>>, HeadlessBackend) {
    let mut engine: Engine<u32> = Engine::new(size(100, 100), 30);
    let pasted = Rc::new(RefCell::new(Vec::new()));
    let mut core = WidgetCore::new(point(0, 0), size(100, 100));

    core.set_event_mask(EventMask::POINTER_BUTTONS);
    engine.add_widget(Paster {
        core,
        pasted: pasted.clone(),
    });

    let mut backend = HeadlessBackend::new(size(100, 100));

    backend.clipboard = clipboard.map(str::to_string);
    (engine, pasted, backend)
}

/// A left-button press at (10, 10).
fn press() -> InputEvent {
    InputEvent::MouseDown {
        position: point(10, 10),
        button: MouseButton::Left,
        clicks: 1,
    }
}

#[test]
fn nothing_reads_the_clipboard_until_a_widget_asks_to_paste() {
    let (mut engine, pasted, mut backend) = paster(Some("Jane Doe"));

    engine.run(&mut backend, 0);
    engine.run(&mut backend, 0);

    assert_eq!(backend.clipboard_reads, 0);
    assert!(pasted.borrow().is_empty());
}

#[test]
fn each_request_reads_once_and_delivers_the_text() {
    let (mut engine, pasted, mut backend) = paster(Some("Jane Doe"));

    engine.on_event(|changes, _ui, event| {
        if matches!(event, Event::TextChanged { .. }) {
            *changes += 1;
        }
    });

    backend.push_event(press());
    backend.push_event(press());

    let changes = engine.run(&mut backend, 0);

    assert_eq!(backend.clipboard_reads, 2, "one read per request");
    assert_eq!(
        *pasted.borrow(),
        vec!["Jane Doe".to_string(), "Jane Doe".to_string()]
    );
    assert_eq!(
        changes, 2,
        "events generated while pasting reach the callbacks"
    );
}

#[test]
fn a_paste_sees_the_clipboard_as_it_is_now() {
    let (mut engine, pasted, mut backend) = paster(Some("Jane Doe"));

    // Copied by the application after the backend clipboard was set.
    engine.widgets().set_clipboard_text("Anytown");
    backend.push_event(press());
    engine.run(&mut backend, 0);

    assert_eq!(*pasted.borrow(), vec!["Anytown".to_string()]);
}

#[test]
fn an_empty_clipboard_is_read_but_nothing_is_delivered() {
    let (mut engine, pasted, mut backend) = paster(None);

    backend.push_event(press());
    engine.run(&mut backend, 0);

    assert_eq!(backend.clipboard_reads, 1);
    assert!(pasted.borrow().is_empty());
}

#[test]
fn checking_for_text_never_reads_the_clipboard() {
    let mut backend = HeadlessBackend::new(size(10, 10));

    assert!(!backend.has_clipboard_text());

    backend.clipboard = Some("Anytown".to_string());

    assert!(backend.has_clipboard_text());
    assert_eq!(backend.clipboard_reads, 0);
}
