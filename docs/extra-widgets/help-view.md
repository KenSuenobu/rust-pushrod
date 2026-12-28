# Help and Markdown view: widget roadmap

> **Issue:** [#780](https://github.com/KenSuenobu/rust-pushrod/issues/780) (extra-widgets 7.6) · **Epic 7:** Application widgets · **Milestone:** X4: application widgets · **Size:** M
> **Crate:** `pushrod-extra-widgets` · **User docs:** `pushrod-docs/docs/extra-widgets/help-view.md` · **Overview:** [extra widgets roadmap](../ROADMAP_EXTRA_WIDGETS.md) · **Rules:** [design philosophy](../../DESIGN_PHILOSOPHY.md)

This file is the specification for this widget: what it is, what it does, how it looks, and how it responds. To change it, edit this file in a pull request (and its mockup in [`docs/mockups/generate_extra_widgets.py`](../mockups/generate_extra_widgets.py) if the picture changes), then bring the issue in line. If this file and the issue disagree, this file wins.

## What it is

Formatted help pages from Markdown, with links, headings, a table of contents, and find.

F1 help (Chassis v3 16.4), About boxes, release notes and in-app guides need formatted, linked text.

*Ideas from:* the Windows HTML Help viewer and its contents pane, Apple Help Viewer, GNOME Yelp and KDE's KHelpCenter, Qt Assistant, and Markdown viewers in Visual Studio Code and GitHub. Names, look, and behavior are Pushrod's own.

## What it does

`HelpView` holds named pages of Markdown, parsed with `pulldown-cmark`: headings, paragraphs, bold, italic, `code` spans, lists, code blocks, rules, tables, images, and links. It is built on the rich text view (4.15): the same fonts, sizes, colors, and wrapping.

- **Contents**: the left column lists the page's headings of levels 1 to 3. Clicking one scrolls to it; the section in view is inverted.
- **Links**: a link with a scheme (`https:`, `mailto:`) is external, posts `LinkActivated`, and opens in the browser while `open_links` is on. Any other link is internal: `page`, `page#anchor`, or `#anchor`, where an anchor is a heading's text in GitHub's style. Opening a page by a click posts `HelpPageOpened`.
- **Back and Forward**: ◀ and ▶, or Alt+Left and Alt+Right, step through the pages opened, each back where it was scrolled to.
- **Find**: typing in the find field marks every match on the page, ignoring case, the current one inverted, and shows `2 of 3`. Return and F3 go to the next match, Shift with them to the previous one, and Escape clears the field.
- **Images**: an image file, or an image held in `image_data`, on a line of its own, scaled down to the page's width; a framed box of its alternative text when it cannot be loaded.

## How it looks

Each image shows the widget step by step; blue notes name the event emitted.

![7.6: Help and Markdown view](../mockups/xw-7.6-1.png)

Drawn flat, in the standard Pushrod style: fills, one-pixel borders, and glyphs; the current contents entry and the current match inverted, the other matches on gray. No bevels, gradients, shadows, glass, or rounded corners.

## How it responds

### Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `HelpPageOpened { id, page, anchor }` | A click on an internal link, Back, or Forward opened a page | `on_help_page_open(id, ..)` |
| `LinkActivated { id, url }` | An external link was clicked | `on_link_activate(id, ..)` |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own (Pushrod 1.13), and every internal action emits an engine event (Pushrod 9.10).

### Shared behavior

Like every Pushrod widget, it gets these from the core rather than implementing them itself:

- behavior flags and visual states ([Pushrod 1.1](https://github.com/KenSuenobu/rust-pushrod/issues/19))
- per-state appearance ([Pushrod 1.17](https://github.com/KenSuenobu/rust-pushrod/issues/104))
- keyboard focus, Tab order, Return/Escape ([Pushrod 1.4](https://github.com/KenSuenobu/rust-pushrod/issues/20))
- callbacks registered by widget ID ([Pushrod 1.6](https://github.com/KenSuenobu/rust-pushrod/issues/22))
- custom application events with payloads ([Pushrod 1.13](https://github.com/KenSuenobu/rust-pushrod/issues/78))
- engine events for every internal action ([Pushrod 9.10](https://github.com/KenSuenobu/rust-pushrod/issues/109))

## Acceptance criteria

- [x] A Markdown guide renders with headings, lists, code, tables and images
- [x] Internal links navigate with Back and Forward
- [x] Find highlights matches

## Depends on

Extra widgets: 4.15 ([#308](https://github.com/KenSuenobu/rust-pushrod/issues/308)). Chassis v3 16.4 uses it.

## Implementation notes

- **Crate:** `pushrod-extra-widgets`, using only the public APIs of `pushrod` and `pushrod-widgets`.
- **Modules:** `pushrod-extra-widgets/src/help_view.rs (new)`, with `help_view/document.rs` and `help_view/layout.rs`; `pushrod-docs`
- **Drawing:** paints into its own GPU texture only when invalidated; frames are composed by blitting. No OS-native controls.
- **Documentation:** full doc headers on every non-private item, and the user page in the same pull request.
