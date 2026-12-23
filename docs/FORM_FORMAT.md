# Form file format (version 1)

A form file stores one or more forms (widget trees) compactly so programs refer to every object
by its **object number**. It is little-endian throughout and is read and written with the
standard library only by `pushrod::form` (`FormFile::to_bytes`, `FormFile::from_bytes`).

## Layout

```text
+---------------------------+
| Header  'PRSC' v1 offsets |  56 bytes
+---------------------------+
| Form table   name -> root |
| Object table (per widget) |  48 bytes per object
| Property blocks (TLV)     |
| String pool               |
| Image pool                |
| Symbols (ID and action)   |
| Resource tables (optional)|
+---------------------------+
```

Sections follow the header in the order above. A reader finds them only through the header's
offsets, so writers may add padding or new sections after a future version bump.

## Header (56 or 64 bytes)

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | Magic, the bytes `PRSC` |
| 4 | 2 | Format version (`u16`, currently `1`) |
| 6 | 2 | Header length in bytes (`u16`, at least `56`) |
| 8 | 8 | Form table: offset (`u32`), size (`u32`) |
| 16 | 8 | Object table: offset, size |
| 24 | 8 | Property section: offset, size |
| 32 | 8 | String pool: offset, size |
| 40 | 8 | Image pool: offset, size |
| 48 | 8 | Symbol table: offset, size |
| 56 | 8 | Resource section: offset, size (only when the header length is `64`) |

Offsets are from the start of the file. Every section must lie inside the file. A file with no
resources has a 56-byte header and is exactly what a reader written before resources existed
expects; a file with resources has a 64-byte header, which such a reader accepts and ignores (it
only requires the length to be at least `56`).

## Versioning

- The version is bumped when a change would make an old reader misread a file.
- A reader accepts its own version and older, and rejects a newer one (`UnsupportedVersion`).
- New properties do **not** need a bump: they use new tags (see below) that old readers skip.

### Compatibility promise

From Pushrod 1.0, format version 1 is frozen:

- **1.x only adds.** A 1.x release may add records and property tags, which older readers skip, and
  widget types, which older readers cannot load (`load_form` returns an error for a widget type it
  does not know). It never removes or changes the meaning of anything a version-1 reader
  understands. Every 1.x reader still loads every version-1 file that uses only the widget types it
  knows.
- **Larger changes wait for 2.0**, and 2.0 ships a converter that turns version-1 files into the new
  format.

