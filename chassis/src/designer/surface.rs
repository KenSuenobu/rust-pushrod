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

//! # Design surface
//!
//! The Designer tab shows the open form exactly as it looks at run time, on a gray canvas with a
//! dotted grid, and its widgets do not react: a click selects a widget instead of pressing it.
//!
//! ```text
//!   Designer page
//!    ├── PathStrip         the breadcrumb of the selection, and "Esc selects the parent"
//!    └── CanvasView        gray, dotted grid every 8 px; scrolls with the wheel
//!         └── content
//!              ├── frame   the form's window: a black border and a title strip
//!              ├── layouts the layouts' outlines and tags, the springs, the insertion bar
//!              └── form    built from the resource file through the widget registry,
//!                          in Pushrod design mode
//! ```
//!
//! * **Built from the resource file.**  The form's widgets are created through the widget
//!   registry ([`app::registry`]) by Pushrod's form loader, the same way
//!   the generated application builds them, so the form looks exactly as at run time.
//! * **Shown on the extra-widgets canvas view.**  The canvas supplies the gray background, the
//!   dotted grid, and scrolling: the wheel scrolls, Shift+wheel scrolls sideways, and dragging
//!   with the middle button pans.  The form sits [`FORM_MARGIN`] pixels in from the canvas's
//!   upper left-hand corner, in a [`FormFrame`]: the window it opens in, with a light gray
//!   background, a black border, and a white title strip naming the form.
//! * **In Pushrod design mode.**  Design mode takes every input event meant for the form, so
//!   no widget reacts: a click selects instead of activating, and Pushrod's overlay draws the
//!   selection outline and its handles over the form.  Dragging moves and resizes widgets,
//!   following Pushrod's drawing mode ([`DesignMode::follow_drawing_mode`]); the
//!   [selection](super::selection) module writes each change back to the resource file.
//! * **Grid size and visibility.**  The grid starts at [`DEFAULT_GRID`] pixels.  **View ▸ Show
//!   Grid** hides or shows it, and **View ▸ Larger Grid** and **View ▸ Smaller Grid** step through
//!   [`GRID_SIZES`].  The status bar shows the size.  The frame draws the same dots across the
//!   form's body, lined up with the canvas's.  A dragged widget snaps to the grid's size, shown
//!   or not, and to its neighbors ([`design_mode`], and the [snap](super::snap) module).
//! * **Zoom.**  The surface is shown at 100% ([`ZOOM`]).  Pushrod cannot yet draw a widget tree
//!   scaled, so the canvas's Ctrl+wheel zoom is held at 100%, and the scroll offset it had
//!   before, to keep the form exact and in place.
//!
//! [`DesignSurface`] is the model, with no widgets, so it is tested on its own; [`build`] adds
//! the canvas, [`open`] builds a form on it, and [`show`] makes the canvas match the model.
//!
//! ```mermaid
//! flowchart LR
//!     file[Resource file] --> loader[Form loader and widget registry]
//!     loader --> form[The form's widgets]
//!     form --> canvas[Canvas content]
//!     form --> design[Pushrod design mode]
//!     design --> select[Clicks select]
//!     design --> overlay[Selection overlay]
//!     view[View menu] --> grid[Grid size and visibility]
//!     grid --> canvas
//! ```

use std::path::{Path, PathBuf};

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::Composite;
use pushrod::design::DesignMode;
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod::font::Font;
use pushrod::form::FormFile;
use pushrod::form::loader::{self, FormHandle};
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::layout::{ChildInfo, Layout, SizeHint};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::widget::{Widget, WidgetCore, WidgetId};
use pushrod_extra_widgets::canvas_view::{CanvasGrid, CanvasView, CanvasViewCallbacks, GRID_DOT};
use pushrod_widgets::container::Container;

use crate::app;
use crate::designer::breadcrumb::{self, STRIP_H};
use crate::designer::layouts::LayoutLayer;
use crate::designer::sample_data;
use crate::designer::structure::{self, TabOrderLayer};
use crate::workspace;

/// The grid size a form starts with, in pixels.
pub const DEFAULT_GRID: u32 = app::DEFAULT_GRID;

