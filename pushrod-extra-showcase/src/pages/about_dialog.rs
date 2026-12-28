// About Dialog Page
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

//! The About Dialog page: the mockup's About box.  "About Sample App..." opens it with a website
//! link and Credits and License pages.  A line at the bottom reports that it was closed.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::LayoutParams;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::about_dialog::AboutDialog;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::{FLOATING, ShowcaseState, ShowcaseUi};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("about_dialog.rs")));

/// The button's label.
const BUTTON: &str = "About Sample App...";

/// The mockup's About box, with fictional sample data.
fn sample() -> AboutDialog {
    AboutDialog::new("Sample App")
        .version("1.2.0")
        .copyright("\u{a9} 2026 Example Corp.")
        .website("https://www.example.com")
        .credits("Jane Doe: design\nJohn Doe: code\nAlex Example: testing")
        .license("Sample App is released under the Example License, version 1.0.")
}

/// The About Dialog page.
#[derive(Debug)]
pub struct AboutDialogPage;

impl Page for AboutDialogPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"About Dialog"`.
    fn name(&self) -> &'static str {
        "About Dialog"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.about_dialog"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.about_dialog"]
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
        "An application's icon, name, version, website, credits, and license."
    }

    /// Builds the page: a button that opens the About box and a line reporting that it closed.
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

        label(ui, root, 10, 10, 440, "Open the About box:");

        let button = Button::new(BUTTON).at(10, 34).size(150, 26);

        ui.widgets().add_child(root, Box::new(button));

        let mut status = Text::new("Not opened yet.").at(10, 74).size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Opens the About box when the page's button is clicked.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Clicked { id, .. } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id)
            || ui.get::<Button>(*id).map(Button::get_text).as_deref() != Some(BUTTON)
        {
            return;
        }

        // The status line is the page's last text.
        let Some(status) = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some())
        else {
            return;
        };
        let dialog = sample().open(ui, move |_: &mut ShowcaseState, ui| {
            if let Some(status) = ui.get_mut::<Text>(status) {
                status.set_text("Closed the About box.".to_string());
            }
        });

        // The dialog places itself; the window's row must leave it alone.
        if let Some(dialog) = ui.widgets().get_mut(dialog) {
            dialog.set_layout_params(LayoutParams {
                stretch: FLOATING,
                ..LayoutParams::default()
            });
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
