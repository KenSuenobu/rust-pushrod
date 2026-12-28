// Terminal View Page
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

//! The Terminal View page: the roadmap mockup's build output, and a demo feed that stands in for
//! a terminal emulator.  "Run Build" writes a build a line at a time, with wide characters and
//! combining marks at its end; "Heavy Output" writes 2,000 lines at once into the scrollback.
//! The other controls choose the cursor.  A line at the bottom shows the text copied last.

use std::sync::LazyLock;
use std::time::Duration;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{point, size};
use pushrod::paint::Painter;
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_extra_widgets::terminal_view::{
    CellAttributes, CellStyle, CursorStyle, TerminalView, TextCopied,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("terminal_view.rs")));

/// The columns and rows of the page's terminal.
const GRID: (usize, usize) = (60, 12);

/// The buttons, left to right: their labels.
const BUTTONS: [&str; 6] = [
    "Run Build",
    "Heavy Output",
    "Clear",
    "Block",
    "Bar",
    "Underline",
];

/// How many lines "Heavy Output" writes.
const HEAVY_LINES: usize = 2_000;

/// How long the feed waits between two lines of a build.
const LINE_TIME: Duration = Duration::from_millis(120);

/// How a piece of a line looks.
#[derive(Debug, Clone, Copy)]
enum Tone {
    /// The view's own colors.
    Plain,
    /// Bold green: a step that went well.
    Good,
    /// Bold amber: a warning.
    Warning,
    /// Bold red, inverted: an error's badge.
    Error,
    /// Dim: a note.
    Dim,
    /// Underlined.
    Underlined,
}

impl Tone {
    /// Returns the cell style of the tone.
    ///
    /// # Returns
    ///
    /// The style.
    fn style(self) -> CellStyle {
        let bold = CellAttributes::BOLD;

        match self {
            Tone::Plain => CellStyle::new(),
            Tone::Good => CellStyle::new()
                .foreground(Color::RGB(40, 110, 50))
                .attributes(bold),
            Tone::Warning => CellStyle::new()
                .foreground(Color::RGB(150, 100, 0))
                .attributes(bold),
            Tone::Error => CellStyle::new()
                .foreground(Color::RGB(176, 0, 0))
                .attributes(bold | CellAttributes::INVERSE),
            Tone::Dim => CellStyle::new().attributes(CellAttributes::DIM),
            Tone::Underlined => CellStyle::new().attributes(CellAttributes::UNDERLINE),
        }
    }
}

/// A line of output: its pieces, left to right.
type Line = &'static [(&'static str, Tone)];

/// The lines the view starts with: the mockup's build output.
const BUILD: [Line; 6] = [
    &[("$ cargo build", Tone::Plain)],
    &[
        ("   ", Tone::Plain),
        ("Compiling", Tone::Good),
        (" contact-dialog v0.1.0", Tone::Plain),
    ],
    &[
        ("warning", Tone::Warning),
        (": unused variable `count`", Tone::Plain),
    ],
    &[("  --> src/forms/main.rs:14:9", Tone::Dim)],
    &[(" error ", Tone::Error), (" mismatched types", Tone::Plain)],
    &[
        ("    ", Tone::Plain),
        ("Finished", Tone::Good),
        (" dev in ", Tone::Plain),
        ("2.41s", Tone::Underlined),
    ],
];

/// The lines "Run Build" writes after the build: wide characters, which take two cells each,
/// and letters with combining marks.
const NOTES: [Line; 4] = [
    &[("$ cat notes.txt", Tone::Plain)],
    &[
        ("日本語のテキスト", Tone::Plain),
        ("  two cells each", Tone::Dim),
    ],
    &[("한국어 中文", Tone::Plain)],
    &[
        ("cafe\u{301} nai\u{308}ve", Tone::Plain),
        ("  combining marks", Tone::Dim),
    ],
];

