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

//! The tutorial of the documentation's "Getting started with Chassis" page, done step by step
//! with the mouse and the keyboard: the Showcase's **Button** page, built in Chassis.  The
//! `screenshot` example takes the page's pictures from it, and `chassis/tests/tutorial.rs` checks
//! that the result is the Showcase's page and that the documentation gives the same values.

use std::path::{Path, PathBuf};
use std::time::Instant;

use chassis::app::{self, ChassisState, Command};
use chassis::designer::surface::FORM_BACKGROUND;
use pushrod::backend::Backend;
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::PropertyGrid;
use pushrod_extra_widgets::tool_palette::ToolPalette;
use pushrod_widgets::file_chooser::FileChooser;
use pushrod_widgets::menu::{Menu, MenuItem};

/// The name typed in New's file chooser: the project's folder and package.
pub const PROJECT: &str = "button-page";

/// The form a new project starts with.
const FORM: &str = "MainWindow";

/// One widget of the page, as the tutorial's table gives it.
#[derive(Debug, Clone, Copy)]
pub struct Placed {
    /// The type's name in the palette.
    pub tool: &'static str,
    /// The name typed in the inspector.
    pub name: &'static str,
    /// The text typed in the inspector.
    pub text: &'static str,
    /// The `x`, `y`, `width`, and `height` typed in the inspector.
    pub bounds: [i32; 4],
    /// The inspector's check boxes to click.
    pub clicks: &'static [&'static str],
}

/// The page's widgets, in the order of the Showcase's page.
pub const WIDGETS: [Placed; 7] = [
    Placed {
        tool: "Label",
        name: "StatesLabel",
        text: "Normal and disabled",
        bounds: [10, 10, 480, 18],
        clicks: &[],
    },
    Placed {
        tool: "Button",
        name: "NormalButton",
        text: "Normal",
        bounds: [10, 34, 120, 24],
        clicks: &[],
    },
    Placed {
        tool: "Button",
        name: "DisabledButton",
        text: "Disabled",
        bounds: [150, 34, 120, 24],
        clicks: &["enabled"],
    },
    Placed {
        tool: "Label",
        name: "ActionsLabel",
        text: "Default, cancel, and toggle",
        bounds: [10, 80, 480, 18],
        clicks: &[],
    },
    Placed {
        tool: "Button",
        name: "OkButton",
        text: "OK",
        bounds: [7, 101, 86, 30],
        clicks: &["Default"],
    },
    Placed {
        tool: "Button",
        name: "CancelButton",
        text: "Cancel",
        bounds: [100, 104, 80, 24],
        clicks: &["Cancel"],
    },
    Placed {
        tool: "Button",
        name: "BoldButton",
        text: "Bold",
        bounds: [190, 104, 80, 24],
        clicks: &["Toggle", "checked"],
    },
];

/// The line typed in the OK button's `Clicked` handler.
pub const OK_CODE: &str = "println!(\"OK clicked\");";

/// The line typed in the Cancel button's `Clicked` handler.
pub const CANCEL_CODE: &str = "println!(\"Cancel clicked\");";

/// The tutorial's steps, each a section of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Create the project.
    Create,
    /// Place the widgets and set their properties.
    Design,
    /// Write the handlers, and save.
    Code,
}

impl Step {
    /// Every step, in order.
    pub const ALL: [Step; 3] = [Step::Create, Step::Design, Step::Code];
}

/// The Chassis window while the tutorial is followed.
pub struct Tutorial<B: Backend> {
    /// The engine.
    pub engine: Engine<ChassisState>,
    /// The application state.
    pub state: ChassisState,
    /// Draws the window.
    pub backend: B,
    /// The folder the project is created in.
    folder: PathBuf,
}

impl<B: Backend> Tutorial<B> {
    /// Opens the Chassis window.
    ///
    /// # Arguments
    ///
    /// * `folder` - An existing folder to create the project in.
    /// * `backend` - Draws the window, which is [`app::window_size`] large.
    ///
    /// # Returns
    ///
    /// The window, with no project open.
    pub fn new(folder: &Path, mut backend: B) -> Self {
        let mut engine = Engine::new(app::window_size(), 30);
        let mut state = app::build(&mut engine);

        // `Engine::run` does this; the code editor's font is registered with the engine.
        backend.set_fonts(engine.fonts().clone());
        engine.dispatch(InputEvent::ScaleChanged(backend.scale_factor()), &mut state);

        let mut tutorial = Self {
            engine,
            state,
            backend,
            folder: folder.to_path_buf(),
        };

        tutorial.settle();
        tutorial
    }

