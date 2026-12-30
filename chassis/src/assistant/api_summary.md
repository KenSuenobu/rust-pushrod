<!-- Generated from Pushrod's source by the test `the_api_summary_matches_the_source` in chassis/src/assistant/tools_code.rs. Do not edit: run `UPDATE_API_SUMMARY=1 cargo test -p pushrod-chassis api_summary` to write it again. -->

# Pushrod API for handlers

A handler is `pub fn on_<widget>_<event>(state: &mut AppState, ui: &mut Ui<'_, AppState>)`, with the event's own parameters after `ui`. It finds a widget by the ID the generated code keeps for it, as in `ui.widgets().get_as_mut::<TextField>(id)`, and changes it with the methods below. Only these methods exist; each line is the signature as Pushrod declares it, and the first sentence of its documentation.

## `pushrod::engine::Ui`: the `ui` every handler receives

- `fn window(&self) -> WindowId`: Returns the ID of this callback's own window.
- `fn app(&mut self) -> App<'_, S>`: Returns the application, for opening, finding, and closing windows.
- `fn locale(&self) -> Locale`: Returns the user interface's locale.
- `fn layout_direction(&self) -> LayoutDirection`: Returns the window's layout direction.
- `fn set_layout_direction(&mut self, direction: LayoutDirection) -> bool`: Sets the window's layout direction from a callback, such as a menu item.
- `fn reduced_motion(&self) -> bool`: Returns whether motion is reduced.
- `fn set_reduced_motion(&mut self, reduced: bool) -> bool`: Turns reduced motion on or off from a callback, such as a settings check box.
- `fn system_preferences(&self) -> SystemPreferences`: Returns the operating system's display preferences, as last read.
- `fn set_system_preferences(&mut self, preferences: SystemPreferences) -> bool`: Applies a reading of the display preferences from a callback, such as a "try high contrast" check box.
- `fn followed_preferences(&self) -> Preferences`: Returns the preferences the application follows.
- `fn follow_preferences(&mut self, follow: Preferences) -> bool`: Chooses which display preferences the application follows from a callback, such as a settings page.
- `fn high_contrast(&self) -> bool`: Returns whether high contrast is applied.
- `fn text_scale_percent(&self) -> u16`: Returns the text scale applied, in percent.
- `fn drawing_mode(&self) -> DrawingMode`: Returns the drawing mode setting.
- `fn set_drawing_mode(&mut self, mode: DrawingMode) -> bool`: Sets the drawing mode from a callback, such as a preferences check box.
- `fn set_locale(&mut self, tag: &str) -> Result<bool>`: Sets the user interface's locale from a callback, such as a language menu.
- `fn set_string(&mut self, key: &str, text: Option<&str>) -> bool`: Replaces one of Pushrod's own strings, or restores it, from a callback.
- `fn action(&self, id: ActionId) -> Option<&Action>`: Returns a registered action.
- `fn actions(&self) -> &Actions`: Returns every registered action, for reading: a command palette lists them.
- `fn set_action_enabled(&mut self, id: ActionId, enabled: bool) -> bool`: Enables or disables an action and every control bound to it.
- `fn set_action_checked(&mut self, id: ActionId, checked: bool) -> bool`: Checks or unchecks a checkable action and every control bound to it.
- `fn set_action_label(&mut self, id: ActionId, label: &str) -> bool`: Changes an action's label on every control bound to it.
- `fn set_action_shortcut(&mut self, id: ActionId, shortcut: Option<Shortcut>) -> bool`: Changes an action's keyboard shortcut from a callback, such as when the user picks a new one in a shortcuts editor.
- `fn trigger_action(&mut self, id: ActionId) -> bool`: Triggers an action as if a control or its shortcut had.
- `fn resources(&self) -> &Resources`: Returns the resources the application loaded into the `Engine`.
- `fn design_mode(&self) -> Option<&DesignMode>`: Returns the design mode settings.
- `fn set_design_mode(&mut self, mode: Option<DesignMode>) -> Result<bool>`: Turns design mode on for one form, changes its settings, or turns it off.
- `fn undo_stack(&self) -> &UndoStack<S>`: Returns the undo and redo history.
- `fn push_command<C>(&mut self, command: C, state: &mut S) where C: Command<S> + 'static,`: Applies a command and pushes it on the undo stack.
- `fn record_command<C>(&mut self, command: C) where C: Command<S> + 'static,`: Pushes a command whose change has already happened; it is not applied again until a redo.
- `fn undo(&mut self, state: &mut S) -> bool`: Undoes the last command.
- `fn redo(&mut self, state: &mut S) -> bool`: Redoes the last undone command.
- `fn clear_undo(&mut self)`: Forgets all undo and redo history.
- `fn open_modal<F>(&mut self, root: WidgetId, callback: F) -> Result<()> where F: FnOnce(&mut S, &mut Ui<S>, WidgetId) + 'static,`: Opens a modal dialog and runs `callback` once when it is dismissed.
- `fn file_chooser_style(&self) -> FileChooserStyle`: Returns which file chooser the application shows.
- `fn set_file_chooser_style(&mut self, style: FileChooserStyle)`: Chooses which file chooser the application shows from a callback, such as a settings check box.
- `fn has_native_file_dialog(&self) -> bool`: Returns whether the operating system's own Open and Save dialogs can be shown here, for offering `FileChooserStyle::NativeWhereAvailable` only where it makes a difference.
- `fn notify(&mut self, notification: impl Into<Notification>) -> NotificationId`: Sends a notification: a toast while the window has the keyboard focus, and the operating system's notification while it is hidden, minimized, or behind another application.
- `fn notification_route(&self) -> NotificationRoute`: Returns where notifications go.
- `fn set_notification_route(&mut self, route: NotificationRoute)`: Chooses where notifications go from a callback, such as a settings check box.
- `fn has_system_notifications(&self) -> bool`: Returns whether the operating system's notifications can be sent here, for offering `NotificationRoute::SystemOnly` only where it makes a difference.
- `fn open_file_dialog<F>(&mut self, root: WidgetId, dialog: FileDialog, callback: F) -> Result<()> where F: FnOnce(&mut S, &mut Ui<S>, FileDialogAnswer) + 'static,`: Opens a file chooser in the application's style: the operating system's dialog, or a chooser drawn by Pushrod.
- `fn open_popup(&mut self, popup: WidgetId, owner: WidgetId) -> Result<()>`: Opens a pop-up such as a menu: shows it in the overlay layer above every other `Widget` and sends it the keys until it closes.
- `fn open_modal_popup(&mut self, popup: WidgetId, owner: WidgetId) -> Result<()>`: Opens a modal pop-up: like `Ui::open_popup`, but the rest of the window is blocked until it closes, and an outside press does not close it.
- `fn open_passive_popup(&mut self, popup: WidgetId, owner: WidgetId) -> Result<()>`: Opens a pop-up that takes no keys: like `Ui::open_popup`, but the focused `Widget` keeps receiving them, as a text field does above a list of suggestions.
- `fn close_popup(&mut self, popup: WidgetId) -> bool`: Closes a pop-up and every pop-up opened after it (its submenus).
- `fn close_popups(&mut self) -> bool`: Closes every open pop-up, for example every open menu.
- `fn cancel_timer(&mut self, id: TimerId) -> bool`: Cancels a timer started with `Engine::on_timer`.
- `fn request_animation(&mut self, id: WidgetId)`: Asks for an `Event::Tick` for a `Widget` on the next frame.
- `fn animate(&mut self, id: WidgetId, property: &str, to: f64, duration: Duration, easing: Easing) -> Result<AnimationId>`: Moves or resizes a `Widget` smoothly: changes a numeric property from its current value to `to` over `duration`, along `easing`.
- `fn cancel_animation(&mut self, animation: AnimationId) -> bool`: Stops an animation where it is.
- `fn post<T: Any>(&mut self, target: EventTarget, payload: T)`: Posts a custom event, to be delivered after the callbacks currently running.
- `fn set_event_mask(&mut self, mask: EventMask)`: Changes the run loop's event mask.
- `fn set_widget_event_mask(&mut self, id: WidgetId, mask: EventMask)`: Changes a `Widget`'s event mask.
- `fn get<T: Widget>(&self, id: WidgetId) -> Option<&T>`: Retrieves a `Widget` by ID as its concrete type.
- `fn get_mut<T: Widget>(&mut self, id: WidgetId) -> Option<&mut T>`: Retrieves a `Widget` by ID as its concrete type, for modification.
- `fn widgets(&mut self) -> &mut WidgetCache`: Returns the window's widget tree.
- `fn set_widget_property(&mut self, id: WidgetId, name: &str, value: &PropertyValue) -> Result<bool>`: Sets a `Widget`'s property by name, and emits `EngineEvent::PropertyChanged` when the value changed.
- `fn bind(&mut self, source: WidgetId, source_property: &str, target: WidgetId, target_property: &str) -> BindingBuilder<'_>`: Binds one `Widget`'s property to another's from a callback, so that the target follows the source.
- `fn unbind(&mut self, id: BindingId) -> bool`: Takes out a property binding made with `Engine::bind`.
- `fn disconnect(&mut self, id: CallbackId)`: Removes a callback, so that it never runs again.
- `fn block(&mut self, id: CallbackId)`: Silences a callback until `Ui::unblock` is called.
- `fn unblock(&mut self, id: CallbackId)`: Lets a blocked callback run again.
- `fn is_blocked(&self, id: CallbackId) -> bool`: Reports whether a callback is blocked.
- `fn blocked<R>(&mut self, id: CallbackId, work: impl FnOnce(&mut Self) -> R) -> R`: Runs `work` with a callback blocked, then puts the callback back as it was.
- `fn set_focus(&mut self, id: WidgetId) -> bool`: Gives the keyboard focus to a `Widget`.
- `fn checked_in_group(&self, parent: WidgetId) -> Option<WidgetId>`: Returns the checked member of the radio group under `parent`: the checked `Behavior::EXCLUSIVE` child.
- `fn focused(&self) -> Option<WidgetId>`: Returns the `Widget` that has the keyboard focus.
- `fn shutdown(&mut self)`: Stops the `Engine`, which closes its window.
- `fn cancel_open_url(&mut self)`: Cancels the URL a link `Widget` asked to open, so the system browser is not started.
- `fn open_url(&mut self, url: impl Into<String>)`: Opens a URL in the system browser, as a link does, once this callback has returned.
- `fn quit(&mut self)`: Ends the application at once, bypassing the `Engine::on_close_request` callbacks.
- `fn set_window_title(&mut self, title: impl Into<String>)`: Changes the window's title.
- `fn set_tray(&mut self, tray: Tray)`: Shows a tray icon for this window, replacing any other.
- `fn remove_tray(&mut self)`: Takes the tray icon out of the system tray.
- `fn set_window_visible(&mut self, visible: bool)`: Hides or shows the window.
- `fn window_title(&self) -> Option<&str>`: Returns the window title last set.
- `fn set_busy(&mut self, busy: Busy)`: Makes the whole window busy or idle.
- `fn set_busy_subtree(&mut self, root: WidgetId, busy: Busy) -> bool`: Makes one `Widget` and its descendants busy or idle, as `Ui::set_busy` does for the whole window.
- `fn busy(&self) -> Busy`: Returns the busy state of the whole window.
- `fn set_pointer_style(&mut self, style: PointerStyle)`: Sets how pointer shapes are shown, at any time, for example from a preferences check box.
- `fn save_state(&mut self) -> Result<bool>`: Writes the window and layout state to the state file now, as `Engine::save_state` does.
- `fn restore_state(&mut self) -> Result<bool>`: Gives the named `Widget`s their remembered state now, as `Engine::restore_state` does.

