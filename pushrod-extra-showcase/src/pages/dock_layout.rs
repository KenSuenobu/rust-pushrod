// Pushrod Extra Showcase: Dock Layout page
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

//! The Dock Layout page: the mockup's Project and Outline on the left, main.rs in the center,
//! and Output below it.  "Save Layout" keeps where the panes are, as the engine does when an
//! application closes; "Restore Layout" puts them back, as at the next launch; and "Reset"
//! docks every pane where it started.

use std::cell::RefCell;
use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::state::{Persist, WidgetState};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::dock_layout::{
    DockArea, DockLayout, DockPreview, Pane, PaneActivated, PaneClosed, PaneFloated, PaneHidden,
    PaneMoved, PaneRestored,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The panes of the mockup: name, title, the area each starts in, and a line for its content.
const PANES: [(&str, &str, DockArea, &str); 4] = [
    ("project", "Project", DockArea::Left, "src, tests, docs"),
    ("outline", "Outline", DockArea::Left, "fn main, fn run"),
    (
        "editor",
        "main.rs",
        DockArea::Center,
        "fn main() { run(); }",
    ),
    ("output", "Output", DockArea::Bottom, "Finished in 0.4 s"),
];

/// The label of the button that keeps where the panes are.
const SAVE_LABEL: &str = "Save Layout";

/// The label of the button that puts the panes back where they were saved.
const RESTORE_LABEL: &str = "Restore Layout";

/// The label of the button that docks every pane where it started.
const RESET_LABEL: &str = "Reset";

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("dock_layout.rs")));

/// The Dock Layout page.
#[derive(Debug, Default)]
pub struct DockLayoutPage {
    /// The layout kept by "Save Layout".
    saved: RefCell<Option<WidgetState>>,
    /// The layout the page starts with: what "Reset" puts back.
    initial: RefCell<Option<WidgetState>>,
}

impl Page for DockLayoutPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Dock Layout"`.
    fn name(&self) -> &'static str {
        "Dock Layout"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.dock_layout"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.dock_layout"]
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
        "Tabbed panes around a central area that can be moved to any side, grouped, or floated."
    }

    /// Builds the page: the mockup's dock layout with a line of text in each pane, the "Save
    /// Layout", "Restore Layout", and "Reset" buttons, and a line reporting the last pane event.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 400));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Drag a tab onto a guide, or out of the layout. Right-click a tab for more.",
        );

        let mut dock = DockLayout::new().at(10, 36).size(460, 260);

        for (name, title, area, _) in PANES {
            dock = dock.pane(Pane::new(name, title).area(area).closable(name == "editor"));
        }

        // Named, so an application that remembers its state remembers this layout too.
        dock.set_name(Some("showcase_dock_layout"));

        let mut initial = WidgetState::new();

        dock.save_state(&mut initial);
        *self.initial.borrow_mut() = Some(initial);

        let dock = ui.widgets().add_child(root, Box::new(dock));

        for (pane, (.., line)) in PANES.into_iter().enumerate() {
            let content = ui.get::<DockLayout>(dock).and_then(|d| d.content(pane));

            if let Some(content) = content {
                let text = Text::new(line).at(6, 6).size(170, 18);

                ui.widgets().add_child(content, Box::new(text));
            }
        }

        for (x, width, text) in [
            (10, 100, SAVE_LABEL),
            (120, 120, RESTORE_LABEL),
            (250, 70, RESET_LABEL),
        ] {
            let button = Button::new(text).at(x, 308).size(width, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("No pane event yet.").at(10, 348).size(500, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the layout's events in the status line, and answers the buttons: "Save Layout"
    /// keeps the layout's state, "Restore Layout" applies it, and "Reset" docks every pane
    /// where it started.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(&dock) = children
            .iter()
            .find(|&&id| ui.get::<DockLayout>(id).is_some())
        else {
            return;
        };

        if let Event::Clicked { id, .. } = *event
            && children.contains(&id)
            && let Some(text) = ui.get::<Button>(id).map(Button::get_text)
        {
            let message = self.button(ui, dock, &text);

            set_status(ui, &children, message);
            return;
        }

        let title = |ui: &mut ShowcaseUi<'_>, pane: usize| {
            ui.get::<DockLayout>(dock)
                .and_then(|d| d.pane_title(pane))
                .unwrap_or_default()
                .to_string()
        };
        let message = if let Some(moved) = event.payload::<PaneMoved>() {
            format!("PaneMoved: {} to {:?}", title(ui, moved.pane), moved.to)
        } else if let Some(floated) = event.payload::<PaneFloated>() {
            format!("PaneFloated: {}", title(ui, floated.pane))
        } else if let Some(closed) = event.payload::<PaneClosed>() {
            format!(
                "PaneClosed: {}. Reset opens it again.",
                title(ui, closed.pane)
            )
        } else if let Some(preview) = event.payload::<DockPreview>() {
            format!("DockPreview: {:?}", preview.target)
        } else if let Some(activated) = event.payload::<PaneActivated>() {
            format!("PaneActivated: {}", title(ui, activated.pane))
        } else if let Some(hidden) = event.payload::<PaneHidden>() {
            format!(
                "PaneHidden: {}. The menu shows it again.",
                title(ui, hidden.pane)
            )
        } else if let Some(restored) = event.payload::<PaneRestored>() {
            format!("PaneRestored: {}", title(ui, restored.pane))
        } else {
            return;
        };

        set_status(ui, &children, message);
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

impl DockLayoutPage {
    /// Does what one of the page's buttons stands for.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `dock` - The dock layout.
    /// * `text` - The button's label.
    ///
    /// # Returns
    ///
    /// The line to report.
    fn button(&self, ui: &mut ShowcaseUi<'_>, dock: WidgetId, text: &str) -> String {
        let Some(dock) = ui.get_mut::<DockLayout>(dock) else {
            return String::new();
        };

        if text == SAVE_LABEL {
            let mut state = WidgetState::new();

            dock.save_state(&mut state);
            *self.saved.borrow_mut() = Some(state);
            "Saved the layout.".to_string()
        } else if text == RESTORE_LABEL {
            match self.saved.borrow().as_ref() {
                Some(state) => {
                    dock.restore_state(state);
                    "Restored the saved layout.".to_string()
                }
                None => "Nothing saved yet: press Save Layout first.".to_string(),
            }
        } else {
            if let Some(state) = self.initial.borrow().as_ref() {
                dock.restore_state(state);
            }

            "Every pane is docked where it started.".to_string()
        }
    }
}

/// Writes the status line, the page's last text.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `children` - The page root's children.
/// * `message` - The line.
fn set_status(ui: &mut ShowcaseUi<'_>, children: &[WidgetId], message: String) {
    let status = children
        .iter()
        .rev()
        .copied()
        .find(|&id| ui.get::<Text>(id).is_some());

    if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
        status.set_text(message);
    }
}
