---
sidebar_position: 7.6
title: Debugging
description: Debug a Chassis project in VS Code or RustRover with one click, and jump from Chassis to the same file and line in your IDE.
---

# Debugging

Chassis has no debugger of its own. VS Code and RustRover already debug Rust well, so Chassis sets them up for you: it writes the **debug configurations** they read, and keeps them current as your project changes. Open the project's folder in your IDE, and debugging is one click.

| IDE | What Chassis writes | Where you start it |
|---|---|---|
| **VS Code** | An entry named `Chassis: <binary>` in `.vscode/launch.json`, for the CodeLLDB or `lldb-dap` extension | **Run and Debug**, then the green arrow, or **F5** |
| **RustRover**, and other IntelliJ IDEs with Rust support | A shared run configuration, `.idea/runConfigurations/Chassis__<binary>.xml` | The run menu at the top right, then **Debug** |

The configurations start your project's program (the first `[[bin]]` of `Cargo.toml`, or else the package) with the **run settings**: the arguments, environment, and working directory that **Run** in Chassis uses too.

## Open in your IDE

Chassis's editor is deliberately light. When you need more, go to the same place in your IDE with one click. The IDE is the **Preferred IDE** of [Debug Settings](#debug-settings).

![The Chassis window with the Code tab showing the handler on_ok_button_clicked, the toolbar button Debug in VS Code next to Run, and the button Open in VS Code above the code](/img/screenshots/chassis-open-in-ide.png)

| Where you are | What you do | What the IDE shows |
|---|---|---|
| The **Code** tab | **Click Open in VS Code** above the code, or **press Ctrl+Alt+O** (**Cmd+Option+O** on macOS) | The file, at the caret's line and column |
| The **error list** of a failed build | **Right-click an error**, then **click Open in VS Code** | The error's file, line, and column, also for files the Code tab does not show, such as `src/main.rs` |
| The **design surface** | **Right-click a widget**, then **click Go to Handler in VS Code** | The widget's handler (the default event's, when it has one). The Code tab shows it too. |
| The **toolbar**, next to **Run** | **Click Debug in VS Code** | The project, with Chassis's configuration ready: **press F5** |

The buttons carry the name of your IDE, such as **Debug in RustRover**. In the **Run** menu and the command palette the commands are **Debug in IDE** and **Open in IDE**. With **Preferred IDE** set to **None**, the buttons are hidden, the menu commands are disabled, and **Run** works as always.

Chassis saves unsaved changes first, so the IDE shows what you see. It starts the IDE with the IDE's own command-line launcher, naming the project's folder, so the IDE opens the project if it isn't open yet:

```text
code <project> --goto <file>:<line>:<column>
rustrover <project> --line <line> --column <column, counted from 0> <file>
```

```mermaid
flowchart LR
    click[Button, shortcut, or menu] --> save[Save unsaved changes]
    save --> find[Find the IDE's command]
    find -->|found| open[The IDE opens the file at the line]
    find -->|not found| say[The status bar says so]
```

Chassis finds the command on your `PATH`, or on macOS inside the IDE in `Applications`. If it can't, the status bar says which IDE could not be started: add its command to `PATH` (in VS Code, **Shell Command: Install 'code' command in PATH**; in a JetBrains IDE, **Tools ▸ Create Command-line Launcher**).

**Debug** also moves Chassis's entry to the top of `launch.json`, so VS Code selects it. VS Code remembers the configuration you last chose in a project; if you chose another one there, pick `Chassis: <binary>` again in **Run and Debug**.

## Debug Settings

**Choose Run ▸ Debug Settings…** to change how your application runs, and how Chassis sets up your IDE:

![The Debug Settings dialog: a Run group with Arguments set to --members "Club Members.csv", Environment set to RUST_LOG=debug with the help NAME=value, separated by spaces, and an empty Working directory with the help Relative to the project; empty for its folder. A Debugging group with Preferred IDE choices VS Code (chosen), RustRover, Another IntelliJ IDE, and None, the line No IDE detected, Generate for check boxes VS Code (.vscode/launch.json) and RustRover (.idea/runConfigurations), both checked, and Debugger (VS Code) with lldb-dap and CodeLLDB (chosen). OK and Cancel buttons](/img/screenshots/chassis-debug-settings.png)