## `pushrod::cache::WidgetCache`: `ui.widgets()`, every widget of the window

- `fn set_caps_lock(&mut self, on: bool)`: Records whether Caps Lock is on, for `EventCtx::caps_lock`.
- `fn held_modifiers(&self) -> crate::input::Modifiers`: Returns the modifier keys held, as the last key or modifier event reported them.
- `fn set_primary_selection(&mut self, on: bool)`: Records whether the primary selection is in use, for `EventCtx::primary_selection`.
- `fn set_key_bindings(&mut self, bindings: KeyBindings)`: Sets the text editing key bindings every text `Widget` uses unless it has its own; see `Engine::set_key_bindings`.
- `fn key_bindings(&self) -> &KeyBindings`: Returns the text editing key bindings.
- `fn key_bindings_mut(&mut self) -> &mut KeyBindings`: Returns the text editing key bindings for changing single bindings in place.
- `fn take_history_requests(&mut self) -> Vec<EditCommand>`: Takes the undo and redo requests `Widget`s made with `EventCtx::request_undo` and `EventCtx::request_redo` since the last call.
- `fn take_paste_requests(&mut self) -> Vec<WidgetId>`: Takes the paste requests `Widget`s made with `EventCtx::request_paste` since the last call.
- `fn take_clipboard_check(&mut self) -> bool`: Takes the request `Widget`s made with `EventCtx::request_clipboard_check` since the last call.
- `fn set_clipboard_has_text(&mut self, has_text: bool)`: Records whether the clipboard holds text, as the backend said without reading it.
- `fn clipboard_has_text(&self) -> bool`: Returns whether the clipboard held text when the engine last checked, which it does only when a `Widget` asked with `EventCtx::request_clipboard_check`.
- `fn deliver_context_request(&mut self, id: WidgetId, position: Point) -> Vec<Event>`: Sends `Event::ContextMenuRequested` to the `Widget` it names, so a `Widget` that has a context menu of its own can open it.
- `fn take_primary_requests(&mut self) -> Vec<WidgetId>`: Takes the primary selection paste requests `Widget`s made with `EventCtx::request_primary_paste` since the last call.
- `fn take_primary_write(&mut self) -> Option<String>`: Takes the text a `Widget` offered as the primary selection since the last call.
- `fn deliver_paste(&mut self, id: WidgetId, text: String) -> Vec<Event>`: Sends `Event::PasteText` to the `Widget` that asked to paste.
- `fn set_clipboard_text(&mut self, text: impl Into<String>)`: Places text on the system clipboard, for application code (a Copy command) rather than a `Widget`.
- `fn take_clipboard_write(&mut self) -> Option<String>`: Takes the text a `Widget` asked to place on the clipboard since the last call.
- `fn take_open_url(&mut self) -> Option<String>`: Takes the URL a `Widget` asked to open since the last call.
- `fn cache_policy(&self) -> CachePolicy`: Returns the cache policy of the backend the cache paints with.
- `fn set_cache_policy(&mut self, policy: CachePolicy)`: Sets the cache policy, as declared by the backend.
- `fn add(&mut self, widget: Box<dyn Widget>) -> WidgetId`: Adds a `Widget` as a child of the root `Widget`.
- `fn add_child(&mut self, parent: WidgetId, widget: Box<dyn Widget>) -> WidgetId`: Adds a `Widget` as a child of another `Widget`.
- `fn try_add_child(&mut self, parent: WidgetId, mut widget: Box<dyn Widget>) -> Result<WidgetId>`: Adds a `Widget` as the last child of `parent`, reporting an unknown parent as an error instead of panicking.
- `fn len(&self) -> usize`: Returns the number of `Widget`s in the cache.
- `fn is_empty(&self) -> bool`: Returns whether the cache contains no `Widget`s.
- `fn get(&self, id: WidgetId) -> Option<&dyn Widget>`: Retrieves a `Widget` by ID.
- `fn get_mut(&mut self, id: WidgetId) -> Option<&mut dyn Widget>`: Retrieves a `Widget` by ID for modification.
- `fn set_property(&mut self, id: WidgetId, name: &str, value: &PropertyValue) -> Result<bool>`: Sets a `Widget`'s property by name, and queues `EngineEvent::PropertyChanged` when the value changed.
- `fn get_as<T: Widget>(&self, id: WidgetId) -> Option<&T>`: Retrieves a `Widget` by ID as its concrete type.
- `fn get_as_mut<T: Widget>(&mut self, id: WidgetId) -> Option<&mut T>`: Retrieves a `Widget` by ID as its concrete type, for modification.
- `fn children_of(&self, id: WidgetId) -> &[WidgetId]`: Returns the children of a `Widget`.
- `fn get_current_widget(&self) -> WidgetId`: Returns the `Widget` currently under the mouse pointer.
- `fn invalidate_all(&mut self)`: Forces the whole window to be redrawn on the next frame.
- `fn repaint_all(&mut self)`: Invalidates every `Widget`, so each is repainted into its texture on the next frame, and the whole window is redrawn.
- `fn locale_changed(&mut self, old: &crate::locale::Locale)`: Tells every `Widget` that the locale changed or one of Pushrod's own strings was replaced (`Widget::locale_changed`), lays every layout out again (translated text has another width), and repaints every `Widget`.
- `fn absolute_origin(&self, id: WidgetId) -> Point`: Returns the origin of a `Widget` in window coordinates.
- `fn visible_rect(&self, id: WidgetId) -> Option<Rect>`: Returns the part of a `Widget` that can be seen and clicked, in window coordinates.
- `fn widget_at(&self, x: i32, y: i32) -> WidgetId`: Finds the top-most visible `Widget` at a point in the window.
- `fn set_event_mask(&mut self, id: WidgetId, mask: EventMask) -> bool`: Sets a `Widget`'s event mask and queues `EngineEvent::EventMaskChanged` when it changed.
- `fn set_engine_filter(&mut self, id: WidgetId, kinds: Option<Vec<EngineEventKind>>)`: Limits the engine events a `Widget` receives to the listed kinds.
- `fn broadcast_engine_event(&mut self, event: &EngineEvent) -> Vec<Event>`: Broadcasts a completed engine event to the `Widget`s that want it.
- `fn broadcast(&mut self, event: &Event) -> Vec<Event>`: Broadcasts an event to every `Widget` that wants it, in drawing order.
- `fn request_animation(&mut self, id: WidgetId)`: Asks for an `Event::Tick` for a `Widget` on the next frame, from outside event handling, for example to start an animation from a callback.
- `fn animation_requested(&self) -> bool`: Returns whether any `Widget` has asked for a tick on the next frame.
- `fn tick(&mut self, elapsed: Duration) -> Vec<Event>`: Delivers `Event::Tick` to the `Widget`s that requested animation since the last tick, and only to those.
- `fn take_pending_events(&mut self) -> Vec<Event>`: Removes and returns the engine events queued by the cache itself, in order.
- `fn needs_draw(&self) -> bool`: Returns whether the next `draw_loop` has anything to do.
- `fn propagate_with(&mut self, target: WidgetId, event: &Event, ctx: &mut EventCtx) -> Propagation`: Delivers an input event to `target` through the capture, target, and bubble phases.
- `fn propagate(&mut self, target: WidgetId, event: &Event) -> Vec<Event>`: Delivers an input event, such as a key press for the focused `Widget`, through the capture, target, and bubble phases.
- `fn deliver_custom(&mut self, custom: &CustomEvent) -> Vec<Event>`: Delivers a custom event to the `Widget`s its target names.
- `fn handle_event(&mut self, event: InputEvent) -> Vec<Event>`: Routes a raw input event to the `Widget`s.
- `fn focused_text_input_purpose(&self) -> TextInputPurpose`: Returns the kind of text the focused text editor takes (see `Widget::text_input_purpose`).
- `fn focused_text_input_rect(&self) -> Option<Rect>`: Returns where the focused text editor's caret is, in window coordinates, for the platform's candidate window.
- `fn composing(&self) -> Option<WidgetId>`: Returns the `Widget` an input method is composing text for.
- `fn draw_loop(&mut self, backend: &mut dyn Backend) -> bool`: Repaints changed `Widget`s and redraws the part of the window that changed.

