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

//! # Accessibility and usability checks
//!
//! A form that works with the mouse can still fail keyboard and screen-reader users.  These
//! checks find the usual problems while the form is designed, when they are cheapest to fix.
//! The [checks panel](super::checks_panel) lists them, form by form, and `chassis check` prints
//! them (see [`cli`](crate::cli)).
//!
//! | Check | [`CheckKind`] | A problem when |
//! |---|---|---|
//! | Label | [`NoLabel`](CheckKind::NoLabel) | a widget that takes the keyboard shows no text of its own (its accessible name is empty), and no label comes before it |
//! | Tab order | [`NotInTabOrder`](CheckKind::NotInTabOrder) | a widget whose type takes the keyboard has its Focusable flag turned off, so Tab never reaches it |
//! | Mnemonics | [`DuplicateMnemonic`](CheckKind::DuplicateMnemonic) | two widgets of the form underline the same letter |
//! | Default button | [`NoDefaultButton`](CheckKind::NoDefaultButton) | a dialog has no widget that Return activates |
//! | Cancel button | [`NoCancelButton`](CheckKind::NoCancelButton) | a dialog has no widget that Escape activates |
//! | Size | [`TooSmall`](CheckKind::TooSmall) | a widget that takes the keyboard is narrower or shorter than [`MIN_TARGET`] pixels |
//!
//! * **The form is checked as it runs.**  Each form is loaded into a widget tree of its own,
//!   with no window, exactly as the application loads it ([`check_form`]).  The checks ask the
//!   widgets themselves what they are: whether they take the keyboard, their accessible name,
//!   their mnemonic, and their size.
//! * **A label labels the next widget.**  In Pushrod, a label's mnemonic moves the keyboard to
//!   the next widget after it that takes the keyboard.  So a widget counts as labelled when,
//!   going back through the form in Tab order, a label comes before any other widget that takes
//!   the keyboard.
//! * **Dialogs.**  Every form that the project settings do not name as a window is a dialog
//!   (see [`windows`](crate::project::windows)); only dialogs need a default and a cancel button.
//!   Those two problems point at the form itself.
//! * **Laid-out widgets keep their size.**  A widget inside a container with a layout manager
//!   is sized by the layout when the form runs, so its stored size is not checked.
//!
//! ```mermaid
//! flowchart LR
//!     file[Resource file] --> load[Load each form, no window]
//!     load --> label[Label]
//!     load --> tab[Tab order]
//!     load --> mnemonic[Mnemonics]
//!     load --> buttons[Default and cancel buttons]
//!     load --> size[Size]
//!     label --> problems[Problems, form by form]
//!     tab --> problems
//!     mnemonic --> problems
//!     buttons --> problems
//!     size --> problems
//!     problems --> panel[Checks panel: a click selects the widget]
//!     problems --> cli[chassis check]
//! ```

use std::collections::HashMap;

use pushrod::accessibility::Role;
use pushrod::cache::WidgetCache;
use pushrod::form::loader::{self, stored_spec};
use pushrod::form::{FormFile, FormHandle, NO_OBJECT, SymbolKind};
use pushrod::geometry::size;
use pushrod::registry::WidgetRegistry;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, Widget, WidgetId};

use crate::designer::history::subtree;
use crate::designer::selection::display_type;
use crate::project::Project;
use crate::project::windows::FormRole;

/// The smallest width and height, in pixels, of a widget that takes the keyboard.  A smaller
/// one is hard to hit with the pointer and hard to see when it has the focus.
pub const MIN_TARGET: u32 = 16;

/// The size of the window the forms are loaded into while they are checked.  It only has to
/// hold them; nothing is drawn.
const CHECK_WINDOW: (u32, u32) = (1024, 768);

/// What a problem is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CheckKind {
    /// A widget that takes the keyboard has no accessible name and no label before it.
    NoLabel,
    /// A widget whose type takes the keyboard has its Focusable flag turned off.
    NotInTabOrder,
    /// A widget's mnemonic is also another widget's.
    DuplicateMnemonic,
    /// A dialog has no default button, which Return activates.
    NoDefaultButton,
    /// A dialog has no cancel button, which Escape activates.
    NoCancelButton,
    /// A widget that takes the keyboard is smaller than [`MIN_TARGET`].
    TooSmall,
    /// The form could not be loaded, so it was not checked.
    NotChecked,
}

impl CheckKind {
    /// Every kind, in the order a form's problems are listed.
    pub const ALL: [CheckKind; 7] = [
        CheckKind::NotChecked,
        CheckKind::NoLabel,
        CheckKind::NotInTabOrder,
        CheckKind::DuplicateMnemonic,
        CheckKind::NoDefaultButton,
        CheckKind::NoCancelButton,
        CheckKind::TooSmall,
    ];

