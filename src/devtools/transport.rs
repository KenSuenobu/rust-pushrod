// Devtools Transport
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

//! The agent's socket: a local socket (a Unix domain socket, or a named pipe on Windows), or TCP
//! on `127.0.0.1` when no local socket can be made.  Also the token and the connection file a
//! client reads to connect.  The threads here read and write lines; requests go to the UI thread
//! through [`Agent::submit`].

use super::protocol::{self, Failure};
use super::{Agent, Client};
use interprocess::local_socket::traits::Listener as _;
use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, Listener as LocalListener, ListenerOptions, NameType,
    Stream as LocalStream, ToFsName, ToNsName,
};
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

/// The connection file, in the Cargo target directory.
const CONNECTION_FILE: &str = "chassis/devtools.json";

/// The files Cargo keeps at the top of a target directory.
const TARGET_MARKERS: [&str; 2] = ["CACHEDIR.TAG", ".rustc_info.json"];

/// How many random bytes the token is made of; it is written as twice as many hex digits.
const TOKEN_BYTES: usize = 16;

/// How long the accept loop waits after a failed accept, so a lasting failure does not spin.
const ACCEPT_RETRY: Duration = Duration::from_millis(200);

/// The socket the agent listens on.
enum Socket {
    /// A Unix domain socket or a named pipe.
    Local(LocalListener),
    /// TCP on the loopback address.
    Tcp(TcpListener),
}

/// The two directions of one connection.
type Halves = (Box<dyn Read + Send>, Box<dyn Write + Send>);

/// A local socket connection shared by the thread that reads it and the thread that writes it.
struct SharedStream(Arc<LocalStream>);

impl Read for SharedStream {
    /// Reads from the connection.
    ///
    /// # Arguments
    ///
    /// * `buffer` - Where the bytes go.
    ///
    /// # Returns
    ///
    /// How many bytes were read; `0` at the end of the connection.
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        (&*self.0).read(buffer)
    }
}

impl Write for SharedStream {
    /// Writes to the connection.
    ///
    /// # Arguments
    ///
    /// * `buffer` - The bytes to write.
    ///
    /// # Returns
    ///
    /// How many bytes were written.
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        (&*self.0).write(buffer)
    }

    /// Sends what was written.
    ///
    /// # Returns
    ///
    /// `Ok(())` once it is sent.
    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

impl Socket {
    /// Waits for the next client.
    ///
    /// # Returns
    ///
    /// The connection's reading and writing halves.
    ///
    /// # Errors
    ///
    /// The I/O error of the accept, or of splitting the connection.
    fn accept(&self) -> io::Result<Halves> {
        match self {
            Socket::Local(listener) => {
                // A shared stream reads and writes at once, from two threads.
                let stream = Arc::new(listener.accept()?);

                Ok((
                    Box::new(SharedStream(stream.clone())),
                    Box::new(SharedStream(stream)),
                ))
            }
            Socket::Tcp(listener) => {
                let (stream, _) = listener.accept()?;

                // Replies are short lines: send each at once.
                stream.set_nodelay(true)?;

                Ok((Box::new(stream.try_clone()?), Box::new(stream)))
            }
        }
    }
}

/// Opens the socket, writes the connection file, and starts the thread that accepts clients.
///
/// # Returns
///
/// The agent the socket threads and the engines share, and the path of the connection file.
///
/// # Errors
///
/// An I/O error if no token could be made, neither kind of socket could be opened, the
/// connection file could not be written, or the thread could not be started.
pub(super) fn listen() -> io::Result<(Arc<Agent>, PathBuf)> {
    let token = new_token()?;
    let (socket, mut endpoint) = bind()?;
    let file = target_dir().join(CONNECTION_FILE);

    endpoint["protocol"] = json!(protocol::PROTOCOL_VERSION);
    endpoint["pid"] = json!(std::process::id());
    endpoint["token"] = json!(token);
    write_private(&file, &format!("{endpoint:#}\n"))?;

    let agent = Arc::new(Agent::new(token));
    let shared = agent.clone();

    thread::Builder::new()
        .name("pushrod-devtools".to_string())
        .spawn(move || accept_clients(&socket, &shared))?;

    Ok((agent, file))
}

