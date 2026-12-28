// Settings Dialog Widget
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

//! # Settings dialog
//!
//! An application's settings window: a list of categories, a page of options for each, and
//! OK, Cancel, Apply, and Restore Defaults.
//!
//! ```text
//!  +------------------------- Settings --------------------------+
//!  | [Search settings ] |  Editor                                |
//!  | +----------------+ |  Tab width:   [4    ]                  |
//!  | | General        | |  [x] Show line numbers                 |
//!  | |#Editor#########| |  [ ] Wrap long lines                   |
//!  | | Fonts          | |                                        |
//!  | | Shortcuts      | |  [ Restore Defaults ]                  |
//!  | +----------------+ |                                        |
//!  |                    |      [ Apply ] [ Cancel ] [[  OK  ]]   |
//!  +-------------------------------------------------------------+
//! ```
//!
//! Each [`SettingsPage`] is a category: its name (in the sidebar or on its tab, and above the
//! page), the controls on it, and three closures that connect it to the application's settings:
//!
//! * [`SettingsPage::load`] puts the settings' values in the controls when the dialog opens.
//! * [`SettingsPage::apply`] writes the controls' values back to the settings, on OK or Apply.
//! * [`SettingsPage::defaults`] puts the default values in the controls, on Restore Defaults.
//!
//! The controls are added by [`SettingsPage::controls`], or later to the page's widget, which
//! [`SettingsDialog::page`] returns.  A page is a `Panel`; give it a layout, such as a
//! `FormLayout`, to line its controls up in label and field rows.
//!
//! * **Layout:** a [`Sidebar`] of categories on the left, the page's name above it, and the page
//!   beside it ([`SettingsLayout::Sidebar`], the default); or a row of tabs over the pages
//!   ([`SettingsLayout::Tabs`]).
//! * **Apply** is enabled only while a page has changes: while the value of a control on it (its
//!   text, number, check mark, or choice: every property besides position, size, color, and the
//!   other properties every widget has) differs from what `load` or the last Apply left there.
//!   Changing a value back disables it again.  Apply calls `apply` for each page with changes,
//!   and keeps the dialog open.
//! * **OK** does what Apply does, if anything changed, and closes the dialog.  **Return**
//!   presses it.
//! * **Cancel**, or **Escape**, closes the dialog without applying.  What Apply already wrote
//!   stays written.
//! * **Restore Defaults** calls the shown page's `defaults`; it is disabled on a page without
//!   one.  It only changes the controls: OK or Apply writes them.
//! * **Search** (shown unless [`SettingsDialog::search`] turns it off): typing in the field
//!   shows the first page whose name, keywords ([`SettingsPage::keywords`]), or the text of a
//!   control on it (a label, a check box) contains the text, whatever the case.  The shown page
//!   stays while it still matches.
//!
//! [`SettingsDialog::open`] adds the dialog to the window, centers it, opens it as a modal
//! dialog ([`Ui::open_modal`]), and calls the completion closure with a [`SettingsOutcome`]
//! when OK or Cancel closes it.  A dialog made from a form file is opened with
//! [`Ui::open_modal`]; its closure finds the outcome with [`SettingsDialog::outcome`] and, for
//! OK, calls [`SettingsDialog::apply_changes`].
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`Applied`] `{ id }` | OK or Apply wrote changes | [`SettingsDialogCallbacks::on_apply`] |
//! | [`DefaultsRestored`] `{ id, page }` | Restore Defaults | [`SettingsDialogCallbacks::on_restore_defaults`] |
//! | (completion) | OK or Cancel | the closure given to [`SettingsDialog::open`], with [`SettingsOutcome::Accepted`] or [`SettingsOutcome::Cancelled`] |
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Unchanged: open (load)
//!     Unchanged --> Changed: a control's value changes
//!     Changed --> Unchanged: the value changes back
//!     Unchanged --> Changed: Restore Defaults (DefaultsRestored)
//!     Changed --> Unchanged: Apply (Applied)
//!     Changed --> [*]: OK (Applied, accepted)
//!     Unchanged --> [*]: OK (accepted)
//!     Changed --> [*]: Cancel or Escape (cancelled)
//!     Unchanged --> [*]: Cancel or Escape (cancelled)
//! ```
//!
//! The parts are widgets named `"title"`, `"search"`, `"sidebar"` (or `"tabs"`, a `TabView`),
//! `"heading"`, `"pages"`, `"restore"`, `"apply"`, `"cancel"`, and `"ok"`; get one with
//! `cache.part(dialog, "apply")` to restyle it.  A dialog without search has no `"search"`
//! part, and one with tabs has neither `"heading"` nor `"pages"`.

use std::fmt;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventCtx, EventKind, EventTarget};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::layout::Stack;
use pushrod::paint::{self, Painter};
use pushrod::properties::{Property, core_properties};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::strings;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::sidebar::{Sidebar, SidebarItem};

/// The dialog's background color, behind the pages.
const PANEL_COLOR: Color = Color::RGB(236, 236, 236);

/// The size of a dialog before the application sizes it, in pixels.
const DEFAULT_WIDTH: u32 = 520;
const DEFAULT_HEIGHT: u32 = 260;

/// The title bar's height, in pixels.
const TITLE_HEIGHT: u32 = 24;

/// The space at the left of the search field and the sidebar, in pixels.
const MARGIN: i32 = 8;

