//! Loads the `Main` form and the `QUESTIONS` file, and runs the quiz.

use crate::generated::{self, ids};
use crate::{ANSWERS, Question, fill_template, parse_questions};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::alert::{AlertExt, AlertKind};
use pushrod_widgets::button::Button;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::text::Text;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../quiz.prsc");

/// The window's width, the form's width.
pub const WINDOW_W: u32 = 420;
/// The window's height, the form's height.
pub const WINDOW_H: u32 = 236;

/// The strings of the resource file the quiz fills in at run time.
#[derive(Debug, Clone, Default)]
pub struct Texts {
    /// `NEXT`: the button's label.
    pub next: String,
    /// `FINISH`: the button's label on the last question.
    pub finish: String,
    /// `PROGRESS`: the question number, with `{n}` and `{total}`.
    pub progress: String,
    /// `SCORE_TITLE`: the alert's title.
    pub score_title: String,
    /// `SCORE_MESSAGE`: the alert's message, with `{score}` and `{total}`.
    pub score_message: String,
    /// `PLAY_AGAIN`: the alert's button.
    pub play_again: String,
}

/// The quiz's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {
    /// The questions, from the `QUESTIONS` file.
    pub questions: Vec<Question>,
    /// The strings of the interface.
    pub texts: Texts,
    /// The zero-based index of the question being asked.
    pub current: usize,
    /// How many questions were answered correctly so far.
    pub score: usize,
    /// The progress label, "Question n of total".
    pub progress_label: WidgetId,
    /// The progress bar.
    pub progress: WidgetId,
    /// The question text.
    pub question: WidgetId,
    /// The four answer radio buttons, top to bottom.
    pub answers: [WidgetId; ANSWERS],
    /// The Next button.
    pub next: WidgetId,
}

/// Creates the engine, loads the `Main` form and the questions, wires the handler, and shows the
/// first question.
///
/// # Returns
///
/// The engine and the state, ready to run or to drive with `Engine::dispatch`.
///
/// # Errors
///
/// Returns the error of loading the resource file, the form, or the `QUESTIONS` file.
pub fn build() -> Result<(Engine<AppState>, AppState)> {
    let file = FormFile::from_bytes(RESOURCES)
        .map_err(|e| Error::form_file("quiz.prsc", e.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, "Main")?;
    let questions = file
        .resources
        .files
        .get(ids::files::QUESTIONS.0)
        .ok_or_else(|| Error::form_file("quiz.prsc", "there is no QUESTIONS file".to_string()))
        .and_then(|entry| {
            parse_questions(&String::from_utf8_lossy(&entry.value.data))
                .map_err(|e| Error::form_file("quiz.prsc", format!("QUESTIONS: {e}")))
        })?;
    let string = |id: pushrod::resource::StringId| {
        file.resources
            .strings
            .get(id.0)
            .map(|entry| entry.value.clone())
            .unwrap_or_default()
    };
    let widget = |index| form.widget(index).unwrap_or_default();
    let mut state = AppState {
        questions,
        texts: Texts {
            next: string(ids::strings::NEXT),
            finish: string(ids::strings::FINISH),
            progress: string(ids::strings::PROGRESS),
            score_title: string(ids::strings::SCORE_TITLE),
            score_message: string(ids::strings::SCORE_MESSAGE),
            play_again: string(ids::strings::PLAY_AGAIN),
        },
        current: 0,
        score: 0,
        progress_label: widget(ids::main::PROGRESS_LABEL),
        progress: widget(ids::main::PROGRESS),
        question: widget(ids::main::QUESTION),
        answers: [
            widget(ids::main::ANSWER_1),
            widget(ids::main::ANSWER_2),
            widget(ids::main::ANSWER_3),
            widget(ids::main::ANSWER_4),
        ],
        next: widget(ids::main::NEXT),
    };

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(form.root())
        && root.get_color().a == 0
    {
        root.set_color(pushrod::color::Color::RGB(235, 235, 235));
    }

    generated::main_wiring::wire(&mut engine, &form);
    show_question(engine.widgets(), &mut state);
    Ok((engine, state))
}

/// Shows the question at `state.current`: its text, a fresh set of answers with none chosen, the
/// position in the progress label and the progress bar, and the button's label.
///
/// # Arguments
///
/// * `widgets` - The window's widgets.
/// * `state` - The quiz.
pub fn show_question(widgets: &mut pushrod::cache::WidgetCache, state: &mut AppState) {
    let total = state.questions.len();
    let Some(question) = state.questions.get(state.current).cloned() else {
        return;
    };
    let position = state.current + 1;
    let label = fill_template(
        &state.texts.progress,
        &[("n", position.to_string()), ("total", total.to_string())],
    );
    let button = if position == total {
        state.texts.finish.clone()
    } else {
        state.texts.next.clone()
    };

    if let Some(text) = widgets.get_as_mut::<Text>(state.progress_label) {
        text.set_text(label);
    }
    if let Some(bar) = widgets.get_as_mut::<ProgressBar>(state.progress) {
        bar.set_max(total as f64);
        bar.set_value(Some(position as f64));
    }
    if let Some(text) = widgets.get_as_mut::<Text>(state.question) {
        text.set_text(question.text);
    }
    for (id, answer) in state.answers.iter().zip(question.answers) {
        if let Some(radio) = widgets.get_as_mut::<RadioButton>(*id) {
            radio.set_text(answer);
            radio.set_checked(false);
        }
    }
    if let Some(next) = widgets.get_as_mut::<Button>(state.next) {
        next.set_text(button);
    }
}

/// Returns the index of the answer chosen, if any.
///
/// # Arguments
///
/// * `widgets` - The window's widgets.
/// * `state` - The quiz.
///
/// # Returns
///
/// The zero-based index of the checked radio button, or `None` when none is checked.
pub fn chosen(widgets: &pushrod::cache::WidgetCache, state: &AppState) -> Option<usize> {
    state.answers.iter().position(|id| {
        widgets
            .get_as::<RadioButton>(*id)
            .is_some_and(RadioButton::is_checked)
    })
}

/// Handles the Next button: scores the chosen answer, then shows the next question or, after the
/// last one, the score in an alert.  Nothing happens while no answer is chosen.
///
/// # Arguments
///
/// * `state` - The quiz.
/// * `ui` - The callback handle.
pub fn next(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let Some(choice) = chosen(ui.widgets(), state) else {
        return;
    };
    let Some(question) = state.questions.get(state.current) else {
        return;
    };

    if choice == question.correct {
        state.score += 1;
    }

    if state.current + 1 < state.questions.len() {
        state.current += 1;
        show_question(ui.widgets(), state);
        return;
    }

    let total = state.questions.len();
    let message = fill_template(
        &state.texts.score_message,
        &[
            ("score", state.score.to_string()),
            ("total", total.to_string()),
        ],
    );
    let title = state.texts.score_title.clone();
    let again = state.texts.play_again.clone();

    // The alert is modal; its button starts the quiz over.
    ui.alert(
        AlertKind::Info,
        &title,
        &message,
        &[again.as_str()],
        0,
        |state: &mut AppState, ui, _choice| {
            state.current = 0;
            state.score = 0;
            show_question(ui.widgets(), state);
        },
    );
}
