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

pub mod strings;
