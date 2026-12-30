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

//! How egui looks until the application changes it: Pushrod's font, and flat, square shapes in
//! black, white, and gray.

use egui::style::{HandleShape, WidgetVisuals};
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke, Style,
    TextStyle, Theme,
};
use pushrod::font::{BUILT_IN_FAMILY, Font, FontRegistry, FontSource};
use std::sync::Arc;

/// The gray behind a pressed or selected control.
const PRESSED: Color32 = Color32::from_gray(180);

/// The gray of a slider's rail, and inside a check box or a radio button; egui has one color for
/// all three.
const RAIL: Color32 = Color32::from_gray(224);

/// The gray behind a control the pointer is over.
const HOVERED: Color32 = Color32::from_gray(232);

/// Gives a context Pushrod's font and flat look.
///
/// # Arguments
///
/// * `context` - The context, before its first pass.
pub(crate) fn apply(context: &egui::Context) {
    context.set_fonts(fonts());
    context.set_theme(Theme::Light);
    context.style_mut_of(Theme::Light, flatten);
    context.options_mut(|options| {
        // Ctrl and + belong to the application, not to one of its widgets.
        options.zoom_with_keyboard = false;
        // One-pixel lines stay one black pixel: a smoothed edge smears them over two gray ones
        // where the renderer moves corners to whole pixels.
        options.tessellation_options.feathering = false;
        // Circles are drawn as triangles, because mesh textures are not smoothed.
        options.tessellation_options.prerasterized_discs = false;
    });
}

/// Returns the font the core embeds, for both of egui's families.
///
/// # Returns
///
/// The font definitions.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();

    if let Some(FontSource::Bytes(bytes)) = FontRegistry::new().source(&Font::default()) {
        fonts.font_data.insert(
            BUILT_IN_FAMILY.to_string(),
            Arc::new(FontData::from_static(bytes)),
        );

        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .insert(family, vec![BUILT_IN_FAMILY.to_string()]);
        }
    }

    fonts
}

/// Makes a style flat: square corners, one-pixel black borders, no shadows, and no fades.
///
/// # Arguments
///
/// * `style` - The style to change.
fn flatten(style: &mut Style) {
    let black = Stroke::new(1.0, Color32::BLACK);
    let control = |fill| WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: black,
        corner_radius: CornerRadius::ZERO,
        fg_stroke: black,
        expansion: 0.0,
    };
    let visuals = &mut style.visuals;

    visuals.widgets.noninteractive = control(Color32::WHITE);
    visuals.widgets.inactive = WidgetVisuals {
        bg_fill: RAIL,
        ..control(Color32::WHITE)
    };
    visuals.widgets.hovered = control(HOVERED);
    visuals.widgets.active = control(PRESSED);
    visuals.widgets.open = control(HOVERED);
    visuals.selection.bg_fill = PRESSED;
    visuals.selection.stroke = black;
    visuals.hyperlink_color = Color32::BLACK;
    visuals.faint_bg_color = Color32::from_gray(244);
    visuals.extreme_bg_color = Color32::WHITE;
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.window_shadow = Shadow::NONE;
    visuals.window_fill = Color32::WHITE;
    visuals.window_stroke = black;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.popup_shadow = Shadow::NONE;
    visuals.panel_fill = Color32::WHITE;
    visuals.text_cursor.stroke = black;
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = HandleShape::Rect { aspect_ratio: 0.5 };

    style.animation_time = 0.0;
    style.text_styles = [
        (TextStyle::Small, 11.0),
        (TextStyle::Body, 14.0),
        (TextStyle::Monospace, 14.0),
        (TextStyle::Button, 14.0),
        (TextStyle::Heading, 18.0),
    ]
    .into_iter()
    .map(|(name, size)| (name, FontId::proportional(size)))
    .collect();
}
