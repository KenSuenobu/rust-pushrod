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

//! # The Code tab
//!
//! The Code page holds one [`CodeEditor`], showing the open form's handler file:
//!
//! ```text
//!   1 | //! The handlers of the `ContactDialog` form.  ...      guarded (the header comment)
//!   2 |
//!   3 | pub fn on_ok_button_clicked(state: &mut AppState, ...) {    guarded (the signature)
//!   4 |     state.save();                                       yours
//!   5 | }                                                       guarded
//! ```
//!
//! * **Generated lines are read-only.**  The comment at the top of the file, and the signature
//!   and closing brace of every function named after one of the form's widgets and events
//!   ([`form_handler_names`]), are guarded: shaded, and edits to them are refused.  Function bodies,
//!   and any other function or item, are yours ([`guarded_lines`]).
//! * **The caret selects.**  Moving the caret into a widget's handler selects that widget, so the
//!   inspector shows it; see [`function_at`].
//! * **The inspector shows Events** while the Code tab is active, and goes back to the tab it
//!   had when the Designer does ([`switched`]).
//! * **The status bar** shows the handler file, the caret's line and column, and the language
//!   ([`status_fields`]).
//! * **Each form has a [`CodeBuffer`]**, kept under the form's stable ID, so unsaved code
//!   survives opening another form or renaming this one.  Save writes the edited ones
//!   ([`edits`]; see [`code_files`](crate::project::code_files)).
//! * **Handlers are added for you.**  Choosing a widget's event creates or opens its handler;
//!   see [`handlers`](super::handlers).
//! * **Renaming a widget renames its handlers** here too; see
//!   [`names`](crate::inspector::names).
//! * **Deleting a widget never silently deletes its handlers**; see [`sync`](super::sync).
//! * **Undo and Redo** work on the code while the Code tab is active ([`undo`]); the editor
//!   handles the clipboard keys and Delete itself.
//! * **Changes on disk are picked up.**  Code with no unsaved edits is read again when its
//!   handler file changes on disk, as when an assistant edits it ([`reload_changed`]).
//! * **Code intelligence**: completion, hover text, signature help, and errors and warnings
//!   from rust-analyzer, when it is installed; see [`intelligence`].
//! * **Editor themes**: **View ▸ Editor Theme** draws the editor in Light (the default), Dark,
//!   High contrast, or the colors of a VS Code or IntelliJ theme ([`set_editor_theme`]; see
//!   [`theme_menu`]).  The choice is kept in the user's settings and comes
//!   back at the next start ([`apply_editor_theme`]).
//!
//! ```mermaid
//! flowchart LR
//!     form[Open form] --> load[load] --> buffer[CodeBuffer] --> editor[CodeEditor]
//!     disk[src/forms/form.rs] --> load
//!     load --> guards[Guard the generated lines]
//!     editor -->|typed| edited[Buffer and status bar] --> save[Save]
//!     editor -->|caret moved| function[function_at] --> widget[Select its widget]
//!     widget --> inspector[Inspector, Events tab]
//! ```

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::time::Duration;

use chassis_code_editor::{
    CodeEditor, EditorSelectionChanged, EditorTextChanged, EditorTheme, RUST, Selection,
    register_monospace,
};
use pushrod::cache::WidgetCache;
use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::tab_view::TabView;

use super::intelligence;
use super::theme_menu;
use crate::app::{self, ChassisState, STATUS_FIELDS};
use crate::codegen::wiring::form_handler_names;
use crate::commands::{Command, CommandHost};
use crate::designer::selection;
use crate::editor_tabs::{self, Caret, EditorTab};
use crate::editors::table;
use crate::inspector::{self, InspectorTab};
use crate::project::handlers::{FunctionSource, scan_functions};
use crate::project::io::handler_stub_text;
use crate::project::{CodeEdit, ProjectError};

/// What the status bar says while the Code tab is active and there is nothing else to say.
pub const READ_ONLY_HINT: &str = "Generated lines are read-only";

/// The language named in the status bar.
pub const LANGUAGE: &str = "Rust";

/// How often the Code tab checks whether the open form's handler file changed on disk; see
/// [`reload_changed`].
pub const DISK_CHECK: Duration = Duration::from_secs(1);

