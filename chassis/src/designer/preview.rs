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

//! # Form preview
//!
//! **Form ▸ Preview** (**Ctrl+R**, Cmd+R on macOS) opens the open form in a window of its own,
//! with live widgets: buttons press, fields take text, and the Tab key moves the focus in the
//! form's tab order.  The form's handlers don't run, so a form can be tried without building
//! the project.  Closing the preview window returns to the designer.
//!
//! ```mermaid
//! flowchart LR
//!     key[Ctrl+R] --> build[build: load the form into a new engine]
//!     file[Resource file, as edited] --> build
//!     build --> window[Preview window, a dialog of Chassis]
//!     window --> live[Live widgets, no handlers]
//!     window --> resize[Resizing moves anchored widgets]
//!     window -->|closed| designer[Back to the designer]
//! ```
//!
//! * **Built like the running form.**  The form is loaded by Pushrod's form loader with every
//!   Pushrod widget registered ([`app::registry`]), into a window of the form's size, and a
//!   form with no color of its own gets the light gray it is designed on, as in the generated
//!   `main.rs`.  The handlers are not wired, so no event reaches the project's code.
//! * **Sample data.**  List and table views fill from their sample-data files, as on the design
//!   surface ([`sample_data`]).
//! * **Resizable.**  The preview window can be resized.  The form fills it, so its widgets
//!   follow their anchors and layouts as the window grows and shrinks.
//! * **A dialog of Chassis.**  While the preview is open the Chassis window takes no input, and
//!   the preview closes with it.
//! * **The form as it is now.**  Unsaved changes are previewed; nothing is saved first.
//!
//! In a browser there is one window, so [`open_in_page`] shows the same live form in a dialog
//! over the designer instead, for **Preview** and for **Try It**, which takes the place of **Run**
//! ([`web`]):
//!
//! ```text
//!   Panel (modal, drawn flat, as every Pushrod dialog)
//!    ├── title     Text        "Try It: ContactDialog"
//!    ├── view      Container   the live form; it scrolls when the form is larger than the page
//!    ├── note      Text        that handlers don't run
//!    └── close     Button      Close    (Escape)
//! ```

use std::path::Path;

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::form::FormFile;
use pushrod::form::loader::{self, FormHandle};
use pushrod::geometry::{Size, point, size};
use pushrod::input::Key;
use pushrod::layout::{Anchors, LayoutParams};
use pushrod::paint::TextJustify;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod::window::{WindowId, WindowOptions};
use pushrod_widgets::alert::{ALERT_COLOR, MESSAGE_COLOR};
use pushrod_widgets::button::Button;
use pushrod_widgets::container::Container;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::separator::Separator;
use pushrod_widgets::text::Text;

use crate::app::{self, ChassisState};
use crate::designer::sample_data;
use crate::designer::surface::FORM_BACKGROUND;
use crate::name_prompt::add_behavior;
use crate::web;

/// The key that, with the command modifier (Ctrl, or Cmd on macOS), opens the preview.
pub const PREVIEW_KEY: Key = Key::Char('r');

/// The frame rate the preview window runs at, as the generated application does.
pub const PREVIEW_FPS: u32 = 30;

/// The edges the form keeps to the preview window, so it fills the window as it is resized.
pub const FILL_WINDOW: Anchors = Anchors::LEFT
    .union(Anchors::RIGHT)
    .union(Anchors::TOP)
    .union(Anchors::BOTTOM);

/// What the dialog of [`open_in_page`] says below the form.
pub const PAGE_NOTE: &str = "Handlers run once the project is built";

/// The height of the in-page dialog's title strip, in pixels.
const TITLE_H: u32 = 26;

/// The height of the strip with the note and **Close**, in pixels.
const FOOTER_H: u32 = 40;

/// The space left around the in-page dialog, at least, in pixels.
const PAGE_MARGIN: u32 = 20;

/// The least width of the in-page dialog, which its note and **Close** need, in pixels.
const PAGE_MIN_W: u32 = 380;

/// The size of **Close**, in pixels.
const CLOSE_BUTTON: (u32, u32) = (80, 26);

/// A form loaded into an engine of its own, ready to open as the preview window.
#[derive(Debug)]
pub struct Preview {
    /// The preview window's engine, holding the form's widgets and no handlers.
    pub engine: Engine<ChassisState>,
    /// How the window opens: titled [`title`], the form's size, resizable.
    pub options: WindowOptions,
    /// The form's widgets in the preview engine.
    pub form: FormHandle,
}

/// Returns the title of the preview window of a form.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// The title, such as `Preview: ContactDialog`.
pub fn title(form: &str) -> String {
    format!("Preview: {form}")
}

/// Returns the status bar's message while a form is previewed.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// The message, saying that handlers don't run.
pub fn message(form: &str) -> String {
    format!("Previewing {form}: handlers don't run; close the preview to return")
}

