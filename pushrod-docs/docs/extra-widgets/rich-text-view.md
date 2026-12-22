---
sidebar_position: 10
title: Rich text view
description: "Read-only formatted text from Markdown or styled spans: headings, bold and italic, lists, code, rules, and links that wrap, scroll, select, copy, and report clicks."
---

# Rich text view

`RichTextView` (module `pushrod_extra_widgets::rich_text_view`, registered as `extra.rich_text_view`) shows read-only formatted text: help pages, release notes, license text, and error explanations. A label can't show a heading, a list, or a link in a sentence; the rich text view can, without becoming an editor.

It is drawn flat: white, a one-pixel frame, black text, and a standard [scroll bar](../widgets) along the right edge. Headings are larger and bold, code blocks sit on a light gray fill inside a one-pixel gray frame, horizontal rules are a gray line, and links are underlined in the [link label](../widgets)'s blue. Selected text is inverted.

![A rich text view showing release notes: a heading, a paragraph with bold text, a bulleted list, a shaded code block, and an underlined link that posts LinkActivated(url) when clicked](/img/screenshots/rich-text-view.png)

```text
  RichTextView (composite)
   └── "scroll"   ScrollBar   the vertical scroll bar
```

```mermaid
flowchart LR
    Markdown["Markdown text"] -->|pulldown-cmark| Blocks
    Spans["Styled spans"] --> Blocks
    Blocks -->|wrapped to the width| Rows["Rows of styled pieces"]
    Rows --> Paint["Painted rows in view"]
    Rows --> Hit["Selection and link hit-testing"]
```

## Creating it

Give it Markdown, one paragraph of styled spans, or blocks you build yourself.

```rust checked title="src/help_page.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::rich_text_view::{RichTextView, RichTextViewCallbacks, Span};

/// The links the user followed, in order.
#[derive(Debug, Default)]
pub struct Visited {
    /// The URLs of the clicked links.
    pub urls: Vec<String>,
}

/// Adds a help page that lists the links the user clicks, without opening a browser.
///
/// # Arguments
///
/// * `engine` - The engine to add the view to.
///
/// # Returns
///
/// The view's ID.
pub fn build(engine: &mut Engine<Visited>) -> WidgetId {
    let help = RichTextView::markdown(
        "# Saving a contact\n\n\
         Press **Save** or `Ctrl+S`. Unsaved changes are *kept* until you quit.\n\n\
         - Names may not be empty\n\
         - Email addresses are checked\n\n\
         See the [guide](https://example.com/guide) for more.",
    )
    .at(10, 10)
    .size(480, 240)
    .open_links(false);
    let id = engine.add_widget(help);

    // A link was clicked: remember it, to show the page inside the application.
    engine.on_link_activate(id, |visited, _ui, _id, url| {
        visited.urls.push(url.to_string());
    });

    id
}

/// Adds a one-line notice built from spans instead of Markdown.
///
/// # Arguments
///
/// * `engine` - The engine to add the view to.
///
/// # Returns
///
/// The view's ID.
pub fn notice(engine: &mut Engine<Visited>) -> WidgetId {
    let notice = RichTextView::spans([
        Span::new("Version 1.2 is "),
        Span::new("ready").bold(),
        Span::new(": read the "),
        Span::new("release notes").link("https://example.com/notes"),
        Span::new("."),
    ])
    .at(10, 260)
    .size(480, 60);

    engine.add_widget(notice)
}
```

