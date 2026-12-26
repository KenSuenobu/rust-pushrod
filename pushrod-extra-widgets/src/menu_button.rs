// Menu button and split button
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

//! # Menu button and split button
//!
//! A [`MenuButton`] is a button with a down arrow that opens a menu.  A [`SplitButton`] has two
//! parts divided by a line: the label part runs a default command, and the arrow part opens a
//! menu of the others.
//!
//! ```text
//!   ┌──────────────┐     ┌────────┬────┐
//!   │ Sort by    ▼ │     │  Save  │ ▼  │
//!   └──────────────┘     └────────┴────┘
//! ```
//!
//! Both are [`Composite`]s with one part, a standard [`Menu`], drawn in the window's overlay
//! layer below the button (above it when there is no room below).  Its items are ordinary
//! [`MenuItem`](pushrod_widgets::menu::MenuItem)s: make one from an
//! [`Action`](pushrod::action::Action) with `MenuItem::from_action`, and bind it with
//! `Engine::bind_widget`, to give it the action's label, shortcut text, and enabled state and
//! to run the action when it is chosen.  Bind a [`SplitButton`] itself to an action to make
//! that the command its label part runs.
//!
//! # Mouse and keyboard
//!
//! | Input | [`MenuButton`] | [`SplitButton`] |
//! |---|---|---|
//! | Press the button | opens or closes the menu | arrow part: opens or closes the menu |
//! | Click the label part | | `Clicked` |
//! | Space, Return | opens the menu | `Clicked` |
//! | Alt+Down | opens the menu | opens the menu |
//! | The label's mnemonic | opens the menu | `Clicked` |
//!
//! While the menu is open it has the keys, as any [`Menu`] does: the arrows move the highlight,
//! Return chooses, and Escape closes it.
//!
//! # Events
//!
//! Opening the menu posts [`MenuOpened`]; register a callback with
//! [`MenuButtonCallbacks::on_menu_open`].  A split button's label part emits `Clicked`, for
//! `Engine::on_click`.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Open: press, Space, Return, or Alt+Down (MenuOpened)
//!     Open --> Closed: choose an item, Escape, press the button or outside
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::action::Action;
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::menu_button::SplitButton;
//! use pushrod_widgets::menu::{Menu, MenuItem};
//!
//! let mut engine: Engine<u32> = Engine::new(size(320, 200), 30);
//! let save = engine.add_action(Action::new("Save"));
//! let item = MenuItem::from_action(engine.actions().get(save).unwrap());
//! let button = engine.add_widget(SplitButton::new("Save", Menu::new("").item(item)).at(20, 20));
//!
//! engine.bind_widget(save, button);
//! engine.on_action(save, |saved, _ui| *saved += 1);
//!
//! assert!(engine.widgets().get_as::<SplitButton>(button).unwrap().menu().is_some());
//! ```

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::controllers::{ClickController, ControllerEvent};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::layout::direction::mirror;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::menu::Menu;

/// The name of the menu part.
const MENU_PART: &str = "menu";

/// The size of a menu button made by [`MenuButton::new`], as in the mockup.
const MENU_BUTTON_SIZE: Size = Size { w: 86, h: 26 };

/// The size of a split button made by [`SplitButton::new`], as in the mockup.
const SPLIT_BUTTON_SIZE: Size = Size { w: 73, h: 26 };

/// The width of a split button's arrow part, its dividing line included.
const ARROW_PART_WIDTH: u32 = 23;

/// Where a menu button's label starts, from the left edge.
const LABEL_X: i32 = 10;

/// The width and height of the down arrow.
const ARROW_SIZE: i32 = 9;

/// The space between a menu button's arrow and its right edge.
const ARROW_INSET: i32 = 10;

