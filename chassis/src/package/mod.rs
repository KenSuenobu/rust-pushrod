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

//! # Packaging an application
//!
//! Builds what a project's users install.  On Linux that is a [`flatpak`].
//!
//! | Where | What it does |
//! |---|---|
//! | **Project ▸ Package as Flatpak** | writes the packaging files and builds the bundle, with the progress in the output panel |
//! | **Project ▸ Check Flatpak Permissions** | lists each permission the Flatpak asks for, and why |
//! | `chassis package flatpak [project]` | the same as the first, on the command line |
//! | `chassis doctor [project]` | the same as the second, on the command line |
//!
//! Packaging Chassis itself is `scripts/package_chassis.py`.

pub mod flatpak;
pub(crate) mod metadata;
