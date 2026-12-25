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

//! A headless window on a system whose file dialogs are scripted, so no real one ever opens.  The
//! Showcase's tests use it too.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::backend::{Backend, Waker};
use pushrod::color::Color;
use pushrod::event::{EngineEvent, EventMask};
use pushrod::file_dialog::FileDialog;
use pushrod::geometry::{Rect, Size};
use pushrod::input::{InputEvent, TextInputPurpose};
use pushrod::paint::{CachePolicy, Painter};
use pushrod::widget::WidgetId;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

/// What the scripted system does: the answers it gives, and the dialogs it was asked to show.
#[derive(Default)]
pub struct System {
    pub answers: VecDeque<Result<Option<PathBuf>, String>>,
    pub shown: Vec<FileDialog>,
    /// How many frames the window had presented when each dialog opened.
    pub frames: Vec<usize>,
}

/// A headless window on a system with (or without) file dialogs of its own.
pub struct NativeBackend {
    pub inner: HeadlessBackend,
    pub available: bool,
    /// Input delivered one event for each poll, so a frame is drawn in between.
    pub script: VecDeque<InputEvent>,
    pub system: Rc<RefCell<System>>,
}

impl NativeBackend {
    /// Creates a window whose dialogs give the answers in order.
    pub fn new(
        size: Size,
        available: bool,
        answers: impl IntoIterator<Item = Result<Option<PathBuf>, String>>,
    ) -> Self {
        Self {
            inner: HeadlessBackend::new(size),
            available,
            script: VecDeque::new(),
            system: Rc::new(RefCell::new(System {
                answers: answers.into_iter().collect(),
                ..System::default()
            })),
        }
    }
}

impl Backend for NativeBackend {
    fn has_native_file_dialog(&self) -> bool {
        self.available
    }

    fn show_file_dialog(&mut self, dialog: &FileDialog) -> Result<Option<PathBuf>, String> {
        let mut system = self.system.borrow_mut();

        system.shown.push(dialog.clone());
        system.frames.push(self.inner.frames);
        system.answers.pop_front().expect("an answer is scripted")
    }

    fn cache_policy(&self) -> CachePolicy {
        self.inner.cache_policy()
    }

    fn window_size(&self) -> Size {
        self.inner.window_size()
    }

    fn resize_window(&mut self, size: Size) {
        self.inner.resize_window(size);
    }

    fn set_event_mask(&mut self, mask: EventMask) {
        self.inner.set_event_mask(mask);
    }

    fn set_text_input(&mut self, active: bool, purpose: TextInputPurpose) {
        self.inner.set_text_input(active, purpose);
    }

    fn poll_events(&mut self, wait: Option<Duration>) -> Vec<InputEvent> {
        match self.script.pop_front() {
            Some(event) => vec![event],
            None => self.inner.poll_events(wait),
        }
    }

    fn waker(&self) -> Option<Waker> {
        self.inner.waker()
    }

    fn paint_widget(&mut self, id: WidgetId, size: Size, paint: &mut dyn FnMut(&mut dyn Painter)) {
        self.inner.paint_widget(id, size, paint);
    }

    fn measure(&mut self, measure: &mut dyn FnMut(&mut dyn Painter)) {
        self.inner.measure(measure);
    }

    fn begin_frame(&mut self, clear: Color) {
        self.inner.begin_frame(clear);
    }

    fn draw_widget(&mut self, id: WidgetId, source: Rect, dest: Rect) {
        self.inner.draw_widget(id, source, dest);
    }

    fn present(&mut self) {
        self.inner.present();
    }

    fn take_notices(&mut self) -> Vec<EngineEvent> {
        self.inner.take_notices()
    }

    fn clipboard_text(&mut self) -> Option<String> {
        self.inner.clipboard_text()
    }

    fn has_clipboard_text(&mut self) -> bool {
        self.inner.has_clipboard_text()
    }

    fn set_clipboard_text(&mut self, text: &str) {
        self.inner.set_clipboard_text(text);
    }

    fn open_url(&mut self, url: &str) -> Result<(), String> {
        self.inner.open_url(url)
    }
}
