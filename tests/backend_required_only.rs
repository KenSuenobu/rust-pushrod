//! The `Backend` growth rule (#485): a backend that implements only the trait's required methods
//! must keep compiling and running through every 1.x release.
//!
//! [`MinimalBackend`] below implements exactly the required methods and nothing else.  If a 1.x
//! change adds a `Backend` method without a default implementation, this file stops compiling,
//! which is the breaking change the rule forbids.  Keep it that way: never add an optional method
//! here.

use pushrod::backend::headless::RecordingPainter;
use pushrod::backend::{Backend, Waker};
use pushrod::color::Color;
use pushrod::desktop::notify::{Notification, NotificationId};
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EventMask};
use pushrod::file_dialog::FileDialog;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{InputEvent, TextInputPurpose};
use pushrod::paint::{CachePolicy, Painter};
use pushrod::root_widget::RootWidget;
use pushrod::state::WindowPlacement;
use pushrod::widget::WidgetId;
use std::collections::VecDeque;
use std::time::Duration;

/// A backend with only the required `Backend` methods: no window, input from a script.
struct MinimalBackend {
    /// The window's size in logical pixels.
    size: Size,
    /// Batches of input to deliver, one per poll; `InputEvent::Quit` once they run out.
    script: VecDeque<Vec<InputEvent>>,
    /// The `Widget`s painted, in order.
    painted: Vec<WidgetId>,
    /// The `Widget` textures drawn into frames, in order.
    drawn: Vec<WidgetId>,
    /// How many frames were presented.
    frames: usize,
    /// The clipboard's text.
    clipboard: Option<String>,
}

impl MinimalBackend {
    /// Builds a backend with an empty script.
    ///
    /// # Arguments
    ///
    /// * `size` - The window's size in logical pixels.
    ///
    /// # Returns
    ///
    /// The backend.
    fn new(size: Size) -> Self {
        Self {
            size,
            script: VecDeque::new(),
            painted: Vec::new(),
            drawn: Vec::new(),
            frames: 0,
            clipboard: None,
        }
    }
}

impl Backend for MinimalBackend {
    fn cache_policy(&self) -> CachePolicy {
        CachePolicy::default()
    }

    fn window_size(&self) -> Size {
        self.size
    }

    fn resize_window(&mut self, size: Size) {
        self.size = size;
    }

    fn set_event_mask(&mut self, _mask: EventMask) {}

    fn set_text_input(&mut self, _active: bool, _purpose: TextInputPurpose) {}

    fn poll_events(&mut self, _wait: Option<Duration>) -> Vec<InputEvent> {
        self.script
            .pop_front()
            .unwrap_or_else(|| vec![InputEvent::Quit])
    }

    fn waker(&self) -> Option<Waker> {
        None
    }

    fn paint_widget(&mut self, id: WidgetId, _size: Size, paint: &mut dyn FnMut(&mut dyn Painter)) {
        paint(&mut RecordingPainter::default());
        self.painted.push(id);
    }

    fn measure(&mut self, measure: &mut dyn FnMut(&mut dyn Painter)) {
        measure(&mut RecordingPainter::default());
    }

    fn begin_frame(&mut self, _clear: Color) {}

    fn draw_widget(&mut self, id: WidgetId, _source: Rect, _dest: Rect) {
        self.drawn.push(id);
    }

    fn present(&mut self) {
        self.frames += 1;
    }

    fn take_notices(&mut self) -> Vec<EngineEvent> {
        Vec::new()
    }

    fn clipboard_text(&mut self) -> Option<String> {
        self.clipboard.clone()
    }

    fn has_clipboard_text(&mut self) -> bool {
        self.clipboard.is_some()
    }

    fn set_clipboard_text(&mut self, text: &str) {
        self.clipboard = Some(text.to_string());
    }

    fn open_url(&mut self, url: &str) -> Result<(), String> {
        Err(format!("no handler for {url}"))
    }
}

#[test]
fn a_backend_with_only_the_required_methods_runs_the_loop() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(60, 40), 30);
    let mut backend = MinimalBackend::new(size(60, 40));

    engine.widgets().set_event_mask(0, EventMask::WINDOW);
    engine.on_event(|log, _ui, event| log.push(format!("{event:?}")));
    backend
        .script
        .push_back(vec![InputEvent::Resized(size(80, 50))]);

    let log = engine.run(&mut backend, Vec::new());

    assert!(
        log.iter().any(|e| e.contains("EventBroadcast")),
        "the scripted resize reached the application: {log:?}"
    );
    assert!(!engine.is_running(), "the end of the script quits the loop");
}

#[test]
fn a_backend_with_only_the_required_methods_paints_and_composes() {
    let mut engine: Engine = Engine::new(size(40, 30), 30);
    let mut backend = MinimalBackend::new(size(40, 30));
    let child = engine.add_widget(RootWidget::new(size(10, 10)));

    assert!(engine.widgets().draw_loop(&mut backend));
    backend.present();

    assert_eq!(backend.painted, vec![0, child]);
    assert_eq!(backend.drawn, vec![0, child]);
    assert_eq!(backend.frames, 1);
}

#[test]
fn the_defaults_of_the_optional_methods_are_safe() {
    let mut backend = MinimalBackend::new(size(20, 20));

    // Each optional method falls back to its documented default.
    assert_eq!(backend.scale_factor(), 1.0);
    assert_eq!(backend.pointer_scale(), 1.0);
    assert_eq!(backend.window_placement(), None);
    assert!(backend.displays().is_empty());
    assert_eq!(backend.system_locale(), None);
    assert_eq!(backend.live_textures(), None);
    assert_eq!(backend.primary_selection_text(), None);
    assert!(!backend.caps_lock());
    assert!(!backend.has_native_file_dialog());
    assert!(
        backend
            .show_file_dialog(&FileDialog::new(false, "."))
            .is_err(),
        "a backend without a native file dialog says so"
    );
    assert!(!backend.has_system_notifications());
    assert!(
        backend
            .send_notification(NotificationId(1), &Notification::from("Done"), &[])
            .is_err(),
        "a backend without system notifications says so"
    );
    assert!(
        backend
            .render_to_image(size(4, 4), 1.0, &mut |_| {})
            .is_err(),
        "a backend that cannot render offscreen says so"
    );

    // The setters with defaults are accepted and ignored.
    backend.set_title("Untitled");
    backend.set_minimum_window_size(size(10, 10));
    backend.set_primary_selection_text("ignored");
    backend.set_secure_input(true);
    backend.release_widget(1);

    // `place_window` defaults to a resize.
    let placement = WindowPlacement::new(point(5, 5), size(30, 25));
    backend.place_window(&placement);
    assert_eq!(backend.window_size(), size(30, 25));

    // The required clipboard methods work as implemented.
    assert!(!backend.has_clipboard_text());
    backend.set_clipboard_text("copied");
    assert_eq!(backend.clipboard_text().as_deref(), Some("copied"));
    assert!(backend.open_url("https://example.com").is_err());
}
