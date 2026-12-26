// Color Well and Color Picker Tests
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

//! Tests the color well and the color picker through the engine, as a user drives them: by
//! mouse, keyboard, and drag and drop.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::properties::Property;
use pushrod::registry::PropertyValue;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_extra_widgets::color_picker::{
    ColorModel, ColorPicker, ColorPickerCallbacks, ColorWell,
};
use pushrod_extra_widgets::tool_palette::ToolPalette;
use pushrod_widgets::slider::Slider;
use pushrod_widgets::text_field::TextField;

/// The mockup's green, in the well at first.
const GREEN: Color = Color::RGB(70, 120, 70);

/// The mockup's red, the first of its recent colors.
const RED: Color = Color::RGB(170, 40, 40);

/// The mockup's blue, chosen in it.
const BLUE: Color = Color::RGB(50, 80, 160);

/// The window's size.
const WINDOW: (u32, u32) = (700, 340);

/// Each color the callbacks got, with the widget it came from.
type Log = Vec<(WidgetId, Color)>;

/// An engine with wells and pickers whose changes are logged.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
}

impl Harness {
    fn new() -> Self {
        Self {
            engine: Engine::new(size(WINDOW.0, WINDOW.1), 30),
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Log::new(),
        }
    }

    /// Adds a well or a picker, and logs its changes.
    fn add(&mut self, widget: impl Widget) -> WidgetId {
        let id = self.engine.add_widget(widget);

        self.engine
            .on_color_change(id, |log: &mut Log, _ui, id, color| log.push((id, color)));
        self.frame();
        id
    }

    /// The mockup's well, and the picker inside it.
    fn with_well() -> (Self, WidgetId, WidgetId) {
        let mut h = Self::new();
        let well = h.add(ColorWell::new(GREEN).at(54, 12));
        let picker = h.picker_of(well);

        (h, well, picker)
    }

    /// A picker placed directly in the window.
    fn with_picker(picker: ColorPicker) -> (Self, WidgetId) {
        let mut h = Self::new();
        let picker = h.add(picker.at(20, 20));

        (h, picker)
    }

    fn picker_of(&mut self, well: WidgetId) -> WidgetId {
        self.engine
            .widgets()
            .get_as::<ColorWell>(well)
            .and_then(ColorWell::picker)
            .unwrap()
    }