/// Returns the size a form's window opens at: its root's stored size, as the generated
/// application uses.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form's name.
///
/// # Returns
///
/// The size, at least 1 by 1; 1 by 1 when the file holds no such form.
pub fn form_size(file: &FormFile, form: &str) -> Size {
    file.form(form)
        .and_then(|entry| file.objects.get(entry.root as usize))
        .map_or(Size { w: 1, h: 1 }, |root| Size {
            w: root.width.max(1),
            h: root.height.max(1),
        })
}

/// Loads a form into a new engine, as the running application would, without its handlers.
///
/// # Arguments
///
/// * `file` - The resource file, as edited.
/// * `form` - The form's name.
/// * `project_root` - The project folder, where sample-data files are read from; `None` to
///   fill no sample data.
///
/// # Returns
///
/// The preview, ready for [`App::open_window`](pushrod::window::App::open_window), and the
/// sample-data problems (empty when every file was read).
///
/// # Errors
///
/// The form loader's error if the file holds no such form, a widget type is not registered,
/// or a property is wrong.
pub fn build(
    file: &FormFile,
    form: &str,
    project_root: Option<&Path>,
) -> Result<(Preview, Vec<String>)> {
    let extent = form_size(file, form);
    let mut engine: Engine<ChassisState> = Engine::new(extent, PREVIEW_FPS);

    *engine.widget_registry() = app::registry_for(file);

    let handle = engine.load_form(file, form)?;

    if let Some(widget) = engine.widgets().get_mut(handle.root())
        && widget.anchors().is_empty()
    {
        widget.set_anchors(FILL_WINDOW);
    }

    let problems = make_live(engine.widgets(), file, &handle, project_root);
    let mut options = WindowOptions::new(title(form), extent);

    options.resizable = true;

    Ok((
        Preview {
            engine,
            options,
            form: handle,
        },
        problems,
    ))
}

/// Finishes a loaded form for trying it: puts it in the corner of what holds it, colors it, and
/// fills its sample data.
///
/// # Arguments
///
/// * `cache` - The widgets the form was loaded into.
/// * `file` - The resource file.
/// * `form` - The loaded form.
/// * `project_root` - The project folder, where sample-data files are read from; `None` to
///   fill no sample data.
///
/// # Returns
///
/// The sample-data problems; empty when every file was read.
fn make_live(
    cache: &mut WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    project_root: Option<&Path>,
) -> Vec<String> {
    if let Some(widget) = cache.get_mut(form.root()) {
        widget.set_origin(point(0, 0));

        // A form with no color of its own gets the light gray it is designed on.
        if widget.get_color().a == 0 {
            widget.set_color(FORM_BACKGROUND);
        }
    }

    project_root.map_or_else(Vec::new, |folder| {
        sample_data::fill_form(cache, file, form, folder)
    })
}

/// Runs **Preview**: opens the open form in a preview window, a dialog of the callback's
/// window, with its strings in the language previewed in the designer (**View ▸ Preview
/// Language**).  The status bar says that handlers don't run, or why the form can't be previewed.
///
/// # Arguments
///
/// * `state` - The application state; nothing happens when no form is open.
/// * `ui` - The callback's `Ui` handle.
///
/// # Returns
///
/// The preview window's ID, or `None` if no form is open or it could not be built.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> Option<WindowId> {
    let name = state.status.form.as_ref()?.name.clone();
    let file = state.resources.as_ref()?;
    let root = state.project.as_ref().map(|project| project.root());
    // The preview shows the strings in the language the designer shows them in.
    let localized = state.designer.language().map(|l| file.localized(l));
    let file = localized.as_ref().unwrap_or(file);

    let id = match build(file, &name, root) {
        Ok((preview, problems)) => {
            let options = preview.options.with_parent(ui.window());

            state.message = problems.first().cloned().unwrap_or_else(|| message(&name));
            Some(ui.app().open_window(preview.engine, options))
        }
        Err(error) => {
            state.message = format!("Preview {name}: {error}");
            None
        }
    };

    app::refresh_status(ui.widgets(), state);
    id
}

/// The widgets of the dialog [`open_in_page`] opens.
#[derive(Debug, Clone)]
pub struct InPage {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The **Close** button.
    pub close: WidgetId,
    /// The live form.
    pub form: FormHandle,
}

/// Returns the title of the dialog a form is tried in.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// The title, such as `Try It: ContactDialog`.
pub fn page_title(form: &str) -> String {
    format!("{}: {form}", web::TRY_IT)
}