/// Makes the token: random bytes from the operating system, as hex digits.
///
/// # Returns
///
/// The token.
///
/// # Errors
///
/// An I/O error if the operating system gives no random bytes.
fn new_token() -> io::Result<String> {
    let mut bytes = [0u8; TOKEN_BYTES];

    getrandom::fill(&mut bytes).map_err(io::Error::other)?;

    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Opens a local socket named after the process, or else a TCP socket on the loopback address.
///
/// # Returns
///
/// The socket, and how a client reaches it: `transport` with `name` and `namespaced`, or with
/// `address`.
///
/// # Errors
///
/// The I/O error of the TCP socket, if neither could be opened.
fn bind() -> io::Result<(Socket, Value)> {
    let name = format!("pushrod-devtools-{}.sock", std::process::id());

    match bind_local(&name) {
        Ok((listener, name, namespaced)) => Ok((
            Socket::Local(listener),
            json!({ "transport": "local_socket", "name": name, "namespaced": namespaced }),
        )),
        Err(error) => {
            log::debug!("no local socket for the devtools agent ({error}); using TCP");

            // Port 0: the system picks a free port.  Loopback only: nothing off this computer
            // can connect.
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let address = listener.local_addr()?.to_string();

            Ok((
                Socket::Tcp(listener),
                json!({ "transport": "tcp", "address": address }),
            ))
        }
    }
}

/// Opens a local socket: in the socket namespace where the system has one (Linux, Windows), or
/// as a file in the temporary folder.
///
/// # Arguments
///
/// * `name` - The socket's name.
///
/// # Returns
///
/// The listener, the name a client connects to, and whether that name is in the namespace
/// (`true`) or a file path (`false`).
///
/// # Errors
///
/// The I/O error of making the name or the socket.
fn bind_local(name: &str) -> io::Result<(LocalListener, String, bool)> {
    if GenericNamespaced::is_supported() {
        let listener = ListenerOptions::new()
            .name(name.to_ns_name::<GenericNamespaced>()?)
            .create_sync()?;

        return Ok((listener, name.to_string(), true));
    }

    let path = std::env::temp_dir().join(name);
    let listener = ListenerOptions::new()
        .name(path.as_path().to_fs_name::<GenericFilePath>()?)
        // A file left by an earlier process with the same ID is replaced.
        .try_overwrite(true)
        .create_sync()?;

    Ok((listener, path.to_string_lossy().into_owned(), false))
}

/// Returns the Cargo target directory the program was built in: the nearest folder above the
/// executable that holds one of Cargo's marker files.
///
/// # Returns
///
/// The directory, or `target` in the current directory when the executable is not in one.
fn target_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.ancestors()
                .skip(1)
                .find(|folder| {
                    TARGET_MARKERS
                        .iter()
                        .any(|file| folder.join(file).is_file())
                })
                .map(Path::to_path_buf)
        })
        .unwrap_or_else(|| PathBuf::from("target"))
}

/// Writes a file only its owner can read, where the system has such permissions, replacing an
/// older one.
///
/// # Arguments
///
/// * `path` - The file; its folder is made if needed.
/// * `text` - The contents.
///
/// # Errors
///
/// The I/O error of making the folder or writing the file.
fn write_private(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }

    // An older file may be readable by others: start from a new one.
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }

    let mut options = std::fs::OpenOptions::new();

    options.write(true).create_new(true);

    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);

    options.open(path)?.write_all(text.as_bytes())
}

/// Accepts clients until the process ends, each on threads of its own.
///
/// # Arguments
///
/// * `socket` - The listening socket.
/// * `agent` - The agent the clients talk to.
fn accept_clients(socket: &Socket, agent: &Arc<Agent>) {
    loop {
        let (reader, writer) = match socket.accept() {
            Ok(halves) => halves,
            Err(error) => {
                log::debug!("the devtools agent could not accept a client: {error}");
                thread::sleep(ACCEPT_RETRY);
                continue;
            }
        };
        let agent = agent.clone();
        let started = thread::Builder::new()
            .name("pushrod-devtools-client".to_string())
            .spawn(move || serve_client(&agent, reader, writer));

        if let Err(error) = started {
            log::debug!("no thread for a devtools client: {error}");
        }
    }
}

/// Serves one client until it disconnects: this thread reads its requests, and a second one
/// writes its replies and events, so a client that does not read never holds up the UI thread.
///
/// # Arguments
///
/// * `agent` - The agent.
/// * `reader` - The connection's reading half.
/// * `writer` - The connection's writing half.
fn serve_client(
    agent: &Arc<Agent>,
    reader: Box<dyn Read + Send>,
    mut writer: Box<dyn Write + Send>,
) {
    let (out, lines) = mpsc::channel::<String>();
    let client = Arc::new(Client::new(out));
    let writing = thread::Builder::new()
        .name("pushrod-devtools-writer".to_string())
        .spawn(move || {
            // Ends when the client is gone: every sender dropped, or the connection closed.
            for line in lines {
                let sent = writer
                    .write_all(line.as_bytes())
                    .and_then(|()| writer.write_all(b"\n"))
                    .and_then(|()| writer.flush());

                if sent.is_err() {
                    break;
                }
            }
        });

    if let Err(error) = writing {
        log::debug!("no writer thread for a devtools client: {error}");
        return;
    }

    agent.add_client(&client);
    converse(agent, BufReader::new(reader), &client);
    agent.remove_client(&client);
}