## `pushrod_widgets::button::Button`

- `fn is_checked(&self) -> bool`: Returns whether a toggle button is checked.
- `fn set_checked(&mut self, checked: bool)`: Checks or unchecks a toggle button without emitting `Toggled`, and invalidates it.
- `fn set_border_width(&mut self, width: u8)`: Sets the label's horizontal inset, and invalidates the button.
- `fn get_border_width(&self) -> u8`: Returns the label's horizontal inset.
- `fn set_text(&mut self, msg: String)`: Sets the label, and invalidates the button.
- `fn set_badge(&mut self, badge: Option<Badge>)`: Sets or removes the button's `Badge`, and invalidates the button if it changed.
- `fn get_badge(&self) -> Option<&Badge>`: Returns the button's `Badge`.
- `fn set_truncate(&mut self, truncate: Truncate)`: Sets how a label that doesn't fit is shortened, and invalidates the button.
- `fn get_truncate(&self) -> Truncate`: Returns how a label that doesn't fit is shortened.
- `fn is_truncated(&self) -> bool`: Returns whether the label was shortened the last time the button painted, so a tooltip can show the full label.
- `fn get_text(&self) -> String`: Returns the label.
- `fn is_selected(&self) -> bool`: Returns whether the button is drawn selected (pressed, with the pointer inside).

