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

//! The File Chooser page: Open and Save dialogs drawn by Pushrod, and the path each returns.
//! Where the system has dialogs of its own, a check box switches to them.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::{FLOATING, ShowcaseUi};
use pushrod::event::Event;
use pushrod::file_dialog::FileChooserStyle;
use pushrod::geometry::size;
use pushrod::layout::LayoutParams;
use pushrod::widget::WidgetId;
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};
use pushrod_widgets::text::Text;

/// What each button opens: its label, the chooser's mode, and the filter it starts with.
const CHOOSERS: [(&str, FileChooserMode, &str); 2] = [
    ("Open...", FileChooserMode::Open, "*.rs"),
    ("Save...", FileChooserMode::Save, ""),
];

/// File Chooser: a modal dialog for choosing a file to open or a name to save under.
pub struct FileChooserPage;

impl Page for FileChooserPage {
    fn name(&self) -> &'static str {
        "File Chooser"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A modal Open or Save dialog drawn by Pushrod: browse folders, filter the list, and get the chosen path, or nothing on Cancel."
    }

    fn browser_note(&self) -> Option<&'static str> {
        Some(crate::web::FILES)
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 150));

        label(ui, root, 10, 10, 480, "Open a file chooser");

        for (i, (name, ..)) in CHOOSERS.iter().enumerate() {
            ui.widgets().add_child(
                root,
                Box::new(Button::new(*name).at(10 + i as i32 * 130, 34).size(120, 24)),
            );
        }

        label(ui, root, 10, 80, 480, "You chose:");
        ui.widgets().add_child(
            root,
            Box::new(Text::new("nothing yet").at(10, 104).size(480, 18)),
        );

        // Only where it makes a difference: on Windows and macOS, with a backend that has them.
        if ui.has_native_file_dialog() {
            let native = ui.file_chooser_style() == FileChooserStyle::NativeWhereAvailable;

            ui.widgets().add_child(
                root,
                Box::new(
                    CheckBox::new("Use the system's dialogs")
                        .at(280, 36)
                        .size(220, 20)
                        .checked(native),
                ),
            );
        }

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        if let Event::Toggled { id, checked } = event
            && ui.widgets().children_of(root).contains(id)
        {
            ui.set_file_chooser_style(if *checked {
                FileChooserStyle::NativeWhereAvailable
            } else {
                FileChooserStyle::Pushrod
            });
        }

        let Event::Clicked { id, .. } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();
        let Some(position) = children
            .iter()
            .filter(|c| ui.get::<Button>(**c).is_some())
            .position(|c| c == id)
        else {
            return;
        };
        let result = children
            .iter()
            .copied()
            .rev()
            .find(|c| ui.get::<Text>(*c).is_some());
        let (_, mode, filter) = CHOOSERS[position];

        let mut chooser = ui.file_chooser(mode, ".", filter, move |_, ui, path| {
            if let Some(text) = result.and_then(|r| ui.get_mut::<Text>(r)) {
                text.set_text(match path {
                    Some(path) => path.display().to_string(),
                    None => "nothing (cancelled)".to_string(),
                });
            }
        });

        // Two filter choices beside the Filter field.
        chooser.add_filter_choice(ui, "*.rs");
        chooser.add_filter_choice(ui, "*");

        // The chooser centers itself; keep the window's row from placing it.
        if let Some(widget) = ui.widgets().get_mut(chooser.id()) {
            widget.set_layout_params(LayoutParams {
                stretch: FLOATING,
                ..LayoutParams::default()
            });
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("file_chooser.rs")
    }
}
