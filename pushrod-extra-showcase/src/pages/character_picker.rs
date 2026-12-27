// Character Picker Page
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

//! The Character Picker page: the roadmap mockup's picker on the arrows, and a line that reports
//! each character inserted.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::{Color, FontStyle};
use pushrod::event::Event;
use pushrod::font::{Font, FontRegistry, FontSource};
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::character_picker::{CharacterChosen, CharacterPicker};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("character_picker.rs")));

/// The family the page draws characters in.
const FAMILY: &str = "Symbols";

/// Where the systems keep a font with arrows, math, and the other symbols.
const PATHS: [&str; 5] = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
    "C:\\Windows\\Fonts\\seguisym.ttf",
];

/// Registers the page's family: a font of the system's that has the symbols, which the built-in
/// one lacks, or the built-in one under that name where the system has none.
///
/// # Arguments
///
/// * `fonts` - The registry to add it to.
pub fn register_symbols(fonts: &FontRegistry) {
    if PATHS.iter().any(|path| fonts.load(FAMILY, path).is_ok()) {
        return;
    }

    if let Some(FontSource::Bytes(bytes)) = FontRegistry::new().source(&Font::default()) {
        // Neither the name nor the data is empty, so this can't fail.
        let _ = fonts.load_bytes(FAMILY, bytes.to_vec());
    }
}

/// The Character Picker page.
#[derive(Debug)]
pub struct CharacterPickerPage;

impl Page for CharacterPickerPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Character Picker"`.
    fn name(&self) -> &'static str {
        "Character Picker"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.character_picker"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.character_picker"]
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
        "Characters that aren't on the keyboard: by block, by name, and those used last."
    }

    /// Builds the page: the picker, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 340));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Double-click a character, or press Insert. Search for names such as \"euro\".",
        );

        let picker = CharacterPicker::new(Font::new(FAMILY, 14, FontStyle::NORMAL))
            .value('→')
            .recent(['—', '…', '•'])
            .at(10, 40);

        ui.widgets().add_child(root, Box::new(picker));

        let mut status = Text::new("Nothing inserted yet.").at(10, 306).size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the character just inserted.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(&CharacterChosen { id, ch }) = event.payload::<CharacterChosen>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Inserted U+{:04X}", u32::from(ch)));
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
