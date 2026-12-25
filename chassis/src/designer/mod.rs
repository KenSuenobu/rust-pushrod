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

//! # The form designer
//!
//! What the Designer tab shows and how it is edited.  The [design surface](surface) holds the
//! open form on a gray, dotted canvas, in Pushrod design mode; the [widget palette](palette)
//! lists every registered widget type, ready to be placed on it; the [`placement`] module
//! places them, by drag and drop or a click on the palette and then on the form; and the
//! [`selection`] module selects, moves, resizes, and nudges its widgets, and writes the changes
//! back to the resource file; and the [`snap`] module snaps them to the grid and to each other,
//! and aligns and distributes the selection; and the [`history`] module cuts, copies, pastes,
//! duplicates, and deletes widgets, each as one undo step, and merges consecutive nudges; and
//! the [`structure`] module nests widgets in group boxes, frames, and panels, brings them to
//! the front or sends them to the back, and sets the order the Tab key visits them in; and the
//! [`layouts`] module gives the form and its containers layout managers, places widgets into
//! them at an insertion bar, and shows them; and the [`breadcrumb`] module shows the path to
//! the selection above the surface, and selects the parent on Escape; and the [`context_menu`]
//! module opens the widget menu, with its events and commands, on a right click; and the
//! [`from_struct`] module makes a form for one of the project's structs; and the [`preview`]
//! module opens the form in a window of its own, with live widgets but no handlers; and the
//! [`language_menu`] picks the language forms are shown in; and the [`inheritance`] module
//! derives a form from a base form, keeps it up to date with the base, and marks its inherited
//! widgets; and the [`checks`] module finds accessibility and usability problems on the forms,
//! which the [`checks_panel`] lists; and the [`suggest_layout`] module puts
//! widgets with fixed positions in rows and columns.

pub mod breadcrumb;
pub mod checks;
pub mod checks_panel;
pub mod context_menu;
pub mod from_struct;
pub mod from_struct_dialog;
pub mod history;
pub mod inheritance;
pub mod language_menu;
pub mod layouts;
pub mod overlay;
pub mod palette;
pub mod placement;
pub mod preview;
pub mod sample_data;
pub mod selection;
pub mod snap;
pub mod structure;
pub mod suggest_layout;
pub mod surface;
