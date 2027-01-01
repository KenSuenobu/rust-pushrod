---
sidebar_position: 15
title: Devtools
description: Let a tool on the same computer read the widget tree, properties, events, and frame statistics of your running application, in development builds only.
---

# Devtools

The **devtools agent** lets a tool on the same computer look into your application while it runs: its widget tree, each widget's properties, its events, and its frame statistics. The tool can also flash the widgets that repaint, change a property, draw an outline around a widget, let you pick one with the pointer, and swap a changed form into the window. [Chassis](../chassis/debugging.md#the-devtools-agent) starts the agent in the projects it makes, and its [live inspector](../chassis/live-inspector.md) is such a tool; you can use it in any Pushrod application, and write your own tool for it.

:::warning Development only

The agent gives whoever connects control of your widgets. It is made for your own computer, while you develop:

- It exists only in builds with **debug assertions** (`cargo build`, `cargo run`). A release build has none of its code, even with the feature turned on.
- It listens on a local socket. Nothing listens on the network.
- Every request without the token is refused. The token is random, new on every run, and written to a file only you can read.

Don't ship a build with debug assertions and the agent to your users.

:::

## Turn it on

Add the `devtools` feature of `pushrod`, which is off by default:

```toml
[dependencies]
pushrod = { version = "1", features = ["devtools"] }
```

Start the agent first thing in `main`, before the engine runs:

```rust
fn main() {
    #[cfg(debug_assertions)]
    pushrod::devtools::start();

    // Build the engine and run it as usual.
}
```

The `#[cfg(debug_assertions)]` is needed: in a release build `pushrod::devtools` does not exist. That is all. The agent serves every window of the application until it exits, and calling `start` again does nothing.

| Build | The `devtools` feature | The agent |
|---|---|---|
| `cargo build`, `cargo run` | on | Starts |
| `cargo build`, `cargo run` | off | No `pushrod::devtools`: leave the call out, or put it behind a feature of your own |
| `cargo build --release` | on or off | None of its code is in the program |

If the socket or the connection file can't be made, the application runs without the agent, and a warning is logged through the `log` crate.

`[profile.dev] debug-assertions = false`, or the same for the `pushrod` package alone, removes the agent from debug builds too; `[profile.release] debug-assertions = true` puts it into release builds.

## How a tool connects

`start` writes the **connection file**, `chassis/devtools.json`, into the Cargo target directory the program was built in (usually `target/chassis/devtools.json`):

```json
{
  "name": "pushrod-devtools-4242.sock",
  "namespaced": true,
  "pid": 4242,
  "protocol": 1,
  "token": "5f1c…",
  "transport": "local_socket"
}
```

