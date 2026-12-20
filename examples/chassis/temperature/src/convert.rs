//! The arithmetic and the text of the converter, apart from any widget.

/// The coldest temperature the slider shows, in degrees Celsius (and Fahrenheit).
pub const SLIDER_MIN: f64 = -40.0;
/// The warmest temperature the slider shows, in degrees Celsius.
pub const SLIDER_MAX: f64 = 100.0;

/// Converts degrees Celsius to degrees Fahrenheit.
///
/// # Arguments
///
/// * `celsius` - The temperature in degrees Celsius.
///
/// # Returns
///
/// The temperature in degrees Fahrenheit.
pub fn celsius_to_fahrenheit(celsius: f64) -> f64 {
    celsius * 9.0 / 5.0 + 32.0
}

/// Converts degrees Fahrenheit to degrees Celsius.
///
/// # Arguments
///
/// * `fahrenheit` - The temperature in degrees Fahrenheit.
///
/// # Returns
///
/// The temperature in degrees Celsius.
pub fn fahrenheit_to_celsius(fahrenheit: f64) -> f64 {
    (fahrenheit - 32.0) * 5.0 / 9.0
}

/// Reads what the user typed in a field.
///
/// # Arguments
///
/// * `text` - The field's text.
///
/// # Returns
///
/// The number, or `None` when the text is not a finite number (including empty text and a lone
/// `-`).
pub fn parse(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Writes a temperature the way the fields show it: one decimal place, no `-0.0`.
///
/// # Arguments
///
/// * `degrees` - The temperature.
///
/// # Returns
///
/// The text, such as `21.5`.
pub fn format(degrees: f64) -> String {
    let text = format!("{degrees:.1}");

    if text == "-0.0" {
        "0.0".to_string()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_both_ways() {
        assert_eq!(celsius_to_fahrenheit(100.0), 212.0);
        assert_eq!(fahrenheit_to_celsius(-40.0), -40.0);
        assert_eq!(format(celsius_to_fahrenheit(21.5)), "70.7");
    }

    #[test]
    fn parses_only_numbers() {
        assert_eq!(parse(" 21.5 "), Some(21.5));
        assert_eq!(parse("-"), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse("abc"), None);
        assert_eq!(parse("inf"), None);
    }

    #[test]
    fn writes_one_decimal() {
        assert_eq!(format(-0.04), "0.0");
        assert_eq!(format(3.0), "3.0");
    }
}