    /// Returns the check's name, as the documentation and the command line show it.
    ///
    /// # Returns
    ///
    /// Such as `label` or `tab order`.
    pub fn title(self) -> &'static str {
        match self {
            CheckKind::NoLabel => "label",
            CheckKind::NotInTabOrder => "tab order",
            CheckKind::DuplicateMnemonic => "mnemonic",
            CheckKind::NoDefaultButton => "default button",
            CheckKind::NoCancelButton => "cancel button",
            CheckKind::TooSmall => "size",
            CheckKind::NotChecked => "not checked",
        }
    }
}

/// One problem found on a form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckProblem {
    /// What the problem is about.
    pub kind: CheckKind,
    /// The form's name.
    pub form: String,
    /// The object the problem is on: a widget, or the form's root for a problem of the whole
    /// form.  Choosing the problem selects it.
    pub object: u32,
    /// The widget's name, such as `NameField` or `Text Field 3`; empty for the form's root.
    pub widget: String,
    /// What is wrong, in one line, such as `has no label`.
    pub message: String,
}

impl CheckProblem {
    /// Returns the problem's row in the checks panel, under its form's heading.
    ///
    /// # Returns
    ///
    /// The widget and the message, such as `NameField: has no label …`; only the message for a
    /// problem of the whole form.
    pub fn text(&self) -> String {
        if self.widget.is_empty() {
            self.message.clone()
        } else {
            format!("{}: {}", self.widget, self.message)
        }
    }
}

impl std::fmt::Display for CheckProblem {
    /// Writes the form, the widget, and the message, such as
    /// `ContactDialog ▸ NameField: has no label …`, as `chassis check` prints it.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.widget.is_empty() {
            write!(f, "{}: {}", self.form, self.message)
        } else {
            write!(f, "{} ▸ {}: {}", self.form, self.widget, self.message)
        }
    }
}

/// Returns a widget's name: its ID symbol, or its type and object number when it has none.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The name, such as `OkButton`, or `Button 3`.
pub fn widget_label(file: &FormFile, object: u32) -> String {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == object)
        .map_or_else(
            || {
                let kind = file
                    .objects
                    .get(object as usize)
                    .map_or_else(String::new, |record| display_type(&record.type_name));

                format!("{kind} {object}")
            },
            |s| s.name.clone(),
        )
}

/// A form loaded into a widget tree of its own, for checking.
struct Loaded {
    /// The widget tree.
    cache: WidgetCache,
    /// The loaded form.
    handle: FormHandle,
}

impl Loaded {
    /// Loads a form into a new widget tree, with no window.
    ///
    /// # Arguments
    ///
    /// * `file` - The resource file.
    /// * `registry` - The widget registry that creates each object.
    /// * `form` - The form's name.
    ///
    /// # Returns
    ///
    /// The loaded form.
    ///
    /// # Errors
    ///
    /// The loader's error, as text, if the form cannot be loaded.
    fn new(file: &FormFile, registry: &WidgetRegistry, form: &str) -> Result<Self, String> {
        let mut cache = WidgetCache::new();
        let window = cache.add(Box::new(RootWidget::new(size(
            CHECK_WINDOW.0,
            CHECK_WINDOW.1,
        ))));
        let handle =
            loader::load(&mut cache, registry, window, file, form).map_err(|e| e.to_string())?;

        Ok(Self { cache, handle })
    }

    /// Returns the loaded widget of an object.
    ///
    /// # Arguments
    ///
    /// * `object` - The object number.
    ///
    /// # Returns
    ///
    /// The widget; `None` if the object is not on the form.
    fn widget(&self, object: u32) -> Option<&dyn Widget> {
        self.cache.get(self.handle.id(object)?)
    }
}

/// Returns whether a widget is a label: a widget whose mnemonic moves the keyboard to the next
/// widget, rather than activating itself.
///
/// # Arguments
///
/// * `widget` - The widget.
///
/// # Returns
///
/// `true` for a label with text.
fn is_label(widget: &dyn Widget) -> bool {
    let info = widget.accessibility();

    (info.role == Role::Label || !widget.mnemonic_activates()) && !info.name.trim().is_empty()
}

/// Returns whether a widget takes the keyboard, by its flags; a disabled or hidden one still
/// counts, since it may be enabled or shown later.
///
/// # Arguments
///
/// * `widget` - The widget.
///
/// # Returns
///
/// `true` if the widget is [`Behavior::FOCUSABLE`].
fn takes_keyboard(widget: &dyn Widget) -> bool {
    widget.behavior().contains(Behavior::FOCUSABLE)
}

