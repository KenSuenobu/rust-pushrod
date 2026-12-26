---
sidebar_position: 4.77
title: Rating
description: "Flat stars for entering or showing a rating: hover previews, click and arrow keys set, with read-only and half steps."
---

# Rating (stars)

Ratings are common in catalogs, reviews, and media libraries. `Rating` (module `pushrod_extra_widgets::rating`, registered as `extra.rating`) is a row of flat stars, filled or outlined, to enter a rating or only to show one.

![Three ratings: three of five stars filled; four filled under the pointer; and four filled with a dotted focus outline after a click or the Right arrow](/img/screenshots/rating.png)

```mermaid
flowchart LR
    Hover["Point at a star"] --> Preview["Stars preview<br/>(no event)"]
    Set["Click a star, or<br/>use the arrow keys"] --> Changed["RatingChanged<br/>(ValueChanged)"]
    Changed --> App["Your application<br/>saves the value"]
```

## Creating one

```rust checked title="src/review.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::rating::{Rating, RatingCallbacks};

/// Adds a rating to enter, and an average that only displays.
///
/// # Arguments
///
/// * `engine` - The engine to add them to; its state is the rating chosen.
pub fn build(engine: &mut Engine<f64>) {
    let stars = engine.add_widget(Rating::new(5).value(3.0).at(20, 20));

    engine.add_widget(Rating::new(5).value(3.5).read_only(true).at(20, 70));
    engine.on_rating_change(stars, |chosen, _ui, _id, value| *chosen = value);
}
```

| Method | What it does |
|---|---|
| `Rating::new(max)` | `max` stars, none set: 1 to 100. 36 pixels high, and 30 wide for each star plus 2. |
| `.value(v)`, `set_value(v)`, `get_value()` | The stars set, rounded to the nearest half and held to the stars there are. |
| `set_max(n)`, `get_max()` | The number of stars. A rating left at its default width is resized. |
| `.half_steps(true)`, `set_half_steps(..)`, `is_half_steps()` | Lets the user choose half stars. |
| `.read_only(true)`, `set_read_only(..)`, `is_read_only()` | Only displays: no focus, preview, or input. |
| `.at(x, y)` | Position. |

Setting these from code emits no event. A half set from code, such as an average, is shown even without half steps.

In a form file, `extra.rating` takes the common properties, `max` (default 5), `value`, `half_steps`, and `read_only`.

A style's `foreground` colors the set stars, `background` the inside of the empty ones, and `border_color` the outlines.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Pointer over a star | Previews the value a click would set. |
| Click a star | Sets that value. With half steps, the first half of a star sets half of it. |
| Right, Up / Left, Down | One star more / less; half a star with half steps. Left and Right swap in a right-to-left window, where the stars fill from the right. |
| Home / End | No stars / all of them. |

A screen reader hears the value, such as "4 of 5", and can set it unless the rating is read only. Without half steps, a half it asks for becomes the next whole star.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `RatingChanged { id, value }` | A click, a key, or a screen reader sets the value | `on_rating_change(id, \|state, ui, id, value\| ..)` |
| `ValueChanged { id }` | With the above | `on_value_change(id, \|state, ui\| ..)` |

`RatingChanged` is a [custom event](../events/custom-events.md); its callback comes from the `RatingCallbacks` trait, implemented for `Engine`.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Rating**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Media library and review ratings across platforms. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
