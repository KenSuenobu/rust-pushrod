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

//! # The Recipes dialog
//!
//! The **Recipes…** button on the Code tab's strip (or **Form ▸ Recipes…**) opens a searchable
//! list of handler [`recipes`].  Choosing one shows what it does and its code, with the form's
//! widgets filled in; **Insert** puts the code in the handler the caret is in.  It is built once,
//! hidden, with the window, and opened as a modal dialog:
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title      Text         "Recipes for ContactDialog"
//!    ├── search     TextField    finds recipes by the words of their title and summary
//!    ├── list       ListView     the recipes found, by title
//!    ├── name       Text         the selected recipe's title
//!    ├── summary    Text         what it does, in a line or two
//!    ├── preview    CodeEditor   its code, read-only, with the chosen widgets filled in
//!    ├── labels     Text × 3     one per placeholder: "Label", "Field", ...
//!    ├── choices    ChoiceButton × 3   the form's widgets that fit each placeholder
//!    ├── message    Text         where the code goes, or why it cannot be inserted
//!    ├── insert     Button       Insert  (Return)
//!    └── cancel     Button       Cancel  (Escape)
//! ```
//!
//! **Insert** is one undo step: the code, its `use` lines, and the helpers it needs.
//!
//! ```mermaid
//! flowchart LR
//!     open[open] --> list[Recipes]
//!     search[Type in Search] --> list
//!     list -->|select one| detail[Summary, code, widget choices]
//!     detail -->|choose a widget| detail
//!     detail -->|Insert| insert[insert: one undo step at the caret]
//! ```
//!
//! [`recipes`]: super::recipes

use chassis_code_editor::{CodeEditor, RUST};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::font::Font;
use pushrod::geometry::{Rect, point};
use pushrod::paint::Wrap;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use super::recipes::{self, Recipe};
use super::view;
use crate::app::{self, ChassisState};
use crate::commands::CommandHost;
use crate::editor_tabs::EditorTab;
use crate::inspector::events::set_items;
use crate::name_prompt::add_behavior;

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 720;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 460;

/// The most placeholders a recipe may have: the dialog has a widget choice for each.
pub const MAX_WIDGETS: usize = 3;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The width of the list of recipes, in pixels.
const LIST_W: u32 = 250;

/// The left edge of the selected recipe's details, in pixels.
const DETAIL_X: i32 = INSET + LIST_W as i32 + 16;

/// The width of the selected recipe's details, in pixels.
const DETAIL_W: u32 = DIALOG_W - DETAIL_X as u32 - INSET as u32;

/// The width of a placeholder's label, in pixels.
const LABEL_W: u32 = 80;

/// The width of a widget choice, in pixels.
const CHOICE_W: u32 = 300;

/// The height of a line of the dialog: text, the search field, and each choice, in pixels.
const LINE_H: u32 = 24;

/// The top of the first widget choice, in pixels.
const CHOICES_Y: i32 = 316;

/// The size of each button, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// What the dialog says when the search finds no recipe.
pub const NOTHING_FOUND: &str = "No recipe has those words. Try fewer words.";

/// What the dialog says when the code goes into a handler.
pub const READY: &str = "Insert puts the code in the handler at the caret.";

/// What a placeholder's choice says it falls back to when the form has no widget of its type.
pub const NOT_ON_FORM: &str = "not on this form";

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecipeDialogIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The title.
    pub title: WidgetId,
    /// The search field.
    pub search: WidgetId,
    /// The list of recipes found.
    pub list: WidgetId,
    /// The selected recipe's title.
    pub name: WidgetId,
    /// The selected recipe's summary.
    pub summary: WidgetId,
    /// The selected recipe's code.
    pub preview: WidgetId,
    /// The label of each placeholder.
    pub labels: [WidgetId; MAX_WIDGETS],
    /// The widget choice of each placeholder.
    pub choices: [WidgetId; MAX_WIDGETS],
    /// The message under the details.
    pub message: WidgetId,
    /// The Insert button.
    pub insert: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
}

/// What the dialog shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecipeDialogState {
    /// The recipes the search found, as indexes into the library, one per row of the list.
    pub found: Vec<usize>,
    /// The options of each placeholder of the selected recipe: the form's widgets that fit it,
    /// or its fallback name.
    pub options: Vec<Vec<String>>,
    /// The code can be inserted where the caret is.
    pub can_insert: bool,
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