/// The width of the search field and the sidebar, in pixels.
const NAV_WIDTH: u32 = 150;

/// The search field's top and height, in pixels.
const SEARCH_TOP: i32 = 32;
const SEARCH_HEIGHT: u32 = 24;

/// The space between the search field and the sidebar or tabs below it, in pixels.
const SEARCH_GAP: i32 = 4;

/// The height of an item of the sidebar, and its border and inset above and below the items,
/// in pixels.
const ITEM_HEIGHT: u32 = 22;
const LIST_INSETS: u32 = 4;

/// Where the page's name and the page start, beside the sidebar, in pixels.
const COLUMN_X: i32 = 172;

/// The space at the right of the page, in pixels.
const RIGHT_SPACE: i32 = 16;

/// The page name's top and height, in pixels.
const HEADING_TOP: i32 = 34;
const HEADING_HEIGHT: u32 = 22;

/// The page name's text size.
const HEADING_SIZE: u16 = 15;

/// Where the page starts, in pixels from the dialog's top.
const PAGE_TOP: i32 = 66;

/// How far above the dialog's bottom Restore Defaults is, its width, and its height, in
/// pixels.
const RESTORE_FROM_BOTTOM: u32 = 96;
const RESTORE_WIDTH: u32 = 140;
const RESTORE_HEIGHT: u32 = 24;

/// The space between the page and Restore Defaults, in pixels.
const RESTORE_GAP: u32 = 6;

/// How far above the dialog's bottom the buttons are, their width, height, the gap between
/// two, and the space at the right, in pixels.
const BUTTON_FROM_BOTTOM: u32 = 38;
const BUTTON_WIDTH: u32 = 80;
const BUTTON_HEIGHT: u32 = 26;
const BUTTON_GAP: i32 = 8;
const RIGHT_MARGIN: i32 = 22;

/// The space the sidebar leaves above the buttons, in pixels.
const LIST_BOTTOM_SPACE: u32 = 50;

/// The names of the parts.
const TITLE_PART: &str = "title";
const SEARCH_PART: &str = "search";
const SIDEBAR_PART: &str = "sidebar";
const TABS_PART: &str = "tabs";
const HEADING_PART: &str = "heading";
const PAGES_PART: &str = "pages";
const RESTORE_PART: &str = "restore";
const APPLY_PART: &str = "apply";
const CANCEL_PART: &str = "cancel";
const OK_PART: &str = "ok";

/// The events a settings dialog emits, for the registry.
pub(crate) const SETTINGS_DIALOG_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "Applied",
        "OK or Apply wrote the changed settings.",
        EventKind::Custom,
        &[PayloadField::new("id", "WidgetId")],
    )
    .default_event()
    .with_callback("on_apply"),
    EventInfo::new(
        "DefaultsRestored",
        "Restore Defaults put the default values on the shown page.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("page", "usize"),
        ],
    )
    .with_callback("on_restore_defaults"),
];

/// Payload of the custom event posted when OK or Apply wrote the changed pages of a
/// [`SettingsDialog`] to the application's settings.  Receive it with
/// [`SettingsDialogCallbacks::on_apply`], or with `Engine::on_custom::<Applied, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    /// The dialog.
    pub id: WidgetId,
}

/// Payload of the custom event posted when Restore Defaults put the default values on a page
/// of a [`SettingsDialog`].  Receive it with [`SettingsDialogCallbacks::on_restore_defaults`],
/// or with `Engine::on_custom::<DefaultsRestored, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultsRestored {
    /// The dialog.
    pub id: WidgetId,
    /// The page, counted from zero in the order the pages were given.
    pub page: usize,
}

/// How a [`SettingsDialog`] was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsOutcome {
    /// OK was pressed: the changes were applied.
    Accepted,
    /// Cancel or Escape closed the dialog: changes not applied yet were dropped.
    Cancelled,
}

/// How a [`SettingsDialog`] lets the user choose a category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsLayout {
    /// A list of categories down the left, with the page's name above the page.  Best for
    /// more categories than a row of tabs holds.
    #[default]
    Sidebar,
    /// A row of tabs over the pages, for a few categories.
    Tabs,
}

/// Adds a page's controls: gets the window's widgets and the page.
type Build = Box<dyn FnOnce(&mut WidgetCache, WidgetId)>;

/// Changes a page's controls: gets the window's widgets and the page.
type Fill = Box<dyn Fn(&mut WidgetCache, WidgetId)>;

/// Reads a page's controls: gets the window's widgets and the page.
type Store = Box<dyn Fn(&WidgetCache, WidgetId)>;

/// The values of the controls on a page, in tree order: each widget's own properties.
type Snapshot = Vec<Vec<Property>>;

/// One category of a [`SettingsDialog`]: its name, its controls, and the closures that read
/// and write the application's settings.
pub struct SettingsPage {
    name: String,
    keywords: Vec<String>,
    controls: Option<Build>,
    load: Option<Fill>,
    apply: Option<Store>,
    defaults: Option<Fill>,
    /// The page's widget, once the dialog has added it.
    id: Option<WidgetId>,
    /// The values `load` or the last Apply left on the page.
    saved: Snapshot,
}

