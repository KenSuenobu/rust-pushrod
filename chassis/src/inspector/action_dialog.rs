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

//! # The Action dialog
//!
//! A click on a row of the Events tab whose event has no code, an empty handler, or a handler
//! Chassis wrote opens this dialog: choose a common action ([`CommonAction`]) and what it needs.
//! **OK** writes the handler ([`behaviors::set`]); **Show Code** writes it too, then shows it in
//! the Code tab, so each action teaches the language.  Writing is one undo step
//! ([`ActionEdit`]), and the form file is not changed.
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title      Text           "Clicked of OpenButton: on_open_button_clicked"
//!    ├── Action     ChoiceButton   Write the code myself, Show a form, Close this form, ...
//!    ├── 4 slots    Text + ChoiceButton or TextField, as the action needs:
//!    │               Show a form      Form, Shown (modal or not modal)
//!    │               Close this form  Reports (accepted or canceled)
//!    │               Show a message   Message
//!    │               Set a property   Widget, Property, To (a value or another property), Value
//!    │               Run an action    Action
//!    │               Open a URL       URL
//!    ├── preview    Text           the Rust OK writes
//!    ├── message    Text           why OK cannot write it, when it cannot
//!    ├── show_code  Button         Show Code
//!    ├── ok         Button         OK      (Return)
//!    └── cancel     Button         Cancel  (Escape)
//! ```
//!
//! ```mermaid
//! flowchart LR
//!     row[Events tab row clicked] --> open[open]
//!     open --> choose[Action and what it needs]
//!     choose -->|OK| edit[ActionEdit: the handler written]
//!     choose -->|Show Code| edit2[ActionEdit, then the Code tab]
//!     choose -->|Write the code myself| code[handlers::open]
//!     edit --> rows[Events tab: the action, or edited in code]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::form::{FormFile, SymbolKind};
use pushrod::geometry::{Rect, point};
use pushrod::paint::Wrap;
use pushrod::properties::PropertyKind;
use pushrod::undo::Command as UndoCommand;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::app::{self, ChassisState};
use crate::code::handlers::{self, Param, callback_params};
use crate::code::view;
use crate::codegen::wiring::handler_names;
use crate::designer::history::subtree;
use crate::designer::placement;
use crate::inspector::behaviors::{self, CommonAction, HandlerCode, KINDS, Outcome, Value};
use crate::inspector::grid::NAME;
use crate::name_prompt::add_behavior;
use crate::project::form_module;
use crate::project::resources::ResourceError;
use crate::resource_commands;

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 560;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 340;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The width of a choice's label, in pixels.
const LABEL_W: u32 = 100;

/// The height of a line: text and each choice, in pixels.
const LINE_H: u32 = 26;

/// The top of the Action choice, in pixels.
const CHOICES_Y: i32 = 44;

/// The space between two lines, in pixels.
const GAP: i32 = 8;

/// The size of each button, in pixels.
const BUTTON: (u32, u32) = (96, 28);

/// How many slots the dialog has under the Action choice.
const SLOTS: usize = 4;

/// The first option of the Action choice: no action, a handler to write by hand.
pub const WRITE_IT: &str = "Write the code myself";

/// The first option of the To choice of Set a property: the Value line gives it.
pub const A_VALUE: &str = "a value";

/// The options of the Shown choice of Show a form.
pub const SHOWN: [&str; 2] = ["modal", "not modal"];

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionDialogIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The title.
    pub title: WidgetId,
    /// The Action choice.
    pub kind: WidgetId,
    /// Each slot's label.
    pub labels: [WidgetId; SLOTS],
    /// Each slot's choice, shown when the slot chooses.
    pub choices: [WidgetId; SLOTS],
    /// Each slot's text field, shown when the slot is typed.
    pub fields: [WidgetId; SLOTS],
    /// The Rust OK writes.
    pub preview: WidgetId,
    /// Why OK cannot write it, when it cannot.
    pub message: WidgetId,
    /// The Show Code button.
    pub show_code: WidgetId,
    /// The OK button.
    pub ok: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
}

/// A named widget of the form, with the properties an action can set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionWidget {
    /// Its name, such as `NameLabel`.
    pub name: String,
    /// Its properties of a kind an action can set or read, with their kinds.
    pub properties: Vec<(String, PropertyKind)>,
}

