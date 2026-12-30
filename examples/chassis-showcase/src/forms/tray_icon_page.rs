//! The `TrayIconPage` form: an icon in the system tray with Pushrod's own artwork at 1x and 2x,
//! and a menu whose items run the application's code.
//!
//! The form holds every widget.  This application runs on `SDL2`, which has no tray, so the page
//! says the icon is not shown; the code is the same for a backend that has one.

use crate::app::AppState;
use crate::generated::ids::tray_icon_page as w;
use pushrod::desktop::{Tray, TrayIcon};
use pushrod::engine::Ui;
use pushrod::event::{EngineEvent, Event};
use pushrod::form::{FormIndex, MenuItem};
use pushrod::image::Image;
use pushrod::image_data;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The prefix of the tray menu's action names, so the page answers only its own.
const ACTION_PREFIX: &str = "tray.";

/// The tray icon's size at 1x, in pixels.
const ICON: u32 = 16;

/// Show tray icon was clicked: the icon is shown, or removed if it was showing.
pub fn on_show_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    if state.page_data.tray.is_some() {
        remove(state, ui);
        return;
    }

    let paused = state.page_data.tray_paused;
    let tray = Tray::new(tray_icon(paused), "Pushrod Showcase");

    tray.set_menu(tray_menu(paused));
    ui.set_tray(tray.clone());
    state.page_data.tray = Some(tray);
    set_button(state, ui, w::SHOW, "Remove tray icon");
}

/// Pause syncing was clicked: the pretend syncing pauses, or resumes.
pub fn on_pause_clicked(state: &mut AppState, ui: &mut Ui<AppState>) {
    let paused = !state.page_data.tray_paused;

    set_paused(state, ui, paused);
}

/// Shows whether the icon is showing, and runs what is chosen from the tray menu.
pub fn event(state: &mut AppState, ui: &mut Ui<AppState>, event: &Event) {
    match event {
        Event::Engine(EngineEvent::TrayUpdated { shown }) => {
            let status = if *shown {
                "The tray icon is showing: open its menu from the system tray."
            } else {
                "This backend or desktop has no system tray, so the icon is not shown."
            };

            set_line(state, ui, w::STATUS, status);
        }
        Event::Triggered { action, .. } if action.starts_with(ACTION_PREFIX) => {
            set_line(state, ui, w::CHOSEN, action);

            match action.as_str() {
                "tray.open" => ui.set_window_visible(true),
                "tray.pause" => on_pause_clicked(state, ui),
                "tray.remove" => remove(state, ui),
                _ => {}
            }
        }
        _ => {}
    }
}

/// The page is leaving: the icon goes, and the pretend syncing runs again.
pub fn leave(state: &mut AppState, ui: &mut Ui<AppState>) {
    if state.page_data.tray.is_some() {
        remove(state, ui);
    }

    set_paused(state, ui, false);
}

/// Removes the tray icon.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
fn remove(state: &mut AppState, ui: &mut Ui<AppState>) {
    state.page_data.tray = None;
    ui.remove_tray();
    set_button(state, ui, w::SHOW, "Show tray icon");
    set_line(state, ui, w::STATUS, "The tray icon is not showing.");
}

/// Pauses or resumes the pretend syncing: the tray shows the other artwork and menu.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
/// * `paused` - Whether syncing is paused.
fn set_paused(state: &mut AppState, ui: &mut Ui<AppState>, paused: bool) {
    state.page_data.tray_paused = paused;
    set_button(state, ui, w::PAUSE, pause_label(paused));

    if let Some(tray) = &state.page_data.tray {
        tray.set_icon(tray_icon(paused));
        tray.set_menu(tray_menu(paused));
    }
}

/// Sets the text of one of the form's lines.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
/// * `index` - The line's ID constant.
/// * `text` - The new text.
fn set_line(state: &AppState, ui: &mut Ui<AppState>, index: FormIndex, text: &str) {
    if let Some(line) = state.widget(index).and_then(|id| ui.get_mut::<Text>(id)) {
        line.set_text(text.to_string());
    }
}

/// Sets the text of one of the form's buttons.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
/// * `index` - The button's ID constant.
/// * `text` - The new text.
fn set_button(state: &AppState, ui: &mut Ui<AppState>, index: FormIndex, text: &str) {
    if let Some(button) = state.widget(index).and_then(|id| ui.get_mut::<Button>(id)) {
        button.set_text(text.to_string());
    }
}

/// Returns what the pause button and menu item say.
///
/// # Arguments
///
/// * `paused` - Whether syncing is paused.
///
/// # Returns
///
/// The label.
fn pause_label(paused: bool) -> &'static str {
    if paused {
        "Resume syncing"
    } else {
        "Pause syncing"
    }
}

/// Returns the tray menu.
///
/// # Arguments
///
/// * `paused` - Whether syncing is paused, which names the second item.
///
/// # Returns
///
/// The items.
fn tray_menu(paused: bool) -> Vec<MenuItem> {
    vec![
        MenuItem::command("Open Showcase", "tray.open"),
        MenuItem::command(pause_label(paused), "tray.pause"),
        MenuItem::Separator,
        MenuItem::command("Remove tray icon", "tray.remove"),
    ]
}

/// Builds the tray artwork for a status at 1x and 2x.
///
/// # Arguments
///
/// * `paused` - Whether to draw the paused artwork.
///
/// # Returns
///
/// The icon.
fn tray_icon(paused: bool) -> TrayIcon {
    TrayIcon::new(&icon_image(paused, 1)).with_high_density(&icon_image(paused, 2))
}

/// Draws the artwork at one scale and stores it as an image resource: a white frame on black with
/// a white square inside (syncing) or two white bars (paused).
///
/// # Arguments
///
/// * `paused` - Whether to draw the paused artwork.
/// * `scale` - 1 or 2.
///
/// # Returns
///
/// The image's key in [`image_data`]; the same artwork always gets the same key.
fn icon_image(paused: bool, scale: u32) -> String {
    let side = ICON * scale;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);

    for y in 0..side {
        for x in 0..side {
            let (ux, uy) = (x / scale, y / scale);
            let frame = ux <= 1 || uy <= 1 || ux >= ICON - 2 || uy >= ICON - 2;
            let inside = if paused {
                ((5..=6).contains(&ux) || (9..=10).contains(&ux)) && (4..=11).contains(&uy)
            } else {
                (5..=10).contains(&ux) && (5..=10).contains(&uy)
            };
            let value = if frame || inside { 255 } else { 0 };

            pixels.extend_from_slice(&[value, value, value, 255]);
        }
    }

    // A square of the right length always encodes; no bytes would only show no artwork.
    let png = Image::new(side, side, pixels)
        .and_then(|image| image.encode_png().ok())
        .unwrap_or_default();

    image_data::register(png)
}
