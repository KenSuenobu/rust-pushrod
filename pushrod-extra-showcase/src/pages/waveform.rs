// Waveform Page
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

//! The Waveform page: the roadmap mockup's twenty seconds of a stereo melody, with two markers
//! and a selection, buttons that load the melody or an hour of audio, and a line that reports
//! the times the waveform posts.  The page has no sound; the `waveform_player` example plays
//! the same melody through SDL audio.

use std::f32::consts::TAU;
use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::waveform::{
    TransportAction, TransportChanged, Waveform, WaveformChange, WaveformChanged,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("waveform.rs")));

/// The melody's notes, in hertz: one every half second, then again from the first.
const NOTES: [f32; 12] = [
    262.0, 330.0, 392.0, 523.0, 392.0, 330.0, 294.0, 349.0, 440.0, 349.0, 294.0, 247.0,
];

/// The frames a second of the page's melody.
pub const RATE: u32 = 11_025;

/// The frames a second of the page's hour of audio: fewer, so that it is made quickly.
const HOUR_RATE: u32 = 4_000;

/// The page's buttons, which load the melody or an hour of audio.
const BUTTONS: [&str; 2] = ["Melody", "One Hour"];

/// Makes a melody that the waveform shows and the example plays: plucked notes, each half a
/// second, drifting from the left channel to the right and back.
///
/// # Arguments
///
/// * `rate` - The frames a second.
/// * `seconds` - How long it is.
///
/// # Returns
///
/// The left and right channels, from -1 to 1.
pub fn melody(rate: u32, seconds: u32) -> Vec<Vec<f32>> {
    let frames = (rate * seconds) as usize;
    let rate = rate as f32;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);

    for frame in 0..frames {
        let t = frame as f32 / rate;
        let note = (t * 2.0) as usize;
        let into = t - note as f32 / 2.0;
        let pitch = NOTES[note % NOTES.len()];
        let tone = (TAU * pitch * t).sin() * 0.6 + (TAU * pitch * 2.0 * t).sin() * 0.2;
        let sample = tone * (-into * 6.0).exp();
        let pan = 0.5 + 0.4 * (t * 0.6).sin();

        left.push(sample * (1.0 - pan) * 1.6);
        right.push(sample * pan * 1.6);
    }

    vec![left, right]
}

/// Makes an hour of mono audio: the melody's left channel, louder and softer by turns.
///
/// # Returns
///
/// The one channel, at [`HOUR_RATE`] frames a second.
fn hour() -> Vec<Vec<f32>> {
    let phrase = melody(HOUR_RATE, 20).swap_remove(0);
    let mut samples = Vec::with_capacity(phrase.len() * 180);

    for n in 0..180 {
        let gain = (n % 6 + 2) as f32 / 7.0;

        samples.extend(phrase.iter().map(|s| s * gain));
    }

    vec![samples]
}

/// Writes a time in seconds, to the millisecond.
///
/// # Arguments
///
/// * `seconds` - The time.
///
/// # Returns
///
/// Such as `6.000 s`.
fn seconds(seconds: f64) -> String {
    format!("{seconds:.3} s")
}

/// The Waveform page.
#[derive(Debug)]
pub struct WaveformPage;

impl Page for WaveformPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Waveform"`.
    fn name(&self) -> &'static str {
        "Waveform"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.waveform"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.waveform"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "Audio drawn as a waveform with zoom, selection, markers and a playhead, plus play, stop \
         and loop controls."
    }

    /// Builds the page: the mockup's melody with two markers and a selection, the buttons,
    /// and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(620, 350));

        label(
            ui,
            root,
            10,
            10,
            600,
            "Drag to select, M marks the playhead, Space plays. Ctrl+wheel, + and - zoom.",
        );

        // As in the mockup: twenty seconds, markers at 4 and 12, and 6 to 9 selected.
        let mut waveform = Waveform::new()
            .audio(RATE, melody(RATE, 20))
            .size(600, 240)
            .at(10, 36);

        waveform.set_markers([4.0, 12.0]);
        waveform.set_selection(Some((6.0, 9.0)));
        waveform.set_playhead(6.0);
        ui.widgets().add_child(root, Box::new(waveform));

        for (n, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name).at(10 + n as i32 * 97, 286).size(91, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let mut status = Text::new("Selected 6.000 s to 9.000 s.")
            .at(10, 324)
            .size(600, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Loads the audio a button names, and reports what the waveform posted on the status
    /// line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let Some(view) = children
            .iter()
            .copied()
            .find(|&id| ui.get::<Waveform>(id).is_some())
        else {
            return;
        };
        let line = match event {
            Event::Clicked { id, .. } if children.contains(id) => {
                let Some(name) = ui.get::<Button>(*id).map(Button::get_text) else {
                    return;
                };
                let audio = if name == BUTTONS[1] {
                    (HOUR_RATE, hour())
                } else {
                    (RATE, melody(RATE, 20))
                };
                let Some(waveform) = ui.get_mut::<Waveform>(view) else {
                    return;
                };

                waveform.set_audio(audio.0, audio.1);
                format!("Loaded {}.", seconds(waveform.duration()))
            }
            Event::Custom(custom) => {
                if let Some(changed) = custom.payload::<WaveformChanged>() {
                    match changed.change {
                        WaveformChange::Selected { start, end } => {
                            format!("Selected {} to {}.", seconds(start), seconds(end))
                        }
                        WaveformChange::SelectionCleared => "Selection cleared.".to_string(),
                        WaveformChange::MarkerAdded { index, at } => {
                            format!("Marker {} added at {}.", index + 1, seconds(at))
                        }
                        WaveformChange::MarkerMoved { index, at } => {
                            format!("Marker {} moved to {}.", index + 1, seconds(at))
                        }
                        WaveformChange::PlayheadMoved { at } => {
                            format!("Playhead at {}.", seconds(at))
                        }
                        _ => return,
                    }
                } else if let Some(changed) = custom.payload::<TransportChanged>() {
                    let action = match changed.action {
                        TransportAction::Play => "Playing",
                        TransportAction::Pause => "Paused",
                        TransportAction::Stop => "Stopped",
                        TransportAction::LoopOn => "Looping",
                        TransportAction::LoopOff => "Not looping",
                        TransportAction::Ended => "Ended",
                        _ => return,
                    };

                    format!("{action} at {}.", seconds(changed.at))
                } else {
                    return;
                }
            }
            _ => return,
        };
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(line);
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}
