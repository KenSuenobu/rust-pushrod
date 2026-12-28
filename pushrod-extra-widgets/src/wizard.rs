// Wizard Widget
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

//! # Wizard
//!
//! A step-by-step assistant: a modal dialog that asks a few questions in order, one page at a
//! time, for a setup, an import, or an export.
//!
//! ```text
//!  +--------------------- Import Contacts ----------------------+
//!  |               |  Map fields                                |
//!  | v Choose file |  Name      [Full name      v]              |
//!  |   Map fields  |  E-mail    [Email          v]              |
//!  |   Review      |                                            |
//!  |   Finish      |                                            |
//!  |               |        [ Back ] [[ Next ]] [ Cancel ]      |
//!  +------------------------------------------------------------+
//! ```
//!
//! Each [`WizardPage`] has a step name (shown in the step list), a title (shown above the
//! page), and the page itself: any widget, usually a `Panel` holding the page's controls.  The
//! pages sit in a container with a [`Stack`] layout, so only the current one shows and the
//! others keep what was typed in them.
//!
//! * The **step list** on the left shows every step: the current one bold, the ones completed
//!   checked, and the rest gray.  [`Wizard::step_list`] turns it off.
//! * **Back** returns to the page the user came from; it is disabled on the first page.
//! * **Next** goes on to the next page.  It is disabled while the page is not complete, as its
//!   [`WizardPage::is_complete`] check says; a page without one is always complete.  A page can
//!   skip ahead with [`WizardPage::next_page`], so a page shows only when it applies.
//! * **Finish** takes the place of Next on the last page, and closes the wizard.  The last page
//!   can be a summary of what is about to happen, or the last question: the wizard treats it
//!   the same way.
//! * **Cancel**, or **Escape**, closes the wizard at any time.  **Return** presses Next, or
//!   Finish on the last page, while it is enabled.
//!
//! [`Wizard::open`] adds the wizard to the window, centers it, opens it as a modal dialog
//! ([`Ui::open_modal`]), and calls the completion closure with a [`WizardOutcome`] when Finish or
//! Cancel closes it.  A wizard made from a form file is opened with [`Ui::open_modal`]; its
//! closure finds the outcome with [`Wizard::outcome`].
//!
//! | Event (custom payload) | When | Callback |
//! |---|---|---|
//! | [`PageChanged`] `{ id, index }` | Back or Next shows another page | [`WizardCallbacks::on_page_change`] |
//! | (completion) | Finish or Cancel | the closure given to [`Wizard::open`], with [`WizardOutcome::Finished`] or [`WizardOutcome::Cancelled`] |
//!
//! The page container also emits the engine's `PageChanged` engine event with each switch.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Page0
//!     Page0 --> PageN: Next, when complete (PageChanged)
//!     PageN --> Page0: Back (PageChanged)
//!     PageN --> LastPage: Next, or next_page skips ahead (PageChanged)
//!     LastPage --> [*]: Finish (finished)
//!     Page0 --> [*]: Cancel or Escape (cancelled)
//!     PageN --> [*]: Cancel or Escape (cancelled)
//!     LastPage --> [*]: Cancel or Escape (cancelled)
//! ```
//!
//! The parts are widgets named `"title"`, `"steps"`, `"heading"`, `"pages"`, `"back"`,
//! `"next"`, `"finish"`, and `"cancel"`; get one with `cache.part(wizard, "next")` to restyle
//! it.  A wizard without a step list has no `"steps"` part.  The pages are the children of
//! `"pages"`; [`Wizard::page`] returns one.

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
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::registry::{EventInfo, PayloadField};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::strings;
use pushrod_widgets::text::Text;

/// The dialog's background color, behind the page.
const PANEL_COLOR: Color = Color::RGB(236, 236, 236);

/// The size of a wizard before the application sizes it, in pixels.
const DEFAULT_WIDTH: u32 = 500;
const DEFAULT_HEIGHT: u32 = 230;

