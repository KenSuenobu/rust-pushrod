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

//! The [MCP server](super) of the browser build: a page can't listen for a client, so starting
//! one always fails with [`ASSISTANT`](crate::web::ASSISTANT), the reason the disabled menu item
//! gives too.

use std::io;
use std::net::SocketAddr;

use pushrod::engine::Sender;

/// A server that can't exist: nothing makes one, because [`Server::start`] always fails.
#[derive(Debug)]
pub enum Server {}

impl Server {
    /// Fails, as a page can't listen for a client.
    ///
    /// # Arguments
    ///
    /// * `_address` - Where it would listen.
    /// * `_token` - The token requests would need.
    /// * `_sender` - Where its tool calls would go.
    ///
    /// # Returns
    ///
    /// Never a server.
    ///
    /// # Errors
    ///
    /// Always, with the reason.
    pub fn start(
        _address: SocketAddr,
        _token: Option<String>,
        _sender: Sender,
    ) -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            crate::web::ASSISTANT,
        ))
    }

    /// Returns how many requests were answered.
    ///
    /// # Returns
    ///
    /// Nothing: there is no server to ask.
    pub(crate) fn requests(&self) -> u64 {
        match *self {}
    }

    /// Returns where the server listens.
    ///
    /// # Returns
    ///
    /// Nothing: there is no server to ask.
    pub fn address(&self) -> SocketAddr {
        match *self {}
    }

    /// Returns the address a client connects to.
    ///
    /// # Returns
    ///
    /// Nothing: there is no server to ask.
    pub fn url(&self) -> String {
        match *self {}
    }

    /// Stops the server; there is none to stop.
    pub fn stop(&self) {
        match *self {}
    }
}
