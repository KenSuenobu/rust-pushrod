---
sidebar_position: 6
title: "Engineering: memory and safety"
---

# Engineering: memory and safety

Pushrod's widgets and core are safe Rust. The only `unsafe` code lives in the SDL2 backend,
`pushrod-sdl2`, and most of it is about one thing: GPU textures that are freed by hand. This
page explains why, how the soak test, the AddressSanitizer job and the Miri job check it, and the rules for
`unsafe` code in each crate.

## Why textures are freed by hand

`pushrod-sdl2` uses the `sdl2` crate with its `unsafe_textures` feature. Without the feature, a
`Texture` borrows the renderer that created it, and that lifetime would have to appear in every
type that holds one. With it, a `Texture` is a plain handle: dropping it does **not** free the
GPU memory. Pushrod frees each texture by calling `destroy()` itself.

That is fast and keeps the types simple, but it moves two checks from the compiler to us:

| Mistake | Result |
|---|---|
| A texture is dropped without `destroy()` | A GPU memory leak, until the window closes. |
| A texture is destroyed twice, or after its renderer | A use-after-free or double free, which can crash or corrupt memory. |

A GPU device reset is the one case where a texture must **not** be destroyed: the device has
already freed it, so the backend only forgets the handle (see
[Recovering from GPU resets](../platforms/backends.md)).

### Who holds textures

Every texture belongs to exactly one holder, which reports how many it holds:

| Holder | Holds | Count |
|---|---|---|
| `TextureStore` | The texture one `Widget` paints into | `TextureStore::texture_count()` |
| The compositor | The offscreen frame and its blur chain | (internal) |
| `FontCache` | The glyph atlas pages | `FontCache::texture_count()` |
| `ImageCache` | One texture per image, and per inverted copy | `ImageCache::texture_count()` |

`Backend::live_textures()` adds them up. It returns `None` for a backend that does not count
textures; `Sdl2Backend` and `HeadlessBackend` both count them. `Sdl2Backend::texture_count()`
returns the same number.

### The texture ledger

The holders say what they *hold*, not what was *leaked*: a texture dropped without `destroy()`
simply disappears from its holder. So every texture `pushrod-sdl2` creates is also recorded in
the texture ledger (`pushrod_sdl2::ledger`), and taken off again when it is destroyed or
forgotten after a device reset. `pushrod_sdl2::ledger::textures_alive()` returns the number still
alive, across every backend in the process.

```mermaid
flowchart LR
    C[Create texture] -->|ledger::track| L[(Ledger count)]
    C --> H[Holder: store, compositor, font cache, image cache]
    H -->|ledger::destroy| D[Freed]
    H -->|device reset: ledger::forgotten| F[Forgotten]
    D --> L
    F --> L
    H --> B["Backend::live_textures()"]
    L --> T{"textures_alive() == live_textures()?"}
    B --> T
    T -- no --> X[A texture leaked]
```

With one backend, the two numbers are equal unless a texture leaked. When the backend is
dropped it frees everything it still holds, and the ledger is back at zero.

## The soak test

`pushrod-sdl2/tests/soak.rs` runs 5,000 iterations on SDL's dummy video driver with the software
renderer. Each iteration:

- adds and removes `Widget`s, and opens and removes a modal dialog (with its blurred backdrop);
- resizes a `Widget`, and every few iterations the window;
- changes a label's font size and style, and every few iterations the scale factor
  (`Sdl2Backend::simulate_scale_factor`);
- opens and closes a menu and a popover;
- every 50 iterations, simulates a render-targets reset or a device reset
  (`Sdl2Backend::simulate_render_reset`).

Every 100 iterations it checks that the ledger agrees with `live_textures()`. At the end it puts
the window, scale and font back, and checks that `live_textures()` is back at the baseline taken
at the start, and that the ledger is back at zero once the backend is dropped.

Run it with:

```bash
cargo test -p pushrod-sdl2 --test soak
cargo test -p pushrod-sdl3 --test soak
```