/// The events a menu button emits, for the registry.
pub(crate) const MENU_BUTTON_EVENTS: &[EventInfo] = &[EventInfo::new(
    "MenuOpened",
    "The button's menu opened.",
    EventKind::Custom,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_menu_open")];

/// The events a split button emits, for the registry.
pub(crate) const SPLIT_BUTTON_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "Clicked",
        "The label part was clicked, or Space or Return was pressed.",
        EventKind::Clicked,
        &[
            PayloadField::new("button", "MouseButton"),
            PayloadField::new("count", "u8"),
        ],
    )
    .default_event()
    .with_callback("on_click"),
    EventInfo::new(
        "MenuOpened",
        "The button's menu opened.",
        EventKind::Custom,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_menu_open"),
];

/// Payload of the custom event posted when a [`MenuButton`] or a [`SplitButton`] opens its menu.
/// Receive it with [`MenuButtonCallbacks::on_menu_open`], or with
/// `Engine::on_custom::<MenuOpened, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuOpened {
    /// The button.
    pub id: WidgetId,
}

/// Registers menu button callbacks on an [`Engine`].
pub trait MenuButtonCallbacks<S> {
    /// Registers a callback that runs each time a menu button or split button opens its menu,
    /// such as to check or enable items just before they are seen.
    ///
    /// # Arguments
    ///
    /// * `id` - The button.
    /// * `callback` - Called with the application state, a [`Ui`] handle, and the button's ID.
    fn on_menu_open<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static;
}

impl<S: 'static> MenuButtonCallbacks<S> for Engine<S> {
    /// See [`MenuButtonCallbacks::on_menu_open`].
    ///
    /// # Arguments
    ///
    /// * `id` - The button.
    /// * `callback` - The callback.
    fn on_menu_open<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId) + 'static,
    {
        self.on_custom::<MenuOpened, _>(move |state, ui, _source, opened| {
            if opened.id == id {
                callback(state, ui, id);
            }
        });
    }
}

/// What is asked of the menu, done the next time the parts are synced (when the button can
/// reach its menu through the cache).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// Open the menu.
    Open,
    /// Open the menu, or close it if it is open.
    Toggle,
    /// Close the menu if it is open.
    Close,
}

/// Where a button is, which is what opening its menu needs to know about it.
#[derive(Debug, Clone, Copy)]
struct Anchor {
    /// The button.
    id: WidgetId,
    /// The button's parent.
    parent: WidgetId,
    /// The button's bounds, relative to its parent.
    bounds: Rect,
    /// Whether the button is right to left.
    rtl: bool,
}

impl Anchor {
    /// Reads where a button is.
    ///
    /// # Arguments
    ///
    /// * `button` - The button.
    ///
    /// # Returns
    ///
    /// Its anchor.
    fn of(button: &dyn Widget) -> Self {
        let origin = button.get_origin();
        let extent = button.get_size();

        Self {
            id: button.get_id(),
            parent: button.get_parent(),
            bounds: Rect::new(origin.x, origin.y, extent.w, extent.h),
            rtl: button.is_rtl(),
        }
    }
}

/// What a menu button and a split button have in common: the label and the menu.
#[derive(Debug)]
struct DropDown {
    /// The parts: only the menu.
    parts: PartList,
    /// The menu, until the cache builds the parts.
    pending: Option<Menu>,
    /// The label, with its mnemonic marker.
    label: String,
    /// The label's font and color.
    style: TextStyle,
    /// What to do at the next sync.
    requests: Vec<Request>,
    /// Whether the menu was open at the last sync.
    open: bool,
}

impl DropDown {
    /// Creates the shared state.
    ///
    /// # Arguments
    ///
    /// * `label` - The button's label.
    /// * `menu` - The button's menu.
    /// * `justification` - How the label is aligned.
    ///
    /// # Returns
    ///
    /// The state.
    fn new(label: String, menu: Menu, justification: TextJustify) -> Self {
        Self {
            parts: PartList::new(),
            pending: Some(menu),
            label,
            style: TextStyle::new(Font::default(), Color::BLACK, justification),
            requests: Vec::new(),
            open: false,
        }
    }

