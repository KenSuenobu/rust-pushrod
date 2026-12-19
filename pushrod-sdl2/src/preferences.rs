// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Reads the desktop's preferences.  The work is done by the core's
//! [`pushrod::preferences::system`], which every backend shares.

use pushrod::preferences::SystemPreferences;
use pushrod::preferences::system as shared;
use std::time::Duration;

/// How often the watch thread reads the preferences again.
pub const WATCH_INTERVAL: Duration = shared::WATCH_INTERVAL;

/// Reads the operating system's display preferences now.
///
/// It runs the platform's settings tool, so it takes a few milliseconds; the backend calls it
/// once on the run loop's thread and then only on its watch thread.
///
/// # Returns
///
/// The preferences; the defaults for anything that can't be read, and on a platform without a
/// reader.
pub fn read_system_preferences() -> SystemPreferences {
    shared::read_system_preferences()
}

/// The bit of the Windows `HighContrast` `Flags` value that says high contrast is on.
pub const HCF_HIGHCONTRASTON: u32 = shared::HCF_HIGHCONTRASTON;

/// Parses a boolean that `defaults read` printed.
///
/// # Arguments
///
/// * `output` - What `defaults read` printed, such as `1\n`.
///
/// # Returns
///
/// `Some(true)` for `1`, `true` or `YES`, `Some(false)` for `0`, `false` or `NO`, and `None`
/// for anything else.
///
/// # Examples
///
/// ```rust
/// use pushrod_sdl2::preferences::parse_macos_flag;
///
/// assert_eq!(parse_macos_flag("1\n"), Some(true));
/// assert_eq!(parse_macos_flag("0\n"), Some(false));
/// assert_eq!(parse_macos_flag("(null)"), None);
/// ```
pub fn parse_macos_flag(output: &str) -> Option<bool> {
    shared::parse_macos_flag(output)
}

/// Parses one value that `reg query <key> /v <name>` printed: a `REG_DWORD` in hexadecimal or a
/// `REG_SZ` holding a decimal number.
///
/// # Arguments
///
/// * `output` - What `reg query` printed.
/// * `name` - The value's name.
///
/// # Returns
///
/// The number, or `None` if the value is missing or not a number.
///
/// # Examples
///
/// ```rust
/// use pushrod_sdl2::preferences::parse_reg_value;
///
/// let out = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Accessibility\r\n    TextScaleFactor    REG_DWORD    0x96\r\n";
///
/// assert_eq!(parse_reg_value(out, "TextScaleFactor"), Some(150));
/// assert_eq!(parse_reg_value("    Flags    REG_SZ    127\r\n", "Flags"), Some(127));
/// assert_eq!(parse_reg_value(out, "Flags"), None);
/// ```
pub fn parse_reg_value(output: &str, name: &str) -> Option<u32> {
    shared::parse_reg_value(output, name)
}

/// Parses the value the desktop portal's `Settings.Read` returned through `gdbus call`: a
/// variant, possibly inside another one, such as `(<<uint32 1>>,)`.
///
/// # Arguments
///
/// * `output` - What `gdbus call` printed.
///
/// # Returns
///
/// The value without its type (`1`, `true`, `1.25`), or `None` if there is none.
///
/// # Examples
///
/// ```rust
/// use pushrod_sdl2::preferences::parse_portal_value;
///
/// assert_eq!(parse_portal_value("(<<uint32 1>>,)\n").as_deref(), Some("1"));
/// assert_eq!(parse_portal_value("(<<false>>,)").as_deref(), Some("false"));
/// assert_eq!(parse_portal_value("(<1.25>,)").as_deref(), Some("1.25"));
/// assert_eq!(parse_portal_value("()"), None);
/// ```
pub fn parse_portal_value(output: &str) -> Option<String> {
    shared::parse_portal_value(output)
}
