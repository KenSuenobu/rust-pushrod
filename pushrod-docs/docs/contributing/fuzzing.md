---
sidebar_position: 7
title: Fuzzing and property tests
---

# Fuzzing and property tests

Pushrod reads form and resource files that applications ship and that Chassis writes, and its
text field runs masks and validators on whatever the user types or pastes. Two kinds of tests
check that bad input is handled. For a damaged file the reader returns an error. It never
panics, hangs, or allocates a huge amount of memory. For text editing, the field stays valid
after every edit.

- **Fuzz targets** (`fuzz/`, run with `cargo-fuzz`) feed random bytes to the form reader, the
  resource sets, the mask and validator code, and the form importers.
- **Property tests** (`pushrod-widgets/tests/text_field_properties.rs`, run with `proptest`)
  apply random edits to a text field and check it after each one.

## Fuzzing

### The targets

| Target | What it fuzzes | What must hold |
|---|---|---|
| `form_load` | Bytes into `FormFile::from_bytes`, then every form in the file into a headless `Engine` with the standard widgets (`Engine::load_form`) | Malformed input gives an error, never a panic |
| `form_roundtrip` | Load, write with `FormFile::to_bytes`, and load again | A file the reader accepts writes. The written bytes load and write back the same bytes |
| `resource_set` | Bytes into a `ResourceSet`, then every lookup by typed ID and by name, for IDs the file has and for IDs it doesn't | Every lookup agrees with the file's tables |
| `mask_and_validate` | A random mask template, integer and decimal validator ranges, and random text, through `Mask`, `IntegerValidator`, `NumberValidator`, and text fields that use them | Typing never makes the text `Invalid`, and the caret stays on a cluster boundary |
| `import_outline` | Bytes into the reader of [form outlines](../chassis/import-forms.md#form-outlines), then the forms into a resource file, a headless `Engine`, and Suggest a Layout | A damaged file gives an error, never a panic. What is imported builds, writes, and loads, and the original code is only in comments |
| `import_vb` | Bytes into the reader of [Visual Basic forms](../chassis/import-visual-basic.md), with what follows the first zero byte as the `.frx` file, then the form into a resource file and a headless `Engine` | As for `import_outline`; the functions of a control array may also be called |
| `import_delphi` | Bytes into the reader of [Delphi and Lazarus forms](../chassis/import-delphi.md), with what follows the first `\0unit` as the `.pas` file, then the form into a resource file and a headless `Engine` | As for `import_outline`; the functions that events share may also be called |
| `import_gem` | Bytes into the reader of [GEM resource files](../chassis/import-gem.md), with what follows the first `\0unit` as the name file, then the forms into a resource file and a headless `Engine` | As for `import_outline` |

```mermaid
flowchart LR
    S[Seed corpus from the test fixtures] --> F[libFuzzer mutates inputs]
    F --> T[Fuzz target]
    T -->|error or success| F
    T -->|panic, timeout, or out of memory| A[fuzz/artifacts/TARGET/crash-...]
    A --> R[Fix it and add a regression test]
```

### Run a target locally

Install `cargo-fuzz` once:

```bash
cargo install cargo-fuzz
```

Write the seed corpus to `fuzz/corpus/`. The seeds are the form and resource test fixtures, the
Showcase's resource file, and a few masks:

```bash
cargo run --manifest-path fuzz/Cargo.toml --example seed_corpus
```

Run a target for ten minutes, as CI does:

```bash
cargo +nightly fuzz run form_load -- -max_total_time=600 -max_len=65536 -rss_limit_mb=2048 -timeout=10
```

Nightly Rust builds the target with AddressSanitizer. On stable Rust, add `--sanitizer none`:

```bash
cargo fuzz run --sanitizer none form_load -- -max_total_time=600
```

`cargo fuzz list` prints the seven targets. The fuzz crate is its own Cargo workspace, so
`cargo test --workspace` and `cargo clippy --workspace` don't build it.

### The nightly job

`.github/workflows/fuzz.yml` runs every night, and on demand from the Actions tab
(**Run workflow**). It runs each target for ten minutes on Ubuntu with nightly Rust. The corpus
is kept between runs in the Actions cache. When a target crashes, the job fails and uploads the
crashing inputs as the `fuzz-artifacts-TARGET` artifact.

### When a target crashes

1. Download the artifact, or take the file from `fuzz/artifacts/TARGET/`.
2. Reproduce the crash. This runs the one input:

   ```bash
   cargo fuzz run --sanitizer none form_load fuzz/artifacts/form_load/crash-0123abcd
   ```

3. Shrink it, if it is large:

   ```bash
   cargo fuzz tmin --sanitizer none form_load fuzz/artifacts/form_load/crash-0123abcd
   ```

4. Fix the bug, and add a regression test that feeds the same bytes (or a file built to match
   them) to the code that crashed, in the crate's ordinary tests (`tests/form_format.rs` for
   the form reader). **Every crash gets a regression test**, so `cargo test` catches it again
   without a fuzzer.

