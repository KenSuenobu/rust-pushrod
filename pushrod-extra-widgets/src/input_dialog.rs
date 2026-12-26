// Input Dialog Widget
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

//! # Input dialog
//!
//! A one-call modal dialog that asks for one value: a text, a number, or a choice from a list.
//!
//! ```text
//!  +------------------ New Folder ------------------+
//!  |  Name for the new folder:                      |
//!  |  [Invoices|                                  ] |
//!  |                            [Cancel]  [[ OK ]]  |
//!  +------------------------------------------------+
//! ```
//!
//! [`InputDialog::open`] adds the dialog to the window, centers it, and opens it as a modal
//! dialog ([`Ui::open_modal`]).  **Return** chooses OK and **Escape** chooses Cancel.  When it
//! closes, it is removed from the window and the completion closure receives `Some(value)` for
//! OK, or `None` for Cancel.  While [`InputDialog::validate`]'s closure rejects the value, OK is
//! disabled and Return does nothing.
//!
//! | Constructor | Field | Value |
//! |---|---|---|
//! | [`InputDialog::text`] | a `TextField` | `String` |
//! | [`InputDialog::number`] | a `SpinBox`, beside the message | `f64` |
//! | [`InputDialog::choice`], editable | a `ComboBox` | `String` |
//! | [`InputDialog::choice`], not editable | a `ChoiceButton` | `String` |
//!
//! The parts are ordinary widgets named `"title"`, `"message"`, `"field"`, `"cancel"`, and
//! `"ok"`; get one with `cache.part(dialog, "field")` to restyle it.
//!
//! A number is taken as the field shows it, so a number typed just before Return counts.  The
//! spin box itself takes a typed number up when Return is pressed or the field loses the focus,
//! so that is when OK is enabled or disabled for it.

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::Ui;
use pushrod::event::{Event, EventCtx};
use pushrod::geometry::{Rect, point, size};
use pushrod::locale::Locale;
use pushrod::paint::{self, Painter};
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetCore, WidgetId};
use pushrod_widgets::boxed_label::BoxedLabel;
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::combo_box::{COMBO_HEIGHT, ComboBox};
use pushrod_widgets::spin_box::SpinBox;
use pushrod_widgets::strings;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The dialog's background color.
const PANEL_COLOR: Color = Color::RGB(236, 236, 236);

/// The dialog's width and height, in pixels.
const WIDTH: u32 = 340;
const HEIGHT: u32 = 150;

/// The title bar's height, in pixels.
const TITLE_HEIGHT: u32 = 24;

/// The space between the dialog's left edge and its message, in pixels.
const MARGIN: u32 = 16;

/// The height of the message's line, in pixels.
const LINE_HEIGHT: u32 = 20;

/// The top of the message, below the title bar.
const MESSAGE_Y: i32 = TITLE_HEIGHT as i32 + 14;

/// The narrowest column a number's message gets beside its spin box, in pixels.
const NUMBER_LABEL: u32 = 62;

/// The width reserved for each character of a number's message, in pixels.
const CHARACTER_WIDTH: u32 = 8;

/// The spin box's width, in pixels.
const SPIN_WIDTH: u32 = 80;

/// Each button's width and height, in pixels, and where the two faces go.
const BUTTON_WIDTH: u32 = 80;
const BUTTON_HEIGHT: u32 = 26;
const BUTTON_Y: i32 = 108;
const CANCEL_X: i32 = 146;
const OK_X: i32 = 240;

/// What the field holds, before it becomes the dialog's value.
#[derive(Debug, Clone, PartialEq)]
enum Raw {
    Text(String),
    Number(f64),
}

/// Which field the dialog asks with, and what it starts with.
#[derive(Debug, Clone)]
enum Field {
    Text(String),
    Number { value: f64, min: f64, max: f64 },
    Choice { items: Vec<String>, editable: bool },
}

/// The check an application gives with [`InputDialog::validate`].
type Validator<T> = Box<dyn Fn(&T) -> bool>;

/// A modal dialog that asks for one value of type `T`: a `String` for a text or a choice, an
/// `f64` for a number.
///
/// Build one with [`InputDialog::text`], [`InputDialog::number`], or [`InputDialog::choice`],
/// and show it with [`InputDialog::open`].  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_extra_widgets::input_dialog::InputDialog;
///
/// let mut engine: Engine<Option<String>> = Engine::new(size(480, 320), 30);
///
/// engine.on_start(|_, ui| {
///     InputDialog::text("Name for the new folder:", "")
///         .title("New Folder")
///         .validate(|name: &String| !name.trim().is_empty())
///         .open(ui, |folder, _ui, name| *folder = name);
/// });
/// ```
pub struct InputDialog<T> {
    core: WidgetCore,
    parts: PartList,
    title: String,
    label: String,
    field: Field,
    /// Turns what the field holds into the value.
    convert: fn(Raw) -> Option<T>,
    validator: Option<Validator<T>>,
    /// What the field held when the parts were last brought up to date.
    current: Option<Raw>,
    /// The captions the dialog last gave its Cancel and OK buttons, which follow the locale.
    captions: [String; 2],
    relabel: bool,
    /// Whether [`InputDialog::open`] added it, so it centers itself in the window.
    centered: bool,
}

