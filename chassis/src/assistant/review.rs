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

//! # Review mode
//!
//! **Review changes before applying**, on by default, lets the person see an assistant's edits
//! before they become part of the project.  It can be on for forms only or for code only; which
//! changes wait is the [policy](super::policy::AssistantPolicy::reviews)'s to say:
//!
//! * **Form and resource edits** show on the canvas at once, so the person sees them in place,
//!   but each changed widget is washed out and outlined in dots ([`ProposedOutline`]), and the
//!   edits stay out of the undo history.  The Assistant panel lists them under *Waiting for
//!   review*, one line per call, such as `+ Button  HelpButton  "Help"`, each with a check box.
//! * **Handler code** (`set_handler`) is not written yet: the panel shows the handler's body
//!   before and after.
//! * **Apply** ([`apply`]) records each turn's ticked changes as one undo step, named for its
//!   request, such as `Assistant: add a Help button`, then writes the ticked handler code.  With **Group
//!   each turn as one undo step** off, each ticked change is a step of its own.  With a change
//!   unticked, it first takes every held edit back, the last first, and runs the ticked calls
//!   again: many edits keep the whole file from before them, so one can't be taken back from
//!   the middle.  A ticked call that needed an unticked one fails, and the status bar says why.
//!   **Discard** ([`discard`]) takes every change back.
//!
//! With review off, edits apply as they arrive, each turn one undo step.
//!
//! ```mermaid
//! flowchart LR
//!     call[Write tool call, review on] --> made[Edits made, not recorded]
//!     made --> outline[Dotted outline on the canvas]
//!     made --> list[Waiting for review in the panel]
//!     code[set_handler, review on] --> before[Before and after in the panel]
//!     list -->|Apply| step[One undo step of the ticked calls]
//!     before -->|Apply| write[Handler written]
//!     list -->|Discard| back[Every edit taken back]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::Ui;
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use serde_json::{Value, json};

use super::activity::{self, SharedEdits};
use super::policy;
use super::server::ToolReply;
use super::tools_code;
use super::tools_write::{self, undo_name};
use crate::app::{self, ChassisState};
use crate::commands::catalog::{Applied, Change, Outcome, find_widget};
use crate::designer::surface::clear_layer;

/// What a held call answers the assistant, under `review`.
pub const WAITING: &str = "waiting for the person to apply or discard it in Chassis";

/// The color of a proposed widget's dotted outline.
pub const OUTLINE_INK: Color = Color::BLACK;

/// One change waiting for review: one call's edits, or one handler's new body.
#[derive(Debug, Clone)]
pub struct Proposed {
    /// The line the panel shows, such as `+ Button  HelpButton  "Help"`.
    pub summary: String,
    /// The person leaves it ticked: Apply keeps it.
    pub included: bool,
    /// What it changes.
    pub(crate) kind: ProposedKind,
}

/// What a [`Proposed`] change holds.
#[derive(Debug, Clone)]
pub(crate) enum ProposedKind {
    /// Edits already made on the canvas, not yet recorded.
    Edits {
        /// The tool that made them, run again when an earlier change is unticked.
        tool: String,
        /// Its arguments.
        arguments: Value,
        /// The request they were made for.
        request: String,
        /// The edits.
        edits: SharedEdits,
        /// The names of the widgets they add or change, outlined on the canvas.
        widgets: Vec<String>,
        /// The call that made them, as [`activity::Activity::last_call`] gives it; `None`
        /// outside a client's call.
        listed: Option<(usize, usize)>,
    },
    /// A handler's new body, not yet written.
    Code {
        /// The `set_handler` call's arguments, run again on Apply.
        arguments: Value,
        /// The handler's body now; empty when there is no handler yet.
        before: String,
        /// The body the assistant proposes.
        after: String,
        /// The call that proposed it, as [`activity::Activity::last_call`] gives it; `None`
        /// outside a client's call.
        listed: Option<(usize, usize)>,
    },
}

/// Review mode's state: the changes waiting, and whether a call's edits are being held.
#[derive(Debug, Clone, Default)]
pub struct Review {
    /// The call running now is held for review: its edits are not recorded.
    pub(crate) holding: bool,
    /// The tool and arguments of the call running now, kept with its held edits.
    pub(crate) call: Option<(String, Value)>,
    /// The changes waiting, in the order made.
    pub changes: Vec<Proposed>,
}

impl Review {
    /// Returns how many changes wait for review.
    ///
    /// # Returns
    ///
    /// The count.
    pub fn count(&self) -> usize {
        self.changes.len()
    }