    /// Does one step.  The steps before it must have been done.
    ///
    /// # Arguments
    ///
    /// * `step` - The step.
    ///
    /// # Returns
    ///
    /// `Ok` once done.
    ///
    /// # Errors
    ///
    /// A message if the window does not show what the step needs.
    pub fn take(&mut self, step: Step) -> Result<(), String> {
        match step {
            Step::Create => self.create(),
            Step::Design => WIDGETS.iter().try_for_each(|widget| self.place(widget)),
            Step::Code => self.write_code(),
        }
    }

    /// Returns the project's folder.
    ///
    /// # Returns
    ///
    /// The folder [`Step::Create`] makes.
    pub fn root(&self) -> PathBuf {
        self.folder.join(PROJECT)
    }

    /// Creates the project with **File ▸ New**.
    fn create(&mut self) -> Result<(), String> {
        self.state.folder = self.folder.clone();
        self.run(Command::New)?;

        let parts = self
            .engine
            .widgets()
            .top_modal()
            .and_then(|id| self.engine.widgets().get_as::<FileChooser>(id))
            .map(|chooser| chooser.typed_parts())
            .ok_or("New did not open the file chooser")?;

        self.click_widget(parts.name);
        self.type_text(PROJECT);
        self.click_widget(parts.buttons[0]);

        match &self.state.project {
            Some(_) => Ok(()),
            None => Err(format!("not created: {}", self.state.message)),
        }
    }

    /// Drags a widget from the palette onto the form, then sets its properties.
    fn place(&mut self, widget: &Placed) -> Result<(), String> {
        let from = self.tool(widget.tool)?;
        let [x, y, w, h] = widget.bounds;
        let form = self.form_origin()?;
        let to = point(form.x + x + w / 2, form.y + y + h / 2);

        self.drag(from, to);
        self.release(to, MouseButton::Left, 1);

        // The new widget is selected, so the inspector shows it.
        let values = [
            ("name", widget.name.to_string()),
            ("text", widget.text.to_string()),
            ("x", x.to_string()),
            ("y", y.to_string()),
            ("width", w.to_string()),
            ("height", h.to_string()),
        ];

        for (property, value) in values {
            // A double-click selects the value, which is one word, so typing replaces it.
            self.click_value(property, 1)?;
            self.click_value(property, 2)?;
            self.type_text(&value);
            self.key(Key::Return);

            if let Some(refused) = self.grid()?.invalid() {
                return Err(format!("{refused} of {} was refused", widget.name));
            }
        }

        for check_box in widget.clicks {
            self.click_value(check_box, 1)?;
        }

        Ok(())
    }

    /// Writes the two handlers and saves.
    fn write_code(&mut self) -> Result<(), String> {
        let ok = self.middle_of("OkButton")?;

        self.click(ok, 1);
        self.click(ok, 2);
        self.type_text(OK_CODE);
        self.key(Key::F(12));

        let cancel = self.middle_of("CancelButton")?;

        self.press(cancel, MouseButton::Right, 1);
        self.release(cancel, MouseButton::Right, 1);

        let clicked = self.menu_item("Clicked")?;

        self.click_widget(clicked);
        self.type_text(CANCEL_CODE);
        self.run(Command::Save)?;

        match self.state.status.modified {
            false => Ok(()),
            true => Err(format!("not saved: {}", self.state.message)),
        }
    }

