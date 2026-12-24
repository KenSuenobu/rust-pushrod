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

//! # The assistant's view tools
//!
//! A widget tree says what is on a form, not whether it looks right: overlapping widgets and
//! awkward spacing show only in a picture.  Two tools give the assistant one, as a PNG:
//!
//! | Tool | Arguments | Returns |
//! |---|---|---|
//! | `view.render_form` | `width`, `height`, `labels`, `selection`, `max_size` | The open form drawn off-screen |
//! | `view.render_widget` | `name`, `max_size` | One widget's area |
//!
//! * **Built like the form preview.**  The form is loaded as [Form ▸ Preview](crate::designer::preview)
//!   loads it, from the resource file as edited and in the language the designer shows, and
//!   drawn without a window, so nothing flashes on screen and nothing is saved.
//! * **Size.**  `width` and `height` draw the form at another size (anchored widgets follow, as
//!   they do when the preview window is resized); both default to the form's own.  The picture is
//!   scaled down so its longer side is at most `max_size` pixels ([`DEFAULT_MAX_SIZE`] by
//!   default, at most [`LIMIT_MAX_SIZE`]); it is never scaled up.
//! * **Labels.**  `labels` outlines every widget and puts a badge with its name on it; the
//!   reply's `widgets` list gives each one's number, type and rectangle.
//! * **Selection.**  `selection` marks the widgets selected in the designer with a heavy outline.
//! * **Flat.**  Drawn in Pushrod's style: solid fills and plain outlines, with no bevels,
//!   gradients, shadows, glass, or rounded corners.
//! * **The picture has no text.**  The assistant's connection draws with Pushrod's software
//!   rasterizer, which paints fills, outlines, lines and dithers but not text or images, so a
//!   widget's caption is not in the picture; the badges spell names with a small built-in letter shape for the same reason.  Read a
//!   caption from the widget's properties.
//!
//! ```mermaid
//! flowchart LR
//!     call[view.render_form] --> build[Build the form as the preview does]
//!     build --> size[Resize to width and height]
//!     size --> draw[Draw off-screen at the scale max_size allows]
//!     draw --> mark[Labels and selection marks]
//!     mark --> png[PNG, with the widget list]
//! ```

use pushrod::backend::Backend;
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::{Engine, Ui};
use pushrod::form::FormFile;
use pushrod::form::loader::FormHandle;
use pushrod::geometry::{Rect, Size};
use pushrod::image::Image;
use pushrod::input::InputEvent;
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

use super::server::ToolReply;
use crate::app::ChassisState;
use crate::commands::catalog::{find_widget, open_form_name, parse};
use crate::designer::preview;
use crate::designer::selection::{display_type, object_of};
use crate::editors::references::widget_name;

/// The name of the tool that draws the open form.
pub(crate) const RENDER_FORM: &str = "view.render_form";

/// The name of the tool that draws one widget of the open form.
pub(crate) const RENDER_WIDGET: &str = "view.render_widget";

/// The longest side a picture has when `max_size` is not given, in pixels.
pub(crate) const DEFAULT_MAX_SIZE: u32 = 1024;

/// The longest side `max_size` may ask for, in pixels.
pub(crate) const LIMIT_MAX_SIZE: u32 = 4096;

/// The shortest longest side `max_size` may ask for, in pixels.
const MIN_MAX_SIZE: u32 = 16;

/// The largest width or height a form may be drawn at, in logical pixels.
const LIMIT_FORM_SIDE: u32 = 8192;

/// The key of a reply's base64 PNG; the server sends it as an image, not as text.
pub(crate) const PNG_KEY: &str = "png";

/// The outline of a labeled widget.
const LABEL_COLOR: [u8; 4] = [0xE0, 0x3E, 0x52, 0xFF];

/// The heavy outline of a selected widget.
const SELECTION_COLOR: [u8; 4] = [0x1C, 0x7E, 0xD6, 0xFF];

/// The fill of a name badge.
const BADGE_COLOR: [u8; 4] = [0x21, 0x25, 0x29, 0xFF];

