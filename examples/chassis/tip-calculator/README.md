# Tip calculator

Enter a bill, pick a tip percentage, and split it between people.

```sh
cargo run -p chassis-tip-calculator
```

Or open `examples/chassis/tip-calculator/Cargo.toml` in Chassis and press **F5**.

| | |
|---|---|
| Form | `Main` (`generated::ids::forms::MAIN`) |
| Strings | `BILL_LABEL`, `TIP_TITLE`, `SPLIT_TITLE`, `TIP_NAME`, `TOTAL_NAME`, `EACH_NAME` (labels); `CURRENCY_FORMAT`, `PEOPLE_FORMAT`, `CUSTOM_FORMAT` (`{}` is the number) |
| Handlers | `on_bill_field_text_changed`, `on_tip_10_toggled`, `on_tip_15_toggled`, `on_tip_20_toggled`, `on_tip_custom_toggled`, `on_people_slider_value_changed`, `on_custom_slider_value_changed` in `src/forms/main.rs` |

The starting values are the mockup's: a bill of 48.60, 20%, 3 people, so the tip is 9.72, the
total 58.32, and each person pays 19.44. **Custom** shows a second slider (0 to 50%) for the
percentage. While the bill is not a plain amount the results read `--`.

## What it exercises

**Chassis**

- A form built from a **Column** holding **Rows**, with a **Spacer**
- Group boxes, a radio group, sliders, a text field, and labels, with IDs
- String resources by ID, including the number formats
- Handlers for text change, toggle, and value change
- `chassis generate` and `chassis check`, which keep `src/generated/` in step with the form and the handlers
- Run (F5)

**Pushrod**

- `GroupBox`, `RadioButton`, `Slider`, `TextField`, `Text`, `Separator`
- `Column`, `Row`, and `Spacer` layouts, stored in the form file
- `Engine::on_text_change`, `on_toggle`, and `on_value_change`, wired by the generated `main_wiring::wire`
- Number formatting: amounts rounded to cents, shown with two decimals (`format_amount`)
- Driving the window with `Engine::dispatch` on the headless backend (`tests/tip_calculator.rs`)

## Files

- `tip-calculator.prsc`: the resource file.
- `src/forms/main.rs`: the handlers, the only code written by hand besides `src/app.rs` and `src/lib.rs`.
- `src/generated/`: written by Chassis; never edit it. Regenerate with
  `cargo run -p pushrod-chassis -- generate examples/chassis/tip-calculator`.
- `examples/make_tip_resources.rs`: made the first version of `tip-calculator.prsc`; the project is
  maintained in Chassis since.
- `tests/tip_calculator.rs`: clicks, slides and types through `Engine::dispatch` and checks the labels.

The mockup is `docs/mockups/chassis-example-tip-calculator-1.png`. All amounts are fictional.
