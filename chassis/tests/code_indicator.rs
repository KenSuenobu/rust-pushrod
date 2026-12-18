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

//! Tests for the code indicator: a small triangle in the upper right-hand corner of every widget
//! with a handler, which appears and disappears as handlers are added and removed, driven
//! headless.

use std::time::Instant;

use chassis::app::{self, ChassisState, WINDOW_H, WINDOW_W};
use chassis::code::handlers::{self, Opened};
use chassis::commands::Command;
use chassis::designer::overlay::{self, CodeMarker, MARKER_INSET, MARKER_SIZE};
use chassis::project::{new_project, open_project, save_project};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::{point, size};
use tempfile::TempDir;

/// The widgets on the form, as objects 1 and 2.
const WIDGETS: [&str; 2] = ["OkButton", "CancelButton"];

/// The OK button's object.
const OK: u32 = 1;

/// The window with a project open.
struct Fixture {
    /// Keeps the project's folder.
    _dir: TempDir,
    /// The engine.
    engine: Engine<ChassisState>,
    /// The application state.
    state: ChassisState,
}

impl Fixture {
    /// Opens a project with two buttons on its form and no handlers.
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("sample-app");
        let mut project = new_project(&root, &app::registry()).unwrap();
        let mut file = project.resource_file().unwrap().clone();

        for (number, name) in (1u32..).zip(WIDGETS) {
            let mut widget = ObjectRecord::new("pushrod.button");

            (widget.x, widget.y) = (20, 44 * number as i32);
            (widget.width, widget.height) = (120, 36);
            widget
                .properties
                .push(Property::named("text", FormValue::Text(name.to_string())));
            assert_eq!(file.add_object(Some(0), widget), number);
            file.add_symbol(SymbolKind::Id, number, name);
        }

        save_project(&mut project, file, &app::registry()).unwrap();

        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        app::set_project(&mut state, &mut engine, open_project(&root).unwrap());

        let mut fixture = Self {
            _dir: dir,
            engine,
            state,
        };

        fixture.settle();
        fixture
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Where the markers are, in window coordinates.
    fn markers(&mut self) -> Vec<pushrod::geometry::Point> {
        let content = self.state.ids.surface.content;
        let cache = self.engine.widgets();

        cache
            .children_of(content)
            .iter()
            .filter(|&&id| cache.get_as::<CodeMarker>(id).is_some())
            .map(|&id| cache.absolute_origin(id))
            .collect()
    }

    /// The upper right-hand corner of a widget, in window coordinates.
    fn corner(&mut self, object: u32) -> pushrod::geometry::Point {
        let id = self.state.designer.form().unwrap().id(object).unwrap();
        let visible = self.engine.widgets().visible_rect(id).unwrap();

        point(visible.x + visible.w as i32, visible.y)
    }
}

#[test]
fn a_form_without_handlers_has_no_triangles() {
    let mut f = Fixture::new();

    assert!(f.markers().is_empty());
}

#[test]
fn a_triangle_appears_in_the_corner_when_a_handler_is_added_and_goes_when_it_is_removed() {
    let mut f = Fixture::new();

    assert_eq!(
        handlers::open(&mut f.state, &mut f.engine, OK, "Clicked"),
        Some(Opened::Created("on_ok_button_clicked".into()))
    );
    f.settle();

    let corner = f.corner(OK);

    assert_eq!(
        f.markers(),
        vec![point(
            corner.x - MARKER_SIZE as i32 - MARKER_INSET,
            corner.y + MARKER_INSET
        )]
    );

    f.engine
        .trigger_action(f.state.action(Command::Undo).unwrap());
    f.settle();
    assert!(f.markers().is_empty());
}

#[test]
fn the_triangle_is_flat_and_a_right_angle_in_the_upper_right() {
    let rows = overlay::triangle_rows(4);

    assert_eq!(rows.len(), 4);
    assert_eq!((rows[0].x, rows[0].y, rows[0].w), (0, 0, 4));
    assert_eq!((rows[3].x, rows[3].y, rows[3].w), (3, 3, 1));
    assert!(
        rows.iter()
            .all(|row| row.x + row.w as i32 == 4 && row.h == 1)
    );
}
