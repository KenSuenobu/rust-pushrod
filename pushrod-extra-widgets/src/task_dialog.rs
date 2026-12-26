// Task Dialog Widget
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

//! # Task dialog
//!
//! An alert with room for more: a main instruction, a message, details that unfold and can be
//! copied, a "don't ask again" box, and choices that each take a sentence.
//!
//! ```text
//!  +------------------ Sample App ------------------+
//!  |  (!)  Save changes to "notes.md"?              |
//!  |       Your changes will be lost otherwise.     |
//!  |       [> Save                                ] |
//!  |       [  Write the changes to the file       ] |
//!  |       [> Don't save                          ] |
//!  |       [  Close and discard the changes       ] |
//!  |  [ ] Don't ask again                           |
//!  |                                      [Cancel]  |
//!  +------------------------------------------------+
//! ```
//!
//! [`TaskDialog::open`] adds the dialog to the window, centers it, and opens it as a modal dialog
//! ([`Ui::open_modal`]).  Choosing a command or a button closes it, removes it from the window,
//! and calls the completion closure with the [`TaskChoice`] and whether the check box is checked.
//!
//! * **Return** chooses the focused command or button, and otherwise the default one: the first
//!   command, or the first button if there are no commands ([`TaskDialog::default_choice`] picks
//!   another).  The default is drawn inverted if it is a command and with a ring if it is a
//!   button, and [`TaskDialog::open`] starts the focus on it.  A dialog you open yourself with
//!   [`Ui::open_modal`] starts on its first Tab stop instead, so give the default's part the
//!   focus with `set_focus`.
//! * **Escape** chooses the last button.  A dialog with commands and no buttons has no Escape.
//! * With neither commands nor buttons, the dialog has one **OK** button.
//!
//! The parts are widgets named `"title"`, `"icon"`, `"instruction"`, `"message"`,
//! `"expander"`, `"details"`, `"copy"`, `"command:0"`, `"check"`, and `"button:0"` (the commands
//! and buttons are numbered from zero); get one with `cache.part(dialog, "check")` to restyle it.
//! A dialog has only the parts its contents call for.
//!
//! Text wraps by an estimate of its length, so a very wide line may need an explicit line break.

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::engine::Ui;
use pushrod::event::{EngineEvent, Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{Key, Modifiers};
use pushrod::layout::direction::mirror;
use pushrod::locale::Locale;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate, Wrap};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::alert::AlertKind;
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::expander::{Expander, HEADER_HEIGHT};
use pushrod_widgets::strings;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_area::TextArea;

/// The dialog's background color.
const PANEL_COLOR: Color = Color::RGB(236, 236, 236);

/// The color of the message and of a command's description.
const DARK: Color = Color::RGB(90, 90, 90);

/// The dialog's narrowest width, in pixels.
const WIDTH: u32 = 420;

/// The title bar's height, in pixels.
const TITLE_HEIGHT: u32 = 24;

/// The space around the dialog's contents, in pixels.
const MARGIN: i32 = 16;

/// Where the text column starts beside an icon, in pixels.
const ICON_COLUMN: i32 = 60;

/// The icon's width and height, in pixels.
const ICON_SIZE: u32 = 32;

/// The space between the text column and the dialog's right edge, in pixels.
const RIGHT_MARGIN: u32 = 20;

/// The height of one line of the instruction and of the message, in pixels.
const INSTRUCTION_LINE: u32 = 22;
const MESSAGE_LINE: u32 = 18;

/// About how many pixels a character of the instruction and of the message is wide.
const INSTRUCTION_CHARACTER: u32 = 9;
const MESSAGE_CHARACTER: u32 = 6;

/// The details' height, in pixels.
const DETAILS_HEIGHT: u32 = 90;

/// A command's height and the gap between two, in pixels.
const COMMAND_HEIGHT: u32 = 46;
const COMMAND_GAP: u32 = 4;

