//! The application's settings, and how they move between the application state and the dialog's
//! widgets.

use crate::app::{AppState, DialogWidgets};
use pushrod::cache::WidgetCache;
use pushrod::engine::Ui;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text::Text;

/// The state of a check box that can also be mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CheckState {
    /// The box is empty.
    Unchecked,
    /// The box has a check mark.
    Checked,
    /// The box shows the mixed dash: the person has not decided.
    #[default]
    Mixed,
}

/// The text size, chosen with the radio group in the Appearance group box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextSize {
    /// The Small radio button.
    Small,
    /// The Medium radio button.
    #[default]
    Medium,
    /// The Large radio button.
    Large,
}

impl TextSize {
    /// Returns the size's name, as the summary shows it.
    ///
    /// # Returns
    ///
    /// `Small`, `Medium`, or `Large`.
    pub fn name(self) -> &'static str {
        match self {
            TextSize::Small => "Small",
            TextSize::Medium => "Medium",
            TextSize::Large => "Large",
        }
    }
}

/// The values the dialog edits.  `Default` is what the mockup shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Whether to open the last file at startup.
    pub open_last_file: bool,
    /// Whether to check for sample updates; mixed until decided.
    pub check_updates: CheckState,
    /// The text size.
    pub text_size: TextSize,
    /// The line spacing, 0 to 10.
    pub line_spacing: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            open_last_file: true,
            check_updates: CheckState::Mixed,
            text_size: TextSize::Medium,
            line_spacing: 4,
        }
    }
}

impl Settings {
    /// Describes each value on its own line, as the main window shows them.
    ///
    /// # Returns
    ///
    /// Four lines: startup, updates, text size, and line spacing.
    pub fn summary(&self) -> [String; 4] {
        let yes_no = |on: bool| if on { "yes" } else { "no" };
        let updates = match self.check_updates {
            CheckState::Unchecked => "no",
            CheckState::Checked => "yes",
            CheckState::Mixed => "not decided",
        };

        [
            format!(
                "Open the last file at startup: {}",
                yes_no(self.open_last_file)
            ),
            format!("Check for sample updates: {updates}"),
            format!("Text size: {}", self.text_size.name()),
            format!("Line spacing: {}", self.line_spacing),
        ]
    }
}

/// Shows the application's settings in the main window's summary labels.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `widgets` - The window's widgets.
pub fn show_summary(state: &AppState, widgets: &mut WidgetCache) {
    for (label, line) in state.summary.iter().zip(state.settings.summary()) {
        if let Some(label) = widgets.get_as_mut::<Text>(*label) {
            label.set_text(line);
        }
    }
}

/// Copies the application's settings into the dialog's widgets, so a dialog that was cancelled
/// opens again showing what the application has.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle to the widgets.
pub fn load_dialog(state: &AppState, ui: &mut Ui<'_, AppState>) {
    let DialogWidgets {
        open_last_file,
        check_updates,
        small,
        medium,
        large,
        line_spacing,
        ..
    } = state.dialog;
    let settings = &state.settings;

    if let Some(check) = ui.widgets().get_as_mut::<CheckBox>(open_last_file) {
        check.set_checked(settings.open_last_file);
    }

    if let Some(check) = ui.widgets().get_as_mut::<CheckBox>(check_updates) {
        match settings.check_updates {
            CheckState::Unchecked => check.set_checked(false),
            CheckState::Checked => check.set_checked(true),
            CheckState::Mixed => check.set_indeterminate(true),
        }
    }

    for (id, size) in [
        (small, TextSize::Small),
        (medium, TextSize::Medium),
        (large, TextSize::Large),
    ] {
        if let Some(radio) = ui.widgets().get_as_mut::<RadioButton>(id) {
            radio.set_checked(settings.text_size == size);
        }
    }

    if let Some(slider) = ui.widgets().get_as_mut::<Slider>(line_spacing) {
        slider.set_value(f64::from(settings.line_spacing));
    }
}

/// Reads the dialog's widgets into a [`Settings`].
///
/// # Arguments
///
/// * `state` - The application state, whose widget IDs and current settings are used.
/// * `ui` - The handle to the widgets.
///
/// # Returns
///
/// The values the dialog shows now.  A widget that cannot be found leaves its value as it was.
pub fn read_dialog(state: &AppState, ui: &mut Ui<'_, AppState>) -> Settings {
    let mut settings = state.settings.clone();
    let dialog = &state.dialog;

    if let Some(check) = ui.widgets().get_as::<CheckBox>(dialog.open_last_file) {
        settings.open_last_file = check.is_checked();
    }

    if let Some(check) = ui.widgets().get_as::<CheckBox>(dialog.check_updates) {
        settings.check_updates = if check.is_indeterminate() {
            CheckState::Mixed
        } else if check.is_checked() {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        };
    }

    for (id, size) in [
        (dialog.small, TextSize::Small),
        (dialog.medium, TextSize::Medium),
        (dialog.large, TextSize::Large),
    ] {
        if ui
            .widgets()
            .get_as::<RadioButton>(id)
            .is_some_and(RadioButton::is_checked)
        {
            settings.text_size = size;
        }
    }

    if let Some(slider) = ui.widgets().get_as::<Slider>(dialog.line_spacing) {
        settings.line_spacing = slider.get_value().round().max(0.0) as u32;
    }

    settings
}