    /// Adds the menu as a part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        if let Some(menu) = self.pending.take() {
            parts.add(MENU_PART, menu);
        }
    }

    /// Returns the menu's ID.
    ///
    /// # Returns
    ///
    /// The ID, or `None` before the button is added to a `WidgetCache`.
    fn menu(&self) -> Option<WidgetId> {
        self.parts.get(MENU_PART)
    }

    /// Does what was asked since the last sync, and posts [`MenuOpened`] if the menu opened.
    ///
    /// # Arguments
    ///
    /// * `button` - Where the button is.
    /// * `cache` - The cache holding the menu.
    /// * `ctx` - Posts the event.
    ///
    /// # Returns
    ///
    /// Whether the menu is open now.
    fn sync(&mut self, button: Anchor, cache: &mut WidgetCache, ctx: &mut EventCtx) -> bool {
        let Some(menu) = self.menu() else {
            return false;
        };

        for request in std::mem::take(&mut self.requests) {
            let open = cache.is_popup_open(menu);

            match request {
                Request::Toggle | Request::Close if open => {
                    cache.close_popup(menu);
                }
                Request::Open | Request::Toggle if !open && open_menu(button, cache, menu) => {
                    ctx.post(EventTarget::ApplicationOnly, MenuOpened { id: button.id });
                }
                _ => {}
            }
        }

        cache.is_popup_open(menu)
    }

    /// Records a request; the caller then asks for a sync.
    ///
    /// # Arguments
    ///
    /// * `request` - What is asked.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
    }
}

/// Opens a button's menu under the button, or above it when only there is room, lined up with
/// its left edge (its right edge, right to left) and kept inside the window.
///
/// # Arguments
///
/// * `button` - Where the button is.
/// * `cache` - The cache holding the menu.
/// * `menu` - The menu's ID.
///
/// # Returns
///
/// `true` if the menu opened.
fn open_menu(button: Anchor, cache: &mut WidgetCache, menu: WidgetId) -> bool {
    // The button owns the menu, so a press on the button does not close it behind its back.
    if cache.open_popup(menu, button.id).is_err() {
        return false;
    }

    // Sized to its items now, so it can be placed.
    let _ = cache.arrange_parts(menu);

    let (Some(extent), Some(window)) = (
        cache.get(menu).map(|w| w.get_size()),
        cache.get(ROOT_WIDGET_ID).map(|w| w.get_size()),
    ) else {
        return true;
    };
    let parent = cache.absolute_origin(button.parent);
    // A scrolling parent, such as a container's content, shifts its children by its offset.
    let scrolled = cache
        .get(button.parent)
        .map_or(point(0, 0), |w| w.child_offset());
    let here = Rect::new(
        parent.x + button.bounds.x - scrolled.x,
        parent.y + button.bounds.y - scrolled.y,
        button.bounds.w,
        button.bounds.h,
    );
    let at = place(here, extent, window, button.rtl);

    if let Some(widget) = cache.get_mut(menu) {
        widget.set_origin(point(at.x - here.x, at.y - here.y));
    }

    true
}

/// Works out where a button's menu goes: its top border over the button's bottom border, or,
/// when it does not fit below and does above, its bottom border over the button's top border.
///
/// # Arguments
///
/// * `button` - The button's bounds, in window coordinates.
/// * `menu` - The menu's size.
/// * `window` - The window's size.
/// * `rtl` - Whether the button is right to left, so the right edges line up.
///
/// # Returns
///
/// The menu's bounds, in window coordinates.
fn place(button: Rect, menu: Size, window: Size, rtl: bool) -> Rect {
    let below = button.y + button.h as i32 - 1;
    let above = button.y + 1 - menu.h as i32;
    let y = if below + menu.h as i32 > window.h as i32 && above >= 0 {
        above
    } else {
        below
    };
    let x = if rtl {
        button.x + button.w as i32 - menu.w as i32
    } else {
        button.x
    };

    Rect::new(
        x.min(window.w as i32 - menu.w as i32).max(0),
        y.min(window.h as i32 - menu.h as i32).max(0),
        menu.w,
        menu.h,
    )
}