/// Each button's width and height, and the gap between two, in pixels.
const BUTTON_WIDTH: u32 = 80;
const BUTTON_HEIGHT: u32 = 26;
const BUTTON_GAP: u32 = 10;

/// The names of the two lists of parts.
const COMMAND_LIST: &str = "command";
const BUTTON_LIST: &str = "button";

/// What was chosen in a [`TaskDialog`].  Each index counts from zero, in the order the commands
/// or the buttons were added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskChoice {
    /// A command: one of the large choices with a description.
    Command(usize),
    /// A button in the row at the bottom.
    Button(usize),
}

/// A modal alert with a main instruction, a message, copyable details, a check box, and command
/// choices or buttons.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_extra_widgets::task_dialog::{TaskChoice, TaskDialog};
/// use pushrod_widgets::alert::AlertKind;
///
/// let mut engine: Engine<bool> = Engine::new(size(480, 320), 30);
///
/// engine.on_start(|_, ui| {
///     TaskDialog::new("Save changes to \"notes.md\"?")
///         .icon(AlertKind::Warning)
///         .command("Save", "Write the changes to the file")
///         .command("Don't save", "Close and discard the changes")
///         .check("Don't ask again")
///         .button("Cancel")
///         .open(ui, |quiet, _ui, choice, checked| {
///             if choice == TaskChoice::Command(0) {
///                 *quiet = checked;
///             }
///         });
/// });
/// ```
#[derive(Debug)]
pub struct TaskDialog {
    core: WidgetCore,
    parts: PartList,
    title: String,
    icon: Option<AlertKind>,
    instruction: String,
    message: String,
    details: String,
    check: Option<String>,
    /// Each command's title and description.
    commands: Vec<(String, String)>,
    buttons: Vec<String>,
    default: Option<TaskChoice>,
    /// Whether the details show.
    expanded: bool,
    /// The caption of the `OK` button the dialog made itself, which follows the locale.
    own_ok: Option<String>,
    /// Whether [`TaskDialog::open`] added it, so it centers itself in the window.
    centered: bool,
}

/// Returns how many lines `text` takes in `width` pixels, by an estimate of its characters.
fn lines(text: &str, width: u32, character: u32) -> u32 {
    let per_line = (width / character).max(1) as usize;

    text.lines()
        .map(|line| u32::try_from(line.chars().count().div_ceil(per_line).max(1)).unwrap_or(1))
        .sum::<u32>()
        .max(1)
}

impl TaskDialog {
    /// Creates a dialog with a main instruction and nothing else.  Add the rest with the other
    /// methods.
    ///
    /// # Arguments
    ///
    /// * `instruction` - The first line, in larger text, such as `"Save changes?"`.
    ///
    /// # Returns
    ///
    /// The new dialog.
    pub fn new(instruction: impl Into<String>) -> Self {
        let mut dialog = Self {
            core: WidgetCore::new(point(0, 0), size(WIDTH, 0)),
            parts: PartList::new(),
            title: String::new(),
            icon: None,
            instruction: instruction.into(),
            message: String::new(),
            details: String::new(),
            check: None,
            commands: Vec::new(),
            buttons: Vec::new(),
            default: None,
            expanded: false,
            own_ok: None,
            centered: false,
        };

        dialog.set_color(PANEL_COLOR);
        dialog
    }

