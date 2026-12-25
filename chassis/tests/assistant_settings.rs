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

//! Tests for the settings dialog (**Tools ▸ Assistant ▸ Settings…**): that it opens on the
//! Assistant page with the safe defaults, that OK keeps a change and Cancel drops it, that
//! lowering a protection is marked and asks, and that Restore Defaults returns to the defaults,
//! driven headless.

use std::time::Instant;

use chassis::app::{self, ChassisState, MENUS, WINDOW_H, WINDOW_W};
use chassis::assistant::settings::{
    AssistantSettings, ConfirmDestructive, EXPOSED, KeepLog, Protection, ReviewChanges, ToolGroup,
    ToolGroups, Validation,
};
use chassis::assistant::settings_dialog::{
    ASSISTANT_PAGE, MARK, MARKED_NOTE, NOTE, PAGES, SettingsDialogIds,
};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::WidgetId;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::choice_button::ChoiceButton;
use pushrod_widgets::menu::{Menu, MenuBar};
use pushrod_widgets::spin_box::SpinBox;
use pushrod_widgets::text::Text;

/// The window and its state.
struct Fixture {
    engine: Engine<ChassisState>,
    state: ChassisState,
}

impl Fixture {
    /// Builds the window and opens the dialog through the menus.
    fn new() -> Self {
        Self::with(AssistantSettings::default())
    }

    /// Builds the window with some settings, and opens the dialog.
    fn with(settings: AssistantSettings) -> Self {
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);

        state.settings.assistant = settings;

        let mut fixture = Self { engine, state };

        fixture.settle();
        fixture.open();
        fixture
    }

    /// Draws and runs a few frames.
    fn settle(&mut self) {
        let mut backend = HeadlessBackend::new(size(WINDOW_W, WINDOW_H));

        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut backend);
            self.engine.advance(Instant::now(), &mut self.state);
        }
    }

    /// Clicks a place in a widget, from its upper left-hand corner.
    fn click_at(&mut self, id: WidgetId, x: i32, y: i32) {
        let origin = self.engine.widgets().absolute_origin(id);
        let position = point(origin.x + x, origin.y + y);
        let (button, clicks) = (MouseButton::Left, 1);

        for event in [
            InputEvent::MouseMove { position },
            InputEvent::MouseDown {
                position,
                button,
                clicks,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks,
            },
        ] {
            self.engine.dispatch(event, &mut self.state);
        }

        self.settle();
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        self.click_at(id, extent.w as i32 / 2, extent.h as i32 / 2);
    }

    /// Opens the dialog: Tools, Assistant, Settings….
    fn open(&mut self) {
        let tools = MENUS.len() - 2;
        let bar = self.state.ids.menu_bar;
        let cache = self.engine.widgets();
        let bar = cache.get_as::<MenuBar>(bar).unwrap();
        let (title, menu) = (bar.titles()[tools], bar.menus()[tools]);
        let assistant = cache.get_as::<Menu>(menu).unwrap().items()[0];
        let settings = self.state.assistant.settings_item.expect("the item exists");

        self.click(title);
        self.click(assistant);
        self.click(settings);
        assert_eq!(self.top(), Some(self.ids().root));
    }

    /// The dialog's widgets.
    fn ids(&self) -> SettingsDialogIds {
        self.state.ids.assistant_settings
    }

    /// The open modal dialog.
    fn top(&mut self) -> Option<WidgetId> {
        self.engine.widgets().top_modal()
    }

    /// The person's settings.
    fn settings(&self) -> &AssistantSettings {
        &self.state.settings.assistant
    }

    /// The text of a line.
    fn text(&mut self, id: WidgetId) -> String {
        self.engine.widgets().get_as::<Text>(id).unwrap().get_text()
    }

    /// Whether a check box is checked.
    fn checked(&mut self, id: WidgetId) -> bool {
        self.engine
            .widgets()
            .get_as::<CheckBox>(id)
            .unwrap()
            .is_checked()
    }

    /// The option a choice shows.
    fn chosen(&mut self, id: WidgetId) -> String {
        self.engine
            .widgets()
            .get_as::<ChoiceButton>(id)
            .unwrap()
            .selected_text()
            .unwrap()
    }

    /// Chooses an option from a choice's list.
    fn choose(&mut self, id: WidgetId, option: usize) {
        ChoiceButton::show_list(self.engine.widgets(), id).unwrap();
        self.settle();

        let item = self
            .engine
            .widgets()
            .get_as::<ChoiceButton>(id)
            .unwrap()
            .items()[option];

        self.click(item);
    }

    /// Answers the question asked, which must have a title.
    fn answer(&mut self, title: &str, go_on: bool) {
        let ask = self.state.ids.assistant_ask;

        assert_eq!(self.top(), Some(ask.root), "`{title}` is asked");
        assert_eq!(self.text(ask.title), title);
        assert!(!self.text(ask.message).is_empty());
        self.click(if go_on { ask.go_on } else { ask.cancel });
    }

    /// Types into the prompt and presses a key.
    fn type_and(&mut self, text: &str, key: Key) {
        let prompt = self.ids().prompt;

        assert_eq!(self.top(), Some(prompt.root), "the prompt is open");
        self.click(prompt.field);
        self.press(Key::End, Modifiers::empty());
        self.press(Key::Home, Modifiers::SHIFT);
        self.engine
            .dispatch(InputEvent::Text(text.to_string()), &mut self.state);
        self.settle();
        self.press(key, Modifiers::empty());
    }

    /// Presses a key.
    fn press(&mut self, key: Key, modifiers: Modifiers) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut self.state,
        );
        self.settle();
    }

    /// Closes the dialog with OK.
    fn ok(&mut self) {
        let ok = self.ids().ok;

        self.click(ok);
    }

    /// The protections marked as lowered.
    fn marked(&mut self) -> Vec<Protection> {
        let marks = self.ids().marks;

        Protection::ALL
            .into_iter()
            .zip(marks)
            .filter(|&(_, mark)| self.text(mark) == MARK)
            .map(|(protection, _)| protection)
            .collect()
    }
}