/// Returns whether a key press is Alt+Down, which opens either button's menu.
///
/// # Arguments
///
/// * `key` - The key pressed.
/// * `modifiers` - The modifiers held.
///
/// # Returns
///
/// `true` for Alt+Down without Ctrl or Cmd.
fn is_menu_key(key: Key, modifiers: Modifiers) -> bool {
    key == Key::Down
        && modifiers.intersects(Modifiers::ALT)
        && !modifiers.intersects(Modifiers::CTRL | Modifiers::GUI)
}

/// Returns whether a key press activates a focused button, as for a standard button.
///
/// # Arguments
///
/// * `key` - The key pressed.
/// * `modifiers` - The modifiers held.
///
/// # Returns
///
/// `true` for Space or Return without Ctrl, Alt, or Cmd.
fn is_activation_key(key: Key, modifiers: Modifiers) -> bool {
    matches!(key, Key::Char(' ') | Key::Return | Key::KpEnter)
        && !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI)
}

/// Returns whether an event is one of the pointer events a button passes on to the application,
/// for its `on_press`, `on_release`, and `on_hover` callbacks.
///
/// # Arguments
///
/// * `event` - The event.
/// * `button` - The button's ID.
///
/// # Returns
///
/// `true` for the button's own press, release, enter, and exit.
fn is_own_pointer_event(event: &Event, button: WidgetId) -> bool {
    matches!(
        event,
        Event::PointerPressed { id, .. }
        | Event::PointerReleased { id, .. }
        | Event::PointerEntered { id, .. }
        | Event::PointerExited { id, .. }
            if *id == button
    )
}

/// Paints a label in a rectangle, marking its mnemonic.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `bounds` - Where the label goes.
/// * `font` - The label's font and alignment.
/// * `color` - The label's color.
/// * `label` - The label.
fn paint_label(p: &mut dyn Painter, bounds: Rect, font: &TextStyle, color: Color, label: &str) {
    if bounds.w > 0 {
        paint::text_with_mnemonic(p, bounds, font, color, label, Truncate::End);
    }
}

/// Paints the flat down arrow, centered vertically.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `x` - The arrow's left edge.
/// * `height` - The button's height.
/// * `color` - The arrow's color.
fn paint_arrow(p: &mut dyn Painter, x: i32, height: u32, color: Color) {
    let top = (height as i32 - ARROW_SIZE) / 2;

    for row in 0..ARROW_SIZE {
        let inset = row / 2;

        p.fill_rect(
            Rect::new(x + inset, top + row, (ARROW_SIZE - 2 * inset) as u32, 1),
            color,
        );
    }
}

/// Gives a new button what both types share: a white face that can take focus, and the keys and
/// presses that drive it.
///
/// # Arguments
///
/// * `button` - The button.
fn prepare(button: &mut dyn Widget) {
    button
        .core_mut()
        .set_event_mask(EventMask::KEYBOARD | EventMask::POINTER_BUTTONS);
    button.set_color(Color::WHITE);
    button.set_behavior(Behavior::FOCUSABLE);
}

/// Sets or clears [`VisualState::PRESSED`] on a button, and invalidates it when that changes.
///
/// # Arguments
///
/// * `button` - The button.
/// * `pressed` - The new state.
fn set_pressed(button: &mut dyn Widget, pressed: bool) {
    let mut visual = button.state();

    if visual.contains(VisualState::PRESSED) != pressed {
        visual.set(VisualState::PRESSED, pressed);
        button.set_state(visual);
        button.set_invalidated(true);
    }
}

