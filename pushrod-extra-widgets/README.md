# pushrod-extra-widgets

Larger and compound widgets for [Pushrod](https://pushrod.nobudata.com): pickers, trees,
property grids, panels, and ready-made dialogs. The standard widgets in `pushrod-widgets` stay
deliberately simple; anything bigger lives here, so applications that don't need it never pay for
it.

The crate uses only the public APIs of `pushrod` and `pushrod-widgets`, and follows the same
[design philosophy](https://github.com/KenSuenobu/rust-pushrod/blob/main/DESIGN_PHILOSOPHY.md):
flat fills, one-pixel borders, and text. Compound widgets reuse standard widgets as parts.

Register the standard widgets first, then the extra widgets, so forms can load both:

```rust
pushrod_widgets::register(engine.widget_registry());
pushrod_extra_widgets::register(engine.widget_registry());
```

Every extra widget is registered under the `extra.` type-name prefix (`extra.tree_view`). The
crate is published with Chassis, which uses it, and is still at 0.x: widgets are added one by one,
following the
[extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
Each one gets a page in the [Extra widgets](https://pushrod.nobudata.com/extra-widgets) section of
the documentation site.

The character names in `src/character_names.txt` come from the Unicode Character Database, under
the [Unicode License](LICENSE-UNICODE).
