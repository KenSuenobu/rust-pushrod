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

//! Reading the operating system's display preferences: high contrast, reduced motion, text size,
//! and dark appearance.
//!
//! Windowing libraries report few of them, so each platform has a small reader that asks the
//! system's own settings tool:
//!
//! | Platform | Source |
//! |---|---|
//! | macOS | `defaults read`: `AppleInterfaceStyle` (dark), and `com.apple.universalaccess` `increaseContrast` and `reduceMotion`.  macOS has no system text size. |
//! | Windows | `reg query` under `HKCU`: `Control Panel\Accessibility\HighContrast` `Flags`, `Control Panel\Desktop\WindowMetrics` `MinAnimate`, `Software\Microsoft\Accessibility` `TextScaleFactor`, and `Themes\Personalize` `AppsUseLightTheme`. |
//! | Linux and BSD | The XDG desktop portal through `gdbus`: `org.freedesktop.appearance` `color-scheme`, `contrast` and `reduced-motion`, and `org.gnome.desktop.interface` `enable-animations` and `text-scaling-factor`. |
//!
//! A setting that can't be read (the tool is missing, the key is unset, access is refused) keeps
//! its default.  A backend reads them when the run loop starts, then a [`PreferenceWatch`] reads
//! them again every [`WATCH_INTERVAL`] on a thread of its own, and the backend delivers a change as
//! [`InputEvent::PreferencesChanged`](crate::input::InputEvent::PreferencesChanged), waking the run
//! loop.  Where the windowing library knows the system theme (SDL3 does), the backend prefers that
//! to the tool's answer.
//!
//! ```mermaid
//! flowchart LR
//!     W[watch thread] -- every 2 s --> R[read_system_preferences]
//!     R -- changed --> C[channel] --> P[poll_events]
//!     W -- wake --> P
//!     P -- PreferencesChanged --> E[Engine]
//! ```

use crate::backend::Waker;
use crate::preferences::SystemPreferences;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

/// How often the watch thread reads the preferences again.
pub const WATCH_INTERVAL: Duration = Duration::from_secs(2);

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
    #[cfg(target_os = "macos")]
    {
        read_macos()
    }

    #[cfg(target_os = "windows")]
    {
        read_windows()
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        read_portal()
    }

    #[cfg(not(any(unix, target_os = "windows")))]
    {
        SystemPreferences::new()
    }
}

/// Runs a settings tool and returns what it printed.
///
/// # Arguments
///
/// * `program` - The tool.
/// * `args` - Its arguments.
///
/// # Returns
///
/// The standard output, or `None` if the tool could not run or failed.
fn run_tool(program: &str, args: &[&str]) -> Option<String> {
    let mut command = Command::new(program);

    command.args(args);

    // A GUI application would flash a console window for each `reg` otherwise.
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        command.creation_flags(CREATE_NO_WINDOW);
    }

    let output = command.output().ok()?;

    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        None
    }
}

/// Reads the preferences on macOS with `defaults read`.
///
/// # Returns
///
/// The preferences; macOS has no system text size, so it is always 100 percent.
#[cfg(target_os = "macos")]
fn read_macos() -> SystemPreferences {
    let flag = |domain: &str, key: &str| {
        run_tool("defaults", &["read", domain, key])
            .and_then(|out| parse_macos_flag(&out))
            .unwrap_or(false)
    };
    let dark = run_tool("defaults", &["read", "-g", "AppleInterfaceStyle"])
        .is_some_and(|out| out.trim().eq_ignore_ascii_case("dark"));

    SystemPreferences::new()
        .with_high_contrast(flag("com.apple.universalaccess", "increaseContrast"))
        .with_reduced_motion(flag("com.apple.universalaccess", "reduceMotion"))
        .with_dark(dark)
}

/// Reads the preferences on Windows with `reg query`.
///
/// # Returns
///
/// The preferences.
#[cfg(target_os = "windows")]
fn read_windows() -> SystemPreferences {
    let value = |key: &str, name: &str| {
        run_tool("reg", &["query", key, "/v", name]).and_then(|out| parse_reg_value(&out, name))
    };
    let high_contrast = value(r"HKCU\Control Panel\Accessibility\HighContrast", "Flags")
        .is_some_and(|flags| flags & HCF_HIGHCONTRASTON != 0);
    let reduced_motion =
        value(r"HKCU\Control Panel\Desktop\WindowMetrics", "MinAnimate") == Some(0);
    let text_scale = value(r"HKCU\Software\Microsoft\Accessibility", "TextScaleFactor")
        .map_or(100, |percent| percent.min(u32::from(u16::MAX)) as u16);
    let dark = value(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
    ) == Some(0);

    SystemPreferences::new()
        .with_high_contrast(high_contrast)
        .with_reduced_motion(reduced_motion)
        .with_text_scale_percent(text_scale)
        .with_dark(dark)
}

