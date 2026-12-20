//! Image viewer: pictures from the resource file, by ID, in a scrollable container.  The form
//! `Main` has a **Previous** button, a **Next** button, and a caption label; the picture is
//! below, in a [`Container`] that scrolls when the picture
//! is larger than its viewport.
//!
//! The form is in `image-viewer.prsc`, designed in Chassis, together with the pictures and their
//! captions.  The handlers are in `src/forms/main.rs`, and Chassis generates `src/generated/`
//! from both.
//!
//! * [`app`] loads the form, builds the container, and wires the handlers and the **P** and **N**
//!   keys; [`AppState`] holds what is shown.
//! * [`step`] and [`caption_text`] are the plain functions the handlers use, so they are tested
//!   without a window.
//! * [`show_next`] and [`show_previous`] are what the buttons and the keys do.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod app;

pub use app::{AppState, Picture, VIEWPORT_H, VIEWPORT_W, WINDOW_H, WINDOW_W};

use pushrod::cache::WidgetCache;
use pushrod::engine::Ui;
use pushrod::geometry::point;
use pushrod_widgets::container::Container;
use pushrod_widgets::image_widget::ImageWidget;
use pushrod_widgets::text::Text;

/// Returns the index of the picture a step away, going round at either end.
///
/// # Arguments
///
/// * `current` - The index of the picture shown.
/// * `total` - How many pictures there are.
/// * `forward` - `true` for the next picture, `false` for the previous one.
///
/// # Returns
///
/// The new index, from `0` to `total - 1`; `0` when there are no pictures.
pub fn step(current: usize, total: usize, forward: bool) -> usize {
    if total == 0 {
        return 0;
    }

    if forward {
        (current + 1) % total
    } else {
        (current + total - 1) % total
    }
}

/// Returns the text of the caption label.
///
/// # Arguments
///
/// * `title` - The picture's caption string.
/// * `index` - The index of the picture shown, from `0`.
/// * `total` - How many pictures there are.
///
/// # Returns
///
/// The title and the place in the set, such as `Hills at sunrise  (1 of 3)`.
pub fn caption_text(title: &str, index: usize, total: usize) -> String {
    format!("{title}  ({} of {total})", index + 1)
}

/// Shows the picture at an index: the image widget takes its key and size, the container its
/// content size and a scroll position of the upper left-hand corner, and the label its caption.
///
/// # Arguments
///
/// * `state` - The application state, which records the new index.
/// * `widgets` - The widget cache of the window.
/// * `index` - The picture to show; one that does not exist is ignored.
pub fn show(state: &mut AppState, widgets: &mut WidgetCache, index: usize) {
    let Some(picture) = state.pictures.get(index) else {
        return;
    };
    let (key, caption, extent) = (
        picture.key.clone(),
        caption_text(&picture.caption, index, state.pictures.len()),
        picture.size,
    );

    state.current = index;

    if let Some(image) = widgets.get_as_mut::<ImageWidget>(state.image) {
        image.set_path(key);
        pushrod::widget::Widget::set_size(image, extent);
    }

    if let Some(container) = widgets.get_as_mut::<Container>(state.container) {
        container.set_content_size(extent);
        container.scroll_to(point(0, 0));
    }

    if let Some(label) = widgets.get_as_mut::<Text>(state.caption) {
        label.set_text(caption);
    }
}

/// Shows the next picture, going round from the last to the first.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle the handlers are given.
pub fn show_next(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let index = step(state.current, state.pictures.len(), true);

    show(state, ui.widgets(), index);
}

/// Shows the previous picture, going round from the first to the last.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The handle the handlers are given.
pub fn show_previous(state: &mut AppState, ui: &mut Ui<'_, AppState>) {
    let index = step(state.current, state.pictures.len(), false);

    show(state, ui.widgets(), index);
}