## `pushrod_widgets::check_box::CheckBox`

- `fn set_checked(&mut self, checked: bool)`: Checks or unchecks the box and clears the indeterminate state.
- `fn is_checked(&self) -> bool`: Returns whether the box is checked.
- `fn set_indeterminate(&mut self, indeterminate: bool)`: Enters or leaves the indeterminate state.
- `fn is_indeterminate(&self) -> bool`: Returns whether the box is in the indeterminate state.
- `fn set_text(&mut self, label: impl Into<String>)`: Sets the label, and invalidates the check box.
- `fn get_text(&self) -> String`: Returns the label.
- `fn is_pressed(&self) -> bool`: Returns whether the box is drawn pressed (the mouse button is down on it).
- `fn toggle(&mut self, ctx: &mut EventCtx)`: Toggles the box as a click or Space would, and emits `Toggled { id, checked }`: an indeterminate box becomes checked; otherwise the state flips.

## `pushrod_widgets::radio_button::RadioButton`

- `fn set_checked(&mut self, checked: bool)`: Checks or unchecks this radio button.
- `fn is_checked(&self) -> bool`: Returns whether the radio button is checked.
- `fn set_text(&mut self, label: impl Into<String>)`: Sets the label, and invalidates the radio button.
- `fn get_text(&self) -> String`: Returns the label.
- `fn is_pressed(&self) -> bool`: Returns whether the circle is drawn pressed (the mouse button is down on it).
- `fn select(&mut self, ctx: &mut EventCtx)`: Checks this radio button as a click or Space would, and emits `Toggled { id, checked: true }`.

