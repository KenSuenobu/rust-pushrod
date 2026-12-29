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

//! The Tray Icon page: shows an icon in the system's tray, changes its picture, and tells what was
//! chosen from its menu.  Only the SDL3 backend has a tray; with SDL2 the page says so.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::{ShowcaseState, ShowcaseUi};
use pushrod::action::Action;
use pushrod::desktop::tray::Tray;
use pushrod::engine::{Engine, Sender};
use pushrod::event::{EngineEvent, Event, EventTarget};
use pushrod::form::{MenuItem, MenuKind, MenuResource};
use pushrod::geometry::size;
use pushrod::image_data;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::image_widget::ImageWidget;
use pushrod_widgets::text::Text;

/// The labels of the buttons that show the icon and take it away.
const SHOW: &str = "Show icon";
const REMOVE: &str = "Remove icon";

/// How the line that tells what happened starts.
const REPORT: &str = "Tray: ";

/// The pictures, by the label of the button that picks each: Pushrod's square, in four states.
const PICTURES: [(&str, &[u8]); 4] = [
    ("Idle", include_bytes!("../../../assets/tray/idle.png")),
    (
        "Syncing",
        include_bytes!("../../../assets/tray/syncing.png"),
    ),
    ("Paused", include_bytes!("../../../assets/tray/paused.png")),
    ("Error", include_bytes!("../../../assets/tray/error.png")),
];

/// What the tray's engine tells the page.
struct Report(String);

/// Tray icon: a picture, a tooltip, and a menu outside the window.
pub struct TrayIconPage {
    /// The icon, the same one each time the page is opened.
    tray: Tray,
}

impl Default for TrayIconPage {
    /// Describes the icon: the idle picture and a menu of three actions.
    ///
    /// # Returns
    ///
    /// The page.
    fn default() -> Self {
        let menu = MenuResource::new(
            MenuKind::Context,
            vec![
                MenuItem::command("Say hello", "hello"),
                MenuItem::command("Pause syncing", "pause"),
                MenuItem::Separator,
                MenuItem::command("Remove this icon", "remove"),
            ],
        );

        Self {
            tray: Tray::new(image_data::register(PICTURES[0].1), "Pushrod Showcase").menu(menu),
        }
    }
}

/// Builds the tray's engine, whose actions the icon's menu runs.
///
/// # Arguments
///
/// * `page` - Posts to the Showcase's window.
///
/// # Returns
///
/// The engine.
fn tray_engine(page: Sender) -> Engine<ShowcaseState> {
    let mut engine: Engine<ShowcaseState> = Engine::new(size(1, 1), 30);
    let hello = engine.add_action(Action::new("Say hello").named("hello"));
    let pause = engine.add_action(Action::new("Pause syncing").named("pause").checkable(false));
    let remove = engine.add_action(Action::new("Remove this icon").named("remove"));
    let report = move |text: &str| {
        page.post(
            EventTarget::ApplicationOnly,
            Report(format!("{REPORT}{text}")),
        )
    };

    engine.on_action(remove, |_, ui| ui.shutdown());
    engine.on_event(move |_, ui, event| match event {
        Event::Engine(EngineEvent::WindowOpened) => report("the icon shows"),
        Event::Engine(EngineEvent::WindowClosed) => report("the icon is gone"),
        Event::Engine(EngineEvent::ActionInvoked { action }) if *action == hello => {
            report("\"Say hello\" was chosen");
        }
        Event::Engine(EngineEvent::ActionInvoked { action }) if *action == pause => {
            let on = ui.action(pause).is_some_and(|action| action.checked);

            report(if on {
                "\"Pause syncing\" is checked"
            } else {
                "\"Pause syncing\" is not checked"
            });
        }
        _ => {}
    });
    engine
}

/// Changes the line that tells what happened.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `line` - The new line; it starts with [`REPORT`].
fn show_report(ui: &mut ShowcaseUi<'_>, root: WidgetId, line: String) {
    for child in ui.widgets().children_of(root).to_vec() {
        if let Some(text) = ui.get_mut::<Text>(child)
            && text.get_text().starts_with(REPORT)
        {
            text.set_text(line);
            return;
        }
    }
}

impl Page for TrayIconPage {
    fn name(&self) -> &'static str {
        "Tray Icon"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "An icon with a menu in the menu bar or notification area, on the SDL3 backend."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 230));

        for (n, text) in [SHOW, REMOVE].into_iter().enumerate() {
            ui.widgets().add_child(
                root,
                Box::new(Button::new(text).at(10 + n as i32 * 120, 10).size(110, 26)),
            );
        }

        label(ui, root, 10, 52, 440, "The icon's picture:");

        for (n, (name, picture)) in PICTURES.into_iter().enumerate() {
            let x = 10 + n as i32 * 100;

            ui.widgets().add_child(
                root,
                Box::new(
                    ImageWidget::new(image_data::register(picture))
                        .at(x + 23, 74)
                        .size(44, 44),
                ),
            );
            ui.widgets()
                .add_child(root, Box::new(Button::new(name).at(x, 124).size(90, 26)));
        }

        label(ui, root, 10, 168, 440, &format!("{REPORT}no icon yet"));
        label(
            ui,
            root,
            10,
            196,
            440,
            "Show the icon, then click it and choose from its menu.",
        );

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        match event {
            Event::Clicked { id, .. } if ui.widgets().children_of(root).contains(id) => {
                let Some(text) = ui.get::<Button>(*id).map(Button::get_text) else {
                    return;
                };

                if text == SHOW {
                    let window = ui.window();
                    let Some(window) = ui.app().window(window) else {
                        return;
                    };

                    ui.app().open_tray(tray_engine(window.sender()), &self.tray);
                } else if text == REMOVE {
                    self.tray.close();
                } else if let Some((_, picture)) = PICTURES.iter().find(|(name, _)| *name == text) {
                    self.tray.set_icon(image_data::register(*picture));
                }
            }
            Event::Custom(custom) => {
                if let Some(Report(line)) = custom.payload::<Report>() {
                    show_report(ui, root, line.clone());
                }
            }
            // The icon can't be shown: this backend has no tray, or the icon shows already.
            Event::Engine(EngineEvent::Error { error }) => {
                show_report(ui, root, format!("{REPORT}{error}"));
            }
            _ => {}
        }
    }

    fn leave(&self, _ui: &mut ShowcaseUi<'_>, _root: WidgetId) {
        self.tray.close();
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("tray_icon.rs")
    }
}
