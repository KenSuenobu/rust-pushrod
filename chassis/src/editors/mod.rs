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

//! # Resource editors
//!
//! The editors that open in the editor pane when a resource other than a form is opened from
//! the [project drawer](crate::project_drawer).  Each one replaces the Designer and Code tabs
//! while it is open; opening a form brings the tabs back.
//!
//! * [`strings`]: the string table: name, ID, and text, with search and editing in place.
//! * [`images`]: PNG images: import (Add, or dropped from the operating system), replace,
//!   rename, delete, and a preview at 1x and 2x.
//! * [`icons`]: icons made of an image, an optional mask and selected image, and a caption.
//! * [`menus`]: menu bars and context menus: items, separators, submenus, check items,
//!   shortcuts, mnemonics, and the action each item triggers, with a live preview.
//! * [`files`]: data files of any type: import (Add, or dropped from the operating system),
//!   replace, rename, export, delete, and a preview of text files.
//!
//! [`page`], [`table`], [`references`], and [`import`] hold what the editors share: the page
//! layout and preview, the table helpers, widget properties that refer to resources, and
//! importing files from the operating system.

pub mod files;
pub mod icons;
pub mod images;
pub mod import;
pub mod menus;
pub mod page;
pub mod references;
pub mod strings;
pub mod table;
