---
sidebar_position: 8
title: Working with an AI assistant
description: Chassis serves MCP to an AI assistant, on this computer only and behind a token, or over stdio. Its command catalog names every designer command, with typed arguments and a JSON schema, so an assistant, a script, or a test can run it with data, through undo, and see what changed.
---

# Working with an AI assistant

An AI assistant, a script, or a test can't click menus or drag widgets. To drive Chassis it has to call each command **by name, with data**, and know which arguments each command takes. The **command catalog** gives it that. An assistant reaches the catalog through the **MCP server** inside Chassis: it talks to the running Chassis, not to the project's files behind its back, and you see and can undo every change it makes.

## Letting an assistant connect

**Tools ▸ Assistant ▸ Allow Connections** turns the MCP server on and off. It is off until you turn it on. While it is on, the menu item is checked and the status bar shows the address, such as:

```text
Assistants can connect at http://127.0.0.1:47821/mcp
```

With the default settings, Chassis:

- **listens on this computer only**, on `127.0.0.1`, so no other computer can reach it;
- takes a **free port** the first time, and tries the same port again next time, so the address stays the same;
- answers at the path **`/mcp`**, with MCP's **Streamable HTTP** transport;
- refuses every request without the **token**: a random string of 64 hexadecimal digits, made the first time you turn the server on and kept. A client sends it as the header `Authorization: Bearer <token>`. A request without it, or with another token, gets `401 Unauthorized`.

Turning **Allow Connections** off closes every connection at once: a connected client's next request fails, and nothing listens any more. If the server can't start, for example because the port is taken, the item stays unchecked and the status bar says why.

### The Connect dialog

**Tools ▸ Assistant ▸ Connect…** puts everything a client needs in one place, so connecting takes under a minute.

