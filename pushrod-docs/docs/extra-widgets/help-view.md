---
sidebar_position: 10.5
title: Help view
description: "Help pages from Markdown: headings, lists, code, tables, and images, with a table of contents, links between pages, Back and Forward, and find."
---

# Help view

F1 help, guides, release notes, and About text need formatted text that links from page to page. `HelpView` (module `pushrod_extra_widgets::help_view`, registered as `extra.help_view`) shows named pages of Markdown, with a table of contents at the left, **Back** and **Forward** above, and a **Find** field that marks every match.

![Four frames of the view: a guide with its contents, a numbered list, and a picture; the shortcuts page opened by a link, with Back pressed; the guide again, scrolled by a contents entry to a table and a code block; and find marking three matches of "save", the current one inverted](/img/screenshots/help-view.png)

It is built on the [rich text view](rich-text-view.md): the same fonts, sizes, colors, and wrapping, with tables, images, pages, and history added.

```mermaid
flowchart LR
    Pages["Named Markdown pages"] -->|pulldown-cmark| Page["Blocks: headings, lists,<br/>code, tables, images"]
    Page --> Contents["Contents: headings 1 to 3"]
    Page --> Shown["The page shown"]
    Shown -->|internal link| Open["Open a page or heading"]
    Open --> History["Back and Forward"]
    Open --> Event["HelpPageOpened"]
    Shown -->|external link| Link["LinkActivated"]
    Find["Find field"] --> Shown
```

## Creating one

```rust checked title="src/help.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::help_view::{HelpView, HelpViewCallbacks};

/// The guide's first page.
const GUIDE: &str = "# Getting started

See [Keyboard shortcuts](shortcuts) for every key.

## Saving your work

| Command | Keys |
|---|---|
| Save | Ctrl+S |
";

/// The page the guide links to.
const SHORTCUTS: &str = "# Keyboard shortcuts

Back to [saving](index#saving-your-work).
";

/// Adds a help view of two pages; the state keeps the name of the last page opened.
///
/// # Arguments
///
/// * `engine` - The engine to add the view to.
pub fn build(engine: &mut Engine<String>) {
    let help = engine.add_widget(
        HelpView::new()
            .page("index", GUIDE)
            .page("shortcuts", SHORTCUTS)
            .at(10, 10)
            .size(580, 342),
    );

    engine.on_help_page_open(help, |last, _ui, _id, page, _anchor| {
        *last = page.to_string();
    });
}
```

| Method | What it does |
|---|---|
| `HelpView::new()` | A view with no pages, 580 by 342 pixels. |
| `.page(name, markdown)`, `add_page(name, markdown)` | Adds a page, or replaces the page of the same name. The first page added is shown. |
| `open(target)` | Opens `page`, `page#anchor`, or `#anchor` as a link would, so Back returns. `false` for an unknown page. |
| `back()`, `forward()`, `can_go_back()`, `can_go_forward()` | Steps through the history, each place shown scrolled as it was. |
| `current_page()`, `title()` | The name of the page shown, and its title: its first level-1 heading, or else its name. |
| `contents()`, `current_entry()` | The page's headings of levels 1 to 3, as `ContentsEntry { level, title, anchor }`, and the one shown inverted. |
| `set_find(text)`, `find_text()`, `match_count()`, `current_match()`, `next_match()`, `previous_match()` | Find, as the find field does it. |
| `text()` | The page's text without styles: what find searches. |
| `scroll_offset()`, `max_scroll()`, `scroll_to(offset)` | Scrolling. |
| `link_at(point)` | The destination of the link under a point, if any. |
| `.open_links(bool)`, `set_open_links`, `get_open_links` | Whether a clicked external link is opened in the browser; on by default. |
| `.font(font)`, `.code_font(font)`, `.at(x, y)`, `.size(w, h)` | Fonts, position, and size. |

Changes made from code, such as `open` and `back`, post no events.

## What a page can hold

CommonMark with tables, parsed with `pulldown-cmark`:

| Markdown | Drawn as |
|---|---|
| `#` to `######` | Headings, larger and bold; levels 1 to 3 are listed in the contents. |
| Paragraphs, `**bold**`, `*italic*`, `` `code` `` | As in the rich text view. |
| `-` and `1.` lists | Bulleted and numbered, nested by indenting. |
| Fenced and indented code | A shaded, framed box. |
| `---` | A horizontal rule. |
| Tables | A grid with the header row bold and shaded. Each column is as wide as its widest cell, and the columns are narrowed in proportion when the table is wider than the page. |
| `![alt](source)` | An image on a line of its own, scaled down to the page's width. `source` is an image file's path, or a key in `pushrod::image_data`. An image that cannot be loaded is a framed box with its alternative text. |
| `[text](target)` | A link, underlined in the link color. |

Block quotes become plain paragraphs, HTML is dropped, and column alignment in tables is ignored.

## Links

A link with a scheme, such as `https:` or `mailto:`, is external: clicking it posts `LinkActivated` and, while `open_links` is on, opens it in the browser. Every other link stays in the help:

| Link | Opens |
|---|---|
| `shortcuts` or `shortcuts.md` | The page named `shortcuts`, at the top. |
| `#saving-your-work` | The heading of the page shown. |
| `shortcuts#files` | The page, at the heading. |

A heading's anchor is its text in lower case, with spaces made hyphens and other punctuation dropped, as on GitHub: `## Saving your work` is `#saving-your-work`. A second heading with the same text gets `-1`, the third `-2`. A link to a page that does not exist does nothing.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a link | Opens it, as above. |
| Click a contents entry | Scrolls to its heading. The entry of the section in view is inverted. |
| ◀ and ▶, or Alt+Left and Alt+Right | Back and Forward. |
| Type in the find field | Marks every match on the page, ignoring case, the current one inverted, and shows `2 of 3`, or `No matches`. |
| Return or F3, Shift+Return or Shift+F3 | The next or previous match, going round. |
| Escape in the find field | Clears it. |
| Ctrl+F (Cmd+F) | Puts the keyboard in the find field. |
| Wheel, scroll bar, Up, Down, PageUp, PageDown, Home, End | Scrolls the page. |

A screen reader hears the view as a group named after the page's title, whose value is the page's text.

## Parts

`HelpView` is a composite. Its parts can be retrieved and restyled:

| Part | Widget | What it is |
|---|---|---|
| `"back"`, `"forward"` | `GlyphButton` | ◀ and ▶, dimmed when there is nowhere to go |
| `"find"` | `TextField` | the text to find |
| `"scroll"` | `ScrollBar` | the page's scroll bar |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `HelpPageOpened { id, page, anchor }` | A click on an internal link, Back, or Forward opened a page | `on_help_page_open(id, \|state, ui, id, page, anchor\| ..)` |
| `LinkActivated { id, url }` | An external link was clicked | `on_link_activate(id, \|state, ui, id, url\| ..)` |

`on_help_page_open` comes from the `HelpViewCallbacks` trait and `on_link_activate` from the rich text view's `RichTextViewCallbacks`, both implemented for `Engine`.

In a form file, `extra.help_view` takes `markdown` (text, shown as the page `index`) and `open_links` (bool, default `true`). Add further pages in code with `add_page`.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Help View**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: the Windows HTML Help viewer and its contents pane, Apple Help Viewer, GNOME Yelp and KDE's KHelpCenter, Qt Assistant, and Markdown viewers in Visual Studio Code and GitHub. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour, light and dark; until then the image above is the design mockup.