impl fmt::Debug for SettingsPage {
    /// Formats the page; its closures are shown only by whether they are there.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The result of the formatting.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingsPage")
            .field("name", &self.name)
            .field("keywords", &self.keywords)
            .field("id", &self.id)
            .field("load", &self.load.is_some())
            .field("apply", &self.apply.is_some())
            .field("defaults", &self.defaults.is_some())
            .finish_non_exhaustive()
    }
}

impl SettingsPage {
    /// Creates an empty page, with no closures.
    ///
    /// # Arguments
    ///
    /// * `name` - The category, such as `"Editor"`: shown in the sidebar or on the tab, and
    ///   above the page.
    ///
    /// # Returns
    ///
    /// The new page.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            keywords: Vec::new(),
            controls: None,
            load: None,
            apply: None,
            defaults: None,
            id: None,
            saved: Vec::new(),
        }
    }

    /// Adds the page's controls when the dialog is added to the window, before `load` runs.
    ///
    /// # Arguments
    ///
    /// * `build` - Gets the window's widgets and the page, an empty `Panel` that fills the page
    ///   area.  Add the controls with `cache.add_child(page, ..)`, and give the page a layout
    ///   with `cache.get_mut(page)` if it needs one.
    ///
    /// # Returns
    ///
    /// The page, for chaining.
    #[must_use]
    pub fn controls(mut self, build: impl FnOnce(&mut WidgetCache, WidgetId) + 'static) -> Self {
        self.controls = Some(Box::new(build));
        self
    }

    /// Puts the application's settings in the page's controls, once, when the dialog is added
    /// to the window.  What it leaves there counts as unchanged.
    ///
    /// # Arguments
    ///
    /// * `load` - Gets the window's widgets and the page.  Find the controls with
    ///   `cache.children_of(page)`.
    ///
    /// # Returns
    ///
    /// The page, for chaining.
    #[must_use]
    pub fn load(mut self, load: impl Fn(&mut WidgetCache, WidgetId) + 'static) -> Self {
        self.load = Some(Box::new(load));
        self
    }

    /// Writes the page's controls to the application's settings, on OK or Apply, when the
    /// page has changes.
    ///
    /// # Arguments
    ///
    /// * `apply` - Gets the window's widgets and the page.  It usually captures an
    ///   `Rc<RefCell<..>>` of the settings to write to.
    ///
    /// # Returns
    ///
    /// The page, for chaining.
    #[must_use]
    pub fn apply(mut self, apply: impl Fn(&WidgetCache, WidgetId) + 'static) -> Self {
        self.apply = Some(Box::new(apply));
        self
    }

    /// Puts the default values in the page's controls, on Restore Defaults.  Without it,
    /// Restore Defaults is disabled on this page.
    ///
    /// # Arguments
    ///
    /// * `defaults` - Gets the window's widgets and the page.
    ///
    /// # Returns
    ///
    /// The page, for chaining.
    #[must_use]
    pub fn defaults(mut self, defaults: impl Fn(&mut WidgetCache, WidgetId) + 'static) -> Self {
        self.defaults = Some(Box::new(defaults));
        self
    }

    /// Adds words the search finds the page by, beside its name and the text of its controls,
    /// such as `"indent"` for a page with a "Tab width" field.
    ///
    /// # Arguments
    ///
    /// * `words` - The words or phrases.
    ///
    /// # Returns
    ///
    /// The page, for chaining.
    #[must_use]
    pub fn keywords<I, T>(mut self, words: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.keywords.extend(words.into_iter().map(Into::into));
        self
    }
}

/// A button press made when the parts are next brought up to date, where the pages can be
/// read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Apply,
    RestoreDefaults,
}

/// Returns the values of the controls on a page: each widget's own properties (not the ones
/// every widget has, such as its position or visual state), in tree order.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `page` - The page.
///
/// # Returns
///
/// The values.
fn snapshot(cache: &WidgetCache, page: WidgetId) -> Snapshot {
    let mut values = Vec::new();
    let mut stack: Vec<WidgetId> = cache.children_of(page).iter().rev().copied().collect();

    while let Some(id) = stack.pop() {
        let Some(widget) = cache.get(id) else {
            continue;
        };
        let common: Vec<String> = core_properties(widget)
            .into_iter()
            .map(|property| property.name)
            .collect();

        values.push(
            widget
                .properties()
                .into_iter()
                .filter(|property| !common.contains(&property.name))
                .collect(),
        );
        stack.extend(cache.children_of(id).iter().rev());
    }

    values
}

/// Returns whether a page's name, keywords, or the text of a control on it that is not typed
/// into (a label, a check box) contains a search.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `page` - The page.
/// * `query` - The search, lowercased and not empty.
///
/// # Returns
///
/// `true` if the page matches.
fn page_matches(cache: &WidgetCache, page: &SettingsPage, query: &str) -> bool {
    let found = |text: &str| text.to_lowercase().contains(query);

    if found(&page.name) || page.keywords.iter().any(|word| found(word)) {
        return true;
    }

    let Some(root) = page.id else {
        return false;
    };
    let mut stack = cache.children_of(root).to_vec();

    while let Some(id) = stack.pop() {
        let Some(widget) = cache.get(id) else {
            continue;
        };

        if !widget.accepts_text_input()
            && widget.properties().iter().any(|property| {
                property.name == "text"
                    && matches!(&property.value, PropertyValue::Text(text) if found(text))
            })
        {
            return true;
        }

        stack.extend(cache.children_of(id));
    }

    false
}