![The Connect an Assistant dialog: a checked box reading Allow assistants on this computer to connect to Chassis; the address http://127.0.0.1:47821/mcp with a Copy button; the token as dots with Copy and Regenerate buttons; tabs for Claude Code, Claude desktop app, and Other MCP client, the Claude Code tab showing the claude mcp add command with a Copy button; the sentence that the assistant can read and change this project only and that Chassis sends nothing anywhere; and the status Waiting for a client, with Test and Done buttons](/img/screenshots/chassis-assistant-connect.png)

- **Allow assistants on this computer to connect to Chassis** is the same switch as **Allow Connections**. While it is off, the address says `Off`, the setup box says why, and the buttons that need a server are dimmed.
- **Address** is where clients connect. **Copy** puts it on the clipboard.
- **Token** is shown as dots. **Copy** puts the real token on the clipboard. **Regenerate** makes a new one and restarts the server with it; every client must then be set up again, and the status line says so.
- The **tabs** hold the exact setup, with your address and token already in it. **Copy** puts the shown tab's text on the clipboard.
- **Test** says whether a client has connected. Chassis counts every request that reached the server with the right token, so a request with a wrong token doesn't count. The status line reads `Status: waiting for a client` until one has, then `Status: a client has connected`. Press **Test** to see the answer at once, or `Status: no client has connected yet; run the setup, then press Test`.
- **Done** closes the dialog (**Return** or **Escape** too). It doesn't turn connections off.

```mermaid
flowchart LR
    menu["Tools ▸ Assistant ▸ Connect…"] --> dialog[Connect dialog]
    dialog -->|check the box| on[Server listens]
    on --> copy[Copy the setup of your client]
    copy --> client[Client connects]
    client -->|Test| ok[A client has connected]
```

#### Claude Code

Run this once in your project folder, with your address and token. The dialog fills both in:

```bash
claude mcp add --transport http chassis http://127.0.0.1:47821/mcp --header "Authorization: Bearer <token>"
```

#### Claude desktop app

The app starts local servers itself, so the entry runs [`mcp-remote`](https://www.npmjs.com/package/mcp-remote) (it needs Node.js), which passes the requests on to Chassis. Add the entry to `mcpServers` in `claude_desktop_config.json`, then restart the app:

```json
{
  "mcpServers": {
    "chassis": {
      "command": "npx",
      "args": ["-y", "mcp-remote", "http://127.0.0.1:47821/mcp", "--header", "Authorization:${AUTH}"],
      "env": { "AUTH": "Bearer <token>" }
    }
  }
}
```

#### Another MCP client

Any client that speaks Streamable HTTP can connect with the address and a bearer token:

```json
{
  "mcpServers": {
    "chassis": {
      "type": "http",
      "url": "http://127.0.0.1:47821/mcp",
      "headers": { "Authorization": "Bearer <token>" }
    }
  }
}
```

When you have turned the token requirement off in `settings.json`, the setup leaves the token out.

### What leaves your computer

The assistant can read and change **this project only**, and only by calling the commands of the catalog. **Chassis sends nothing anywhere.** The server listens on this computer, and the assistant is your own MCP client: what it sends to a model, and which model, is decided by that client and its settings, not by Chassis. Read your client's privacy terms before you connect a project you wouldn't paste into a chat. The dialog says the same in one sentence.

### Where the settings live

The assistant settings are **yours, not the project's**. They are kept with Chassis's other settings in `settings.json`, in your configuration folder (see [Workspace settings](./overview.md#workspace-settings)), under `assistant`, and never in the project. On macOS and Linux the file is readable by you only (`0600`), since it holds the token. Opening someone else's project can't turn the server on. Chassis remembers whether you left it on, and listens again when it next starts.

| Setting | Default | What it does |
|---|---|---|
| `allow_connections` | `false` | Chassis listens for assistants. **Allow Connections** sets it. |
| `address` | `"127.0.0.1"` | The address to listen on. |
| `port` | `0` | The port to listen on; `0` takes a free one. |
| `require_token` | `true` | Requests must carry the token. |
| `token` | made when first needed | The token. The Connect dialog shows it, and **Regenerate** replaces it. |
| `last_port` | the port taken last | Tried first next time, when `port` is `0`. |

### Over standard input and output

Some clients prefer to launch the server themselves. For them, run:

```bash
chassis --mcp-stdio path/to/project
```

Chassis opens the window with that project and serves MCP on standard input and output. Only the client that launched it can reach it, so it needs neither **Allow Connections** nor the token. It stops serving when the client closes standard input.

### What the assistant sees

When a client connects, Chassis gives it a short description of itself and of how Pushrod forms are made: widgets with types, names, positions, sizes, and properties, in containers that may have layouts, with events handled by Rust functions.

Its **tools** are the [read tools](#reading-the-project), which only look, the [code tools](#handlers-and-builds), which write handlers and build the project, and then the commands of the catalog, below: one tool per command, with the command's name, description, and argument schema; and last two [picture tools](#pictures-of-the-form). A tool call returns the command's outcome as JSON. A command the catalog refuses returns a tool error with the catalog's message, such as `` `form.add_widgte` is not a command; did you mean `form.add_widget`? ``.

### How a tool call runs

The server runs on its own thread. Each tool call is handed to the window, which runs it between frames, through the same undo history as the menus, and sends the result back. The window never waits for a client, so it goes on drawing while a request is out.

```mermaid
sequenceDiagram
    participant Client as MCP client
    participant Server as Server thread
    participant Window as Chassis window
    Client->>Server: tools/call, with the token
    Server->>Server: check the token
    Server->>Window: the tool call
    Window->>Window: run the command between frames, through undo
    Window-->>Server: what changed
    Server-->>Client: the tool result
```

The catalog lists every designer command. Each one has:

- a **name**, such as `form.add_widget`, `widget.set_property`, or `edit.undo`
- a **one-line description**
- a **JSON schema** of its arguments, derived from the command's typed argument struct

## Reading the project

An assistant can only help with what it can see, so it starts by looking. The read tools show it the project and, above all, the widget types and properties that exist, so it doesn't invent them. They change nothing, never touch the undo history, and answer in compact JSON.

| Tool | Arguments | What it returns |
|---|---|---|
| `project_info` | none | The package name and version, its resource file, how many forms it has, the open form, and how many of each resource. |
| `list_forms` | none | Each form: `name`, `id`, `root`, `widgets` (how many), and whether it is `open`. |
| `get_form` | `form`, `root`, `depth` (all optional) | A form's widget tree. |
| `list_widget_types` | none | Every widget type, by palette section: its registered `type` and its palette `name`. |
| `describe_widget_type` | `type` | One type's section, whether it holds widgets (`container`), its `properties` (name, kind, default), and its `events` (name, description, payload). |
| `get_selection` | none | The widgets selected on the design surface, and the rectangle around them. |
| `list_resources` | `kind` (optional): `strings`, `images`, `icons`, or `files` | Each resource's kind, ID, and name. |
| `get_resource` | `kind`, `id` | One resource: a string's text and translations, an image's size and format, an icon's image and caption, or a file's type, size, and text when it is short. |
| `get_build_errors` | none | The compiler errors of the last build, with the form and handler each is in. |

`describe_widget_type` takes a registered name such as `pushrod.button` or a palette name such as `Button`, whatever the case. Every type in the widget registry can be described: the standard widgets and the extra widgets of `pushrod-extra-widgets`.

### Reading a form

`get_form` writes each widget as an object with its `name`, `type`, and bounds (`x`, `y`, `width`, `height`, relative to its parent). It adds only what there is to say:

- `properties`: the properties that differ from a new widget of the type, such as `{"text":"OK"}`. A colour is `#rrggbb`; a property that points at a resource is `{"string":3}` or `{"image_resource":2}`.
- `layout` and `child_layout`: the layout a container applies, and how a child sits in it.
- `events`: the events that have a handler, as `{"event":"Clicked","handler":"on_ok_button_clicked"}`.
- `children`: the widgets inside it.

A large form doesn't have to be read whole. `depth` says how many levels to read below the starting widget (3 when left out), and `root` names the widget to start from. A widget cut short has `"truncated":true` and its `child_count`; read it with `get_form` and its name as `root`.

```json
{"form":"MainWindow","name":"MainWindow","type":"pushrod.panel","x":0,"y":0,"width":480,"height":320,
 "children":[{"name":"Box","type":"pushrod.panel","x":10,"y":20,"width":120,"height":36,"truncated":true,"child_count":1},
             {"name":"OkButton","type":"pushrod.button","x":10,"y":60,"width":120,"height":36,
              "properties":{"text":"OK"},"events":[{"event":"Clicked","handler":"on_ok_button_clicked"}]}]}
```

### Resources for clients that browse

The same data is offered as MCP resources, each a JSON document at a `chassis://` address:

| Address | The data of |
|---|---|
| `chassis://project` | `project_info` |
| `chassis://forms` | `list_forms` |
| `chassis://form/<name>` | `get_form` for that form |
| `chassis://widget-types` | `list_widget_types` |
| `chassis://widget-type/<type>` | `describe_widget_type` for that type |
| `chassis://selection` | `get_selection` |
| `chassis://resources/<kind>` | `list_resources` for `strings`, `images`, `icons`, or `files` |
| `chassis://build-errors` | `get_build_errors` |
| `chassis://api` | The [API summary](#the-api-summary), in Markdown (`text/markdown`) |

```mermaid
flowchart LR
    client[MCP client] -->|tools/call or resources/read| server[Server thread]
    server -->|posted to the UI thread| window[Chassis window]
    window --> read[Read tools]
    read --> project[Project and forms]
    read --> registry[Widget registry]
    read --> selection[Selection]
    read -->|compact JSON| client
```

## Handlers and builds

Half of a form is its behavior. The code tools let an assistant attach a handler to a widget's event, write its body, and check that it compiles. They use Chassis's own model of which event belongs to which widget: the handler of `OkButton`'s `Clicked` is `on_ok_button_clicked`, in the form's handler file `src/forms/main_window.rs`, as the [Code tab](./events-and-code.md) shows it.

| Tool | Arguments | What it does |
|---|---|---|
| `list_events` | `widget`; `form` (optional) | The widget's `type` and its `events`: each one's `event`, `description`, whether it is the `default`, its `handler` name, whether the handler exists (`has_handler`), whether it can have one of its own (`can_have_handler`), and the `params` the handler receives after `state` and `ui`. |
| `get_handler` | `widget`, `event`; `form` (optional) | The handler's `file`, and whether it `exists`; when it does, its `line`, `signature`, and `body`. Unsaved edits in the Code tab are included. |
| `set_handler` | `widget`, `event`, `body` | Replaces the handler's body on the open form, adding the handler first when there is none (`created`). Answers with the handler's `file`, `line`, and `body` now. |
| `get_state_type` | none | `AppState`, the application state every handler receives as `state`: its `file`, `line`, `definition`, `methods`, and the `handler_signature`. |
| `build` | none | Saves the project and builds it with `cargo build`, without running it. Answers when the build is done. |

`form` is a form's name; it is the open form when left out. An event's name is matched whatever its case, so `clicked` finds `Clicked`.

### A handler's body

A body goes in and comes out as the statements inside the braces, without the braces and without the function's indentation:

```json
{ "widget": "OkButton", "event": "Clicked", "body": "if !state.email.contains('@') {\n    state.error = \"Enter an e-mail address\".into();\n}" }
```

`set_handler` works as choosing the event in the inspector does (see [Create or open a handler](./events-and-code.md#create-or-open-a-handler)):

- The **Code tab** opens on the form's code, so you see what changes.
- A missing handler is **added first**, with the parameters its event passes, such as `checked: bool` for a check box's `Toggled`.
- Adding the handler and writing its body are each **one step of the Code tab's undo history**.
- The code is **unsaved** until **File ▸ Save**, `file.save`, or `build`, which saves first.
- A body that wouldn't parse, or that would end the function early (such as `}` followed by another function), is **refused**, and nothing changes.
- An event with no handler of its own, such as one handled only through `Engine::on_event`, is refused with the reason. Two events that share one registration method, such as `FocusGained` and `FocusLost`, share one handler; `get_handler` names it as `handled_by`.

### Building

`build` answers when the build has ended, not when it starts. The window keeps running while it waits, and the build shows in the output panel as **Run**'s does. It answers with:

```json
{
  "built": false,
  "summary": "Build failed: the errors are listed above",
  "errors": [
    { "file": "src/forms/main_window.rs", "line": 5, "column": 22, "code": "E0308",
      "message": "mismatched types", "form": "MainWindow", "handler": "on_ok_button_clicked" }
  ]
}
```

Each error names the `form` and the `handler` it is in, when it is in one. `get_build_errors` reads the last build's errors again. A build is refused while another build or the application is running; stop it with `run.stop` first. A project that can't be saved isn't built.

```mermaid
sequenceDiagram
    participant Client as MCP client
    participant Window as Chassis window
    participant Cargo as cargo build
    Client->>Window: build
    Window->>Window: save the project
    Window->>Cargo: start the build
    Cargo-->>Window: errors, each placed in its handler
    Window-->>Client: built, summary, errors
```

### The API summary

The resource `chassis://api` lists the methods of Pushrod's `Ui`, of the widget cache (`ui.widgets()`), and of the common widgets (button, check box, radio button, label, text field, text area, slider, spin box, combo box, list view, progress bar): each method's signature and the first sentence of its documentation. A handler written from it calls functions that exist. The summary is generated from Pushrod's source, not written by hand, so it matches the version of Pushrod that Chassis was built with.

### Edits made outside Chassis

An assistant that edits the handler files itself, such as Claude Code, needs none of these tools to write code. Chassis checks the open form's handler file every second, and when it has changed on disk, the Code tab reads it again (see [Changes made in another editor](./events-and-code.md#changes-made-in-another-editor)). Code you have edited and not saved is never replaced.

## A first session on the contacts sample

This walk-through uses the **Contacts sample** (**File ▸ New from Template… ▸ Contacts sample**, see [Getting started](./getting-started.md)). Open `ContactDialog` in the Designer, connect your assistant as above, and keep the Chassis window where you can see it: the assistant works in that window, and every change is one undo step.

1. **Connect.** Choose **Tools ▸ Assistant ▸ Connect…**, check **Allow assistants…**, copy the Claude Code command, and run it in the project's folder. Press **Test**; once the client has asked its first question, the status reads `Status: a client has connected`.
2. **Ask:** *add a phone field under e-mail.* The assistant calls `form.add_widget` for a label and a `Text Field`, a few pixels below the **Email** field, and `widget.set_property` to set the label's `text` to `Phone`. The new widgets appear on the form at once; **Edit ▸ Undo** takes each back.
3. **Ask:** *change the phone label's text to Mobile.* The assistant calls `widget.set_property` for the label's `text`.
4. **Ask:** *when OK is clicked, check that the e-mail has an @.* The assistant calls `list_events` for `OkButton` to learn the handler's name, `get_state_type` and the `chassis://api` resource to see what it can call, and `set_handler` to write the body of `on_ok_button_clicked`. The Code tab opens on the new handler. Then it calls `build`, and fixes the handler if `build` reports errors in it. A tool that sets a button's default, such as *make OK the default button*, is planned and comes later; until then, **Default** is a check box under **Behavior** in the inspector.
5. **Review.** Look at the form and the code. Use **Edit ▸ Undo** for anything you don't want (in the Code tab, it takes back the code), then **File ▸ Save**.

Turn **Allow Connections** off when you are done: every connection closes at once.

## The commands

| Name | Arguments | What it does |
|---|---|---|
| `form.create` | `name` | Adds an empty form to the project, as **Project ▸ Add Form…** does. |
| `form.open` | `name` | Opens a form of the project in the Designer. |
| `form.add_widget` | `type`, `x`, `y`; optional `width`, `height`, `name`, `container` | Places a widget on the open form, in the form or in a container. |
| `widget.set_property` | `widget`, `property`, `value` | Sets one property of a widget on the open form, as the inspector does. |
| `<menu>.<command>` | none | Runs a menu command, as its menu item does. |

Every command in the menus is in the catalog. Its name is the menu and the command, in lower case with underscores:

| Menu command | Catalog name |
|---|---|
| **File ▸ Save** | `file.save` |
| **Edit ▸ Undo**, **Edit ▸ Select All** | `edit.undo`, `edit.select_all` |
| **View ▸ Show Grid** | `view.toggle_grid` |
| **Form ▸ Align Left**, **Form ▸ Bring to Front** | `form.align_left`, `form.bring_to_front` |
| **Project ▸ Add Form…** | `project.add_form` |
| **Run ▸ SDL3** | `run.backend_sdl3` |
| **Help ▸ About Chassis** | `help.about` |

A menu command runs only when its menu item is enabled. For example, `edit.redo` is refused while there is nothing to redo.

### Arguments

`form.add_widget` takes:

- **`type`**: the palette name, such as `Button` or `Text Field`, or the registered name, such as `pushrod.button`. Case doesn't matter.
- **`x`, `y`**: the position in pixels, from the container's upper left-hand corner.
- **`width`, `height`** (optional): the size. When left out, the widget gets its type's own size, as when it is dropped from the palette.
- **`name`** (optional): the widget's name, such as `SaveButton`. When left out, the widget is numbered from its type, as `Button1`, `Button2`, and so on.
- **`container`** (optional): the name of the group box, frame, or panel to put the widget in. When left out, the widget goes on the form itself.

`widget.set_property` takes the widget's name (or the open form's name, for the form itself), the property's name, and the value. The value is JSON of the property's kind:

| Property kind | JSON value |
|---|---|
| true or false | `true`, `false` |
| whole number | `120` |
| number | `0.5` |
| text | `"Save"`, or a resource reference such as `"@strings.SAVE_TEXT"` |
| color | `"#336699"`, or `"#33669980"` with transparency |

## Running a command

`Catalog::run` takes a command's name and its arguments as a JSON object:

```rust
use chassis::commands::catalog::Catalog;
use serde_json::json;

let catalog = Catalog::new();
let outcome = catalog.run(
    state,
    ui,
    "form.add_widget",
    &json!({ "type": "Button", "x": 16, "y": 24 }),
)?;
```

`run` does three things, in this order:

1. **It checks the arguments.** The arguments must match the schema: no missing fields and no unknown ones. The widget type must be in the widget registry, the widget and property must exist, and the value must be of the property's kind. A widget of the type, made fresh, must also accept the value. When a check fails, nothing changes.
2. **It runs the command through undo.** `form.create`, `form.add_widget`, and `widget.set_property` are each one undo step. **Edit ▸ Undo**, or the `edit.undo` command, takes the step back, as it does for a change made with the mouse.
3. **It reports what changed.** The outcome lists each change. As JSON, it reads:

```json
{
  "command": "form.add_widget",
  "changes": [
    { "kind": "widget_added", "form": "ContactDialog", "name": "Button2", "type": "pushrod.button", "object": 3 }
  ]
}
```

| Change | What it holds |
|---|---|
| `form_created` | the new form's name |
| `form_opened` | the opened form's name |
| `widget_added` | the form, the new widget's name, its type, and its object number in the resource file |
| `property_changed` | the widget, the property, and its `old` and `new` values |
| `ran` | for a menu command, the undo step it made (`undo_step`), if any |

```mermaid
flowchart LR
    caller[Assistant, script, or test] -->|name and JSON| run[Catalog::run]
    run --> check[Check the arguments against the registry and the form]
    check -->|refused| error[Readable error, with a suggestion]
    check --> edit[Undoable edit]
    check --> menu[Menu command]
    edit --> undo[Undo stack]
    menu --> undo
    undo --> outcome[Outcome: what changed]
```

## Errors

An error says what was wrong. For a near miss, it also says what was probably meant:

| Asked for | Error |
|---|---|
| `form.add_widget` with `"type": "Buton"` | `` `Buton` is not a widget type; did you mean `Button`? `` |
| `form.add_widgte` | `` `form.add_widgte` is not a command; did you mean `form.add_widget`? `` |
| `widget.set_property` on `Buton1` | `` `Buton1` is not a widget on the open form; did you mean `Button1`? `` |
| `widget.set_property` with `"property": "txet"` | `` `txet` is not a property of `Button1`; did you mean `text`? `` |
| `"property": "enabled", "value": "yes"` | `` `widget.set_property`: `enabled` takes true or false, not "yes" `` |
| `form.add_widget` without `y` | `` `form.add_widget`: missing field `y` `` |
| `edit.redo` with nothing to redo | `` `edit.redo` cannot run now: its menu item is disabled `` |

A near miss is a name a few letters away: a letter left out, added, changed, or two letters swapped. Case doesn't count.

## Several commands as one undo step

`Catalog::run_group` runs several commands in order and records them as **one undo step**, under the name you give it:

```rust
use chassis::commands::catalog::{Catalog, Step};
use serde_json::json;

let steps = vec![
    Step {
        command: "form.add_widget".into(),
        arguments: json!({ "type": "Button", "x": 16, "y": 16, "name": "SaveButton" }),
    },
    Step {
        command: "widget.set_property".into(),
        arguments: json!({ "widget": "SaveButton", "property": "text", "value": "Save" }),
    },
];

Catalog::new().run_group(state, ui, "Add a Save button", &steps)?;
```

- A later step can use what an earlier one made, such as the new `SaveButton`.
- One **Edit ▸ Undo** takes the whole group back.
- If a step fails, the steps before it are taken back, nothing is recorded, and the error names the step: `` step 2: `colour` is not a property of `SaveButton`; did you mean `color`? ``
- A group can hold the edits (`form.create`, `form.add_widget`, `widget.set_property`) and `form.open`. Menu commands run on their own.

## Pictures of the form

A widget tree says what is on a form, not whether it looks right: overlapping widgets and awkward spacing show only in a picture. Two read-only tools return one as a PNG, in the tool result's image content. They change nothing, leave no undo step, and need no project to be saved first: the form is drawn as it is now, in the language the designer shows.

| Tool | Arguments | Returns |
|---|---|---|
| `view.render_form` | `width`, `height`, `labels`, `selection`, `max_size` | The open form, drawn off-screen. |
| `view.render_widget` | `name`, `max_size` | One widget's area. |

| Argument | Meaning |
|---|---|
| `width`, `height` | Draw the form at this size, from 1 to 8192 pixels. Anchored widgets follow, as they do when the preview window is resized. The form's own size when left out. |
| `labels` | `true` outlines every widget and writes its name on a badge (capitals; a name wider than the widget is cut short). The reply's `widgets` list gives each widget's `label` number, `name`, `type`, and rectangle (`x`, `y`, `width`, `height`, on the form). Off by default. |
| `selection` | `true` marks the widgets selected in the designer with a heavy blue outline. Off by default. |
| `max_size` | The longest side of the picture in pixels, from 16 to 4096; 1024 by default. A larger form is scaled down to fit, a smaller one is never scaled up. |
| `name` | The widget's name on the open form, such as `OkButton`. A name that is wrong gets the closest one in the error. |

The reply's text holds the picture's `width` and `height` in pixels, its `scale`, and the form's own size as `form_width` and `form_height`.

```mermaid
flowchart LR
    call[view.render_form] --> build[Build the form as the preview does]
    build --> size[Resize to width and height]
    size --> draw[Draw off-screen at the scale max_size allows]
    draw --> mark[Labels and selection marks]
    mark --> png[PNG, with the widget list]
```

The picture is flat, in Pushrod's style: solid fills and plain outlines, with no bevels, gradients, shadows, glass, or rounded corners.

:::note No text in the picture
The assistant's connection draws with Pushrod's software rasterizer, which paints fills, outlines, lines, and dithers but not text or images. A widget's caption is not in the picture, and the badges spell widget names with a small built-in letter shape for that reason. To read a caption, use the widget's properties.
:::

## Listing the catalog

`Catalog::entries` lists every command, and `Catalog::to_json` writes the list as JSON, one object per command with its `name`, `description`, and `input_schema`. This is the shape a tool list takes.
