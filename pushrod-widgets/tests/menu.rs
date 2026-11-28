// Pushrod Widgets
// Menu bar and menu tests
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

//! Tests for the `MenuBar`, `Menu`, and `MenuItem`: opening, tracking, choosing, closing,
//! submenus, the keyboard, parts, and the events.

use pushrod::action::{Action, StandardShortcut};
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::error::Error;
use pushrod::event::{EngineEvent, Event};
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::menu::{ITEM_HEIGHT, Menu, MenuBar, MenuItem, MenuItemKind, SEPARATOR_HEIGHT};
use pushrod_widgets::panel::Panel;

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// A window with a menu bar across the top and, added after it, a panel that fills the rest of
/// the window with a button on it.
///
/// ```text
///   File                         View
///     item 0  _New       Ctrl+N    item 0  _Word wrap   (check)
///     item 1  _Open...             item 1  separator
///     item 2  separator            item 2  _Small       (radio, selected)
///     item 3  _Save                item 3  _Medium      (radio)
///     item 4  _Revert  (disabled)  item 4  _Large       (radio)
///     item 5  Recen_t  > One, Two
///     item 6  separator
///     item 7  _Quit
/// ```
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    bar: WidgetId,
    file: WidgetId,
    view: WidgetId,
    button: WidgetId,
}

impl Fixture {
    /// Builds the window and draws the first frame.
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 60);
        let bar = engine.add_widget(
            MenuBar::new()
                .size(400, 24)
                .menu(
                    Menu::new("_File")
                        .item(MenuItem::new("_New").shortcut_text("Ctrl+N"))
                        .item(MenuItem::new("_Open..."))
                        .separator()
                        .item(MenuItem::new("_Save").action_name("save"))
                        .item(MenuItem::new("_Revert").enabled(false))
                        .item(
                            MenuItem::new("Recen_t").submenu(
                                Menu::new("Recent")
                                    .item(MenuItem::new("_One"))
                                    .item(MenuItem::new("_Two")),
                            ),
                        )
                        .separator()
                        .item(MenuItem::new("_Quit")),
                )
                .menu(
                    Menu::new("_View")
                        .item(MenuItem::new("_Word wrap").checkable(false))
                        .separator()
                        .item(MenuItem::new("_Small").radio(true))
                        .item(MenuItem::new("_Medium").radio(false))
                        .item(MenuItem::new("_Large").radio(false)),
                ),
        );
        let panel = engine.add_widget(Panel::new().at(0, 24).size(400, 276));
        let button = engine.add_child_widget(panel, Button::new("Below").at(20, 200).size(80, 24));
        let menus = engine.widgets().get_as::<MenuBar>(bar).unwrap().menus();

        engine.on_event(|log: &mut Log, _, event| match event {
            Event::Clicked { id, .. } => log.push(format!("clicked {id}")),
            Event::Toggled { id, checked } => log.push(format!("toggled {id} {checked}")),
            Event::Triggered { id, action } => log.push(format!("triggered {id} {action}")),
            Event::Engine(EngineEvent::MenuOpened { id, .. }) => log.push(format!("opened {id}")),
            Event::Engine(EngineEvent::MenuClosed { id }) => log.push(format!("closed {id}")),
            _ => {}
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::new(),
            bar,
            file: menus[0],
            view: menus[1],
            button,
        };

        fixture.frame();
        fixture.log.clear();
        fixture
    }

    /// Draws frames and delivers the events they queue, until the menus have settled.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.log);
        }
    }

    /// Sends an input event, then draws.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// The middle of a widget, in window coordinates.
    fn middle(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let size = self.engine.widgets().get(id).unwrap().get_size();

        point(origin.x + size.w as i32 / 2, origin.y + size.h as i32 / 2)
    }

    /// Moves the pointer to the middle of a widget.
    fn hover(&mut self, id: WidgetId) {
        let position = self.middle(id);

        self.send(InputEvent::MouseMove { position });
    }

    /// Presses the left button at the middle of a widget.
    fn press(&mut self, id: WidgetId) {
        let position = self.middle(id);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Releases the left button at the middle of a widget.
    fn release(&mut self, id: WidgetId) {
        let position = self.middle(id);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks the middle of a widget.
    fn click(&mut self, id: WidgetId) {
        self.press(id);
        self.release(id);
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Presses a key with modifiers.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// The title of menu `index`.
    fn title(&mut self, index: usize) -> WidgetId {
        self.engine
            .widgets()
            .get_as::<MenuBar>(self.bar)
            .unwrap()
            .titles()[index]
    }

    /// Item `index` of a menu.
    fn item(&mut self, menu: WidgetId, index: usize) -> WidgetId {
        self.engine.widgets().get_as::<Menu>(menu).unwrap().items()[index]
    }

    /// The submenu of the File menu's "Recent" item.
    fn recent(&mut self) -> WidgetId {
        let item = self.item(self.file, 5);

        self.engine
            .widgets()
            .get_as::<MenuItem>(item)
            .unwrap()
            .submenu_id()
            .unwrap()
    }

    /// Whether a menu is open (and so shown).
    fn is_open(&mut self, menu: WidgetId) -> bool {
        let open = self.engine.widgets().is_popup_open(menu);

        assert_eq!(
            self.engine.widgets().get(menu).unwrap().is_hidden(),
            !open,
            "a menu is shown exactly while it is open"
        );
        open
    }

    /// The highlighted item of a menu.
    fn active(&mut self, menu: WidgetId) -> Option<WidgetId> {
        self.engine
            .widgets()
            .get_as::<Menu>(menu)
            .unwrap()
            .active_item()
    }

    /// Whether an item is drawn highlighted.
    fn highlighted(&mut self, item: WidgetId) -> bool {
        self.engine
            .widgets()
            .get_as::<MenuItem>(item)
            .unwrap()
            .is_highlighted()
    }

    /// Whether an item is checked.
    fn checked(&mut self, item: WidgetId) -> bool {
        self.engine
            .widgets()
            .get_as::<MenuItem>(item)
            .unwrap()
            .is_checked()
    }

    /// Returns and clears the log.
    fn take_log(&mut self) -> Log {
        std::mem::take(&mut self.log)
    }
}

/// Paints an item into a recording painter.
fn painted(item: &MenuItem) -> Vec<PaintCall> {
    let mut p = RecordingPainter::default();

    item.paint(&mut p);
    p.calls
}

/// The text calls of a painting: each string and its color.
fn texts(calls: &[PaintCall]) -> Vec<(String, Color)> {
    calls
        .iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, color) => Some((text.clone(), *color)),
            _ => None,
        })
        .collect()
}

