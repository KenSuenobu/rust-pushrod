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

//! Application code (not a widget) places text on the clipboard through the widget cache.

use pushrod::backend::Backend;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;

#[test]
fn text_set_on_the_cache_reaches_the_clipboard_on_the_next_frame() {
    let mut engine: Engine<()> = Engine::new(size(100, 100), 30);
    let mut backend = HeadlessBackend::new(size(100, 100));

    engine.widgets().set_clipboard_text("ids::images::LOGO");
    // The empty script closes the window after one pass, which hands the text on.
    engine.run(&mut backend, ());

    assert_eq!(
        backend.clipboard_text().as_deref(),
        Some("ids::images::LOGO")
    );
}