## `pushrod_widgets::text::Text` (a label)

- `fn set_selectable(&mut self, on: bool)`: Makes the text selectable or not, and invalidates the widget.
- `fn is_selectable(&self) -> bool`: Returns whether the user can select the text.
- `fn selected_text(&self) -> String`: Returns the selected text.
- `fn select_all(&mut self)`: Selects every character of the text drawn.
- `fn set_mnemonic(&mut self, on: bool)`: Turns the keyboard mnemonic on or off (see `Text::with_mnemonic`), and invalidates the widget.
- `fn has_mnemonic(&self) -> bool`: Returns whether a `_` in the text marks a keyboard mnemonic.
- `fn set_font(&mut self, font: Font)`: Sets the font, and invalidates the widget.
- `fn get_font(&self) -> Font`: Returns the font.
- `fn set_font_color(&mut self, color: Color)`: Sets the text color, and invalidates the widget.
- `fn set_text(&mut self, msg: String)`: Sets the text to display, and invalidates the widget.
- `fn get_font_color(&self) -> Color`: Returns the text color.
- `fn get_text(&self) -> String`: Returns the text being displayed.
- `fn set_truncate(&mut self, truncate: Truncate)`: Sets how text that doesn't fit is shortened, and invalidates the widget.
- `fn get_truncate(&self) -> Truncate`: Returns how text that doesn't fit is shortened.
- `fn is_truncated(&self) -> bool`: Returns whether the text was shortened the last time the widget painted, so a tooltip can show the full text.
- `fn set_wrap(&mut self, wrap: Wrap)`: Sets how text is broken into lines, and invalidates the widget.
- `fn get_wrap(&self) -> Wrap`: Returns how text is broken into lines.
- `fn set_max_lines(&mut self, max_lines: Option<usize>)`: Sets the most lines a wrapped text may use, and invalidates the widget.
- `fn get_max_lines(&self) -> Option<usize>`: Returns the line limit.
- `fn height_for_width(&self, p: &mut dyn Painter, width: u32) -> u32`: Returns the height the text needs at a width, for layout managers so a wrapped label can push the widgets below it down.