/// The grid sizes **Larger Grid** and **Smaller Grid** step through, in pixels, smallest first.
pub const GRID_SIZES: [u32; 5] = [4, 8, 12, 16, 24];

/// How far in from the canvas's upper left-hand corner the form sits, in pixels.
pub const FORM_MARGIN: i32 = 48;

/// The smallest area the canvas covers, in pixels, so the grid fills the editor around a small
/// form.
pub const MIN_CONTENT: Size = Size { w: 2400, h: 1600 };

/// The zoom factor the surface is shown at: 100%.
pub const ZOOM: f32 = 1.0;

/// The gray behind the form: the editor's color, as in the mockup.
pub const CANVAS_COLOR: Color = workspace::EDITOR_COLOR;

/// The height of the title strip above the form, in pixels, the line under it included.
pub const TITLE_H: u32 = 24;

/// The width of the frame's border, in pixels.
pub const FRAME_BORDER: u32 = 1;

/// The color behind the form, as in the mockup: the light gray of a dialog.
pub const FORM_BACKGROUND: Color = Color::RGB(235, 235, 235);

/// The color of the title strip, as in the mockup.
pub const TITLE_BACKGROUND: Color = Color::WHITE;

/// The frame's border, the line under the title, and the title.
pub const FRAME_INK: Color = Color::BLACK;

/// The size of the title's font, in points.
const TITLE_SIZE: u16 = 14;

/// The design surface's settings, and the form built on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignSurface {
    /// The grid's spacing, in pixels: one of [`GRID_SIZES`].
    grid: u32,
    /// `true` while the grid is shown.
    grid_visible: bool,
    /// The form built on the surface; `None` when no form is shown.
    form: Option<FormHandle>,
    /// The open project's folder, where sample-data files are read from.
    project_root: Option<PathBuf>,
    /// Why sample-data files of the form just built could not be read.
    sample_problems: Vec<String>,
    /// The language forms are shown in (**View ▸ Preview Language**); `None` for the string
    /// table's default text.
    language: Option<String>,
}

impl Default for DesignSurface {
    /// A surface with no form, and the grid shown at [`DEFAULT_GRID`] pixels.
    ///
    /// # Returns
    ///
    /// The surface.
    fn default() -> Self {
        Self {
            grid: DEFAULT_GRID,
            grid_visible: true,
            form: None,
            project_root: None,
            sample_problems: Vec::new(),
            language: None,
        }
    }
}

impl DesignSurface {
    /// Creates a surface with no form, and the grid shown at [`DEFAULT_GRID`] pixels.
    ///
    /// # Returns
    ///
    /// The surface.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the folder sample-data files are read from when a form is next built.
    ///
    /// # Arguments
    ///
    /// * `root` - The project folder; `None` when no project is open.
    pub fn set_project_root(&mut self, root: Option<PathBuf>) {
        self.project_root = root;
    }

    /// Returns the folder sample-data files are read from.
    ///
    /// # Returns
    ///
    /// The project folder, if one was set.
    pub fn project_root(&self) -> Option<&Path> {
        self.project_root.as_deref()
    }

    /// Returns why sample-data files of the form last built could not be read.
    ///
    /// # Returns
    ///
    /// One message per file; empty when all were read.
    pub fn sample_problems(&self) -> &[String] {
        &self.sample_problems
    }

    /// Returns the language forms are shown in, as **View ▸ Preview Language** chose it.
    ///
    /// # Returns
    ///
    /// The language's tag, such as `fr`; `None` for the string table's default text.
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// Sets the language forms are shown in when a form is next built.  A string with no
    /// translation into the language shows its default text.
    ///
    /// # Arguments
    ///
    /// * `language` - The language's tag; `None` for the string table's default text.
    pub fn set_language(&mut self, language: Option<String>) {
        self.language = language;
    }

    /// Goes back to the default text when the language shown is no longer one of the
    /// project's, as after the language is removed or another project is opened.
    ///
    /// # Arguments
    ///
    /// * `languages` - The project's languages.
    pub fn keep_language(&mut self, languages: &[String]) {
        if let Some(language) = &self.language
            && !languages.iter().any(|l| l.eq_ignore_ascii_case(language))
        {
            self.language = None;
        }
    }

