// Wizard Page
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

//! The Wizard page: the mockup's "Import Contacts" assistant.  Next stays disabled until a file
//! is chosen; a `.vcf` file skips "Map fields", since vCards already name their fields; the last
//! page sums up the import.  A line at the bottom reports how the wizard closed.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::LayoutParams;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::wizard::{Wizard, WizardOutcome, WizardPage as Step};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::{FLOATING, ShowcaseState, ShowcaseUi};
use pushrod_widgets::button::Button;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("wizard.rs")));

/// The label of the button that opens the wizard.
const OPEN: &str = "Import contacts...";

/// The label of the button that chooses a file on the first page.
const BROWSE: &str = "...";

/// The file the browse button chooses, and the field's placeholder.
const SAMPLE_FILE: &str = "contacts.csv";

/// How many pages [`steps`] makes.
const PAGES: usize = 4;

/// The background of the wizard, behind each page.
const PAGE_COLOR: Color = Color::RGB(236, 236, 236);

/// Returns an empty page panel in the wizard's color.
fn panel() -> Panel {
    let mut panel = Panel::new();

    panel.set_color(PAGE_COLOR);
    panel
}

/// Adds a text to a page panel.
fn text(panel: &mut Vec<Box<dyn Widget>>, x: i32, y: i32, width: u32, line: &str) {
    let mut text = Text::new(line).at(x, y).size(width, 20);

    text.set_color(PAGE_COLOR);
    panel.push(Box::new(text));
}

/// Returns the file name typed on the first page.
fn chosen_file(ui: &mut ShowcaseUi<'_>, file_page: WidgetId) -> Option<String> {
    let cache = ui.widgets();

    cache
        .children_of(file_page)
        .iter()
        .find_map(|&id| cache.get_as::<TextField>(id))
        .map(TextField::text)
}

/// Builds the wizard's four pages.  The application adds each page's controls after the wizard
/// is open, through [`Wizard::page`]; see [`fill`].
fn steps() -> Vec<Step> {
    let file = Step::new("Choose file", "Choose a file", Box::new(panel()))
        // Next stays disabled until a file is chosen.
        .is_complete(|cache, page| {
            cache.children_of(page).iter().any(|&id| {
                cache
                    .get_as::<TextField>(id)
                    .is_some_and(|field| !field.text().trim().is_empty())
            })
        })
        // A vCard already names its fields: skip "Map fields".
        .next_page(|cache, page| {
            let vcard = cache.children_of(page).iter().any(|&id| {
                cache
                    .get_as::<TextField>(id)
                    .is_some_and(|field| field.text().to_lowercase().ends_with(".vcf"))
            });

            vcard.then_some(2)
        });

    vec![
        file,
        Step::new("Map fields", "Map fields", Box::new(panel())),
        Step::new("Review", "Review", Box::new(panel())),
        Step::new("Finish", "Ready to import", Box::new(panel())),
    ]
}

/// Adds the controls of each page, once the wizard has added the pages to the window.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `wizard` - The open wizard.
fn fill(ui: &mut ShowcaseUi<'_>, wizard: WidgetId) {
    let Some(pages) = ui
        .widgets()
        .get_as::<Wizard>(wizard)
        .map(|wizard| (0..PAGES).map(|i| wizard.page(i)).collect::<Vec<_>>())
    else {
        return;
    };
    let mut children: Vec<Vec<Box<dyn Widget>>> = (0..PAGES).map(|_| Vec::new()).collect();

    children[0].push(Box::new(
        TextField::new()
            .placeholder(SAMPLE_FILE)
            .at(0, 2)
            .size(220, 24),
    ));
    children[0].push(Box::new(Button::new(BROWSE).at(226, 2).size(30, 24)));

    for (row, (name, choices)) in [
        ("Name", ["Full name", "First name", "Last name"]),
        ("E-mail", ["Email", "Work email", "Home email"]),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 30 * row as i32;

        text(&mut children[1], 0, y + 3, 80, name);
        children[1].push(Box::new(ChoiceButton::new(choices).at(90, y).size(150, 26)));
    }

    text(
        &mut children[2],
        0,
        0,
        300,
        "The first row holds the column names.",
    );
    text(&mut children[3], 0, 0, 300, "Choose a file first.");

    for (page, widgets) in pages.into_iter().zip(children) {
        if let Some(page) = page {
            for widget in widgets {
                ui.widgets().add_child(page, widget);
            }
        }
    }
}