    /// Sets the text of the title bar, which is empty to start with.
    ///
    /// # Arguments
    ///
    /// * `title` - The title, such as the application's name.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Shows an icon beside the instruction: the kind's symbol in a circle.  There is none unless
    /// asked for.
    ///
    /// # Arguments
    ///
    /// * `icon` - Picks the symbol.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn icon(mut self, icon: AlertKind) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the text under the instruction.
    ///
    /// # Arguments
    ///
    /// * `message` - The message; empty for none.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    /// Adds details, such as an error report, hidden until the user opens "Details".  They show
    /// in a read-only text area with a Copy button that puts all of them on the clipboard.
    ///
    /// # Arguments
    ///
    /// * `details` - The details; empty for none.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn details(mut self, details: impl Into<String>) -> Self {
        self.details = details.into();
        self
    }

    /// Adds a check box, such as "Don't ask again", unchecked to start with.
    ///
    /// # Arguments
    ///
    /// * `label` - The text after the box.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn check(mut self, label: impl Into<String>) -> Self {
        self.check = Some(label.into());
        self
    }

    /// Adds a command: a large choice with a title and a one-line description, below any added
    /// before it.
    ///
    /// # Arguments
    ///
    /// * `title` - What the command does, in a few words.
    /// * `description` - A sentence about it.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn command(mut self, title: impl Into<String>, description: impl Into<String>) -> Self {
        self.commands.push((title.into(), description.into()));
        self
    }

    /// Adds a button to the row at the lower right, after any added before it.  Escape chooses
    /// the last one.
    ///
    /// # Arguments
    ///
    /// * `label` - The button's label.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn button(mut self, label: impl Into<String>) -> Self {
        self.buttons.push(label.into());
        self
    }

    /// Picks the default choice, which Return makes and which has the focus at the start, for a
    /// dialog whose first choice is not the safe one.  Only [`TaskDialog::open`] moves the focus
    /// there: after `Ui::open_modal`, focus the choice's part (such as `"command:1"`) with
    /// `set_focus`, or Return acts on whatever has the focus.
    ///
    /// # Arguments
    ///
    /// * `choice` - The command or button.  One the dialog does not have is ignored.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn default_choice(mut self, choice: TaskChoice) -> Self {
        self.default = Some(choice);
        self
    }

    /// Returns which choice closed a dialog the application opened itself (one made from a form
    /// file, opened with `Ui::open_modal`).
    ///
    /// # Arguments
    ///
    /// * `dismissed_by` - The widget `Ui::open_modal`'s closure received.
    ///
    /// # Returns
    ///
    /// The choice, or `None` if that widget is not one of the dialog's commands or buttons.
    pub fn choice(&self, dismissed_by: WidgetId) -> Option<TaskChoice> {
        let find = |list| {
            self.parts
                .list(list)
                .iter()
                .position(|&id| id == dismissed_by)
        };

        find(COMMAND_LIST)
            .map(TaskChoice::Command)
            .or_else(|| find(BUTTON_LIST).map(TaskChoice::Button))
    }

    /// Returns whether the check box is checked.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the dialog's parts: `ui.widgets()` in a callback.
    ///
    /// # Returns
    ///
    /// `true` while checked; `false` for a dialog with no check box.
    pub fn is_checked(&self, cache: &WidgetCache) -> bool {
        self.parts
            .get("check")
            .and_then(|id| cache.get_as::<CheckBox>(id))
            .is_some_and(CheckBox::is_checked)
    }

    /// Adds the dialog to the window, centers it, and opens it as a modal dialog.  Choosing a
    /// command or a button closes it and removes it from the window.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `completion` - Runs once with the application state, a [`Ui`], the choice, and whether
    ///   the check box is checked.  It does not run if the dialog is removed another way.
    ///
    /// # Returns
    ///
    /// The dialog's `Widget` ID.
    pub fn open<S, F>(mut self, ui: &mut Ui<S>, completion: F) -> WidgetId
    where
        F: FnOnce(&mut S, &mut Ui<S>, TaskChoice, bool) + 'static,
    {
        self.centered = true;

        let id = ui.widgets().add_child(ROOT_WIDGET_ID, Box::new(self));
        let opened = ui.open_modal(id, move |state, ui, dismissed_by| {
            let cache = ui.widgets();
            let answer = cache.get_as::<TaskDialog>(id).and_then(|dialog| {
                dialog
                    .choice(dismissed_by)
                    .map(|choice| (choice, dialog.is_checked(cache)))
            });
            let _ = cache.remove(id);

            if let Some((choice, checked)) = answer {
                completion(state, ui, choice, checked);
            }
        });

        // A child of the window's root that is not open can always be opened; if that ever
        // changes, do not leave a dialog in the window that nothing can dismiss.
        if opened.is_err() {
            let _ = ui.widgets().remove(id);
        } else if let Some(default) = ui
            .widgets()
            .get_as::<TaskDialog>(id)
            .and_then(TaskDialog::default_part)
        {
            // The focus starts on the default choice, so that Return chooses it.
            ui.widgets().set_focus(default);
        }

        id
    }

    /// Returns the widget of the choice Return makes, once the dialog has its parts.
    fn default_part(&self) -> Option<WidgetId> {
        let (list, index) = match self.default_or_first() {
            TaskChoice::Command(index) => (COMMAND_LIST, index),
            TaskChoice::Button(index) => (BUTTON_LIST, index),
        };

        self.parts.list(list).get(index).copied()
    }

    /// Returns the button labels, with the `OK` a dialog with no choices gets.
    fn button_labels(&self) -> Vec<String> {
        match &self.own_ok {
            Some(ok) => vec![ok.clone()],
            None => self.buttons.clone(),
        }
    }

    /// Returns the choice Return makes when nothing has the focus.
    fn default_or_first(&self) -> TaskChoice {
        let buttons = self.button_labels().len();
        let exists = |choice: &TaskChoice| match *choice {
            TaskChoice::Command(index) => index < self.commands.len(),
            TaskChoice::Button(index) => index < buttons,
        };

        self.default.filter(exists).unwrap_or({
            if self.commands.is_empty() {
                TaskChoice::Button(0)
            } else {
                TaskChoice::Command(0)
            }
        })
    }

    /// Returns the dialog's width: wider than usual only if the buttons need it.
    fn width(&self) -> u32 {
        let count = u32::try_from(self.button_labels().len()).unwrap_or(u32::MAX);
        let row = count
            .saturating_mul(BUTTON_WIDTH + BUTTON_GAP)
            .saturating_add(2 * RIGHT_MARGIN);

        row.max(WIDTH)
    }

    /// Places every part, top to bottom.
    ///
    /// # Returns
    ///
    /// Each part's name and rectangle, and the dialog's height.
    fn arrangement(&self) -> (Vec<(String, Rect)>, u32) {
        let width = self.width();
        let x = if self.icon.is_some() {
            ICON_COLUMN
        } else {
            MARGIN
        };
        let column = width - x as u32 - RIGHT_MARGIN;
        let top = TITLE_HEIGHT as i32;
        let mut placed = vec![
            ("title".to_string(), Rect::new(0, 0, width, TITLE_HEIGHT)),
            (
                "icon".to_string(),
                Rect::new(MARGIN, top + 14, ICON_SIZE, ICON_SIZE),
            ),
        ];
        let mut place = |name: &str, rect| placed.push((name.to_string(), rect));
        let mut y = top + 12;
        let height = lines(&self.instruction, column, INSTRUCTION_CHARACTER) * INSTRUCTION_LINE;

        place("instruction", Rect::new(x, y, column, height));
        y += height as i32;

        if !self.message.is_empty() {
            let height = lines(&self.message, column, MESSAGE_CHARACTER) * MESSAGE_LINE;

            place("message", Rect::new(x, y + 4, column, height));
            y += 4 + height as i32;
        }

        y += 6;

        if !self.details.is_empty() {
            // The expander's triangle is inset, and lines up with the text column.
            place("expander", Rect::new(x - 3, y, 90, HEADER_HEIGHT));
            y += HEADER_HEIGHT as i32;

            if self.expanded {
                place("details", Rect::new(x, y + 2, column, DETAILS_HEIGHT));
                y += 2 + DETAILS_HEIGHT as i32;
                place("copy", Rect::new(x, y + 8, 70, 24));
                y += 8 + 24;
            }

            if !self.commands.is_empty() {
                y += 8;
            }
        }

        for index in 0..self.commands.len() {
            if index > 0 {
                y += COMMAND_GAP as i32;
            }

            place(
                &format!("{COMMAND_LIST}:{index}"),
                Rect::new(x, y, column, COMMAND_HEIGHT),
            );
            y += COMMAND_HEIGHT as i32;
        }

        let labels = self.button_labels();

        if self.check.is_some() {
            y += 14;
            place("check", Rect::new(MARGIN, y, width - 2 * MARGIN as u32, 20));
            y += 20 + 8;
        } else {
            y += 14;
        }

        if !labels.is_empty() {
            let mut right = width as i32 - RIGHT_MARGIN as i32;

            for index in (0..labels.len()).rev() {
                right -= BUTTON_WIDTH as i32;

                let face = Rect::new(right, y, BUTTON_WIDTH, BUTTON_HEIGHT);
                let rect = if self.default_or_first() == TaskChoice::Button(index) {
                    default_button_bounds(face)
                } else {
                    face
                };

                place(&format!("{BUTTON_LIST}:{index}"), rect);
                right -= BUTTON_GAP as i32;
            }

            y += BUTTON_HEIGHT as i32 + 10;
        }

        (placed, u32::try_from(y).unwrap_or(0))
    }
}