/// The letters of a name badge.
const BADGE_TEXT: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// The arguments of `view.render_form`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RenderFormArgs {
    /// Draw the form this wide, in pixels (1 to 8192); the form's own width when left out.
    pub(crate) width: Option<u32>,
    /// Draw the form this tall, in pixels (1 to 8192); the form's own height when left out.
    pub(crate) height: Option<u32>,
    /// Outline every widget and write its name on it; the reply's `widgets` list gives each
    /// one's number, type and rectangle.  Off by default.
    #[serde(default)]
    pub(crate) labels: bool,
    /// Mark the widgets selected in the designer with a heavy outline.  Off by default.
    #[serde(default)]
    pub(crate) selection: bool,
    /// The longest side of the picture, in pixels (16 to 4096, 1024 by default).  A larger form
    /// is scaled down to fit; a smaller one is not scaled up.
    pub(crate) max_size: Option<u32>,
}

/// The arguments of `view.render_widget`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RenderWidgetArgs {
    /// The widget's name on the open form, such as `OkButton`; the form's own name draws the
    /// whole form.
    pub(crate) name: String,
    /// The longest side of the picture, in pixels (16 to 4096, 1024 by default).
    pub(crate) max_size: Option<u32>,
}

/// One tool of this module: its name, what it does, and the schema of its arguments.
pub(crate) struct ViewTool {
    /// The tool's name.
    pub(crate) name: &'static str,
    /// What it does, in a few sentences.
    pub(crate) description: &'static str,
    /// The JSON schema of its arguments.
    pub(crate) schema: Value,
}

/// Returns the two tools, for the server to advertise.
///
/// # Returns
///
/// `view.render_form` and `view.render_widget`.
pub(crate) fn tools() -> Vec<ViewTool> {
    vec![
        ViewTool {
            name: RENDER_FORM,
            description: "Draws the open form off-screen and returns it as a PNG, to check \
what a widget tree cannot show: overlaps and spacing. Optional width and height draw it at \
another size; labels outlines each widget, writes its name on it, and lists it; selection marks \
the selected widgets; max_size limits the picture's longer side. Text is not drawn.",
            schema: schemars::schema_for!(RenderFormArgs).to_value(),
        },
        ViewTool {
            name: RENDER_WIDGET,
            description: "Draws one widget of the open form, by name, and returns its area as \
a PNG. max_size limits the picture's longer side. Text is not drawn.",
            schema: schemars::schema_for!(RenderWidgetArgs).to_value(),
        },
    ]
}

/// Returns whether a tool name is one of this module's.
///
/// # Arguments
///
/// * `name` - The tool's name.
///
/// # Returns
///
/// `true` for `view.render_form` and `view.render_widget`.
pub(crate) fn is_view_tool(name: &str) -> bool {
    name == RENDER_FORM || name == RENDER_WIDGET
}

/// What to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Request {
    /// The whole form.
    Form(RenderFormArgs),
    /// One widget.
    Widget(RenderWidgetArgs),
}

/// A drawn picture and what it shows.
#[derive(Debug)]
struct Picture {
    /// The pixels.
    image: Image,
    /// Physical pixels per logical pixel; at most 1.
    scale: f32,
    /// The size the form or widget has, in logical pixels.
    extent: Size,
    /// The widgets, numbered, when labels were asked for.
    widgets: Vec<Value>,
}

/// Runs a view tool on the UI thread.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window; its widget cache holds the designer's selection.
/// * `name` - [`RENDER_FORM`] or [`RENDER_WIDGET`].
/// * `arguments` - The tool's arguments as a JSON object; `null` for none.
///
/// # Returns
///
/// The reply: the picture's size and scale, the widget list, and the PNG as base64 under
/// [`PNG_KEY`]; or the message saying why no picture was made.
pub(crate) fn run(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    name: &str,
    arguments: &Value,
) -> ToolReply {
    let request = match name {
        RENDER_FORM => Request::Form(parse(name, arguments).map_err(|e| e.to_string())?),
        _ => Request::Widget(parse(name, arguments).map_err(|e| e.to_string())?),
    };
    let selected = selected_objects(state, ui.widgets());
    let mut backend = HeadlessBackend::new(Size { w: 1, h: 1 });

    render(state, &selected, &request, &mut backend)
}

