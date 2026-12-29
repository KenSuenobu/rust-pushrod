---
sidebar_position: 18
title: Skins
description: Pictures in place of painting. A skin gives a widget part a nine-slice image per state, and whatever it leaves out is painted the classic way.
---

# Skins

A **skin** replaces what a widget paints with a picture. It maps a *part* of a widget (a button's face, a check box's box, a field's edit box, a progress bar's track and bar) and a *state* (normal, focused, checked, pressed, disabled) to an image, and the image is stretched to the part's size as a **nine-slice**: its corners keep their size and the rest is stretched.

`Skin` lives in `pushrod_widgets::skin` and is part of the [theme](./theme-for-colors-and-metrics.md): set the theme's `skin` field. The classic theme's skin is empty, so nothing changes until you add a picture. A skin never has to be complete. A part or a state it has no picture for, and a picture that cannot be loaded, is painted the classic way.

```mermaid
flowchart TD
    Paint["Widget::paint<br/>(only when invalidated)"] --> Own{"High contrast, or a background<br/>set with Widget::set_style?"}
    Own -->|yes| Classic["Classic painting<br/>(fill and border)"]
    Own -->|no| State{"Picture for this part<br/>in this state?"}
    State -->|yes| Draw["paint::nine_slice<br/>into the widget's texture"]
    State -->|no| Normal{"Picture for this part<br/>in the Normal state?"}
    Normal -->|yes| Draw
    Normal -->|no| Classic
    Draw -->|"image cannot be loaded"| Classic
    Draw --> Content["The widget draws its text,<br/>mark, caret and focus on top"]
    Classic --> Content
```

## Nine-slice images

A `pushrod::paint::NineSlice` is an image and four margins, in image pixels. The margins cut the image into nine parts:

| Part | Drawn |
|---|---|
| The four corners | At their own size |
| The top and bottom edges | Stretched sideways |
| The left and right edges | Stretched up and down |
| The middle | Stretched both ways |

`NineSlice::new(image, margin)` uses the same margin on every side, and `with_margins(left, top, right, bottom)` sets each. `image` is a file path or a key from `pushrod::image_data`, as everywhere else an image is named. Leave at least one pixel of the image between the margins so the middle has something to stretch. In a rectangle smaller than the margins, the corners shrink to fit.

`paint::nine_slice(painter, &slice, bounds)` draws one. A custom widget can call it from its own `paint`, with or without a skin. It returns an error, and draws nothing, when the image cannot be loaded.

## Parts and states

| `SkinPart` | Replaces the fill and border of |
|---|---|
| `Button` | The face of a `Button`, a `GlyphButton` (so also a scroll bar's arrows) and an `ImageButton` |
| `CheckBox` | The square box of a `CheckBox` |
| `TextField` | The edit box of a `TextField` |
| `ProgressTrack` | The whole of a `ProgressBar`, behind its bar |
| `ProgressFill` | The filled part of a `ProgressBar`, and its moving block while indeterminate |

Every other widget, and every part not listed, is painted the classic way. More parts may be added in later releases.

A widget in several states at once uses the first of these that applies:

| `SkinState` | When |
|---|---|
| `Disabled` | The widget is disabled. The core still washes it out on top |
| `Pressed` | The mouse button is held down on it |
| `Checked` | It is checked or selected: a toggle button, a checked box |
| `Focused` | It has the keyboard focus |
| `Normal` | None of the above, and any state without a picture of its own |

There is no hovered state. The core repaints a widget the pointer enters only when its [per-state style](./per-state-appearance.md) for the hovered state differs, so a hovered picture would not appear.

## Using a skin

Start from `Theme::classic()`, set pictures on its `skin`, and make the theme current with `theme::set_theme` **before** you build the window. Like its colors, a widget copies the skin from the theme when it is created and keeps it.

```rust checked title="src/skin.rs"
use pushrod::paint::NineSlice;
use pushrod_widgets::button::Button;
use pushrod_widgets::skin::{SkinPart, SkinState};
use pushrod_widgets::theme::{self, Theme};

/// A fictional "Pebble" look: rounded buttons and fields drawn from pictures.
pub fn pebble() -> Theme {
    let mut pebble = Theme::classic();

    pebble.skin.set(
        SkinPart::Button,
        SkinState::Normal,
        NineSlice::new("assets/skin/button.png", 6),
    );
    pebble.skin.set(
        SkinPart::Button,
        SkinState::Pressed,
        NineSlice::new("assets/skin/button-pressed.png", 6),
    );
    pebble.skin.set(
        SkinPart::TextField,
        SkinState::Normal,
        NineSlice::new("assets/skin/text-field.png", 4),
    );
    pebble
}

/// Builds a button under the Pebble theme, then goes back to the classic look.
pub fn pebble_button() -> Button {
    theme::set_theme(pebble());

    let button = Button::new("OK");

    theme::set_theme(Theme::classic());
    button
}
```

A focused or disabled button in this skin uses the `Normal` picture, and a check box, which the skin says nothing about, is painted the classic way.

## What a skin does not change

- **The content.** A skin replaces only the fill and the border of a part. The widget still draws its text, check mark, caret, selection and focus outline on top, in the theme's colors.
- **The pressed inversion goes away.** A classic button inverts to white on black while pressed. Over a picture the text keeps its color, because the pressed picture shows the press.
- **Size and layout.** A picture is stretched to the part's size. It does not make a widget larger or smaller.
- **A default button's ring** is still drawn around its face, in the theme's border color.

## Precedence

1. High contrast ([System preferences](../guides/system-preferences.md)): every widget is painted the classic way, in black and white.
2. A background set with `Widget::set_style` for the current state: the widget is painted the classic way, in that color.
3. The skin of the theme the widget was built under.
4. Classic painting, with the theme's colors.

## Events and rendering

A skin's pictures are drawn through the painter into the widget's own texture, and only when the widget is invalidated. Frames are still composed by copying cached textures. The backend loads each image once and keeps it as one GPU texture, however many widgets draw it, so a skin adds no work per frame. Setting a skin is something the application does, not something the engine does, so it emits no event.

## In the Showcase

The **Skins** page builds the same button, glyph button, check box, field and progress bar twice: once under the classic theme and once under "Pebble", a sample skin. Its pictures are in `assets/skin/`, drawn by `scripts/generate_skin_images.py`.