impl Widget for TaskDialog {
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

    /// Describes the dialog to a screen reader: its instruction and message.
    ///
    /// # Returns
    ///
    /// The dialog's role, name, description, and state.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Dialog).with_name(&self.instruction);

        info.description = self.message.clone();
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

    /// Writes the `OK` caption again in the new language before the next frame.
    ///
    /// # Arguments
    ///
    /// * `_old` - Unused; the caption is written in the current locale.
    fn locale_changed(&mut self, _old: &Locale) {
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

impl Composite for TaskDialog {
    /// Creates the parts the dialog's contents call for, in the order Tab visits them.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        if self.commands.is_empty() && self.buttons.is_empty() {
            self.own_ok = Some(strings::text(strings::OK));
        }

        let mut title = BoxedLabel::new(self.title.clone()).border_color(Color::BLACK);

        title.set_color(Color::WHITE);
        parts.add("title", title);

        if let Some(kind) = self.icon {
            parts.add("icon", Icon::new(kind.symbol(), self.get_color()));
        }

        let mut instruction =
            Text::new(self.instruction.clone()).font(Font::new("", 16, FontStyle::NORMAL));

        instruction.set_color(self.get_color());
        instruction.set_wrap(Wrap::Word);
        parts.add("instruction", instruction);

        if !self.message.is_empty() {
            let mut message = Text::new(self.message.clone())
                .font(Font::new("", 12, FontStyle::NORMAL))
                .font_color(DARK);

            message.set_color(self.get_color());
            message.set_wrap(Wrap::Word);
            parts.add("message", message);
        }

        if !self.details.is_empty() {
            let mut expander = Expander::new("Details").size(90, HEADER_HEIGHT);
            let mut flat = pushrod::appearance::StateStyle::default();

            flat.border_width = Some(0);

            expander.set_color(self.get_color());
            expander.set_style(VisualState::empty(), flat);
            parts.add("expander", expander);

            let mut details = TextArea::new().with_text(&self.details).read_only(true);

            details.set_hidden(true);
            parts.add("details", details);

            let mut copy = Button::new("Copy");

            copy.set_hidden(true);
            parts.add("copy", copy);
        }

        let default = self.default_or_first();

        for (index, (title, description)) in self.commands.iter().enumerate() {
            let mut command = Command::new(title, description);

            if default == TaskChoice::Command(index) {
                command.set_behavior(command.behavior() | Behavior::DEFAULT_ACTION);
            }

            parts.add(format!("{COMMAND_LIST}:{index}"), command);
        }

        if let Some(label) = &self.check {
            let mut check = CheckBox::new(label.clone());

            check.set_color(self.get_color());
            parts.add("check", check);
        }

        let labels = self.button_labels();
        let count = labels.len();

        for (index, label) in labels.into_iter().enumerate() {
            let mut button = Button::new(label).dismisses_dialog();

            if default == TaskChoice::Button(index) {
                button = button.default_action();
            }

            if index + 1 == count {
                button = button.cancel_action();
            }

            parts.add(format!("{BUTTON_LIST}:{index}"), button);
        }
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

    /// Shows the details while the expander is open, grows or shrinks the dialog to fit,
    /// rewrites the `OK` caption after a locale change, and centers a dialog that
    /// [`TaskDialog::open`] added.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts and the window's root.
    /// * `_ctx` - Unused; the dialog emits no events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        if let Some(shown) = &self.own_ok {
            let ok = strings::text(strings::OK);
            let button = self.parts.list(BUTTON_LIST).first().copied();

            // A caption the application changed is its own, and stays.
            if *shown != ok
                && let Some(button) = button.and_then(|id| cache.get_as_mut::<Button>(id))
                && button.get_text() == *shown
            {
                button.set_text(ok.clone());
                self.own_ok = Some(ok);
            }
        }

