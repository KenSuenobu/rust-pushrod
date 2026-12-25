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

//! # The controls of a Delphi or Lazarus form
//!
//! Turns each control into the widgets that stand for it: most into one, a labeled field into
//! two, and a page control or radio group into one with others in it.

use image::RgbaImage;
use image::imageops::crop_imm;
use pushrod::layout::Anchors;

use super::super::ImportError;
use super::super::model::{ImportedEvent, ImportedProperty};
use super::{
    Align, Arc, Component, Converter, FARTHEST, ImportedValue, ImportedWidget, Item, LINE, LINES,
    PAGE_BORDER, Picture, TABS, Value, access_key, find, fit_height, lines, type_of,
};

/// The containers whose positions in Lazarus start inside their border and title.
const TITLED: [&str; 3] = ["TGroupBox", "TRadioGroup", "TCheckGroup"];

/// The fields that hold more than one line.
const LONG_FIELDS: [&str; 3] = ["TMemo", "TRichEdit", "TDBMemo"];

/// The height of a group box's title in Pushrod, in pixels: larger than the original's.
const TITLE: i64 = 20;

/// The most pixels a label is moved up, off the control below it.
const LIFTED: i64 = 8;

/// The days from Delphi's first, 30 December 1899, back to 1 March of the year 0.
const FIRST_DAY: i64 = 693_899;

/// The most columns made for a grid that names none.
const MAX_COLUMNS: i64 = 100;

/// Returns whether any two widgets are over each other.
///
/// # Arguments
///
/// * `widgets` - The widgets.
///
/// # Returns
///
/// `true` if two are.
pub(super) fn overlap<'a>(widgets: impl Iterator<Item = &'a ImportedWidget>) -> bool {
    let widgets: Vec<&ImportedWidget> = widgets.collect();

    widgets.iter().enumerate().any(|(at, a)| {
        widgets[..at].iter().any(|b| {
            a.x < b.x + b.width
                && b.x < a.x + a.width
                && a.y < b.y + b.height
                && b.y < a.y + a.height
        })
    })
}

/// Moves each label up off the control below it, which it reaches now that it is higher.
///
/// # Arguments
///
/// * `widgets` - The widgets of one container.
pub(super) fn lift_labels(widgets: &mut [ImportedWidget]) {
    for at in 0..widgets.len() {
        let label = &widgets[at];

        if type_of(&label.class) != Some("pushrod.text") {
            continue;
        }

        let bottom = label.y + label.height;
        let covered = widgets
            .iter()
            .filter(|w| w.y > label.y && w.x < label.x + label.width && label.x < w.x + w.width)
            .map(|w| bottom - w.y)
            .filter(|covered| (1..=LIFTED).contains(covered))
            .max();

        widgets[at].y -= covered.unwrap_or(0);
    }
}

/// Joins each field with the arrows beside it that change its number.
///
/// # Arguments
///
/// * `components` - The controls of one container.
pub(super) fn join_up_downs(components: &mut Vec<Component>) {
    let mut at = 0;

    while at < components.len() {
        let field = match components[at].get("Associate") {
            Some(Value::Name(name)) if components[at].is_a(&["TUpDown"]) => components
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(name) && c.is_a(&["TEdit"])),
            _ => None,
        };
        let Some(field) = field else {
            at += 1;
            continue;
        };
        let arrows = components.remove(at);
        let field = &mut components[if field > at { field - 1 } else { field }];
        let end = |c: &Component| c.number("Left").zip(c.number("Width")).map(|(x, w)| x + w);

        if let (Some(left), Some(a), Some(b)) = (field.number("Left"), end(&arrows), end(field)) {
            field.set("Width", Value::Int((a.max(b) - left) as i64));
        }

        field.class = "TEdit (up-down)".to_string();
        field.take("Text");

        for (from, to, usual) in [
            ("Min", "MinValue", 0),
            ("Max", "MaxValue", 100),
            ("Increment", "Increment", 1),
            ("Position", "Value", 0),
        ] {
            let value = arrows.get(from).cloned().unwrap_or(Value::Int(usual));

            field.set(to, value);
        }
    }
}

