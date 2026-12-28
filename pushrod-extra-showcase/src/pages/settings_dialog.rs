// Settings Dialog Page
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

//! The Settings Dialog page: the mockup's settings window, with General, Editor, Fonts, and
//! Shortcuts.  The settings live in the page while the Showcase runs, so OK and Apply keep what
//! was changed for the next time the dialog opens.  A line at the bottom shows the settings
//! after the dialog closes.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::{Align, FormLayout, LayoutParams, Margin, SizeHint};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::settings_dialog::{
    SettingsDialog, SettingsLayout, SettingsOutcome, SettingsPage as Category,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::{FLOATING, ShowcaseState, ShowcaseUi};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("settings_dialog.rs")));

/// The label of the button that opens the dialog with a sidebar.
const OPEN: &str = "Settings...";

/// The label of the button that opens the dialog with tabs.
const OPEN_TABS: &str = "Settings with tabs...";

/// The dialog's background, behind each page.
const PAGE_COLOR: Color = Color::RGB(236, 236, 236);

/// The sample application's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Preferences {
    open_last: bool,
    updates: bool,
    tab_width: String,
    line_numbers: bool,
    wrap: bool,
    font: String,
    font_size: String,
}

impl Default for Preferences {
    /// The settings Restore Defaults puts back.
    ///
    /// # Returns
    ///
    /// The defaults.
    fn default() -> Self {
        Self {
            open_last: false,
            updates: true,
            tab_width: "4".to_string(),
            line_numbers: true,
            wrap: false,
            font: "Sans".to_string(),
            font_size: "13".to_string(),
        }
    }
}

impl Preferences {
    /// Describes the settings in one line, for the status line.
    ///
    /// # Returns
    ///
    /// The line.
    fn summary(&self) -> String {
        let on = |on: bool| if on { "on" } else { "off" };

        format!(
            "Tab width {}, line numbers {}, wrap {}, font {} {}.",
            self.tab_width,
            on(self.line_numbers),
            on(self.wrap),
            self.font,
            self.font_size
        )
    }
}

/// The settings, shared by the pages' closures.
type Shared = Rc<RefCell<Preferences>>;

/// Returns the `n`th control on a page.
fn control(cache: &WidgetCache, page: WidgetId, n: usize) -> Option<WidgetId> {
    cache.children_of(page).get(n).copied()
}

/// Sets the check box that is the `n`th control on a page.
fn set_check(cache: &mut WidgetCache, page: WidgetId, n: usize, on: bool) {
    if let Some(check) = control(cache, page, n).and_then(|id| cache.get_as_mut::<CheckBox>(id)) {
        check.set_checked(on);
    }
}

/// Reads the check box that is the `n`th control on a page.
fn is_checked(cache: &WidgetCache, page: WidgetId, n: usize) -> bool {
    control(cache, page, n)
        .and_then(|id| cache.get_as::<CheckBox>(id))
        .is_some_and(CheckBox::is_checked)
}

/// Sets the field that is the `n`th control on a page.
fn set_field(cache: &mut WidgetCache, page: WidgetId, n: usize, text: &str) {
    if let Some(field) = control(cache, page, n).and_then(|id| cache.get_as_mut::<TextField>(id)) {
        field.set_text(text);
    }
}

/// Reads the field that is the `n`th control on a page.
fn field(cache: &WidgetCache, page: WidgetId, n: usize) -> String {
    control(cache, page, n)
        .and_then(|id| cache.get_as::<TextField>(id))
        .map(TextField::text)
        .unwrap_or_default()
}

/// Adds a control with a fixed size to a page, for its form layout.
fn add(cache: &mut WidgetCache, page: WidgetId, mut widget: Box<dyn Widget>, w: u32, h: u32) {
    widget.set_size_hint(SizeHint::fixed(size(w, h)));
    widget.set_color(PAGE_COLOR);
    cache.add_child(page, widget);
}

/// Lines a page's controls up: `pairs` label and field rows, then full-width rows.
fn form(cache: &mut WidgetCache, page: WidgetId, pairs: usize) {
    let children = cache.children_of(page).to_vec();
    let mut form = FormLayout::new()
        .label_align(Align::Start)
        .spacing(8)
        .column_spacing(8)
        .margins(Margin {
            top: 2,
            ..Margin::default()
        });

    for (index, &id) in children.iter().enumerate() {
        if index < pairs * 2 {
            if index % 2 == 1 {
                form.add_row(children[index - 1], id);
            }
        } else {
            form.add_full_row(id);
        }
    }

    if let Some(page) = cache.get_mut(page) {
        page.set_layout(Box::new(form));
    }
}

