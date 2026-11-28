// Popover Page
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

//! The Popover page: two fields with a ▼ button that opens a popover, as in the roadmap mockup,
//! and a check box that makes the popovers modal.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_extra_widgets::popover::{Popover, PopoverClosed, PopoverOpened, Side};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("popover.rs")));

/// The Popover page.
#[derive(Debug)]
pub struct PopoverPage;

impl Page for PopoverPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Popover"`.
    fn name(&self) -> &'static str {
        "Popover"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.popover"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.popover"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "A floating panel anchored to a control; Escape, a click outside, or Done closes it."
    }

    /// Builds the page: a due-date field and a priority field, each with a ▼ button that opens a
    /// popover, a check box that makes the popovers modal, and a line that reports where the
    /// last popover opened.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 330));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click a \u{25BC} button. Escape, a click outside, or Done closes the popover.",
        );

        // As in the mockup: "Due:", the field, and the ▼ button the popover points at.
        label(ui, root, 10, 48, 40, "Due:");
        ui.widgets().add_child(
            root,
            Box::new(
                TextField::new()
                    .at(54, 44)
                    .size(160, 26)
                    .with_text("11/24/2026"),
            ),
        );
        let due = add_anchor(ui, root, 214, 44);
        let due_popover = add_popover(ui, root, due, size(200, 130), "Any content:");

        if let Some(content) = content_of(ui, due_popover) {
            let remind = CheckBox::new("Remind me")
                .at(10, 32)
                .size(160, 22)
                .checked(true);

            ui.widgets().add_child(content, Box::new(remind));
        }

        ui.widgets().add_child(
            root,
            Box::new(
                CheckBox::new("Modal: block the rest of the window")
                    .at(280, 46)
                    .size(270, 22),
            ),
        );

        // Lower down: a taller popover, which flips above when there is no room below.
        label(
            ui,
            root,
            10,
            230,
            540,
            "A taller popover opens above its control when the window has no room below it.",
        );
        label(ui, root, 10, 268, 110, "Near the bottom:");
        ui.widgets().add_child(
            root,
            Box::new(
                TextField::new()
                    .at(124, 264)
                    .size(120, 26)
                    .with_text("Medium"),
            ),
        );
        let priority = add_anchor(ui, root, 244, 264);

        add_popover(
            ui,
            root,
            priority,
            size(200, 220),
            "Flipped above, if needed",
        );

        let mut status = Text::new("No popover opened yet.")
            .at(10, 300)
            .size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Opens a popover when its ▼ button is clicked, closes it on Done, switches the modal
    /// mode, and reports where each popover opened and why it closed.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let popovers = popovers(ui, root);

        match event {
            Event::Clicked { id, .. } => {
                let id = *id;
                let anchored = popovers.iter().copied().find(|&p| {
                    ui.widgets()
                        .get_as::<Popover>(p)
                        .is_some_and(|popover| popover.get_anchor() == Some(id))
                });

                if let Some(popover) = anchored {
                    // The ▼ button toggles its popover.
                    if !Popover::close(ui.widgets(), popover) {
                        let _ = Popover::open(ui.widgets(), popover);
                    }
                } else if let Some(popover) = popovers
                    .iter()
                    .copied()
                    .find(|&p| content_of(ui, p).is_some_and(|c| parent_of(ui, id) == Some(c)))
                    && ui.get::<Button>(id).is_some()
                {
                    Popover::close(ui.widgets(), popover);
                }
            }
            Event::Toggled { id, checked } if parent_of(ui, *id) == Some(root) => {
                for popover in popovers {
                    if let Some(popover) = ui.widgets().get_as_mut::<Popover>(popover) {
                        popover.set_modal(*checked);
                    }
                }
            }
            Event::Custom(custom) => {
                let message = if let Some(opened) = custom.payload::<PopoverOpened>() {
                    let side = ui
                        .widgets()
                        .get_as::<Popover>(opened.id)
                        .map_or(Side::Below, Popover::side);

                    format!("Popover {} opened {side:?}.", opened.id)
                } else if let Some(closed) = custom.payload::<PopoverClosed>() {
                    format!("Popover {} closed: {:?}.", closed.id, closed.reason)
                } else {
                    return;
                };

                // The status line is the page's last text.
                let children = ui.widgets().children_of(root).to_vec();
                let status = children
                    .into_iter()
                    .rev()
                    .find(|&id| ui.get::<Text>(id).is_some());

                if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
                    status.set_text(message);
                }
            }
            _ => {}
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}

/// Adds a focusable ▼ button, the control a popover is anchored to.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `x` - Left edge, relative to the page.
/// * `y` - Top edge, relative to the page.
///
/// # Returns
///
/// The button's ID.
fn add_anchor(ui: &mut ShowcaseUi<'_>, root: WidgetId, x: i32, y: i32) -> WidgetId {
    let mut button = GlyphButton::new('\u{25BC}').at(x, y).size(26, 26);

    // The focus comes back to the button when its popover closes.
    button.set_behavior(button.behavior() | Behavior::FOCUSABLE);
    ui.widgets().add_child(root, Box::new(button))
}

/// Adds a closed popover anchored to a control, holding a caption and a Done button.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
/// * `anchor` - The control it opens next to.
/// * `extent` - Its size, notch strip included.
/// * `caption` - The first line of its content.
///
/// # Returns
///
/// The popover's ID.
fn add_popover(
    ui: &mut ShowcaseUi<'_>,
    root: WidgetId,
    anchor: WidgetId,
    extent: pushrod::geometry::Size,
    caption: &str,
) -> WidgetId {
    let mut content = Panel::new();

    content.set_color(pushrod_extra_widgets::popover::BACKGROUND);

    let popover = ui.widgets().add_child(
        root,
        Box::new(
            Popover::new(Box::new(content))
                .anchor(anchor)
                .size(extent.w, extent.h),
        ),
    );

    if let Some(content) = content_of(ui, popover) {
        let mut text = Text::new(caption).at(10, 8).size(extent.w - 20, 18);

        text.set_color(pushrod_extra_widgets::popover::BACKGROUND);
        ui.widgets().add_child(content, Box::new(text));
        ui.widgets().add_child(
            content,
            Box::new(Button::new("Done").at(10, 64).size(80, 26)),
        );
    }

    popover
}

/// Returns a popover's content part.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `popover` - The popover.
///
/// # Returns
///
/// The content's ID, or `None` if `popover` is not a popover.
fn content_of(ui: &mut ShowcaseUi<'_>, popover: WidgetId) -> Option<WidgetId> {
    ui.widgets()
        .get_as::<Popover>(popover)
        .and_then(Popover::content)
}

/// Returns the popovers on the page.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `root` - The page's root.
///
/// # Returns
///
/// Their IDs, in the order they were added.
fn popovers(ui: &mut ShowcaseUi<'_>, root: WidgetId) -> Vec<WidgetId> {
    let children = ui.widgets().children_of(root).to_vec();

    children
        .into_iter()
        .filter(|&id| ui.widgets().get_as::<Popover>(id).is_some())
        .collect()
}

/// Returns a widget's parent.
///
/// # Arguments
///
/// * `ui` - The callback handle.
/// * `id` - The widget.
///
/// # Returns
///
/// The parent's ID, or `None` if the widget does not exist.
fn parent_of(ui: &mut ShowcaseUi<'_>, id: WidgetId) -> Option<WidgetId> {
    ui.widgets().get(id).map(|widget| widget.get_parent())
}