/// The title bar's height, in pixels.
const TITLE_HEIGHT: u32 = 24;

/// The step list's width, in pixels.
const STEPS_WIDTH: u32 = 150;

/// The space around the page and its title, in pixels.
const MARGIN: i32 = 16;

/// The page title's top and height, in pixels.
const HEADING_TOP: i32 = 36;
const HEADING_HEIGHT: u32 = 22;

/// Where the page starts, in pixels from the wizard's top.
const PAGE_TOP: i32 = 66;

/// The space between the bottom of the page and the bottom of the wizard, which holds the
/// buttons, in pixels.
const BUTTON_AREA: u32 = 50;

/// The buttons' widths, height, the gap between two, and the space at the right, in pixels.
const BUTTON_WIDTH: u32 = 80;
const NEXT_WIDTH: u32 = 90;
const BUTTON_HEIGHT: u32 = 26;
const BUTTON_GAP: i32 = 10;
const RIGHT_MARGIN: i32 = 20;

/// The space between the buttons and the bottom of the wizard, in pixels.
const BUTTON_BOTTOM: u32 = 14;

/// The height of one step in the step list, where the first starts, and where the check mark
/// and the step's name start, in pixels.
const STEP_HEIGHT: u32 = 26;
const STEP_TOP: i32 = 10;
const CHECK_X: i32 = 12;
const STEP_X: i32 = 32;

/// The color of a step not reached yet.
const UPCOMING: Color = Color::GRAY;

/// The events a wizard emits, for the registry.
pub const WIZARD_EVENTS: &[EventInfo] = &[EventInfo::new(
    "PageChanged",
    "Back or Next showed another page of the wizard.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("index", "usize"),
    ],
)
.default_event()
.with_callback("on_page_change")];

/// Payload of the custom event posted when Back or Next shows another page of a [`Wizard`].
/// Receive it with [`WizardCallbacks::on_page_change`], or with
/// `Engine::on_custom::<PageChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageChanged {
    /// The wizard.
    pub id: WidgetId,
    /// The page that shows now, counted from zero in the order the pages were given.
    pub index: usize,
}

/// How a [`Wizard`] was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardOutcome {
    /// Finish was pressed on the last page: do what the wizard was for.
    Finished,
    /// Cancel or Escape closed the wizard: change nothing.
    Cancelled,
}

/// A page's completion check: given the cache and the page, says whether Next may go on.
type CompleteCheck = Box<dyn Fn(&WidgetCache, WidgetId) -> bool>;

/// A page's skip rule: given the cache and the page, says which page comes next.
type NextPage = Box<dyn Fn(&WidgetCache, WidgetId) -> Option<usize>>;

/// One page of a [`Wizard`]: its step name, its title, the widget that shows its controls, and
/// optionally a completion check and a rule for which page comes next.
pub struct WizardPage {
    step: String,
    title: String,
    /// The page's widget, until the wizard adds it to the window.
    content: Option<Box<dyn Widget>>,
    /// The page's widget, once the wizard has added it.
    id: Option<WidgetId>,
    is_complete: Option<CompleteCheck>,
    next_page: Option<NextPage>,
}

impl fmt::Debug for WizardPage {
    /// Formats the page; its widget and its closures are shown only by whether they are there.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The result of the formatting.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WizardPage")
            .field("step", &self.step)
            .field("title", &self.title)
            .field("id", &self.id)
            .field("is_complete", &self.is_complete.is_some())
            .field("next_page", &self.next_page.is_some())
            .finish_non_exhaustive()
    }
}

impl WizardPage {
    /// Creates a page that is always complete and is followed by the next one.
    ///
    /// # Arguments
    ///
    /// * `step` - The page's name in the step list, such as `"Choose file"`.
    /// * `title` - The line above the page, such as `"Choose a file"`.
    /// * `content` - The page's controls: any widget, usually a `Panel` with children.  It fills
    ///   the area under the title.
    ///
    /// # Returns
    ///
    /// The new page.
    pub fn new(
        step: impl Into<String>,
        title: impl Into<String>,
        content: Box<dyn Widget>,
    ) -> Self {
        Self {
            step: step.into(),
            title: title.into(),
            content: Some(content),
            id: None,
            is_complete: None,
            next_page: None,
        }
    }

