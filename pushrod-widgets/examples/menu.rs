// Pushrod Widgets
// Menu bar example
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

//! A window with File and Edit menus, driven headlessly: it opens File with the mouse and
//! chooses Save, opens Edit with its mnemonic and toggles "Word wrap" with the keyboard, and
//! prints what the application was told.  Run it with
//! `cargo run -p pushrod-widgets --example menu`.

use pushrod::action::{Action, StandardShortcut};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};

/// What the menus told the application.
#[derive(Default)]
struct Log(Vec<String>);

/// Draws frames and delivers the events they queue, until the menus have settled.
fn frame(engine: &mut Engine<Log>, backend: &mut HeadlessBackend, log: &mut Log) {
    for _ in 0..3 {
        engine.widgets().draw_loop(backend);
        engine.run_idle(log);
    }
}

/// Returns the middle of a widget, in window coordinates.
fn middle(engine: &mut Engine<Log>, id: WidgetId) -> Point {
    let origin = engine.widgets().absolute_origin(id);
    let size = engine
        .widgets()
        .get(id)
        .map(|w| w.get_size())
        .unwrap_or_default();

    point(origin.x + size.w as i32 / 2, origin.y + size.h as i32 / 2)
}

fn main() {
    let mut engine: Engine<Log> = Engine::new(size(480, 320), 30);
    let mut backend = HeadlessBackend::new(size(480, 320));
    let mut log = Log::default();

    // Save is an action: the menu item, its Ctrl+S (Cmd+S on macOS) shortcut, and any toolbar
    // button bound to it all run the same callback.
    let save = engine.add_action(Action::new("_Save").standard_shortcut(StandardShortcut::Save));
    let save_item = engine
        .action(save)
        .map(MenuItem::from_action)
        .unwrap_or_else(|| MenuItem::new("_Save"));

    let bar = engine.add_widget(
        MenuBar::new()
            .size(480, 24)
            .menu(
                Menu::new("_File")
                    .item(MenuItem::new("_New").shortcut_text("Ctrl+N"))
                    .item(MenuItem::new("_Open...").shortcut_text("Ctrl+O"))
                    .separator()
                    .item(save_item)
                    .item(MenuItem::new("_Revert").enabled(false))
                    .item(
                        MenuItem::new("Recen_t").submenu(
                            Menu::new("Recent")
                                .item(MenuItem::new("notes.txt"))
                                .item(MenuItem::new("report.txt")),
                        ),
                    )
                    .separator()
                    .item(MenuItem::new("_Quit").shortcut_text("Ctrl+Q")),
            )
            .menu(
                Menu::new("_Edit")
                    .item(MenuItem::new("Cu_t").shortcut_text("Ctrl+X"))
                    .item(MenuItem::new("_Copy").shortcut_text("Ctrl+C"))
                    .item(MenuItem::new("_Paste").shortcut_text("Ctrl+V"))
                    .separator()
                    .item(MenuItem::new("_Word wrap").checkable(false)),
            ),
    );

    // Every title and item is a part with its own ID.
    let (titles, menus) = engine
        .widgets()
        .get_as::<MenuBar>(bar)
        .map(|bar| (bar.titles(), bar.menus()))
        .unwrap_or_default();
    let file_items = engine
        .widgets()
        .get_as::<Menu>(menus[0])
        .map(Menu::items)
        .unwrap_or_default();

    engine.bind_widget(save, file_items[3]);
    engine.on_action(save, |log, _| {
        log.0.push("on_action: save the document".into())
    });
    engine.on_click(file_items[7], |log, _| log.0.push("on_click: quit".into()));
    engine.on_event(|log: &mut Log, _, event| match event {
        Event::Triggered { action, .. } => {
            log.0.push(format!("Triggered {{ action: {action:?} }}"))
        }
        Event::Toggled { checked, .. } => log.0.push(format!("Toggled {{ checked: {checked} }}")),
        Event::Engine(EngineEvent::MenuOpened { id, .. }) => log.0.push(format!("MenuOpened {id}")),
        Event::Engine(EngineEvent::MenuClosed { id }) => log.0.push(format!("MenuClosed {id}")),
        _ => {}
    });
    frame(&mut engine, &mut backend, &mut log);

    // Click the File title, then click Save.
    for target in [titles[0], file_items[3]] {
        let position = middle(&mut engine, target);

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            engine.dispatch(event, &mut log);
            frame(&mut engine, &mut backend, &mut log);
        }
    }

    // Alt+E opens Edit with its first item highlighted; W is the mnemonic of "Word wrap".
    for (key, modifiers) in [
        (Key::Char('e'), Modifiers::ALT),
        (Key::Char('w'), Modifiers::empty()),
    ] {
        engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut log,
        );
        frame(&mut engine, &mut backend, &mut log);
    }

    for line in &log.0 {
        println!("{line}");
    }
}