#[test]
fn it_starts_with_every_menu_closed_and_hidden() {
    let mut f = Fixture::new();
    let recent = f.recent();

    assert!(!f.is_open(f.file));
    assert!(!f.is_open(f.view));
    assert!(!f.is_open(recent));
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<MenuBar>(f.bar)
            .unwrap()
            .open_menu(),
        None
    );
    assert!(f.log.is_empty());
}

#[test]
fn the_parts_are_named_and_retrievable() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let new = f.item(f.file, 0);
    let recent = f.recent();
    let cache = f.engine.widgets();

    assert_eq!(cache.part(f.bar, "title:0"), Some(title));
    assert_eq!(cache.part(f.bar, "menu:0"), Some(f.file));
    assert_eq!(cache.part(f.bar, "menu:1"), Some(f.view));
    assert_eq!(cache.part(f.file, "item:0"), Some(new));
    assert_eq!(cache.part(f.file, "submenu:0"), Some(recent));
    assert_eq!(cache.get_as::<Menu>(f.file).unwrap().items().len(), 8);
    assert_eq!(cache.get_as::<Menu>(recent).unwrap().items().len(), 2);
    assert_eq!(
        cache.get_as::<MenuItem>(title).unwrap().kind(),
        MenuItemKind::Title
    );
}

#[test]
fn pressing_a_title_opens_its_menu_under_it_above_the_other_widgets() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let save = f.item(f.file, 3);

    f.press(title);

    assert!(f.is_open(f.file));
    assert!(f.highlighted(title));
    assert_eq!(
        f.engine
            .widgets()
            .get_as::<MenuBar>(f.bar)
            .unwrap()
            .open_menu(),
        Some(0)
    );
    assert_eq!(f.take_log(), vec![format!("opened {}", f.file)]);

    // The menu hangs under the bar, over the panel that was added after it.
    let menu_origin = f.engine.widgets().absolute_origin(f.file);
    let at = f.middle(save);

    assert_eq!(menu_origin.y, 23);
    assert_eq!(f.engine.widgets().widget_at(at.x, at.y), save);

    // Releasing on the title leaves the menu open.
    f.release(title);
    assert!(f.is_open(f.file));
}