| Key | Meaning |
|---|---|
| `transport` | `local_socket`: a Unix domain socket, or a named pipe on Windows. `tcp`: a TCP socket on `127.0.0.1`, used only when no local socket can be made. |
| `name`, `namespaced` | With `local_socket`: the socket's name. `namespaced` is `true` for a name in the system's socket namespace (Linux, Windows) and `false` for a file path (macOS). In Rust, the [`interprocess`](https://crates.io/crates/interprocess) crate connects to both. |
| `address` | With `tcp`: the address, such as `127.0.0.1:49152`. |
| `token` | What `hello` must carry: 32 hexadecimal digits, shortened above. |
| `pid` | The application's process ID. A file left by an application that has exited names a process that is gone. |
| `protocol` | The version of the messages, `1`. |

The file is replaced each time an application starts, so it describes the one started last.

## Messages

Each message is **one JSON object on one line**. A request names a `method`, and may carry an `id` and `params`. The reply repeats the `id`, and has either a `result` or an `error`:

```json
{"id": 1, "method": "hello", "params": {"token": "5f1c…", "protocol": 1}}
{"id": 1, "ok": true, "result": {"protocol": 1, "pushrod": "1.2.2", "pid": 4242, "windows": [1]}}
{"id": 2, "method": "tree", "params": {"window": 9}}
{"id": 2, "ok": false, "error": {"code": "unknown_window", "message": "no window has ID 9"}}
```

Send `hello` with the token first. Until then, every other request is refused with `unauthorized`, and a `hello` with a wrong token closes the connection.

| Method | Parameters | Result |
|---|---|---|
| `hello` | `token`; `protocol` (optional, must be `1`) | `protocol`, `pushrod` (the version), `pid`, `windows` (the IDs of the open windows) |
| `tree` | | `window`, `focused`, and `widgets` (see [The widget tree](#the-widget-tree)) |
| `get_properties` | `widget` | `widget`, and `properties`: each with `name`, `kind`, `value` |
| `set_property` | `widget`, `name`, `value` | `widget`, `name`, `changed` |
| `subscribe_events` | `enabled` (optional, `true`); `kinds` (optional) | `subscribed`, `kinds` |
| `stats` | `since` (optional) | See [Frame statistics](#frame-statistics) |
| `highlight` | `widget`, or `null` to remove the outline | `highlighted` |
| `pick` | `enabled` (optional, `true`) | `picking` (see [Pick](#pick)) |
| `repaint_overlay` | `enabled` (optional, `true`) | `enabled` (see [Repaint overlay](#repaint-overlay)) |
| `reload_form` | `bytes` (base64) or `path`; `form` (optional) | `forms` (see [Reload a form](#reload-a-form)) |
| `snapshot` | | `forms`, `window`, `focus`, `values` (see [Snapshot and restore](#snapshot-and-restore)) |
| `restore` | `snapshot`: what `snapshot` answered | `forms`, `window`, `focus`, `values`: what was restored |

Every method but `hello` also takes an optional `window`, one of the IDs `hello` listed. Without it, the request goes to the first window.

| Error code | Meaning |
|---|---|
| `unauthorized` | No `hello` with the right token yet |
| `invalid_request` | Not JSON, no `method`, or a parameter that is missing or of the wrong kind |
| `unknown_method` | The agent has no such method |
| `unsupported_version` | `hello` named a `protocol` other than `1` |
| `unknown_window` | No window has that ID, or no window is open yet |
| `unknown_widget` | No widget has that ID |
| `invalid_property` | The widget has no such property, the value is of the wrong kind, or the widget refuses it |
| `reload_failed` | The form file of `reload_form` can't be read or loaded; the window is unchanged |

A request line may be up to 1 MiB long.

### The widget tree

`tree` lists every widget of the window, in the order they were added:

```json
{
  "id": 3,
  "parent": 0,
  "children": [4, 5],
  "type": "pushrod_widgets::button::Button",
  "name": "save_button",
  "bounds": {"x": 20, "y": 200, "w": 96, "h": 28},
  "origin": {"x": 20, "y": 200},
  "flags": {
    "hidden": false,
    "enabled": true,
    "focusable": true,
    "focused": false,
    "invalidated": false,
    "own_texture": true
  }
}
```

| Key | Meaning |
|---|---|
| `id`, `parent`, `children` | The widget's ID, its parent's (`null` for the root), and its children's |
| `type` | The Rust type's name, from `Widget::type_name` |
| `name` | The widget's name, or `null` |
| `bounds` | Position and size in window coordinates |
| `origin` | Position relative to the parent |
| `flags` | `hidden`, `enabled`, `focusable`, `focused`; `invalidated` (waiting to be repainted); `own_texture` (it has a texture of its own, see [layers](../concepts/layers-and-invalidation.md)) |

### Properties

`get_properties` lists what [property introspection](../forms/property-introspection.md) lists: every property's `name`, `kind`, and `value`.

| `kind` | `value` in JSON |
|---|---|
| `bool` | `true` or `false` |
| `int` | A whole number |
| `float` | A number |
| `text` | A string |
| `color` | `{"r": 255, "g": 0, "b": 170, "a": 255}`; `a` may be left out for an opaque color |

`set_property` changes one property, exactly as `Engine::set_widget_property` does: the widget repaints in the next frame, and the application's callbacks hear `EngineEvent::PropertyChanged`. `changed` is `false` when the widget already had the value.

```json
{"id": 4, "method": "set_property", "params": {"widget": 3, "name": "width", "value": 120}}
{"id": 4, "ok": true, "result": {"widget": 3, "name": "width", "changed": true}}
```

### Events

After `subscribe_events`, the agent sends a line for each event of the engine's event stream, in every window: what the application's callbacks receive, in the same order.

```json
{"id": 5, "method": "subscribe_events", "params": {"kinds": ["Clicked", "Engine"]}}
{"id": 5, "ok": true, "result": {"subscribed": true, "kinds": ["Clicked", "Engine"]}}
{"event": "Clicked", "window": 1, "widget": 3, "debug": "Clicked { id: 3, button: Left, count: 1 }"}
```

| Key | Meaning |
|---|---|
| `event` | The event's kind: the name of its `EventKind`, such as `Clicked`, `TextChanged`, or `Engine` |
| `window` | The window the event happened in |
| `widget` | The widget the event concerns, or `null` |
| `engine` | For an engine event, its kind, such as `PropertyChanged` |
| `debug` | The whole event, as Rust's `Debug` writes it. For reading; its format is not part of the protocol. |

`kinds` names the kinds you want; without it you get every event, pointer movement and animation ticks included. Event lines have no `id`, and arrive between replies. `{"enabled": false}` stops them. Nobody subscribed costs the application nothing.

### Frame statistics

```json
{
  "window": 1,
  "widgets": 42,
  "frames": 310,
  "frame_time_us": 820,
  "average_frame_time_us": 905,
  "longest_frame_time_us": 6410,
  "invalidations": 517,
  "texture_count": 12,
  "texture_bytes": 1843200,
  "texture_budget": 268435456,
  "recent": [
    {"frame": 310, "age_ms": 40, "time_us": 820, "invalidated": [7], "repainted": 3}
  ]
}
```

| Key | Meaning |
|---|---|
| `widgets` | How many widgets the window has |
| `frames` | How many frames were drawn since the window opened. An idle window draws none. |
| `frame_time_us`, `average_frame_time_us`, `longest_frame_time_us` | How long the last frame, the average frame, and the slowest frame took to paint and present, in microseconds |
| `invalidations` | How many textures were repainted since the window opened: what the invalidations cost |
| `texture_count`, `texture_bytes` | The widget textures the window keeps, and the memory they take |
| `texture_budget` | The most bytes of texture the window keeps (`set_texture_budget`), or `null` for no limit |
| `recent` | The last frames, oldest first, at most 600 |

Each entry of `recent` has its number `frame`, how long ago it was drawn (`age_ms`), its `time_us`, the IDs of the `invalidated` widgets it painted (those that asked to be repainted), and `repainted`, the number of widgets it painted, counting those that share a texture with one of them. Send `{"since": 310}` to get only the frames after number 310.

### Highlight

`highlight` draws a 2-pixel magenta outline around a widget, over everything else, until another `highlight` moves it or `{"widget": null}` removes it. The widget itself is not repainted.

### Repaint overlay

`repaint_overlay` outlines every widget that asks to be repainted with an orange dithered (checkerboard) outline for 250 ms, so a widget that repaints all the time stays outlined. The outlines repaint no widget, but a frame with one is composed whole, so it can take longer than usual. `{"enabled": false}` turns it off; so does disconnecting. Like the other requests, it covers one window.

### Pick

`pick` lets the user choose a widget with the pointer. While a window is picking, the agent outlines the widget under the pointer, and a press picks it. The application does not see the press, so picking a button does not click it; disabled widgets can be picked too, and a part of a widget (the arrow of a spin box) picks the widget. Then the agent sends one line, stops picking, and leaves the outline where it is:

```json
{"id": 6, "method": "pick", "params": {"window": 1}}
{"id": 6, "ok": true, "result": {"picking": true}}
{"picked": 3, "window": 1}
```

`picked` is `null` when the user pressed Escape in the application instead. `{"enabled": false}` stops picking and removes the outline; so does disconnecting. Each request covers one window: to pick in any of several, send `pick` for each.

### Reload a form

`reload_form` swaps a changed form file into the window, as [`Engine::reload_form`](../forms/loading-forms.md#reload-a-form-in-place) does. A widget the new file still has stays, with what the user typed into it, its focus, and its callbacks; only what the file changed is applied to it.

| Parameter | Meaning |
|---|---|
| `bytes` | The form file, in base64 (the standard alphabet; padding may be left out) |
| `path` | Or the path of a form file the application reads itself. Give `bytes` or `path`, not both. |
| `form` | The name of the one form to reload. Without it, every form loaded in the window that the file has is reloaded. |

A request line holds at most 1 MiB, so a form file larger than about 700 KiB needs `path`.

```json
{"id": 7, "method": "reload_form", "params": {"path": "/home/user/contacts/app.prsc"}}
{"id": 7, "ok": true, "result": {"forms": [{
  "form": "main",
  "kept": [{"id": 1, "name": "PANEL"}, {"id": 2, "name": "NAME_FIELD"}],
  "added": [{"id": 5, "name": "EMAIL_FIELD"}],
  "removed": [{"id": 3, "name": "NOTES_AREA"}],
  "unbound_events": [{"widget": 5, "name": "EMAIL_FIELD", "event": "TextChanged"}]
}]}}
```

| Key | Meaning |
|---|---|
| `form` | The form's name |
| `kept` | The widgets that stayed: the same widgets, with the same IDs |
| `added` | The widgets built from the new file, also those that replaced a widget that could not take a change |
| `removed` | The widgets taken out of the window; their IDs are gone |
| `unbound_events` | For each added widget that has an ID symbol, the events no callback is registered for: the application needs new code, or a restart, to hear them |

Each widget has its `id` and its `name`, the name of its ID symbol in the form file, or `null`. A removed widget's `name` is the one it had before.

The reload is all or nothing. A file that can't be read or loaded, a `form` that isn't loaded in the window, or a file with none of the window's forms is refused with `reload_failed`, and the message says what is wrong; nothing in the window changes. With several forms, all are reloaded or none. Requests sent after `reload_form` are answered after it, so a `tree` that follows shows the reloaded form.

## Your code stays on the UI thread

The agent's socket threads only read requests and write replies. Each request waits in a queue; the engine of its window takes it between two frames, on the UI thread, where all your widget code runs. A waiting request wakes an idle run loop, so the answer comes at once.

```mermaid
sequenceDiagram
  participant C as Client (Chassis)
  participant A as Agent (socket threads)
  participant E as Engine (UI thread)
  C->>A: hello {token}
  A-->>C: protocol, windows
  C->>A: tree
  A->>E: queue the request, wake the loop
  E-->>A: widget tree (between frames)
  A-->>C: tree reply
```

It works the same with `Engine::run`, with `Engine::next_event`, and with the windows of an `App`.

## A client in Rust

A client needs the `interprocess` and `serde_json` crates:

```rust
use interprocess::local_socket::traits::Stream as _;
use interprocess::local_socket::{GenericFilePath, GenericNamespaced, Stream, ToFsName, ToNsName};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};

fn main() -> std::io::Result<()> {
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string("target/chassis/devtools.json")?)?;
    let name = file["name"].as_str().unwrap_or_default();
    let name = if file["namespaced"] == json!(true) {
        name.to_ns_name::<GenericNamespaced>()?
    } else {
        name.to_fs_name::<GenericFilePath>()?
    };
    let mut lines = BufReader::new(Stream::connect(name)?);
    let mut ask = |request: Value| -> std::io::Result<String> {
        let mut reply = String::new();

        lines.get_mut().write_all(format!("{request}\n").as_bytes())?;
        lines.read_line(&mut reply)?;
        Ok(reply)
    };

    ask(json!({ "id": 1, "method": "hello", "params": { "token": file["token"] } }))?;
    print!("{}", ask(json!({ "id": 2, "method": "tree" }))?);
    Ok(())
}
```

This client handles the `local_socket` transport; for `tcp`, connect a `TcpStream` to `address` and send the same lines.

## Snapshot and restore

`snapshot` reads what a person would miss after a rebuild: the forms that are open, the window's position and size, the focused widget, and the values of the named widgets that differ from the form file (the properties `text`, `value`, `checked`, `selected`, and `selected_index`). Chassis asks for it before it stops the application to rebuild it, and sends it to the new one with `restore`.

```json
{"id": 8, "method": "snapshot"}
{"id": 8, "ok": true, "result": {
  "forms": ["details"],
  "window": {"x": 120, "y": 80, "w": 640, "h": 480, "maximized": false, "display": 0},
  "focus": {"form": "details", "name": "email_field"},
  "values": [{"form": "details", "name": "name_field", "property": "text", "value": "Jane Doe"}]
}}
```

`restore` puts back what still matches: a form that is not open, a widget the form no longer names, or a value the widget refuses is left alone. The reply counts what was restored: `{"forms": ["details"], "window": true, "focus": true, "values": 1}`. The window moves when the next frame is drawn. A `restore` without a `snapshot` is refused with `invalid_request`. Like `reload_form`, both are answered in turn with the requests around them.