    /// Returns whether any change waits for review.
    ///
    /// # Returns
    ///
    /// `true` when Apply and Discard have something to do.
    pub fn is_pending(&self) -> bool {
        !self.changes.is_empty()
    }

    /// Returns how many of the changes waiting were made in a turn of the activity log.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position.
    ///
    /// # Returns
    ///
    /// The count.
    pub(crate) fn waiting_in(&self, turn: usize) -> usize {
        self.changes
            .iter()
            .filter(|change| match &change.kind {
                ProposedKind::Edits { listed, .. } | ProposedKind::Code { listed, .. } => {
                    listed.is_some_and(|(made_in, _)| made_in == turn)
                }
            })
            .count()
    }

    /// Ticks or unticks a change.
    ///
    /// # Arguments
    ///
    /// * `index` - Its position in [`changes`](Review::changes).
    pub fn toggle(&mut self, index: usize) {
        if let Some(change) = self.changes.get_mut(index) {
            change.included = !change.included;
        }
    }

    /// Returns the names of the widgets to outline: those of the ticked edits.
    ///
    /// # Returns
    ///
    /// The names, each once.
    pub fn outlined(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();

        for change in self.changes.iter().filter(|change| change.included) {
            if let ProposedKind::Edits { widgets, .. } = &change.kind {
                for name in widgets {
                    if !names.contains(name) {
                        names.push(name.clone());
                    }
                }
            }
        }

        names
    }
}

/// Returns whether the call running now is held for review.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// `true` when its edits wait for review instead of being recorded.
pub(crate) fn is_holding(state: &ChassisState) -> bool {
    state.assistant.review.holding
}

/// What follows a widget whose type the widget registry does not have, in the review list.
const UNKNOWN_TYPE: &str = "  (unknown type)";

/// What follows a property its widget does not have, in the review list.
const UNKNOWN_PROPERTY: &str = "  (unknown property)";