/// Checks one form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `registry` - The widget registry that creates each object.
/// * `form` - The form's name.
/// * `dialog` - `true` if the form is a dialog, which needs a default and a cancel button.
///
/// # Returns
///
/// The problems, grouped by [`CheckKind::ALL`]'s order, each group in Tab order.  A form that
/// cannot be loaded has one [`CheckKind::NotChecked`] problem; a form that is not in the file
/// has none.
pub fn check_form(
    file: &FormFile,
    registry: &WidgetRegistry,
    form: &str,
    dialog: bool,
) -> Vec<CheckProblem> {
    let Some(entry) = file.form(form) else {
        return Vec::new();
    };
    let root = entry.root;
    let problem = |kind: CheckKind, object: u32, message: String| CheckProblem {
        kind,
        form: form.to_string(),
        object,
        widget: if object == root {
            String::new()
        } else {
            widget_label(file, object)
        },
        message,
    };
    let loaded = match Loaded::new(file, registry, form) {
        Ok(loaded) => loaded,
        Err(error) => {
            return vec![problem(
                CheckKind::NotChecked,
                root,
                format!("could not be loaded, so it was not checked: {error}"),
            )];
        }
    };
    // The widgets in Tab order: the loader builds them depth first, so their IDs ascend.
    let mut order: Vec<(WidgetId, u32)> = subtree(file, root)
        .into_iter()
        .filter(|&object| object != root)
        .filter_map(|object| Some((loaded.handle.id(object)?, object)))
        .collect();

    order.sort_unstable();

    let order: Vec<u32> = order.into_iter().map(|(_, object)| object).collect();
    let mut problems = Vec::new();

    problems.extend(unlabelled(&loaded, &order).into_iter().map(|object| {
        problem(
            CheckKind::NoLabel,
            object,
            "has no label: put a label just before it in Tab order, or give it text of its own"
                .to_string(),
        )
    }));
    problems.extend(
        not_in_tab_order(file, registry, form, &loaded, &order)
            .into_iter()
            .map(|object| {
                problem(
                    CheckKind::NotInTabOrder,
                    object,
                    "takes the keyboard, but its Focusable flag is off, so Tab never reaches it"
                        .to_string(),
                )
            }),
    );
    problems.extend(duplicate_mnemonics(&loaded, &order).into_iter().map(
        |(object, key, first)| {
            problem(
                CheckKind::DuplicateMnemonic,
                object,
                format!(
                    "mnemonic Alt+{} is also {}'s",
                    key.to_uppercase(),
                    widget_label(file, first)
                ),
            )
        },
    ));

    if dialog {
        let has = |flag: Behavior| {
            order
                .iter()
                .filter_map(|&object| loaded.widget(object))
                .any(|widget| widget.behavior().contains(flag))
        };

        if !has(Behavior::DEFAULT_ACTION) {
            problems.push(problem(
                CheckKind::NoDefaultButton,
                root,
                "the dialog has no default button, which Return activates".to_string(),
            ));
        }

        if !has(Behavior::CANCEL_ACTION) {
            problems.push(problem(
                CheckKind::NoCancelButton,
                root,
                "the dialog has no cancel button, which Escape activates".to_string(),
            ));
        }
    }

    problems.extend(
        too_small(file, &loaded, &order)
            .into_iter()
            .map(|(object, w, h)| {
                problem(
                    CheckKind::TooSmall,
                    object,
                    format!("is {w} × {h} pixels, smaller than {MIN_TARGET} × {MIN_TARGET}"),
                )
            }),
    );

    problems
}

/// Finds the widgets that take the keyboard but have no accessible name and no label before
/// them in Tab order.
///
/// # Arguments
///
/// * `loaded` - The loaded form.
/// * `order` - The form's objects in Tab order, without its root.
///
/// # Returns
///
/// Their object numbers, in Tab order.
fn unlabelled(loaded: &Loaded, order: &[u32]) -> Vec<u32> {
    let mut found = Vec::new();

    for (at, &object) in order.iter().enumerate() {
        let Some(widget) = loaded.widget(object) else {
            continue;
        };

        if !takes_keyboard(widget) || !widget.accessibility().name.trim().is_empty() {
            continue;
        }

        // Back through the form: a label before any other widget that takes the keyboard.
        let labelled = order[..at]
            .iter()
            .rev()
            .filter_map(|&before| loaded.widget(before))
            .find(|before| is_label(*before) || takes_keyboard(*before))
            .is_some_and(is_label);

        if !labelled {
            found.push(object);
        }
    }

    found
}