/// Returns the object numbers of the widgets selected in the designer.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The window's widget cache.
///
/// # Returns
///
/// The objects, in selection order; empty when no form is open.
fn selected_objects(state: &ChassisState, cache: &pushrod::cache::WidgetCache) -> Vec<u32> {
    let (Some(file), Some(form)) = (state.resources.as_ref(), state.designer.form()) else {
        return Vec::new();
    };

    cache
        .design_selection()
        .iter()
        .filter_map(|&id| object_of(file, form, id))
        .collect()
}

/// Draws a request off-screen and makes the reply.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `selected` - The objects selected in the designer.
/// * `request` - What to draw.
/// * `backend` - What draws; a headless backend in the window.
///
/// # Returns
///
/// The reply, as [`run`] describes it.
fn render(
    state: &mut ChassisState,
    selected: &[u32],
    request: &Request,
    backend: &mut dyn Backend,
) -> ToolReply {
    let picture = draw(state, selected, request, backend)?;
    let png = picture.image.encode_png().map_err(|e| e.to_string())?;
    let mut reply = json!({
        "width": picture.image.width(),
        "height": picture.image.height(),
        "scale": picture.scale,
        "form_width": picture.extent.w,
        "form_height": picture.extent.h,
        PNG_KEY: base64(&png),
    });

    if matches!(request, Request::Form(args) if args.labels) {
        reply["widgets"] = Value::Array(picture.widgets);
    }

    Ok(reply)
}

/// Builds the form, draws the request, and marks it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `selected` - The objects selected in the designer.
/// * `request` - What to draw.
/// * `backend` - What draws.
///
/// # Returns
///
/// The picture.
///
/// # Errors
///
/// The message when no form is open, a size or name is wrong, or the form can't be built or drawn.
fn draw(
    state: &mut ChassisState,
    selected: &[u32],
    request: &Request,
    backend: &mut dyn Backend,
) -> Result<Picture, String> {
    let command = match request {
        Request::Form(_) => RENDER_FORM,
        Request::Widget(_) => RENDER_WIDGET,
    };
    let form_name = open_form_name(state, command).map_err(|e| e.to_string())?;
    let (width, height, max_size) = match request {
        Request::Form(args) => (args.width, args.height, args.max_size),
        Request::Widget(args) => (None, None, args.max_size),
    };
    let max_size = limit(max_size)?;
    let target = match request {
        Request::Widget(args) => Some(find_widget(state, &args.name).map_err(|e| e.to_string())?),
        Request::Form(_) => None,
    };
    let file = match state.designer.language() {
        Some(language) => state
            .resources
            .as_ref()
            .map(|file| file.localized(language)),
        None => state.resources.clone(),
    }
    .ok_or_else(|| format!("{command}: no project is open"))?;
    let root = state.project.as_ref().map(|project| project.root());
    let (built, _problems) = preview::build(&file, &form_name, root).map_err(|e| e.to_string())?;
    let (mut engine, form) = (built.engine, built.form);
    let natural = preview::form_size(&file, &form_name);
    let extent = Size {
        w: side(width, natural.w, "width")?,
        h: side(height, natural.h, "height")?,
    };

    if extent != natural {
        engine.dispatch(InputEvent::Resized(extent), state);
    }

    settle(&mut engine, backend, state);

    let (id, area) = match target {
        Some(object) => {
            let id = form
                .id(object)
                .ok_or_else(|| format!("{command}: the widget is not on the open form"))?;
            let size = engine
                .widgets()
                .get(id)
                .map(|widget| widget.get_size())
                .ok_or_else(|| format!("{command}: the widget is not on the open form"))?;

            (id, size)
        }
        None => (ROOT_WIDGET_ID, extent),
    };

    if area.w == 0 || area.h == 0 {
        return Err(format!("{command}: the widget has no area to draw"));
    }

    let scale = scale_for(area, max_size);
    let image = engine
        .render_to_image(backend, id, scale)
        .map_err(|e| e.to_string())?;

    match request {
        Request::Form(args) => {
            let mut canvas = Canvas::new(&image);
            let rects = widget_rects(&mut engine, &file, &form);
            let mut widgets = Vec::new();

            if args.labels {
                for (index, rect) in rects.iter().enumerate() {
                    canvas.outline(rect.rect, scale, 1, LABEL_COLOR);
                    canvas.badge(rect.rect, scale, &rect.name);
                    widgets.push(rect.to_json(index as u32 + 1));
                }
            }

            if args.selection {
                for rect in rects.iter().filter(|r| selected.contains(&r.object)) {
                    canvas.outline(rect.rect, scale, 2, SELECTION_COLOR);
                }
            }

            Ok(Picture {
                image: canvas
                    .finish()
                    .ok_or("the picture has the wrong byte count")?,
                scale,
                extent: area,
                widgets,
            })
        }
        Request::Widget(_) => Ok(Picture {
            image,
            scale,
            extent: area,
            widgets: Vec::new(),
        }),
    }
}