impl<T> std::fmt::Debug for InputDialog<T> {
    /// Formats the dialog, leaving out its closures.
    ///
    /// # Arguments
    ///
    /// * `f` - Where to write.
    ///
    /// # Returns
    ///
    /// Whether writing succeeded.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputDialog")
            .field("core", &self.core)
            .field("title", &self.title)
            .field("label", &self.label)
            .field("field", &self.field)
            .field("current", &self.current)
            .finish_non_exhaustive()
    }
}

/// Returns the text a field holds, or `None` for a number.
fn into_text(raw: Raw) -> Option<String> {
    match raw {
        Raw::Text(text) => Some(text),
        Raw::Number(_) => None,
    }
}

/// Returns the number a field holds, or `None` for a text.
fn into_number(raw: Raw) -> Option<f64> {
    match raw {
        Raw::Number(number) => Some(number),
        Raw::Text(_) => None,
    }
}

impl InputDialog<String> {
    /// Creates a dialog that asks for a line of text.
    ///
    /// # Arguments
    ///
    /// * `label` - The message above the field.
    /// * `default` - The text the field starts with; may be empty.
    ///
    /// # Returns
    ///
    /// The new dialog.
    pub fn text(label: impl Into<String>, default: impl Into<String>) -> Self {
        Self::with_field(label.into(), Field::Text(default.into()), into_text)
    }

    /// Creates a dialog that asks for one item of a list.  The first item is chosen to start
    /// with.
    ///
    /// # Arguments
    ///
    /// * `label` - The message above the field.
    /// * `items` - The items, top to bottom.
    /// * `editable` - `true` to let the user also type a value that is not in the list; `false`
    ///   to offer the items only.  With no items and `false`, OK stays disabled.
    ///
    /// # Returns
    ///
    /// The new dialog.
    pub fn choice<I>(label: impl Into<String>, items: I, editable: bool) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        let items = items.into_iter().map(Into::into).collect();
        let field = Field::Choice { items, editable };

        Self::with_field(label.into(), field, into_text)
    }
}

impl InputDialog<f64> {
    /// Creates a dialog that asks for a number in a range, in a spin box with a step of 1 and no
    /// decimals.  To change them, get the spin box with `ui.widgets().part(dialog, "field")`
    /// after [`InputDialog::open`] and use `SpinBox::set_decimals` and `SpinBox::set_step`.
    ///
    /// # Arguments
    ///
    /// * `label` - The message beside the field (above it, if it is too long to fit beside).
    /// * `value` - The number the field starts with, kept inside the range.
    /// * `min` - The smallest number.
    /// * `max` - The largest number.
    ///
    /// # Returns
    ///
    /// The new dialog.
    pub fn number(label: impl Into<String>, value: f64, min: f64, max: f64) -> Self {
        let field = Field::Number { value, min, max };

        Self::with_field(label.into(), field, into_number)
    }
}