#[test]
fn pressing_the_open_title_again_closes_the_menu() {
    let mut f = Fixture::new();
    let title = f.title(0);

    f.click(title);
    f.take_log();
    f.click(title);

    assert!(!f.is_open(f.file));
    assert!(!f.highlighted(title));
    assert_eq!(f.take_log(), vec![format!("closed {}", f.file)]);
}

#[test]
fn hovering_another_title_switches_menus_only_while_one_is_open() {
    let mut f = Fixture::new();
    let (file_title, view_title) = (f.title(0), f.title(1));

    f.hover(view_title);
    assert!(!f.is_open(f.view));

    f.click(file_title);
    f.hover(view_title);

    assert!(!f.is_open(f.file));
    assert!(f.is_open(f.view));
    assert!(f.highlighted(view_title));
    assert!(!f.highlighted(file_title));
}

#[test]
fn the_pointer_highlights_the_item_under_it() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let (new, open) = (f.item(f.file, 0), f.item(f.file, 1));

    f.click(title);
    f.hover(new);
    assert_eq!(f.active(f.file), Some(new));
    assert!(f.highlighted(new));

    f.hover(open);
    assert_eq!(f.active(f.file), Some(open));
    assert!(!f.highlighted(new));
    assert!(f.highlighted(open));

    // Off the menu, nothing is highlighted, and the menu stays open.
    f.hover(f.button);
    assert_eq!(f.active(f.file), None);
    assert!(f.is_open(f.file));
}

#[test]
fn clicking_an_item_emits_clicked_and_triggered_and_closes_the_menu() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let save = f.item(f.file, 3);

    f.engine.on_click(save, |log, _| log.push("saved".into()));
    f.click(title);
    f.take_log();
    f.click(save);

    assert!(!f.is_open(f.file));
    assert_eq!(
        f.take_log(),
        vec![
            format!("closed {}", f.file),
            "saved".to_string(),
            format!("clicked {save}"),
            format!("triggered {save} save"),
        ]
    );
}

#[test]
fn press_drag_release_chooses_the_item_under_the_release() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let quit = f.item(f.file, 7);

    f.press(title);
    f.hover(quit);
    assert!(f.highlighted(quit));

    f.release(quit);

    assert!(!f.is_open(f.file));
    assert!(f.log.contains(&format!("triggered {quit} Quit")));
}

#[test]
fn a_press_outside_closes_the_menu_and_still_reaches_the_widget() {
    let mut f = Fixture::new();
    let title = f.title(0);

    f.click(title);
    f.take_log();
    f.click(f.button);

    assert!(!f.is_open(f.file));
    assert!(!f.highlighted(title));
    assert_eq!(
        f.take_log(),
        vec![
            format!("closed {}", f.file),
            format!("clicked {}", f.button)
        ]
    );
}

#[test]
fn pressing_the_empty_part_of_the_bar_closes_the_menu() {
    let mut f = Fixture::new();
    let title = f.title(0);

    f.click(title);
    f.send(InputEvent::MouseDown {
        position: point(390, 12),
        button: MouseButton::Left,
        clicks: 1,
    });

    assert!(!f.is_open(f.file));
}

#[test]
fn escape_closes_the_menu() {
    let mut f = Fixture::new();
    let title = f.title(0);

    f.click(title);
    f.key(Key::Escape);

    assert!(!f.is_open(f.file));
    assert!(!f.highlighted(title));
}

#[test]
fn disabled_items_and_separators_cannot_be_highlighted_or_chosen() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let (separator, revert) = (f.item(f.file, 2), f.item(f.file, 4));

    f.click(title);
    f.take_log();

    f.hover(separator);
    assert_eq!(f.active(f.file), None);

    f.click(separator);
    f.click(revert);

    assert!(f.is_open(f.file));
    assert_eq!(f.active(f.file), None);
    assert!(f.take_log().is_empty());
}

#[test]
fn a_title_mnemonic_opens_the_menu_with_its_first_item_highlighted() {
    let mut f = Fixture::new();
    let new = f.item(f.file, 0);

    f.key_with(Key::Char('f'), Modifiers::ALT);

    assert!(f.is_open(f.file));
    assert_eq!(f.active(f.file), Some(new));
}