    /// Returns the grid's spacing.
    ///
    /// # Returns
    ///
    /// The spacing in pixels, whether or not the grid is shown.
    pub fn grid(&self) -> u32 {
        self.grid
    }

    /// Returns whether the grid is shown.
    ///
    /// # Returns
    ///
    /// `true` if it is shown.
    pub fn grid_visible(&self) -> bool {
        self.grid_visible
    }

    /// Shows the grid if it is hidden, and hides it if it is shown, as **View ▸ Show Grid** does.
    ///
    /// # Returns
    ///
    /// `true` if the grid is now shown.
    pub fn toggle_grid(&mut self) -> bool {
        self.grid_visible = !self.grid_visible;
        self.grid_visible
    }

    /// Makes the grid the next size up in [`GRID_SIZES`], as **View ▸ Larger Grid** does.
    ///
    /// # Returns
    ///
    /// `true` if the size changed; `false` if it was already the largest.
    pub fn larger_grid(&mut self) -> bool {
        match GRID_SIZES.iter().find(|&&size| size > self.grid) {
            Some(&next) => {
                self.grid = next;
                true
            }
            None => false,
        }
    }

    /// Makes the grid the next size down in [`GRID_SIZES`], as **View ▸ Smaller Grid** does.
    ///
    /// # Returns
    ///
    /// `true` if the size changed; `false` if it was already the smallest.
    pub fn smaller_grid(&mut self) -> bool {
        match GRID_SIZES.iter().rev().find(|&&size| size < self.grid) {
            Some(&next) => {
                self.grid = next;
                true
            }
            None => false,
        }
    }

    /// Returns the grid the canvas draws.
    ///
    /// # Returns
    ///
    /// Dots every [`grid`](Self::grid) pixels, or no grid while it is hidden.
    pub fn canvas_grid(&self) -> CanvasGrid {
        if self.grid_visible {
            CanvasGrid::Dots { spacing: self.grid }
        } else {
            CanvasGrid::None
        }
    }

    /// Returns the form built on the surface.
    ///
    /// # Returns
    ///
    /// The form's handle, mapping its object numbers and names to widget IDs; `None` when no
    /// form is shown.
    pub fn form(&self) -> Option<&FormHandle> {
        self.form.as_ref()
    }

    /// Returns the form built on the surface, for recording a widget placed on it or taken off
    /// it (see the [placement](super::placement) module).
    ///
    /// # Returns
    ///
    /// The form's handle; `None` when no form is shown.
    pub fn form_mut(&mut self) -> Option<&mut FormHandle> {
        self.form.as_mut()
    }
}

/// Returns where the form sits on the canvas: inside its frame, under the title strip.
///
/// # Returns
///
/// The form's upper left-hand corner, in canvas content coordinates.
pub fn form_origin() -> Point {
    let border = FRAME_BORDER as i32;

    point(FORM_MARGIN + border, FORM_MARGIN + border + TITLE_H as i32)
}

/// Returns where the frame around a form sits on the canvas.
///
/// # Arguments
///
/// * `form` - The form's size.
///
/// # Returns
///
/// The frame's rectangle, in canvas content coordinates: [`FORM_MARGIN`] in from the corner,
/// and as large as the form plus the border and the title strip.
pub fn frame_bounds(form: Size) -> Rect {
    Rect::new(
        FORM_MARGIN,
        FORM_MARGIN,
        form.w + 2 * FRAME_BORDER,
        form.h + 2 * FRAME_BORDER + TITLE_H,
    )
}

/// Returns how large the canvas's content is for a form: the form in its frame with
/// [`FORM_MARGIN`] on every side, and never smaller than [`MIN_CONTENT`].
///
/// # Arguments
///
/// * `form` - The form's size; `None` when no form is shown.
///
/// # Returns
///
/// The content size, in pixels.
pub fn content_size(form: Option<Size>) -> Size {
    let margin = 2 * FORM_MARGIN as u32;
    let frame = form.map_or(size(0, 0), |form| {
        let bounds = frame_bounds(form);

        size(bounds.w, bounds.h)
    });

    size(
        (frame.w + margin).max(MIN_CONTENT.w),
        (frame.h + margin).max(MIN_CONTENT.h),
    )
}

