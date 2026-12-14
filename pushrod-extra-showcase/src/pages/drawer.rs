// Drawer Page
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

//! The Drawer page: a project drawer on the left, as in the roadmap mockup, an inspector drawer
//! on the right, and an output drawer along the bottom.  Ctrl+D (the showcase's "Toggle drawers"
//! action) toggles all three.  They slide open and closed; the "Reduce motion" check box makes
//! them open and close at once.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::drawer::{
    Drawer, DrawerCollapsed, DrawerExpanded, DrawerResized, DrawerSide,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("drawer.rs")));

/// The Drawer page.
#[derive(Debug)]
pub struct DrawerPage;

impl Page for DrawerPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Drawer"`.
    fn name(&self) -> &'static str {
        "Drawer"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.drawer"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.drawer"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "A side panel with a title bar that collapses to a thin strip and remembers its width."
    }

    /// Builds the page: a left "Project" drawer holding a list, as in the mockup, a right
    /// "Inspector" drawer, a bottom "Output" drawer, and a line reporting the last drawer event.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 360));

        label(
            ui,
            root,
            10,
            10,
            400,
            "Click a drawer's arrow or strip, drag its divider, or press Ctrl+D.",
        );

        // Reduced motion makes every animation finish at once.
        let reduce = CheckBox::new("Reduce motion")
            .at(420, 8)
            .size(130, 20)
            .checked(ui.reduced_motion());

        ui.widgets().add_child(root, Box::new(reduce));

        // As in the mockup: the project drawer, with a list, beside the work area.
        let project = add_drawer(
            ui,
            root,
            DrawerSide::Left,
            "Project",
            (10, 34, 330, 180),
            150,
        );

        if let Some(content) = content_of(ui, project) {
            // A black panel one pixel larger frames the list, as in the mockup.
            let mut frame = Panel::new().at(6, 6).size(134, 62);

            frame.set_color(Color::BLACK);
            let frame = ui.widgets().add_child(content, Box::new(frame));
            let list = ListView::new(VecModel::new(["Forms", "Strings", "Images"]))
                .at(1, 1)
                .size(132, 60);

            ui.widgets().add_child(frame, Box::new(list));
        }

        add_drawer(
            ui,
            root,
            DrawerSide::Right,
            "Inspector",
            (350, 34, 200, 180),
            90,
        );
        add_drawer(
            ui,
            root,
            DrawerSide::Bottom,
            "Output",
            (10, 222, 540, 106),
            60,
        );

        let mut status = Text::new("No drawer event yet.").at(10, 336).size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Turns reduced motion on or off from the check box, and reports each drawer event on the
    /// status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        // The "Reduce motion" check box is the page's only direct check box.
        if let Event::Toggled { id, checked } = *event
            && ui.widgets().children_of(root).contains(&id)
            && ui.get::<CheckBox>(id).is_some()
        {
            ui.set_reduced_motion(checked);
            return;
        }

        let Event::Custom(custom) = event else {
            return;
        };
        let message = if let Some(collapsed) = custom.payload::<DrawerCollapsed>() {
            format!("Drawer {} collapsed.", collapsed.id)
        } else if let Some(expanded) = custom.payload::<DrawerExpanded>() {
            format!("Drawer {} expanded.", expanded.id)
        } else if let Some(resized) = custom.payload::<DrawerResized>() {
            format!("Drawer {} resized to {} pixels.", resized.id, resized.width)
        } else {
            return;
        };

        // The status line is the page's last text.
        let children = ui.widgets().children_of(root).to_vec();
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message);
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}

/// Adds a drawer with a "Work area" caption in its work area.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `side` - The side its pane is on.
/// * `title` - Its title.
/// * `bounds` - Its left edge, top edge, width, and height, relative to the page.
/// * `width` - Its pane's starting width (height for the bottom side).
///
/// # Returns
///
/// The drawer's ID.
fn add_drawer(
    ui: &mut ShowcaseUi<'_>,
    root: WidgetId,
    side: DrawerSide,
    title: &str,
    bounds: (i32, i32, u32, u32),
    width: u32,
) -> WidgetId {
    let (x, y, w, h) = bounds;
    let mut content = Panel::new();

    content.set_color(Color::WHITE);

    let drawer = ui.widgets().add_child(
        root,
        Box::new(
            Drawer::new(side, title, Box::new(content))
                .at(x, y)
                .size(w, h)
                .width(width)
                .min_width(40),
        ),
    );

    let work = ui
        .widgets()
        .get_as::<Drawer>(drawer)
        .and_then(Drawer::work_area);

    if let Some(work) = work {
        let mut caption = Text::new("Work area").at(8, 8).size(100, 18);

        caption.set_color(Color::WHITE);
        caption.set_font_color(Color::GRAY);
        ui.widgets().add_child(work, Box::new(caption));
    }

    drawer
}

/// Returns a drawer's content part.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `drawer` - The drawer.
///
/// # Returns
///
/// The content's ID, or `None` if `drawer` is not a drawer.
fn content_of(ui: &mut ShowcaseUi<'_>, drawer: WidgetId) -> Option<WidgetId> {
    ui.widgets()
        .get_as::<Drawer>(drawer)
        .and_then(Drawer::content)
}