    /// Keeps Next (or Finish) disabled until the page is complete, such as until a file is
    /// chosen.  The wizard asks again each time something on the page changes.
    ///
    /// # Arguments
    ///
    /// * `check` - Gets the window's widgets and the page's widget ID, and returns `true` once
    ///   the page is complete.  Find the page's controls with `cache.children_of(page)`.
    ///
    /// # Returns
    ///
    /// The page, for chaining.
    #[must_use]
    pub fn is_complete(mut self, check: impl Fn(&WidgetCache, WidgetId) -> bool + 'static) -> Self {
        self.is_complete = Some(Box::new(check));
        self
    }

    /// Picks the page Next goes to, to skip pages that do not apply, such as a page of
    /// options for a kind of file the user did not choose.  Back returns along the way taken,
    /// so skipped pages are skipped going back too.
    ///
    /// # Arguments
    ///
    /// * `rule` - Gets the window's widgets and the page's widget ID when Next is pressed, and
    ///   returns the index of the page to go to, or `None` for the page after this one.  An
    ///   index that is not after this page, or past the last page, also means the page after
    ///   this one.
    ///
    /// # Returns
    ///
    /// The page, for chaining.
    #[must_use]
    pub fn next_page(
        mut self,
        rule: impl Fn(&WidgetCache, WidgetId) -> Option<usize> + 'static,
    ) -> Self {
        self.next_page = Some(Box::new(rule));
        self
    }
}

/// A move asked for by Back or Next, made when the parts are next brought up to date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    Back,
    Next,
}

/// A step-by-step assistant: pages shown one at a time in a modal dialog, with a step list and
/// Back, Next, Finish, and Cancel.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_extra_widgets::wizard::{Wizard, WizardOutcome, WizardPage};
/// use pushrod_widgets::panel::Panel;
/// use pushrod_widgets::text_field::TextField;
///
/// let mut engine: Engine<bool> = Engine::new(size(640, 480), 30);
///
/// engine.on_start(|_, ui| {
///     // Next stays disabled until something is typed in the page's field.
///     let file = WizardPage::new(
///         "Choose file",
///         "Choose a file",
///         Box::new(TextField::new().size(240, 24)),
///     )
///     .is_complete(|cache, page| {
///         cache
///             .get_as::<TextField>(page)
///             .is_some_and(|field| !field.text().is_empty())
///     });
///
///     Wizard::new(vec![
///         file,
///         WizardPage::new("Finish", "Ready to import", Box::new(Panel::new())),
///     ])
///     .title("Import Contacts")
///     .open(ui, |imported, _ui, outcome| {
///         *imported = outcome == WizardOutcome::Finished;
///     });
/// });
/// ```
#[derive(Debug)]
pub struct Wizard {
    core: WidgetCore,
    parts: PartList,
    title: String,
    pages: Vec<WizardPage>,
    /// The page that shows.
    current: usize,
    /// The pages left with Next, in order, so Back can return along the same way.
    history: Vec<usize>,
    step_list: bool,
    /// What Back or Next asked for, made in `sync_parts`.
    pending: Option<Move>,
    /// Whether [`Wizard::open`] added it, so it centers itself in the window.
    centered: bool,
}

impl Wizard {
    /// Creates a wizard with its pages, a step list, and an empty title.  The first page shows
    /// first.
    ///
    /// # Arguments
    ///
    /// * `pages` - The pages, in the order Next visits them.  The last one has Finish.
    ///
    /// # Returns
    ///
    /// The new wizard, 500 by 230 pixels.
    pub fn new(pages: Vec<WizardPage>) -> Self {
        let mut wizard = Self {
            core: WidgetCore::new(point(0, 0), size(DEFAULT_WIDTH, DEFAULT_HEIGHT)),
            parts: PartList::new(),
            title: String::new(),
            pages,
            current: 0,
            history: Vec::new(),
            step_list: true,
            pending: None,
            centered: false,
        };

        wizard.set_color(PANEL_COLOR);
        wizard
    }