### Reader limits

`FormFile::from_bytes` rejects any input it can't read with a `FormError`. It doesn't panic. Its
memory is bounded:

| What | Limit |
|---|---|
| Entry counts (forms, objects, strings, images, symbols, resource entries, menu items, layout parameters) | Checked against the bytes that remain, so a count can't ask for more entries than the file could hold |
| Image, file, and resource data | Copied once, so never more than the file's size |
| Strings and properties that are *referred to* many times | At most `MAX_DECODED_SIZE` (64 MiB) per file. Above that, the reader returns `FormError::TooLarge` |
| Menu nesting | At most `MAX_MENU_DEPTH` (16) levels |

The third limit exists because a file stores each string once but may refer to it any number of
times, and many objects may point at the same property block. The reader copies a string each
time something names it, and decodes a block each time an object points at it. Without the
limit, a file of a few hundred kilobytes could ask for gigabytes.

## Property tests for text editing

`pushrod-widgets/tests/text_field_properties.rs` builds a text field in a `WidgetCache`. It
gives the field a random setup: a mask or none, an integer validator or none, a maximum length
or none, and a password field or a plain one. Then it applies 1 to 40 random steps:

- typing and pasting random Unicode text: letters, digits, accented letters written with a
  combining mark, ZWJ emoji, flags, Hangul jamo, lone combining marks and joiners, line breaks,
  tabs, and any other character;
- the arrow keys, Home, End, Backspace, and Delete, alone and with Shift, Ctrl, or both;
- Select All and Cut;
- clicks (single, double, and triple) and drags.

After every step it checks that:

- the caret and both ends of the selection are in range and on a
  [cluster boundary](../widgets/text-field.md#characters-are-clusters);
- the text satisfies the mask or validator, and the maximum length, and holds no control
  characters;
- nothing panicked.

The tests run in the ordinary `cargo test` with a fixed count of 256 cases each, so they take
the same time on every run. Run them alone with:

```bash
cargo test -p pushrod-widgets --test text_field_properties
```

To search harder, raise the count for one run:

```bash
PROPTEST_CASES=20000 cargo test -p pushrod-widgets --test text_field_properties
```

When a property fails, `proptest` shrinks the input and prints the smallest setup and steps that
fail. Copy them into an ordinary test in `pushrod-widgets/tests/text_field.rs` as a regression
test, then fix the field.

## Found so far

| Found by | Problem | Regression test |
|---|---|---|
| Review for the fuzz targets | One string or property block named by many objects could make a small file decode into gigabytes | `tests/form_format.rs`: `a_string_copied_past_the_decode_limit_is_too_large`, `a_property_block_shared_by_many_objects_is_too_large` |
| Text editing property tests | A field with a validator ignored its maximum length while typing | `pushrod-widgets/tests/text_field.rs`: `max_length_applies_to_a_field_with_a_validator` |