/// The event whose handler the dialog writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionTarget {
    /// The form's stable ID.
    pub form: u32,
    /// The form's name.
    pub form_name: String,
    /// The widget's object number.
    pub object: u32,
    /// The widget's name, such as `OpenButton`.
    pub widget: String,
    /// The event, such as `Clicked`.
    pub event: String,
    /// The handler's name.
    pub handler: String,
    /// The handler's parameters after `state` and `ui`.
    pub params: &'static [Param],
}

/// What the open dialog writes, and what it offers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ActionDialogState {
    /// The event; `None` while the dialog is closed.
    pub target: Option<ActionTarget>,
    /// The forms Show a form can show.
    pub forms: Vec<String>,
    /// The form's named widgets, for Set a property.
    pub widgets: Vec<ActionWidget>,
    /// The action list, for Run an action.
    pub actions: Vec<String>,
}

/// What one slot of the dialog shows.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Slot {
    /// Nothing: the slot is hidden.
    Hidden,
    /// A choice, with its label and options.
    Choice(&'static str, Vec<String>),
    /// A text field, with its label.
    Field(&'static str),
}

/// Says whether a property's kind can be set by an action.
///
/// # Arguments
///
/// * `kind` - The kind.
///
/// # Returns
///
/// `true` for true or false, numbers, and text.
fn settable(kind: PropertyKind) -> bool {
    matches!(
        kind,
        PropertyKind::Bool | PropertyKind::Int | PropertyKind::Float | PropertyKind::Text
    )
}

/// Returns an object's ID symbol.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
///
/// # Returns
///
/// The name, such as `OpenButton`; `None` when it has none.
fn symbol_of(file: &FormFile, object: u32) -> Option<String> {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == object)
        .map(|s| s.name.clone())
}

/// Returns the form's code, with its unsaved edits.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's stable ID.
/// * `name` - The form's name.
///
/// # Returns
///
/// The code; empty when it cannot be read.
fn code(state: &ChassisState, form: u32, name: &str) -> String {
    view::code_of(state, form, name).unwrap_or_default()
}

/// Works out the event the dialog writes the handler of.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `object` - The widget's object number on the open form.
/// * `event` - The event's name.
///
/// # Returns
///
/// The event; `None` when the widget has no name, no such event, or the event has no handler of
/// its own.
pub fn target_of(state: &ChassisState, object: u32, event: &str) -> Option<ActionTarget> {
    let file = state.resources.as_ref()?;
    let form = file.form(state.designer.form()?.name())?;
    let widget = symbol_of(file, object)?;
    let (_, handler, wiring) = handler_names(file, &app::registry())
        .into_iter()
        .find(|(number, _, wiring)| *number == object && wiring.event == event)?;

    Some(ActionTarget {
        form: form.id,
        form_name: form.name.clone(),
        object,
        widget,
        event: event.to_string(),
        handler,
        params: callback_params(&wiring.callback)?,
    })
}

/// Lists what the dialog offers for a form: the forms to show, the named widgets and their
/// properties, and the action list.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache, which knows each widget's properties.
/// * `form_name` - The form's name.
///
/// # Returns
///
/// The state of the dialog, without its target.
fn offers(state: &ChassisState, cache: &WidgetCache, form_name: &str) -> ActionDialogState {
    let (Some(file), Some(handle)) = (state.resources.as_ref(), state.designer.form()) else {
        return ActionDialogState::default();
    };
    let forms = file
        .forms
        .iter()
        .filter(|f| f.name != form_name)
        .map(|f| f.name.clone())
        .collect();
    let root = file.form(form_name).map(|f| f.root);
    let mut widgets: Vec<ActionWidget> = root
        .map(|root| subtree(file, root))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|object| {
            let name = symbol_of(file, object)?;
            let properties = cache
                .get(handle.id(object)?)?
                .properties()
                .into_iter()
                .filter(|p| p.name != NAME && settable(p.kind))
                .map(|p| (p.name, p.kind))
                .collect();

            Some(ActionWidget { name, properties })
        })
        .collect();

    widgets.sort_by(|a, b| a.name.cmp(&b.name));

    ActionDialogState {
        target: None,
        forms,
        widgets,
        actions: behaviors::action_names(file),
    }
}

/// Adds a line of text to the dialog.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `root` - The dialog's panel.
/// * `text` - The text.
/// * `bounds` - Where it goes.
///
/// # Returns
///
/// Its ID.
fn add_text<S: 'static>(
    engine: &mut Engine<S>,
    root: WidgetId,
    text: &str,
    bounds: Rect,
) -> WidgetId {
    let mut text = Text::new(text)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    text.set_color(Color::WHITE);
    engine.add_child_widget(root, text)
}

