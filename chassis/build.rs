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

//! Build script: for the browser (`wasm32-unknown-emscripten`) it tells the linker which Emscripten
//! ports Chassis uses.  It does nothing for any other target.

use std::env;

/// The Emscripten linker settings of the browser build: the SDL2, SDL2_ttf and SDL2_image ports
/// (PNG only), a heap that grows, a stack large enough for the widget tree, and the page's file
/// system for the page's own scripts: `chassis/web/projects.js` keeps a folder of it in the
/// browser's storage (IDBFS) before the program starts, and `scripts/check_web_chassis.mjs` puts
/// projects in it.
const EMSCRIPTEN_LINK_ARGS: [&str; 8] = [
    "-sUSE_SDL=2",
    "-sUSE_SDL_TTF=2",
    "-sUSE_SDL_IMAGE=2",
    "-sSDL2_IMAGE_FORMATS=[\"png\"]",
    "-sALLOW_MEMORY_GROWTH=1",
    "-sSTACK_SIZE=5MB",
    "-lidbfs.js",
    "-sEXPORTED_RUNTIME_METHODS=[\"FS\",\"IDBFS\",\"addRunDependency\",\"removeRunDependency\"]",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "emscripten") {
        for arg in EMSCRIPTEN_LINK_ARGS {
            println!("cargo:rustc-link-arg-bins={arg}");
        }
    }
}
