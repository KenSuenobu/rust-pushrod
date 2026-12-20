# Roadmap: File Transfer, an SFTP client

> App candidate [#634](https://github.com/KenSuenobu/rust-pushrod/issues/634). Written 2026-12-20; **its issues were created on 2026-12-20** (epics and tickets linked below, status: open). A Desktop App Suite app ([`ROADMAP_DESKTOP_APP_SUITE.md`](ROADMAP_DESKTOP_APP_SUITE.md)), built on [pushrod-ssh](ROADMAP_PUSHROD_SSH.md); not yet in the Order of Execution.

## Description

> For 633, 634, and 635, let's create roadmaps for these projects.
>
> (#634: SFTP client, two panes like WinSCP, for Linux and Pop!_OS.)

**File Transfer** is the suite's SFTP client: local files on the left, the server's on the right, and a transfer queue that finishes what it starts. Linux has no WinSCP, and on Pop!_OS with COSMIC the usual fallback is FileZilla. File Transfer follows the suite's shell and GUIdelines, so it behaves like every other suite app, and it shares its file list with the suite's Files app.

## Guiding principles

- **Never lose a file.** A transfer is complete or it is resumable; an overwrite always asks or follows a stated rule; deletes on the server say plainly that there is no trash.
- **Two panes, one model.** Both panes use the same file list and a file-system provider (local or SFTP), shared with the suite's Files app.
- **The suite's rules.** Shell, menus, shortcuts and settings come from Suite Epic 1; drawing is Pushrod's flat style.
- **Built with Chassis.** Every window and panel is a Chassis form; Chassis gaps found here become Chassis issues.
- **Security from `pushrod-ssh`.** Host keys, sign-in and secrets are handled there, never in the app.
- **Fictional sample data only:** `host.example.com`, `/home/user`, name@example.com.

## How it fits together

```mermaid
flowchart LR
  subgraph FT["File Transfer"]
    L["Local pane"] --- Q["Transfer queue"] --- Rm["Remote pane"]
  end
  L --> LP["Local provider"]
  Rm --> SP["SFTP provider (pushrod-ssh 3.2)"]
  LP & SP --> FL["Shared file list (with the Files app)"]
  Q --> SP & LP
```

```text
┌ File Transfer ─────────────────────────────────────────────────── ─ □ ✕ ┐
│ File Transfer  Edit  View  Session  Transfer  Window  Help               │
├──────────────────────────────────────────────────────────────────────────┤
│ Session: web-01 (user@host.example.com) ● connected                       │
├───────────────────────────────────┬──────────────────────────────────────┤
│ /home/user/site            ▾      │ /var/www/site               ▾        │
│ Name          Size   Modified     │ Name          Size   Modified  Perms  │
│ index.html    4 KB   12-18 10:02  │ index.html    4 KB   12-17 09:40 644  │
│ assets/       —      12-18 09:55  │ assets/       —      12-17 09:40 755  │
├───────────────────────────────────┴──────────────────────────────────────┤
│ Queue: 2 of 5 · assets/logo.png ██████░░░░ 61% · 2.1 MB/s · 0:04 left     │
└──────────────────────────────────────────────────────────────────────────┘
```

## MVP Definition

The MVP is the first release of File Transfer, for Linux first (Pop!_OS and other Flatpak systems):

1. Connect to a saved session or a `~/.ssh/config` host, with strict host-key checking (1.2, pushrod-ssh).
2. Browse local and remote folders side by side, and manage remote files (2.1, 2.2, 2.5).
3. Upload and download through a queue that shows progress, survives interruptions, and asks about conflicts (3.1 to 3.3).
4. Ships as a Flatpak (1.3), tested against a real server (5.1), and documented (5.2).

## Decisions

| Decision | Outcome |
|---|---|
| Where it lives | `pushrod-apps/file-transfer/`, in the suite workspace (Suite 3.1). |
| Linux packaging | Flatpak, like the rest of the suite: network access, read-only `~/.ssh`, the `ssh-auth` socket, and the Pushrod file chooser for local files (Suite 3.3). |
| Shared file list | The file list and provider interface are shared with the suite's Files app (Suite Epic 6). Whichever app is built first creates them. |
| Name | "File Transfer", in the suite's plain naming. The PuTTY, WinSCP and FileZilla names and branding are not used. |

## Epics

| Epic | Name | Goal | Issues | MVP issues |
|---|---|---|---|---|
| 1 | [The app and its sessions](#epic-1-the-app-and-its-sessions-722) | The app on the suite shell, the connect dialog and session list, and the Flatpak. | 3 | 3 |
| 2 | [Browsing](#epic-2-browsing-726) | Local and remote folders side by side, sharing one file list with the Files app. | 5 | 3 |
| 3 | [Transfers](#epic-3-transfers-732) | A queue that finishes what it starts. | 4 | 3 |
| 4 | [Working on the server](#epic-4-working-on-the-server-737) | Edit remote files and keep folders in sync. | 3 | 0 |
| 5 | [Quality and release](#epic-5-quality-and-release-741) | Tests against a real server, documentation and the first release. | 2 | 2 |
| | **Total** | | **17** | **11** |

Issue titles follow `file-transfer: [<epic>.<issue>] <title>`. Every issue also carries the `app` label; the roadmap's issues were created on 2026-12-20. Sizes: S about a day, M two to three days, L about a week (split before building).

---

## Epic 1: The app and its sessions ([#722](https://github.com/KenSuenobu/rust-pushrod/issues/722))

The app on the suite shell, the connect dialog and session list, and the Flatpak.

**Problem.** Before any file moves, the app needs a window, a way to connect, and a way to install.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [1.1](#11-project-and-window-on-the-shell-723) ([#723](https://github.com/KenSuenobu/rust-pushrod/issues/723)) | Project and window on the shell | The app in the suite workspace: a main window on the shell with its menus, status bar and settings. | `app`, `app-candidate`, `chassis`, `size/S` | N | Y | S | `pushrod-apps/file-transfer/` |
| [1.2](#12-connect-dialog-and-session-list-724) ([#724](https://github.com/KenSuenobu/rust-pushrod/issues/724)) | Connect dialog and session list | Connect to a saved session, a `~/.ssh/config` host, or a quick host; save and organize sessions. | `app`, `app-candidate`, `usability`, `size/M` | N | Y | M | `pushrod-apps/file-transfer/src/sessions/` |
| [1.3](#13-flatpak-for-popos-and-other-linux-systems-725) ([#725](https://github.com/KenSuenobu/rust-pushrod/issues/725)) | Flatpak for Pop!_OS and other Linux systems | Package the app as a Flatpak with the permissions it needs and no more. | `app`, `app-candidate`, `packaging`, `size/S` | Y | Y | S | `pushrod-apps/file-transfer/flatpak/` |

### 1.1: Project and window on the shell ([#723](https://github.com/KenSuenobu/rust-pushrod/issues/723))

**Problem Statement.** The app needs its place in the suite.

**Solution / Scope.**

- A Chassis project in `pushrod-apps/file-transfer/` using the application shell (Suite Epic 1): standard menus plus Session and Transfer menus, a status bar, settings.
- Mockups first in `docs/mockups/`.

**Acceptance Criteria.**

- [ ] The app opens with the shell's menus and status bar
- [ ] The window matches its mockup

**Parallelism / Dependencies.** After Suite Epic 1 (the shell) and Suite 3.1 (the workspace).

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 1.2: Connect dialog and session list ([#724](https://github.com/KenSuenobu/rust-pushrod/issues/724))

**Problem Statement.** Connecting is the first thing every user does.

**Solution / Scope.**

- Mockup first.
- A session list (folders, search) from `pushrod-ssh`'s session store and `~/.ssh/config` aliases.
- A quick-connect field (`user@host:port`).
- The host-key prompt: fingerprint, key type, and plain words about what accepting means; a changed key is a stop, not a question.
- Sign-in prompts (passphrase, password, codes), with "Remember in the keyring".

**Acceptance Criteria.**

- [ ] Connect from a saved session, an alias, and quick connect
- [ ] Unknown and changed host keys are shown as designed
- [ ] Remembered secrets go to the keyring only

**Parallelism / Dependencies.** After 1.1 and pushrod-ssh 1.2 to 2.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 1.3: Flatpak for Pop!_OS and other Linux systems ([#725](https://github.com/KenSuenobu/rust-pushrod/issues/725))

**Problem Statement.** Pop!_OS installs apps from Flathub through the COSMIC Store.

**Solution / Scope.**

- A Flatpak manifest from the suite's packaging (Suite 3.3, 3.4): `--share=network`, read-only `~/.ssh`, `--socket=ssh-auth`, the keyring through the Secret Service portal, Wayland through the SDL3 backend.
- A `.desktop` file, icons and AppStream metadata.
- Each permission is justified in the manifest's comments.

**Acceptance Criteria.**

- [ ] The Flatpak installs and runs on Pop!_OS and Fedora
- [ ] Connecting with a key, the agent and a password works inside the Flatpak
- [ ] Each permission has a written reason

**Parallelism / Dependencies.** After 1.2 and Suite 3.3.

**Technical Stack.** Flatpak, flatpak-builder

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

---

## Epic 2: Browsing ([#726](https://github.com/KenSuenobu/rust-pushrod/issues/726))

Local and remote folders side by side, sharing one file list with the Files app.

**Problem.** The two panes must look and behave the same, whatever is behind them.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [2.1](#21-file-system-provider-and-the-shared-file-list-727) ([#727](https://github.com/KenSuenobu/rust-pushrod/issues/727)) | File-system provider and the shared file list | One interface for local and remote folders, and the file list both apps draw from it. | `app`, `app-candidate`, `core`, `size/M` | N | Y | M | `pushrod-apps/shared/fs/ (new)` |
| [2.2](#22-two-panes-local-and-remote-728) ([#728](https://github.com/KenSuenobu/rust-pushrod/issues/728)) | Two panes: local and remote | The local and remote panes side by side, each with its own path and history. | `app`, `app-candidate`, `usability`, `size/M` | N | Y | M | `pushrod-apps/file-transfer/src/panes/` |
| [2.3](#23-folder-tree-729) ([#729](https://github.com/KenSuenobu/rust-pushrod/issues/729)) | Folder tree | An optional tree of folders beside each pane. | `app`, `app-candidate`, `usability`, `size/S` | Y | N | S | `pushrod-apps/file-transfer/src/panes/tree.rs` |
| [2.4](#24-path-bar-and-bookmarks-730) ([#730](https://github.com/KenSuenobu/rust-pushrod/issues/730)) | Path bar and bookmarks | Type or pick a path, and bookmark folders per session. | `app`, `app-candidate`, `usability`, `size/S` | Y | N | S | `pushrod-apps/file-transfer/src/panes/path.rs` |
| [2.5](#25-file-operations-731) ([#731](https://github.com/KenSuenobu/rust-pushrod/issues/731)) | File operations | Rename, delete, new folder, permissions and properties, on either side. | `app`, `app-candidate`, `usability`, `size/M` | Y | Y | M | `pushrod-apps/file-transfer/src/ops/` |

### 2.1: File-system provider and the shared file list ([#727](https://github.com/KenSuenobu/rust-pushrod/issues/727))

**Problem Statement.** File Transfer and Files both list, sort and act on files; written twice, they would diverge.

**Solution / Scope.**

- A `FileSystem` provider trait: list, stat, read and write streams, rename, delete, make folder, permissions, watch (where possible).
- A local provider; the SFTP provider comes from `pushrod-ssh` 3.2.
- The file list view (name, size, modified, kind, permissions; sorting; keyboard navigation), used by Files (Suite 6.3) too.

**Acceptance Criteria.**

- [ ] Both providers pass the same test suite
- [ ] The file list works with either provider
- [ ] Files can use the same list (agreed with Suite 6.3)

**Parallelism / Dependencies.** After 1.1. Coordinated with Suite Epic 6.

**Technical Stack.** Rust, Pushrod

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 2.2: Two panes: local and remote ([#728](https://github.com/KenSuenobu/rust-pushrod/issues/728))

**Problem Statement.** The two-pane view is the reason people choose this kind of client.

**Solution / Scope.**

- Mockup first.
- Two file lists with a splitter (position remembered), Back and Forward, Up, refresh, and Tab to switch panes.
- Hidden files toggle; the remote pane shows the server's permissions and owner.

**Acceptance Criteria.**

- [ ] Both panes browse with keyboard and mouse
- [ ] History and the splitter position are remembered
- [ ] The window matches its mockup

**Parallelism / Dependencies.** After 2.1 and 1.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 2.3: Folder tree ([#729](https://github.com/KenSuenobu/rust-pushrod/issues/729))

**Problem Statement.** Deep server folders are easier to reach in a tree.

**Solution / Scope.**

- A tree view (extra widget 4.1, #55) per pane, toggled in View, loading folders on expand.

**Acceptance Criteria.**

- [ ] The tree follows the pane, and the pane follows the tree
- [ ] Folders load when expanded, not before

**Parallelism / Dependencies.** After 2.2 and the tree view (#55).

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 2.4: Path bar and bookmarks ([#730](https://github.com/KenSuenobu/rust-pushrod/issues/730))

**Problem Statement.** Users jump to the same server folders again and again.

**Solution / Scope.**

- A path bar per pane (editable, with completion); bookmarks per session, in the Session menu.

**Acceptance Criteria.**

- [ ] Typing a path navigates; completion lists folders
- [ ] Bookmarks are saved per session

**Parallelism / Dependencies.** After 2.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 2.5: File operations ([#731](https://github.com/KenSuenobu/rust-pushrod/issues/731))

**Problem Statement.** Managing files on the server is half the job.

**Solution / Scope.**

- Rename (F2), delete (with a clear note that the server has no trash), new folder, permissions (a chmod dialog with checkboxes and the octal value), and a properties panel.
- Operations on several files at once, with one undo-able list for local operations (Suite 6.8 when it exists).

**Acceptance Criteria.**

- [ ] Every operation works on both sides
- [ ] Remote deletes warn that they can't be undone
- [ ] Permissions show and change correctly

**Parallelism / Dependencies.** After 2.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

---

## Epic 3: Transfers ([#732](https://github.com/KenSuenobu/rust-pushrod/issues/732))

A queue that finishes what it starts.

**Problem.** Transfers fail on real networks; a client is judged by what happens then.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [3.1](#31-transfer-queue-with-progress-733) ([#733](https://github.com/KenSuenobu/rust-pushrod/issues/733)) | Transfer queue with progress | Uploads and downloads in a queue with per-file and total progress, speed and time left. | `app`, `app-candidate`, `core`, `size/M` | N | Y | M | `pushrod-apps/file-transfer/src/queue/` |
| [3.2](#32-resume-and-retry-734) ([#734](https://github.com/KenSuenobu/rust-pushrod/issues/734)) | Resume and retry | Resume an interrupted transfer where it stopped, and retry on network errors. | `app`, `app-candidate`, `reliability`, `size/M` | N | Y | M | `pushrod-apps/file-transfer/src/queue/resume.rs` |
| [3.3](#33-conflicts-735) ([#735](https://github.com/KenSuenobu/rust-pushrod/issues/735)) | Conflicts | Ask what to do when a file exists, with rules the user can apply to all. | `app`, `app-candidate`, `usability`, `size/S` | Y | Y | S | `pushrod-apps/file-transfer/src/queue/conflicts.rs` |
| [3.4](#34-drag-and-drop-736) ([#736](https://github.com/KenSuenobu/rust-pushrod/issues/736)) | Drag and drop | Drag between panes and between File Transfer and other apps. | `app`, `app-candidate`, `usability`, `size/M` | Y | N | M | `pushrod-apps/file-transfer/src/dnd.rs` |

### 3.1: Transfer queue with progress ([#733](https://github.com/KenSuenobu/rust-pushrod/issues/733))

**Problem Statement.** Transfers of many files need to be visible and controllable.

**Solution / Scope.**

- Mockup first.
- Enqueue from buttons, menus, keys (F5 to copy across) and drag between panes; folders transfer recursively.
- A queue panel: per-file and total progress, speed, time left; pause, resume, cancel, reorder; a limit on parallel transfers.
- Transfers run on `pushrod-ssh`'s runtime; the window never waits.

**Acceptance Criteria.**

- [ ] Copying a folder of 1,000 files shows steady progress and stays responsive
- [ ] Pause, resume and cancel work
- [ ] The panel matches its mockup

**Parallelism / Dependencies.** After 2.2 and pushrod-ssh 3.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 3.2: Resume and retry ([#734](https://github.com/KenSuenobu/rust-pushrod/issues/734))

**Problem Statement.** A dropped connection in the middle of a large file shouldn't mean starting over.

**Solution / Scope.**

- Uploads go to a temporary name and are renamed when complete; downloads too. A partial file resumes from its length after checking the start.
- Retry with backoff on network errors; the queue survives reconnecting and restarting the app.

**Acceptance Criteria.**

- [ ] A 1 GB transfer cut halfway resumes and finishes with the right checksum
- [ ] The queue is restored after the app restarts
- [ ] No partial file ever has the final name

**Parallelism / Dependencies.** After 3.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 3.3: Conflicts ([#735](https://github.com/KenSuenobu/rust-pushrod/issues/735))

**Problem Statement.** Silent overwrites lose work.

**Solution / Scope.**

- Mockup first.
- A conflict dialog showing both files' sizes and dates: overwrite, skip, rename, overwrite if newer, resume; "apply to all in this transfer".

**Acceptance Criteria.**

- [ ] Every choice does what it says
- [ ] "Apply to all" applies to the rest of the transfer only

**Parallelism / Dependencies.** After 3.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 3.4: Drag and drop ([#736](https://github.com/KenSuenobu/rust-pushrod/issues/736))

**Problem Statement.** Dragging is the most natural way to move a file.

**Solution / Scope.**

- Drag between panes (copy; move with a modifier), from the desktop or the Files app to the remote pane (upload), and from the remote pane to other apps (download to a temporary folder first).
- Uses Pushrod drag and drop (9.8, #100); notes Wayland limits on dragging to X11 apps.

**Acceptance Criteria.**

- [ ] All drag directions work on Pop!_OS
- [ ] Dragging out downloads before handing the file over

**Parallelism / Dependencies.** After 3.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

---

## Epic 4: Working on the server ([#737](https://github.com/KenSuenobu/rust-pushrod/issues/737))

Edit remote files and keep folders in sync.

**Problem.** Most transfers exist to change a file on the server or to keep two folders the same.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [4.1](#41-edit-a-remote-file-locally-738) ([#738](https://github.com/KenSuenobu/rust-pushrod/issues/738)) | Edit a remote file locally | Open a remote file in a local editor; saving uploads it. | `app`, `app-candidate`, `usability`, `size/M` | Y | N | M | `pushrod-apps/file-transfer/src/edit.rs` |
| [4.2](#42-compare-folders-739) ([#739](https://github.com/KenSuenobu/rust-pushrod/issues/739)) | Compare folders | Show which files differ between a local and a remote folder. | `app`, `app-candidate`, `usability`, `size/M` | Y | N | M | `pushrod-apps/file-transfer/src/compare.rs` |
| [4.3](#43-synchronize-with-a-preview-740) ([#740](https://github.com/KenSuenobu/rust-pushrod/issues/740)) | Synchronize with a preview | Make one side match the other, after showing exactly what will change. | `app`, `app-candidate`, `usability`, `reliability`, `size/M` | N | N | M | `pushrod-apps/file-transfer/src/sync.rs` |

### 4.1: Edit a remote file locally ([#738](https://github.com/KenSuenobu/rust-pushrod/issues/738))

**Problem Statement.** Downloading, editing and uploading by hand is slow and error-prone.

**Solution / Scope.**

- Download to a private temporary folder, open with the default app or a chosen one (the suite's Text Editor when it exists), watch for saves, upload each save, and warn if the server copy changed meanwhile.

**Acceptance Criteria.**

- [ ] Saving in the editor uploads the file
- [ ] A server-side change since opening is detected before overwriting

**Parallelism / Dependencies.** After 3.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 4.2: Compare folders ([#739](https://github.com/KenSuenobu/rust-pushrod/issues/739))

**Problem Statement.** Before deploying or backing up, users want to see the differences.

**Solution / Scope.**

- Compare by name, size and time (and by checksum on request); mark new, changed and missing files in both panes.

**Acceptance Criteria.**

- [ ] Differences are marked correctly in a test tree
- [ ] Checksum mode finds a change with the same size and time

**Parallelism / Dependencies.** After 2.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 4.3: Synchronize with a preview ([#740](https://github.com/KenSuenobu/rust-pushrod/issues/740))

**Problem Statement.** Sync is powerful and dangerous; a preview makes it safe.

**Solution / Scope.**

- Mockup first.
- Choose direction (local to remote, remote to local) and whether to delete extras; a preview lists every copy and delete; nothing happens until confirmed; the run goes through the queue.

**Acceptance Criteria.**

- [ ] The preview matches what then happens
- [ ] Deleting extras is off by default and stated in the preview

**Parallelism / Dependencies.** After 4.2 and 3.2.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

---

## Epic 5: Quality and release ([#741](https://github.com/KenSuenobu/rust-pushrod/issues/741))

Tests against a real server, documentation and the first release.

**Problem.** A file-transfer app must be proven on real networks before people trust it.

| Issue | Title | Summary | Labels | Parallel | MVP | Complexity | Affected modules |
|---|---|---|---|---|---|---|---|
| [5.1](#51-tests-against-a-real-server-742) ([#742](https://github.com/KenSuenobu/rust-pushrod/issues/742)) | Tests against a real server | End-to-end tests against the CI OpenSSH server, including interrupted transfers. | `app`, `app-candidate`, `test`, `ci`, `size/M` | N | Y | M | `pushrod-apps/file-transfer/tests/` |
| [5.2](#52-documentation-and-the-first-release-743) ([#743](https://github.com/KenSuenobu/rust-pushrod/issues/743)) | Documentation and the first release | The guide, screenshots, and the first Flatpak release. | `app`, `app-candidate`, `documentation`, `release`, `size/S` | N | Y | S | `pushrod-docs/docs/apps/file-transfer/` |

### 5.1: Tests against a real server ([#742](https://github.com/KenSuenobu/rust-pushrod/issues/742))

**Problem Statement.** Transfers and conflicts need testing end to end.

**Solution / Scope.**

- UI-driven tests (through the shell and design-mode hooks) against `pushrod-ssh`'s CI server: connect, browse, upload, download, conflicts, resume after a cut connection (a proxy that drops the link), permissions.
- Golden screenshots, light and dark.

**Acceptance Criteria.**

- [ ] The tests run in CI
- [ ] A cut connection mid-transfer is tested

**Parallelism / Dependencies.** After 3.3 and pushrod-ssh 4.1.

**Technical Stack.** Rust, Docker, GitHub Actions

**Documentation.** The File Transfer guide in `pushrod-docs/docs/apps/file-transfer/`, with screenshots.

### 5.2: Documentation and the first release ([#743](https://github.com/KenSuenobu/rust-pushrod/issues/743))

**Problem Statement.** Users need to know how to connect safely and what each choice means.

**Solution / Scope.**

- A guide: connecting, host keys, sessions, transfers, conflicts, resuming, permissions, Flatpak permissions.
- Release through the suite's release workflow (Suite 3.7) and Flathub.
- A video: connect, upload a folder, cut the network, resume, side by side with the same task done by hand.

**Acceptance Criteria.**

- [ ] The guide is published with screenshots from the app
- [ ] The release is on Flathub

**Parallelism / Dependencies.** After 5.1.

**Technical Stack.** Rust, Pushrod, Chassis, `pushrod-ssh`

**Documentation.** This issue is the documentation.

## Work to be done in order

| Order | Issue | Title | Size | MVP | Parallel | After |
|---|---|---|---|---|---|---|
| 1 | 1.1 | Project and window on the shell | S | Y | N | Suite Epic 1, Suite 3.1 |
| 2 | 2.1 | File-system provider and the shared file list | M | Y | N | 1.1 |
| 3 | 1.2 | Connect dialog and session list | M | Y | N | 1.1, pushrod-ssh MVP |
| 4 | 2.2 | Two panes: local and remote | M | Y | N | 2.1, 1.2 |
| 5 | 2.5 | File operations | M | Y | Y | 2.2 |
| 6 | 3.1 | Transfer queue with progress | M | Y | N | 2.2 |
| 7 | 3.2 | Resume and retry | M | Y | N | 3.1 |
| 8 | 3.3 | Conflicts | S | Y | Y | 3.1 |
| 9 | 1.3 | Flatpak for Pop!_OS and other Linux systems | S | Y | Y | 1.2, Suite 3.3 |
| 10 | 5.1 | Tests against a real server | M | Y | N | 3.3 |
| 11 | 5.2 | Documentation and the first release | S | Y | N | 5.1 |
| 12 | 2.3 | Folder tree | S | N | Y | 2.2, #55 |
| 13 | 2.4 | Path bar and bookmarks | S | N | Y | 2.2 |
| 14 | 3.4 | Drag and drop | M | N | Y | 3.1 |
| 15 | 4.1 | Edit a remote file locally | M | N | Y | 3.1 |
| 16 | 4.2 | Compare folders | M | N | Y | 2.2 |
| 17 | 4.3 | Synchronize with a preview | M | N | N | 4.2, 3.2 |

The first eleven are the MVP. Before it: the suite shell (Suite Epic 1) and pushrod-ssh's MVP. If File Transfer is built before the suite's Files app, it creates the shared file list (2.1), and Files reuses it.

## Open questions

- **Suite MVP.** The suite's MVP is the Calculator. File Transfer could take that place if it is the app most wanted first; it needs the same shell and packaging.
- **SCP and FTP.** SFTP only for now. SCP (for servers without SFTP) and FTPS are possible later through the same provider interface.
- **Windows and macOS.** The suite ships on all three; File Transfer is Linux-first, then the others with the suite's installers.

## Sources

- [russh](https://docs.rs/crate/russh/latest) and `russh-sftp` (docs.rs).
- [Pop!_OS default apps](https://system76.com/support/default-apps) (System76): COSMIC Files, Terminal and Text Editor, and Flathub through the COSMIC Store.
- The Desktop App Suite roadmap ([`ROADMAP_DESKTOP_APP_SUITE.md`](ROADMAP_DESKTOP_APP_SUITE.md)): the shell, packaging and Files epics; and [pushrod-ssh](ROADMAP_PUSHROD_SSH.md).
- Ideas (not names or artwork) from WinSCP and FileZilla: two panes, a transfer queue, resume, and edit-and-upload.