/// The most lines the editor shows at once; the line pool is made this large, so a tall window
/// fills with code.
pub const MAX_VISIBLE_LINES: usize = 120;

/// One top-level function of a handler file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeFunction {
    /// The function's name.
    pub name: String,
    /// The bytes of the function, from `pub` or `fn` to its closing brace.
    pub range: Range<usize>,
    /// The line it starts on, from 1.
    pub line: usize,
    /// The line it ends on, from 1.
    pub last_line: usize,
    /// The object number of the widget whose event it handles; `None` for any other function.
    pub object: Option<u32>,
}

/// One form's handler file as the Code tab holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBuffer {
    /// The text now.
    pub text: String,
    /// The text when it was loaded or last saved.
    pub original: String,
    /// Whether the file was on disk then; `false` for a form with no handler file yet, which
    /// starts with the stub.
    pub on_disk: bool,
    /// The functions, in source order.
    pub functions: Vec<CodeFunction>,
    /// The guarded lines, as byte ranges.
    guards: Vec<Range<usize>>,
}

impl CodeBuffer {
    /// Returns whether the developer changed the text since it was loaded or saved.
    ///
    /// # Returns
    ///
    /// `true` if Save has something to write.
    pub fn is_modified(&self) -> bool {
        self.text != self.original
    }
}

/// The Code tab's model: every form's code seen so far.
#[derive(Debug, Clone, Default)]
pub struct CodeState {
    /// Each form's code, by the form's stable ID.
    buffers: HashMap<u32, CodeBuffer>,
    /// The form whose code the editor shows.
    pub(crate) shown: Option<u32>,
    /// The open form's handler names, each with its widget's object number.
    targets: HashMap<String, u32>,
    /// The handlers whose generated lines are guarded, each with its form's stable ID.  Undo and
    /// redo move code in and out from under the guards, which are then made again.
    guarded: HashSet<(u32, String)>,
    /// There is a code edit to undo.
    can_undo: bool,
    /// There is an undone code edit to redo.
    can_redo: bool,
    /// The inspector's page to go back to with the Designer; `None` while the Designer is active.
    designer_page: Option<usize>,
}

impl CodeState {
    /// Returns the open form's code.
    ///
    /// # Returns
    ///
    /// The buffer; `None` when no form of a resource file is open.
    pub fn buffer(&self) -> Option<&CodeBuffer> {
        self.buffers.get(&self.shown?)
    }

    /// Returns whether there is a code edit to undo and an undone one to redo.
    ///
    /// # Returns
    ///
    /// `(can undo, can redo)`.
    pub fn history(&self) -> (bool, bool) {
        (self.can_undo, self.can_redo)
    }
}

/// The Code page's layout: the editor fills it.
#[derive(Debug)]
pub struct CodeLayout;

impl Layout for CodeLayout {
    /// Measures the page: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The editor.
    /// * `available` - The page's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Gives the editor the whole page.
    ///
    /// # Arguments
    ///
    /// * `children` - The editor.
    /// * `bounds` - The page's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        children.iter().map(|_| bounds).collect()
    }
}

/// Adds the code editor to the Code page, hidden until a form is open, and registers the code
/// font.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `page` - The Code page.
///
/// # Returns
///
/// The editor's ID.
pub fn build<S: 'static>(engine: &mut Engine<S>, page: WidgetId) -> WidgetId {
    register_monospace(engine.fonts());

    if let Some(page) = engine.widgets().get_mut(page) {
        page.set_layout(Box::new(CodeLayout));
    }

    let mut editor = CodeEditor::new()
        .language(RUST)
        .max_visible_lines(MAX_VISIBLE_LINES);

    editor.set_hidden(true);
    engine.add_child_widget(page, editor)
}

/// Makes the model and the window follow the editor: edits, caret moves, and scrolling.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `editor` - The code editor.
pub fn connect(engine: &mut Engine<ChassisState>, editor: WidgetId) {
    engine.on_custom::<EditorTextChanged, _>(move |state: &mut ChassisState, ui, _, change| {
        if change.id == editor {
            edited(state, ui, std::slice::from_ref(change));
        }
    });
    engine.on_custom::<EditorSelectionChanged, _>(
        move |state: &mut ChassisState, ui, _, change| {
            if change.id == editor {
                follow_caret(state, ui);
            }
        },
    );
    engine.on_viewport_change(editor, |state: &mut ChassisState, ui, _| {
        remember_place(ui.widgets(), state);
    });
    engine.on_timer(DISK_CHECK, true, |state: &mut ChassisState, ui| {
        reload_changed(state, ui);
    });
}