/// Builds the dialog a form is tried in, centered in the window.
///
/// # Arguments
///
/// * `cache` - The window's widgets.
/// * `file` - The resource file, as edited.
/// * `form` - The form's name.
/// * `project_root` - The project folder, for sample data; `None` for none.
///
/// # Returns
///
/// The dialog, and the sample-data problems.
///
/// # Errors
///
/// The form loader's error, as [`build`]'s; nothing is left in the window then.
fn build_in_page(
    cache: &mut WidgetCache,
    file: &FormFile,
    form: &str,
    project_root: Option<&Path>,
) -> Result<(InPage, Vec<String>)> {
    let window = cache
        .get(ROOT_WIDGET_ID)
        .map_or_else(app::window_size, |root| root.get_size());
    let extent = form_size(file, form);
    // The border, and the window's edge, stay clear of the form.
    let view = size(
        extent.w.min(window.w.saturating_sub(2 * PAGE_MARGIN)),
        extent.h.min(
            window
                .h
                .saturating_sub(2 * PAGE_MARGIN + TITLE_H + FOOTER_H),
        ),
    );
    let (width, height) = (view.w.max(PAGE_MIN_W) + 2, view.h + TITLE_H + FOOTER_H);
    let mut panel = Panel::new()
        .at(
            (window.w.saturating_sub(width) / 2) as i32,
            (window.h.saturating_sub(height) / 2) as i32,
        )
        .size(width, height);

    panel.set_color(ALERT_COLOR);
    panel.set_hidden(true);
    panel.set_layout_params(LayoutParams {
        stretch: app::FLOATING,
        ..LayoutParams::default()
    });

    let root = cache.add(Box::new(panel));
    let mut title = Text::new(page_title(form))
        .justify(TextJustify::Center)
        .at(1, 1)
        .size(width - 2, TITLE_H - 2);

    title.set_color(Color::WHITE);
    cache.add_child(root, Box::new(title));

    for y in [TITLE_H - 1, height - FOOTER_H] {
        cache.add_child(
            root,
            Box::new(
                Separator::horizontal(width)
                    .at(0, y as i32)
                    .line_color(Color::BLACK),
            ),
        );
    }

    let container = cache.add_child(
        root,
        Box::new(Container::new(
            point(((width - view.w) / 2) as i32, TITLE_H as i32),
            view,
            extent,
        )),
    );
    let content = cache
        .get_as::<Container>(container)
        .map_or(container, Container::content);
    let handle = match loader::load(cache, &app::registry_for(file), content, file, form) {
        Ok(handle) => handle,
        Err(error) => {
            let _ = cache.remove(root);
            return Err(error);
        }
    };
    let problems = make_live(cache, file, &handle, project_root);
    let footer = (height - FOOTER_H) as i32;
    let button_x = (width - CLOSE_BUTTON.0 - 8) as i32;
    let mut note = Text::new(PAGE_NOTE)
        .font_color(MESSAGE_COLOR)
        .at(8, footer + 9)
        .size(button_x as u32 - 16, 20);

    note.set_color(ALERT_COLOR);
    cache.add_child(root, Box::new(note));

    let close = cache.add_child(
        root,
        Box::new(
            Button::new("Close")
                .at(button_x, footer + 7)
                .size(CLOSE_BUTTON.0, CLOSE_BUTTON.1),
        ),
    );

    add_behavior(
        cache,
        close,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    Ok((
        InPage {
            root,
            close,
            form: handle,
        },
        problems,
    ))
}

/// Runs **Try It**, and **Preview** in a browser: shows the open form, with live widgets and no
/// handlers, in a dialog over the designer, as a page has one window.  It closes with **Close**,
/// Escape, or a button of the form that closes a dialog, and is then taken out of the window.
///
/// # Arguments
///
/// * `state` - The application state; nothing happens when no form is open.
/// * `ui` - The callback's `Ui` handle.
///
/// # Returns
///
/// The dialog's widgets, or `None` if no form is open or it could not be built, in which case the
/// status bar says why.
pub fn open_in_page(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> Option<InPage> {
    let name = state.status.form.as_ref()?.name.clone();
    let file = state.resources.as_ref()?;
    let root = state.project.as_ref().map(|project| project.root());
    // The strings are in the language the designer shows them in.
    let localized = state.designer.language().map(|l| file.localized(l));
    let file = localized.as_ref().unwrap_or(file);

    let page = match build_in_page(ui.widgets(), file, &name, root) {
        Ok((page, problems)) => {
            state.message = problems.first().cloned().unwrap_or_default();
            Some(page)
        }
        Err(error) => {
            state.message = format!("{}: {error}", page_title(&name));
            None
        }
    };

    if let Some(root) = page.as_ref().map(|page| page.root) {
        let _ = ui.open_modal(root, move |_: &mut ChassisState, ui, _| {
            let _ = ui.widgets().remove(root);
        });
    }

    app::refresh_status(ui.widgets(), state);
    page
}