/// Returns the top of a line of the dialog: 0 is the Action choice, 1 to 4 the slots.
///
/// # Arguments
///
/// * `line` - The line.
///
/// # Returns
///
/// Its top, in pixels from the dialog's top.
fn line_y(line: usize) -> i32 {
    CHOICES_Y + line as i32 * (LINE_H as i32 + GAP)
}

/// Builds the dialog, hidden.  The caller marks it floating so the window's layout leaves it
/// where [`open`] puts it.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The dialog's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> ActionDialogIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let line = DIALOG_W - 2 * INSET as u32;
    let field_x = INSET + LABEL_W as i32;
    let field_w = line - LABEL_W;
    let title = add_text(engine, root, "", Rect::new(INSET, 12, line, 20));

    add_text(
        engine,
        root,
        "Action",
        Rect::new(INSET, line_y(0) + 3, LABEL_W, 20),
    );

    let options: Vec<String> = std::iter::once(WRITE_IT)
        .chain(KINDS)
        .map(str::to_string)
        .collect();
    let kind = engine.add_child_widget(
        root,
        ChoiceButton::new(options)
            .at(field_x, line_y(0))
            .size(field_w, LINE_H),
    );
    let mut labels = [root; SLOTS];
    let mut choices = [root; SLOTS];
    let mut fields = [root; SLOTS];

    for slot in 0..SLOTS {
        let y = line_y(slot + 1);

        labels[slot] = add_text(engine, root, "", Rect::new(INSET, y + 3, LABEL_W, 20));
        choices[slot] = engine.add_child_widget(
            root,
            ChoiceButton::new(Vec::<String>::new())
                .at(field_x, y)
                .size(field_w, LINE_H),
        );
        fields[slot] =
            engine.add_child_widget(root, TextField::new().at(field_x, y).size(field_w, LINE_H));
    }

    let preview_y = line_y(SLOTS + 1);
    let preview = add_text(engine, root, "", Rect::new(INSET, preview_y, line, 40));

    // The line of Rust is longer than the dialog is wide.
    if let Some(text) = engine.widgets().get_as_mut::<Text>(preview) {
        text.set_wrap(Wrap::Word);
    }

    let y = DIALOG_H as i32 - INSET - BUTTON.1 as i32;
    let message = add_text(engine, root, "", Rect::new(INSET, y - 30, line, 20));
    let face = |x: i32| Rect::new(x, y, BUTTON.0, BUTTON.1);
    let mut add_button = |label: &str, bounds: Rect| {
        let button = Button::new(label)
            .at(bounds.x, bounds.y)
            .size(bounds.w, bounds.h);

        engine.add_child_widget(root, button)
    };
    let show_code = add_button("Show Code", face(INSET));
    let cancel = add_button("Cancel", face(DIALOG_W as i32 - INSET - BUTTON.0 as i32));
    // OK is the default button: its ring reaches outside its face.
    let ok = add_button(
        "OK",
        default_button_bounds(face(DIALOG_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8)),
    );

    add_behavior(
        engine.widgets(),
        ok,
        Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(engine.widgets(), show_code, Behavior::DISMISSES_DIALOG);
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    ActionDialogIds {
        root,
        title,
        kind,
        labels,
        choices,
        fields,
        preview,
        message,
        show_code,
        ok,
        cancel,
    }
}

/// Changes a line of the dialog's text.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The text.
/// * `value` - What it says.
fn set_text(cache: &mut WidgetCache, id: WidgetId, value: &str) {
    if let Some(text) = cache.get_as_mut::<Text>(id)
        && text.get_text() != value
    {
        text.set_text(value.to_string());
    }
}

/// Returns the selected option of a choice, as offered.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `choice` - The choice button.
///
/// # Returns
///
/// Its text; `None` when nothing is selected.
fn selected_text(cache: &WidgetCache, choice: WidgetId) -> Option<String> {
    cache.get_as::<ChoiceButton>(choice)?.selected_text()
}

/// Returns what a slot's text field holds.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `field` - The text field.
///
/// # Returns
///
/// Its text.
fn field_text(cache: &WidgetCache, field: WidgetId) -> String {
    cache
        .get_as::<TextField>(field)
        .map(TextField::text)
        .unwrap_or_default()
}

