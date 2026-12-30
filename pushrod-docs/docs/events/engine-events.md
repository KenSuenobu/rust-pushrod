---
sidebar_position: 2
title: Engine events
description: How Pushrod tells your application about the internal actions it performs.
---

# Engine events

Pushrod changes things on its own: it changes event masks, adds widgets, and (as the library grows) moves focus, opens dialogs, and switches drawing modes. Every one of these **internal actions** emits an **engine event**, `Event::Engine(EngineEvent)`, so an application can keep a status line, a log, or a custom widget in sync.

```mermaid
flowchart TD
    A["Internal action<br/>(for example engine.set_event_mask(..))"] -- completes --> B["Engine(EventMaskChanged { scope, old, new })"]
    B -- "broadcast (after the action, never re-entrant)" --> C["Widgets with ENGINE in their mask<br/>(optionally filtered by kind)"]
    B --> D["engine.on_engine_event(|state, ui, event| ..)"]
    B --> E["engine.on_event(..)"]
```

## When they are delivered

- **After the action completes.** The event describes something that already happened. Callbacks see the new state.
- **Never re-entrant.** An engine event never triggers an internal action by itself, and the events a widget emits in response to one are not broadcast again, so engine events cannot loop. (A callback that *itself* calls an action, such as `ui.set_event_mask(..)`, causes that action's own event, once.)
- **Queued until the next dispatch.** Actions made outside a callback (for example while building the window) are delivered with the next event the run loop processes.

## Events

| Event | Fires when |
|---|---|
| `EventMaskChanged { scope, old, new }` | The run-loop mask or a widget's mask changes to a different value. `scope` is `MaskScope::RunLoop` or `MaskScope::Widget(id)`. |
| `WidgetAdded { id, parent }` | A widget is added to the window. Not sent for the root widget the engine creates. |
| `WidgetRemoved { id, parent }` | A widget was removed with `remove`, or a [composite](../guides/composite-widgets.md) part with `remove_part`. Sent for each widget in the removed subtree, parents first, each followed by `Event::Removed { id }`; the ID is never reused. See [Edit the widget tree at run time](../concepts/edit-the-widget-tree-at-run-time.md). |
| `WidgetReparented { id, old_parent, new_parent }` | A widget was moved, with its descendants, to a new parent with `reparent`. |
| `WidgetRestacked { id, parent, old_index, new_index }` | A widget moved to a new place among its siblings with `set_stacking_index`. Index `0` draws first (bottom-most). |
| `PartsArranged { id, placed }` | A [composite](../guides/composite-widgets.md) laid its parts out, after it was built, a part was added, inserted, or removed, or it asked with `request_arrange_parts` (a [scroll bar](../widgets/scroll-bar.md) moving its thumb). `placed` is how many parts it placed. |
| `LayoutChanged { container }` | A container's [layout](../layouts/layouts-overview.md) arranged its children before a frame. Sent once for each container arranged. |
| `AnchorsApplied { container, children }` | A resized container without a layout moved or resized `children` of its children according to their [anchors](../concepts/autoresizing.md). Sent once for each container, before a frame. |
| `PageChanged { container, index }` | A container with a [Stack](../layouts/stack.md) layout shows another page than before: `set_current` chose one, or the page that showed was removed. |
| `EventBroadcast { kind, recipients }` | An event was [broadcast](../concepts/broadcast-events-to-all-interested-widgets.md) to every interested widget. `recipients` is how many received it. |
| `CustomEventDropped { target }` | A [custom event](./custom-events.md) was discarded because the per-frame limit was reached. |
| `FontLoaded { font_name, font_size }` | A font family was loaded, the first time text was drawn with it; `font_name` is the family name. See [Text and fonts](../concepts/text-and-fonts.md) and [GPU text](../concepts/gpu-text.md). |
| `GlyphAtlasPageAdded { pages }` | A glyph atlas texture was created. `pages` is how many exist now. |
| `FocusChanged { old, new }` | The keyboard focus moved, by click, Tab, arrow key, or `set_focus`. `old` and `new` are widget IDs, or `None`. See [Keyboard and focus](../guides/keyboard-and-focus.md). |
| `ActionTriggered { id, cancel }` | Return or Escape activated a form's default (`cancel` is `false`) or cancel (`true`) widget. |
| `ModalOpened { root }` | A [modal dialog](../forms/modal-dialogs.md) opened with `open_modal`; only its subtree receives input now. |
| `DialogDismissRequested { id }` | A `DISMISSES_DIALOG` widget was clicked or activated. Inside the top modal dialog it closes the dialog; elsewhere it changes nothing. |
| `ModalClosed { root, dismissed_by }` | A modal dialog closed because `dismissed_by` was chosen. Its root is hidden again and its `open_modal` callback has run. |
| `FileChooserOpened { id }` | A [file chooser](../widgets/file-chooser.md) opened, Pushrod's own or the operating system's. `id` is the root of Pushrod's chooser, which stays hidden while a native dialog is shown. |
| `FileChooserClosed { id }` | A file chooser closed, because a file was chosen or the user cancelled. Its completion closure has run, so the chooser `id` is usually gone from the window. |
| `TrayUpdated { shown }` | The run loop gave the [tray icon](../guides/tray-and-notifications.md) to the backend: when `set_tray` set it, and after each change to its icon, tooltip or menu. `shown` is `false` on a backend or desktop without a tray. |
| `TrayRemoved` | `remove_tray` took the tray icon out of the system tray. |
| `TrayClicked { button }` | The tray icon was clicked, on a backend that reports clicks on it (SDL3 3.4 reports none). A chosen menu item follows as its action's own `Triggered`. |
| `TrayDoubleClicked` | The tray icon was double-clicked, on a backend that reports it. |
| `WindowVisibilityChanged { visible }` | `set_window_visible` hid or showed the window; a hidden window's application keeps running, reached through its tray icon. |
| `NotificationSent { id }` | A notification from [`ui.notify`](../guides/tray-and-notifications.md) went to the operating system, which draws it outside the window. One shown as a toast emits the toast's events instead. |
| `NotificationActivated { id, action }` | The user clicked a system notification (`action` is `None`) or one of its buttons (`action` is the button's action, which has been triggered). The window has been raised. |
| `MenuOpened { id, owner }` | A [menu](../widgets/menu-bar-and-menus.md) or other pop-up opened with `open_popup`, `open_modal_popup`, or `open_passive_popup`. It is drawn above every other widget and receives the keys, unless it is passive. `owner` is the widget that opened it (a menu bar, or the menu a submenu belongs to). |
| `MenuClosed { id }` | A menu or other pop-up closed and is hidden again: an item was chosen, Escape was pressed, the mouse was pressed outside it (not for a modal pop-up), its owner was hidden, or `close_popup` was called. |
| `PropertyChanged { id, name }` | A widget's property was changed by name with `set_widget_property`, or by a [property binding](./property-bindings.md), and the value really changed. See [Property introspection](../forms/property-introspection.md). |
| `TimerFired { id, repeat }` | A timer's callback ran. See [Timers and idle callbacks](../concepts/timers-and-idle-callbacks.md). |
| `TimerCancelled { id }` | A waiting timer was cancelled with `cancel_timer`. |
| `AnimationTicked { recipients, elapsed }` | `Tick` was delivered to the `recipients` widgets that asked for animation. |
| `AnimationStarted { animation, id, property }` | An animation started changing widget `id`'s `property`. See [Animation](../concepts/animation.md). |
| `AnimationFinished { animation, id, property, cancelled }` | An animation ended: it reached its target (`cancelled: false`), or was cancelled, replaced by a new animation of the same property, or lost its widget (`cancelled: true`). Also sent when reduced motion finishes it at once. |
| `IdleRan { callbacks }` | The idle callbacks ran because no events were waiting. |
| `ScaleFactorChanged { old_percent, new_percent }` | The window's scale factor changed (it moved to a display with another pixel density, or opened on a high-DPI one), and every widget was invalidated to repaint at the new resolution. `100` is 1x, `200` is 2x. See [Window resize and high-DPI rendering](../concepts/window-resize-and-high-dpi-rendering.md). |
| `MinimumWindowSizeChanged { size }` | The root layout's minimum size changed and was given to the backend as the window's minimum size. |
| `CompositionStarted { id }` | An input method began composing text for the focused widget `id`. See [Text input and IME](../guides/text-input-and-ime.md). |
| `CompositionUpdated { id, text, cursor }` | The composition text of `id` changed; `cursor` is the input method's `(start, length)` inside `text`, in characters. |
| `CompositionEnded { id, committed }` | The composition ended: `committed` is `true` when the final text arrived as `TextEntered`, `false` when it was cancelled (the focus moved, or something other than the commit followed an empty composition). |
| `MnemonicActivated { id, key }` | A mnemonic key (Alt plus an underlined letter) activated the widget `id`. See [Keyboard mnemonics](../concepts/keyboard-mnemonics.md). |
| `MnemonicConflict { key, ids }` | Debug builds only: two or more widgets in the active form declare the mnemonic `key`; the lowest ID wins. |
| `AccessibilityChanged { active }` | Assistive technology (a screen reader) started (`true`) or stopped (`false`) using the window; the accessibility tree is built only while active. See [Accessibility](../concepts/accessibility.md). |
| `AccessActionPerformed { id, action }` | An accessibility action (`Click`, `Focus`, `SetValue`, `SetText`) was performed on the widget `id`. |
| `FormLoaded { form, root, widgets }` | A form was loaded with `Engine::load_form`; `root` is the widget made from the form's root object and `widgets` is how many widgets it created. See [Loading forms](../forms/loading-forms.md). |
| `FormActionBound { form, widget, action }` | Loading a form bound the widget's `action` name to a registered action. See [Bind actions by name](../forms/bind-actions-by-name-from-form-files.md). |
| `FormActionUnbound { form, name }` | Loading a form found an `action` name no registered action has; sent once per name. |
| `ResourcesLoaded { sets }` | Resource sets were given to the engine with `Engine::set_resources`. See [Resources](../forms/resources.md). |
| `ResourcesFreed { sets }` | The engine's resource sets were replaced or cleared. |
| `ActionAdded { action }` | An [action](./actions-and-keyboard-shortcuts.md) was registered with `add_action`. |
| `ActionChanged { action }` | An action's enabled state, checked state, or label changed, and its bound controls were updated. |
| `ActionInvoked { action }` | An action was triggered by a bound control, its shortcut, or `trigger_action`. |
| `UndoStackChanged { can_undo, can_redo }` | The undo stack changed. See [Undo and redo](../concepts/undo-and-redo-command-stack.md). |
| `CommandUndone { description }` / `CommandRedone { description }` | A command was undone or redone. |
| `DragStarted { source }` | A [drag](./drag-and-drop-within-the-application.md) began from `source`. |
| `DragMoved { source, position, target }` | The pointer moved during a drag; `target` is the accepting target under it, if any. |
| `DragEnded { source, target, dropped }` | A drag ended; `dropped` is `true` when a target accepted the payload. |
| `FilesDropped { target, count }` | Files were dropped on the window from the OS; `target` is the accepting widget, if any. |
| `FilesHovered { target }` | Files dragged from the OS moved over another drop target; `target` is `None` when there is none, the drag left, or the files were dropped. SDL3 only. |
| `RenderReset { device }` | The GPU lost what was drawn, and every widget was invalidated to repaint on the next frame. `device` is `false` when only the contents of textures were lost, and `true` when the GPU device was reset and every texture is gone; the backend has already rebuilt its own. See [GPU resets](../platforms/backends.md#gpu-resets). |
| `LayersChanged { own, merged }` | A visible widget moved from one texture to another: it now paints into an ancestor's texture, or got a texture of its own back. `own` and `merged` count the visible widgets of each kind. See [Layers and invalidation](../concepts/layers-and-invalidation.md). |
| `TextureEvicted { id, bytes }` | The texture of widget `id`, which was not drawn on that frame, was freed to keep within the texture memory budget. It is repainted when it is next shown. |
| `PartialRedraw { area }` | A frame was redrawn only in `area` (logical window coordinates): the backend kept the rest of the last frame, and only the cached textures that intersect `area` were copied. Not emitted for a full redraw. See [Dirty-rectangle redraw](../concepts/dirty-rectangle-redraw.md). |
| `WidgetRendered { id }` | Widget `id` and its descendants were rendered to an image with `Engine::render_to_image`. See [Rendering widgets to images](../guides/rendering-to-images.md). |
| `Started { callbacks }` | The `on_start` callbacks ran, once, before the first frame. See [Application lifecycle](../concepts/application-lifecycle.md). |
| `CloseVetoed` | An `on_close_request` callback answered `CloseDecision::Stay`, so the window stays open. |
| `WindowOpened` | This engine's window opened in an application, after `Started` and before its first frame. See [Multiple windows](../concepts/multiple-windows.md). |
| `WindowClosed` | This engine's window closed. It is the last event the engine delivers. |
| `StateSaved { path, widgets }` | The window and layout state was written to `path`, with `widgets` named widgets, on close or by `save_state`. See [Remembering window and layout state](../guides/remembering-state.md). |
| `StateRestored { path, widgets, window }` | Remembered state was read from `path` and given back to `widgets` named widgets (and the window, when `window` is `true`), at start, after a form loaded, or by `restore_state`. Not sent before the first save. |
| `PointerShapeChanged { shape }` | The pointer's shape changed. See [Pointer shapes](./pointer-shapes.md). |
| `PointerVisibilityChanged { visible }` | The pointer was hidden because text was typed into a text field, or shown again when the mouse moved. |
| `PointerStyleChanged { style }` | `set_pointer_style` switched between Pushrod's pointer set and the system pointers. |
| `BusyChanged { scope, busy }` | `set_busy` or `set_busy_subtree` made the window (`scope: None`) or a subtree busy or idle. |
| `ValidationChanged { id, valid, message }` | A field of a validated form became valid or invalid, or its message changed; `message` is empty when valid. See [Form validation](../concepts/validation.md). |
| `ValidationFailed { count }` | Submitting a validated form (its default button, or `validate_form`) found `count` invalid fields; the form stays open. |
| `LocaleChanged { old, new }` | The user interface's locale changed from the tag `old` to `new` (such as `en-US` to `de-DE`): detected from the operating system as the run loop started, or set with `set_locale`. Every widget was told and repainted, so numbers, dates and Pushrod's own text follow. See [Localization](../guides/localization.md). |
| `StringChanged { key }` | One of Pushrod's own strings (such as `pushrod.cancel`) was replaced or restored with `set_string`, or by loading or freeing a resource set, and every widget was repainted. |
| `LayoutDirectionChanged { widget, rtl }` | A widget and the descendants that follow it turned around, between left to right and right to left: the application called `set_layout_direction` or `set_widget_direction`, or the locale changed under a `FromLocale` direction. They were laid out again, mirrored, and repainted. Emitted once for the top of each subtree that turned around; `widget` is `0` when the whole window did. See [Right-to-left layout](../concepts/right-to-left.md). |
| `ReducedMotionChanged { reduced }` | Reduced motion was turned on or off with `set_reduced_motion`, or by the operating system's preference (see [System preferences](../guides/system-preferences.md)). While it is on, animations finish at once and scrolling never coasts after a flick. See [Animation](../concepts/animation.md#reduced-motion) and [Gestures](./gestures.md#reduced-motion). |
| `PreferencesChanged { changed, preferences }` | The operating system's display preferences changed (high contrast, reduced motion, text size, or dark appearance), as the backend reported them or `set_system_preferences` set them. `changed` names the preferences that changed and `preferences` is the whole new reading. Sent whether or not the application follows them; the followed ones are already applied. See [System preferences](../guides/system-preferences.md). |
| `DrawingModeChanged { old, new, reason }` | The drawing mode changed. `reason: Application` when the application called `set_drawing_mode` (`old` and `new` are the settings: `Live`, `Outline` or `Auto`); `reason: Auto` when `Auto` switched between `Live` and `Outline` because frames got slower or faster. Widgets with the `ENGINE` mask hear it too. See [Drawing modes](../platforms/drawing-modes.md). |
| `TooltipShown { id }` | A [tooltip](../widgets/tooltip.md) appeared: the pointer rested on widget `id` for the tooltip delay. |
| `TooltipHidden { id }` | The tooltip of widget `id` was hidden: the pointer moved, a button or key was pressed, or the widget changed or went away. |
| `DesignModeChanged { root }` | [Design mode](../forms/design-mode-hooks-for-chassis.md) started on the form whose root is `root`, changed its settings, or ended (`root: None`). |
| `DesignSelectionChanged { selection }` | The design mode selection changed: the user pressed a widget of the designed form, or the application called `set_design_selection`. |
| `DesignChanged { id, kind }` | A `DesignEdit` was applied to the widget `id`, by the pointer in design mode, by the application, or by an undo or redo. `kind` is `Moved`, `Resized`, `Reparented`, `Restacked`, `Property`, `Layout`, or `LayoutParams`. |
| `DesignActivated { id }` | The user double-clicked the widget `id` of the designed form in design mode, without dragging it. A designer opens its code. |
| `TouchRecognized { target, gesture }` | The engine decided what a touch on a touch screen is, once per touch: `Tap` (also delivered as a left click), `Drag` (one finger moved, so the widget under it scrolls instead of selecting), or `MultiFinger` (a pinch, rotation, or two-finger pan). `target` is the widget the touches go to. See [Gestures](./gestures.md). |
| `BindingAdded { binding, source, target }` / `BindingRemoved { binding }` | A [property binding](./property-bindings.md) from a property of the widget `source` to one of `target` was made, or taken out (also when either widget was removed). |
| `CallbackDisconnected { callback }` / `CallbackBlocked { callback }` / `CallbackUnblocked { callback }` | A [callback](./callback-handles.md) was removed, silenced, or let run again. |
| `EventFilterAdded { filter, target }` / `EventFilterRemoved { filter }` | An [event filter](./event-filters.md) was installed, or removed (also when the widget it watched was removed). |
| `EventFiltered { filter, target, kind }` | An [event filter](./event-filters.md) swallowed an input event of `kind` meant for the widget `target`. `filter` is `DESIGN_FILTER` when [design mode](../forms/design-mode-hooks-for-chassis.md) swallowed it. |
| `Error { error }` | Something failed while the loop was running (a font would not load, a texture could not be created). The loop keeps going. See [Errors](../guides/creating-an-application.md#errors). |

More variants are added by the features that need them (windows, drawing modes, ...). `EngineEvent` is `#[non_exhaustive]`, so always include a `_` arm when you `match` on it.

## Receiving engine events

| Way | Receives | Notes |
|---|---|---|
| `engine.on_engine_event(f)` | Every engine event | `FnMut(&mut S, &mut Ui, &EngineEvent)` |
| `engine.on_engine_event_filtered(&kinds, f)` | Only the listed `EngineEventKind`s | Same signature. |
| `engine.on_event(f)` | Every event, including `Event::Engine(..)` | Runs after the engine-event callbacks. |
| A widget | Events in `handle_event` | The widget's mask must include `EventMask::ENGINE`. |
| `engine.next_event(..)` | Every event, in order | Event-loop style; widgets are still notified first. |

A widget receives an engine event only when **both** the run-loop mask and its own mask include `EventMask::ENGINE`. Callbacks always receive engine events. To receive only some kinds in a widget, call `engine.widgets().set_engine_filter(id, Some(vec![EngineEventKind::WidgetAdded]))`; pass `None` to remove the filter.

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EngineEventKind, EventMask, MaskScope};
use pushrod::geometry::size;

fn main() {
    let mut engine: Engine<Vec<String>> = Engine::new(size(320, 200), 60);

    // A log of every mask change, as a status line would show it.
    engine.on_engine_event_filtered(&[EngineEventKind::EventMaskChanged], |log, _ui, event| {
        if let EngineEvent::EventMaskChanged { scope, new, .. } = event {
            let who = match scope {
                MaskScope::RunLoop => String::from("window"),
                MaskScope::Widget(id) => format!("widget {}", id),
                _ => String::from("another scope"),
            };

            log.push(format!("{} now handles {:?}", who, new));
        }
    });

    engine.set_event_mask(EventMask::KEYBOARD | EventMask::ENGINE);
}
```

## For contributors

Any change that adds an internal action **must** add its `EngineEvent` variant (and `EngineEventKind`), document when it fires, emit it after the action completes, and add a test. The pull request template's checklist asks for it.