        if let Some(expander) = self
            .parts
            .get("expander")
            .and_then(|id| cache.get_as::<Expander>(id))
        {
            self.expanded = expander.is_expanded();
        }

        for name in ["details", "copy"] {
            if let Some(part) = self.parts.get(name).and_then(|id| cache.get_mut(id))
                && part.is_hidden() == self.expanded
            {
                part.set_hidden(!self.expanded);
                part.set_invalidated(true);
            }
        }

        let wanted = size(self.width(), self.arrangement().1);

        if self.get_size() != wanted {
            self.set_size(wanted);
        }

        if self.centered
            && let Some(root) = cache.get(ROOT_WIDGET_ID)
        {
            let window = root.get_size();
            let origin = point(
                (window.w.saturating_sub(wanted.w) / 2) as i32,
                (window.h.saturating_sub(wanted.h) / 2) as i32,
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

    /// Places the parts top to bottom, with the buttons at the lower right.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let (placed, _) = self.arrangement();
        let numbered = |name: &str| {
            let (list, index) = name.split_once(':')?;

            self.parts
                .list(list)
                .get(index.parse::<usize>().ok()?)
                .copied()
        };

        placed
            .into_iter()
            .filter_map(|(name, rect)| {
                let id = self.parts.get(&name).or_else(|| numbered(&name));

                id.map(|id| (id, rect))
            })
            .collect()
    }

    /// Opens or closes the details with the expander, and copies them for Copy.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Writes the clipboard.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        match (self.parts.name_of(part), event) {
            (Some("expander"), Event::Toggled { .. }) => self.request_arrange_parts(),
            (Some("copy"), Event::Clicked { .. }) => {
                ctx.set_clipboard_text(self.details.clone());
            }
            _ => {}
        }
    }
}