/// Reloads the open form's code when its handler file changed on disk since it was loaded or
/// saved, as when another editor or an assistant such as Claude Code wrote it, and says so in the
/// status bar.  Code with unsaved edits is left as it is: Save then refuses to overwrite the
/// file, and says why.  Chassis checks every [`DISK_CHECK`].
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
///
/// # Returns
///
/// `true` if the code was reloaded.
pub fn reload_changed(state: &mut ChassisState, host: &mut impl CommandHost) -> bool {
    let changed = {
        let (Some(form), Some(project), Some(name)) = (
            state.code.shown,
            state.project.as_ref(),
            state.editor.form(),
        ) else {
            return false;
        };
        let Some(buffer) = state.code.buffers.get(&form) else {
            return false;
        };

        if buffer.is_modified() {
            return false;
        }

        match project.read_code(form, name) {
            Ok(Some(text)) => !buffer.on_disk || text != buffer.original,
            Ok(None) => buffer.on_disk,
            // A file that can't be read now is tried again at the next check.
            Err(_) => false,
        }
    };

    if !changed {
        return false;
    }

    load(state, host);

    if let Some(form) = state.editor.form() {
        state.message = format!(
            "{}.rs changed on disk and was reloaded",
            crate::project::form_module(form)
        );
    }

    app::refresh_status(host.widgets(), state);
    true
}

/// Returns whether the Code tab is what the editor pane shows: a form is open in it, and no
/// resource editor is over it.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// `true` if it is.
pub fn is_active(state: &ChassisState) -> bool {
    state.editor.active() == EditorTab::Code
        && state.editor.form().is_some()
        && !(state.strings.open || state.images.open || state.icons.open || state.files.open)
}

/// Finds the function a line is in.
///
/// # Arguments
///
/// * `functions` - A file's functions.
/// * `line` - The line, from 1.
///
/// # Returns
///
/// The function; `None` for a line outside every function.
pub fn function_at(functions: &[CodeFunction], line: usize) -> Option<&CodeFunction> {
    functions
        .iter()
        .find(|function| (function.line..=function.last_line).contains(&line))
}

/// Returns the open form's function the caret is in.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The function; `None` when the caret is outside every function, or no form is open.
pub fn function_at_caret(state: &ChassisState) -> Option<&CodeFunction> {
    function_at(
        &state.code.buffer()?.functions,
        state.editor.views()?.code.caret.line,
    )
}

/// Finds the byte offset of a line and column, as the compiler counts them.
///
/// # Arguments
///
/// * `text` - The text.
/// * `line` - The line, from 1.
/// * `column` - The column, from 1, in characters.
///
/// # Returns
///
/// The offset; a column past the end of the line gives the line's end, and a line past the end
/// of the text gives the text's end.
pub fn offset_at(text: &str, line: usize, column: usize) -> usize {
    let start: usize = text
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum();
    let rest = &text[start..];
    let content = rest
        .split('\n')
        .next()
        .unwrap_or_default()
        .trim_end_matches('\r');
    let within = content
        .char_indices()
        .nth(column.saturating_sub(1))
        .map_or(content.len(), |(at, _)| at);

    start + within
}

/// Puts the caret at a line and column of the open form's code and scrolls it into view, which
/// also selects the widget whose handler it is in.  The Code tab should be showing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `line` - The line, from 1.
/// * `column` - The column, from 1, in characters.
///
/// # Returns
///
/// `true` if the caret was placed; `false` when no form's code is open.
pub fn go_to(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    line: usize,
    column: usize,
) -> bool {
    let Some(caret) = state
        .code
        .buffer()
        .map(|buffer| offset_at(&buffer.text, line, column))
    else {
        return false;
    };
    let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(state.ids.code) else {
        return false;
    };

    editor.set_caret(caret);
    follow_caret(state, host);
    true
}

