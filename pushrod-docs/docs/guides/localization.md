---
sidebar_position: 11
title: Localization
description: Numbers, dates, the first day of the week, and Pushrod's own text in the user's language and region.
---

# Localization

A German user types `1.234,56`, reads dates as `24.11.2026`, and expects calendars to start on Monday and buttons to say *Abbrechen*. Pushrod follows the user's **locale**: a language and region such as `en-US`, `de-DE` or `fr-FR`.

![Three panels side by side, English (United States), German (Germany) and French (France). Each shows the amount 1,234.56, 1.234,56 and 1 234,56; the due date 11/24/2026, 24.11.2026 and 24/11/2026; the weekday initials starting on Sunday, Monday and Monday; and the buttons Open and Cancel, Öffnen and Abbrechen, Ouvrir and Annuler. LocaleChanged is shown in blue under the English panel. Below, an Amount field and a line in the application's locale.](/img/screenshots/localization.png)

The Showcase's **Localization** page draws the three locales above; click a panel's button to make its locale the application's.

## What follows the locale

| What | `en-US` | `de-DE` | `fr-FR` |
|---|---|---|---|
| Numbers in numeric fields | `1,234.56` | `1.234,56` | `1 234,56` |
| Dates | `11/24/2026` | `24.11.2026` | `24/11/2026` |
| First day of the week | Sunday | Monday | Monday |
| Month and weekday names | November, Monday | November, Montag | novembre, lundi |
| Pushrod's own text | Open, Cancel | Öffnen, Abbrechen | Ouvrir, Annuler |

The **value** never changes, only how it is written: a field holding 1234.56 reads back 1234.56 in every locale.

The **layout direction** follows the locale too: an Arabic or Hebrew locale mirrors rows, forms, scroll bars, menus, and dialog buttons. See [Right-to-left layout](../concepts/right-to-left.md).

Text you give a widget (a label, a button caption) is yours: Pushrod shows it as it is. Translate it in your application, for example with [resource strings](../forms/resources.md) loaded per language.

## Choosing the locale

When the run loop starts, the engine asks the backend for the operating system's locale (the SDL2 backend uses `SDL_GetPreferredLocales`, which reads the system's language and region settings). Until then, and when the system does not say, the locale is `en-US`.

Set it yourself, before the loop or at any time after, and the system's locale is no longer looked up:

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;

fn build() -> Engine {
    let mut engine: Engine = Engine::new(size(640, 480), 60);

    // A malformed tag is refused with `Error::Locale`; the locale is unchanged.
    engine.set_locale("de-DE").expect("a well-formed tag");
    assert_eq!(engine.locale().language(), "de");

    engine
}
```

A tag is a language, optionally followed by a script and a region, separated by `-` or `_`: `de`, `de-DE`, `fr_FR`, `zh-Hant-TW`. The operating system's form, `de_DE.UTF-8`, is accepted too. From a callback (a language menu, say), call `ui.set_locale("fr-FR")`.

### What a change does

```mermaid
flowchart TD
    A["set_locale, or the system's locale as the loop starts"] --> B{"Same tag as now?"}
    B -->|yes| C["Nothing happens; returns false"]
    B -->|no| D["The locale becomes current"]
    D --> E["Widget::locale_changed on every widget"]
    E --> F["Numeric fields write their number again;<br/>dialogs relabel their parts"]
    F --> G["Every layout is laid out again;<br/>every widget is repainted"]
    G --> H["EngineEvent::LocaleChanged { old, new }"]
```

`LocaleChanged` is an [engine event](../events/engine-events.md), so `on_engine_event` callbacks and widgets with the `ENGINE` event class see it.

## Numbers

A numeric field ([`IntegerField`](../widgets/text-field.md) or `NumberField`) accepts and shows numbers with the locale's separators. Show a number with `set_number`, read it back with `value_f64` or `value_i64`:

```rust checked title="src/amount.rs"
use pushrod_widgets::text_field::{NumberField, TextField};