/// The window a form opens in, drawn around the form on the design surface: a light gray
/// background behind the form with the surface's dotted grid across it, a black border, and a
/// white title strip with the form's name.  It is not part of the form, and is hidden while no
/// form is shown.
#[derive(Debug)]
pub struct FormFrame {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The title: the form's name.
    title: String,
    /// The grid's spacing in pixels, or `None` while the grid is hidden.
    grid: Option<u32>,
}

impl FormFrame {
    /// Creates a hidden frame with no title.
    ///
    /// # Returns
    ///
    /// The frame.
    pub fn new() -> Self {
        let mut frame = Self {
            core: WidgetCore::new(point(0, 0), size(0, 0)),
            title: String::new(),
            grid: None,
        };

        frame.set_hidden(true);
        frame
    }

    /// Returns the title.
    ///
    /// # Returns
    ///
    /// The form's name; empty until a form is shown.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Changes the title, and repaints the frame if it changed.
    ///
    /// # Arguments
    ///
    /// * `title` - The form's name.
    pub fn set_title(&mut self, title: &str) {
        if self.title != title {
            self.title = title.to_string();
            self.set_invalidated(true);
        }
    }

    /// Returns the grid drawn across the form's body.
    ///
    /// # Returns
    ///
    /// The spacing in pixels, or `None` while the grid is hidden.
    pub fn grid(&self) -> Option<u32> {
        self.grid
    }

    /// Changes the grid drawn across the form's body, and repaints the frame if it changed.
    ///
    /// # Arguments
    ///
    /// * `grid` - The spacing in pixels, or `None` to hide the grid.
    pub fn set_grid(&mut self, grid: Option<u32>) {
        if self.grid != grid {
            self.grid = grid;
            self.set_invalidated(true);
        }
    }
}

impl Default for FormFrame {
    /// Creates a hidden frame with no title.
    ///
    /// # Returns
    ///
    /// The frame.
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for FormFrame {
    /// Returns the frame's core state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the frame's core state for changing.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws the background, the grid's dots across it (lined up with the canvas's, since the
    /// frame sits on the canvas's content), the white title strip with the title centered in
    /// it, the line under the strip, and the border.  Flat, as Pushrod draws everything: no shadow, gradient, or rounding.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the frame.
    fn paint(&self, p: &mut dyn Painter) {
        let extent = self.get_size();
        let border = FRAME_BORDER as i32;
        let strip = TITLE_H.saturating_sub(1);
        let style = TextStyle::new(
            Font::default().with_size(TITLE_SIZE),
            FRAME_INK,
            TextJustify::Center,
        );
        let line = p.line_height(&style).min(strip);

        paint::fill(p, FORM_BACKGROUND);

        if let Some(spacing) = self.grid.filter(|&spacing| spacing > 0) {
            let origin = self.get_origin();
            let step = spacing as i32;
            // The first canvas grid mark at or after the frame's edge.
            let first = |at: i32| (step - at.rem_euclid(step)) % step;

            for y in (first(origin.y)..extent.h as i32).step_by(spacing as usize) {
                for x in (first(origin.x)..extent.w as i32).step_by(spacing as usize) {
                    p.fill_rect(Rect::new(x, y, 1, 1), GRID_DOT);
                }
            }
        }

        p.fill_rect(
            Rect::new(0, 0, extent.w, (border as u32) + strip),
            TITLE_BACKGROUND,
        );
        paint::border(p, extent, FRAME_INK, FRAME_BORDER as u8);
        paint::text(
            p,
            Rect::new(
                border,
                border + ((strip - line) / 2) as i32,
                extent.w.saturating_sub(2 * FRAME_BORDER),
                line,
            ),
            &style,
            FRAME_INK,
            &self.title,
            Truncate::End,
        );
        p.fill_rect(
            Rect::new(
                border,
                border + strip as i32,
                extent.w.saturating_sub(2 * FRAME_BORDER),
                1,
            ),
            FRAME_INK,
        );
    }
}

/// Makes the whole surface of a layer transparent, so what is beneath shows through the pixels
/// it leaves unpainted.  A layer that draws only its marks calls this first: a widget's texture
/// is not cleared before it paints, so without it the rest shows whatever the memory held.
///
/// # Arguments
///
/// * `p` - The painter, targeting the layer.
pub(crate) fn clear_layer(p: &mut dyn Painter) {
    paint::fill(p, Color::RGBA(0, 0, 0, 0));
}

/// The IDs of the design surface's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceIds {
    /// The canvas view filling the Designer page.
    pub canvas: WidgetId,
    /// The canvas's content, which the form is built into.
    pub content: WidgetId,
    /// The frame drawn around the form, under it.
    pub frame: WidgetId,
    /// The layer Tab Order mode draws its numbers on, over the form; hidden while the mode is
    /// off (see the [`structure`] module).
    pub tab_order: WidgetId,
    /// The layer beneath the form that shows its layouts (see the
    /// [`layouts`](super::layouts) module).
    pub layouts: WidgetId,
    /// The strip above the canvas that holds the breadcrumb (see the
    /// [`breadcrumb`] module).
    pub strip: WidgetId,
    /// The breadcrumb bar of the selection.
    pub breadcrumb: WidgetId,
}