/// Lists the handler names of one form's widgets.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
///
/// # Returns
///
/// Each handler name with its widget's object number.
pub(super) fn targets_of(file: &FormFile, root: u32) -> HashMap<String, u32> {
    form_handler_names(file, &app::registry(), root)
        .into_iter()
        .map(|(object, name, _)| (name, object))
        .collect()
}

/// Returns the end of a line, its newline included.
///
/// # Arguments
///
/// * `text` - The text.
/// * `from` - A byte offset on the line.
///
/// # Returns
///
/// The offset of the next line, or the end of the text.
pub(super) fn next_line(text: &str, from: usize) -> usize {
    text[from..]
        .find('\n')
        .map_or(text.len(), |at| from + at + 1)
}

/// Finds the lines of a handler file that Chassis generates, which are read-only: the comment at
/// the top, and the signature and the closing brace of each widget's handler.
///
/// # Arguments
///
/// * `text` - The handler file.
/// * `is_handler` - Says whether a function name is the name of a widget's handler.
///
/// # Returns
///
/// The byte ranges, each with its last line's newline.  A function written on one line,
/// `fn f() {}`, gives two ranges with its body between them.
pub fn guarded_lines(text: &str, is_handler: impl Fn(&str) -> bool) -> Vec<Range<usize>> {
    let functions = scan_functions(text).map_or_else(Vec::new, |(functions, _)| functions);

    guards_of(text, &functions, is_handler)
}

/// Finds the read-only lines from functions already found; see [`guarded_lines`].
///
/// # Arguments
///
/// * `text` - The handler file.
/// * `functions` - Its functions.
/// * `is_handler` - Says whether a function name is the name of a widget's handler.
///
/// # Returns
///
/// The byte ranges.
fn guards_of(
    text: &str,
    functions: &[FunctionSource],
    is_handler: impl Fn(&str) -> bool,
) -> Vec<Range<usize>> {
    let header: usize = text
        .split_inclusive('\n')
        .take_while(|line| line.starts_with("//"))
        .map(str::len)
        .sum();
    let mut guards = Vec::new();

    if header > 0 {
        guards.push(0..header);
    }

    for function in functions.iter().filter(|f| is_handler(&f.name)) {
        let Some(body) = &function.body else {
            continue;
        };
        let opened = body.start + 1;
        let brace = body.end - 1;
        let line_end = next_line(text, opened);
        // The rest of the signature's line too, unless the body starts on it.
        let head = if text[opened..line_end].trim().is_empty() {
            line_end
        } else {
            opened
        };

        guards.push(function.range.start..head.min(brace));

        // The closing brace's line from its start, so its indentation is kept as well.
        let line_start = text[..brace].rfind('\n').map_or(0, |at| at + 1);
        let tail = if text[line_start..brace].trim().is_empty() {
            line_start.max(head.min(brace))
        } else {
            brace
        };
        let after = next_line(text, body.end);
        let end = if text[body.end..after].trim().is_empty() {
            after
        } else {
            body.end
        };

        guards.push(tail..end);
    }

    guards
}

/// Turns parsed functions into the Code tab's, with the widget each one handles.
///
/// # Arguments
///
/// * `text` - The handler file.
/// * `functions` - Its functions.
/// * `targets` - The form's handler names, each with its widget's object number.
///
/// # Returns
///
/// The functions, in source order.
fn describe(
    text: &str,
    functions: Vec<FunctionSource>,
    targets: &HashMap<String, u32>,
) -> Vec<CodeFunction> {
    functions
        .into_iter()
        .map(|function| CodeFunction {
            line: function.line,
            last_line: function.line + text[function.range.clone()].matches('\n').count(),
            object: targets.get(&function.name).copied(),
            name: function.name,
            range: function.range,
        })
        .collect()
}

/// Shows the open form's code in the editor: the code as edited before, or the handler file as
/// it is on disk, or a stub when the form has no handler file.  Code with no unsaved edits is
/// read from disk again, so changes made in another editor show up.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn load(state: &mut ChassisState, host: &mut impl CommandHost) {
    let file = state
        .resources
        .as_ref()
        .or_else(|| state.project.as_ref()?.resource_file());
    let form = state
        .editor
        .form()
        .and_then(|name| file?.form(name))
        .cloned();
    let editor = state.ids.code;

    table::set_hidden(host.widgets(), editor, form.is_none());

    let (Some(file), Some(form)) = (file, form) else {
        state.code.shown = None;
        state.code.targets.clear();
        (state.code.can_undo, state.code.can_redo) = (false, false);
        intelligence::sync(state, host);
        return;
    };

    state.code.targets = targets_of(file, form.root);
    read_buffer(state, form.id, &form.name);

    let reload = state.code.shown != Some(form.id);

    state.code.shown = Some(form.id);
    show_buffer(state, host.widgets(), reload);
    intelligence::sync(state, host);
}