/// Checks `max_size`.
///
/// # Arguments
///
/// * `max_size` - The argument; `None` for the default.
///
/// # Returns
///
/// The longest side to allow.
///
/// # Errors
///
/// The message when it is outside 16 to 4096.
fn limit(max_size: Option<u32>) -> Result<u32, String> {
    match max_size {
        None => Ok(DEFAULT_MAX_SIZE),
        Some(size) if (MIN_MAX_SIZE..=LIMIT_MAX_SIZE).contains(&size) => Ok(size),
        Some(size) => Err(format!(
            "max_size {size} is out of range: use {MIN_MAX_SIZE} to {LIMIT_MAX_SIZE}"
        )),
    }
}

/// Checks a width or a height.
///
/// # Arguments
///
/// * `asked` - The argument; `None` for the form's own.
/// * `natural` - The form's own side.
/// * `what` - `width` or `height`, for the message.
///
/// # Returns
///
/// The side to draw at.
///
/// # Errors
///
/// The message when it is 0 or above 8192.
fn side(asked: Option<u32>, natural: u32, what: &str) -> Result<u32, String> {
    match asked {
        None => Ok(natural.clamp(1, LIMIT_FORM_SIDE)),
        Some(side) if (1..=LIMIT_FORM_SIDE).contains(&side) => Ok(side),
        Some(side) => Err(format!(
            "{what} {side} is out of range: use 1 to {LIMIT_FORM_SIDE}"
        )),
    }
}

/// Returns the scale that fits an area into `max_size` on its longer side, never above 1.
///
/// # Arguments
///
/// * `area` - The area in logical pixels.
/// * `max_size` - The longest side allowed.
///
/// # Returns
///
/// The scale, above 0 and at most 1.
fn scale_for(area: Size, max_size: u32) -> f32 {
    let longest = area.w.max(area.h).max(1);

    (max_size as f32 / longest as f32).min(1.0)
}

/// Lays the form out: a few frames, as the golden-image tests settle a window.
///
/// # Arguments
///
/// * `engine` - The preview engine.
/// * `backend` - What draws.
/// * `state` - The application state.
fn settle(engine: &mut Engine<ChassisState>, backend: &mut dyn Backend, state: &mut ChassisState) {
    let opened = Instant::now();

    for _ in 0..3 {
        engine.widgets().draw_loop(backend);
        engine.advance(opened, state);
        engine.run_idle(state);
    }
}

/// A widget of the form, with where it is.
#[derive(Debug, Clone)]
struct WidgetRect {
    /// The widget's object number.
    object: u32,
    /// Its name.
    name: String,
    /// Its type, such as `Button`.
    type_name: String,
    /// Where it is on the form, in logical pixels.
    rect: Rect,
}

impl WidgetRect {
    /// Writes the entry the reply's `widgets` list holds.
    ///
    /// # Arguments
    ///
    /// * `label` - The number on the widget's badge.
    ///
    /// # Returns
    ///
    /// The JSON object.
    fn to_json(&self, label: u32) -> Value {
        json!({
            "label": label,
            "name": self.name,
            "type": self.type_name,
            "x": self.rect.x,
            "y": self.rect.y,
            "width": self.rect.w,
            "height": self.rect.h,
        })
    }
}