/// Replaces a choice's options, keeping the option selected before when it is still offered.
///
/// A `_` in an option, such as `font_color`, is written `__` for the choice, which would
/// otherwise take it for a mnemonic marker.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `choice` - The choice button.
/// * `options` - Its new options.
/// * `preferred` - The option to select when the kept one is not offered.
fn offer(cache: &mut WidgetCache, choice: WidgetId, options: &[String], preferred: Option<&str>) {
    let kept = selected_text(cache, choice);
    // The choice shows its options without the markers.
    let count = cache
        .get_as::<ChoiceButton>(choice)
        .filter(|button| button.texts() != options)
        .map(|button| button.texts().len());

    if let Some(count) = count {
        for _ in 0..count {
            let _ = ChoiceButton::remove_item(cache, choice, 0);
        }

        for option in options {
            let _ = ChoiceButton::add_item(cache, choice, option.replace('_', "__"));
        }
    }

    let position = |text: &str| options.iter().position(|o| o == text);
    let index = kept
        .and_then(|kept| position(&kept))
        .or_else(|| preferred.and_then(position))
        .unwrap_or(0);

    if let Some(button) = cache.get_as_mut::<ChoiceButton>(choice) {
        button.set_selected((!options.is_empty()).then_some(index));
    }
}

/// Returns the kind of action chosen.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// One of [`KINDS`]; `None` for [`WRITE_IT`].
fn chosen_kind(state: &ChassisState, cache: &WidgetCache) -> Option<&'static str> {
    let text = selected_text(cache, state.ids.action_dialog.kind)?;

    KINDS.into_iter().find(|kind| *kind == text)
}

/// Returns the property chosen for Set a property, with its kind.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The widget, the property, and its kind; `None` while a choice is empty.
fn chosen_property(
    state: &ChassisState,
    cache: &WidgetCache,
) -> Option<(String, String, PropertyKind)> {
    let ids = state.ids.action_dialog;
    let widget = selected_text(cache, ids.choices[0])?;
    let property = selected_text(cache, ids.choices[1])?;
    let kind = state
        .action_dialog
        .widgets
        .iter()
        .find(|w| w.name == widget)?
        .properties
        .iter()
        .find(|(name, _)| *name == property)?
        .1;

    Some((widget, property, kind))
}

/// Returns the properties a property of a kind can be given the value of.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `kind` - The property's kind.
/// * `except` - The widget and property themselves, which are left out.
///
/// # Returns
///
/// Each as `Widget.property`.
fn sources_of(state: &ChassisState, kind: PropertyKind, except: (&str, &str)) -> Vec<String> {
    state
        .action_dialog
        .widgets
        .iter()
        .flat_map(|w| {
            w.properties
                .iter()
                .filter(move |(name, k)| *k == kind && (w.name.as_str(), name.as_str()) != except)
                .map(move |(name, _)| format!("{}.{name}", w.name))
        })
        .collect()
}

/// Works out what each slot shows for the chosen kind of action.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `kind` - The kind of action; `None` for [`WRITE_IT`].
///
/// # Returns
///
/// One [`Slot`] per slot.
fn slots(state: &ChassisState, cache: &WidgetCache, kind: Option<&str>) -> [Slot; SLOTS] {
    let offered = &state.action_dialog;
    let list = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut out = [Slot::Hidden, Slot::Hidden, Slot::Hidden, Slot::Hidden];

    match kind {
        Some("Show a form") => {
            out[0] = Slot::Choice("Form", offered.forms.clone());
            out[1] = Slot::Choice("Shown", list(&SHOWN));
        }
        Some("Close this form") => {
            out[0] = Slot::Choice(
                "Reports",
                list(&[Outcome::Accepted.label(), Outcome::Canceled.label()]),
            );
        }
        Some("Show a message") => out[0] = Slot::Field("Message"),
        Some("Set a property") => {
            let names = offered.widgets.iter().map(|w| w.name.clone()).collect();

            out[0] = Slot::Choice("Widget", names);

            let properties = selected_text(cache, state.ids.action_dialog.choices[0])
                .and_then(|widget| offered.widgets.iter().find(|w| w.name == widget))
                .map(|w| w.properties.iter().map(|(name, _)| name.clone()).collect())
                .unwrap_or_default();

            out[1] = Slot::Choice("Property", properties);

            if let Some((widget, property, kind)) = chosen_property(state, cache) {
                let mut sources = vec![A_VALUE.to_string()];

                sources.extend(sources_of(state, kind, (&widget, &property)));
                out[2] = Slot::Choice("To", sources);

                if selected_text(cache, state.ids.action_dialog.choices[2])
                    .is_none_or(|to| to == A_VALUE)
                {
                    out[3] = Slot::Field("Value");
                }
            }
        }
        Some("Run an action") => out[0] = Slot::Choice("Action", offered.actions.clone()),
        Some("Open a URL") => out[0] = Slot::Field("URL"),
        _ => {}
    }

    out
}