#[test]
fn the_arrow_keys_move_the_highlight_past_separators_and_disabled_items() {
    let mut f = Fixture::new();
    let items: Vec<WidgetId> = (0..8).map(|i| f.item(f.file, i)).collect();

    f.key_with(Key::Char('f'), Modifiers::ALT);
    f.key(Key::Down);
    assert_eq!(f.active(f.file), Some(items[1]));

    // Over the separator.
    f.key(Key::Down);
    assert_eq!(f.active(f.file), Some(items[3]));

    // Over the disabled "Revert".
    f.key(Key::Down);
    assert_eq!(f.active(f.file), Some(items[5]));

    f.key(Key::Down);
    assert_eq!(f.active(f.file), Some(items[7]));

    // Around the end, and back.
    f.key(Key::Down);
    assert_eq!(f.active(f.file), Some(items[0]));
    f.key(Key::Up);
    assert_eq!(f.active(f.file), Some(items[7]));

    f.key(Key::Home);
    assert_eq!(f.active(f.file), Some(items[0]));
    f.key(Key::End);
    assert_eq!(f.active(f.file), Some(items[7]));
}

#[test]
fn return_chooses_the_highlighted_item() {
    let mut f = Fixture::new();
    let new = f.item(f.file, 0);

    f.key_with(Key::Char('f'), Modifiers::ALT);
    f.take_log();
    f.key(Key::Return);

    assert!(!f.is_open(f.file));
    assert_eq!(
        f.take_log(),
        vec![
            format!("closed {}", f.file),
            format!("clicked {new}"),
            format!("triggered {new} New"),
        ]
    );
}

#[test]
fn an_item_mnemonic_chooses_the_item_while_its_menu_is_open() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let quit = f.item(f.file, 7);

    f.click(title);
    f.key(Key::Char('q'));

    assert!(!f.is_open(f.file));
    assert!(f.log.contains(&format!("triggered {quit} Quit")));
}

#[test]
fn keys_do_not_reach_the_rest_of_the_window_while_a_menu_is_open() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let option = f
        .engine
        .add_widget(CheckBox::new("Option").at(200, 100).size(120, 20));

    f.frame();
    assert!(f.engine.widgets().set_focus(option));
    f.click(title);
    f.take_log();

    // Space would toggle the focused check box; Tab would move the focus.
    f.key(Key::Char(' '));
    f.key(Key::Tab);
    f.key(Key::Char('x'));

    assert_eq!(f.engine.widgets().focused(), Some(option));
    assert!(f.is_open(f.file));
    assert!(f.take_log().is_empty());

    // Closed, the keys work as usual again.
    f.key(Key::Escape);
    f.take_log();
    f.key(Key::Char(' '));
    assert_eq!(f.take_log(), vec![format!("toggled {option} true")]);
}

#[test]
fn left_and_right_switch_menus() {
    let mut f = Fixture::new();
    let word_wrap = f.item(f.view, 0);
    let new = f.item(f.file, 0);

    f.key_with(Key::Char('f'), Modifiers::ALT);
    f.key(Key::Right);

    assert!(!f.is_open(f.file));
    assert!(f.is_open(f.view));
    assert_eq!(f.active(f.view), Some(word_wrap));

    // Around the end, back to File; and Left wraps the other way.
    f.key(Key::Right);
    assert!(f.is_open(f.file));
    assert_eq!(f.active(f.file), Some(new));

    f.key(Key::Left);
    assert!(f.is_open(f.view));
}

#[test]
fn hovering_a_submenu_item_opens_the_submenu_beside_it() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let (new, recent_item) = (f.item(f.file, 0), f.item(f.file, 5));
    let recent = f.recent();
    let two = f.item(recent, 1);

    f.click(title);
    f.hover(recent_item);

    assert!(f.is_open(recent));
    assert!(f.is_open(f.file));

    let menu = f.engine.widgets().absolute_origin(f.file);
    let menu_width = f.engine.widgets().get(f.file).unwrap().get_size().w as i32;
    let submenu = f.engine.widgets().absolute_origin(recent);

    assert_eq!(submenu.x, menu.x + menu_width - 1);

    // Moving into the submenu keeps its item highlighted in the parent menu.
    f.hover(two);
    assert!(f.highlighted(recent_item));
    assert!(f.highlighted(two));

    // Moving to another item of the parent menu closes the submenu.
    f.hover(new);
    assert!(!f.is_open(recent));
    assert!(f.is_open(f.file));
}