/// Lists the form's widgets, parents first, with their rectangles on the form.
///
/// # Arguments
///
/// * `engine` - The preview engine, laid out.
/// * `file` - The resource file.
/// * `form` - The form's widgets in the engine.
///
/// # Returns
///
/// Every widget but the form itself, in object order.
fn widget_rects(
    engine: &mut Engine<ChassisState>,
    file: &FormFile,
    form: &FormHandle,
) -> Vec<WidgetRect> {
    let cache = engine.widgets();
    let base = cache.absolute_origin(form.root());

    (0..file.objects.len() as u32)
        .filter_map(|object| {
            let id: WidgetId = form.id(object)?;

            if id == form.root() {
                return None;
            }

            let widget = cache.get(id)?;
            let at = cache.absolute_origin(id);
            let size = widget.get_size();

            Some(WidgetRect {
                object,
                name: widget_name(file, object),
                type_name: display_type(&file.objects[object as usize].type_name),
                rect: Rect::new(at.x - base.x, at.y - base.y, size.w, size.h),
            })
        })
        .collect()
}

/// A picture's pixels, with the marks drawn over them.
struct Canvas {
    /// The width in pixels.
    width: u32,
    /// The height in pixels.
    height: u32,
    /// RGBA, row by row from the top.
    rgba: Vec<u8>,
}

/// The letters A to Z, each 3 cells wide and 5 tall, one row per 3 bits (the high bit is left).
const LETTERS: [[u8; 5]; 26] = [
    [0b010, 0b101, 0b111, 0b101, 0b101],
    [0b110, 0b101, 0b110, 0b101, 0b110],
    [0b011, 0b100, 0b100, 0b100, 0b011],
    [0b110, 0b101, 0b101, 0b101, 0b110],
    [0b111, 0b100, 0b110, 0b100, 0b111],
    [0b111, 0b100, 0b110, 0b100, 0b100],
    [0b011, 0b100, 0b101, 0b101, 0b011],
    [0b101, 0b101, 0b111, 0b101, 0b101],
    [0b111, 0b010, 0b010, 0b010, 0b111],
    [0b001, 0b001, 0b001, 0b101, 0b010],
    [0b101, 0b101, 0b110, 0b101, 0b101],
    [0b100, 0b100, 0b100, 0b100, 0b111],
    [0b101, 0b111, 0b111, 0b101, 0b101],
    [0b110, 0b101, 0b101, 0b101, 0b101],
    [0b010, 0b101, 0b101, 0b101, 0b010],
    [0b110, 0b101, 0b110, 0b100, 0b100],
    [0b010, 0b101, 0b101, 0b111, 0b011],
    [0b110, 0b101, 0b110, 0b101, 0b101],
    [0b011, 0b100, 0b010, 0b001, 0b110],
    [0b111, 0b010, 0b010, 0b010, 0b010],
    [0b101, 0b101, 0b101, 0b101, 0b111],
    [0b101, 0b101, 0b101, 0b101, 0b010],
    [0b101, 0b101, 0b111, 0b111, 0b101],
    [0b101, 0b101, 0b010, 0b101, 0b101],
    [0b101, 0b101, 0b010, 0b010, 0b010],
    [0b111, 0b001, 0b010, 0b100, 0b111],
];

/// The digits 0 to 9, in the same cells as [`LETTERS`].
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b001, 0b001],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// Returns the cells of a character of a widget's name.
///
/// # Arguments
///
/// * `c` - The character; a letter in either case, a digit, `_`, `-`, or `.`.
///
/// # Returns
///
/// Its cells; a question mark for any other character.
fn glyph(c: char) -> [u8; 5] {
    match c {
        'a'..='z' => LETTERS[usize::from(c as u8 - b'a')],
        'A'..='Z' => LETTERS[usize::from(c as u8 - b'A')],
        '0'..='9' => DIGITS[usize::from(c as u8 - b'0')],
        '_' => [0b000, 0b000, 0b000, 0b000, 0b111],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        _ => [0b111, 0b001, 0b011, 0b000, 0b010],
    }
}

impl Canvas {
    /// Copies a picture to draw on.
    ///
    /// # Arguments
    ///
    /// * `image` - The picture.
    ///
    /// # Returns
    ///
    /// The canvas.
    fn new(image: &Image) -> Self {
        Self {
            width: image.width(),
            height: image.height(),
            rgba: image.pixels().to_vec(),
        }
    }

    /// Returns the canvas as a picture.
    ///
    /// # Returns
    ///
    /// The picture; `None` if the byte count is wrong, which it never is.
    fn finish(self) -> Option<Image> {
        Image::new(self.width, self.height, self.rgba)
    }