/// Writes a date, or the time of a day.
///
/// # Arguments
///
/// * `days` - The days since 30 December 1899; the part after the point is the time.
/// * `time` - Whether to write the time.
///
/// # Returns
///
/// The date, such as `2015-07-22`, or the time, such as `17:02:44`.
fn date(days: f64, time: bool) -> String {
    if time {
        let seconds = ((days - days.floor()) * 86_400.0).round() as i64 % 86_400;

        return format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        );
    }

    // Years that start in March have the day that is only in some of them at their end.
    let days = days.floor() as i64 + FIRST_DAY;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };

    format!("{:04}-{month:02}-{day:02}", era * 400 + year + next)
}

/// Takes the first picture of a button's glyph, which has one beside the other for each state, and
/// clears its background: the color of its lower left-hand corner.
///
/// # Arguments
///
/// * `picture` - The glyph.
/// * `count` - How many pictures it has.
/// * `keyed` - Whether its background has a color, since its format cannot leave it out.
///
/// # Returns
///
/// The picture; the glyph as it was when it cannot be cut.
fn first_glyph(picture: Picture, count: i64, keyed: bool) -> Picture {
    let count = u32::try_from(count).unwrap_or(1).clamp(1, 4);
    let cut = || {
        let glyph = image::load_from_memory(&picture.png).ok()?.into_rgba8();
        let width = glyph.width() / count;
        let mut first: RgbaImage = crop_imm(&glyph, 0, 0, width, glyph.height()).to_image();
        let corner = *first.get_pixel_checked(0, first.height().checked_sub(1)?)?;

        if keyed {
            for pixel in first.pixels_mut().filter(|p| **p == corner) {
                pixel.0 = [0; 4];
            }
        }

        let (width, height) = first.dimensions();
        let png = pushrod::image::Image::new(width, height, first.into_raw())?
            .encode_png()
            .ok()?;

        Some(Picture {
            png: Arc::from(png),
            width,
            height,
        })
    };

    if count == 1 && !keyed {
        return picture;
    }

    cut().unwrap_or(picture)
}

/// Makes a text property.
///
/// # Arguments
///
/// * `name` - Its name.
/// * `text` - Its value.
///
/// # Returns
///
/// The property.
fn text_property(name: &str, text: &str) -> ImportedProperty {
    ImportedProperty {
        name: name.to_string(),
        value: ImportedValue::Text(text.to_string()),
    }
}

