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

//! A pretend sync tool that keeps running with its window closed, reached through its tray icon.
//!
//! Run it with `cargo run -p pushrod-sdl3 --example sync_tool`.
//!
//! * The tray icon is Pushrod's own artwork, drawn here at 1x (16 pixels) and 2x (32 pixels), so
//!   it is sharp at every scale factor.
//! * Closing the window hides it; the application keeps running in the tray.
//! * The tray menu: **Open Sync Tool** shows the window again, **Pause syncing** changes the icon
//!   to the paused artwork (and the item to **Resume syncing**), **Settings…** opens the window
//!   too, and **Quit** ends the application.
//! * On a desktop without a tray, closing the window quits, as there would be no way back.

use pushrod::action::Action;
use pushrod::desktop::{Tray, TrayIcon};
use pushrod::engine::{CloseDecision, Engine, Ui};
use pushrod::form::MenuItem;
use pushrod::geometry::size;
use pushrod::image_data;
use pushrod_sdl3::{WindowSettings, run};
use pushrod_widgets::text::Text;

/// The window's size.
const WINDOW: (u32, u32) = (360, 120);

/// The tray icon's size at 1x, in pixels.
const ICON: u32 = 16;

/// The sync tool's state.
#[derive(Debug, Default)]
struct SyncTool {
    /// Whether syncing is paused.
    paused: bool,
    /// Whether the tray's Quit was chosen, so closing really closes.
    quitting: bool,
}

/// Which artwork the tray shows.
#[derive(Debug, Clone, Copy)]
enum Status {
    /// Syncing: a square inside a frame, as in the mockup.
    Syncing,
    /// Paused: two bars inside the frame.
    Paused,
}

/// Draws the tray artwork, an RGBA image `ICON * scale` pixels square: a white frame on black,
/// with a white square (syncing) or two white bars (paused) inside.  Drawn at each scale rather
/// than enlarged, so the 2x image is as sharp as the 1x.
///
/// # Arguments
///
/// * `status` - Which artwork.
/// * `scale` - 1 or 2.
///
/// # Returns
///
/// The pixels, row by row.
fn draw_icon(status: Status, scale: u32) -> Vec<u8> {
    let side = ICON * scale;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);

    for y in 0..side {
        for x in 0..side {
            // In 1x units, so both scales draw the same picture.
            let (ux, uy) = (x / scale, y / scale);
            let frame = ux <= 1 || uy <= 1 || ux >= ICON - 2 || uy >= ICON - 2;
            let inside = match status {
                Status::Syncing => (5..=10).contains(&ux) && (5..=10).contains(&uy),
                Status::Paused => {
                    ((5..=6).contains(&ux) || (9..=10).contains(&ux)) && (4..=11).contains(&uy)
                }
            };
            let value = if frame || inside { 255 } else { 0 };

            pixels.extend_from_slice(&[value, value, value, 255]);
        }
    }

    pixels
}

/// Encodes the artwork at one scale as a PNG and stores it as an image resource.
///
/// # Arguments
///
/// * `status` - Which artwork.
/// * `scale` - 1 or 2.
///
/// # Returns
///
/// The image's key in [`image_data`].
fn icon_image(status: Status, scale: u32) -> Result<String, png::EncodingError> {
    let side = ICON * scale;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, side, side);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut writer = encoder.write_header()?;

    writer.write_image_data(&draw_icon(status, scale))?;
    writer.finish()?;

    Ok(image_data::register(bytes))
}

/// Builds the tray icon for a status, at 1x and 2x.
///
/// # Arguments
///
/// * `status` - Which artwork.
///
/// # Returns
///
/// The icon.
fn tray_icon(status: Status) -> Result<TrayIcon, png::EncodingError> {
    Ok(TrayIcon::new(&icon_image(status, 1)?).with_high_density(&icon_image(status, 2)?))
}

/// The tray menu, as the mockup shows it.
///
/// # Arguments
///
/// * `paused` - Whether syncing is paused, which names the second item.
///
/// # Returns
///
/// The items.
fn tray_menu(paused: bool) -> Vec<MenuItem> {
    let pause_label = if paused {
        "Resume syncing"
    } else {
        "Pause syncing"
    };

    vec![
        MenuItem::command("Open Sync Tool", "open"),
        MenuItem::command(pause_label, "pause"),
        MenuItem::Separator,
        MenuItem::command("Settings…", "settings"),
        MenuItem::command("Quit", "quit"),
    ]
}