    /// Fills a rectangle, in pixels; the part outside the picture is left out.
    ///
    /// # Arguments
    ///
    /// * `x`, `y`, `w`, `h` - The rectangle.
    /// * `color` - RGBA.
    fn fill(&mut self, x: i64, y: i64, w: i64, h: i64, color: [u8; 4]) {
        let (left, right) = (x.max(0), (x + w).min(i64::from(self.width)));
        let (top, bottom) = (y.max(0), (y + h).min(i64::from(self.height)));

        for row in top..bottom {
            for column in left..right {
                let at = ((row as usize) * self.width as usize + column as usize) * 4;

                self.rgba[at..at + 4].copy_from_slice(&color);
            }
        }
    }

    /// Draws a rectangle's outline, just inside its edge.
    ///
    /// # Arguments
    ///
    /// * `rect` - The rectangle, in logical pixels.
    /// * `scale` - Pixels per logical pixel.
    /// * `weight` - The line's width in pixels.
    /// * `color` - RGBA.
    fn outline(&mut self, rect: Rect, scale: f32, weight: i64, color: [u8; 4]) {
        let (x, y) = (scaled(rect.x, scale), scaled(rect.y, scale));
        let (w, h) = (
            scaled(rect.w as i32, scale).max(1),
            scaled(rect.h as i32, scale).max(1),
        );

        self.fill(x, y, w, weight, color);
        self.fill(x, y + h - weight, w, weight, color);
        self.fill(x, y, weight, h, color);
        self.fill(x + w - weight, y, weight, h, color);
    }

    /// Draws a widget's name on a dark badge in a rectangle's top-left corner.
    ///
    /// # Arguments
    ///
    /// * `rect` - The widget's rectangle, in logical pixels.
    /// * `scale` - Pixels per logical pixel.
    /// * `name` - The name to show; letters are drawn in capitals, and what does not fit across
    ///   the widget is left off (the first character always shows).
    fn badge(&mut self, rect: Rect, scale: f32, name: &str) {
        let cell = ((scale * 2.0).round() as i64).max(1);
        let (x, y) = (scaled(rect.x, scale), scaled(rect.y, scale));
        let room = scaled(rect.w as i32, scale) / (4 * cell);
        let shown: Vec<char> = name.chars().take(room.max(1) as usize).collect();
        let width = (shown.len() as i64 * 4 + 1) * cell;

        self.fill(x, y, width, 7 * cell, BADGE_COLOR);

        for (index, c) in shown.iter().enumerate() {
            for (row, bits) in glyph(*c).iter().enumerate() {
                for column in 0..3 {
                    if bits & (0b100 >> column) != 0 {
                        self.fill(
                            x + (index as i64 * 4 + 1 + column) * cell,
                            y + (row as i64 + 1) * cell,
                            cell,
                            cell,
                            BADGE_TEXT,
                        );
                    }
                }
            }
        }
    }
}

/// Scales a logical coordinate to pixels.
///
/// # Arguments
///
/// * `value` - The coordinate.
/// * `scale` - Pixels per logical pixel.
///
/// # Returns
///
/// The coordinate in pixels, rounded.
fn scaled(value: i32, scale: f32) -> i64 {
    (value as f32 * scale).round() as i64
}