    /// Draws a few frames and delivers the events they queue.
    pub fn settle(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.state);
            self.engine.run_idle(&mut self.state);
        }
    }

    /// Sends an input event, then settles.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.state);
        self.settle();
    }

    /// Moves the pointer.
    pub fn point_at(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
    }

    /// Moves the pointer, then presses a mouse button.
    pub fn press(&mut self, position: Point, button: MouseButton, clicks: u8) {
        self.point_at(position);
        self.send(InputEvent::MouseDown {
            position,
            button,
            clicks,
        });
    }

    /// Releases a mouse button.
    pub fn release(&mut self, position: Point, button: MouseButton, clicks: u8) {
        self.send(InputEvent::MouseUp {
            position,
            button,
            clicks,
        });
    }

    /// Presses the left button at a point and moves to another in steps, without releasing.
    pub fn drag(&mut self, from: Point, to: Point) {
        self.press(from, MouseButton::Left, 1);

        for step in 1..=4 {
            self.point_at(point(
                from.x + (to.x - from.x) * step / 4,
                from.y + (to.y - from.y) * step / 4,
            ));
        }
    }

    /// Clicks a point; `clicks` is 2 for the second click of a double-click.
    fn click(&mut self, position: Point, clicks: u8) {
        self.press(position, MouseButton::Left, clicks);
        self.release(position, MouseButton::Left, clicks);
    }

    /// Clicks the middle of a widget.
    fn click_widget(&mut self, id: WidgetId) {
        let middle = self.middle(id);

        self.click(middle, 1);
    }

    /// Types text.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.to_string()));
    }

    /// Presses and releases a key.
    fn key(&mut self, key: Key) {
        let modifiers = Modifiers::empty();

        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::KeyUp { key, modifiers });
    }

    /// Runs a command, as its menu item does.
    pub fn run(&mut self, command: Command) -> Result<(), String> {
        let action = self.state.action(command).ok_or("no such command")?;

        if !self.engine.trigger_action(action) {
            return Err(format!("{} is dimmed", command.label()));
        }

        self.settle();
        Ok(())
    }

    /// The middle of a widget, in window coordinates.
    pub fn middle(&mut self, id: WidgetId) -> Point {
        let extent = self
            .engine
            .widgets()
            .get(id)
            .map(|widget| widget.get_size())
            .unwrap_or_default();

        self.in_widget(id, Rect::new(0, 0, extent.w, extent.h))
    }

    /// The middle of an area of a widget, in window coordinates.
    fn in_widget(&mut self, id: WidgetId, area: Rect) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);

        point(
            origin.x + area.x + area.w as i32 / 2,
            origin.y + area.y + area.h as i32 / 2,
        )
    }

    /// The form's upper left-hand corner, in window coordinates.
    pub fn form_origin(&mut self) -> Result<Point, String> {
        let root = self.state.designer.form().ok_or("no form is open")?.root();

        Ok(self.engine.widgets().absolute_origin(root))
    }

    /// The middle of a widget of the form, found by its name.
    fn middle_of(&mut self, name: &str) -> Result<Point, String> {
        let id = self
            .state
            .resources
            .as_ref()
            .and_then(|file| file.id_of(name))
            .and_then(|object| self.state.designer.form()?.id(object))
            .ok_or_else(|| format!("no widget is named {name}"))?;

        Ok(self.middle(id))
    }

    /// The middle of a type in the palette's **Basic** section.
    pub fn tool(&mut self, name: &str) -> Result<Point, String> {
        let section = &self.state.widget_palette.sections[0];
        let tools = section.tools;
        let cache = self.engine.widgets();
        let rect = cache
            .get_as::<ToolPalette>(tools)
            .and_then(|palette| {
                let index = palette.items().position(|item| item.name == name)?;

                palette.item_rect(index)
            })
            .ok_or_else(|| format!("{name} is not in the palette"))?;

        Ok(self.in_widget(tools, rect))
    }

    /// The inspector's property grid.
    fn grid(&mut self) -> Result<&PropertyGrid, String> {
        let grid = self.state.ids.inspector.grid;

        self.engine
            .widgets()
            .get_as::<PropertyGrid>(grid)
            .ok_or_else(|| "no property grid".to_string())
    }

    /// Clicks a property's value in the inspector; `clicks` is 2 for the second click of a
    /// double-click.
    fn click_value(&mut self, property: &str, clicks: u8) -> Result<(), String> {
        let grid = self.state.ids.inspector.grid;
        let cell = self
            .grid()?
            .value_rect(property)
            .ok_or_else(|| format!("the inspector does not show {property}"))?;
        // Near the left edge, where a check box is.
        let at = self.in_widget(grid, Rect::new(cell.x, cell.y, 20, cell.h));

        self.click(at, clicks);
        Ok(())
    }

    /// The item of the open context menu with a label.
    fn menu_item(&mut self, label: &str) -> Result<WidgetId, String> {
        let cache = self.engine.widgets();
        let popup = *cache.open_popups().first().ok_or("no menu is open")?;

        cache
            .get_as::<Menu>(popup)
            .and_then(|menu| {
                menu.items().into_iter().find(|&id| {
                    cache
                        .get_as::<MenuItem>(id)
                        .is_some_and(|item| item.get_text() == label)
                })
            })
            .ok_or_else(|| format!("the menu has no {label}"))
    }
}

/// Opens the saved project's form as its `src/main.rs` does.
///
/// # Arguments
///
/// * `root` - The project's folder.
///
/// # Returns
///
/// The application's engine, and its form's root widget.
///
/// # Errors
///
/// A message if the resource file cannot be read or the form cannot be built.
pub fn application(root: &Path) -> Result<(Engine<()>, WidgetId), String> {
    let bytes = std::fs::read(root.join(format!("{PROJECT}.prsc"))).map_err(|e| e.to_string())?;
    let file = FormFile::from_bytes(&bytes).map_err(|e| e.to_string())?;
    let mut engine: Engine<()> = Engine::new(size(640, 480), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, FORM).map_err(|e| e.to_string())?;

    if let Some(widget) = engine.widgets().get_mut(form.root()) {
        widget.set_color(FORM_BACKGROUND);
    }

    Ok((engine, form.root()))
}
