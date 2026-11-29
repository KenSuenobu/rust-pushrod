# Look-and-feel audit

> **Related:** [design philosophy](../DESIGN_PHILOSOPHY.md) · [mockups](mockups/) · [Order of Execution, Part 6](roadmaps/ORDER_OF_EXECUTION.md#part-6-pushrod-04-widgets-match-their-mockups)

A record of where the implemented widgets draw differently from their mockups, and the issue that corrects each one. The corrections are the next work in the [Order of Execution](roadmaps/ORDER_OF_EXECUTION.md) (Part 6, steps 116 to 128), shipped in the 0.4 release line before Chassis M3.

## Audit of 2026-11-28

**Compared:** release 0.4.0 (commit `e27936d`), after the Chassis M2 checkpoint.

**Method:** every widget with an issue and a mockup was rendered through the engine's real paint path (`WidgetCache::paint`, which draws the widget and then `paint::state_overlay`), in each state its mockup shows: normal, pressed, focused, disabled, and checked where it applies. Each rendering was compared with the mockup's geometry in `docs/mockups/generate.py` and `generate_extra_widgets.py`. Composite widgets were also checked live in the Showcase and the extra-widgets Showcase, on their own pages and on gray parents.

### Widgets that don't match

Work them in step order. Fix the golden tests first: until then, the state goldens are identical to the normal ones and can't show any of the other fixes.

| Step | Issue | Widget | What's wrong | Mockup |
|---|---|---|---|---|
| 116 | [#423](https://github.com/KenSuenobu/rust-pushrod/issues/423) | Golden tests | The pressed, focused, and disabled goldens for the button, glyph button, radio button, text field, and slider are pixel-identical to their normal images; the scroll bar goldens are blank. The harness skips the state overlay and child parts, and pressed looks come from private flags instead of `VisualState`. | none |
| 117 | [#424](https://github.com/KenSuenobu/rust-pushrod/issues/424) | Focus outline (every widget) | Drawn 1 px inside the bounds, touching the border, instead of 2 px inside with a 1 px gap. Always black, so it vanishes on inverted faces and on the default button. Widgets can't move it. | [2.3-1](mockups/2.3-1.png) |
| 118 | [#425](https://github.com/KenSuenobu/rust-pushrod/issues/425) | Default button | A thicker 2 px border instead of the normal 1 px border plus a separate 2 px ring with a 1 px gap. | [2.3-2](mockups/2.3-2.png) |
| 119 | [#426](https://github.com/KenSuenobu/rust-pushrod/issues/426) | Text field | Focus is a dotted outline on the edit box border instead of a solid ring 2 px outside it. Passwords show `*` instead of `•`. | [2.6-1](mockups/2.6-1.png), [2.6-3](mockups/2.6-3.png) |
| 120 | [#427](https://github.com/KenSuenobu/rust-pushrod/issues/427) | Check box, radio button | The focus outline surrounds the whole widget instead of the label text. | [2.4-1](mockups/2.4-1.png) |
| 121 | [#428](https://github.com/KenSuenobu/rust-pushrod/issues/428) | Transparent widgets (labels, check boxes, radio buttons) | They paint a white box on gray parents (tab pages, panels, forms); widget textures lose their alpha. The Showcase Form Layout page also draws its labels twice. | [4.4-1](mockups/4.4-1.png) |
| 122 | [#429](https://github.com/KenSuenobu/rust-pushrod/issues/429) | List view, table view | The rows cover the 1 px frame, so the list has no visible frame and the table shows it only below the last row. | [4.5-1](mockups/4.5-1.png), [4.9-1](mockups/4.9-1.png) |
| 123 | [#430](https://github.com/KenSuenobu/rust-pushrod/issues/430) | Table view header | Gray cells and gray dividers instead of white cells and black dividers; a small `▾` after the title instead of an 8 x 8 px triangle at the cell's right edge; the scroll bar starts below the header. | [4.9-1](mockups/4.9-1.png) |
| 124 | [#431](https://github.com/KenSuenobu/rust-pushrod/issues/431) | Progress bar | The fill touches the border instead of sitting 2 px inside it. | [4.1-1](mockups/4.1-1.png) |
| 125 | [#432](https://github.com/KenSuenobu/rust-pushrod/issues/432) | Glyph button | Only `←` `↑` `→` `↓` are drawn as shapes; `▲` `▼` `◀` `▶` fall through to the font, which lacks them, so drop-down buttons (the Popover page) are empty. | [xw-1.3-1](mockups/xw-1.3-1.png) |
| 126 | [#433](https://github.com/KenSuenobu/rust-pushrod/issues/433) | Modal backdrop | The window behind a dialog is darkened and blurred, which the design philosophy rules out; the mockup uses a 50% dither. | [2.9-1](mockups/2.9-1.png) |
| 127 | [#434](https://github.com/KenSuenobu/rust-pushrod/issues/434) | Alert | The warning icon is a yellow square instead of a triangle. | [2.9-1](mockups/2.9-1.png) |

Step 128 is the checkpoint: every widget above shown beside its mockup.

### Widgets that match

- **Controls:** check box and radio button at rest and pressed, slider, scroll bar (seen live; its goldens are blank until #423), image button.
- **Grouping and layout:** group box, separator, expander, split view.
- **Menus and bars:** menu bar and drop-down menus, toolbar, status bar.
- **Content:** icon, text truncation and wrapping, the file chooser's layout.
- **Extra widgets and Chassis:** command palette, drawer, and the Chassis window shell.

### Noticed, not filed

- The list view, tab view, and scroll bar have no Showcase pages. They aren't in the widget registry, so the Showcase completeness test doesn't catch it.
- `pushrod-sdl2/src/texture.rs` prints a `[create_or_resize_texture]` debug line each time it creates a texture.

## Adding an audit

Repeat the method above after a phase that adds or changes widgets. Add a dated section above the previous one, file an issue for each mismatch (titled `pushrod: [fix <roadmap item>] ...`, with the mockup, the current rendering, and exact geometry), and insert the issues into the Order of Execution as the next steps.