/// Builds the dialog, hidden, as a child of the window's root.  The caller marks it floating so
/// the window's layout leaves it where [`open`] puts it.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The dialog's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> RecipeDialogIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let line = DIALOG_W - 2 * INSET as u32;
    let title = add_text(engine, root, "", Rect::new(INSET, 12, line, 20));
    let search = engine.add_child_widget(
        root,
        TextField::search()
            .placeholder("Search recipes")
            .at(INSET, 40)
            .size(LIST_W, LINE_H),
    );
    let list = engine.add_child_widget(
        root,
        ListView::new(VecModel::default())
            .at(INSET, 74)
            .size(LIST_W, 312),
    );
    let name = {
        let mut text = Text::new("")
            .at(DETAIL_X, 40)
            .size(DETAIL_W, LINE_H)
            .font(Font::default().with_size(16));

        text.set_color(Color::WHITE);
        engine.add_child_widget(root, text)
    };
    let summary = add_text(engine, root, "", Rect::new(DETAIL_X, 66, DETAIL_W, 40));

    // A summary too long for one line goes on to a second.
    if let Some(text) = engine.widgets().get_as_mut::<Text>(summary) {
        text.set_wrap(Wrap::Word);
    }

    let preview = CodeEditor::new()
        .language(RUST)
        .at(DETAIL_X, 110)
        .size(DETAIL_W, 196)
        .max_visible_lines(16);
    let preview = engine.add_child_widget(root, preview);
    let mut labels = [root; MAX_WIDGETS];
    let mut choices = [root; MAX_WIDGETS];

    for slot in 0..MAX_WIDGETS {
        let y = CHOICES_Y + slot as i32 * (LINE_H as i32 + 8);

        labels[slot] = add_text(engine, root, "", Rect::new(DETAIL_X, y + 2, LABEL_W, 20));
        choices[slot] = engine.add_child_widget(
            root,
            ChoiceButton::new(Vec::<String>::new())
                .at(DETAIL_X + LABEL_W as i32, y)
                .size(CHOICE_W, LINE_H),
        );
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
    let cancel = add_button("Cancel", face(DIALOG_W as i32 - INSET - BUTTON.0 as i32));
    // Insert is the default button: its ring reaches outside its face.
    let insert = add_button(
        "Insert",
        default_button_bounds(face(DIALOG_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8)),
    );

    add_behavior(
        engine.widgets(),
        insert,
        Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    RecipeDialogIds {
        root,
        title,
        search,
        list,
        name,
        summary,
        preview,
        labels,
        choices,
        message,
        insert,
        cancel,
    }
}

/// Changes a line of the dialog's text.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The text.
/// * `text` - What it says.
fn set_text(cache: &mut WidgetCache, id: WidgetId, text: &str) {
    if let Some(label) = cache.get_as_mut::<Text>(id)
        && label.get_text() != text
    {
        label.set_text(text.to_string());
    }
}

/// Returns the recipe selected in the list.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The recipe; `None` when no row is selected.
pub fn selected(state: &ChassisState, cache: &WidgetCache) -> Option<&'static Recipe> {
    let row = *cache
        .get_as::<ListView>(state.ids.recipes.list)?
        .selected_rows()
        .first()?;

    recipes::library()
        .recipes
        .get(*state.recipe_dialog.found.get(row)?)
}

/// Returns the widget chosen for each placeholder of the selected recipe.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The widgets' names, in the recipe's order.  The name is empty where nothing is chosen, or the
/// form has no widget for the placeholder (its only option is the fallback, marked
/// [`NOT_ON_FORM`]), so the recipe's fallback is used.
pub fn chosen(state: &ChassisState, cache: &WidgetCache) -> Vec<String> {
    state
        .recipe_dialog
        .options
        .iter()
        .zip(state.ids.recipes.choices)
        .map(|(options, choice)| {
            cache
                .get_as::<ChoiceButton>(choice)
                .and_then(ChoiceButton::selected)
                .and_then(|at| options.get(at))
                .filter(|name| !name.ends_with(')'))
                .cloned()
                .unwrap_or_default()
        })
        .collect()
}

/// Opens the dialog for the open form, in the Code tab.  If no form is open, the status bar says
/// so instead.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let Some(form) = state.editor.form().map(str::to_string) else {
        state.message = "Open a form first".to_string();
        app::refresh_status(ui.widgets(), state);
        return;
    };

    if !view::is_active(state) {
        app::close_resource_editors(state);
        state.editor.select(EditorTab::Code);
        view::switched(state, ui);
    }

    let ids = state.ids.recipes;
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

    set_text(ui.widgets(), ids.title, &format!("Recipes for {form}"));

    if let Some(field) = ui.widgets().get_as_mut::<TextField>(ids.search) {
        field.set_text("");
    }

    list_recipes(state, ui.widgets());

    // The search field, the first to take the keyboard, has it when the dialog opens.
    let _ = ui.open_modal(ids.root, move |state: &mut ChassisState, ui, by| {
        if by == ids.insert {
            insert(state, ui);
        }
    });
}