impl<T: 'static> InputDialog<T> {
    /// Creates a dialog around one kind of field.
    fn with_field(label: String, field: Field, convert: fn(Raw) -> Option<T>) -> Self {
        let mut dialog = Self {
            core: WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT)),
            parts: PartList::new(),
            title: String::new(),
            label,
            field,
            convert,
            validator: None,
            current: None,
            captions: [strings::text(strings::CANCEL), strings::text(strings::OK)],
            relabel: false,
            centered: false,
        };

        dialog.set_color(PANEL_COLOR);
        dialog
    }

    /// Sets the text of the title bar, which is empty to start with.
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

    /// Sets the check a value must pass: OK is disabled while it returns `false`.
    ///
    /// # Arguments
    ///
    /// * `check` - Returns whether a value can be accepted.  It runs each time the value
    ///   changes, so keep it quick.
    ///
    /// # Returns
    ///
    /// The dialog, for chaining.
    #[must_use]
    pub fn validate(mut self, check: impl Fn(&T) -> bool + 'static) -> Self {
        self.validator = Some(Box::new(check));
        self
    }

    /// Returns the value in the field, for a dialog the application opened itself (one made from
    /// a form file, opened with `Ui::open_modal`).
    ///
    /// # Returns
    ///
    /// The value as of the last change, or `None` if there is none or
    /// [`InputDialog::validate`]'s check rejects it.
    pub fn value(&self) -> Option<T> {
        self.current.clone().and_then(|raw| self.accept(raw))
    }

    /// Adds the dialog to the window, centers it, and opens it as a modal dialog.  Choosing OK
    /// or Cancel closes it and removes it from the window.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback's [`Ui`].
    /// * `completion` - Runs once with the application state, a [`Ui`], and `Some(value)` for OK
    ///   or `None` for Cancel.  It does not run if the dialog is removed another way.
    ///
    /// # Returns
    ///
    /// The dialog's `Widget` ID.
    pub fn open<S, F>(mut self, ui: &mut Ui<S>, completion: F) -> WidgetId
    where
        F: FnOnce(&mut S, &mut Ui<S>, Option<T>) + 'static,
    {
        self.centered = true;

        let id = ui.widgets().add_child(ROOT_WIDGET_ID, Box::new(self));

        show(ui, id, completion);
        id
    }

    /// Returns the value `raw` stands for, if the application accepts it.
    fn accept(&self, raw: Raw) -> Option<T> {
        (self.convert)(raw).filter(|value| self.validator.as_ref().is_none_or(|check| check(value)))
    }

    /// Reads what the field part shows now, which may be newer than the composite field around
    /// it has taken up.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    ///
    /// # Returns
    ///
    /// The text or number, or `None` if nothing is chosen.
    fn read(&self, cache: &WidgetCache) -> Option<Raw> {
        let field = self.parts.get("field")?;
        let typed = |id| cache.get_as::<TextField>(id).map(TextField::text);

        match &self.field {
            Field::Text(_) => typed(field).map(Raw::Text),
            Field::Number { .. } => {
                let spin = cache.get_as::<SpinBox>(field)?;
                let input = cache
                    .part(field, "field")
                    .and_then(|id| cache.get_as::<TextField>(id));
                let number = input.and_then(|input| {
                    let text = input.text();

                    text.trim()
                        .parse::<f64>()
                        .ok()
                        .or_else(|| input.value_f64())
                        .filter(|number| number.is_finite())
                });
                let scale = 10f64.powi(spin.get_decimals() as i32);
                let number = number.map_or(spin.get_value(), |n| (n * scale).round() / scale);

                Some(Raw::Number(spin.clamp(number)))
            }
            Field::Choice { editable: true, .. } => cache
                .part(field, pushrod_widgets::combo_box::FIELD_PART)
                .and_then(typed)
                .map(Raw::Text),
            Field::Choice {
                editable: false, ..
            } => cache
                .get_as::<ChoiceButton>(field)?
                .selected_text()
                .map(Raw::Text),
        }
    }

    /// Returns how wide the column left of a number's spin box is, or `None` if the message
    /// goes above the field.
    fn label_column(&self) -> Option<u32> {
        if !matches!(self.field, Field::Number { .. }) {
            return None;
        }

        let characters = u32::try_from(self.label.chars().count()).unwrap_or(u32::MAX);
        let column = characters.saturating_mul(CHARACTER_WIDTH).max(NUMBER_LABEL);

        (column <= WIDTH - 2 * MARGIN - SPIN_WIDTH).then_some(column)
    }
}

/// Opens a dialog [`InputDialog::open`] added, and removes it once it is answered.
///
/// # Arguments
///
/// * `ui` - The callback's [`Ui`].
/// * `id` - The dialog.
/// * `completion` - The application's closure.
fn show<S, T, F>(ui: &mut Ui<S>, id: WidgetId, completion: F)
where
    T: 'static,
    F: FnOnce(&mut S, &mut Ui<S>, Option<T>) + 'static,
{
    let opened = ui.open_modal(id, move |state, ui, dismissed_by| {
        let cache = ui.widgets();
        let answer = if cache.part(id, "ok") == Some(dismissed_by) {
            let value = cache
                .get_as::<InputDialog<T>>(id)
                .and_then(|dialog| dialog.read(cache).and_then(|raw| dialog.accept(raw)));

            // OK was still enabled for a value that has since been changed to one the check
            // rejects, within one frame: ask again.
            if value.is_none() {
                let _ = cache.arrange_parts(id);
                show(ui, id, completion);
                return;
            }

            value
        } else {
            None
        };

        let _ = ui.widgets().remove(id);
        completion(state, ui, answer);
    });

    // A child of the window's root that is not open can always be opened; if that ever changes,
    // do not leave a dialog in the window that nothing can dismiss.
    if opened.is_err() {
        let _ = ui.widgets().remove(id);
    }
}