Set `PUSHROD_SOAK_ITERATIONS` to run fewer iterations while working on it, such as
`PUSHROD_SOAK_ITERATIONS=200`. It runs with the rest of `cargo test --workspace`, and CI also
runs it under Xvfb.

To see that the test works, skip one `destroy()` on purpose (for example, remove the
`store.destroy()` call in `Sdl2Backend::release_widget`) and run it again: it fails with a
message such as `the ledger counts 13 textures, the backend holds 7`. Put the call back
afterward.

## The AddressSanitizer job

The leak check above cannot see a texture that is destroyed twice or used after it is freed.
AddressSanitizer can: it stops the process at the first such access. The **AddressSanitizer**
job in CI runs on Ubuntu with nightly Rust:

```bash
RUSTFLAGS=-Zsanitizer=address ASAN_OPTIONS=detect_leaks=0 \
  xvfb-run -a cargo +nightly test -p pushrod-sdl2 -p pushrod-sdl3 --lib --tests --target x86_64-unknown-linux-gnu
```

- The explicit `--target` keeps build scripts and procedural macros out of the sanitizer.
- Leak detection is off: the system's graphics libraries keep allocations until the process
  exits, and texture leaks are the ledger's job.

The sanitizer is available on Linux and macOS with a nightly toolchain; the same command runs
locally.

## The Miri job

The core crate, `pushrod`, does not depend on SDL: its widget cache, geometry, undo stack,
layout, form reader and writer, and resource sets are pure Rust. The **Miri** job in CI runs
its tests under [Miri](https://github.com/rust-lang/miri), which stops at undefined behavior
and invalid memory accesses that ordinary tests miss:

```bash
rustup +nightly component add miri
cargo +nightly miri test -p pushrod --lib --tests
```

CI runs the unit and integration tests only (`--lib --tests`), not doctests, which are slow
under Miri, and stops the job after 60 minutes. Miri is slow, so while working on one test,
name it: `cargo +nightly miri test -p pushrod --test form_codegen generates_a_module`.

Miri cannot touch the file system or start a process, so a test that does either is skipped
under Miri with a reason:

```rust
#[test]
#[cfg_attr(miri, ignore = "spawns a process, which Miri cannot run")]
fn output_is_rustfmt_clean() { /* ... */ }
```

Miri also reports memory still allocated when a test ends as a leak. `FontRegistry::load_bytes`
keeps its data for the life of the process on purpose, so the tests that call it are skipped
under Miri for that reason, not with `-Zmiri-ignore-leaks`, which would hide real leaks.

Every ignored test needs a reason, and fewer than 10% of the core tests may be ignored. The
pure code generator tests in `tests/form_codegen.rs` run under Miri.

```mermaid
flowchart LR
    T[cargo miri test -p pushrod] --> P{Needs files, a process, or a kept font?}
    P -- no --> R[Runs under Miri]
    P -- yes --> I["Ignored: cfg_attr(miri, ignore = reason)"]
    R --> U{Undefined behavior?}
    U -- yes --> F[Job fails]
    U -- no --> OK[Job passes]
```

## Rules for `unsafe` code

| Crate | Rule | Enforced by |
|---|---|---|
| `pushrod-widgets`, `pushrod-extra-widgets` | No `unsafe` at all. | `#![forbid(unsafe_code)]` |
| `pushrod` (core) | No `unsafe`. A future exception needs `#[allow(unsafe_code)]` on that one item and a `// SAFETY:` comment. | `#![deny(unsafe_code)]` |
| `pushrod-sdl2` and `pushrod-sdl3` | Every `unsafe` block has a `// SAFETY:` comment that says why it is sound. | `clippy::undocumented_unsafe_blocks` (warnings fail CI) |

In either backend crate, free a texture with `crate::ledger::destroy`, and record a new one with
`crate::ledger::track`, so the ledger stays correct. A `// SAFETY:` comment on a `destroy`
names why the renderer is still alive and why the texture cannot be freed again.
