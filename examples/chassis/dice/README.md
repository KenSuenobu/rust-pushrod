# Dice roller

Roll one to four dice and see their total: a **Roll** button, a slider for the number of dice, a
row of die faces, and the total.

```sh
cargo run -p chassis-dice
```

Or open `examples/chassis/dice/Cargo.toml` in Chassis and press **F5**.

| | |
|---|---|
| Form | `Main` (`generated::ids::forms::MAIN`) |
| Icons | `DIE_1` to `DIE_6` (`generated::ids::icons`), the six faces |
| Handler | `on_roll_clicked` in `src/forms/main.rs`: picks faces, swaps the icons, updates the total |
| Handler | `on_dice_value_changed` in `src/forms/main.rs`: shows or hides dice, updates the labels |

## What it exercises

**Chassis**

- Creating a project, and its resource file, `dice.prsc`
- Importing images and making icon resources from them, by ID
- Dropping `Text` labels, a `Slider`, a `Button`, a panel with a Row layout, and `Icon` widgets on a form
- Hiding a widget in the designer (the fourth face starts hidden)
- The default handlers: `on_roll_clicked` for a button and `on_dice_value_changed` for a slider
- `chassis generate` and `chassis check`, which keep `src/generated/` in step with the form and the handlers
- Run (F5)

**Pushrod**

- `Icon`, `Slider`, `Text`, and `Button` widgets
- A `Row` layout, which leaves out hidden children, so the row grows and shrinks with the dice count
- `Engine::set_resources` and `Ui::resources`, to get an icon's image by ID at run time
- `Engine::on_click` and `Engine::on_value_change`, wired by the generated `main_wiring::wire`
- Driving the window with `Engine::dispatch` on the headless backend (`tests/dice.rs`)

## Files

- `dice.prsc`: the resource file.
- `assets/die_1.png` to `die_6.png`: the six pictures the icons are made from.
- `src/forms/main.rs`: the handlers, the only window code written by hand.
- `src/dice.rs`: the rolling and counting, with no window in it.
- `src/generated/`: written by Chassis; never edit it. Regenerate with
  `cargo run -p pushrod-chassis -- generate examples/chassis/dice`.
- `examples/make_resources.rs`: made the first version of `dice.prsc`; the project is maintained in
  Chassis since.
- `tests/dice.rs`: slides the slider and clicks **Roll** through `Engine::dispatch`, and checks
  the faces, the row, and the total.

The mockup is `docs/mockups/chassis-example-dice-1.png`. All data is fictional.
