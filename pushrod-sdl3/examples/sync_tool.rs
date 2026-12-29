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

//! A pretend "sync tool" that keeps running with its window closed, reached through its tray icon.
//!
//! Run it with `cargo run -p pushrod-sdl3 --example sync_tool`, close the window, and click the
//! icon in the menu bar (macOS) or the notification area (Windows, Linux):
//!
//! * *Open Sync Tool* opens the window again.
//! * *Pause syncing* stops the work, changes the icon, and becomes *Resume syncing*.
//! * *Settings...* opens a second window.
//! * *Quit* ends the program.
//!
//! Where there is no tray, the program ends with its last window instead.

use pushrod::action::Action;
use pushrod::desktop::tray::Tray;
use pushrod::form::{MenuItem, MenuKind, MenuResource};
use pushrod::image_data;
use pushrod::prelude::*;
use pushrod::window::{WindowId, WindowOptions};
use pushrod_sdl3::Application;
use pushrod_widgets::prelude::*;
use std::time::Duration;

/// How often the pretend work syncs a file, and the window shows the count.
const STEP: Duration = Duration::from_millis(500);

/// The application state, shared by the tray and the windows.
struct SyncTool {
    /// The tray icon, kept here so that any callback can change it.
    tray: Tray,
    /// The pictures of the icon while syncing and while paused.
    icons: [String; 2],
    paused: bool,
    /// How many files were synced.
    files: u32,
    /// Whether the tooltip tells the count.
    count_in_tooltip: bool,
    main: Option<WindowId>,
    settings: Option<WindowId>,
}

impl SyncTool {
    /// Describes what the program is doing.
    fn status(&self) -> String {
        let doing = if self.paused { "Paused" } else { "Syncing" };

        format!("{doing}: {} files synced", self.files)
    }

    /// Syncs one pretend file, unless paused.
    fn work(&mut self) {
        if !self.paused {
            self.files += 1;
            self.update_tray();
        }
    }

    /// Shows the state in the tray.
    fn update_tray(&self) {
        self.tray.set_icon(&self.icons[usize::from(self.paused)]);
        self.tray.set_tooltip(if self.count_in_tooltip {
            self.status()
        } else {
            "Sync Tool".to_string()
        });
    }
}

/// Builds the tray's engine: the actions its menu runs, and the work done in the background.
fn background() -> Engine<SyncTool> {
    // Nothing is drawn, so the size doesn't matter.
    let mut engine: Engine<SyncTool> = Engine::new(size(1, 1), 30);
    let open = engine.add_action(Action::new("Open Sync Tool").named("open"));
    let pause = engine.add_action(Action::new("Pause syncing").named("pause"));
    let settings = engine.add_action(Action::new("Settings...").named("settings"));
    let quit = engine.add_action(Action::new("Quit").named("quit"));

    engine.on_action(open, |tool, ui| {
        // The window may still be open.
        if tool.main.is_none_or(|id| ui.app().window(id).is_none()) {
            let (engine, options) = main_window();

            tool.main = Some(ui.app().open_window(engine, options));
        }
    });
    engine.on_action(pause, move |tool, ui| {
        tool.paused = !tool.paused;
        tool.update_tray();
        ui.set_action_label(
            pause,
            if tool.paused {
                "Resume syncing"
            } else {
                "Pause syncing"
            },
        );
    });
    engine.on_action(settings, |tool, ui| {
        if tool.settings.is_none_or(|id| ui.app().window(id).is_none()) {
            let (engine, options) = settings_window(tool);

            tool.settings = Some(ui.app().open_window(engine, options));
        }
    });
    engine.on_action(quit, |_, ui| ui.quit());

    // Timers of this engine run whether a window is open or not.
    engine.on_timer(STEP, true, |tool, _ui| tool.work());
    engine
}

/// Builds the main window, which shows the status.
fn main_window() -> (Engine<SyncTool>, WindowOptions) {
    let area = size(320, 90);
    let mut engine: Engine<SyncTool> = Engine::new(area, 30);
    let status = engine.add_widget(Text::new("Starting").at(20, 20).size(280, 20));

    engine.add_widget(
        Text::new(if Tray::is_supported() {
            "Close this window: the tool keeps running."
        } else {
            "There is no tray here: closing this window quits."
        })
        .at(20, 50)
        .size(290, 20),
    );
    engine.on_timer(STEP, true, move |tool, ui| {
        // Without a tray there is no background engine, so the window does the work.
        if !Tray::is_supported() {
            tool.work();
        }

        if let Some(text) = ui.get_mut::<Text>(status) {
            text.set_text(tool.status());
        }
    });
    (engine, WindowOptions::new("Sync Tool", area))
}

/// Builds the settings window.
fn settings_window(tool: &SyncTool) -> (Engine<SyncTool>, WindowOptions) {
    let area = size(320, 60);
    let mut engine: Engine<SyncTool> = Engine::new(area, 30);
    let count = engine.add_widget(
        CheckBox::new("Show the number of files in the tooltip")
            .checked(tool.count_in_tooltip)
            .at(20, 20)
            .size(290, 20),
    );

    engine.on_toggle(count, |tool, _ui, on| {
        tool.count_in_tooltip = on;
        tool.update_tray();
    });
    (engine, WindowOptions::new("Sync Tool Settings", area))
}

fn main() -> Result<(), Error> {
    let icons = [
        image_data::register(&include_bytes!("../../assets/tray/syncing.png")[..]),
        image_data::register(&include_bytes!("../../assets/tray/paused.png")[..]),
    ];
    let tray = Tray::new(&icons[0], "Sync Tool").menu(MenuResource::new(
        MenuKind::Context,
        vec![
            MenuItem::command("Open Sync Tool", "open"),
            MenuItem::command("Pause syncing", "pause"),
            MenuItem::Separator,
            MenuItem::command("Settings...", "settings"),
            MenuItem::command("Quit", "quit"),
        ],
    ));
    let mut app = Application::new(SyncTool {
        tray: tray.clone(),
        icons,
        paused: false,
        files: 0,
        count_in_tooltip: true,
        main: None,
        settings: None,
    })?;

    if Tray::is_supported() {
        app.open_tray(background(), &tray)?;
        app.set_quit_on_last_window_closed(false);
    }

    let (engine, options) = main_window();
    let main = app.open_window(engine, options)?;

    app.state_mut().main = Some(main);
    app.run();
    Ok(())
}
