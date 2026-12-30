# pushrod-sdl3

The SDL3 backend for [Pushrod](https://pushrod.nobudata.com). The `pushrod` core and
`pushrod-widgets` contain no SDL3 code. This crate opens the window, reads input, and draws.
Each widget gets its own GPU texture, which is repainted only when the widget is invalidated.
Frames are composed by blitting those textures, and text is drawn from a glyph atlas.

```toml
[dependencies]
pushrod = "1.0"
pushrod-widgets = "1.0"
pushrod-sdl3 = "1.0"
```

Then start the application with `pushrod_sdl3::run`. An application that uses `pushrod-sdl2`
switches by naming this crate instead; nothing else about it changes. See
[Backends](https://pushrod.nobudata.com/platforms/backends#sdl2-or-sdl3).

SDL3, SDL3_ttf, and SDL3_image are built from source and linked into the executable, so the build
needs CMake and a C compiler, and the program needs no SDL library installed. To use the system's
libraries, set `default-features = false`.

Run the reference application from the repository root:

```bash
cargo run -p pushrod-sdl3 --example contacts_sdl3
```

A sample sync tool shows a tray icon (SDL3 only) and keeps running with its window closed:

```bash
cargo run -p pushrod-sdl3 --example sync_tool
```

A cube drawn with SDL3's GPU API inside a widget, with other widgets around and over it:

```bash
cargo run -p pushrod-sdl3 --example gpu_cube
```

The full documentation, with guides and examples, is at <https://pushrod.nobudata.com>. The API
reference is on [docs.rs](https://docs.rs/pushrod-sdl3).
