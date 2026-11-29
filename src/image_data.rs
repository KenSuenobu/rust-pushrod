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

//! # Images held in memory
//!
//! Widgets name the picture they draw with a string, which a [`Painter`](crate::paint::Painter)
//! usually reads as a file path.  An image that is not a file (an image resource, which is bytes
//! inside a resource file) is put in this process-wide store under a **key**, and a painter
//! given that key draws the stored bytes instead of opening a file.  Every painter looks a name
//! up here first, so any widget that takes an image path also takes a key.
//!
//! * [`register`] stores bytes under a key made from their contents: the same bytes always get
//!   the same key, and different bytes (a replaced image) get a new one, so a backend's texture
//!   cache never shows a stale picture.
//! * [`insert`] stores bytes under a key the caller chooses, such as a resource set's
//!   `resource:3/image/1`.
//! * [`get`] returns the bytes for a key, or `None` for a name that is not stored (a file path).
//!
//! The store keeps what it is given for the life of the process.  It is meant for the images an
//! application ships with, not for a stream of throwaway pictures.
//!
//! ```rust
//! use pushrod::image_data;
//!
//! let key = image_data::register(vec![1, 2, 3]);
//!
//! assert_eq!(image_data::get(&key).as_deref(), Some(&[1u8, 2, 3][..]));
//! assert_eq!(image_data::register(vec![1, 2, 3]), key);
//! assert!(image_data::get("assets/logo.png").is_none());
//! ```
//!
//! [`png_size`] reads a PNG file's width and height from its header, without decoding it.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, OnceLock, RwLock};

use crate::geometry::Size;

/// The prefix of every key [`register`] makes.
pub const KEY_PREFIX: &str = "memory:image/";

/// The eight bytes every PNG file starts with.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Returns the process-wide store.
///
/// # Returns
///
/// The map from key to bytes.
fn store() -> &'static RwLock<HashMap<String, Arc<[u8]>>> {
    static STORE: OnceLock<RwLock<HashMap<String, Arc<[u8]>>>> = OnceLock::new();

    STORE.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Stores encoded image bytes under a key made from their contents.
///
/// # Arguments
///
/// * `data` - The encoded image (for example a PNG file).
///
/// # Returns
///
/// The key, such as `memory:image/3f2a9c01d4e5b677-1024`: the same bytes always give the same
/// key, so storing an image twice stores it once.
pub fn register(data: impl Into<Arc<[u8]>>) -> String {
    let data = data.into();
    let mut hasher = DefaultHasher::new();

    data.hash(&mut hasher);

    let base = format!("{KEY_PREFIX}{:016x}-{}", hasher.finish(), data.len());
    let mut store = store().write().unwrap_or_else(|e| e.into_inner());
    let mut key = base.clone();
    let mut probe = 1;

    // Two different images with the same hash and length are kept apart by a suffix.
    while let Some(held) = store.get(&key) {
        if **held == *data {
            return key;
        }

        key = format!("{base}.{probe}");
        probe += 1;
    }

    store.insert(key.clone(), data);
    key
}

/// Stores encoded image bytes under a key the caller chooses, replacing what was there.
///
/// # Arguments
///
/// * `key` - The key, which should not look like a file path the application also uses.
/// * `data` - The encoded image.
pub fn insert(key: &str, data: impl Into<Arc<[u8]>>) {
    store()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key.to_string(), data.into());
}

/// Returns the bytes stored under a key.
///
/// # Arguments
///
/// * `key` - A key from [`register`] or [`insert`], or any other image name.
///
/// # Returns
///
/// The shared bytes, or `None` if nothing is stored under `key` (it names a file).
pub fn get(key: &str) -> Option<Arc<[u8]>> {
    store()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(key)
        .cloned()
}

/// Returns whether bytes are a PNG file: they start with the PNG signature and an `IHDR`
/// header.
///
/// # Arguments
///
/// * `data` - The bytes.
///
/// # Returns
///
/// `true` for a PNG file.
pub fn is_png(data: &[u8]) -> bool {
    png_size(data).is_some()
}

/// Reads a PNG file's width and height from its header, without decoding the picture.
///
/// # Arguments
///
/// * `data` - The PNG file's bytes.
///
/// # Returns
///
/// The size in pixels, or `None` if the bytes are not a PNG file or the size is zero.
pub fn png_size(data: &[u8]) -> Option<Size> {
    if data.len() < 24 || data[..8] != PNG_SIGNATURE || &data[12..16] != b"IHDR" {
        return None;
    }

    let width = u32::from_be_bytes(data[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(data[20..24].try_into().ok()?);

    (width > 0 && height > 0).then(|| Size::new(width, height))
}

/// Returns the size of a stored image, if it is a PNG file.
///
/// # Arguments
///
/// * `key` - The image's key.
///
/// # Returns
///
/// The size in pixels, or `None` if nothing is stored under `key` or it is not a PNG file.
pub fn size(key: &str) -> Option<Size> {
    get(key).and_then(|data| png_size(&data))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the first 24 bytes of a PNG file of a size.
    fn header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = PNG_SIGNATURE.to_vec();

        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes
    }

    #[test]
    fn reads_the_size_from_a_png_header() {
        assert_eq!(png_size(&header(32, 16)), Some(Size::new(32, 16)));
        assert!(is_png(&header(1, 1)));
    }

    #[test]
    fn refuses_bytes_that_are_not_a_png() {
        assert_eq!(png_size(b"GIF89a"), None);
        assert_eq!(png_size(&header(0, 4)), None);

        let mut bad = header(4, 4);

        bad[12] = b'X';
        assert_eq!(png_size(&bad), None);
    }

    #[test]
    fn the_same_bytes_get_the_same_key_and_new_bytes_a_new_one() {
        let a = register(header(8, 8));
        let b = register(header(8, 8));
        let c = register(header(9, 8));

        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.starts_with(KEY_PREFIX));
        assert_eq!(size(&c), Some(Size::new(9, 8)));
    }

    #[test]
    fn insert_stores_under_the_callers_key() {
        insert("test:image/inserted", header(3, 4));

        assert_eq!(size("test:image/inserted"), Some(Size::new(3, 4)));
        assert!(get("test:image/missing").is_none());
    }
}
