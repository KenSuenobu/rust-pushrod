//! The reference application's main screens, drawn with `SDL3` and compared with the golden images
//! of `pushrod-sdl2` (issue #135).  The application itself is compiled from the files of
//! `pushrod-sdl2/examples/contacts`, unchanged; its behavior is tested there, without a window.
//!
//! Set `PUSHROD_GOLDEN=1` to compare.

/// The backend the application runs on.
mod backend {
    pub use pushrod_sdl3::{Sdl3Backend as SdlBackend, WindowSettings};
}
#[path = "../../pushrod-sdl2/examples/contacts/key_relay.rs"]
mod key_relay;
#[path = "../../pushrod-sdl2/examples/contacts/model.rs"]
mod model;
#[path = "../../pushrod-sdl2/tests/support/mod.rs"]
mod support;
#[path = "../../pushrod-sdl2/examples/contacts/window.rs"]
#[allow(dead_code)] // Only the screens are used here.
mod window;

use support::golden::{check_golden, load_png};
use window::Screen;

#[test]
fn the_main_screens_match_their_golden_images() {
    // Text antialiasing differs between platforms, so the comparison runs where the goldens
    // were made (the `golden` CI job) and wherever it is asked for, as in `visual.rs`.
    if std::env::var_os("PUSHROD_GOLDEN").is_none() && std::env::var_os("UPDATE_GOLDEN").is_none() {
        eprintln!(
            "skipped: set PUSHROD_GOLDEN=1 to compare the contacts screens with tests/golden"
        );

        return;
    }

    // SAFETY: set before this test starts SDL; no other test in this binary reads them.
    unsafe {
        if std::env::var_os("SDL_VIDEODRIVER").is_none() {
            std::env::set_var("SDL_VIDEODRIVER", "dummy");
        }

        // The software renderer is deterministic, like the one `visual.rs` uses.
        if std::env::var_os("SDL_RENDER_DRIVER").is_none() {
            std::env::set_var("SDL_RENDER_DRIVER", "software");
        }
    }

    let dir = std::env::temp_dir().join(format!("pushrod-contacts-{}", std::process::id()));
    let mut failures = Vec::new();

    std::fs::create_dir_all(&dir).unwrap();

    for screen in Screen::ALL {
        let path = dir.join(format!("{}.png", screen.name()));

        window::render_screen(screen, path.to_str().unwrap()).unwrap();

        let pixels = load_png(&path).unwrap();

        failures.extend(check_golden(screen.name(), &pixels));
    }

    let _ = std::fs::remove_dir_all(&dir);

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
