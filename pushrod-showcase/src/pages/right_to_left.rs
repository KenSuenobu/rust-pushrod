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

//! The Right-to-left Layout page: the same form twice, left to right and right to left.  Rows,
//! labels, the scroll bar, the menus, and the button order are mirrored; a check box turns the
//! whole window around.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::{
    Align, Alignment, Column, FormLayout, LayoutDirection, LayoutParams, Margin, Row, Spacer,
};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::frame::Frame;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::scroll_bar::ScrollBar;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The size of each form, in pixels.
const FORM_W: u32 = 290;
const FORM_H: u32 = 220;

/// Where the forms start, below their headings.
const FORM_Y: i32 = 34;

/// The second form's left edge.
const RTL_X: i32 = 20 + FORM_W as i32;

/// The forms' fill and frame, and the gray of the headings.
const FORM_FILL: Color = Color::RGB(236, 236, 236);
const FORM_FRAME: Color = Color::RGB(190, 190, 190);
const MUTED: Color = Color::RGB(100, 100, 100);

/// The color of the note under the right-to-left form.
const NOTE_COLOR: Color = Color::RGB(40, 90, 160);

/// Right-to-left layout: a form shown in both directions.
pub struct RightToLeftPage;

impl Page for RightToLeftPage {
    fn name(&self) -> &'static str {
        "Right-to-left Layout"
    }

    fn group(&self) -> Group {
        Group::Layouts
    }

    fn description(&self) -> &'static str {
        "One form left to right and right to left: rows, labels, the scroll bar, menus, and \
         dialog buttons mirror."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(2 * FORM_W + 30, 330));

        heading(ui, root, 10, "Left to right");
        heading(ui, root, RTL_X, "Right to left: the same form, mirrored");

        form(ui, root, 10, None);

        let rtl = form(ui, root, RTL_X, Some("(text runs right to left)"));

        // One call turns the form and everything in it around.
        let _ = ui
            .widgets()
            .set_widget_direction(rtl, Some(LayoutDirection::Rtl));

        ui.widgets().add_child(
            root,
            Box::new(
                Text::new("LayoutDirection(rtl)")
                    .font_color(NOTE_COLOR)
                    .at(RTL_X + 20, FORM_Y + FORM_H as i32 + 6)
                    .size(FORM_W - 20, 18),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                CheckBox::new("Turn the whole window right to left")
                    .at(10, FORM_Y + FORM_H as i32 + 40)
                    .size(300, 20),
            ),
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Toggled { id, checked } = event else {
            return;
        };

        if !ui.widgets().children_of(root).contains(id) {
            return;
        }

        ui.set_layout_direction(if *checked {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::FromLocale
        });
    }

    fn leave(&self, ui: &mut ShowcaseUi<'_>, _root: WidgetId) {
        // The other pages follow the locale again.
        ui.set_layout_direction(LayoutDirection::FromLocale);
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("right_to_left.rs")
    }
}

/// Adds a gray heading above a form.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - The heading's left edge.
/// * `text` - The heading.
fn heading(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32, text: &str) {
    let id = label(ui, root, x, 10, FORM_W, text);

    if let Some(heading) = ui.get_mut::<Text>(id) {
        heading.set_font_color(MUTED);
    }
}