/// An application's settings window: categories in a sidebar or on tabs, a page of options for
/// each, and OK, Cancel, Apply, and Restore Defaults.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use std::cell::Cell;
/// use std::rc::Rc;
///
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_extra_widgets::settings_dialog::{SettingsDialog, SettingsOutcome, SettingsPage};
/// use pushrod_widgets::check_box::CheckBox;
///
/// let mut engine: Engine<bool> = Engine::new(size(640, 480), 30);
/// let line_numbers = Rc::new(Cell::new(true));
///
/// engine.on_start(move |_, ui| {
///     let (shown, written) = (Rc::clone(&line_numbers), Rc::clone(&line_numbers));
///     let check = |cache: &pushrod::cache::WidgetCache, page| {
///         cache.children_of(page).first().copied()
///     };
///     let editor = SettingsPage::new("Editor")
///         .controls(|cache, page| {
///             cache.add_child(page, Box::new(CheckBox::new("Show line numbers").size(200, 20)));
///         })
///         .load(move |cache, page| {
///             if let Some(id) = check(cache, page) {
///                 if let Some(box_) = cache.get_as_mut::<CheckBox>(id) {
///                     box_.set_checked(shown.get());
///                 }
///             }
///         })
///         .apply(move |cache, page| {
///             if let Some(box_) = check(cache, page).and_then(|id| cache.get_as::<CheckBox>(id)) {
///                 written.set(box_.is_checked());
///             }
///         })
///         .defaults(move |cache, page| {
///             if let Some(id) = check(cache, page) {
///                 if let Some(box_) = cache.get_as_mut::<CheckBox>(id) {
///                     box_.set_checked(true);
///                 }
///             }
///         });
///
///     SettingsDialog::new(vec![SettingsPage::new("General"), editor]).open(
///         ui,
///         |accepted, _ui, outcome| *accepted = outcome == SettingsOutcome::Accepted,
///     );
/// });
/// ```
#[derive(Debug)]
pub struct SettingsDialog {
    core: WidgetCore,
    parts: PartList,
    title: String,
    pages: Vec<SettingsPage>,
    layout: SettingsLayout,
    search: bool,
    /// The page that shows.
    current: usize,
    /// The search last acted on, lowercased and trimmed.
    query: String,
    /// What Apply or Restore Defaults asked for, done in `sync_parts`.
    pending: Option<Press>,
    /// Whether [`SettingsDialog::open`] added it, so it centers itself in the window.
    centered: bool,
}

impl SettingsDialog {
    /// Creates a dialog titled "Settings" with its pages, a sidebar, and a search field.  The
    /// first page shows first.
    ///
    /// # Arguments
    ///
    /// * `pages` - The categories, in the order the sidebar or the tabs list them.
    ///
    /// # Returns
    ///
    /// The new dialog, 520 by 260 pixels.
    pub fn new(pages: Vec<SettingsPage>) -> Self {
        let mut dialog = Self {
            core: WidgetCore::new(point(0, 0), size(DEFAULT_WIDTH, DEFAULT_HEIGHT)),
            parts: PartList::new(),
            title: "Settings".to_string(),
            pages,
            layout: SettingsLayout::Sidebar,
            search: true,
            current: 0,
            query: String::new(),
            pending: None,
            centered: false,
        };

        dialog.set_color(PANEL_COLOR);
        dialog
    }