The version-1 sample forms committed in `tests/forms/v1/` hold the promise to account:
`tests/form_v1_samples.rs` reads each one back and checks it still means what it was written from,
and `pushrod-widgets/tests/form_loader.rs` loads every form in them into widgets. The samples are
never rewritten after 1.0; a 1.x release that adds to the format adds a new sample beside them. See
the [1.0 API review](API_REVIEW_1.0.md) (#485).

## Strings

The string pool is `count: u32`, then each string as `length: u32` and that many UTF-8 bytes.
Everywhere else a string is a `u32` index into the pool. The writer stores each distinct string
once.

## Form table

`count: u32`, then per form: `name: u32` (string index), `root: u32` (object number).

Each form also has a **stable ID**, used by the generated `forms::` constants (`FormId`). Like a
resource ID it is assigned once, from `1`, and never reused or renumbered: removing a form leaves
every other form's ID alone. When the IDs are simply `1, 2, 3, ...` in table order and none has
been retired, nothing more is written; otherwise the resource section carries a form ID table
(tag `7`, below). A file without that table numbers its forms in table order, so files written
before stable form IDs keep their numbering.

## Object table

`count: u32`, then one 48-byte record per object; the **object number is the record's index**.

| Field | Type | Meaning |
| --- | --- | --- |
| type | `u32` | String index of the registered type name (`pushrod.button`) |
| parent | `u32` | Object number, or `0xFFFFFFFF` for a root |
| first child | `u32` | Object number or `0xFFFFFFFF` |
| next sibling | `u32` | Object number or `0xFFFFFFFF` |
| x, y | `i32` each | Origin relative to the parent |
| width, height | `u32` each | Size |
| behavior | `u32` | Behavior flags |
| state | `u32` | State flags |
| anchors | `u32` | Which edges follow the parent when it is resized: bit 0 left, 1 right, 2 top, 3 bottom, 4 stretch width, 5 stretch height; `0` for none (the widget keeps its place). A reader rejects other bits |
| properties | `u32` | Offset of the object's block in the property section, or `0xFFFFFFFF` for none |

Children form a linked list: the parent names the first child, and each child names the next
sibling and its parent. A reader checks every link, rejects an object that is linked twice or
missing from its parent's list, and rejects parent cycles.

## Property blocks

A block is `length: u32`, then entries until `length` bytes are consumed. An entry is
**tag-length-value**: `tag: u16`, `length: u32`, then `length` bytes. A reader skips any tag it
does not know, using the length.

| Tag | Name | Value |
| --- | --- | --- |
| 1 | Named property | `name: u32` (string index), `kind: u8`, then the value |
| 2 | Layout | `kind: u8`, `count: u32`, then `count` `i32` parameters: how a container lays out its children |
| 3 | Child layout | `stretch: u16`, `horizontal: u8`, `vertical: u8`, margins (4 × `u32`: left, top, right, bottom), grid cell (4 × `u16`: column, row, column span, row span) |
| 4 | Validator | `kind: u8`, `when: u8`, message (`kind: u8`, `value: u32`), summary message (`kind: u8`, `value: u32`), `min: f64`, `max: f64`, `text: u32` (string index), `object: u32`: one check on this field (see below) |
| 5 | Validation settings | `when: u8`, `disable_default_when_invalid: u8` (0 or 1): the validation of the form whose root this object is |

A **validator** (tag 4) belongs to the object it is stored on; a field may have several, checked in
order. `kind` is `0` required, `1` length (`min` and `max` characters), `2` pattern (`text` is
the regular expression), `3` range (`min` and `max`), `4` matches (`object` is the other field's
object number, or `0xFFFFFFFF`), `5` custom (`text` is the check's name; the application gives
its function before loading with `Engine::register_check`, or binds it after loading; a custom
check with no function accepts no value). `when` is the field's own timing, `0` on leave, `1` on change, `2` on
submit, or `255` to follow the form. A message's kind is `3` (text: `value` is a string index) or
`6` (string resource: `value` is its ID); the summary's kind `255` means it has none of its own.
A validator whose message kind a reader does not know is skipped. Tag 5 uses the same timing
codes. See `pushrod::form::validation`.

Named property value kinds (an unknown kind is skipped like an unknown tag):

| Kind | Value |
| --- | --- |
| 0 | Bool: one byte |
| 1 | Int: `i64` |
| 2 | Float: `f64` |
| 3 | Text: `u32` string index |
| 4 | Color: four bytes, red, green, blue, alpha |
| 5 | Image: `u32` index into the image pool |
| 6 | String: `u32` ID of an entry in the resource section's string table; the loader gives the widget that string's text |
| 7 | Image resource: `u32` ID of an entry in the resource section's image table; the loader gives the widget a key that draws the image's bytes |
| 8 | Icon resource: `u32` ID of an entry in the resource section's icon table; the loader gives the widget its image's key, and its caption (`text`) and `selected_image` unless the object sets them |

The layout kind and alignment codes are stored as written and interpreted by the loader.

Layout kinds (tag 2) and their parameters, in order; a missing parameter takes its default:

| Kind | Layout | Parameters |
| --- | --- | --- |
| 0 | None | none |
| 1 | Column | spacing, margin (all four sides), cross alignment |
| 2 | Row | spacing, margin (all four sides), cross alignment |
| 3 | Form | spacing, margin (all four sides), column spacing, label alignment (default end), wrap width (labels go above their fields when the inside is narrower; `0` never) |

An alignment is `0` start, `1` center, `2` end, or `3` fill; a negative or missing one leaves the
default (a column or row keeps each child's own alignment). Another code, or a negative spacing,
margin, or width, is an error.

In a Form layout, the child layout's grid cell (tag 3) gives each child's place in its row:
column `0` with a span of `1` is a label, column `1` with a span of `1` is a field, and anything
else (or no tag 3) spans the whole row. The loader builds the rows from the children in order: a
label followed by a field is one row, a field alone is a row with no label, and any other child
is a full-width row.

## Image pool

`count: u32`, then per image: `name: u32` (string index), `length: u32`, and `length` bytes of
encoded image data (for example a PNG file), stored untouched.

## Symbol table

`count: u32`, then per symbol 9 bytes: `kind: u8` (`0` ID, `1` action), `id: u32`, `name: u32`
(string index). An ID symbol names an object number (`OK_BUTTON` → 2); an action symbol names an
action number a program binds to by name.

## Resource section

Resources are the data a program ships next to its forms: strings, images, icons, files, menus,
alerts, and image lists. The section is a list of **tables** in tag-length-value form: `tag: u16`,
`length: u32`, then `length` bytes. A reader skips a tag it does not know, so tables added later
do not break older readers. A table that is empty is not written, and a known tag may appear once.

| Tag | Table | Value of an entry |
| --- | --- | --- |
| 1 | Strings | `text` |
| 2 | Images | `data` (for example a PNG file) |
| 3 | Icons | `image: u32`, `mask: u32`, `selected: u32` (image IDs, `0` for none), `caption` |
| 4 | Files | `mime`, `data` |
| 5 | Menus | `kind: u8` (`0` menu bar, `1` context menu), then an item list |
| 6 | Alerts | `kind: u8` (`0` info, `1` warning, `2` error, `3` question), `title: u32`, `message: u32`, `count: u32`, then `count` button `u32`s (all string IDs) |
| 8 | Image lists | `size: u32` (logical pixels, `1` to `256`), `monochrome: u8` (`1`: drawn in the widget's text color), `count: u32`, then per icon `name`, `image: u32`, and `image_2x: u32` (image IDs; `image_2x` is `0` for none). Icon names are non-empty and unique within the list |
| 9 | Translations | not a resource table: `count: u32` (the number of languages), then per language its `tag` (a string such as `fr` or `pt-BR`), `count: u32`, and per translated string `id: u32` (a string ID) and its `text`. See [Translations](#translations) |
| 7 | Form IDs | not a resource table: `next_id: u32`, `count: u32` (the number of forms), then one `id: u32` per form in form table order. A reader rejects `0`, a repeated ID, an ID at or above `next_id`, and a count that differs from the form table's |

Here `text`, `mime`, and names are a `u32` length and that many UTF-8 bytes (stored inline, not in
the string pool), and `data` is a `u32` length and that many bytes.

### Table body and stable IDs

A table body is `next_id: u32`, `count: u32`, then per entry `id: u32`, `name` (a string), and the
kind's value. IDs are assigned once, starting at `1`, and **never reused or renumbered**:

- Adding an entry gives it `next_id`, then `next_id` moves up by one.
- Removing or reordering entries changes no other entry's ID, and `next_id` is saved, so the ID of
  a removed entry stays retired even when it was the last one.
- A reader rejects `0`, a repeated ID, an ID at or above `next_id`, and a repeated name within a
  table.

Names are unique within a table, so one name finds one resource (`SAVE_FAILED`).

### Menu items

An item list is `count: u32`, then per item `kind: u8`, `length: u32`, and `length` bytes, so a
reader skips an item kind it does not know.

| Kind | Item | Body |
| --- | --- | --- |
| 0 | Command | `label`, `action` (the action name a program binds to), `flags: u8` (bit 0: enabled, bit 1: a shortcut follows, bit 2: a check item, bit 3: the check item starts checked), then `shortcut` when flagged. A `_` before a letter of the label marks its mnemonic. A reader ignores flag bits it does not know |
| 1 | Separator | empty |
| 2 | Submenu | `label`, then an item list |

Menus nest at most 16 levels; a reader and a writer reject deeper ones.

### References

An icon's image IDs and an image list icon's image IDs name entries of the image table, and an alert's title, message, and button IDs
name entries of the string table, as does a widget property of the String kind. A reader and a
writer reject an ID that names nothing. Alerts and String properties
refer to strings, rather than holding text, so the strings' [translations](#translations) replace
their text without touching the alerts or the forms.

### Translations

The string table holds each string's text in the file's default language. Table 9 adds the same
strings in other languages: a list of languages, each with the text of the strings translated into
it, by string ID. A string a language leaves out shows its default text in that language.

- A language tag is 2 to 8 ASCII letters, then any number of subtags of 1 to 8 ASCII letters or
  digits, each after a `-` (`fr`, `de-CH`, `zh-Hant`, `es-419`), at most 35 characters.
- A reader and a writer reject a malformed tag, a language listed twice (ignoring case), a string
  translated twice within a language, and a string ID that names no string.
- Translations replace text only: alerts and String properties keep their string IDs, so loading
  a file in a language (`FormFile::localized`, `Resources::load_localized`) shows every form and
  alert in it without changing them.

A file with no other language does not write table 9, and a reader that predates it skips it and
shows the default text.

## Reading safely

Readers check every offset, length, count, string index, and object number, and report a
`FormError` instead of panicking. Entry counts are checked against the bytes that remain, so a
damaged count cannot force a huge allocation.

A string is stored once in the pool but may be named any number of times, and any number of
objects may point at the same property block. A reader copies the string, or decodes the block,
for each reference, so it limits that work: the Pushrod reader stops at `MAX_DECODED_SIZE`
(64 MiB) of copied strings and decoded properties per file and reports `FormError::TooLarge`.
Everything else a reader builds is at most a small multiple of the file's size.