| Setting | What it does |
|---|---|
| **Arguments** | What the application is given, separated by spaces. Quotes keep spaces inside one argument: `--open "My File.txt"`. |
| **Environment** | Variables added to the application's environment, as `NAME=value` separated by spaces, such as `RUST_LOG=debug`. |
| **Working directory** | The folder the application starts in, relative to the project. Empty for the project's folder. |
| **Preferred IDE** | VS Code, RustRover, another IntelliJ IDE, or none. The line under it names the IDEs Chassis found on this computer. |
| **Generate for** | Which IDEs get configurations. Uncheck one and Chassis stops writing its file; the file stays as it was. |
| **Debugger (VS Code)** | **CodeLLDB** builds with Cargo itself. **lldb-dap** runs `target/debug/<binary>` after rust-analyzer's `rust: cargo build` task. |

**Click OK**. A quote left open, an environment word without `=`, or a working directory outside the project shows in red, and **OK** stays disabled until it is fixed. The status bar says what changed, such as `Run settings saved; Debug configurations updated for VS Code and RustRover`.

The run settings are saved in the project's `Cargo.toml`, so everyone who opens the project gets them:

```toml
[package.metadata.chassis.run]
args = ["--members", "Club Members.csv"]
env = { RUST_LOG = "debug" }
working_directory = "assets"
```

The other settings belong to you, not the project: they are kept with Chassis's [workspace settings](./overview.md#workspace-settings), under `debugging`. When VS Code is installed without a Rust debugger, the dialog suggests the CodeLLDB extension (`vadimcn.vscode-lldb`).

## Kept current

Chassis writes the configurations when a project opens, and again when you click **OK** in **Debug Settings**. It writes a file only when what it would write differs from what is there, so the files don't change in Git for nothing.

```mermaid
flowchart TD
    open[A project opens] --> target[The binary and the run settings]
    ok[Debug Settings: OK] --> target
    target --> vscode{VS Code on?}
    vscode -->|yes| merge[Put Chassis's entry into .vscode/launch.json]
    merge --> changed1{Different?}
    changed1 -->|yes| write1[Write the file]
    changed1 -->|no| leave1[Leave it]
    target --> idea{RustRover on?}
    idea -->|yes| own{Absent, or Chassis's own?}
    own -->|no| kept[Leave it: written by hand]
    own -->|yes| changed2{Different?}
    changed2 -->|yes| write2[Write the file]
    changed2 -->|no| leave2[Leave it]
```

### Your own configurations are safe

Chassis changes only what it wrote:

- In `launch.json`, its entry carries `"chassisGenerated": true`. Every other entry, and every other setting in the file, stays exactly as it was. `launch.json` may hold comments and trailing commas, as VS Code allows; when Chassis rewrites the file, the comments are not kept. A file Chassis can't read is left alone, and the status bar says why.
- In `.idea/runConfigurations/`, Chassis writes only `Chassis__<binary>.xml`, and only while it is a Cargo command named `Chassis: <binary>`. A file of that name that you wrote by hand is left alone.

To keep your own version of Chassis's VS Code entry, copy it, give it another name, and remove `"chassisGenerated": true` from the copy.

## Sharing with Git

RustRover's shared run configurations only reach the rest of the team if Git commits them. Many `.gitignore` files ignore the whole `.idea` folder. When yours does, **Debug Settings** says `Git ignores .idea/runConfigurations, so the team won't get the RustRover configuration.` and shows **Share with Git**.

**Click Share with Git**. Chassis changes the project's `.gitignore` so it ignores what is *inside* `.idea` instead of the folder itself, which Git needs in order to share anything in it, and adds a line that shares the run configurations:

```text
**/.idea/*
!/.idea/runConfigurations/
```

When another `.gitignore`, such as one in a folder above the project, still ignores them, the status bar says so.

## In a browser

Chassis in a browser has no IDE to debug in, so **Debug Settings…**, **Debug in IDE**, and **Open in IDE** are disabled, their buttons are hidden, and no configurations are written (see [Chassis in the browser](./in-the-browser.md)).

## Planned

- The `pushrod` devtools feature in debug builds, once the devtools agent exists.
- One configuration per named run configuration, once Chassis has them.
