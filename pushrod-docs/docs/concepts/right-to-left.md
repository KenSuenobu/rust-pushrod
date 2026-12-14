---
sidebar_position: 16
title: Right-to-left layout
description: Mirror rows, forms, scroll bars, menus, and dialog buttons for Arabic, Hebrew, and other right-to-left languages.
---

# Right-to-left layout

Arabic and Hebrew are read from right to left, and so is a window built for them: labels sit to the right of their fields, rows start at the right, the vertical scroll bar is on the left, menus open leftward, and dialog buttons come in reverse order. Parley already shapes right-to-left text; a **`LayoutDirection`** turns the layout around it.

![Two copies of the same form. On the left, left to right: File and Edit menus at the left, a Name label left of its field holding Jane Doe, OK then Cancel at the lower right, and the scroll bar on the right. On the right, right to left: Edit and File at the right, the Name label right of its field, whose placeholder text ends at the right edge, Cancel then OK at the lower left, and the scroll bar on the left. LayoutDirection(rtl) is written in blue under it.](/img/screenshots/right-to-left.png)

The Showcase's **Right-to-left Layout** page draws the form above; its check box turns the whole window around.

:::tip[TL;DR]
Do nothing: the default, `LayoutDirection::FromLocale`, is right to left for an Arabic or Hebrew locale. Force it with `engine.set_layout_direction(LayoutDirection::Rtl)`, and keep media controls or a clock left to right with `widget.set_no_mirror(true)`.
:::

## Choosing the direction

| Direction | Means |
|---|---|
| `LayoutDirection::FromLocale` (default) | Right to left when the [locale](../guides/localization.md) is written right to left, left to right otherwise. |
| `LayoutDirection::Ltr` | Left to right, whatever the locale. |
| `LayoutDirection::Rtl` | Right to left, whatever the locale. |

Right-to-left locales are Arabic (`ar`), Hebrew (`he`, and the older `iw`), Persian (`fa`), Urdu (`ur`), Yiddish (`yi`), Pashto (`ps`), Sindhi (`sd`), Uyghur (`ug`), Dhivehi (`dv`), and Central Kurdish (`ckb`). A script in the tag decides when there is one: `az-Arab` is right to left, `sd-Deva` is not. `Locale::is_rtl` answers for any locale.

The engine has a direction for the whole window, and any widget can choose one for itself and its descendants. A widget that chooses none follows its parent.

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::layout::LayoutDirection;
use pushrod::root_widget::RootWidget;
use pushrod::widget::Widget;

fn build() -> Engine {
    let mut engine: Engine = Engine::new(size(640, 480), 60);

    // The whole window: right to left, whatever the locale.
    engine.set_layout_direction(LayoutDirection::Rtl);

    // One panel kept left to right, chosen before it is added...
    let mut player = RootWidget::new(size(200, 40));

    player.set_no_mirror(true);

    let player = engine.add_widget(player);

    assert!(!engine.widgets().get(player).unwrap().is_rtl());

    // ...or once it is in the tree.
    let form = engine.add_widget(RootWidget::new(size(300, 200)));

    engine
        .widgets()
        .set_widget_direction(form, Some(LayoutDirection::Ltr))
        .expect("the form exists");

    engine
}
```

From a callback, call `ui.set_layout_direction(...)`. `Widget::set_layout_direction` sets a widget's own direction before it is added; `WidgetCache::set_widget_direction` changes it afterward, and also resolves, lays out, and repaints the descendants.

## What is mirrored

| What | Left to right | Right to left |
|---|---|---|
| [Row](../layouts/row-and-column.md) | First child at the left | First child at the right |
| [Form Layout](../layouts/form-layout.md) | Labels left of their fields | Labels right of their fields |
| `Align::Leading` / `Align::Trailing` (also named `Start` / `End`) | Left / right of the slot | Right / left of the slot |
| `TextJustify::Leading` / `Trailing` (also named `Left` / `Right`) | Text starts at the left | Text starts at the right |
| List view, table view, and scrolling container | Vertical scroll bar on the right | Vertical scroll bar on the left |
| Menu bar | Titles from the left; menus open under their title, to the right | Titles from the right; menus line up with their title's right edge |
| Submenus | Open to the right; Right opens, Left closes | Open to the left; Left opens, Right closes |
| Alert buttons | OK then Cancel, at the lower right; icon at the left | Cancel then OK, at the lower left; icon at the right |
| Slider (horizontal) | Values increase rightward; Right raises | Values increase leftward; Left raises (vertical sliders are not mirrored) |
| Text field | Text and placeholder start at the left; label at the left | Short text ends at the right; label at the right |
| Expander | Triangle at the left, pointing right | Triangle at the right, pointing left |

**Not mirrored:** the digits of numbers, clocks, images, the shape of a check mark, and anything marked `no_mirror`. A horizontal scroll bar keeps its direction, and a table view keeps its column order; only its scroll bar moves to the left.

`Align::Leading` and `TextJustify::Leading` are the names to use in new code. The old names `Align::Start` and `TextJustify::Left` mean exactly the same, so existing code is mirrored too.

## How it works

The cache resolves each widget's direction once, when it is added and whenever a direction or the locale changes. A widget reads the result with `is_rtl()` while painting and handling events. Mirroring happens in one place:

```mermaid
flowchart TD
    A["set_layout_direction, set_widget_direction, or set_locale"] --> B["Resolve every widget: its own direction,<br/>else its parent's, else the engine's"]
    B --> C{"Did a widget turn around?"}
    C -- no --> Z["Nothing else happens"]
    C -- yes --> D["Widget::layout_direction_changed"]
    D --> E["Repaint it; lay it out again; arrange its parts"]
    E --> F["Emit LayoutDirectionChanged for the top of each subtree"]
    F --> G["Next frame: each Layout::arrange result is flipped<br/>horizontally in a right-to-left container"]
    G --> H["Leading text is aligned to the right while the widget paints"]
