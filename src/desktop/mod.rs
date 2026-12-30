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

//! Desktop integration: what an application shows outside its own window, where the operating
//! system is in charge.
//!
//! * [`Tray`]: an icon in the system tray (the notification area on Windows, the menu bar extras
//!   on macOS, status icons on Linux), with Pushrod's own artwork, a tooltip, and a menu built
//!   from the application's menu resources.  `SDL3` only; see the [`tray`] module.
//! * [`notify`]: one call that shows a toast while the window is in front, and the system's
//!   notification while it isn't.

pub mod notify;
pub mod tray;

pub use tray::{Tray, TrayIcon};
