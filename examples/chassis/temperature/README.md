# Temperature converter

A Chassis example: two linked fields and a slider that convert between Celsius and Fahrenheit
as you type. Everything in the window is one form, `MAIN`, designed as a Chassis project; the
code is three small handlers.

![The Temperature converter: Celsius 21.5, Fahrenheit 70.7, and a slider from -40 to 100](golden/temperature.png)

## Run it

```sh
cargo run -p chassis-example-temperature
```

Or open `examples/chassis/temperature/Cargo.toml` in Chassis and press **F5**.

- **Type in Celsius or Fahrenheit** and the other field and the slider follow.
- **Drag the slider** (-40 to 100 degrees) and both fields follow.
- **Type text that is not a number** (such as `warm`) and the note under the slider says
  `Enter a number, like 21.5`. The other widgets keep their last value until the text is a
  number again.

## Files

| Path | What it holds |
|---|---|
| `temperature.prsc` | The `MAIN` form and three strings (`CELSIUS_LABEL`, `FAHRENHEIT_LABEL`, `INVALID_NUMBER`) |
| `src/forms/main.rs` | The handlers `on_celsius_text_changed`, `on_fahrenheit_text_changed`, `on_slider_value_changed` |
| `src/generated/` | `ids.rs` and `main_wiring.rs`, written by `chassis generate`; never edited by hand |
| `src/convert.rs` | The arithmetic and the number text, with unit tests |
| `src/lib.rs`, `src/main.rs` | Load the form, wire it, and open the window (`--screenshot <file>` writes a PNG) |
| `tests/script.rs` | A scripted run through `Engine::dispatch` on the headless backend, `chassis check`, and the golden screenshot |
| `golden/temperature.png` | The golden screenshot |
| `make-resources/` | The tool that made the first version of `temperature.prsc`; after that the form is edited in Chassis |

## Features it exercises

**Chassis**

- A project with one form (`MAIN`) and its named widgets (`CELSIUS`, `FAHRENHEIT`, `SLIDER`, `NOTE`).
- Handler files: one `pub fn on_<widget>_<event>` per event, wired by generated code.
- Generated IDs: widgets (`ids::main`), the form, and strings (`ids::strings`).
- String resources, looked up by ID at run time.
- `chassis generate` and `chassis check` in CI and in a test.

**Pushrod**

- **Text field** (`TextChanged`): numbers typed by the user, read with `TextField::text`.
- **Slider** (`ValueChanged`): -40 to 100, read with `Slider::get_value`.
- **Form layout**: aligned "Label: field" rows, with the slider and its end labels in the field column.
- **Live updates without loops**: `TextField::set_text` and `Slider::set_value` emit no event,
  so a handler can write the other two widgets without calling the other handlers.
- Headless testing with `Engine::dispatch` and `HeadlessBackend`.

## Tests

```sh
cargo test -p chassis-example-temperature
PUSHROD_GOLDEN=1 cargo test -p chassis-example-temperature --test script   # also compares the screenshot
```

Sample data is fictional.