/// Works out the action the dialog's choices make.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The action, or why there is none yet.  `Ok(None)` is [`WRITE_IT`].
pub fn chosen(state: &ChassisState, cache: &WidgetCache) -> Result<Option<CommonAction>, String> {
    let ids = state.ids.action_dialog;
    let choice = |slot: usize| selected_text(cache, ids.choices[slot]);
    let field = |slot: usize| field_text(cache, ids.fields[slot]);
    let Some(kind) = chosen_kind(state, cache) else {
        return Ok(None);
    };
    let action = match kind {
        "Show a form" => CommonAction::ShowForm {
            form: choice(0).ok_or("The project has no other form to show.")?,
            modal: choice(1).as_deref() != Some(SHOWN[1]),
        },
        "Close this form" => CommonAction::CloseForm {
            outcome: choice(0)
                .and_then(|label| Outcome::from_label(&label))
                .unwrap_or(Outcome::Accepted),
        },
        "Show a message" if field(0).trim().is_empty() => {
            return Err("Type the message.".to_string());
        }
        "Show a message" => CommonAction::ShowMessage { text: field(0) },
        "Set a property" => {
            let (widget, property, kind) =
                chosen_property(state, cache).ok_or("Choose a widget and a property.")?;
            let value = match choice(2).filter(|to| to != A_VALUE) {
                Some(source) => {
                    let (widget, property) = source.split_once('.').ok_or("Choose a value.")?;

                    Value::Property {
                        widget: widget.to_string(),
                        property: property.to_string(),
                    }
                }
                None => Value::parse(kind, &field(3)).ok_or(match kind {
                    PropertyKind::Bool => "Type true or false.",
                    PropertyKind::Int => "Type a whole number.",
                    _ => "Type a number.",
                })?,
            };

            CommonAction::SetProperty {
                widget,
                property,
                value,
            }
        }
        "Run an action" => CommonAction::RunAction {
            action: choice(0).ok_or("The project has no actions yet: name one in a menu.")?,
        },
        "Open a URL" if field(0).trim().is_empty() => {
            return Err("Type the URL.".to_string());
        }
        _ => CommonAction::OpenUrl {
            url: field(0).trim().to_string(),
        },
    };

    Ok(Some(action))
}

/// Returns the lines of code an action's handler runs, for the preview: its body without the
/// comments, `use` lines, and indentation.
///
/// # Arguments
///
/// * `action` - The action.
/// * `module` - The form's module.
///
/// # Returns
///
/// The statements, on one line.
pub fn preview(action: &CommonAction, module: &str) -> String {
    action
        .body(module)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//") && !line.starts_with("use "))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Brings the dialog in step with its choices: which slots show, their options, the preview,
/// the message, and whether OK can be pressed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn show_choices(state: &ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.action_dialog;
    let Some(target) = &state.action_dialog.target else {
        return;
    };
    let kind = chosen_kind(state, cache);

    // Each slot's options depend on the one before, so they are offered in order.
    for slot in 0..SLOTS {
        let shown = slots(state, cache, kind)[slot].clone();
        let (label, choice, field) = match &shown {
            Slot::Hidden => ("", false, false),
            Slot::Choice(label, options) => {
                offer(cache, ids.choices[slot], options, None);
                (*label, true, false)
            }
            Slot::Field(label) => (*label, false, true),
        };

        set_text(cache, ids.labels[slot], label);

        for (id, visible) in [(ids.choices[slot], choice), (ids.fields[slot], field)] {
            if let Some(widget) = cache.get_mut(id)
                && widget.is_hidden() == visible
            {
                widget.set_hidden(!visible);
            }
        }
    }

    let module = form_module(&target.form_name);
    let (preview_text, message, ready) = match chosen(state, cache) {
        Ok(Some(action)) => (preview(&action, &module), String::new(), true),
        Ok(None) => (
            format!(
                "{}: Show Code or OK opens it in the Code tab.",
                target.handler
            ),
            String::new(),
            true,
        ),
        Err(why) => (String::new(), why, false),
    };

    set_text(cache, ids.preview, &preview_text);
    set_text(cache, ids.message, &message);

    if let Some(button) = cache.get_mut(ids.ok) {
        button.set_enabled(ready);
    }

    if let Some(button) = cache.get_mut(ids.show_code) {
        button.set_enabled(ready);
    }
}