    /// Sets the text of the title bar, such as `"Import Contacts"`.
    ///
    /// # Arguments
    ///
    /// * `title` - The title.
    ///
    /// # Returns
    ///
    /// The wizard, for chaining.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Shows or hides the step list on the left.  It shows unless turned off; without it the
    /// page takes the whole width.
    ///
    /// # Arguments
    ///
    /// * `shown` - `false` for no step list.
    ///
    /// # Returns
    ///
    /// The wizard, for chaining.
    #[must_use]
    pub fn step_list(mut self, shown: bool) -> Self {
        self.step_list = shown;
        self
    }

    /// Sets the wizard's width and height.  The page gets what is left after the title bar,
    /// the page title, the buttons, and the step list.
    ///
    /// # Arguments
    ///
    /// * `width` - The width in pixels.
    /// * `height` - The height in pixels.
    ///
    /// # Returns
    ///
    /// The wizard, for chaining.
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

    /// Returns a page's widget, to read what the user entered on it or to fill a summary page
    /// before it shows.
    ///
    /// # Arguments
    ///
    /// * `index` - The page, counted from zero.
    ///
    /// # Returns
    ///
    /// The widget given to [`WizardPage::new`], or `None` for a page the wizard does not have,
    /// or before the wizard has been added to a window (which adds the pages too).
    pub fn page(&self, index: usize) -> Option<WidgetId> {
        self.pages.get(index).and_then(|page| page.id)
    }

    /// Returns how a wizard the application opened itself (one made from a form file, opened
    /// with `Ui::open_modal`) was closed.
    ///
    /// # Arguments
    ///
    /// * `dismissed_by` - The widget `Ui::open_modal`'s closure received.
    ///
    /// # Returns
    ///
    /// [`WizardOutcome::Finished`] for Finish, [`WizardOutcome::Cancelled`] for Cancel, or
    /// `None` if that widget is neither.
    pub fn outcome(&self, dismissed_by: WidgetId) -> Option<WizardOutcome> {
        if self.parts.get("finish") == Some(dismissed_by) {
            Some(WizardOutcome::Finished)
        } else if self.parts.get("cancel") == Some(dismissed_by) {
            Some(WizardOutcome::Cancelled)
        } else {
            None
        }
    }