/// The Designer page's layout: the breadcrumb strip across the top, [`STRIP_H`] pixels high,
/// and the canvas filling the rest.
#[derive(Debug)]
pub struct SurfaceLayout;

impl Layout for SurfaceLayout {
    /// Measures the page: whatever size it is given.
    ///
    /// # Arguments
    ///
    /// * `_children` - The visible children.
    /// * `available` - The page's size.
    ///
    /// # Returns
    ///
    /// A size hint that takes the available size.
    fn measure(&self, _children: &[ChildInfo], available: Size) -> SizeHint {
        SizeHint::new(size(0, 0), available, size(u32::MAX, u32::MAX))
    }

    /// Gives the canvas, the first child, the page below the strip, and the strip, the second,
    /// the top of the page.
    ///
    /// # Arguments
    ///
    /// * `children` - The canvas, then the strip.
    /// * `bounds` - The page's area.
    ///
    /// # Returns
    ///
    /// One rectangle per child.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        let strip = STRIP_H.min(bounds.h);
        let below = Rect::new(
            bounds.x,
            bounds.y + strip as i32,
            bounds.w,
            bounds.h - strip,
        );
        let top = Rect::new(bounds.x, bounds.y, bounds.w, strip);

        children
            .iter()
            .enumerate()
            .map(|(at, _)| if at == 0 { below } else { top })
            .collect()
    }
}

/// Adds the design surface to the Designer page: the breadcrumb strip across the top, and a
/// gray canvas with the dotted grid of a new [`DesignSurface`] filling the rest, holding its
/// zoom at [`ZOOM`].
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `page` - The Designer page.
///
/// # Returns
///
/// The surface's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>, page: WidgetId) -> SurfaceIds {
    let extent = engine
        .widgets()
        .get(page)
        .map_or(size(0, 0), |p| p.get_size());

    if let Some(page) = engine.widgets().get_mut(page) {
        page.set_layout(Box::new(SurfaceLayout));
    }

    let mut canvas = CanvasView::new(content_size(None))
        .grid(DesignSurface::new().canvas_grid())
        .zoom(ZOOM)
        .size(extent.w, extent.h);

    canvas.set_color(CANVAS_COLOR);

    let canvas = engine.add_child_widget(page, canvas);
    let (strip, breadcrumb) = breadcrumb::build(engine, page);
    let content = content_of(engine.widgets(), canvas).unwrap_or(canvas);
    // Added first, so every form built later is drawn over it.
    let frame = engine.add_child_widget(content, FormFrame::new());
    // Over the frame and beneath the form, which shows it through its empty space.
    let layouts = engine.add_child_widget(content, LayoutLayer::new());
    // Hidden until Tab Order mode raises it over the form.
    let tab_order = engine.add_child_widget(content, TabOrderLayer::new());

    // The canvas's own overlay draws its items' handles over the whole view, and would take
    // the presses meant for the form.  The form is not a canvas item (the canvas would take its
    // buttons' default and cancel behaviors away, changing their look), so the overlay has
    // nothing to draw; Pushrod's design overlay draws the form's selection instead.
    let overlay = engine
        .widgets()
        .get_as::<CanvasView>(canvas)
        .and_then(|view| view.part_list().get("overlay"));

    if let Some(overlay) = overlay.and_then(|id| engine.widgets().get_mut(id)) {
        overlay.set_hidden(true);
    }

    // Pushrod cannot draw a widget tree scaled, so Ctrl+wheel must not zoom the form's frame
    // away from its widgets.  Zooming moves the offset around the pointer, and zooming back
    // moves it around the viewport's center, so the offset last seen at 100% is put back too.
    let mut offset_at_zoom = point(0, 0);

    engine.on_view_change(canvas, move |_state, ui, canvas, zoom, offset| {
        if zoom == ZOOM {
            offset_at_zoom = offset;
        } else if let Some(view) = ui.widgets().get_as_mut::<CanvasView>(canvas) {
            view.set_zoom(ZOOM);
            view.scroll_to(offset_at_zoom);
        }
    });

    SurfaceIds {
        canvas,
        content,
        frame,
        tab_order,
        layouts,
        strip,
        breadcrumb,
    }
}

