# Chassis

Chassis is the visual form designer for [Pushrod](https://pushrod.nobudata.com): lay out a form
by dragging widgets from the palette, set their properties in the inspector, write their event
handlers in the code editor, and run the project with one click. Forms are saved in Pushrod
resource files, and Chassis generates the Rust code that loads them.

## Install

```sh
cargo install pushrod-chassis
```

The crate is called `pushrod-chassis` on crates.io; the program it installs is `chassis`. Building
it needs SDL2, SDL2_ttf, and SDL2_image, installed as the
[installation guide](https://pushrod.nobudata.com/getting-started/installation) describes.

For completion, hover text, and inline errors in the code editor, also install rust-analyzer
(`rustup component add rust-analyzer`). It is optional: without it, Chassis works as before.

Builds for Linux, macOS, and Windows that need nothing installed are attached to each
[GitHub release](https://github.com/KenSuenobu/rust-pushrod/releases): unpack the archive and run
`chassis` (`chassis.exe` on Windows).

## Run

```sh
chassis                       # open the designer
chassis generate <project>    # regenerate a project's code
chassis check <project>       # report missing or orphaned handlers
chassis import <file> <project> # add the forms another tool saved to a project
chassis doctor <project>      # list a Flatpak's permissions, and why
chassis package flatpak <project> # build a Flatpak for Linux
chassis --mcp-stdio <project> # open a project and serve MCP to an AI assistant
```

See the [Chassis overview](https://pushrod.nobudata.com/chassis/overview) on the documentation
site.

Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
