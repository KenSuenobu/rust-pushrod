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

//! The pictures of the documentation's "Designing forms" page that show work under way: a widget
//! being dragged onto the sample `ContactDialog`, and the same dialog built with layouts.

use chassis::app::{self, Command, OpenForm};
use chassis::designer::layouts::{FORM_TYPE, ROW_TYPE, SPACER_TYPE};
use chassis::project_drawer;
use pushrod::backend::Backend;
use pushrod::form::{FormFile, ObjectRecord};
use pushrod::geometry::{Point, point};
use pushrod::input::MouseButton;
use pushrod::registry::PropertyValue;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::property_grid::PropertyGrid;

use crate::sample::{SAMPLE_DIALOG, sample_resources};
use crate::tutorial::Tutorial;

/// The form the pictures show.
const FORM: &str = "ContactDialog";

/// The size of the form built with layouts, in pixels.
const LAYOUT_SIZE: (u32, u32) = (424, 288);

/// The texts of the form built with layouts, by widget.  The fields hold fictional data.
const LAYOUT_TEXTS: [(&str, &str); 8] = [
    ("Label1", "Contact details"),
    ("Label2", "Name:"),
    ("TextField1", "Jane Doe"),
    ("Label3", "E-mail:"),
    ("TextField2", "jane.doe@example.com"),
    ("CheckBox1", "Send me product updates"),
    ("Button1", "Cancel"),
    ("Button2", "OK"),
];

/// Opens the form [`FORM`] of a resource file, which has a number of widgets, in the window.
fn open<B: Backend>(window: &mut Tutorial<B>, file: FormFile, widgets: usize) {
    project_drawer::show(
        window.engine.widgets(),
        &window.state.ids.project_drawer,
        Some("contacts.prsc"),
        Some(&file),
    );
    window.state.resources = Some(file);
    app::set_resource_file(&mut window.state, &mut window.engine, Some("contacts.prsc"));

    let form = OpenForm {
        name: FORM.to_string(),
        widgets,
    };

    app::set_open_form(&mut window.state, &mut window.engine, Some(form));
    window.settle();
}

/// Shows a Text Field being dragged from the palette onto the sample dialog, lined up with the
/// fields above it.
///
/// # Arguments
///
/// * `window` - The Chassis window.
///
/// # Returns
///
/// `Ok` once the outline shows.
///
/// # Errors
///
/// A message if the window does not show what the picture needs.
pub fn dragging<B: Backend>(window: &mut Tutorial<B>) -> Result<(), String> {
    open(window, sample_resources(), SAMPLE_DIALOG.len());

    let from = window.tool("Text Field")?;
    let form = window.form_origin()?;

    // The field is 200 pixels wide, so its left edge is 2 pixels from the others' at 96.
    window.drag(from, point(form.x + 198, form.y + 260));
    Ok(())
}

/// Shows the dialog built with a column, a Form layout, and a row whose spring is selected.
///
/// # Arguments
///
/// * `window` - The Chassis window.
///
/// # Returns
///
/// `Ok` once built.
///
/// # Errors
///
/// A message if a widget could not be placed.
pub fn layout<B: Backend>(window: &mut Tutorial<B>) -> Result<(), String> {
    let mut file = FormFile::new();
    let mut root = ObjectRecord::new("pushrod.panel");

    (root.width, root.height) = LAYOUT_SIZE;

    let root = file.add_object(None, root);

    file.add_form(FORM, root);
    open(window, file, 0);
    window.run(Command::LayoutColumn)?;

    let root = window.state.designer.form().ok_or("no form")?.root();

    place(window, "pushrod.text", root, 10);
    place(window, FORM_TYPE, root, 60);

    let fields = widget(window, "Form1")?;

    for type_name in [
        "pushrod.text_field",
        "pushrod.text_field",
        "pushrod.check_box",
    ] {
        place(window, type_name, fields, 95);
    }

    place(window, ROW_TYPE, root, 95);

    let row = widget(window, "Row1")?;

    for type_name in [SPACER_TYPE, "pushrod.button", "pushrod.button"] {
        let right = at(window, row, 98, 50);

        place_at(window, type_name, right);
    }

    for (name, text) in LAYOUT_TEXTS {
        let id = widget(window, name)?;

        window.engine.widgets().set_design_selection(&[id]);
        window.settle();

        let grid = window.state.ids.inspector.grid;

        if let Some(grid) = window.engine.widgets().get_as_mut::<PropertyGrid>(grid) {
            grid.set_value("text", PropertyValue::Text(text.to_string()));
        }

        window.settle();
    }

    let spacer = widget(window, "Spacer1")?;

    window.engine.widgets().set_design_selection(&[spacer]);
    window.settle();
    Ok(())
}

/// Shows a Text Field being dragged into the Form layout of [`layout`]'s dialog, with the
/// insertion bar between its first two rows.
///
/// # Arguments
///
/// * `window` - The Chassis window.
///
/// # Returns
///
/// `Ok` once the bar shows.
///
/// # Errors
///
/// A message if the window does not show what the picture needs.
pub fn inserting<B: Backend>(window: &mut Tutorial<B>) -> Result<(), String> {
    layout(window)?;

    let from = window.tool("Text Field")?;
    let second = widget(window, "TextField2")?;
    let top = at(window, second, 50, 0);

    window.drag(from, top);
    Ok(())
}

/// A widget of the open form, by its name.
fn widget<B: Backend>(window: &Tutorial<B>, name: &str) -> Result<WidgetId, String> {
    window
        .state
        .resources
        .as_ref()
        .and_then(|file| file.id_of(name))
        .and_then(|object| window.state.designer.form()?.id(object))
        .ok_or_else(|| format!("no widget is named {name}"))
}

/// A point in a widget, in percent of its width and height.
fn at<B: Backend>(window: &mut Tutorial<B>, id: WidgetId, across: i32, down: i32) -> Point {
    let cache = window.engine.widgets();
    let origin = cache.absolute_origin(id);
    let extent = cache.get(id).map(|w| w.get_size()).unwrap_or_default();

    point(
        origin.x + extent.w as i32 * across / 100,
        origin.y + extent.h as i32 * down / 100,
    )
}

/// Places a type in the middle of a container, a percentage of the way down.
fn place<B: Backend>(window: &mut Tutorial<B>, type_name: &str, container: WidgetId, down: i32) {
    let position = at(window, container, 50, down);

    place_at(window, type_name, position);
}

/// Places a type at a point, as a click on its palette entry and then on the form does.
fn place_at<B: Backend>(window: &mut Tutorial<B>, type_name: &str, position: Point) {
    window.state.placement.armed = Some(type_name.to_string());
    window.press(position, MouseButton::Left, 1);
    window.release(position, MouseButton::Left, 1);
}
