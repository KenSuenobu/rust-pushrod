//! The handlers of the `TestForm` form.  Chassis adds a function here for each event you
//! handle, and never changes what you write inside one.

use crate::AppState;
use pushrod::engine::Ui;
use pushrod_widgets::alert::AlertExt;
use pushrod_widgets::alert::AlertKind;
use pushrod_widgets::text::Text;
use pushrod::cache::WidgetCache;
use pushrod::widget::ROOT_WIDGET_ID;
use pushrod::widget::WidgetId;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::list_view::VecModel;
use pushrod_widgets::table_view::TableView;
use pushrod_widgets::table_view::VecTable;
use pushrod_widgets::file_chooser::FileChooserExt;
use pushrod_widgets::file_chooser::FileChooserMode;
use pushrod_widgets::text_area::TextArea;
use pushrod_widgets::progress_bar::ProgressBar;
use pushrod_widgets::button::Button;
use std::sync::atomic::Ordering;
use std::sync::atomic::AtomicBool;
use pushrod_widgets::tab_view::TabView;
use pushrod_widgets::list_view::ListModel;

pub fn on_ask_yes_no_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    ui.alert(
        AlertKind::Question,
        "Delete the note?",
        "A deleted note cannot be brought back.",
        &["Yes", "No"],
        1,
        |_state, ui, button| {
            let answer = if button == 0 {
                "You chose Yes."
            } else {
                "You chose No."
            };

            if let Some(label) =
                widget_named(ui.widgets(), "StatusLabel").and_then(|id| ui.get_mut::<Text>(id))
            {
                label.set_text(answer.to_string());
            }
        },
    );
}

pub fn on_validate_fields_before_ok_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let mut empty = Vec::new();

    for name in ["NameField", "EmailField"] {
        let filled = widget_named(ui.widgets(), name)
            .and_then(|id| ui.get::<TextField>(id))
            .is_some_and(|field| !field.text().trim().is_empty());

        if !filled {
            empty.push(name);
        }
    }

    if empty.is_empty() {
        // Every field is filled in: what OK does goes here.
    } else {
        let message = format!("Fill in {} first.", empty.join(" and "));

        ui.alert(AlertKind::Warning, "Some fields are empty", &message, &["OK"], 0, |_, _, _| {});
    }
}

pub fn on_clear_fields_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    for name in ["NameField", "EmailField"] {
        if let Some(field) = widget_named(ui.widgets(), name).and_then(|id| ui.get_mut::<TextField>(id)) {
            field.set_text("");
        }
    }
}

pub fn on_close_window_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    ui.quit();
}

pub fn on_confirm_before_closing_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    ui.alert(
        AlertKind::Question,
        "Close the window?",
        "Changes that are not saved will be lost.",
        &["Close", "Cancel"],
        1,
        |_state, ui, button| {
            if button == 0 {
                ui.quit();
            }
        },
    );
}

pub fn on_copy_to_clipboard_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(text) = widget_named(ui.widgets(), "NameField")
        .and_then(|id| ui.get::<TextField>(id))
        .map(TextField::text)
    {
        ui.widgets().set_clipboard_text(text);
    }
}

pub fn on_enable_button_when_filled_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let filled = widget_named(ui.widgets(), "NameField")
        .and_then(|id| ui.get::<TextField>(id))
        .is_some_and(|field| !field.text().trim().is_empty());

    if let Some(button) = widget_named(ui.widgets(), "OkButton").and_then(|id| ui.widgets().get_mut(id)) {
        button.set_enabled(filled);
    }
}

pub fn on_enable_with_check_box_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let checked = widget_named(ui.widgets(), "AgreeBox")
        .and_then(|id| ui.get::<CheckBox>(id))
        .is_some_and(CheckBox::is_checked);

    if let Some(widget) = widget_named(ui.widgets(), "StatusLabel").and_then(|id| ui.widgets().get_mut(id)) {
        widget.set_enabled(checked);
    }
}

pub fn on_fill_list_from_vec_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let names = vec!["Jane Doe", "John Doe", "Alex Example"];

    if let Some(model) = widget_named(ui.widgets(), "PeopleList")
        .and_then(|id| ui.get_mut::<ListView>(id))
        .and_then(|list| list.model_mut::<VecModel>())
    {
        model.reset(names);
    }
}

pub fn on_fill_table_from_vec_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let rows = vec![["Order 1001", "Pending"], ["Order 1002", "Shipped"]];

    if let Some(model) = widget_named(ui.widgets(), "OrdersTable")
        .and_then(|id| ui.get_mut::<TableView>(id))
        .and_then(|table| table.model_mut::<VecTable>())
    {
        model.reset(rows);
    }
}

pub fn on_open_url_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let url = "https://example.com";

    #[cfg(target_os = "windows")]
    let opened = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "macos")]
    let opened = std::process::Command::new("open").arg(url).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let opened = std::process::Command::new("xdg-open").arg(url).spawn();

    if let Err(error) = opened {
        let message = format!("{url}: {error}");

        ui.alert(AlertKind::Error, "Could not open the page", &message, &["OK"], 0, |_, _, _| {});
    }
}