/// Returns the widget a canvas's content is placed in.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `canvas` - The canvas view.
///
/// # Returns
///
/// The content of the canvas's container, or `None` if the canvas has no container yet.
fn content_of(cache: &WidgetCache, canvas: WidgetId) -> Option<WidgetId> {
    let container = cache
        .get_as::<CanvasView>(canvas)?
        .part_list()
        .get("container")?;

    cache.get_as::<Container>(container).map(Container::content)
}

/// Shows a form on the surface: takes the form shown before off it, then builds the new one
/// from the resource file through the widget registry, places it in its frame
/// ([`form_origin`]), marks its group boxes, frames, and panels as containers
/// ([`structure::mark_containers`]), sizes the frame and the canvas for it, and turns Pushrod
/// design mode on for it.  Strings show in the surface's [language](DesignSurface::language).
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The surface's widgets.
/// * `surface` - The surface; it remembers the form built.
/// * `file` - The resource file; `None` when no project is open.
/// * `form` - The form's name; `None` to show no form.
///
/// # Returns
///
/// `true` if a form is now shown; `false` if there is no file or no form to show, or the
/// resource file does not hold the form.
///
/// # Errors
///
/// The form loader's error if the form cannot be built (a widget type that is not registered,
/// or a property that is wrong).  The surface is then empty.
pub fn open(
    cache: &mut WidgetCache,
    ids: &SurfaceIds,
    surface: &mut DesignSurface,
    file: Option<&FormFile>,
    form: Option<&str>,
) -> Result<bool> {
    close(cache, ids, surface);

    let (Some(file), Some(name)) = (file, form) else {
        return Ok(false);
    };

    if file.form(name).is_none() {
        return Ok(false);
    }

    // The form shows the strings in the previewed language; the file itself is unchanged.
    let localized = surface.language.as_deref().map(|l| file.localized(l));
    let file = localized.as_ref().unwrap_or(file);
    let handle = loader::load(cache, &app::registry_for(file), ids.content, file, name)?;
    let root = handle.root();
    let extent = cache.get(root).map(|w| w.get_size());

    if let Some(widget) = cache.get_mut(root) {
        widget.set_origin(form_origin());
    }

    if let Some(frame) = cache.get_as_mut::<FormFrame>(ids.frame) {
        frame.set_title(name);
        frame.set_grid(frame_grid(surface));
    }

    structure::mark_containers(cache, file, &handle);
    surface.sample_problems = match surface.project_root() {
        Some(folder) => sample_data::fill_form(cache, file, &handle, folder),
        None => Vec::new(),
    };
    surface.form = Some(handle);
    fit(cache, ids, surface);

    if extent.is_some()
        && let Some(frame) = cache.get_mut(ids.frame)
    {
        frame.set_hidden(false);
    }

    cache.set_design_mode(Some(design_mode(root, surface)))?;
    Ok(true)
}