/// Reads a client's requests until it disconnects.  `hello` is answered here; nothing else is
/// accepted before a `hello` with the right token, and what is accepted goes to the UI thread.
///
/// # Arguments
///
/// * `agent` - The agent.
/// * `reader` - The client's lines.
/// * `client` - Where the replies go.
pub(super) fn converse(agent: &Arc<Agent>, mut reader: impl BufRead, client: &Arc<Client>) {
    let mut authorized = false;

    loop {
        let line = match read_line(&mut reader) {
            Ok(Some(line)) => line,
            Ok(None) => return,
            Err(error) => {
                client.send(protocol::reply(
                    &Value::Null,
                    Err(Failure::new(protocol::INVALID_REQUEST, error.to_string())),
                ));
                return;
            }
        };

        if line.trim().is_empty() {
            continue;
        }

        let call = match protocol::parse(&line) {
            Ok(call) => call,
            Err(failure) => {
                client.send(protocol::reply(&Value::Null, Err(failure)));
                continue;
            }
        };

        if call.method == "hello" {
            let greeting = agent.greet(&call.params);
            // A wrong token ends the connection: no second guess on it.
            let refused =
                matches!(&greeting, Err(failure) if failure.code == protocol::UNAUTHORIZED);

            authorized = greeting.is_ok();
            client.send(protocol::reply(&call.id, greeting));

            if refused {
                return;
            }
        } else if authorized {
            agent.submit(client, call);
        } else {
            client.send(protocol::reply(
                &call.id,
                Err(Failure::new(
                    protocol::UNAUTHORIZED,
                    "say hello with the token first",
                )),
            ));
        }
    }
}

/// Reads one line of at most [`MAX_LINE`](protocol::MAX_LINE) bytes.
///
/// # Arguments
///
/// * `reader` - The client's lines.
///
/// # Returns
///
/// The line, or `None` at the end of the connection.
///
/// # Errors
///
/// The I/O error of the connection, [`io::ErrorKind::InvalidData`] for a line that is not
/// UTF-8 or is too long.
fn read_line(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = String::new();
    let limit = protocol::MAX_LINE as u64 + 1;

    if reader.by_ref().take(limit).read_line(&mut line)? == 0 {
        return Ok(None);
    }

    if line.len() > protocol::MAX_LINE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a request is at most {} bytes", protocol::MAX_LINE),
        ));
    }

    Ok(Some(line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn tokens_are_hex_and_differ() {
        let first = new_token().unwrap();
        let second = new_token().unwrap();

        assert_eq!(first.len(), TOKEN_BYTES * 2);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn lines_are_read_one_at_a_time_until_the_end() {
        let mut reader = Cursor::new("one\ntwo");

        assert_eq!(read_line(&mut reader).unwrap().as_deref(), Some("one\n"));
        assert_eq!(read_line(&mut reader).unwrap().as_deref(), Some("two"));
        assert_eq!(read_line(&mut reader).unwrap(), None);
    }

    #[test]
    fn a_line_that_is_too_long_is_an_error() {
        let mut reader = Cursor::new("x".repeat(protocol::MAX_LINE + 10));

        assert_eq!(
            read_line(&mut reader).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn the_connection_file_replaces_an_older_one() {
        let folder =
            std::env::temp_dir().join(format!("pushrod-devtools-test-{}", std::process::id()));
        let file = folder.join("chassis/devtools.json");

        write_private(&file, "old").unwrap();
        write_private(&file, "new").unwrap();

        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            let mode = std::fs::metadata(&file).unwrap().permissions().mode();

            assert_eq!(mode & 0o077, 0, "only the owner reads the token");
        }

        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_target_directory_is_found_from_the_test_program() {
        // Cargo runs this test from `target/<profile>/deps`.
        let target = target_dir();

        assert!(
            TARGET_MARKERS
                .iter()
                .any(|file| target.join(file).is_file()),
            "{}",
            target.display()
        );
    }
}
