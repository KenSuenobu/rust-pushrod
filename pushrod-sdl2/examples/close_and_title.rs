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

//! The window title changed at run time, and a close request that asks before closing.
//!
//! - **Edit** marks the pretend document as changed: the title gains a `*`.
//! - **Save** clears the mark.
//! - Closing the window (its close button, or Cmd-Q) with the mark asks whether to close
//!   anyway: **Close** closes, **Cancel** keeps the window.  Without the mark it closes at once.
//!
//! Run it with `cargo run -p pushrod-sdl2 --example close_and_title`.  All sample data is
//! fictional.

use pushrod::engine::{CloseDecision, Engine, Ui};
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_sdl2::WindowSettings;
use pushrod_widgets::alert::{AlertExt, AlertKind};
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The window size, in pixels.
const WINDOW_W: u32 = 420;
const WINDOW_H: u32 = 160;

/// The pretend document's name.
const DOCUMENT: &str = "notes.txt";

/// The example's state.
#[derive(Debug, Default)]
struct Document {
    /// The document has changes that are not saved.
    changed: bool,
}

/// Shows whether the document has changes, in the title and on the status line.
///
/// # Arguments
///
/// * `document` - The state.
/// * `ui` - The callback's `Ui`.
/// * `status` - The status line's ID.
fn show(document: &Document, ui: &mut Ui<Document>, status: WidgetId) {
    let mark = if document.changed { " *" } else { "" };

    ui.set_window_title(format!("pushrod: {DOCUMENT}{mark}"));

    if let Some(text) = ui.get_mut::<Text>(status) {
        text.set_text(if document.changed {
            "Changed: closing asks first.".to_string()
        } else {
            "Saved: closing closes at once.".to_string()
        });
    }
}

pub fn main() -> Result<(), pushrod::error::Error> {
    let settings = WindowSettings::new(format!("pushrod: {DOCUMENT}"), size(WINDOW_W, WINDOW_H));
    let mut engine: Engine<Document> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    engine.add_widget(
        Text::new("Edit adds * to the title; Save removes it.")
            .at(20, 20)
            .size(380, 20),
    );

    let edit = engine.add_widget(Button::new("Edit").at(20, 56).size(100, 24));
    let save = engine.add_widget(Button::new("Save").at(140, 56).size(100, 24));
    let status = engine.add_widget(
        Text::new("Saved: closing closes at once.")
            .at(20, 120)
            .size(380, 20),
    );

    engine.on_click(edit, move |document: &mut Document, ui| {
        document.changed = true;
        show(document, ui, status);
    });
    engine.on_click(save, move |document: &mut Document, ui| {
        document.changed = false;
        show(document, ui, status);
    });
    engine.on_close_request(|document: &mut Document, ui| {
        if !document.changed {
            return CloseDecision::Close;
        }

        if ui.widgets().top_modal().is_some() {
            return CloseDecision::Stay;
        }

        ui.alert(
            AlertKind::Question,
            &format!("Close without saving {DOCUMENT}?"),
            "Your changes are lost if you close now.",
            &["Close", "Cancel"],
            1,
            |_document, ui, choice| {
                if choice == 0 {
                    ui.quit();
                }
            },
        );

        CloseDecision::Stay
    });

    pushrod_sdl2::run(engine, settings, Document::default())?;

    Ok(())
}