/// Settings with every protection lowered, not listening.
fn lowered() -> AssistantSettings {
    AssistantSettings {
        address: "0.0.0.0".parse().unwrap(),
        require_token: false,
        token: Some("abc123".into()),
        review_changes: ReviewChanges::Off,
        confirm_destructive: ConfirmDestructive::Never,
        group_turns: false,
        tool_groups: ToolGroups::of(&[ToolGroup::Read]),
        validation: Validation::Lenient,
        folders: vec![std::env::temp_dir()],
        commands: vec!["cargo test".into()],
        show_indicator: false,
        keep_log: KeepLog::Off,
        max_calls: 7,
        max_picture: 99,
        ..AssistantSettings::default()
    }
}

#[test]
fn it_opens_on_the_assistant_page_with_the_defaults() {
    let mut f = Fixture::new();
    let ids = f.ids();

    assert_eq!(f.text(ids.heading), PAGES[ASSISTANT_PAGE]);
    assert!(!f.checked(ids.allow));
    assert_eq!(f.chosen(ids.review), "On");
    assert_eq!(f.chosen(ids.confirm), "Always");
    assert!(f.checked(ids.group));
    assert_eq!(f.chosen(ids.validation), "Strict");
    assert_eq!(f.chosen(ids.folders), "Project folder");
    assert_eq!(f.chosen(ids.commands), "The project's build");
    assert_eq!(f.chosen(ids.address), "This computer only");
    assert!(f.checked(ids.token));
    assert!(f.checked(ids.indicator));
    assert_eq!(f.chosen(ids.log), "This session");
    assert!(ids.tools.into_iter().all(|tool| f.checked(tool)));

    for (id, value) in [(ids.max_calls, 200.0), (ids.max_picture, 1024.0)] {
        let spin = f.engine.widgets().get_as::<SpinBox>(id).unwrap();

        assert_eq!(spin.get_value(), value);
    }

    assert!(f.marked().is_empty());
    assert_eq!(f.text(ids.note), NOTE);
}

