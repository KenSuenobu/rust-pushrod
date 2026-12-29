---
sidebar_position: 17
title: Theme for colors and metrics
description: One place for the colors, border width, and font the standard widgets draw with, and the classic theme that keeps Pushrod's look.
---

# Theme for colors and metrics

A **theme** holds the colors and metrics the standard widgets draw with: the face of a control, its text, its border, a tooltip's background, a link, how wide a border is, and the font text uses when the application sets none. `Theme` lives in `pushrod_widgets::theme`. Every widget in `pushrod-widgets` takes its default look from the current theme instead of a hard-coded value.

`Theme::classic()` is Pushrod's own look and the default: white faces, black text, and one-pixel black borders. It draws exactly what the widgets drew before themes existed, and the golden-image tests check it pixel for pixel.

The theme belongs to `pushrod-widgets`. The `pushrod` core stays neutral and knows nothing of it, so another widget library can bring a look of its own.

```mermaid
flowchart LR
    App["Application"] -->|"set_theme(theme)"| Current["Current theme<br/>(per thread)"]
    Current -->|"default colors, border width, font"| New["Widget::new"]
    Current -->|"colors drawn without a widget color"| Paint["Widget::paint"]
    Style["Widget::set_style<br/>and the widget's own setters"] -->|"always win"| Paint
```

## What a theme sets

| Field | Used for | Classic |
|---|---|---|
| `background` | The face of controls, and the inside of fields, lists, menus and bars | White |
| `text` | The text of labels, controls and fields | Black |
| `border` | Borders, outlines, and the ink of marks such as a check or a radio dot | Black |
| `placeholder` | A field's placeholder, an empty list's message | Gray (128, 128, 128) |
| `secondary_text` | An alert's message, a field's clear and reveal glyphs | Dark gray (96, 96, 96) |
| `error` | A field's error message and a validation summary | `Color::ERROR` |
| `surface` | Alerts, the file chooser, an expander | Light gray (236, 236, 236) |
| `page` | A tab view's page and its selected tab | Light gray (235, 235, 235) |
| `divider` | A split view's divider, a scroll bar's thumb, an unselected tab, an expander's border | Gray (200, 200, 200) |
| `separator` | The line between groups on a toolbar or in a menu | Gray (150, 150, 150) |
| `grid` | The lines between a table's cells | Gray (210, 210, 210) |
| `tooltip` | A tooltip's background | Pale yellow (255, 255, 225) |
| `notice` | A message bar's background | Pale amber (255, 244, 200) |
| `link`, `visited_link` | A link before and after it is visited | Blue (30, 80, 170), purple (110, 60, 150) |
| `border_width` | A frame's, group box's and boxed label's border, and a control's border where its style sets none | `1` |
| `font` | Text, where the application sets no font | `Font::default()` |
| `skin` | Pictures that replace the fill and border of buttons, check boxes, fields and progress bars; see [Skins](./skins.md) | Empty: everything is painted the classic way |

The pressed and selected looks stay the core's inverted black and white (`paint::pressed_colors`), and the focus outline stays the core's, because the core is neutral.

## Using a theme

Start from `Theme::classic()`, change the fields you need, and make it current with `theme::set_theme` **before** you build the window. A widget copies its default colors and font from the theme when it is created, so widgets that already exist keep what they copied. The theme is kept per thread, on the thread that builds and paints the user interface.

```rust checked title="src/theme.rs"
use pushrod::color::Color;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::theme::{self, Theme};

/// A fictional "Sand" look: warm faces, brown text and borders, two-pixel borders.
pub fn sand() -> Theme {
    let mut sand = Theme::classic();

    sand.background = Color::RGB(250, 240, 220);
    sand.text = Color::RGB(60, 40, 20);
    sand.border = Color::RGB(120, 80, 40);
    sand.border_width = 2;
    sand
}

/// Builds a button under the Sand theme, then goes back to the classic look.
pub fn sand_button() -> Button {
    theme::set_theme(sand());

    let button = Button::new("OK");

    theme::set_theme(Theme::classic());
    assert_eq!(button.get_color(), Color::RGB(250, 240, 220));
    button
}
```

`theme::theme()` returns the current theme, for a custom widget that wants to draw in the same colors as the standard ones. New fields may be added in later releases, each with its classic value, so always build a theme from `Theme::classic()` (or `Theme::default()`), never field by field.

## Precedence

What a widget is told wins over the theme:

1. A style set with `Widget::set_style` for the current state.
2. The widget's own setters, such as `set_color`, `font_color` or `border_color`.
3. The theme the widget was built under.

High contrast ([System preferences](../guides/system-preferences.md)) is applied on top of all three: the engine draws every color black or white and gives borders two pixels, whatever the theme.

## Events and rendering

Setting a theme is something the application does, not something the engine does, so it emits no event. Widgets still draw only when they are invalidated, into their own texture, and a theme adds no work per frame.

## In the Showcase

The **Themes** page builds the same button, check box, field, link and frame twice: once under the classic theme and once under a custom "Sand" theme.
