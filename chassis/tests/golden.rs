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

//! Golden-image tests for Chassis's main screens (issue #197).  The whole window is drawn with
//! SDL's software renderer and compared with a PNG in `tests/golden/`.
//!
//! | Golden | Mockup | Reached by |
//! |---|---|---|
//! | `chassis-designer` | `chassis-1.png` | a click on the OK button |
//! | `chassis-events-menu` | `chassis-3.png` | a right-click on it, the pointer on `FocusGained` |
//! | `chassis-code-view` | `chassis-4.png` | a click on `FocusGained`, which adds its handler |
//!
//! The screens follow one another in one window, driven with the mouse through
//! `Engine::dispatch`, as a person would.
//!
//! * Text antialiasing and the system's monospace font differ between platforms, so plain
//!   `cargo test` drives and checks every screen but skips the comparison.
//!   `PUSHROD_GOLDEN=1 cargo test -p pushrod-chassis --test golden` compares, and
//!   `UPDATE_GOLDEN=1 cargo test -p pushrod-chassis --test golden` rewrites the goldens.
//!   Generate them on the platform CI uses (Linux under Xvfb).
//! * A mismatch writes `<name>.actual.png`, `<name>.expected.png` and `<name>.diff.png` to
//!   `$PUSHROD_GOLDEN_DIFF_DIR` (default `target/golden-diff`); CI uploads that directory.
//! * The comparison is Pushrod's own harness, `pushrod-sdl2/tests/support/golden.rs`.
//!
//! All sample data is fictional; it is the `screenshot` example's project.

use std::time::Instant;