impl<T: 'static> Widget for InputDialog<T> {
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

    /// Describes the dialog to a screen reader: its title, and its message.
    ///
    /// # Returns
    ///
    /// The dialog's role, name, description, and state.
    fn accessibility(&self) -> AccessInfo {
        let name = if self.title.is_empty() {
            &self.label
        } else {
            &self.title
        };
        let mut info = AccessInfo::of(self, Role::Dialog).with_name(name);

        info.description = self.label.clone();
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

    /// Writes the button captions again in the new language before the next frame.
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

impl<T: 'static> Composite for InputDialog<T> {
    /// Creates the title bar, the message, the field (which takes the focus first), and the
    /// Cancel and OK buttons.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut title = BoxedLabel::new(self.title.clone()).border_color(Color::BLACK);

        title.set_color(Color::WHITE);
        parts.add("title", title);

        let mut message = Text::new(self.label.clone());

        message.set_color(self.get_color());
        parts.add("message", message);

        match &self.field {
            Field::Text(text) => {
                parts.add("field", TextField::new().with_text(text));
            }
            Field::Number { value, min, max } => {
                parts.add("field", SpinBox::new(*min, *max).value(*value));
            }
            Field::Choice {
                items,
                editable: true,
            } => {
                let first = items.first().map_or("", String::as_str);
                let combo = ComboBox::new(items.iter().cloned()).with_text(first);

                parts.add("field", combo);
            }
            Field::Choice {
                items,
                editable: false,
            } => {
                parts.add("field", ChoiceButton::new(items.iter().cloned()));
            }
        }

        let [cancel, ok] = self.captions.clone();

        parts.add(
            "cancel",
            Button::new(cancel).cancel_action().dismisses_dialog(),
        );
        parts.add("ok", Button::new(ok).default_action().dismisses_dialog());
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

    /// Enables OK while the field's value is accepted, rewrites the captions after a locale
    /// change, and centers a dialog that [`InputDialog::open`] added.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts and the window's root.
    /// * `_ctx` - Unused; the dialog emits no events.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        if std::mem::take(&mut self.relabel) {
            let captions = [strings::text(strings::CANCEL), strings::text(strings::OK)];

            for ((name, shown), caption) in ["cancel", "ok"]
                .into_iter()
                .zip(&self.captions)
                .zip(&captions)
            {
                let button = self.parts.get(name);

                // A caption the application changed is its own, and stays.
                if let Some(button) = button.and_then(|id| cache.get_as_mut::<Button>(id))
                    && button.get_text() == *shown
                {
                    button.set_text(caption.clone());
                }
            }

            self.captions = captions;
        }

        self.current = self.read(cache);

        let accepted = self.value().is_some();

        if let Some(ok) = self.parts.get("ok").and_then(|id| cache.get_mut(id))
            && ok.is_enabled() != accepted
        {
            ok.set_enabled(accepted);
            ok.set_invalidated(true);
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

    /// Places the title bar across the top, the message and the field under it, and Cancel and
    /// OK at the lower right.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let content = WIDTH - 2 * MARGIN;
        let (message, field) = match (&self.field, self.label_column()) {
            (Field::Number { .. }, Some(column)) => (
                Rect::new(MARGIN as i32, MESSAGE_Y, column, LINE_HEIGHT),
                Rect::new((MARGIN + column) as i32, MESSAGE_Y - 4, SPIN_WIDTH, 26),
            ),
            (kind, _) => {
                let message = Rect::new(MARGIN as i32, MESSAGE_Y, content, LINE_HEIGHT);
                let y = TITLE_HEIGHT as i32 + 38;
                // A text field and a combo box keep two pixels around their edit area for the
                // focus ring, so their bounds reach that much further.
                let field = match kind {
                    Field::Number { .. } => Rect::new(MARGIN as i32 - 2, y, SPIN_WIDTH, 26),
                    Field::Choice {
                        editable: false, ..
                    } => Rect::new(MARGIN as i32, y + 2, content - 2, 22),
                    _ => Rect::new(MARGIN as i32 - 2, y, content + 2, COMBO_HEIGHT),
                };

                (message, field)
            }
        };
        let button = |x| Rect::new(x, BUTTON_Y, BUTTON_WIDTH, BUTTON_HEIGHT);

        [
            ("title", Rect::new(0, 0, WIDTH, TITLE_HEIGHT)),
            ("message", message),
            ("field", field),
            ("cancel", button(CANCEL_X)),
            ("ok", default_button_bounds(button(OK_X))),
        ]
        .into_iter()
        .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
        .collect()
    }

    /// Brings OK up to date when the field's value changes.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if self.parts.name_of(part) == Some("field")
            && matches!(
                event,
                Event::TextChanged { .. }
                    | Event::SelectionChanged { .. }
                    | Event::ValueChanged { .. }
                    | Event::EditingFinished { .. }
            )
        {
            self.request_arrange_parts();
        }
    }
}
