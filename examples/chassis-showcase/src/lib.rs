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

//! The Pushrod Showcase, rebuilt as a Chassis project.
//!
//! The window and every page are forms in `showcase.prsc`, designed in Chassis.  The
//! handlers of each form are in `src/forms/`, and Chassis generates `src/generated/` from both:
//! the ID constants (`generated::ids`) and the wiring that registers each handler.
//!
//! * [`app`] loads the forms, shows a page, and holds the application state.
//! * [`pages`] lists the pages.
//! * [`property_panel`] and [`event_log`] are the panels beside and below the page.
//! * [`source_view`] shows a page's handler file.
//! * [`tour`] renders a page without a window, for the golden-image test.

// Chassis gives every handler all of its parameters; a handler need not use them all.
#[allow(unused_variables)]
pub mod forms;
// Chassis generates an ID for every resource; an application need not use them all.
#[allow(dead_code)]
pub mod generated;

pub mod app;
pub mod custom;
pub mod event_log;
pub mod page_data;
pub mod pages;
pub mod property_panel;
pub mod settings;
pub mod source_view;
pub mod tour;

pub use app::AppState;
