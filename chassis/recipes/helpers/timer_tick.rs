// use: crate::AppState
// use: pushrod::engine::Ui
// use: std::sync::atomic::AtomicBool
// use: std::sync::atomic::Ordering
/// Whether the timer is running.  The recipe's button turns it on and off.
static TIMER_RUNNING: AtomicBool = AtomicBool::new(false);

/// Runs on each tick of the timer, and does its work only while the timer is running.  Chassis
/// added this function for a recipe.  Register it once, in `main.rs`, before the window runs:
///
/// ```text
/// engine.on_timer(std::time::Duration::from_secs(1), true, forms::{{form}}::timer_tick);
/// ```
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn timer_tick(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    if TIMER_RUNNING.load(Ordering::Relaxed) {
        // What the timer does on each tick goes here.
    }
}