fn amount() -> TextField {
    let mut field = NumberField::range(0.0, 1_000_000.0, 2).at(20, 20).size(160, 26);

    // `1,234.56` in en-US, `1.234,56` in de-DE.
    field.set_number(1234.56);
    assert_eq!(field.value_f64(), Some(1234.56));

    field
}
```

While typing, grouping separators are optional (`1234,56` is fine in German) and another locale's form is refused (`1,234.56` in German, with the [`locale` feature](#the-locale-feature)). When the locale changes, the field writes its number again for the new locale.

Format and read numbers and dates yourself with `pushrod::locale::current()`, which returns the current `Locale`:

| `Locale` method | Returns |
|---|---|
| `format_number(1234.56, 2)` / `parse_number(text)` | `1.234,56` in `de-DE`, and back |
| `format_integer(-1234)` | `-1.234` in `de-DE` |
| `decimal_separator()`, `grouping_separator()` | `,` and `.` in `de-DE` |
| `format_date(2026, 11, 24)` / `parse_date(text)` | `24.11.2026` in `de-DE`, and back |
| `date_order()`, `date_separator()` | `DateOrder::DayMonthYear` and `.` in `de-DE` |
| `first_weekday()`, `week()` | `Weekday::Monday`, and the seven days in a calendar's order |
| `month_name(11)`, `weekday_name(day)`, `weekday_initial(day)` | `November`, `Montag`, `M` in `de-DE` |
| `tag()`, `language()`, `region()` | `de-DE`, `de`, `DE` |

A widget that paints numbers or dates reads `locale::current()` in `paint`, and is repainted when the locale changes. One that keeps text made from the locale overrides `Widget::locale_changed` to write it again.

### The `locale` feature

The formats come from [ICU4X](https://github.com/unicode-org/icu4x), behind the `locale` feature, for every locale ICU4X knows:

```toml title="Cargo.toml"
[dependencies]
pushrod = { version = "1.0", features = ["locale"] }
```

`pushrod-widgets` and `pushrod-sdl2` pass the same feature on. **Without it**, every locale uses English (United States) formats (`1,234.56`, `11/24/2026`, weeks starting on Sunday) and Pushrod builds without ICU4X. Pushrod's own text is translated either way: the language comes from the tag, not from ICU4X.

## Pushrod's own text

The few strings Pushrod shows of its own come from a built-in table in `pushrod-widgets/resources/strings/`, one file per language: English (`en.txt`), German (`de.txt`), French (`fr.txt`) and Spanish (`es.txt`). Any other language gets English.

| Key | English | Where |
|---|---|---|
| `pushrod.ok` | OK | An alert given no buttons |
| `pushrod.cancel` | Cancel | The file chooser |
| `pushrod.open` | Open | The file chooser's title and button, opening |
| `pushrod.save` | Save | The file chooser's title and button, saving |
| `pushrod.choose` | Choose | The file chooser's title and button, choosing a folder |
| `pushrod.file_chooser.folder` | Folder: | The file chooser |
| `pushrod.file_chooser.filter` | Filter: | The file chooser |
| `pushrod.file_chooser.name` | Name: | The file chooser |
| `pushrod.caps_lock_on` | Caps Lock is on | A password field's accessibility description |
| `pushrod.expression_invalid` | Not a valid calculation | The message under a numeric field whose typed calculation cannot be used |
| `pushrod.menu_bar` | Menu bar | The menu bar's accessible name |
| `pushrod.status_bar` | Status bar | The status bar's accessible name |
| `pushrod.toolbar` | Toolbar | The toolbar's accessible name |
| `pushrod.more_tools` | More tools | The toolbar's overflow button |

The keys are constants in `pushrod_widgets::strings` (`strings::CANCEL`), and `strings::text(key)` looks one up in the current language.

### Replacing a string

Replace any of them, in every language, with `set_string`; `None` brings the built-in translation back. Widgets showing it are relabelled, and `StringChanged { key }` is emitted:

```rust checked title="src/strings.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::strings::{self, CANCEL};

fn build() -> Engine {
    let mut engine: Engine = Engine::new(size(640, 480), 60);

    engine.set_string(CANCEL, Some("Close"));
    assert_eq!(strings::text(CANCEL), "Close");

    engine
}
```

A [resource set](../forms/resources.md) does the same: each string resource named after a key (`pushrod.cancel`) replaces it when the set is given to `set_resources`, and the built-in text comes back when the set is freed. Load a set per language to ship your own translations.

### Adding a language

Copy `en.txt` to the language's code (`it.txt`), translate the text after each `=`, and add the file to `TABLES` in `pushrod-widgets/src/strings.rs`. A test checks that every file has every key.

## See also

- [Text field](../widgets/text-field.md): numeric fields.
- [Text and fonts](../concepts/text-and-fonts.md): fonts with the characters your languages need.
- [Engine events](../events/engine-events.md): `LocaleChanged` and `StringChanged`.
- [Multiple windows](../concepts/multiple-windows.md#the-locale-is-shared): every window shares the locale.
- API reference: `pushrod::locale` (`Locale`, `current`, `Weekday`, `DateOrder`), `Engine::set_locale`, `Engine::locale`, `Engine::set_string`, `Ui::set_locale`, `Widget::locale_changed`, `Backend::system_locale`, `pushrod_widgets::strings`.