/// Defines what the two button types share: their builders, accessors, and composite plumbing.
macro_rules! drop_down_button {
    ($name:ident) => {
        impl $name {
            /// Sets the upper left-hand corner, relative to the parent `Widget`.
            ///
            /// # Arguments
            ///
            /// * `x` - Horizontal position in pixels.
            /// * `y` - Vertical position in pixels.
            ///
            /// # Returns
            ///
            /// The button, for chaining.
            #[must_use]
            pub fn at(mut self, x: i32, y: i32) -> Self {
                self.set_origin(point(x, y));
                self
            }

            /// Sets the width and height.
            ///
            /// # Arguments
            ///
            /// * `width` - Width in pixels.
            /// * `height` - Height in pixels.
            ///
            /// # Returns
            ///
            /// The button, for chaining.
            #[must_use]
            pub fn size(mut self, width: u32, height: u32) -> Self {
                self.set_size(size(width, height));
                self
            }

            /// Returns the label, with its mnemonic marker.
            ///
            /// # Returns
            ///
            /// The label.
            pub fn get_text(&self) -> &str {
                &self.drop_down.label
            }

            /// Sets the label, and invalidates the button.
            ///
            /// # Arguments
            ///
            /// * `text` - The new label; a `_` before a letter marks the mnemonic.
            pub fn set_text(&mut self, text: impl Into<String>) {
                self.drop_down.label = text.into();
                self.set_invalidated(true);
            }

            /// Returns the button's menu, to add, remove, and bind its items.
            ///
            /// # Returns
            ///
            /// The ID of the [`Menu`] part, or `None` before the button is added to a
            /// `WidgetCache`.
            pub fn menu(&self) -> Option<WidgetId> {
                self.drop_down.menu()
            }

            /// Returns whether the menu is open.
            ///
            /// # Returns
            ///
            /// `true` from the frame after the menu opened until the one after it closed.
            pub fn is_open(&self) -> bool {
                self.drop_down.open
            }

            /// Records a request for the menu and asks for a sync.
            ///
            /// # Arguments
            ///
            /// * `request` - What is asked.
            fn ask(&mut self, request: Request) {
                self.drop_down.push(request);
                self.request_arrange_parts();
            }
        }
    };
}

drop_down_button!(MenuButton);
drop_down_button!(SplitButton);

/// A button with a down arrow that opens a menu.  See the [module documentation](self).
#[derive(Debug)]
pub struct MenuButton {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The label and the menu.
    drop_down: DropDown,
}

impl MenuButton {
    /// Creates a menu button, 86 by 26 pixels, at the upper left-hand corner of its parent.
    ///
    /// # Arguments
    ///
    /// * `label` - The label; a `_` before a letter marks the mnemonic.
    /// * `menu` - The menu it opens; the menu's title is not shown.
    ///
    /// # Returns
    ///
    /// The new button.
    pub fn new(label: impl Into<String>, menu: Menu) -> Self {
        let mut button = Self {
            core: WidgetCore::new(point(0, 0), MENU_BUTTON_SIZE),
            drop_down: DropDown::new(label.into(), menu, TextJustify::Left),
        };

        prepare(&mut button);
        button
    }
}

impl Widget for MenuButton {
    /// Returns the button's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the button's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the mnemonic marked with `_` in the label.
    ///
    /// # Returns
    ///
    /// The lowercased character, or `None`.
    fn mnemonic(&self) -> Option<char> {
        paint::mnemonic_of(&self.drop_down.label)
    }