/// Reads a form's handler file into its buffer, or a stub when it has none.  Code with unsaved
/// edits is left as it is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's stable ID.
/// * `name` - The form's name.
fn read_buffer(state: &mut ChassisState, form: u32, name: &str) {
    if state
        .code
        .buffers
        .get(&form)
        .is_some_and(CodeBuffer::is_modified)
    {
        return;
    }

    let on_disk = match state
        .project
        .as_ref()
        .map(|project| project.read_code(form, name))
    {
        Some(Ok(text)) => text,
        Some(Err(error)) => {
            state.message = error.to_string();
            None
        }
        None => None,
    };
    let exists = on_disk.is_some();
    let text = on_disk.unwrap_or_else(|| handler_stub_text(name));

    state.code.buffers.insert(
        form,
        CodeBuffer {
            original: text.clone(),
            text,
            on_disk: exists,
            functions: Vec::new(),
            guards: Vec::new(),
        },
    );
}

/// Returns a form's code as it is now, with its unsaved edits, whether the form is open or not.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's stable ID.
/// * `name` - The form's name.
///
/// # Returns
///
/// The text; the starting stub for a form with no handler file.
///
/// # Errors
///
/// [`ProjectError::Io`] if the handler file cannot be read.
pub(crate) fn code_of(state: &ChassisState, form: u32, name: &str) -> Result<String, ProjectError> {
    if let Some(buffer) = state.code.buffers.get(&form)
        && buffer.is_modified()
    {
        return Ok(buffer.text.clone());
    }

    let on_disk = match &state.project {
        Some(project) => project.read_code(form, name)?,
        None => None,
    };

    Ok(on_disk.unwrap_or_else(|| handler_stub_text(name)))
}

/// Replaces a form's code with text Chassis changed, for Save to write.  Call [`load`] afterwards
/// to show it: the editor's undo history then starts again, since its steps no longer fit the
/// text.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's stable ID.
/// * `name` - The form's name.
/// * `text` - The new text, made from what [`code_of`] returned.
pub(crate) fn replace_code(state: &mut ChassisState, form: u32, name: &str, text: String) {
    read_buffer(state, form, name);

    if let Some(buffer) = state.code.buffers.get_mut(&form) {
        buffer.text = text;
        // Both are found again when the code is shown.
        buffer.functions.clear();
        buffer.guards.clear();
    }
}

/// Forgets a form's code, as when undoing takes the form away: a later form with its ID starts
/// with its own.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's stable ID.
///
/// # Returns
///
/// The code, if it has unsaved edits.
pub(crate) fn forget(state: &mut ChassisState, form: u32) -> Option<String> {
    let buffer = state.code.buffers.remove(&form)?;

    state.code.guarded.retain(|(owner, _)| *owner != form);
    buffer.is_modified().then_some(buffer.text)
}