/// Shows the window again.
///
/// # Arguments
///
/// * `ui` - The callback handle.
fn show_window(ui: &mut Ui<SyncTool>) {
    ui.set_window_visible(true);
}

pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    let syncing = tray_icon(Status::Syncing)?;
    let paused = tray_icon(Status::Paused)?;
    let tray = Tray::new(syncing.clone(), "Sync Tool: syncing");

    tray.set_menu(tray_menu(false));

    let mut engine: Engine<SyncTool> = Engine::new(size(WINDOW.0, WINDOW.1), 30);

    engine.add_widget(
        Text::new("Syncing.  Close this window: Sync Tool keeps running in the tray.")
            .at(12, 12)
            .size(WINDOW.0 - 24, 40),
    );

    let open = engine.add_action(Action::new("Open Sync Tool").named("open"));
    let pause = engine.add_action(Action::new("Pause syncing").named("pause"));
    let settings = engine.add_action(Action::new("Settings…").named("settings"));
    let quit = engine.add_action(Action::new("Quit").named("quit"));
    let status = tray.clone();

    engine.on_action(open, |_, ui| show_window(ui));
    engine.on_action(settings, |_, ui| show_window(ui));
    engine.on_action(pause, move |tool, _ui| {
        tool.paused = !tool.paused;

        let (icon, tooltip) = if tool.paused {
            (paused.clone(), "Sync Tool: paused")
        } else {
            (syncing.clone(), "Sync Tool: syncing")
        };

        status.set_icon(icon);
        status.set_tooltip(tooltip);
        status.set_menu(tray_menu(tool.paused));
    });
    engine.on_action(quit, |tool, ui| {
        tool.quitting = true;
        ui.quit();
    });

    let shown = tray.clone();

    // Closing hides the window while the tray icon is showing; without one, it quits.
    engine.on_close_request(move |tool, ui| {
        if tool.quitting || !shown.is_supported() {
            CloseDecision::Close
        } else {
            ui.set_window_visible(false);
            CloseDecision::Stay
        }
    });

    let checked = tray.clone();

    engine.on_start(move |_, _ui| {
        if !checked.is_supported() {
            log::warn!("This desktop has no system tray: closing the window quits Sync Tool");
        }
    });
    engine.set_tray(tray);

    run(
        engine,
        WindowSettings::new("Sync Tool", size(WINDOW.0, WINDOW.1)),
        SyncTool::default(),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_2x_artwork_is_the_1x_drawn_at_twice_the_size() {
        let small = draw_icon(Status::Syncing, 1);
        let large = draw_icon(Status::Syncing, 2);

        assert_eq!(small.len(), (16 * 16 * 4) as usize);
        assert_eq!(large.len(), (32 * 32 * 4) as usize);

        // The pixel at (6, 6) in 1x units is inside the square at both scales.
        assert_eq!(small[(6 * 16 + 6) * 4], 255);
        assert_eq!(large[(12 * 32 + 12) * 4], 255);
        // (3, 3) is between the frame and the square.
        assert_eq!(small[(3 * 16 + 3) * 4], 0);
        assert_eq!(large[(6 * 32 + 6) * 4], 0);
    }

    #[test]
    fn the_paused_artwork_differs() {
        assert_ne!(draw_icon(Status::Syncing, 1), draw_icon(Status::Paused, 1));
    }

    #[test]
    fn the_menu_names_the_pause_item_by_state() {
        assert_eq!(
            tray_menu(false)[1],
            MenuItem::command("Pause syncing", "pause")
        );
        assert_eq!(
            tray_menu(true)[1],
            MenuItem::command("Resume syncing", "pause")
        );
    }

    #[test]
    fn the_icons_are_registered_images() {
        let icon = tray_icon(Status::Syncing).expect("encodes");

        assert!(image_data::get(icon.image_for_scale(1.0)).is_some());
        assert!(image_data::get(icon.image_for_scale(2.0)).is_some());
        assert_ne!(icon.image_for_scale(1.0), icon.image_for_scale(2.0));
    }
}
