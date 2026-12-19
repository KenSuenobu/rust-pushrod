# Look-and-feel audit

> **Related:** [design philosophy](../DESIGN_PHILOSOPHY.md) · [mockups](mockups/) · [Order of Execution, Part 6](roadmaps/ORDER_OF_EXECUTION.md#part-6-pushrod-04-widgets-match-their-mockups) · [Part 7](roadmaps/ORDER_OF_EXECUTION.md#part-7-pushrod-public-release-hardening)

A record of where the implemented widgets draw or behave differently from their mockups and from platform conventions, and the issue that corrects each one. The corrections are the next work in the [Order of Execution](roadmaps/ORDER_OF_EXECUTION.md) (Part 6, steps 116 to 135), shipped in the 0.4 release line before Chassis M3.

## Audit of 2026-11-28

**Compared:** release 0.4.0 (commit `e27936d`), after the Chassis M2 checkpoint.

**Method:** every widget with an issue and a mockup was rendered through the engine's real paint path (`WidgetCache::paint`, which draws the widget and then `paint::state_overlay`), in each state its mockup shows: normal, pressed, focused, disabled, and checked where it applies. Each rendering was compared with the mockup's geometry in `docs/mockups/generate.py` and `generate_extra_widgets.py`. Composite widgets were also checked live in the Showcase and the extra-widgets Showcase, on their own pages and on gray parents.

### Widgets that don't match

Work them in step order. Fix the golden tests first: until then, the state goldens are identical to the normal ones and can't show any of the other fixes.

| Step | Issue | Widget | What's wrong | Mockup |
|---|---|---|---|---|
| 116 | [#423](https://github.com/KenSuenobu/rust-pushrod/issues/423) | Golden tests | ✅ Fixed. The pressed, focused, and disabled goldens for the button, glyph button, radio button, text field, and slider are pixel-identical to their normal images; the scroll bar goldens are blank. The harness skips the state overlay and child parts, and pressed looks come from private flags instead of `VisualState`. | none |
| 117 | [#424](https://github.com/KenSuenobu/rust-pushrod/issues/424) | Focus outline (every widget) | ✅ Fixed. Drawn 1 px inside the bounds, touching the border, instead of 2 px inside with a 1 px gap. Always black, so it vanishes on inverted faces and on the default button. Widgets can't move it. | [2.3-1](mockups/2.3-1.png) |
| 118 | [#425](https://github.com/KenSuenobu/rust-pushrod/issues/425) | Default button | ✅ Fixed. A thicker 2 px border instead of the normal 1 px border plus a separate 2 px ring with a 1 px gap. | [2.3-2](mockups/2.3-2.png) |
| 119 | [#426](https://github.com/KenSuenobu/rust-pushrod/issues/426) | Text field | ✅ Fixed. Focus is a dotted outline on the edit box border instead of a solid ring 2 px outside it. Passwords show `*` instead of `•`. | [2.6-1](mockups/2.6-1.png), [2.6-3](mockups/2.6-3.png) |
| 120 | [#427](https://github.com/KenSuenobu/rust-pushrod/issues/427) | Check box, radio button | ✅ Fixed. The focus outline surrounds the whole widget instead of the label text. | [2.4-1](mockups/2.4-1.png) |
| 121 | [#428](https://github.com/KenSuenobu/rust-pushrod/issues/428) | Transparent widgets (labels, check boxes, radio buttons) | ✅ Fixed. They paint a white box on gray parents (tab pages, panels, forms); widget textures lose their alpha. The Showcase Form Layout page also draws its labels twice. | [4.4-1](mockups/4.4-1.png) |
| 122 | [#429](https://github.com/KenSuenobu/rust-pushrod/issues/429) | List view, table view | ✅ Fixed. The rows cover the 1 px frame, so the list has no visible frame and the table shows it only below the last row. | [4.5-1](mockups/4.5-1.png), [4.9-1](mockups/4.9-1.png) |
| 123 | [#430](https://github.com/KenSuenobu/rust-pushrod/issues/430) | Table view header | ✅ Fixed. Gray cells and gray dividers instead of white cells and black dividers; a small `▾` after the title instead of an 8 x 8 px triangle at the cell's right edge; the scroll bar starts below the header. | [4.9-1](mockups/4.9-1.png) |
| 124 | [#431](https://github.com/KenSuenobu/rust-pushrod/issues/431) | Progress bar | ✅ Fixed. The fill touches the border instead of sitting 2 px inside it. | [4.1-1](mockups/4.1-1.png) |
| 125 | [#432](https://github.com/KenSuenobu/rust-pushrod/issues/432) | Glyph button | ✅ Fixed. Only `←` `↑` `→` `↓` are drawn as shapes; `▲` `▼` `◀` `▶` fall through to the font, which lacks them, so drop-down buttons (the Popover page) are empty. | [xw-1.3-1](mockups/xw-1.3-1.png) |
| – | [#433](https://github.com/KenSuenobu/rust-pushrod/issues/433) | Modal backdrop | Closed, not planned (2026-12-08): the darkened, softened backdrop stays. The design philosophy now names it as the one exception to "no blur", and mockup 2.9 was redrawn to match the code. | [2.9-1](mockups/2.9-1.png) |
| 126 | [#434](https://github.com/KenSuenobu/rust-pushrod/issues/434) | Alert | ✅ Fixed. The warning icon is a yellow square instead of a triangle. | [2.9-1](mockups/2.9-1.png) |

The checkpoint at the end of Part 6 (step 134) shows every widget above beside its mockup, together with the text input fixes below.

### Widgets that match

- **Controls:** check box and radio button at rest and pressed, slider, scroll bar (seen live; its goldens were blank until #423), image button.
- **Grouping and layout:** group box, separator, expander, split view.
- **Menus and bars:** menu bar and drop-down menus, toolbar, status bar.
- **Content:** icon, text truncation and wrapping, the file chooser's layout.
- **Extra widgets and Chassis:** command palette, drawer, and the Chassis window shell.

### Noticed, not filed

- The list view, tab view, and scroll bar have no Showcase pages. They aren't in the widget registry, so the Showcase completeness test doesn't catch it.
- `pushrod-sdl2/src/texture.rs` prints a `[create_or_resize_texture]` debug line each time it creates a texture.

## Text input audit, 2026-11-28

**Compared:** the text field in release 0.4.0 (commit `e27936d`): editing, selection, input methods, and the clipboard, with a focus on password fields.

**Method:** read `pushrod-widgets/src/text_field.rs`, the engine's text input and clipboard code (`src/engine.rs`, `src/cache.rs`, `pushrod-sdl2/src/backend.rs`), and exercised a password field and a normal field live under X11 with `xclip` and `xdotool`. Behavior was compared with Qt's line edit (its source), GTK's entry, Windows edit controls, and macOS's secure text field.

### What already matches

- Copy and Cut do nothing in a masked field; Paste works. Qt, Windows, and macOS do the same.
- Masked text is never put in the undo history, and accessibility exposes only its length.
- Copy and paste reach the system clipboard (checked against `xclip` under X11).

### Problems found

| Step | Issue | Area | What's wrong |
|---|---|---|---|
| 127 | [#436](https://github.com/KenSuenobu/rust-pushrod/issues/436) | Password editing | ✅ Fixed. Word movement, word delete, and double-click stop at spaces and dashes inside the secret, showing the length of each part. Live: Ctrl+Backspace in `ab-cd ef` deleted only `ef`. Qt moves to the start or end instead. |
| 128 | [#437](https://github.com/KenSuenobu/rust-pushrod/issues/437) | Paste | ✅ Fixed. Pasted text is typed one character at a time: 14 characters fired 14 `TextChanged` events; masks and limits judge single characters; the paste merges into the typing's undo step; line breaks vanish (`Anytown` + `Suite 4` becomes `AnytownSuite 4`). |
| 129 | [#438](https://github.com/KenSuenobu/rust-pushrod/issues/438) | Clipboard | ✅ Fixed. The engine reads the clipboard on every pass while a field has focus. macOS is adding alerts for apps that read the pasteboard without a paste action, so this would raise them. |
| 130 | [#439](https://github.com/KenSuenobu/rust-pushrod/issues/439) | Input methods | ✅ Fixed. Password fields keep the input method on and report the caret position, so the platform's candidate window shows what is typed. GTK, macOS, and Windows turn it off for passwords. |
| 131 | [#440](https://github.com/KenSuenobu/rust-pushrod/issues/440) | Key bindings | ✅ Fixed. One fixed key set for every platform: wrong on macOS (Ctrl+A, Cmd+arrows, Cmd+Delete), Alt+arrows move by word on PCs, no Ctrl+Insert, Shift+Delete, or Shift+Insert, and AltGr characters also run Copy or Paste. |

### Missing features

| Step | Issue | Feature |
|---|---|---|
| 132 | [#441](https://github.com/KenSuenobu/rust-pushrod/issues/441) | ✅ Done. Caps Lock indicator in password fields |
| 133 | [#442](https://github.com/KenSuenobu/rust-pushrod/issues/442) | Primary selection on X11 and Wayland (select to copy, middle-click to paste) |
| 179 | [#443](https://github.com/KenSuenobu/rust-pushrod/issues/443) | Text field context menu (after context menus, #88) |

**SDL3 transition.** SDL2 can't turn the input method off for password fields on every platform; SDL3 has password text input types, which it passes on to the input method on Wayland. #439 does what SDL2 allows, records each platform's result in the IME guide, and comments every workaround. The SDL3 backend ([#135](https://github.com/KenSuenobu/rust-pushrod/issues/135), roadmap 10.5, done) covers the full parity table: password input type, input area, on-demand clipboard, primary selection, Caps Lock state, and macOS secure input.

Every safety check these add is a setting with a safe default: word stops while masked, copying while masked, the input method in password fields, macOS secure input, line breaks and overflow on paste, the Caps Lock warning, the primary selection, and the context menu.

## Public release hardening review, 2026-12-08

**Reviewed:** release 0.4.8 (commit `afea0cc`): the open issues, the Order of Execution, and the code, looking for what a library needs before it is announced to the public.

**Already solid:** no `unwrap` or `expect` in library code, and the only `panic!` calls are documented and have `try_` alternatives; lints for missing docs, `Debug` impls, and undocumented panics and errors, with warnings failing CI; CI on Linux, macOS, and Windows, plus the minimum Rust version, semver checks, a publish dry run, and golden Showcase screenshots; the form reader's size limits.

### Findings, now Order of Execution Part 7

| Step | Issue | Area | Finding |
|---|---|---|---|
| 135 | [#452](https://github.com/KenSuenobu/rust-pushrod/issues/452) | GPU resets | Nothing handles `SDL_RENDER_TARGETS_RESET` or `SDL_RENDER_DEVICE_RESET`. Every widget is cached in a render-target texture, and Direct3D drops render-target contents on Win+L, full-screen switches, and sleep, so windows go blank on Windows. |
| 136 | [#453](https://github.com/KenSuenobu/rust-pushrod/issues/453) | Text editing | The text field's caret, deletion, selection, and `max_length` count `char`s, splitting accents, emoji, flags, and Hangul. |
| 137 | [#455](https://github.com/KenSuenobu/rust-pushrod/issues/455) | Logging | A stray `eprintln!` in `texture.rs`, five discarded `Result`s in the SDL2 backend, and no logging facade. |
| 138 | [#454](https://github.com/KenSuenobu/rust-pushrod/issues/454) | Memory safety | `unsafe_textures` means freeing textures by hand, with no leak or double-free tests; 9 of 22 `unsafe` sites have a `SAFETY` comment. |
| 139 | [#456](https://github.com/KenSuenobu/rust-pushrod/issues/456) | Panics | No audit that application panics can't unwind across C or Objective-C calls (an abort since Rust 1.81); no written panic policy. |
| 140 | [#457](https://github.com/KenSuenobu/rust-pushrod/issues/457) | Images | Images larger than the GPU's maximum texture size fail to load. |
| 141 | [#458](https://github.com/KenSuenobu/rust-pushrod/issues/458) | Showcase | No pages for the list view, tab view, or scroll bar, and the completeness test can't see that. |
| 142 | [#113](https://github.com/KenSuenobu/rust-pushrod/issues/113) | Texture memory | Moved forward: long-running applications need a texture memory budget. |
| 143 | [#26](https://github.com/KenSuenobu/rust-pushrod/issues/26) | Lifecycle | Moved forward: applications need a close-request callback to ask before discarding unsaved work. |
| 144 | [#459](https://github.com/KenSuenobu/rust-pushrod/issues/459) | CI | Only default features are tested; dependency lower bounds are never checked. |
| 145 | [#460](https://github.com/KenSuenobu/rust-pushrod/issues/460) | CI | The core crate doesn't use SDL, but its tests never run under Miri. |
| 146 | [#461](https://github.com/KenSuenobu/rust-pushrod/issues/461) | Fuzzing | No fuzz or property tests for form files, resources, masks, validators, or text editing. |
| 147 | [#462](https://github.com/KenSuenobu/rust-pushrod/issues/462) | Supply chain | No `SECURITY.md`, `cargo-deny`, or Dependabot. |

Step 149 is the checkpoint: Pushrod public release, hardened.

### Decisions

The questions this review left open were decided on 2026-12-08.

- **Minimum Rust version.** Stays near the latest stable release (the current one or the one before it). Recorded in CONTRIBUTING.md and the CI page of the documentation site.
- **The modal backdrop (#433).** Keep the blur: see the audit table above and DESIGN_PHILOSOPHY.md.
- **Atari ST (#108).** Moved to a research backlog, at the end of the order of execution, with a reopening condition. Chassis 6.6 (#224) is now only the SDL2 or SDL3 backend choice, and #107 checks the `no_std` build in CI on a Tier 2 embedded target.
- **Tray icon and system notifications.** Recorded as future issues #481 and #482, after the SDL3 backend.

## Adding an audit

Repeat the method above after a phase that adds or changes widgets. Add a dated section above the previous one, file an issue for each mismatch (titled `pushrod: [fix <roadmap item>] ...`, with the mockup, the current rendering, and exact geometry), and insert the issues into the Order of Execution as the next steps.
