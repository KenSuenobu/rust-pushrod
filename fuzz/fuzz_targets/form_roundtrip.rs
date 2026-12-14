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

//! `form_roundtrip`: load, write, and load again.  A file the reader accepts must write, the
//! written bytes must load, and the two loaded files must be equal.  They are compared by their
//! written bytes, so a NaN float property (never equal to itself) still compares equal.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pushrod::form::FormFile;

fuzz_target!(|data: &[u8]| {
    let Ok(file) = FormFile::from_bytes(data) else {
        return;
    };
    let bytes = file.to_bytes().expect("a file the reader accepts writes");
    let again = FormFile::from_bytes(&bytes).expect("the written bytes load");
    let rewritten = again.to_bytes().expect("the reloaded file writes");

    assert_eq!(bytes, rewritten, "loading the written file changed it");
});