    /// Lists the core properties and `text`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.drop_down.label.clone()));
        list
    }

    /// Sets a property by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "text" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(text))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the button to a screen reader.
    ///
    /// # Returns
    ///
    /// A button named by its label.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Button)
            .with_name(&paint::parse_mnemonic(&self.drop_down.label).0)
            .with_actions(AccessActions::CLICK | AccessActions::FOCUS)
    }

    /// Returns whether the face is drawn inverted, which needs a white focus outline.
    ///
    /// # Returns
    ///
    /// `true` while the menu is open.
    fn focus_on_dark(&self) -> bool {
        self.state().contains(VisualState::PRESSED) && self.style().background.is_none()
    }

    /// Draws the face, the label, the arrow, and a one-pixel border; inverted while the menu
    /// is open.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the button.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let (background, foreground) = paint::pressed_colors(
            self.state().contains(VisualState::PRESSED),
            self.get_color(),
            self.drop_down.style.font_color,
        );
        let background = style.background.unwrap_or(background);
        let foreground = style.foreground.unwrap_or(foreground);
        let font = style.font.as_ref().unwrap_or(&self.drop_down.style);
        let place = |rect: Rect| {
            if self.is_rtl() {
                mirror(rect, bounds.w)
            } else {
                rect
            }
        };
        let arrow_x = bounds.w as i32 - ARROW_INSET - ARROW_SIZE;
        let label = Rect::new(LABEL_X, 0, (arrow_x - LABEL_X).max(0) as u32, bounds.h);
        let arrow = place(Rect::new(arrow_x, 0, ARROW_SIZE as u32, bounds.h));

        paint::fill(p, background);
        paint_label(p, place(label), font, foreground, &self.drop_down.label);
        paint_arrow(p, arrow.x, bounds.h, foreground);
        paint::border(
            p,
            bounds,
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(1),
        );
    }

    /// Opens or closes the menu on a press, and opens it on Space, Return, Alt+Down, or the
    /// mnemonic.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the button.
    /// * `ctx` - Passes the pointer events on.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the button handles.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();

        if let Event::PointerPressed {
            id,
            button: MouseButton::Left,
            ..
        } = event
            && *id == me
        {
            self.ask(Request::Toggle);
        }

        if is_own_pointer_event(event, me) {
            ctx.emit(event.clone());
            return Propagation::Stop;
        }

        match event {
            Event::Activated { id } if *id == me => {
                self.ask(Request::Open);
                Propagation::Continue
            }
            Event::KeyPressed {
                id,
                key,
                modifiers,
                repeat: false,
            } if *id == me
                && (is_menu_key(*key, *modifiers) || is_activation_key(*key, *modifiers)) =>
            {
                self.ask(Request::Open);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    /// Returns the button as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the button as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for MenuButton {
    /// Creates the menu part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        self.drop_down.build(parts);
    }

    /// Returns the button's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.drop_down.parts
    }

    /// Returns the button's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.drop_down.parts
    }

    /// Opens or closes the menu as asked, and inverts the button while it is open.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `ctx` - Posts [`MenuOpened`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let open = self.drop_down.sync(Anchor::of(self), cache, ctx);

        self.drop_down.open = open;
        set_pressed(self, open);
    }

    /// The menu is placed when it opens, so nothing is laid out here.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        Vec::new()
    }
}

/// A button whose label part runs a default command and whose arrow part opens a menu.  See the
/// [module documentation](self).
#[derive(Debug)]
pub struct SplitButton {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The label and the menu.
    drop_down: DropDown,
    /// Whether the last release on the button was over the arrow part, so it is not a click.
    released_on_arrow: bool,
}

impl SplitButton {
    /// Creates a split button, 73 by 26 pixels, at the upper left-hand corner of its parent.
    ///
    /// Bind it to an action with `Engine::bind_widget` to make the label part run that action,
    /// or register a callback with `Engine::on_click`.
    ///
    /// # Arguments
    ///
    /// * `label` - The label; a `_` before a letter marks the mnemonic.
    /// * `menu` - The menu the arrow part opens; the menu's title is not shown.
    ///
    /// # Returns
    ///
    /// The new button.
    pub fn new(label: impl Into<String>, menu: Menu) -> Self {
        let mut button = Self {
            core: WidgetCore::new(point(0, 0), SPLIT_BUTTON_SIZE),
            drop_down: DropDown::new(label.into(), menu, TextJustify::Center),
            released_on_arrow: false,
        };

        prepare(&mut button);
        // The label part is pressed, tracked, and released like a standard button.  Set after
        // the mask: adding a controller ORs in its own.
        button.core.add_controller(ClickController::new());
        button
    }

    /// Returns the label part, left to right.
    ///
    /// # Returns
    ///
    /// The part, relative to the button; the arrow part is the rest.
    fn main_part(&self) -> Rect {
        let Size { w, h } = self.get_size();
        let main = Rect::new(0, 0, w.saturating_sub(ARROW_PART_WIDTH), h);

        if self.is_rtl() { mirror(main, w) } else { main }
    }