#[test]
fn ok_keeps_the_changes_and_cancel_drops_them() {
    let mut f = Fixture::new();
    let ids = f.ids();

    f.choose(ids.validation, Validation::Lenient as usize);
    f.click_at(ids.group, 8, 12);
    f.click_at(ids.tools[ToolGroup::EditCode as usize], 8, 12);
    assert!(f.settings().group_turns, "nothing is kept before OK");
    f.click(ids.cancel);
    assert_eq!(f.settings(), &AssistantSettings::default());

    f.open();
    assert_eq!(f.chosen(ids.validation), "Strict");
    f.choose(ids.validation, Validation::Lenient as usize);
    f.choose(ids.log, KeepLog::Workspace as usize);
    f.click_at(ids.group, 8, 12);
    f.click_at(ids.tools[ToolGroup::EditCode as usize], 8, 12);
    f.ok();

    let settings = f.settings();

    assert_eq!(settings.validation, Validation::Lenient);
    assert_eq!(settings.keep_log, KeepLog::Workspace);
    assert!(!settings.group_turns);
    assert!(!settings.tool_groups.has(ToolGroup::EditCode));
    assert!(settings.tool_groups.has(ToolGroup::EditForms));
}

#[test]
fn the_limits_are_kept_as_typed() {
    let mut f = Fixture::new();
    let ids = f.ids();

    // A limit counts as typed, also when another control or OK is clicked straight away.
    for (id, text) in [(ids.max_calls, "50"), (ids.max_picture, "512")] {
        f.click_at(id, 10, 12);
        f.press(Key::End, Modifiers::empty());
        f.press(Key::Home, Modifiers::SHIFT);
        f.engine
            .dispatch(InputEvent::Text(text.to_string()), &mut f.state);
        f.settle();
        f.click_at(ids.group, 8, 12);
    }

    f.ok();
    assert_eq!(
        (f.settings().max_calls, f.settings().max_picture),
        (50, 512)
    );
}

#[test]
fn lowering_a_protection_asks_and_marks_it() {
    let mut f = Fixture::new();
    let ids = f.ids();

    // Cancel puts the choice back.
    f.choose(ids.review, ReviewChanges::Off as usize);
    f.answer("Turn off review?", false);
    assert_eq!(f.chosen(ids.review), "On");
    assert!(f.marked().is_empty());

    f.choose(ids.review, ReviewChanges::Off as usize);
    f.answer("Turn off review?", true);
    assert_eq!(f.chosen(ids.review), "Off");
    f.choose(ids.confirm, ConfirmDestructive::Never as usize);
    f.answer("Never confirm deletions?", true);
    f.click_at(ids.token, 8, 12);
    f.answer("Stop requiring the token?", true);
    f.click_at(ids.indicator, 8, 12);
    f.answer("Hide the connected indicator?", true);
    assert_eq!(
        f.marked(),
        [
            Protection::Review,
            Protection::Confirm,
            Protection::Token,
            Protection::Indicator
        ]
    );
    assert_eq!(f.text(ids.note), MARKED_NOTE);

    // Raising one asks nothing.
    f.click_at(ids.token, 8, 12);
    assert_eq!(f.top(), Some(ids.root));
    assert!(!f.marked().contains(&Protection::Token));
    f.ok();
    assert_eq!(f.settings().review_changes, ReviewChanges::Off);
    assert!(f.settings().require_token && !f.settings().show_indicator);
}

#[test]
fn escape_and_return_keep_the_protection() {
    for key in [Key::Escape, Key::Return] {
        let mut f = Fixture::new();
        let ids = f.ids();

        f.choose(ids.review, ReviewChanges::Off as usize);
        f.press(key, Modifiers::empty());
        assert_eq!(f.top(), Some(ids.root), "{key:?} answers the question only");
        assert_eq!(f.chosen(ids.review), "On");
    }
}