/// The icon: a symbol in a circle.
#[derive(Debug)]
struct Icon {
    core: WidgetCore,
    symbol: &'static str,
}

impl Icon {
    /// Creates the icon on a `background` color.
    fn new(symbol: &'static str, background: Color) -> Self {
        let mut icon = Self {
            core: WidgetCore::new(point(0, 0), size(ICON_SIZE, ICON_SIZE)),
            symbol,
        };

        icon.set_color(background);
        icon
    }
}

impl Widget for Icon {
    /// Returns the icon's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the icon's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws a one-pixel circle and the symbol in its middle.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the icon.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let ink = style.foreground.unwrap_or(Color::BLACK);
        let side = self.get_size().w.min(self.get_size().h);
        // Distances are measured in half pixels, from the circle's center.
        let radius = f64::from(side.saturating_sub(1));

        paint::fill(p, style.background.unwrap_or(self.get_color()));

        for y in 0..side {
            for x in 0..side {
                let across = f64::from(2 * x) - radius;
                let down = f64::from(2 * y) - radius;

                if (across.hypot(down) - radius).abs() <= 1.0 {
                    p.fill_rect(Rect::new(x as i32, y as i32, 1, 1), ink);
                }
            }
        }

        let font = TextStyle::new(
            Font::new("", 18, FontStyle::NORMAL),
            ink,
            TextJustify::Center,
        );