/// Returns a line of what "Run Build" writes.
///
/// # Arguments
///
/// * `index` - The line's place in the feed.
///
/// # Returns
///
/// The line, or `None` past the end of the feed.
fn feed_line(index: usize) -> Option<Line> {
    BUILD.iter().chain(NOTES.iter()).nth(index).copied()
}

/// Writes a line on the cursor's row, as an emulator would on a line feed: the row is replaced,
/// and the cursor moves to the start of the next row.  On the last row the screen scrolls up,
/// which moves its top row into the scrollback.
///
/// # Arguments
///
/// * `view` - The terminal.
/// * `line` - The pieces of the line.
fn write_line(view: &mut TerminalView, line: &[(&str, Tone)]) {
    let (row, _) = view.get_cursor();
    let mut column = 0;

    view.clear_row(row);

    for (text, tone) in line {
        column = view.put_text(row, column, text, tone.style());
    }

    if row + 1 < view.rows() {
        view.set_cursor(row + 1, 0);
    } else {
        view.scroll_up(1);
        view.set_cursor(row, 0);
    }
}

/// Writes the shell's prompt on the cursor's row, and leaves the cursor after it.
///
/// # Arguments
///
/// * `view` - The terminal.
fn write_prompt(view: &mut TerminalView) {
    let (row, _) = view.get_cursor();

    view.clear_row(row);
    view.put_text(row, 0, "$ ", CellStyle::new());
    view.set_cursor(row, 2);
}

/// Stands in for a running program: on each frame of a build it releases the lines whose time
/// has come, and tells the page with `ValueChanged`.  It draws nothing.
#[derive(Debug)]
struct Feeder {
    core: WidgetCore,
    /// Whether a build is running.
    running: bool,
    /// How long the build has waited since its last line.
    waited: Duration,
    /// How many lines of the feed the build has released.
    sent: usize,
    /// How many of them the page has written to the terminal.
    written: usize,
}

impl Feeder {
    fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(1, 1));

        core.set_event_mask(EventMask::TIMER);

        Self {
            core,
            running: false,
            waited: Duration::ZERO,
            sent: 0,
            written: 0,
        }
    }
}

impl Widget for Feeder {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, _p: &mut dyn Painter) {}

    /// Releases the lines whose time has come, and asks for another frame while lines remain.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let Event::Tick { elapsed } = event else {
            return Propagation::Continue;
        };

        if !self.running {
            return Propagation::Continue;
        }

        self.waited += *elapsed;

        let before = self.sent;

        while self.waited >= LINE_TIME && feed_line(self.sent).is_some() {
            self.waited -= LINE_TIME;
            self.sent += 1;
        }

        self.running = feed_line(self.sent).is_some();

        if self.sent != before {
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }

        if self.running {
            ctx.request_animation();
        }

        Propagation::Continue
    }
}

/// The Terminal View page.
#[derive(Debug)]
pub struct TerminalViewPage;