/// Writes bytes as base64, with padding.
///
/// # Arguments
///
/// * `bytes` - The bytes.
///
/// # Returns
///
/// The text.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);

    for chunk in bytes.chunks(3) {
        let group = chunk
            .iter()
            .enumerate()
            .fold(0u32, |sum, (i, &b)| sum | u32::from(b) << (16 - 8 * i));

        for i in 0..4 {
            if i <= chunk.len() {
                text.push(char::from(ALPHABET[(group >> (18 - 6 * i) & 63) as usize]));
            } else {
                text.push('=');
            }
        }
    }

    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard_examples() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn the_size_limit_is_configurable_and_checked() {
        assert_eq!(limit(None), Ok(DEFAULT_MAX_SIZE));
        assert_eq!(limit(Some(300)), Ok(300));
        assert!(limit(Some(15)).is_err());
        assert!(limit(Some(4097)).is_err());
    }

    #[test]
    fn a_large_picture_is_scaled_down_and_a_small_one_is_not_scaled_up() {
        assert_eq!(scale_for(Size { w: 2000, h: 500 }, 1000), 0.5);
        assert_eq!(scale_for(Size { w: 300, h: 200 }, 1000), 1.0);
    }

    #[test]
    fn sides_are_checked() {
        assert_eq!(side(None, 400, "width"), Ok(400));
        assert_eq!(side(Some(640), 400, "width"), Ok(640));
        assert!(side(Some(0), 400, "width").is_err());
        assert!(side(Some(9000), 400, "height").is_err());
    }

    #[test]
    fn the_tools_have_object_schemas() {
        for tool in tools() {
            assert!(is_view_tool(tool.name));
            assert_eq!(tool.schema.get("type"), Some(&Value::from("object")));
        }

        assert!(!is_view_tool("form.open"));
    }

    #[test]
    fn badges_draw_flat_digits_and_outlines_stay_inside_the_picture() {
        let image = Image::new(40, 40, vec![255; 40 * 40 * 4]).unwrap();
        let mut canvas = Canvas::new(&image);

        canvas.outline(Rect::new(0, 0, 40, 40), 1.0, 1, LABEL_COLOR);
        canvas.badge(Rect::new(5, 5, 20, 20), 1.0, "I2");
        canvas.outline(Rect::new(30, 30, 40, 40), 1.0, 2, SELECTION_COLOR);

        let image = canvas.finish().unwrap();

        assert_eq!(image.pixel(0, 0), Some(LABEL_COLOR));
        assert_eq!(image.pixel(5, 5), Some(BADGE_COLOR));
        // The first letter, an I, has its stem in the middle column.
        assert_eq!(image.pixel(9, 7), Some(BADGE_TEXT));
        assert_eq!(image.pixel(30, 30), Some(SELECTION_COLOR));
        assert_eq!(image.pixel(20, 20), Some([255, 255, 255, 255]));
    }

    use crate::app::{self, OpenForm, WINDOW_H, WINDOW_W};
    use pushrod::form::{FormValue, ObjectRecord, Property, SymbolKind};
    use pushrod::geometry::size;

    /// Builds the window with a 320 by 200 form open: an empty panel `Box1` at 180, 10 (120 by
    /// 80) and a button `Button1` at 200, 150 (90 by 28).
    fn open_form() -> ChassisState {
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);
        let mut file = FormFile::new();
        let mut dialog = ObjectRecord::new("pushrod.panel");

        dialog.width = 320;
        dialog.height = 200;

        let dialog = file.add_object(None, dialog);
        let mut inner = ObjectRecord::new("pushrod.panel");

        inner.x = 180;
        inner.y = 10;
        inner.width = 120;
        inner.height = 80;
        file.add_object(Some(dialog), inner);

        let mut button = ObjectRecord::new("pushrod.button");

        button.x = 200;
        button.y = 150;
        button.width = 90;
        button.height = 28;
        button
            .properties
            .push(Property::named("text", FormValue::Text("OK".into())));
        file.add_object(Some(dialog), button);
        file.add_symbol(SymbolKind::Id, 1, "Box1");
        file.add_symbol(SymbolKind::Id, 2, "Button1");
        file.add_form("ContactDialog", dialog);
        state.resources = Some(file);
        app::set_open_form(
            &mut state,
            &mut engine,
            Some(OpenForm {
                name: "ContactDialog".into(),
                widgets: 2,
            }),
        );
        state
    }

    /// Draws a request in the headless backend.
    fn picture(state: &mut ChassisState, selected: &[u32], request: &Request) -> Picture {
        let mut backend = HeadlessBackend::new(Size { w: 1, h: 1 });

        draw(state, selected, request, &mut backend).unwrap()
    }

    fn form_args() -> RenderFormArgs {
        RenderFormArgs::default()
    }

    #[test]
    fn the_form_is_drawn_at_its_own_size() {
        let mut state = open_form();
        let picture = picture(&mut state, &[], &Request::Form(form_args()));

        assert_eq!((picture.image.width(), picture.image.height()), (320, 200));
        assert_eq!(picture.scale, 1.0);
        assert!(picture.widgets.is_empty());
        // A real picture: the form's gray, not transparent.
        assert_eq!(picture.image.pixel(5, 5).map(|p| p[3]), Some(255));
    }

    #[test]
    fn width_and_height_draw_the_form_at_another_size() {
        let mut state = open_form();
        let args = RenderFormArgs {
            width: Some(400),
            height: Some(300),
            ..form_args()
        };
        let picture = picture(&mut state, &[], &Request::Form(args));

        assert_eq!((picture.image.width(), picture.image.height()), (400, 300));
    }

    #[test]
    fn a_picture_is_scaled_down_to_max_size() {
        let mut state = open_form();
        let args = RenderFormArgs {
            max_size: Some(160),
            ..form_args()
        };
        let picture = picture(&mut state, &[], &Request::Form(args));

        assert_eq!((picture.image.width(), picture.image.height()), (160, 100));
        assert_eq!(picture.scale, 0.5);
    }

    #[test]
    fn labels_number_and_list_every_widget() {
        let mut state = open_form();
        let args = RenderFormArgs {
            labels: true,
            ..form_args()
        };
        let picture = picture(&mut state, &[], &Request::Form(args));

        assert_eq!(picture.widgets.len(), 2);
        assert_eq!(picture.widgets[0]["name"], "Box1");
        assert_eq!(picture.widgets[0]["label"], 1);
        assert_eq!(picture.widgets[0]["x"], 180);
        assert_eq!(picture.widgets[1]["name"], "Button1");
        assert_eq!(picture.widgets[1]["type"], "Button");
        assert_eq!(picture.image.pixel(180, 10), Some(BADGE_COLOR));
        assert_eq!(picture.image.pixel(299, 50), Some(LABEL_COLOR));
    }

    #[test]
    fn the_selection_is_marked_only_when_asked() {
        let mut state = open_form();
        let marked = RenderFormArgs {
            selection: true,
            ..form_args()
        };
        let on = picture(&mut state, &[2], &Request::Form(marked));
        let off = picture(&mut state, &[2], &Request::Form(form_args()));

        assert_eq!(on.image.pixel(200, 150), Some(SELECTION_COLOR));
        assert_ne!(off.image.pixel(200, 150), Some(SELECTION_COLOR));
    }

    #[test]
    fn one_widget_is_drawn_by_name() {
        let mut state = open_form();
        let request = Request::Widget(RenderWidgetArgs {
            name: "Button1".into(),
            max_size: None,
        });
        let picture = picture(&mut state, &[], &request);

        assert_eq!((picture.image.width(), picture.image.height()), (90, 28));
    }

    #[test]
    fn bad_requests_say_why() {
        let mut state = open_form();
        let mut backend = HeadlessBackend::new(Size { w: 1, h: 1 });
        let unknown = Request::Widget(RenderWidgetArgs {
            name: "Buton1".into(),
            max_size: None,
        });
        let error = draw(&mut state, &[], &unknown, &mut backend).unwrap_err();

        assert!(error.contains("Button1"), "{error}");

        let huge = Request::Form(RenderFormArgs {
            width: Some(100_000),
            ..form_args()
        });

        assert!(
            draw(&mut state, &[], &huge, &mut backend)
                .unwrap_err()
                .contains("width")
        );
    }

    #[test]
    fn the_reply_carries_the_png_and_the_size() {
        let mut state = open_form();
        let mut backend = HeadlessBackend::new(Size { w: 1, h: 1 });
        let reply = render(&mut state, &[], &Request::Form(form_args()), &mut backend).unwrap();
        let png = reply[PNG_KEY].as_str().unwrap();

        // Every PNG starts with the bytes 0x89 'P' 'N' 'G', which is `iVBORw0KGgo` in base64.
        assert!(png.starts_with("iVBORw0KGgo"), "{png}");
        assert_eq!(reply["width"], 320);
        assert_eq!(reply["form_height"], 200);
        assert!(reply.get("widgets").is_none());
    }

    #[test]
    fn nothing_can_be_drawn_without_a_form() {
        let mut engine: Engine<ChassisState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);
        let mut state = app::build(&mut engine);
        let mut backend = HeadlessBackend::new(Size { w: 1, h: 1 });
        let error = draw(&mut state, &[], &Request::Form(form_args()), &mut backend).unwrap_err();

        assert!(error.contains("no form is open"), "{error}");
    }
}
