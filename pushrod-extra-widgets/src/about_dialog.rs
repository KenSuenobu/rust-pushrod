// About Dialog Widget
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

//! # About dialog
//!
//! The application's About box: its icon and name, version and copyright, a website link, and
//! pages for credits and the license.
//!
//! ```text
//!  +------------- About Sample App -------------+
//!  |                  [icon]                    |
//!  |                Sample App                  |
//!  |               Version 1.2.0                |
//!  |            (c) 2026 Example Corp.          |
//!  |              www.example.com               |
//!  |  [Credits] [License]            [[ OK ]]   |
//!  +--------------------------------------------+
//! ```
//!
//! [`AboutDialog::open`] adds the dialog to the window, centers it, and opens it as a modal
//! dialog ([`Ui::open_modal`]).  **Credits** and **License** switch to a page of scrolling,
//! read-only text with a **Back** button; they are shown only for the text that was set.  **OK**
//! and **Return** close the dialog, and so does **Escape**, from any page.  It emits no events of
//! its own.
//!
//! [`from_cargo!`](crate::from_cargo) fills the name, version, authors, license, and website
//! from the application's `Cargo.toml`.
//!
//! The parts are ordinary widgets named `"title"`, `"icon"` (only when an icon is set), `"name"`,
//! `"version"`, `"copyright"`, `"website"`, `"credits"`, `"license"`, `"heading"`, `"text"`,
//! `"back"`, and `"ok"`; get one with `cache.part(dialog, "website")` to restyle it.

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::Ui;
use pushrod::event::{Event, EventCtx};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::locale::Locale;
use pushrod::paint::{self, Painter, TextJustify};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::image_widget::{FitMode, ImageWidget};
use pushrod_widgets::link_label::LinkLabel;
use pushrod_widgets::strings;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::TextArea;

/// The dialog's background color.
const PANEL_COLOR: Color = Color::RGB(236, 236, 236);

/// The color of the version and copyright lines.
const MUTED: Color = Color::RGB(96, 96, 96);

/// The dialog's width and height, in pixels.
const WIDTH: u32 = 320;
const HEIGHT: u32 = 270;

/// The title bar's height, in pixels.
const TITLE_HEIGHT: u32 = 24;

/// The space between the dialog's left edge and its content, in pixels.
const MARGIN: u32 = 16;

/// The icon's width and height, in pixels, and its top.
const ICON: u32 = 48;
const ICON_Y: i32 = 37;

/// Each button's width and height, in pixels, and its top.
const BUTTON_WIDTH: u32 = 80;
const BUTTON_HEIGHT: u32 = 26;
const BUTTON_Y: i32 = 223;

/// The word `Credits` and the word `License`, which the dialog does not translate yet.
const CREDITS: &str = "Credits";
const LICENSE: &str = "License";

/// Which page the dialog shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    About,
    Credits,
    License,
}

/// A modal About box.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_extra_widgets::about_dialog::AboutDialog;
///
/// let mut engine: Engine<()> = Engine::new(size(480, 320), 30);
///
/// engine.on_start(|_, ui| {
///     AboutDialog::new("Sample App")
///         .version("1.2.0")
///         .copyright("(c) 2026 Example Corp.")
///         .website("https://www.example.com")
///         .credits("Jane Doe: design\nJohn Doe: code")
///         .license("Apache License, Version 2.0")
///         .open(ui, |_, _| {});
/// });
/// ```
#[derive(Debug)]
pub struct AboutDialog {
    core: WidgetCore,
    parts: PartList,
    name: String,
    icon: Option<String>,
    version: String,
    copyright: String,
    website: String,
    credits: String,
    license: String,
    page: Page,
    /// The captions the dialog last gave OK, which follow the locale.
    caption: String,
    relabel: bool,
    /// Whether [`AboutDialog::open`] added it, so it centers itself in the window.
    centered: bool,
}

