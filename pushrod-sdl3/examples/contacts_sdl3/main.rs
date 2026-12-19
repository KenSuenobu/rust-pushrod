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

//! The reference application on `SDL3`: the contact-card editor of `pushrod-sdl2`, compiled from
//! the same files.  Only the `backend` module below differs.
//!
//! Run it with `cargo run -p pushrod-sdl3 --example contacts_sdl3`.  It takes the same options as the
//! `pushrod-sdl2` example, such as `--screenshot <file.png>`.  All sample data is fictional.

/// The backend the application runs on, the only place it is named.
mod backend {
    pub use pushrod_sdl3::{Sdl3Backend as SdlBackend, WindowSettings, run};
}
#[path = "../../../pushrod-sdl2/examples/contacts/key_relay.rs"]
mod key_relay;
#[path = "../../../pushrod-sdl2/examples/contacts/model.rs"]
mod model;
#[path = "../../../pushrod-sdl2/examples/contacts/window.rs"]
mod window;

use backend::WindowSettings;
use model::ContactBook;
use window::{App, Screen};

pub fn main() -> Result<(), pushrod::error::Error> {
    let args: Vec<String> = std::env::args().collect();

    if let Some(index) = args.iter().position(|a| a == "--screenshot")
        && let Some(path) = args.get(index + 1)
    {
        let screen = Screen::from_word(args.get(index + 2).map(String::as_str));

        return window::render_screen(screen, path);
    }

    if let Some(index) = args.iter().position(|a| a == "--screenshots")
        && let Some(dir) = args.get(index + 1)
    {
        for screen in Screen::ALL {
            window::render_screen(screen, &format!("{dir}/{}.png", screen.name()))?;
        }

        return Ok(());
    }

    let app = App::new(ContactBook::default());
    let (engine, _ids) = window::build(window::WINDOW, &app);
    let mut settings = WindowSettings::new(window::TITLE, window::WINDOW);

    settings.resizable = true;
    backend::run(engine, settings, app)?;

    Ok(())
}