    /// Adds the wizard to the window, centers it, and opens it as a modal dialog.  Finish or
    /// Cancel closes it and removes it from the window.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `completion` - Runs once with the application state, a [`Ui`], and the outcome.  Read
    ///   the pages before it returns: the wizard is gone after.  It does not run if the wizard
    ///   is removed another way.
    ///
    /// # Returns
    ///
    /// The wizard's `Widget` ID.
    pub fn open<S, F>(mut self, ui: &mut Ui<S>, completion: F) -> WidgetId
    where
        F: FnOnce(&mut S, &mut Ui<S>, WizardOutcome) + 'static,
    {
        self.centered = true;

        let id = ui.widgets().add_child(ROOT_WIDGET_ID, Box::new(self));
        let opened = ui.open_modal(id, move |state, ui, dismissed_by| {
            let outcome = ui
                .widgets()
                .get_as::<Wizard>(id)
                .and_then(|wizard| wizard.outcome(dismissed_by));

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

    /// Returns whether the page that shows is the last one.
    fn on_last_page(&self) -> bool {
        self.current + 1 >= self.pages.len()
    }

    /// Returns the page Next goes to from the current one: the one its rule picks, if that is
    /// after it and exists, or the one after it.
    fn next_target(&self, cache: &WidgetCache) -> usize {
        let following = self.current + 1;
        let Some(page) = self.pages.get(self.current) else {
            return following;
        };

        page.next_page
            .as_ref()
            .zip(page.id)
            .and_then(|(rule, id)| rule(cache, id))
            .filter(|&target| target > self.current && target < self.pages.len())
            .unwrap_or(following)
    }

    /// Returns whether the current page is complete, by its check.
    fn page_complete(&self, cache: &WidgetCache) -> bool {
        self.pages
            .get(self.current)
            .is_none_or(|page| match (page.is_complete.as_ref(), page.id) {
                (Some(check), Some(id)) => check(cache, id),
                _ => true,
            })
    }

    /// Makes the move Back or Next asked for, if it can be made.
    ///
    /// # Returns
    ///
    /// `true` if another page shows now.
    fn make_move(&mut self, cache: &WidgetCache, step: Move) -> bool {
        match step {
            Move::Back => match self.history.pop() {
                Some(previous) => {
                    self.current = previous;
                    true
                }
                None => false,
            },
            Move::Next => {
                if self.on_last_page() || !self.page_complete(cache) {
                    return false;
                }

                let target = self.next_target(cache);

                self.history.push(self.current);
                self.current = target;
                true
            }
        }
    }

    /// Places every part.
    ///
    /// # Returns
    ///
    /// Each part's name and rectangle.
    fn arrangement(&self) -> Vec<(&'static str, Rect)> {
        let Rect { w, h, .. } = Rect::new(0, 0, self.get_size().w, self.get_size().h);
        let left = if self.step_list {
            STEPS_WIDTH as i32 + MARGIN
        } else {
            MARGIN
        };
        let column = (w as i32 - left - MARGIN).max(0) as u32;
        let buttons = h.saturating_sub(BUTTON_BOTTOM + BUTTON_HEIGHT) as i32;
        let cancel = w as i32 - RIGHT_MARGIN - BUTTON_WIDTH as i32;
        let next = cancel - BUTTON_GAP - NEXT_WIDTH as i32;
        let back = next - BUTTON_GAP - BUTTON_WIDTH as i32;
        let next_face = default_button_bounds(Rect::new(next, buttons, NEXT_WIDTH, BUTTON_HEIGHT));
        let mut placed = vec![
            ("title", Rect::new(0, 0, w, TITLE_HEIGHT)),
            (
                "heading",
                Rect::new(left, HEADING_TOP, column, HEADING_HEIGHT),
            ),
            (
                "pages",
                Rect::new(
                    left,
                    PAGE_TOP,
                    column,
                    h.saturating_sub(PAGE_TOP as u32 + BUTTON_AREA),
                ),
            ),
            (
                "back",
                Rect::new(back, buttons, BUTTON_WIDTH, BUTTON_HEIGHT),
            ),
            ("next", next_face),
            ("finish", next_face),
            (
                "cancel",
                Rect::new(cancel, buttons, BUTTON_WIDTH, BUTTON_HEIGHT),
            ),
        ];

        if self.step_list {
            // Under the title bar's own bottom line, so the two make a heavier line over the
            // steps, as in the mockup.
            placed.push((
                "steps",
                Rect::new(
                    0,
                    TITLE_HEIGHT as i32,
                    STEPS_WIDTH,
                    h.saturating_sub(TITLE_HEIGHT),
                ),
            ));
        }

        placed
    }

    /// Adds the pages' widgets to the page container, the first time the parts are synced.
    fn add_pages(&mut self, cache: &mut WidgetCache) {
        let Some(container) = self.parts.get("pages") else {
            return;
        };

        for page in &mut self.pages {
            if let Some(content) = page.content.take() {
                page.id = Some(cache.add_child(container, content));
            }
        }
    }

    /// Brings the step list, the page title, and the buttons in line with the page that
    /// shows; each part is changed only when it differs, so nothing repaints for no reason.
    fn update_parts(&self, cache: &mut WidgetCache, complete: bool) {
        let last = self.on_last_page();
        let title = self
            .pages
            .get(self.current)
            .map(|page| page.title.clone())
            .unwrap_or_default();

        if let Some(heading) = self
            .parts
            .get("heading")
            .and_then(|id| cache.get_as_mut::<Text>(id))
            && heading.get_text() != title
        {
            heading.set_text(title);
        }

        if let Some(steps) = self
            .parts
            .get("steps")
            .and_then(|id| cache.get_as_mut::<StepList>(id))
        {
            let done = (0..self.pages.len())
                .map(|index| self.history.contains(&index))
                .collect();

            steps.update(self.current, done);
        }

        for (name, hidden, enabled) in [
            ("back", false, !self.history.is_empty()),
            ("next", last, complete),
            ("finish", !last, complete),
        ] {
            if let Some(button) = self.parts.get(name).and_then(|id| cache.get_mut(id)) {
                if button.is_hidden() != hidden {
                    button.set_hidden(hidden);
                    button.set_invalidated(true);
                }

                if button.is_enabled() != enabled {
                    button.set_enabled(enabled);
                }
            }
        }
    }

    /// Takes the focus off a widget that no longer shows, such as a control on the page that
    /// was left, or Next once Finish takes its place.
    fn drop_hidden_focus(&self, cache: &mut WidgetCache) {
        let Some(focused) = cache.focused() else {
            return;
        };
        let mut id = focused;

        // The wizard itself is out of the cache while its parts are synced: stop there.
        while id != self.get_id() && id != ROOT_WIDGET_ID {
            let Some(widget) = cache.get(id) else {
                return;
            };

            if widget.is_hidden() {
                cache.clear_focus();
                return;
            }

            id = widget.get_parent();
        }
    }
}

impl Widget for Wizard {
    /// Returns the wizard's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the wizard's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the wizard to a screen reader: its title, and the step it is on.
    ///
    /// # Returns
    ///
    /// The wizard's role, name, and description.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Dialog).with_name(&self.title);

        if let Some(page) = self.pages.get(self.current) {
            info.description = format!(
                "Step {} of {}: {}",
                self.current + 1,
                self.pages.len(),
                page.title
            );
        }

        info
    }

    /// Fills the wizard and draws its one-pixel border.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the wizard.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.style().background.unwrap_or(self.get_color()));
        paint::border(p, self.get_size(), Color::BLACK, 1);
    }

    /// Asks the wizard to check the page again when something on it changes, such as text
    /// typed into a field, so Next follows the page's completion check.
    fn descendant_changed(&mut self) {
        self.request_arrange_parts();
    }

    /// Returns the wizard as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the wizard as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Wizard {
    /// Creates the parts, in the order Tab visits them: the pages, then the buttons.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut title = BoxedLabel::new(self.title.clone()).border_color(Color::BLACK);

        title.set_color(Color::WHITE);
        parts.add("title", title);

        if self.step_list {
            parts.add(
                "steps",
                StepList::new(self.pages.iter().map(|page| page.step.clone()).collect()),
            );
        }

        let mut heading = Text::new(String::new()).font(Font::new("", 16, FontStyle::NORMAL));

        heading.set_color(self.get_color());
        parts.add("heading", heading);

        let mut pages = Panel::new();

        pages.set_color(self.get_color());
        pages.set_layout(Box::new(Stack::new()));
        parts.add("pages", pages);

        parts.add("back", Button::new("Back"));
        parts.add("next", Button::new("Next").default_action());

        let mut finish = Button::new("Finish").default_action().dismisses_dialog();

        finish.set_hidden(true);
        parts.add("finish", finish);
        parts.add(
            "cancel",
            Button::new(strings::text(strings::CANCEL))
                .cancel_action()
                .dismisses_dialog(),
        );
    }