/// Returns a call's line in the review list: what each of its changes does, such as
/// `+ Button  HelpButton  "Help"` for a widget added with its text.
///
/// # Arguments
///
/// * `tool` - The tool's name, used when nothing else describes the call.
/// * `outcomes` - What the call changed.
///
/// # Returns
///
/// The line.
pub fn summary(tool: &str, outcomes: &[Outcome]) -> String {
    let changes: Vec<&Change> = outcomes.iter().flat_map(|o| &o.changes).collect();
    let mut parts: Vec<String> = Vec::new();
    let added: Vec<&str> = changes
        .iter()
        .filter_map(|change| match change {
            Change::WidgetAdded { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();

    for change in &changes {
        let part = match change {
            Change::FormCreated { name } => format!("+ Form  {name}"),
            Change::WidgetAdded {
                name,
                type_name,
                unknown,
                ..
            } => {
                let short = type_name.rsplit('.').next().unwrap_or(type_name);
                let mut chars = short.chars();
                let short: String = chars
                    .next()
                    .map(|first| first.to_uppercase().chain(chars).collect())
                    .unwrap_or_default();
                // A widget's text, set in the same call, is part of what it adds.
                let text = changes.iter().find_map(|c| match c {
                    Change::PropertyChanged {
                        widget,
                        property,
                        new: Value::String(text),
                        ..
                    } if widget == name && property == "text" => Some(text.clone()),
                    _ => None,
                });

                let text = text.map(|text| format!("  \"{text}\"")).unwrap_or_default();
                let mark = if *unknown { UNKNOWN_TYPE } else { "" };

                format!("+ {short}  {name}{text}{mark}")
            }
            Change::PropertyChanged {
                widget,
                property,
                unknown: true,
                ..
            } => format!("~ {widget}  {property}{UNKNOWN_PROPERTY}"),
            Change::PropertyChanged {
                widget, property, ..
            } if !added.contains(&widget.as_str()) => format!("~ {widget}  {property}"),
            Change::WidgetMoved { widget, .. } if !added.contains(&widget.as_str()) => {
                format!("~ {widget}  moved")
            }
            Change::WidgetDeleted { widget, .. } => format!("- {widget}"),
            Change::LayoutSet { widget, .. } => format!("~ {widget}  layout"),
            Change::WidgetRenamed { old, new } => format!("~ {old} → {new}"),
            Change::ResourceAdded { name, .. } => format!("+ {name}"),
            Change::ResourceDeleted { kind, name } => format!("- {kind}  {name}"),
            Change::StringSet { name, new, .. } => format!("~ {name}  \"{new}\""),
            _ => continue,
        };

        if !parts.contains(&part) {
            parts.push(part);
        }
    }

    if parts.is_empty() {
        tool.to_string()
    } else {
        parts.join(", ")
    }
}

/// Returns the names of the widgets a call added or changed, to outline on the canvas.
///
/// # Arguments
///
/// * `outcomes` - What the call changed.
///
/// # Returns
///
/// The names, each once.
fn changed_widgets(outcomes: &[Outcome]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();

    for change in outcomes.iter().flat_map(|o| &o.changes) {
        let name = match change {
            Change::WidgetAdded { name, .. } => name,
            Change::PropertyChanged { widget, .. }
            | Change::WidgetMoved { widget, .. }
            | Change::LayoutSet { widget, .. } => widget,
            Change::WidgetRenamed { new, .. } => new,
            _ => continue,
        };

        if !names.contains(name) {
            names.push(name.clone());
        }
    }

    names
}

/// Holds a call's edits for review instead of recording them.  They stay on the canvas.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `tool` - The tool's name.
/// * `request` - The request they were made for; empty for none.
/// * `applied` - The edits, already made.
/// * `outcomes` - What they changed.
pub(crate) fn hold_edits(
    state: &mut ChassisState,
    tool: &str,
    request: &str,
    applied: Applied,
    outcomes: &[Outcome],
) {
    let (tool_name, arguments) = state
        .assistant
        .review
        .call
        .clone()
        .unwrap_or_else(|| (tool.to_string(), Value::Null));

    let listed = activity::running_call(state);

    state.assistant.review.changes.push(Proposed {
        summary: summary(tool, outcomes),
        included: true,
        kind: ProposedKind::Edits {
            tool: tool_name,
            arguments,
            request: request.trim().to_string(),
            edits: SharedEdits::new(applied),
            widgets: changed_widgets(outcomes),
            listed,
        },
    });
}

/// Holds a handler's new body for review instead of writing it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `handler` - The handler's name, such as `on_ok_button_clicked`.
/// * `arguments` - The `set_handler` call's arguments.
/// * `before` - The body now; empty when there is no handler yet.
/// * `after` - The proposed body.
///
/// # Returns
///
/// What the call answers: that the code waits for review.
pub(crate) fn hold_code(
    state: &mut ChassisState,
    handler: &str,
    arguments: &Value,
    before: String,
    after: String,
) -> ToolReply {
    let listed = activity::running_call(state);

    state.assistant.review.changes.push(Proposed {
        summary: format!("~ fn {handler}"),
        included: true,
        kind: ProposedKind::Code {
            arguments: arguments.clone(),
            before,
            after,
            listed,
        },
    });

    Ok(json!({ "handler": handler, "review": WAITING }))
}

/// Applies the changes waiting for review: records the ticked edits of each turn as one undo
/// step named for its request (or each edit as its own, when turns are not grouped), then writes
/// the ticked handler code.  With a change unticked, every held
/// edit is first taken back, the last first, and the ticked calls run again.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
///
/// # Returns
///
/// How many changes were kept.
pub fn apply(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> usize {
    let mut changes = std::mem::take(&mut state.assistant.review.changes);
    let mut failures = Vec::new();

    if changes.iter().any(|change| !change.included) {
        changes = run_again(state, ui, changes, &mut failures);
    }

    let grouped = policy::of(state).group_turns;
    // The edits of each turn that proposed some, in the order made: the turn, its request, the
    // edits, and how many calls made them.  Where turns alternate, a turn has several groups:
    // edits must be recorded in the order made, or they can't be taken back.
    let mut groups: Vec<(Option<usize>, String, Applied, usize)> = Vec::new();
    let mut code = Vec::new();
    let mut kept = 0;

    for change in changes.into_iter().filter(|change| change.included) {
        kept += 1;

        match change.kind {
            ProposedKind::Edits {
                tool,
                request: asked,
                edits,
                listed,
                ..
            } if !grouped => {
                let applied = std::mem::take(&mut *edits.0.borrow_mut());

                let name = undo_name(&asked, &tool);

                activity::record(state, ui, name, &asked, listed, applied, 1);
            }
            ProposedKind::Edits {
                request: asked,
                edits,
                listed,
                ..
            } => {
                let turn = state.assistant.activity.turn_of(&asked, listed);
                let edits = std::mem::take(&mut *edits.0.borrow_mut());

                match groups.last_mut().filter(|group| group.0 == turn) {
                    Some((_, request, applied, calls)) => {
                        if request.is_empty() {
                            *request = asked;
                        }

                        applied.extend(edits);
                        *calls += 1;
                    }
                    None => groups.push((turn, asked, edits, 1)),
                }
            }
            ProposedKind::Code { arguments, .. } => code.push(arguments),
        }
    }

    for (turn, request, applied, calls) in groups {
        if !applied.is_empty() {
            let name = undo_name(&request, "edit");

            activity::record_in(state, ui, turn, name, None, applied, calls);
        }
    }

    tools_write::rebuild(state, ui);

    for arguments in code {
        if let Some(Err(message)) = tools_code::run(state, ui, tools_code::SET_HANDLER, &arguments)
        {
            failures.push(message);
        }
    }

    let noun = if kept == 1 { "change" } else { "changes" };

    state.message = match failures.first() {
        Some(failure) => format!("Applied {kept} assistant {noun}; one could not be: {failure}"),
        None => format!("Applied {kept} assistant {noun}"),
    };
    app::refresh(ui, state);
    kept
}

/// Takes every held edit back, the last first, then runs the ticked calls again, held, so
/// their new edits can be applied as one step.  Handler code is kept as it is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `changes` - The changes waiting for review.
/// * `failures` - Gets the message of each ticked call that fails when run again.
///
/// # Returns
///
/// The ticked changes, with the edits of the calls run again.
fn run_again(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    changes: Vec<Proposed>,
    failures: &mut Vec<String>,
) -> Vec<Proposed> {
    for change in changes.iter().rev() {
        if let ProposedKind::Edits { edits, .. } = &change.kind {
            edits.revert(state, ui);
        }
    }

    tools_write::rebuild(state, ui);

    let mut kept = Vec::new();

    for change in changes.into_iter().filter(|change| change.included) {
        let ProposedKind::Edits {
            tool,
            arguments,
            listed,
            ..
        } = &change.kind
        else {
            kept.push(change);
            continue;
        };

        state.assistant.activity.set_running(*listed);

        let reply = super::perform(state, ui, tool, arguments, true);

        state.assistant.activity.set_running(None);

        if let Err(message) = reply {
            failures.push(message);
        }

        kept.append(&mut state.assistant.review.changes);
    }

    kept
}

/// Discards the changes waiting for review: every edit is taken back, the last first, and no
/// handler code is written.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
///
/// # Returns
///
/// How many changes were dropped.
pub fn discard(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> usize {
    let changes = std::mem::take(&mut state.assistant.review.changes);

    for change in changes.iter().rev() {
        if let ProposedKind::Edits { edits, .. } = &change.kind {
            edits.revert(state, ui);
        }
    }

    tools_write::rebuild(state, ui);

    let noun = if changes.len() == 1 {
        "change"
    } else {
        "changes"
    };

    state.message = format!("Discarded {} assistant {noun}", changes.len());
    app::refresh(ui, state);
    changes.len()
}

/// A proposed widget on the design surface: the widget washed out, with a dotted outline just
/// outside it.  It is a child of the surface's content, over the form, and is never saved.
#[derive(Debug)]
pub struct ProposedOutline {
    /// Position, size, flags, and state.
    core: WidgetCore,
}

impl ProposedOutline {
    /// Creates an outline around a widget.
    ///
    /// # Arguments
    ///
    /// * `around` - The widget's rectangle, relative to the surface's content.
    ///
    /// # Returns
    ///
    /// The outline, one pixel larger than the widget on every side.
    pub fn new(around: Rect) -> Self {
        Self {
            core: WidgetCore::new(
                point(around.x - 1, around.y - 1),
                size(around.w + 2, around.h + 2),
            ),
        }
    }
}

impl Widget for ProposedOutline {
    /// Returns the outline's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the outline's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Washes the widget out with a white dither, which also breaks its own border into dots,
    /// and draws a dotted outline around it.  Flat: no bevel, gradient, or shadow.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the outline.
    fn paint(&self, p: &mut dyn Painter) {
        clear_layer(p);

        let Rect { w, h, .. } = Rect::new(0, 0, self.get_size().w, self.get_size().h);

        if w < 2 || h < 2 {
            return;
        }

        p.dither_overlay(Rect::new(1, 1, w - 2, h - 2), Color::WHITE);
        p.dither_overlay(Rect::new(0, 0, w, 1), OUTLINE_INK);
        p.dither_overlay(Rect::new(0, h as i32 - 1, w, 1), OUTLINE_INK);
        p.dither_overlay(Rect::new(0, 0, 1, h), OUTLINE_INK);
        p.dither_overlay(Rect::new(w as i32 - 1, 0, 1, h), OUTLINE_INK);
    }
}

/// Returns the outlines on the surface.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `content` - The surface's content.
///
/// # Returns
///
/// Their IDs.
fn outlines(cache: &WidgetCache, content: WidgetId) -> Vec<WidgetId> {
    cache
        .children_of(content)
        .iter()
        .copied()
        .filter(|&id| cache.get_as::<ProposedOutline>(id).is_some())
        .collect()
}

/// Returns where the outlines go: around each visible widget of the open form that a ticked
/// change waiting for review adds or changes.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// The widgets' rectangles, relative to the surface's content.
pub fn places(cache: &WidgetCache, state: &ChassisState) -> Vec<Rect> {
    let Some(form) = state.designer.form() else {
        return Vec::new();
    };
    let root = form.root();
    let base = cache.absolute_origin(state.ids.surface.content);

    state
        .assistant
        .review
        .outlined()
        .iter()
        .filter_map(|name| {
            let object = find_widget(state, name).ok()?;
            let id = form.id(object).filter(|&id| id != root)?;
            let visible = cache.visible_rect(id)?;

            Some(Rect::new(
                visible.x - base.x,
                visible.y - base.y,
                visible.w,
                visible.h,
            ))
        })
        .collect()
}

/// Brings the outlines up to date: one around every proposed widget, over the form, and none
/// once nothing waits for review.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
pub fn show_outlines(cache: &mut WidgetCache, state: &ChassisState) {
    let content = state.ids.surface.content;
    let wanted = places(cache, state);
    let current = outlines(cache, content);
    let last = cache.children_of(content).len();
    let unchanged = current.len() == wanted.len()
        && current.iter().zip(&wanted).all(|(&id, rect)| {
            cache
                .get(id)
                .is_some_and(|w| w.get_origin() == point(rect.x - 1, rect.y - 1))
        })
        && current
            .iter()
            .enumerate()
            .all(|(n, &id)| cache.stacking_index(id) == Some(last - current.len() + n));

    if unchanged {
        return;
    }

    for id in current {
        let _ = cache.remove(id);
    }

    for rect in wanted {
        cache.add_child(content, Box::new(ProposedOutline::new(rect)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::catalog::Change;

    fn outcome(changes: Vec<Change>) -> Outcome {
        Outcome {
            command: "form.add_widget".into(),
            changes,
        }
    }

    #[test]
    fn an_added_widget_is_summarized_with_its_text() {
        let outcomes = [outcome(vec![
            Change::WidgetAdded {
                form: "ContactDialog".into(),
                name: "HelpButton".into(),
                type_name: "pushrod.button".into(),
                object: 9,
                unknown: false,
            },
            Change::PropertyChanged {
                widget: "HelpButton".into(),
                property: "text".into(),
                old: Value::Null,
                new: json!("Help"),
                unknown: false,
            },
        ])];

        assert_eq!(
            summary("add_widget", &outcomes),
            "+ Button  HelpButton  \"Help\""
        );
        assert_eq!(changed_widgets(&outcomes), ["HelpButton"]);
    }

    #[test]
    fn other_changes_say_what_changed() {
        let outcomes = [outcome(vec![
            Change::PropertyChanged {
                widget: "OkButton".into(),
                property: "default".into(),
                old: json!(false),
                new: json!(true),
                unknown: false,
            },
            Change::WidgetRenamed {
                old: "Button1".into(),
                new: "SaveButton".into(),
            },
        ])];

        assert_eq!(
            summary("set_properties", &outcomes),
            "~ OkButton  default, ~ Button1 → SaveButton"
        );
        assert_eq!(summary("form.open", &[]), "form.open");
    }

    #[test]
    fn unticked_changes_are_not_outlined() {
        let edits = |name: &str| Proposed {
            summary: String::new(),
            included: true,
            kind: ProposedKind::Edits {
                tool: "add_widget".into(),
                arguments: Value::Null,
                request: "r".into(),
                edits: SharedEdits::default(),
                widgets: vec![name.to_string()],
                listed: None,
            },
        };
        let mut review = Review {
            holding: false,
            call: None,
            changes: vec![edits("HelpButton"), edits("OkButton"), edits("HelpButton")],
        };

        assert_eq!(review.count(), 3);
        assert_eq!(review.outlined(), ["HelpButton", "OkButton"]);
        review.toggle(1);
        assert_eq!(review.outlined(), ["HelpButton"]);
        review.toggle(7);
        assert!(review.is_pending());
    }
}
