// Pushrod Widgets
// Context menus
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

//! Context menus: a [`Menu`] that opens where the user asked for it.
//!
//! The core emits `Event::ContextMenuRequested` for a secondary (right) click, a long press on a
//! touch screen, and the Menu key (or Shift+F10).  [`ContextMenus`] turns that request into an
//! open menu, in the overlay layer at the pointer:
//!
//! ```mermaid
//! flowchart LR
//!     A[Right click, long press, or Menu key] --> B[ContextMenuRequested]
//!     B --> C{Static or dynamic?}
//!     C -->|set_context_menu| D[Open the stored Menu]
//!     C -->|on_context_menu| E[Callback returns Option of Menu]
//!     E -->|Some| D
//!     E -->|None| F[Nothing opens]
//! ```
//!
//! A request over a widget with no context menu goes to its nearest ancestor that has one, so a
//! menu set on a list covers its rows.

use super::Menu;
use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::geometry::Point;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};

/// Adds context menus to an [`Engine`].
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod::input::{InputEvent, MouseButton};
/// use pushrod::geometry::point;
/// use pushrod_widgets::button::Button;
/// use pushrod_widgets::menu::{ContextMenus, Menu, MenuItem};
///
/// let mut engine: Engine<()> = Engine::new(size(300, 200), 60);
/// let button = engine.add_widget(Button::new("Row").at(10, 10).size(100, 24));
///
/// engine.set_context_menu(button, Menu::new("").item(MenuItem::new("_Copy")));
/// engine.dispatch(
///     InputEvent::MouseDown { position: point(20, 20), button: MouseButton::Right, clicks: 1 },
///     &mut (),
/// );
///
/// assert_eq!(engine.widgets().open_popups().len(), 1);
/// ```
pub trait ContextMenus<S> {
    /// Gives a widget a context menu that is always the same.
    ///
    /// # Arguments
    ///
    /// * `id` - The widget the menu belongs to.
    /// * `menu` - The menu; its title is not shown.
    ///
    /// # Returns
    ///
    /// The menu's ID, to find its items.
    fn set_context_menu(&mut self, id: WidgetId, menu: Menu) -> WidgetId;

    /// Builds a widget's context menu each time it is requested.
    ///
    /// # Arguments
    ///
    /// * `id` - The widget the menu belongs to.
    /// * `callback` - Called with the application state, a [`Ui`], and the point the menu was
    ///   requested at, in window coordinates; returns the menu to open, or `None` for no menu.
    ///   The previous menu built for the widget is removed first.
    fn on_context_menu<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, Point) -> Option<Menu> + 'static;
}

impl<S: 'static> ContextMenus<S> for Engine<S> {
    /// Adds the menu to the window, hidden, and opens it at each request over the widget.
    ///
    /// # Arguments
    ///
    /// * `id` - The widget the menu belongs to.
    /// * `menu` - The menu.
    ///
    /// # Returns
    ///
    /// The menu's ID.
    fn set_context_menu(&mut self, id: WidgetId, menu: Menu) -> WidgetId {
        let menu_id = self.widgets().add_child(ROOT_WIDGET_ID, prepared(menu));

        self.on_context_request(id, move |_, ui, at| {
            // The menu is in the cache, so opening cannot fail unless the application removed it.
            let _ = open_context_menu(ui.widgets(), menu_id, at);
        });

        menu_id
    }

    /// Builds a menu at each request over the widget, removing the one built before.
    ///
    /// # Arguments
    ///
    /// * `id` - The widget the menu belongs to.
    /// * `callback` - Returns the menu to open, or `None` for none.
    fn on_context_menu<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, Point) -> Option<Menu> + 'static,
    {
        let mut built: Option<WidgetId> = None;

        self.on_context_request(id, move |state, ui, at| {
            let menu = callback(state, ui, at);

            if let Some(old) = built.take() {
                ui.widgets().close_popup(old);
                let _ = ui.widgets().remove(old);
            }

            if let Some(menu) = menu {
                let menu_id = ui.widgets().add_child(ROOT_WIDGET_ID, prepared(menu));

                built = Some(menu_id);
                // The menu was just added, so opening cannot fail.
                let _ = open_context_menu(ui.widgets(), menu_id, at);
            }
        });
    }
}

/// Makes a menu ready to be a context menu: it keeps itself inside the window.
///
/// # Arguments
///
/// * `menu` - The menu.
///
/// # Returns
///
/// The menu as a boxed widget.
fn prepared(mut menu: Menu) -> Box<Menu> {
    menu.fit_inside_window_when_open();
    Box::new(menu)
}

/// Opens a menu already in the cache at a point, closing any other open menu first.
///
/// Choosing an item closes the menu, as for a menu bar's menus.  A press outside the menu, or
/// Escape, closes it without choosing.
///
/// # Arguments
///
/// * `cache` - The cache holding the menu.
/// * `menu` - The menu's ID.
/// * `at` - Where to open it, in window coordinates; the menu moves to stay inside the window.
///
/// # Returns
///
/// `Ok(())` once the menu is open.
///
/// # Errors
///
/// [`pushrod::error::Error::UnknownWidget`] if `menu` does not exist; [`pushrod::error::Error::Tree`]
/// if it is the window's root.
pub fn open_context_menu(cache: &mut WidgetCache, menu: WidgetId, at: Point) -> Result<()> {
    cache.close_popups();

    if let Some(widget) = cache.get_as_mut::<Menu>(menu) {
        widget.set_origin(at);
        widget.reset();
    }

    // The menu is its own owner: a press on the widget the menu belongs to must close it too.
    cache.open_popup(menu, menu)
}
