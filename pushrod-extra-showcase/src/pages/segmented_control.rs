// Segmented Control Page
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

//! The Segmented Control page: the roadmap mockup's Day / Week / Month switch, B / I / U / S
//! toggles, and disabled segment, a row of segments with icons, and a line that reports what
//! is on.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::segmented_control::{Segment, SegmentMode, SegmentedControl};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("segmented_control.rs")));

/// The folder holding the icons (black, on a transparent background).
macro_rules! icon {
    ($name:literal) => {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/tool-palette/",
            $name,
            ".png"
        )
    };
}

/// The Segmented Control page.
#[derive(Debug)]
pub struct SegmentedControlPage;

impl Page for SegmentedControlPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Segmented Control"`.
    fn name(&self) -> &'static str {
        "Segmented Control"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.segmented_control"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.segmented_control"]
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
        "A row of joined buttons: pick one, or toggle several."
    }

    /// Builds the page: the view switch, the style toggles, a control with a disabled segment,
    /// a control with icons, and a status line.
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
            "Click a segment, or Tab to a control, move with the arrows, and press Space.",
        );

        label(ui, root, 10, 44, 240, "Pick one:");
        let days = SegmentedControl::new(
            SegmentMode::One,
            [
                Segment::new("Day"),
                Segment::new("Week").selected(true),
                Segment::new("Month"),
            ],
        );

        ui.widgets().add_child(root, Box::new(days.at(10, 66)));

        label(ui, root, 290, 44, 240, "Toggle several:");
        let styles = SegmentedControl::new(
            SegmentMode::Many,
            [
                Segment::new("B").selected(true),
                Segment::new("I"),
                Segment::new("U").selected(true),
                Segment::new("S"),
            ],
        )
        .size(157, 26);

        ui.widgets().add_child(root, Box::new(styles.at(290, 66)));

        label(ui, root, 10, 112, 240, "A disabled segment:");
        let limited = SegmentedControl::new(
            SegmentMode::One,
            [
                Segment::new("Day").selected(true),
                Segment::new("Week"),
                Segment::new("Month").disabled(true),
            ],
        );

        ui.widgets().add_child(root, Box::new(limited.at(10, 134)));

        label(ui, root, 10, 180, 540, "Icons, sized to their content:");
        let tools = SegmentedControl::new(
            SegmentMode::One,
            [
                Segment::new("Line").icon(icon!("line")).selected(true),
                Segment::new("Rectangle").icon(icon!("rectangle")),
                Segment::new("").icon(icon!("ellipse")),
            ],
        )
        .fit_labels(true)
        .size(260, 30);

        ui.widgets().add_child(root, Box::new(tools.at(10, 202)));

        let mut status = Text::new("Nothing chosen yet.").at(10, 300).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports which segments of the control used are on.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let (Event::SelectionChanged { id } | Event::Toggled { id, .. }) = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        let Some(control) = ui.get::<SegmentedControl>(*id) else {
            return;
        };
        let on: Vec<String> = (0..)
            .map_while(|i| control.get_segment(i).map(|segment| (i, segment)))
            .filter(|&(i, _)| control.is_selected(i))
            // A segment with only an icon is named by its position.
            .map(|(i, segment)| match segment.get_text() {
                "" => format!("segment {}", i + 1),
                text => text.to_string(),
            })
            .collect();
        let message = if on.is_empty() {
            "On: nothing".to_string()
        } else {
            format!("On: {}", on.join(", "))
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message);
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
