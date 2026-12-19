---
sidebar_position: 2.6
title: Extra widgets in the Showcase
description: "Every extra widget has a page in the Pushrod Showcase's Extra widgets group, with the same event log, property panel, and source view as the standard widgets."
---

# Extra widgets in the Showcase

Each extra widget needs a place to be seen, tried, and screenshotted. Pushrod already has one: the [Showcase](../guides/showcase.md). A second gallery would split the demos in two, so the extra widgets are a group in the same window, listed under **Extra widgets** below **Standard widgets**, with the same search field, event log, property panel, and **Source** view.

![The Pushrod Showcase: the page list with Standard widgets (Button, Slider) and Extra widgets (Calendar, Color Picker, Date Picker, Dial, Tree View) groups, the Date Picker page with its Due and Range fields, and the event log below it showing PopoverOpened and ValueChanged](/img/screenshots/extra-widgets-gallery.png)

:::note Mockup
The screenshot is the roadmap mockup. It is replaced by an image from the Showcase tour once the extra widgets are part of it. The Date Picker is not built yet; the pages that exist today are listed in [The Extra Showcase](extra-showcase.md).
:::

## Running it

The extra widgets' pages live in the `pushrod-extra-showcase` crate, which builds the Showcase's window around its own page list:

```bash
cargo run -p pushrod-extra-showcase
```

The pages are not in `pushrod-extra-widgets` itself because a page implements the Showcase's `Page` trait, and the Showcase's shell is its own crate; putting the pages in the widget crate would make every application that uses an extra widget depend on the Showcase.

## Showing the pages

`pushrod_extra_showcase::showcase_pages` adds one page for every extra widget to a registry, all in the `Group::Extra` group:

```rust title="src/main.rs"
use pushrod_showcase::registry::Registry;

let mut registry = Registry::new();

// Standard pages first, then the extra widgets' pages under "Extra widgets".
pushrod_showcase::pages::register_all(&mut registry);
pushrod_extra_showcase::showcase_pages(&mut registry);
```

```mermaid
flowchart LR
    Widgets["pushrod_extra_widgets::register<br/>(extra.* types)"] --> Test["completeness test"]
    Pages["pushrod_extra_showcase::showcase_pages<br/>(one page per widget)"] --> Test
    Pages --> Shell["Showcase shell<br/>Extra widgets group"]
    Test -->|"a type with no page fails CI"| CI["CI"]
```

## Every widget adds its page

A pull request that adds an extra widget adds its page in the same change (see [Adding a page](extra-showcase.md#adding-a-page)). The completeness test `every_extra_widget_has_a_page` registers the extra widgets and fails when an `extra.` type has no page, and `showcase_pages_registers_the_same_pages_as_register_all` checks that the one call lists them all.

## Events and callbacks

The gallery emits no events of its own. Every interaction with a widget on a page appears in the Showcase's **event log**, including the extra widgets' own custom events (`PopoverOpened`, `DrawerCollapsed`, `PropertyChanged`, and the rest listed in [The Extra Showcase](extra-showcase.md)). Click a widget to change its properties in the property panel.