/// Puts the open form's buffer into the editor and guards its generated lines.  The editor's
/// undo history starts again if its text is replaced.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `reload` - Another form was shown: replace the text even if it is the same.
fn show_buffer(state: &mut ChassisState, cache: &mut WidgetCache, reload: bool) {
    let place = state.editor.views().map(|views| views.code.clone());
    let code = &mut state.code;
    let Some(buffer) = code.shown.and_then(|form| code.buffers.get_mut(&form)) else {
        return;
    };
    let (functions, clean) = scan_functions(&buffer.text).unwrap_or_default();

    // Code that does not parse keeps the guards it had: a handler the parser lost is still one.
    if clean || buffer.guards.is_empty() {
        buffer.guards = guards_of(&buffer.text, &functions, |name| {
            code.targets.contains_key(name)
        });

        if let Some(form) = code.shown {
            code.guarded.extend(
                functions
                    .iter()
                    .filter(|f| code.targets.contains_key(&f.name))
                    .map(|f| (form, f.name.clone())),
            );
        }
    }

    if clean || buffer.functions.is_empty() {
        buffer.functions = describe(&buffer.text, functions, &code.targets);
    }

    let Some(editor) = cache.get_as_mut::<CodeEditor>(state.ids.code) else {
        return;
    };

    if reload || editor.text() != buffer.text {
        editor.set_text(&buffer.text);

        if let Some(place) = place {
            let document = editor.editor().document();
            let line = (place.caret.line.max(1) - 1).min(document.line_count().saturating_sub(1));
            let caret = document.offset_at_grapheme_column(line, place.caret.column.max(1) - 1);
            let top = place.scroll.y.max(0) as u32 / editor.get_line_height().max(1);

            editor.set_selection(Selection::caret_at(caret));
            editor.scroll_to_line(top as usize);
            editor.set_horizontal_offset(place.scroll.x.max(0) as u32);
        }
    }

    set_guards(editor, &buffer.guards);

    let history = editor.editor().history();

    (code.can_undo, code.can_redo) = (history.can_undo(), history.can_redo());
    remember_place(cache, state);
}

/// Replaces the editor's guards.
///
/// # Arguments
///
/// * `editor` - The code editor.
/// * `guards` - The lines to guard, as byte ranges.
fn set_guards(editor: &mut CodeEditor, guards: &[Range<usize>]) {
    let old: Vec<_> = editor.guarded_ranges().iter().map(|(id, _)| *id).collect();

    for id in old {
        editor.remove_guarded_range(id);
    }

    for guard in guards {
        editor.add_guarded_lines(guard.clone());
    }
}

/// Notes the editor's caret and scroll position as the open form's place in the Code tab.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
fn remember_place(cache: &WidgetCache, state: &mut ChassisState) {
    let (Some(editor), Some(views)) = (
        cache.get_as::<CodeEditor>(state.ids.code),
        state.editor.views_mut(),
    ) else {
        return;
    };
    let document = editor.editor().document();
    let caret = editor.editor().selection().caret();

    views.code.caret = Caret {
        line: document.line_of(caret) + 1,
        column: document.grapheme_column(caret) + 1,
    };
    views.code.scroll = point(
        editor.horizontal_offset() as i32,
        (editor.first_visible_line() as u32 * editor.get_line_height()) as i32,
    );
}

/// Moves functions with an edit, while the code does not parse and so cannot be read again.
///
/// # Arguments
///
/// * `functions` - The functions.
/// * `change` - The edit.
/// * `text` - The text after it.
fn shift(functions: &mut [CodeFunction], change: &EditorTextChanged, text: &str) {
    let moved = |offset: usize| {
        if offset >= change.replaced.end {
            offset - change.replaced.end + change.range.end
        } else {
            offset.min(change.range.start)
        }
    };
    let line_of = |offset: usize| {
        text.as_bytes()
            .iter()
            .take(offset)
            .filter(|&&b| b == b'\n')
            .count()
            + 1
    };

    for function in functions {
        function.range = moved(function.range.start)..moved(function.range.end);
        function.line = line_of(function.range.start);
        function.last_line = line_of(function.range.end);
    }
}

/// Takes an edit in the editor into the model: the buffer, its functions and guards, the undo
/// state, and the project's unsaved mark.  Then follows the caret.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `changes` - The edits, in the order they were made.
fn edited(state: &mut ChassisState, host: &mut impl CommandHost, changes: &[EditorTextChanged]) {
    let code = &mut state.code;
    let (Some(editor), Some(buffer)) = (
        host.widgets().get_as::<CodeEditor>(state.ids.code),
        code.shown.and_then(|form| code.buffers.get_mut(&form)),
    ) else {
        return;
    };

    buffer.text = editor.text();
    buffer.guards = editor
        .guarded_ranges()
        .iter()
        .map(|(_, range)| range.clone())
        .collect();

    match scan_functions(&buffer.text) {
        Some((functions, true)) => {
            buffer.functions = describe(&buffer.text, functions, &code.targets);
        }
        _ => {
            for change in changes {
                shift(&mut buffer.functions, change, &buffer.text);
            }
        }
    }

    let history = editor.editor().history();
    let history = (history.can_undo(), history.can_redo());
    let modified = buffer.is_modified();
    let refresh = (code.can_undo, code.can_redo) != history;

    (code.can_undo, code.can_redo) = history;
    state.message.clear();
    intelligence::sync(state, host);
    follow_caret(state, host);

    if modified && !state.status.modified {
        app::set_modified(state, host, true);
    } else if refresh {
        app::refresh(host, state);
    }
}

