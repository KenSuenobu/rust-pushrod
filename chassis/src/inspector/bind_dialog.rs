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

//! # The Bind dialog
//!
//! Each property row of the selected widget has a bind button, a link mark at the right of its
//! name ([`marks`]).  Clicking it opens this dialog: choose the widget and property it follows,
//! and a converter.  **Bind** writes the line of Rust ([`bindings::set`]); **Unbind** takes it
//! out.  Either is one undo step ([`BindingEdit`]).  The form file is not changed.
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title      Text           "Bind text of VolumeLabel"
//!    ├── Source     ChoiceButton   the form's other named widgets
//!    ├── Property   ChoiceButton   the source's properties that fit the target
//!    ├── Converter  ChoiceButton   as is, not, number to text: the ones that fit
//!    ├── preview    Text           the line of Rust Bind writes
//!    ├── message    Text           why it cannot bind, when it cannot
//!    ├── unbind     Button         Unbind  (when the property is bound)
//!    ├── bind       Button         Bind    (Return)
//!    └── cancel     Button         Cancel  (Escape)
//! ```
//!
//! ```mermaid
//! flowchart LR
//!     button[Bind button clicked] --> open[open]
//!     open --> choose[Source, property, converter]
//!     choose -->|Bind| set[BindingEdit: the line written]
//!     open -->|Unbind| remove[BindingEdit: the line removed]
//!     set --> code[The form's code]
//!     remove --> code
//!     code --> marks[Link marks in the grid]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::form::codegen::constant_name;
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

use crate::app::{self, ChassisState};
use crate::code::view;
use crate::designer::history::subtree;
use crate::designer::placement;
use crate::inspector::bindings::{self, Binding, Converter};
use crate::inspector::grid::{NAME, Snapshot};
use crate::name_prompt::add_behavior;
use crate::project::form_module;
use crate::project::resources::ResourceError;
use crate::resource_commands;

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 560;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 280;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The width of a choice's label, in pixels.
const LABEL_W: u32 = 100;

/// The height of a line: text and each choice, in pixels.
const LINE_H: u32 = 26;

/// The top of the first choice, in pixels.
const CHOICES_Y: i32 = 48;

/// The size of each button, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// What the dialog says when the form has no other named widget with a property that fits.
pub const NO_SOURCES: &str = "No other named widget has a property that fits.";

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindDialogIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The title.
    pub title: WidgetId,
    /// The source widget's choice.
    pub source: WidgetId,
    /// The source property's choice.
    pub property: WidgetId,
    /// The converter's choice.
    pub converter: WidgetId,
    /// The line of Rust that Bind writes.
    pub preview: WidgetId,
    /// Why the property cannot be bound, when it cannot.
    pub message: WidgetId,
    /// The Unbind button.
    pub unbind: WidgetId,
    /// The Bind button.
    pub bind: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
}

/// The property being bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindTarget {
    /// The form's stable ID.
    pub form: u32,
    /// The form's name.
    pub form_name: String,
    /// The widget's name, such as `VolumeLabel`.
    pub widget: String,
    /// Its constant, such as `VOLUME_LABEL`.
    pub constant: String,
    /// The property's name, such as `text`.
    pub property: String,
    /// The kind of value it holds.
    pub kind: PropertyKind,
}

/// A widget the target can follow, with the properties it can follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The widget's name, such as `VolumeSlider`.
    pub widget: String,
    /// Its constant, such as `VOLUME_SLIDER`.
    pub constant: String,
    /// Its properties with at least one converter that fits the target, with their kinds.
    pub properties: Vec<(String, PropertyKind)>,
}

/// What the open dialog binds, and what it offers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BindDialogState {
    /// The property being bound; `None` while the dialog is closed.
    pub target: Option<BindTarget>,
    /// The widgets it can follow, by name.
    pub sources: Vec<Source>,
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
/// The name, such as `VolumeSlider`; `None` when it has none.
fn symbol_of(file: &FormFile, object: u32) -> Option<String> {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == object)
        .map(|s| s.name.clone())
}

