---
sidebar_position: 7.8
title: Packaging for Linux (Flatpak)
description: Package a Chassis project as a Flatpak, choose which of the user's files it may see, and say why.
---

# Packaging for Linux (Flatpak)

**Project ▸ Package as Flatpak** turns your project into one `.flatpak` file that installs on any Linux desktop with [Flatpak](https://flatpak.org). Chassis writes the packaging files, and works out the permissions from what your project does.

A Flatpak runs in a **sandbox**: it sees only what its permissions allow. Chassis gives a reason for each permission, and asks you for one where only you know it.

![Chassis after Check Flatpak Permissions: the Output pane below the designer ends the list of permissions with --filesystem=home, The file chooser opens and saves files in the home folder, followed by warnings about the placeholder icon, application ID, description, license, and homepage; the status bar says the Flatpak's permissions are listed below, with 5 warnings](/img/screenshots/chassis-package-flatpak.png)

## Package a project

You need a Linux computer with the [tools](#what-you-need) installed.

1. Choose who may see what: **Project ▸ Project Settings…**, **Filesystem access in a Flatpak** (see [below](#filesystem-access)).
2. **Project ▸ Check Flatpak Permissions** lists every permission, why it is there, and what to look at before you publish. It writes and builds nothing, so it works on every platform.
3. **Project ▸ Package as Flatpak** saves the project, writes the files, and builds. The **Output** pane shows the progress, and **Run ▸ Stop** ends it. The first build downloads the runtime, so it takes a while.
4. Install the result and try it:

```sh
flatpak install --user target/flatpak/com.example.TipCalculator.flatpak
flatpak run com.example.TipCalculator
```

```mermaid
flowchart LR
    settings["Project Settings:<br/>filesystem access and reason"] --> chassis[Package as Flatpak]
    code["Cargo.toml and src/"] --> chassis
    chassis --> files["packaging/flatpak/<br/>manifest, .desktop, AppStream, icon"]
    files --> builder[flatpak-builder]
    builder --> bundle["target/flatpak/ID.flatpak"]
```

## Filesystem access

Pushrod's [file chooser](../widgets/file-chooser.md) runs **inside your application**. It lists folders itself, so in a sandbox it shows only the files the application may see. Without a filesystem permission, your user's documents aren't there. That is why this choice matters, and why the default is the home folder.

**Choose Project ▸ Project Settings…** and pick one:

| Choice | For | What the chooser shows | Reason |
|---|---|---|---|
| **Home folder**, the default | Applications that open documents | The user's home folder | A standard one, which you can change |
| **Whole system** | File managers, developer tools | Almost every file; Flatpak still hides some system folders | You write it |
| **Specific folders** | Applications that work in one place, such as Pictures | Those folders | You write it |
| **None** | Applications that never open the user's files | Only the sandbox | A standard one, which you can change |

Ask for as little as your application needs: software stores warn people about broad access.

**The reason** is one line for the people who install your application, such as `Opens the scans you choose`. Chassis writes it in the manifest and in the description that stores show. **OK** is dimmed while a choice that needs a reason has none. A reason can't hold a web address, because AppStream refuses one.

**None, with Open or Save.** When your code opens a file chooser and you choose **None**, the dialog warns that the chooser will see only the sandbox. So do **Check Flatpak Permissions** and the build. You can still go on.

**Specific folders** takes Flatpak's names, separated by commas:

`xdg-desktop`, `xdg-documents`, `xdg-download`, `xdg-music`, `xdg-pictures`, `xdg-public-share`, `xdg-templates`, `xdg-videos`

Add a folder inside one (`xdg-pictures/Scans`), `:ro` for reading only, or `:create` to make a missing folder.

## The other permissions

These follow your project; there is nothing to choose.

| Permission | When | Why |
|---|---|---|
| `--socket=wayland`, `--socket=fallback-x11`, `--share=ipc` | Always | Show the window on Wayland, or on X11 when there is no Wayland |
| `--device=dri` | Always | Draw with the GPU |
| `--share=network` | Only if the project uses the network | Chassis looks for well-known network crates in `Cargo.toml`, and for `TcpStream`, `TcpListener`, `UdpSocket`, and `ToSocketAddrs` in your code |

Chassis can't recognize every network crate. If it is wrong, set `network` to `true` or `false` in the [settings](#settings).

**A single running instance** needs no permission: put its socket in `$XDG_RUNTIME_DIR/app/<application ID>`, which a Flatpak may always write to. The list says so when your code uses a local socket.

## Settings

The dialog writes `filesystem` and `reason`. Edit the others by hand in `Cargo.toml`; the next package or check uses them, with no need to open the project again:

```toml
[package.metadata.chassis.flatpak]
filesystem = ["xdg-pictures"]
reason = "Opens the scans you choose"
app_id = "com.example.ScanViewer"
name = "Scan Viewer"
icon = "assets/icon.svg"
network = false
```

| Setting | Meaning | Without it |
|---|---|---|
| `filesystem` | `"home"`, `"host"` (the whole system), `"none"`, or a list of folders | `"home"` |
| `reason` | Why the application needs it, in one line | The standard reason, for `"home"` and `"none"` |
| `app_id` | The application's ID: a domain you control, backwards, then a name | From a GitHub or GitLab `repository`; otherwise a placeholder in `com.example`, with a warning |
| `name` | The name people see | The package's name |
| `icon` | An SVG, or a PNG of 64, 128, 256, or 512 pixels a side | A plain window, with a warning |
| `network` | Whether it uses the network | Worked out from the project |

The rest comes from `[package]`: `version`, `description`, `license`, `homepage` (or `repository`), and the first of the `authors`, without the e-mail address. Chassis warns about a missing description, license, or homepage, and uses a stand-in until you add your own.

## The files

| File | What it is |
|---|---|
| `packaging/flatpak/<id>.yml` | The manifest: the runtime, each permission with its reason, and how to build |
| `packaging/flatpak/<id>.desktop` | The entry in the desktop's application menu |
| `packaging/flatpak/<id>.metainfo.xml` | The AppStream metadata that stores show, with the filesystem access and its reason |
| `packaging/flatpak/<id>.svg` or `.png` | The icon |
| `packaging/flatpak/cargo-sources.json` | The crates to download, listed by `flatpak-cargo-generator` |
| `target/flatpak/<id>.flatpak` | The finished bundle |

Commit `packaging/flatpak/` if you like: packaging the same version again on the same project writes the same files.

**Making them yours.** The manifest, the `.desktop` file, and the metadata start with a line that says Chassis generated them, and are replaced each time. Delete that line from a file to keep your own changes. Chassis then never replaces it: packaging stops and names the file, and you build with `flatpak-builder` yourself.

**The icon** has no such line. Without an `icon` setting, Chassis writes a plain window, and never replaces another icon with it: if you drew over `<id>.svg`, packaging stops and asks you to set `icon`, which can name that same file. With the setting, the copy in `packaging/flatpak/` is replaced each time.

To check the metadata as stores do, **run** `appstreamcli validate` on the `.metainfo.xml` file and `desktop-file-validate` on the `.desktop` file.

## What you need

| Tool | Where it comes from |
|---|---|
| `flatpak`, `flatpak-builder` | Your distribution: `sudo apt install flatpak flatpak-builder` on Ubuntu, `sudo dnf install flatpak flatpak-builder` on Fedora |
| `flatpak-cargo-generator.py` | [flatpak-builder-tools](https://github.com/flatpak/flatpak-builder-tools/tree/master/cargo): download it, make it executable, and put it in a folder on your `PATH` |
| `aiohttp`, `tomlkit` | The Python packages the generator uses: `python3-aiohttp` and `python3-tomlkit` on Ubuntu and Fedora |

When one is missing, the build stops and says which, and how to get it.

Building adds the [Flathub](https://flathub.org) remote for your user, if you don't have it, and installs the freedesktop runtime 25.08, its SDK, and the Rust extension from it. Nothing is installed for other users, and nothing is published.

## Command line

```sh
chassis doctor path/to/project                       # list the permissions, reasons, and warnings
chassis package flatpak path/to/project              # write the files and build the bundle
chassis package flatpak path/to/project --files-only # write the files only
```

The project defaults to the current directory. Both exit with `0` when they worked, warnings or not. When the project can't be packaged as it is, `doctor` exits with `1` and `package` with `2`. A program that fails, bad arguments, or a project that can't be loaded give `2`.

## Limits

- **One folder.** The build sees only the project's folder, so a dependency with a `path` outside it, or one taken from a workspace, is refused. Use a version from crates.io or a Git repository.
- **Linux only.** Building needs Linux. The settings, the check, and `--files-only` work everywhere.
- **Not in the browser.** [Chassis in the browser](./in-the-browser.md) can't start other programs, so **Package as Flatpak** is disabled there.
- **Publishing** to Flathub is up to you; it has [requirements of its own](https://docs.flathub.org/docs/for-app-authors/requirements).

## In CI

The **Flatpak of a Chassis project** jobs in `.github/workflows/ci.yml` package a sample project made by `chassis/examples/flatpak_sample.rs`, validate its metadata, and install the bundle on Ubuntu 24.04 and on Fedora. On each, `scripts/check_flatpak.sh` starts the application and opens a file in the home folder with its file chooser.