    /// Sets the text of the title bar, such as `"Preferences"`.
    ///
    /// # Arguments
    ///
    /// * `title` - The title.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Chooses a sidebar of categories (the default) or a row of tabs.
    ///
    /// # Arguments
    ///
    /// * `layout` - The layout.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn layout(mut self, layout: SettingsLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Shows or hides the search field over the categories.  It shows unless turned off.
    ///
    /// # Arguments
    ///
    /// * `shown` - `false` for no search field.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn search(mut self, shown: bool) -> Self {
        self.search = shown;
        self
    }

    /// Sets the dialog's width and height.  The page gets what is left after the title bar,
    /// the sidebar or tabs, Restore Defaults, and the buttons.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    /// * `height` - The height in pixels.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the page that shows.
    ///
    /// # Returns
    ///
    /// Its index, counted from zero in the order the pages were given.
    pub fn current_page(&self) -> usize {
        self.current
    }

    /// Returns a page's widget, to add controls to it or read them.
    ///
    /// # Arguments
    ///
    /// * `index` - The page, counted from zero.
    ///
    /// # Returns
    ///
    /// The page's `Panel`, or `None` for a page the dialog does not have, or before the dialog
    /// has been added to a window (which adds the pages).
    pub fn page(&self, index: usize) -> Option<WidgetId> {
        self.pages.get(index).and_then(|page| page.id)
    }

    /// Returns how a dialog the application opened itself (one made from a form file, opened
    /// with `Ui::open_modal`) was closed.
    ///
    /// # Arguments
    ///
    /// * `dismissed_by` - The widget `Ui::open_modal`'s closure received.
    ///
    /// # Returns
    ///
    /// [`SettingsOutcome::Accepted`] for OK, [`SettingsOutcome::Cancelled`] for Cancel, or
    /// `None` if that widget is neither.
    pub fn outcome(&self, dismissed_by: WidgetId) -> Option<SettingsOutcome> {
        if self.parts.get(OK_PART) == Some(dismissed_by) {
            Some(SettingsOutcome::Accepted)
        } else if self.parts.get(CANCEL_PART) == Some(dismissed_by) {
            Some(SettingsOutcome::Cancelled)
        } else {
            None
        }
    }

    /// Does what OK does before it closes the dialog: calls `apply` for every page with
    /// changes, counts what they hold now as unchanged, and posts [`Applied`].
    /// [`SettingsDialog::open`] calls it itself; call it from the `Ui::open_modal` closure of
    /// a dialog made from a form file, when [`SettingsDialog::outcome`] is
    /// [`SettingsOutcome::Accepted`].
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `dialog` - The dialog.
    ///
    /// # Returns
    ///
    /// `true` if a page had changes; `false` (and nothing is posted) otherwise, or if `dialog`
    /// is not a settings dialog.
    pub fn apply_changes<S>(ui: &mut Ui<S>, dialog: WidgetId) -> bool {
        let cache = ui.widgets();
        let Some(saved) = cache
            .get_as::<SettingsDialog>(dialog)
            .map(|this| this.write_changes(cache))
        else {
            return false;
        };

        if saved.is_empty() {
            return false;
        }

        if let Some(this) = cache.get_as_mut::<SettingsDialog>(dialog) {
            this.resave(saved);
            this.request_arrange_parts();
        }

        ui.post(EventTarget::ApplicationOnly, Applied { id: dialog });
        true
    }

    /// Adds the dialog to the window, centers it, and opens it as a modal dialog.  OK applies
    /// the changes and closes it; Cancel closes it.  Either removes it from the window.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `completion` - Runs once with the application state, a [`Ui`], and the outcome, after
    ///   OK has applied the changes.  The dialog is gone after it returns.  It does not run if
    ///   the dialog is removed another way.
    ///
    /// # Returns
    ///
    /// The dialog's `Widget` ID.
    pub fn open<S, F>(mut self, ui: &mut Ui<S>, completion: F) -> WidgetId
    where
        F: FnOnce(&mut S, &mut Ui<S>, SettingsOutcome) + 'static,
    {
        self.centered = true;

        let id = ui.widgets().add_child(ROOT_WIDGET_ID, Box::new(self));
        let opened = ui.open_modal(id, move |state, ui, dismissed_by| {
            let outcome = ui
                .widgets()
                .get_as::<SettingsDialog>(id)
                .and_then(|dialog| dialog.outcome(dismissed_by));

            if outcome == Some(SettingsOutcome::Accepted) {
                Self::apply_changes(ui, id);
            }

            if let Some(outcome) = outcome {
                completion(state, ui, outcome);
            }

            let _ = ui.widgets().remove(id);
        });

        // A child of the window's root that is not open can always be opened; if that ever
        // changes, do not leave a dialog in the window that nothing can dismiss.
        if opened.is_err() {
            let _ = ui.widgets().remove(id);
        }

        id
    }

    /// Returns the pages whose controls differ from what `load` or the last Apply left.
    fn changed_pages(&self, cache: &WidgetCache) -> Vec<usize> {
        self.pages
            .iter()
            .enumerate()
            .filter(|(_, page)| page.id.is_some_and(|id| snapshot(cache, id) != page.saved))
            .map(|(index, _)| index)
            .collect()
    }

    /// Calls `apply` for every page with changes.
    ///
    /// # Returns
    ///
    /// Each of those pages and the values it holds now, to keep with [`Self::resave`].
    fn write_changes(&self, cache: &WidgetCache) -> Vec<(usize, Snapshot)> {
        self.changed_pages(cache)
            .into_iter()
            .filter_map(|index| {
                let page = &self.pages[index];
                let id = page.id?;

                if let Some(apply) = &page.apply {
                    apply(cache, id);
                }

                Some((index, snapshot(cache, id)))
            })
            .collect()
    }

    /// Counts the values given as the pages' unchanged values.
    fn resave(&mut self, saved: Vec<(usize, Snapshot)>) {
        for (index, values) in saved {
            if let Some(page) = self.pages.get_mut(index) {
                page.saved = values;
            }
        }
    }

    /// Places every part.
    ///
    /// # Returns
    ///
    /// Each part's name and rectangle.
    fn arrangement(&self) -> Vec<(&'static str, Rect)> {
        let (w, h) = (self.get_size().w, self.get_size().h);
        let list_top = if self.search {
            SEARCH_TOP + SEARCH_HEIGHT as i32 + SEARCH_GAP
        } else {
            SEARCH_TOP
        };
        let restore_y = h.saturating_sub(RESTORE_FROM_BOTTOM) as i32;
        let buttons = h.saturating_sub(BUTTON_FROM_BOTTOM) as i32;
        let ok = w as i32 - RIGHT_MARGIN - BUTTON_WIDTH as i32;
        let cancel = ok - BUTTON_GAP - BUTTON_WIDTH as i32;
        let apply = cancel - BUTTON_GAP - BUTTON_WIDTH as i32;
        let left = match self.layout {
            SettingsLayout::Sidebar => COLUMN_X,
            SettingsLayout::Tabs => MARGIN,
        };
        let mut placed = vec![
            (TITLE_PART, Rect::new(0, 0, w, TITLE_HEIGHT)),
            (
                RESTORE_PART,
                Rect::new(left, restore_y, RESTORE_WIDTH, RESTORE_HEIGHT),
            ),
            (
                APPLY_PART,
                Rect::new(apply, buttons, BUTTON_WIDTH, BUTTON_HEIGHT),
            ),
            (
                CANCEL_PART,
                Rect::new(cancel, buttons, BUTTON_WIDTH, BUTTON_HEIGHT),
            ),
            (
                OK_PART,
                default_button_bounds(Rect::new(ok, buttons, BUTTON_WIDTH, BUTTON_HEIGHT)),
            ),
        ];

        if self.search {
            placed.push((
                SEARCH_PART,
                Rect::new(MARGIN, SEARCH_TOP, NAV_WIDTH, SEARCH_HEIGHT),
            ));
        }

        match self.layout {
            SettingsLayout::Sidebar => {
                let rows = LIST_INSETS + self.pages.len() as u32 * ITEM_HEIGHT;
                let room = h.saturating_sub(list_top as u32 + LIST_BOTTOM_SPACE);
                let column = (w as i32 - COLUMN_X - RIGHT_SPACE).max(0) as u32;
                let page_bottom = restore_y - RESTORE_GAP as i32;

                placed.push((
                    SIDEBAR_PART,
                    Rect::new(MARGIN, list_top, NAV_WIDTH, rows.min(room)),
                ));
                placed.push((
                    HEADING_PART,
                    Rect::new(COLUMN_X, HEADING_TOP, column, HEADING_HEIGHT),
                ));
                placed.push((
                    PAGES_PART,
                    Rect::new(
                        COLUMN_X,
                        PAGE_TOP,
                        column,
                        (page_bottom - PAGE_TOP).max(0) as u32,
                    ),
                ));
            }
            SettingsLayout::Tabs => {
                let tabs_bottom = restore_y - RESTORE_GAP as i32;

                placed.push((
                    TABS_PART,
                    Rect::new(
                        MARGIN,
                        list_top,
                        w.saturating_sub(2 * MARGIN as u32),
                        (tabs_bottom - list_top).max(0) as u32,
                    ),
                ));
            }
        }

        placed
    }

    /// Returns the containers the pages are added to, one per page: the `"pages"` stack for
    /// a sidebar, or the tab view's pages.
    fn containers(&self, cache: &WidgetCache) -> Vec<WidgetId> {
        match self.layout {
            SettingsLayout::Sidebar => self
                .parts
                .get(PAGES_PART)
                .map(|stack| vec![stack; self.pages.len()])
                .unwrap_or_default(),
            SettingsLayout::Tabs => self
                .parts
                .get(TABS_PART)
                .and_then(|tabs| cache.get_as::<TabView>(tabs))
                .map(TabView::pages)
                .unwrap_or_default(),
        }
    }

    /// Adds the pages' widgets the first time the parts are synced: adds each page's controls,
    /// loads the settings into them, and keeps their values as unchanged.
    fn add_pages(&mut self, cache: &mut WidgetCache) {
        let containers = self.containers(cache);

        for (page, container) in self.pages.iter_mut().zip(containers) {
            if page.id.is_some() {
                continue;
            }

            let mut panel = Panel::new();

            panel.set_color(PANEL_COLOR);

            let id = cache.add_child(container, Box::new(panel));

            if self.layout == SettingsLayout::Tabs {
                // The tab's own page holds just this panel: make it fill the tab.
                if let Some(tab_page) = cache.get_mut(container) {
                    tab_page.set_layout(Box::new(Stack::new()));
                }
            }

            if let Some(build) = page.controls.take() {
                build(cache, id);
            }

            if let Some(load) = &page.load {
                load(cache, id);
            }

            page.saved = snapshot(cache, id);
            page.id = Some(id);
        }
    }

    /// Returns the page the sidebar or the tabs show.
    fn chosen_page(&self, cache: &WidgetCache) -> Option<usize> {
        match self.layout {
            SettingsLayout::Sidebar => self
                .parts
                .get(SIDEBAR_PART)
                .and_then(|id| cache.get_as::<Sidebar>(id))
                .and_then(Sidebar::selected),
            SettingsLayout::Tabs => self
                .parts
                .get(TABS_PART)
                .and_then(|id| cache.get_as::<TabView>(id))
                .and_then(TabView::selected_page),
        }
    }

    /// Chooses a page in the sidebar or the tabs, without an event.
    fn choose_page(&self, cache: &mut WidgetCache, index: usize) {
        match self.layout {
            SettingsLayout::Sidebar => {
                if let Some(sidebar) = self
                    .parts
                    .get(SIDEBAR_PART)
                    .and_then(|id| cache.get_as_mut::<Sidebar>(id))
                {
                    sidebar.select(index);
                }
            }
            SettingsLayout::Tabs => {
                if let Some(tabs) = self
                    .parts
                    .get(TABS_PART)
                    .and_then(|id| cache.get_as_mut::<TabView>(id))
                {
                    tabs.select_page(index);
                }
            }
        }
    }

    /// Shows the page a new search finds: the shown page while it still matches, or else the
    /// first page that does.
    fn follow_search(&mut self, cache: &mut WidgetCache) {
        let Some(query) = self
            .parts
            .get(SEARCH_PART)
            .and_then(|id| cache.get_as::<TextField>(id))
            .map(|field| field.text().trim().to_lowercase())
        else {
            return;
        };

        if query == self.query {
            return;
        }

        self.query = query;

        if self.query.is_empty() {
            return;
        }

        let current = self.pages.get(self.current);
        let found = if current.is_some_and(|page| page_matches(cache, page, &self.query)) {
            None
        } else {
            self.pages
                .iter()
                .position(|page| page_matches(cache, page, &self.query))
        };

        if let Some(index) = found {
            self.choose_page(cache, index);
        }
    }

    /// Does what Apply or Restore Defaults asked for.
    fn press(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, press: Press) {
        match press {
            Press::Apply => {
                let saved = self.write_changes(cache);

                if !saved.is_empty() {
                    self.resave(saved);
                    ctx.post(EventTarget::ApplicationOnly, Applied { id: self.get_id() });
                }
            }
            Press::RestoreDefaults => {
                let Some(page) = self.pages.get(self.current) else {
                    return;
                };

                if let (Some(defaults), Some(id)) = (&page.defaults, page.id) {
                    defaults(cache, id);
                    ctx.post(
                        EventTarget::ApplicationOnly,
                        DefaultsRestored {
                            id: self.get_id(),
                            page: self.current,
                        },
                    );
                }
            }
        }
    }

    /// Brings the page's name, Apply, and Restore Defaults in line with the pages; each part is
    /// changed only when it differs, so nothing repaints for no reason.
    fn update_parts(&self, cache: &mut WidgetCache) {
        let name = self
            .pages
            .get(self.current)
            .map(|page| page.name.clone())
            .unwrap_or_default();

        if let Some(heading) = self
            .parts
            .get(HEADING_PART)
            .and_then(|id| cache.get_as_mut::<Text>(id))
            && heading.get_text() != name
        {
            heading.set_text(name);
        }

        let changed = !self.changed_pages(cache).is_empty();
        let restorable = self
            .pages
            .get(self.current)
            .is_some_and(|page| page.defaults.is_some());

        for (part, enabled) in [(APPLY_PART, changed), (RESTORE_PART, restorable)] {
            if let Some(button) = self.parts.get(part).and_then(|id| cache.get_mut(id))
                && button.is_enabled() != enabled
            {
                button.set_enabled(enabled);
            }
        }
    }
}

