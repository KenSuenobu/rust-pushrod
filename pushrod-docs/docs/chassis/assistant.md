---
sidebar_position: 8
title: Working with an AI assistant
description: Chassis serves MCP to an AI assistant, on this computer only and behind a token, or over stdio, and has a chat of its own for your own API key. Its tools read the project and edit forms and resources, one undo step per request. Every check is a setting with a safe default. Its command catalog names every designer command, with typed arguments and a JSON schema, so an assistant, a script, or a test can run it with data, through undo, and see what changed.
---

# Working with an AI assistant

An AI assistant, a script, or a test can't click menus or drag widgets. To drive Chassis it has to call each command **by name, with data**, and know which arguments each command takes. The **command catalog** gives it that. An assistant reaches the catalog through the **MCP server** inside Chassis: it talks to the running Chassis, not to the project's files behind its back, and you see and can undo every change it makes.

There are two ways to work with one: [let your own assistant connect](#letting-an-assistant-connect), or [chat inside Chassis](#chatting-inside-chassis) with your own API key. Both use the same tools, under the same [settings](#the-assistant-settings).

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

Each of these is a [setting](#the-assistant-settings), and so is every other check on this page.

### The Connect dialog

**Tools ▸ Assistant ▸ Connect…** puts everything a client needs in one place, so connecting takes under a minute.

![The Connect an Assistant dialog: a checked box reading Allow assistants on this computer to connect to Chassis; the policy line Review on, Confirms deletes, This computer, Token; the address http://127.0.0.1:47821/mcp with a Copy button; the token as dots with Copy and Regenerate buttons; tabs for Claude Code, Claude desktop app, and Other MCP client, the Claude Code tab showing the claude mcp add command with a Copy button; the sentence that the assistant can read and change this project only and that what is sent to a model is decided by your own client, not by Chassis; and the status Waiting for a client, with Test and Done buttons](/img/screenshots/chassis-assistant-connect.png)

- **Allow assistants on this computer to connect to Chassis** is the same switch as **Allow Connections**. While it is off, the address says `Off`, the setup box says why, and the buttons that need a server are dimmed.
- The **line under it** says what the assistant may do now, such as `Review on · Confirms deletes · This computer · Token`. The [Assistant panel](#the-assistant-panel) shows the same line, and [the settings](#the-assistant-settings) change it.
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

When you have turned [Require the token](#the-assistant-settings) off, the setup leaves the token out.

### What leaves your computer

The assistant can read and change **this project only**, unless you [list more folders or commands](#the-assistant-settings), and only by calling Chassis's tools. **Chassis sends nothing about a connected assistant's work anywhere.** The server listens on this computer, and the assistant is your own MCP client: what it sends to a model, and which model, is decided by that client and its settings, not by Chassis. Read your client's privacy terms before you connect a project you wouldn't paste into a chat. The dialog says the same in one sentence. Only the [chat inside Chassis](#what-is-sent) sends anything itself, and only with a key you gave it.

### The assistant settings

**Tools ▸ Assistant ▸ Settings…** opens the **Assistant** page of Chassis's settings. Every check, confirmation, and limit on this page of the documentation is a setting there, and the defaults are the safe values. **OK** keeps your changes, **Cancel** drops them, and **Restore Defaults** puts every setting back to its default (your token stays, so your clients go on working).

![The Settings dialog on its Assistant page: check boxes and choices for connecting, review, confirming, undo steps, validation, folders, commands, the address, the token, the indicator, the activity log, the six groups of tools, and the two limits. Review changes before applying is set to Forms only and marked with an exclamation mark. At the bottom are Restore Defaults, Cancel, and OK](/img/screenshots/chassis-assistant-settings.png)

| Setting | Default | Choices |
|---|---|---|
| **Allow assistants to connect** | Off | Off, On. The same switch as **Allow Connections**. |
| **Review changes before applying** `!` | On | **On**, **Off** (changes apply as they arrive), **Forms only**, **Code only**. See [Review changes before applying](#review-changes-before-applying). |
| **Confirm destructive actions** `!` | Always | **Always**, **Only outside review** (a deletion that waits for review doesn't ask; `edit.delete` and `edit.cut` never wait, so they do), **Never**. See [What asks first](#what-asks-first-and-what-is-never-allowed). |
| **Group each turn as one undo step** | On | On, or Off for one step per change. See [One request, one undo step](#one-request-one-undo-step). |
| **Validate against the widget registry** | Strict | **Strict** refuses unknown widget types and properties; **Lenient** accepts and marks them. See [Unknown types and properties](#unknown-types-and-properties). |
| **Folders the tools can reach** `!` | Project folder | The project's folder, plus the folders you list. See [`read_file`](#reading-the-project). |
| **Commands the build tool may run** `!` | The project's build | The project's build, plus the commands you list. See [Building](#building). |
| **Listen on** `!` | This computer only | This computer only, or an address and port, such as `192.0.2.10:47821`. |
| **Require the token** `!` | On | On, Off |
| **Show the connected indicator** `!` | On | On, Off. See [The indicator](#the-indicator). |
| **Keep the activity log** | This session | **Off** (the panel lists nothing), **This session**, **Saved with the workspace** (the newest 50 turns come back with the project, without **Undo**). |
| **Tools offered** | All | **Read**, **Edit forms**, **Edit resources**, **Edit code**, **Build**, and **Picture**, each on or off. With **Read** only, an assistant can look but not touch. |
| **Limits** | 200 calls a turn, 1024 px pictures | 1 to 10000 calls, and 16 to 4096 pixels. Only calls that can change something count, so an assistant can always look. |

Folders, commands, and an address are typed: choose the last option in the list, such as **Choose folders…**, and separate several with `;`. A folder is a whole path, such as `/home/user/shared`.

#### Lowering a protection

The settings marked `!` in the table protect you or your project. When you choose less than you had, Chassis asks first and says what becomes possible. **Cancel** is the default, so **Return** and **Escape** keep the protection:

![The question Turn off review? over the settings: The assistant's changes will be applied to your forms and code as they arrive. You can still undo each turn. The buttons are Cancel, the default, and Turn Off](/img/screenshots/chassis-assistant-lower.png)

A setting that protects less than its default has a `!` beside it on the page for as long as it does. Raising a protection never asks.

**Listening beyond this computer without the token** lets anyone on the network change your project, so it asks **every time** connections are switched on, and Chassis never starts it by itself: not when it starts, and not when you open another project.

#### A project's own rules

A project can carry rules for assistants in **`assistant.toml`**, beside its `Cargo.toml`. They can only **tighten** your settings, never loosen them, so opening someone else's project can't switch a check off. Every line is optional:

```toml
allow_connections = false          # no connections while this project is open
review_changes = "on"              # "on", "forms", or "code" must wait for review
confirm_destructive = "always"     # or "outside-review"
tools = ["read", "picture"]        # only these: read, edit-forms, edit-resources, edit-code, build, picture
validation = "strict"
folders = []                       # only these of your extra folders
commands = []                      # only these of your extra commands
local_only = true                  # listen on this computer only
require_token = true
show_indicator = true
max_calls = 100
max_picture = 512
```

- For each rule, the stricter of your setting and the project's holds. A rule that would allow more than your setting has no effect.
- The policy line in the panel and the Connect dialog ends with `Project rules` when the project tightened something.
- Chassis reads the file when the project opens. A file it can't read, or with a rule or a value it doesn't know, counts as the safe defaults, and the status bar says what is wrong.
- `allow_connections = false` pauses connections. They come back with the next project that allows them. A client launched with [`--mcp-stdio`](#over-standard-input-and-output) stays connected, but every call it makes is refused.
- How turns are grouped and how long the log is kept protect nothing, so a project has no say in them.

```mermaid
flowchart LR
    user[Your settings] --> policy[One policy]
    project["The project's assistant.toml"] -->|only tightens| policy
    policy --> server[Server: address, token, tools listed]
    policy --> tools[Tools: groups, folders, commands, validation, limits]
    policy --> review[Review, confirmations, undo steps]
    policy --> panel[Indicator, activity log, and the policy line]
```

The mockup for the settings is `docs/mockups/chassis-assistant-5.png` in the repository.

### Where the settings live

The assistant settings are **yours, not the project's**. They are kept with Chassis's other settings in `settings.json`, in your configuration folder (see [Workspace settings](./overview.md#workspace-settings)), under `assistant`, and never in the project. On macOS and Linux the file is readable by you only (`0600`), since it holds the token. Opening someone else's project can't turn the server on. Chassis remembers whether you left it on, and listens again when it next starts. A value it can't read gets its default.

| Setting | Default | On the settings page |
|---|---|---|
| `allow_connections` | `false` | **Allow assistants to connect** |
| `address`, `port` | `"127.0.0.1"`, `0` | **Listen on**; port `0` takes a free one |
| `require_token` | `true` | **Require the token** |
| `token` | made when first needed | Not there: the Connect dialog copies it, and **Regenerate** replaces it |
| `last_port` | the port taken last | Not there: it is tried first next time, when `port` is `0` |
| `review_changes` | `"on"` | **Review changes before applying**: `"on"`, `"off"`, `"forms"`, `"code"` |
| `confirm_destructive` | `"always"` | **Confirm destructive actions**: `"always"`, `"outside-review"`, `"never"` |
| `group_turns` | `true` | **Group each turn as one undo step** |
| `tools` | all six | **Tools offered**, by the words `assistant.toml` uses |
| `validation` | `"strict"` | **Validate against the widget registry**: `"strict"`, `"lenient"` |
| `folders`, `commands` | `[]` | **Folders the tools can reach**, **Commands the build tool may run** |
| `show_indicator` | `true` | **Show the connected indicator** |
| `keep_log` | `"session"` | **Keep the activity log**: `"off"`, `"session"`, `"workspace"` |
| `max_calls`, `max_picture` | `200`, `1024` | **Limits** |

### Over standard input and output

Some clients prefer to launch the server themselves. For them, run:

```bash
chassis --mcp-stdio path/to/project
```

Chassis opens the window with that project and serves MCP on standard input and output. Only the client that launched it can reach it, so it needs neither **Allow Connections** nor the token. A project whose [own rules](#a-projects-own-rules) have `allow_connections = false` still refuses its calls. It stops serving when the client closes standard input.

### What the assistant sees

When a client connects, Chassis gives it a short description of itself and of how Pushrod forms are made: widgets with types, names, positions, sizes, and properties, in containers that may have layouts, with events handled by Rust functions.

Its **tools** are the [read tools](#reading-the-project), which only look, the [code tools](#handlers-and-builds), which write handlers and build the project, the [write tools](#editing-the-project), which edit forms and resources, and then the commands of the catalog, below: one tool per command, with the command's name, description, and argument schema; and last two [picture tools](#pictures-of-the-form). A tool of a group you don't [offer](#the-assistant-settings) isn't in the list, and is refused if it is called anyway. A tool call returns the command's outcome as JSON. A command the catalog refuses returns a tool error with the catalog's message, such as `` `form.add_widgte` is not a command; did you mean `form.add_widget`? ``.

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

## Chatting inside Chassis

If you have no MCP client, or want one window for everything, use the chat in Chassis itself. You type a request where the form is, and the assistant changes the form through the same tools, reviews, and undo steps as a connected client. It is **optional, and off until you enter your own API key**.

![The Assistant chat in place of the inspector, right of ContactDialog: your message Add a Help button at the bottom left; the assistant's reply that it added HelpButton, with an Undo button and 1 change applied under it; a second message asking to check the e-mail when OK is clicked, and the reply being written, Writing on_ok_button_clicked; below, the line Context: ContactDialog, OkButton, a text area reading Ask for a change, and the Stop and Send buttons. The status bar reads Assistant: built in](/img/screenshots/chassis-assistant-chat.png)

Open it with the inspector's **Assistant** tab or **Tools ▸ Assistant ▸ Chat…**. It takes the place of the inspector; **×** goes back to it. A reply being written goes on while the chat is closed.

### Set up your key

The first time, the chat shows what it would send, and to whom, and asks for a key:

![The chat before a key is entered: a box headed What is sent, with the notice and a Get an API key link, and below it a field headed Your API key and the Save Key button](/img/screenshots/chassis-assistant-key.png)

1. Click **Get an API key** in the notice. It opens the [Claude Console](https://platform.claude.com/settings/keys) in your browser. Make a key there and copy it.
2. Paste it under **Your API key** and click **Save Key**. The field shows dots.

The key is kept in your operating system's **keychain**, under the name `pushrod-chassis`: the login keychain on macOS, the Credential Manager on Windows, and the Secret Service (such as GNOME Keyring or KWallet) on Linux. It is never written to the project or to Chassis's settings. Chassis doesn't look in the keychain before you open the chat, and your system may ask you to allow it. If the keychain can't be used, the chat says why and stays off.

**Tools ▸ Assistant ▸ Remove Chat Key** takes the key out of the keychain and turns the chat off. The status bar says when the key is gone, or why it could not be removed.

### What is sent

The notice in the chat reads:

> Chassis sends your messages to **Anthropic's Claude API**, with your own API key. With each one it sends the open form and what is selected. To answer, the assistant can also read the rest of the project (its forms, code, resources, and pictures of its forms) and the folders you listed in the assistant settings.
>
> Nothing is sent until you enter a key and press Send. The key is kept in your system's keychain, never in the project. Your account is charged for what is used.

- Each request repeats the conversation so far, since the model keeps nothing between requests.
- With **Read** switched off under **Tools offered**, only the names of the open form and the selection are attached, and the assistant can't read the project.
- With a [listed command](#building), the end of the command's output is sent when the assistant runs it.
- A project whose [own rules](#a-projects-own-rules) have `allow_connections = false` keeps the chat off too: **Send** stays dimmed, and the chat says why.

### Ask for a change

Type under the **Context** line and click **Send**, or press **Ctrl+Return** (**Cmd+Return** on macOS). **Return** alone starts a new line.

- **Context** names what goes with your message by itself: the open form, and the selected widget, or in the Code tab the handler the caret is in. So *make this wider* works on the selected widget.
- **The reply appears as it is written**, and says what the assistant is doing, such as `Writing on_ok_button_clicked…`. Chassis keeps working meanwhile: you can go on editing.
- **Under a reply** is what it changed. With [review](#review-changes-before-applying) on, **Apply** and **Discard** act on all the changes that wait, also those of other replies. Once they are applied, or with review off, each reply has an **Undo** for its own changes. Changes a connected client makes meanwhile are never counted under a reply.
- **Stop** ends the reply. What it already changed stays, with its **Undo**, and the model is told of the stop with your next message.
- **Tools ▸ Assistant ▸ New Chat** starts another conversation. Opening another project does too. A conversation isn't saved.

[The assistant settings](#the-assistant-settings) apply to the chat as they do to a client: review, the questions before a deletion, the tools offered, the folders, the commands, and the limits. A change to **Tools offered** is obeyed at once, but the model learns of it with the next **New Chat**. The settings about connecting (the switch, the address, and the token) don't concern the chat, which uses no connection to Chassis. Each message is one turn in the [Assistant panel](#the-assistant-panel) and one undo step, and the status bar says `Assistant: built in` while the chat has a key.

When something goes wrong, the reply says what to do: the key was not accepted, the network can't be reached, or the service is busy.

```mermaid
sequenceDiagram
    participant You
    participant Window as Chassis window
    participant Worker as Worker thread
    participant Claude as Claude API
    You->>Window: Send
    Window->>Worker: message, context, and tools
    Worker->>Claude: request, with your key
    Claude-->>Worker: words, as they are written
    Worker-->>Window: shown in the reply
    Claude-->>Worker: tool calls
    Worker->>Window: run between frames, as a client's
    Window-->>Worker: results
    Worker->>Claude: results
    Claude-->>Window: the finished reply
    You->>Window: Apply, Discard, or Undo
```

### Another provider

The chat talks to a model through the trait `chassis::assistant::provider::Provider`; `Claude` is the one that comes with Chassis. Another service, or a model on your own computer, is a type that implements it:

| Method | Gives |
|---|---|
| `account` | The name its key is kept under in the keychain |
| `receiver` | Who gets what is sent, for the notice |
| `key_page` | Where to get a key |
| `reply` | One reply to the conversation: it reports the text as it arrives, and returns the tool calls the model asks for. Chassis runs them. |

`ChatState::set_service` makes the chat use it. The mockup for the chat is `docs/mockups/chassis-assistant-4.png` in the repository.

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
| `read_file` | `path` | A file's text when it is short, or a folder's entries. The path is relative to the project's folder, or a whole path in a folder you [listed](#the-assistant-settings). Anywhere else, also through a link, is refused. |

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
| `build` | `command` (optional) | Saves the project and builds it with `cargo build`, without running it, or runs a `command` you listed. Answers when it is done. |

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

With `command`, `build` runs one of the [commands you listed](#the-assistant-settings) in the project's folder instead, such as `cargo test`. It must be exactly as you listed it, and it is run without a shell, so `;`, `|`, and `$` mean nothing. None is listed by default. The answer has the `command`, its `exit_code`, a `summary`, and the end of its `output`.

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

## Editing the project

The write tools change forms and resources. An assistant's edits are exactly as safe as yours: each write tool is made of [catalog commands](#the-commands), so it is checked the same way, goes through the same undo history, and shows on the canvas at once, with what it changed selected. The tools are coarse, so building a form takes a few calls, not hundreds.

| Tool | Arguments | What it does |
|---|---|---|
| `create_form` | `name` | Adds an empty form and opens it in the Designer. |
| `add_widget` | `type`; optional `name`, `parent`, `x`, `y`, `width`, `height`, `index`, `properties` | Adds a widget to the open form, in the form or in the container `parent`, with its properties set. |
| `set_properties` | `widget`, `properties` | Sets several properties of one widget at once. |
| `move_widget` | `widget`; optional `x`, `y`, `width`, `height`, `parent`, `index` | Moves or resizes a widget, or puts it in another container or place. Only what is given changes. |
| `delete_widget` | `widget` | Deletes a widget and the widgets inside it. Its handlers stay in the code, as [orphaned handlers](./events-and-code.md). |
| `set_layout` | `layout`; optional `widget` | Gives a container, or the open form when `widget` is left out, a `column`, `row`, or `form` layout, or `none`. |
| `rename` | `widget`, `name` | Renames a widget, and its handlers with it. |
| `add_resource` | `kind`, `name`; optional `text` | Adds a menu, string, image, icon, or file (`menus`, `strings`, `images`, `icons`, `files`). A string gets `text`. |
| `set_string` | `name`, `text` | Sets a string's text, adding the string when there is none of the name. A property set to `@strings.NAME` shows it. |
| `apply_form` | `form`, `widgets`; optional `root`, `layout` | Builds a whole form in one call. |

Every write tool also takes **`request`**: the request it is part of, in a few words, such as `add a Cancel button`.

- **`properties`** is an object of property names and values, such as `{"text": "Cancel", "enabled": false}`. Each value is JSON of the property's kind, as for [`widget.set_property`](#arguments).
- **`index`** is the widget's place among its container's widgets, from 0: the order a layout arranges them in, and the Tab order. Left out, a new widget goes last.
- **`x`** and **`y`** are 0 when left out, which suits a widget in a layout: the layout places it.
- A widget added without a `name` is numbered from its type, as `Button1`, `Button2`, and so on. The result says the name it got.

### One request, one undo step

The calls made for one of your requests share the same `request`, and are one turn in the [Assistant panel](#the-assistant-panel). A turn's changes are **one undo step**, named for the request: `Assistant: add a Cancel button`. **Edit ▸ Undo** takes them all back, and **Edit ▸ Redo** brings them back. An assistant never folds its edits into yours: when you edit in the middle of a turn, the rest of the turn is a step of its own.

Turn **Group each turn as one undo step** off in [the settings](#the-assistant-settings) for one step per change. Each change then has its own **Undo** in the panel, besides the turn's.

With [Review changes before applying](#review-changes-before-applying) on, the turn's edits wait for **Apply**, which records the ones you kept, as one step or one each.

### All or nothing

A call's commands run in order, as a group. If one is refused, the ones before it are taken back, nothing changes, and the error says which step failed and why:

```
`set_properties`: step 2 (widget.set_property): `txet` is not a property of `OkButton`; did you mean `text`?
```

### Building a whole form

`apply_form` creates the form when the project has none of the name, opens it, and replaces its widgets with the ones described. With `root`, it replaces the widgets of that container instead, and leaves the rest of the form alone. `layout` sets the layout of the form, or of `root`.

Each widget in `widgets` takes `type`, and optionally `name`, `x`, `y`, `width`, `height`, `properties`, and, for a group box, frame, panel, or palette layout such as `Column` or `Row`, a `layout` and the `children` inside it:

```json
{
  "request": "build a login dialog",
  "form": "LoginDialog",
  "layout": "column",
  "widgets": [
    { "type": "Label", "name": "Title", "properties": { "text": "Sign in" } },
    { "type": "Group Box", "name": "Fields", "layout": "form", "children": [
      { "type": "Text Field", "name": "UserField" },
      { "type": "Text Field", "name": "PasswordField" }
    ] },
    { "type": "Row", "name": "Buttons", "children": [
      { "type": "Button", "name": "CancelButton", "properties": { "text": "Cancel" } },
      { "type": "Button", "name": "SignInButton", "properties": { "text": "Sign In" } }
    ] }
  ]
}
```

The whole description is checked **before anything changes**: every type, every name (unique, UpperCamelCase, not taken), every property and value, and that only containers hold widgets or have a layout. If anything is wrong, the error says what, nothing changes, and no undo step is recorded:

```
`apply_form`: `Buton` is not a widget type; did you mean `Button`?
```

### Unknown types and properties

A widget type or property the widget registry doesn't have is refused, with the closest name when there is one. Your application may register widgets of its own, which Chassis doesn't know. Set **Validate against the widget registry** to **Lenient** in [the settings](#the-assistant-settings), and an unknown type or property is accepted as it is given, and marked: the result has `"unknown": true` on that change, and the review list says `(unknown type)` or `(unknown property)`.

- The form file holds exactly what was given, for your application's widget to read.
- The designer, the preview, and the pictures show a plain gray panel in the widget's place.
- The value of a property Chassis does know is still checked.

### What a write tool returns

The result lists what changed, as the [catalog reports it](#running-a-command), and the name of the undo step:

```json
{
  "undo_step": "Assistant: add a Cancel button",
  "changes": [
    { "kind": "widget_added", "form": "MainWindow", "name": "CancelButton", "type": "pushrod.button", "object": 4 },
    { "kind": "property_changed", "widget": "CancelButton", "property": "text", "old": "Button", "new": "Cancel" }
  ]
}
```

`undo_step` is `null` when the call changed nothing, such as giving a container the layout it already has.

```mermaid
flowchart LR
    call[Write tool call] --> steps[Catalog commands]
    steps --> group[Run as a group]
    group -->|a step refused| error[Error: nothing changed]
    group --> step[Undo step: Assistant: request]
    step --> listed[Listed in its turn, with an Undo]
    listed --> select[The canvas selects what changed]
```

## Watching, reviewing, and refusing

You always know when an assistant is working on your project, see what it did, and can refuse it. These safeguards are on from the start, and each is a [setting](#the-assistant-settings).

### The indicator

While a client is connected, the status bar says so, with the name the client gave when it connected:

```
contacts.prsc │ ContactDialog · 9 widgets │ No selection │ Assistant connected: Claude Code │ 1 change waiting for review │ Grid 8 px
```

The second field appears only while changes wait for review. Turning **Allow Connections** off disconnects every client, and the indicator goes away. While the [chat](#chatting-inside-chassis) has a key and no client is connected, the field reads `Assistant: built in`. A client launched with `--mcp-stdio` is gone when it closes its end.

With **Show the connected indicator** off, the status bar doesn't say that an assistant is connected. **Tools ▸ Assistant ▸ Activity…** still opens the panel.

### The Assistant panel

Click **Assistant connected**, or choose **Tools ▸ Assistant ▸ Activity…**, to open the Assistant panel down the right of the window, over the inspector. **×** closes it.

```
ASSISTANT                                     ×
Claude Code
Review on · Confirms deletes · This computer · Token
Add a Help button at the bottom left       Undo
   get_form  ContactDialog
   describe_widget_type  button
   add_widget  Button  HelpButton
   set_properties  HelpButton  text
   view.render_form
Make OK the default button                 Undo
   set_properties  OkButton  default

☑ Review changes before applying
[ Stop ]
```

- **The policy.** The line under the client's name says what it may do now, from [your settings and the project's rules](#the-assistant-settings).
- **Turns.** The calls an assistant makes for one of your requests are one turn, titled with its `request`. Calls that name no request (the read tools, the code tools, the catalog's commands) belong to the turn under way. Each turn lists its tool calls with their main arguments. With **Keep the activity log** off, nothing is listed.
- **The limit.** A turn makes at most 200 calls. Past that, a call is refused, and the assistant is told to say what is done and what is left.
- **Undo.** A turn's **Undo** takes all of its changes back. With **Group each turn as one undo step** off, every call that changed the project has its own **Undo** link too, so each change can be taken back on its own. The newest change is undone as **Edit ▸ Undo** would. An older one is undone by going back through the undo history to it, because many edits keep the whole file from before them, and then the assistant's later calls are made again from their arguments, so only the change you chose is gone. A later call that needed it (such as setting a property of a button you took back) can't be made again, and the status bar says so. When one of your own edits, or an applied review, came after it, those steps move to **Redo** instead, so **Edit ▸ Redo** brings them back and nothing is lost. A change already taken back says `Undone`.
- **Stop.** **Stop** refuses every further call of the turn that changes something. The assistant is told that you pressed Stop, and to ask you before going on. Looking (the read tools and pictures) still works. The next call that names a new `request`, or the client connecting again, starts a new turn.

### Review changes before applying

**Review changes before applying** is on until you turn it off, in the panel or in [the settings](#the-assistant-settings). **Forms only** and **Code only**, in the settings, hold one kind of change and apply the other as it arrives. While it is on:

- **Form and resource edits** show on the canvas at once, so you see them in place, but each changed widget is washed out and outlined in dots, and the edits stay out of the undo history. A banner over the Designer says how many changes wait, with **Apply** and **Discard**. The panel lists them under *Waiting for review*, one line per call, such as `+ Button  HelpButton  "Help"`, each with a check box.
- **Handler code** from `set_handler` is not written yet. The panel shows the handler's body before and after.
- **Apply** records the ticked changes of each request as one undo step, named for it (`Assistant: add a Help button`), or as one step each with **Group each turn as one undo step** off, then writes the ticked handler code. If you untick a change, Apply takes every held edit back and runs the ticked calls again. Many edits keep the whole file from before them, so one can't be taken out of the middle. A ticked call that needed an unticked one fails, and the status bar says why.
- **Discard** takes every held change back. Nothing is recorded.

The assistant gets an answer at once. A held call's result has `"undo_step": null` and `"review": "waiting for the person to apply or discard it in Chassis"`, so it knows the change is not final.

With review off, edits apply as they arrive, and the turn's **Undo** in the panel takes them back.

### What asks first, and what is never allowed

- **Deleting asks first.** Deleting a form or another resource (`project.delete_resource`), or a widget with others inside it (`delete_widget`, `widget.delete`, `edit.delete`, `edit.cut`, and `apply_form` when it replaces one), opens an alert naming the assistant and what goes: *Claude Code wants to delete the form AboutDialog*. The call waits for your answer. **Delete** goes on, and the deletion then waits for review or is an undo step, as any other change. **Cancel**, the default, tells the assistant you declined. A resource that something still uses is refused without asking. **Confirm destructive actions** in [the settings](#the-assistant-settings) can limit the question to deletions that don't wait for review, or switch it off. Deleting a single widget doesn't ask.
- **Only the open project.** Forms, handlers, and resources are named, and found inside the open project; only `read_file` takes a path, and it stays in the project's folder and the folders you list. The commands that would leave it, `file.new`, `file.new_from_template`, and `file.open`, are refused, and so is `run.run`, which runs the application. The `build` tool builds the project, and runs nothing but the commands you list. No setting changes the refused ones.
- **Only you quit, or save held changes.** `file.quit` is refused, and so is `file.save` while changes wait for review: held changes reach the project file only after you press **Apply**.

```mermaid
flowchart LR
    call[Tool call] --> offered{Is its group offered?}
    offered -->|no| refused
    offered -->|yes| outside{Leaves the project, runs the app, quits, or saves held changes?}
    outside -->|yes| refused[Refused, with the reason]
    outside -->|no| stopped{Turn stopped or at its limit?}
    stopped -->|yes| refusedStop[Refused, with the reason]
    stopped -->|no| destructive{Deletes a form, widget tree, or resource, and the settings say to ask?}
    destructive -->|yes| ask[Alert: Delete or Cancel]
    ask -->|Delete| review
    destructive -->|no| review{Review on for this kind?}
    review -->|yes| held[Shown dotted, waiting for Apply or Discard]
    review -->|no| step[Applied: one undo step per turn, or per change]
    held -->|Apply| step
    held -->|Discard| gone[Taken back]
```

The mockups for this part of Chassis are `docs/mockups/chassis-assistant-1.png` (the panel) and `docs/mockups/chassis-assistant-3.png` (review mode) in the repository.

## A first session on the contacts sample

This walk-through uses the **Contacts sample** (**File ▸ New from Template… ▸ Contacts sample**, see [Getting started](./getting-started.md)). Open `ContactDialog` in the Designer, connect your assistant as above, and keep the Chassis window where you can see it: the assistant works in that window, and every request is one undo step.

1. **Connect.** Choose **Tools ▸ Assistant ▸ Connect…**, check **Allow assistants…**, copy the Claude Code command, and run it in the project's folder. Press **Test**; once the client has asked its first question, the status reads `Status: a client has connected`.
2. **Ask:** *add a phone field under e-mail.* The assistant calls `add_widget` for a label, with its `text` set to `Phone`, and for a `Text Field`, a few pixels below the **Email** field, both with the request `add a phone field under e-mail`. The new widgets appear on the form at once, outlined in dots, and wait for you: press **Apply** in the banner to keep them. They are then one undo step, `Assistant: add a phone field under e-mail`, and **Edit ▸ Undo** takes both back.
3. **Ask:** *change the phone label's text to Mobile.* The assistant calls `set_properties` for the label's `text`. It can do only what the tools offer: it adds, moves, renames, and deletes widgets, sets their properties and layouts, builds whole forms, edits strings and other resources, writes handlers and builds, and runs menu commands (see [Editing the project](#editing-the-project), [Handlers and builds](#handlers-and-builds), and [The commands](#the-commands)).
4. **Ask:** *when OK is clicked, check that the e-mail has an @.* The assistant calls `list_events` for `OkButton` to learn the handler's name, `get_state_type` and the `chassis://api` resource to see what it can call, and `set_handler` to write the body of `on_ok_button_clicked`. The panel shows the handler before and after; press **Apply** to write it, and the Code tab opens on it. Then the assistant calls `build`, and fixes the handler if `build` reports errors in it. A tool that sets a button's default, such as *make OK the default button*, is planned and comes later; until then, **Default** is a check box under **Behavior** in the inspector.
5. **Review.** Look at the form and the code. Use **Edit ▸ Undo** for anything you don't want (in the Code tab, it takes back the code), then **File ▸ Save**.

Turn **Allow Connections** off when you are done: every connection closes at once.

## The commands

| Name | Arguments | What it does |
|---|---|---|
| `form.create` | `name` | Adds an empty form to the project, as **Project ▸ Add Form…** does. |
| `form.open` | `name` | Opens a form of the project in the Designer. |
| `form.add_widget` | `type`, `x`, `y`; optional `width`, `height`, `name`, `container` | Places a widget on the open form, in the form or in a container. |
| `widget.set_property` | `widget`, `property`, `value` | Sets one property of a widget on the open form, as the inspector does. |
| `widget.move` | `widget`; optional `x`, `y`, `width`, `height`, `container`, `index` | Moves or resizes a widget on the open form, or puts it in another container or place. |
| `widget.delete` | `widget` | Deletes a widget, and the widgets inside it, from the open form. Its handlers stay. |
| `widget.set_layout` | `layout`; optional `widget` | Gives a container, or the open form, a `column`, `row`, or `form` layout, or `none`. |
| `widget.rename` | `widget`, `name` | Renames a widget on the open form, and its handlers with it. |
| `resource.add` | `kind`, `name` | Adds an empty menu, string, image, icon, or file to the project. |
| `resource.set_string` | `name`, `text` | Sets a string's text, adding the string when there is none of the name. |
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

1. **It checks the arguments.** The arguments must match the schema: no missing fields and no unknown ones. The widget type must be in the widget registry and the property must exist (unless you accept [unknown ones](#unknown-types-and-properties)), the widget must exist, and the value must be of the property's kind. A widget of the type, made fresh, must also accept the value. When a check fails, nothing changes.
2. **It runs the command through undo.** Each edit (every command but `form.open` and the menu commands) is one undo step. An edit that would change nothing, such as a layout the container already has, records none. **Edit ▸ Undo**, or the `edit.undo` command, takes the step back, as it does for a change made with the mouse.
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
| `widget_added` | the form, the new widget's name, its type, and its object number in the resource file; `unknown` when the registry has no such type |
| `property_changed` | the widget, the property, and its `old` and `new` values; `unknown` when the widget has no such property |
| `widget_moved` | the widget, its `container` and `index` there, and its `x`, `y`, `width`, and `height` |
| `widget_deleted` | the form, the widget, and the names of every widget `deleted` with it |
| `layout_set` | the container (or the form), and its `old` and `new` layouts |
| `widget_renamed` | the widget's `old` and `new` names |
| `resource_deleted` | the `resource` kind, such as `form`, and its name |
| `resource_added` | the `resource` kind, such as `strings`, its name, and its ID |
| `string_set` | the string's name, and its `old` text (`null` when the string was added) and `new` text |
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
- A group can hold every command but the menu commands: the edits and `form.open`. Menu commands run on their own.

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
| `max_size` | The longest side of the picture in pixels, from 16 to the limit in [the settings](#the-assistant-settings), which is 1024 by default. The limit when left out. A larger form is scaled down to fit, a smaller one is never scaled up. |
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
