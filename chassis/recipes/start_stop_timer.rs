// title: Start and stop a timer
// summary: Turns a repeating timer on and off from a button, and names the button to match.
// use: pushrod_widgets::button::Button
// use: std::sync::atomic::Ordering
// widget: button pushrod.button StartButton
// helper: widget_named
// helper: timer_tick
// timer_tick, below, does the timer's work; register it once in main.rs, as its comment says.
let running = !TIMER_RUNNING.load(Ordering::Relaxed);

TIMER_RUNNING.store(running, Ordering::Relaxed);

if let Some(button) =
    widget_named(ui.widgets(), "{{button}}").and_then(|id| ui.get_mut::<Button>(id))
{
    button.set_text(if running { "Stop" } else { "Start" }.to_string());
}
