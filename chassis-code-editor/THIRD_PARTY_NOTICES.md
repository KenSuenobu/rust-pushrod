# Third-party notices

`chassis-code-editor` contains colors taken from the color themes of other editors, so developers
can keep the color scheme they already use. Only color values are taken: no code, images, names of
products, or logos. Each theme's name describes its color scheme only.

| Theme | Origin | License | Source files | Code |
|---|---|---|---|---|
| Dark+ | Visual Studio Code | MIT | `extensions/theme-defaults/themes/dark_vs.json`, `dark_plus.json` | `src/themes/vscode.rs` |
| Light+ | Visual Studio Code | MIT | `extensions/theme-defaults/themes/light_vs.json`, `light_plus.json` | `src/themes/vscode.rs` |
| Monokai | Visual Studio Code | MIT | `extensions/theme-monokai/themes/monokai-color-theme.json` | `src/themes/vscode.rs` |
| Solarized Dark | Visual Studio Code | MIT | `extensions/theme-solarized-dark/themes/solarized-dark-color-theme.json` | `src/themes/vscode.rs` |
| Solarized Light | Visual Studio Code | MIT | `extensions/theme-solarized-light/themes/solarized-light-color-theme.json` | `src/themes/vscode.rs` |
| Darcula | IntelliJ IDEA Community Edition | Apache-2.0 | `platform/platform-resources/src/DefaultColorSchemesManager.xml` | `src/themes/intellij.rs` |
| IntelliJ Light | IntelliJ IDEA Community Edition | Apache-2.0 | `platform/platform-resources/src/themes/Light.xml`, and `DefaultColorSchemesManager.xml` for what it inherits | `src/themes/intellij.rs` |

Where a VS Code theme leaves an editor color unset, VS Code's default for a dark or light theme is
used, from `src/vs/editor/common/core/editorColorRegistry.ts` and
`src/vs/platform/theme/common/colors/editorColors.ts`, under the same license.

Light, Dark, and High contrast are Pushrod's own.

## Visual Studio Code

Source: <https://github.com/microsoft/vscode>

```text
MIT License

Copyright (c) 2015 - present Microsoft Corporation

All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## IntelliJ IDEA Community Edition

Source: <https://github.com/JetBrains/intellij-community>

Copyright 2000-present JetBrains s.r.o. and contributors. Licensed under the Apache License,
Version 2.0, the same license as Pushrod; see the `LICENSE` file at the root of this repository,
or <http://www.apache.org/licenses/LICENSE-2.0>. The colors are used unmodified; where a scheme
sets no color for a part of the editor, `src/themes/intellij.rs` says what is drawn instead.