#[test]
fn choosing_a_submenu_item_closes_every_menu() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let recent_item = f.item(f.file, 5);
    let recent = f.recent();
    let two = f.item(recent, 1);

    f.click(title);
    f.hover(recent_item);
    f.take_log();
    f.click(two);

    assert!(!f.is_open(recent));
    assert!(!f.is_open(f.file));
    assert_eq!(
        f.take_log(),
        vec![
            format!("closed {recent}"),
            format!("closed {}", f.file),
            format!("clicked {two}"),
            format!("triggered {two} Two"),
        ]
    );
}

#[test]
fn clicking_a_submenu_item_keeps_the_menus_open() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let recent_item = f.item(f.file, 5);
    let recent = f.recent();

    f.click(title);
    f.click(recent_item);

    assert!(f.is_open(f.file));
    assert!(f.is_open(recent));
}

#[test]
fn press_drag_release_reaches_into_a_submenu() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let recent_item = f.item(f.file, 5);
    let recent = f.recent();
    let one = f.item(recent, 0);

    f.press(title);
    f.hover(recent_item);
    f.release(one);

    assert!(!f.is_open(f.file));
    assert!(f.log.contains(&format!("triggered {one} One")));
}

#[test]
fn the_keyboard_opens_and_closes_a_submenu() {
    let mut f = Fixture::new();
    let recent_item = f.item(f.file, 5);
    let recent = f.recent();
    let (one, two) = (f.item(recent, 0), f.item(recent, 1));

    f.key_with(Key::Char('f'), Modifiers::ALT);
    f.key(Key::Char('t'));

    assert!(f.is_open(recent));
    assert_eq!(f.active(f.file), Some(recent_item));
    assert_eq!(f.active(recent), Some(one));

    // Left closes only the submenu.
    f.key(Key::Left);
    assert!(!f.is_open(recent));
    assert!(f.is_open(f.file));

    // Right opens it again; Escape closes only the submenu too.
    f.key(Key::Right);
    assert!(f.is_open(recent));
    f.key(Key::Escape);
    assert!(!f.is_open(recent));
    assert!(f.is_open(f.file));

    f.key(Key::Return);
    f.key(Key::Down);
    assert_eq!(f.active(recent), Some(two));

    f.key(Key::Return);
    assert!(!f.is_open(f.file));
    assert!(f.log.contains(&format!("triggered {two} Two")));
}

#[test]
fn right_in_a_submenu_without_a_submenu_of_its_own_opens_the_next_menu() {
    let mut f = Fixture::new();
    let recent = f.recent();

    f.key_with(Key::Char('f'), Modifiers::ALT);
    f.key(Key::Char('t'));
    assert!(f.is_open(recent));

    f.key(Key::Right);

    assert!(!f.is_open(recent));
    assert!(!f.is_open(f.file));
    assert!(f.is_open(f.view));
}

#[test]
fn a_check_item_flips_and_emits_toggled() {
    let mut f = Fixture::new();
    let title = f.title(1);
    let word_wrap = f.item(f.view, 0);

    f.engine.on_toggle(word_wrap, |log, _, checked| {
        log.push(format!("wrap {checked}"))
    });
    f.click(title);
    f.take_log();
    f.click(word_wrap);

    assert!(f.checked(word_wrap));
    assert_eq!(
        f.take_log(),
        vec![
            format!("closed {}", f.view),
            "wrap true".to_string(),
            format!("toggled {word_wrap} true"),
            format!("triggered {word_wrap} Word wrap"),
        ]
    );

    f.click(title);
    f.click(word_wrap);
    assert!(!f.checked(word_wrap));
}

#[test]
fn a_radio_item_clears_the_other_radio_items_of_its_run() {
    let mut f = Fixture::new();
    let title = f.title(1);
    let word_wrap = f.item(f.view, 0);
    let (small, medium, large) = (f.item(f.view, 2), f.item(f.view, 3), f.item(f.view, 4));

    f.click(title);
    f.click(word_wrap);
    f.click(title);
    f.take_log();
    f.click(large);

    assert!(!f.checked(small));
    assert!(!f.checked(medium));
    assert!(f.checked(large));
    // The check item is beyond the separator, so it is not part of the group.
    assert!(f.checked(word_wrap));
    assert!(f.log.contains(&format!("toggled {large} true")));

    // Choosing the selected radio item again leaves it selected.
    f.click(title);
    f.click(large);
    assert!(f.checked(large));
}

