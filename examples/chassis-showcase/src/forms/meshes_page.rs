//! The `MeshesPage` form: triangles with blended colors and a texture, cut off by the widget and
//! by a clip rectangle.
//!
//! The widget that draws them is the application's own ([`MeshDemo`]), so [`setup`] puts it in
//! its host panel.

use crate::app::{AppState, put};
use crate::custom::MeshDemo;
use crate::generated::ids::meshes_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;

/// Puts the meshes in their host panel.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    put(engine.widgets(), form, w::MESH_HOST, MeshDemo::new());
}
