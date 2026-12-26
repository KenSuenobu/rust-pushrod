// Font Chooser Page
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

//! The Font Chooser page: the roadmap mockup's font button, a disabled one, a chooser placed on
//! the page, and a line that reports what they do.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::{Color, FontStyle};
use pushrod::event::Event;
use pushrod::font::{Font, FontRegistry, FontSource};
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::font_chooser::{FontButton, FontChanged, FontChooser};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("font_chooser.rs")));

/// The mockup's families, and where each system may have a font like it.
const SAMPLES: [(&str, &[&str]); 4] = [
    (
        "Mono",
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
            "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
            "/System/Library/Fonts/Supplemental/Andale Mono.ttf",
            "C:\\Windows\\Fonts\\consola.ttf",
        ],
    ),
    (
        "Sans",
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
            "/System/Library/Fonts/Supplemental/Verdana.ttf",
            "C:\\Windows\\Fonts\\verdana.ttf",
        ],
    ),
    (
        "Serif",
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
            "/usr/share/fonts/TTF/DejaVuSerif.ttf",
            "/usr/share/fonts/dejavu-serif-fonts/DejaVuSerif.ttf",
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
            "C:\\Windows\\Fonts\\georgia.ttf",
        ],
    ),
    (
        "Slab",
        &[
            "/System/Library/Fonts/Supplemental/Rockwell.ttc",
            "C:\\Windows\\Fonts\\ROCK.TTF",
        ],
    ),
];

/// Registers the page's sample families: a font of the system's for each, or the built-in one
/// under that name where the system has none.
///
/// # Arguments
///
/// * `fonts` - The registry to add them to.
pub fn register_samples(fonts: &FontRegistry) {
    for (family, paths) in SAMPLES {
        if paths.iter().any(|path| fonts.load(family, path).is_ok()) {
            continue;
        }

        if let Some(FontSource::Bytes(bytes)) = FontRegistry::new().source(&Font::default()) {
            // Neither the name nor the data is empty, so this can't fail.
            let _ = fonts.load_bytes(family, bytes.to_vec());
        }
    }
}

/// Returns a font's name as the status line and the event log show it.
///
/// # Arguments
///
/// * `font` - The font.
///
/// # Returns
///
/// The family, the style unless it is regular, and the size, such as `Serif Bold 14`.
pub fn describe(font: &Font) -> String {
    let style = font.style();
    let bold = if style.contains(FontStyle::BOLD) {
        " Bold"
    } else {
        ""
    };
    let italic = if style.contains(FontStyle::ITALIC) {
        " Italic"
    } else {
        ""
    };

    format!("{}{bold}{italic} {}", font.family(), font.size())
}

/// The Font Chooser page.
#[derive(Debug)]
pub struct FontChooserPage {
    /// The fonts to choose from: the same samples as the engine's, which a page can't reach.
    fonts: FontRegistry,
}

impl Default for FontChooserPage {
    /// Creates the page with the sample families to choose from.
    ///
    /// # Returns
    ///
    /// The page.
    fn default() -> Self {
        let fonts = FontRegistry::new();

        register_samples(&fonts);
        Self { fonts }
    }
}

impl Page for FontChooserPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Font Chooser"`.
    fn name(&self) -> &'static str {
        "Font Chooser"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.font_chooser", "extra.font_button"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.font_chooser", "extra.font_button"]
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
        "A button that opens a font chooser, and the chooser on its own."
    }

    /// Builds the page: the mockup's font button, a disabled one, a chooser, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 500));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click the font button to choose a family, a style, and a size.",
        );

        // As in the mockup.
        label(ui, root, 20, 51, 40, "Font:");
        let font = FontButton::new(Font::new("Sans", 11, FontStyle::NORMAL))
            .fonts(&self.fonts)
            .at(64, 46);

        ui.widgets().add_child(root, Box::new(font));

        label(ui, root, 266, 51, 34, "Off:");
        let mut off = FontButton::new(Font::new("Mono", 12, FontStyle::BOLD))
            .fonts(&self.fonts)
            .at(300, 46);

        off.set_enabled(false);
        ui.widgets().add_child(root, Box::new(off));

        label(ui, root, 20, 110, 520, "The chooser on its own:");
        let mut chooser = FontChooser::new(Font::new("Serif", 14, FontStyle::NORMAL))
            .fonts(&self.fonts)
            .at(20, 132);

        chooser.set_color(Color::WHITE);
        ui.widgets().add_child(root, Box::new(chooser));

        let mut status = Text::new("Nothing changed yet.").at(10, 466).size(540, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the font just chosen.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(FontChanged { id, font }) = event.payload::<FontChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Font set to {}", describe(font)));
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