#[test]
fn items_can_be_added_inserted_and_removed() {
    let mut f = Fixture::new();
    let before = f.engine.widgets().get(f.view).unwrap().get_size();
    let cache = f.engine.widgets();

    let zoom = Menu::add_item(cache, f.view, MenuItem::new("_Zoom")).unwrap();
    let line = Menu::add_separator(cache, f.view).unwrap();
    let first = Menu::insert_item(cache, f.view, 0, MenuItem::new("_Full screen")).unwrap();
    let items = cache.get_as::<Menu>(f.view).unwrap().items();

    assert_eq!(items.len(), 8);
    assert_eq!(items[0], first);
    assert_eq!(items[6], zoom);
    assert_eq!(items[7], line);
    assert_eq!(cache.part(f.view, "item:0"), Some(first));
    assert_eq!(
        cache.get_as::<MenuItem>(line).unwrap().kind(),
        MenuItemKind::Separator
    );

    let grown = cache.get(f.view).unwrap().get_size();

    assert_eq!(grown.h, before.h + 2 * ITEM_HEIGHT + SEPARATOR_HEIGHT);

    assert_eq!(Menu::remove_item(cache, f.view, 0).unwrap(), first);
    assert!(cache.get(first).is_none());
    assert_eq!(cache.get_as::<Menu>(f.view).unwrap().items().len(), 7);
    assert_eq!(
        cache.get(f.view).unwrap().get_size().h,
        grown.h - ITEM_HEIGHT
    );

    // The new item works like the others.
    let title = f.title(1);

    f.click(title);
    f.click(zoom);
    assert!(f.log.contains(&format!("triggered {zoom} Zoom")));
}

#[test]
fn an_item_added_with_a_submenu_brings_the_submenu_and_removing_it_takes_it_away() {
    let mut f = Fixture::new();
    let cache = f.engine.widgets();
    let item = Menu::add_item(
        cache,
        f.view,
        MenuItem::new("_Theme").submenu(Menu::new("Theme").item(MenuItem::new("_Plain"))),
    )
    .unwrap();
    let submenu = cache
        .get_as::<MenuItem>(item)
        .unwrap()
        .submenu_id()
        .unwrap();

    assert_eq!(cache.part(f.view, "submenu:0"), Some(submenu));
    assert_eq!(cache.get_as::<Menu>(submenu).unwrap().items().len(), 1);

    Menu::remove_item(cache, f.view, 5).unwrap();

    assert!(cache.get(item).is_none());
    assert!(cache.get(submenu).is_none());
    assert_eq!(cache.part(f.view, "submenu:0"), None);
}

#[test]
fn part_changes_on_something_that_is_not_a_menu_are_errors() {
    let mut f = Fixture::new();
    let cache = f.engine.widgets();

    assert!(matches!(
        Menu::add_item(cache, 9999, MenuItem::new("x")),
        Err(Error::UnknownWidget { id: 9999 })
    ));
    assert!(matches!(
        Menu::add_item(cache, f.button, MenuItem::new("x")),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        Menu::remove_item(cache, f.view, 99),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        MenuBar::add_menu(cache, f.file, Menu::new("x")),
        Err(Error::Composite { .. })
    ));
    assert!(matches!(
        MenuBar::remove_menu(cache, f.bar, 9),
        Err(Error::Composite { .. })
    ));
}

#[test]
fn menus_can_be_added_to_and_removed_from_the_bar() {
    let mut f = Fixture::new();
    let cache = f.engine.widgets();
    let (title, help) = MenuBar::add_menu(
        cache,
        f.bar,
        Menu::new("_Help").item(MenuItem::new("_About")),
    )
    .unwrap();

    assert_eq!(cache.get_as::<MenuBar>(f.bar).unwrap().menus().len(), 3);
    assert_eq!(cache.get_as::<MenuItem>(title).unwrap().get_text(), "_Help");

    f.frame();
    f.click(title);
    assert!(f.is_open(help));

    let cache = f.engine.widgets();

    assert_eq!(
        MenuBar::remove_menu(cache, f.bar, 2).unwrap(),
        (title, help)
    );
    assert!(cache.get(help).is_none());
    assert!(cache.open_popups().is_empty());
    assert_eq!(
        cache.get_as::<MenuBar>(f.bar).unwrap().menus(),
        vec![f.file, f.view]
    );
}