/// The bit of the Windows `HighContrast` `Flags` value that says high contrast is on.
pub const HCF_HIGHCONTRASTON: u32 = 1;

/// Reads the preferences on Linux and the BSDs from the XDG desktop portal with `gdbus`.
///
/// # Returns
///
/// The preferences.
#[cfg(all(unix, not(target_os = "macos")))]
fn read_portal() -> SystemPreferences {
    let read = |namespace: &str, key: &str| {
        run_tool(
            "gdbus",
            &[
                "call",
                "--session",
                "--timeout",
                "2",
                "--dest",
                "org.freedesktop.portal.Desktop",
                "--object-path",
                "/org/freedesktop/portal/desktop",
                "--method",
                "org.freedesktop.portal.Settings.Read",
                namespace,
                key,
            ],
        )
        .and_then(|out| parse_portal_value(&out))
    };
    let portal = |key: &str| read("org.freedesktop.appearance", key);
    let gnome = |key: &str| read("org.gnome.desktop.interface", key);

    // `color-scheme` 1 prefers dark; `contrast` 1 is high contrast.
    let dark = portal("color-scheme").as_deref() == Some("1");
    let high_contrast = portal("contrast").as_deref() == Some("1");
    // Newer portals report `reduced-motion` (1 reduces); GNOME's own switch is the fallback.
    let reduced_motion = match portal("reduced-motion") {
        Some(value) => value == "1",
        None => gnome("enable-animations").as_deref() == Some("false"),
    };
    let text_scale = gnome("text-scaling-factor")
        .and_then(|factor| factor.parse::<f32>().ok())
        .filter(|factor| factor.is_finite() && *factor > 0.0)
        .map_or(100, |factor| {
            (factor * 100.0).round().min(f32::from(u16::MAX)) as u16
        });

    SystemPreferences::new()
        .with_high_contrast(high_contrast)
        .with_reduced_motion(reduced_motion)
        .with_text_scale_percent(text_scale)
        .with_dark(dark)
}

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
/// use pushrod::preferences::system::parse_macos_flag;
///
/// assert_eq!(parse_macos_flag("1\n"), Some(true));
/// assert_eq!(parse_macos_flag("0\n"), Some(false));
/// assert_eq!(parse_macos_flag("(null)"), None);
/// ```
pub fn parse_macos_flag(output: &str) -> Option<bool> {
    match output.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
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
/// use pushrod::preferences::system::parse_reg_value;
///
/// let out = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Accessibility\r\n    TextScaleFactor    REG_DWORD    0x96\r\n";
///
/// assert_eq!(parse_reg_value(out, "TextScaleFactor"), Some(150));
/// assert_eq!(parse_reg_value("    Flags    REG_SZ    127\r\n", "Flags"), Some(127));
/// assert_eq!(parse_reg_value(out, "Flags"), None);
/// ```
pub fn parse_reg_value(output: &str, name: &str) -> Option<u32> {
    output.lines().find_map(|line| {
        let mut fields = line.split_whitespace();

        if !fields.next()?.eq_ignore_ascii_case(name) {
            return None;
        }

        let kind = fields.next()?;
        let value = fields.next()?;

        match kind {
            "REG_DWORD" | "REG_QWORD" => {
                let hex = value.strip_prefix("0x").unwrap_or(value);

                u32::from_str_radix(hex, 16).ok()
            }
            _ => value.parse().ok(),
        }
    })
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
/// use pushrod::preferences::system::parse_portal_value;
///
/// assert_eq!(parse_portal_value("(<<uint32 1>>,)\n").as_deref(), Some("1"));
/// assert_eq!(parse_portal_value("(<<false>>,)").as_deref(), Some("false"));
/// assert_eq!(parse_portal_value("(<1.25>,)").as_deref(), Some("1.25"));
/// assert_eq!(parse_portal_value("()"), None);
/// ```
pub fn parse_portal_value(output: &str) -> Option<String> {
    let inner = output
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim_end_matches(',')
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim();

    // A typed number (`uint32 1`, `double 1.25`) carries its type first.
    let value = inner.rsplit(' ').next()?.trim_matches('\'');

    (!value.is_empty()).then(|| value.to_string())
}

/// Reads the preferences again on a thread of its own, and hands each change to the backend.
pub struct PreferenceWatch {
    /// The changed readings, oldest first.
    changes: Receiver<SystemPreferences>,
    /// Set when the backend is dropped, to end the thread.
    stop: Arc<AtomicBool>,
}

impl std::fmt::Debug for PreferenceWatch {
    /// Formats the value for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreferenceWatch").finish_non_exhaustive()
    }
}

impl PreferenceWatch {
    /// Starts watching: every `interval`, `read` is called on a new thread, and a reading that
    /// differs from the last one is queued and `waker` called.
    ///
    /// # Arguments
    ///
    /// * `initial` - The reading the backend already reported.
    /// * `interval` - How long to wait between readings.
    /// * `read` - Reads the preferences.
    /// * `waker` - Wakes the run loop, if the backend has a way to.
    ///
    /// # Returns
    ///
    /// The watch, or `None` if the thread could not be started (the preferences then stay as
    /// first read).
    pub fn start(
        initial: SystemPreferences,
        interval: Duration,
        read: impl Fn() -> SystemPreferences + Send + 'static,
        waker: Option<Waker>,
    ) -> Option<Self> {
        let (sender, changes) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);

        let spawned = thread::Builder::new()
            .name("pushrod-preferences".into())
            .spawn(move || {
                let mut last = initial;

                loop {
                    thread::sleep(interval);

                    if stopped.load(Ordering::Relaxed) {
                        break;
                    }

                    let now = read();

                    if now == last {
                        continue;
                    }

                    last = now;

                    if sender.send(now).is_err() {
                        break;
                    }

                    if let Some(wake) = &waker {
                        wake();
                    }
                }
            });

        match spawned {
            Ok(_) => Some(Self { changes, stop }),
            Err(error) => {
                log::warn!(
                    target: "pushrod::preferences",
                    "[preferences] Could not start watching the system preferences: {error}"
                );
                None
            }
        }
    }

    /// Takes the latest change since the last call.
    ///
    /// # Returns
    ///
    /// The newest reading, or `None` if nothing changed.
    pub fn take_change(&self) -> Option<SystemPreferences> {
        self.changes.try_iter().last()
    }
}