/// Builds the four categories of the mockup, reading and writing `settings`.
fn categories(settings: &Shared) -> Vec<Category> {
    let (load, apply) = (Rc::clone(settings), Rc::clone(settings));
    let general = Category::new("General")
        .controls(|cache, page| {
            add(
                cache,
                page,
                Box::new(CheckBox::new("Open the last file on start")),
                240,
                20,
            );
            add(
                cache,
                page,
                Box::new(CheckBox::new("Check for updates")),
                240,
                20,
            );
            form(cache, page, 0);
        })
        .load(move |cache, page| {
            let settings = load.borrow();

            set_check(cache, page, 0, settings.open_last);
            set_check(cache, page, 1, settings.updates);
        })
        .apply(move |cache, page| {
            let mut settings = apply.borrow_mut();

            settings.open_last = is_checked(cache, page, 0);
            settings.updates = is_checked(cache, page, 1);
        })
        .defaults(|cache, page| {
            let defaults = Preferences::default();

            set_check(cache, page, 0, defaults.open_last);
            set_check(cache, page, 1, defaults.updates);
        });

    let (load, apply) = (Rc::clone(settings), Rc::clone(settings));
    let editor = Category::new("Editor")
        .keywords(["indent", "spaces"])
        .controls(|cache, page| {
            add(cache, page, Box::new(Text::new("Tab width:")), 90, 20);
            add(cache, page, Box::new(TextField::new()), 50, 24);
            add(
                cache,
                page,
                Box::new(CheckBox::new("Show line numbers")),
                240,
                20,
            );
            add(
                cache,
                page,
                Box::new(CheckBox::new("Wrap long lines")),
                240,
                20,
            );
            form(cache, page, 1);
        })
        .load(move |cache, page| {
            let settings = load.borrow();

            set_field(cache, page, 1, &settings.tab_width);
            set_check(cache, page, 2, settings.line_numbers);
            set_check(cache, page, 3, settings.wrap);
        })
        .apply(move |cache, page| {
            let mut settings = apply.borrow_mut();

            settings.tab_width = field(cache, page, 1);
            settings.line_numbers = is_checked(cache, page, 2);
            settings.wrap = is_checked(cache, page, 3);
        })
        .defaults(|cache, page| {
            let defaults = Preferences::default();

            set_field(cache, page, 1, &defaults.tab_width);
            set_check(cache, page, 2, defaults.line_numbers);
            set_check(cache, page, 3, defaults.wrap);
        });

    let (load, apply) = (Rc::clone(settings), Rc::clone(settings));
    let fonts = Category::new("Fonts")
        .controls(|cache, page| {
            add(cache, page, Box::new(Text::new("Font:")), 90, 20);
            add(cache, page, Box::new(TextField::new()), 150, 24);
            add(cache, page, Box::new(Text::new("Size:")), 90, 20);
            add(cache, page, Box::new(TextField::new()), 50, 24);
            form(cache, page, 2);
        })
        .load(move |cache, page| {
            let settings = load.borrow();

            set_field(cache, page, 1, &settings.font);
            set_field(cache, page, 3, &settings.font_size);
        })
        .apply(move |cache, page| {
            let mut settings = apply.borrow_mut();

            settings.font = field(cache, page, 1);
            settings.font_size = field(cache, page, 3);
        })
        .defaults(|cache, page| {
            let defaults = Preferences::default();

            set_field(cache, page, 1, &defaults.font);
            set_field(cache, page, 3, &defaults.font_size);
        });

    // Nothing to set here: Restore Defaults is disabled on this page.
    let shortcuts = Category::new("Shortcuts").controls(|cache, page| {
        add(
            cache,
            page,
            Box::new(Text::new("Each menu shows its shortcuts.")),
            300,
            20,
        );
        form(cache, page, 0);
    });

    vec![general, editor, fonts, shortcuts]
}

/// Opens the dialog, and shows the settings on the page's status line when it closes.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `settings` - The settings the dialog edits.
/// * `layout` - A sidebar or tabs.
/// * `status` - The status line.
fn open(ui: &mut ShowcaseUi<'_>, settings: &Shared, layout: SettingsLayout, status: WidgetId) {
    let shown = Rc::clone(settings);
    let dialog = SettingsDialog::new(categories(settings))
        .layout(layout)
        .open(ui, move |_: &mut ShowcaseState, ui, outcome| {
            let line = match outcome {
                SettingsOutcome::Accepted => format!("OK: {}", shown.borrow().summary()),
                SettingsOutcome::Cancelled => format!("Cancelled: {}", shown.borrow().summary()),
            };

            if let Some(status) = ui.get_mut::<Text>(status) {
                status.set_text(line);
            }
        });

    // The dialog places itself; the window's row must leave it alone.
    if let Some(widget) = ui.widgets().get_mut(dialog) {
        widget.set_layout_params(LayoutParams {
            stretch: FLOATING,
            ..LayoutParams::default()
        });
    }
}

/// The Settings Dialog page.
#[derive(Debug, Default)]
pub struct SettingsDialogPage {
    /// The sample application's settings, kept while the Showcase runs.
    settings: Shared,
}

impl Page for SettingsDialogPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Settings Dialog"`.
    fn name(&self) -> &'static str {
        "Settings Dialog"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.settings_dialog"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.settings_dialog"]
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
        "A settings window: categories, pages of options, and OK, Cancel, Apply, and Restore Defaults."
    }

    /// Builds the page: a button for each layout, and a line showing the settings.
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
            "Open the settings (search for \"wrap\" or \"fonts\"):",
        );
        ui.widgets()
            .add_child(root, Box::new(Button::new(OPEN).at(10, 34).size(150, 26)));
        ui.widgets().add_child(
            root,
            Box::new(Button::new(OPEN_TABS).at(170, 34).size(170, 26)),
        );

        let mut status = Text::new(self.settings.borrow().summary())
            .at(10, 74)
            .size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Opens the dialog from the page's buttons.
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
        let caption = ui.get::<Button>(*id).map(Button::get_text);
        let layout = match caption.as_deref() {
            Some(OPEN) => SettingsLayout::Sidebar,
            Some(OPEN_TABS) => SettingsLayout::Tabs,
            _ => return,
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        // The status line is the first text after the buttons; the shell may add children of
        // its own after the page's.
        let status = children
            .iter()
            .skip_while(|&child| child != id)
            .copied()
            .find(|&child| ui.get::<Text>(child).is_some());

        if let Some(status) = status {
            open(ui, &self.settings, layout, status);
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