    /// Returns the wizard's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the wizard's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Adds the pages the first time, makes the move Back or Next asked for, shows the current
    /// page, asks it whether it is complete, brings the other parts in line, and centers a
    /// wizard that [`Wizard::open`] added.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts and the window's root.
    /// * `ctx` - Posts [`PageChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        self.add_pages(cache);

        let moved = self
            .pending
            .take()
            .is_some_and(|step| self.make_move(cache, step));

        if let Some(container) = self.parts.get("pages")
            && !self.pages.is_empty()
            && cache.current(container) != Some(self.current)
        {
            let _ = cache.set_current(container, self.current);
        }

        if moved {
            ctx.post(
                EventTarget::ApplicationOnly,
                PageChanged {
                    id: self.get_id(),
                    index: self.current,
                },
            );
        }

        let complete = self.page_complete(cache);

        self.update_parts(cache, complete);
        self.drop_hidden_focus(cache);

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

    /// Mirrors the parts in a right-to-left wizard: the step list goes to the right, and the
    /// buttons come in reverse order.
    ///
    /// # Returns
    ///
    /// `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Places the title bar on top, the step list on the left, the page title and the page
    /// beside it, and the buttons at the lower right.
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

    /// Asks for the move Back or Next stands for; it is made when the parts are next synced,
    /// where the pages can be asked whether they are complete.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused; the move posts its event when it is made.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        let step = match (self.parts.name_of(part), event) {
            (Some("back"), Event::Clicked { .. }) => Move::Back,
            (Some("next"), Event::Clicked { .. }) => Move::Next,
            _ => return,
        };

        self.pending = Some(step);
        self.request_arrange_parts();
    }
}