    fn frame(&mut self) {
        for _ in 0..4 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    fn press(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn release(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn click(&mut self, position: Point) {
        self.press(position);
        self.release(position);
    }

    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Replaces a field's text by typing.
    fn retype(&mut self, field: WidgetId, text: &str) {
        assert!(self.engine.widgets().set_focus(field));
        self.engine
            .widgets()
            .get_as_mut::<TextField>(field)
            .unwrap()
            .select(0..99);

        for c in text.chars() {
            self.send(InputEvent::Text(c.to_string()));
        }
    }

    fn part(&mut self, of: WidgetId, name: &str) -> WidgetId {
        self.engine.widgets().part(of, name).unwrap()
    }

    fn center(&mut self, id: WidgetId) -> Point {
        let origin = self.engine.widgets().absolute_origin(id);
        let extent = self.engine.widgets().get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// The middle of a palette's swatch.
    fn swatch(&mut self, picker: WidgetId, palette: &str, index: usize) -> Point {
        let id = self.part(picker, palette);
        let origin = self.engine.widgets().absolute_origin(id);
        let cell = self
            .engine
            .widgets()
            .get_as::<ToolPalette>(id)
            .unwrap()
            .item_rect(index)
            .unwrap();

        point(
            origin.x + cell.x + cell.w as i32 / 2,
            origin.y + cell.y + cell.h as i32 / 2,
        )
    }

    /// Where a slider's knob is for a value.
    fn knob(&mut self, slider: WidgetId, value: f64) -> Point {
        let origin = self.engine.widgets().absolute_origin(slider);
        let widget = self.engine.widgets().get_as::<Slider>(slider).unwrap();

        point(origin.x + widget.position_of(value), origin.y + 14)
    }

    fn text(&mut self, picker: WidgetId, name: &str) -> String {
        let field = self.part(picker, name);

        self.engine
            .widgets()
            .get_as::<TextField>(field)
            .unwrap()
            .text()
    }

    /// The three fields' and the hex field's texts, after checking the sliders agree.
    fn shown(&mut self, picker: WidgetId) -> [String; 4] {
        let fields = [0, 1, 2].map(|n| {
            let text = self.text(picker, &format!("field:{n}"));
            let slider = self.part(picker, &format!("slider:{n}"));
            let value = self
                .engine
                .widgets()
                .get_as::<Slider>(slider)
                .unwrap()
                .get_value();

            assert_eq!(value.to_string(), text, "slider {n}");
            text
        });
        let [a, b, c] = fields;

        [a, b, c, self.text(picker, "hex")]
    }

    fn selected(&mut self, picker: WidgetId) -> Option<usize> {
        let swatches = self.part(picker, "swatches");

        self.engine
            .widgets()
            .get_as::<ToolPalette>(swatches)
            .unwrap()
            .selected()
    }

    fn picker(&mut self, id: WidgetId) -> &mut ColorPicker {
        self.engine.widgets().get_as_mut::<ColorPicker>(id).unwrap()
    }

    fn well(&mut self, id: WidgetId) -> &mut ColorWell {
        self.engine.widgets().get_as_mut::<ColorWell>(id).unwrap()
    }

    fn is_open(&mut self, well: WidgetId) -> bool {
        let popover = self.part(well, "popover");

        self.engine.widgets().is_popup_open(popover)
    }

    fn colors(&mut self) -> Vec<Color> {
        std::mem::take(&mut self.log)
            .into_iter()
            .map(|(_, color)| color)
            .collect()
    }

    /// The pixel drawn at a window position, without the open popover.
    fn pixel(&mut self, x: u32, y: u32) -> Color {
        self.pixel_of(ROOT_WIDGET_ID, x, y)
    }

    /// The pixel drawn at a position inside a widget.
    fn pixel_of(&mut self, id: WidgetId, x: u32, y: u32) -> Color {
        let image = self
            .engine
            .render_to_image(&mut self.backend, id, 1.0)
            .unwrap();
        let [r, g, b, a] = image.pixel(x, y).unwrap();

        Color::RGBA(r, g, b, a)
    }
}

#[test]
fn choosing_a_swatch_in_the_popover_changes_the_well_as_in_the_mockup() {
    let (mut h, well, picker) = Harness::with_well();
    let at = h.center(well);

    assert_eq!(h.pixel(77, 26), GREEN);
    assert_eq!(h.pixel(56, 14), Color::WHITE);

    h.click(at);
    assert!(h.is_open(well));
    // The button turns black around its color.
    assert_eq!(h.pixel(56, 14), Color::BLACK);

    let popover = h.part(well, "popover");

    // 34 pixels left of the well, under it, as drawn.
    assert_eq!(h.engine.widgets().absolute_origin(popover), point(20, 40));

    let blue = h.swatch(picker, "swatches", 9);

    h.click(blue);
    assert_eq!(h.log, [(well, BLUE)]);
    assert_eq!(h.well(well).get_value(), BLUE);
    assert_eq!(h.shown(picker), ["50", "80", "160", "#3250A0"]);
    assert_eq!(h.selected(picker), Some(9));
    // Live: the picker stays open, showing the color before and after; the well shows the one
    // before until it closes.
    assert!(h.is_open(well));
    assert_eq!(h.pixel(77, 26), GREEN);

    assert_eq!(h.pixel_of(picker, 180, 180), GREEN);
    assert_eq!(h.pixel_of(picker, 230, 180), BLUE);

    h.key(Key::Escape);
    assert!(!h.is_open(well));
    assert_eq!(h.pixel(77, 26), BLUE);
    assert_eq!(h.pixel(56, 14), Color::WHITE);
    assert_eq!(h.log, [(well, BLUE)]);
}

#[test]
fn a_well_closes_on_a_second_click_and_opens_with_the_keyboard() {
    let (mut h, well, _) = Harness::with_well();
    let at = h.center(well);

    h.click(at);
    h.click(at);
    assert!(!h.is_open(well));

    let button = h.part(well, "button");

    for key in [Key::Char(' '), Key::Return] {
        assert!(h.engine.widgets().set_focus(button));
        h.key(key);
        assert!(h.is_open(well));
        h.key(Key::Escape);
        assert!(!h.is_open(well));
        assert_eq!(h.engine.widgets().focused(), Some(button));
    }

    h.click(at);
    h.click(point(690, 330));
    assert!(!h.is_open(well));
    assert!(h.colors().is_empty());
}

#[test]
fn a_slider_changes_the_color_live_and_is_remembered_once() {
    let (mut h, picker) = Harness::with_picker(ColorPicker::new(Color::BLACK));
    let slider = h.part(picker, "slider:0");
    let (from, middle, to) = (
        h.knob(slider, 0.0),
        h.knob(slider, 100.0),
        h.knob(slider, 200.0),
    );

    h.press(from);
    h.send(InputEvent::MouseMove { position: middle });
    h.send(InputEvent::MouseMove { position: to });

    let colors = h.colors();

    assert_eq!(colors.len(), 2);
    assert!(colors[0].r < colors[1].r && colors[1].g == 0);
    assert!(h.picker(picker).get_recent().is_empty());

    h.release(to);
    assert_eq!(h.picker(picker).get_recent(), [colors[1]]);

    // With the keys, the color is remembered when the focus leaves.
    h.key(Key::End);
    assert_eq!(h.colors(), [Color::RGB(255, 0, 0)]);
    assert_eq!(h.picker(picker).get_recent().len(), 1);
    h.key(Key::Tab);
    assert_eq!(h.picker(picker).get_recent().len(), 2);
}

#[test]
fn typing_in_the_fields_changes_every_other_part() {
    let (mut h, picker) = Harness::with_picker(ColorPicker::new(BLUE));
    let green = h.part(picker, "field:1");

    h.retype(green, "120");
    assert_eq!(
        h.colors(),
        [1, 12, 120].map(|g| Color::RGB(50, g, 160)).to_vec()
    );
    assert_eq!(h.shown(picker), ["50", "120", "160", "#3278A0"]);

    let hex = h.part(picker, "hex");

    h.retype(hex, "#aa28");
    assert!(h.colors().is_empty());
    h.send(InputEvent::Text("28".into()));
    assert_eq!(h.colors(), [RED]);
    // Left as typed until the user is done.
    assert_eq!(h.text(picker, "hex"), "#aa2828");
    h.key(Key::Return);
    assert_eq!(h.shown(picker), ["170", "40", "40", "#AA2828"]);
    assert_eq!(h.selected(picker), Some(4));
    assert_eq!(
        h.picker(picker).get_recent(),
        [Color::RGB(50, 120, 160), RED]
    );
}

#[test]
fn an_unfinished_field_is_put_back() {
    let (mut h, picker) = Harness::with_picker(ColorPicker::new(BLUE));

    for (name, typed, text) in [("field:0", "", "50"), ("hex", "#12", "#3250A0")] {
        let field = h.part(picker, name);

        h.retype(field, typed);
        h.key(Key::Backspace);
        assert_ne!(h.text(picker, name), text);
        h.key(Key::Tab);
        assert_eq!(h.text(picker, name), text);
    }

    assert_eq!(h.picker(picker).get_value(), BLUE);
    assert!(h.colors().is_empty());
    assert!(h.picker(picker).get_recent().is_empty());
}

#[test]
fn hsv_sliders_set_hue_saturation_and_value() {
    let (mut h, picker) =
        Harness::with_picker(ColorPicker::new(Color::RGB(255, 0, 0)).model(ColorModel::Hsv));

    assert_eq!(h.shown(picker), ["0", "100", "100", "#FF0000"]);

    let [hue, saturation] = ["field:0", "field:1"].map(|name| h.part(picker, name));

    h.retype(hue, "240");
    assert_eq!(h.picker(picker).get_value(), Color::RGB(0, 0, 255));

    // Hue has no upper limit of 255, and nothing over 359 can be typed.
    h.retype(hue, "360");
    assert_eq!(h.text(picker, "field:0"), "36");
    h.retype(hue, "240");

    // White keeps the hue for the way back.
    h.retype(saturation, "0");
    assert_eq!(h.shown(picker), ["240", "0", "100", "#FFFFFF"]);
    h.retype(saturation, "100");
    assert_eq!(h.shown(picker), ["240", "100", "100", "#0000FF"]);

    h.picker(picker).set_model(ColorModel::Rgb);
    h.frame();
    assert_eq!(h.shown(picker), ["0", "0", "255", "#0000FF"]);
}

#[test]
fn leaving_an_hsv_field_untouched_keeps_the_exact_color() {
    let (mut h, picker) = Harness::with_picker(ColorPicker::new(BLUE).model(ColorModel::Hsv));

    for name in ["slider:0", "field:0", "slider:1", "field:1"] {
        let part = h.part(picker, name);

        assert!(h.engine.widgets().set_focus(part));
        h.key(Key::Return);
        h.key(Key::Tab);
    }

    assert_eq!(h.picker(picker).get_value(), BLUE);
    assert!(h.colors().is_empty());
}

#[test]
fn a_recent_color_can_be_chosen_again_and_keeps_its_place() {
    let (mut h, picker) = Harness::with_picker(ColorPicker::new(GREEN).recent([RED, BLUE]));
    let red = h.swatch(picker, "recent", 0);

    h.click(red);
    assert_eq!(h.colors(), [RED]);
    assert_eq!(h.picker(picker).get_recent(), [RED, BLUE]);
    assert_eq!(h.selected(picker), Some(4));

    let orange = h.swatch(picker, "swatches", 5);

    h.click(orange);
    assert_eq!(
        h.picker(picker).get_recent(),
        [RED, BLUE, Color::RGB(200, 120, 40)]
    );
}

#[test]
fn one_click_chooses_a_recent_color_while_an_edit_is_not_yet_remembered() {
    let typed = Color::RGB(18, 52, 86);
    let (mut h, picker) = Harness::with_picker(ColorPicker::new(GREEN).recent([RED, BLUE]));
    let hex = h.part(picker, "hex");
    let red = h.swatch(picker, "recent", 0);

    h.retype(hex, "#123456");
    assert_eq!(h.colors(), [typed]);
    h.press(red);
    // The recent colors stay as they are under the press.
    assert_eq!(h.picker(picker).get_recent(), [RED, BLUE]);
    h.release(red);
    assert_eq!(h.colors(), [RED]);
    assert_eq!(h.picker(picker).get_recent(), [RED, BLUE, typed]);

    // A press let go elsewhere chooses nothing; the edit is remembered once the focus moves on.
    let slider = h.part(picker, "slider:0");

    assert!(h.engine.widgets().set_focus(slider));
    h.frame();
    h.key(Key::End);

    let slid = Color::RGB(255, 40, 40);

    assert_eq!(h.colors(), [slid]);
    h.press(red);
    h.release(point(690, 330));
    assert!(h.colors().is_empty());
    assert_eq!(h.picker(picker).get_recent(), [RED, BLUE, typed]);
    assert!(h.engine.widgets().set_focus(slider));
    h.frame();
    assert_eq!(h.picker(picker).get_recent(), [RED, BLUE, typed, slid]);
}

#[test]
fn a_color_dragged_from_one_well_lands_in_another() {
    let (mut h, from, _) = Harness::with_well();
    let to = h.add(ColorWell::new(RED).at(500, 12));
    let (start, end) = (h.center(from), h.center(to));

    h.press(start);
    h.send(InputEvent::MouseMove {
        position: point(300, 200),
    });
    h.send(InputEvent::MouseMove { position: end });
    // The target shows it would take the color.
    assert_eq!(h.pixel(502, 14), Color::BLACK);
    h.release(end);

    assert_eq!(h.log, [(to, GREEN)]);
    assert_eq!(h.well(to).get_value(), GREEN);
    assert_eq!(h.well(from).get_value(), GREEN);
    assert_eq!(h.pixel(523, 26), GREEN);
    assert_eq!(h.pixel(502, 14), Color::WHITE);
    // A drag is not a click.
    assert!(!h.is_open(from) && !h.is_open(to));

    // The next drag carries the color the well has by then.
    h.well(from).set_value(BLUE);
    h.frame();
    h.press(start);
    h.release(end);
    assert_eq!(h.well(to).get_value(), BLUE);
}

#[test]
fn a_color_dropped_on_a_well_reaches_its_picker() {
    let (mut h, well, picker) = Harness::with_well();
    let other = h.add(ColorWell::new(RED).at(500, 12));
    let at = h.center(well);
    let from = h.center(other);

    // The press on the other well closes the first one's popover; its picker still follows.
    h.click(at);
    h.press(from);
    h.release(at);
    assert_eq!(h.colors(), [RED]);
    assert_eq!(h.picker(picker).get_value(), RED);
}

#[test]
fn setting_the_color_from_code_updates_the_parts_and_reports_nothing() {
    let (mut h, well, picker) = Harness::with_well();
    let at = h.center(well);

    h.click(at);
    h.well(well).set_value(BLUE);
    h.frame();
    assert_eq!(h.shown(picker), ["50", "80", "160", "#3250A0"]);
    assert_eq!(h.pixel(77, 26), BLUE);

    h.well(well).set_model(ColorModel::Hsv);
    h.frame();
    assert_eq!(h.shown(picker), ["224", "69", "63", "#3250A0"]);
    assert!(h.colors().is_empty());
}

#[test]
fn both_events_are_emitted_under_the_wells_id() {
    let (mut h, well, picker) = Harness::with_well();
    let at = h.center(well);

    h.engine
        .on_value_change(well, |log: &mut Log, _ui| log.push((0, Color::BLACK)));
    h.click(at);

    let blue = h.swatch(picker, "swatches", 9);

    h.click(blue);
    assert_eq!(h.log.len(), 2);
    assert!(h.log.contains(&(well, BLUE)) && h.log.contains(&(0, Color::BLACK)));
}

#[test]
fn a_disabled_well_neither_opens_nor_drags_nor_takes_a_color() {
    let (mut h, well, _) = Harness::with_well();
    let other = h.add(ColorWell::new(RED).at(500, 12));
    let (at, there) = (h.center(well), h.center(other));

    h.click(at);
    h.well(well).set_enabled(false);
    h.frame();
    assert!(!h.is_open(well));

    h.click(at);
    assert!(!h.is_open(well));
    h.press(at);
    h.release(there);
    h.press(there);
    h.release(at);
    assert_eq!(h.well(well).get_value(), GREEN);
    assert_eq!(h.well(other).get_value(), RED);
    assert!(h.colors().is_empty());

    h.well(well).set_enabled(true);
    h.frame();
    h.click(at);
    assert!(h.is_open(well));
}

#[test]
fn a_disabled_picker_does_nothing() {
    let (mut h, picker) = Harness::with_picker(ColorPicker::new(GREEN));

    h.picker(picker).set_enabled(false);
    h.frame();

    let blue = h.swatch(picker, "swatches", 9);

    h.click(blue);
    assert_eq!(h.picker(picker).get_value(), GREEN);
    assert!(h.colors().is_empty());
}

#[test]
fn right_to_left_the_picker_is_mirrored() {
    let (mut h, picker) = Harness::with_picker(ColorPicker::new(GREEN));
    let hex = h.part(picker, "hex");
    let x = h.engine.widgets().get(hex).unwrap().get_origin().x;

    h.engine
        .set_layout_direction(pushrod::layout::LayoutDirection::Rtl);
    h.frame();
    assert_eq!(
        h.engine.widgets().get(hex).unwrap().get_origin().x,
        294 - x - 94
    );

    // The color after is left of the one before.
    let red = h.swatch(picker, "swatches", 4);

    h.click(red);
    assert_eq!(h.pixel(20 + 294 - 230, 20 + 180), RED);
    assert_eq!(h.pixel(20 + 294 - 180, 20 + 180), GREEN);
}

#[test]
fn properties_read_and_write_both_widgets() {
    let mut h = Harness::new();
    let ids = [
        h.add(ColorWell::new(GREEN)),
        h.add(ColorPicker::new(GREEN).at(100, 0)),
    ];

    for id in ids {
        let widget = h.engine.widgets().get_mut(id).unwrap();

        assert_eq!(
            widget.set_property("value", &PropertyValue::Color(BLUE)),
            Ok(true)
        );
        assert_eq!(
            widget.set_property("model", &PropertyValue::Text("HSV".into())),
            Ok(true)
        );
        assert!(
            widget
                .set_property("model", &PropertyValue::Text("cmyk".into()))
                .is_err()
        );
        assert!(
            widget
                .set_property("value", &PropertyValue::Text("blue".into()))
                .is_err()
        );

        let properties = widget.properties();

        assert!(properties.contains(&Property::color("value", BLUE)));
        assert!(properties.contains(&Property::text("model", "hsv")));
    }

    h.frame();
    assert!(h.colors().is_empty());
}

#[test]
fn any_drop_target_can_take_a_wells_color() {
    let (mut h, well, _) = Harness::with_well();
    let canvas = h.engine.add_widget(
        pushrod_widgets::panel::Panel::new()
            .at(400, 100)
            .size(80, 80),
    );

    h.engine
        .set_drop_target(canvas, pushrod::dnd::DropTarget::new().accepts::<Color>());
    h.engine
        .on_drop(canvas, move |log: &mut Log, _ui, payload| {
            if let Some(&color) = payload.get::<Color>() {
                log.push((canvas, color));
            }
        });

    let (from, to) = (h.center(well), h.center(canvas));

    h.press(from);
    h.release(to);
    assert_eq!(h.log, [(canvas, GREEN)]);
}
