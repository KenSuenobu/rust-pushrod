// Command Palette Page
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

//! The Command Palette page: how to open the showcase's command palette, a work area, and a
//! line reporting the last command run.  The palette itself belongs to the window (see
//! [`crate::build`]), so Ctrl+Shift+P opens it on every page, as in an application.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::command_palette::{CommandRun, PaletteClosed, PaletteCommand};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("command_palette.rs")));

/// The Command Palette page.
#[derive(Debug)]
pub struct CommandPalettePage;

impl Page for CommandPalettePage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Command Palette"`.
    fn name(&self) -> &'static str {
        "Command Palette"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.command_palette"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.command_palette"]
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
        "A pop-up search box listing every command: type a few letters, press Return, and it runs."
    }

    /// Builds the page: what to press, a work area, and a line reporting the last command.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 300));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Press Ctrl+Shift+P, type a few letters, then Up/Down and Return.",
        );
        label(
            ui,
            root,
            10,
            30,
            540,
            "Escape closes it.  Type @ first to list forms instead of commands.",
        );

        let mut work = Panel::new().at(10, 56).size(540, 200);

        work.set_color(Color::WHITE);
        let work = ui.widgets().add_child(root, Box::new(work));
        let mut caption = Text::new("Work area").at(8, 8).size(100, 18);

        caption.set_color(Color::WHITE);
        caption.set_font_color(Color::GRAY);
        ui.widgets().add_child(work, Box::new(caption));

        let mut status = Text::new("No command run yet.").at(10, 266).size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports each command run, and each close without one, on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Custom(custom) = event else {
            return;
        };
        let message = if let Some(run) = custom.payload::<CommandRun>() {
            match run.action {
                PaletteCommand::Action(action) => format!(
                    "Ran \"{}\".",
                    ui.action(action).map_or("?", |a| a.label.as_str())
                ),
                PaletteCommand::Item { prefix, index } => {
                    format!("Opened item {index} of the {prefix} source.")
                }
            }
        } else if custom.payload::<PaletteClosed>().is_some() {
            "Closed without running a command.".to_string()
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