impl AboutDialog {
    /// Creates an About box for an application, with nothing but its name.
    ///
    /// # Arguments
    ///
    /// * `name` - The application's name, shown large and in the title bar.
    ///
    /// # Returns
    ///
    /// The new dialog.
    pub fn new(name: impl Into<String>) -> Self {
        let mut dialog = Self {
            core: WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT)),
            parts: PartList::new(),
            name: name.into(),
            icon: None,
            version: String::new(),
            copyright: String::new(),
            website: String::new(),
            credits: String::new(),
            license: String::new(),
            page: Page::About,
            caption: strings::text(strings::OK),
            relabel: false,
            centered: false,
        };

        dialog.set_color(PANEL_COLOR);
        dialog
    }

    /// Creates an About box from a package's metadata.  [`from_cargo!`](crate::from_cargo) calls
    /// this with the application's own `Cargo.toml` values.
    ///
    /// # Arguments
    ///
    /// * `name` - The package name.
    /// * `version` - The version; shown as `Version <version>` when not empty.
    /// * `authors` - The authors, separated by colons as Cargo gives them; they become the
    ///   credits, one per line.
    /// * `license` - The license (an SPDX expression in Cargo); empty for none.
    /// * `homepage` - The website; empty for none.
    ///
    /// # Returns
    ///
    /// The new dialog.
    pub fn from_metadata(
        name: &str,
        version: &str,
        authors: &str,
        license: &str,
        homepage: &str,
    ) -> Self {
        let credits: Vec<&str> = authors
            .split(':')
            .map(str::trim)
            .filter(|author| !author.is_empty())
            .collect();

        Self::new(name)
            .version(version)
            .credits(credits.join("\n"))
            .license(license)
            .website(homepage)
    }

    /// Sets the picture shown above the name: the path of an image file.  Without one, a plain
    /// placeholder square is drawn.
    ///
    /// # Arguments
    ///
    /// * `path` - The image file.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn icon(mut self, path: impl Into<String>) -> Self {
        self.icon = Some(path.into());
        self
    }

    /// Sets the version, such as `1.2.0`; the dialog shows `Version 1.2.0`.  Empty to start with,
    /// and then not shown.
    ///
    /// # Arguments
    ///
    /// * `version` - The version.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    /// Sets the copyright line, shown as given.  Empty to start with, and then not shown.
    ///
    /// # Arguments
    ///
    /// * `copyright` - The line.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn copyright(mut self, copyright: impl Into<String>) -> Self {
        self.copyright = copyright.into();
        self
    }

    /// Sets the website: a link that opens the address in the system browser.  Empty to start
    /// with, and then not shown.
    ///
    /// # Arguments
    ///
    /// * `url` - The address; the link shows it without its `http://` or `https://`.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn website(mut self, url: impl Into<String>) -> Self {
        self.website = url.into();
        self
    }

    /// Sets the text of the Credits page.  Empty to start with, and then there is no Credits
    /// button.
    ///
    /// # Arguments
    ///
    /// * `credits` - The text, one credit per line.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn credits(mut self, credits: impl Into<String>) -> Self {
        self.credits = credits.into();
        self
    }

    /// Sets the text of the License page.  Empty to start with, and then there is no License
    /// button.
    ///
    /// # Arguments
    ///
    /// * `license` - The license's name or full text.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn license(mut self, license: impl Into<String>) -> Self {
        self.license = license.into();
        self
    }

    /// Adds the dialog to the window, centers it, and opens it as a modal dialog.  OK and Escape
    /// close it and remove it from the window.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `completion` - Runs once with the application state and a [`Ui`] after the dialog
    ///   closes.  It does not run if the dialog is removed another way.
    ///
    /// # Returns
    ///
    /// The dialog's `Widget` ID.
    pub fn open<S, F>(mut self, ui: &mut Ui<S>, completion: F) -> WidgetId
    where
        F: FnOnce(&mut S, &mut Ui<S>) + 'static,
    {
        self.centered = true;

        let id = ui.widgets().add_child(ROOT_WIDGET_ID, Box::new(self));
        let opened = ui.open_modal(id, move |state, ui, _dismissed_by| {
            let _ = ui.widgets().remove(id);
            completion(state, ui);
        });

        // A child of the window's root that is not open can always be opened; if that ever
        // changes, do not leave a dialog in the window that nothing can dismiss.
        if opened.is_err() {
            let _ = ui.widgets().remove(id);
        } else {
            // Build the parts, then start with no focus: OK is the default button and takes
            // Return without it, but a focused website link would follow itself instead.
            let _ = ui.widgets().arrange_parts(id);
            ui.widgets().clear_focus();
        }

        id
    }

    /// Returns the title bar's text.
    fn title_text(&self) -> String {
        format!("About {}", self.name)
    }

    /// Returns the version line, or an empty one.
    fn version_line(&self) -> String {
        if self.version.is_empty() {
            String::new()
        } else {
            format!("Version {}", self.version)
        }
    }

    /// Returns the website as the link shows it.
    fn website_label(&self) -> &str {
        let url = self.website.as_str();

        url.strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .unwrap_or(url)
    }

    /// Returns the text of the page, and its heading, for a text page.
    fn page_text(&self) -> Option<(&'static str, &str)> {
        match self.page {
            Page::About => None,
            Page::Credits => Some((CREDITS, &self.credits)),
            Page::License => Some((LICENSE, &self.license)),
        }
    }
}