use chassis::app::{self, ChassisState};
use chassis::editor_tabs::EditorTab;
use chassis::project_drawer::ResourceKind;
use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::form::SymbolKind;
use pushrod::geometry::{Point, point};
use pushrod::input::{InputEvent, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_sdl2::{Sdl2Backend, WindowSettings};
use pushrod_widgets::expander::Expander;
use pushrod_widgets::menu::{Menu, MenuItem};
use tempfile::TempDir;

#[path = "../../pushrod-sdl2/tests/support/golden.rs"]
mod golden;
#[path = "../examples/sample/mod.rs"]
mod sample;

use golden::{Pixels, check_golden, load_png};
use sample::{SAMPLE_DIALOG, SAMPLE_OK_BUTTON, sample_project, sample_resources};

/// The form the screens show.
const FORM: &str = "ContactDialog";

/// The event chosen in the events menu.
const EVENT: &str = "FocusGained";

/// The handler Chassis adds for [`EVENT`].
const HANDLER: &str = "on_ok_button_focus_gained";

/// The Chassis window, drawn by SDL, with the sample project open.
struct Window {
    /// Keeps the project's folder.
    dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
    /// Draws the window.
    backend: Sdl2Backend,
    /// When the window opened: every frame runs at this moment.
    opened: Instant,
}

impl Window {
    /// Opens the sample project from disk, on `ContactDialog`, with Images expanded in the
    /// project drawer as in the mockups.
    ///
    /// # Returns
    ///
    /// The window, drawn.
    fn open() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("contacts");
        let mut resources = sample_resources();

        resources.add_symbol(SymbolKind::Id, SAMPLE_OK_BUTTON, "OkButton");
        resources.add_symbol(SymbolKind::Id, SAMPLE_OK_BUTTON - 1, "CancelButton");

        let project = sample_project(&root, &resources).unwrap();
        let extent = app::window_size();
        let mut engine = Engine::new(extent, 30);
        let mut state = app::build(&mut engine);
        let mut backend = Sdl2Backend::new(&WindowSettings::new(app::TITLE, extent)).unwrap();

        // `Engine::run` does this; the code editor's font is registered with the engine.
        backend.set_fonts(engine.fonts().clone());
        engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut state);

        app::set_project(&mut state, &mut engine, project);
        assert!(app::open_resource(
            &mut state,
            &mut engine,
            ResourceKind::Forms,
            FORM
        ));

        let images = state
            .ids
            .project_drawer
            .section(ResourceKind::Images)
            .expander;

        engine
            .widgets()
            .get_as_mut::<Expander>(images)
            .unwrap()
            .set_expanded(true);

        let mut window = Self {
            dir,
            engine,
            state,
            backend,
            opened: Instant::now(),
        };

        window.settle();
        window
    }

    /// Draws a few frames and delivers the events they queue.  No time passes, so carets never
    /// blink off.
    fn settle(&mut self) {
        for _ in 0..4 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(self.opened, &mut self.state);
            self.engine.run_idle(&mut self.state);
        }
    }

    /// Moves the pointer.
    ///
    /// # Arguments
    ///
    /// * `position` - Where to, in window coordinates.
    fn point_at(&mut self, position: Point) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.state);
        self.settle();
    }

    /// Moves the pointer, then presses and releases a mouse button.
    ///
    /// # Arguments
    ///
    /// * `position` - Where, in window coordinates.
    /// * `button` - The button.
    fn click(&mut self, position: Point, button: MouseButton) {
        self.point_at(position);

        for event in [
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// The middle of a widget.
    ///
    /// # Arguments
    ///
    /// * `id` - The widget.
    ///
    /// # Returns
    ///
    /// The point, in window coordinates.
    fn middle(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// The item of the open events menu with a label.
    ///
    /// # Arguments
    ///
    /// * `label` - The label.
    ///
    /// # Returns
    ///
    /// The item's widget.
    fn menu_item(&mut self, label: &str) -> WidgetId {
        let cache = self.engine.widgets();
        let popup = cache.open_popups()[0];

        cache
            .get_as::<Menu>(popup)
            .unwrap()
            .items()
            .into_iter()
            .find(|&id| {
                cache
                    .get_as::<MenuItem>(id)
                    .is_some_and(|item| item.get_text() == label)
            })
            .unwrap()
    }

    /// Draws the whole window and reads it back.
    ///
    /// # Arguments
    ///
    /// * `name` - The screen's name, for the temporary file.
    ///
    /// # Returns
    ///
    /// The window's pixels.
    fn pixels(&mut self, name: &str) -> Pixels {
        let path = self.dir.path().join(format!("{name}.png"));

        self.engine.widgets().invalidate_all();
        self.engine.widgets().draw_loop(&mut self.backend);
        self.backend
            .save_screenshot(path.to_str().unwrap())
            .unwrap();
        load_png(&path).unwrap()
    }
}

/// Runs SDL without a display, unless the environment names a driver, and with the software
/// renderer, which is deterministic.
fn use_test_drivers() {
    // SAFETY: called before SDL starts, by the only test in this binary.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }
    }
}

#[test]
fn the_main_screens_match_their_goldens() {
    use_test_drivers();

    let mut window = Window::open();
    let mut screens = Vec::new();

    // The designer, with the OK button selected.
    let ok = window
        .state
        .designer
        .form()
        .unwrap()
        .id(SAMPLE_OK_BUTTON)
        .unwrap();
    let middle = window.middle(ok);

    window.click(middle, MouseButton::Left);
    assert_eq!(window.state.editor.active(), EditorTab::Designer);
    assert_eq!(window.engine.widgets().design_selection(), [ok]);

    let form = window.state.status.form.as_ref().unwrap();

    assert_eq!(
        (form.name.as_str(), form.widgets),
        (FORM, SAMPLE_DIALOG.len())
    );
    screens.push(("chassis-designer", window.pixels("chassis-designer")));

    // The events menu, with the pointer on an event that has no handler yet.
    window.click(middle, MouseButton::Right);
    assert_eq!(window.engine.widgets().open_popups().len(), 1);

    let item = window.menu_item(EVENT);
    let target = window.middle(item);

    window.point_at(target);
    screens.push(("chassis-events-menu", window.pixels("chassis-events-menu")));

    // The code view, with the handler that choosing the event added.
    window.click(target, MouseButton::Left);
    assert!(window.engine.widgets().open_popups().is_empty());
    assert_eq!(window.state.editor.active(), EditorTab::Code);
    assert!(
        window
            .state
            .code
            .buffer()
            .unwrap()
            .functions
            .iter()
            .any(|f| f.name == HANDLER)
    );
    screens.push(("chassis-code-view", window.pixels("chassis-code-view")));

    let extent = app::window_size();

    for (name, pixels) in &screens {
        assert_eq!((pixels.w, pixels.h), (extent.w, extent.h), "{name}");
    }

    // A golden equal to another could not catch a change to the screen it is named after.
    assert_ne!(screens[0].1, screens[1].1);
    assert_ne!(screens[1].1, screens[2].1);

    if std::env::var_os("PUSHROD_GOLDEN").is_none() && std::env::var_os("UPDATE_GOLDEN").is_none() {
        eprintln!("not compared: set PUSHROD_GOLDEN=1 to compare with chassis/tests/golden");

        return;
    }

    let failures: Vec<String> = screens
        .iter()
        .filter_map(|(name, pixels)| check_golden(name, pixels))
        .collect();

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
