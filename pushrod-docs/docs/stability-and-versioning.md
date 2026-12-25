---
sidebar_position: 1.6
title: Stability and versioning
---

# Stability and versioning

Pushrod's published crates (`pushrod`, `pushrod-widgets`, and `pushrod-sdl2`) are released
together with matching versions and follow [semantic versioning](https://semver.org/), except that a
patch release may hold new features. This page
says what that promises from Pushrod 1.0 on, for the API, the minimum Rust version, and form files.
The review behind it is
[`docs/API_REVIEW_1.0.md`](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/API_REVIEW_1.0.md).

## Semantic versioning

| Release | May contain |
|---|---|
| Patch (1.0.1) | Fixes; new features; behavior that changed where a correct program could notice, listed under **Changed** with what to do about it; new items, new enum variants, new struct fields, new trait methods with defaults; deprecations |
| Minor (1.1) | All of that, and a higher minimum Rust version, the [removal of something deprecated](#when-something-is-going-to-be-removed), or a new version of [types that aren't Pushrod's](#types-that-arent-pushrods) |
| Major (2.0) | Anything else that breaks code written for 1.x |

An ordinary release is a patch, whether it holds fixes or features. A minor release is a milestone: a
stop between releases that the maintainer chooses. So read the
[changelog](https://github.com/KenSuenobu/rust-pushrod/blob/main/CHANGELOG.md), not the number, to
see what a release changes. This differs from semantic versioning, which keeps features out of patches.

Before 1.0, a minor release (0.4 to 0.5) is the breaking one, as Cargo treats it.

Releases 1.0.1 to 1.0.84 went out one ticket at a time. From the release after 1.0.84 on, a release
gathers what has been done, about once a week.

### Staying on one version

`pushrod = "1.1.0"` in `Cargo.toml` lets `cargo update` move to any later 1.x release. To stay on
exactly one, write `pushrod = "=1.1.0"`, and do the same for the other Pushrod crates you name.

### If a release breaks your program

[Open an issue](https://github.com/KenSuenobu/rust-pushrod/issues) that says which version worked and
which didn't. If the release broke a promise on this page, that is a bug in the release, whatever
its number was.

`cargo semver-checks` runs in CI on every pull request and on `main`, comparing the three crates
with their latest release on crates.io. A breaking change fails it unless the version in
`Cargo.toml` allows it.

### Writing code that keeps compiling

Some public types are marked `#[non_exhaustive]` because they will grow in 1.x:

- **Enums** such as `PropertyValue`, `FormValue`, `Rule`, and `Easing`: add a `_` arm when you
  `match` on them.
- **Structs** such as `StateStyle`, `ModalStyle`, `RowStyle`, `ImageLimits`, and the form records:
  read and assign their fields as before, but build them with a constructor, `Default`, or their
  `with_*` methods instead of a struct literal.

```rust checked title="src/main.rs"
use pushrod::appearance::StateStyle;
use pushrod::cache::ModalStyle;
use pushrod::color::Color;
use pushrod::form::{AlertKind, AlertResource, FormValue};

/// Describes a form value, with an arm for kinds added in a later 1.x release.
fn describe(value: &FormValue) -> &'static str {
    match value {
        FormValue::Bool(_) => "a switch",
        FormValue::Text(_) => "some text",
        _ => "something else",
    }
}

fn main() {
    let hover = StateStyle::default()
        .with_background(Color::BLUE)
        .with_border_width(2);
    let plain = ModalStyle::default().with_blur(0).with_outlined(false);
    let alert = AlertResource::new(AlertKind::Error, 1, 2, vec![3]);

    assert_eq!(hover.background, Some(Color::BLUE));
    assert_eq!(plain.blur, 0);
    assert_eq!(alert.buttons, vec![3]);
    assert_eq!(describe(&FormValue::Int(3)), "something else");
}
```

A few traits are **sealed** (only Pushrod implements them): `ResourceKind`, `AlertExt`, and
`FileChooserExt`. The traits you implement yourself (`Widget`, `Composite`, `Layout`, `Backend`,
`Painter`, `ListModel`, `TableModel`, and the rest) only gain methods with default
implementations in 1.x.

Crates whose types appear in Pushrod's API are re-exported: `pushrod::regex` (for
`Rule::Pattern`), `pushrod::accesskit` (with the `accesskit` feature), `pushrod_sdl2::sdl2`,
and `pushrod_sdl3::sdl3`. Use them, and your types always match Pushrod's.

### Types that aren't Pushrod's

The `sdl2`, `sdl3`, and `accesskit` crates are at 0.x and make breaking releases of their own. Pushrod
stays current with them, so **their types are an exception to the promise above: they may change
in a minor release of Pushrod.** The changelog says so, under **Changed**, in an entry that starts with
*Breaking change* and names the crate.

This matters only when your program uses those types itself:

- **You draw with SDL directly,** or pass SDL types to a backend. Take SDL from `pushrod_sdl2::sdl2` (or
  `pushrod_sdl3::sdl3`) instead of naming the crate in your own `Cargo.toml`. You then always have the
  version Pushrod has, though a call that SDL's crate changed still needs a change in your code.
- **You use `AccessUpdate::to_accesskit`.** Take AccessKit from `pushrod::accesskit`, in the same way.
- **You use neither.** Nothing changes for you: no type of theirs appears anywhere else.

`regex` is at 1.x, and is part of the promise.

### When something is going to be removed

The other exception, and it always comes with a warning. A public item can be removed in a minor
release **at least six months after a release deprecated it**:

1. A release marks it as deprecated. Your program still compiles and works, and the compiler
   warns you, with what to use instead and the date after which the item goes. The changelog lists it
   under **Deprecated**.
2. After that date, a minor release removes it, and the changelog lists it under **Removed**.

The date in the warning stands. If you need the item for something the replacement can't do,
[open an issue](https://github.com/KenSuenobu/rust-pushrod/issues) and show what, well before that
date. Nothing public is ever removed without this warning in 1.x.

So build your program with the newest Pushrod now and then, and read the warnings. To make sure that you
can't miss one, let them stop your build: `RUSTFLAGS="-D deprecated" cargo build`.

## Backends

The `Backend` trait grows only through methods with default implementations. A backend written
for 1.0, which implements just the required methods, keeps compiling and working with every 1.x
release; a new method's default does nothing or the closest safe equivalent. A new backend arrives
as its own crate, as `pushrod-sdl3` did. No windowing library's types appear in `pushrod` or
`pushrod-widgets`.

```mermaid
flowchart LR
    A[Pushrod 1.x adds a Backend method] --> B[It has a default]
    B --> C[1.0 backends keep compiling]
    B --> D[A backend that supports it overrides the default]
```

## Minimum supported Rust version

Pushrod's minimum supported Rust version (`rust-version` in the workspace `Cargo.toml`) stays near
the latest stable release: the current stable release, or the one before it. Raising it is
allowed in a **minor** release and is listed under `Changed` in the changelog. CI builds and tests
the minimum version on Linux; see [CI](contributing/ci.md#keeping-the-minimum-rust-version-current).

## Form files

Form format version 1 is frozen at 1.0:

- **1.x only adds.** A 1.x release may add records and property tags, which older readers skip,
  and widget types, which older readers cannot load (`load_form` returns an error for a widget
  type it does not know). It never removes or changes the meaning of anything a version-1 reader
  understands, and every 1.x reader loads every version-1 file that uses only the widget types it
  knows.
- **Larger changes wait for 2.0**, which ships a converter from version 1.
- **Tested with every change:** the version-1 sample forms committed in `tests/forms/v1/` are read
  back and loaded into widgets by the test suite.

See [Form file format](forms/form-file-format.md) for the format itself.

## Out of scope

The core requires the standard library; a `no_std` core is not planned.
