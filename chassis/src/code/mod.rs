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

//! # The form's code
//!
//! The code side of a form: its handler file, `src/forms/<form>.rs`, in the **Code** tab.
//!
//! * [`view`] hosts the code editor and keeps it in step with the form, the inspector, and the
//!   status bar.
//! * [`handlers`] creates and opens the handler of a widget's event.
//! * [`sync`] keeps the handlers in step when widgets are deleted, and [`orphans`] is the dialog
//!   that lists those left without a widget.
//! * [`imports`] works out how the types in a handler's signature are written.
//! * [`recipes`] reads the handler recipes and works out how to insert one, and
//!   [`recipe_dialog`] is the searchable list the **Recipes…** button opens.
//! * [`lsp`] runs rust-analyzer and talks to it, and [`intelligence`] shows what it says in the
//!   editor: completion, hover text, signature help, and errors and warnings.
//! * [`theme_menu`] is **View ▸ Editor Theme**, which picks the colors of the editor.

pub mod handlers;
pub mod imports;
pub mod intelligence;
pub mod lsp;
pub mod orphans;
pub mod recipe_dialog;
pub mod recipes;
pub mod sync;
pub mod theme_menu;
pub mod view;