## `pushrod_widgets::text_field::TextField`

- `fn has_context_menu(&self) -> bool`: Returns whether a right click, long press, the Menu key, or Shift+F10 opens the context menu.
- `fn get_backspace_by(&self) -> BackspaceUnit`: Returns what Backspace removes when nothing is selected.
- `fn set_masked_input_method(&mut self, setting: MaskedInputMethod)`: Changes whether a password field keeps the platform's input method (see `TextField::masked_input_method`).
- `fn get_masked_input_method(&self) -> MaskedInputMethod`: Returns whether a password field keeps the platform's input method.
- `fn set_key_bindings(&mut self, bindings: Option<KeyBindings>)`: Sets or clears the field's own key bindings; see `TextField::key_bindings`.
- `fn get_key_bindings(&self) -> Option<&KeyBindings>`: Returns the field's own key bindings.
- `fn validation_message(&self) -> Option<&str>`: Returns the validation error the field shows.
- `fn text(&self) -> String`: Returns the text.
- `fn set_text(&mut self, text: &str)`: Replaces the text, skipping the mask, validator and (beyond truncating to it) the length limit, and emitting nothing.
- `fn selected_text(&self) -> String`: Returns the selected text.
- `fn select(&mut self, range: std::ops::Range<usize>)`: Selects part of the text and puts the caret at the end of the selection, emitting nothing.
- `fn caret(&self) -> usize`: Returns where the caret is.
- `fn validity(&self) -> Validity`: Judges the current text with the mask or validator.
- `fn value_i64(&self) -> Option<i64>`: Returns the text as a whole number, read with the current locale's grouping separator (`1,234` in `en-US`, `1.234` in `de-DE`).
- `fn value_f64(&self) -> Option<f64>`: Returns the text as a decimal number, read with the current locale's separators (`1,234.56` in `en-US`, `1.234,56` in `de-DE`).
- `fn set_number(&mut self, value: f64) -> bool`: Shows a number in a numeric field (`IntegerField`, `NumberField`, or a field with another validator that writes numbers), with the current locale's separators: `1,234.56` in `en-US`, `1.234,56` in `de-DE`.
- `fn is_revealed(&self) -> bool`: Returns whether a password field is showing its characters.
- `fn set_revealed(&mut self, revealed: bool)`: Shows or hides the characters of a `password` field, as clicking its reveal accessory does.
- `fn insert_text(&mut self, text: &str, ctx: &mut EventCtx) -> bool`: Inserts text at the caret, replacing the selection, as one edit: what a paste and an input method commit do.