/// Lists the recipes the search finds, and selects the first.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn list_recipes(state: &mut ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.recipes;
    let query = cache
        .get_as::<TextField>(ids.search)
        .map(TextField::text)
        .unwrap_or_default();
    let library = recipes::library();

    state.recipe_dialog.found = recipes::search(&library.recipes, &query);
    set_items(
        cache,
        ids.list,
        state
            .recipe_dialog
            .found
            .iter()
            .map(|&at| library.recipes[at].title.clone())
            .collect(),
    );

    if let Some(list) = cache.get_as_mut::<ListView>(ids.list) {
        if state.recipe_dialog.found.is_empty() {
            list.clear_selection();
        } else {
            list.select(0);
            list.scroll_to_row(0);
        }
    }

    show_recipe(state, cache);
}

/// Replaces the options of a widget choice.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `choice` - The choice button.
/// * `options` - Its new options.
/// * `preferred` - The option to select; the last when there are fewer.
fn set_options(cache: &mut WidgetCache, choice: WidgetId, options: &[String], preferred: usize) {
    let same = cache
        .get_as::<ChoiceButton>(choice)
        .is_some_and(|button| button.texts() == options);

    if !same {
        let count = cache
            .get_as::<ChoiceButton>(choice)
            .map_or(0, |button| button.texts().len());

        for _ in 0..count {
            let _ = ChoiceButton::remove_item(cache, choice, 0);
        }

        for option in options {
            let _ = ChoiceButton::add_item(cache, choice, option.clone());
        }
    }

    if let Some(button) = cache.get_as_mut::<ChoiceButton>(choice) {
        button.set_selected((!options.is_empty()).then(|| preferred.min(options.len() - 1)));
    }
}

/// Shows the selected recipe: its title, summary, a widget choice for each placeholder, and its
/// code.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn show_recipe(state: &mut ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.recipes;
    let recipe = selected(state, cache);
    let form = state
        .resources
        .as_ref()
        .and_then(|file| file.form(state.editor.form()?));

    state.recipe_dialog.options = recipe.map_or_else(Vec::new, |recipe| {
        recipe
            .widgets
            .iter()
            .map(|widget| {
                let found = match (state.resources.as_ref(), form) {
                    (Some(file), Some(form)) => {
                        recipes::candidates(file, form.root, &widget.type_name)
                    }
                    _ => Vec::new(),
                };

                if found.is_empty() {
                    vec![format!("{} ({NOT_ON_FORM})", widget.fallback)]
                } else {
                    found
                }
            })
            .collect()
    });

    set_text(cache, ids.name, recipe.map_or("", |r| r.title.as_str()));
    set_text(
        cache,
        ids.summary,
        recipe.map_or("", |r| r.summary.as_str()),
    );

    for slot in 0..MAX_WIDGETS {
        let placeholder = recipe.and_then(|r| r.widgets.get(slot));
        let options = state
            .recipe_dialog
            .options
            .get(slot)
            .cloned()
            .unwrap_or_default();

        set_text(
            cache,
            ids.labels[slot],
            &placeholder.map_or_else(String::new, |p| capitalized(&p.name)),
        );
        // Placeholders of the same type start on different widgets, so that two fields are not
        // both the form's first one.
        let preferred = recipe.map_or(0, |r| {
            r.widgets[..slot.min(r.widgets.len())]
                .iter()
                .filter(|w| placeholder.is_some_and(|p| p.type_name == w.type_name))
                .count()
        });

        set_options(cache, ids.choices[slot], &options, preferred);

        for id in [ids.labels[slot], ids.choices[slot]] {
            if let Some(widget) = cache.get_mut(id) {
                widget.set_hidden(placeholder.is_none());
            }
        }
    }

    show_code(state, cache);
}

