// Waveform Player Example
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

//! Plays the selection of a waveform through SDL audio.
//!
//! ```text
//! cargo run -p pushrod-extra-showcase --example waveform_player
//! cargo run -p pushrod-extra-showcase --example waveform_player -- some.wav
//! ```
//!
//! With no file, it shows the Showcase's twenty-second melody.  Drag across the waveform to
//! select, then press Play (or Space): the selection plays, and the playhead moves through it.
//! With no selection, it plays from the playhead to the end.  Loop (or `L`) plays the selection
//! over and over.  Clicking elsewhere while playing plays from there.
//!
//! The waveform draws and keeps time; this example owns the sound.  It listens to the
//! waveform's transport, queues the frames to play on an SDL audio queue, and clears the queue
//! when the user pauses or stops.

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use pushrod::engine::{Engine, Ui};
use pushrod::geometry::size;
use pushrod_extra_showcase::pages::waveform::{RATE, melody};
use pushrod_extra_widgets::waveform::{TransportAction, Waveform, WaveformCallbacks};
use pushrod_sdl2::WindowSettings;
use pushrod_sdl2::sdl2::Sdl;
use pushrod_sdl2::sdl2::audio::{
    AudioCVT, AudioFormat, AudioQueue, AudioSpecDesired, AudioSpecWAV,
};

/// The seconds of sound kept queued ahead while looping.
const AHEAD: f64 = 1.0;

/// What the example plays with.
struct Player {
    /// Keeps SDL running while the queue is open.
    _sdl: Sdl,
    /// The audio device, fed interleaved samples.
    queue: AudioQueue<f32>,
    /// The frames of the waveform that loop: the selection, or all of it.
    range: std::ops::Range<usize>,
    /// Whether sound is playing.
    playing: bool,
    /// Whether the range plays again when it ends.
    looping: bool,
}

impl Player {
    /// Queues some frames of the waveform's channels, interleaved as the device wants them.
    ///
    /// # Arguments
    ///
    /// * `waveform` - The waveform holding the samples.
    /// * `frames` - The frames to queue.
    fn queue_frames(&self, waveform: &Waveform, frames: std::ops::Range<usize>) {
        let channels: Vec<&[f32]> = (0..waveform.channel_count())
            .filter_map(|n| waveform.get_channel(n))
            .collect();
        let wanted = usize::from(self.queue.spec().channels.max(1));
        let mut samples = Vec::with_capacity(frames.len() * wanted);

        for frame in frames {
            for channel in 0..wanted {
                // Mono plays on every channel; stereo on its own two.
                let from = channels[channel.min(channels.len() - 1)];

                samples.push(from[frame]);
            }
        }

        if let Err(error) = self.queue.queue_audio(&samples) {
            eprintln!("can't play: {error}");
        }
    }

    /// Starts playing from the playhead to the end of the selection, or of the audio.
    ///
    /// # Arguments
    ///
    /// * `waveform` - The waveform, already playing.
    fn start(&mut self, waveform: &Waveform) {
        let rate = f64::from(waveform.get_rate());
        let range = waveform.selected_frames().unwrap_or(0..waveform.frames());
        let from =
            ((waveform.get_playhead() * rate).round() as usize).clamp(range.start, range.end);

        self.queue.clear();
        self.queue_frames(waveform, from..range.end);
        self.range = range;
        self.playing = true;
        self.queue.resume();
    }

    /// Stops the sound and forgets what was queued.
    fn halt(&mut self) {
        self.playing = false;
        self.queue.pause();
        self.queue.clear();
    }
}

/// Reads a WAV file into one list of samples for each channel.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// The frames a second and the channels, or why the file can't be read.
fn read_wav(path: &str) -> Result<(u32, Vec<Vec<f32>>), String> {
    let wav = AudioSpecWAV::load_wav(path)?;
    let channels = wav.channels.max(1);
    let convert = AudioCVT::new(
        wav.format,
        channels,
        wav.freq,
        AudioFormat::F32LSB,
        channels,
        wav.freq,
    )?;
    let bytes = convert.convert(wav.buffer().to_vec());
    let samples: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let count = usize::from(channels);
    let split = (0..count)
        .map(|c| samples.iter().skip(c).step_by(count).copied().collect())
        .collect();

    Ok((u32::try_from(wav.freq).unwrap_or(RATE), split))
}

/// Opens the window, plays what the waveform's transport asks for, and runs until closed.
///
/// # Returns
///
/// Success, or failure with the error printed.
fn main() -> ExitCode {
    let (rate, channels) = match std::env::args().nth(1) {
        Some(path) => match read_wav(&path) {
            Ok(audio) => audio,
            Err(error) => {
                eprintln!("{path}: {error}");
                return ExitCode::FAILURE;
            }
        },
        None => (RATE, melody(RATE, 20)),
    };
    // SDL counts its users, so this and the window's share one SDL.
    let opened = pushrod_sdl2::sdl2::init().and_then(|sdl| {
        let audio = sdl.audio()?;
        let wanted = AudioSpecDesired {
            freq: i32::try_from(rate).ok(),
            channels: u8::try_from(channels.len().min(2)).ok(),
            samples: None,
        };
        let queue = audio.open_queue::<f32, _>(None, &wanted)?;

        Ok((sdl, queue))
    });
    let (sdl, queue) = match opened {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("no audio: {error}");
            return ExitCode::FAILURE;
        }
    };
    let player = Rc::new(RefCell::new(Player {
        _sdl: sdl,
        queue,
        range: 0..0,
        playing: false,
        looping: false,
    }));
    let mut engine: Engine<()> = Engine::new(size(640, 260), 30);
    let waveform = engine.add_widget(
        Waveform::new()
            .audio(rate, channels)
            .size(620, 240)
            .at(10, 10),
    );

    let transport = Rc::clone(&player);

    engine.on_transport(waveform, move |_, ui, id, action, _at| {
        let mut player = transport.borrow_mut();
        let Some(shown) = ui.get::<Waveform>(id) else {
            return;
        };

        match action {
            TransportAction::Play => player.start(shown),
            TransportAction::LoopOn => player.looping = true,
            TransportAction::LoopOff => player.looping = false,
            _ => player.halt(),
        }
    });

    // Clicking or selecting while playing plays from the new playhead.
    let moved = Rc::clone(&player);

    engine.on_waveform_change(waveform, move |_, ui, id, _change| {
        let mut player = moved.borrow_mut();

        if let Some(shown) = ui.get::<Waveform>(id).filter(|w| w.is_playing()) {
            player.start(shown);
        }
    });

    // While looping, keep a second of the range queued ahead.
    let looping = Rc::clone(&player);

    engine.on_timer(
        Duration::from_millis(100),
        true,
        move |_, ui: &mut Ui<()>| {
            let player = looping.borrow();

            if !(player.playing && player.looping) || player.range.is_empty() {
                return;
            }

            let spec = player.queue.spec();
            let second = f64::from(spec.freq) * f64::from(spec.channels) * 4.0;

            if f64::from(player.queue.size()) < second * AHEAD
                && let Some(shown) = ui.get::<Waveform>(waveform)
            {
                player.queue_frames(shown, player.range.clone());
            }
        },
    );

    let mut window = WindowSettings::new("Waveform Player", size(640, 260));

    window.resizable = false;

    match pushrod_sdl2::run(engine, window, ()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