/// Returns the converters that carry a value from one kind of property to another.
///
/// # Arguments
///
/// * `source` - The source property's kind.
/// * `target` - The target property's kind.
///
/// # Returns
///
/// The converters that fit, in [`Converter::ALL`] order.
pub fn converters_for(source: PropertyKind, target: PropertyKind) -> Vec<Converter> {
    Converter::ALL
        .into_iter()
        .filter(|c| c.fits(source, target))
        .collect()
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

/// Works out which properties of the inspected widget get a bind button, and which are bound.
///
/// Only one widget at a time is bound, never the form itself, and it must have a name: the line
/// of Rust names its constant.  The name row has no bind button.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `snap` - What the property grid shows.
///
/// # Returns
///
/// The properties with a bind button, and the properties the form's code binds, with a link mark.
pub fn marks(
    state: &ChassisState,
    cache: &WidgetCache,
    snap: &Snapshot,
) -> (Vec<String>, Vec<String>) {
    let none = (Vec::new(), Vec::new());
    let (Some(widget), Some(file), Some(handle)) =
        (snap.widget, state.resources.as_ref(), state.designer.form())
    else {
        return none;
    };

    if snap.root || !snap.others.is_empty() {
        return none;
    }

    let (Some(name), Some(form)) = (symbol_of(file, snap.object), file.form(handle.name())) else {
        return none;
    };
    let Ok(constant) = constant_name(&name) else {
        return none;
    };
    let bindable = cache
        .get(widget)
        .map(|w| {
            w.properties()
                .into_iter()
                .map(|p| p.name)
                .filter(|p| p != NAME)
                .collect()
        })
        .unwrap_or_default();
    let linked = bindings::bound_properties(&code(state, form.id, &form.name), &constant)
        .into_iter()
        .map(|(property, _)| property)
        .collect();

    (bindable, linked)
}

/// Works out the property the dialog binds, and the widgets it can follow.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `property` - The property's name.
///
/// # Returns
///
/// The target and its sources; `None` when the inspected widget cannot be bound.
pub fn target_of(
    state: &ChassisState,
    cache: &WidgetCache,
    property: &str,
) -> Option<(BindTarget, Vec<Source>)> {
    let snap = state.properties.snapshot();
    let (file, handle) = (state.resources.as_ref()?, state.designer.form()?);

    if snap.root || !snap.others.is_empty() {
        return None;
    }

    let form = file.form(handle.name())?;
    let widget = symbol_of(file, snap.object)?;
    let kind = cache
        .get(snap.widget?)?
        .properties()
        .into_iter()
        .find(|p| p.name == property)?
        .kind;
    let target = BindTarget {
        form: form.id,
        form_name: form.name.clone(),
        constant: constant_name(&widget).ok()?,
        widget,
        property: property.to_string(),
        kind,
    };
    let mut sources: Vec<Source> = subtree(file, form.root)
        .into_iter()
        .filter(|&object| object != snap.object && object != form.root)
        .filter_map(|object| {
            let widget = symbol_of(file, object)?;
            let properties: Vec<(String, PropertyKind)> = cache
                .get(handle.id(object)?)?
                .properties()
                .into_iter()
                .filter(|p| p.name != NAME && !converters_for(p.kind, kind).is_empty())
                .map(|p| (p.name, p.kind))
                .collect();

            let constant = constant_name(&widget).ok()?;

            (!properties.is_empty()).then_some(Source {
                constant,
                widget,
                properties,
            })
        })
        .collect();

    sources.sort_by(|a, b| a.widget.cmp(&b.widget));

    Some((target, sources))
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
pub fn build<S: 'static>(engine: &mut Engine<S>) -> BindDialogIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let line = DIALOG_W - 2 * INSET as u32;
    let title = add_text(engine, root, "", Rect::new(INSET, 12, line, 20));
    let mut choices = [root; 3];

    for (slot, label) in ["Source", "Property", "Converter"].into_iter().enumerate() {
        let y = CHOICES_Y + slot as i32 * (LINE_H as i32 + 8);

        add_text(engine, root, label, Rect::new(INSET, y + 3, LABEL_W, 20));
        choices[slot] = engine.add_child_widget(
            root,
            ChoiceButton::new(Vec::<String>::new())
                .at(INSET + LABEL_W as i32, y)
                .size(line - LABEL_W, LINE_H),
        );
    }

    let preview_y = CHOICES_Y + 3 * (LINE_H as i32 + 8) + 4;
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
    let unbind = add_button("Unbind", face(INSET));
    let cancel = add_button("Cancel", face(DIALOG_W as i32 - INSET - BUTTON.0 as i32));
    // Bind is the default button: its ring reaches outside its face.
    let bind = add_button(
        "Bind",
        default_button_bounds(face(DIALOG_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8)),
    );

    add_behavior(
        engine.widgets(),
        bind,
        Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(engine.widgets(), unbind, Behavior::DISMISSES_DIALOG);
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    BindDialogIds {
        root,
        title,
        source: choices[0],
        property: choices[1],
        converter: choices[2],
        preview,
        message,
        unbind,
        bind,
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

/// Returns the selected option of a choice.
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

/// Replaces a choice's options, unless it has them already, and selects one.
///
/// A `_` in an option, such as `font_color`, is written `__` for the choice, which would
/// otherwise take it for a mnemonic marker.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `choice` - The choice button.
/// * `options` - Its new options, as shown.
/// * `index` - The option to select; the last when there are fewer, none when there are none.
fn set_options(cache: &mut WidgetCache, choice: WidgetId, options: &[String], index: usize) {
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

    if let Some(button) = cache.get_as_mut::<ChoiceButton>(choice) {
        button.set_selected((!options.is_empty()).then(|| index.min(options.len() - 1)));
    }
}

/// Replaces a choice's options, keeping the option selected before when it is still offered.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `choice` - The choice button.
/// * `options` - Its new options.
/// * `preferred` - The option to select otherwise.
fn offer(cache: &mut WidgetCache, choice: WidgetId, options: &[String], preferred: Option<&str>) {
    let position = |text: &str| options.iter().position(|o| o == text);
    let index = selected_text(cache, choice)
        .and_then(|kept| position(&kept))
        .or_else(|| preferred.and_then(position))
        .unwrap_or(0);

    set_options(cache, choice, options, index);
}

/// Returns the binding the dialog's choices make.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The binding; `None` while a choice is empty.
pub fn chosen(state: &ChassisState, cache: &WidgetCache) -> Option<Binding> {
    let ids = state.ids.bind_dialog;
    let target = state.bind_dialog.target.as_ref()?;
    let widget = selected_text(cache, ids.source)?;
    let source = state
        .bind_dialog
        .sources
        .iter()
        .find(|s| s.widget == widget)?;
    let property = selected_text(cache, ids.property)?;
    let label = selected_text(cache, ids.converter)?;

    Some(Binding {
        source: source.constant.clone(),
        source_property: property,
        target: target.constant.clone(),
        target_property: target.property.clone(),
        converter: Converter::ALL.into_iter().find(|c| c.label() == label)?,
    })
}

/// Brings the dialog's choices in step: the chosen widget's properties, the converters that fit
/// the chosen property, the line of Rust, and whether Bind can be pressed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `preferred` - The property and converter to select when the choices do not have one yet,
///   such as those of the binding already in the code.
fn show_choices(
    state: &ChassisState,
    cache: &mut WidgetCache,
    preferred: Option<(&str, Converter)>,
) {
    let ids = state.ids.bind_dialog;
    let Some(target) = &state.bind_dialog.target else {
        return;
    };
    let source = selected_text(cache, ids.source).and_then(|widget| {
        state
            .bind_dialog
            .sources
            .iter()
            .find(|s| s.widget == widget)
    });
    let properties: Vec<String> = source
        .map(|s| s.properties.iter().map(|(name, _)| name.clone()).collect())
        .unwrap_or_default();

    offer(cache, ids.property, &properties, preferred.map(|(p, _)| p));

    let kind = selected_text(cache, ids.property).and_then(|property| {
        source?
            .properties
            .iter()
            .find(|(name, _)| *name == property)
            .map(|(_, kind)| *kind)
    });
    let converters: Vec<String> = kind
        .map(|kind| converters_for(kind, target.kind))
        .unwrap_or_default()
        .into_iter()
        .map(|c| c.label().to_string())
        .collect();

    offer(
        cache,
        ids.converter,
        &converters,
        preferred.map(|(_, c)| c.label()),
    );

    let binding = chosen(state, cache);

    set_text(
        cache,
        ids.preview,
        &binding.as_ref().map(Binding::line).unwrap_or_default(),
    );

    if let Some(button) = cache.get_mut(ids.bind) {
        button.set_enabled(binding.is_some() && !edited(state));
    }
}

/// Says whether the target's binding is a line changed by hand, which the dialog cannot change.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// `true` when the code binds the target with an edited line.
fn edited(state: &ChassisState) -> bool {
    state.bind_dialog.target.as_ref().is_some_and(|target| {
        bindings::binding_of(
            &code(state, target.form, &target.form_name),
            &target.constant,
            &target.property,
        )
        .is_some_and(|found| found.edited)
    })
}

/// Opens the dialog for a property of the inspected widget.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `property` - The property's name.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>, property: &str) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let Some((target, sources)) = target_of(state, ui.widgets(), property) else {
        return;
    };
    let ids = state.ids.bind_dialog;
    let module = form_module(&target.form_name);
    let existing = bindings::binding_of(
        &code(state, target.form, &target.form_name),
        &target.constant,
        &target.property,
    );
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

    let cache = ui.widgets();

    set_text(
        cache,
        ids.title,
        &format!("Bind {} of {}", target.property, target.widget),
    );

    let message = match &existing {
        Some(found) if found.edited => format!(
            "Line {} of {module}.rs was changed in code: change the binding there.",
            found.line
        ),
        _ if sources.is_empty() => NO_SOURCES.to_string(),
        Some(found) => format!("Bound on line {} of {module}.rs.", found.line),
        None => String::new(),
    };

    set_text(cache, ids.message, &message);

    if let Some(button) = cache.get_mut(ids.unbind) {
        button.set_enabled(existing.as_ref().is_some_and(|found| !found.edited));
    }

    let names: Vec<String> = sources.iter().map(|s| s.widget.clone()).collect();
    let current = existing.as_ref().and_then(|found| {
        sources
            .iter()
            .position(|s| s.constant == found.binding.source)
    });

    // Each choice is emptied, so the binding in the code (or the first option) is selected.
    for choice in [ids.source, ids.property, ids.converter] {
        set_options(cache, choice, &[], 0);
    }

    set_options(cache, ids.source, &names, current.unwrap_or(0));
    state.bind_dialog = BindDialogState {
        target: Some(target),
        sources,
    };

    let preferred = existing.as_ref().map(|found| {
        (
            found.binding.source_property.as_str(),
            found.binding.converter,
        )
    });

    show_choices(state, ui.widgets(), preferred);

    let _ = ui.open_modal(ids.root, move |state: &mut ChassisState, ui, by| {
        let change = if by == ids.bind {
            chosen(state, ui.widgets()).map(Some)
        } else if by == ids.unbind {
            Some(None)
        } else {
            None
        };

        if let Some(after) = change {
            apply(state, ui, after);
        }

        state.bind_dialog = BindDialogState::default();
    });
}

/// Pushes the change the dialog was closed with, or says in the status bar why it cannot be made.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `after` - The new binding; `None` to unbind.
fn apply(state: &mut ChassisState, ui: &mut Ui<ChassisState>, after: Option<Binding>) {
    let Some(target) = state.bind_dialog.target.clone() else {
        return;
    };

    match BindingEdit::new(state, target, after) {
        Ok(edit) => {
            ui.push_command(edit, state);
            resource_commands::sync_history(state, ui);
        }
        Err(reason) => {
            state.message = reason.to_string();
            app::refresh_status(ui.widgets(), state);
        }
    }
}

/// Makes the dialog's choices follow each other.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: BindDialogIds) {
    for choice in [ids.source, ids.property, ids.converter] {
        engine.on_selection_change(choice, |state: &mut ChassisState, ui| {
            if state.bind_dialog.target.is_some() {
                show_choices(state, ui.widgets(), None);
            }
        });
    }
}

/// Binding or unbinding a property: a line of the form's code written, replaced, or removed, as
/// one undo step.  The form file does not change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingEdit {
    /// The property.
    target: BindTarget,
    /// Its binding before; `None` when it had none.
    before: Option<Binding>,
    /// Its binding after; `None` to unbind.
    after: Option<Binding>,
}

