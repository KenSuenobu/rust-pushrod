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

//! `form_load`: bytes into the form reader (`FormFile::from_bytes`), then every form the file
//! names into a headless engine with the standard widgets registered (`Engine::load_form`).
//! Malformed input must give an error, never a panic, a hang, or a huge allocation.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pushrod::engine::Engine;
use pushrod::form::FormFile;
use pushrod::geometry::size;

/// The most forms built per input, so one input cannot run for long.
const MAX_FORMS: usize = 8;

fuzz_target!(|data: &[u8]| {
    let Ok(file) = FormFile::from_bytes(data) else {
        return;
    };
    let mut engine: Engine = Engine::new(size(320, 200), 30);

    pushrod_widgets::register(engine.widget_registry());
    for form in file.forms.iter().take(MAX_FORMS) {
        let _ = engine.load_form(&file, &form.name);
    }
});
