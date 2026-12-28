// Record Navigator Page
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

//! The Record Navigator page: the roadmap mockup's bar over four sample customers.  The bar
//! moves through them and adds and deletes; "Edit Record" starts an edit, which enables Save and
//! Cancel and disables the buttons that would leave the record.  A line shows the record and
//! another the command run last.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::{Event, EventCtx, Propagation};
use pushrod::geometry::size;
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_extra_widgets::record_navigator::{
    RecordCommand, RecordCommanded, RecordNavigator, RecordSource,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("record_navigator.rs")));

/// The name of a record just added.
const NEW_RECORD: &str = "New customer";

/// Four sample customers, a record each, and whether an edit is pending.
#[derive(Debug)]
struct Customers {
    /// The records' names.
    names: Vec<String>,
    /// The record shown.
    at: usize,
    /// Whether an edit is pending.
    editing: bool,
    /// Whether the record being edited was just added, so Cancel removes it.
    adding: bool,
}

impl Customers {
    /// Creates the sample records, showing the first.
    ///
    /// # Returns
    ///
    /// The records.
    fn new() -> Self {
        Self {
            names: ["Jane Doe", "John Roe", "Mary Major", "Richard Miles"]
                .map(String::from)
                .to_vec(),
            at: 0,
            editing: false,
            adding: false,
        }
    }

    /// Returns the line that says which record is shown.
    ///
    /// # Returns
    ///
    /// Such as `Record 2 of 4: John Roe`, with `(editing)` while an edit is pending.
    fn summary(&self) -> String {
        match self.names.get(self.at) {
            Some(name) => format!(
                "Record {} of {}: {name}{}",
                self.at + 1,
                self.names.len(),
                if self.editing { " (editing)" } else { "" }
            ),
            None => "No records".to_string(),
        }
    }
}

impl RecordSource for Customers {
    /// Allows moving, adding, and deleting while no edit is pending, and saving and canceling
    /// while one is.
    fn allows(&self, command: RecordCommand) -> bool {
        let last = self.names.len().saturating_sub(1);

        match command {
            RecordCommand::First | RecordCommand::Previous => !self.editing && self.at > 0,
            RecordCommand::Next | RecordCommand::Last => !self.editing && self.at < last,
            RecordCommand::Add => !self.editing,
            RecordCommand::Delete => !self.editing && !self.names.is_empty(),
            RecordCommand::Save | RecordCommand::Cancel => self.editing,
        }
    }

    /// Moves, adds, deletes, saves, or cancels.
    fn run(&mut self, command: RecordCommand) {
        match command {
            RecordCommand::First => self.at = 0,
            RecordCommand::Previous => self.at = self.at.saturating_sub(1),
            RecordCommand::Next => self.at += 1,
            RecordCommand::Last => self.at = self.names.len() - 1,
            RecordCommand::Add => {
                self.names.push(NEW_RECORD.to_string());
                self.at = self.names.len() - 1;
                self.editing = true;
                self.adding = true;
            }
            RecordCommand::Delete => {
                self.names.remove(self.at);
                self.at = self.at.min(self.names.len().saturating_sub(1));
            }
            RecordCommand::Save => {
                self.editing = false;
                self.adding = false;
            }
            RecordCommand::Cancel => {
                if self.adding {
                    self.names.pop();
                    self.at = self.names.len().saturating_sub(1);
                }

                self.editing = false;
                self.adding = false;
            }
        }
    }
}

/// An invisible widget that holds the page's records, so the page can reach them.
#[derive(Debug)]
struct Demo {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The records, shared with the bar.
    records: Rc<RefCell<Customers>>,
}

impl Widget for Demo {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    fn handle_event(&mut self, _event: &Event, _ctx: &mut EventCtx) -> Propagation {
        Propagation::Continue
    }
}

/// The Record Navigator page.
#[derive(Debug)]
pub struct RecordNavigatorPage;

impl Page for RecordNavigatorPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Record Navigator"`.
    fn name(&self) -> &'static str {
        "Record Navigator"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.record_navigator"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.record_navigator"]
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
        "First, previous, next, last, add, delete, save, and cancel for a data source."
    }

    /// Builds the page: a record navigator over four customers, the record it shows, a button
    /// that starts an edit, and a line showing the command run last.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(480, 190));

        label(
            ui,
            root,
            10,
            10,
            460,
            "Rest on a button for its name; Left and Right move.",
        );

        let records = Rc::new(RefCell::new(Customers::new()));
        let bar = RecordNavigator::new(records.clone()).at(10, 36);
        let shown = records.borrow().summary();

        ui.widgets().add_child(root, Box::new(bar));
        label(ui, root, 10, 76, 460, &shown);
        ui.widgets().add_child(
            root,
            Box::new(Button::new("Edit Record").at(10, 106).size(120, 26)),
        );

        let mut status = Text::new("No command yet.").at(10, 146).size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));
        ui.widgets().add_child(
            root,
            Box::new(Demo {
                core: WidgetCore::new(pushrod::geometry::point(0, 0), size(0, 0)),
                records,
            }),
        );

        root
    }

    /// Starts an edit when "Edit Record" is clicked, and shows the record and the command run.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let find_bar = children
            .iter()
            .copied()
            .find(|&id| ui.get::<RecordNavigator>(id).is_some());
        let demo = children
            .iter()
            .copied()
            .find(|&id| ui.get::<Demo>(id).is_some());
        let (Some(bar), Some(demo)) = (find_bar, demo) else {
            return;
        };
        let Some(records) = ui.get::<Demo>(demo).map(|d| d.records.clone()) else {
            return;
        };
        // The record line and the status line are the page's last two texts.
        let texts: Vec<WidgetId> = children
            .iter()
            .rev()
            .copied()
            .filter(|&id| ui.get::<Text>(id).is_some())
            .collect();
        let command = match event {
            Event::Clicked { id, .. }
                if ui
                    .get::<Button>(*id)
                    .is_some_and(|b| b.get_text() == "Edit Record") =>
            {
                let mut records = records.borrow_mut();

                records.editing = !records.names.is_empty();
                None
            }
            Event::Custom(custom) => match custom.payload::<RecordCommanded>() {
                Some(commanded) => Some(commanded.command),
                None => return,
            },
            _ => return,
        };

        if let Some(bar) = ui.get_mut::<RecordNavigator>(bar) {
            bar.refresh();
        }

        let shown = records.borrow().summary();

        if let Some(line) = texts.get(1).and_then(|&id| ui.get_mut::<Text>(id)) {
            line.set_text(shown);
        }

        if let (Some(command), Some(status)) = (
            command,
            texts.first().and_then(|&id| ui.get_mut::<Text>(id)),
        ) {
            status.set_text(format!("{command:?}: {}", command.label()));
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