/// Builds one form: a menu bar across the top, a "Name:" row, OK and Cancel at the bottom, and
/// a scroll bar beside them.  Every part is placed by a layout, so the form mirrors when it is
/// right to left.
///
/// ```text
///   Frame (column)
///   ├── MenuBar                       File  Edit
///   └── Panel (row)
///       ├── Panel (column)
///       │   ├── Panel (form)          Name: [field]
///       │   ├── Spacer
///       │   └── Panel (row)           [spacer] [OK] [Cancel]
///       └── ScrollBar
/// ```
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - The form's left edge.
/// * `placeholder` - The field's placeholder; `None` fills it with a fictional name instead.
///
/// # Returns
///
/// The form's outer frame.
fn form(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32, placeholder: Option<&str>) -> WidgetId {
    let mut frame = Frame::new()
        .at(x, FORM_Y)
        .size(FORM_W, FORM_H)
        .border_color(FORM_FRAME);

    frame.set_color(FORM_FILL);

    let frame = ui.widgets().add_child(root, Box::new(frame));
    let bar = ui.widgets().add_child(
        frame,
        Box::new(
            MenuBar::new()
                .size(FORM_W - 2, 24)
                .menu(
                    Menu::new("_File")
                        .item(MenuItem::new("_New"))
                        .item(
                            MenuItem::new("_Recent").submenu(
                                Menu::new("Recent")
                                    .item(MenuItem::new("Report.txt"))
                                    .item(MenuItem::new("Notes.txt")),
                            ),
                        )
                        .separator()
                        .item(MenuItem::new("_Quit")),
                )
                .menu(
                    Menu::new("_Edit")
                        .item(MenuItem::new("_Undo"))
                        .item(MenuItem::new("_Redo")),
                ),
        ),
    );
    let body = add_panel(ui, frame, 1, Align::Fill);
    let content = add_panel(ui, body, 1, Align::Fill);
    let fields = add_panel(ui, content, 0, Align::Fill);
    let caption = ui
        .widgets()
        .add_child(fields, Box::new(Text::new("Name:").size(50, 18)));
    let field = match placeholder {
        Some(text) => TextField::new().placeholder(text),
        None => TextField::new().with_text("Jane Doe"),
    };
    let field = ui
        .widgets()
        .add_child(fields, Box::new(field.size(160, 26)));

    ui.widgets().add_child(content, Box::new(Spacer::stretch()));

    let buttons = add_panel(ui, content, 0, Align::Fill);

    ui.widgets().add_child(buttons, Box::new(Spacer::stretch()));
    ui.widgets().add_child(
        buttons,
        Box::new(Button::new("OK").default_action().size(80, 28)),
    );
    ui.widgets()
        .add_child(buttons, Box::new(Button::new("Cancel").size(80, 28)));

    let scroll = ui
        .widgets()
        .add_child(body, Box::new(ScrollBar::vertical().size(16, 150)));

    set_params(ui, bar, 0, Align::Fill, Align::Start);
    set_params(ui, scroll, 0, Align::Start, Align::Fill);

    let mut rows = FormLayout::new().column_spacing(12);

    rows.add_row(caption, field);

    set_layout(ui, frame, Box::new(Column::new().margins(Margin::all(1))));
    set_layout(
        ui,
        body,
        Box::new(Row::new().spacing(12).margins(Margin::all(14))),
    );
    set_layout(ui, content, Box::new(Column::new().spacing(8)));
    set_layout(ui, fields, Box::new(rows));
    set_layout(ui, buttons, Box::new(Row::new().spacing(8)));

    frame
}

/// Adds a transparent panel that a layout will size.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `parent` - The panel's parent.
/// * `stretch` - Its share of the parent's extra space.
/// * `align` - How it fills its slot, both ways.
///
/// # Returns
///
/// The panel's ID.
fn add_panel(ui: &mut ShowcaseUi<'_>, parent: WidgetId, stretch: u32, align: Align) -> WidgetId {
    let mut panel = Panel::new().size(10, 10);

    panel.set_color(Color::RGBA(0, 0, 0, 0));

    let id = ui.widgets().add_child(parent, Box::new(panel));

    set_params(ui, id, stretch, align, align);
    id
}

/// Sets what a widget asks of its container's layout.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `id` - The widget.
/// * `stretch` - Its share of extra space.
/// * `horizontal` - How it sits across.
/// * `vertical` - How it sits down.
fn set_params(
    ui: &mut ShowcaseUi<'_>,
    id: WidgetId,
    stretch: u32,
    horizontal: Align,
    vertical: Align,
) {
    if let Some(widget) = ui.widgets().get_mut(id) {
        widget.set_layout_params(LayoutParams {
            stretch,
            alignment: Alignment::new(horizontal, vertical),
            ..LayoutParams::default()
        });
    }
}

/// Gives a container its layout.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `id` - The container.
/// * `layout` - The layout.
fn set_layout(ui: &mut ShowcaseUi<'_>, id: WidgetId, layout: Box<dyn pushrod::layout::Layout>) {
    if let Some(widget) = ui.widgets().get_mut(id) {
        widget.set_layout(layout);
    }
}