/// Finds the widgets whose type takes the keyboard but whose stored flags turn Focusable off.
///
/// The form is loaded a second time with every object's stored flags cleared, so each widget
/// has its type's own flags; those are compared with the flags it has on the form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `registry` - The widget registry.
/// * `form` - The form's name.
/// * `loaded` - The form as stored.
/// * `order` - The form's objects in Tab order, without its root.
///
/// # Returns
///
/// Their object numbers, in Tab order; empty if the form cannot be loaded again.
fn not_in_tab_order(
    file: &FormFile,
    registry: &WidgetRegistry,
    form: &str,
    loaded: &Loaded,
    order: &[u32],
) -> Vec<u32> {
    let mut plain = file.clone();

    for &object in order {
        if let Some(record) = plain.objects.get_mut(object as usize) {
            record.behavior = 0;
        }
    }

    let Ok(defaults) = Loaded::new(&plain, registry, form) else {
        return Vec::new();
    };

    order
        .iter()
        .copied()
        .filter(|&object| {
            let by_type = defaults.widget(object).is_some_and(takes_keyboard);
            let on_form = loaded.widget(object).is_some_and(takes_keyboard);

            by_type && !on_form
        })
        .collect()
}

/// Finds the widgets whose mnemonic an earlier widget of the form already has.  Hidden and
/// disabled widgets answer no mnemonic, so they are left out, as Pushrod leaves them out.
///
/// # Arguments
///
/// * `loaded` - The loaded form.
/// * `order` - The form's objects in Tab order, without its root.
///
/// # Returns
///
/// Each later widget, its mnemonic (lower case), and the first widget with it, in Tab order.
fn duplicate_mnemonics(loaded: &Loaded, order: &[u32]) -> Vec<(u32, char, u32)> {
    let mut first: HashMap<char, u32> = HashMap::new();
    let mut found = Vec::new();

    for &object in order {
        let Some(widget) = loaded.widget(object) else {
            continue;
        };

        if widget.is_hidden() || !widget.is_enabled() {
            continue;
        }

        if let Some(key) = widget.mnemonic() {
            match first.get(&key) {
                Some(&earlier) => found.push((object, key, earlier)),
                None => {
                    first.insert(key, object);
                }
            }
        }
    }

    found
}

/// Finds the widgets that take the keyboard and are smaller than [`MIN_TARGET`] either way.
/// A widget inside a container with a layout manager is left out: the layout sizes it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `loaded` - The loaded form.
/// * `order` - The form's objects in Tab order, without its root.
///
/// # Returns
///
/// Each widget with its width and height, in Tab order.
fn too_small(file: &FormFile, loaded: &Loaded, order: &[u32]) -> Vec<(u32, u32, u32)> {
    order
        .iter()
        .filter(|&&object| !laid_out(file, object))
        .filter_map(|&object| {
            let widget = loaded.widget(object)?;
            let extent = widget.get_size();

            (takes_keyboard(widget) && (extent.w < MIN_TARGET || extent.h < MIN_TARGET))
                .then_some((object, extent.w, extent.h))
        })
        .collect()
}

/// Returns whether an object's container lays it out with a layout manager.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object number.
///
/// # Returns
///
/// `true` if its parent stores a layout other than none.
fn laid_out(file: &FormFile, object: u32) -> bool {
    file.objects
        .get(object as usize)
        .map(|record| record.parent)
        .filter(|&parent| parent != NO_OBJECT)
        .and_then(|parent| file.objects.get(parent as usize))
        .and_then(stored_spec)
        .is_some_and(|spec| spec.kind != 0)
}

/// Checks every form of a resource file.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `registry` - The widget registry.
/// * `is_dialog` - Returns whether a form, by name, is a dialog.
///
/// # Returns
///
/// The problems, form by form in the file's order.
pub fn check_file(
    file: &FormFile,
    registry: &WidgetRegistry,
    is_dialog: impl Fn(&str) -> bool,
) -> Vec<CheckProblem> {
    file.forms
        .iter()
        .flat_map(|form| check_form(file, registry, &form.name, is_dialog(&form.name)))
        .collect()
}

/// Checks every form of a project's saved resource file (see [`check_project_file`]).
///
/// # Arguments
///
/// * `project` - The project.
/// * `registry` - The widget registry.
///
/// # Returns
///
/// The problems, form by form in the resource file's order; empty without a resource file.
pub fn check_project(project: &Project, registry: &WidgetRegistry) -> Vec<CheckProblem> {
    project
        .resource_file()
        .map(|file| check_project_file(project, file, registry))
        .unwrap_or_default()
}

/// Checks every form of a resource file of a project, such as the one the designer is editing.
/// The project settings say which forms are dialogs; when they cannot be read, the first form
/// is the window and the others are dialogs, as without them.
///
/// # Arguments
///
/// * `project` - The project, whose settings name its windows.
/// * `file` - The resource file to check.
/// * `registry` - The widget registry.
///
/// # Returns
///
/// The problems, form by form in the file's order.
pub fn check_project_file(
    project: &Project,
    file: &FormFile,
    registry: &WidgetRegistry,
) -> Vec<CheckProblem> {
    let plan = project.window_plan().ok();
    let first = file.forms.first().map(|form| form.name.clone());

    check_file(file, registry, |form| match &plan {
        Some(plan) => plan.role(form) == FormRole::Dialog,
        None => first.as_deref() != Some(form),
    })
}
