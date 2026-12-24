# chassis-code-editor

The code editor of [Chassis](https://pushrod.nobudata.com/chassis/overview), the visual form
designer for [Pushrod](https://pushrod.nobudata.com).

* The **editing core** (a rope buffer, carets and selections, undo, and Rust highlighting with
  tree-sitter) has no dependency on drawing or on a backend. Build it alone with
  `default-features = false`.
* The **view** (the `view` feature, on by default) is the `CodeEditor` widget: gutter,
  visible-line rendering, caret, and scroll bars, built from Pushrod's standard widgets.
* **Editor themes** (`EditorTheme`, and the built-in ones in `themes`): Light (the default),
  Dark, High contrast, and themes with the colors of VS Code (Dark+, Light+, Monokai, Solarized
  Dark, Solarized Light) and IntelliJ IDEA (Darcula, IntelliJ Light). Where those colors come
  from, and their licenses, are in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

The crate is published with Chassis (`pushrod-chassis`), which it is a part of. See
[The code editor API](https://pushrod.nobudata.com/chassis/code-editor-api) on the documentation
site.

Licensed under the Apache License, Version 2.0.