        paint::text(
            p,
            Rect::new(0, 0, side, side),
            &font,
            ink,
            self.symbol,
            Truncate::End,
        );
    }
}

/// A command: a large button with an arrow, a title, and a description.
#[derive(Debug)]
struct Command {
    core: WidgetCore,
    title: String,
    description: String,
    pressed: bool,
}

impl Command {
    /// Creates a command that closes its dialog when chosen.
    fn new(title: &str, description: &str) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(0, 0));

        // Space and Return arrive as key presses.  Set the mask first: adding a controller ORs
        // in its own.
        core.set_event_mask(EventMask::KEYBOARD);
        core.add_controller(ClickController::new());

        let mut command = Self {
            core,
            title: title.to_string(),
            description: description.to_string(),
            pressed: false,
        };

        command.set_color(Color::WHITE);
        command.set_behavior(Behavior::FOCUSABLE | Behavior::DISMISSES_DIALOG);
        command
    }

    /// Returns whether the command is drawn inverted: the default one is, until pressed, and any
    /// other while pressed.
    fn inverted(&self) -> bool {
        self.pressed != self.behavior().contains(Behavior::DEFAULT_ACTION)
    }

    /// Sets the pressed look, repainting only on a change.
    fn set_pressed(&mut self, pressed: bool) {
        if self.pressed != pressed {
            self.pressed = pressed;
            self.set_invalidated(true);
        }
    }

    /// Reports the choice, which closes the dialog.
    fn activate(&self, ctx: &mut EventCtx) {
        let id = self.get_id();

        ctx.emit(Event::Clicked {
            id,
            button: pushrod::input::MouseButton::Left,
            count: 1,
        });
        ctx.emit(Event::Engine(EngineEvent::DialogDismissRequested { id }));
    }
}

impl Widget for Command {
    /// Returns the command's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the command's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Describes the command to a screen reader as a button with a description.
    ///
    /// # Returns
    ///
    /// The command's role, name, description, and actions.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Button).with_name(&self.title);