impl BindingEdit {
    /// Describes a change, without making it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state: the form's code.
    /// * `target` - The property.
    /// * `after` - Its new binding; `None` to unbind.
    ///
    /// # Returns
    ///
    /// The command to push.
    ///
    /// # Errors
    ///
    /// A [`ResourceError`] when the code has syntax errors, or the property's line was changed
    /// by hand.
    pub fn new(
        state: &ChassisState,
        target: BindTarget,
        after: Option<Binding>,
    ) -> Result<Self, ResourceError> {
        let source = code(state, target.form, &target.form_name);
        let before = bindings::binding_of(&source, &target.constant, &target.property);

        // Refused now, rather than when the step is made.
        Self::write(&source, &target, after.as_ref())?;

        Ok(Self {
            before: before.map(|found| found.binding),
            target,
            after,
        })
    }

    /// Makes a form's code bind a property one way.
    ///
    /// # Arguments
    ///
    /// * `source` - The form's code.
    /// * `target` - The property.
    /// * `binding` - Its binding; `None` for none.
    ///
    /// # Returns
    ///
    /// The new code.
    ///
    /// # Errors
    ///
    /// The errors of [`bindings::set`] and [`bindings::remove`].
    fn write(
        source: &str,
        target: &BindTarget,
        binding: Option<&Binding>,
    ) -> Result<String, ResourceError> {
        let module = form_module(&target.form_name);

        match binding {
            Some(binding) => bindings::set(source, &module, binding),
            None => bindings::remove(source, &module, &target.constant, &target.property),
        }
    }