/// The step list: every step's name, the current one bold, the ones completed checked.
#[derive(Debug)]
struct StepList {
    core: WidgetCore,
    steps: Vec<String>,
    current: usize,
    /// Whether each step is completed: left with Next and not returned to.
    done: Vec<bool>,
}

impl StepList {
    /// Creates the list with the steps' names, on the first step.
    fn new(steps: Vec<String>) -> Self {
        let done = vec![false; steps.len()];
        let mut list = Self {
            core: WidgetCore::new(point(0, 0), size(STEPS_WIDTH, 0)),
            steps,
            current: 0,
            done,
        };

        list.set_color(Color::WHITE);
        list
    }

    /// Shows another current step or other completed steps, repainting only on a change.
    fn update(&mut self, current: usize, done: Vec<bool>) {
        if self.current != current || self.done != done {
            self.current = current;
            self.done = done;
            self.set_invalidated(true);
        }
    }
}

impl Widget for StepList {
    /// Returns the list's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the list's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the list to a screen reader: which step of how many is current.
    ///
    /// # Returns
    ///
    /// The list's role, name, and description.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Group).with_name("Steps");

        if let Some(step) = self.steps.get(self.current) {
            info.description = format!("Step {} of {}: {step}", self.current + 1, self.steps.len());
        }

        info
    }

    /// Draws the white list with its border, and each step: bold if current, checked if
    /// completed, gray if not reached yet.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the list.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let width = self.get_size().w;
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };
        let flip = |x: i32| {
            if self.is_rtl() {
                width as i32 - 1 - x
            } else {
                x
            }
        };

        paint::fill(p, style.background.unwrap_or(self.get_color()));
        paint::border(
            p,
            self.get_size(),
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(1),
        );

        let ink = style.foreground.unwrap_or(Color::BLACK);

        for (index, step) in self.steps.iter().enumerate() {
            let top = STEP_TOP + (index as u32 * STEP_HEIGHT) as i32;
            let done = self.done.get(index).copied().unwrap_or(false);
            let (color, weight) = if index == self.current {
                (ink, FontStyle::BOLD)
            } else if done {
                (ink, FontStyle::NORMAL)
            } else {
                (UPCOMING, FontStyle::NORMAL)
            };

            if done {
                // A short stroke down and a long stroke up, two pixels thick.
                for offset in 0..2 {
                    p.line(
                        point(flip(CHECK_X), top + 13 + offset),
                        point(flip(CHECK_X + 4), top + 17 + offset),
                        ink,
                    );
                    p.line(
                        point(flip(CHECK_X + 4), top + 17 + offset),
                        point(flip(CHECK_X + 12), top + 7 + offset),
                        ink,
                    );
                }
            }

            if width as i32 > STEP_X + 4 {
                let font = TextStyle::new(Font::new("", 13, weight), color, TextJustify::Left);

                paint::text(
                    p,
                    place(Rect::new(
                        STEP_X,
                        top,
                        width - STEP_X as u32 - 4,
                        STEP_HEIGHT,
                    )),
                    &font,
                    color,
                    step,
                    Truncate::End,
                );
            }
        }
    }
}