/// Writes a placeholder's name as a label, such as `Label` for `label`.
///
/// # Arguments
///
/// * `name` - The placeholder's name.
///
/// # Returns
///
/// The name with its first letter in capitals.
fn capitalized(name: &str) -> String {
    let mut chars = name.chars();

    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Shows the selected recipe's code with the chosen widgets filled in, says where it goes, and
/// enables **Insert** when it can go there.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn show_code(state: &mut ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.recipes;
    let recipe = selected(state, cache);
    let form = state.editor.form().unwrap_or_default().to_string();
    let choices = chosen(state, cache);
    let code = recipe.map_or_else(String::new, |r| recipes::filled(r, &form, &choices));
    let plan = recipe.map(|recipe| {
        let source = state
            .code
            .buffer()
            .map(|b| b.text.clone())
            .unwrap_or_default();

        recipes::plan(
            &source,
            caret(state, cache),
            recipe,
            &form,
            &choices,
            &recipes::library().helpers,
        )
    });

    if let Some(editor) = cache.get_as_mut::<CodeEditor>(ids.preview)
        && editor.text() != code
    {
        editor.set_text(&code);

        let old: Vec<_> = editor.guarded_ranges().iter().map(|(id, _)| *id).collect();

        for id in old {
            editor.remove_guarded_range(id);
        }

        // The preview is read-only: the code is inserted as the recipe has it.
        editor.add_guarded_range(0..code.len());
    }

    state.recipe_dialog.can_insert = matches!(plan, Some(Ok(_)));

    let message = match &plan {
        None => NOTHING_FOUND.to_string(),
        Some(Ok(_)) => READY.to_string(),
        Some(Err(reason)) => reason.to_string(),
    };

    set_text(cache, ids.message, &message);

    if let Some(button) = cache.get_mut(ids.insert) {
        button.set_enabled(state.recipe_dialog.can_insert);
    }
}

/// Returns the caret in the Code tab's editor.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The caret, as a byte offset.
fn caret(state: &ChassisState, cache: &WidgetCache) -> usize {
    cache
        .get_as::<CodeEditor>(state.ids.code)
        .map_or(0, |editor| editor.editor().selection().caret())
}

/// Inserts the selected recipe in the open form's code, at the caret, as one undo step.  If it
/// cannot, the status bar says why.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn insert(state: &mut ChassisState, host: &mut impl CommandHost) {
    let Some(recipe) = selected(state, host.widgets()) else {
        return;
    };
    let choices = chosen(state, host.widgets());

    insert_recipe(state, host, recipe, &choices);
}

/// Inserts a recipe in the open form's code, at the caret, as one undo step: its code, the
/// helpers it calls that the file lacks, and its `use` lines.  The caret goes to the first line
/// inserted.  If it cannot be inserted, the status bar says why.
///
/// # Arguments
///
/// * `state` - The application state; the Code tab is showing.
/// * `host` - The engine or a `Ui` handle.
/// * `recipe` - The recipe.
/// * `choices` - The widget chosen for each placeholder; an empty name takes its fallback.
///
/// # Returns
///
/// `true` if it was inserted.
pub fn insert_recipe(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    recipe: &Recipe,
    choices: &[String],
) -> bool {
    let form = state.editor.form().unwrap_or_default().to_string();
    let Some(source) = state.code.buffer().map(|b| b.text.clone()) else {
        return false;
    };
    let caret = caret(state, host.widgets());
    let plan = recipes::plan(
        &source,
        caret,
        recipe,
        &form,
        choices,
        &recipes::library().helpers,
    );
    let plan = match plan {
        Ok(plan) => plan,
        Err(reason) => {
            state.message = reason.to_string();
            app::refresh_status(host.widgets(), state);
            return false;
        }
    };
    let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(state.ids.code) else {
        return false;
    };
    let made = editor.grouped(|editor| {
        plan.edits.iter().try_for_each(|edit| {
            editor
                .replace_range(edit.range.clone(), &edit.text)
                .map(|_| ())
        })
    });

    if made.is_err() {
        state.message = format!("{} could not be inserted", recipe.title);
        app::refresh_status(host.widgets(), state);
        return false;
    }

    editor.set_caret(plan.caret);
    editor.focus();
    view::added(state, host);
    true
}

/// Connects the dialog's search, list, and widget choices.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: RecipeDialogIds) {
    engine.on_text_change(ids.search, |state: &mut ChassisState, ui| {
        list_recipes(state, ui.widgets());
    });
    engine.on_selection_change(ids.list, |state: &mut ChassisState, ui| {
        show_recipe(state, ui.widgets());
    });

    for choice in ids.choices {
        engine.on_selection_change(choice, |state: &mut ChassisState, ui| {
            show_code(state, ui.widgets());
        });
    }
}