/// Makes a centered line of text on the dialog's background.
fn line(text: &str, size: u16, style: FontStyle, color: Color) -> Text {
    let mut line = Text::new(text.to_string())
        .font(Font::new("", size, style))
        .font_color(color)
        .justify(TextJustify::Center);

    line.set_color(PANEL_COLOR);
    line
}

impl Widget for AboutDialog {
    /// Returns the dialog's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the dialog's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the dialog to a screen reader: its title, and its version.
    ///
    /// # Returns
    ///
    /// The dialog's role, name, description, and state.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Dialog).with_name(&self.title_text());

        info.description = self.version_line();
        info
    }

    /// Fills the dialog, draws its one-pixel border and, on the About page, the placeholder icon
    /// when no image was set.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the dialog.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.style().background.unwrap_or(self.get_color()));
        paint::border(p, self.get_size(), Color::BLACK, 1);

        if self.page == Page::About && self.icon.is_none() {
            let x = (WIDTH - ICON) as i32 / 2;
            let frame = Rect::new(x, ICON_Y, ICON, ICON);
            let inner = Rect::new(x + 10, ICON_Y + 10, ICON - 20, ICON - 20);

            p.fill_rect(frame, Color::WHITE);
            p.rect(frame, Color::BLACK);
            p.fill_rect(inner, Color::RGB(200, 200, 200));
            p.rect(inner, Color::BLACK);
        }
    }

    /// Writes the OK caption again in the new language before the next frame.
    ///
    /// # Arguments
    ///
    /// * `_old` - Unused; captions are written in the current locale.
    fn locale_changed(&mut self, _old: &Locale) {
        self.relabel = true;
        self.request_arrange_parts();
    }

    /// Returns the dialog as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the dialog as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for AboutDialog {
    /// Creates the title bar, the icon, the lines of text, the website link, the page buttons,
    /// and the text page.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut title = BoxedLabel::new(self.title_text()).border_color(Color::BLACK);

        title.set_color(Color::WHITE);
        parts.add("title", title);

        parts.add(
            "ok",
            Button::new(self.caption.clone())
                .default_action()
                .cancel_action()
                .dismisses_dialog(),
        );

        if let Some(path) = &self.icon {
            parts.add("icon", ImageWidget::new(path.clone()).fit(FitMode::Fit));
        }

        parts.add(
            "name",
            line(&self.name, 18, FontStyle::NORMAL, Color::BLACK),
        );
        parts.add(
            "version",
            line(&self.version_line(), 13, FontStyle::NORMAL, MUTED),
        );
        parts.add(
            "copyright",
            line(&self.copyright, 13, FontStyle::NORMAL, MUTED),
        );

        let mut website = LinkLabel::with_target(self.website_label(), self.website.clone());

        website.set_color(PANEL_COLOR);
        parts.add("website", website);

        parts.add("credits", Button::new(CREDITS));
        parts.add("license", Button::new(LICENSE));

        let mut heading = Text::new(String::new()).font(Font::new("", 16, FontStyle::NORMAL));

        heading.set_color(PANEL_COLOR);
        parts.add("heading", heading);
        parts.add("text", TextArea::new().read_only(true));
        parts.add("back", Button::new("Back"));
    }

    /// Returns the dialog's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the dialog's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Shows the parts of the current page, fills the text page, rewrites OK's caption after a
    /// locale change, and centers a dialog that [`AboutDialog::open`] added.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts and the window's root.
    /// * `_ctx` - Unused; the dialog emits no events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        if std::mem::take(&mut self.relabel) {
            let caption = strings::text(strings::OK);

            if let Some(ok) = self
                .parts
                .get("ok")
                .and_then(|id| cache.get_as_mut::<Button>(id))
                && ok.get_text() == self.caption
            {
                ok.set_text(caption.clone());
            }

            self.caption = caption;
        }

        let about = self.page == Page::About;
        let text = self.page_text();
        let shown = |name: &str| match name {
            "icon" | "name" => about,
            "version" => about && !self.version.is_empty(),
            "copyright" => about && !self.copyright.is_empty(),
            "website" => about && !self.website.is_empty(),
            "credits" => about && !self.credits.is_empty(),
            "license" => about && !self.license.is_empty(),
            _ => !about,
        };

        for name in [
            "icon",
            "name",
            "version",
            "copyright",
            "website",
            "credits",
            "license",
            "heading",
            "text",
            "back",
        ] {
            if let Some(part) = self.parts.get(name).and_then(|id| cache.get_mut(id)) {
                let hidden = !shown(name);

                if part.is_hidden() != hidden {
                    part.set_hidden(hidden);
                    part.set_invalidated(true);
                }
            }
        }

        if let Some((heading, body)) = text {
            if let Some(part) = self
                .parts
                .get("heading")
                .and_then(|id| cache.get_as_mut::<Text>(id))
                && part.get_text() != heading
            {
                part.set_text(heading.to_string());
            }

            if let Some(part) = self
                .parts
                .get("text")
                .and_then(|id| cache.get_as_mut::<TextArea>(id))
                && part.text() != body
            {
                part.set_text(body);
            }
        }

        // The focus may be on a part that just went away.
        if let Some(focused) = cache.focused()
            && cache.get(focused).is_some_and(|widget| widget.is_hidden())
        {
            cache.clear_focus();
        }

        if self.centered
            && let Some(root) = cache.get(ROOT_WIDGET_ID)
        {
            let window = root.get_size();
            let origin = point(
                (window.w.saturating_sub(WIDTH) / 2) as i32,
                (window.h.saturating_sub(HEIGHT) / 2) as i32,
            );

            if self.get_origin() != origin {
                self.set_origin(origin);
            }
        }
    }

    /// Mirrors the parts in a right-to-left dialog.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the title bar across the top, the icon and lines centered under it, the page
    /// buttons at the lower left, and OK at the lower right.  The text page shares the same
    /// area.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let content = WIDTH - 2 * MARGIN;
        let button = |x| Rect::new(x, BUTTON_Y, BUTTON_WIDTH, BUTTON_HEIGHT);
        let centered = |y, h| Rect::new(MARGIN as i32, y, content, h);

        [
            ("title", Rect::new(0, 0, WIDTH, TITLE_HEIGHT)),
            (
                "icon",
                Rect::new((WIDTH - ICON) as i32 / 2, ICON_Y, ICON, ICON),
            ),
            ("name", centered(98, 28)),
            ("version", centered(124, 20)),
            ("copyright", centered(144, 20)),
            (
                "website",
                Rect::new(MARGIN as i32 + 70, 166, content - 140, 20),
            ),
            ("credits", button(19)),
            ("license", button(107)),
            ("heading", Rect::new(MARGIN as i32, 36, content, 24)),
            ("text", Rect::new(MARGIN as i32, 62, content, 148)),
            ("back", button(20)),
            ("ok", default_button_bounds(button(220))),
        ]
        .into_iter()
        .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
        .collect()
    }

    /// Switches pages when Credits, License, or Back is clicked.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if !matches!(event, Event::Clicked { .. }) {
            return;
        }

        let page = match self.parts.name_of(part) {
            Some("credits") => Page::Credits,
            Some("license") => Page::License,
            Some("back") => Page::About,
            _ => return,
        };

        if page != self.page {
            self.page = page;
            self.set_invalidated(true);
            self.request_arrange_parts();
        }
    }
}

/// Builds an [`AboutDialog`] from the calling crate's `Cargo.toml`: its name, version, authors
/// (as the credits), license, and homepage.
///
/// The values are read when the calling crate is compiled, so they are its own and not those of
/// `pushrod-extra-widgets`.  Add the copyright, icon, and anything else with the dialog's
/// methods.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::about_dialog::AboutDialog;
///
/// let about: AboutDialog = pushrod_extra_widgets::from_cargo!();
/// let about = about.copyright("(c) 2026 Example Corp.");
/// ```
#[macro_export]
macro_rules! from_cargo {
    () => {
        $crate::about_dialog::AboutDialog::from_metadata(
            env!("CARGO_PKG_NAME"),
            env!("CARGO_PKG_VERSION"),
            env!("CARGO_PKG_AUTHORS"),
            env!("CARGO_PKG_LICENSE"),
            env!("CARGO_PKG_HOMEPAGE"),
        )
    };
}
