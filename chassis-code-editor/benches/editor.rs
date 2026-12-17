//! Code editor benchmarks (issue #150): opening and scrolling a 100,000-line file.
//!
//! Built-in timing, so no harness (the same approach as `pushrod-sdl2/benches/performance.rs`).
//! The window is headless, so the numbers are the editor's own work: building the document and
//! its widgets, laying out and drawing the visible lines, and scrolling.  The last line printed is
//! a JSON object, which `scripts/check_benchmarks.py` merges with the core benchmarks and compares
//! with `benches/baseline.json`.
//!
//! ```sh
//! cargo bench -p chassis-code-editor --bench editor
//! ```

use std::hint::black_box;
use std::time::Instant;

use chassis_code_editor::CodeEditor;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;

/// The number of lines in the benchmark file.
const LINES: usize = 100_000;

/// The number of one-line scrolls that are timed.
const SCROLLS: usize = 2_000;

/// Builds the benchmark file: Rust-like code with some multi-byte text.
///
/// # Returns
///
/// The text, `LINES` lines long.
fn large_file() -> String {
    (0..LINES)
        .map(|n| format!("    let value_{n} = \"größe {n}\"; // 日本\n"))
        .collect()
}

/// Draws a frame and delivers the events it queued.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `backend` - The headless backend.
fn frame(engine: &mut Engine, backend: &mut HeadlessBackend) {
    engine.widgets().draw_loop(backend);
    engine.run_idle(&mut ());
}

/// Opens the file in an editor and draws the first frame.
///
/// # Arguments
///
/// * `text` - The file.
///
/// # Returns
///
/// The engine, its backend, the editor's ID, and the microseconds it took.
fn open(text: &str) -> (Engine, HeadlessBackend, WidgetId, f64) {
    let started = Instant::now();
    let mut engine: Engine = Engine::new(size(640, 480), 60);
    let mut backend = HeadlessBackend::new(size(640, 480));
    let id = engine.add_widget(CodeEditor::from_text(text).at(10, 10).size(620, 460));

    engine.widgets().set_focus(id);
    frame(&mut engine, &mut backend);
    frame(&mut engine, &mut backend);

    let micros = started.elapsed().as_secs_f64() * 1e6;

    (engine, backend, id, micros)
}

/// Times opening the file: the average of a few opens.
///
/// # Arguments
///
/// * `text` - The file.
///
/// # Returns
///
/// Microseconds per open, building the editor through its first frames.
fn open_time(text: &str) -> f64 {
    let runs = 5;
    let total: f64 = (0..runs).map(|_| black_box(open(text)).3).sum();

    total / runs as f64
}

/// Times scrolling down the file one line at a time, drawing a frame after each.
///
/// # Arguments
///
/// * `text` - The file.
///
/// # Returns
///
/// Microseconds per one-line scroll and frame.
fn scroll_time(text: &str) -> f64 {
    let (mut engine, mut backend, id, _) = open(text);
    let started = Instant::now();

    for line in 1..=SCROLLS {
        engine
            .widgets()
            .get_as_mut::<CodeEditor>(id)
            .unwrap()
            .scroll_to_line(line);
        frame(&mut engine, &mut backend);
    }

    started.elapsed().as_secs_f64() * 1e6 / SCROLLS as f64
}

/// Times jumping to the end of the file and back, drawing a frame after each jump.
///
/// # Arguments
///
/// * `text` - The file.
///
/// # Returns
///
/// Microseconds per jump and frame.
fn jump_time(text: &str) -> f64 {
    let (mut engine, mut backend, id, _) = open(text);
    let jumps = 200;
    let started = Instant::now();

    for n in 0..jumps {
        let line = if n % 2 == 0 { LINES - 40 } else { 0 };

        engine
            .widgets()
            .get_as_mut::<CodeEditor>(id)
            .unwrap()
            .scroll_to_line(line);
        frame(&mut engine, &mut backend);
    }

    started.elapsed().as_secs_f64() * 1e6 / jumps as f64
}

fn main() {
    let text = large_file();
    let numbers = [
        ("editor_open_100k_us", open_time(&text)),
        ("editor_scroll_line_100k_us", scroll_time(&text)),
        ("editor_jump_100k_us", jump_time(&text)),
    ];

    for (name, value) in numbers {
        println!("{name:>26}  {value:>14.1}");
    }

    let fields: Vec<String> = numbers
        .iter()
        .map(|(name, value)| format!("\"{name}\": {value:.1}"))
        .collect();

    println!("{{{}}}", fields.join(", "));
}
