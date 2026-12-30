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

//! The Tray Icon page: an icon in the system tray with Pushrod's own artwork at 1x and 2x, a
//! status change, and a menu whose items run the Showcase's code.  `SDL3` only; under `SDL2` the
//! page says the tray is unsupported.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::desktop::{Tray, TrayIcon};
use pushrod::event::{EngineEvent, Event};
use pushrod::form::MenuItem;
use pushrod::geometry::size;
use pushrod::image_data;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;
use std::cell::{Cell, RefCell};

/// The index of the line that says whether the icon is showing, among the page's children.
const STATUS: usize = 1;

/// The index of the Show / Remove button.
const SHOW: usize = 2;

/// The index of the Pause / Resume button.
const PAUSE: usize = 3;

/// The index of the line that shows the last menu choice.
const CHOSEN: usize = 5;

/// The prefix of the tray menu's action names, so the page answers only its own.
const ACTION_PREFIX: &str = "tray.";

/// The tray icon's size at 1x, in pixels.
const ICON: u32 = 16;

/// Tray Icon: Pushrod's artwork in the system tray, with a menu built from menu items.
#[derive(Default)]
pub struct TrayPage {
    /// The tray while the page shows it.
    tray: RefCell<Option<Tray>>,
    /// Whether the pretend syncing is paused.
    paused: Cell<bool>,
}

impl Page for TrayPage {
    fn name(&self) -> &'static str {
        "Tray Icon"
    }

    fn group(&self) -> Group {
        Group::Core
    }

    fn description(&self) -> &'static str {
        "An icon in the system tray with Pushrod's own artwork at 1x and 2x, a status change, and a menu whose items run actions. SDL3 only."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 200));

        label(ui, root, 10, 10, 500, "A tray icon for a pretend sync tool");
        ui.widgets().add_child(
            root,
            Box::new(
                Text::new("The tray icon is not showing.")
                    .at(10, 34)
                    .size(500, 18),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(Button::new("Show tray icon").at(10, 60).size(150, 24)),
        );
        ui.widgets().add_child(
            root,
            Box::new(Button::new("Pause syncing").at(170, 60).size(150, 24)),
        );
        label(ui, root, 10, 100, 500, "Last chosen from the tray menu:");
        ui.widgets().add_child(
            root,
            Box::new(Text::new("nothing yet").at(10, 124).size(500, 18)),
        );
        label(
            ui,
            root,
            10,
            156,
            500,
            "SDL3: the system's tray menu, from the same items. SDL2: no tray.",
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let child = |index: usize| children.get(index).copied();

        match event {
            Event::Clicked { id, .. } if Some(*id) == child(SHOW) => {
                if self.tray.borrow().is_some() {
                    self.remove(ui, &children);
                } else {
                    self.show(ui, &children);
                }
            }
            Event::Clicked { id, .. } if Some(*id) == child(PAUSE) => {
                self.toggle_pause(ui, &children);
            }
            Event::Engine(EngineEvent::TrayUpdated { shown }) => {
                set_text(
                    ui,
                    child(STATUS),
                    if *shown {
                        "The tray icon is showing: open its menu from the system tray."
                    } else {
                        "This backend or desktop has no system tray, so the icon is not shown."
                    },
                );
            }
            Event::Triggered { action, .. } if action.starts_with(ACTION_PREFIX) => {
                set_text(ui, child(CHOSEN), action);

                match action.as_str() {
                    "tray.open" => ui.set_window_visible(true),
                    "tray.pause" => self.toggle_pause(ui, &children),
                    "tray.remove" => self.remove(ui, &children),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn leave(&self, ui: &mut ShowcaseUi<'_>, _root: WidgetId) {
        if self.tray.borrow_mut().take().is_some() {
            ui.remove_tray();
        }

        self.paused.set(false);
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("tray.rs")
    }
}

impl TrayPage {
    /// Shows the tray icon.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `children` - The page's children.
    fn show(&self, ui: &mut ShowcaseUi<'_>, children: &[WidgetId]) {
        let tray = Tray::new(tray_icon(self.paused.get()), "Pushrod Showcase");

        tray.set_menu(tray_menu(self.paused.get()));
        ui.set_tray(tray.clone());
        *self.tray.borrow_mut() = Some(tray);
        set_text(ui, children.get(SHOW).copied(), "Remove tray icon");
    }

    /// Removes the tray icon.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `children` - The page's children.
    fn remove(&self, ui: &mut ShowcaseUi<'_>, children: &[WidgetId]) {
        self.tray.borrow_mut().take();
        ui.remove_tray();
        set_text(ui, children.get(SHOW).copied(), "Show tray icon");
        set_text(
            ui,
            children.get(STATUS).copied(),
            "The tray icon is not showing.",
        );
    }

    /// Pauses or resumes the pretend syncing: the tray shows the other artwork and menu.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `children` - The page's children.
    fn toggle_pause(&self, ui: &mut ShowcaseUi<'_>, children: &[WidgetId]) {
        let paused = !self.paused.get();

        self.paused.set(paused);
        set_text(
            ui,
            children.get(PAUSE).copied(),
            if paused {
                "Resume syncing"
            } else {
                "Pause syncing"
            },
        );

        if let Some(tray) = self.tray.borrow().as_ref() {
            tray.set_icon(tray_icon(paused));
            tray.set_menu(tray_menu(paused));
        }
    }
}

/// Sets the text of a `Text` or a `Button`.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `id` - The widget, if it exists.
/// * `text` - The new text.
fn set_text(ui: &mut ShowcaseUi<'_>, id: Option<WidgetId>, text: &str) {
    let Some(id) = id else {
        return;
    };

    if let Some(widget) = ui.get_mut::<Text>(id) {
        widget.set_text(text.to_string());
    } else if let Some(widget) = ui.get_mut::<Button>(id) {
        widget.set_text(text.to_string());
    }
}

/// The tray menu.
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
        MenuItem::command(
            if paused {
                "Resume syncing"
            } else {
                "Pause syncing"
            },
            "tray.pause",
        ),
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

/// Draws the artwork at one scale, encodes it as a PNG, and stores it as an image resource: a
/// white frame on black with a white square inside (syncing) or two white bars (paused).  Drawn
/// at each scale rather than enlarged, so the 2x image is as sharp as the 1x.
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

    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, side, side);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    // Encoding a valid RGBA buffer into memory can't fail; an empty image would only show no
    // artwork.
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(&pixels);
    }

    image_data::register(bytes)
}
