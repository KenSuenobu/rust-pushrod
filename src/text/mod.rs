// Text Layout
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

//! Text layout: the [`TextLayout`] trait, its per-widget [`LayoutCache`], and (with the `parley`
//! feature) the Parley engine.  See [`layout`] for the overview.
//!
//! Text editing: the [`EditCommand`]s every text widget shares and the [`KeyBindings`] that map
//! key presses to them.  See [`key_bindings`].
//!
//! Text boundaries: where a caret may stop (grapheme cluster boundaries) and where words start and
//! end, shared by every text widget.  See [`boundaries`].

pub mod boundaries;
pub mod key_bindings;
pub mod layout;
#[cfg(feature = "parley")]
pub mod parley_layout;
#[cfg(feature = "parley")]
pub mod raster;

pub use boundaries::BackspaceUnit;
pub use key_bindings::{EditCommand, KeyBindings};
pub use layout::{
    FontData, GlyphRun, LaidOut, LayoutCache, Line, PositionedGlyph, TextGeometry, TextLayout,
};
#[cfg(feature = "parley")]
pub use parley_layout::ParleyLayout;
