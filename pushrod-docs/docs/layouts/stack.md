---
sidebar_position: 5
title: Stack
description: The Stack layout puts a container's children in the same area and shows one at a time, for wizards, settings windows, and other pages.
---

# Stack

`Stack` in `pushrod::layout` puts a container's children in the same area and shows one of them at a time. Use it for the steps of a wizard, the pages of a settings window, or anything else that switches what one space shows. For pages behind a strip of tabs, use the [Tab View](../widgets/tab-view.md) widget.

Stacked layouts in Qt and GTK gave the idea. The names, look, and behavior are Pushrod's own.

## Pages

Every child of the container is a page, numbered from `0` in the order it was added. The first page shows until you choose another. Give the stack a container of its own: a child that is not meant to be a page would be hidden like one.

| Call | Effect |
|---|---|
| `Stack::new()` | Shows the first page, and is as large as the largest one. |
| `.size_to(StackSize::Current)` | Is as large as the page that shows instead. |
| `cache.set_current(container, index)` | Shows that page and hides the others. Returns `Ok(true)` if another page shows now, and `Ok(false)` if it already did. |
| `cache.current(container)` | The number of the page that shows, or `None` if the container has no stack or no pages. |

`set_current` returns an error if the container does not exist, has no `Stack` layout, or has no page with that number.

The hidden pages are not removed, so their text, selection, check marks, and scroll position are there when they show again. If the keyboard focus is on a page that is hidden by the switch, the focus is cleared.

The stack decides which children are hidden: a page you hide or show with `set_hidden` is put back before the next frame. To hide the whole stack, hide its container. A page added later is hidden before the next frame. Removing the page that shows brings up another one; removing a page before it does not change what shows. `remove_layout` leaves the pages as they are, hidden ones included.

## Size

| `StackSize` | The container asks for | Use it when |
|---|---|---|
| `Largest` (the default) | The largest width and the largest height of all the pages. | The surroundings should not move when the page changes, as in a wizard or a settings window. |
| `Current` | The size of the page that shows. | The pages differ a lot, and the surroundings should follow. |

Each page fills the container, inside its `LayoutParams::margin` and up to its maximum size. Its alignment and stretch are not used.

```mermaid
flowchart TD
    A["set_current(container, index)"] --> B["Hide the other pages"]
    B --> C["Emit PageChanged"]
    C --> D{"StackSize"}
    D -- Current --> E["Measure the page that shows; the surroundings follow"]
    D -- Largest --> F["The size stays the same"]
```

## Example

Three pages, and a line below them that stays put while the pages change:

```rust checked
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::geometry::{point, size};
use pushrod::layout::{Column, Stack};
use pushrod::root_widget::RootWidget;

fn main() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(400, 200))));

    let pages = cache.add_child(0, Box::new(RootWidget::new(size(0, 0))));
    let below = cache.add_child(0, Box::new(RootWidget::new(size(100, 20))));
    let steps: Vec<_> = [40, 90, 20]
        .into_iter()
        .map(|h| cache.add_child(pages, Box::new(RootWidget::new(size(200, h)))))
        .collect();

    cache
        .get_mut(pages)
        .unwrap()
        .set_layout(Box::new(Stack::new()));
    cache
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Column::new()));
    cache.draw_loop(&mut HeadlessBackend::new(size(400, 200)));

    assert_eq!(cache.current(pages), Some(0));
    assert_eq!(cache.set_current(pages, 2), Ok(true));
    cache.draw_loop(&mut HeadlessBackend::new(size(400, 200)));

    assert!(cache.get(steps[0]).unwrap().is_hidden());
    assert!(!cache.get(steps[2]).unwrap().is_hidden());
    assert_eq!(cache.get(below).unwrap().get_origin(), point(0, 90));
}
```

`cargo run -p pushrod-sdl2 --example wizard` shows a three step wizard built this way. **Next** and **Back** switch steps, what you typed stays, and the line at the bottom shows each `PageChanged` event.

## Form files

A form file cannot store a `Stack`; set it in code after the form is loaded.

## Engine event

`PageChanged { container, index }` is emitted when another page shows than before: `set_current` chose one, or the page that showed was removed. It is not emitted for the page a new stack shows first. Switching also arranges the container, so `LayoutChanged { container }` follows. See [Engine events](../events/engine-events.md) and [Layouts Overview](./layouts-overview.md).