    /// Writes one side of the change to the form's code, and shows it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `binding` - The binding to make; `None` for none.
    fn switch(
        &self,
        state: &mut ChassisState,
        ui: &mut Ui<ChassisState>,
        binding: Option<&Binding>,
    ) {
        let (form, name) = (self.target.form, self.target.form_name.clone());
        let source = code(state, form, &name);

        match Self::write(&source, &self.target, binding) {
            Ok(text) if text != source => view::replace_code(state, form, &name, text),
            Ok(_) => {}
            Err(reason) => state.message = reason.to_string(),
        }

        view::load(state, ui);
        placement::finish(state, ui);
    }
}

impl UndoCommand<ChassisState> for BindingEdit {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description, such as `Bind text of VolumeLabel`.
    fn description(&self) -> String {
        let verb = if self.after.is_some() {
            "Bind"
        } else {
            "Unbind"
        };

        format!("{verb} {} of {}", self.target.property, self.target.widget)
    }

    /// Makes the change.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.switch(state, ui, self.after.as_ref());
    }

    /// Takes the change back.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.switch(state, ui, self.before.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slider_s_value_fits_a_label_s_text_as_number_to_text() {
        assert_eq!(
            converters_for(PropertyKind::Float, PropertyKind::Text),
            [Converter::NumberToText]
        );
    }

    #[test]
    fn a_check_box_fits_enabled_as_is_or_not() {
        assert_eq!(
            converters_for(PropertyKind::Bool, PropertyKind::Bool),
            [Converter::AsIs, Converter::Not]
        );
    }

    #[test]
    fn a_color_fits_only_a_color() {
        assert_eq!(
            converters_for(PropertyKind::Color, PropertyKind::Color),
            [Converter::AsIs]
        );
        assert!(converters_for(PropertyKind::Color, PropertyKind::Text).is_empty());
    }
}