impl Drop for PreferenceWatch {
    /// Ends the watch thread at its next wake-up.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;
    use std::time::Instant;

    #[test]
    fn macos_flags_parse() {
        assert_eq!(parse_macos_flag("1"), Some(true));
        assert_eq!(parse_macos_flag(" YES \n"), Some(true));
        assert_eq!(parse_macos_flag("false"), Some(false));
        assert_eq!(parse_macos_flag(""), None);
    }

    #[test]
    fn reg_values_parse_in_hex_and_decimal() {
        let out = "\r\nHKEY_CURRENT_USER\\Control Panel\\Accessibility\\HighContrast\r\n    Flags    REG_SZ    126\r\n\r\n";

        assert_eq!(parse_reg_value(out, "Flags"), Some(126));
        assert_eq!(
            parse_reg_value(
                "    AppsUseLightTheme    REG_DWORD    0x0",
                "AppsUseLightTheme"
            ),
            Some(0)
        );
        assert_eq!(
            parse_reg_value("    MinAnimate    REG_SZ    zero", "MinAnimate"),
            None
        );
        assert_eq!(parse_reg_value("", "Flags"), None);
    }

    #[test]
    fn portal_values_parse_with_and_without_types() {
        assert_eq!(parse_portal_value("(<<uint32 0>>,)").as_deref(), Some("0"));
        assert_eq!(parse_portal_value("(<<true>>,)").as_deref(), Some("true"));
        assert_eq!(
            parse_portal_value("(<<double 1.5>>,)").as_deref(),
            Some("1.5")
        );
        assert_eq!(
            parse_portal_value("(<<'prefer-dark'>>,)").as_deref(),
            Some("prefer-dark")
        );
        assert_eq!(parse_portal_value(""), None);
    }

    #[test]
    #[cfg_attr(miri, ignore = "runs a child process")]
    fn reading_never_fails() {
        // Whatever the machine, a reading comes back with the text scale in range.
        let prefs = read_system_preferences();

        assert!((50..=400).contains(&prefs.text_scale_percent));
    }

    #[test]
    #[cfg_attr(miri, ignore = "waits on a thread in real time")]
    fn the_watch_reports_only_changes_and_wakes_the_loop() {
        let current = Arc::new(Mutex::new(SystemPreferences::new()));
        let wakes = Arc::new(AtomicUsize::new(0));
        let reader = Arc::clone(&current);
        let counter = Arc::clone(&wakes);
        let waker: Waker = Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        let watch = PreferenceWatch::start(
            SystemPreferences::new(),
            Duration::from_millis(5),
            move || *reader.lock().unwrap(),
            Some(waker),
        )
        .unwrap();

        thread::sleep(Duration::from_millis(30));
        assert_eq!(watch.take_change(), None);
        assert_eq!(wakes.load(Ordering::SeqCst), 0);

        let high = SystemPreferences::new().with_high_contrast(true);

        *current.lock().unwrap() = high;

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut seen = None;

        while seen.is_none() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
            seen = watch.take_change();
        }

        assert_eq!(seen, Some(high));
        assert!(wakes.load(Ordering::SeqCst) >= 1);
    }
}
