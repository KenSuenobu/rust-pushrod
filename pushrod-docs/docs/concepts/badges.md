---
sidebar_position: 16
title: Badges
description: A count, dot, or short word on a button, tab, or list row, for unread counts and "something new here" markers.
---

# Badges

A **badge** is a small marker on the control that leads somewhere: an unread count on a toolbar button, a dot on a tab with something new, a count at the end of a list row. `Badge` (module `pushrod::paint`) says what to show, and `paint::badge` draws it, so every control's badge looks the same: a small flat box with square corners, in the text color, with inverted text.

![The Badges tile of the showcase: counts on two image buttons (3, and 99+ for 240), a dot on the Drafts tab, and counts on list rows, white on the selected row](/img/screenshots/badges.png)

## The three kinds

| Badge | Shows | Hidden when |
|---|---|---|
| `Badge::Count(n)` | The number; above 99 it reads `99+`. | `n` is `0`. |
| `Badge::Dot` | A small square with no text. | Never. |
| `Badge::Text(s)` | A short word, such as `New`. | `s` is empty. |

`Badge::label(max)` returns the text a badge shows, with counts above `max` capped. The controls below use `Badge::MAX` (99).

## Putting one on a control

| Control | How |
|---|---|
| `ImageButton` | `ImageButton::badge(badge)` when building, or `set_badge(Option<Badge>)` later. |
| `Button` (and so a tab) | `Button::badge(badge)`, or `set_badge(Option<Badge>)`. |
| `TabView` | `TabView::set_page_badge(cache, view, index, Option<Badge>)` puts it on a page's tab. |
| `ListView` row | `RowStyle::with_badge(badge)` in the `row_style` callback. |

A badge on a button or tab sits on its top-right corner (the top-left corner in a right-to-left window). On a list row it is right-aligned and centered vertically, left of the arrow if the row has one, and the row's text is cut short before it. On a selected row it is drawn inverted (white, with black text), so it stays visible on the black selection. `set_badge` invalidates the control only when the badge changed, and passing `None` removes it.

```rust checked title="src/mail.rs"
use pushrod::paint::Badge;
use pushrod_widgets::image_button::{ImageButton, ImagePosition};
use pushrod_widgets::list_view::{ListView, RowStyle, VecModel};

/// A fictional mail toolbar button with three unread messages.
pub fn inbox_button() -> ImageButton {
    ImageButton::new("assets/inbox.png", "")
        .size(50, 40)
        .position(ImagePosition::Only)
        .badge(Badge::Count(3))
}

/// A folder list with a count on the first folder; the count of `0` on the last is hidden.
pub fn folders() -> ListView {
    ListView::new(VecModel::new(["Inbox", "Updates", "Archive"])).row_style(|row| match row {
        0 => RowStyle::default().with_badge(Badge::Count(12)),
        2 => RowStyle::default().with_badge(Badge::Count(0)),
        _ => RowStyle::default(),
    })
}
```

A tab's badge is set through the view, after the view is in the window:

```rust checked title="src/tabs.rs"
use pushrod::cache::WidgetCache;
use pushrod::error::Result;
use pushrod::paint::Badge;
use pushrod::widget::WidgetId;
use pushrod_widgets::tab_view::TabView;

/// Marks the second tab, such as "Drafts", as having something new.
pub fn mark_drafts(cache: &mut WidgetCache, view: WidgetId) -> Result<()> {
    TabView::set_page_badge(cache, view, 1, Some(Badge::Dot))
}
```

## Drawing one yourself

A custom widget draws a badge with `paint::badge`, at the end of its own `paint`:

```rust checked title="src/custom.rs"
use pushrod::font::Font;
use pushrod::geometry::Rect;
use pushrod::paint::{self, Badge, BadgePlace, Painter};

/// Draws a count on the top-right corner of a 60 by 40 surface.
pub fn draw_count(p: &mut dyn Painter, unread: u32) {
    paint::badge(
        p,
        Rect::new(0, 0, 60, 40),
        BadgePlace::Corner,
        &Badge::Count(unread),
        Badge::MAX,
        &Font::default(),
        false,
    );
}
```

It returns the rectangle it drew, or `None` when the badge is hidden or has no room, so a row can keep its text clear of it. `BadgePlace::Corner` is the top-right corner; `BadgePlace::Row` is the right edge, centered. Pass `true` for `inverted` on a black background.

## Events and accessibility

A badge is display only: it emits no events and takes no input. It is drawn inside the control's own surface, so it is painted into the control's texture only when the control is invalidated.

## Design credits

Inspired by: Info badges in WinUI, badges in Material and Ant Design, and GTK and macOS sidebar counts. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