    /// Emits `Clicked`.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Emits the event.
    /// * `button` - The mouse button reported.
    /// * `count` - The click count reported.
    fn click(&self, ctx: &mut EventCtx, button: MouseButton, count: u8) {
        ctx.emit(Event::Clicked {
            id: self.get_id(),
            button,
            count,
        });
    }
}

impl Widget for SplitButton {
    /// Returns the button's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the button's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the mnemonic marked with `_` in the label.
    ///
    /// # Returns
    ///
    /// The lowercased character, or `None`.
    fn mnemonic(&self) -> Option<char> {
        paint::mnemonic_of(&self.drop_down.label)
    }

    /// Lists the core properties and `text`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("text", self.drop_down.label.clone()));
        list
    }

    /// Sets a property by name.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "text" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(text))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the button to a screen reader.
    ///
    /// # Returns
    ///
    /// A button named by its label.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Button)
            .with_name(&paint::parse_mnemonic(&self.drop_down.label).0)
            .with_actions(AccessActions::CLICK | AccessActions::FOCUS)
    }

    /// Puts the focus outline inside the label part.
    ///
    /// # Returns
    ///
    /// The rectangle, or `None` if the part is too small.
    fn focus_rect(&self) -> Option<Rect> {
        let main = self.main_part();
        let inner = paint::framed_focus_rect(size(main.w, main.h), 1)?;

        Some(Rect::new(
            main.x + inner.x,
            main.y + inner.y,
            inner.w,
            inner.h,
        ))
    }

    /// Returns whether the label part is drawn inverted, which needs a white focus outline.
    ///
    /// # Returns
    ///
    /// `true` while the label part is pressed.
    fn focus_on_dark(&self) -> bool {
        self.state().contains(VisualState::PRESSED) && self.style().background.is_none()
    }

    /// Draws the two parts, the line between them, and a one-pixel border.  The label part is
    /// inverted while pressed, the arrow part while the menu is open.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the button.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let style = self.style();
        let colors = |inverted: bool| {
            let (background, foreground) =
                paint::pressed_colors(inverted, self.get_color(), self.drop_down.style.font_color);

            (
                style.background.unwrap_or(background),
                style.foreground.unwrap_or(foreground),
            )
        };
        let border = style.border_color.unwrap_or(Color::BLACK);
        let font = style.font.as_ref().unwrap_or(&self.drop_down.style);
        let main = self.main_part();
        let arrow_width = bounds.w.saturating_sub(main.w);
        let arrow_x = if self.is_rtl() { 0 } else { main.w as i32 };
        // The dividing line is the arrow part's pixel next to the label part.
        let divider_x = if self.is_rtl() {
            arrow_width as i32 - 1
        } else {
            arrow_x
        };
        let (main_background, main_foreground) =
            colors(self.state().contains(VisualState::PRESSED));
        let (arrow_background, arrow_foreground) = colors(self.drop_down.open);

        paint::fill(p, main_background);
        p.fill_rect(
            Rect::new(arrow_x, 0, arrow_width, bounds.h),
            arrow_background,
        );
        paint_label(p, main, font, main_foreground, &self.drop_down.label);
        paint_arrow(
            p,
            arrow_x + (arrow_width as i32 - ARROW_SIZE) / 2,
            bounds.h,
            arrow_foreground,
        );
        p.fill_rect(Rect::new(divider_x, 0, 1, bounds.h), border);
        paint::border(p, bounds, border, style.border_width.unwrap_or(1));
    }

    /// Opens or closes the menu on a press on the arrow part or Alt+Down; presses the label
    /// part, which clicks on release; and clicks on Space, Return, or the mnemonic.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the button.
    /// * `ctx` - Emits `Clicked` and passes the pointer events on.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the events the button handles.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();

        if is_own_pointer_event(event, me) {
            let origin = ctx.origin();
            let main = self.main_part();
            let in_main = |x: i32, y: i32| main.contains(x - origin.x, y - origin.y);

            match event {
                Event::PointerPressed {
                    button: MouseButton::Left,
                    position,
                    ..
                } if !in_main(position.x, position.y) => self.ask(Request::Toggle),
                Event::PointerPressed { .. } => {
                    if self.drop_down.open {
                        self.ask(Request::Close);
                    }

                    self.feed_controllers(event, ctx);
                }
                Event::PointerReleased { position, .. } => {
                    self.released_on_arrow = !in_main(position.x, position.y);
                    self.feed_controllers(event, ctx);
                }
                _ => {
                    self.feed_controllers(event, ctx);
                }
            }

            ctx.emit(event.clone());
            return Propagation::Stop;
        }

        match event {
            Event::Activated { id } if *id == me => {
                self.click(ctx, MouseButton::Left, 1);
                Propagation::Continue
            }
            Event::KeyPressed {
                id,
                key,
                modifiers,
                repeat: false,
            } if *id == me && is_menu_key(*key, *modifiers) => {
                self.ask(Request::Open);
                Propagation::Stop
            }
            Event::KeyPressed {
                id,
                key,
                modifiers,
                repeat: false,
            } if *id == me && is_activation_key(*key, *modifiers) => {
                self.click(ctx, MouseButton::Left, 1);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    /// Follows the click controller: inverts the label part while pressed, and emits `Clicked`
    /// when the button is released on it.
    ///
    /// # Arguments
    ///
    /// * `event` - What the controller reported.
    /// * `ctx` - Emits `Clicked`.
    ///
    /// # Returns
    ///
    /// Always [`Propagation::Continue`].
    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::ClickPressed => set_pressed(self, true),
            ControllerEvent::ClickArmed(armed) => set_pressed(self, *armed),
            ControllerEvent::Clicked { button, count } => {
                if !self.released_on_arrow {
                    self.click(ctx, *button, *count);
                }

                set_pressed(self, false);
            }
            ControllerEvent::ClickCancelled => set_pressed(self, false),
            _ => {}
        }

        Propagation::Continue
    }

    /// Returns the button as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the button as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for SplitButton {
    /// Creates the menu part.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        self.drop_down.build(parts);
    }

    /// Returns the button's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.drop_down.parts
    }

    /// Returns the button's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.drop_down.parts
    }

    /// Opens or closes the menu as asked, and repaints the arrow part when that changes.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the menu.
    /// * `ctx` - Posts [`MenuOpened`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let open = self.drop_down.sync(Anchor::of(self), cache, ctx);

        if self.drop_down.open != open {
            self.drop_down.open = open;
            self.set_invalidated(true);
        }
    }

    /// The menu is placed when it opens, so nothing is laid out here.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size { w: 400, h: 300 };
    const MENU: Size = Size { w: 150, h: 100 };

    #[test]
    fn the_menu_goes_below_and_overlaps_the_border() {
        let button = Rect::new(20, 20, 86, 26);

        assert_eq!(
            place(button, MENU, WINDOW, false),
            Rect::new(20, 45, 150, 100)
        );
    }

    #[test]
    fn the_menu_goes_above_when_only_there_is_room() {
        let button = Rect::new(20, 260, 86, 26);

        assert_eq!(place(button, MENU, WINDOW, false).y, 161);
    }

    #[test]
    fn the_menu_stays_inside_the_window() {
        let button = Rect::new(350, 20, 40, 26);
        let tall = Size { w: 150, h: 290 };

        assert_eq!(
            place(button, tall, WINDOW, false),
            Rect::new(250, 10, 150, 290)
        );
    }

    #[test]
    fn a_right_to_left_menu_lines_up_with_the_right_edge() {
        let button = Rect::new(200, 20, 86, 26);

        assert_eq!(place(button, MENU, WINDOW, true).x, 136);
    }

    #[test]
    fn only_alt_down_is_the_menu_key() {
        assert!(is_menu_key(Key::Down, Modifiers::ALT));
        assert!(!is_menu_key(Key::Down, Modifiers::empty()));
        assert!(!is_menu_key(Key::Down, Modifiers::ALT | Modifiers::CTRL));
        assert!(!is_menu_key(Key::Up, Modifiers::ALT));
    }
}
