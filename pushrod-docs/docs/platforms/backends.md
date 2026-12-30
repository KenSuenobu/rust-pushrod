---
sidebar_position: 2
title: Backends
---

# Backends

A **backend** is everything between Pushrod and a screen: the window, input, one texture per widget, the clock, the clipboard, and opening URLs. The core (`pushrod`) and the widget library (`pushrod-widgets`) contain no SDL code; they talk to a `Backend`, so a widget library works on any backend and moving to another windowing library (from SDL2 to SDL3, or to a retro machine) does not touch it.

```mermaid
flowchart LR
    App[Application] -->|pushrod_sdl2::run or pushrod_sdl3::run| Engine
    Engine -->|Backend trait| B1[pushrod-sdl2]
    Engine -->|Backend trait| B3[pushrod-sdl3]
    Engine -->|Backend trait| B2[HeadlessBackend]
    W[pushrod-widgets] -->|Widget, Painter| Engine
    B1 --> SDL[SDL2]
    B3 --> SDL3[SDL3]
```

| Crate | Depends on SDL | Provides |
|---|---|---|
| `pushrod` | No | `Backend` and `Painter` traits, `Color`, `Point`/`Size`/`Rect`, `Key`/`Modifiers`/`MouseButton`, `InputEvent`, `HeadlessBackend` |
| `pushrod-widgets` | No | The standard widgets |
| `pushrod-sdl2` | SDL2 | `Sdl2Backend`, `Sdl2Painter`, `Application`, `WindowSettings`, `run`, `event_loop`; the `bundled` and `static-link` features |
| `pushrod-sdl3` | SDL3 | `Sdl3Backend`, `Sdl3Painter`, and the same `Application`, `WindowSettings`, `run` and `event_loop`; the `bundled` feature, on by default |

Run `cargo tree -p pushrod` or `cargo tree -p pushrod-widgets`: neither lists `sdl2` or `sdl3`.

## Choosing a backend

Add the backend crate to your application and start the loop through it:

```rust
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_sdl2::{WindowSettings, run};

fn main() -> Result<(), pushrod::error::Error> {
    let engine: Engine<u32> = Engine::new(size(400, 300), 60);

    // Opens the window, runs until it closes, and returns the state.
    let clicks = run(engine, WindowSettings::new("My app", size(400, 300)), 0)?;

    println!("{clicks}");

    Ok(())
}
```