```

- **Layouts are written once.** `Layout::arrange` always works left to right. In a right-to-left container the cache flips each rectangle inside the container (`layout::direction::mirror`). A layout that must not be flipped returns `false` from `Layout::mirrors`.
- **Composites opt in.** A composite whose parts read left to right returns `true` from `Composite::mirrors_parts`, and the cache flips the rectangles `layout_parts` returns. The list view, the scrolling container, the alert, and the menu bar do; a composite whose parts are dragged sideways (the split view) does not.
- **Containers without a layout keep absolute positions.** Children placed with `at(x, y)` stay where the application put them; use a layout to have them mirrored.

## Writing a widget that mirrors

Read `self.is_rtl()` while painting and handling events, and swap what depends on the side: where a triangle points, which arrow key raises a value. Override `layout_direction_changed` if the widget keeps positions made from its direction. Text drawn with `TextJustify::Leading` is placed for you.

```rust checked
use pushrod::geometry::{Rect, point, size};
use pushrod::layout::direction::mirror;
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore};

/// A bar with a marker at its leading end.
#[derive(Debug)]
struct Marker {
    core: WidgetCore,
}

impl Widget for Marker {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        let width = self.get_size().w;
        // Drawn left to right, then mirrored when right to left.
        let mut marker = Rect::new(2, 2, 8, 8);

        if self.is_rtl() {
            marker = mirror(marker, width);
        }

        p.fill_rect(marker, pushrod::color::Color::BLACK);
    }
}

fn marker() -> Marker {
    Marker {
        core: WidgetCore::new(point(0, 0), size(100, 12)),
    }
}
```

## Engine event

`LayoutDirectionChanged { widget, rtl }` is emitted once for the top of each subtree that turned around: `widget` is `0` (the root) when the whole window did. It follows `LocaleChanged` when a new locale turns a `FromLocale` window around. See [Engine events](../events/engine-events.md).

## Trying it

In the Showcase, open **Layouts → Right-to-left Layout**:

1. **Compare the two forms.** The right one is the left one with `set_widget_direction(form, Some(LayoutDirection::Rtl))`.
2. **Click *File* in the right form's menu bar**: the menu opens under its title, right edges lined up. **Point at *Recent***: its submenu opens to the left. With the keyboard, **Left** opens a submenu and **Right** closes it.
3. **Type into the right form's field**: the text ends at the right edge.
4. **Tick *Turn the whole window right to left***: the page list moves to the right, and the event log shows `LayoutDirectionChanged`. Untick it, or leave the page, to turn it back.