/// Writes the summary on the last page from the file chosen on the first.
fn sum_up(ui: &mut ShowcaseUi<'_>, wizard: WidgetId) {
    let Some((file_page, summary_page)) = ui
        .widgets()
        .get_as::<Wizard>(wizard)
        .and_then(|wizard| wizard.page(0).zip(wizard.page(3)))
    else {
        return;
    };
    let file = chosen_file(ui, file_page).unwrap_or_default();
    let summary = ui.widgets().children_of(summary_page).first().copied();

    if let Some(summary) = summary.and_then(|id| ui.get_mut::<Text>(id)) {
        summary.set_text(format!("12 contacts from {file}"));
    }
}

/// Opens the wizard, and reports how it closed on the page's status line.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `status` - The status line.
fn import(ui: &mut ShowcaseUi<'_>, status: WidgetId) {
    let wizard = Wizard::new(steps()).title("Import Contacts").open(
        ui,
        move |_: &mut ShowcaseState, ui, outcome| {
            let line = match outcome {
                WizardOutcome::Finished => "Imported the contacts.",
                WizardOutcome::Cancelled => "Cancelled the import.",
            };

            if let Some(status) = ui.get_mut::<Text>(status) {
                status.set_text(line.to_string());
            }
        },
    );

    // The wizard places itself; the window's row must leave it alone.
    if let Some(widget) = ui.widgets().get_mut(wizard) {
        widget.set_layout_params(LayoutParams {
            stretch: FLOATING,
            ..LayoutParams::default()
        });
    }

    // The wizard added its pages to the window as it was added: fill them.
    fill(ui, wizard);
}

/// The Wizard page.
#[derive(Debug)]
pub struct WizardPage;

impl Page for WizardPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Wizard"`.
    fn name(&self) -> &'static str {
        "Wizard"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.wizard"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.wizard"]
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
        "A step-by-step assistant with Back, Next, Finish, and a step list."
    }

    /// Builds the page: a button that opens the wizard and a line reporting how it closed.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 100));

        label(
            ui,
            root,
            10,
            10,
            440,
            "Open the wizard (a .vcf file skips Map fields):",
        );
        ui.widgets()
            .add_child(root, Box::new(Button::new(OPEN).at(10, 34).size(150, 26)));

        let mut status = Text::new("Not imported yet.").at(10, 74).size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Opens the wizard from the page's button, chooses the sample file from the browse
    /// button, and keeps the summary in line with the file.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let wizard = ui
            .widgets()
            .top_modal()
            .filter(|&id| ui.widgets().get_as::<Wizard>(id).is_some());

        match event {
            Event::Clicked { id, .. } => {
                let caption = ui.get::<Button>(*id).map(Button::get_text);
                let children = ui.widgets().children_of(root).to_vec();

                if caption.as_deref() == Some(OPEN) && children.contains(id) {
                    // The status line is the first text after the button; the shell may add
                    // children of its own after the page's.
                    let status = children
                        .iter()
                        .skip_while(|&child| child != id)
                        .copied()
                        .find(|&child| ui.get::<Text>(child).is_some());

                    if let Some(status) = status {
                        import(ui, status);
                    }
                } else if caption.as_deref() == Some(BROWSE)
                    && let Some(wizard) = wizard
                {
                    let page = ui.widgets().get(*id).map(|button| button.get_parent());
                    let field = page.and_then(|page| {
                        let cache = ui.widgets();

                        cache
                            .children_of(page)
                            .iter()
                            .copied()
                            .find(|&child| cache.get_as::<TextField>(child).is_some())
                    });

                    if let Some(field) = field.and_then(|id| ui.get_mut::<TextField>(id)) {
                        field.set_text(SAMPLE_FILE);
                    }

                    sum_up(ui, wizard);
                }
            }
            Event::TextChanged { .. } => {
                if let Some(wizard) = wizard {
                    sum_up(ui, wizard);
                }
            }
            _ => {}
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