`WindowSettings` has a `title`, a `size` in logical pixels, `centered` (default `true`), `resizable` (default `false`) and `parent` (default `None`; see [Multiple windows](../concepts/multiple-windows.md#dialogs-in-their-own-window)). Every window is high-DPI aware; see [Window resize and high-DPI rendering](../concepts/window-resize-and-high-dpi-rendering.md). For your own event loop, use `pushrod_sdl2::event_loop(&mut engine, settings)` and `engine.next_event(&mut events)`; see [Handling events](../guides/handling-events.md).

## SDL2 or SDL3

Both backends draw the same pixels: the same [golden images](../contributing/golden-image-rendering-tests.md) pass on each. To move an application from SDL2 to SDL3, change the dependency:

```diff title="Cargo.toml"
 [dependencies]
 pushrod = "1.0"
 pushrod-widgets = "1.0"
-pushrod-sdl2 = "1.0"
+pushrod-sdl3 = "1.0"
```

and call that crate's `run`:

```diff title="src/main.rs"
-use pushrod_sdl2::{WindowSettings, run};
+use pushrod_sdl3::{WindowSettings, run};
```

Nothing else changes. Only code that names a backend type needs an edit: `Sdl2Backend`, `Sdl2Painter` and `Sdl2Windows` are `Sdl3Backend`, `Sdl3Painter` and `Sdl3Windows`, and `pushrod_sdl2::sdl2` is `pushrod_sdl3::sdl3`. Use one backend in a program, not both.

| | `pushrod-sdl2` | `pushrod-sdl3` |
|---|---|---|
| SDL libraries | Installed on the system, or SDL2 alone built by `bundled` | SDL3, SDL3_ttf and SDL3_image are built from source and linked into the executable (`bundled`, the default). `default-features = false` uses the system's. |
| To build | The SDL2 development packages | CMake and a C compiler; see [Installation](../getting-started/installation.md#sdl3-instead-of-sdl2) |
| Password fields | Workarounds on each platform | A password text input type; see [Password fields](../guides/text-input-and-ime.md#password-fields-sdl2-and-sdl3) |
| `has_clipboard_text` | Checks without reading on Windows only | Checks without reading on Windows, macOS and Wayland |
| [Native Open and Save dialogs](../widgets/file-chooser.md#native-chooser-on-windows-and-macos) (opt-in) | On Windows and macOS | None: Pushrod's file chooser is always used |
| Dark or light appearance | Pushrod asks the platform | SDL3 reports it; Pushrod asks the platform for the other [preferences](../guides/system-preferences.md) |
| [Tray icon](../guides/tray-and-notifications.md) | None: `Tray::is_supported()` is `false` | SDL3's tray API, with the system's tray menu built from the same items |
| [System notifications](../guides/tray-and-notifications.md) | None: every notification is a toast | With the `notifications` feature, on Linux, Windows and macOS |

Choose SDL2 for systems that ship it, including older ones. Choose SDL3 for new applications and for passwords on Wayland.

Run the reference application and the Showcase on SDL3 from the repository:

```bash
cargo run -p pushrod-sdl3 --example contacts_sdl3
cargo run -p pushrod-showcase --no-default-features --features sdl3
```

## The `Backend` trait

| Method | Does |
|---|---|
| `cache_policy()` | How painted widgets are kept; the SDL backends use `TextureCache`. |
| `window_size()`, `resize_window(size)` | Reads and changes the window size, in logical pixels. The window is created when the backend is built. |
| `scale_factor()` | Physical pixels per logical pixel; `1.0` by default. |
| `set_minimum_window_size(size)` | The smallest size the user can resize the window to; the engine passes the root layout's minimum. Ignored by default. |
| `set_title(title)` | Changes the window's title when the application calls `set_window_title`. Ignored by default. |
| `set_event_mask(mask)` | Tells the backend which input classes the application wants. |
| `set_text_input(active, purpose)` | Starts or stops text input while a text editor has focus, with the kind of text it takes (`TextInputPurpose::Text`, `PasswordHidden` or `PasswordVisible`). For a password the backend turns the input method off where it can; see [Password fields](../guides/text-input-and-ime.md#password-fields-sdl2-and-sdl3). |
| `set_text_input_rect(rect)` | Gives the caret rectangle (window coordinates, logical pixels) so the platform's input-method candidate window sits next to it. Never called for a password field. Optional: the default ignores it. |
| `set_secure_input(on)` | Turns the platform's secure event input on while a hidden password has focus in the active window, and off again. The SDL backends use it on macOS. Optional: the default ignores it. |
| `poll_events(wait)` | Returns waiting `InputEvent`s, optionally blocking for the first one. |
| `waker()` | A function other threads call to wake the loop. |
| `now()` | The clock. |
| `paint_widget(id, size, paint)` | Paints one widget into its own texture, only when it was invalidated; widgets that [paint into its texture](../concepts/layers-and-invalidation.md) are painted in the same call. A high-DPI backend makes the texture `size` times the scale factor. |
| `release_widget(id)` | Destroys a widget's texture: when the widget was [removed](../concepts/edit-the-widget-tree-at-run-time.md), when it now paints into its parent's texture, or when the [texture budget](../concepts/layers-and-invalidation.md#texture-memory-budget) frees it. In the last two cases a later `paint_widget` creates a new one. Does nothing by default. |
| `live_textures()` | How many GPU textures the backend holds now, for leak tests; `None` (the default) for a backend that does not count them. The SDL backends add up what each texture holder reports, and the headless backend counts its pretend textures. See [Engineering: memory and safety](../contributing/memory-and-safety.md). |
| `begin_frame(color)`, `draw_widget(id, source, dest)`, `present()` | Composes a frame by blitting cached textures; `source` and `dest` are logical and converted to physical pixels. The SDL backends compose into an offscreen frame texture and copy it to the window on `present`. |
| `begin_partial_frame(color, area)` | Starts a frame that redraws only `area`, keeping the rest of the last frame: clip to `area` until `present` and clear it. Returns `false` when there is no last frame to keep, and the engine calls `begin_frame` instead; the default always returns `false`. The SDL backends keep their offscreen frame texture and clip on the GPU. See [Dirty-rectangle redraw](../concepts/dirty-rectangle-redraw.md). |
| `draw_backdrop(shade, blur)`, `fill_frame_rect(rect, color)` | Draw what lies beneath a [modal dialog](../forms/modal-dialogs.md#how-a-dialog-looks): darken and blur the frame so far (on the GPU, by scaling down and back up with linear filtering), and fill its border. Both do nothing by default. |
| `take_notices()` | Engine events the backend produced (fonts loaded, atlas pages added). |
| `clipboard_text()`, `set_clipboard_text(text)` | The clipboard. The engine reads it only to answer a widget's `request_paste`, never in the background. The headless backend counts reads in `clipboard_reads`. |
| `clipboard_image()` | The clipboard's picture, as the bytes of an image file, to answer a widget's `request_image_paste`. `None` by default, and on SDL2; the SDL3 backend reads PNG, BMP, and JPEG. The headless backend returns its `clipboard_image` field. |
| `has_clipboard_text()` | Whether the clipboard holds text, for enabling a Paste command. It should answer without reading the contents where the platform allows. SDL2 uses `SDL_HasClipboardText`, which checks without reading only on Windows: on X11 and macOS it **reads the whole clipboard**, so never poll it; call it only when the user acts. SDL3 reads only on X11. |
| `set_primary_selection_text(text)`, `primary_selection_text()` | The primary selection of X11 and Wayland, the second clipboard that a middle click pastes. The engine writes it when a text field finishes a selection and reads it only to answer a middle click, and only while `Engine::set_primary_selection` is on. Optional: the defaults do nothing and read `None`. The SDL backends use `SDL_SetPrimarySelectionText` and `SDL_GetPrimarySelectionText`; the headless backend records writes and reads in `primary_selection`, `primary_selection_writes` and `primary_selection_reads`. |
| `caps_lock()` | Whether Caps Lock is on. The default says `false`. |
| `open_url(url)` | Opens a URL in the default handler. |
| `show_tray(tray)`, `remove_tray()` | Show, update, or take away the [tray icon](../guides/tray-and-notifications.md): the image `TrayIcon::image_for_scale` picks for the scale factor, the tooltip, and a menu built from `Tray::menu()`. `show_tray` answers whether the icon is showing; menu choices come back as `InputEvent::TrayItemChosen`, and clicks on the icon, where the system reports them, as `TrayClicked` and `TrayDoubleClicked`. The defaults show nothing and answer `false`. SDL3 uses its tray API; the headless backend records the tray when `tray_supported` is set. |
| `set_window_visible(visible)` | Hides or shows the window, so a tray application keeps running with its window closed. Ignored by default; the SDL3 backend hides and shows the window, and the headless backend records `window_hidden`. |
| `has_system_notifications()`, `send_notification(id, notification, buttons)` | Sends the operating system's notification for [`ui.notify`](../guides/tray-and-notifications.md), and reports a click as `InputEvent::NotificationActivated`. None by default. |

## Input types

Input uses Pushrod's own types, so no SDL type appears in a public signature of the core or the widgets:

| Type | Values |
|---|---|
| `Key` | `Char('a')` (printable keys, lowercase), `Tab`, `Return`, `KpEnter`, `Escape`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `Up`, `Down`, `Left`, `Right`, `F(n)`, `Other(code)` |
| `Modifiers` | `SHIFT`, `CTRL`, `ALT`, `GUI` (left and right keys are not distinguished), and `CAPS_LOCK` (the lock is on; set on key events) |
| `MouseButton` | `Left`, `Middle`, `Right`, `Other(n)` |

The backend converts what the windowing library reports into an `InputEvent` (`MouseDown`, `MouseUp`, `MouseMove`, `Wheel`, `KeyDown`, `KeyUp`, `Text`, `Resized`, `ScaleChanged`, `FocusChanged`, `Exposed`, `Quit`, `Wake`, `RenderTargetsReset`, `RenderDeviceReset`, and the tray icon's `TrayClicked`, `TrayDoubleClicked` and `TrayItemChosen`). Positions and sizes are in logical pixels.

## Testing without a display

`HeadlessBackend` has no window. Queue input with `push_event`, run the engine, then read what it recorded:

```rust
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, MouseButton};

let mut engine: Engine<u32> = Engine::new(size(100, 100), 30);
let mut backend = HeadlessBackend::new(size(100, 100));

backend.push_event(InputEvent::MouseDown {
    position: point(5, 5),
    button: MouseButton::Left,
    clicks: 1,
});

// The loop ends when the script is empty.
engine.run(&mut backend, 0);

assert!(backend.frames > 0);
```

`backend.painted` lists every widget paint and its `PaintCall`s, `backend.draws` the textures composed into each frame, and `backend.frames` the frames presented. `HeadlessBackend::with_scale_factor(size, 2.0)` and `backend.set_scale_factor(scale)` pretend to be a high-DPI window; `backend.texture_sizes` and `backend.minimum_size` record the physical texture sizes and the minimum window size. To dispatch one event without a loop, call `engine.dispatch(event, &mut state)`.

To test [GPU resets](#gpu-resets), call `backend.simulate_render_targets_reset()` or `backend.simulate_render_device_reset()`. The headless backend counts its pretend textures in `textures_created`, `textures_destroyed` and `textures_forgotten`, and `live_textures()` returns how many exist now.

Pointer events carry no modifier keys. A backend sends `InputEvent::ModifiersChanged(modifiers)` before each mouse press (the SDL backends do), and a widget reads the keys with `EventCtx::modifiers()`, for example to tell a Shift-click from a click. Key events update the same value.

`Modifiers::CAPS_LOCK` can be set on a key event with nothing held, so test for the keys you want with `contains` or `intersects` rather than comparing the whole set. A widget that needs the lock state without waiting for a key reads `EventCtx::caps_lock()`: the engine asks the backend's `caps_lock()` on every pass. Each key event updates the state too, so a backend that implements `caps_lock()` must set `CAPS_LOCK` on its key events to match. On `HeadlessBackend`, set the `caps_lock` field; it sets the flag on scripted key events for you.

## Rendering rules

The SDL backends share one design: one GPU texture per widget, repainted only when the widget is invalidated, frames composed by blitting, and text from the glyph atlas (see [GPU text](../concepts/gpu-text.md)). A widget whose color is not opaque (the default for most widgets) leaves its texture transparent, so its parent shows behind it; the texture holds premultiplied alpha, which keeps text edges the same on any background. SDL2's software renderer cannot blend premultiplied textures, so there the pixels are converted after painting; SDL3's can. Pushrod uses no OS-native menus, dialogs, or controls, except the system's Open and Save dialogs when an application [asks for them](../widgets/file-chooser.md#native-chooser-on-windows-and-macos), and the tray icon's menu on SDL3, which lives outside the window where the system is in charge (see [Tray icon and notifications](../guides/tray-and-notifications.md)). On a high-DPI display each texture is rendered at physical resolution and the glyphs are rasterized at the scaled font size, so nothing is stretched; see [Window resize and high-DPI rendering](../concepts/window-resize-and-high-dpi-rendering.md).

## GPU resets

Each SDL backend keeps every widget in a GPU texture and paints it again only when it changes. The GPU can take that work away, and SDL reports it with one of two events (SDL3 names them `SDL_EVENT_RENDER_TARGETS_RESET` and `SDL_EVENT_RENDER_DEVICE_RESET`):

| SDL event | Pushrod event | What was lost | When it happens |
|---|---|---|---|
| `SDL_RENDER_TARGETS_RESET` | `InputEvent::RenderTargetsReset` | The *contents* of every texture a widget paints into. The textures themselves are still valid. | Mostly on Windows, where Direct3D keeps no copy of that memory: Alt+Enter, the screensaver, Win+L and unlock, another program going full screen, a driver update, sleep and resume, and remote desktop. |
| `SDL_RENDER_DEVICE_RESET` | `InputEvent::RenderDeviceReset` | The GPU device itself, and with it *every* texture. | Direct3D 11 after a driver crash or update, and Android when the application goes to the background. |

Without handling, widgets would show black or garbage until something repainted them. Pushrod recovers by itself:

```mermaid
flowchart TD
    T[SDL_RENDER_TARGETS_RESET] --> TE[InputEvent::RenderTargetsReset]
    D[SDL_RENDER_DEVICE_RESET] --> F["The backend forgets every texture<br/>(widgets, frame, glyph atlas, images)<br/>without destroying them"]
    F --> DE[InputEvent::RenderDeviceReset]
    TE --> R[Engine repaints every widget on the next frame]
    DE --> R
    R --> E["EngineEvent::RenderReset { device }"]
```

1. **Targets reset.** The backend keeps its textures. The engine invalidates every widget, so the next frame paints each one into its texture again.
2. **Device reset.** Before it delivers the event, the backend *forgets* every GPU resource it holds: each widget's texture, the offscreen frame and its blur textures, the glyph atlas, and the cached images. It does not destroy them: the device already freed them, and destroying them again would be a double free. Each resource is created again the first time it is needed, and the engine repaints every widget as for a targets reset.
3. **Engine event.** Either way, the engine emits `EngineEvent::RenderReset { device }`, with `device` set to `true` for a device reset. Both events are delivered whatever the [event mask](../concepts/event-masks-for-the-run-loop-and-for-widgets.md).

Most applications need do nothing. An application that keeps **textures of its own** (drawn outside Pushrod's widgets) must handle the engine event:

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EngineEventKind};
use pushrod::geometry::size;

/// What the application keeps; `texture_ready` stands for its own GPU texture.
struct State {
    texture_ready: bool,
}

fn main() {
    let mut engine: Engine<State> = Engine::new(size(400, 300), 60);

    engine.on_engine_event_filtered(&[EngineEventKind::RenderReset], |state, _ui, event| {
        if let EngineEvent::RenderReset { device } = event {
            // `device: false`: the texture is still valid, but what was drawn in it is gone.
            // `device: true`: the texture itself is gone. Forget its handle without destroying
            // it, then create a new one.
            state.texture_ready = false;
            println!("GPU reset (device: {device}); redrawing our texture");
        }
    });
}
```

Redraw (and, after a device reset, recreate) the texture the next time you need it, exactly as Pushrod does for its own.

To test recovery without a GPU, simulate the events: `HeadlessBackend::simulate_render_targets_reset()` and `simulate_render_device_reset()` (see [Testing without a display](#testing-without-a-display)), or `Sdl2Backend::simulate_render_reset(device)`, which the next poll handles exactly as an event from SDL. `Sdl2Backend::texture_count()` (the same number as `live_textures()`) returns how many textures the backend holds, so a test can check that a reset leaks nothing; `pushrod_sdl2::ledger::textures_alive()` counts every texture created and not yet freed, and matches it unless a texture leaked. `Sdl2Backend::simulate_scale_factor(Some(scale))` makes the backend draw at another scale factor and report `ScaleChanged`, as when the window moves to another display. `Sdl3Backend` and `pushrod_sdl3::ledger` have the same methods.

## Logging

Pushrod writes nothing to the console. It reports what it does, and the errors it cannot return to you, through the [`log`](https://docs.rs/log) facade. A facade prints nothing until the application installs a logger, so a program that installs none stays silent.

Install a logger once, at the start of `main`. This example uses [`env_logger`](https://docs.rs/env_logger):

```rust title="src/main.rs"
fn main() {
    // Silent unless the RUST_LOG environment variable is set.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("off")).init();

    // ... build the engine and run it ...
}
```

Then filter by target with `RUST_LOG`:

```bash
# Texture creation, font loading and backend start from every Pushrod crate.
RUST_LOG=pushrod=debug cargo run -p pushrod-showcase

# Only warnings and errors from the SDL2 backend.
RUST_LOG=pushrod::sdl2=warn cargo run -p pushrod-showcase

# Per-frame details; very chatty.
RUST_LOG=pushrod=trace cargo run -p pushrod-showcase
```

| Level   | What it shows                                                                  |
| ------- | ------------------------------------------------------------------------------ |
| `warn`  | An error Pushrod could not return to you (a clipboard write, a window resize). |
| `info`  | The event loop starting (and, for `run`, stopping).                            |
| `debug` | Texture creation, font loading, and the backend starting.                      |
| `trace` | Per-frame details, such as each presented frame.                               |

Every message starts with a `[module::function]` prefix. The SDL2 backend logs under the target `pushrod::sdl2`, and the SDL3 backend under `pushrod::sdl3`.
