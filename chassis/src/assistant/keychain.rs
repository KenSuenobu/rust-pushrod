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

//! # The person's API key
//!
//! The [chat](super::chat) needs the person's own API key.  It is kept in the operating system's
//! keychain ([`SystemKeychain`]): the login keychain on macOS, the Credential Manager on Windows,
//! and the Secret Service (such as GNOME Keyring or KWallet) on Linux.  It is never written to
//! the project, to Chassis's settings, or to a log: an [`ApiKey`] does not show itself, even when
//! it is written for debugging.
//!
//! The keychain may ask the person to unlock it, so the chat calls a [`KeyStore`] on a thread of
//! its own, never on the UI thread.

use std::fmt;

#[cfg(not(target_os = "emscripten"))]
use keyring::v1::{Entry, Error};

/// The name Chassis's entries have in the keychain.
pub const SERVICE: &str = "pushrod-chassis";

/// A person's API key.  Writing it for debugging shows only that there is one.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Takes a key as the person typed or pasted it, without the spaces around it.
    ///
    /// # Arguments
    ///
    /// * `text` - What was typed.
    ///
    /// # Returns
    ///
    /// The key; `None` when nothing was typed.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();

        (!text.is_empty()).then(|| Self(text.to_string()))
    }

    /// Returns the key itself, to send to the provider it belongs to or to keep.
    ///
    /// # Returns
    ///
    /// The key's text.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    /// Writes that there is a key, without the key.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(hidden)")
    }
}

/// Where API keys are kept, one for each provider's account name.  Its calls may wait for the
/// person, so they are made on a worker thread.
pub trait KeyStore: Send + Sync + fmt::Debug {
    /// Reads a key.
    ///
    /// # Arguments
    ///
    /// * `account` - Whose key, such as `claude`.
    ///
    /// # Returns
    ///
    /// The key; `None` when none is kept.
    ///
    /// # Errors
    ///
    /// A message for the person when the store can't be read.
    fn load(&self, account: &str) -> Result<Option<ApiKey>, String>;

    /// Keeps a key, in place of the one kept before.
    ///
    /// # Arguments
    ///
    /// * `account` - Whose key.
    /// * `key` - The key.
    ///
    /// # Returns
    ///
    /// Nothing, once it is kept.
    ///
    /// # Errors
    ///
    /// A message for the person when it can't be kept.
    fn save(&self, account: &str, key: &ApiKey) -> Result<(), String>;

    /// Forgets a key.  Forgetting one that is not kept does nothing.
    ///
    /// # Arguments
    ///
    /// * `account` - Whose key.
    ///
    /// # Returns
    ///
    /// Nothing, once it is gone.
    ///
    /// # Errors
    ///
    /// A message for the person when it can't be removed.
    fn remove(&self, account: &str) -> Result<(), String>;
}

/// The operating system's keychain.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemKeychain;

/// Returns the message for a keychain error.  It never holds the key.
///
/// # Arguments
///
/// * `error` - The error.
///
/// # Returns
///
/// The message.
#[cfg(not(target_os = "emscripten"))]
fn message(error: &Error) -> String {
    // This variant carries the bytes that were kept.
    if matches!(error, Error::BadEncoding(_)) {
        return "the system keychain holds something that is not a key".to_string();
    }

    format!("the system keychain can't be used: {error}")
}

#[cfg(not(target_os = "emscripten"))]
impl KeyStore for SystemKeychain {
    /// Reads a key from the keychain.
    ///
    /// # Arguments
    ///
    /// * `account` - Whose key.
    ///
    /// # Returns
    ///
    /// The key; `None` when the keychain has none.
    ///
    /// # Errors
    ///
    /// The keychain's message.
    fn load(&self, account: &str) -> Result<Option<ApiKey>, String> {
        match Entry::new(SERVICE, account).and_then(|entry| entry.get_password()) {
            Ok(key) => Ok(ApiKey::new(&key)),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(message(&error)),
        }
    }

    /// Keeps a key in the keychain.
    ///
    /// # Arguments
    ///
    /// * `account` - Whose key.
    /// * `key` - The key.
    ///
    /// # Returns
    ///
    /// Nothing, once it is kept.
    ///
    /// # Errors
    ///
    /// The keychain's message.
    fn save(&self, account: &str, key: &ApiKey) -> Result<(), String> {
        Entry::new(SERVICE, account)
            .and_then(|entry| entry.set_password(key.reveal()))
            .map_err(|error| message(&error))
    }

    /// Removes a key from the keychain.
    ///
    /// # Arguments
    ///
    /// * `account` - Whose key.
    ///
    /// # Returns
    ///
    /// Nothing, once it is gone.
    ///
    /// # Errors
    ///
    /// The keychain's message.
    fn remove(&self, account: &str) -> Result<(), String> {
        match Entry::new(SERVICE, account).and_then(|entry| entry.delete_credential()) {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(message(&error)),
        }
    }
}

/// In a browser there is no keychain: every call fails with
/// [`ASSISTANT`](crate::web::ASSISTANT), the reason the disabled menu item gives too.
#[cfg(target_os = "emscripten")]
impl KeyStore for SystemKeychain {
    /// Fails, as there is no keychain to read.
    ///
    /// # Arguments
    ///
    /// * `_account` - Whose key.
    ///
    /// # Returns
    ///
    /// Never a key.
    ///
    /// # Errors
    ///
    /// Always, with the reason.
    fn load(&self, _account: &str) -> Result<Option<ApiKey>, String> {
        Err(crate::web::ASSISTANT.to_string())
    }

    /// Fails, as there is no keychain to write.
    ///
    /// # Arguments
    ///
    /// * `_account` - Whose key.
    /// * `_key` - The key.
    ///
    /// # Returns
    ///
    /// Never: the key is not kept.
    ///
    /// # Errors
    ///
    /// Always, with the reason.
    fn save(&self, _account: &str, _key: &ApiKey) -> Result<(), String> {
        Err(crate::web::ASSISTANT.to_string())
    }

    /// Fails, as there is no keychain to remove a key from.
    ///
    /// # Arguments
    ///
    /// * `_account` - Whose key.
    ///
    /// # Returns
    ///
    /// Never: nothing is removed.
    ///
    /// # Errors
    ///
    /// Always, with the reason.
    fn remove(&self, _account: &str) -> Result<(), String> {
        Err(crate::web::ASSISTANT.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_never_shows_itself() {
        let key = ApiKey::new("  sample-key-123\n").unwrap();

        assert_eq!(key.reveal(), "sample-key-123");
        assert_eq!(format!("{key:?}"), "ApiKey(hidden)");
        assert_eq!(ApiKey::new("  \n"), None);
    }

    #[test]
    fn a_keychain_error_never_holds_what_was_kept() {
        let text = message(&Error::BadEncoding(b"sample-key-123".to_vec()));

        assert!(!text.contains("sample") && !text.contains("115"), "{text}");
    }
}