/// Opens the dialog for an event of a widget of the open form.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `target` - The event.
/// * `current` - What its handler holds; `None` when it has none.
pub fn open(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    target: ActionTarget,
    current: Option<HandlerCode>,
) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let ids = state.ids.action_dialog;
    let window = ui
        .widgets()
        .get(ROOT_WIDGET_ID)
        .map_or_else(app::window_size, |root| root.get_size());

    if let Some(root) = ui.widgets().get_mut(ids.root) {
        root.set_origin(point(
            (window.w.saturating_sub(DIALOG_W) / 2) as i32,
            (window.h.saturating_sub(DIALOG_H) / 3) as i32,
        ));
    }

    let mut offered = offers(state, ui.widgets(), &target.form_name);
    let cache = ui.widgets();

    set_text(
        cache,
        ids.title,
        &format!("{} of {}: {}", target.event, target.widget, target.handler),
    );

    // Every choice and field starts empty, then shows the action in the code.
    for slot in 0..SLOTS {
        offer(cache, ids.choices[slot], &[], None);

        if let Some(field) = cache.get_as_mut::<TextField>(ids.fields[slot]) {
            field.set_text("");
        }
    }

    let written = match current {
        Some(HandlerCode::Written(action)) => Some(action),
        _ => None,
    };
    let kind_index = written
        .as_ref()
        .and_then(|action| KINDS.iter().position(|k| *k == action.kind()))
        .map_or(0, |at| at + 1);

    if let Some(button) = cache.get_as_mut::<ChoiceButton>(ids.kind) {
        button.set_selected(Some(kind_index));
    }

    offered.target = Some(target);
    state.action_dialog = offered;

    if let Some(action) = &written {
        select_action(state, ui.widgets(), action);
    }

    show_choices(state, ui.widgets());

    let _ = ui.open_modal(ids.root, move |state: &mut ChassisState, ui, by| {
        if by == ids.ok || by == ids.show_code {
            finish(state, ui, by == ids.show_code);
        }

        state.action_dialog = ActionDialogState::default();
    });
}

/// Shows an action in the dialog's slots, as the handler in the code has it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `action` - The action.
fn select_action(state: &ChassisState, cache: &mut WidgetCache, action: &CommonAction) {
    let ids = state.ids.action_dialog;
    let choose = |cache: &mut WidgetCache, slot: usize, option: String| {
        let kind = chosen_kind(state, cache);

        if let Slot::Choice(_, options) = &slots(state, cache, kind)[slot] {
            offer(cache, ids.choices[slot], options, Some(&option));
        }
    };
    let type_in = |cache: &mut WidgetCache, slot: usize, text: &str| {
        if let Some(field) = cache.get_as_mut::<TextField>(ids.fields[slot]) {
            field.set_text(text);
        }
    };

    match action {
        CommonAction::ShowForm { form, modal } => {
            choose(cache, 0, form.clone());
            choose(cache, 1, SHOWN[usize::from(!modal)].to_string());
        }
        CommonAction::CloseForm { outcome } => choose(cache, 0, outcome.label().to_string()),
        CommonAction::ShowMessage { text } => type_in(cache, 0, text),
        CommonAction::SetProperty {
            widget,
            property,
            value,
        } => {
            choose(cache, 0, widget.clone());
            choose(cache, 1, property.clone());

            match value {
                Value::Property { widget, property } => {
                    choose(cache, 2, format!("{widget}.{property}"));
                }
                Value::Text(text) => type_in(cache, 3, text),
                Value::Bool(on) => type_in(cache, 3, &on.to_string()),
                Value::Int(n) => type_in(cache, 3, &n.to_string()),
                Value::Float(n) => type_in(cache, 3, &n.to_string()),
            }
        }
        CommonAction::RunAction { action } => choose(cache, 0, action.clone()),
        CommonAction::OpenUrl { url } => type_in(cache, 0, url),
    }
}

