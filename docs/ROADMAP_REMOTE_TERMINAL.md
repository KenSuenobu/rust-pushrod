# Roadmap: Remote Terminal, a session-first SSH, Telnet and serial client

> App candidate [#635](https://github.com/KenSuenobu/rust-pushrod/issues/635). Written 2026-12-20; **its issues were created on 2026-12-20** (epics and tickets linked below, status: open). A Desktop App Suite app ([`ROADMAP_DESKTOP_APP_SUITE.md`](ROADMAP_DESKTOP_APP_SUITE.md)), built on the suite's Terminal core (Suite Epic 9) and [pushrod-ssh](ROADMAP_PUSHROD_SSH.md); not yet in the Order of Execution.

## Description

> For 633, 634, and 635, let's create roadmaps for these projects.
>
> (#635: Remote terminal, a modern PuTTY-style client for SSH, Telnet and serial.)

**Remote Terminal** is a session-first client: a list of saved connections (SSH, Telnet, raw TCP, serial and local shells), each opening in a tab, with port forwarding and key tools built in. PuTTY is still maintained (0.85, August 2026); what people ask for is a modern take on its idea, with tabs, a better session manager and today's UI. Remote Terminal is that, for the suite, using none of PuTTY's name or branding.

## Guiding principles

- **Sessions first.** The session list is the app's home; a terminal is what a session opens.
- **One terminal core.** Emulation, drawing and keyboard input come from the suite's Terminal (Suite 9.3 to 9.5), so both apps get the same fixes.
- **Safe defaults.** Strict host keys, and agent and X11 forwarding off unless a session turns them on, with the risk explained (pushrod-ssh).
- **The suite's rules.** Shell, menus, shortcuts, settings and the find bar come from the suite; Copy and Paste never clash with programs.
- **Built with Chassis.** Every window, dialog and panel is a Chassis form.
- **Fictional sample data only:** `host.example.com`, `/dev/ttyUSB0`, name@example.com.

## How it fits together

```mermaid
flowchart TB
  SL["Session list"] --> TAB["Tab"]
  TAB --> CORE["Suite Terminal core (9.3 emulation, 9.4 view, 9.5 keys)"]
  CORE <--> BS["Byte stream"]
  BS --> SSH["SSH shell (pushrod-ssh 3.1)"] & TEL["Telnet"] & RAW["Raw TCP"] & SER["Serial (serialport)"] & PTY["Local shell (Suite 9.2)"]
  SSH --> FWD["Forwarding (pushrod-ssh 3.3, 3.4)"]
```

```text
┌ Remote Terminal ──────────────────────────────────────────────── ─ □ ✕ ┐
│ Remote Terminal  Edit  View  Session  Window  Help                       │
├──────────────┬───────────────────────────────────────────────────────────┤
│ Sessions     │ [web-01 ×] [router ×] [ttyUSB0 ×]                          │
│ ▾ Servers    │ user@web-01:~$ uptime                                      │
│   web-01     │  10:02:11 up 12 days,  2 users,  load average: 0.04        │
│   db-01      │ user@web-01:~$ █                                           │
│ ▾ Devices    │                                                            │
│   ttyUSB0    │                                                            │
├──────────────┴───────────────────────────────────────────────────────────┤
│ SSH · web-01 · 120×32 · forwards: L 8080→localhost:80 ● · keepalive 30 s │
└──────────────────────────────────────────────────────────────────────────┘
```

## MVP Definition

The MVP is the first release, Linux first:

1. A session list (with `~/.ssh/config` hosts) and sessions in tabs (1.2 to 1.4).
2. The suite's terminal core over a byte stream, with per-session terminal settings (2.1, 2.2).
3. SSH and serial connections (3.1, 3.4).
4. Local port forwarding at least, with status (4.1).
5. A Flatpak (1.5), conformance tests (6.1) and documentation (6.2).

## Decisions

| Decision | Outcome |
|---|---|
| Where it lives | `pushrod-apps/remote-terminal/`, in the suite workspace. |
| Terminal emulation | The suite's Terminal core (Suite 9.3). If that core is built on `alacritty_terminal` (Apache-2.0, used by COSMIC Terminal), both apps share it; the decision is made in Suite 9.3. |
| Linux packaging | Flatpak: network, read-only `~/.ssh`, the `ssh-auth` socket, the keyring portal, and serial devices (`--device=all`, justified; or the serial portal if one exists by then). |
| Name | "Remote Terminal", in the suite's plain naming. No PuTTY name, icon or branding. |

## Epics

| Epic | Name | Goal | Issues | MVP issues |
|---|---|---|---|---|
| 1 | [The app and its sessions](#epic-1-the-app-and-its-sessions-744) | The window, the session manager, tabs, and the Flatpak. | 5 | 5 |
| 2 | [The terminal](#epic-2-the-terminal-750) | The suite's terminal core on any byte stream, with per-session settings and logging. | 3 | 2 |
| 3 | [Connections](#epic-3-connections-754) | SSH, Telnet, raw TCP, serial and local shells, all as byte streams. | 5 | 2 |
| 4 | [Forwarding and keys](#epic-4-forwarding-and-keys-760) | Port forwarding with visible status, risky forwards explained, and key tools. | 3 | 1 |
| 5 | [Later](#epic-5-later-764) | Features after the first release. | 1 | 0 |
| 6 | [Quality and release](#epic-6-quality-and-release-766) | Conformance tests, documentation and the first release. | 2 | 2 |
| | **Total** | | **19** | **12** |

Issue titles follow `remote-terminal: [<epic>.<issue>] <title>`. Every issue also carries the `app` label; the roadmap's issues were created on 2026-12-20. Sizes: S about a day, M two to three days, L about a week (split before building).

---

## Epic 1: The app and its sessions ([#744](https://github.com/KenSuenobu/rust-pushrod/issues/744))

The window, the session manager, tabs, and the Flatpak.

**Problem.** The session list is what users meet first and use most.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [1.1](#11-project-and-window-on-the-shell-745) ([#745](https://github.com/KenSuenobu/rust-pushrod/issues/745)) | Project and window on the shell | The app in the suite workspace: a window on the shell with a session sidebar, tabs and a status bar. | `app`, `app-candidate`, `chassis`, `size/S` | N | Y | S | `pushrod-apps/remote-terminal/` |
| [1.2](#12-session-manager-746) ([#746](https://github.com/KenSuenobu/rust-pushrod/issues/746)) | Session manager | Create, edit, organize and search sessions of every kind. | `app`, `app-candidate`, `usability`, `size/M` | N | Y | M | `pushrod-apps/remote-terminal/src/sessions/` |
| [1.3](#13-import-hosts-from-sshconfig-747) ([#747](https://github.com/KenSuenobu/rust-pushrod/issues/747)) | Import hosts from `~/.ssh/config` | Show `~/.ssh/config` hosts as sessions, and import PuTTY sessions from a `.reg` export. | `app`, `app-candidate`, `usability`, `size/S` | Y | Y | S | `pushrod-apps/remote-terminal/src/sessions/import.rs` |
| [1.4](#14-tabs-and-windows-748) ([#748](https://github.com/KenSuenobu/rust-pushrod/issues/748)) | Tabs and windows | Several sessions per window in tabs, with clear connection state. | `app`, `app-candidate`, `usability`, `size/S` | N | Y | S | `pushrod-apps/remote-terminal/src/tabs.rs` |
| [1.5](#15-flatpak-749) ([#749](https://github.com/KenSuenobu/rust-pushrod/issues/749)) | Flatpak | Package with network, `~/.ssh`, the agent socket, the keyring and serial access, each justified. | `app`, `app-candidate`, `packaging`, `size/S` | Y | Y | S | `pushrod-apps/remote-terminal/flatpak/` |

### 1.1: Project and window on the shell ([#745](https://github.com/KenSuenobu/rust-pushrod/issues/745))

**Problem Statement.** The app needs its place in the suite.

**Solution / Scope.**

- A Chassis project on the application shell (Suite Epic 1): standard menus plus a Session menu, a sidebar, a tab area and a status bar.
- Mockups first in `docs/mockups/`.

**Acceptance Criteria.**

- [ ] The window opens with the shell's menus
- [ ] It matches its mockup

**Parallelism / Dependencies.** After Suite Epic 1 and Suite 3.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 1.2: Session manager ([#746](https://github.com/KenSuenobu/rust-pushrod/issues/746))

**Problem Statement.** PuTTY's session list is its best-known feature and its most dated one.

**Solution / Scope.**

- Mockup first.
- A sidebar of sessions in folders, with search, drag to reorder, duplicate, and per-session settings in a dialog with sections (connection, sign-in, terminal, forwarding, logging).
- SSH sessions use `pushrod-ssh`'s store (shared with File Transfer); Telnet, raw, serial and local sessions add their own fields to the same file.
- Open in a new tab (Return) or a new window.

**Acceptance Criteria.**

- [ ] Sessions of each kind are created, edited, foldered and searched
- [ ] SSH sessions appear in File Transfer too
- [ ] The manager matches its mockup

**Parallelism / Dependencies.** After 1.1 and pushrod-ssh 2.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 1.3: Import hosts from `~/.ssh/config` ([#747](https://github.com/KenSuenobu/rust-pushrod/issues/747))

**Problem Statement.** Users already have their hosts somewhere.

**Solution / Scope.**

- `~/.ssh/config` aliases appear in a read-only folder, kept in sync.
- Import PuTTY sessions from a Windows registry export (`.reg`) or PuTTY's Unix `~/.putty/sessions` folder: host, port, user, protocol, key file.

**Acceptance Criteria.**

- [ ] Config hosts appear and update when the file changes
- [ ] A PuTTY `.reg` export and a `~/.putty/sessions` folder import

**Parallelism / Dependencies.** After 1.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 1.4: Tabs and windows ([#748](https://github.com/KenSuenobu/rust-pushrod/issues/748))

**Problem Statement.** Tabs are the most requested missing feature in PuTTY-style clients.

**Solution / Scope.**

- Tabs (from Suite 9.6) with state marks: connecting, connected, disconnected; reconnect from a disconnected tab; drag a tab to a new window; duplicate a session.

**Acceptance Criteria.**

- [ ] Tabs show their state and reconnect
- [ ] A tab dragged out becomes a window

**Parallelism / Dependencies.** After 1.2 and 2.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 1.5: Flatpak ([#749](https://github.com/KenSuenobu/rust-pushrod/issues/749))

**Problem Statement.** Pop!_OS installs from Flathub.

**Solution / Scope.**

- A manifest from the suite's packaging, with each permission explained; serial devices listed as the one broad permission, and why.
- `.desktop`, icons, AppStream metadata.

**Acceptance Criteria.**

- [ ] The Flatpak runs SSH and serial sessions on Pop!_OS
- [ ] Every permission has a written reason

**Parallelism / Dependencies.** After 3.4 and Suite 3.3.

**Technical Stack.** Flatpak

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

---

## Epic 2: The terminal ([#750](https://github.com/KenSuenobu/rust-pushrod/issues/750))

The suite's terminal core on any byte stream, with per-session settings and logging.

**Problem.** Suite 9 builds a terminal for local shells; here the same core must run over SSH, Telnet and serial.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [2.1](#21-the-terminal-core-over-a-byte-stream-751) ([#751](https://github.com/KenSuenobu/rust-pushrod/issues/751)) | The terminal core over a byte stream | Connect the suite's terminal emulation, view and keyboard input to any connection, not only a local PTY. | `app`, `app-candidate`, `core`, `size/M` | N | Y | M | `pushrod-apps/remote-terminal/src/stream.rs` |
| [2.2](#22-per-session-terminal-settings-752) ([#752](https://github.com/KenSuenobu/rust-pushrod/issues/752)) | Per-session terminal settings | Terminal type, character set, colors, font, bell, backspace and scrollback per session. | `app`, `app-candidate`, `usability`, `size/S` | Y | Y | S | `pushrod-apps/remote-terminal/src/settings.rs` |
| [2.3](#23-session-logging-753) ([#753](https://github.com/KenSuenobu/rust-pushrod/issues/753)) | Session logging | Log a session's output, or all traffic, to a file. | `app`, `app-candidate`, `usability`, `size/S` | Y | N | S | `pushrod-apps/remote-terminal/src/log.rs` |

### 2.1: The terminal core over a byte stream ([#751](https://github.com/KenSuenobu/rust-pushrod/issues/751))

**Problem Statement.** Remote sessions are byte streams with a size, not processes.

**Solution / Scope.**

- A `TerminalStream` interface (read, write, resize, closed) that the suite's core (9.3 to 9.5) drives; implementations for each connection kind in Epic 3.
- Resize sends the new size where the protocol allows it (SSH window change, Telnet NAWS).

**Acceptance Criteria.**

- [ ] The core runs over an SSH shell and a test stream
- [ ] Resizing reaches the server

**Parallelism / Dependencies.** After Suite 9.3 to 9.5 and pushrod-ssh 3.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 2.2: Per-session terminal settings ([#752](https://github.com/KenSuenobu/rust-pushrod/issues/752))

**Problem Statement.** Old switches and routers need different settings from a modern server.

**Solution / Scope.**

- Per session: `TERM` value, character set (UTF-8, ISO-8859-x, CP437), backspace key (DEL or ^H), bell (none, visual, sound), font and size, colors (from Suite 9.7 profiles), scrollback length.

**Acceptance Criteria.**

- [ ] Each setting changes behavior in a test session
- [ ] Settings round-trip through the session file

**Parallelism / Dependencies.** After 2.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 2.3: Session logging ([#753](https://github.com/KenSuenobu/rust-pushrod/issues/753))

**Problem Statement.** Logs are how people record what they did on a device.

**Solution / Scope.**

- Off, printable output, or all traffic; file name pattern with host and date; never logs typed passwords (input logging off by default, with a warning).

**Acceptance Criteria.**

- [ ] Output logging writes the session's text
- [ ] Input logging is off unless chosen

**Parallelism / Dependencies.** After 2.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

---

## Epic 3: Connections ([#754](https://github.com/KenSuenobu/rust-pushrod/issues/754))

SSH, Telnet, raw TCP, serial and local shells, all as byte streams.

**Problem.** PuTTY-style clients are valued for reaching everything, from cloud servers to a router's console port.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [3.1](#31-ssh-sessions-755) ([#755](https://github.com/KenSuenobu/rust-pushrod/issues/755)) | SSH sessions | SSH through `pushrod-ssh`: shell, host keys, sign-in, keepalives. | `app`, `app-candidate`, `networking`, `size/S` | N | Y | S | `pushrod-apps/remote-terminal/src/conn/ssh.rs` |
| [3.2](#32-telnet-sessions-756) ([#756](https://github.com/KenSuenobu/rust-pushrod/issues/756)) | Telnet sessions | Telnet with the common options: echo, suppress go-ahead, terminal type, window size. | `app`, `app-candidate`, `networking`, `size/M` | Y | N | M | `pushrod-apps/remote-terminal/src/conn/telnet.rs` |
| [3.3](#33-raw-tcp-sessions-757) ([#757](https://github.com/KenSuenobu/rust-pushrod/issues/757)) | Raw TCP sessions | A plain TCP connection, for devices and debugging. | `app`, `app-candidate`, `networking`, `size/S` | Y | N | S | `pushrod-apps/remote-terminal/src/conn/raw.rs` |
| [3.4](#34-serial-sessions-758) ([#758](https://github.com/KenSuenobu/rust-pushrod/issues/758)) | Serial sessions | Serial ports with speed, data bits, parity, stop bits and flow control. | `app`, `app-candidate`, `hardware`, `size/M` | Y | Y | M | `pushrod-apps/remote-terminal/src/conn/serial.rs` |
| [3.5](#35-local-shell-sessions-759) ([#759](https://github.com/KenSuenobu/rust-pushrod/issues/759)) | Local shell sessions | A local shell in a tab, through the suite's PTY layer. | `app`, `app-candidate`, `core`, `size/S` | Y | N | S | `pushrod-apps/remote-terminal/src/conn/local.rs` |

### 3.1: SSH sessions ([#755](https://github.com/KenSuenobu/rust-pushrod/issues/755))

**Problem Statement.** SSH is the main use.

**Solution / Scope.**

- Open a `pushrod-ssh` shell channel (3.1) as a `TerminalStream`; host-key and sign-in prompts as dialogs; keepalives and reconnect (pushrod-ssh 3.5).

**Acceptance Criteria.**

- [ ] An SSH session opens, resizes and closes
- [ ] Host-key and sign-in prompts appear as designed

**Parallelism / Dependencies.** After 2.1 and the pushrod-ssh MVP.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 3.2: Telnet sessions ([#756](https://github.com/KenSuenobu/rust-pushrod/issues/756))

**Problem Statement.** Network gear and old systems still speak Telnet.

**Solution / Scope.**

- A small Telnet client (RFC 854) with option negotiation for ECHO, SGA, TTYPE and NAWS; a clear "unencrypted" mark in the tab.
- Fuzz the option parser.

**Acceptance Criteria.**

- [ ] Connects to a test Telnet server and negotiates the options
- [ ] The tab is marked unencrypted
- [ ] The parser is fuzzed

**Parallelism / Dependencies.** After 2.1.

**Technical Stack.** Rust

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 3.3: Raw TCP sessions ([#757](https://github.com/KenSuenobu/rust-pushrod/issues/757))

**Problem Statement.** Some devices expose a raw console port.

**Solution / Scope.**

- Connect to host and port; send and receive bytes; local echo and line mode options.

**Acceptance Criteria.**

- [ ] Connects to a test echo server
- [ ] Local echo and line mode work

**Parallelism / Dependencies.** After 2.1.

**Technical Stack.** Rust, Tokio

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 3.4: Serial sessions ([#758](https://github.com/KenSuenobu/rust-pushrod/issues/758))

**Problem Statement.** Serial consoles (routers, boards, embedded devices) are a core use of these clients.

**Solution / Scope.**

- Through the `serialport` crate: list ports with names, open with speed (300 to 4,000,000), data bits, parity, stop bits, flow control (none, RTS/CTS, XON/XOFF).
- Send Break, and a clear message when the port is busy or the user lacks permission (with the `dialout` group explained).

**Acceptance Criteria.**

- [ ] Opens a USB serial adapter and talks to a device (tested with a loopback adapter)
- [ ] Busy and permission errors are explained

**Parallelism / Dependencies.** After 2.1.

**Technical Stack.** Rust, `serialport`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 3.5: Local shell sessions ([#759](https://github.com/KenSuenobu/rust-pushrod/issues/759))

**Problem Statement.** Users want a local tab beside their remote ones.

**Solution / Scope.**

- The suite's PTY layer (9.2), including `flatpak-spawn --host` in the Flatpak, as a `TerminalStream`.

**Acceptance Criteria.**

- [ ] A local shell tab works inside and outside the Flatpak

**Parallelism / Dependencies.** After 2.1 and Suite 9.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

---

## Epic 4: Forwarding and keys ([#760](https://github.com/KenSuenobu/rust-pushrod/issues/760))

Port forwarding with visible status, risky forwards explained, and key tools.

**Problem.** Forwarding and keys are why people choose a full client over `ssh` in a terminal.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [4.1](#41-port-forwarding-761) ([#761](https://github.com/KenSuenobu/rust-pushrod/issues/761)) | Port forwarding | Local, remote and dynamic forwards per session, with live status. | `app`, `app-candidate`, `networking`, `size/M` | Y | Y | M | `pushrod-apps/remote-terminal/src/forward.rs` |
| [4.2](#42-agent-and-x11-forwarding-settings-762) ([#762](https://github.com/KenSuenobu/rust-pushrod/issues/762)) | Agent and X11 forwarding settings | Per-session switches, off by default, with the risk in plain words. | `app`, `app-candidate`, `security`, `size/S` | Y | N | S | `pushrod-apps/remote-terminal/src/forward.rs` |
| [4.3](#43-key-generator-and-key-conversion-763) ([#763](https://github.com/KenSuenobu/rust-pushrod/issues/763)) | Key generator and key conversion | Generate keys, show public keys and fingerprints, and convert `.ppk` keys to OpenSSH. | `app`, `app-candidate`, `security`, `size/M` | Y | N | M | `pushrod-apps/remote-terminal/src/keys/` |

### 4.1: Port forwarding ([#761](https://github.com/KenSuenobu/rust-pushrod/issues/761))

**Problem Statement.** Port forwarding needs to be easy to set up and easy to see.

**Solution / Scope.**

- Mockup first.
- A forwarding section in the session dialog, and a panel for the live session: add and remove forwards while connected (pushrod-ssh 3.3), each with its status and connection count; the status bar summarizes them.

**Acceptance Criteria.**

- [ ] Each kind of forward is set up from the UI and carries traffic
- [ ] Status updates live
- [ ] The panel matches its mockup

**Parallelism / Dependencies.** After 3.1 and pushrod-ssh 3.3.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 4.2: Agent and X11 forwarding settings ([#762](https://github.com/KenSuenobu/rust-pushrod/issues/762))

**Problem Statement.** Both are useful and both are risky on servers you don't control.

**Solution / Scope.**

- Switches in the session dialog with an explanation; the tab shows when either is on.

**Acceptance Criteria.**

- [ ] Off by default; on shows in the tab
- [ ] The explanation is in the dialog

**Parallelism / Dependencies.** After 4.1 and pushrod-ssh 3.4.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 4.3: Key generator and key conversion ([#763](https://github.com/KenSuenobu/rust-pushrod/issues/763))

**Problem Statement.** PuTTY users rely on its key generator; people moving keys need conversion.

**Solution / Scope.**

- Mockup first.
- A Keys window: generate (Ed25519 default, ECDSA, RSA 3072+), passphrase, comment; copy the public key in `authorized_keys` format; fingerprint; import `.ppk` and save as OpenSSH (pushrod-ssh 2.3).
- Keys are saved with permissions 600.

**Acceptance Criteria.**

- [ ] Generated keys sign in
- [ ] A `.ppk` converts and signs in
- [ ] Saved keys have mode 600

**Parallelism / Dependencies.** After pushrod-ssh 2.3.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

---

## Epic 5: Later ([#764](https://github.com/KenSuenobu/rust-pushrod/issues/764))

Features after the first release.

**Problem.** Useful, but not needed to replace a PuTTY-style client.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [5.1](#51-sftp-side-panel-765) ([#765](https://github.com/KenSuenobu/rust-pushrod/issues/765)) | SFTP side panel | Browse and transfer files on the session's server from a panel beside the terminal. | `app`, `app-candidate`, `usability`, `size/M` | Y | N | M | `pushrod-apps/remote-terminal/src/sftp_panel.rs` |

### 5.1: SFTP side panel ([#765](https://github.com/KenSuenobu/rust-pushrod/issues/765))

**Problem Statement.** MobaXterm-style clients show the server's files beside the shell.

**Solution / Scope.**

- A side panel using File Transfer's file list and queue (File Transfer 2.1, 3.1) on the same connection; follows the shell's current folder when the shell reports it (OSC 7).

**Acceptance Criteria.**

- [ ] The panel browses and transfers on the open session
- [ ] It follows the shell's folder when reported

**Parallelism / Dependencies.** After File Transfer's MVP.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

---

## Epic 6: Quality and release ([#766](https://github.com/KenSuenobu/rust-pushrod/issues/766))

Conformance tests, documentation and the first release.

**Problem.** A terminal is judged by whether full-screen programs work exactly right.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [6.1](#61-tests-vttest-connections-and-forwarding-767) ([#767](https://github.com/KenSuenobu/rust-pushrod/issues/767)) | Tests: vttest, connections and forwarding | vttest screens, connection tests for each kind, and forwarding tests in CI. | `app`, `app-candidate`, `test`, `ci`, `size/M` | N | Y | M | `pushrod-apps/remote-terminal/tests/` |
| [6.2](#62-documentation-and-the-first-release-768) ([#768](https://github.com/KenSuenobu/rust-pushrod/issues/768)) | Documentation and the first release | The guide, screenshots, and the first Flatpak release. | `app`, `app-candidate`, `documentation`, `release`, `size/S` | N | Y | S | `pushrod-docs/docs/apps/remote-terminal/` |

### 6.1: Tests: vttest, connections and forwarding ([#767](https://github.com/KenSuenobu/rust-pushrod/issues/767))

**Problem Statement.** Each connection kind and the emulation need proof.

**Solution / Scope.**

- vttest's basic screens and golden screenshots (with Suite 9.9), SSH and forwarding against pushrod-ssh's CI server, Telnet and raw against test servers, serial through a virtual pair (`socat`).

**Acceptance Criteria.**

- [ ] All run in CI
- [ ] vttest's basic screens pass

**Parallelism / Dependencies.** After 4.1 and 3.4.

**Technical Stack.** Rust, Docker, `socat`, vttest

**Documentation.** The Remote Terminal guide in `pushrod-docs/docs/apps/remote-terminal/`, with screenshots.

### 6.2: Documentation and the first release ([#768](https://github.com/KenSuenobu/rust-pushrod/issues/768))

**Problem Statement.** Users need to know each connection kind, forwarding, and what the risky options mean.

**Solution / Scope.**

- A guide: sessions, importing from PuTTY and `~/.ssh/config`, each connection kind, terminal settings, forwarding, keys, logging, Flatpak permissions.
- Release through the suite's release workflow and Flathub.
- A video: import sessions, open SSH and serial tabs, set up a forward.

**Acceptance Criteria.**

- [ ] The guide is published with screenshots from the app
- [ ] The release is on Flathub

**Parallelism / Dependencies.** After 6.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** This issue is the documentation.

## Work to be done in order

| Order | Issue | Title | Size | MVP | Parallel | After |
|---|---|---|---|---|---|---|
| 1 | 1.1 | Project and window on the shell | S | Y | N | Suite Epic 1, Suite 3.1 |
| 2 | 1.2 | Session manager | M | Y | N | 1.1, pushrod-ssh 2.1 |
| 3 | 2.1 | The terminal core over a byte stream | M | Y | N | Suite 9.3 to 9.5, pushrod-ssh 3.1 |
| 4 | 3.1 | SSH sessions | S | Y | N | 2.1 |
| 5 | 1.4 | Tabs and windows | S | Y | N | 1.2, 2.1 |
| 6 | 1.3 | Import hosts from `~/.ssh/config` | S | Y | Y | 1.2 |
| 7 | 2.2 | Per-session terminal settings | S | Y | Y | 2.1 |
| 8 | 3.4 | Serial sessions | M | Y | Y | 2.1 |
| 9 | 4.1 | Port forwarding | M | Y | Y | 3.1, pushrod-ssh 3.3 |
| 10 | 1.5 | Flatpak | S | Y | Y | 3.4, Suite 3.3 |
| 11 | 6.1 | Tests: vttest, connections and forwarding | M | Y | N | 4.1, 3.4 |
| 12 | 6.2 | Documentation and the first release | S | Y | N | 6.1 |
| 13 | 3.2 | Telnet sessions | M | N | Y | 2.1 |
| 14 | 3.3 | Raw TCP sessions | S | N | Y | 2.1 |
| 15 | 3.5 | Local shell sessions | S | N | Y | 2.1, Suite 9.2 |
| 16 | 2.3 | Session logging | S | N | Y | 2.1 |
| 17 | 4.2 | Agent and X11 forwarding settings | S | N | Y | 4.1 |
| 18 | 4.3 | Key generator and key conversion | M | N | Y | pushrod-ssh 2.3 |
| 19 | 5.1 | SFTP side panel | M | N | Y | File Transfer MVP |

The first twelve are the MVP. Before it: the suite shell, the suite's Terminal core (Suite 9.2 to 9.5), and pushrod-ssh's MVP plus its 3.1 and 3.3.

## Open questions

- **One app or two.** Remote Terminal and the suite's Terminal share a core; they could be one app with local and remote sessions. Two apps keep each simple; this roadmap assumes two.
- **Serial access in the Flatpak.** `--device=all` is broad; a narrower way (a portal for serial ports) may exist by the time this is built.
- **Windows.** PuTTY's home is Windows. The suite ships there too; Remote Terminal on Windows needs ConPTY (Suite 9.2) and the Windows agent (Pageant or OpenSSH's), later.

## Sources

- [PuTTY](https://www.chiark.greenend.org.uk/~sgtatham/putty/) (Simon Tatham): still maintained; 0.85 was released on 2026-08-16. Ideas only, not names or artwork.
- [russh](https://docs.rs/crate/russh/latest) (docs.rs): SSH channels, PTY requests and port forwarding.
- [alacritty_terminal](https://docs.rs/alacritty_terminal) (docs.rs): a library for writing terminal emulators, Apache-2.0; COSMIC Terminal is built on it.
- [serialport](https://docs.rs/serialport) (docs.rs): cross-platform serial ports.
- RFC 854 (Telnet), RFC 1073 (NAWS), RFC 1091 (terminal type).
- The Desktop App Suite roadmap ([`ROADMAP_DESKTOP_APP_SUITE.md`](ROADMAP_DESKTOP_APP_SUITE.md)), [pushrod-ssh](ROADMAP_PUSHROD_SSH.md) and [File Transfer](ROADMAP_FILE_TRANSFER.md).