pub fn on_open_file_into_text_area_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    ui.file_chooser(FileChooserMode::Open, ".", "*.txt", |_state, ui, path| {
        let Some(path) = path else {
            return;
        };

        match std::fs::read_to_string(&path) {
            Ok(text) => {
                if let Some(area) =
                    widget_named(ui.widgets(), "NotesArea").and_then(|id| ui.get_mut::<TextArea>(id))
                {
                    area.set_text(&text);
                }
            }
            Err(error) => {
                let message = format!("{}: {error}", path.display());

                ui.alert(AlertKind::Error, "Could not open the file", &message, &["OK"], 0, |_, _, _| {});
            }
        }
    });
}

pub fn on_focus_field_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(id) = widget_named(ui.widgets(), "NameField") {
        ui.set_focus(id);
    }
}

pub fn on_save_text_area_to_file_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    ui.file_chooser(FileChooserMode::Save, ".", "*.txt", |_state, ui, path| {
        let Some(path) = path else {
            return;
        };
        let text = widget_named(ui.widgets(), "NotesArea")
            .and_then(|id| ui.get::<TextArea>(id))
            .map(TextArea::text)
            .unwrap_or_default();

        if let Err(error) = std::fs::write(&path, text) {
            let message = format!("{}: {error}", path.display());

            ui.alert(AlertKind::Error, "Could not save the file", &message, &["OK"], 0, |_, _, _| {});
        }
    });
}

pub fn on_show_message_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    ui.alert(
        AlertKind::Info,
        "Saved",
        "Your changes were saved.",
        &["OK"],
        0,
        |_state, _ui, _button| {},
    );
}

pub fn on_show_hide_widget_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(widget) = widget_named(ui.widgets(), "StatusLabel").and_then(|id| ui.widgets().get_mut(id)) {
        let hidden = widget.is_hidden();

        widget.set_hidden(!hidden);
    }
}

pub fn on_set_progress_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let done = 40.0;

    if let Some(bar) = widget_named(ui.widgets(), "TaskBar").and_then(|id| ui.get_mut::<ProgressBar>(id)) {
        bar.set_value(Some(done));
    }
}

pub fn on_set_label_text_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(label) = widget_named(ui.widgets(), "StatusLabel")
        .and_then(|id| ui.get_mut::<Text>(id))
    {
        label.set_text("Ready".to_string());
    }
}

pub fn on_start_stop_timer_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    // timer_tick, below, does the timer's work; register it once in main.rs, as its comment says.
    let running = !TIMER_RUNNING.load(Ordering::Relaxed);

    TIMER_RUNNING.store(running, Ordering::Relaxed);

    if let Some(button) =
        widget_named(ui.widgets(), "OkButton").and_then(|id| ui.get_mut::<Button>(id))
    {
        button.set_text(if running { "Stop" } else { "Start" }.to_string());
    }
}

pub fn on_switch_tab_page_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if let Some(tabs) = widget_named(ui.widgets(), "PagesTabs").and_then(|id| ui.get_mut::<TabView>(id)) {
        let next = tabs.selected_page().map_or(0, |page| page + 1);

        if !tabs.select_page(next) {
            tabs.select_page(0);
        }
    }
}

pub fn on_selected_list_row_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let chosen = widget_named(ui.widgets(), "PeopleList")
        .and_then(|id| ui.get::<ListView>(id))
        .and_then(|list| {
            let row = *list.selected_rows().first()?;

            Some(list.model::<VecModel>()?.item(row))
        });

    if let Some(label) = widget_named(ui.widgets(), "StatusLabel").and_then(|id| ui.get_mut::<Text>(id)) {
        label.set_text(chosen.unwrap_or_else(|| "Nothing is selected.".to_string()));
    }
}

pub fn on_greet_from_field_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let name = widget_named(ui.widgets(), "NameField")
        .and_then(|id| ui.get::<TextField>(id))
        .map(TextField::text)
        .unwrap_or_default();

    if let Some(label) = widget_named(ui.widgets(), "StatusLabel").and_then(|id| ui.get_mut::<Text>(id)) {
        label.set_text(format!("Hello, {}!", name.trim()));
    }
}

/// Finds a widget of the window by its name: the name the form gives it, such as `OkButton`.
/// Chassis added this function for a recipe; the recipes share it.
///
/// # Arguments
///
/// * `widgets` - The window's widgets, `ui.widgets()`.
/// * `name` - The widget's name.
///
/// # Returns
///
/// The widget's ID, or `None` when no widget has that name.
fn widget_named(widgets: &WidgetCache, name: &str) -> Option<WidgetId> {
    let mut waiting = vec![ROOT_WIDGET_ID];

    while let Some(id) = waiting.pop() {
        if widgets.get(id).and_then(|widget| widget.name()) == Some(name) {
            return Some(id);
        }

        waiting.extend_from_slice(widgets.children_of(id));
    }

    None
}

/// Whether the timer is running.  The recipe's button turns it on and off.
static TIMER_RUNNING: AtomicBool = AtomicBool::new(false);

/// Runs on each tick of the timer, and does its work only while the timer is running.  Chassis
/// added this function for a recipe.  Register it once, in `main.rs`, before the window runs:
///
/// ```text
/// engine.on_timer(std::time::Duration::from_secs(1), true, forms::test_form::timer_tick);
/// ```
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn timer_tick(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if TIMER_RUNNING.load(Ordering::Relaxed) {
        // What the timer does on each tick goes here.
    }
}
