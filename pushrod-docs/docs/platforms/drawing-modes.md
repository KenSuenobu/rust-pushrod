---
sidebar_position: 3
title: Drawing modes
description: Live or outline feedback while moving and resizing, and Auto, which picks one from the measured frame time, for slow GPUs, software renderers, and vintage machines.
---

# Drawing modes

Moving or resizing something (a dragged item, a split divider, a table column, a slider knob) normally repaints the content at every position. On a slow GPU, a software renderer, or a vintage machine that is too slow and looks jerky. The **drawing mode** (`DrawingMode`, module `pushrod::drawing_mode`) chooses what happens instead:

| Mode | While dragging | On release |
|---|---|---|
| `Live` (the default) | The content follows the pointer and is repainted at every position. | Nothing more. |
| `Outline` | Only a dotted outline moves, drawn over every layer as the frame is composed. Nothing is repainted. | The content moves or resizes once, and is repainted once. |
| `Auto` | `Live` while frames are fast, `Outline` while they are slow. | As the mode in effect. |

**Live mode: the dragged panel repaints at every position**

![Live mode: three steps of dragging a panel; it repaints at each position](https://raw.githubusercontent.com/KenSuenobu/rust-pushrod/f5002a5f6c03ed474e73eba616bd94b41152db68/docs/mockups/10.1-1.png)

**Outline mode: only an outline moves; the panel repaints once on release**

![Outline mode: a dotted outline follows the pointer while the panel stays put, and the panel moves once on release](https://raw.githubusercontent.com/KenSuenobu/rust-pushrod/f5002a5f6c03ed474e73eba616bd94b41152db68/docs/mockups/10.1-2.png)

## Choosing a mode

Set it for the whole window at startup with `engine.set_drawing_mode(mode)`, or at any time from a callback with `ui.set_drawing_mode(mode)`, for example from a preferences check box:

```rust checked title="src/preferences.rs"
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::event::Event;
use pushrod::widget::WidgetId;

/// Starts in Auto, and lets a check box force outline dragging.
pub fn drawing_mode_preference(engine: &mut Engine, outline_box: WidgetId) {
    engine.set_drawing_mode(DrawingMode::Auto);

    engine.on_event(move |_state, ui, event| {
        if let Event::Toggled { id, checked } = event
            && *id == outline_box
        {
            ui.set_drawing_mode(if *checked {
                DrawingMode::Outline
            } else {
                DrawingMode::Auto
            });
        }
    });
}
```

`drawing_mode()` reads the setting back. A change takes effect with the next interaction: **an interaction already in progress finishes in the mode it started in**.

A single widget can have a mode of its own, whatever the engine's: `widget.set_drawing_mode(Some(DrawingMode::Outline))`, and `None` to follow the engine again. The split view and progress bar also keep their `set_outline_mode(bool)` for this.

```mermaid
stateDiagram-v2
    [*] --> Live
    Live --> Outline: set_drawing_mode(Outline)
    Outline --> Live: set_drawing_mode(Live)
    Live --> Auto: set_drawing_mode(Auto)
    state Auto {
        [*] --> AutoLive
        AutoLive --> AutoOutline: average frame time above the threshold
        AutoOutline --> AutoLive: average frame time below half the threshold
    }
```

## What follows the mode

| Interaction | Live | Outline |
|---|---|---|
| A widget dragged with a `DragController` | `DragUpdated` at every move; the widget moves itself | `DragOutline` at every move, and the engine shows a dotted outline of the widget at its new place; one `DragUpdated` on release |
| [Split view](../widgets/split-view.md) divider | The panes resize at every move, `ValueChanged` each time | A line follows the pointer; the panes resize, and `ValueChanged` is sent, once on release |
| [Table view](../widgets/table-view.md) column edge | The column resizes at every move | A dotted outline of the column at its new width; the column resizes once on release |
| [Slider](../widgets/slider.md) knob, [scroll bar](../widgets/scroll-bar.md) thumb | `ValueChanged` at every move | The knob or thumb still moves, but `ValueChanged` (and so the scrolled content, or whatever depends on it) waits for the release |
| Busy [progress bar](../widgets/progress-bar.md) | The block sweeps | Static stripes, no ticks |

The `Moved` and `Resized` that a moved or resized widget causes therefore come continuously in live mode, and once on release in outline mode.

### Dragging with a `DragController`

A widget that moves itself on `DragUpdated` gets outline dragging for free: in outline mode `DragController` reports `DragOutline` instead while the pointer moves, and one `DragUpdated` with the final offset on release, just before `DragEnded`. The outline is the widget's own bounds moved by the drag. A resize handle overrides `Widget::drag_outline(offset, ctx)` to return the resized bounds instead (or `None` for no outline):

```rust checked title="src/handle.rs"
use pushrod::controllers::{ControllerEvent, DragController};
use pushrod::event::{EventCtx, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::paint::{self, Painter};
use pushrod::widget::{Widget, WidgetCore};

/// A panel that is dragged around its parent.
pub struct Movable {
    core: WidgetCore,
    home: Point,
}

impl Movable {
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(20, 20), size(60, 40));

        core.add_controller(DragController::new());
        Self { core, home: point(20, 20) }
    }
}

impl Default for Movable {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Movable {
    fn core(&self) -> &WidgetCore { &self.core }
    fn core_mut(&mut self) -> &mut WidgetCore { &mut self.core }
    fn paint(&self, p: &mut dyn Painter) { paint::fill(p, self.get_color()); }

    fn on_controller_event(&mut self, event: &ControllerEvent, _ctx: &mut EventCtx) -> Propagation {
        match event {
            ControllerEvent::DragStarted { .. } => self.home = self.get_origin(),
            // Live: at every move.  Outline: once, on release.
            ControllerEvent::DragUpdated { offset, .. } => {
                self.set_origin(point(self.home.x + offset.x, self.home.y + offset.y));
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// The outline keeps the panel's width but is twice as tall, as an example.
    fn drag_outline(&self, offset: Point, ctx: &EventCtx) -> Option<Rect> {
        let area = self.get_size();

        Some(Rect::new(ctx.origin().x + offset.x, ctx.origin().y + offset.y, area.w, area.h * 2))
    }
}
```

### Widgets of your own

A widget that drags without a controller reads the mode when the interaction starts, with `self.effective_drawing_mode(ctx)` (its own mode or the engine's, with `Auto` resolved), keeps it until the release, and in outline mode calls `ctx.show_drag_outline(rect)` (window coordinates) instead of moving. The engine hides the outline when the mouse button is released; `ctx.hide_drag_outline()` hides it sooner. A widget whose look depends on the mode, such as the progress bar, overrides `Widget::drawing_mode_changed(state)`; `state.effective_for(self.drawing_mode())` gives the mode in effect for it.

## Auto

`Auto` measures how long each drawn frame takes to compose and present, averaged over the last eight frames. It switches to outline when the average goes above the threshold (50 ms, that is 20 frames per second, unless changed with `engine.set_drawing_mode_threshold(duration)`), and back to live only when it drops below half of it, so it does not flicker near the threshold. It judges nothing until eight frames have been measured, so one slow first frame does not switch it, and it does not measure the cheap frames drawn while a drag in outline mode is held. `engine.widgets().record_frame_time(duration)` feeds a frame time by hand, for testing Auto headless.

## Events

| Event | When | Callback |
|---|---|---|
| `EngineEvent::DrawingModeChanged { old, new, reason }` | The application changed the setting (`reason: Application`; `old` and `new` are the settings), or `Auto` switched (`reason: Auto`; `old` and `new` are `Live` and `Outline`) | `on_engine_event(..)`, and widgets with the `ENGINE` mask |
| `Moved / Resized { id }` | Live: continuously; Outline: once on release | `on_event(..)` |

Applications use `DrawingModeChanged` to respond, for example to turn off their own animations or show an indicator. See [Engine events](../events/engine-events.md).

## Slow hardware

On slow hardware, call `engine.set_drawing_mode(DrawingMode::Auto)` at startup: fast machines keep live feedback, and slow ones switch to outline by themselves. To always use outline, as on classic systems, choose `DrawingMode::Outline`. Pushrod's other rules still hold in every mode: widgets are repainted into their cached textures only when invalidated, and frames are composed by copying those textures, so the outline costs one composed frame per move and no repainting. See also [Drawing](../concepts/drawing.md#slow-hardware).

## Notes

- The outline is two dotted one-pixel rings, one just inside the other, drawn in black over everything else in the frame. It is not inverted: no backend can invert the frame yet.
- `Engine::drawing_mode()`, `set_drawing_mode()`, `drawing_mode_threshold()` and `set_drawing_mode_threshold()`; `Ui::drawing_mode()` and `set_drawing_mode()`; `Widget::drawing_mode()`, `set_drawing_mode()`, `effective_drawing_mode()`, `drawing_mode_changed()` and `drag_outline()`; `EventCtx::drawing_mode()`, `drawing_mode_for()`, `show_drag_outline()` and `hide_drag_outline()`. The rustdoc of `pushrod::drawing_mode` has the details.
- In [The Pushrod Showcase](../guides/showcase.md), the **Split View** page has an *Outline dragging everywhere* check box that switches the engine's mode at run time; the event log shows `DrawingModeChanged`.