#[test]
fn every_part_can_be_restyled() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let save = f.item(f.file, 3);
    let width = f.engine.widgets().get(f.file).unwrap().get_size().w;

    {
        let item = f.engine.widgets().get_as_mut::<MenuItem>(save).unwrap();

        item.set_text("_Save everything now, please");
        item.set_shortcut_text("Ctrl+Shift+S");
        item.set_font_color(Color::RGB(200, 0, 0));
        item.set_color(Color::RGB(250, 250, 200));
    }

    f.engine
        .widgets()
        .get_as_mut::<MenuItem>(title)
        .unwrap()
        .set_text("_Document");
    f.click(title);

    let item = f.engine.widgets().get_as::<MenuItem>(save).unwrap();
    let calls = painted(item);

    assert_eq!(calls[0], PaintCall::Fill(Color::RGB(250, 250, 200)));
    assert_eq!(
        texts(&calls),
        vec![
            (
                "Save everything now, please".to_string(),
                Color::RGB(200, 0, 0)
            ),
            ("Ctrl+Shift+S".to_string(), Color::RGB(200, 0, 0)),
        ]
    );

    // The menu grew to fit the longer label, and the title to fit its new text.
    assert!(f.engine.widgets().get(f.file).unwrap().get_size().w > width);
    assert_eq!(
        texts(&painted(
            f.engine.widgets().get_as::<MenuItem>(title).unwrap()
        )),
        vec![("Document".to_string(), Color::WHITE)]
    );
}

#[test]
fn a_highlighted_item_is_painted_inverted() {
    let mut item = MenuItem::new("_Save").shortcut_text("Ctrl+S");

    item.set_size(size(160, ITEM_HEIGHT));

    assert_eq!(painted(&item)[0], PaintCall::Fill(Color::WHITE));
    assert_eq!(
        texts(&painted(&item)),
        vec![
            ("Save".to_string(), Color::BLACK),
            ("Ctrl+S".to_string(), Color::BLACK)
        ]
    );

    let mut f = Fixture::new();
    let title = f.title(0);
    let new = f.item(f.file, 0);

    f.click(title);
    f.hover(new);

    let calls = painted(f.engine.widgets().get_as::<MenuItem>(new).unwrap());

    assert_eq!(calls[0], PaintCall::Fill(Color::BLACK));
    assert_eq!(
        texts(&calls),
        vec![
            ("New".to_string(), Color::WHITE),
            ("Ctrl+N".to_string(), Color::WHITE)
        ]
    );
}

#[test]
fn marks_separators_and_arrows_are_painted() {
    let lines = |item: &MenuItem| {
        painted(item)
            .iter()
            .filter(|call| matches!(call, PaintCall::Line(..)))
            .count()
    };
    let mut check = MenuItem::new("Wrap").checkable(false);
    let mut radio = MenuItem::new("Small").radio(true);
    let mut separator = MenuItem::separator();
    let mut arrow = MenuItem::new("Recent").submenu(Menu::new("Recent"));

    for item in [&mut check, &mut radio, &mut arrow] {
        item.set_size(size(160, ITEM_HEIGHT));
    }

    separator.set_size(size(160, SEPARATOR_HEIGHT));

    assert_eq!(lines(&check), 0);
    check.set_checked(true);
    assert_eq!(lines(&check), 4);

    assert!(
        painted(&radio)
            .iter()
            .any(|call| matches!(call, PaintCall::FillRect(r, Color::BLACK) if r.w == 6))
    );

    assert_eq!(lines(&separator), 1);
    assert!(texts(&painted(&separator)).is_empty());
    assert_eq!(lines(&arrow), 5);
}