        info.description = self.description.clone();
        info.actions |= AccessActions::CLICK;
        info
    }

    /// Returns whether the focus outline must be white.
    ///
    /// # Returns
    ///
    /// `true` while the command is drawn inverted.
    fn focus_on_dark(&self) -> bool {
        self.inverted()
    }

    /// Draws the frame, the arrow, the title, and the description.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the command.
    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let width = self.get_size().w;
        let (fill, ink, small) = if self.inverted() {
            (Color::BLACK, Color::WHITE, Color::WHITE)
        } else {
            (self.get_color(), Color::BLACK, DARK)
        };
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, width)
            } else {
                rect
            }
        };

        paint::fill(p, style.background.unwrap_or(fill));
        paint::border(
            p,
            self.get_size(),
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(1),
        );

        let ink = style.foreground.unwrap_or(ink);

        // The arrow: ten columns, each shorter than the one before.
        for column in 0..10 {
            let height = 10 - column as u32;

            p.fill_rect(
                place(Rect::new(10 + column, 10 + column / 2, 1, height)),
                ink,
            );
        }

        for (text, points, color, y, height) in [
            (&self.title, 14, ink, 4, 20),
            (
                &self.description,
                11,
                style.foreground.unwrap_or(small),
                24,
                16,
            ),
        ] {
            let font = TextStyle::new(
                Font::new("", points, FontStyle::NORMAL),
                color,
                TextJustify::Left,
            );

            if width > 36 {
                paint::text(
                    p,
                    place(Rect::new(28, y, width - 36, height)),
                    &font,
                    color,
                    text,
                    Truncate::End,
                );
            }
        }
    }

    /// Chooses the command on a click, Space, or Return, and re-emits the pointer events.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits `Clicked` and asks for the dialog to close.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events and keys it handles.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        match event {
            // Return chose the default command.
            Event::Activated { id } => {
                if *id == self.get_id() {
                    self.activate(ctx);
                }

                return Propagation::Continue;
            }
            // Return on the default command arrives as `Activated`.
            Event::KeyPressed {
                key,
                modifiers,
                repeat: false,
                ..
            } if !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI)
                && (matches!(key, Key::Char(' '))
                    || (matches!(key, Key::Return | Key::KpEnter)
                        && !self.behavior().contains(Behavior::DEFAULT_ACTION))) =>
            {
                self.activate(ctx);
                return Propagation::Stop;
            }
            _ => {}
        }

        self.feed_controllers(event, ctx);

        if matches!(
            event,
            Event::PointerPressed { .. }
                | Event::PointerReleased { .. }
                | Event::PointerEntered { .. }
                | Event::PointerExited { .. }
        ) {
            ctx.emit(event.clone());
            return Propagation::Stop;
        }

        Propagation::Continue
    }

    /// Follows the click controller: shows the pressed look, and chooses on a click.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - Emits `Clicked` and asks for the dialog to close.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::ClickPressed => self.set_pressed(true),
            ControllerEvent::ClickArmed(armed) => self.set_pressed(*armed),
            ControllerEvent::Clicked { .. } => {
                self.set_pressed(false);
                self.activate(ctx);
            }
            ControllerEvent::ClickCancelled => self.set_pressed(false),
            _ => {}
        }

        Propagation::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_estimated_from_the_length_and_the_line_breaks() {
        assert_eq!(lines("", 340, 6), 1);
        assert_eq!(lines("short", 340, 6), 1);
        assert_eq!(lines(&"x".repeat(60), 340, 6), 2);
        assert_eq!(lines("one\ntwo", 340, 6), 2);
    }

    #[test]
    fn the_parts_sit_where_the_mockup_draws_them() {
        let dialog = TaskDialog::new("Save changes to \"notes.md\"?")
            .icon(AlertKind::Warning)
            .message("Your changes will be lost if you don't save them.")
            .command("Save", "Write the changes to the file")
            .command("Don't save", "Close and discard the changes")
            .check("Don't ask again")
            .button("Cancel");
        let (placed, height) = dialog.arrangement();
        let rect = |name: &str| placed.iter().find(|(n, _)| n == name).unwrap().1;

        assert_eq!(height, 260);
        assert_eq!(rect("command:0"), Rect::new(60, 86, 340, 46));
        assert_eq!(rect("command:1"), Rect::new(60, 136, 340, 46));
        assert_eq!(rect("check").y, 196);
        assert_eq!(rect("button:0"), Rect::new(320, 224, 80, 26));
    }

    #[test]
    fn the_open_details_sit_where_the_mockup_draws_them() {
        let mut dialog = TaskDialog::new("The file couldn't be opened.")
            .icon(AlertKind::Error)
            .details("Error: permission denied")
            .button("OK");

        dialog.expanded = true;

        let (placed, height) = dialog.arrangement();
        let rect = |name: &str| placed.iter().find(|(n, _)| n == name).unwrap().1;

        assert_eq!(height, 260);
        assert_eq!(rect("details"), Rect::new(60, 88, 340, 90));
        assert_eq!(rect("copy"), Rect::new(60, 186, 70, 24));
        assert_eq!(
            rect("button:0").y,
            default_button_bounds(Rect::new(320, 224, 80, 26)).y
        );
    }
}
