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

//! Build script: reads each page's source file and writes the text of its `build` function
//! to `$OUT_DIR/page_sources.rs`, so the source view shows code that cannot go stale.  For the
//! browser (`wasm32-unknown-emscripten`) it also tells the linker which Emscripten ports to use
//! and which files to put in the page's file system.

#[path = "src/extract.rs"]
mod extract;

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

/// The Emscripten linker settings of the browser build: the SDL2, SDL2_ttf and SDL2_image ports
/// (PNG only), a heap that grows, and a stack large enough for the widget tree.
const EMSCRIPTEN_LINK_ARGS: [&str; 6] = [
    "-sUSE_SDL=2",
    "-sUSE_SDL_TTF=2",
    "-sUSE_SDL_IMAGE=2",
    "-sSDL2_IMAGE_FORMATS=[\"png\"]",
    "-sALLOW_MEMORY_GROWTH=1",
    "-sSTACK_SIZE=5MB",
];

/// Links the browser build: the Emscripten ports, and the repository's `assets` folder embedded
/// at the same path, where the pages that show pictures read them.  Embedded, not preloaded: Cargo
/// keeps only the `.js` and `.wasm` files emcc writes, not a separate `.data` file.
///
/// # Arguments
///
/// * `manifest` - This crate's folder.
fn link_for_the_browser(manifest: &Path) {
    // The same path the pages name (`CARGO_MANIFEST_DIR/../assets/...`), with `..` taken off
    // lexically as the browser's file system does; not canonicalized, as that may follow links.
    let assets = manifest
        .parent()
        .expect("the repository's folder")
        .join("assets");
    let assets = assets.to_str().expect("assets path is UTF-8");

    println!("cargo:rerun-if-changed={assets}");

    for arg in EMSCRIPTEN_LINK_ARGS {
        println!("cargo:rustc-link-arg-bins={arg}");
    }

    println!("cargo:rustc-link-arg-bins=--embed-file");
    println!("cargo:rustc-link-arg-bins={assets}@{assets}");
}

fn main() {
    let manifest =
        Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).to_path_buf();

    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "emscripten") {
        link_for_the_browser(&manifest);
    }

    let pages = manifest.join("src/pages");
    let mut files: Vec<_> = fs::read_dir(&pages)
        .expect("src/pages")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    let mut out = String::from(
        "/// Each page file's name and the text of its `build` function.\npub const PAGE_SOURCES: &[(&str, &str)] = &[\n",
    );

    files.sort();
    println!("cargo:rerun-if-changed=src/pages");
    println!("cargo:rerun-if-changed=src/extract.rs");

    for path in files {
        println!("cargo:rerun-if-changed={}", path.display());

        let text = fs::read_to_string(&path).expect("read page");

        if let Some(code) = extract::build_fn(&text) {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .expect("file name");

            writeln!(out, "    ({name:?}, {code:?}),").expect("write");
        }
    }

    out.push_str("];\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("page_sources.rs"),
        out,
    )
    .expect("write page_sources.rs");
}