impl Widget for SettingsDialog {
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

    /// Describes the dialog to a screen reader: its title, and the page that shows.
    ///
    /// # Returns
    ///
    /// The dialog's role, name, and description.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Dialog).with_name(&self.title);

        if let Some(page) = self.pages.get(self.current) {
            info.description = page.name.clone();
        }

        info
    }

    /// Fills the dialog and draws its one-pixel border.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the dialog.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.style().background.unwrap_or(self.get_color()));
        paint::border(p, self.get_size(), Color::BLACK, 1);
    }

    /// Asks the dialog to look at the pages again when something on them changes, such as a
    /// check box clicked, so Apply follows the changes.
    fn descendant_changed(&mut self) {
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

impl Composite for SettingsDialog {
    /// Creates the parts, in the order Tab visits them: the search field, the categories, the
    /// page, Restore Defaults, then Apply, Cancel, and OK.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut title = BoxedLabel::new(self.title.clone()).border_color(Color::BLACK);

        title.set_color(Color::WHITE);
        parts.add(TITLE_PART, title);

        if self.search {
            parts.add(SEARCH_PART, TextField::new().placeholder("Search settings"));
        }

        match self.layout {
            SettingsLayout::Sidebar => {
                parts.add(
                    SIDEBAR_PART,
                    Sidebar::new(self.pages.iter().map(|page| SidebarItem::new(&page.name))),
                );

                let mut heading =
                    Text::new(String::new()).font(Font::new("", HEADING_SIZE, FontStyle::NORMAL));

                heading.set_color(self.get_color());
                parts.add(HEADING_PART, heading);

                let mut pages = Panel::new();

                pages.set_color(self.get_color());
                pages.set_layout(Box::new(Stack::new()));
                parts.add(PAGES_PART, pages);
            }
            SettingsLayout::Tabs => {
                let tabs = self
                    .pages
                    .iter()
                    .fold(TabView::new(), |tabs, page| tabs.with_page(&page.name));

                parts.add(TABS_PART, tabs);
            }
        }

        parts.add(RESTORE_PART, Button::new("Restore Defaults"));
        parts.add(APPLY_PART, Button::new("Apply"));
        parts.add(
            CANCEL_PART,
            Button::new(strings::text(strings::CANCEL))
                .cancel_action()
                .dismisses_dialog(),
        );
        parts.add(
            OK_PART,
            Button::new(strings::text(strings::OK))
                .default_action()
                .dismisses_dialog(),
        );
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

    /// Adds the pages the first time, shows the page a new search finds, follows the sidebar
    /// or the tabs, does what Apply or Restore Defaults asked for, brings the other parts in
    /// line, and centers a dialog that [`SettingsDialog::open`] added.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts and the window's root.
    /// * `ctx` - Posts [`Applied`] and [`DefaultsRestored`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        self.add_pages(cache);
        self.follow_search(cache);

        if let Some(index) = self.chosen_page(cache) {
            self.current = index.min(self.pages.len().saturating_sub(1));
        }

        if let Some(stack) = self.parts.get(PAGES_PART)
            && !self.pages.is_empty()
            && cache.current(stack) != Some(self.current)
        {
            let _ = cache.set_current(stack, self.current);
        }

        if let Some(press) = self.pending.take() {
            self.press(cache, ctx, press);
        }

        self.update_parts(cache);

        if self.centered
            && let Some(root) = cache.get(ROOT_WIDGET_ID)
        {
            let window = root.get_size();
            let wanted = self.get_size();
            let origin = point(
                (window.w.saturating_sub(wanted.w) / 2) as i32,
                (window.h.saturating_sub(wanted.h) / 2) as i32,
            );

            if self.get_origin() != origin {
                self.set_origin(origin);
            }
        }
    }

    /// Mirrors the parts in a right-to-left dialog: the sidebar goes to the right, and the
    /// buttons come in reverse order.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the title bar on top, the search field and the sidebar (or the tabs) on the left,
    /// the page's name and the page beside them, Restore Defaults under the page, and the
    /// buttons at the lower right.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        self.arrangement()
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Asks for what Apply or Restore Defaults stands for, done when the parts are next synced,
    /// where the pages can be read; any other part's event (a search typed, a category chosen)
    /// asks for the parts to be synced too.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused; the press posts its event when it is done.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some(APPLY_PART), Event::Clicked { .. }) => self.pending = Some(Press::Apply),
            (Some(RESTORE_PART), Event::Clicked { .. }) => {
                self.pending = Some(Press::RestoreDefaults);
            }
            _ => {}
        }

        self.request_arrange_parts();
    }
}