/// Takes a handler Chassis added to the open form's code into the model, and guards its generated
/// lines.
///
/// # Arguments
///
/// * `state` - The application state; its code parses.
/// * `host` - The engine or a `Ui` handle.
pub(crate) fn added(state: &mut ChassisState, host: &mut impl CommandHost) {
    edited(state, host, &[]);
    show_buffer(state, host.widgets(), false);
}

/// Guards the generated lines again after an undo or a redo.  Text put back has no guards, and a
/// guard next to text taken out may no longer fit its line.  Code that does not parse keeps the
/// guards it has.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn guard_again(state: &mut ChassisState, cache: &mut WidgetCache) {
    let code = &mut state.code;
    let Some(form) = code.shown else {
        return;
    };
    let (Some(editor), Some(buffer)) = (
        cache.get_as_mut::<CodeEditor>(state.ids.code),
        code.buffers.get_mut(&form),
    ) else {
        return;
    };

    if let Some((functions, true)) = scan_functions(&buffer.text) {
        buffer.guards = guards_of(&buffer.text, &functions, |name| {
            // A handler whose widget is gone is the developer's to edit.
            code.targets.contains_key(name) && code.guarded.contains(&(form, name.to_string()))
        });
        set_guards(editor, &buffer.guards);
    }
}

/// Follows the caret: notes its place, selects the widget whose handler it is in, and shows it in
/// the inspector and the status bar.  Outside every widget's handler, the selection stays.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub(super) fn follow_caret(state: &mut ChassisState, host: &mut impl CommandHost) {
    remember_place(host.widgets(), state);

    let widget = function_at_caret(state)
        .and_then(|function| function.object)
        .and_then(|object| state.designer.form()?.id(object));

    if let Some(widget) = widget.filter(|_| is_active(state)) {
        host.widgets().set_design_selection(&[widget]);
    }

    let summary = selection::current(host.widgets(), state);

    inspector::refresh(host.widgets(), state, summary);
    app::refresh_status(host.widgets(), state);
}

/// Brings the window in step after the Designer or Code tab was chosen.  In the Code tab: loads
/// the code, gives the editor the keyboard, and shows the inspector's Events page.  Back in the
/// Designer: shows the inspector's page it had before.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn switched(state: &mut ChassisState, host: &mut impl CommandHost) {
    let code = state.editor.active() == EditorTab::Code;
    let tabs = state.ids.inspector.tabs;
    let was_code = state.code.designer_page.is_some();

    editor_tabs::show(host.widgets(), &state.ids.editor_tabs, &state.editor);

    if code {
        load(state, host);
    }

    if code != was_code
        && let Some(view) = host.widgets().get_as_mut::<TabView>(tabs)
    {
        if code {
            state.code.designer_page = Some(view.selected_page().unwrap_or_default());
            view.select_page(InspectorTab::Events.index());
        } else if let Some(page) = state.code.designer_page.take() {
            view.select_page(page);
        }
    }

    if code {
        if let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(state.ids.code) {
            editor.focus();
        }
    } else if host.widgets().focused() == Some(state.ids.code) {
        // A hidden editor must not keep typing into the code.
        host.widgets().clear_focus();
    }

    let summary = selection::current(host.widgets(), state);

    inspector::refresh(host.widgets(), state, summary);
    app::refresh(host, state);
}

/// Runs Undo or Redo on the code.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `command` - [`Command::Undo`] or [`Command::Redo`].
///
/// # Returns
///
/// `true` if it was run; `false` when the Code tab is not active, so the command is the
/// designer's, or for another command.
pub fn undo(state: &mut ChassisState, host: &mut impl CommandHost, command: Command) -> bool {
    if !is_active(state) || !matches!(command, Command::Undo | Command::Redo) {
        return false;
    }

    let id = state.ids.code;
    let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(id) else {
        return false;
    };
    let edits = if command == Command::Undo {
        editor.undo()
    } else {
        editor.redo()
    };
    let changes: Vec<EditorTextChanged> = edits
        .iter()
        .filter_map(|edit| EditorTextChanged::new(id, edit))
        .collect();

    if !changes.is_empty() {
        edited(state, host, &changes);
        guard_again(state, host.widgets());
    }

    true
}