impl Page for TerminalViewPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Terminal View"`.
    fn name(&self) -> &'static str {
        "Terminal View"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.terminal_view"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.terminal_view"]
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
        "A grid of terminal cells with a cursor, mouse selection, and scrollback, fed by any emulator."
    }

    /// Builds the page: a terminal holding the mockup's build output, buttons that feed it and
    /// choose its cursor, and a line showing the text copied last.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(521, 324));

        label(
            ui,
            root,
            10,
            10,
            501,
            "Drag to select, double-click a word, triple-click a line; Ctrl+Shift+C copies.",
        );

        let mut view = TerminalView::new(GRID.0, GRID.1).at(10, 36);

        for line in BUILD {
            write_line(&mut view, line);
        }

        write_prompt(&mut view);
        ui.widgets().add_child(root, Box::new(view));

        for (n, name) in BUTTONS.into_iter().enumerate() {
            let button = Button::new(name).at(10 + n as i32 * 84, 256).size(80, 26);

            ui.widgets().add_child(root, Box::new(button));
        }

        let blink = CheckBox::new("Blink").at(10, 290).size(80, 20);

        ui.widgets().add_child(root, Box::new(blink));

        let mut status = Text::new("Nothing copied yet.").at(100, 291).size(411, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));
        ui.widgets().add_child(root, Box::new(Feeder::new()));

        root
    }

    /// Follows the page's controls and its feed: the buttons write to the terminal or choose
    /// its cursor, "Blink" makes the cursor blink, the feed's lines are written as they are
    /// released, and copied text is shown on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let view = children
            .iter()
            .copied()
            .find(|&id| ui.get::<TerminalView>(id).is_some());
        let feeder = children
            .iter()
            .copied()
            .find(|&id| ui.get::<Feeder>(id).is_some());
        let (Some(view), Some(feeder)) = (view, feeder) else {
            return;
        };

        match event {
            Event::Clicked { id, .. } if children.contains(id) => {
                let Some(name) = ui.get::<Button>(*id).map(Button::get_text) else {
                    return;
                };

                press(ui, &name, view, feeder);
            }
            Event::Toggled { id, checked } if children.contains(id) => {
                if let Some(terminal) = ui.get_mut::<TerminalView>(view) {
                    terminal.set_cursor_blinking(*checked);
                }
            }
            Event::ValueChanged { id } if *id == feeder => write_released(ui, view, feeder),
            Event::Custom(custom) => {
                let Some(copied) = custom.payload::<TextCopied>() else {
                    return;
                };
                let status = children
                    .into_iter()
                    .rev()
                    .find(|&id| ui.get::<Text>(id).is_some());

                if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
                    status.set_text(format!("Copied: {}", copied.text.replace('\n', " / ")));
                }
            }
            _ => {}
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

/// Does what a button of the page does.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `name` - The button's label.
/// * `view` - The page's terminal.
/// * `feeder` - The page's feed.
fn press(ui: &mut ShowcaseUi<'_>, name: &str, view: WidgetId, feeder: WidgetId) {
    if name == "Run Build" {
        let started = ui.get_mut::<Feeder>(feeder).is_some_and(|feed| {
            let start = !feed.running;

            if start {
                feed.running = true;
                feed.waited = Duration::ZERO;
                feed.sent = 0;
                feed.written = 0;
            }

            start
        });

        if started {
            ui.widgets().request_animation(feeder);
        }

        return;
    }

    let Some(terminal) = ui.get_mut::<TerminalView>(view) else {
        return;
    };

    match name {
        "Heavy Output" => {
            write_line(terminal, &[("$ seq 1 2000", Tone::Plain)]);

            for n in 1..=HEAVY_LINES {
                let text = format!("{n:>5}  the quick brown fox jumps over the lazy dog");

                write_line(terminal, &[(&text, Tone::Plain)]);
            }

            write_prompt(terminal);
        }
        "Clear" => {
            terminal.clear();
            terminal.clear_scrollback();
            terminal.set_cursor(0, 0);
            write_prompt(terminal);
        }
        "Block" => terminal.set_cursor_style(CursorStyle::Block),
        "Bar" => terminal.set_cursor_style(CursorStyle::Bar),
        "Underline" => terminal.set_cursor_style(CursorStyle::Underline),
        _ => {}
    }
}

/// Writes the lines the feed has released since the page last wrote, and the prompt after the
/// feed's last line.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `view` - The page's terminal.
/// * `feeder` - The page's feed.
fn write_released(ui: &mut ShowcaseUi<'_>, view: WidgetId, feeder: WidgetId) {
    let Some((from, to)) = ui.get_mut::<Feeder>(feeder).map(|feed| {
        let range = (feed.written, feed.sent);

        feed.written = feed.sent;
        range
    }) else {
        return;
    };
    let Some(terminal) = ui.get_mut::<TerminalView>(view) else {
        return;
    };

    for index in from..to {
        if let Some(line) = feed_line(index) {
            write_line(terminal, line);
        }
    }

    if feed_line(to).is_none() {
        write_prompt(terminal);
    }
}
