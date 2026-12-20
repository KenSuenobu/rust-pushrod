//! Loads the `Main` form, builds the scrollable container, and holds the application's state.

use crate::generated::{self, ids};
use pushrod::action::{Action, Shortcut};
use pushrod::engine::Engine;
use pushrod::error::{Error, Result};
use pushrod::form::FormFile;
use pushrod::geometry::{Size, point, size};
use pushrod::input::{Key, Modifiers};
use pushrod::resource::{ImageId, Resources, StringId};
use pushrod::widget::WidgetId;
use pushrod_widgets::container::Container;
use pushrod_widgets::image_widget::ImageWidget;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../image-viewer.prsc");

/// The window's width, the form's width.
pub const WINDOW_W: u32 = 660;
/// The window's height, the form's height.
pub const WINDOW_H: u32 = 412;
/// The width of the scrollable viewport, inside its one pixel border.
pub const VIEWPORT_W: u32 = 623;
/// The height of the scrollable viewport, inside its one pixel border.
pub const VIEWPORT_H: u32 = 313;

/// The pictures in the order they are shown, each with the string that captions it.
pub const PICTURES: [(ImageId, StringId); 3] = [
    (ids::images::HILLS, ids::strings::CAPTION_HILLS),
    (ids::images::STREET, ids::strings::CAPTION_STREET),
    (ids::images::HARBOR, ids::strings::CAPTION_HARBOR),
];

/// One picture, looked up in the resource file by ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The key the image is cached under; an image widget takes it as its path.
    pub key: String,
    /// The caption, from its string resource.
    pub caption: String,
    /// The picture's size in pixels.
    pub size: Size,
}

/// The application's state, passed to every handler.
#[derive(Debug, Default)]
pub struct AppState {
    /// The pictures, in order.
    pub pictures: Vec<Picture>,
    /// The index of the picture shown.
    pub current: usize,
    /// The label that shows the caption.
    pub caption: WidgetId,
    /// The scrollable container.
    pub container: WidgetId,
    /// The image widget inside the container.
    pub image: WidgetId,
    /// The Previous button.
    pub previous: WidgetId,
    /// The Next button.
    pub next: WidgetId,
}

/// Looks up each picture and its caption by ID.
///
/// # Arguments
///
/// * `resources` - The loaded resources.
///
/// # Returns
///
/// The pictures in [`PICTURES`] order.
///
/// # Errors
///
/// Returns an error naming the resource the file lacks.
pub fn load_pictures(resources: &Resources) -> Result<Vec<Picture>> {
    PICTURES
        .iter()
        .map(|(image, caption)| {
            let handle = resources.image(*image).ok_or_else(|| {
                Error::form_file("image-viewer.prsc", format!("no image {}", image.get()))
            })?;
            let caption = resources.string(*caption).ok_or_else(|| {
                Error::form_file("image-viewer.prsc", format!("no string {}", caption.get()))
            })?;
            let extent = pushrod::image_data::size(handle.key()).ok_or_else(|| {
                Error::form_file(
                    "image-viewer.prsc",
                    format!("image {} is not a PNG", image.get()),
                )
            })?;

            Ok(Picture {
                key: handle.key().to_string(),
                caption: caption.to_string(),
                size: extent,
            })
        })
        .collect()
}

/// Creates the engine, loads the `Main` form, puts the scrollable container in its viewport,
/// wires the handlers, and binds the **P** (previous) and **N** (next) keys.
///
/// # Returns
///
/// The engine and the state, ready to run or to drive with `Engine::dispatch`.
///
/// # Errors
///
/// Returns the error of loading the resource file or the form.
pub fn build() -> Result<(Engine<AppState>, AppState)> {
    let file = FormFile::from_bytes(RESOURCES)
        .map_err(|e| Error::form_file("image-viewer.prsc", e.to_string()))?;
    let mut engine: Engine<AppState> = Engine::new(size(WINDOW_W, WINDOW_H), 30);

    pushrod_widgets::register(engine.widget_registry());
    engine.set_resources(Resources::from_bytes(RESOURCES)?);

    let form = engine.load_form(&file, "Main")?;
    let pictures = load_pictures(engine.resources())?;
    let first = pictures.first().cloned().ok_or_else(|| {
        Error::form_file("image-viewer.prsc", "the file has no pictures".to_string())
    })?;
    let viewport = form.widget(ids::main::VIEWPORT).unwrap_or_default();

    // The container is built in code, inside the viewport's one pixel border.
    let container = engine.add_child_widget(
        viewport,
        Container::new(point(1, 1), size(VIEWPORT_W, VIEWPORT_H), first.size),
    );
    let content = engine
        .widgets()
        .get_as::<Container>(container)
        .map(Container::content)
        .unwrap_or_default();
    let image = engine.add_child_widget(
        content,
        ImageWidget::new(first.key)
            .at(0, 0)
            .size(first.size.w, first.size.h),
    );
    let mut state = AppState {
        pictures,
        current: 0,
        caption: form.widget(ids::main::CAPTION).unwrap_or_default(),
        container,
        image,
        previous: form.widget(ids::main::PREVIOUS).unwrap_or_default(),
        next: form.widget(ids::main::NEXT).unwrap_or_default(),
    };

    // A form with no color of its own gets the light gray it is designed on in Chassis.
    if let Some(root) = engine.widgets().get_mut(form.root())
        && root.get_color().a == 0
    {
        root.set_color(pushrod::color::Color::RGB(235, 235, 235));
    }

    generated::main_wiring::wire(&mut engine, &form);
    bind_keys(&mut engine);
    crate::show(&mut state, engine.widgets(), 0);
    Ok((engine, state))
}

/// Binds **P** to Previous and **N** to Next.
///
/// # Arguments
///
/// * `engine` - The engine whose actions they are added to.
fn bind_keys(engine: &mut Engine<AppState>) {
    let previous = engine.add_action(
        Action::new("Previous")
            .shortcut(Shortcut::new(Key::Char('p'), Modifiers::empty()))
            .tooltip("Show the previous picture (P)"),
    );
    let next = engine.add_action(
        Action::new("Next")
            .shortcut(Shortcut::new(Key::Char('n'), Modifiers::empty()))
            .tooltip("Show the next picture (N)"),
    );

    engine.on_action(previous, crate::forms::main::on_previous_clicked);
    engine.on_action(next, crate::forms::main::on_next_clicked);
}
