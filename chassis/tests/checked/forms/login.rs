//! The developer's functions for the `Login` form of the custom check test.

/// The custom check "strong password": twelve characters or more.
pub fn check_strong_password(value: &str) -> bool {
    value.chars().count() >= 12
}
