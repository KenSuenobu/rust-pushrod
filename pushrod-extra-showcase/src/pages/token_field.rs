// Token Field Page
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

//! The Token field page: the roadmap mockup's tags with suggestions, recipients that must be
//! addresses, and a line that reports the tokens.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::token_field::{TokenField, TokensChanged};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("token_field.rs")));

/// The Token field page.
#[derive(Debug)]
pub struct TokenFieldPage;

impl Page for TokenFieldPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Token Field"`.
    fn name(&self) -> &'static str {
        "Token Field"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.token_field"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.token_field"]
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
        "A text field whose entries become tokens: tags, recipients, or filters."
    }

    /// Builds the page: tags with suggestions and no duplicates, recipients that must be
    /// addresses, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 320));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Type and press Return, Tab, or a comma. Backspace, or the x, removes a token.",
        );

        label(ui, root, 20, 52, 80, "Tags:");
        let tags = TokenField::new()
            .tokens(["rust", "gui", "widgets"])
            .suggestions(["events", "forms", "layouts", "sdl2", "sdl3", "text"])
            .unique(true)
            .at(110, 46);

        label(ui, root, 20, 152, 80, "To:");
        let recipients = TokenField::new()
            .tokens(["ana@example.com"])
            .separators(",;")
            .validate(|text| text.contains('@'))
            .size(400, 32)
            .at(110, 146);

        for field in [tags, recipients] {
            ui.widgets().add_child(root, Box::new(field));
        }

        let mut status = Text::new("Nothing changed yet.").at(10, 290).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the tokens of the field that just changed.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(TokensChanged { id }) = event.payload::<TokensChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        let tokens = ui
            .get::<TokenField>(*id)
            .map(|field| field.get_tokens().join(", "))
            .unwrap_or_default();

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Tokens: {tokens}"));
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