| Builder | What it sets | Default |
|---|---|---|
| `RichTextView::markdown(text)` | A document from Markdown (see [What Markdown it shows](#what-markdown-it-shows)). | (one of the three) |
| `RichTextView::spans(spans)` | One paragraph of `Span`s; a `\n` in a span's text starts a new line. | (one of the three) |
| `RichTextView::blocks(blocks)` | A document of `Block`s you build: `Heading`, `Paragraph`, `Item`, `Code`, and `Rule`. | (one of the three) |
| `.at(x, y)` | Where it is in its parent. | 0, 0 |
| `.size(w, h)` | Its size. | 400 × 240 |
| `.font(font)` | The body font; headings use its family at their own sizes. | the default font, 14 points |
| `.code_font(font)` | The font of code blocks and `code` spans, such as a monospaced font your application registered. | the body font |
| `.open_links(open)` | Whether a clicked link opens in the system browser after `LinkActivated`. | `true` |

A `Span` is plain text made with `Span::new(text)`, then `.bold()`, `.italic()`, `.code()`, and `.link(url)` as needed.

In a form file, `extra.rich_text_view` takes the common properties, `markdown` (text, the document), and `open_links` (bool, default `true`).

## Methods

| Method | What it does |
|---|---|
| `set_markdown(text)` / `set_spans(spans)` / `set_blocks(blocks)` | Replaces the document. The view scrolls to the top and selects nothing. |
| `get_blocks()` | The document's blocks. |
| `text()` | The document's text without styles: each block's text, with a line break between blocks. List markers are not part of it. |
| `selection()` / `select(anchor, active)` / `select_all()` / `clear_selection()` | The selected range, as character offsets into `text()`. |
| `selected_text()` | The selected text: what **Ctrl+C** copies. |
| `scroll_offset()` / `scroll_to(offset)` / `max_scroll()` / `content_height()` | Scrolling, in pixels. |
| `offset_at(point)` / `link_at(point)` | The character offset, and the link's URL, under a point in the view. |
| `set_open_links(open)` / `get_open_links()` | The same as the builder, for a view already added. |

`parse_markdown(text)` turns Markdown into the blocks the view would show, if you want to inspect or change them before calling `RichTextView::blocks`.

Every [common widget method](../widgets) works too. A `foreground` or `background` set with `set_style` replaces the text color or the fill.

## What Markdown it shows

The subset is deliberately small, so a document always looks like the rest of a Pushrod window.

| Markdown | Shown as |
|---|---|
| `# Heading` to `###### Heading` | Bold, at 22, 18, and 16 points for levels 1 to 3, and the body size below. |
| Paragraphs | Body text, wrapped at spaces to the view's width. A word wider than the view is broken between characters. |
| `**bold**`, `*italic*` | Bold and italic text. |
| `` `code` `` | The code font, on a light gray fill. |
| `- item`, `1. item` | Bulleted and numbered lists, nested lists indented a step further. |
| Fenced or indented code blocks | The code font, line breaks kept, on a light gray fill inside a gray frame. |
| `---` | A gray horizontal rule. |
| `[text](url)` | Underlined link text in the link color. |
| Block quotes | Ordinary paragraphs. |
| Images | Their alternative text. |
| HTML | Dropped. |
| Tables | Not parsed: they show as text. |

The text is laid out again only when the document, the fonts, or the width change, and only the rows in view are drawn.

## Mouse and keyboard

| Input | What happens |
|---|---|
| Click a link | Posts `LinkActivated` and, while `open_links` is on, opens the URL in the browser. |
| Drag across text | Selects it (inverted). A drag that starts on a link selects instead of following it. |
| Shift-click | Extends the selection from where it started. |
| Wheel or trackpad | Scrolls three lines a step. |
| Up / Down | Scrolls a line. |
| Page Up / Page Down | Scrolls a page. |
| Home / End | Scrolls to the top or the bottom. |
| Ctrl+A | Selects all the text. |
| Ctrl+C | Copies the selected text to the clipboard. |

The pointer is a hand over links and an I-beam over the rest of the text. A screen reader hears a group named "Rich text" whose value is the selected text, or all of it when nothing is selected.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `LinkActivated { id, url }` | A link is clicked | `on_link_activate(id, \|state, ui, id, url\| ..)` |

It is a [custom event](../events/custom-events.md) whose payload is the struct of the same name; `url` is the link's destination as written. The callback comes from the `RichTextViewCallbacks` trait, implemented for `Engine`, and runs before the browser opens: call `ui.cancel_open_url()` in it to keep the browser closed for that click, as with a link label. To never open a browser, build the view with `.open_links(false)`.

```mermaid
sequenceDiagram
    participant User
    participant View as RichTextView
    participant App as on_link_activate
    participant Browser
    User->>View: click a link
    View->>App: LinkActivated { id, url }
    alt open_links and not cancelled
        View->>Browser: open url
    end
```

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and its scroll bar emits the usual engine events.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Rich Text View**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt's text browser, GTK's text view with tags, Tk's text widget, Markdown viewers for egui, WinUI, and Flutter. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's assistant drawer uses it to show chat replies: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
