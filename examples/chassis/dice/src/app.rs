//! Loads the `Main` form and its resources, and holds the application's state.

use crate::dice::{Dice, MAX_DICE};
use crate::generated::{self, ids};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::form::FormFile;
use pushrod::geometry::size;
use pushrod::resource::{IconId, Resources};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::icon_widget::IconWidget;
use pushrod_widgets::text::Text;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../dice.prsc");

/// The window's width, the form's width.
pub const WINDOW_W: u32 = 400;
/// The window's height, the form's height.
pub const WINDOW_H: u32 = 230;

/// The icons of the six faces, in order.
const FACES: [IconId; 6] = [
    ids::icons::DIE_1,
    ids::icons::DIE_2,
    ids::icons::DIE_3,
    ids::icons::DIE_4,
    ids::icons::DIE_5,
    ids::icons::DIE_6,
];

/// The application's state, passed to every handler.
#[derive(Debug)]
pub struct AppState {
    /// The dice.
    pub dice: Dice,
    /// The label above the slider.
    pub dice_label: WidgetId,
    /// The slider for the number of dice.
    pub slider: WidgetId,
    /// The Roll button.
    pub roll: WidgetId,
    /// The die faces, left to right.
    pub faces: [WidgetId; MAX_DICE],
    /// The label that shows the total.
    pub total_label: WidgetId,
}

impl AppState {
    /// Shows the dice on the form: the labels, which faces are visible, and the picture on each.
    ///
    /// # Arguments
    ///
    /// * `ui` - The handle a handler gets.
    pub fn show(&self, ui: &mut Ui<'_, AppState>) {
        let faces: Vec<_> = (0..MAX_DICE)
            .map(|die| {
                let icon = FACES[usize::from(self.dice.shown(die)) - 1];

                ui.resources()
                    .icon(icon)
                    .map(|icon| icon.image.key().to_string())
            })
            .collect();

        for (die, (id, key)) in self.faces.iter().zip(faces).enumerate() {
            if let Some(face) = ui.widgets().get_as_mut::<IconWidget>(*id) {
                if let Some(key) = key {
                    face.set_path(key);
                }
                face.set_hidden(die >= self.dice.count());
            }
        }

        if let Some(label) = ui.widgets().get_as_mut::<Text>(self.dice_label) {
            label.set_text(self.dice.count_text());
        }

        if let Some(label) = ui.widgets().get_as_mut::<Text>(self.total_label) {
            label.set_text(self.dice.total_text());
        }
    }
}

/// Creates the engine, loads the resources and the `Main` form, and wires its handlers.
///
/// # Arguments
///
/// * `seed` - Seeds the dice; the same seed rolls the same faces.
///
/// # Returns
///
/// The engine and the state, ready to run or to drive with `Engine::dispatch`.
///
/// # Errors
///
/// Returns the error of loading the resource file or the form.
pub fn build(seed: u64) -> Result<(Engine<AppState>, AppState)> {
    let file = FormFile::from_bytes(RESOURCES)
        .map_err(|e| Error::form_file("dice.prsc", e.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    pushrod_widgets::register(engine.widget_registry());
    engine.set_resources(Resources::from_bytes(RESOURCES)?);

    let form = engine.load_form(&file, "Main")?;
    let get = |index| form.widget(index).unwrap_or_default();
    let state = AppState {
        dice: Dice::new(seed),
        dice_label: get(ids::main::DICE_LABEL),
        slider: get(ids::main::DICE),
        roll: get(ids::main::ROLL),
        faces: [
            get(ids::main::FACE_1),
            get(ids::main::FACE_2),
            get(ids::main::FACE_3),
            get(ids::main::FACE_4),
        ],
        total_label: get(ids::main::TOTAL),
    };

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(form.root())
        && root.get_color().a == 0
    {
        root.set_color(pushrod::color::Color::RGB(235, 235, 235));
    }

    generated::main_wiring::wire(&mut engine, &form);
    Ok((engine, state))
}
