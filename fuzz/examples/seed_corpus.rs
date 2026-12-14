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

//! Writes the seed corpus: `fuzz/corpus/<target>/<file>` for every seed in
//! `pushrod_fuzz::seeds`.  Run it from the repository root:
//!
//! ```text
//! cargo run --manifest-path fuzz/Cargo.toml --example seed_corpus
//! ```
//!
//! An optional argument names another corpus directory.  Existing files are overwritten; other
//! files in the directory (inputs the fuzzer found) are kept.

use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("corpus"));
    let seeds = pushrod_fuzz::seeds();

    for target in pushrod_fuzz::TARGETS {
        std::fs::create_dir_all(root.join(target))?;
    }
    for (target, name, bytes) in &seeds {
        std::fs::write(root.join(target).join(name), bytes)?;
    }
    println!("wrote {} seed files under {}", seeds.len(), root.display());
    Ok(())
}