/// Returns the design mode settings for a form on the surface: moving and resizing follow
/// Pushrod's drawing mode (live, or an outline), and a moved widget snaps to its neighbors
/// and to the surface's grid (see the [`snap`](super::snap) module).
///
/// # Arguments
///
/// * `root` - The form's root widget.
/// * `surface` - The surface, for its grid.
///
/// # Returns
///
/// The settings.
pub fn design_mode(root: WidgetId, surface: &DesignSurface) -> DesignMode {
    DesignMode::new(root)
        .follow_drawing_mode()
        .with_snap_distance(super::snap::SNAP_DISTANCE)
        .with_grid(surface.grid)
}

/// Fits the frame and the canvas to the form's size, after the form is built or resized.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The surface's widgets.
/// * `surface` - The surface; nothing changes when it shows no form.
pub fn fit(cache: &mut WidgetCache, ids: &SurfaceIds, surface: &DesignSurface) {
    let Some(extent) = surface
        .form
        .as_ref()
        .and_then(|form| cache.get(form.root()))
        .map(|root| root.get_size())
    else {
        return;
    };

    if let Some(canvas) = cache.get_as_mut::<CanvasView>(ids.canvas)
        && canvas.content_size() != content_size(Some(extent))
    {
        canvas.set_content_size(content_size(Some(extent)));
    }

    if let Some(frame) = cache.get_as_mut::<FormFrame>(ids.frame) {
        let bounds = frame_bounds(extent);

        if frame.get_origin() != point(bounds.x, bounds.y) {
            frame.set_origin(point(bounds.x, bounds.y));
        }

        if frame.get_size() != size(bounds.w, bounds.h) {
            frame.set_size(size(bounds.w, bounds.h));
        }
    }
}

/// Takes the shown form off the surface: turns design mode off, removes the form's widgets, and
/// hides its frame and the Tab Order layer, which ends Tab Order mode.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The surface's widgets.
/// * `surface` - The surface.
pub fn close(cache: &mut WidgetCache, ids: &SurfaceIds, surface: &mut DesignSurface) {
    if let Some(frame) = cache.get_mut(ids.frame)
        && !frame.is_hidden()
    {
        frame.set_hidden(true);
    }

    if let Some(layer) = cache.get_mut(ids.tab_order)
        && !layer.is_hidden()
    {
        layer.set_hidden(true);
    }

    let Some(handle) = surface.form.take() else {
        return;
    };

    // Turning design mode off cannot fail.
    let _ = cache.set_design_mode(None);
    // A form already gone is simply gone.
    let _ = cache.remove(handle.root());

    if let Some(canvas) = cache.get_as_mut::<CanvasView>(ids.canvas) {
        canvas.set_content_size(content_size(None));
    }
}

/// Makes the canvas and the form's frame match the model: draws the grid at its size, or none
/// while it is hidden.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The surface's widgets.
/// * `surface` - The surface.
pub fn show(cache: &mut WidgetCache, ids: &SurfaceIds, surface: &DesignSurface) {
    let grid = surface.canvas_grid();

    if let Some(canvas) = cache.get_as_mut::<CanvasView>(ids.canvas)
        && canvas.get_grid() != grid
    {
        canvas.set_grid(grid);
    }

    if let Some(frame) = cache.get_as_mut::<FormFrame>(ids.frame) {
        frame.set_grid(frame_grid(surface));
    }

    // A moved widget snaps to the grid's new size; the selection is kept.
    if let Some(root) = surface.form.as_ref().map(|form| form.root())
        && cache.design_mode().is_some_and(|mode| mode.root() == root)
    {
        let _ = cache.set_design_mode(Some(design_mode(root, surface)));
    }
}

/// Returns the grid the form's frame draws across the form's body.
///
/// # Arguments
///
/// * `surface` - The surface.
///
/// # Returns
///
/// The spacing in pixels, or `None` while the grid is hidden.
fn frame_grid(surface: &DesignSurface) -> Option<u32> {
    surface.grid_visible.then_some(surface.grid)
}