/// Writes what the dialog was closed with, and shows the handler when asked.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `show` - Whether to show the handler in the Code tab afterwards.
fn finish(state: &mut ChassisState, ui: &mut Ui<ChassisState>, show: bool) {
    let Some(target) = state.action_dialog.target.clone() else {
        return;
    };

    match chosen(state, ui.widgets()) {
        Ok(Some(action)) => {
            match ActionEdit::new(state, target.clone(), action) {
                Ok(edit) => {
                    ui.push_command(edit, state);
                    resource_commands::sync_history(state, ui);
                }
                Err(reason) => {
                    state.message = reason.to_string();
                    app::refresh_status(ui.widgets(), state);
                    return;
                }
            }

            if show {
                handlers::open(state, ui, target.object, &target.event);
            }
        }
        Ok(None) => {
            handlers::open(state, ui, target.object, &target.event);
        }
        Err(reason) => {
            state.message = reason;
            app::refresh_status(ui.widgets(), state);
        }
    }
}

/// Makes the dialog follow its choices and fields.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: ActionDialogIds) {
    let refresh = |state: &mut ChassisState, ui: &mut Ui<ChassisState>| {
        if state.action_dialog.target.is_some() {
            show_choices(state, ui.widgets());
        }
    };

    for choice in std::iter::once(ids.kind).chain(ids.choices) {
        engine.on_selection_change(choice, refresh);
    }

    for field in ids.fields {
        engine.on_text_change(field, refresh);
    }
}

/// Writing a common action into an event's handler, as one undo step.  The form file does not
/// change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionEdit {
    /// The event.
    target: ActionTarget,
    /// The form's code before.
    before: String,
    /// The form's code after.
    after: String,
    /// What the step is called, such as `Show form Settings, modal`.
    description: String,
}

impl ActionEdit {
    /// Describes the change, without making it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state: the form's code.
    /// * `target` - The event.
    /// * `action` - The action to write.
    ///
    /// # Returns
    ///
    /// The command to push.
    ///
    /// # Errors
    ///
    /// The errors of [`behaviors::set`]: syntax errors in the code, a handler changed by hand, or
    /// a name Rust cannot use.
    pub fn new(
        state: &ChassisState,
        target: ActionTarget,
        action: CommonAction,
    ) -> Result<Self, ResourceError> {
        let before = code(state, target.form, &target.form_name);
        let after = behaviors::set(
            &before,
            &form_module(&target.form_name),
            &target.handler,
            target.params,
            &action,
        )?;
        let spec = action.spec();
        let mut description = spec[..1].to_uppercase();

        description.push_str(&spec[1..]);

        Ok(Self {
            target,
            before,
            after,
            description,
        })
    }

    /// Puts one side of the change in the form's code, and shows it.  The code is only replaced
    /// while it is the other side: code typed since is never lost.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `from` - The code the change starts from.
    /// * `to` - The code it makes.
    fn switch(&self, state: &mut ChassisState, ui: &mut Ui<ChassisState>, from: &str, to: &str) {
        let (form, name) = (self.target.form, self.target.form_name.clone());

        if code(state, form, &name) == from {
            view::replace_code(state, form, &name, to.to_string());
        } else {
            state.message = format!(
                "{} changed in the Code tab since: change it there",
                self.target.handler
            );
        }

        view::load(state, ui);
        placement::finish(state, ui);
    }
}

impl UndoCommand<ChassisState> for ActionEdit {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The action's description, such as `Show form Settings, modal`.
    fn description(&self) -> String {
        self.description.clone()
    }

    /// Makes the change.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        let (before, after) = (self.before.clone(), self.after.clone());

        self.switch(state, ui, &before, &after);
    }

    /// Takes the change back.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        let (before, after) = (self.before.clone(), self.after.clone());

        self.switch(state, ui, &after, &before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_is_the_code_without_comments_or_use_lines() {
        let action = CommonAction::ShowForm {
            form: "Settings".into(),
            modal: true,
        };

        assert_eq!(
            preview(&action, "main_window"),
            "common_actions::show_form(ui, ids::forms::SETTINGS, true);"
        );
    }

    #[test]
    fn only_simple_kinds_can_be_set() {
        assert!(settable(PropertyKind::Text));
        assert!(settable(PropertyKind::Float));
        assert!(!settable(PropertyKind::Color));
    }
}