/// Returns the titles of a grid's columns.
///
/// # Arguments
///
/// * `component` - The grid.
///
/// # Returns
///
/// The titles of the columns that can be seen, with commas between them.
fn columns(component: &mut Component) -> String {
    let count = match component.take("ColCount") {
        Some(Value::Int(n)) => n.clamp(1, MAX_COLUMNS),
        _ => 5,
    };
    let titles: Vec<String> = match component.take("Columns") {
        Some(Value::Items(items)) => items
            .iter()
            .filter(|item| find(item, "Visible") != Some(&Value::Bool(false)))
            .enumerate()
            .map(|(at, item)| {
                ["Title.Caption", "Caption", "FieldName"]
                    .iter()
                    .find_map(|name| match find(item, name) {
                        Some(Value::Text(text)) if !text.trim().is_empty() => {
                            // A comma would start another column.
                            Some(text.replace([',', '\r', '\n'], " "))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| format!("Column {}", at + 1))
            })
            .collect(),
        _ => Vec::new(),
    };

    if titles.is_empty() {
        (1..=count)
            .map(|n| format!("Column {n}"))
            .collect::<Vec<_>>()
            .join(",")
    } else {
        titles.join(",")
    }
}

/// Settles what a frame around nothing, or a line, becomes.
///
/// # Arguments
///
/// * `component` - The bevel.
/// * `bounds` - Its left and top edges, width, and height, in pixels.
fn bevel(component: &mut Component, bounds: &mut [f64; 4]) {
    let shape = match component.take("Shape") {
        Some(Value::Name(name)) => name.to_ascii_lowercase(),
        _ => return,
    };
    let (x, y) = match shape.as_str() {
        "bstopline" | "bsleftline" => (0.0, 0.0),
        "bsbottomline" => (0.0, (bounds[3] - 1.0).max(0.0)),
        "bsrightline" => ((bounds[2] - 1.0).max(0.0), 0.0),
        "bsspacer" => {
            component.class = "Space".to_string();
            return;
        }
        _ => return,
    };

    component.class = "TBevel (line)".to_string();
    bounds[0] += x;
    bounds[1] += y;

    if matches!(shape.as_str(), "bsleftline" | "bsrightline") {
        component.set("Vertical", Value::Bool(true));
        bounds[2] = 1.0;
    } else {
        bounds[3] = 1.0;
    }
}

impl Converter<'_> {
    /// Takes the edge a control fills.
    ///
    /// # Arguments
    ///
    /// * `component` - The control.
    ///
    /// # Returns
    ///
    /// The edge.
    fn take_align(&mut self, component: &mut Component) -> Align {
        let name = match component.take("Align") {
            Some(Value::Name(name)) => name.to_ascii_lowercase(),
            // What these fill when the file does not say.
            _ if component.is_a(&["TToolBar", "TCoolBar", "TControlBar"]) => "altop".to_string(),
            _ if component.is_a(&["TStatusBar"]) => "albottom".to_string(),
            _ if component.is_a(&["TSplitter"]) => "alleft".to_string(),
            _ => return Align::None,
        };

        match name.as_str() {
            "altop" => Align::Top,
            "albottom" => Align::Bottom,
            "alleft" => Align::Left,
            "alright" => Align::Right,
            "alclient" => Align::Client,
            "alcustom" => {
                self.note(
                    &component.name,
                    "Align = alCustom, which the program works out: it stays where it is",
                );
                Align::None
            }
            _ => Align::None,
        }
    }

    /// Converts a control, and what is in it.
    ///
    /// # Arguments
    ///
    /// * `component` - The control.
    /// * `anchors` - The edges it follows.
    ///
    /// # Returns
    ///
    /// The widgets that stand for it.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when what is in it handles too many events, or is too many widgets.
    pub(super) fn control(
        &mut self,
        mut component: Component,
        anchors: Anchors,
    ) -> Result<Vec<Item>, ImportError> {
        let name = component.name.clone();
        let mut events = self.take_events(&mut component)?;

        self.apply_action(&mut component);

        if component.inherited {
            self.note(
                &name,
                "the rest of it is in another form or frame, which is not read",
            );
        }

        let align = self.take_align(&mut component);
        let mut bounds = ["Left", "Top", "Width", "Height"].map(|n| {
            let number = component.number(n).unwrap_or(0.0);

            component.take(n);
            number.clamp(-FARTHEST, FARTHEST)
        });
        let [client_width, client_height] = ["ClientWidth", "ClientHeight"].map(|n| {
            let number = component.number(n);

            component.take(n);
            number.map(|n| n.clamp(0.0, FARTHEST))
        });

        component.properties.retain(|(n, _)| {
            let n = n.to_ascii_lowercase();

            n != "anchors" && !n.starts_with("anchorside") && !n.starts_with("borderspacing.")
        });

        let hidden = component.flag("Visible") == Some(false);
        let mut item = Item {
            align,
            anchors,
            hidden,
            ..Item::default()
        };

        if component.is_a(&["TPageControl", "TTabControl"]) {
            self.pages(&mut item, component, bounds, events)?;
            return Ok(vec![item]);
        }

        let mut out = Vec::new();

        let picture = self.fit(&mut component, &mut bounds);

        let to = type_of(&component.class);

        // One that is aligned would be over the next, which leaves its container without a layout.
        // A label never has one around it.
        if (align == Align::None || to == Some("pushrod.text"))
            && let Some((_, least)) = LINES.iter().find(|(name, _)| Some(*name) == to)
        {
            let [_, top, _, height] = &mut bounds;

            self.changes.extend(fit_height(&name, top, height, *least));
        }

        if component.is_a(&["TLabeledEdit"]) {
            out.extend(self.edit_label(&mut component, bounds, anchors, hidden));
        }

        let pixels = bounds.map(|n| n.round() as i64);
        let [x, y, width, height] = pixels;

        item.items = if component.is_a(&["TRadioGroup", "TDBRadioGroup", "TCheckGroup"]) {
            self.count_choices(&component, events.len())?;
            choices(&mut component, (width, height), std::mem::take(&mut events))
        } else {
            let children = std::mem::take(&mut component.children);

            self.items(children, &name, (width, height))?
        };

        // Lazarus counts from inside the border and the title.
        if let (Some(w), Some(h), true) = (client_width, client_height, component.is_a(&TITLED)) {
            let side = ((bounds[2] - w) / 2.0).max(0.0).round() as i64;
            let top = (height - h.round() as i64 - side).max(0);

            for child in &mut item.items {
                child.widget.x += side;
                child.widget.y += top;
            }
        }

        // What fills a group box starts below its title.
        if to == Some("pushrod.group_box") {
            for child in &mut item.items {
                let covered = TITLE - child.widget.y;

                if matches!(child.align, Align::Client | Align::Left | Align::Right)
                    && (1..child.widget.height).contains(&covered)
                {
                    child.widget.y += covered;
                    child.widget.height -= covered;
                }
            }
        }

        if component.is_a(&["TSplitter"]) {
            self.note(
                &name,
                "a splitter is a plain bar here, which cannot be dragged",
            );
        }

        item.measured = to == Some("pushrod.text");
        let mut properties = self.properties(&mut component, &name);

        properties.extend(picture);
        item.widget = ImportedWidget {
            properties,
            class: component.class,
            name,
            x,
            y,
            width,
            height,
            events,
            ..ImportedWidget::default()
        };
        out.push(item);
        Ok(out)
    }

    /// Changes a control's type and properties to what the table and Pushrod's widgets take.
    ///
    /// # Arguments
    ///
    /// * `component` - The control.
    /// * `bounds` - Its left and top edges, width, and height, in pixels.
    ///
    /// # Returns
    ///
    /// The picture it shows, as the property the table has.
    fn fit(
        &mut self,
        component: &mut Component,
        bounds: &mut [f64; 4],
    ) -> Option<ImportedProperty> {
        let shown = |name: &str, picture: Picture| ImportedProperty {
            name: name.to_string(),
            value: ImportedValue::Picture(picture.png),
        };
        let mut picture_shown = None;
        let class = component.class.to_ascii_lowercase();
        let name = component.name.clone();

        match class.as_str() {
            "tbitbtn" | "tspeedbutton" => {
                let count = component.number("NumGlyphs").unwrap_or(1.0) as i64;
                // A bitmap with fewer than 32 bits for each pixel has no clear ones.
                let keyed = matches!(component.get("Glyph.Data"), Some(Value::Binary(bytes))
                if super::picture_file(bytes).is_ok_and(|file| {
                    file.starts_with(b"BM") && file.get(28).is_some_and(|bits| *bits < 32)
                }));

                if let Some(picture) = self.take_picture(component, "Glyph.Data") {
                    let picture = first_glyph(picture, count, keyed);

                    component.class.push_str(" (picture)");
                    picture_shown = Some(shown("Glyph.Data", picture));
                }
            }
            "ttoolbutton" => {
                if component.is("Style", "tbsSeparator") || component.is("Style", "tbsDivider") {
                    component.class.push_str(" (separator)");
                    component.take("Style");
                    component.take("Caption");
                    component.set("Vertical", Value::Bool(true));
                }
            }
            "timage" => {
                if let Some(picture) = self.take_picture(component, "Picture.Data") {
                    if bounds[2] <= 0.0 || bounds[3] <= 0.0 {
                        bounds[2] = f64::from(picture.width);
                        bounds[3] = f64::from(picture.height);
                    }

                    picture_shown = Some(shown("Picture.Data", picture));
                }
            }
            "tlabel" | "tstatictext" => {
                if component.flag("Transparent") == Some(true) {
                    component.take("Transparent");
                    component.take("Color");
                }
            }
            "tcheckbox" | "tdbcheckbox" => {
                let state = component.is("State", "cbChecked");

                if state || component.is("State", "cbUnchecked") {
                    component.take("State");

                    if state {
                        component.set("Checked", Value::Bool(true));
                    }
                }
            }
            "tcombobox" | "tcomboboxex" => {
                let chosen = component.number("ItemIndex").filter(|n| *n >= 0.0);
                let item = match (component.get("Items.Strings"), chosen) {
                    (Some(Value::List(items)), Some(at)) => items.get(at as usize).cloned(),
                    _ => None,
                };

                match (item, component.get("Text")) {
                    (Some(item @ Value::Text(_)), None) => {
                        component.take("ItemIndex");
                        component.set("Text", item);
                    }
                    (Some(item), Some(text)) if item == *text => {
                        component.take("ItemIndex");
                    }
                    _ => {}
                }
            }
            "tdatetimepicker" => {
                let time = component.is("Kind", "dtkTime");
                let property = if time { "Time" } else { "Date" };

                if let Some(days) = component.number(property).filter(|n| n.abs() < 3e6) {
                    component.take("Date");
                    component.take("Time");
                    component.take("Kind");
                    component.set("Text", Value::Text(date(days, time)));
                }
            }
            "tlistbox" | "tchecklistbox" | "tlistview" => {
                if let Some(Value::Bool(many)) = component.take("MultiSelect") {
                    // Unless the file says no, Shift and Ctrl choose more than one.
                    let mode = match (many, component.take("ExtendedSelect")) {
                        (false, _) => "single",
                        (true, Some(Value::Bool(false))) => "multiple",
                        (true, _) => "range",
                    };

                    component.set("MultiSelect", Value::Name(mode.to_string()));
                }

                if matches!(component.get("Columns"), Some(Value::Items(items)) if !items.is_empty())
                {
                    component.class.push_str(" (columns)");
                    component.take("ViewStyle");

                    let titles = columns(component);

                    component.set("Columns", Value::Text(titles));
                }
            }
            "tstringgrid" | "tdrawgrid" | "tdbgrid" => {
                let titles = columns(component);

                component.set("Columns", Value::Text(titles));
            }
            "tscrollbar" | "ttrackbar" => {
                let bar = class == "tscrollbar";

                if component.get("Max").is_none() {
                    component.set("Max", Value::Int(if bar { 100 } else { 10 }));
                }

                if component.is("Kind", "sbVertical") || component.is("Orientation", "trVertical") {
                    component.take("Kind");
                    component.take("Orientation");
                    component.set("Vertical", Value::Bool(true));
                }
            }
            "tprogressbar" if component.get("Max").is_none() => {
                component.set("Max", Value::Int(100));
            }
            "tpanel" => self.panel(component),
            "tstatusbar" => {
                let panels = match component.take("Panels") {
                    Some(Value::Items(panels)) => panels
                        .iter()
                        .filter_map(|panel| match find(panel, "Text") {
                            Some(Value::Text(text)) => Some(text.clone()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let text = match component.take("SimpleText") {
                    Some(Value::Text(text)) => text,
                    _ => panels.join("   "),
                };

                component.take("SimplePanel");
                component.set("Caption", Value::Text(text));
            }
            "tbevel" => bevel(component, bounds),
            "tshape" => match component.take("Shape") {
                Some(Value::Name(shape))
                    if !["stRectangle", "stSquare"]
                        .iter()
                        .any(|s| s.eq_ignore_ascii_case(&shape)) =>
                {
                    component.class = format!("TShape ({shape})");
                }
                _ => {}
            },
            "ttoolbar" => {
                let size = [("Width", "ButtonWidth", 23), ("Height", "ButtonHeight", 22)].map(
                    |(name, of, usual)| (name, component.take(of).unwrap_or(Value::Int(usual))),
                );

                for button in &mut component.children {
                    for (name, value) in &size {
                        if button.is_a(&["TToolButton"]) && button.get(name).is_none() {
                            button.set(name, value.clone());
                        }
                    }
                }
            }
            _ => {}
        }

        if component.is_a(&LONG_FIELDS) {
            self.changed(&name, "it held several lines, and is now a field with one");
        }

        self.fit_caption(component);
        picture_shown
    }

    /// Settles what a panel becomes: one with a border, one with only its caption, or a plain one.
    ///
    /// # Arguments
    ///
    /// * `component` - The panel.
    fn panel(&mut self, component: &mut Component) {
        let none = |c: &Component, name: &str| c.is(name, "bvNone");
        let border = !none(component, "BevelOuter")
            || component.get("BevelInner").is_some() && !none(component, "BevelInner")
            || component.is("BorderStyle", "bsSingle");
        let says = matches!(component.get("Caption"), Some(Value::Text(t)) if !t.trim().is_empty());

        for name in ["BevelOuter", "BevelInner", "BevelWidth", "BorderStyle"] {
            component.take(name);
        }

        // It is space inside the border here, and the width of the border in the table.
        component.take("BorderWidth");

        if says && component.children.is_empty() {
            component.class.push_str(" (caption)");
        } else if border {
            component.class.push_str(" (border)");
            component.set("BorderWidth", Value::Int(1));
        }

        if !says {
            component.take("Caption");
        }
    }

    /// Turns the access key of a caption into Pushrod's, or takes it out where there is none.
    ///
    /// # Arguments
    ///
    /// * `component` - The control.
    fn fit_caption(&mut self, component: &mut Component) {
        let Some(to) = type_of(&component.class) else {
            return;
        };
        let literal = component.take("ShowAccelChar") == Some(Value::Bool(false));
        let Some(Value::Text(text)) = component.get("Caption") else {
            return;
        };
        let text = text.clone();
        let (marked, key) = access_key(&text);
        let label = to == "pushrod.text";
        let shows_key = matches!(
            to,
            "pushrod.button"
                | "pushrod.image_button"
                | "pushrod.check_box"
                | "pushrod.radio_button"
        );

        let caption = if label && literal {
            text
        } else if shows_key || label && key {
            marked
        } else {
            if key {
                self.note(
                    &component.name,
                    &format!("the access key of {text:?}, since it has none here"),
                );
            }

            pushrod::paint::parse_mnemonic(&marked).0
        };

        component.set("Caption", Value::Text(caption));

        if label && key && !literal {
            component.set("Mnemonic", Value::Bool(true));
        }
    }

    /// Makes the label of a field that brings its own.
    ///
    /// # Arguments
    ///
    /// * `component` - The field.
    /// * `bounds` - Its left and top edges, width, and height, in pixels.
    /// * `anchors` - The edges it follows.
    /// * `hidden` - Whether it cannot be seen.
    ///
    /// # Returns
    ///
    /// The label; `None` when it is empty.
    fn edit_label(
        &mut self,
        component: &mut Component,
        bounds: [f64; 4],
        anchors: Anchors,
        hidden: bool,
    ) -> Option<Item> {
        let mut label = Component {
            class: "TLabel".to_string(),
            name: format!("{}_Label", component.name),
            ..Component::default()
        };

        component.properties.retain(|(name, value)| {
            let own = name
                .get(..10)
                .filter(|start| start.eq_ignore_ascii_case("EditLabel."))
                .map(|_| (name[10..].to_string(), value.clone()));
            let other = own.is_none();

            label.properties.extend(own);
            other
        });

        let position = match component.take("LabelPosition") {
            Some(Value::Name(name)) => name.to_ascii_lowercase(),
            _ => "lpabove".to_string(),
        };
        let space = component.number("LabelSpacing").unwrap_or(3.0);
        let width = label.number("Width").unwrap_or(0.0);

        component.take("LabelSpacing");

        for name in ["Left", "Top", "Width", "Height"] {
            label.take(name);
        }

        if !matches!(label.get("Caption"), Some(Value::Text(text)) if !text.is_empty()) {
            return None;
        }

        self.fit_caption(&mut label);

        let [left, top, wide, high] = bounds;
        let middle = top + ((high - LINE) / 2.0).floor();
        let (x, y) = match position.as_str() {
            "lpbelow" => (left, top + high),
            "lpleft" => (left - space - width, middle),
            "lpright" => (left + wide + space, middle),
            _ => (left, top - LINE),
        };
        // It goes along, but keeps its size.
        let mut follows = anchors;

        for (near, far) in [
            (Anchors::LEFT, Anchors::RIGHT),
            (Anchors::TOP, Anchors::BOTTOM),
        ] {
            if follows.contains(near | far) {
                follows -= near | far;
            }
        }

        let owner = label.name.clone();
        let mut properties = self.properties(&mut label, &owner);

        if hidden {
            properties.push(ImportedProperty {
                name: "Visible".to_string(),
                value: ImportedValue::Bool(false),
            });
        }

        Some(Item {
            anchors: follows,
            hidden,
            measured: true,
            widget: ImportedWidget {
                properties,
                class: label.class,
                name: label.name,
                x: x.round() as i64,
                y: y.round() as i64,
                width: width.clamp(1.0, FARTHEST).round() as i64,
                height: LINE as i64,
                ..ImportedWidget::default()
            },
            ..Item::default()
        })
    }

    /// Makes the tabs and the pages of a page control.
    ///
    /// # Arguments
    ///
    /// * `item` - The item, which becomes the panel that holds them.
    /// * `component` - The page control.
    /// * `bounds` - Its left and top edges, width, and height, in pixels.
    /// * `events` - Its events.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when what is on the pages handles too many events.
    fn pages(
        &mut self,
        item: &mut Item,
        mut component: Component,
        bounds: [f64; 4],
        events: Vec<ImportedEvent>,
    ) -> Result<(), ImportError> {
        let name = component.name.clone();
        let [x, y, width, height] = bounds.map(|n| n.round() as i64);
        let children = std::mem::take(&mut component.children);
        let active = match component.get("ActivePage") {
            Some(Value::Name(name)) => name.clone(),
            _ => String::new(),
        };
        let one_page = component.is_a(&["TTabControl"]);
        let mut titles = Vec::new();
        let mut pages = Vec::new();

        if one_page {
            // Its tabs only tell the program what to show on the one page.
            if let Some(Value::List(tabs)) = component.take("Tabs.Strings") {
                titles.push(lines(&tabs));
            }

            pages.push(Component {
                class: "TTabSheet".to_string(),
                name: format!("{name}_Page"),
                children,
                ..Component::default()
            });
        } else {
            for mut page in children {
                let title = match page.take("Caption") {
                    Some(Value::Text(text)) if !text.trim().is_empty() => {
                        let (marked, _) = access_key(&text);

                        pushrod::paint::parse_mnemonic(&marked).0
                    }
                    _ => page.name.clone(),
                };

                if page.take("TabVisible") == Some(Value::Bool(false)) {
                    self.note(&page.name, "TabVisible = false: its tab can be seen here");
                }

                titles.push(title.replace(['\r', '\n'], " "));
                page.class = "TTabSheet".to_string();
                pages.push(page);
            }

            let first = pages.first().map_or("", |p| &p.name).to_string();

            if !active.is_empty() && !active.eq_ignore_ascii_case(&first) {
                self.note(
                    &name,
                    &format!("its page {active} was shown first; here it is the first one"),
                );
            }

            if pages.len() > 1 {
                self.changed(
                    &name,
                    "its pages are panels in the same place, and all but the first are hidden: \
                     the program shows the one whose tab is chosen",
                );
            }
        }

        component.set("Tabs.Strings", Value::Text(titles.join("\n")));

        let visible = component.take("Visible");

        item.widget = ImportedWidget {
            class: "Pages".to_string(),
            name: format!("{name}_Pages"),
            x,
            y,
            width,
            height,
            properties: visible
                .and_then(|value| match value {
                    Value::Bool(on) => Some(ImportedProperty {
                        name: "Visible".to_string(),
                        value: ImportedValue::Bool(on),
                    }),
                    _ => None,
                })
                .into_iter()
                .collect(),
            ..ImportedWidget::default()
        };
        item.items.push(Item {
            align: Align::Top,
            widget: ImportedWidget {
                properties: self.properties(&mut component, &name),
                class: component.class,
                name,
                width,
                height: TABS.min(height),
                events,
                ..ImportedWidget::default()
            },
            ..Item::default()
        });

        for (at, mut page) in pages.into_iter().enumerate() {
            let inside = |given: Option<f64>, usual: i64, most: i64| {
                given
                    .map_or(usual, |n| n.clamp(0.0, FARTHEST) as i64)
                    .clamp(0, most.max(0))
            };
            let size = (
                inside(page.number("ClientWidth"), width - 2 * PAGE_BORDER, width),
                inside(
                    page.number("ClientHeight"),
                    height - TABS - PAGE_BORDER,
                    height - TABS,
                ),
            );

            for name in [
                "Left",
                "Top",
                "Width",
                "Height",
                "ClientWidth",
                "ClientHeight",
            ] {
                page.take(name);
            }

            page.take("Visible");

            if at > 0 {
                page.set("Visible", Value::Bool(false));
            }

            let events = self.take_events(&mut page)?;
            let children = std::mem::take(&mut page.children);
            let owner = page.name.clone();
            let items = self.items(children, &owner, size)?;

            item.items.push(Item {
                align: Align::Client,
                hidden: at > 0,
                items,
                widget: ImportedWidget {
                    properties: self.properties(&mut page, &owner),
                    class: page.class,
                    name: page.name,
                    x: (width - size.0) / 2,
                    y: TABS,
                    width: size.0,
                    height: size.1,
                    events,
                    ..ImportedWidget::default()
                },
                ..Item::default()
            });
        }

        Ok(())
    }
}

/// Makes the radio buttons or check boxes of a group that only lists them.
///
/// # Arguments
///
/// * `group` - The group.
/// * `size` - Its width and height, in pixels.
/// * `events` - The group's events, which each of them gets.  Only the first gets their code, since
///   they share the functions.
///
/// # Returns
///
/// The buttons, in as many columns as the group has.
fn choices(group: &mut Component, size: (i64, i64), mut events: Vec<ImportedEvent>) -> Vec<Item> {
    /// The space inside the group's border, in pixels.
    const SPACE: i64 = 8;

    let Some(Value::List(items)) = group.take("Items.Strings") else {
        return Vec::new();
    };
    let class = if group.is_a(&["TCheckGroup"]) {
        "TCheckBox"
    } else {
        "TRadioButton"
    };
    let chosen = group.number("ItemIndex").unwrap_or(-1.0) as i64;
    let across = (group.number("Columns").unwrap_or(1.0) as i64).clamp(1, 16);
    let count = items.len() as i64;
    let down = (count + across - 1) / across;
    let wide = (size.0 - 2 * SPACE) / across;
    let high = (size.1 - TITLE - 2) / down.max(1);

    group.take("ItemIndex");
    group.take("Columns");
    (0..)
        .zip(items)
        .map(|(at, item)| {
            let mut properties = vec![text_property(
                "Caption",
                &access_key(&lines(std::slice::from_ref(&item))).0,
            )];

            if at == chosen {
                properties.push(ImportedProperty {
                    name: "Checked".to_string(),
                    value: ImportedValue::Bool(true),
                });
            }

            let own = events.clone();

            for event in &mut events {
                event.code = String::new();
            }

            Item {
                widget: ImportedWidget {
                    class: class.to_string(),
                    name: format!("{}_{}", group.name, at + 1),
                    x: SPACE + at / down * wide,
                    y: TITLE + at % down * high + ((high - LINE as i64) / 2).max(0),
                    width: wide.max(1),
                    height: LINE as i64,
                    properties,
                    events: own,
                    ..ImportedWidget::default()
                },
                ..Item::default()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_counted_from_1899() {
        assert_eq!(date(0.0, false), "1899-12-30");
        assert_eq!(date(42_207.7, false), "2015-07-22");
        assert_eq!(date(43_890.0, false), "2020-02-29");
        assert_eq!(date(-1.0, false), "1899-12-29");
        assert_eq!(date(0.5, true), "12:00:00");
        assert_eq!(date(0.710_233_020_843_588_7, true), "17:02:44");
        assert_eq!(date(0.999_999_999, true), "00:00:00");
    }

    #[test]
    fn a_glyph_has_one_picture_for_each_state() {
        let picture = |pixels: &[[u8; 4]], width: u32| {
            let bytes: Vec<u8> = pixels.concat();
            let png = pushrod::image::Image::new(width, bytes.len() as u32 / 4 / width, bytes)
                .unwrap()
                .encode_png()
                .unwrap();

            Picture {
                png: Arc::from(png),
                width,
                height: 1,
            }
        };
        let (pink, red) = ([255, 0, 255, 255], [255, 0, 0, 255]);
        let glyph = picture(&[pink, red, pink, pink], 4);

        assert_eq!(
            first_glyph(glyph.clone(), 2, true),
            picture(&[[0; 4], red], 2)
        );
        assert_eq!(first_glyph(glyph.clone(), 2, false).width, 2);
        assert_eq!(first_glyph(glyph.clone(), 1, false), glyph);
    }

    #[test]
    fn choices_go_down_before_they_go_across() {
        let mut group = Component {
            class: "TRadioGroup".to_string(),
            name: "Size".to_string(),
            ..Component::default()
        };

        group.set(
            "Items.Strings",
            Value::List(["A", "B", "C"].map(|t| Value::Text(t.to_string())).to_vec()),
        );
        group.set("Columns", Value::Int(2));
        group.set("ItemIndex", Value::Int(2));

        let made = choices(&mut group, (216, 80), Vec::new());
        let at: Vec<(i64, i64)> = made.iter().map(|i| (i.widget.x, i.widget.y)).collect();

        assert_eq!(at, [(8, 24), (8, 53), (108, 24)]);
        assert_eq!(made[2].widget.name, "Size_3");
        assert_eq!(made[2].widget.properties.len(), 2);
    }
}