/// Returns what the status bar shows while the Code tab is active: the resource file, the
/// handler file, the caret, and the language.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The fields, such as `contacts.prsc`, `contact_dialog.rs`, `Ln 9, Col 5`, and `Rust`; `None`
/// when the Code tab is not active or has no code to show.
pub fn status_fields(state: &ChassisState) -> Option<[String; STATUS_FIELDS]> {
    if !is_active(state) || state.code.buffer().is_none() {
        return None;
    }

    let [resource, ..] = state.status.fields();
    let form = state.editor.form()?;
    let caret = state.editor.views()?.code.caret;

    Some([
        resource,
        format!("{}.rs", crate::project::form_module(form)),
        format!("Ln {}, Col {}", caret.line, caret.column),
        LANGUAGE.to_string(),
    ])
}

/// Lists the handler files the developer edited, for Save to write.
///
/// # Arguments
///
/// * `code` - The Code tab's model.
///
/// # Returns
///
/// One edit per form with unsaved code, by form ID.
pub fn edits(code: &CodeState) -> Vec<CodeEdit> {
    let mut edits: Vec<CodeEdit> = code
        .buffers
        .iter()
        .filter(|(_, buffer)| buffer.is_modified())
        .map(|(&form, buffer)| CodeEdit {
            form,
            original: buffer.on_disk.then(|| buffer.original.clone()),
            text: buffer.text.clone(),
        })
        .collect();

    edits.sort_by_key(|edit| edit.form);
    edits
}

/// Notes that the edited code is on disk now, and guards the handlers written since the last
/// save.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub fn saved(state: &mut ChassisState, host: &mut impl CommandHost) {
    for buffer in state.code.buffers.values_mut() {
        if buffer.is_modified() {
            buffer.original = buffer.text.clone();
            buffer.on_disk = true;
        }
    }

    load(state, host);
}

/// Puts back an unsaved edit of a handler file, as it was when the browser's page closed.  Call it
/// before the form's code is shown.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `edit` - The edit, as [`edits`] listed it.
pub(crate) fn restore(state: &mut ChassisState, edit: &CodeEdit) {
    let name = state
        .project
        .as_ref()
        .and_then(|project| project.resource_file()?.form_by_id(edit.form))
        .map(|form| form.name.clone())
        .unwrap_or_default();

    state.code.buffers.insert(
        edit.form,
        CodeBuffer {
            text: edit.text.clone(),
            original: edit
                .original
                .clone()
                .unwrap_or_else(|| handler_stub_text(&name)),
            on_disk: edit.original.is_some(),
            functions: Vec::new(),
            guards: Vec::new(),
        },
    );
}

/// Forgets every form's code, as when another project is opened.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn clear(state: &mut ChassisState) {
    state.code.buffers.clear();
    state.code.guarded.clear();
    state.code.shown = None;
}

/// Draws every open Code tab in a theme and remembers it: the choice of **View ▸ Editor Theme**.
/// The editors change at once, keeping their text, selection, and scroll position; the theme's
/// id is saved in the user's settings (never in the project), and the menu marks it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `theme` - The theme chosen.
pub fn set_editor_theme(state: &mut ChassisState, host: &mut impl CommandHost, theme: EditorTheme) {
    state.settings.editor_theme = Some(theme.id.to_string());
    apply_editor_theme(state, host.widgets());

    // Failing to save is not reported: the theme still changed, and quitting saves again.
    let _ = state.settings.save();
}

/// Draws every open Code tab in the theme the settings name, and marks it in **View ▸ Editor
/// Theme**.  Light is drawn when the settings name none, or a theme that does not exist.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
pub fn apply_editor_theme(state: &ChassisState, cache: &mut WidgetCache) {
    let theme = theme_menu::theme_of(state.settings.editor_theme.as_deref());

    if let Some(editor) = cache.get_as_mut::<CodeEditor>(state.ids.code) {
        editor.set_editor_theme(theme);
    }

    theme_menu::show(cache, &state.theme_items, &theme);
}