#[test]
fn an_item_has_text_shortcut_and_checked_properties() {
    let mut item = MenuItem::new("_Bold").checkable(false);

    assert!(
        item.set_property("text", &PropertyValue::Text("_Italic".into()))
            .unwrap()
    );
    assert!(
        item.set_property("shortcut", &PropertyValue::Text("Ctrl+I".into()))
            .unwrap()
    );
    assert!(
        item.set_property("checked", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        !item
            .set_property("checked", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        item.set_property("nonsense", &PropertyValue::Bool(true))
            .is_err()
    );

    assert_eq!(item.get_text(), "_Italic");
    assert_eq!(item.get_shortcut_text(), "Ctrl+I");
    assert!(item.is_checked());
    assert_eq!(item.mnemonic(), Some('i'));
    assert_eq!(item.get_action_name(), "Italic");
}

#[test]
fn an_item_bound_to_an_action_runs_it_and_follows_its_state() {
    let mut f = Fixture::new();
    let save = f
        .engine
        .add_action(Action::new("_Save all").standard_shortcut(StandardShortcut::Save));
    let pinned = f.engine.add_action(Action::new("_Pinned").checkable(false));
    let save_action = f.engine.action(save).unwrap().clone();
    let pinned_action = f.engine.action(pinned).unwrap().clone();
    let cache = f.engine.widgets();
    let save_item = Menu::add_item(cache, f.view, MenuItem::from_action(&save_action)).unwrap();
    let pinned_item = Menu::add_item(cache, f.view, MenuItem::from_action(&pinned_action)).unwrap();

    assert!(f.engine.bind_widget(save, save_item));
    assert!(f.engine.bind_widget(pinned, pinned_item));
    f.engine
        .on_action(save, |log, _| log.push("save all".into()));
    f.engine
        .on_action(pinned, |log, _| log.push("pinned".into()));
    f.frame();

    {
        let item = f.engine.widgets().get_as::<MenuItem>(save_item).unwrap();

        assert_eq!(item.get_text(), "_Save all");
        assert!(item.get_shortcut_text().ends_with("+S"));
        assert_eq!(item.kind(), MenuItemKind::Normal);
    }

    assert_eq!(
        f.engine
            .widgets()
            .get_as::<MenuItem>(pinned_item)
            .unwrap()
            .kind(),
        MenuItemKind::Check
    );

    let title = f.title(1);

    f.click(title);
    f.click(save_item);
    assert!(f.log.contains(&"save all".to_string()));

    f.click(title);
    f.click(pinned_item);
    assert!(f.log.contains(&"pinned".to_string()));
    assert!(f.engine.action(pinned).unwrap().checked);
    assert!(f.checked(pinned_item));

    // The action's state reaches the item.
    f.engine.set_action_checked(pinned, false);
    f.engine.set_action_enabled(save, false);
    f.frame();
    assert!(!f.checked(pinned_item));
    assert!(
        !f.engine
            .widgets()
            .get_as::<MenuItem>(save_item)
            .unwrap()
            .is_enabled()
    );

    f.take_log();
    f.click(title);
    f.click(save_item);
    assert!(f.is_open(f.view));
    assert!(!f.log.contains(&"save all".to_string()));
}

#[test]
fn opening_and_closing_emit_engine_events_for_each_menu() {
    let mut f = Fixture::new();
    let title = f.title(0);
    let recent_item = f.item(f.file, 5);
    let recent = f.recent();

    f.click(title);
    f.hover(recent_item);
    f.key(Key::Escape);
    f.key(Key::Escape);

    assert_eq!(
        f.take_log(),
        vec![
            format!("opened {}", f.file),
            format!("opened {recent}"),
            format!("closed {recent}"),
            format!("closed {}", f.file),
        ]
    );
}

#[test]
fn a_menu_can_be_opened_from_code() {
    let mut f = Fixture::new();
    let title = f.title(1);

    MenuBar::show_menu(f.engine.widgets(), f.bar, 1).unwrap();
    f.frame();

    assert!(f.is_open(f.view));
    assert!(f.highlighted(title));
    assert_eq!(
        f.engine.widgets().absolute_origin(f.view).x,
        f.engine.widgets().absolute_origin(title).x
    );

    // Asking again leaves it open; another menu replaces it.
    MenuBar::show_menu(f.engine.widgets(), f.bar, 1).unwrap();
    assert!(f.is_open(f.view));

    MenuBar::show_menu(f.engine.widgets(), f.bar, 0).unwrap();
    f.frame();
    assert!(f.is_open(f.file));
    assert!(!f.is_open(f.view));

    assert!(matches!(
        MenuBar::show_menu(f.engine.widgets(), f.bar, 7),
        Err(Error::Composite { .. })
    ));
}
