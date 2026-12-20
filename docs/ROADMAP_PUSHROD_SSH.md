# Roadmap: pushrod-ssh, the shared SSH layer

> App candidate [#633](https://github.com/KenSuenobu/rust-pushrod/issues/633). Written 2026-12-20; **its issues were created on 2026-12-20** (epics and tickets linked below, status: open). It is built before the [File Transfer](ROADMAP_FILE_TRANSFER.md) and [Remote Terminal](ROADMAP_REMOTE_TERMINAL.md) apps, which both use it, and is not yet in the Order of Execution.

## Description

> For 633, 634, and 635, let's create roadmaps for these projects.
>
> (#633: pushrod-ssh, the shared SSH layer for the SFTP client and the remote terminal.)

`pushrod-ssh` is a crate in this workspace that gives Pushrod applications SSH: connections with strict host-key checking, key, agent and password sign-in, `~/.ssh/config`, saved sessions with secrets in the system keyring, a shell channel for terminals, an SFTP file-system provider, and port forwarding. It wraps [`russh`](https://docs.rs/crate/russh/latest) and `russh-sftp` (pure Rust, so there is no C SSH library to package) and runs them off the UI thread. Two suite apps use it: File Transfer (#634) and Remote Terminal (#635).

## Guiding principles

- **Security first.** No home-grown cryptography: `russh` and RustCrypto do the cryptography, and this crate only configures them. Safe algorithms by default; legacy ones only per session, with a visible warning.
- **Strict host keys.** An unknown key is shown with its fingerprint before the first connection; a changed key refuses to connect, with a clear explanation, and is never accepted silently.
- **Secrets only in the keyring.** Passwords and passphrases go to the system keyring, never to a file, a log, or a crash report.
- **The UI never waits.** All network work runs on a background runtime; results come back to the UI thread as Pushrod events.
- **OpenSSH is the reference.** `~/.ssh/config`, `known_hosts` and the agent behave as OpenSSH users expect.
- **Fictional sample data only:** hosts like `host.example.com`, users like `user`, and addresses like name@example.com.

## How it fits together

```mermaid
flowchart TB
  subgraph App["A suite app (File Transfer, Remote Terminal)"]
    UI["Chassis forms on the shell"]
  end
  subgraph SSH["pushrod-ssh"]
    API["Connection, Session, Shell, Sftp, Forward"]
    RT["Tokio runtime on a worker thread"]
    CFG["~/.ssh/config, known_hosts, agent, keyring"]
  end
  UI -- "commands" --> API --> RT
  RT -- "events through the background-work bridge" --> UI
  RT --> RUSSH["russh + russh-sftp"] --> NET(("server"))
  CFG --> API
```

## MVP Definition

The MVP is what File Transfer needs for its MVP:

1. A connection opens off the UI thread and reports progress and errors as events (1.1, 1.2).
2. Host keys are checked against `known_hosts`, strictly (1.2).
3. Sign-in by key, agent and password works (1.3), and `~/.ssh/config` is read, including `ProxyJump` (1.4).
4. Saved sessions, with their secrets in the keyring (2.1, 2.2).
5. An SFTP file-system provider (3.2).
6. Tests against a real OpenSSH server in CI (4.1).

Remote Terminal adds the shell channel (3.1), forwarding (3.3, 3.4), key files (2.3) and keepalives (3.5).

## Decisions

| Decision | Outcome |
|---|---|
| SSH library | `russh` with `russh-sftp`, `aws-lc-rs` backend (its default); `ring` as a feature for platforms where aws-lc-rs doesn't build. |
| Key files | RustCrypto `ssh-key` for OpenSSH keys, `known_hosts` and fingerprints; PPK import through its `ppk` feature when it is released, otherwise a small fuzzed parser of our own. |
| Keyring | The `keyring` crate: Secret Service on Linux, Keychain on macOS, Credential Manager on Windows. |
| Async runtime | Tokio, inside this crate only; Pushrod itself stays runtime-free and receives results through the background-work bridge. |

## Epics

| Epic | Name | Goal | Issues | MVP issues |
|---|---|---|---|---|
| 1 | [Connect and sign in](#epic-1-connect-and-sign-in-703) | Open a connection off the UI thread, check the host key, and sign in the way OpenSSH users expect. | 4 | 4 |
| 2 | [Sessions and secrets](#epic-2-sessions-and-secrets-708) | Saved sessions, secrets kept only in the system keyring, and key files. | 3 | 2 |
| 3 | [Channels](#epic-3-channels-712) | A shell for terminals, an SFTP provider for file browsers, and port forwarding. | 5 | 1 |
| 4 | [Quality](#epic-4-quality-718) | A real server in CI, fuzzing, and documentation. | 3 | 2 |
| | **Total** | | **15** | **9** |

Issue titles follow `pushrod-ssh: [<epic>.<issue>] <title>`. Every issue also carries the `app` label; the roadmap's issues were created on 2026-12-20. Sizes: S about a day, M two to three days, L about a week (split before building).

---

## Epic 1: Connect and sign in ([#703](https://github.com/KenSuenobu/rust-pushrod/issues/703))

Open a connection off the UI thread, check the host key, and sign in the way OpenSSH users expect.

**Problem.** Everything else needs a connection that is safe and doesn't block the window.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [1.1](#11-crate-runtime-and-the-ui-bridge-704) ([#704](https://github.com/KenSuenobu/rust-pushrod/issues/704)) | Crate, runtime and the UI bridge | The `pushrod-ssh` crate, a Tokio runtime on a worker thread, and results posted to the UI thread as Pushrod events. | `pushrod-ssh`, `app-candidate`, `core`, `size/M` | N | Y | M | `pushrod-ssh/ (new)` |
| [1.2](#12-connections-and-host-key-verification-705) ([#705](https://github.com/KenSuenobu/rust-pushrod/issues/705)) | Connections and host-key verification | Open and close a connection with progress events, and check the server's key against `known_hosts`, strictly. | `pushrod-ssh`, `app-candidate`, `security`, `size/M` | N | Y | M | `pushrod-ssh/src/connect.rs`, `pushrod-ssh/src/host_keys.rs` |
| [1.3](#13-sign-in-keys-agent-password-keyboard-interactive-706) ([#706](https://github.com/KenSuenobu/rust-pushrod/issues/706)) | Sign in: keys, agent, password, keyboard-interactive | Every common sign-in method, in OpenSSH's order, with prompts sent to the app as events. | `pushrod-ssh`, `app-candidate`, `security`, `size/M` | Y | Y | M | `pushrod-ssh/src/auth.rs` |
| [1.4](#14-sshconfig-aliases-users-ports-identities-proxyjump-707) ([#707](https://github.com/KenSuenobu/rust-pushrod/issues/707)) | `~/.ssh/config`: aliases, users, ports, identities, ProxyJump | Read the OpenSSH client config so a host alias works the same as in a terminal. | `pushrod-ssh`, `app-candidate`, `usability`, `size/M` | Y | Y | M | `pushrod-ssh/src/config.rs` |

### 1.1: Crate, runtime and the UI bridge ([#704](https://github.com/KenSuenobu/rust-pushrod/issues/704))

**Problem Statement.** SSH is asynchronous and slow; Pushrod is single-threaded and must never wait.

**Solution / Scope.**

- New workspace crate `pushrod-ssh`, published with the other crates.
- A runtime owned by the crate on one worker thread; a `SshClient` handle sends commands to it and receives events.
- Events reach the UI thread through Pushrod's background-work bridge; **that bridge (Chassis v3 14.1) is pulled forward** as a `pushrod:` issue before this one.
- Cancellation: every operation returns a handle that cancels it; closing a window cancels its connections.

**Acceptance Criteria.**

- [ ] A command runs on the worker and its result arrives as an event, without blocking the window
- [ ] Cancelling an operation stops it and reports cancelled
- [ ] No Tokio types in the public API

**Parallelism / Dependencies.** First. Needs Pushrod's background-work bridge (Chassis v3 14.1) pulled forward.

**Technical Stack.** Rust, `russh`, Tokio

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 1.2: Connections and host-key verification ([#705](https://github.com/KenSuenobu/rust-pushrod/issues/705))

**Problem Statement.** A connection is the start of everything, and an unchecked host key is the classic SSH mistake.

**Solution / Scope.**

- Connect by host, port and user, with timeouts and progress events (resolving, connecting, key exchange, signing in).
- Check the host key against `~/.ssh/known_hosts` (hashed entries too). Unknown: an event carrying the fingerprint (SHA-256) and key type for the app to show; accepted keys are written back in OpenSSH format. Changed: refuse, with both fingerprints in the error.
- Safe algorithms by default (per `russh`'s recommended list); legacy ones only when a session enables them, flagged in its status.

**Acceptance Criteria.**

- [ ] A new host produces an unknown-key event with its fingerprint; accepting it records it in `known_hosts`
- [ ] A changed host key refuses to connect
- [ ] Legacy algorithms are off unless the session enables them

**Parallelism / Dependencies.** After 1.1.

**Technical Stack.** Rust, `russh`, Tokio

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 1.3: Sign in: keys, agent, password, keyboard-interactive ([#706](https://github.com/KenSuenobu/rust-pushrod/issues/706))

**Problem Statement.** Users sign in with keys, an agent, passwords or one-time codes, and expect them tried in a sensible order.

**Solution / Scope.**

- Methods: public key (OpenSSH key files, with passphrase prompts), the system `ssh-agent` (`SSH_AUTH_SOCK`), password, and keyboard-interactive (one-time codes).
- Order follows the session, then `~/.ssh/config`, then OpenSSH's default.
- Prompts (passphrase, password, codes) are events the app answers; answers are never logged.

**Acceptance Criteria.**

- [ ] Key, agent, password and keyboard-interactive sign-in work against the CI server
- [ ] Prompts arrive as events and answers are never written anywhere
- [ ] The method used is reported in the connection status

**Parallelism / Dependencies.** After 1.2. Parallel with 1.4.

**Technical Stack.** Rust, `russh`, Tokio

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 1.4: `~/.ssh/config`: aliases, users, ports, identities, ProxyJump ([#707](https://github.com/KenSuenobu/rust-pushrod/issues/707))

**Problem Statement.** People keep their hosts in `~/.ssh/config`; an app that ignores it feels broken.

**Solution / Scope.**

- Parse `Host` and `Match host` blocks, `HostName`, `User`, `Port`, `IdentityFile`, `IdentitiesOnly`, `ProxyJump`, `ServerAliveInterval`, `Include`.
- `ProxyJump`: connect through one or more jump hosts, each with its own host-key check.
- List the aliases for apps to offer; unsupported options are reported, not ignored silently.

**Acceptance Criteria.**

- [ ] A host alias connects with the config's user, port and identity
- [ ] `ProxyJump` through one and two jump hosts works, each host key checked
- [ ] Unsupported options are listed in the session's status

**Parallelism / Dependencies.** After 1.1. Parallel with 1.3.

**Technical Stack.** Rust

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

---

## Epic 2: Sessions and secrets ([#708](https://github.com/KenSuenobu/rust-pushrod/issues/708))

Saved sessions, secrets kept only in the system keyring, and key files.

**Problem.** Both apps start from a list of saved sessions, and both must keep secrets safe.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [2.1](#21-session-store-709) ([#709](https://github.com/KenSuenobu/rust-pushrod/issues/709)) | Session store | Saved sessions (host, user, port, method, options, folder) in the app's config directory, shared by both apps. | `pushrod-ssh`, `app-candidate`, `usability`, `size/S` | Y | Y | S | `pushrod-ssh/src/sessions.rs` |
| [2.2](#22-secrets-in-the-system-keyring-710) ([#710](https://github.com/KenSuenobu/rust-pushrod/issues/710)) | Secrets in the system keyring | Remember passwords and passphrases only in the system keyring, if the user asks. | `pushrod-ssh`, `app-candidate`, `security`, `size/S` | Y | Y | S | `pushrod-ssh/src/secrets.rs` |
| [2.3](#23-key-files-openssh-ppk-import-generation-711) ([#711](https://github.com/KenSuenobu/rust-pushrod/issues/711)) | Key files: OpenSSH, PPK import, generation | Read OpenSSH keys, import PuTTY `.ppk` keys, and generate new keys. | `pushrod-ssh`, `app-candidate`, `security`, `size/M` | Y | N | M | `pushrod-ssh/src/keys.rs` |

### 2.1: Session store ([#709](https://github.com/KenSuenobu/rust-pushrod/issues/709))

**Problem Statement.** A session list is the front door of both apps.

**Solution / Scope.**

- A session: name, folder, host or `~/.ssh/config` alias, user, port, sign-in method, key file, options (keepalive, legacy algorithms, forwarding).
- Stored as a readable TOML file in the user config directory, shared between File Transfer and Remote Terminal.
- No secret is ever in the file.

**Acceptance Criteria.**

- [ ] Sessions round-trip through the file
- [ ] Both apps see the same sessions
- [ ] No secret appears in the file (test)

**Parallelism / Dependencies.** After 1.1.

**Technical Stack.** Rust, `serde`, `toml`

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 2.2: Secrets in the system keyring ([#710](https://github.com/KenSuenobu/rust-pushrod/issues/710))

**Problem Statement.** Users want to save passwords; files are the wrong place.

**Solution / Scope.**

- "Remember" on a prompt stores the secret in the keyring (Secret Service, Keychain, Credential Manager), keyed by session.
- "Forget" removes it; deleting a session removes its secrets.
- If no keyring is available, nothing is saved, and the app says why.
- Secrets are zeroed in memory after use where the libraries allow.

**Acceptance Criteria.**

- [ ] A remembered password signs in without a prompt next time
- [ ] Forgetting it, or deleting the session, removes it from the keyring
- [ ] Without a keyring, nothing is stored and the user is told

**Parallelism / Dependencies.** After 2.1.

**Technical Stack.** Rust, `keyring`, `zeroize`

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 2.3: Key files: OpenSSH, PPK import, generation ([#711](https://github.com/KenSuenobu/rust-pushrod/issues/711))

**Problem Statement.** People moving from PuTTY bring `.ppk` keys; new users need a key generated.

**Solution / Scope.**

- OpenSSH private and public keys through RustCrypto `ssh-key`, encrypted keys with passphrases.
- PPK v2 and v3 import to OpenSSH format (through `ssh-key`'s `ppk` feature when released; otherwise a small parser, fuzzed).
- Generate Ed25519 (default), ECDSA and RSA (3072 bits or more) keys, with a passphrase, and show the public key and fingerprint.

**Acceptance Criteria.**

- [ ] OpenSSH keys load, with and without passphrases
- [ ] A `.ppk` v2 and a v3 file import and sign in
- [ ] Generated keys sign in to the CI server

**Parallelism / Dependencies.** After 1.3.

**Technical Stack.** Rust, `ssh-key`

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

---

## Epic 3: Channels ([#712](https://github.com/KenSuenobu/rust-pushrod/issues/712))

A shell for terminals, an SFTP provider for file browsers, and port forwarding.

**Problem.** The two apps need different channels from the same connection.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [3.1](#31-shell-channel-with-a-pty-713) ([#713](https://github.com/KenSuenobu/rust-pushrod/issues/713)) | Shell channel with a PTY | Open an interactive shell with a terminal type and size, as a byte stream with resize. | `pushrod-ssh`, `app-candidate`, `core`, `size/S` | Y | N | S | `pushrod-ssh/src/shell.rs` |
| [3.2](#32-sftp-file-system-provider-714) ([#714](https://github.com/KenSuenobu/rust-pushrod/issues/714)) | SFTP file-system provider | Folders, file metadata and streamed reads and writes over SFTP, behind a file-system provider interface. | `pushrod-ssh`, `app-candidate`, `core`, `size/M` | Y | Y | M | `pushrod-ssh/src/sftp.rs` |
| [3.3](#33-port-forwarding-local-remote-dynamic-715) ([#715](https://github.com/KenSuenobu/rust-pushrod/issues/715)) | Port forwarding: local, remote, dynamic | Forward ports through a connection, with each forward's status as events. | `pushrod-ssh`, `app-candidate`, `networking`, `size/M` | Y | N | M | `pushrod-ssh/src/forward.rs` |
| [3.4](#34-agent-and-x11-forwarding-716) ([#716](https://github.com/KenSuenobu/rust-pushrod/issues/716)) | Agent and X11 forwarding | Forward the SSH agent and X11, both off by default, per session. | `pushrod-ssh`, `app-candidate`, `security`, `networking`, `size/S` | Y | N | S | `pushrod-ssh/src/forward.rs` |
| [3.5](#35-keepalives-reconnect-and-status-717) ([#717](https://github.com/KenSuenobu/rust-pushrod/issues/717)) | Keepalives, reconnect and status | Keep idle connections open, notice dead ones, and offer to reconnect. | `pushrod-ssh`, `app-candidate`, `reliability`, `size/S` | Y | N | S | `pushrod-ssh/src/connect.rs` |

### 3.1: Shell channel with a PTY ([#713](https://github.com/KenSuenobu/rust-pushrod/issues/713))

**Problem Statement.** Remote Terminal needs a byte stream it can feed to the terminal emulator.

**Solution / Scope.**

- Request a PTY (terminal type, columns and rows, modes) and a shell or a command.
- A stream of bytes both ways, window-size changes, and exit status.

**Acceptance Criteria.**

- [ ] A shell opens, resizes and reports its exit status
- [ ] Output arrives in order under load

**Parallelism / Dependencies.** After 1.3.

**Technical Stack.** Rust, `russh`, Tokio

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 3.2: SFTP file-system provider ([#714](https://github.com/KenSuenobu/rust-pushrod/issues/714))

**Problem Statement.** File Transfer, and later Files, need remote folders that look like local ones.

**Solution / Scope.**

- Through `russh-sftp`: list, stat, read and write in chunks with progress, rename, delete, make folders, set permissions and times, follow links.
- Implements the file-system provider interface File Transfer defines with the suite's Files app (File Transfer 2.1).
- Large files stream; nothing loads a whole file into memory.

**Acceptance Criteria.**

- [ ] All operations work against the CI server
- [ ] A 2 GB file streams with steady memory
- [ ] Errors map to clear causes (permission, missing, full disk)

**Parallelism / Dependencies.** After 1.3. The interface comes from File Transfer 2.1.

**Technical Stack.** Rust, `russh-sftp`

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 3.3: Port forwarding: local, remote, dynamic ([#715](https://github.com/KenSuenobu/rust-pushrod/issues/715))

**Problem Statement.** Port forwarding is one of the most used features of PuTTY-style clients.

**Solution / Scope.**

- Local (`-L`), remote (`-R`) and dynamic SOCKS5 (`-D`) forwards, added and removed while connected.
- Local listeners bind to localhost unless the session says otherwise, with a warning.
- Status per forward: listening, active connections, errors.

**Acceptance Criteria.**

- [ ] Each kind of forward carries traffic in a test
- [ ] Forwards are added and removed while connected
- [ ] Binding beyond localhost needs the session to say so

**Parallelism / Dependencies.** After 1.3.

**Technical Stack.** Rust, `russh`, Tokio

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 3.4: Agent and X11 forwarding ([#716](https://github.com/KenSuenobu/rust-pushrod/issues/716))

**Problem Statement.** Some users need them; both are risky on untrusted servers.

**Solution / Scope.**

- Agent forwarding and X11 forwarding (to the local X server or XWayland), off by default, enabled per session with a warning that explains the risk.

**Acceptance Criteria.**

- [ ] Both work when enabled and are off by default
- [ ] The session shows that they are on

**Parallelism / Dependencies.** After 3.3.

**Technical Stack.** Rust, `russh`, Tokio

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 3.5: Keepalives, reconnect and status ([#717](https://github.com/KenSuenobu/rust-pushrod/issues/717))

**Problem Statement.** Idle connections drop behind firewalls, and users want to know why.

**Solution / Scope.**

- Keepalives from the session or `ServerAliveInterval`; a dead connection is detected and reported.
- Reconnect on request, restoring forwards; never automatically re-sending input.

**Acceptance Criteria.**

- [ ] An idle connection stays open with keepalives
- [ ] A dropped connection is reported within the keepalive window
- [ ] Reconnect restores forwards

**Parallelism / Dependencies.** After 1.2.

**Technical Stack.** Rust, `russh`, Tokio

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

---

## Epic 4: Quality ([#718](https://github.com/KenSuenobu/rust-pushrod/issues/718))

A real server in CI, fuzzing, and documentation.

**Problem.** SSH code that isn't tested against a real server, and fuzzed, can't be trusted.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [4.1](#41-a-real-openssh-server-in-ci-719) ([#719](https://github.com/KenSuenobu/rust-pushrod/issues/719)) | A real OpenSSH server in CI | Run OpenSSH in a container in CI with test users, keys, a jump host, and SFTP. | `pushrod-ssh`, `app-candidate`, `ci`, `test`, `size/M` | Y | Y | M | `.github/workflows/ssh.yml`, `pushrod-ssh/tests/` |
| [4.2](#42-fuzzing-and-a-security-review-720) ([#720](https://github.com/KenSuenobu/rust-pushrod/issues/720)) | Fuzzing and a security review | Fuzz every parser and write down the security model. | `pushrod-ssh`, `app-candidate`, `security`, `test`, `size/M` | Y | N | M | `fuzz/`, `pushrod-ssh/SECURITY.md` |
| [4.3](#43-documentation-and-an-example-721) ([#721](https://github.com/KenSuenobu/rust-pushrod/issues/721)) | Documentation and an example | The `pushrod-ssh` guide and a small example app. | `pushrod-ssh`, `app-candidate`, `documentation`, `size/S` | N | Y | S | `pushrod-docs/docs/ssh/`, `examples/ssh_list.rs` |

### 4.1: A real OpenSSH server in CI ([#719](https://github.com/KenSuenobu/rust-pushrod/issues/719))

**Problem Statement.** Unit tests can't prove interoperability.

**Solution / Scope.**

- A container with OpenSSH, test users (key, password, one-time code), a second container as a jump host, and SFTP.
- Integration tests for every MVP feature run against it on Linux CI.
- Test keys are generated per run; nothing secret is committed.

**Acceptance Criteria.**

- [ ] Integration tests run against the container in CI
- [ ] Keys are generated per run

**Parallelism / Dependencies.** After 1.1. Parallel with the rest.

**Technical Stack.** Docker, GitHub Actions, OpenSSH

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 4.2: Fuzzing and a security review ([#720](https://github.com/KenSuenobu/rust-pushrod/issues/720))

**Problem Statement.** Config files, `known_hosts`, keys and server data are untrusted input.

**Solution / Scope.**

- Fuzz targets for `~/.ssh/config`, `known_hosts`, PPK and session files, run in CI like the existing fuzzing.
- `pushrod-ssh/SECURITY.md`: what is trusted, what isn't, how secrets are handled, how to report a vulnerability.
- `cargo-deny` covers the new dependencies.

**Acceptance Criteria.**

- [ ] Fuzz targets run in CI
- [ ] The security model is written and linked from the docs
- [ ] `cargo-deny` passes

**Parallelism / Dependencies.** After 2.3.

**Technical Stack.** Rust, `cargo-fuzz`

**Documentation.** The `pushrod-ssh` guide in `pushrod-docs/docs/ssh/`.

### 4.3: Documentation and an example ([#721](https://github.com/KenSuenobu/rust-pushrod/issues/721))

**Problem Statement.** Developers need to see the API in use.

**Solution / Scope.**

- Guide pages: connecting, host keys, sign-in, sessions, SFTP, forwarding, security.
- An example that connects to a session and lists a remote folder in a Pushrod window.

**Acceptance Criteria.**

- [ ] Pages published with the docs site
- [ ] The example builds and runs against the CI server

**Parallelism / Dependencies.** After 3.2.

**Technical Stack.** Rust, `russh`, Tokio

**Documentation.** This issue is the documentation.

## Work to be done in order

| Order | Issue | Title | Size | MVP | Parallel | After |
|---|---|---|---|---|---|---|
| 1 | 1.1 | Crate, runtime and the UI bridge | M | Y | N | Pushrod background-work bridge |
| 2 | 4.1 | A real OpenSSH server in CI | M | Y | Y | 1.1 |
| 3 | 1.2 | Connections and host-key verification | M | Y | N | 1.1 |
| 4 | 1.3 | Sign in: keys, agent, password, keyboard-interactive | M | Y | Y | 1.2 |
| 5 | 1.4 | `~/.ssh/config`: aliases, users, ports, identities, ProxyJump | M | Y | Y | 1.1 |
| 6 | 2.1 | Session store | S | Y | Y | 1.1 |
| 7 | 2.2 | Secrets in the system keyring | S | Y | Y | 2.1 |
| 8 | 3.2 | SFTP file-system provider | M | Y | Y | 1.3, File Transfer 2.1 |
| 9 | 4.3 | Documentation and an example | S | Y | N | 3.2 |
| 10 | 3.1 | Shell channel with a PTY | S | N | Y | 1.3 |
| 11 | 3.5 | Keepalives, reconnect and status | S | N | Y | 1.2 |
| 12 | 2.3 | Key files: OpenSSH, PPK import, generation | M | N | Y | 1.3 |
| 13 | 3.3 | Port forwarding: local, remote, dynamic | M | N | Y | 1.3 |
| 14 | 3.4 | Agent and X11 forwarding | S | N | Y | 3.3 |
| 15 | 4.2 | Fuzzing and a security review | M | N | Y | 2.3 |

The first nine are the MVP, which File Transfer's MVP needs. 3.1, 3.3 to 3.5 and 2.3 come when Remote Terminal starts.

## Open questions

- **Where the crate lives.** In this workspace (recommended, beside the apps) or as its own repository. It has no SDL dependency, so it could serve non-Pushrod apps too.
- **`ring` or `aws-lc-rs`.** `aws-lc-rs` is `russh`'s default and fastest; it needs a C toolchain and CMake to build, which matters for the Flatpak and Windows builds.
- **FIDO security keys (`sk-*`).** Useful for teams with hardware keys; later, if asked for.

## Sources

- [russh](https://docs.rs/crate/russh/latest) (docs.rs): async SSH client and server for Tokio; safe algorithms by default, legacy opt-in; `russh-sftp` provides SFTP.
- [ssh-key](https://docs.rs/crate/ssh-key/latest) (RustCrypto): OpenSSH keys, `known_hosts`, fingerprints and key generation; a `ppk` feature in the 0.7 pre-releases.
- [ssh_config(5)](https://man.openbsd.org/ssh_config) (OpenBSD manual): the client configuration format.
- The Desktop App Suite roadmap ([`ROADMAP_DESKTOP_APP_SUITE.md`](ROADMAP_DESKTOP_APP_SUITE.md)) and the Chassis v3 roadmap ([`ROADMAP_CHASSIS_V3.md`](ROADMAP_CHASSIS_V3.md), 14.1 background-work bridge).