#[test]
fn folders_commands_and_an_address_are_typed() {
    let mut f = Fixture::new();
    let ids = f.ids();
    let folder = std::env::temp_dir().join("shared");

    // The last option opens the prompt; what can't be used is refused there.
    f.choose(ids.folders, 1);
    f.type_and("shared", Key::Return);
    assert_eq!(f.top(), Some(ids.prompt.root), "not a whole path");
    assert!(f.text(ids.prompt.message).contains("not a whole path"));
    f.type_and(&folder.display().to_string(), Key::Return);
    f.answer("Let the tools reach more folders?", true);
    assert_eq!(f.chosen(ids.folders), "Project folder + 1 more");

    f.choose(ids.commands, 1);
    f.type_and("cargo test; cargo doc", Key::Return);
    f.answer("Let the build tool run more commands?", true);
    assert_eq!(f.chosen(ids.commands), "The project's build + 2 more");

    // Another port on this computer lowers nothing; another address does.
    f.choose(ids.address, 1);
    f.type_and("127.0.0.1:47821", Key::Return);
    assert_eq!(f.top(), Some(ids.root));
    assert_eq!(f.chosen(ids.address), "127.0.0.1:47821");
    f.choose(ids.address, 2);
    f.type_and("0.0.0.0:47821", Key::Return);
    f.answer("Listen beyond this computer?", false);
    assert_eq!(f.chosen(ids.address), "127.0.0.1:47821");

    // Escape leaves the setting as it was, and the first option returns to the default.
    f.choose(ids.address, 2);
    f.type_and("10.0.0.1", Key::Escape);
    assert_eq!(f.chosen(ids.address), "127.0.0.1:47821");
    f.choose(ids.commands, 0);
    assert_eq!(f.chosen(ids.commands), "The project's build");
    assert_eq!(f.marked(), [Protection::Folders]);
    f.ok();
    assert_eq!(f.settings().folders, [folder]);
    assert!(f.settings().commands.is_empty());
    assert_eq!(f.settings().port, 47821);
    assert!(f.settings().address.is_loopback());
}

#[test]
fn restore_defaults_returns_everything_to_the_safe_values() {
    let mut f = Fixture::with(lowered());
    let ids = f.ids();

    assert_eq!(f.marked(), Protection::ALL);
    f.click(ids.restore);
    // Nothing is lowered, so nothing is asked.
    assert_eq!(f.top(), Some(ids.root));
    assert!(f.marked().is_empty());
    f.ok();
    assert_eq!(
        f.settings(),
        &AssistantSettings {
            // Not a choice: a client's setup goes on working.
            token: Some("abc123".into()),
            ..AssistantSettings::default()
        }
    );
}

#[test]
fn allowing_connections_listens_and_follows_the_settings() {
    let mut f = Fixture::new();
    let ids = f.ids();

    f.click_at(ids.allow, 8, 12);
    assert!(!f.state.assistant.is_listening());
    f.ok();
    assert!(f.state.assistant.is_listening());

    let address = f.state.assistant.server().unwrap().address();

    // A change that doesn't concern the server leaves it alone.
    f.open();
    assert!(f.checked(ids.allow));
    f.click_at(ids.group, 8, 12);
    f.ok();
    assert_eq!(f.state.assistant.server().unwrap().address(), address);

    f.open();
    f.click_at(ids.allow, 8, 12);
    f.ok();
    assert!(!f.state.assistant.is_listening());
    assert!(!f.settings().allow_connections);
}

#[test]
fn listening_on_the_network_without_a_token_asks_each_time() {
    let mut f = Fixture::with(lowered());
    let ids = f.ids();

    for round in 0..2 {
        if round > 0 {
            f.open();
        }

        f.click_at(ids.allow, 8, 12);
        f.ok();
        f.answer(EXPOSED.title, false);
        assert!(!f.state.assistant.is_listening());
        assert!(!f.settings().allow_connections);
    }
}

#[test]
fn the_other_pages_say_where_their_settings_are() {
    let mut f = Fixture::new();
    let ids = f.ids();

    for (page, name) in PAGES.iter().enumerate().take(ASSISTANT_PAGE) {
        f.click_at(ids.pages, 20, 10 + 20 * page as i32);
        assert_eq!(f.text(ids.heading), *name);
        assert!(!f.text(ids.elsewhere).is_empty());
        assert!(f.engine.widgets().get(ids.page).unwrap().is_hidden());
    }

    f.click_at(ids.pages, 20, 10 + 20 * ASSISTANT_PAGE as i32);
    assert!(!f.engine.widgets().get(ids.page).unwrap().is_hidden());
}