## `pushrod_widgets::text_area::TextArea`

- `fn set_read_only(&mut self, on: bool)`: Makes the text area read-only or editable; see `TextArea::read_only`.
- `fn is_read_only(&self) -> bool`: Returns whether the text area is read-only.
- `fn text(&self) -> String`: Returns the text.
- `fn set_text(&mut self, text: &str)`: Replaces the text, emitting nothing.
- `fn append(&mut self, text: &str)`: Adds text at the end, emitting nothing: the way to write a log.
- `fn line_count(&self) -> usize`: Returns how many lines the text has.
- `fn line(&self, index: usize) -> Option<String>`: Returns one line of the text.
- `fn selected_text(&self) -> String`: Returns the selected text.
- `fn caret(&self) -> TextPosition`: Returns where the caret is.
- `fn select(&mut self, anchor: TextPosition, caret: TextPosition)`: Selects text, from `anchor` (where the selection started) to `caret`.
- `fn first_visible_row(&self) -> usize`: Returns the first row in view, counted from the top of the whole text (a wrapped line has a row for each part).
- `fn row_count(&self) -> usize`: Returns how many rows the text has, as wrapped at the last paint.
- `fn insert_text(&mut self, text: &str, ctx: &mut EventCtx) -> bool`: Inserts text at the caret, replacing the selection, as one edit: what a paste and an input method commit do.

## `pushrod_widgets::slider::Slider`

- `fn get_value(&self) -> f64`: Returns the current value.
- `fn set_value(&mut self, value: f64)`: Sets the value (snapped and clamped) and invalidates the slider.
- `fn range(&self) -> (f64, f64)`: Returns the range.
- `fn set_range(&mut self, min: f64, max: f64)`: Sets the range (see `Slider::new` for how bad bounds are repaired), keeps the value inside it, and invalidates the slider.
- `fn get_step(&self) -> f64`: Returns the step.
- `fn set_step(&mut self, step: f64)`: Sets the step (see `Slider::step`), re-snaps the value, and invalidates the slider.
- `fn shows_value(&self) -> bool`: Returns whether the value text is shown.
- `fn is_vertical(&self) -> bool`: Returns whether the slider runs vertically.
- `fn is_pressed(&self) -> bool`: Returns whether the mouse button is down on the knob.
- `fn value_text(&self) -> String`: Returns the value as drawn beside the track: a whole number without decimals, otherwise at most two decimals with trailing zeros removed.
- `fn key_step(&self) -> f64`: Returns the amount an arrow key moves the value.
- `fn snap(&self, value: f64) -> f64`: Clamps a value to the range and snaps it to the step.
- `fn position_of(&self, value: f64) -> i32`: Returns where the knob's center sits along the track, in the slider's own coordinates (`x` when horizontal, `y` when vertical).
- `fn value_at(&self, position: i32) -> f64`: Returns the value at a position along the track, snapped and clamped.
- `fn knob_bounds(&self) -> Rect`: Returns the knob's rectangle in the slider's own coordinates.

## `pushrod_widgets::spin_box::SpinBox`

- `fn get_value(&self) -> f64`: Returns the current value.
- `fn set_value(&mut self, value: f64)`: Sets the value (clamped) and brings the field up to date before the next frame.
- `fn range(&self) -> (f64, f64)`: Returns the range.
- `fn set_range(&mut self, min: f64, max: f64)`: Sets the range (see `SpinBox::new` for how bad bounds are repaired) and keeps the value inside it.
- `fn get_step(&self) -> f64`: Returns the step.
- `fn set_step(&mut self, step: f64)`: Sets the step (see `SpinBox::step`).
- `fn get_decimals(&self) -> usize`: Returns how many digits are shown after the decimal point.
- `fn set_decimals(&mut self, decimals: usize)`: Sets how many digits are shown after the decimal point (see `SpinBox::decimals`).
- `fn value_text(&self) -> String`: Returns the value as the field shows it, with `SpinBox::get_decimals` digits after the decimal point.
- `fn clamp(&self, value: f64) -> f64`: Clamps a value to the range, dropping floating-point noise (`0.30000000000000004` is `0.3`).