/// Callbacks for wizards, registered by wizard ID.  The outcome goes to the closure given to
/// [`Wizard::open`].
pub trait WizardCallbacks<S> {
    /// Registers a callback that runs each time Back or Next shows another page of a wizard,
    /// such as to fill a summary page before it shows.
    ///
    /// # Arguments
    ///
    /// * `id` - The wizard.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the wizard's ID, and
    ///   the index of the page that shows now.
    fn on_page_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;
}

impl<S: 'static> WizardCallbacks<S> for Engine<S> {
    /// See [`WizardCallbacks::on_page_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The wizard.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the wizard's ID, and
    ///   the index of the page that shows now.
    fn on_page_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<PageChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.index);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wizard(steps: usize) -> Wizard {
        Wizard::new(
            (0..steps)
                .map(|index| WizardPage::new(format!("Step {index}"), "", Box::new(Panel::new())))
                .collect(),
        )
    }

    #[test]
    fn the_parts_sit_where_the_mockup_draws_them() {
        let wizard = wizard(4);
        let placed = wizard.arrangement();
        let rect = |name: &str| placed.iter().find(|(n, _)| *n == name).unwrap().1;

        assert_eq!(rect("title"), Rect::new(0, 0, 500, 24));
        assert_eq!(rect("steps"), Rect::new(0, 24, 150, 206));
        assert_eq!(rect("heading"), Rect::new(166, 36, 318, 22));
        assert_eq!(rect("pages"), Rect::new(166, 66, 318, 114));
        assert_eq!(rect("back"), Rect::new(210, 190, 80, 26));
        assert_eq!(
            rect("next"),
            default_button_bounds(Rect::new(300, 190, 90, 26))
        );
        assert_eq!(rect("finish"), rect("next"));
        assert_eq!(rect("cancel"), Rect::new(400, 190, 80, 26));
    }

    #[test]
    fn without_a_step_list_the_page_takes_the_width() {
        let wizard = wizard(2).step_list(false);
        let placed = wizard.arrangement();
        let rect = |name: &str| placed.iter().find(|(n, _)| *n == name).map(|p| p.1);

        assert_eq!(rect("steps"), None);
        assert_eq!(rect("pages"), Some(Rect::new(16, 66, 468, 114)));
    }

    #[test]
    fn next_stops_at_the_last_page_and_back_retraces_the_way() {
        let cache = WidgetCache::new();
        let mut wizard = wizard(3);

        assert!(wizard.make_move(&cache, Move::Next));
        assert!(wizard.make_move(&cache, Move::Next));
        assert_eq!(wizard.current_page(), 2);
        assert!(!wizard.make_move(&cache, Move::Next));
        assert!(wizard.make_move(&cache, Move::Back));
        assert!(wizard.make_move(&cache, Move::Back));
        assert!(!wizard.make_move(&cache, Move::Back));
        assert_eq!(wizard.current_page(), 0);
    }

    #[test]
    fn a_wizard_without_pages_is_on_its_last_page() {
        let cache = WidgetCache::new();
        let mut wizard = wizard(0);

        assert!(wizard.on_last_page());
        assert!(wizard.page_complete(&cache));
        assert!(!wizard.make_move(&cache, Move::Next));
    }
}