/// Callbacks for settings dialogs, registered by dialog ID.  The outcome goes to the closure
/// given to [`SettingsDialog::open`].
pub trait SettingsDialogCallbacks<S> {
    /// Registers a callback that runs each time OK or Apply writes changes, such as to put the
    /// new settings into effect or save them to a file.
    ///
    /// # Arguments
    ///
    /// * `id` - The dialog.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the dialog's ID.
    fn on_apply<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;

    /// Registers a callback that runs each time Restore Defaults puts the default values on a
    /// page.
    ///
    /// # Arguments
    ///
    /// * `id` - The dialog.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the dialog's ID, and
    ///   the index of the page.
    fn on_restore_defaults<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;
}

impl<S: 'static> SettingsDialogCallbacks<S> for Engine<S> {
    /// See [`SettingsDialogCallbacks::on_apply`].
    ///
    /// # Arguments
    ///
    /// * `id` - The dialog.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the dialog's ID.
    fn on_apply<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<Applied, _>(move |state, ui, _source, applied| {
            if applied.id == id {
                callback(state, ui, id);
            }
        });
    }

    /// See [`SettingsDialogCallbacks::on_restore_defaults`].
    ///
    /// # Arguments
    ///
    /// * `id` - The dialog.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the dialog's ID, and
    ///   the index of the page.
    fn on_restore_defaults<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<DefaultsRestored, _>(move |state, ui, _source, restored| {
            if restored.id == id {
                callback(state, ui, id, restored.page);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialog(pages: usize) -> SettingsDialog {
        SettingsDialog::new(
            (0..pages)
                .map(|index| SettingsPage::new(format!("Page {index}")))
                .collect(),
        )
    }

    fn rect(dialog: &SettingsDialog, name: &str) -> Option<Rect> {
        dialog
            .arrangement()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, rect)| rect)
    }

    #[test]
    fn the_parts_sit_where_the_mockup_draws_them() {
        let dialog = dialog(4);

        assert_eq!(rect(&dialog, "title"), Some(Rect::new(0, 0, 520, 24)));
        assert_eq!(rect(&dialog, "search"), Some(Rect::new(8, 32, 150, 24)));
        assert_eq!(rect(&dialog, "sidebar"), Some(Rect::new(8, 60, 150, 92)));
        assert_eq!(rect(&dialog, "heading"), Some(Rect::new(172, 34, 332, 22)));
        assert_eq!(rect(&dialog, "pages"), Some(Rect::new(172, 66, 332, 92)));
        assert_eq!(rect(&dialog, "restore"), Some(Rect::new(172, 164, 140, 24)));
        assert_eq!(rect(&dialog, "apply"), Some(Rect::new(242, 222, 80, 26)));
        assert_eq!(rect(&dialog, "cancel"), Some(Rect::new(330, 222, 80, 26)));
        assert_eq!(
            rect(&dialog, "ok"),
            Some(default_button_bounds(Rect::new(418, 222, 80, 26)))
        );
        assert_eq!(rect(&dialog, "tabs"), None);
    }

    #[test]
    fn a_long_sidebar_stops_above_the_buttons() {
        let dialog = dialog(40);

        assert_eq!(rect(&dialog, "sidebar"), Some(Rect::new(8, 60, 150, 150)));
    }

    #[test]
    fn without_search_the_sidebar_moves_up() {
        let dialog = dialog(2).search(false);

        assert_eq!(rect(&dialog, "search"), None);
        assert_eq!(rect(&dialog, "sidebar"), Some(Rect::new(8, 32, 150, 48)));
    }

    #[test]
    fn tabs_take_the_width_of_the_dialog() {
        let dialog = dialog(3).layout(SettingsLayout::Tabs);

        assert_eq!(rect(&dialog, "sidebar"), None);
        assert_eq!(rect(&dialog, "heading"), None);
        assert_eq!(rect(&dialog, "pages"), None);
        assert_eq!(rect(&dialog, "tabs"), Some(Rect::new(8, 60, 504, 98)));
        assert_eq!(rect(&dialog, "restore"), Some(Rect::new(8, 164, 140, 24)));
    }
}