## `pushrod_widgets::combo_box::ComboBox`

- `fn text(&self) -> &str`: Returns the text in the field.
- `fn set_text(&mut self, text: &str)`: Replaces the text in the field.
- `fn selected(&self) -> Option<usize>`: Returns the item the field shows.
- `fn items(&self) -> &[String]`: Returns the items.
- `fn add_item(&mut self, text: impl Into<String>)`: Adds an item at the end.
- `fn remove_item(&mut self, index: usize) -> Option<String>`: Removes an item.
- `fn is_open(&self) -> bool`: Returns whether the list is open.
- `fn show_list(&mut self)`: Opens the list with every item before the next frame, as the arrow button does, and gives the field the keyboard focus.

## `pushrod_widgets::list_view::ListView`

- `fn get_placeholder(&self) -> Option<&str>`: Returns the text shown while the model has no rows.
- `fn set_placeholder(&mut self, text: Option<String>)`: Changes the text shown while the model has no rows.
- `fn row_count(&self) -> usize`: Returns the number of rows in the model, as of the last time the list synchronized.
- `fn visible_rows(&self) -> usize`: Returns how many rows fit in the list (and are bound while there are enough rows).
- `fn top_row(&self) -> usize`: Returns the first visible row.
- `fn cursor_row(&self) -> Option<usize>`: Returns the row that has the keyboard cursor.
- `fn selected_rows(&self) -> Vec<usize>`: Returns the selected rows.
- `fn is_selected(&self, row: usize) -> bool`: Returns whether a row is selected.
- `fn get_selection_mode(&self) -> SelectionMode`: Returns the selection mode.
- `fn set_selection_mode(&mut self, mode: SelectionMode)`: Changes the selection mode; a selection larger than the new mode allows keeps its first row.
- `fn get_row_height(&self) -> u32`: Returns the row height.
- `fn set_row_height(&mut self, pixels: u32)`: Sets the row height and lays the rows out again.
- `fn select(&mut self, row: usize)`: Selects one row and scrolls it into view.
- `fn select_range(&mut self, rows: Range<usize>)`: Selects a range of rows (the first row only in single mode).
- `fn clear_selection(&mut self)`: Clears the selection.
- `fn scroll_to_row(&mut self, row: usize)`: Scrolls so a row is the first visible one (clamped).
- `fn set_kinetic(&mut self, settings: KineticSettings)`: Sets how the rows coast after a flick on a trackpad or touch screen.
- `fn kinetic_settings(&self) -> KineticSettings`: Returns how the rows coast after a flick.
- `fn model<M: ListModel>(&self) -> Option<&M>`: Returns the model.
- `fn model_mut<M: ListModel>(&mut self) -> Option<&mut M>`: Returns the model for modification, and schedules the list to read the changes it reports before the next frame.
- `fn apply_change(&mut self, change: ModelChange)`: Adjusts the selection and scroll position for a change to the model.
- `fn row_origin(&self, row: usize) -> Option<Point>`: Returns the point a row's rectangle starts at, in the list's own coordinates.

## `pushrod_widgets::progress_bar::ProgressBar`

- `fn max(&self) -> f64`: Returns the value at which the bar is full.
- `fn set_max(&mut self, max: f64)`: Sets the value at which the bar is full, and invalidates the widget.
- `fn get_value(&self) -> Option<f64>`: Returns the current value.
- `fn set_value(&mut self, value: Option<f64>)`: Sets the value, or makes the bar indeterminate with `None`, and invalidates the widget.
- `fn set_indeterminate(&mut self)`: Makes the bar indeterminate (busy).
- `fn is_indeterminate(&self) -> bool`: Returns whether the bar is indeterminate.
- `fn fraction(&self) -> Option<f64>`: Returns how full the bar is, clamped to the range `0.0` to `1.0`.
- `fn set_outline_mode(&mut self, outline: bool)`: Switches outline drawing mode.
- `fn is_outline_mode(&self) -> bool`: Returns whether the bar has outline mode of its own (`ProgressBar::set_outline_mode`).
- `fn is_animating(&self) -> bool`: Returns whether the bar is animating: indeterminate and not drawn in outline mode (its own or the engine's).
- `fn sweep_position(&self) -> f64`: Where the busy block is along its travel, from `0.0` (left) to `1.0` (right), going there and back over two `SWEEP`s.
